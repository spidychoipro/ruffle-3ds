fn rtrace(msg: &str) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open("sdmc:/3ds/ruffle/render_trace.log")
    {
        let _ = writeln!(f, "{msg}");
        let _ = f.flush();
    }
}

use crate::gpu_commands::{Batch as GpuBatch, Plan as GpuPlan};
use std::cell::RefCell;
use std::collections::HashMap;
use std::num::NonZeroU32;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use ruffle_render::backend::{
    BitmapCacheEntry, Context3D, Context3DProfile, PixelBenderOutput, PixelBenderTarget,
    RenderBackend, ShapeHandle, ShapeHandleImpl, ViewportDimensions,
};
use ruffle_render::bitmap::{
    Bitmap, BitmapHandle, BitmapHandleImpl, BitmapSource, PixelRegion, RgbaBufRead, SyncHandle,
};
use ruffle_render::commands::CommandList;
use ruffle_render::error::Error;
use ruffle_render::filters::Filter;
use ruffle_render::pixel_bender::{PixelBenderShader, PixelBenderShaderHandle};
use ruffle_render::pixel_bender_support::PixelBenderShaderArgument;
use ruffle_render::quality::StageQuality;
use ruffle_render::shape_utils::DistilledShape;
use ruffle_render::tessellator::{DrawType, Gradient as TessGradient, ShapeTessellator};
use ruffle_render::transform::Transform;
use swf::{Color, GradientInterpolation, GradientSpread};

pub type Cursor = Arc<Mutex<Option<(f32, f32)>>>;

const TOP_W: usize = 400;
const TOP_H: usize = 240;

/// The SWF stage is tessellated in stage pixels, then scaled down to the
/// 400x240 screen (a 500x400 movie ends up at ~0.6x). Lyon's stock 0.1px
/// tolerance is therefore ~0.06px on screen, which is far finer than the
/// ~0.25px used by typical rasterizers. Loosening it trades a little curve
/// smoothness for fewer triangles, which still costs CPU time to expand into
/// the vertex buffer and bandwidth on the PICA200. Overridable with
/// sdmc:/3ds/ruffle/tess.
const DEFAULT_TESSELLATION_SCALE: f32 = 3.0;

fn tessellation_scale() -> f32 {
    std::fs::read_to_string("/3ds/ruffle/tess")
        .ok()
        .and_then(|s| s.trim().parse::<f32>().ok())
        .filter(|s| *s >= 0.25 && *s <= 16.0)
        .unwrap_or(DEFAULT_TESSELLATION_SCALE)
}

#[derive(Clone, Debug)]
struct FbBitmap {
    width: u32,
    height: u32,
    rgba: Arc<Vec<u8>>,
}

#[derive(Clone, Debug)]
struct FbBitmapHandle {
    _id: u32,
}

impl BitmapHandleImpl for FbBitmapHandle {}

/// CPU-side result of `render_offscreen`/`apply_filter`. The pixels are
/// already final when this is returned (there is no GPU queue to wait on),
/// so `resolve_sync_handle` just hands them to the caller. `pixels` is the
/// premultiplied RGBA contents of the dirty region, `width_bytes` its row
/// stride, matching what core's `copy_pixels_to_bitmapdata` expects.
#[derive(Debug)]
struct FbSyncHandle {
    // Arc so `apply_filter` can share the destination bitmap's buffer
    // instead of cloning a second full-size copy for the sync readback.
    pixels: Arc<Vec<u8>>,
    width_bytes: u32,
}

/// Upper bound on total CPU-side bitmap storage (`bitmaps` map). There is
/// no unregister/eviction in the RenderBackend trait, so every cache
/// bitmap ever created (including superseded sizes) stays resident;
/// without a bound, enabling cache-as-bitmap can grow this until the
/// process aborts on allocation failure. Only `create_empty_texture`
/// (the cache-as-bitmap path) is gated: core treats its failure as
/// "no cache" and draws the object directly, so exceeding the budget
/// degrades to the pre-offscreen behaviour instead of crashing.
/// `register_bitmap` (SWF assets / BitmapData, whose caller panics on
/// failure) is counted but not gated. 24MiB is a guess against the old
/// 3DS application memory area and must be tuned on real hardware;
/// transient filter/draw copies come on top of this.
const MAX_BITMAP_BYTES: usize = 24 * 1024 * 1024;

impl SyncHandle for FbSyncHandle {}

#[derive(Clone, Debug)]
struct FbShape {
    draws: Vec<FbDraw>,
}

impl ShapeHandleImpl for FbShape {}

/// Draws at or above this vertex count cache their local (untransformed)
/// vertices. The per-instance affine runs on the GPU, so only the color
/// transform can invalidate the cache between frames.
const GPU_CACHE_MIN_VERTICES: usize = 16;

#[derive(Clone, Default)]
struct GpuVertexCache {
    color_transform: Option<swf::ColorTransform>,
    writing_mask: bool,
    vertices: Vec<GpuVertex>,
}

impl std::fmt::Debug for GpuVertexCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GpuVertexCache")
            .field("writing_mask", &self.writing_mask)
            .field("vertices_len", &self.vertices.len())
            .finish()
    }
}

#[derive(Clone, Debug)]
struct FbDraw {
    kind: FbDrawKind,
    vertices: Vec<FbVertex>,
    indices: Vec<u32>,
    mask_index_count: usize,
    transformed: RefCell<TransformedVertices>,
    gpu_cache: RefCell<GpuVertexCache>,
}

#[derive(Clone, Debug, Default)]
struct TransformedVertices {
    transform: Option<Transform>,
    vertices: Vec<RasterVertex>,
}

#[derive(Clone, Debug)]
enum FbDrawKind {
    Color,
    Gradient {
        #[allow(dead_code)]
        matrix: [[f32; 3]; 3],
        #[allow(dead_code)]
        gradient: TessGradient,
    },
    Bitmap {
        #[allow(dead_code)]
        matrix: [[f32; 3]; 3],
        handle: Option<BitmapHandle>,
        is_smoothed: bool,
        #[allow(dead_code)]
        is_repeating: bool,
    },
}

#[derive(Clone, Copy, Debug)]
struct FbVertex {
    x: f32,
    y: f32,
    color: Color,
}

#[derive(Default, Clone)]
struct CommandStats {
    draw_rect: u32,
    draw_line: u32,
    draw_line_rect: u32,
    render_bitmap: u32,
    render_shape: u32,
    render_stage3d: u32,
    alpha_mask: u32,
    blend: u32,
    mask_push: u32,
    mask_activate: u32,
    mask_deactivate: u32,
    mask_pop: u32,
    collect_ms: f64,
    gpu_draw_ms: f64,
    gpu_vertices: u64,
    unsupported: HashMap<String, u32>,
    unsupported_blends: HashMap<String, u32>,
}

impl CommandStats {
    fn bump_unsupported_command(&mut self, name: &str) {
        *self.unsupported.entry(name.to_owned()).or_insert(0) += 1;
    }
}

/// Raw top-screen framebuffer snapshot. All fields come from libctru after
/// format/double-buffer configuration, never from hard-coded assumptions.
#[derive(Clone, Copy)]
pub struct TopFb {
    pub ptr: *mut u8,
    pub width: usize,
    pub height: usize,
    pub stride_bytes: usize,
    pub bpp: usize,
    pub format: ctru_sys::GSPGPU_FramebufferFormat,
}

impl TopFb {
    pub unsafe fn as_mut_slice(self) -> &'static mut [u8] {
        let len = self.stride_bytes.saturating_mul(self.height);
        if self.ptr.is_null() || len == 0 {
            return &mut [];
        }
        unsafe { std::slice::from_raw_parts_mut(self.ptr, len) }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
struct GpuVertex {
    x: f32,
    y: f32,
    r: u8,
    g: u8,
    b: u8,
    a: u8,
    u: f32,
    v: f32,
}

impl From<RasterVertex> for GpuVertex {
    fn from(v: RasterVertex) -> Self {
        Self {
            x: v.x,
            y: v.y,
            r: v.color.r,
            g: v.color.g,
            b: v.color.b,
            a: v.color.a,
            u: 0.0,
            v: 0.0,
        }
    }
}

unsafe extern "C" {
    fn ruffle_gpu_init() -> bool;
    fn ruffle_gpu_draw(
        vertices: *const GpuVertex,
        count: u32,
        clear: u32,
        batches: *const GpuBatch,
        batch_count: u32,
    ) -> bool;
    fn ruffle_gpu_texture(id: u32, pixels: *const u8, width: u32, height: u32) -> bool;
    fn ruffle_gpu_invalidate_texture(id: u32);
    fn ruffle_gpu_exit();
    fn ruffle_gpu_sync();
}

struct CachedGpuTexture {
    handle: u32,
    transform: swf::ColorTransform,
    id: u32,
    dirty: bool,
}

pub struct FramebufferRenderer {
    dimensions: ViewportDimensions,
    gpu: bool,
    gpu_vertices: Vec<GpuVertex>,
    gpu_plan: GpuPlan,
    gpu_texture_cache: RefCell<Vec<CachedGpuTexture>>,
    gpu_frame_logged: bool,
    gpu_last_frame: bool,
    fallback_logged: bool,
    tessellator: ShapeTessellator,
    bitmaps: HashMap<u32, FbBitmap>,
    bitmap_bytes: usize,
    bitmap_budget_logged: bool,
    next_bitmap_id: u32,
    cursor: Cursor,
    presents: Arc<AtomicU32>,
    frame_stats: CommandStats,
    summary_stats: CommandStats,
    frames_in_window: u32,
    summary_timer: std::time::Instant,
}

impl FramebufferRenderer {
    pub fn new(dimensions: ViewportDimensions, cursor: Cursor, presents: Arc<AtomicU32>) -> Self {
        let gpu =
            !std::path::Path::new("/3ds/ruffle/software").exists() && unsafe { ruffle_gpu_init() };
        if gpu {
            // Citro3D FrameEnd transfer/swap assumes double buffering ON (the
            // gfxInitDefault default). enter_game_mode configured the top
            // screen for software rendering (double buffering OFF), which
            // mismatches the GPU path on real hardware (#24). Software
            // fallback frames still work: they draw into the back buffer
            // returned by gfxGetFramebuffer and swap.
            unsafe {
                ctru_sys::gfxSetDoubleBuffering(ctru_sys::GFX_TOP, true);
                ctru_sys::gfxScreenSwapBuffers(ctru_sys::GFX_TOP, false);
            }
        }
        crate::rlog!(
            "renderer: Citro3D vector acceleration {}",
            if gpu { "ready" } else { "disabled/unavailable" }
        );
        Self {
            dimensions,
            gpu,
            gpu_vertices: Vec::new(),
            gpu_plan: GpuPlan::default(),
            gpu_texture_cache: RefCell::new(Vec::new()),
            gpu_frame_logged: false,
            gpu_last_frame: false,
            fallback_logged: false,
            tessellator: ShapeTessellator::new().with_tolerance_scale(tessellation_scale()),
            bitmaps: HashMap::new(),
            bitmap_bytes: 0,
            bitmap_budget_logged: false,
            next_bitmap_id: 1,
            cursor,
            presents,
            frame_stats: CommandStats::default(),
            summary_stats: CommandStats::default(),
            frames_in_window: 0,
            summary_timer: std::time::Instant::now(),
        }
    }

    fn alloc_bitmap(&mut self, bitmap: FbBitmap) -> BitmapHandle {
        let id = self.next_bitmap_id;
        self.next_bitmap_id += 1;
        self.bitmap_bytes = self.bitmap_bytes.saturating_add(bitmap.rgba.len());
        self.bitmaps.insert(id, bitmap);
        let handle = BitmapHandle(Arc::new(FbBitmapHandle { _id: id }));
        handle
    }

    fn bitmap_from_handle(&self, handle: &BitmapHandle) -> Option<FbBitmap> {
        let id = (handle.0.as_ref() as &dyn std::any::Any)
            .downcast_ref::<FbBitmapHandle>()?
            ._id;
        self.bitmaps.get(&id).cloned()
    }

    fn update_bitmap_handle(&mut self, handle: &BitmapHandle, bitmap: FbBitmap) {
        if let Some(handle) =
            (handle.0.as_ref() as &dyn std::any::Any).downcast_ref::<FbBitmapHandle>()
        {
            if self.gpu {
                for texture in self
                    .gpu_texture_cache
                    .borrow_mut()
                    .iter_mut()
                    .filter(|t| t.handle == handle._id)
                {
                    texture.dirty = true;
                    unsafe {
                        ruffle_gpu_invalidate_texture(texture.id);
                    }
                }
            }
            let new_len = bitmap.rgba.len();
            if let Some(old) = self.bitmaps.insert(handle._id, bitmap) {
                self.bitmap_bytes = self.bitmap_bytes.saturating_sub(old.rgba.len());
            }
            self.bitmap_bytes = self.bitmap_bytes.saturating_add(new_len);
        }
    }

    /// Render `commands` into the bitmap behind `handle` on the CPU.
    ///
    /// The software rasterizer is hard-wired to the 400x240 top screen
    /// (rotated framebuffer layout, screen-sized mask buffer), so the
    /// bitmap is rendered in 400x240 tiles: each tile is staged in a fake
    /// RGBA8 framebuffer with the same rotated layout, the commands run
    /// with a parent transform translating them into tile space, and the
    /// tile is copied back. Bitmaps larger than the screen (BitmapData
    /// targets up to the 1024 cap in `create_empty_texture`) therefore
    /// work without a second rasterizer. Mask state is tile-local and
    /// reset per tile; a mask spanning a tile boundary is clipped per
    /// tile, which is exact for stencil masks because each destination
    /// pixel is extracted from exactly one tile.
    ///
    /// With `clear`, the bitmap is first filled with that color
    /// (premultiplied); without it, commands blend over the existing
    /// contents, as `BitmapData.draw` requires. Returns false if the
    /// handle is unknown or the tile buffer cannot be allocated, leaving
    /// the bitmap untouched.
    fn render_commands_to_bitmap(
        &mut self,
        handle: &BitmapHandle,
        commands: &CommandList,
        clear: Option<Color>,
    ) -> bool {
        let Some(bitmap) = self.bitmap_from_handle(handle) else {
            return false;
        };
        let (width, height) = (bitmap.width, bitmap.height);
        if width == 0 || height == 0 {
            return false;
        }
        let dest_len = width as usize * height as usize * 4;
        if bitmap.rgba.len() != dest_len {
            return false;
        }
        // Fallible allocation: a failed cache render must leave the old
        // bitmap in place (stale but visible), not abort the process.
        // With `clear` every pixel is overwritten, so skip cloning the
        // old contents entirely.
        let mut dest = match clear {
            Some(clear) => {
                let mut dest = Vec::new();
                if dest.try_reserve_exact(dest_len).is_err() {
                    return false;
                }
                dest.resize(dest_len, 0);
                let a = u32::from(clear.a);
                let pixel = [
                    (u32::from(clear.r) * a / 255) as u8,
                    (u32::from(clear.g) * a / 255) as u8,
                    (u32::from(clear.b) * a / 255) as u8,
                    clear.a,
                ];
                for chunk in dest.chunks_exact_mut(4) {
                    chunk.copy_from_slice(&pixel);
                }
                dest
            }
            None => match crate::offscreen::try_clone(&bitmap.rgba) {
                Some(dest) => dest,
                None => return false,
            },
        };
        let mut tile = Vec::new();
        if tile.try_reserve_exact(TOP_W * TOP_H * 4).is_err() {
            return false;
        }
        tile.resize(TOP_W * TOP_H * 4, 0);
        for tile_y in (0..height).step_by(TOP_H) {
            for tile_x in (0..width).step_by(TOP_W) {
                let tile_w = (width - tile_x).min(TOP_W as u32) as usize;
                let tile_h = (height - tile_y).min(TOP_H as u32) as usize;
                for y in 0..tile_h {
                    for x in 0..tile_w {
                        let src = ((tile_y as usize + y) * width as usize
                            + tile_x as usize
                            + x)
                            * 4;
                        let dst = x * (TOP_H * 4) + (TOP_H - 1 - y) * 4;
                        tile[dst..dst + 4].copy_from_slice(&dest[src..src + 4]);
                    }
                }
                mask_reset();
                let fb = TopFb {
                    ptr: tile.as_mut_ptr(),
                    width: TOP_H,
                    height: TOP_W,
                    stride_bytes: TOP_H * 4,
                    bpp: 4,
                    format: ctru_sys::GSP_RGBA8_OES,
                };
                let parent = Transform {
                    matrix: ruffle_render::matrix::Matrix {
                        tx: swf::Twips::from_pixels_i32(-(tile_x as i32)),
                        ty: swf::Twips::from_pixels_i32(-(tile_y as i32)),
                        ..Default::default()
                    },
                    ..Default::default()
                };
                self.execute_commands(fb, &mut tile, commands, &parent);
                mask_reset();
                for y in 0..tile_h {
                    for x in 0..tile_w {
                        let src = x * (TOP_H * 4) + (TOP_H - 1 - y) * 4;
                        let dst = ((tile_y as usize + y) * width as usize
                            + tile_x as usize
                            + x)
                            * 4;
                        dest[dst..dst + 4].copy_from_slice(&tile[src..src + 4]);
                    }
                }
            }
        }
        self.update_bitmap_handle(
            handle,
            FbBitmap {
                width,
                height,
                rgba: Arc::new(dest),
            },
        );
        true
    }
}

/// Apply one display-object/BitmapData filter to a whole premultiplied
/// RGBA buffer. Only Blur and ColorMatrix are implemented on the 3DS
/// (see `offscreen` module docs for the policy); anything else returns
/// None so the caller can count/log it and keep the unfiltered image,
/// which is what the player showed before offscreen support existed.
fn apply_filter_rgba(
    pixels: &[u8],
    width: u32,
    height: u32,
    filter: &Filter,
) -> Option<Vec<u8>> {
    match filter {
        Filter::BlurFilter(blur) => crate::offscreen::blur_rgba(
            pixels,
            width,
            height,
            blur.blur_x.to_f32(),
            blur.blur_y.to_f32(),
            blur.num_passes(),
        ),
        Filter::ColorMatrixFilter(matrix) => {
            let mut pixels = crate::offscreen::try_clone(pixels)?;
            crate::offscreen::apply_color_matrix(&mut pixels, &matrix.matrix);
            Some(pixels)
        }
        _ => None,
    }
}

impl Drop for FramebufferRenderer {
    fn drop(&mut self) {
        if self.gpu {
            unsafe {
                ruffle_gpu_exit();
            }
        }
    }
}

fn gpu_texture(
    renderer: &FramebufferRenderer,
    handle: &BitmapHandle,
    cx: &swf::ColorTransform,
    smooth: bool,
    repeat: bool,
) -> Option<(u32, u32, f32, f32)> {
    let handle_id = (handle.0.as_ref() as &dyn std::any::Any)
        .downcast_ref::<FbBitmapHandle>()?
        ._id;
    let bitmap = renderer.bitmaps.get(&handle_id)?;
    if bitmap.width == 0 || bitmap.height == 0 || bitmap.width > 1024 || bitmap.height > 1024 {
        return None;
    }
    let mut cache = renderer.gpu_texture_cache.borrow_mut();
    let index = if let Some(index) = cache
        .iter()
        .position(|t| t.handle == handle_id && t.transform == *cx)
    {
        index
    } else {
        if cache.len() >= 128 {
            return None;
        }
        let index = cache.len();
        cache.push(CachedGpuTexture {
            handle: handle_id,
            transform: *cx,
            id: index as u32 + 1,
            dirty: true,
        });
        index
    };
    let texture = &mut cache[index];
    if texture.dirty {
        #[cfg(feature = "pointer-test")]
        crate::rlog!(
            "texture upload: handle={} gpu={} {}x{} color={:?}",
            handle_id,
            texture.id,
            bitmap.width,
            bitmap.height,
            cx
        );
        let converted;
        let pixels = if *cx == swf::ColorTransform::IDENTITY {
            bitmap.rgba.as_slice()
        } else {
            let multiply = cx.mult_rgba_normalized();
            let add = [
                cx.r_add as f32,
                cx.g_add as f32,
                cx.b_add as f32,
                cx.a_add as f32,
            ];
            converted = crate::texture_pixels::transform(&bitmap.rgba, multiply, add);
            &converted
        };
        if !unsafe { ruffle_gpu_texture(texture.id, pixels.as_ptr(), bitmap.width, bitmap.height) }
        {
            return None;
        }
        texture.dirty = false;
    }
    Some((
        texture.id,
        u32::from(smooth) | (u32::from(repeat) << 1),
        1.0,
        1.0,
    ))
}

fn collect_gpu_commands(
    commands: &CommandList,
    parent: &Transform,
    output: &mut Vec<GpuVertex>,
    stats: &mut CommandStats,
    plan: &mut GpuPlan,
    renderer: &FramebufferRenderer,
) -> bool {
    use ruffle_render::commands::{Command, RenderBlendMode};
    for command in &commands.commands {
        match command {
            Command::RenderShape { shape, transform } => {
                stats.render_shape += 1;
                let Some(shape) =
                    (shape.0.as_ref() as &dyn std::any::Any).downcast_ref::<FbShape>()
                else {
                    return false;
                };
                let transform = compose_transform(parent, transform);
                // The affine runs on the PICA200; vertices stay in local space.
                plan.set_transform(matrix_of(&transform.matrix), output.len());
                for draw in &shape.draws {
                    let texture = match &draw.kind {
                        FbDrawKind::Bitmap {
                            matrix,
                            handle,
                            is_smoothed,
                            is_repeating,
                        } => {
                            let Some(handle) = handle else {
                                return false;
                            };
                            let Some((id, flags, u, v)) = gpu_texture(
                                renderer,
                                handle,
                                &transform.color_transform,
                                *is_smoothed,
                                *is_repeating,
                            ) else {
                                stats.bump_unsupported_command("GPU texture unsupported");
                                return false;
                            };
                            if !plan.texture(id, flags, output.len()) {
                                return false;
                            }
                            Some((*matrix, u, v))
                        }
                        _ => {
                            if !plan.texture(0, 0, output.len()) {
                                return false;
                            }
                            if matches!(draw.kind, FbDrawKind::Gradient { .. }) {
                                stats.bump_unsupported_command(
                                    "Gradient(vertex-color approximation)",
                                );
                            }
                            None
                        }
                    };
                    let indices = if plan.writing_mask {
                        &draw.indices[..draw.mask_index_count.min(draw.indices.len())]
                    } else {
                        &draw.indices[..]
                    };
                    if output.len() + indices.len() > crate::gpu_commands::MAX_VERTICES {
                        stats.bump_unsupported_command("GPU vertex limit");
                        return false;
                    }
                    stats.gpu_vertices += indices.len() as u64;
                    let ct = &transform.color_transform;
                    let color_identity = *ct == Default::default();
                    if let Some((matrix, scale_u, scale_v)) = texture {
                        // Bitmap fill on a shape: position is local, UV comes from
                        // the fill's own texture matrix (independent of the
                        // instance transform), so both are frame-stable.
                        for &index in indices {
                            let Some(src) = draw.vertices.get(index as usize) else {
                                return false;
                            };
                            let u = (matrix[0][0] * src.x + matrix[1][0] * src.y + matrix[2][0])
                                * scale_u;
                            let v = 1.0
                                - (matrix[0][1] * src.x + matrix[1][1] * src.y + matrix[2][1])
                                    * scale_v;
                            output.push(GpuVertex {
                                x: src.x,
                                y: src.y,
                                r: 255,
                                g: 255,
                                b: 255,
                                a: 255,
                                u,
                                v,
                            });
                        }
                    } else if indices.len() >= GPU_CACHE_MIN_VERTICES {
                        // Geometry is static in local space even when the object
                        // is animated, so cache it and only rebuild when the
                        // color transform changes.
                        let mut cache = draw.gpu_cache.borrow_mut();
                        let hit = cache.color_transform.as_ref() == Some(ct)
                            && cache.writing_mask == plan.writing_mask
                            && cache.vertices.len() == indices.len();
                        if !hit {
                            cache.vertices.clear();
                            cache.vertices.reserve(indices.len());
                            for &index in indices {
                                let Some(src) = draw.vertices.get(index as usize) else {
                                    return false;
                                };
                                let (r, g, b, a) = if color_identity {
                                    (src.color.r, src.color.g, src.color.b, src.color.a)
                                } else {
                                    let c = apply_color_transform(src.color, ct);
                                    (c.r, c.g, c.b, c.a)
                                };
                                cache.vertices.push(GpuVertex {
                                    x: src.x,
                                    y: src.y,
                                    r,
                                    g,
                                    b,
                                    a,
                                    u: 0.0,
                                    v: 0.0,
                                });
                            }
                            cache.color_transform = Some(*ct);
                            cache.writing_mask = plan.writing_mask;
                        }
                        output.extend_from_slice(&cache.vertices);
                    } else {
                        for &index in indices {
                            let Some(src) = draw.vertices.get(index as usize) else {
                                return false;
                            };
                            let (r, g, b, a) = if color_identity {
                                (src.color.r, src.color.g, src.color.b, src.color.a)
                            } else {
                                let c = apply_color_transform(src.color, ct);
                                (c.r, c.g, c.b, c.a)
                            };
                            output.push(GpuVertex {
                                x: src.x,
                                y: src.y,
                                r,
                                g,
                                b,
                                a,
                                u: 0.0,
                                v: 0.0,
                            });
                        }
                    }
                }
            }
            Command::RenderBitmap {
                bitmap,
                transform,
                smoothing,
                ..
            } => {
                stats.render_bitmap += 1;
                let transform = compose_transform(parent, transform);
                let Some((id, flags, su, sv)) = gpu_texture(
                    renderer,
                    bitmap,
                    &transform.color_transform,
                    *smoothing,
                    false,
                ) else {
                    return false;
                };
                let Some(bmp) = renderer.bitmap_from_handle(bitmap) else {
                    return false;
                };
                if !plan.texture(id, flags, output.len()) {
                    return false;
                }
                plan.set_transform(matrix_of(&transform.matrix), output.len());
                let color = Color::WHITE;
                for (u, v) in [(0., 0.), (1., 0.), (1., 1.), (0., 0.), (1., 1.), (0., 1.)] {
                    let mut vertex: GpuVertex = RasterVertex {
                        x: u * bmp.width as f32,
                        y: v * bmp.height as f32,
                        color,
                    }
                    .into();
                    vertex.u = u * su;
                    vertex.v = 1.0 - v * sv;
                    output.push(vertex);
                }
            }
            Command::DrawRect { color, matrix } => {
                stats.draw_rect += 1;
                if !plan.texture(0, 0, output.len()) {
                    return false;
                }
                let transform = compose_transform(
                    parent,
                    &Transform {
                        matrix: *matrix,
                        ..Default::default()
                    },
                );
                let color = apply_color_transform(*color, &transform.color_transform);
                plan.set_transform(matrix_of(&transform.matrix), output.len());
                for (x, y) in [(0., 0.), (1., 0.), (1., 1.), (0., 0.), (1., 1.), (0., 1.)] {
                    output.push(RasterVertex { x, y, color }.into());
                }
            }
            Command::Blend(nested, _) => {
                stats.blend += 1;
                if !collect_gpu_commands(nested, parent, output, stats, plan, renderer) {
                    return false;
                }
            }
            Command::RenderAlphaMask {
                maskee_commands,
                mask_commands,
            } => {
                stats.alpha_mask += 1;
                if !collect_gpu_commands(mask_commands, parent, output, stats, plan, renderer)
                    || !collect_gpu_commands(maskee_commands, parent, output, stats, plan, renderer)
                {
                    return false;
                }
            }
            Command::DrawLine { .. } | Command::DrawLineRect { .. } => {
                stats.draw_line += 1;
            }
            Command::PushMask => {
                stats.mask_push += 1;
                if !plan.mask(1, output.len()) {
                    return false;
                }
            }
            Command::ActivateMask => {
                stats.mask_activate += 1;
                if !plan.mask(2, output.len()) {
                    return false;
                }
            }
            Command::DeactivateMask => {
                stats.mask_deactivate += 1;
                if !plan.mask(3, output.len()) {
                    return false;
                }
            }
            Command::PopMask => {
                stats.mask_pop += 1;
                if !plan.mask(4, output.len()) {
                    return false;
                }
            }
            _ => {
                stats.bump_unsupported_command("GPU unsupported command");
                return false;
            }
        }
    }
    output.len() <= crate::gpu_commands::MAX_VERTICES
}

impl RenderBackend for FramebufferRenderer {
    fn viewport_dimensions(&self) -> ViewportDimensions {
        self.dimensions
    }

    fn set_viewport_dimensions(&mut self, dimensions: ViewportDimensions) {
        self.dimensions = dimensions;
    }

    fn register_shape(
        &mut self,
        shape: DistilledShape,
        bitmap_source: &dyn BitmapSource,
    ) -> ShapeHandle {
        let mesh = self.tessellator.tessellate_shape(shape, bitmap_source);
        let mut draws = Vec::new();
        for draw in mesh.draws {
            if draw.indices.len() < 3 {
                continue;
            }
            let kind = match draw.draw_type {
                DrawType::Color => FbDrawKind::Color,
                DrawType::Gradient { matrix, gradient } => {
                    let gradient = mesh
                        .gradients
                        .get(gradient)
                        .cloned()
                        .unwrap_or(TessGradient {
                            gradient_type: ruffle_render::shape_utils::GradientType::Linear,
                            repeat_mode: GradientSpread::Pad,
                            focal_point: swf::Fixed8::ZERO,
                            interpolation: GradientInterpolation::Rgb,
                            records: Vec::new(),
                        });
                    FbDrawKind::Gradient { matrix, gradient }
                }
                DrawType::Bitmap(bitmap) => {
                    let handle = bitmap_source.bitmap_handle(bitmap.bitmap_id, self);
                    FbDrawKind::Bitmap {
                        matrix: bitmap.matrix,
                        handle,
                        is_smoothed: bitmap.is_smoothed,
                        is_repeating: bitmap.is_repeating,
                    }
                }
            };
            draws.push(FbDraw {
                kind,
                vertices: draw
                    .vertices
                    .into_iter()
                    .map(|v| FbVertex {
                        x: v.x,
                        y: v.y,
                        color: v.color,
                    })
                    .collect(),
                mask_index_count: draw.mask_index_count as usize,
                indices: draw.indices,
                transformed: RefCell::new(TransformedVertices::default()),
                gpu_cache: RefCell::new(GpuVertexCache::default()),
            });
        }
        ShapeHandle(Arc::new(FbShape { draws }))
    }

    fn render_offscreen(
        &mut self,
        handle: BitmapHandle,
        commands: CommandList,
        _quality: StageQuality,
        bounds: PixelRegion,
    ) -> Option<Box<dyn SyncHandle>> {
        // BitmapData.draw: blend over the existing bitmap contents.
        if !self.render_commands_to_bitmap(&handle, &commands, None) {
            // Summary stats, not frame stats: this runs outside
            // submit_frame, whose start-of-frame reset would drop it.
            self.summary_stats
                .bump_unsupported_command("render_offscreen failed");
            return None;
        }
        let bitmap = self.bitmap_from_handle(&handle)?;
        let mut bounds = bounds;
        bounds.clamp(bitmap.width, bitmap.height);
        if bounds.is_empty() {
            return Some(Box::new(FbSyncHandle {
                pixels: Arc::new(Vec::new()),
                width_bytes: 0,
            }));
        }
        let pixels = crate::offscreen::extract_rgba(
            &bitmap.rgba,
            bitmap.width,
            bitmap.height,
            bounds.x_min,
            bounds.y_min,
            bounds.width(),
            bounds.height(),
        )?;
        Some(Box::new(FbSyncHandle {
            pixels: Arc::new(pixels),
            width_bytes: bounds.width() * 4,
        }))
    }

    fn is_offscreen_supported(&self) -> bool {
        // Cache-as-bitmap (filters, blend modes, opaque background,
        // cacheAsBitmap) renders through `submit_frame` cache entries on
        // the CPU, even when the main frame goes through Citro3D: the
        // resulting bitmap is uploaded as a texture like any other, and
        // `update_bitmap_handle` invalidates the cached GPU texture.
        true
    }

    fn is_filter_supported(&self, filter: &Filter) -> bool {
        matches!(
            filter,
            Filter::BlurFilter(_) | Filter::ColorMatrixFilter(_)
        )
    }

    fn apply_filter(
        &mut self,
        source: BitmapHandle,
        source_point: (u32, u32),
        source_size: (u32, u32),
        destination: BitmapHandle,
        dest_point: (i32, i32),
        filter: Filter,
    ) -> Option<Box<dyn SyncHandle>> {
        // BitmapData.applyFilter. Source is cloned out first, so
        // source == destination is safe.
        let src = self.bitmap_from_handle(&source)?;
        let dst = self.bitmap_from_handle(&destination)?;
        let sx = source_point.0.min(src.width);
        let sy = source_point.1.min(src.height);
        let sw = source_size.0.min(src.width - sx);
        let sh = source_size.1.min(src.height - sy);
        if sw == 0 || sh == 0 {
            return None;
        }
        let region =
            crate::offscreen::extract_rgba(&src.rgba, src.width, src.height, sx, sy, sw, sh)?;
        // Core only calls this for filters `is_filter_supported` accepted,
        // so a None here is an allocation/size failure, not "unsupported".
        let Some(filtered) = apply_filter_rgba(&region, sw, sh, &filter) else {
            self.summary_stats
                .bump_unsupported_command("apply_filter failed");
            return None;
        };
        let Some(mut dest_pixels) = crate::offscreen::try_clone(&dst.rgba) else {
            self.summary_stats
                .bump_unsupported_command("apply_filter failed");
            return None;
        };
        crate::offscreen::blit_rgba(
            &mut dest_pixels,
            dst.width,
            dst.height,
            &filtered,
            sw,
            sh,
            dest_point.0,
            dest_point.1,
        );
        // Core marks the whole destination dirty, so the sync handle
        // carries the whole bitmap, sharing the stored buffer.
        let dest_pixels = Arc::new(dest_pixels);
        self.update_bitmap_handle(
            &destination,
            FbBitmap {
                width: dst.width,
                height: dst.height,
                rgba: Arc::clone(&dest_pixels),
            },
        );
        Some(Box::new(FbSyncHandle {
            pixels: dest_pixels,
            width_bytes: dst.width * 4,
        }))
    }

    fn submit_frame(
        &mut self,
        clear: Color,
        commands: CommandList,
        cache_entries: Vec<BitmapCacheEntry>,
    ) {
        self.frame_stats = CommandStats::default();
        // Cache-as-bitmap entries (children before parents, as core
        // pushes them) must be rendered before the main commands draw
        // them as bitmaps. Unsupported filters keep the unfiltered
        // image and are counted for the summary log (#31).
        for entry in cache_entries {
            if !self.render_commands_to_bitmap(&entry.handle, &entry.commands, Some(entry.clear))
            {
                self.frame_stats
                    .bump_unsupported_command("cache entry render");
                continue;
            }
            for filter in &entry.filters {
                let Some(bitmap) = self.bitmap_from_handle(&entry.handle) else {
                    break;
                };
                match apply_filter_rgba(&bitmap.rgba, bitmap.width, bitmap.height, filter)
                {
                    Some(pixels) => self.update_bitmap_handle(
                        &entry.handle,
                        FbBitmap {
                            width: bitmap.width,
                            height: bitmap.height,
                            rgba: Arc::new(pixels),
                        },
                    ),
                    None => {
                        // Supported filters only fail on allocation;
                        // unsupported ones keep the unfiltered image.
                        let kind = if matches!(
                            filter,
                            Filter::BlurFilter(_) | Filter::ColorMatrixFilter(_)
                        ) {
                            "failed"
                        } else {
                            "unsupported"
                        };
                        let name = format!("filter {} {kind}", filter.name());
                        self.frame_stats.bump_unsupported_command(&name);
                    }
                }
            }
        }
        // The GPU path below replaces frame_stats with its own collect
        // stats; keep the cache entries' unsupported/blend counts (e.g.
        // "filter Glow unsupported") so they reach the summary log.
        let cache_unsupported = std::mem::take(&mut self.frame_stats.unsupported);
        let cache_unsupported_blends =
            std::mem::take(&mut self.frame_stats.unsupported_blends);
        let collect_start = std::time::Instant::now();
        let mut vertices = std::mem::take(&mut self.gpu_vertices);
        vertices.clear();
        let mut gpu_stats = CommandStats::default();
        let mut plan = std::mem::take(&mut self.gpu_plan);
        plan.reset();
        let eligible = self.gpu
            && collect_gpu_commands(
                &commands,
                &Transform::default(),
                &mut vertices,
                &mut gpu_stats,
                &mut plan,
                self,
            )
            && plan.balanced();
        if eligible {
            plan.texture(0, 0, vertices.len());
            if let Some((x, y)) = self.cursor.lock().ok().and_then(|g| *g) {
                // Cursor spans are already in screen space, so draw them with
                // an identity model matrix rather than the last shape's.
                plan.set_transform(crate::gpu_commands::IDENTITY, vertices.len());
                cursor_spans(x, y, |x, y, w, color| {
                    let v = |x, y| RasterVertex { x, y, color }.into();
                    vertices.extend_from_slice(&[
                        v(x, y),
                        v(x + w, y),
                        v(x + w, y + 1.0),
                        v(x, y),
                        v(x + w, y + 1.0),
                        v(x, y + 1.0),
                    ]);
                });
            }
        }
        let collect_ms = collect_start.elapsed().as_secs_f64() * 1000.0;
        let clear_rgba = (clear.r as u32) << 24
            | (clear.g as u32) << 16
            | (clear.b as u32) << 8
            | clear.a as u32;
        let draw_start = std::time::Instant::now();
        let accelerated = eligible
            && plan.finish(vertices.len())
            && unsafe {
                ruffle_gpu_draw(
                    vertices.as_ptr(),
                    vertices.len() as u32,
                    clear_rgba,
                    plan.batches.as_ptr(),
                    plan.batches.len() as u32,
                )
            };
        let draw_ms = draw_start.elapsed().as_secs_f64() * 1000.0;
        self.gpu_plan = plan;
        self.gpu_vertices = vertices;
        if accelerated {
            self.gpu_last_frame = true;
            if !self.gpu_frame_logged {
                crate::rlog!(
                    "renderer: GPU vector frame, {} vertices",
                    self.gpu_vertices.len()
                );
                self.gpu_frame_logged = true;
            }
            self.frame_stats = gpu_stats;
            for (k, v) in &cache_unsupported {
                *self.frame_stats.unsupported.entry(k.clone()).or_insert(0) += v;
            }
            for (k, v) in &cache_unsupported_blends {
                *self
                    .frame_stats
                    .unsupported_blends
                    .entry(k.clone())
                    .or_insert(0) += v;
            }
            self.frame_stats.collect_ms += collect_ms;
            self.frame_stats.gpu_draw_ms += draw_ms;
            self.presents.fetch_add(1, Ordering::Relaxed);
            self.frames_in_window += 1;
            self.merge_stats();
            self.maybe_log_summary();
            return;
        }
        self.frame_stats.collect_ms += collect_ms;
        self.frame_stats.gpu_draw_ms += draw_ms;
        if self.gpu_last_frame {
            crate::rlog!("renderer: GPU-to-software wait begin");
            unsafe {
                ruffle_gpu_sync();
            }
            crate::rlog!("renderer: GPU-to-software wait end");
            self.gpu_last_frame = false;
        }
        if self.gpu && !self.fallback_logged {
            crate::rlog!(
                "renderer: software fallback eligible={} vertices={} batches={} balanced={} reasons={:?}",
                eligible,
                self.gpu_vertices.len(),
                self.gpu_plan.batches.len(),
                self.gpu_plan.balanced(),
                gpu_stats.unsupported
            );
            self.fallback_logged = true;
        }
        let Some(fb) = top_framebuffer() else {
            return;
        };
        unsafe {
            let buf = fb.as_mut_slice();
            clear_framebuffer(fb, buf, clear);
            self.execute_commands(fb, buf, &commands, &Transform::default());
            if let Some((x, y)) = self.cursor.lock().ok().and_then(|g| *g) {
                draw_cursor(fb, buf, x as i32, y as i32);
            }
            let _ = ctru_sys::GSPGPU_FlushDataCache(buf.as_ptr() as *mut _, buf.len() as u32);
            ctru_sys::gfxScreenSwapBuffers(ctru_sys::GFX_TOP, false);
        }
        for (k, v) in &cache_unsupported {
            *self.frame_stats.unsupported.entry(k.clone()).or_insert(0) += v;
        }
        for (k, v) in &cache_unsupported_blends {
            *self
                .frame_stats
                .unsupported_blends
                .entry(k.clone())
                .or_insert(0) += v;
        }
        self.presents.fetch_add(1, Ordering::Relaxed);
        self.frames_in_window += 1;
        self.merge_stats();
        self.maybe_log_summary();
    }

    fn create_empty_texture(
        &mut self,
        width: NonZeroU32,
        height: NonZeroU32,
    ) -> Result<BitmapHandle, Error> {
        let w = width.get();
        let h = height.get();
        if w > 1024 || h > 1024 {
            crate::rlog!("renderer: rejected huge texture {}x{}", w, h);
            return Err(Error::Unimplemented("Texture too large for 3DS".into()));
        }
        let bytes = (w as usize).saturating_mul(h as usize).saturating_mul(4);
        if self.bitmap_bytes.saturating_add(bytes) > MAX_BITMAP_BYTES {
            if !self.bitmap_budget_logged {
                crate::rlog!(
                    "renderer: bitmap budget exceeded ({} + {} > {}), cache-as-bitmap disabled for new bitmaps",
                    self.bitmap_bytes,
                    bytes,
                    MAX_BITMAP_BYTES
                );
                self.bitmap_budget_logged = true;
            }
            return Err(Error::Unimplemented("3DS bitmap budget exceeded".into()));
        }
        let mut rgba = Vec::new();
        if rgba.try_reserve_exact(bytes).is_err() {
            crate::rlog!("renderer: OOM prevented on texture {}x{}", w, h);
            return Err(Error::Unimplemented("Out of 3DS FCRAM".into()));
        }
        rgba.resize(bytes, 0);
        Ok(self.alloc_bitmap(FbBitmap {
            width: w,
            height: h,
            rgba: Arc::new(rgba),
        }))
    }

    fn register_bitmap(&mut self, bitmap: Bitmap<'_>) -> Result<BitmapHandle, Error> {
        let rgba = bitmap.to_rgba();
        let w = rgba.width();
        let h = rgba.height();
        let handle = self.alloc_bitmap(FbBitmap {
            width: w,
            height: h,
            rgba: Arc::new(rgba.data().to_vec()),
        });
        Ok(handle)
    }

    fn update_texture(
        &mut self,
        handle: &BitmapHandle,
        bitmap: Bitmap<'_>,
        region: PixelRegion,
    ) -> Result<(), Error> {
        let Some(mut existing) = self.bitmap_from_handle(handle) else {
            return Err(Error::Unimplemented("Unknown bitmap handle".into()));
        };
        let rgba = bitmap.to_rgba();
        let bw = rgba.width();
        let bh = rgba.height();
        let x0 = region.x_min.max(0) as u32;
        let y0 = region.y_min.max(0) as u32;
        let x1 = (region.x_max as u32).min(bw).min(existing.width);
        let y1 = (region.y_max as u32).min(bh).min(existing.height);
        let src_data = rgba.data();
        let mut data = (*existing.rgba).clone();
        for y in y0..y1 {
            for x in x0..x1 {
                let src = ((y * bw + x) * 4) as usize;
                let dst = ((y * existing.width + x) * 4) as usize;
                data[dst..dst + 4].copy_from_slice(&src_data[src..src + 4]);
            }
        }
        existing.rgba = Arc::new(data);
        self.update_bitmap_handle(handle, existing);
        Ok(())
    }

    fn create_context3d(
        &mut self,
        _profile: Context3DProfile,
    ) -> Result<Box<dyn Context3D>, Error> {
        Err(Error::Unimplemented("createContext3D".into()))
    }

    fn debug_info(&self) -> std::borrow::Cow<'static, str> {
        std::borrow::Cow::Borrowed("3DS Software Framebuffer (CPU, diagnostic)")
    }

    fn name(&self) -> &'static str {
        "3ds-framebuffer"
    }

    fn set_quality(&mut self, _quality: StageQuality) {}

    fn compile_pixelbender_shader(
        &mut self,
        _shader: PixelBenderShader,
    ) -> Result<PixelBenderShaderHandle, Error> {
        Err(Error::Unimplemented("PixelBender".into()))
    }

    fn run_pixelbender_shader(
        &mut self,
        _shader: PixelBenderShaderHandle,
        _arguments: &[PixelBenderShaderArgument<'_>],
        _target: &PixelBenderTarget,
    ) -> Result<PixelBenderOutput, Error> {
        Err(Error::Unimplemented("PixelBender".into()))
    }

    fn resolve_sync_handle(
        &mut self,
        handle: Box<dyn SyncHandle>,
        with_rgba: RgbaBufRead,
    ) -> Result<(), Error> {
        let handle = Box::<dyn std::any::Any>::downcast::<FbSyncHandle>(handle)
            .map_err(|_| Error::Unimplemented("SyncHandle".into()))?;
        with_rgba(&handle.pixels, handle.width_bytes);
        Ok(())
    }
}

impl FramebufferRenderer {
    fn execute_commands(
        &mut self,
        fb_info: TopFb,
        fb: &mut [u8],
        commands: &CommandList,
        parent: &Transform,
    ) {
        for command in &commands.commands {
            match command {
                ruffle_render::commands::Command::DrawRect { color, matrix } => {
                    self.frame_stats.draw_rect += 1;
                    draw_unit_rect(fb_info, fb, *color, matrix, parent);
                }
                ruffle_render::commands::Command::DrawLine { .. } => {
                    self.frame_stats.draw_line += 1;
                    self.frame_stats.bump_unsupported_command("DrawLine");
                }
                ruffle_render::commands::Command::DrawLineRect { .. } => {
                    self.frame_stats.draw_line_rect += 1;
                    self.frame_stats.bump_unsupported_command("DrawLineRect");
                }
                ruffle_render::commands::Command::RenderBitmap {
                    bitmap,
                    transform,
                    smoothing,
                    ..
                } => {
                    self.frame_stats.render_bitmap += 1;
                    let combined = compose_transform(parent, transform);
                    if let Some(bmp) = self.bitmap_from_handle(bitmap) {
                        draw_bitmap(fb_info, fb, &bmp, &combined, *smoothing);
                    } else {
                        self.frame_stats
                            .bump_unsupported_command("RenderBitmap(missing)");
                    }
                }
                ruffle_render::commands::Command::RenderStage3D { .. } => {
                    self.frame_stats.render_stage3d += 1;
                    self.frame_stats.bump_unsupported_command("RenderStage3D");
                }
                ruffle_render::commands::Command::RenderShape { shape, transform } => {
                    self.frame_stats.render_shape += 1;
                    let combined = compose_transform(parent, transform);
                    let downcast = shape.0.clone();
                    if let Some(shape) =
                        (downcast.as_ref() as &dyn std::any::Any).downcast_ref::<FbShape>()
                    {
                        for draw in &shape.draws {
                            if matches!(draw.kind, FbDrawKind::Gradient { .. }) {
                                self.frame_stats.bump_unsupported_command(
                                    "Gradient(vertex-color approximation)",
                                );
                            }
                        }
                        draw_shape(fb_info, fb, shape, &combined, self);
                    } else {
                        self.frame_stats
                            .bump_unsupported_command("RenderShape(downcast)");
                    }
                }
                ruffle_render::commands::Command::RenderAlphaMask {
                    maskee_commands,
                    mask_commands,
                } => {
                    self.frame_stats.alpha_mask += 1;
                    self.frame_stats.bump_unsupported_command("RenderAlphaMask");
                    self.execute_commands(fb_info, fb, mask_commands, parent);
                    self.execute_commands(fb_info, fb, maskee_commands, parent);
                }
                ruffle_render::commands::Command::PushMask => {
                    self.frame_stats.mask_push += 1;
                    mask_push();
                }
                ruffle_render::commands::Command::ActivateMask => {
                    self.frame_stats.mask_activate += 1;
                    mask_activate();
                }
                ruffle_render::commands::Command::DeactivateMask => {
                    self.frame_stats.mask_deactivate += 1;
                    mask_deactivate();
                }
                ruffle_render::commands::Command::PopMask => {
                    self.frame_stats.mask_pop += 1;
                    mask_pop();
                }
                ruffle_render::commands::Command::Blend(commands, blend_mode) => {
                    self.frame_stats.blend += 1;
                    let name = format!("{blend_mode:?}");
                    let is_normal = match blend_mode {
                        ruffle_render::commands::RenderBlendMode::Builtin(b) => {
                            matches!(b, swf::BlendMode::Normal | swf::BlendMode::Layer)
                        }
                        ruffle_render::commands::RenderBlendMode::Shader(_) => false,
                    };
                    if !is_normal {
                        *self.frame_stats.unsupported_blends.entry(name).or_insert(0) += 1;
                    }
                    self.execute_commands(fb_info, fb, commands, parent);
                }
            }
        }
    }

    fn merge_stats(&mut self) {
        let s = &self.frame_stats;
        let d = &mut self.summary_stats;
        d.draw_rect += s.draw_rect;
        d.draw_line += s.draw_line;
        d.draw_line_rect += s.draw_line_rect;
        d.render_bitmap += s.render_bitmap;
        d.render_shape += s.render_shape;
        d.render_stage3d += s.render_stage3d;
        d.alpha_mask += s.alpha_mask;
        d.blend += s.blend;
        d.mask_push += s.mask_push;
        d.mask_activate += s.mask_activate;
        d.mask_deactivate += s.mask_deactivate;
        d.mask_pop += s.mask_pop;
        d.collect_ms += s.collect_ms;
        d.gpu_draw_ms += s.gpu_draw_ms;
        d.gpu_vertices += s.gpu_vertices;
        for (k, v) in &s.unsupported {
            *d.unsupported.entry(k.clone()).or_insert(0) += v;
        }
        for (k, v) in &s.unsupported_blends {
            *d.unsupported_blends.entry(k.clone()).or_insert(0) += v;
        }
    }

    fn maybe_log_summary(&mut self) {
        if self.summary_timer.elapsed().as_secs_f64() < 5.0 {
            return;
        }
        let frames = self.frames_in_window.max(1) as f64;
        let s = &self.summary_stats;
        let unsupported = if s.unsupported.is_empty() {
            "none".to_owned()
        } else {
            let mut items: Vec<_> = s.unsupported.iter().collect();
            items.sort_by_key(|(_, v)| std::cmp::Reverse(**v));
            items
                .into_iter()
                .take(10)
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join(",")
        };
        let blends = if s.unsupported_blends.is_empty() {
            "none".to_owned()
        } else {
            let mut items: Vec<_> = s.unsupported_blends.iter().collect();
            items.sort_by_key(|(_, v)| std::cmp::Reverse(**v));
            items
                .into_iter()
                .take(4)
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join(",")
        };
        crate::rlog!(
            "render cmds/frame: rect {:.1} shape {:.1} bitmap {:.1} alpha_mask {:.1} blend {:.1} mask(p/a/d/p) {:.1}/{:.1}/{:.1}/{:.1} | collect {:.1}ms gpu {:.1}ms verts {:.0}/frame ; unsupported {} ; unsupported_blends {}",
            s.draw_rect as f64 / frames,
            s.render_shape as f64 / frames,
            s.render_bitmap as f64 / frames,
            s.alpha_mask as f64 / frames,
            s.blend as f64 / frames,
            s.mask_push as f64 / frames,
            s.mask_activate as f64 / frames,
            s.mask_deactivate as f64 / frames,
            s.mask_pop as f64 / frames,
            s.collect_ms / frames,
            s.gpu_draw_ms / frames,
            s.gpu_vertices as f64 / frames,
            unsupported,
            blends,
        );
        self.frames_in_window = 0;
        self.summary_stats = CommandStats::default();
        self.summary_timer = std::time::Instant::now();
    }
}

/// Configure the top screen for software BGR8 rendering and return the active
/// framebuffer. The caller owns flush/swap while in game/render mode.
pub fn configure_top_for_software() -> Option<TopFb> {
    unsafe {
        ctru_sys::gfxSetScreenFormat(ctru_sys::GFX_TOP, ctru_sys::GSP_BGR8_OES);
        ctru_sys::gfxSetDoubleBuffering(ctru_sys::GFX_TOP, false);
        // Commit format/buffer config.
        ctru_sys::gfxScreenSwapBuffers(ctru_sys::GFX_TOP, false);
    }
    top_framebuffer()
}

/// Configure the top screen for Console text mode (RGB565, double buffering off).
pub fn configure_top_for_console() -> Option<TopFb> {
    unsafe {
        ctru_sys::gfxSetScreenFormat(ctru_sys::GFX_TOP, ctru_sys::GSP_RGB565_OES);
        ctru_sys::gfxSetDoubleBuffering(ctru_sys::GFX_TOP, false);
        ctru_sys::gfxScreenSwapBuffers(ctru_sys::GFX_TOP, false);
    }
    top_framebuffer()
}

pub fn top_framebuffer() -> Option<TopFb> {
    framebuffer_for_screen(ctru_sys::GFX_TOP)
}

pub fn bottom_framebuffer() -> Option<TopFb> {
    framebuffer_for_screen(ctru_sys::GFX_BOTTOM)
}

pub fn framebuffer_for_screen(screen: ctru_sys::gfxScreen_t) -> Option<TopFb> {
    unsafe {
        let mut width: u16 = 0;
        let mut height: u16 = 0;
        let ptr = ctru_sys::gfxGetFramebuffer(screen, ctru_sys::GFX_LEFT, &mut width, &mut height);
        if ptr.is_null() {
            return None;
        }
        let format = ctru_sys::gfxGetScreenFormat(screen);
        let bpp = match format {
            ctru_sys::GSP_RGBA8_OES => 4,
            ctru_sys::GSP_BGR8_OES => 3,
            ctru_sys::GSP_RGB565_OES | ctru_sys::GSP_RGB5_A1_OES | ctru_sys::GSP_RGBA4_OES => 2,
            _ => 3,
        };
        let width = width as usize;
        let height = height as usize;
        let stride_bytes = width.saturating_mul(bpp);
        Some(TopFb {
            ptr,
            width,
            height,
            stride_bytes,
            bpp,
            format,
        })
    }
}

#[allow(dead_code)]
pub fn present_top_framebuffer() {
    unsafe {
        if let Some(fb) = top_framebuffer() {
            let buf = fb.as_mut_slice();
            let _ = ctru_sys::GSPGPU_FlushDataCache(buf.as_ptr() as *mut _, buf.len() as u32);
        }
        ctru_sys::gfxScreenSwapBuffers(ctru_sys::GFX_TOP, false);
    }
}

/// Draw the diagnostic pattern requested for framebuffer validation.
/// Returns the framebuffer info used, for logging.
pub fn draw_diagnostic_pattern() -> Option<String> {
    let fb = configure_top_for_software()?;
    unsafe {
        let buf = fb.as_mut_slice();
        // Fill black.
        for b in buf.iter_mut() {
            *b = 0;
        }
        let info = format!(
            "fb {}x{} bpp={} stride={} fmt={:?}",
            fb.width, fb.height, fb.bpp, fb.stride_bytes, fb.format
        );

        // Quadrants: top-left red, top-right green, bottom-left blue, bottom-right white.
        for sy in 0..TOP_H {
            for sx in 0..TOP_W {
                let color = match (sx < TOP_W / 2, sy < TOP_H / 2) {
                    (true, true) => Color::from_rgb(0xFF0000, 255), // TL red
                    (false, true) => Color::from_rgb(0x00FF00, 255), // TR green
                    (true, false) => Color::from_rgb(0x0000FF, 255), // BL blue
                    (false, false) => Color::from_rgb(0xFFFFFF, 255), // BR white
                };
                write_screen_pixel(fb, buf, sx, sy, color);
            }
        }

        // Corner markers and asymmetric direction marker.
        fill_screen_rect(fb, buf, 0, 0, 24, 24, Color::from_rgb(0xFFFF00, 255)); // TL yellow
        fill_screen_rect(
            fb,
            buf,
            TOP_W - 24,
            0,
            24,
            24,
            Color::from_rgb(0x00FFFF, 255),
        ); // TR cyan
        fill_screen_rect(
            fb,
            buf,
            0,
            TOP_H - 24,
            24,
            24,
            Color::from_rgb(0xFF00FF, 255),
        ); // BL magenta
        fill_screen_rect(
            fb,
            buf,
            TOP_W - 24,
            TOP_H - 24,
            24,
            24,
            Color::from_rgb(0x808080, 255),
        ); // BR gray

        // Asymmetric arrow-like marker pointing to screen-right and down.
        for i in 0..80 {
            write_screen_pixel(fb, buf, 40 + i, 120, Color::from_rgb(0x000000, 255));
            write_screen_pixel(fb, buf, 40 + i, 121, Color::from_rgb(0x000000, 255));
        }
        for i in 0..50 {
            write_screen_pixel(fb, buf, 60, 100 + i, Color::from_rgb(0x000000, 255));
            write_screen_pixel(fb, buf, 61, 100 + i, Color::from_rgb(0x000000, 255));
        }
        // Arrow head to the right
        for i in 0..12 {
            write_screen_pixel(fb, buf, 120 - i, 120 - i, Color::from_rgb(0x000000, 255));
            write_screen_pixel(fb, buf, 120 - i, 121 + i, Color::from_rgb(0x000000, 255));
        }
        // Down marker near vertical line
        for i in 0..10 {
            write_screen_pixel(fb, buf, 60 - i, 150 - i, Color::from_rgb(0x000000, 255));
            write_screen_pixel(fb, buf, 61 + i, 150 - i, Color::from_rgb(0x000000, 255));
        }

        // Border
        for x in 0..TOP_W {
            write_screen_pixel(fb, buf, x, 0, Color::from_rgb(0x000000, 255));
            write_screen_pixel(fb, buf, x, TOP_H - 1, Color::from_rgb(0x000000, 255));
        }
        for y in 0..TOP_H {
            write_screen_pixel(fb, buf, 0, y, Color::from_rgb(0x000000, 255));
            write_screen_pixel(fb, buf, TOP_W - 1, y, Color::from_rgb(0x000000, 255));
        }

        let _ = ctru_sys::GSPGPU_FlushDataCache(buf.as_ptr() as *mut _, buf.len() as u32);
        ctru_sys::gfxScreenSwapBuffers(ctru_sys::GFX_TOP, false);
        Some(info)
    }
}

fn fill_screen_rect(
    fb: TopFb,
    buf: &mut [u8],
    x: usize,
    y: usize,
    w: usize,
    h: usize,
    color: Color,
) {
    for dy in 0..h {
        for dx in 0..w {
            write_screen_pixel(fb, buf, x + dx, y + dy, color);
        }
    }
}

fn clear_framebuffer(fb: TopFb, buf: &mut [u8], color: Color) {
    match fb.format {
        ctru_sys::GSP_BGR8_OES => {
            let b = color.b;
            let g = color.g;
            let r = color.r;
            for chunk in buf.chunks_exact_mut(3) {
                chunk[0] = b;
                chunk[1] = g;
                chunk[2] = r;
            }
        }
        ctru_sys::GSP_RGB565_OES => {
            let src = rgb565(color.r, color.g, color.b).to_le_bytes();
            for chunk in buf.chunks_exact_mut(2) {
                chunk[0] = src[0];
                chunk[1] = src[1];
            }
        }
        _ => {
            for y in 0..TOP_H {
                for x in 0..TOP_W {
                    write_screen_pixel(fb, buf, x, y, color);
                }
            }
        }
    }
}

#[inline(always)]
fn screen_to_fb_index(fb: TopFb, x: usize, y: usize) -> Option<usize> {
    if x >= TOP_W || y >= TOP_H {
        return None;
    }
    let fb_x = fb.width.checked_sub(1)?.checked_sub(y)?;
    let fb_y = x;
    let idx = fb_y
        .checked_mul(fb.stride_bytes)?
        .checked_add(fb_x.checked_mul(fb.bpp)?)?;
    if idx + fb.bpp <= buf_len_for(fb) {
        Some(idx)
    } else {
        None
    }
}

#[inline(always)]
fn buf_len_for(fb: TopFb) -> usize {
    fb.stride_bytes.saturating_mul(fb.height)
}

struct SwMaskState {
    buf: Vec<u8>,
    depth: u8,
    writing: bool,
    active_bits: u8,
}

impl SwMaskState {
    fn new() -> Self {
        Self {
            buf: vec![0u8; TOP_W * TOP_H],
            depth: 0,
            writing: false,
            active_bits: 0,
        }
    }
}

std::thread_local! {
    static SW_MASK: std::cell::RefCell<SwMaskState> = std::cell::RefCell::new(SwMaskState::new());
}

fn mask_push() {
    SW_MASK.with(|m| {
        let mut s = m.borrow_mut();
        if s.depth < 8 {
            let bit = 1u8 << s.depth;
            for b in s.buf.iter_mut() {
                *b &= !bit;
            }
            s.depth += 1;
            s.writing = true;
        }
    });
}

fn mask_activate() {
    SW_MASK.with(|m| {
        let mut s = m.borrow_mut();
        s.writing = false;
        if s.depth > 0 && s.depth <= 8 {
            s.active_bits |= 1u8 << (s.depth - 1);
        }
    });
}

fn mask_deactivate() {
    SW_MASK.with(|m| {
        let mut s = m.borrow_mut();
        s.writing = false;
        if s.depth > 0 && s.depth <= 8 {
            s.active_bits &= !(1u8 << (s.depth - 1));
        }
    });
}

fn mask_pop() {
    SW_MASK.with(|m| {
        let mut s = m.borrow_mut();
        s.writing = false;
        if s.depth > 0 {
            s.depth -= 1;
            let bit = 1u8 << s.depth;
            s.active_bits &= !bit;
            for b in s.buf.iter_mut() {
                *b &= !bit;
            }
        }
    });
}

/// Clear any mask state before/after an offscreen tile, so a mask left
/// unbalanced by one command list cannot leak into the next tile or frame.
fn mask_reset() {
    SW_MASK.with(|m| {
        let mut s = m.borrow_mut();
        if s.depth == 0 && !s.writing && s.active_bits == 0 {
            return;
        }
        s.depth = 0;
        s.writing = false;
        s.active_bits = 0;
        for b in s.buf.iter_mut() {
            *b = 0;
        }
    });
}

#[inline(always)]
fn write_screen_pixel(fb: TopFb, buf: &mut [u8], x: usize, y: usize, color: Color) {
    if color.a == 0 || x >= TOP_W || y >= TOP_H {
        return;
    }
    let blocked = SW_MASK.with(|m| {
        let mut s = m.borrow_mut();
        if s.writing {
            if s.depth > 0 && s.depth <= 8 {
                let bit = 1u8 << (s.depth - 1);
                s.buf[y * TOP_W + x] |= bit;
            }
            return true;
        }
        if s.active_bits != 0 {
            let v = s.buf[y * TOP_W + x];
            return (v & s.active_bits) != s.active_bits;
        }
        false
    });
    if blocked {
        return;
    }
    let fb_x = fb.width - 1 - y;
    let fb_y = x;
    let idx = fb_y * fb.stride_bytes + fb_x * fb.bpp;
    if idx + fb.bpp > buf.len() {
        return;
    }
    match fb.format {
        ctru_sys::GSP_BGR8_OES => {
            if color.a >= 255 {
                buf[idx] = color.b;
                buf[idx + 1] = color.g;
                buf[idx + 2] = color.r;
            } else {
                let a = color.a as u32;
                let ia = 255 - a;
                buf[idx] = ((color.b as u32 * a + buf[idx] as u32 * ia + 127) / 255) as u8;
                buf[idx + 1] = ((color.g as u32 * a + buf[idx + 1] as u32 * ia + 127) / 255) as u8;
                buf[idx + 2] = ((color.r as u32 * a + buf[idx + 2] as u32 * ia + 127) / 255) as u8;
            }
        }
        ctru_sys::GSP_RGB565_OES => {
            let src = rgb565(color.r, color.g, color.b);
            if color.a >= 255 {
                buf[idx] = (src & 0xFF) as u8;
                buf[idx + 1] = (src >> 8) as u8;
            } else {
                let dst = u16::from(buf[idx]) | (u16::from(buf[idx + 1]) << 8);
                let blended = blend_rgb565(dst, src, color.a);
                buf[idx] = (blended & 0xFF) as u8;
                buf[idx + 1] = (blended >> 8) as u8;
            }
        }
        ctru_sys::GSP_RGBA8_OES => {
            // Offscreen tile (see render_commands_to_bitmap): the buffer
            // holds premultiplied RGBA, so the straight-alpha source
            // color is premultiplied by the same formula the BGR8 arm
            // uses to blend over an opaque destination.
            let a = color.a as u32;
            let ia = 255 - a;
            buf[idx] = ((color.r as u32 * a + buf[idx] as u32 * ia + 127) / 255) as u8;
            buf[idx + 1] =
                ((color.g as u32 * a + buf[idx + 1] as u32 * ia + 127) / 255) as u8;
            buf[idx + 2] =
                ((color.b as u32 * a + buf[idx + 2] as u32 * ia + 127) / 255) as u8;
            buf[idx + 3] = ((a * 255 + buf[idx + 3] as u32 * ia + 127) / 255) as u8;
        }
        _ => {
            if fb.bpp >= 3 {
                buf[idx] = color.b;
                buf[idx + 1] = color.g;
                buf[idx + 2] = color.r;
            }
        }
    }
}

fn rgb565(r: u8, g: u8, b: u8) -> u16 {
    ((u16::from(r) >> 3) << 11) | ((u16::from(g) >> 2) << 5) | (u16::from(b) >> 3)
}

fn blend_rgb565(dst: u16, src: u16, alpha: u8) -> u16 {
    let a = u16::from(alpha);
    let ia = 255 - a;
    let dr = (dst >> 11) & 0x1F;
    let dg = (dst >> 5) & 0x3F;
    let db = dst & 0x1F;
    let sr = (src >> 11) & 0x1F;
    let sg = (src >> 5) & 0x3F;
    let sb = src & 0x1F;
    let r = (sr * a + dr * ia + 127) / 255;
    let g = (sg * a + dg * ia + 127) / 255;
    let b = (sb * a + db * ia + 127) / 255;
    (r << 11) | (g << 5) | b
}

fn transform_point(matrix: &ruffle_render::matrix::Matrix, x: f32, y: f32) -> (f32, f32) {
    (
        matrix.a * x + matrix.c * y + matrix.tx.to_pixels() as f32,
        matrix.b * x + matrix.d * y + matrix.ty.to_pixels() as f32,
    )
}

/// Affine as (a, b, c, d, tx, ty) in viewport pixels, matching the PICA200
/// `model` uniform: `x' = a*x + c*y + tx`, `y' = b*x + d*y + ty`.
fn matrix_of(matrix: &ruffle_render::matrix::Matrix) -> [f32; 6] {
    [
        matrix.a,
        matrix.b,
        matrix.c,
        matrix.d,
        matrix.tx.to_pixels() as f32,
        matrix.ty.to_pixels() as f32,
    ]
}

#[derive(Clone, Copy, Debug)]
struct RasterVertex {
    x: f32,
    y: f32,
    color: Color,
}

fn rasterize_solid_triangle(
    fb: TopFb,
    buf: &mut [u8],
    a: RasterVertex,
    b: RasterVertex,
    c: RasterVertex,
) {
    if a.color.a == 0 {
        return;
    }
    let x0 = (a.x.min(b.x).min(c.x) - 0.5).ceil().max(0.0) as i32;
    let x1 = (a.x.max(b.x).max(c.x) - 0.5).ceil().min(TOP_W as f32) as i32;
    let edges = [(a, b), (b, c), (c, a)].map(|(p, q)| {
        (
            p,
            q,
            if p.x == q.x {
                0.0
            } else {
                (q.y - p.y) / (q.x - p.x)
            },
        )
    });
    for x in x0..x1 {
        let sample_x = x as f32 + 0.5;
        let mut low = f32::INFINITY;
        let mut high = f32::NEG_INFINITY;
        for &(p, q, slope) in &edges {
            // Half-open edges keep shared triangle boundaries from blending twice.
            if sample_x >= p.x.min(q.x) && sample_x < p.x.max(q.x) {
                let y = p.y + (sample_x - p.x) * slope;
                low = low.min(y);
                high = high.max(y);
            }
        }
        let y0 = (low - 0.5).ceil().max(0.0) as i32;
        let y1 = (high - 0.5).ceil().min(TOP_H as f32) as i32;
        if y0 >= y1 {
            continue;
        }
        if fb.format == ctru_sys::GSP_BGR8_OES && a.color.a == 255 {
            // A vertical screen span is contiguous in the rotated framebuffer.
            // Expand a BGR pattern with bulk copies instead of per-pixel stores.
            let start = x as usize * fb.stride_bytes + (fb.width - y1 as usize) * fb.bpp;
            let end = x as usize * fb.stride_bytes + (fb.width - y0 as usize) * fb.bpp;
            let span = &mut buf[start..end];
            span[..3].copy_from_slice(&[a.color.b, a.color.g, a.color.r]);
            let mut filled = 3;
            while filled < span.len() {
                let count = filled.min(span.len() - filled);
                span.copy_within(..count, filled);
                filled += count;
            }
        } else if fb.format == ctru_sys::GSP_BGR8_OES {
            let mut index = x as usize * fb.stride_bytes + (fb.width - 1 - y0 as usize) * fb.bpp;
            let alpha = a.color.a as u32;
            let inverse = 255 - alpha;
            for y in y0..y1 {
                if alpha == 255 {
                    buf[index] = a.color.b;
                    buf[index + 1] = a.color.g;
                    buf[index + 2] = a.color.r;
                } else {
                    buf[index] = ((a.color.b as u32 * alpha + buf[index] as u32 * inverse + 127)
                        / 255) as u8;
                    buf[index + 1] =
                        ((a.color.g as u32 * alpha + buf[index + 1] as u32 * inverse + 127) / 255)
                            as u8;
                    buf[index + 2] =
                        ((a.color.r as u32 * alpha + buf[index + 2] as u32 * inverse + 127) / 255)
                            as u8;
                }
                if y + 1 < y1 {
                    index -= fb.bpp;
                }
            }
        } else {
            for y in y0..y1 {
                write_screen_pixel(fb, buf, x as usize, y as usize, a.color);
            }
        }
    }
}

#[inline(always)]
fn rasterize_triangle(
    fb: TopFb,
    buf: &mut [u8],
    a: RasterVertex,
    b: RasterVertex,
    c: RasterVertex,
) {
    let area = edge(a.x, a.y, b.x, b.y, c.x, c.y);
    if area.abs() < 0.0001 {
        return;
    }
    if a.color == b.color && a.color == c.color {
        rasterize_solid_triangle(fb, buf, a, b, c);
        return;
    }
    let sign = if area > 0.0 { 1.0 } else { -1.0 };

    let x0 = (a.x.min(b.x).min(c.x) - 0.5).ceil().max(0.0) as i32;
    let x1 = (a.x.max(b.x).max(c.x) - 0.5).ceil().min(TOP_W as f32) as i32;
    if x0 >= x1 {
        return;
    }

    let area_inv = 1.0 / (area.abs().max(0.0001));
    let ar = a.color.r as f32;
    let ag = a.color.g as f32;
    let ab = a.color.b as f32;
    let aa = a.color.a as f32;
    let brc = (b.color.r as f32 - ar) * area_inv;
    let bgc = (b.color.g as f32 - ag) * area_inv;
    let bbc = (b.color.b as f32 - ab) * area_inv;
    let bac = (b.color.a as f32 - aa) * area_inv;
    let crc = (c.color.r as f32 - ar) * area_inv;
    let cgc = (c.color.g as f32 - ag) * area_inv;
    let cbc = (c.color.b as f32 - ab) * area_inv;
    let cac = (c.color.a as f32 - aa) * area_inv;

    let dw1_dy = (a.x - c.x) * sign;
    let dw2_dy = (b.x - a.x) * sign;
    let edges = [(a, b), (b, c), (c, a)].map(|(p, q)| {
        (
            p,
            q,
            if p.x == q.x {
                0.0
            } else {
                (q.y - p.y) / (q.x - p.x)
            },
        )
    });

    for x in x0..x1 {
        let px = x as f32 + 0.5;
        let mut low = f32::INFINITY;
        let mut high = f32::NEG_INFINITY;
        for &(p, q, slope) in &edges {
            if px >= p.x.min(q.x) && px < p.x.max(q.x) {
                let y = p.y + (px - p.x) * slope;
                low = low.min(y);
                high = high.max(y);
            }
        }
        let y0 = (low - 0.5).ceil().max(0.0) as i32;
        let y1 = (high - 0.5).ceil().min(TOP_H as f32) as i32;
        if y0 >= y1 {
            continue;
        }
        let py0 = y0 as f32 + 0.5;
        let mut w1 = edge(c.x, c.y, a.x, a.y, px, py0) * sign;
        let mut w2 = edge(a.x, a.y, b.x, b.y, px, py0) * sign;
        for y in y0..y1 {
            let color = Color {
                r: (ar + brc * w1 + crc * w2).clamp(0.0, 255.0) as u8,
                g: (ag + bgc * w1 + cgc * w2).clamp(0.0, 255.0) as u8,
                b: (ab + bbc * w1 + cbc * w2).clamp(0.0, 255.0) as u8,
                a: (aa + bac * w1 + cac * w2).clamp(0.0, 255.0) as u8,
            };
            write_screen_pixel(fb, buf, x as usize, y as usize, color);
            w1 += dw1_dy;
            w2 += dw2_dy;
        }
    }
}

fn edge(ax: f32, ay: f32, bx: f32, by: f32, px: f32, py: f32) -> f32 {
    (bx - ax) * (py - ay) - (by - ay) * (px - ax)
}

fn compose_transform(parent: &Transform, child: &Transform) -> Transform {
    Transform {
        matrix: parent.matrix * child.matrix,
        tz: parent.tz + child.tz,
        color_transform: parent.color_transform * child.color_transform,
        perspective_projection: parent
            .perspective_projection
            .clone()
            .or_else(|| child.perspective_projection.clone()),
    }
}

fn apply_color_transform(color: Color, cx: &swf::ColorTransform) -> Color {
    let mult = |m: swf::Fixed8, base: u8| f32::from(m.to_f32()) * f32::from(base);
    let add = |a: i16| f32::from(a);
    let clamp = |v: f32| v.clamp(0.0, 255.0) as u8;
    Color {
        r: clamp(mult(cx.r_multiply, color.r) + add(cx.r_add)),
        g: clamp(mult(cx.g_multiply, color.g) + add(cx.g_add)),
        b: clamp(mult(cx.b_multiply, color.b) + add(cx.b_add)),
        a: clamp(mult(cx.a_multiply, color.a) + add(cx.a_add)),
    }
}

fn draw_unit_rect(
    fb: TopFb,
    buf: &mut [u8],
    color: Color,
    matrix: &ruffle_render::matrix::Matrix,
    parent: &Transform,
) {
    let combined = parent.matrix * *matrix;
    let color = apply_color_transform(color, &parent.color_transform);
    let tl = transform_point(&combined, 0.0, 0.0);
    let tr = transform_point(&combined, 1.0, 0.0);
    let br = transform_point(&combined, 1.0, 1.0);
    let bl = transform_point(&combined, 0.0, 1.0);
    let v = |p: (f32, f32)| RasterVertex {
        x: p.0,
        y: p.1,
        color,
    };
    rasterize_triangle(fb, buf, v(tl), v(tr), v(br));
    rasterize_triangle(fb, buf, v(tl), v(br), v(bl));
}

fn sample_bitmap(bmp: &FbBitmap, u: f32, v: f32, repeat: bool, smoothed: bool) -> Option<Color> {
    let w = bmp.width as i32;
    let h = bmp.height as i32;
    if w <= 0 || h <= 0 {
        return None;
    }
    let mut x = if repeat { u.rem_euclid(w as f32) } else { u };
    let mut y = if repeat { v.rem_euclid(h as f32) } else { v };
    if !repeat && (x < 0.0 || y < 0.0 || x >= w as f32 || y >= h as f32) {
        return None;
    }
    x = x.clamp(0.0, (w - 1) as f32);
    y = y.clamp(0.0, (h - 1) as f32);

    let sample = |ix: i32, iy: i32| -> [f32; 4] {
        let ix = ix.clamp(0, w - 1) as u32;
        let iy = iy.clamp(0, h - 1) as u32;
        let idx = ((iy * bmp.width + ix) * 4) as usize;
        let p = &bmp.rgba[idx..idx + 4];
        [p[0] as f32, p[1] as f32, p[2] as f32, p[3] as f32]
    };

    let rgba = if false && smoothed {
        let x0 = x.floor() as i32;
        let y0 = y.floor() as i32;
        let x1 = x0 + 1;
        let y1 = y0 + 1;
        let tx = x - x0 as f32;
        let ty = y - y0 as f32;
        let c00 = sample(x0, y0);
        let c10 = sample(x1, y0);
        let c01 = sample(x0, y1);
        let c11 = sample(x1, y1);
        let mut out = [0f32; 4];
        for i in 0..4 {
            let top = c00[i] * (1.0 - tx) + c10[i] * tx;
            let bot = c01[i] * (1.0 - tx) + c11[i] * tx;
            out[i] = top * (1.0 - ty) + bot * ty;
        }
        out
    } else {
        sample(x.round() as i32, y.round() as i32)
    };

    Some(Color {
        r: rgba[0].clamp(0.0, 255.0) as u8,
        g: rgba[1].clamp(0.0, 255.0) as u8,
        b: rgba[2].clamp(0.0, 255.0) as u8,
        a: rgba[3].clamp(0.0, 255.0) as u8,
    })
}

fn draw_bitmap(fb: TopFb, buf: &mut [u8], bmp: &FbBitmap, transform: &Transform, smoothed: bool) {
    let m = &transform.matrix;
    let det = m.a * m.d - m.b * m.c;
    if det.abs() < 0.000001 {
        return;
    }
    let inv_a = m.d / det;
    let inv_b = -m.b / det;
    let inv_c = -m.c / det;
    let inv_d = m.a / det;
    let tx = m.tx.to_pixels() as f32;
    let ty = m.ty.to_pixels() as f32;

    let corners = [
        (0.0f32, 0.0f32),
        (bmp.width as f32, 0.0),
        (bmp.width as f32, bmp.height as f32),
        (0.0, bmp.height as f32),
    ];
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for (x, y) in corners {
        let sx = m.a * x + m.c * y + tx;
        let sy = m.b * x + m.d * y + ty;
        min_x = min_x.min(sx);
        min_y = min_y.min(sy);
        max_x = max_x.max(sx);
        max_y = max_y.max(sy);
    }
    let x0 = min_x.floor().max(0.0) as usize;
    let x1 = max_x.ceil().min(TOP_W as f32 - 1.0) as usize;
    let y0 = min_y.floor().max(0.0) as usize;
    let y1 = max_y.ceil().min(TOP_H as f32 - 1.0) as usize;

    for py in y0..=y1 {
        for px in x0..=x1 {
            let sx = px as f32 + 0.5 - tx;
            let sy = py as f32 + 0.5 - ty;
            let u = inv_a * sx + inv_c * sy;
            let v = inv_b * sx + inv_d * sy;
            if let Some(color) = sample_bitmap(bmp, u, v, false, smoothed) {
                // Bitmap pixels are premultiplied; an offscreen tile
                // re-premultiplies in write_screen_pixel, so recover the
                // straight color first or alpha would apply twice.
                let color = if fb.format == ctru_sys::GSP_RGBA8_OES
                    && color.a > 0
                    && color.a < 255
                {
                    let un = |c: u8| ((u32::from(c) * 255) / u32::from(color.a)).min(255) as u8;
                    Color {
                        r: un(color.r),
                        g: un(color.g),
                        b: un(color.b),
                        a: color.a,
                    }
                } else {
                    color
                };
                let color = apply_color_transform(color, &transform.color_transform);
                write_screen_pixel(fb, buf, px, py, color);
            }
        }
    }
}

fn draw_shape(
    fb: TopFb,
    buf: &mut [u8],
    shape: &FbShape,
    transform: &Transform,
    _renderer: &FramebufferRenderer,
) {
    let cx = &transform.color_transform;
    for draw in &shape.draws {
        match &draw.kind {
            FbDrawKind::Color | FbDrawKind::Gradient { .. } => {
                let mut cached = draw.transformed.borrow_mut();
                if cached.transform.as_ref() != Some(transform) {
                    cached.vertices.clear();
                    cached.vertices.extend(draw.vertices.iter().map(|v| {
                        let (x, y) = transform_point(&transform.matrix, v.x, v.y);
                        RasterVertex {
                            x,
                            y,
                            color: apply_color_transform(v.color, cx),
                        }
                    }));
                    cached.transform = Some(transform.clone());
                }
                for tri in draw.indices.chunks_exact(3) {
                    if let (Some(a), Some(b), Some(c)) = (
                        cached.vertices.get(tri[0] as usize),
                        cached.vertices.get(tri[1] as usize),
                        cached.vertices.get(tri[2] as usize),
                    ) {
                        rasterize_triangle(fb, buf, *a, *b, *c);
                    }
                }
            }
            FbDrawKind::Bitmap {
                handle,
                is_smoothed,
                ..
            } => {
                let Some(handle) = handle else {
                    continue;
                };
                let Some(bmp) = _renderer.bitmap_from_handle(handle) else {
                    continue;
                };
                draw_bitmap(fb, buf, &bmp, transform, *is_smoothed);
            }
        }
    }
}

// Both render paths use exactly the same outlined arrow and tip hotspot.
fn cursor_spans(x: f32, y: f32, mut draw: impl FnMut(f32, f32, f32, Color)) {
    const ROWS: [&[u8]; 18] = [
        b"X           ",
        b"XX          ",
        b"XOX         ",
        b"XOOX        ",
        b"XOOOX       ",
        b"XOOOOX      ",
        b"XOOOOOX     ",
        b"XOOOOOOX    ",
        b"XOOOOOOOX   ",
        b"XOOOOOOOOX  ",
        b"XOOOOOOOOOX ",
        b"XOOOOOXXXXXX",
        b"XOOXOOX     ",
        b"XOX XOOX    ",
        b"XX  XOOX    ",
        b"X    XOOX   ",
        b"     XOOX   ",
        b"      XX    ",
    ];
    for (row, bytes) in ROWS.into_iter().enumerate() {
        let mut start = 0;
        while start < bytes.len() {
            let value = bytes[start];
            let mut end = start + 1;
            while end < bytes.len() && bytes[end] == value {
                end += 1;
            }
            if value != b' ' {
                let color = if value == b'X' {
                    Color {
                        r: 0,
                        g: 0,
                        b: 0,
                        a: 255,
                    }
                } else {
                    Color {
                        r: 255,
                        g: 230,
                        b: 0,
                        a: 255,
                    }
                };
                draw(
                    x.round() + start as f32,
                    y.round() + row as f32,
                    (end - start) as f32,
                    color,
                );
            }
            start = end;
        }
    }
}

fn draw_cursor(fb: TopFb, buf: &mut [u8], x: i32, y: i32) {
    cursor_spans(x as f32, y as f32, |x, y, w, color| {
        for dx in 0..w as i32 {
            let px = x as i32 + dx;
            let py = y as i32;
            if px >= 0 && py >= 0 {
                write_screen_pixel(fb, buf, px as usize, py as usize, color);
            }
        }
    });
}

/// Explicit developer capture of the emulated device framebuffer, at native size.
pub fn capture_ppm(screen: ctru_sys::gfxScreen_t, path: &str) -> std::io::Result<()> {
    use std::io::Write;
    let fb = framebuffer_for_screen(screen)
        .ok_or_else(|| std::io::Error::other("framebuffer unavailable"))?;
    if fb.format != ctru_sys::GSP_BGR8_OES && fb.format != ctru_sys::GSP_RGB565_OES {
        return Err(std::io::Error::other("capture format unsupported"));
    }
    let mut image = format!("P6\n{} {}\n255\n", fb.height, fb.width).into_bytes();
    let buf = unsafe { std::slice::from_raw_parts(fb.ptr, fb.stride_bytes * fb.height) };
    for y in 0..fb.width {
        for x in 0..fb.height {
            let index = x * fb.stride_bytes + (fb.width - 1 - y) * fb.bpp;
            if fb.bpp == 3 {
                image.extend_from_slice(&[buf[index + 2], buf[index + 1], buf[index]]);
            } else {
                let pixel = u16::from_le_bytes([buf[index], buf[index + 1]]);
                image.extend_from_slice(&[
                    (((pixel >> 11) & 31) * 255 / 31) as u8,
                    (((pixel >> 5) & 63) * 255 / 63) as u8,
                    ((pixel & 31) * 255 / 31) as u8,
                ]);
            }
        }
    }
    std::fs::File::create(path)?.write_all(&image)
}
