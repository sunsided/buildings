//! The inside: wallpaper, tiles, floors, and the two-tone oil paint of the stairwell.

use super::interior::{self, Door, Floor, Laid, Paper};
use super::palette::{self, CHALK, ENAMELS, Ramp, Rgb};
use super::{Texel, window};
use crate::building::Room;
use crate::noise;
use crate::plan::RoomKind;
use crate::units::Dir;

/// Height of the oil paint in the stairwell, in units above the floor.
pub(super) const OIL_PAINT: u8 = 24;
/// Height of kitchen tiles, in units above the floor.
pub(super) const TILES: u8 = 22;

/// A wall, floor or ceiling as the room in front of it has it.
pub(super) fn room(t: &Texel) -> Rgb {
    let Some(room) = t.room else {
        return CHALK.at(2.0);
    };
    let up = t.cell.y - floor(t, room);
    match t.dir {
        Dir::Down => CHALK.at(3.0 + t.grain(80, 20) * 0.6),
        Dir::Up => ground(t, room),
        // Skirting board, except where floors are tiled.
        _ if up < 2
            && !matches!(
                room.kind,
                RoomKind::Stair
                    | RoomKind::Landing
                    | RoomKind::Corridor
                    | RoomKind::Bath
                    | RoomKind::Washroom
                    | RoomKind::Toilets
                    | RoomKind::Lift
                    | RoomKind::Tower
            ) =>
        {
            palette::WOOD.at(1.2)
        }
        _ => match room.kind {
            RoomKind::Stair | RoomKind::Landing | RoomKind::Corridor => {
                oil_paint(t, t.at()[1] - stair_level(t))
            }
            RoomKind::Bath | RoomKind::Washroom | RoomKind::Toilets => {
                tiles(t, 2.8, interior::tiles(t.building, room, 81))
            }
            RoomKind::Lift => cabin(t, up),
            RoomKind::Tower => CHALK.at(3.2 + t.grain(80, 20) * 0.6),
            RoomKind::Kitchen | RoomKind::InnerKitchen if up < i32::from(TILES) => {
                tiles(t, 3.0, interior::tiles(t.building, room, 82))
            }
            RoomKind::Kitchen | RoomKind::InnerKitchen => {
                t.rough(&interior::kitchen_paint(t.building, room), 3.4, 84)
            }
            _ => wallpaper(t, room),
        },
    }
}

/// Stairs and landings: terrazzo on top, whitewash below, paint at the sides.
pub(super) fn stair(t: &Texel) -> Rgb {
    match t.dir {
        Dir::Up => terrazzo(t, palette::CONCRETE),
        Dir::Down => CHALK.at(2.2 + t.grain(87, 16) * 0.6),
        _ => {
            // The nose of each step, worn light.
            let top = t.cell.y + t.size >= t.solid.bounds.max.y;
            palette::CONCRETE.at(if top { 2.8 } else { 1.4 })
        }
    }
}

/// Terrazzo of `ramp`, with light chips.
fn terrazzo(t: &Texel, ramp: Ramp) -> Rgb {
    if noise::chance(t.noise(85), 0.14) {
        ramp.at(4.0)
    } else {
        t.rough(&ramp, 1.8, 86)
    }
}

/// An open door leaf: the front door of a flat, white paint inside.
pub(super) fn leaf(t: &Texel) -> Rgb {
    let [along, up] = t.local();
    let [width, height] = t.extent();
    let rim = along < 2 || up < 2 || along + t.size > width - 2 || up + t.size > height - 2;
    let front_door = t.solid.seed == 1;
    if front_door {
        return front_door_paint(t, [along, up], [width, height], rim);
    }

    let panel = (4..height / 2 - 2).contains(&up) || (height / 2 + 2..height - 4).contains(&up);
    let street_door = t.solid.seed > 1;
    let paint = if street_door {
        window::street_door_paint(t)
    } else {
        CHALK
    };

    paint.at(if panel && !rim { 2.4 } else { 3.2 })
}

/// The front door of a flat, at `along` and `up` on a leaf of `width` and `height`.
fn front_door_paint(t: &Texel, [along, up]: [i32; 2], [width, height]: [i32; 2], rim: bool) -> Rgb {
    let door = interior::door(t.building);
    let paint = interior::door_paint(door);
    match door {
        Door::Quilted => {
            // Brass tacks.
            let stud = along.rem_euclid(5) == 2 && up.rem_euclid(6) == 2;
            if stud {
                palette::WOOD.at(4.0)
            } else {
                paint.at(if rim { 0.0 } else { 1.0 })
            }
        }
        Door::Hardboard => {
            let spy = along == width / 2 && up == height * 3 / 4;
            if spy {
                palette::METAL.at(3.0)
            } else {
                paint.at(if rim { 1.0 } else { 1.6 } + t.grain(97, 6) * 0.3)
            }
        }
        Door::Timber => {
            let slot = (width / 3..width * 2 / 3).contains(&along) && up == height / 2;
            if slot {
                palette::METAL.at(1.0)
            } else {
                paint.at(if rim { 1.4 } else { 2.2 } + t.grain(97, 3) * 0.4)
            }
        }
    }
}

/// Floor level of `room` at `t`.
pub(super) fn floor(t: &Texel, room: &Room) -> i32 {
    let design = &t.building.design;
    design.plinth + room.storey.unwrap_or(0) * design.storey_height
}

/// The level the stairwell paint is measured from: each half storey, as landings are.
pub(super) fn stair_level(t: &Texel) -> i32 {
    let design = &t.building.design;
    let up = t.cell.y - design.plinth;
    // The lobby below the ground floor is painted like the ground floor.
    let storey = up.div_euclid(design.storey_height).max(0);

    design.plinth + storey * design.storey_height
}

/// Stairwell walls: oil paint up to chest height, a thin line, whitewash above; or the wash all the
/// way up.
fn oil_paint(t: &Texel, up: i32) -> Rgb {
    let hall = interior::hall(t.building);
    let Some(paint) = hall.dado else {
        return hall.wash.at(3.0 + t.grain(90, 14) * 0.7);
    };
    if t.hits(up, i32::from(OIL_PAINT)) {
        return ENAMELS[3].at(1.5);
    }
    if up < i32::from(OIL_PAINT) {
        return t.rough(&paint, 2.6, 89);
    }

    hall.wash.at(3.0 + t.grain(90, 14) * 0.7)
}

/// The walls of a lift: laminate that imitates wood, with a steel rail and kicked panels below.
fn cabin(t: &Texel, up: i32) -> Rgb {
    if (14..16).contains(&up) || up < 3 {
        return palette::METAL.at(if up == 15 { 3.4 } else { 2.2 });
    }
    if t.hits_every(t.at()[0], 9) {
        return palette::WOOD.at(0.8);
    }

    palette::WOOD.at(2.4 + t.grain(96, 5) * 0.6)
}

/// Tiles with light joints: squares of 25 cm or 37.5 cm, or upright plastic panels of 25 cm.
fn tiles(t: &Texel, level: f32, (ramp, laid): (Ramp, Laid)) -> Rgb {
    let [along, up] = t.at();
    let size = if laid == Laid::Large { 6 } else { 4 };
    let across = laid != Laid::Panels && t.hits_every(up, size) && t.size == 1;
    if t.hits_every(along, size) || across {
        return ramp.at(level - 1.2);
    }
    if laid == Laid::Panels {
        return ramp.at(level + 0.4);
    }

    let tile = glam::IVec3::new(along.div_euclid(size), up.div_euclid(size), t.dir.step().x);
    ramp.at(level + noise::unit(noise::at(91, tile)) * 0.9)
}

/// Wallpaper, one pattern per room; or plain paint.
fn wallpaper(t: &Texel, room: &Room) -> Rgb {
    let Paper { motif, ramp, faded } = interior::paper(t.building, room);
    let marked = is_motif(motif, t.at());
    let level = if marked { 2.2 } else { 3.3 } + t.grain(93, 24) * 0.5;
    if faded {
        // Bleached towards the light, and stained.
        let stain = t.grain(98, 8).min(0.0);
        return ramp.at(level.max(2.8) + 0.3 + stain);
    }

    ramp.at(level)
}

/// Whether the motif `motif` of a wallpaper covers `[along, up]`.
fn is_motif(motif: u8, [along, up]: [i32; 2]) -> bool {
    match motif {
        0 => along.rem_euclid(8) < 4,
        1 => {
            let diamond = (along.rem_euclid(12) - 6).abs() + (up.rem_euclid(12) - 6).abs();
            (3..5).contains(&diamond)
        }
        2 => {
            let shifted = along + up.div_euclid(8) * 5;
            (shifted.rem_euclid(10) < 2) && (up.rem_euclid(8) < 3)
        }
        3 => {
            // Large flowers, every other row shifted by half.
            let shifted = along + up.div_euclid(16) * 8;
            let [x, y] = [shifted.rem_euclid(16) - 8, up.rem_euclid(16) - 8];
            let petal = x * x + y * y;
            (3..=20).contains(&petal) && (x != 0 && y != 0 || petal > 9)
        }
        4 => {
            // Rings of the 1970s.
            let [x, y] = [along.rem_euclid(12) - 6, up.rem_euclid(12) - 6];
            (9..=25).contains(&(x * x + y * y))
        }
        // Plain, `PLAIN`.
        _ => false,
    }
}

/// The floor covering of `room`.
fn ground(t: &Texel, room: &Room) -> Rgb {
    let [x, z] = t.at();
    match room.kind {
        RoomKind::Landing | RoomKind::Corridor => stair(t),
        _ => match interior::floor(t.building, room) {
            Floor::Parquet => parquet(t, [x, z]),
            Floor::Herringbone => herringbone(t, [x, z]),
            Floor::Tatami => tatami(t, [x, z]),
            Floor::Laminate(ramp) => laminate(t, [x, z], ramp),
            Floor::Terrazzo(ramp) => terrazzo(t, ramp),
            Floor::Cement => t.rough(&palette::CONCRETE, 2.2, 99),
            Floor::Linoleum(ramp, pattern) => linoleum(t, [x, z], ramp, pattern),
            Floor::Tiles(ramp, false) => {
                let dark = (x.div_euclid(4) + z.div_euclid(4)).rem_euclid(2) == 0;
                if dark { ramp.at(1.8) } else { CHALK.at(2.4) }
            }
            Floor::Tiles(ramp, true) => tiles(t, 3.0, (ramp, Laid::Large)),
        },
    }
}

/// Linoleum: a faint check, speckles, or square tiles.
fn linoleum(t: &Texel, [x, z]: [i32; 2], ramp: Ramp, pattern: u8) -> Rgb {
    match pattern {
        0 => {
            let dark = (x.div_euclid(6) + z.div_euclid(6)).rem_euclid(2) == 0;
            ramp.at(if dark { 2.0 } else { 2.7 } + t.grain(94, 10) * 0.4)
        }
        1 => ramp.at(2.4 + t.grain(94, 3) * 0.9),
        _ => {
            let joint = t.hits_every(x, 5) || t.hits_every(z, 5);
            ramp.at(if joint { 3.4 } else { 2.3 } + t.grain(94, 10) * 0.4)
        }
    }
}

/// Herringbone parquet: staves of 1 by 4 units, zigzagging in columns of 4.
fn herringbone(t: &Texel, [x, z]: [i32; 2]) -> Rgb {
    let column = x.div_euclid(4);
    let along = if column.rem_euclid(2) == 0 {
        z + x
    } else {
        z - x
    };
    let stave = glam::IVec3::new(column, along.div_euclid(4), 7);
    let joint = t.size == 1 && along.rem_euclid(4) == 0;

    palette::WOOD.at(if joint {
        1.2
    } else {
        1.6 + noise::unit(noise::at(95, stave)) * 1.4
    })
}

/// Tatami: mats of 14 by 28 units, about 90 by 180 cm, laid in offset rows, with dark cloth along
/// their long sides and the weave across.
fn tatami(t: &Texel, [x, z]: [i32; 2]) -> Rgb {
    let row = z.div_euclid(14);
    let shifted = x + row.rem_euclid(2) * 14;
    let edge = t.hits_every(z, 14) || t.hits_every(z + 1, 14);
    if edge {
        return palette::FELT.at(1.0);
    }
    if t.hits_every(shifted, 28) {
        return palette::TATAMI.at(1.2);
    }
    let mat = glam::IVec3::new(shifted.div_euclid(28), row, 9);
    let weave = if x.rem_euclid(2) == 0 { 0.3 } else { 0.0 };

    palette::TATAMI.at(2.2 + weave + noise::unit(noise::at(95, mat)) * 0.6 + t.grain(96, 8) * 0.3)
}

/// Laminate: planks of 3 by 20 units, each row shifted.
fn laminate(t: &Texel, [x, z]: [i32; 2], ramp: Ramp) -> Rgb {
    let row = z.div_euclid(3);
    let shifted = x + row * 7;
    let joint = t.hits_every(z, 3) || t.hits_every(shifted, 20);
    if joint {
        return ramp.at(1.4);
    }
    let plank = glam::IVec3::new(shifted.div_euclid(20), row, 11);

    ramp.at(2.4 + noise::unit(noise::at(95, plank)) * 0.8 + t.grain(96, 4) * 0.2)
}

/// Basket-weave parquet: squares of four staves, turned alternately.
fn parquet(t: &Texel, [x, z]: [i32; 2]) -> Rgb {
    let block = [x.div_euclid(8), z.div_euclid(8)];
    let turned = (block[0] + block[1]).rem_euclid(2) == 0;
    let across = if turned { x } else { z };
    let stave = glam::IVec3::new(block[0], block[1], across.rem_euclid(8) / 2);
    let joint = t.size == 1 && across.rem_euclid(8) == 0;

    palette::WOOD.at(if joint {
        1.2
    } else {
        1.8 + noise::unit(noise::at(95, stave)) * 1.4
    })
}
