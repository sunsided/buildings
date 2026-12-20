//! The integer grid everything is built on.
//!
//! Buildings are made of axis-aligned boxes on a grid of [`PER_METRE`] units per metre, so
//! geometry is exact: no cracks, no epsilon, and the same seed gives the same boxes everywhere.
//! One unit (6.25 cm) is a texel of the low-poly look, two are a voxel. Structural sizes are
//! therefore even numbers of units.
//!
//! Building space is straight: `x` runs along the building, `y` up from the street, `z` from the
//! entrance side (`z = 0`) to the other facade. [`crate::bend`] maps it to the world.

use glam::{IVec3, Vec3};

/// Units per metre.
pub const PER_METRE: i32 = 16;

/// Units per voxel edge.
pub const VOXEL: i32 = 2;

/// `n` units as a float, still in units. Buildings stay far below the 2^24 units where `f32`
/// would lose precision.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "building coordinates stay below 2^24"
)]
pub const fn float(n: i32) -> f32 {
    n as f32
}

/// `n` units in metres.
#[must_use]
pub const fn metres(n: i32) -> f32 {
    float(n) / float(PER_METRE)
}

/// The grid cell holding the coordinate `units`.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "saturates far outside any building"
)]
pub fn cell(units: f32) -> i32 {
    units.floor() as i32
}

/// A non-negative count or offset as an index.
///
/// # Panics
///
/// If `n` is negative, which means a box was inverted.
#[must_use]
pub fn index(n: i32) -> usize {
    usize::try_from(n).expect("grid offsets are never negative")
}

/// An index or length as an id, for the compact tables between stages.
///
/// # Panics
///
/// Beyond `u32::MAX` entries.
#[must_use]
pub fn id(n: usize) -> u32 {
    u32::try_from(n).expect("fewer than 2^32 entries")
}

/// A half-open box of grid cells: `min` inside, `max` outside.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct IBox {
    /// The lowest cell.
    pub min: IVec3,
    /// One past the highest cell.
    pub max: IVec3,
}

impl IBox {
    /// The box from its extent along each axis.
    #[must_use]
    pub const fn new(x: [i32; 2], y: [i32; 2], z: [i32; 2]) -> Self {
        Self {
            min: IVec3::new(x[0], y[0], z[0]),
            max: IVec3::new(x[1], y[1], z[1]),
        }
    }

    /// Edge lengths in units.
    #[must_use]
    pub fn size(&self) -> IVec3 {
        self.max - self.min
    }

    /// Whether the box holds no cell.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.size().min_element() <= 0
    }

    /// Whether the cell `p` is inside.
    #[must_use]
    pub fn contains(&self, p: IVec3) -> bool {
        p.cmpge(self.min).all() && p.cmplt(self.max).all()
    }

    /// The common cells of both boxes, if any.
    #[must_use]
    pub fn intersect(&self, other: &Self) -> Option<Self> {
        let common = Self {
            min: self.min.max(other.min),
            max: self.max.min(other.max),
        };

        (!common.is_empty()).then_some(common)
    }

    /// The smallest box around both.
    #[must_use]
    pub fn union(&self, other: &Self) -> Self {
        Self {
            min: self.min.min(other.min),
            max: self.max.max(other.max),
        }
    }

    /// What is left of the box outside of `hole`: at most six boxes that do not overlap.
    #[must_use]
    pub fn without(self, hole: &Self) -> Vec<Self> {
        let Some(hole) = self.intersect(hole) else {
            return vec![self];
        };

        let mut rest = self;
        let mut pieces = Vec::new();
        for axis in 0..3 {
            let [mut before, mut after] = [rest; 2];
            before.max[axis] = hole.min[axis];
            after.min[axis] = hole.max[axis];
            pieces.extend([before, after].into_iter().filter(|b| !b.is_empty()));
            (rest.min[axis], rest.max[axis]) = (hole.min[axis], hole.max[axis]);
        }

        pieces
    }

    /// The box grown by `by` units on every side.
    #[must_use]
    pub fn grown(&self, by: i32) -> Self {
        Self {
            min: self.min - by,
            max: self.max + by,
        }
    }

    /// The smallest box around this one whose corners lie on the voxel grid.
    #[must_use]
    pub fn to_voxels(&self) -> Self {
        Self {
            min: self.min.div_euclid(IVec3::splat(VOXEL)) * VOXEL,
            max: -(-self.max).div_euclid(IVec3::splat(VOXEL)) * VOXEL,
        }
    }

    /// Both corners in (fractional) units.
    #[must_use]
    pub fn corners(&self) -> [Vec3; 2] {
        [self.min.as_vec3(), self.max.as_vec3()]
    }
}

/// A half-open rectangle of cells in some plane: `min` inside, `max` outside.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Rect {
    /// The lowest cell along both axes.
    pub min: [i32; 2],
    /// One past the highest cell along both axes.
    pub max: [i32; 2],
}

impl Rect {
    /// The common cells of both rectangles, if any.
    #[must_use]
    pub fn intersect(&self, other: &Self) -> Option<Self> {
        let min = [self.min[0].max(other.min[0]), self.min[1].max(other.min[1])];
        let max = [self.max[0].min(other.max[0]), self.max[1].min(other.max[1])];

        (min[0] < max[0] && min[1] < max[1]).then_some(Self { min, max })
    }

    /// Add the parts of this rectangle outside `hole` to `out`: at most four, not overlapping.
    pub fn subtract(&self, hole: &Self, out: &mut Vec<Self>) {
        let Some(hole) = self.intersect(hole) else {
            out.push(*self);
            return;
        };
        let parts = [
            Self {
                min: self.min,
                max: [self.max[0], hole.min[1]],
            },
            Self {
                min: [self.min[0], hole.max[1]],
                max: self.max,
            },
            Self {
                min: [self.min[0], hole.min[1]],
                max: [hole.min[0], hole.max[1]],
            },
            Self {
                min: [hole.max[0], hole.min[1]],
                max: [self.max[0], hole.max[1]],
            },
        ];

        out.extend(
            parts
                .into_iter()
                .filter(|r| r.min[0] < r.max[0] && r.min[1] < r.max[1]),
        );
    }

    /// This rectangle without all `holes`, as rectangles that do not overlap.
    #[must_use]
    pub fn without<'a>(self, holes: impl IntoIterator<Item = &'a Self>) -> Vec<Self> {
        let mut parts = vec![self];
        for hole in holes {
            let mut next = Vec::with_capacity(parts.len() + 3);
            for part in parts {
                part.subtract(hole, &mut next);
            }

            parts = next;
        }

        parts
    }
}

/// One of the six directions a face of a box looks in.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Dir {
    /// Towards lower `x`.
    XNeg,
    /// Towards higher `x`.
    XPos,
    /// Down.
    Down,
    /// Up.
    Up,
    /// Towards lower `z`: out of the entrance facade.
    ZNeg,
    /// Towards higher `z`: out of the other facade.
    ZPos,
}

impl Dir {
    /// All directions.
    pub const ALL: [Self; 6] = [
        Self::XNeg,
        Self::XPos,
        Self::Down,
        Self::Up,
        Self::ZNeg,
        Self::ZPos,
    ];

    /// The axis it runs along: 0 for `x`, 1 for `y`, 2 for `z`.
    #[must_use]
    pub const fn axis(self) -> usize {
        match self {
            Self::XNeg | Self::XPos => 0,
            Self::Down | Self::Up => 1,
            Self::ZNeg | Self::ZPos => 2,
        }
    }

    /// Whether it points to higher coordinates.
    #[must_use]
    pub const fn positive(self) -> bool {
        matches!(self, Self::XPos | Self::Up | Self::ZPos)
    }

    /// The direction along `axis`, 0 to 2, to higher coordinates if `positive`.
    ///
    /// # Panics
    ///
    /// If `axis` is no axis.
    #[must_use]
    pub const fn along(axis: usize, positive: bool) -> Self {
        match (axis, positive) {
            (0, false) => Self::XNeg,
            (0, true) => Self::XPos,
            (1, false) => Self::Down,
            (1, true) => Self::Up,
            (2, false) => Self::ZNeg,
            (2, true) => Self::ZPos,
            _ => panic!("there are three axes"),
        }
    }

    /// The two axes spanning its faces, horizontal first, so walls have `[along, up]`.
    #[must_use]
    pub const fn tangents(self) -> [usize; 2] {
        match self.axis() {
            0 => [2, 1],
            1 => [0, 2],
            _ => [0, 1],
        }
    }

    /// The unit step in this direction.
    #[must_use]
    pub fn step(self) -> IVec3 {
        let mut step = IVec3::ZERO;
        step[self.axis()] = if self.positive() { 1 } else { -1 };
        step
    }

    /// Whether its faces are walls, not floors or ceilings.
    #[must_use]
    pub const fn is_side(self) -> bool {
        self.axis() != 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The number of cells in `r`.
    fn area(r: &Rect) -> i32 {
        (r.max[0] - r.min[0]) * (r.max[1] - r.min[1])
    }

    #[test]
    fn cutting_a_hole_keeps_exactly_the_rest() {
        let wall = Rect {
            min: [0, 0],
            max: [40, 20],
        };
        let hole = Rect {
            min: [10, 5],
            max: [18, 15],
        };
        let parts = wall.without([&hole]);

        assert_eq!(parts.iter().map(area).sum::<i32>(), 40 * 20 - 8 * 10);
        for (i, a) in parts.iter().enumerate() {
            assert_eq!(a.intersect(&hole), None);
            assert!(parts[i + 1..].iter().all(|b| a.intersect(b).is_none()));
        }
    }

    #[test]
    fn voxel_boxes_cover_their_source() {
        let thin = IBox::new([-3, 0], [5, 6], [1, 9]).to_voxels();

        assert_eq!(thin, IBox::new([-4, 0], [4, 6], [0, 10]));
    }
}
