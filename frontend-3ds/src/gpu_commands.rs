//! Ordered draw batches and binary stencil-mask phases for the vector backend.
pub const MAX_VERTICES: usize = 786_432;

/// Identity affine, matching `Matrix::IDENTITY` in viewport pixels.
pub const IDENTITY: [f32; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Batch {
    pub first: u32,
    pub count: u32,
    pub operation: u32,
    /// Affine (a, b, c, d, tx, ty) applied on the GPU to this batch's local
    /// vertices: `x' = a*x + c*y + tx`, `y' = b*x + d*y + ty`.
    pub matrix: [f32; 6],
}

#[derive(Default)]
pub struct Plan {
    pub batches: Vec<Batch>,
    depth: u32,
    texture_state: u32,
    pub writing_mask: bool,
    transform: [f32; 6],
}

impl Plan {
    pub fn reset(&mut self) {
        self.batches.clear();
        self.depth = 0;
        self.texture_state = 0;
        self.writing_mask = false;
        self.transform = IDENTITY;
    }
    /// Switch the per-batch model matrix. Flushes the vertices accumulated
    /// under the previous transform first, so every batch is drawn with the
    /// transform that produced its geometry.
    pub fn set_transform(&mut self, matrix: [f32; 6], vertices: usize) {
        if matrix != self.transform {
            self.flush(vertices);
            self.transform = matrix;
        }
    }
    fn flush(&mut self, vertices: usize) {
        let first = self.batches.last().map_or(0, |b| b.first + b.count);
        let count = vertices as u32 - first;
        if count > 0 {
            self.batches.push(Batch {
                first,
                count,
                operation: 0,
                matrix: self.transform,
            });
        }
    }
    pub fn texture(&mut self, id: u32, flags: u32, vertices: usize) -> bool {
        if id > 0x00ff_ffff {
            return false;
        }
        let state = (id << 8) | ((flags & 3) << 4) | 5;
        if state != self.texture_state {
            self.flush(vertices);
            self.batches.push(Batch {
                first: vertices as u32,
                count: 0,
                operation: state,
                matrix: self.transform,
            });
            self.texture_state = state;
        }
        self.batches.len() <= 1024
    }
    pub fn mask(&mut self, operation: u32, vertices: usize) -> bool {
        self.flush(vertices);
        match operation {
            1 if !self.writing_mask && self.depth < 255 => self.writing_mask = true,
            2 if self.writing_mask => {
                self.depth += 1;
                self.writing_mask = false;
            }
            3 if !self.writing_mask && self.depth > 0 => self.writing_mask = true,
            4 if self.writing_mask && self.depth > 0 => {
                self.depth -= 1;
                self.writing_mask = false;
            }
            _ => return false,
        }
        self.batches.push(Batch {
            first: vertices as u32,
            count: 0,
            operation,
            matrix: self.transform,
        });
        self.batches.len() <= 1024
    }
    pub fn balanced(&self) -> bool {
        self.depth == 0 && !self.writing_mask
    }
    pub fn finish(&mut self, vertices: usize) -> bool {
        if vertices > MAX_VERTICES || !self.balanced() {
            return false;
        }
        self.flush(vertices);
        self.batches.len() <= 1024
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn draw_order_survives_mask_write_draw_erase() {
        let mut p = Plan::default();
        assert!(p.mask(1, 6));
        assert!(p.mask(2, 12));
        assert!(p.mask(3, 18));
        assert!(p.mask(4, 24));
        assert!(p.finish(30));
        assert_eq!(
            p.batches.iter().map(|b| b.operation).collect::<Vec<_>>(),
            vec![0, 1, 0, 2, 0, 3, 0, 4, 0]
        );
        assert_eq!(
            p.batches
                .iter()
                .filter(|b| b.operation == 0)
                .map(|b| (b.first, b.count))
                .collect::<Vec<_>>(),
            vec![(0, 6), (6, 6), (12, 6), (18, 6), (24, 6)]
        );
    }
    #[test]
    fn transform_change_splits_batches_and_carries_matrix() {
        let mut p = Plan::default();
        p.reset();
        let a = [1.0, 0.0, 0.0, 1.0, 10.0, 0.0];
        let b = [1.0, 0.0, 0.0, 1.0, 20.0, 0.0];
        p.set_transform(a, 0);
        p.set_transform(b, 3);
        assert!(p.finish(6));
        let draws = p
            .batches
            .iter()
            .filter(|x| x.operation & 15 == 0)
            .map(|x| (x.first, x.count, x.matrix))
            .collect::<Vec<_>>();
        assert_eq!(draws, vec![(0, 3, a), (3, 3, b)]);
    }
    #[test]
    fn nested_masks_return_to_parent_stencil_level() {
        let mut p = Plan::default();
        for op in [1, 2, 1, 2, 3, 4, 3, 4] {
            assert!(p.mask(op, 0));
        }
        assert!(p.finish(6));
        p.reset();
        assert!(p.finish(3));
        assert_eq!(p.batches.len(), 1);
    }
    #[test]
    fn invalid_unbalanced_and_oversized_frames_are_rejected() {
        let mut p = Plan::default();
        assert!(!p.mask(4, 0));
        p.reset();
        assert!(p.mask(1, 0));
        assert!(!p.finish(6));
        p.reset();
        assert!(!p.finish(MAX_VERTICES + 1));
    }

    #[test]
    fn texture_switch_flushes_only_completed_vertices() {
        let mut p = Plan::default();
        assert!(p.texture(7, 3, 0));
        assert!(p.texture(7, 3, 6));
        assert!(p.texture(0, 0, 12));
        assert!(p.finish(18));
        let draws = p
            .batches
            .iter()
            .filter(|b| b.operation == 0)
            .map(|b| (b.first, b.count))
            .collect::<Vec<_>>();
        assert_eq!(draws, vec![(0, 12), (12, 6)]);
        assert_eq!(
            p.batches.iter().filter(|b| b.operation & 15 == 5).count(),
            2
        );
        assert!(!p.texture(u32::MAX, 0, 18));
    }
}
