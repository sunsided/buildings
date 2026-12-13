//! A small straight-on picture of a building's entrance side, for the catalogue.

use glam::IVec3;

use crate::building::Building;
use crate::paint::{self, GLASS, Texel};
use crate::solids::Opacity;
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
    let back = if y < building.top() {
        DEPTH[1]
    } else {
        building.depth() / 2
    };
    let ray = IBox::new([x, x + 1], [y, y + 1], [DEPTH[0], back]);
    let hits = building.index.touching(&ray).into_iter().filter_map(|i| {
        let solid = &building.solids[i as usize];
        let seen = solid.bounds.intersect(&ray)?;
        (solid.material.opacity() != Opacity::Cutout).then_some((seen.min.z, solid))
    });
    let Some((z, solid)) = hits.min_by_key(|(z, _)| *z) else {
        return [0; 4];
    };

    let texel = Texel {
        building,
        solid,
        dir: Dir::ZNeg,
        room: None,
        cell: IVec3::new(x, y, z),
        size: 1,
        part: None,
    };
    let paint::Rgba(mut color) = paint::texel(&texel, |p| building.is_opaque(p));
    color[3] = if color[3] < GLASS { 0 } else { 255 };

    color
}
