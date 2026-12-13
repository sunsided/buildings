//! The way up to a street door above the ground: a few steps, with two narrow ramps on them for
//! the wheels of a pram.

use glam::{IVec3, Vec3};

use super::stairs::RISE;
use crate::building::Parts;
use crate::solids::Material;
use crate::units::IBox;

/// Half the width of the steps, in units.
const HALF: i32 = 18;
/// Depth of the platform in front of the door, in units.
const PLATFORM: i32 = 20;
/// Depth of a step, in units.
const TREAD: i32 = 4;
/// Height of the railings, in units.
const RAIL: i32 = 15;
/// Both ramps, in units from the middle: as far apart as the wheels of a pram.
const RAMPS: [[i32; 2]; 2] = [[-16, -11], [-5, 0]];

/// Build the platform, `height` units high, in front of the door whose middle is at `x`.
pub(super) fn build(parts: &mut Parts, x: i32, height: i32) {
    let width = [x - HALF, x + HALF];
    let platform = IBox::new(width, [0, height], [-PLATFORM, 0]);
    parts.add(Material::Concrete, platform, 0);
    for step in 1..height / RISE {
        let z = -PLATFORM - step * TREAD;
        let bounds = IBox::new(width, [0, height - step * RISE], [z, z + TREAD]);
        parts.add(Material::Concrete, bounds, 0);
    }

    for side in [width[0], width[1] - 1] {
        let rail = IBox::new([side, side + 1], [height, height + RAIL], [-PLATFORM, 0]);
        parts.add(Material::Bars, rail, 0);
    }

    for ramp in RAMPS {
        add_ramp(parts, ramp.map(|off| x + off), height);
    }
}

/// One of the ramps, `x` wide, over the steps up to `height`.
fn add_ramp(parts: &mut Parts, x: [i32; 2], height: i32) {
    /// How far it lies above the edges of the steps, in units.
    const ABOVE: i32 = 1;
    let top = height + ABOVE;
    let slope = TREAD / RISE;
    let foot = -PLATFORM - top * slope;
    // It ends in a lip on the platform.
    let end = 4 - PLATFORM;
    let at = |x: i32, y: i32, z: i32| IVec3::new(x, y, z).as_vec3();
    let inside = at(i32::midpoint(x[0], x[1]), 0, -PLATFORM);
    for [(y0, z0), (y1, z1)] in [
        [(0, foot), (top, -PLATFORM)],
        [(top, -PLATFORM), (height, end)],
    ] {
        let corners: [Vec3; 4] = [
            at(x[0], y0, z0),
            at(x[1], y0, z0),
            at(x[1], y1, z1),
            at(x[0], y1, z1),
        ];
        parts.add_sheet(Material::Concrete, corners, inside - Vec3::Y, 0);
    }

    for side in x {
        let corners = [
            at(side, 0, foot),
            at(side, 0, end),
            at(side, height, end),
            at(side, top, -PLATFORM),
        ];
        parts.add_sheet(Material::Concrete, corners, inside, 0);
    }

    for step in 0..height / RISE {
        let z = foot + step * TREAD;
        let layer = IBox::new(x, [0, (step + 1) * RISE], [z + ABOVE * slope, z + TREAD]);
        parts.add_stand_in(Material::Concrete, layer);
    }
}
