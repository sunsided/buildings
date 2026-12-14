//! A scripted visitor walks through the building.

use buildings::building::{Building, Door};
use buildings::plan::RoomKind;
use buildings::solids::pillars::is_pillar;
use buildings::spec::{Kind, Spec};
use buildings::units::{IBox, float};
use buildings::walk::Walker;
use glam::{Vec2, Vec3};

use crate::{samples, with_and_without_pillars};

/// Walk in a straight line to `goal` (building space: x and z); returns the height reached.
///
/// # Panics
///
/// If something is in the way.
pub fn go(walker: &mut Walker, building: &Building, goal: Vec2) -> f32 {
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
    panic!("{:?}: stuck at {here} on the way to {goal}", building.spec);
}

/// The middle of a box, seen from above.
fn middle(bounds: &IBox) -> Vec2 {
    let sum = (bounds.min + bounds.max).as_vec3() * 0.5;
    Vec2::new(sum.x, sum.z)
}

/// Where one walks in the stairwell of the first section.
struct Stairs {
    /// The middle between the flights.
    centre: f32,
    /// The middle of the flights up from a storey landing, and of those up from a half landing.
    flights: [f32; 2],
    /// The depth of the half landings.
    half: f32,
    /// The depth of the storey landings.
    landing: f32,
}

impl Stairs {
    /// Those of `building`.
    fn of(building: &Building) -> Self {
        let stair = building.rooms.iter().find(|r| r.kind == RoomKind::Stair);
        let well = stair.expect("a stairwell").volumes[0];
        let [front, back] = [float(well.min.z + 11), float(well.max.z - 10)];
        let has_gallery = building.design.gallery.is_some();
        let [half, landing] = if has_gallery {
            [back, front]
        } else {
            [front, back]
        };

        Self {
            centre: float(well.min.x + well.max.x) * 0.5,
            flights: [float(well.min.x + 14), float(well.max.x - 12)],
            half,
            landing,
        }
    }

    /// Someone who came in from the street to the landing of the ground floor, and its height.
    fn visitor(&self, building: &Building) -> (Walker, f32) {
        let mut start = Vec3::new(self.centre, 0.0, -50.0);
        if !building.wings.is_empty() {
            // Another block is in front. The way in is along the gallery, from the end of the house.
            start = Vec3::new(float(building.length()) + 40.0, 0.0, -12.0);
        }
        let mut walker = Walker::new(building.bend.to_world(start));
        if !building.wings.is_empty() {
            go(&mut walker, building, Vec2::new(self.centre, -12.0));
        }
        let [left, right] = self.flights;
        if building.design.gallery.is_some() {
            go(&mut walker, building, Vec2::new(self.centre, self.landing));
            let level = go(&mut walker, building, Vec2::new(left, self.landing));
            return (walker, level);
        }

        go(&mut walker, building, Vec2::new(self.centre, self.half));
        go(&mut walker, building, Vec2::new(right, self.half));
        let level = go(&mut walker, building, Vec2::new(right, self.landing));
        (walker, level)
    }
}

/// Fails unless `level` is the floor of `storey`.
fn assert_on_storey(building: &Building, level: f32, storey: i32) {
    let floor = float(building.design.plinth + storey * building.design.storey_height);
    assert!(
        (level - floor).abs() < 0.1,
        "{:?}: at {level}, not {floor}",
        building.spec
    );
}

#[test]
fn a_visitor_gets_from_the_street_into_every_top_floor_flat() {
    for building in samples().filter(|b| b.design.has_stairs()) {
        let stairs = Stairs::of(&building);
        let [left, right] = stairs.flights;
        let (mut walker, mut level) = stairs.visitor(&building);
        for storey in 0..building.design.storeys {
            assert_on_storey(&building, level, storey);
            if storey + 1 < building.design.storeys {
                for goal in [
                    [left, stairs.landing],
                    [left, stairs.half],
                    [right, stairs.half],
                    [right, stairs.landing],
                ] {
                    level = go(&mut walker, &building, Vec2::from(goal));
                }
            }
        }

        if building.design.gallery.is_some() {
            visit_along_gallery(&building, &stairs, walker, level);
        } else {
            visit_flats(&building, walker, level);
        }
    }
}

/// The first section's doors at `level` that lead into a room of `kind`.
fn doors_to(building: &Building, kind: RoomKind, level: f32) -> impl Iterator<Item = &Door> {
    let length = building.design.section.length();
    building.doors.iter().filter(move |d| {
        let mut rooms = d.rooms.iter().flatten();
        let is_outer = d.rooms.contains(&None) || rooms.clone().any(|&r| is_shared(building, r));
        rooms.any(|&r| building.rooms[r as usize].kind == kind)
            && is_outer
            && d.bounds.min.x < length
            && (float(d.bounds.min.y) - level).abs() < 0.1
    })
}

/// Whether the room is a stairwell, a lobby beside its landing or a corridor.
fn is_shared(building: &Building, room: u32) -> bool {
    building.rooms[room as usize].kind == RoomKind::Stair || is_lobby(building, Some(room))
}

/// From the landing at `level`, go through `door`; returns the height reached.
fn enter(building: &Building, guest: &mut Walker, door: &Door) -> f32 {
    let here = building.bend.to_local(guest.feet);
    let way = middle(&door.bounds);
    let sideways = door.bounds.size().x == 2;
    let turn = if sideways {
        Vec2::new(here.x, way.y)
    } else {
        Vec2::new(way.x, here.z)
    };
    go(guest, building, turn);

    go(guest, building, way + (way - turn).normalize() * 8.0)
}

/// The door at `level` from the stairwell to the lobby or corridor that `door` leads from, if it does.
fn door_to_lobby<'a>(building: &'a Building, door: &Door, level: f32) -> Option<&'a Door> {
    let is_open = |d: &Door| d.rooms.iter().flatten().all(|&r| is_shared(building, r));
    let lobbies = doors_to(building, RoomKind::Landing, level);
    let corridors = doors_to(building, RoomKind::Corridor, level);
    let mut lobbies = lobbies.chain(corridors).filter(|d| is_open(d));

    lobbies.find(|d| {
        d.rooms
            .iter()
            .any(|&r| is_lobby(building, r) && door.rooms.contains(&r))
    })
}

/// Whether the room is a lobby beside a landing, or a corridor.
fn is_lobby(building: &Building, room: Option<u32>) -> bool {
    let kind = room.map(|r| building.rooms[r as usize].kind);

    matches!(kind, Some(RoomKind::Landing | RoomKind::Corridor))
}

/// From the landing at `level`, enter every flat there and come back.
fn visit_flats(building: &Building, walker: Walker, level: f32) {
    let mut visited = 0;
    let halls = doors_to(building, RoomKind::Hall, level);
    for door in halls.chain(doors_to(building, RoomKind::Living, level)) {
        let mut guest = walker;
        if let Some(lobby) = door_to_lobby(building, door, level) {
            enter(building, &mut guest, lobby);
        }
        let reached = enter(building, &mut guest, door);

        assert!((reached - level).abs() < 0.1, "fell to {reached}");
        visited += 1;
    }

    let plan = &building.design.section;
    let flats = plan.legend.iter().map(|(_, flat, _)| *flat).max();
    assert_eq!(Some(visited), flats, "{:?}", building.spec);
}

/// Whether the door to the gallery is that of a flat.
fn is_private(building: &Building, door: &Door) -> bool {
    let mut rooms = door.rooms.iter().flatten();

    rooms.all(|&r| building.rooms[r as usize].flat.is_some())
}

/// From the landing at `level`, enter every flat along the gallery.
fn visit_along_gallery(building: &Building, stairs: &Stairs, mut walker: Walker, level: f32) {
    go(
        &mut walker,
        building,
        Vec2::new(stairs.centre, stairs.landing),
    );
    go(&mut walker, building, Vec2::new(stairs.centre, -12.0));
    let mut visited = 0;
    let plan = &building.design.section;
    let entered = [RoomKind::Hall, RoomKind::Living, RoomKind::Kitchen];
    for door in entered
        .map(|kind| doors_to(building, kind, level))
        .into_iter()
        .flatten()
        .filter(|door| is_private(building, door))
    {
        let x = middle(&door.bounds).x;
        let mut guest = walker;
        go(&mut guest, building, Vec2::new(x, -12.0));
        let reached = go(&mut guest, building, Vec2::new(x, 10.0));

        assert!((reached - level).abs() < 0.1, "fell to {reached}");
        visited += 1;
    }

    let flats = plan.legend.iter().map(|(_, flat, _)| *flat).max();
    assert_eq!(Some(visited), flats);
}

#[test]
fn every_lift_goes_to_the_top_and_back() {
    for building in samples().filter(|b| b.design.has_stairs()) {
        let stairs = Stairs::of(&building);
        let (walker, ground) = stairs.visitor(&building);
        let top = building.design.storeys - 1;
        for door in doors_to(&building, RoomKind::Lift, ground) {
            let mut guest = walker;
            assert!(!guest.ride(&building, 1), "rode without a lift");

            let landing = Vec2::new(stairs.centre, stairs.landing);
            go(&mut guest, &building, landing);
            enter(&building, &mut guest, door);
            assert!(!guest.ride(&building, -1), "rode into the ground");
            assert!(guest.ride(&building, top));
            let level = go(&mut guest, &building, landing);
            assert_on_storey(&building, level, top);
        }

        let mut rooms = building.blocks().flat_map(|(_, block)| &block.rooms);
        let has_lift = rooms.any(|r| r.kind == RoomKind::Lift);
        assert!(has_lift || building.design.storeys <= 6);
    }
}

#[test]
fn one_can_walk_around_a_ring_and_through_its_passages() {
    let building = Building::generate(Spec::usual(Kind::RingHouse, 1));
    let length = float(building.length());
    let yard = |x: f32| Vec2::new(x.rem_euclid(length), -40.0);
    let mut walker = Walker::new(building.bend.to_world(Vec3::new(10.0, 0.0, -40.0)));
    for step in 1..=52 {
        go(
            &mut walker,
            &building,
            yard(10.0 + float(step) * length / 52.0),
        );
    }

    assert_eq!(building.passages.len(), 5);
    for passage in &building.passages {
        let x = middle(passage).x;
        let mut guest = Walker::new(building.bend.to_world(Vec3::new(x, 0.0, -40.0)));
        let level = go(
            &mut guest,
            &building,
            Vec2::new(x, float(building.depth()) + 40.0),
        );
        assert!(level.abs() < 0.1, "at {level}");
    }
}

/// Walk straight ahead from `from` to the same place on the other side of the house; returns where that
/// ends.
fn cross(building: &Building, from: Vec2) -> Vec3 {
    let start = Vec3::new(from.x, 0.0, from.y);
    let mut walker = Walker::new(building.bend.to_world(start));
    let way = Vec3::Z * (float(building.depth()) * 0.5 - from.y).signum();
    let way = building.bend.to_world(start + way) - walker.feet;
    for _ in 0..600 {
        let step = Vec2::new(way.x, way.z).normalize() * 0.04;
        walker.walk(building, step, 1.0 / 60.0);
    }

    building.bend.to_local(walker.feet)
}

#[test]
fn one_can_walk_below_a_house_on_pillars() {
    let [building, closed] = with_and_without_pillars();
    let [length, depth] = [building.length(), building.depth()].map(float);
    let is_core = |x: i32| {
        let reach = IBox::new([x - 4, x + 4], [8, 40], [0, building.depth()]);
        let touching = building.index.touching(&reach);
        touching.iter().any(|&i| {
            let solid = building.solids[i as usize];
            !solid.material.passable() && solid.bounds.intersect(&reach).is_some()
        })
    };

    let mut ways = 0;
    for x in (6..building.length() - 6).step_by(7) {
        for from in [-40.0, depth + 40.0] {
            let end = cross(&building, Vec2::new(float(x), from));
            let is_through = (end.z - from).abs() > depth + 40.0;
            assert_eq!(is_through, !is_core(x), "from {from} at {x}: {end}");
            ways += i32::from(is_through);

            // Doors stand open, so one may get into a flat, but no further.
            let end = cross(&closed, Vec2::new(float(x), from));
            let is_through = (end.z - from).abs() > depth + 40.0;
            assert!(!is_through, "out on the other side at {x}: {end}");
        }
    }
    assert!(ways > 120, "only {ways} ways through");

    // In from both ends as well.
    let mut walker = Walker::new(Vec3::ZERO);
    walker.feet = building.bend.to_world(Vec3::new(-20.0, 0.0, 40.0));
    let level = go(&mut walker, &building, Vec2::new(280.0, 40.0));
    assert!((level - float(building.design.plinth)).abs() < 0.1);
    let mut walker = Walker::new(building.bend.to_world(Vec3::new(length + 20.0, 0.0, 40.0)));
    go(&mut walker, &building, Vec2::new(length - 280.0, 40.0));
}

#[test]
fn pillars_stand_below_walls_and_carry_the_whole_house() {
    let [building, _] = with_and_without_pillars();
    let [low, high] = [0, 1].map(|s| building.design.plinth + s * building.design.storey_height);
    let pillars = building.solids.iter().filter(|s| is_pillar(&building, s));
    let pillars: Vec<_> = pillars.map(|s| s.bounds).collect();
    assert!(pillars.len() >= 9 * 3, "only {} pillars", pillars.len());
    for pillar in pillars {
        assert_eq!([pillar.min.y, pillar.max.y], [low, high - 2]);
        for z in pillar.min.z..pillar.max.z {
            let mut cells = (pillar.min.x..pillar.max.x).map(|x| glam::IVec3::new(x, high + 2, z));
            assert!(
                cells.any(|p| building.is_opaque(p)),
                "nothing on {pillar:?}"
            );
        }
    }
}

#[test]
fn a_ring_is_155_metres_across_with_entrances_in_its_yard() {
    let building = Building::generate(Spec::usual(Kind::RingHouse, 1));
    let reach = |z: i32| {
        let p = building.bend.to_world(Vec3::new(40.0, 0.0, float(z)));
        Vec2::new(p.x, p.z).length()
    };
    let [inner, outer] = [reach(0), reach(building.depth())];

    assert!(inner < outer, "{inner} and {outer}");
    assert!((2.0 * outer - 155.0).abs() < 1.0, "{} across", 2.0 * outer);
}

#[test]
fn walls_stop_someone_where_a_ring_closes() {
    let building = Building::generate(Spec::usual(Kind::RingHouse, 1));
    let floor = float(building.design.plinth);
    let depth = float(building.depth()) - 20.0;
    let length = float(building.length());
    for (from, towards) in [(12.0, -1.0), (length - 12.0, 1.0)] {
        let mut walker = Walker::new(building.bend.to_world(Vec3::new(from, floor, depth)));
        let goal = Vec3::new(building.wrapped(from + 24.0 * towards), floor, depth);
        let way = building.bend.to_world(goal) - walker.feet;
        for _ in 0..200 {
            walker.walk(
                &building,
                Vec2::new(way.x, way.z).normalize() * 0.04,
                1.0 / 60.0,
            );
        }

        let here = building.bend.to_local(walker.feet);
        assert!((here.x - from).abs() < 12.0, "from {from} to {here}");
        assert!((here.y - floor).abs() < 0.1, "fell to {here}");
    }
}

#[test]
fn walls_stop_a_visitor() {
    // Between pillars there are none.
    for building in samples().filter(|b| !b.design.is_on_pillars()) {
        let outside = building.bend.to_world(Vec3::new(44.0, 0.0, -30.0));
        let mut walker = Walker::new(outside);
        let into = building.bend.to_world(Vec3::new(44.0, 0.0, 60.0)) - outside;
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

#[test]
fn stairs_lead_up_the_tower_and_out_on_its_balcony() {
    let building = Building::generate(Spec::usual(Kind::FrankfurterTor, 3));
    let stairs = Stairs::of(&building);
    let (mut walker, _) = stairs.visitor(&building);
    let [left, right] = stairs.flights;
    for _ in 0..building.design.storeys {
        for (x, z) in [(left, stairs.landing), (left, stairs.half)] {
            go(&mut walker, &building, Vec2::new(x, z));
        }
        for (x, z) in [(right, stairs.half), (right, stairs.landing)] {
            go(&mut walker, &building, Vec2::new(x, z));
        }
    }

    // A round and a bit along the wall, starting beside the stairwell.
    let centre = Vec2::new(float(building.length()), float(building.depth())) * 0.5;
    let at = |angle: f32, radius: f32| centre + Vec2::from_angle(angle) * radius;
    let roof = float(building.top());
    let level = go(&mut walker, &building, at(1.75, 58.0));
    assert!((level - roof).abs() < 0.1, "at {level}, not on the roof");
    for step in 0..=59 {
        go(&mut walker, &building, at(1.75 + 0.1 * float(step), 58.0));
    }

    go(&mut walker, &building, centre);
    let door = 285_f32.to_radians();
    let level = go(&mut walker, &building, at(door, 86.0));
    assert!((level - roof - 168.0).abs() < 0.1, "at {level}");

    let outwards = at(door, 1.0) - centre;
    for _ in 0..200 {
        walker.walk(&building, outwards * 0.04, 1.0 / 60.0);
    }
    let here = building.bend.to_local(walker.feet);
    assert!(here.y > roof + 167.0, "fell off the balcony to {here}");
}

#[test]
fn the_first_half_landing_is_closed_towards_the_entrance() {
    for building in samples().filter(|b| b.design.has_stairs()) {
        let stairs = Stairs::of(&building);
        let (mut walker, _) = stairs.visitor(&building);
        let [left, right] = stairs.flights;
        go(&mut walker, &building, Vec2::new(left, stairs.landing));
        let level = go(&mut walker, &building, Vec2::new(left, stairs.half));

        let away = (stairs.half - stairs.landing).signum();
        for x in [left, stairs.centre, right] {
            let hip = Vec3::new(x, level + 12.5, stairs.half);
            let is_closed = building.solids.iter().any(|solid| {
                let [min, max] = solid.bounds.corners();
                let touches = |reach: i32| {
                    let p = hip + Vec3::Z * away * (float(reach) + 0.5);
                    p.cmpge(min).all() && p.cmple(max).all()
                };
                !solid.material.passable() && (0..16).any(touches)
            });
            assert!(is_closed, "{:?}: open at {hip}", building.spec);
        }
    }
}

#[test]
fn balconies_of_the_tower_are_outdoors() {
    let building = Building::generate(Spec::usual(Kind::FrankfurterTor, 3));
    let centre = Vec3::new(float(building.length()), 0.0, float(building.depth())) * 0.5;
    let floor = Vec3::Y * float(building.top() + 168);

    assert!(building.is_indoors(centre + floor));
    assert!(!building.is_indoors(centre + floor - Vec3::Z * 86.0));
}
