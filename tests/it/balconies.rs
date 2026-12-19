//! One steps out of a room onto its balcony or loggia, and stands outdoors there.

use buildings::building::{Building, OpeningKind};
use buildings::spec::{Kind, Spec};
use buildings::units::float;
use buildings::walk::Walker;
use glam::{Vec2, Vec3};

use crate::walking::go;

/// Of every type with balconies, walk out through the first few balcony doors and along the balcony.
#[test]
fn one_walks_out_on_every_balcony() {
    let mut types = 0;
    for kind in Kind::ALL {
        let building = Building::generate(Spec::usual(kind, 17));
        let doors = building
            .openings
            .iter()
            .filter(|o| o.kind == OpeningKind::BalconyDoor);
        let doors: Vec<_> = doors.filter(|o| !o.end).take(4).collect();
        types += usize::from(!doors.is_empty());
        for door in doors {
            walk_out(&building, door);
        }
    }

    assert!(types > 10, "only {types} types with balcony doors");
}

/// From the room behind `door`, out through it and half a step along the balcony.
fn walk_out(building: &Building, door: &buildings::building::Opening) {
    let kind = building.spec.kind;
    // The door has a sill of two units.
    let floor = door.y[0] - 2;
    let behind = building.behind(door);
    let across = float(behind.min.z);
    let outwards = if door.far { 1.0 } else { -1.0 };
    let along = float(door.x[0] + door.x[1]) * 0.5;
    let inside = Vec2::new(along, across - outwards * 8.0);
    let out = Vec2::new(
        along,
        across + outwards * float(building.design.balcony_depth / 2 + 6),
    );

    let start = Vec3::new(inside.x, float(floor), inside.y);
    let mut walker = Walker::new(building.bend.to_world(start));
    let at_door = go(&mut walker, building, Vec2::new(along, across));
    let level = go(&mut walker, building, out);
    assert!(
        (level - float(floor)).abs() < 0.1,
        "{kind:?}: {level} on {floor}, {at_door}"
    );

    let feet = Vec3::new(out.x, float(floor), out.y);
    assert!(!building.is_indoors(feet), "{kind:?}: {feet}");
}
