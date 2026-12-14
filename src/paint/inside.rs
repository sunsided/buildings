//! The inside: wallpaper, tiles, floors, and the two-tone oil paint of the stairwell.

use super::palette::{self, CHALK, ENAMELS, Ramp, Rgb};
use super::{Texel, window};
use crate::building::Room;
use crate::noise;
use crate::plan::RoomKind;
use crate::units::Dir;

/// Height of the oil paint in the stairwell, in units above the floor.
const OIL_PAINT: i32 = 24;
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
                tiles(t, 2.8, taste(room, 81))
            }
            RoomKind::Lift => cabin(t, up),
            RoomKind::Tower => CHALK.at(3.2 + t.grain(80, 20) * 0.6),
            RoomKind::Kitchen | RoomKind::InnerKitchen if up < i32::from(TILES) => {
                tiles(t, 3.0, taste(room, 82))
            }
            RoomKind::Kitchen | RoomKind::InnerKitchen => t.rough(&taste(room, 83), 3.4, 84),
            _ => wallpaper(t, room),
        },
    }
}

/// Stairs and landings: terrazzo on top, whitewash below, paint at the sides.
pub(super) fn stair(t: &Texel) -> Rgb {
    match t.dir {
        Dir::Up => {
            let chip = noise::chance(t.noise(85), 0.14);
            let worn = t.rough(&palette::CONCRETE, 1.8, 86);
            if chip {
                palette::CONCRETE.at(4.0)
            } else {
                worn
            }
        }
        Dir::Down => CHALK.at(2.2 + t.grain(87, 16) * 0.6),
        _ => {
            // The nose of each step, worn light.
            let top = t.cell.y + t.size >= t.solid.bounds.max.y;
            palette::CONCRETE.at(if top { 2.8 } else { 1.4 })
        }
    }
}

/// An open door leaf: padded vinyl outside flats, white paint inside.
pub(super) fn leaf(t: &Texel) -> Rgb {
    let [along, up] = t.local();
    let [width, height] = t.extent();
    let rim = along < 2 || up < 2 || along + t.size > width - 2 || up + t.size > height - 2;
    let front_door = t.solid.seed == 1;
    if front_door {
        // Quilted, with brass tacks.
        let stud = along.rem_euclid(5) == 2 && up.rem_euclid(6) == 2;
        let padding = if rim { 0.0 } else { 1.0 };
        return if stud {
            palette::WOOD.at(4.0)
        } else {
            ENAMELS[3].at(padding)
        };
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

/// The colour of the oil paint.
pub(super) fn stair_paint(t: &Texel) -> Ramp {
    noise::pick(noise::mix(t.building.spec.seed, 88), &ENAMELS[..3])
}

/// Stairwell walls: oil paint up to chest height, a thin line, whitewash above.
fn oil_paint(t: &Texel, up: i32) -> Rgb {
    let paint = stair_paint(t);
    if t.hits(up, OIL_PAINT) {
        return ENAMELS[3].at(1.5);
    }
    if up < OIL_PAINT {
        return t.rough(&paint, 2.6, 89);
    }

    CHALK.at(3.0 + t.grain(90, 14) * 0.7)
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

/// A colour this household chose for `key`.
pub(super) fn taste(room: &Room, key: u32) -> Ramp {
    noise::pick(noise::mix(room.household, key), &palette::WALLS)
}

/// Square tiles of 25 cm with light joints.
fn tiles(t: &Texel, level: f32, ramp: Ramp) -> Rgb {
    let [along, up] = t.at();
    if t.hits_every(along, 4) || t.hits_every(up, 4) && t.size == 1 {
        return ramp.at(level - 1.2);
    }

    let tile = glam::IVec3::new(along.div_euclid(4), up.div_euclid(4), t.dir.step().x);
    ramp.at(level + noise::unit(noise::at(91, tile)) * 0.9)
}

/// The number of the motif on a room's wallpaper (stripes, diamonds, sprigs), and its colours.
pub(super) fn paper(room: &Room) -> (u8, Ramp) {
    let seed = noise::mix(room.household, 92 + room.kind as u32);
    let motif = match noise::mix(seed, 1) % 3 {
        0 => 0,
        1 => 1,
        _ => 2,
    };

    (motif, noise::pick(seed, &palette::WALLS))
}

/// Wallpaper: stripes, diamonds or sprigs, one pattern per room.
fn wallpaper(t: &Texel, room: &Room) -> Rgb {
    let [along, up] = t.at();
    let (motif, ramp) = paper(room);
    let motif = match motif {
        0 => along.rem_euclid(8) < 4,
        1 => {
            let diamond = (along.rem_euclid(12) - 6).abs() + (up.rem_euclid(12) - 6).abs();
            (3..5).contains(&diamond)
        }
        _ => {
            let shifted = along + up.div_euclid(8) * 5;
            (shifted.rem_euclid(10) < 2) && (up.rem_euclid(8) < 3)
        }
    };

    ramp.at(if motif { 2.2 } else { 3.3 } + t.grain(93, 24) * 0.5)
}

/// The floor covering of `room`.
fn ground(t: &Texel, room: &Room) -> Rgb {
    let [x, z] = t.at();
    match room.kind {
        RoomKind::Landing | RoomKind::Corridor => stair(t),
        RoomKind::Living | RoomKind::Bedroom | RoomKind::Tower => parquet(t, [x, z]),
        RoomKind::Bath | RoomKind::InnerKitchen | RoomKind::Washroom | RoomKind::Toilets => {
            let dark = (x.div_euclid(4) + z.div_euclid(4)).rem_euclid(2) == 0;
            if dark {
                ENAMELS[3].at(1.8)
            } else {
                CHALK.at(2.4)
            }
        }
        // Linoleum with a faint check.
        _ => {
            let dark = (x.div_euclid(6) + z.div_euclid(6)).rem_euclid(2) == 0;
            palette::WOOD.at(if dark { 2.0 } else { 2.7 } + t.grain(94, 10) * 0.4)
        }
    }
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
