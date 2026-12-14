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

/// The entrance side of `building`, as large as fits into `limit` (width and height in pixels).
/// Of a very long one, only its middle.
/// Its lowest row is the street.
#[must_use]
pub fn elevation(building: &Building, limit: [i32; 2]) -> Picture {
    /// What sticks out at the sides and above the roof, in units.
    const MARGIN: [i32; 2] = [8, 24];
    /// Units per pixel beyond which windows are no longer recognizable.
    const COARSEST: i32 = 4;
    let whole = building.length() + 2 * MARGIN[0];
    let height = building.crown() + MARGIN[1];
    let fit = |size: i32, limit: i32| (size + limit - 1) / limit;
    let scale = fit(whole, limit[0])
        .min(COARSEST)
        .max(fit(height, limit[1]));
    let width = whole.min(limit[0] * scale);
    let left = (whole - width) / 2 - MARGIN[0];
    let size = [width / scale, height / scale];
    let mut rgba = Vec::with_capacity(index(size[0] * size[1] * 4));
    for row in (0..size[1]).rev() {
        for col in 0..size[0] {
            let x = left + col * scale + scale / 2;
            rgba.extend(pixel(building, x, row * scale + scale / 2));
        }
    }

    Picture {
        size: size.map(index),
        rgba,
    }
}

/// The colour of the first thing seen at `x` and `y`, transparent if there is none.
fn pixel(building: &Building, x: i32, y: i32) -> [u8; 4] {
    look(building, Dir::ZNeg, [x, y]).map_or([0; 4], |([r, g, b], _)| [r, g, b, 255])
}

/// The colour of the first thing seen, and its box, when looking straight at the side `dir` of the
/// building, at a place along the [tangents](Dir::tangents) of `dir`, in units.
#[must_use]
pub fn look(building: &Building, dir: Dir, [u, v]: [i32; 2]) -> Option<([u8; 3], &Solid)> {
    let axis = dir.axis();
    let size = IVec3::new(building.length(), building.crown(), building.depth());
    let [near, far] = if axis != 1 && v >= building.top() {
        [DEPTH[0], size[axis] / 2]
    } else {
        DEPTH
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
