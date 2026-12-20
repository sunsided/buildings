//! Which lamp lights what at night.
//!
//! Every room has a lamp, told apart by its number, and so has every stairwell. The lamps do not give
//! real light, there are far too many: shaders let the windows glow, and the walls of rooms behind
//! them. Whether one is on at some moment only depends on its number, the house and the time, see
//! `lamps.wgsl`. So a window stays lit or dark however its house is drawn: from meshes of its own,
//! from shared parts or as a plain box.

use std::collections::HashSet;

use glam::{IVec3, Vec3};

use crate::building::{Building, Room};
use crate::noise;
use crate::plan::{OUTER, RoomKind};
use crate::solids::{Material, Solid};
use crate::units::{IBox, metres};

/// The number of no lamp at all.
pub const NONE: u8 = 0;

/// The lowest number of a stairwell; below are those of rooms. `lamps.wgsl` has the same number.
pub const STAIRS: u8 = 200;

/// From here on the number of a house says that all of it is dark, but for the lamp with the number that
/// comes on top. `lamps.wgsl` has the same number.
pub const QUIET: i32 = 8192;

/// The lowest number of the lamps of corridors, which are lit all night; below are those of stairwells.
/// `lamps.wgsl` has the same number.
pub const CORRIDORS: u8 = 240;

/// Stairwells with different numbers.
const STAIRWELLS: i32 = (CORRIDORS - STAIRS) as i32;

/// Corridors with different numbers, one per storey. The far picture of a house needs 255 for what is no
/// window.
const CORRIDOR_STOREYS: i32 = 255 - CORRIDORS as i32;

/// The number of the lamp in the room with that index in [`Building::rooms`]. Where people may have a
/// television it is odd.
#[must_use]
pub fn in_room(building: &Building, room: u32) -> u8 {
    let Room {
        kind,
        section,
        storey,
        ..
    } = building.rooms[room as usize];
    match kind {
        RoomKind::Stair | RoomKind::Lift | RoomKind::Landing => {
            in_stairwell(building.stairwells_before + section)
        }
        // The same from end to end, and not that of a stairwell.
        RoomKind::Corridor => in_corridor(storey.unwrap_or(0)),
        RoomKind::Tower | RoomKind::Passage | RoomKind::Undercroft => NONE,
        _ => {
            let own = noise::mix(noise::mix(building.spec.seed, 80), room);
            let pair = u8::try_from(own % u32::from(STAIRS / 2 - 1)).unwrap_or_default();

            2 * pair + if kind == RoomKind::Living { 1 } else { 2 }
        }
    }
}

/// The number of the lamp in the stairwell of a section, counted through all blocks. After
/// [`STAIRWELLS`] they start over.
fn in_stairwell(section: i32) -> u8 {
    STAIRS + u8::try_from(section.rem_euclid(STAIRWELLS)).unwrap_or_default()
}

/// The number of the lamps in the corridors of a storey. After [`CORRIDOR_STOREYS`] they start over.
fn in_corridor(storey: i32) -> u8 {
    CORRIDORS + u8::try_from(storey.rem_euclid(CORRIDOR_STOREYS)).unwrap_or_default()
}

/// The number of the lamp that shines through `solid` at whoever is outside: [`NONE`] unless it has
/// glass with a room behind it.
#[must_use]
pub fn behind(building: &Building, solid: &Solid) -> u8 {
    let has_glass = matches!(
        solid.material,
        Material::Window | Material::BalconyDoor | Material::StreetDoor
    );
    if !has_glass {
        return NONE;
    }

    let bounds = solid.bounds;
    if building.in_stairwell(&bounds) {
        return in_stairwell(building.stairwells_before + building.section_at(&bounds));
    }

    room_behind(building, solid).map_or(NONE, |number| in_room(building, number))
}

/// The room behind the glass of `solid`, an index into [`Building::rooms`]: the nearest one of its
/// section, as the panes of a glazed balcony stand apart from it. `None` if the section has no room.
#[must_use]
pub fn room_behind(building: &Building, solid: &Solid) -> Option<u32> {
    let bounds = solid.bounds;
    let middle = (bounds.min + bounds.max) / 2;
    let section = building.section_at(&bounds);
    let rooms = (0..).zip(&building.rooms);
    let near = rooms
        .filter(|(_, room)| room.section == section)
        .filter_map(|(number, room)| Some((nearest(room, middle)?.0, number)));

    near.min().map(|(_, number)| number)
}

/// The volume of `room` nearest to `p`, with how far it is, in units along the axes.
#[must_use]
pub fn nearest(room: &Room, p: IVec3) -> Option<(i32, IBox)> {
    let far = |v: &IBox| (p.clamp(v.min, v.max - 1) - p).abs().element_sum();

    room.volumes
        .iter()
        .map(|v| (far(v), *v))
        .min_by_key(|(far, _)| *far)
}

/// A window that can be lit alone.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct LoneWindow {
    /// The lamp behind it, which shines through no other one.
    pub lamp: u8,
    /// Its middle, in metres in the world of the building.
    pub middle: Vec3,
    /// A place a metre in front of that.
    pub front: Vec3,
}

/// One of the windows on the entrance side of `building` that can be lit alone. `None` if there is none,
/// as in very large ones. The same as picking from [`lone_windows`].
#[must_use]
pub fn lone_window(building: &Building, seed: u32) -> Option<LoneWindow> {
    pick(&lone_windows(building), seed)
}

/// The one of `windows`, as [`lone_windows`] found them, that `seed` picks.
#[must_use]
pub fn pick(windows: &[LoneWindow], seed: u32) -> Option<LoneWindow> {
    windows.get(seed as usize % windows.len().max(1)).copied()
}

/// All windows on the entrance side of `building` that can be lit alone. That takes too long for a
/// frame.
///
/// Of a house with wings they are those of the first block, but no window of the others shares their
/// lamp.
#[must_use]
pub fn lone_windows(building: &Building) -> Vec<LoneWindow> {
    let solids = building.solids.iter();
    let lamps = solids.map(|solid| (solid, behind(building, solid)));
    let lamps: Vec<_> = lamps.filter(|(_, lamp)| *lamp != NONE).collect();
    let wings = building.wings.iter();
    let others = wings.flat_map(|(_, wing)| wing.solids.iter().map(|solid| behind(wing, solid)));
    let others: HashSet<u8> = others.collect();
    let is_alone = |lamp: u8| {
        let own = lamps.iter().filter(|(_, other)| *other == lamp);
        own.count() == 1 && !others.contains(&lamp)
    };
    let is_fit = |(solid, lamp): &&(&Solid, u8)| {
        solid.material == Material::Window
            && solid.bounds.max.z <= OUTER
            && *lamp < STAIRS
            && is_alone(*lamp)
    };
    let window = |(solid, lamp): &&(&Solid, u8)| {
        let [low, high] = solid.bounds.corners();
        let middle = (low + high) * 0.5;

        LoneWindow {
            lamp: *lamp,
            middle: building.bend.to_world(middle),
            front: building.bend.to_world(middle - Vec3::Z / metres(1)),
        }
    };

    lamps
        .iter()
        .filter(is_fit)
        .map(|fit| window(&fit))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::building::OpeningKind;
    use crate::spec::{Kind, Spec};

    #[test]
    fn every_window_has_the_lamp_of_its_room() {
        let houses = Kind::ALL.map(|kind| Building::generate(Spec::usual(kind, 17)));
        let blocks = houses.iter().flat_map(Building::blocks);
        for building in blocks.map(|(_, block)| block.clone()) {
            let kind = building.spec.kind;
            let windows = building.solids.iter().filter(|s| {
                matches!(
                    s.material,
                    Material::Window | Material::BalconyDoor | Material::StreetDoor
                )
            });
            let lamps: Vec<u8> = windows.map(|window| behind(&building, window)).collect();
            assert!(lamps.iter().all(|lamp| (1..255).contains(lamp)), "{kind:?}");

            // A hall that is open to a corridor has windows as rooms have, but the lamp of the corridor.
            let rooms = (0..).zip(&building.rooms);
            let corridors = rooms.filter(|(_, room)| room.kind == RoomKind::Corridor);
            let corridors: HashSet<u8> = corridors.map(|(i, _)| in_room(&building, i)).collect();
            let is_of_stairs = |lamp: &&u8| **lamp >= STAIRS && !corridors.contains(lamp);
            let of_stairs = lamps.iter().filter(is_of_stairs).count();
            let in_rooms = building
                .openings
                .iter()
                .filter(|o| matches!(o.kind, OpeningKind::Window | OpeningKind::BalconyDoor));
            assert!(in_rooms.count() <= lamps.len() - of_stairs, "{kind:?}");
            // Hardly any two rooms next to each other go on and off together.
            let windows = building.solids.iter();
            let windows = windows.filter(|s| s.material == Material::Window);
            let lamps: Vec<u8> = windows.map(|window| behind(&building, window)).collect();
            let same = lamps.windows(2).filter(|l| l[0] == l[1] && l[0] < STAIRS);
            assert!(same.count() * 2 < lamps.len().max(1), "{kind:?}");
        }
    }

    /// The lobbies beside a landing go on and off with the stairwell.
    #[test]
    fn lobbies_have_the_lamp_of_the_stairwell() {
        let building = Building::generate(Spec::usual(Kind::Ugsarmal, 17));
        let rooms = (0..).zip(&building.rooms);
        let lobbies = rooms.filter(|(_, room)| room.kind == RoomKind::Landing);
        let lamps: Vec<u8> = lobbies.map(|(i, _)| in_room(&building, i)).collect();

        // Two on each storey.
        assert_eq!(lamps.len(), 4 * 9 * 2);
        assert!(lamps.iter().all(|lamp| *lamp >= STAIRS));
    }

    /// Nobody walks from one to the other, so they do not go on and off together.
    #[test]
    fn stairwells_of_different_blocks_have_lamps_of_their_own() {
        for kind in Kind::ALL {
            let building = Building::generate(Spec::usual(kind, 17));
            let mut lamps = HashSet::new();
            for (_, block) in building.blocks() {
                let rooms = (0..).zip(&block.rooms);
                let wells = rooms.filter(|(_, room)| room.kind == RoomKind::Stair);
                for (number, room) in wells {
                    let lamp = in_room(block, number);
                    assert!(lamps.insert(lamp), "{kind:?}: {lamp}");

                    // Its windows and doors say the same.
                    let panes = block.solids.iter().filter(|solid| {
                        let x = i32::midpoint(solid.bounds.min.x, solid.bounds.max.x);
                        block.in_stairwell(&solid.bounds)
                            && x.div_euclid(block.design.section.length()) == room.section
                    });
                    let mut behind = panes.map(|pane| behind(block, pane));
                    assert!(behind.all(|l| l == NONE || l == lamp), "{kind:?}");
                }
            }
        }
    }

    #[test]
    fn lone_windows_share_their_lamp_with_no_other() {
        let mut found = 0;
        for kind in Kind::ALL {
            let building = Building::generate(Spec::usual(kind, 17));
            for window in (0..5).filter_map(|seed| lone_window(&building, seed)) {
                let blocks = building.blocks();
                let lit = blocks.flat_map(|(_, block)| {
                    let solids = block.solids.iter();
                    solids.filter(move |s| behind(block, s) == window.lamp)
                });
                assert_eq!(lit.count(), 1, "{kind:?}");
                assert!((window.front.distance(window.middle) - 1.0).abs() < 0.2);
                let front = building.bend.to_local(window.front);
                assert!(!building.is_indoors(front), "{kind:?}: {front}");
                found += 1;
            }
        }

        // The largest ones have none, the house over the motorway among them, and neither has the Mark I
        // block, where each room has a door beside its window that the same lamp shines through.
        assert!(found >= 5 * (Kind::ALL.len() - 5), "{found}");
    }

    #[test]
    fn shaders_know_the_numbers() {
        let shader = include_str!("app/lamps.wgsl");
        assert!(shader.contains(&format!("const STAIRS: i32 = {STAIRS};")));
        assert!(shader.contains(&format!("const QUIET: i32 = {QUIET};")));
        assert!(shader.contains(&format!("const CORRIDORS: i32 = {CORRIDORS};")));
    }
}
