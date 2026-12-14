//! Which houses stand wholly behind another one.
//!
//! All that a convex body hides from a place is convex as well. So a box is hidden if its corners
//! are, and then there is no gap through which one could see any of it. Several bodies that only
//! hide it together are not noticed.

use glam::{Mat4, Vec3};

use crate::building::Building;
use crate::catalog::Shape;
use crate::units::float;

/// The corners of a box with the lowest and highest coordinates, in metres.
pub(super) type Bounds = [Vec3; 2];

/// The boxes of a block of a house.
#[derive(Copy, Clone, Debug, PartialEq)]
pub(super) struct Outline {
    /// The one around everything that belongs to it.
    pub bounds: Bounds,
    /// One within it that one cannot look past, if there is one.
    pub body: Option<Bounds>,
}

impl Outline {
    /// Those of all blocks of `building`, in the order of [`Building::blocks`].
    pub fn of(building: &Building) -> Vec<Self> {
        let outlines = building.blocks().map(|(_, block)| Self {
            bounds: around(block),
            body: body(block),
        });

        outlines.collect()
    }

    /// The same as [`placed`] for both.
    pub fn placed(self, place: &Mat4) -> Self {
        Self {
            bounds: placed(self.bounds, place),
            body: self.body.map(|body| placed(body, place)),
        }
    }
}

/// The box around everything that belongs to the first block of `building`.
fn around(building: &Building) -> Bounds {
    let solids = building.solids.iter();
    let corners = solids.flat_map(|solid| corners(solid.bounds.corners()));
    let sheets = building.sheets.iter().flat_map(|sheet| sheet.corners);

    enclose(corners.chain(sheets).map(|p| building.bend.to_world(p)))
}

/// The box around all of `outlines`.
pub(super) fn around_all(outlines: &[Outline]) -> Bounds {
    enclose(outlines.iter().flat_map(|outline| outline.bounds))
}

/// A box within the first block of `building` that one cannot look past; `None` if there is no simple
/// one, as one can look through passages and between pillars.
fn body(building: &Building) -> Option<Bounds> {
    /// How far balconies, galleries and joints may reach into the house, in units, by axis.
    const HOLLOW: Vec3 = Vec3::new(8.0, 8.0, 32.0);
    /// How far below the street it goes on, in units: the ground hides things too.
    const BELOW: f32 = 200.0;
    if building.design.shape != Shape::Straight || !building.passages.is_empty() {
        return None;
    }

    let size = [building.length(), building.top(), building.depth()].map(float);
    let low = Vec3::new(HOLLOW.x, -BELOW, HOLLOW.z);
    let high = Vec3::from(size) - HOLLOW;

    Some(enclose([low, high].map(|p| building.bend.to_world(p))))
}

/// `bounds` as seen from where `place` leads to, which may only turn it by quarters.
pub(super) fn placed(bounds: Bounds, place: &Mat4) -> Bounds {
    enclose(bounds.map(|p| place.transform_point3(p)))
}

/// Whether `body` hides all of `target` from `eye`.
pub(super) fn is_behind(target: Bounds, body: Bounds, eye: Vec3) -> bool {
    let [low, high] = body;
    let is_inside = eye.cmpge(low).all() && eye.cmple(high).all();

    !is_inside && corners(target).all(|corner| crosses(eye, corner, body))
}

/// Whether the straight way between two places leads through a box.
fn crosses(from: Vec3, to: Vec3, [low, high]: Bounds) -> bool {
    let way = to - from;
    let [a, b] = [low, high].map(|side| (side - from) / way);
    let enter = a.min(b).max_element();
    let leave = a.max(b).min_element();

    enter <= leave && leave >= 0.0 && enter <= 1.0
}

/// All eight corners of a box.
fn corners([low, high]: Bounds) -> impl Iterator<Item = Vec3> {
    (0..8_u8).map(move |i| {
        let pick = |bit: u8, low: f32, high: f32| if i & bit == 0 { low } else { high };

        Vec3::new(
            pick(1, low.x, high.x),
            pick(2, low.y, high.y),
            pick(4, low.z, high.z),
        )
    })
}

/// The box around all `points`.
fn enclose(points: impl IntoIterator<Item = Vec3>) -> Bounds {
    let nothing = [Vec3::MAX, Vec3::MIN];

    points
        .into_iter()
        .fold(nothing, |[low, high], p| [low.min(p), high.max(p)])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec::{Kind, Spec};

    /// A wall 40 m long and 15 m high, 10 m in front of the eye.
    const WALL: Bounds = [Vec3::new(-20.0, -10.0, 10.0), Vec3::new(20.0, 15.0, 20.0)];
    /// Someone in front of it.
    const EYE: Vec3 = Vec3::new(0.0, 1.7, 0.0);

    /// A house as high as the wall behind it, `aside` from the middle.
    fn house(aside: f32) -> Bounds {
        [
            Vec3::new(aside - 20.0, -0.1, 50.0),
            Vec3::new(aside + 20.0, 15.0, 60.0),
        ]
    }

    #[test]
    fn a_house_is_hidden_only_if_all_of_it_is() {
        assert!(is_behind(house(0.0), WALL, EYE));
        // The wall ends at 20 m, half as far away as the front of what is behind it ends in view.
        assert!(is_behind(house(79.0), WALL, EYE));
        assert!(!is_behind(house(81.0), WALL, EYE));
        let [low, high] = house(0.0);
        assert!(!is_behind([low, high.with_y(200.0)], WALL, EYE));
        assert!(!is_behind(house(0.0), WALL, EYE.with_y(40.0)));
    }

    #[test]
    fn nothing_hides_what_is_before_it_or_around_the_eye() {
        let before = [Vec3::new(-1.0, 0.0, 4.0), Vec3::new(1.0, 2.0, 5.0)];
        assert!(!is_behind(before, WALL, EYE));
        let behind_the_back = house(0.0).map(|p| p * Vec3::new(1.0, 1.0, -1.0));
        assert!(!is_behind(enclose(behind_the_back), WALL, EYE));
        assert!(!is_behind(house(0.0), WALL, Vec3::new(0.0, 1.7, 15.0)));
    }

    /// One could see through the house otherwise.
    #[test]
    fn bodies_are_solid() {
        // With that seed the slab stands on pillars.
        let seeds = Kind::ALL.map(|kind| (kind, 17)).into_iter();
        let houses = seeds.chain([(Kind::HdbSlab, 3)]);
        let houses = houses.map(|(kind, seed)| Building::generate(Spec::usual(kind, seed)));
        let houses: Vec<_> = houses.collect();
        for (_, building) in houses.iter().flat_map(Building::blocks) {
            let kind = building.spec.kind;
            let Some([low, high]) = body(building) else {
                continue;
            };
            let [outer_low, outer_high] = around(building);
            assert!(
                outer_low.x < low.x && outer_high.cmpgt(high).all(),
                "{kind:?}"
            );

            // Somewhere between the facades there is something behind every place of a facade.
            let [length, top, depth] = [building.length(), building.top(), building.depth()];
            for x in (8..length - 8).step_by(7) {
                for y in (0..top - 8).step_by(5) {
                    let is_there = |z| building.is_opaque(glam::IVec3::new(x, y, z));
                    let has_glass = building
                        .openings
                        .iter()
                        .any(|o| !o.end && o.x[0] <= x && x < o.x[1] && o.y[0] <= y && y < o.y[1]);
                    assert!(has_glass || (0..depth).any(is_there), "{kind:?}: {x}, {y}");
                }
            }
        }
    }
}
