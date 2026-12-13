//! The floors of the tower, and the stairs that wind up along its wall.
//!
//! Places on the stairs are counted in slots: equal turns around the middle, most of which are a
//! step. Below each floor, the last ones lie in an opening, so that nobody hits their head.

use std::f32::consts::{PI, TAU};

use glam::{Vec2, Vec3};

use super::{HALL, ROOM, STOREY, Tower};
use crate::solids::Material;
use crate::solids::sheet::{Facing, Lathe};
use crate::solids::stairs::RISE;
use crate::units::{IBox, cell, float};

/// Inner radius of the stairs, in units. They reach out to the wall.
const WELL: i32 = 50;
/// Steps from floor to floor.
const STEPS: i32 = STOREY / RISE;
/// Slots on each floor between two flights.
const REST: i32 = 6;
/// Slots of an opening.
const OPENING: i32 = 21;
/// Where the first step is, in radians from `x` towards `z`: beside the top of the stairwell.
const START: f32 = 1.83;
/// The turn of a slot, in radians: little less than a round for all of them.
const SLOT: f32 = 0.0603;
/// Height of railings, in units.
const RAIL: f32 = 15.0;
/// Length of the railing along a slot, in whole units.
const BARS: i32 = 3;
/// Thickness of floors, in units.
const FLOOR: i32 = 2;

/// Add floors, stairs, railings and the ceiling.
pub(super) fn build(tower: &mut Tower<'_>) {
    for storey in 0..3 {
        add_flight(tower, storey);
    }
    for storey in 1..=3 {
        add_floor(tower, storey);
        add_opening(tower, storey);
    }

    add_ceiling(tower);
    add_guard(tower);
}

/// The slot where the flight up from `storey` starts.
const fn first_slot(storey: i32) -> i32 {
    storey * (STEPS + REST)
}

/// The direction where a slot starts.
fn angle(slot: f32) -> f32 {
    slot.mul_add(SLOT, START)
}

/// The slot of a place, seen from the middle. Those beyond the last one start again below 0.
fn slot_at(place: Vec2) -> f32 {
    let turn = place.y.atan2(place.x) - START;
    let turn = (turn + PI * 0.1).rem_euclid(TAU) - PI * 0.1;

    turn / SLOT
}

/// The steps up from `storey`, with a railing towards the middle.
fn add_flight(tower: &mut Tower<'_>, storey: i32) {
    /// Thickness of the steps.
    const THICK: f32 = 6.0;
    let floor = tower.floor(storey);
    let start = first_slot(storey);
    let [near, far] = [WELL, ROOM].map(float);
    for step in 0..STEPS {
        let slot = start + step;
        let y = floor + (step + 1) * RISE;
        let last = step + 1 == STEPS;
        // The last one covers the stepped end of the floor it leads to.
        let [more, over] = if last { [1.3, 0.25] } else { [0.0; 2] };
        let top = float(y) + over;
        let turns = [angle(float(slot)), angle(float(slot + 1) + more)];
        let lathe = tower.lathe;
        let quad = |[from, to]: [f32; 2]| {
            let [a, b] = turns;
            [
                lathe.at(a, [near, from]),
                lathe.at(a, [far, from]),
                lathe.at(b, [far, to]),
                lathe.at(b, [near, to]),
            ]
        };
        let below = float(y) - THICK;
        let upper = quad([top; 2]);
        let lower = quad([below - float(RISE), below]);
        let string = [lower[0], lower[3], upper[3], upper[0]];
        let outside = lathe.at(
            f32::midpoint(turns[0], turns[1]),
            [far, float(y) - THICK * 0.5],
        );
        let riser = [float(y - RISE), float(y)];
        tower.parts.inside(|p| {
            p.add_sheet(Material::Stair, upper, upper[0] - Vec3::Y, 0);
            p.add_sheet(Material::Stair, lower, lower[0] + Vec3::Y, 0);
            p.add_sheet(Material::Stair, string, outside, 0);
            lathe.add_fin(p, Material::Stair, turns[0], [[near, far], riser], true);
        });
        tower
            .parts
            .add_cells(Material::Stair, tower.centre, ROOM + 2, [y - 4, y], |p| {
                p.length() >= near && cell(slot_at(p)) == slot
            });
    }

    for slot in start..start + STEPS {
        add_banister(tower, slot, floor + (slot - start + 1) * RISE);
    }

    let near = near + 1.0;
    for step in [0, STEPS] {
        let place = [near, float(floor + step * RISE)];
        add_post(tower, tower.lathe.at(angle(float(start + step)), place));
    }
}

/// The piece of railing beside the step at `slot`, whose top is at `level`.
fn add_banister(tower: &mut Tower<'_>, slot: i32, level: i32) {
    let radius = float(WELL) + 1.0;
    let foot = float(level);
    let rise = float(RISE);
    let at = |slot: i32, y: f32| tower.lathe.at(angle(float(slot)), [radius, y]);
    let line = [at(slot, foot - rise), at(slot + 1, foot)];
    let height = cell(RAIL) / 2 * 2;
    tower
        .parts
        .inside(|p| p.add_railing(line, slot * BARS, [BARS, cell(RAIL)]));
    tower.parts.add_cells(
        Material::Bars,
        tower.centre,
        WELL + 4,
        [level, level + height],
        |p| (radius - 1.0..radius + 1.0).contains(&p.length()) && cell(slot_at(p)) == slot,
    );
}

/// The slots of the opening in the floor of `storey`.
const fn opening(storey: i32) -> [i32; 2] {
    let end = first_slot(storey - 1) + STEPS;

    [end - OPENING, end]
}

/// The floor of `storey`, in strips. Curbs hide their stepped ends.
fn add_floor(tower: &mut Tower<'_>, storey: i32) {
    let level = tower.floor(storey);
    let open = opening(storey).map(float);
    let first = tower.parts.solids.len();
    tower.parts.add_cells(
        Material::Inner,
        tower.centre,
        ROOM + 2,
        [level - FLOOR, level],
        |p| {
            let margin = 1.2 / (p.length().max(1.0) * SLOT);
            let within = (open[0] - margin..open[1] - margin).contains(&slot_at(p));
            !within || p.length() < float(WELL) - 1.5
        },
    );
    // These are no stand-ins.
    for solid in &mut tower.parts.solids[first..] {
        solid.stands_in = false;
    }
}

/// The curb and the railing around the opening in the floor of `storey`.
fn add_opening(tower: &mut Tower<'_>, storey: i32) {
    let floor = float(tower.floor(storey));
    let [from, to] = opening(storey);
    // A little off the side of the steps.
    let [inner, outer] = [float(WELL) - 3.0, float(WELL) - 0.25];
    let y = [floor - float(FLOOR) - 0.5, floor + 1.0];
    let curb = [
        [inner, y[0]],
        [inner, y[1]],
        [outer, y[1]],
        [outer, y[0]],
        [inner, y[0]],
    ];
    let lathe = tower.lathe;
    for slot in from..to {
        let piece = [angle(float(slot)), angle(float(slot + 1))];
        let quad = |[a, b]: [[f32; 2]; 2]| {
            let [from, to] = piece;
            [
                lathe.at(from, a),
                lathe.at(to, a),
                lathe.at(to, b),
                lathe.at(from, b),
            ]
        };
        let middle = lathe.at(piece[0], [f32::midpoint(inner, outer), floor - 0.75]);
        let rail = piece.map(|angle| lathe.at(angle, [inner + 1.0, y[1]]));
        tower.parts.inside(|p| {
            for edge in curb.windows(2) {
                p.add_sheet(Material::Stair, quad([edge[0], edge[1]]), middle, 0);
            }

            p.add_railing(rail, slot * BARS, [BARS, cell(RAIL)]);
        });
    }

    add_end(tower, y, from);
    add_post(tower, lathe.at(angle(float(to)), [inner + 1.0, y[1]]));
    let level = tower.floor(storey);
    let height = cell(RAIL) / 2 * 2;
    tower.parts.add_cells(
        Material::Bars,
        tower.centre,
        ROOM,
        [level, level + height],
        |p| {
            let slot = cell(slot_at(p).floor());
            let along = (inner - 1.0..inner + 1.0).contains(&p.length());
            let across = p.length() >= inner && slot == from - 1;
            (from..to).contains(&slot) && along || across
        },
    );
}

/// A post where a railing ends or turns, standing on `foot`.
fn add_post(tower: &mut Tower<'_>, foot: Vec3) {
    let post = Lathe {
        centre: [foot.x, foot.z],
        sides: 8,
    };
    let top = foot.y + RAIL + 0.8;
    let profile = [[0.9, foot.y], [0.9, top], [0.1, top + 0.4]];
    tower
        .parts
        .inside(|p| post.add_profile(p, Material::Metal, &profile, Facing::Out));
}

/// The end of an opening above the lower steps, at `slot`: a curb and a railing across the stairs.
fn add_end(tower: &mut Tower<'_>, [under, over]: [f32; 2], slot: i32) {
    /// Width of the curb at the wall, in slots.
    const CURB: f32 = 1.3;
    let lathe = tower.lathe;
    let radii = [float(WELL) - 3.0, float(ROOM)];
    let [back, front] = [float(slot) - CURB, float(slot)].map(angle);
    let level = |y: f32| {
        [
            lathe.at(back, [radii[0], y]),
            lathe.at(back, [radii[1], y]),
            lathe.at(front, [radii[1], y]),
            lathe.at(front, [radii[0], y]),
        ]
    };
    let [bottom, top] = [under, over].map(level);
    tower.parts.inside(|p| {
        p.add_sheet(Material::Stair, top, top[0] - Vec3::Y, 0);
        p.add_sheet(Material::Stair, bottom, bottom[0] + Vec3::Y, 0);
        lathe.add_fin(p, Material::Stair, front, [radii, [under, over]], false);
        lathe.add_fin(p, Material::Stair, back, [radii, [under, over]], true);
    });

    // Around the corner, and across to the wall.
    let middle = f32::midpoint(back, front);
    let near = radii[0] + 1.0;
    let corner = lathe.at(middle, [near, over]);
    let across = [corner, lathe.at(middle, [radii[1], over])];
    let size = [cell(radii[1] - near), cell(RAIL)];
    tower.parts.inside(|p| {
        let along = [corner, lathe.at(front, [near, over])];
        p.add_railing(along, slot * BARS - 2, [2, size[1]]);
        p.add_railing(across, 0, size);
    });
    add_post(tower, corner);
}

/// The shallow dome over the uppermost room.
fn add_ceiling(tower: &mut Tower<'_>) {
    /// How many rounds it has.
    const ROUNDS: i32 = 5;
    /// Its height.
    const RISE: f32 = 40.0;
    let foot = float(tower.floor(3) + HALL);
    let profile: Vec<[f32; 2]> = (0..=ROUNDS)
        .map(|round| {
            let turn = PI * 0.5 * float(round) / float(ROUNDS);
            [
                (float(ROOM) * turn.cos()).max(0.2),
                turn.sin().mul_add(RISE, foot),
            ]
        })
        .collect();
    let lathe: Lathe = tower.lathe;
    tower
        .parts
        .inside(|p| lathe.add_profile(p, Material::Inner, &profile, Facing::In));
}

/// The railing around the top of the stairwell.
fn add_guard(tower: &mut Tower<'_>) {
    let floor = tower.base;
    let y = [floor, floor + cell(RAIL)];
    let [[from, to], depth] = tower.parts.stairwell();
    let x = [from + 1, to + 1];
    let z = [depth[0] + 1, tower.centre[1] + 38];
    for side in [
        IBox::new([x[0], x[0] + 1], y, z),
        IBox::new([x[1] - 1, x[1]], y, z),
        IBox::new([x[0] + 1, x[1] - 1], y, [z[0], z[0] + 1]),
    ] {
        tower.parts.add(Material::Bars, side, 0);
    }
}
