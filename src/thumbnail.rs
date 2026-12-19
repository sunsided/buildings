//! A small straight-on picture of a building's entrance side, for the catalogue.

use glam::IVec3;

use crate::building::Building;
use crate::paint::{self, GLASS, Texel};
use crate::solids::{Opacity, Solid};
use crate::units::{Dir, IBox, index};

/// How far in front of and behind the facade something can be seen, in units. Nothing hides what
/// stands on the roof.
const DEPTH: [i32; 2] = [-40, 40];

/// An sRGB picture with alpha, top row first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    /// Width and height in pixels.
    pub size: [usize; 2],
    /// Four bytes per pixel.
    pub rgba: Vec<u8>,
}

/// The entrance side of `building` with all its blocks, as large as fits into `limit` (width and
/// height in pixels). Of a very long one, only its middle.
/// Its lowest row is the street.
#[must_use]
pub fn elevation(building: &Building, limit: [i32; 2]) -> Picture {
    /// What sticks out at the sides and above the roof, in units.
    const MARGIN: [i32; 2] = [8, 24];
    /// Units per pixel beyond which windows are no longer recognizable.
    const COARSEST: i32 = 4;
    let outline = building.outline();
    // Balconies and galleries of wings may look to the sides.
    let aside = if building.wings.is_empty() {
        MARGIN[0]
    } else {
        -DEPTH[0]
    };
    let whole = outline.size().x + 2 * aside;
    let height = building.highest() + MARGIN[1];
    let fit = |size: i32, limit: i32| (size + limit - 1) / limit;
    let scale = fit(whole, limit[0])
        .min(COARSEST)
        .max(fit(height, limit[1]));
    let width = whole.min(limit[0] * scale);
    let left = outline.min.x + (whole - width) / 2 - aside;
    let size = [width / scale, height / scale];
    let mut rgba = Vec::with_capacity(index(size[0] * size[1] * 4));
    for row in (0..size[1]).rev() {
        // From the street, the first section is on the right.
        for col in (0..size[0]).rev() {
            let x = left + col * scale + scale / 2;
            rgba.extend(pixel(building, x, row * scale + scale / 2));
        }
    }

    Picture {
        size: size.map(index),
        rgba,
    }
}

/// The colour of the first thing seen at `x` and `y`, in whichever block, transparent if there is none.
fn pixel(building: &Building, x: i32, y: i32) -> [u8; 4] {
    /// The side of a block that looks at the street, by its [turn](crate::wing::Place::turn).
    const FRONT: [Dir; 4] = [Dir::ZNeg, Dir::XNeg, Dir::ZPos, Dir::XPos];
    let cell = IBox::new([x, x + 1], [y, y + 1], [0, 1]);
    let seen = building.blocks().filter_map(|(place, block)| {
        let dir = FRONT[usize::from(place.turn % 4)];
        let along = place.inwards(&cell).min[dir.tangents()[0]];
        let (colour, solid) = look(block, dir, [along, y])?;

        Some((place.outwards(&solid.bounds).min.z, colour))
    });

    seen.min_by_key(|(z, _)| *z)
        .map_or([0; 4], |(_, [r, g, b])| [r, g, b, 255])
}

/// The colour of the first thing seen, and its box, when looking straight at the side `dir` of the
/// first block of `building`, at a place along the [tangents](Dir::tangents) of `dir`, in units.
#[must_use]
pub fn look(building: &Building, dir: Dir, [u, v]: [i32; 2]) -> Option<([u8; 3], &Solid)> {
    let axis = dir.axis();
    let size = IVec3::new(building.length(), building.crown(), building.depth());
    // As far again as storeys step back on that side.
    let is_far = usize::from(dir.positive());
    let steps = building.design.steps().into_iter();
    let inset = steps.map(|(_, insets)| insets[is_far]).max().unwrap_or(0);
    let inset = if axis == 2 { inset } else { 0 };
    let [near, far] = if axis != 1 && v >= building.top() {
        [DEPTH[0], size[axis] / 2]
    } else {
        [DEPTH[0], DEPTH[1] + inset]
    };
    let mut ray = IBox::new([0, 1], [0, 1], [0, 1]);
    [ray.min[axis], ray.max[axis]] = if dir.positive() {
        [size[axis] - far, size[axis] - near]
    } else {
        [near, far]
    };
    for (axis, at) in dir.tangents().into_iter().zip([u, v]) {
        [ray.min[axis], ray.max[axis]] = [at, at + 1];
    }

    let hits = building.index.touching(&ray).into_iter().filter_map(|i| {
        let solid = &building.solids[i as usize];
        let seen = solid.bounds.intersect(&ray)?;
        let place = if dir.positive() {
            1 - seen.max[axis]
        } else {
            seen.min[axis]
        };
        (solid.material.opacity() != Opacity::Cutout).then_some((place, solid))
    });
    let (place, solid) = hits.min_by_key(|(place, _)| *place)?;

    let mut cell = ray.min;
    cell[axis] = if dir.positive() { -place } else { place };
    let texel = Texel {
        building,
        solid,
        dir,
        room: None,
        cell,
        size: 1,
        part: None,
    };
    let paint::Rgba([rgb @ .., alpha]) = paint::texel(&texel, |p| building.is_opaque(p));

    (alpha >= GLASS).then_some((rgb, solid))
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::*;
    use crate::building::OpeningKind;
    use crate::spec::{Kind, Spec};
    use crate::units::{cell, float, metres};

    /// Both towers of different height are there, with the lobby between them.
    #[test]
    fn it_shows_all_blocks() {
        let building = Building::generate(Spec::usual(Kind::TwinTower, 17));
        let picture = elevation(&building, [264, 84]);
        let [width, height] = picture.size;

        // How many rows at the top of a column are empty, up to the sky above the roof.
        let sky = |col: usize| {
            let alphas = (0..height).map(|row| picture.rgba[(row * width + col) * 4 + 3]);
            alphas.take_while(|alpha| *alpha == 0).count()
        };
        // From the street, the first block is on the left.
        let [tall, lobby, low] = [width / 4, width / 2, width * 3 / 4].map(sky);
        assert!(low < height / 3, "the second tower: {low} of {height}");
        assert!(tall < low && lobby < height / 3, "{tall}, {lobby}, {low}");
    }

    /// The street door is as far to the left or right of the middle as in front of the house.
    #[test]
    fn left_is_left() {
        for kind in [Kind::Khrushchyovka, Kind::Ugsarmal, Kind::HdbSlab] {
            let building = Building::generate(Spec {
                sections: 1,
                ..Spec::usual(kind, 17)
            });
            // Large enough for a pixel per unit.
            let picture = elevation(&building, [2000, 2000]);
            let width = i32::try_from(picture.size[0]).expect("a small picture");
            let door = building.openings.iter();
            let mut door = door.filter(|o| o.kind == OpeningKind::StreetDoor);
            let door = door.next().expect("a street door");
            let [x, y] = [door.x, door.y].map(|[from, to]| i32::midpoint(from, to));

            // Someone who looks from the street at the house, towards `z`, has `x` on the left.
            let middle = Vec3::new(float(x) + 0.5, 0.0, 0.0);
            let aside = building.bend.to_world(middle).x / metres(1);
            let col = cell(float(width) * 0.5 - aside);
            let row = picture.size[1] - 1 - index(y);
            let at = |col: i32| {
                let start = (row * picture.size[0] + index(col)) * 4;
                &picture.rgba[start..start + 3]
            };
            let (colour, _) = look(&building, Dir::ZNeg, [x, y]).expect("a door");
            assert_eq!(at(col), colour, "{kind:?}");
            assert_ne!(
                at(width - 1 - col),
                colour,
                "{kind:?} looks the same mirrored"
            );
        }
    }
}
