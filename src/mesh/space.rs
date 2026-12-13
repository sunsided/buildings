//! Which cells around a zone are filled, for asking about very many of them.

use glam::IVec3;

use super::Face;
use crate::building::Building;
use crate::solids::Opacity;
use crate::units::{IBox, index};

/// The cells within a box, each filled by something opaque or not.
#[derive(Debug)]
pub(super) struct Space {
    /// The cells covered; outside of it nothing is filled but the ground.
    bounds: IBox,
    /// One entry per cell: `x` runs fastest, then `y`.
    filled: Vec<bool>,
}

impl Space {
    /// The cells around `faces`, up to `reach` away from them.
    pub fn around(building: &Building, faces: &[Face], reach: i32) -> Self {
        let boxes = faces.iter().map(|f| {
            let mut bounds = IBox::new([f.plane; 2], [f.plane; 2], [f.plane; 2]);
            for (i, axis) in f.dir.tangents().into_iter().enumerate() {
                bounds.min[axis] = f.rect.min[i];
                bounds.max[axis] = f.rect.max[i];
            }

            bounds
        });
        let all = boxes.reduce(|a, b| a.union(&b));
        let nothing = IBox::new([0; 2], [0; 2], [0; 2]);

        Self::new(building, all.map_or(nothing, |b| b.grown(reach)))
    }

    /// The cells of `bounds` in `building`.
    pub fn new(building: &Building, bounds: IBox) -> Self {
        let size = bounds.size();
        let mut space = Self {
            bounds,
            filled: vec![false; index(size.x) * index(size.y) * index(size.z)],
        };
        let ground = IBox {
            max: bounds.max.with_y(bounds.max.y.min(0)),
            ..bounds
        };
        space.fill(&ground);
        for solid in building.index.touching(&bounds) {
            let solid = &building.solids[solid as usize];
            let part = solid.bounds.intersect(&bounds);
            if let Some(part) = part.filter(|_| solid.material.opacity() == Opacity::Opaque) {
                space.fill(&part);
            }
        }

        space
    }

    /// Fill all cells of `part`, which lies within the bounds.
    fn fill(&mut self, part: &IBox) {
        for z in part.min.z..part.max.z {
            for y in part.min.y..part.max.y {
                let start = self.place(IVec3::new(part.min.x, y, z));
                self.filled[start..start + index(part.size().x)].fill(true);
            }
        }
    }

    /// Where the cell `p`, which lies within the bounds, is stored.
    fn place(&self, p: IVec3) -> usize {
        let size = self.bounds.size();
        let off = p - self.bounds.min;

        index(off.x) + index(size.x) * (index(off.y) + index(size.y) * index(off.z))
    }

    /// Whether the cell `p`, which lies within the bounds, is filled, then every `step`th after it
    /// along `axis`. Going on beyond the bounds gives cells from elsewhere.
    pub fn line(&self, p: IVec3, axis: usize, step: i32) -> impl Iterator<Item = bool> + '_ {
        let size = self.bounds.size();
        let stride = [1, size.x, size.x * size.y][axis] * step;

        self.filled[self.place(p)..]
            .iter()
            .step_by(index(stride))
            .copied()
    }

    /// Like [`Building::is_opaque`], for cells within the bounds.
    pub fn is_opaque(&self, p: IVec3) -> bool {
        p.y < 0 || self.bounds.contains(p) && self.filled[self.place(p)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec::Spec;

    #[test]
    fn agrees_with_the_building() {
        let building = Building::generate(Spec::default());
        let space = Space::new(&building, IBox::new([100, 150], [-4, 60], [-20, 40]));

        for x in 100..150 {
            for y in -4..60 {
                for z in -20..40 {
                    let p = IVec3::new(x, y, z);
                    assert_eq!(space.is_opaque(p), building.is_opaque(p), "{p}");
                }
            }
        }
    }
}
