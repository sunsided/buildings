//! Kitchens, washrooms and toilets for a whole storey. No type has any yet.

use buildings::building::{Building, Door, Room};
use buildings::paint::Pane;
use buildings::plan::{RoomKind, SectionPlan};
use buildings::solids::{Material, Solid};
use buildings::units::{Dir, float};
use buildings::walk::Walker;
use glam::{Vec2, Vec3};

use crate::corridor::house_of;
use crate::walking::go;

/// The kinds of rooms that are furnished if they belong to no flat.
const KINDS: [RoomKind; 3] = [RoomKind::Kitchen, RoomKind::Washroom, RoomKind::Toilets];

/// Single rooms `A` to `D` and one of each shared kind, drawn as in `map`.
fn plan(cols: &[i32], rows: &[i32], map: &[&str]) -> SectionPlan {
    let rooms = (1..).zip("ABCD".chars().filter(|key| map.concat().contains(*key)));
    let rooms = rooms.map(|(flat, key)| (key, flat, RoomKind::Living));
    let shared = [
        ('S', RoomKind::Stair),
        ('-', RoomKind::Corridor),
        ('K', RoomKind::Kitchen),
        ('W', RoomKind::Washroom),
        ('t', RoomKind::Toilets),
    ];

    SectionPlan {
        cols: cols.to_vec(),
        rows: rows.to_vec(),
        map: map.iter().map(|row| (*row).to_owned()).collect(),
        legend: rooms
            .chain(shared.map(|(key, kind)| (key, 0, kind)))
            .collect(),
        balconies: String::new(),
        bends: Vec::new(),
    }
}

/// A house where they open from a corridor, and one where they do from a gallery.
pub fn houses() -> [Building; 2] {
    let corridor = plan(&[54, 54, 52, 54], &[88, 28, 80], &["AKSB", "----", "CWtD"]);
    let gallery = plan(&[64, 54, 54, 52, 54, 54], &[100], &["AWKStB"]);

    [house_of(corridor, None, 2), house_of(gallery, Some(24), 2)]
}

/// The shared rooms of `building` with their only doors.
fn shared_rooms(building: &Building) -> Vec<(&Room, &Door)> {
    let rooms = (0..).zip(&building.rooms);
    let shared = rooms.filter(|(_, r)| r.flat.is_none() && KINDS.contains(&r.kind));

    shared
        .map(|(number, room)| {
            let doors = building.doors.iter();
            let own: Vec<_> = doors.filter(|d| d.rooms.contains(&Some(number))).collect();
            assert_eq!(own.len(), 1, "{room:?}");
            (room, own[0])
        })
        .collect()
}

/// All boxes of `material` in `room`.
fn inside<'a>(
    building: &'a Building,
    room: &'a Room,
    material: Material,
) -> impl Iterator<Item = &'a Solid> {
    let own = building
        .solids
        .iter()
        .filter(move |s| s.material == material);

    own.filter(|s| room.volumes[0].intersect(&s.bounds) == Some(s.bounds))
}

#[test]
fn shared_rooms_open_from_corridors_and_galleries_on_every_storey() {
    for building in houses() {
        let rooms = shared_rooms(&building);
        let places = building.design.storeys * building.spec.sections;
        assert_eq!(rooms.len(), KINDS.len() * usize::try_from(places).unwrap());
        for (_, door) in rooms {
            let others = door
                .rooms
                .map(|r| r.map(|r| building.rooms[r as usize].kind));
            let is_way = |kind| matches!(kind, None | Some(RoomKind::Corridor));
            assert!(others.into_iter().any(is_way), "{others:?}");
        }
    }
}

/// Flats have none, and neither have the windows of shared rooms any curtains.
#[test]
fn only_shared_rooms_are_furnished() {
    for building in houses() {
        let rooms = shared_rooms(&building);
        for (room, _) in &rooms {
            let pieces = inside(&building, room, Material::Enamel).count();
            assert!(pieces >= 3, "{pieces} in {room:?}");
        }

        let furniture = building.solids.iter();
        for piece in furniture.filter(|s| s.material == Material::Enamel) {
            let is_in = |(room, _): &(&Room, &Door)| {
                room.volumes[0].intersect(&piece.bounds) == Some(piece.bounds)
            };
            assert!(rooms.iter().any(is_in), "{piece:?}");
        }

        for window in building
            .solids
            .iter()
            .filter(|s| s.material == Material::Window)
        {
            let reach = window.bounds.grown(2);
            let mut near = building
                .rooms
                .iter()
                .filter(|r| r.volumes.iter().any(|v| v.intersect(&reach).is_some()));
            let is_bare = Pane::of(&building, window, Dir::ZNeg) == Some(Pane::Stairwell);
            let is_end = window.bounds.size().x < window.bounds.size().z;
            assert!(
                is_end || is_bare == near.any(|r| r.flat.is_none()),
                "{window:?}"
            );
        }
    }
}

/// Someone who comes in through the door can walk up to every sink, stove and toilet.
#[test]
fn one_can_walk_to_all_furniture() {
    for building in houses() {
        for (room, door) in shared_rooms(&building) {
            let space = room.volumes[0];
            let middle = |a: i32, b: i32| float(a + b) * 0.5;
            let centre = middle(space.min.z, space.max.z);
            let door_at = Vec2::new(
                middle(door.bounds.min.x, door.bounds.max.x),
                middle(door.bounds.min.z, door.bounds.max.z),
            );
            let inwards = (centre - door_at.y).signum();
            let pieces: Vec<_> = inside(&building, room, Material::Enamel).collect();
            let aisle = aisle(room, &pieces);
            let floor = float(space.min.y);
            let outside = Vec3::new(door_at.x, floor, door_at.y - inwards * 8.0);
            let mut walker = Walker::new(building.bend.to_world(outside));
            let entrance = door_at.y + inwards * 9.0;
            go(&mut walker, &building, Vec2::new(door_at.x, entrance));
            go(&mut walker, &building, Vec2::new(aisle, entrance));

            for piece in pieces {
                // The last rim of a sink touches the wall.
                let at = middle(piece.bounds.min.z, piece.bounds.max.z);
                let at = at.clamp(float(space.min.z + 8), float(space.max.z - 8));
                go(&mut walker, &building, Vec2::new(aisle, at));
                let is_after = float(piece.bounds.min.x) > aisle;
                let front = if is_after {
                    float(piece.bounds.min.x) - 6.0
                } else {
                    float(piece.bounds.max.x) + 6.0
                };
                let mut guest = walker;
                let level = go(&mut guest, &building, Vec2::new(front, at));
                assert!((level - floor).abs() < 0.1, "at {level} before {piece:?}");
            }
        }
    }
}

/// Where one walks in `room`: between two rows of `pieces`, or between one and the wall opposite.
fn aisle(room: &Room, pieces: &[&Solid]) -> f32 {
    /// Cubicles are deeper than what stands in them, and walls take some space.
    const SLACK: i32 = 12;
    let [low, high] = [room.volumes[0].min.x, room.volumes[0].max.x];
    let centre = i32::midpoint(low, high);
    let left = pieces.iter().filter(|p| p.bounds.max.x < centre);
    let right = pieces.iter().filter(|p| p.bounds.min.x > centre);
    let left = left.map(|p| p.bounds.max.x).max();
    let right = right.map(|p| p.bounds.min.x).min();

    float(match (left, right) {
        (None, Some(_)) => low + SLACK,
        (Some(_), None) => high - SLACK,
        _ => centre,
    })
}
