//! Houses of several blocks: four around a court.

use std::collections::HashSet;

use buildings::building::Building;
use buildings::catalog::{Design, Roof};
use buildings::kit::Kit;
use buildings::plan::{RoomKind, SectionPlan};
use buildings::solids::Material;
use buildings::spec::{Kind, Look, Spec};
use buildings::units::{IBox, float};
use buildings::walk::Walker;
use buildings::wing::{Place, Wing};
use glam::{IVec2, IVec3, Vec2, Vec3};

use crate::walking::go;

/// Edge length of the court, in units.
const COURT: i32 = 192;
/// Depth of the blocks around it.
const DEPTH: i32 = 136;
/// Width of the galleries.
const GALLERY: i32 = 24;

/// A block with two flats along one side of the court. The last one goes on behind the next block, whose
/// end stands before its bath.
fn side() -> Design {
    let section = SectionPlan {
        cols: vec![28, 44, 48, 28, 44, DEPTH],
        rows: vec![60, DEPTH - 60],
        map: ["hkSHKB", "llSLLM"].map(str::to_owned).to_vec(),
        legend: vec![
            ('S', 0, RoomKind::Stair),
            ('h', 1, RoomKind::Hall),
            ('k', 1, RoomKind::Kitchen),
            ('l', 1, RoomKind::Living),
            ('H', 2, RoomKind::Hall),
            ('K', 2, RoomKind::Kitchen),
            ('L', 2, RoomKind::Living),
            ('B', 2, RoomKind::Bath),
            ('M', 2, RoomKind::Bedroom),
        ],
        balconies: String::new(),
        bends: Vec::new(),
    };

    Design {
        section,
        storeys: 4,
        storey_height: 44,
        gallery: Some(GALLERY),
        plinth: 4,
        roof: Roof::Parapet(8),
        // The rest is that of any house of panels.
        ..Design::of(Spec::usual(Kind::Khrushchyovka, 0))
    }
}

/// Four blocks around a court, each with its end against the next one. A way through the first leads into
/// the court.
fn hollow_square() -> Building {
    let mut first = side();
    first.section.legend.push(('O', 0, RoomKind::Passage));
    first.ground = Some(SectionPlan {
        map: ["OOSHKB", "OOSLLM"].map(str::to_owned).to_vec(),
        ..first.section.clone()
    });
    let places = [([COURT, 0], 3), ([COURT, -COURT], 2), ([0, -COURT], 1)];
    first.wings = places
        .map(|(at, turn)| Wing {
            design: side(),
            sections: 1,
            place: Place {
                at: IVec2::from(at),
                turn,
            },
        })
        .to_vec();
    let spec = Spec {
        sections: 1,
        ..Spec::usual(Kind::Khrushchyovka, 17)
    };

    Building::with_design(spec, first)
}

/// All solids of all blocks in the space of the first one, with the number of the block.
fn solids(house: &Building) -> Vec<(usize, IBox)> {
    let blocks = house.blocks().enumerate();

    blocks
        .flat_map(|(number, (place, block))| {
            let solids = block.solids.iter();
            solids.map(move |s| (number, place.outwards(&s.bounds)))
        })
        .collect()
}

#[test]
fn blocks_do_not_overlap() {
    let house = hollow_square();
    let solids = solids(&house);
    for (number, (place, block)) in house.blocks().enumerate() {
        let others = solids.iter().filter(|(n, _)| *n > number);
        for (other, bounds) in others {
            let here = place.inwards(bounds);
            for i in block.index.touching(&here) {
                let own = block.solids[i as usize].bounds;
                assert_eq!(own.intersect(&here), None, "blocks {number} and {other}");
            }
        }
    }
}

#[test]
fn no_window_is_walled_up() {
    let house = hollow_square();
    for (place, block) in house.blocks() {
        let windows = block.solids.iter();
        let windows = windows.filter(|s| s.material == Material::Window);
        for window in windows.map(|s| s.bounds) {
            let is_front = window.max.z < DEPTH / 2;
            let z = if is_front { -8 } else { DEPTH + 8 };
            let before = ((window.min + window.max) / 2).with_z(z);
            let cell = IBox {
                min: before,
                max: before + 1,
            };
            assert!(!is_room(&house, place.outwards(&cell).min), "{window:?}");
        }
    }
}

/// Wherever a house stands, its blocks stay together, around its middle.
#[test]
fn blocks_turn_together() {
    for quarters in 0..4 {
        let mut house = hollow_square();
        house.turn(quarters);
        let [low, high] = house.outline().corners();
        let middle = house.bend.to_world((low + high) * 0.5);
        assert!(middle.with_y(0.0).length() < 0.01, "{middle}");

        for p in [low, high, Vec3::new(17.0, 80.0, -33.0)] {
            for (place, block) in house.blocks() {
                let there = block.bend.to_world(place.point_inwards(p));
                assert!(there.distance(house.bend.to_world(p)) < 0.01, "{place:?}");
            }
        }
    }
}

#[test]
fn blocks_look_like_one_house() {
    let house = hollow_square();
    let paint = |b: &Building| *b.design.wall_paint(b.spec.seed);
    assert!(house.blocks().all(|(_, b)| paint(b) == paint(&house)));

    let copies = |b: &Building| Kit::new(Look::Painted).assemble(b).0.len();
    let wings: usize = house.wings.iter().map(|(_, wing)| copies(wing)).sum();
    let alone = Building {
        wings: Vec::new(),
        ..house.clone()
    };
    assert_eq!(copies(&house), copies(&alone) + wings);
}

/// Whether something opaque fills the cell `p`, as seen from the first block.
fn is_solid(house: &Building, p: IVec3) -> bool {
    let cell = IBox { min: p, max: p + 1 };

    house
        .blocks()
        .any(|(place, block)| block.is_opaque(place.inwards(&cell).min))
}

/// Whether the cell `p` is in a room.
fn is_room(house: &Building, p: IVec3) -> bool {
    let cell = IBox { min: p, max: p + 1 };

    house.blocks().any(|(place, block)| {
        let cell = place.inwards(&cell).min;
        let mut volumes = block.rooms.iter().flat_map(|r| &r.volumes);

        volumes.any(|v| v.contains(cell))
    })
}

/// The footprint of the hollow square with a margin: lowest and highest coordinate along `x` and `z`.
const SITE: [[i32; 2]; 2] = [
    [-DEPTH - 40, COURT + DEPTH + 40],
    [-COURT - DEPTH - 40, DEPTH + 40],
];

/// Above all doors and windows nothing but walls is between outside and inside.
#[test]
fn walls_have_no_gaps() {
    let house = hollow_square();
    for storey in 0..house.design.storeys {
        let y = house.design.plinth + storey * house.design.storey_height + 38;
        let start = IVec3::new(SITE[0][0], y, SITE[1][0]);
        let mut seen = HashSet::from([start]);
        let mut next = vec![start];
        while let Some(p) = next.pop() {
            assert!(!is_room(&house, p), "one gets in at {p}");
            for step in [IVec3::X, IVec3::NEG_X, IVec3::Z, IVec3::NEG_Z] {
                let p = p + step;
                let is_near = [p.x, p.z]
                    .iter()
                    .zip(SITE)
                    .all(|(at, [from, to])| (from..to).contains(at));
                if is_near && !seen.contains(&p) && !is_solid(&house, p) {
                    seen.insert(p);
                    next.push(p);
                }
            }
        }

        let court = IVec3::new(COURT / 2, y, -COURT / 2);
        assert_eq!(seen.contains(&court), storey == 0, "the way into the court");
    }
}

#[test]
fn the_roof_has_no_gaps() {
    let house = hollow_square();
    for x in -DEPTH..COURT + DEPTH {
        for z in -COURT - DEPTH..DEPTH {
            let is_court = (0..COURT).contains(&x) && (-COURT..0).contains(&z);
            let p = IVec3::new(x, house.top(), z);
            // Only the galleries have one there.
            assert!(is_court || is_solid(&house, p), "no roof at {p}");
        }
    }
}

/// From the street through the house into the court, up the stairs, and around the court on the
/// last gallery, past all doors.
#[test]
fn one_can_walk_around_the_court() {
    let house = hollow_square();
    let mut walker = Walker::new(
        house
            .bend
            .to_world(Vec3::new(36.0, 0.0, float(DEPTH) + 60.0)),
    );
    let mut go = |x: i32, z: i32| go(&mut walker, &house, Vec2::new(float(x), float(z)));
    go(36, -GALLERY / 2);
    // Where the stairs are: up behind the landing on the right.
    let [left, centre, right] = [86, 97, 108];
    let mut level = go(centre, -GALLERY / 2);
    go(centre, 20);
    for storey in 1..house.design.storeys {
        for (x, z) in [(left, 20), (left, 122), (right, 122), (right, 20)] {
            level = go(x, z);
        }
        let floor = house.design.plinth + storey * house.design.storey_height;
        assert!(
            (level - float(floor)).abs() < 0.1,
            "at {level}, not {floor}"
        );
    }

    go(centre, 20);
    go(centre, -GALLERY / 2);
    let [near, far] = [GALLERY / 2, COURT - GALLERY / 2];
    let round = [
        (far, -near),
        (far, -far),
        (near, -far),
        (near, -near),
        (centre, -near),
    ];
    for (x, z) in round {
        let reached = go(x, z);
        assert!((reached - level).abs() < 0.1, "fell to {reached}");
    }
}
