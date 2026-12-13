//! A pitched roof of sheet metal with slopes to all four sides, and dormers.

use glam::{IVec3, Vec3};

use crate::building::Parts;
use crate::solids::Material;
use crate::units::{IBox, float};

/// How far the roof sticks out of the facades, in units.
const REACH: i32 = 10;
/// Units along the slope's run for each unit it rises.
const RUN: i32 = 2;

/// Height of the ridge above the eaves of a building `depth` units deep.
#[must_use]
pub const fn rise(depth: i32) -> i32 {
    (depth / 2 + REACH) / RUN / 2 * 2
}

/// Build the roof with its eaves at the height `level`.
pub fn build(parts: &mut Parts, level: i32) {
    add_slopes(parts, level);
    for step in (0..rise(parts.depth())).step_by(2) {
        let inset = step * RUN - REACH;
        let x = [inset, parts.length() - inset];
        let z = [inset, parts.depth() - inset];
        let layer = IBox::new(x, [level + step, level + step + 2], z);
        parts.add_stand_in(Material::Tin, layer);
    }

    for section in 0..parts.spec.sections {
        let [start, length] = [parts.section_start(section), parts.design.section.length()];
        for x in [start + length / 4, start + length * 3 / 4] {
            for far in [false, true] {
                add_dormer(parts, x / 2 * 2, far, level);
            }
        }
    }
}

/// The long slopes, a piece per section, and the triangles at the ends.
fn add_slopes(parts: &mut Parts, level: i32) {
    let [length, depth] = [parts.length(), parts.depth()];
    let half = depth / 2 + REACH;
    let top = level + half / RUN;
    let ridge = [half - REACH, length + REACH - half];
    let inside = Vec3::new(float(length), float(level * 2), float(depth)) * 0.5;
    let inside = inside.with_y(float(level));
    let at = |x: i32, y: i32, z: i32| IVec3::new(x, y, z).as_vec3();

    for section in 0..parts.spec.sections {
        let first = section == 0;
        let last = section == parts.spec.sections - 1;
        let start = parts.section_start(section) - if first { REACH } else { 0 };
        let end = parts.section_start(section + 1) + if last { REACH } else { 0 };
        for z in [-REACH, depth + REACH] {
            let corners = [
                at(start, level, z),
                at(end, level, z),
                at(end.min(ridge[1]), top, depth / 2),
                at(start.max(ridge[0]), top, depth / 2),
            ];
            parts.add_sheet(Material::Tin, corners, inside, start);
        }
    }

    for (x, peak) in [(-REACH, ridge[0]), (length + REACH, ridge[1])] {
        let peak = at(peak, top, depth / 2);
        let corners = [
            at(x, level, -REACH),
            at(x, level, depth + REACH),
            peak,
            peak,
        ];
        parts.add_sheet(Material::Tin, corners, inside, 0);
    }
}

/// A small window house on the slope around `x`, for a roof whose eaves are at `level`.
fn add_dormer(parts: &mut Parts, x: i32, far: bool, level: i32) {
    /// Half its width, its height up to its own eaves and from there to the ridge, in units.
    const SIZE: [i32; 3] = [12, 16, 8];
    /// Distance of its front from the facade, in units.
    const BACK: i32 = 8;
    let [half, wall, gable] = SIZE;
    let foot = level + (BACK + REACH) / RUN;
    let [eaves, ridge] = [foot + wall, foot + wall + gable];
    let turned = |z: i32| if far { parts.depth() - z } else { z };
    let place = |y: [i32; 2], z: [i32; 2], half: i32| {
        let z = z.map(turned);
        IBox::new([x - half, x + half], y, [z[0].min(z[1]), z[0].max(z[1])])
    };
    let at = |off: i32, y: i32, z: i32| IVec3::new(x + off, y, turned(z)).as_vec3();
    // Where the slope of the roof reaches its eaves and its ridge.
    let behind = [wall, wall + gable].map(|h| BACK + h * RUN);

    let house = place([foot, eaves], [BACK, behind[0]], half);
    let pane = place([foot + 2, eaves - 1], [BACK - 1, BACK], half - 5);
    let roofs: Vec<IBox> = (0..gable / 2)
        .map(|step| {
            let y = eaves + step * 2;
            place([y, y + 2], [BACK - 2, behind[1]], half + 2 - step * 3)
        })
        .collect();
    let inside = at(0, foot, behind[0]);
    let edge = [-1, 1].map(|side| {
        let low = [BACK - 2, behind[0]].map(|z| at(side * (half + 2), eaves, z));
        let high = [behind[1], BACK - 2].map(|z| at(0, ridge, z));
        [low[0], low[1], high[0], high[1]]
    });
    let peak = at(0, ridge - 1, BACK);
    let front = [at(-half, eaves, BACK), at(half, eaves, BACK), peak, peak];

    parts.add(Material::Moulding, house, 0);
    parts.add(Material::Sash, pane, 0);
    for layer in roofs {
        parts.add_stand_in(Material::Tin, layer);
    }
    for corners in edge {
        parts.add_sheet(Material::Tin, corners, inside, 0);
    }

    parts.add_sheet(Material::Moulding, front, inside, 0);
}
