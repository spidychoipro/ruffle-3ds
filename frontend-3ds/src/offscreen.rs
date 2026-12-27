//! Pure CPU helpers for the 3DS offscreen bitmap cache and filters.
//!
//! This module deliberately has no `ctru`/horizon dependencies so it can be
//! unit-tested on a host (`cargo test -p ruffle_3ds offscreen`), unlike the
//! rest of the frontend. All pixel buffers are premultiplied RGBA, matching
//! `ruffle_render::bitmap::BitmapFormat::Rgba` and the desktop (wgpu)
//! backend's filter inputs/outputs.
//!
//! Filter policy for the 3DS (issue #31): Blur and ColorMatrix are
//! implemented here. Glow/DropShadow/Bevel are blur+colorize+composite and
//! can be built on top of [`blur_rgba`] later; Convolution, DisplacementMap,
//! GradientGlow/GradientBevel and Shader filters are unsupported and must be
//! reported by the caller instead of silently approximated.

/// Maximum blur passes actually executed. Flash quality settings use 1-3
/// passes; the SWF flag field can encode up to 15, but each extra pass is a
/// full-image sweep on a 268MHz CPU, so higher counts are clamped and the
/// result is a documented approximation.
pub const MAX_BLUR_PASSES: u8 = 3;

fn checked_len(width: u32, height: u32) -> Option<usize> {
    (width as usize)
        .checked_mul(height as usize)?
        .checked_mul(4)
}

fn try_vec(len: usize) -> Option<Vec<u8>> {
    let mut buf = Vec::new();
    buf.try_reserve_exact(len).ok()?;
    buf.resize(len, 0);
    Some(buf)
}

/// Fallible clone for bitmap-sized buffers. `clone()`/`to_vec()` abort the
/// process on allocation failure, which on the 3DS memory budget turns a
/// too-large cache bitmap into a crash instead of a skipped filter/draw.
pub fn try_clone(pixels: &[u8]) -> Option<Vec<u8>> {
    let mut buf = Vec::new();
    buf.try_reserve_exact(pixels.len()).ok()?;
    buf.extend_from_slice(pixels);
    Some(buf)
}

/// Box-blur radius for a Flash blur size. `blur_x`/`blur_y` are the full
/// kernel width in pixels (the wgpu backend uses `full_size = blur`, capped
/// at 255, with `radius = (full_size - 1) / 2`); a size of 1 or less is a
/// no-op. The fractional kernel of the desktop shader is approximated by
/// rounding to the nearest integer radius.
fn blur_radius(size: f32) -> i32 {
    if !size.is_finite() || size <= 1.0 {
        return 0;
    }
    ((size.min(255.0) - 1.0) / 2.0).round() as i32
}

/// One separable box-blur sweep. `horizontal` selects the axis; edges clamp
/// to the nearest pixel, matching the desktop backend's clamped sampler.
/// Sliding-window sums keep this O(width * height) for any radius, which
/// matters when a filter asks for a 255px kernel on the old 3DS.
fn blur_axis(src: &[u8], dst: &mut [u8], width: usize, height: usize, radius: i32, horizontal: bool) {
    if radius <= 0 {
        dst.copy_from_slice(src);
        return;
    }
    let (lines, line_len, line_stride, step) = if horizontal {
        (height, width, width * 4, 4usize)
    } else {
        (width, height, 4usize, width * 4)
    };
    let window = (2 * radius + 1) as u32;
    let half = window / 2;
    for line in 0..lines {
        let base = line * line_stride;
        let pixel = |pos: i32| -> usize {
            base + (pos.clamp(0, line_len as i32 - 1) as usize) * step
        };
        let mut sums = [0u32; 4];
        for offset in -radius..=radius {
            let idx = pixel(offset);
            for (channel, sum) in sums.iter_mut().enumerate() {
                *sum += u32::from(src[idx + channel]);
            }
        }
        for pos in 0..line_len as i32 {
            let idx = base + (pos as usize) * step;
            for (channel, sum) in sums.iter().enumerate() {
                dst[idx + channel] = ((sum + half) / window) as u8;
            }
            let remove = pixel(pos - radius);
            let add = pixel(pos + radius + 1);
            for (channel, sum) in sums.iter_mut().enumerate() {
                *sum = *sum - u32::from(src[remove + channel]) + u32::from(src[add + channel]);
            }
        }
    }
}

/// Separable box blur over a premultiplied RGBA buffer, `passes` times
/// (clamped to [`MAX_BLUR_PASSES`]). Returns `None` on size mismatch or
/// allocation failure so the caller can leave the image unfiltered instead
/// of aborting on the 3DS memory budget.
pub fn blur_rgba(
    pixels: &[u8],
    width: u32,
    height: u32,
    blur_x: f32,
    blur_y: f32,
    passes: u8,
) -> Option<Vec<u8>> {
    let len = checked_len(width, height)?;
    if pixels.len() != len || width == 0 || height == 0 {
        return None;
    }
    let radius_x = blur_radius(blur_x);
    let radius_y = blur_radius(blur_y);
    let passes = passes.min(MAX_BLUR_PASSES);
    if passes == 0 || (radius_x == 0 && radius_y == 0) {
        return try_clone(pixels);
    }
    let (width, height) = (width as usize, height as usize);
    let mut current = try_clone(pixels)?;
    let mut next = try_vec(len)?;
    for _ in 0..passes {
        blur_axis(&current, &mut next, width, height, radius_x, true);
        blur_axis(&next, &mut current, width, height, radius_y, false);
    }
    Some(current)
}

/// Apply a Flash ColorMatrixFilter in place. The 20 values are a 4x5
/// row-major matrix over straight (un-premultiplied) RGBA in 0..=1, with
/// the fifth column an offset in 0..=255, exactly as the desktop
/// `color_matrix.wgsl` shader computes it. Fully transparent pixels have
/// no recoverable color and are treated as black with alpha 0.
pub fn apply_color_matrix(pixels: &mut [u8], matrix: &[f32; 20]) {
    for pixel in pixels.chunks_exact_mut(4) {
        let alpha = f32::from(pixel[3]) / 255.0;
        let straight = if alpha > 0.0 {
            [
                (f32::from(pixel[0]) / 255.0 / alpha).min(1.0),
                (f32::from(pixel[1]) / 255.0 / alpha).min(1.0),
                (f32::from(pixel[2]) / 255.0 / alpha).min(1.0),
                alpha,
            ]
        } else {
            [0.0, 0.0, 0.0, 0.0]
        };
        let mut out = [0.0f32; 4];
        for (row, value) in out.iter_mut().enumerate() {
            let m = &matrix[row * 5..row * 5 + 5];
            *value = (m[0] * straight[0]
                + m[1] * straight[1]
                + m[2] * straight[2]
                + m[3] * straight[3]
                + m[4] / 255.0)
                .clamp(0.0, 1.0);
        }
        pixel[0] = (out[0] * out[3] * 255.0).round() as u8;
        pixel[1] = (out[1] * out[3] * 255.0).round() as u8;
        pixel[2] = (out[2] * out[3] * 255.0).round() as u8;
        pixel[3] = (out[3] * 255.0).round() as u8;
    }
}

/// Copy a rectangular region out of a premultiplied RGBA buffer. The region
/// must lie fully inside the source; callers clamp beforehand.
pub fn extract_rgba(
    pixels: &[u8],
    width: u32,
    height: u32,
    x: u32,
    y: u32,
    region_width: u32,
    region_height: u32,
) -> Option<Vec<u8>> {
    if pixels.len() != checked_len(width, height)?
        || x.checked_add(region_width)? > width
        || y.checked_add(region_height)? > height
    {
        return None;
    }
    let mut out = try_vec(checked_len(region_width, region_height)?)?;
    let src_stride = width as usize * 4;
    let dst_stride = region_width as usize * 4;
    for row in 0..region_height as usize {
        let src = (y as usize + row) * src_stride + x as usize * 4;
        let dst = row * dst_stride;
        out[dst..dst + dst_stride].copy_from_slice(&pixels[src..src + dst_stride]);
    }
    Some(out)
}

/// Replace (not blend) a region of `dest` with `src`, clipping at the
/// destination edges. This matches the desktop backend's
/// `copy_texture_to_texture` after `apply_filter`.
pub fn blit_rgba(
    dest: &mut [u8],
    dest_width: u32,
    dest_height: u32,
    src: &[u8],
    src_width: u32,
    src_height: u32,
    dest_x: i32,
    dest_y: i32,
) {
    if dest.len() != checked_len(dest_width, dest_height).unwrap_or(usize::MAX)
        || src.len() != checked_len(src_width, src_height).unwrap_or(usize::MAX)
        || dest_width > i32::MAX as u32
        || dest_height > i32::MAX as u32
        || src_width > i32::MAX as u32
        || src_height > i32::MAX as u32
    {
        return;
    }
    for row in 0..src_height as i32 {
        let dy = dest_y.saturating_add(row);
        if dy < 0 || dy >= dest_height as i32 {
            continue;
        }
        for col in 0..src_width as i32 {
            let dx = dest_x.saturating_add(col);
            if dx < 0 || dx >= dest_width as i32 {
                continue;
            }
            let src_idx = (row as usize * src_width as usize + col as usize) * 4;
            let dst_idx = (dy as usize * dest_width as usize + dx as usize) * 4;
            dest[dst_idx..dst_idx + 4].copy_from_slice(&src[src_idx..src_idx + 4]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blur_of_one_is_identity() {
        let pixels = vec![10, 20, 30, 255, 200, 100, 50, 128];
        assert_eq!(
            blur_rgba(&pixels, 2, 1, 1.0, 1.0, 1).unwrap(),
            pixels
        );
    }

    #[test]
    fn blur_preserves_constant_image_including_edges() {
        let pixels = vec![80, 40, 20, 160].repeat(5 * 4);
        assert_eq!(blur_rgba(&pixels, 5, 4, 9.0, 9.0, 3).unwrap(), pixels);
    }

    #[test]
    fn blur_spreads_a_single_pixel() {
        // 5x1, white center, blur_x = 3 => radius 1, window 3.
        let mut pixels = vec![0u8; 5 * 4];
        pixels[8..12].copy_from_slice(&[255, 255, 255, 255]);
        let blurred = blur_rgba(&pixels, 5, 1, 3.0, 1.0, 1).unwrap();
        let alphas: Vec<u8> = blurred.chunks_exact(4).map(|p| p[3]).collect();
        assert_eq!(alphas, vec![0, 85, 85, 85, 0]);
    }

    #[test]
    fn blur_rejects_mismatched_buffer() {
        assert!(blur_rgba(&[0; 4], 2, 2, 3.0, 3.0, 1).is_none());
    }

    #[test]
    fn color_matrix_identity_preserves_opaque_pixel() {
        let mut pixels = vec![12, 34, 56, 255];
        let identity = [
            1.0, 0.0, 0.0, 0.0, 0.0, //
            0.0, 1.0, 0.0, 0.0, 0.0, //
            0.0, 0.0, 1.0, 0.0, 0.0, //
            0.0, 0.0, 0.0, 1.0, 0.0,
        ];
        apply_color_matrix(&mut pixels, &identity);
        assert_eq!(pixels, vec![12, 34, 56, 255]);
    }

    #[test]
    fn color_matrix_swaps_red_and_blue() {
        let mut pixels = vec![200, 10, 30, 255];
        let swap = [
            0.0, 0.0, 1.0, 0.0, 0.0, //
            0.0, 1.0, 0.0, 0.0, 0.0, //
            1.0, 0.0, 0.0, 0.0, 0.0, //
            0.0, 0.0, 0.0, 1.0, 0.0,
        ];
        apply_color_matrix(&mut pixels, &swap);
        assert_eq!(pixels, vec![30, 10, 200, 255]);
    }

    #[test]
    fn extract_and_blit_clip_at_edges() {
        let src: Vec<u8> = (0..4u8).flat_map(|i| [i, i, i, 255]).collect();
        let region = extract_rgba(&src, 2, 2, 1, 0, 1, 2).unwrap();
        assert_eq!(region, vec![1, 1, 1, 255, 3, 3, 3, 255]);
        let mut dest = vec![0u8; 2 * 2 * 4];
        blit_rgba(&mut dest, 2, 2, &region, 1, 2, 0, 1);
        assert_eq!(&dest[8..12], &[1, 1, 1, 255]);
        assert_eq!(&dest[0..4], &[0, 0, 0, 0]);
        // Negative destination offsets clip instead of wrapping.
        let mut dest = vec![0u8; 2 * 2 * 4];
        blit_rgba(&mut dest, 2, 2, &src, 2, 2, -1, -1);
        assert_eq!(&dest[0..4], &[3, 3, 3, 255]);
        assert_eq!(&dest[4..8], &[0, 0, 0, 0]);
    }
}
