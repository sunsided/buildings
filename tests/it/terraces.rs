//! Storeys that step back, so that one walks out on the roof below, and a tunnel through the lowest ones.

use buildings::building::Building;
use buildings::plan::{OUTER, RoomKind};
use buildings::spec::{Kind, Spec};
use buildings::units::{IBox, float};
use buildings::walk::Walker;
use glam::{Vec2, Vec3};

use crate::walking::go;

/// The house over the motorway with two sections.
fn house() -> Building {
    Building::generate(Spec::usual(Kind::Schlangenbader, 17))
}

/// The middle of a box, seen from above.
fn middle(bounds: &IBox) -> Vec2 {
    let sum = (bounds.min + bounds.max).as_vec3() * 0.5;
    Vec2::new(sum.x, sum.z)
}

#[test]
fn only_the_house_over_the_motorway_steps_back() {
    for kind in Kind::ALL {
        let building = Building::generate(Spec::usual(kind, 17));
        let steps = building.design.steps().len();
        let stepped = kind == Kind::Schlangenbader;

        assert_eq!(steps > 1, stepped, "{kind:?}");
        assert_eq!(!building.design.levels.is_empty(), stepped, "{kind:?}");
    }
}

#[test]
fn storeys_step_back_on_both_sides_and_never_out_again() {
    let design = house().design;
    for storey in 1..design.storeys {
        let [below, above] = [storey - 1, storey].map(|s| design.insets(s));
        assert!(above[0] >= below[0] && above[1] >= below[1], "{storey}");
    }

    let terraces = (0..design.storeys).filter(|s| design.has_terrace(*s, false));
    assert_eq!(terraces.count(), 5);
}

#[test]
fn one_walks_from_the_living_room_out_on_every_terrace() {
    let building = house();
    let design = &building.design;
    let mut visited = 0;
    for door in &building.doors {
        let [None, Some(room)] = door.rooms else {
            continue;
        };
        let room = &building.rooms[room as usize];
        let storey = room.storey.expect("a room of a flat");
        assert_eq!(room.kind, RoomKind::Living);
        assert!(design.has_terrace(storey, door.bounds.min.z > building.depth() / 2));
        if room.section > 0 {
            continue;
        }

        let inside = middle(&room.volumes[0]);
        let start = Vec3::new(inside.x, float(door.bounds.min.y), inside.y);
        let mut walker = Walker::new(building.bend.to_world(start));
        let way = middle(&door.bounds);
        go(&mut walker, &building, Vec2::new(way.x, inside.y));
        let at_door = go(&mut walker, &building, way);
        // A step beyond the wall, out on the terrace.
        let out = if way.y < inside.y { -12.0 } else { 12.0 };
        let level = go(&mut walker, &building, way + Vec2::new(0.0, out));
        let along = go(&mut walker, &building, way + Vec2::new(-30.0, out));

        let floor = float(door.bounds.min.y);
        for height in [at_door, level, along] {
            assert!((height - floor).abs() < 0.1, "{height} on {floor}");
        }
        let terrace = Vec3::new(way.x - 30.0, floor, way.y + out);
        // The feet, which decide how the eye adapts, and the eye.
        assert!(!building.is_indoors(terrace), "{terrace}");
        assert!(!building.is_indoors(terrace + Vec3::Y * 20.0), "{terrace}");
        visited += 1;
    }

    // Five storeys with terraces on both sides, of four and of five flats.
    assert_eq!(visited, 5 * 9);
}

#[test]
fn the_tunnel_is_open_from_end_to_end_and_has_no_rooms() {
    let building = house();
    let tubes: Vec<_> = building
        .passages
        .iter()
        .filter(|p| p.min.y < OUTER)
        .collect();
    let volumes = building.rooms.iter().flat_map(|room| &room.volumes);
    for volume in volumes {
        let crossed = building
            .passages
            .iter()
            .find(|p| p.intersect(volume).is_some());
        assert_eq!(crossed, None, "{volume:?}");
    }

    let length = float(building.length());
    let mut through = 0;
    for tube in tubes.iter().filter(|tube| tube.min.x == 0) {
        let z = middle(tube).y;
        let mut walker = Walker::new(building.bend.to_world(Vec3::new(-40.0, 0.0, z)));
        let level = go(&mut walker, &building, Vec2::new(length + 40.0, z));

        assert!(level < 2.0, "at {level}");
        through += 1;
    }
    assert_eq!(through, 2);

    // Up to the floor of the first flats, as high as two storeys.
    let design = &building.design;
    let ceiling = design.plinth + 2 * design.storey_height - 2;
    let highest = building.passages.iter().map(|p| p.max.y).max();
    assert_eq!(highest, Some(ceiling));
}
