//! A scripted visitor walks through the building.

use buildings::building::Building;
use buildings::plan::RoomKind;
use buildings::units::{IBox, float};
use buildings::walk::Walker;
use glam::{Vec2, Vec3};

use crate::samples;

/// Walk in a straight line to `goal` (building space: x and z); returns the height reached.
///
/// # Panics
///
/// If something is in the way.
fn go(walker: &mut Walker, building: &Building, goal: Vec2) -> f32 {
    const STEP: f32 = 0.04;
    for _ in 0..2000 {
        let here = building.bend.to_local(walker.feet);
        let target = building.bend.to_world(Vec3::new(goal.x, here.y, goal.y));
        let way = Vec2::new(target.x - walker.feet.x, target.z - walker.feet.z);
        if way.length() < STEP {
            return here.y;
        }

        walker.walk(building, way.normalize() * STEP, 1.0 / 60.0);
    }

    let here = building.bend.to_local(walker.feet);
    panic!("stuck at {here} on the way to {goal}");
}

/// The middle of a box, seen from above.
fn middle(bounds: &IBox) -> Vec2 {
    let sum = (bounds.min + bounds.max).as_vec3() * 0.5;
    Vec2::new(sum.x, sum.z)
}

#[test]
fn a_visitor_gets_from_the_street_into_every_top_floor_flat() {
    for building in samples() {
        let stair = building.rooms.iter().find(|r| r.kind == RoomKind::Stair);
        let well = stair.expect("a stairwell").volumes[0];
        let [left, right] = [float(well.min.x + 14), float(well.max.x - 12)];
        let centre = float(well.min.x + well.max.x) * 0.5;
        let half = 14.0;
        let landing = float(well.max.z - 10);
        let start = building.bend.to_world(Vec3::new(centre, 0.0, -30.0));
        let mut walker = Walker::new(start);

        go(&mut walker, &building, Vec2::new(centre, half));
        go(&mut walker, &building, Vec2::new(right, half));
        let mut level = go(&mut walker, &building, Vec2::new(right, landing));
        for storey in 0..building.design.storeys {
            let floor = building.design.plinth + storey * building.design.storey_height;
            assert!(
                (level - float(floor)).abs() < 0.1,
                "at {level}, not {floor}"
            );
            if storey + 1 < building.design.storeys {
                for goal in [
                    [left, landing],
                    [left, half],
                    [right, half],
                    [right, landing],
                ] {
                    level = go(&mut walker, &building, Vec2::from(goal));
                }
            }
        }

        visit_flats(&building, walker, level);
    }
}

/// From the landing at `level`, enter every flat there and come back.
fn visit_flats(building: &Building, walker: Walker, level: f32) {
    let on_landing = building.doors.iter().filter(|d| {
        let kinds = d.rooms.map(|r| &building.rooms[r as usize]);
        kinds
            .iter()
            .any(|r| r.kind == RoomKind::Stair && r.section == 0)
            && (float(d.bounds.min.y) - level).abs() < 0.1
    });
    let mut visited = 0;
    for door in on_landing {
        let mut guest = walker;
        let here = building.bend.to_local(guest.feet);
        let way = middle(&door.bounds);
        let sideways = door.bounds.size().x == 2;
        let turn = if sideways {
            Vec2::new(here.x, way.y)
        } else {
            Vec2::new(way.x, here.z)
        };
        go(&mut guest, building, turn);
        let beyond = way + (way - turn).normalize() * 8.0;
        let reached = go(&mut guest, building, beyond);

        assert!((reached - level).abs() < 0.1, "fell to {reached}");
        visited += 1;
    }

    assert!(visited >= 2, "only {visited} flats on the landing");
}

#[test]
fn walls_stop_a_visitor() {
    for building in samples() {
        let outside = building.bend.to_world(Vec3::new(20.0, 0.0, -30.0));
        let mut walker = Walker::new(outside);
        let into = building.bend.to_world(Vec3::new(20.0, 0.0, 60.0)) - outside;
        for _ in 0..600 {
            walker.walk(
                &building,
                Vec2::new(into.x, into.z).normalize() * 0.05,
                1.0 / 60.0,
            );
        }

        let here = building.bend.to_local(walker.feet);
        assert!(here.z < 0.0, "walked through the wall to {here}");
    }
}
