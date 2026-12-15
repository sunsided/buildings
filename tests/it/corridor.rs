//! A corridor in the middle of the house.

use std::collections::BTreeSet;

use buildings::building::{Building, Room};
use buildings::catalog::Design;
use buildings::lamps;
use buildings::mesh::Zone;
use buildings::mesh::bake::{Chunk, Vertex};
use buildings::paint::Pane;
use buildings::plan::{OUTER, RoomKind, SectionPlan};
use buildings::solids::Material;
use buildings::spec::{Kind, Look, Spec, Wear};
use buildings::units::{Dir, cell, float};
use buildings::walk::Walker;
use glam::{Vec2, Vec3};

use crate::walking::go;

/// Single rooms on both sides of a corridor, and one flat with a hall.
fn plan() -> SectionPlan {
    let room = |key, flat| (key, flat, RoomKind::Living);

    SectionPlan {
        cols: vec![54, 54, 52, 54, 54],
        rows: vec![88, 28, 28, 52],
        map: ["ABSCD", "-----", "EFHHG", "EFKLG"]
            .map(str::to_owned)
            .to_vec(),
        legend: vec![
            ('S', 0, RoomKind::Stair),
            ('-', 0, RoomKind::Corridor),
            room('A', 1),
            room('B', 2),
            room('C', 3),
            room('D', 4),
            room('E', 5),
            room('F', 6),
            room('G', 7),
            ('H', 8, RoomKind::Hall),
            ('K', 8, RoomKind::Kitchen),
            room('L', 8),
        ],
        balconies: String::new(),
        bends: Vec::new(),
    }
}

/// A house with that plan.
pub fn house(sections: i32) -> Building {
    house_of(plan(), None, sections)
}

/// A house with the plan `section`, and a gallery of that width if it has one.
pub fn house_of(section: SectionPlan, gallery: Option<i32>, sections: i32) -> Building {
    let spec = Spec {
        sections,
        ..Spec::usual(Kind::Khrushchyovka, 17)
    };
    let base = Design::of(spec);
    let design = Design {
        section,
        gallery,
        // No steps lead up to a gallery.
        plinth: if gallery.is_some() { 4 } else { base.plinth },
        ..base
    };

    Building::with_design(spec, design)
}

/// The parts of the corridor on `storey`, one per section, with their numbers.
fn corridor(building: &Building, storey: i32) -> Vec<(u32, &Room)> {
    let rooms = (0..).zip(&building.rooms);

    rooms
        .filter(|(_, r)| r.kind == RoomKind::Corridor && r.storey == Some(storey))
        .collect()
}

#[test]
fn one_can_walk_a_corridor_from_end_to_end() {
    let building = house(3);
    let end = float(building.length());
    for storey in 0..building.design.storeys {
        let parts = corridor(&building, storey);
        assert_eq!(parts.len(), 3);
        let space = parts[0].1.volumes[0];
        let [floor, z] = [float(space.min.y), float(space.min.z + space.max.z) * 0.5];
        let mut walker = Walker::new(building.bend.to_world(Vec3::new(12.0, floor, z)));
        let level = go(&mut walker, &building, Vec2::new(end - 12.0, z));

        assert!((level - floor).abs() < 0.1, "from {floor} to {level}");
    }
}

#[test]
fn a_corridor_has_a_bare_window_at_both_ends_and_one_lamp() {
    let building = house(3);
    let storeys = building.design.storeys;
    let mut lamps_of_storeys = BTreeSet::new();
    for storey in 0..storeys {
        let parts = corridor(&building, storey);
        let lamps = parts.iter().map(|(i, _)| lamps::in_room(&building, *i));
        let lamps: BTreeSet<u8> = lamps.collect();
        assert_eq!(lamps.len(), 1);

        let sill = parts[0].1.volumes[0].min.y + building.design.sill;
        let panes = building.solids.iter().filter(|s| {
            let is_end = s.bounds.size().x < s.bounds.size().z;
            s.material == Material::Window && is_end && s.bounds.min.y == sill
        });
        let panes: Vec<_> = panes.collect();
        // The rooms in the corners have none there.
        assert_eq!(panes.len(), 2);
        assert!(panes[0].bounds.max.x < OUTER);
        assert!(panes[1].bounds.min.x > building.length() - OUTER);
        for pane in panes {
            let kind = Pane::of(&building, pane, Dir::XNeg);
            assert_eq!(kind, Some(Pane::Stairwell));
            assert!(lamps.contains(&lamps::behind(&building, pane)));
        }
        lamps_of_storeys.extend(lamps);
    }

    assert_eq!(lamps_of_storeys.len(), (0..storeys).count());
}

/// Each section lights its part of the corridor alone, so they have to agree about the line between them.
#[test]
fn a_corridor_is_dim_and_has_no_seams_between_sections() {
    let building = house(3);
    let storey = 2;
    let space = corridor(&building, storey)[0].1.volumes[0];
    // Where the floor changes hands, beside both walls.
    let places = [space.min.z + 2, space.max.z].map(|z| {
        let place = Vec3::new(
            float(building.design.section.length()),
            float(space.min.y),
            float(z),
        );
        building.bend.to_world(place)
    });
    let lights = [0, 1].map(|section| {
        let chunk = Chunk::new(&building, Zone::Flats { section, storey }, Look::Detailed);
        let is_floor = |v: &&Vertex| v.normal.y > 0.9;
        places.map(|place| {
            let floor = chunk.solid.vertices.iter().filter(is_floor);
            let mut corners = floor.filter(|v| v.position.distance(place) < 0.001);
            let corner = corners.next().expect("the floor ends there");
            let [x, y] = corner.texel.map(|t| cell(t).cast_unsigned());

            chunk.texels[(y * chunk.size[0] + x) as usize * 4]
        })
    });

    for (before, after) in lights[0].into_iter().zip(lights[1]) {
        assert!(before.abs_diff(after) <= 1, "{before} next to {after}");
        assert!((20..160).contains(&before), "{before}");
    }
}

/// Tenants keep stoves and cupboards in the corridors of the tongzilou, but not where one walks, and none
/// stand there in a new house.
#[test]
fn things_in_a_corridor_leave_a_way_past_them() {
    let houses = [Wear::New, Wear::Worn].map(|wear| {
        Building::generate(Spec {
            wear,
            ..Spec::usual(Kind::Tongzilou, 17)
        })
    });
    let found = houses.each_ref().map(|house| {
        let parts = (0..house.design.storeys).flat_map(|storey| corridor(house, storey));
        let spaces: Vec<_> = parts.map(|(_, part)| part.volumes[0]).collect();
        let things = house.solids.iter().filter(|s| {
            matches!(s.material, Material::Enamel | Material::Wood)
                && spaces
                    .iter()
                    .any(|v| v.intersect(&s.bounds) == Some(s.bounds))
        });

        things.count()
    });
    assert_eq!(found[0], 0);
    assert!(found[1] > 20, "{found:?}");

    let house = &houses[1];
    let space = corridor(house, 1)[0].1.volumes[0];
    let [floor, z] = [float(space.min.y), float(space.min.z + space.max.z) * 0.5];
    let mut walker = Walker::new(house.bend.to_world(Vec3::new(12.0, floor, z)));
    let end = float(house.length()) - 12.0;
    let level = go(&mut walker, house, Vec2::new(end, z));
    assert!((level - floor).abs() < 0.1, "from {floor} to {level}");
}
