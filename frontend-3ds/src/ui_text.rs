use ab_glyph::{Font, FontRef, Glyph, PxScale, ScaleFont, point};
use std::sync::OnceLock;

/// Embedded UI font (Noto Sans KR Regular, 6,192,764 bytes).
///
/// This is the single copy of the font in the binary: the launcher UI reads it
/// through [`font`] and `app.rs` registers the same `&'static [u8]` as the
/// Ruffle device font, so device-font support adds no second 6 MB copy and no
/// heap copy of the font file itself.
pub const FONT_BYTES: &[u8] = include_bytes!("../assets/NotoSansKR-Regular.ttf");

static FONT: OnceLock<FontRef<'static>> = OnceLock::new();

fn font() -> &'static FontRef<'static> {
    FONT.get_or_init(|| FontRef::try_from_slice(FONT_BYTES).expect("embedded font"))
}

pub struct FbTarget<'a> {
    pub buf: &'a mut [u8],
    pub width: usize,
    pub height: usize,
    pub stride: usize,
    pub bpp: usize,
    pub format: ctru_sys::GSPGPU_FramebufferFormat,
}

impl<'a> FbTarget<'a> {
    #[inline]
    pub fn put_pixel(&mut self, x: usize, y: usize, r: u8, g: u8, b: u8, a: u8) {
        let screen_w = self.height; // rotated
        let screen_h = self.width;
        if x >= screen_w || y >= screen_h || a == 0 {
            return;
        }
        // 3DS screen rotated layout: fb_x=fb_width-1-y, fb_y=x
        let fb_w = self.width;
        let fb_h = self.height;
        let fb_x = fb_w - 1 - y;
        let fb_y = x;
        if fb_x >= fb_w || fb_y >= fb_h {
            return;
        }
        let idx = fb_y * self.stride + fb_x * self.bpp;
        if idx + self.bpp > self.buf.len() {
            return;
        }
        match self.format {
            ctru_sys::GSP_BGR8_OES => {
                if a >= 255 {
                    self.buf[idx] = b;
                    self.buf[idx + 1] = g;
                    self.buf[idx + 2] = r;
                } else {
                    let af = a as f32 / 255.0;
                    let ia = 1.0 - af;
                    self.buf[idx] = (b as f32 * af + self.buf[idx] as f32 * ia) as u8;
                    self.buf[idx + 1] = (g as f32 * af + self.buf[idx + 1] as f32 * ia) as u8;
                    self.buf[idx + 2] = (r as f32 * af + self.buf[idx + 2] as f32 * ia) as u8;
                }
            }
            ctru_sys::GSP_RGB565_OES => {
                let src = ((r as u16 >> 3) << 11) | ((g as u16 >> 2) << 5) | (b as u16 >> 3);
                if a >= 255 {
                    self.buf[idx] = (src & 0xFF) as u8;
                    self.buf[idx + 1] = (src >> 8) as u8;
                } else {
                    let dst = self.buf[idx] as u16 | ((self.buf[idx + 1] as u16) << 8);
                    let a16 = a as u16;
                    let ia = 255 - a16;
                    let dr = (dst >> 11) & 0x1F;
                    let dg = (dst >> 5) & 0x3F;
                    let db = dst & 0x1F;
                    let sr = (src >> 11) & 0x1F;
                    let sg = (src >> 5) & 0x3F;
                    let sb = src & 0x1F;
                    let rr = (sr * a16 + dr * ia + 127) / 255;
                    let gg = (sg * a16 + dg * ia + 127) / 255;
                    let bb = (sb * a16 + db * ia + 127) / 255;
                    let out = (rr << 11) | (gg << 5) | bb;
                    self.buf[idx] = (out & 0xFF) as u8;
                    self.buf[idx + 1] = (out >> 8) as u8;
                }
            }
            _ => {
                if self.bpp >= 3 {
                    self.buf[idx] = b;
                    self.buf[idx + 1] = g;
                    self.buf[idx + 2] = r;
                }
            }
        }
    }

    pub fn fill_rect(&mut self, x: usize, y: usize, w: usize, h: usize, r: u8, g: u8, b: u8) {
        let sw = self.height;
        let sh = self.width;
        for yy in y..(y + h).min(sh) {
            for xx in x..(x + w).min(sw) {
                self.put_pixel(xx, yy, r, g, b, 255);
            }
        }
    }

    pub fn clear(&mut self, r: u8, g: u8, b: u8) {
        let sw = self.height;
        let sh = self.width;
        for y in 0..sh {
            for x in 0..sw {
                self.put_pixel(x, y, r, g, b, 255);
            }
        }
    }
}

pub fn draw_text(
    fb: &mut FbTarget<'_>,
    x: f32,
    y: f32,
    size: f32,
    text: &str,
    color: (u8, u8, u8),
) {
    let font = font();
    let scale = PxScale::from(size);
    let scaled = font.as_scaled(scale);
    let mut caret = point(x.round(), y.round() + scaled.ascent());
    let mut last: Option<Glyph> = None;
    for ch in text.chars() {
        if ch == '\n' {
            caret.x = x.round();
            caret.y += scaled.height().ceil() + scaled.line_gap().ceil();
            last = None;
            continue;
        }
        let mut glyph = scaled.scaled_glyph(ch);
        if let Some(prev) = last.take() {
            caret.x += scaled.kern(prev.id, glyph.id);
        }
        glyph.position = point(caret.x.round(), caret.y.round());
        let adv = scaled.h_advance(glyph.id);
        if let Some(outlined) = font.outline_glyph(glyph) {
            let bounds = outlined.px_bounds();
            outlined.draw(|gx, gy, v| {
                let px = gx as i32 + bounds.min.x.floor() as i32;
                let py = gy as i32 + bounds.min.y.floor() as i32;
                if px >= 0 && py >= 0 {
                    let a = (v * 255.0) as u8;
                    if a > 0 {
                        fb.put_pixel(px as usize, py as usize, color.0, color.1, color.2, a);
                    }
                }
            });
        }
        caret.x += adv;
        last = Some(scaled.scaled_glyph(ch));
    }
}

pub fn text_width(size: f32, text: &str) -> f32 {
    let font = font();
    let scale = PxScale::from(size);
    let scaled = font.as_scaled(scale);
    let mut w = 0.0f32;
    let mut last = None;
    for ch in text.chars() {
        let id = scaled.glyph_id(ch);
        if let Some(prev) = last {
            w += scaled.kern(prev, id);
        }
        w += scaled.h_advance(id);
        last = Some(id);
    }
    w
}

pub fn ellipsize_to_width(text: &str, size: f32, max_w: f32) -> String {
    if text_width(size, text) <= max_w {
        return text.to_owned();
    }
    let ell = "…";
    let ell_w = text_width(size, ell);
    if max_w <= ell_w {
        return ell.to_owned();
    }
    let mut out = String::new();
    let mut w = 0.0f32;
    let font = font();
    let scale = PxScale::from(size);
    let scaled = font.as_scaled(scale);
    let mut last = None;
    for ch in text.chars() {
        let id = scaled.glyph_id(ch);
        let mut cw = scaled.h_advance(id);
        if let Some(prev) = last {
            cw += scaled.kern(prev, id);
        }
        if w + cw + ell_w > max_w {
            break;
        }
        out.push(ch);
        w += cw;
        last = Some(id);
    }
    out.push_str(ell);
    out
}

pub fn draw_text_ellipsis(
    fb: &mut FbTarget<'_>,
    x: f32,
    y: f32,
    size: f32,
    text: &str,
    color: (u8, u8, u8),
    max_w: f32,
) {
    let t = ellipsize_to_width(text, size, max_w);
    draw_text(fb, x, y, size, &t, color);
}
