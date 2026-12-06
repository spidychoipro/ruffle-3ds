//! CPU preparation happens once per bitmap/color-transform variant, not per frame.
pub fn transform(pixels: &[u8], multiply: [f32; 4], add: [f32; 4]) -> Vec<u8> {
    let mut result = Vec::with_capacity(pixels.len());
    for pixel in pixels.chunks_exact(4) {
        for channel in 0..4 {
            result.push(
                (pixel[channel] as f32 * multiply[channel] + add[channel]).clamp(0.0, 255.0) as u8,
            );
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn identity_preserves_rgba() {
        let pixels = [0, 127, 255, 0, 12, 34, 56, 255];
        assert_eq!(transform(&pixels, [1.; 4], [0.; 4]), pixels);
    }
    #[test]
    fn additive_tint_and_alpha_match_the_game_shadow_transform() {
        assert_eq!(
            transform(
                &[255, 255, 255, 255],
                [0.33984375, 0.33984375, 0.33984375, 0.41796875],
                [100., 45., 126., 0.]
            ),
            [186, 131, 212, 106]
        );
    }
    #[test]
    fn brightening_and_negative_additions_saturate_at_channel_limits() {
        assert_eq!(
            transform(&[200, 10, 255, 0], [2., 1., 0.5, 1.], [0., -50., 10., 0.]),
            [255, 0, 137, 0]
        );
    }
}
