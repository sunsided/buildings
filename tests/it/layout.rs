//! Rooms, doors and windows.

use std::collections::{BTreeMap, BTreeSet};

use buildings::building::OpeningKind;
use buildings::plan::RoomKind;

use crate::{add_ons, samples};

#[test]
fn the_same_seed_gives_the_same_building() {
    for building in samples() {
        let again = add_ons::with(building.spec, building.design.add_ons);

        assert_eq!(building.solids, again.solids);
        assert_eq!(building.rooms, again.rooms);
    }
}

#[test]
fn rooms_do_not_overlap() {
    for building in samples() {
        let volumes: Vec<_> = building.rooms.iter().flat_map(|r| &r.volumes).collect();
        for (i, a) in volumes.iter().enumerate() {
            for b in &volumes[i + 1..] {
                assert_eq!(a.intersect(b), None, "{:?}", building.spec);
            }
        }
    }
}

#[test]
fn every_room_is_reachable_from_its_stairwell() {
    for building in samples() {
        let stairs = (0..)
            .zip(&building.rooms)
            .filter(|(_, r)| r.kind == RoomKind::Stair);
        let mut reached: BTreeSet<u32> = stairs.map(|(i, _)| i).collect();
        let mut before = 0;
        while reached.len() > before {
            before = reached.len();
            for door in &building.doors {
                // `None` is the gallery, which every stairwell opens to.
                if door
                    .rooms
                    .iter()
                    .any(|r| r.is_none_or(|r| reached.contains(&r)))
                {
                    reached.extend(door.rooms.iter().flatten());
                }
            }
        }

        assert_eq!(reached.len(), building.rooms.len(), "{:?}", building.spec);
    }
}

#[test]
fn doorways_are_free_and_touch_both_rooms() {
    for building in samples() {
        for door in &building.doors {
            for room in door.rooms.into_iter().flatten() {
                let volumes = &building.rooms[room as usize].volumes;
                let reach = door.bounds.grown(1);
                assert!(volumes.iter().any(|v| v.intersect(&reach).is_some()));
            }

            let filled = building
                .index
                .touching(&door.bounds)
                .into_iter()
                .find(|&i| {
                    let solid = &building.solids[i as usize];
                    !solid.material.passable() && solid.bounds.intersect(&door.bounds).is_some()
                });
            assert_eq!(filled, None, "{:?}: {:?}", building.spec, door.bounds);
        }
    }
}

#[test]
fn every_window_lights_one_room() {
    for building in samples() {
        for opening in &building.openings {
            let behind = building.behind(opening);
            let lit = building.rooms.iter().filter(|r| {
                r.volumes
                    .iter()
                    .any(|v| v.intersect(&behind) == Some(behind))
            });
            let kinds: Vec<_> = lit.map(|r| r.kind).collect();

            assert_eq!(kinds.len(), 1, "{:?}: {opening:?}", building.spec);
            let stair = matches!(
                opening.kind,
                OpeningKind::StairWindow | OpeningKind::StreetDoor
            );
            if opening.kind != OpeningKind::GalleryDoor {
                assert_eq!(kinds[0] == RoomKind::Stair, stair, "{opening:?}");
            }
        }
    }
}

#[test]
fn living_rooms_bedrooms_and_kitchens_have_windows() {
    for building in samples() {
        for room in &building.rooms {
            if !matches!(
                room.kind,
                RoomKind::Living | RoomKind::Bedroom | RoomKind::Kitchen
            ) {
                continue;
            }

            let lit = building.openings.iter().any(|o| {
                let behind = building.behind(o);
                room.volumes.iter().any(|v| v.intersect(&behind).is_some())
            });
            assert!(lit, "{room:?}");
        }
    }
}

#[test]
fn balconies_stand_above_each_other() {
    for building in samples() {
        let mut storeys: BTreeMap<i32, BTreeSet<_>> = BTreeMap::new();
        for door in &building.openings {
            if door.kind == OpeningKind::BalconyDoor {
                let places = storeys.entry(door.y[0]).or_default();
                places.insert((door.far, door.x));
            }
        }

        let places: BTreeSet<_> = storeys.into_values().collect();
        assert!(places.len() <= 1, "{:?}: {places:?}", building.spec);
    }
}
