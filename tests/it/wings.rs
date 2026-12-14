//! Houses of several blocks: four around a court, an H, and two types.

use std::collections::{BTreeSet, HashSet};

use buildings::building::Building;
use buildings::catalog::{Design, Roof};
use buildings::kit::Kit;
use buildings::plan::{OUTER, RoomKind, SectionPlan};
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
/// Length and depth of the block in the middle of the H.
const LINK: [i32; 2] = [144, 88];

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

    house(first, &places)
}

/// The house of a `first` block and a [`side`] at each of `places`, given by its origin and how often it
/// is turned.
fn house(mut first: Design, places: &[([i32; 2], u8)]) -> Building {
    let wings = places.iter().map(|&(at, turn)| Wing {
        design: side(),
        sections: 1,
        place: Place {
            at: IVec2::from(at),
            turn,
        },
    });
    first.wings = wings.collect();
    let spec = Spec {
        sections: 1,
        ..Spec::usual(Kind::Khrushchyovka, 17)
    };

    Building::with_design(spec, first)
}

/// Two such squares of different height that touch with parts of one side.
fn twin_squares() -> Building {
    /// From the first square to the second, in units.
    const APART: IVec2 = IVec2::new(COURT + 2 * DEPTH, -150);
    let mut first = hollow_square().design;
    let second = [
        ([0, 0], 0),
        ([COURT, 0], 3),
        ([COURT, -COURT], 2),
        ([0, -COURT], 1),
    ];
    first.wings.extend(second.map(|(at, turn)| Wing {
        design: Design {
            storeys: 6,
            ..side()
        },
        sections: 1,
        place: Place {
            at: IVec2::from(at) + APART,
            turn,
        },
    }));
    let spec = Spec {
        sections: 1,
        ..Spec::usual(Kind::Khrushchyovka, 17)
    };

    Building::with_design(spec, first)
}

/// Two blocks whose galleries face each other, with another one at the back of each, and a lower one
/// between them. That has no stairs, and its gallery ends at theirs.
fn capital_h() -> Building {
    let section = SectionPlan {
        cols: vec![28, 44, 28, 44],
        rows: vec![LINK[1]],
        map: vec!["hbHB".to_owned()],
        legend: vec![
            ('h', 1, RoomKind::Hall),
            ('b', 1, RoomKind::Bath),
            ('H', 2, RoomKind::Hall),
            ('B', 2, RoomKind::Bath),
        ],
        balconies: String::new(),
        bends: Vec::new(),
    };
    let link = Design {
        section,
        storeys: 3,
        ..side()
    };
    let length = COURT + DEPTH;
    let before = -(length - LINK[1]) / 2;
    let places = [
        ([-GALLERY, before], 1),
        ([LINK[0] + GALLERY, before + length], 3),
        ([-GALLERY - 2 * DEPTH, before + length], 3),
        ([LINK[0] + GALLERY + 2 * DEPTH, before], 1),
    ];

    house(link, &places)
}

/// The Twin Tower of the catalogue.
fn twin_tower() -> Building {
    Building::generate(Spec::usual(Kind::TwinTower, 17))
}

/// The H of two wings with rooms back to back, which is a type.
fn mark_one() -> Building {
    Building::generate(Spec::usual(Kind::MarkOne, 17))
}

/// All houses of several blocks: those above, two of which are types.
fn houses() -> [Building; 5] {
    [
        hollow_square(),
        twin_squares(),
        capital_h(),
        twin_tower(),
        mark_one(),
    ]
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
    for house in houses() {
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
}

#[test]
fn no_window_is_walled_up() {
    for house in houses() {
        for (place, block) in house.blocks() {
            let windows = block.solids.iter();
            let windows = windows.filter(|s| s.material == Material::Window);
            for window in windows.map(|s| s.bounds) {
                let is_front = window.max.z < block.depth() / 2;
                let z = if is_front { -8 } else { block.depth() + 8 };
                let before = ((window.min + window.max) / 2).with_z(z);
                let cell = IBox {
                    min: before,
                    max: before + 1,
                };
                assert!(!is_room(&house, place.outwards(&cell).min), "{window:?}");
            }
        }
    }
}

/// The back of one block of the higher square stands at the lower one.
#[test]
fn windows_look_over_lower_roofs() {
    let house = twin_squares();
    let (_, block) = house.blocks().last().expect("a wing");
    let windows = |storey| {
        let own = block.openings.iter().filter(|o| o.far && !o.end);
        own.filter(|o| (o.y[0] - block.design.plinth) / block.design.storey_height == storey)
            .count()
    };
    assert!(windows(3) < windows(4));
    assert_eq!(windows(4), windows(5));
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

/// Above all doors and windows nothing but walls is between outside and inside.
fn assert_closed(house: &Building, storey: i32) -> HashSet<IVec3> {
    let y = house.design.plinth + storey * house.design.storey_height + 38;
    let site = house.outline().grown(40);
    let start = site.min.with_y(y);
    let mut seen = HashSet::from([start]);
    let mut next = vec![start];
    while let Some(p) = next.pop() {
        assert!(!is_room(house, p), "one gets in at {p}");
        for step in [IVec3::X, IVec3::NEG_X, IVec3::Z, IVec3::NEG_Z] {
            let p = p + step;
            if site.contains(p.with_y(0)) && !seen.contains(&p) && !is_solid(house, p) {
                seen.insert(p);
                next.push(p);
            }
        }
    }

    seen
}

#[test]
fn walls_have_no_gaps() {
    let square = hollow_square();
    for storey in 0..square.design.storeys {
        let outside = assert_closed(&square, storey);
        let mut court = outside.iter().filter(|p| {
            (GALLERY..COURT - GALLERY).contains(&p.x) && (GALLERY - COURT..-GALLERY).contains(&p.z)
        });
        assert_eq!(
            court.next().is_some(),
            storey == 0,
            "the way into the court"
        );
    }

    for house in [twin_squares(), capital_h(), mark_one()] {
        for storey in 0..6 {
            assert_closed(&house, storey);
        }
    }

    let tower = twin_tower();
    for storey in different_storeys(&tower) {
        assert_closed(&tower, storey);
    }
}

/// The first storey above the ground, the last ones of all blocks, and those right above lower blocks.
fn different_storeys(house: &Building) -> BTreeSet<i32> {
    let tops: BTreeSet<i32> = house.blocks().map(|(_, b)| b.design.storeys).collect();
    let around = tops.iter().flat_map(|top| [top - 1, *top]);

    around
        .filter(|storey| Some(storey) < tops.last())
        .chain([1])
        .collect()
}

/// Stairs at the end of a block stay within the wall there.
#[test]
fn stairs_stay_inside_the_end_walls() {
    for (_, block) in houses().iter().flat_map(Building::blocks) {
        let stairs = block
            .solids
            .iter()
            .filter(|s| s.material == Material::Stair);
        for bounds in stairs.map(|s| s.bounds) {
            let is_inside = bounds.min.x >= OUTER && bounds.max.x <= block.length() - OUTER;
            assert!(is_inside, "{bounds:?}");
        }
    }
}

/// Wherever one gets to on the galleries of a storey there is a floor, and a parapet before it ends.
#[test]
fn nobody_falls_off_the_galleries() {
    for house in houses() {
        for storey in different_storeys(&house) {
            let floor = house.design.plinth + storey * house.design.storey_height;
            let galleries = house.blocks().filter(|(_, block)| {
                let has_gallery = block.design.gallery.is_some_and(|depth| depth > 0);
                has_gallery && block.design.storeys > storey
            });
            let mut next: Vec<IVec3> = galleries
                .map(|(place, _)| {
                    let min = IVec3::new(40, floor + 10, -8);
                    place.outwards(&IBox { min, max: min + 1 }).min
                })
                .collect();
            let mut seen: HashSet<IVec3> = next.iter().copied().collect();
            while let Some(p) = next.pop() {
                assert!(is_solid(&house, p.with_y(floor - 1)), "no floor at {p}");
                for step in [IVec3::X, IVec3::NEG_X, IVec3::Z, IVec3::NEG_Z] {
                    let p = p + step;
                    if !is_solid(&house, p) && !is_room(&house, p) && seen.insert(p) {
                        next.push(p);
                    }
                }
            }
        }
    }
}

#[test]
fn the_roof_has_no_gaps() {
    for house in houses() {
        for (place, block) in house.blocks() {
            for x in 0..block.length() {
                for z in 0..block.depth() {
                    let min = IVec3::new(x, block.top(), z);
                    let cell = place.outwards(&IBox { min, max: min + 1 });
                    assert!(is_solid(&house, cell.min), "no roof at {min}");
                }
            }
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

/// Up the stairs of one block, over the gallery of the link, and into the other block, on every storey
/// the link has.
#[test]
fn one_can_walk_across_the_h() {
    let house = capital_h();
    let (place, wing) = house.blocks().nth(1).expect("a wing");
    let at = |x: i32, z: i32| place.point_outwards(Vec3::new(float(x), 0.0, float(z)));
    let mut walker = Walker::new(house.bend.to_world(at(60, -60)));
    let mut go = |to: Vec3| go(&mut walker, &house, Vec2::new(to.x, to.z));
    let gallery = -GALLERY / 2;
    go(at(60, gallery));
    go(at(97, gallery));
    go(at(97, 20));
    for storey in 1..house.design.storeys {
        for (x, z) in [(86, 20), (86, 122), (108, 122), (108, 20), (97, 20)] {
            go(at(x, z));
        }

        let level = go(at(97, gallery));
        assert!((level - float(wing.design.plinth + storey * 44)).abs() < 0.1);
        let link = Vec3::new(0.0, 0.0, float(gallery));
        let turn = link.with_x(float(gallery));
        let far = float(LINK[0] - gallery);
        for to in [turn, link.with_x(far), turn, at(97, gallery)] {
            let reached = go(to);
            assert!((reached - level).abs() < 0.1, "fell to {reached}");
        }

        go(at(97, 20));
    }
}

/// From the stairs at the far corner of one tower around its court, through the lobby, past all lifts, and
/// around the court of the other tower, on the highest storey of that.
#[test]
fn one_can_walk_from_tower_to_tower() {
    let house = twin_tower();
    let blocks: Vec<_> = house.blocks().collect();
    let storey = blocks.last().map_or(0, |(_, block)| block.design.storeys) - 1;
    let floor = float(house.design.plinth + storey * house.design.storey_height);
    let stairs = house.rooms.iter().find(|r| r.kind == RoomKind::Stair);
    let [low, high] = stairs.expect("stairs").volumes[0].corners();
    let start = Vec3::new(f32::midpoint(low.x, high.x), floor, low.z + 14.0);
    let mut walker = Walker::new(house.bend.to_world(start));
    let walk = |walker: &mut Walker, block: usize, x: i32, z: i32| {
        let to = blocks[block]
            .0
            .point_outwards(Vec3::new(float(x), 0.0, float(z)));
        go(walker, &house, Vec2::new(to.x, to.z))
    };
    let mut go = |block: usize, x: i32, z: i32| {
        let reached = walk(&mut walker, block, x, z);
        assert!((reached - floor).abs() < 0.1, "fell to {reached}");
        walker
    };

    // Along the first row, then down the one that leads to the lobby.
    let gallery = -GALLERY / 2;
    go(0, 450, gallery);
    go(0, 108, gallery);
    go(1, 100, gallery);
    // Through the lobby, with a ride to the ground in each lift.
    let lobby = -24;
    go(1, -62, gallery);
    for (block, x) in [(5, 79), (5, 111), (4, 107), (4, 67)] {
        go(block, x, lobby);
        let mut guest = go(block, x, 20);
        assert!(guest.ride(&house, -storey), "no lift in block {block}");
        let ground = walk(&mut guest, block, x, lobby);
        let plinth = float(house.design.plinth);
        assert!((ground - plinth).abs() < 0.1, "at {ground}");
        go(block, x, lobby);
    }
    let (near, across, behind, last) = (6, 7, 8, 9);
    go(near, -120, gallery);
    go(near, 100, gallery);
    go(last, 108, gallery);
    go(last, 372, gallery);
    go(across, 100, gallery);
    go(behind, 108, gallery);
    go(behind, 348, gallery);
    go(near, 0, gallery);
}

/// From the street around the gable into the court of the Mark I block, up the stairs of each end, around
/// the gable to the rooms on the other side, and over the link to the latrines and into the other wing.
#[test]
fn one_can_walk_all_over_the_mark_one_block() {
    let house = mark_one();
    let depth = house.depth();
    let gallery = float(house.design.gallery.expect("balconies")) / 2.0;
    let blocks: Vec<_> = house.blocks().collect();
    // The rows of the first wing with stairs: at their last end, and at their first.
    for (number, is_last) in [(1, true), (2, false)] {
        let (place, row) = blocks[number];
        let at = |x: f32, z: f32| place.point_outwards(Vec3::new(x, 0.0, z));
        let length = float(row.length());
        let along = |x: f32| if is_last { length - x } else { x };
        let start = at(along(-60.0), -60.0);
        let mut walker = Walker::new(house.bend.to_world(start));
        let mut go = |to: Vec3| go(&mut walker, &house, Vec2::new(to.x, to.z));
        go(at(along(25.0), -60.0));
        go(at(along(25.0), 8.0));
        // Climb on the side that leads up, and around at the back.
        let (up, down) = if is_last {
            (length - 49.0 + 12.0, length - 12.0)
        } else {
            (12.0, 37.0)
        };
        for storey in 1..house.design.storeys {
            for (x, z) in [(up, 8.0), (up, 52.0), (down, 52.0), (down, 8.0)] {
                go(at(x, z));
            }

            go(at(along(25.0), 8.0));
            let level = go(at(along(25.0), -gallery));
            let floor = float(house.design.plinth + storey * house.design.storey_height);
            assert!((level - floor).abs() < 0.1, "at {level}, not {floor}");

            // Around the gable to the first room on the other side, and back.
            let far = float(2 * depth);
            let round = [
                (-gallery, -gallery),
                (-gallery, far + gallery),
                (40.0, far + gallery),
            ];
            for (x, z) in round
                .into_iter()
                .chain([round[1], round[0], (25.0, -gallery)])
            {
                let reached = go(at(along(x), z));
                assert!((reached - level).abs() < 0.1, "fell to {reached}");
            }

            go(at(along(25.0), 8.0));
        }

        let level = go(at(along(25.0), -gallery));
        let (link, latrines) = blocks[6];
        let middle = link.point_outwards(Vec3::new(float(latrines.length()) / 2.0, 0.0, -10.0));
        let before = at(0.0, -gallery).z;
        for to in [middle.with_z(before), middle] {
            let reached = go(to);
            assert!((reached - level).abs() < 0.1, "fell to {reached}");
        }
        let (other, _) = blocks[4];
        let across = other.point_outwards(Vec3::new(0.0, 0.0, -gallery));
        for to in [middle.with_z(across.z), across.with_x(200.0)] {
            let reached = go(to);
            assert!((reached - level).abs() < 0.1, "fell to {reached}");
        }
    }
}

/// From the passage over the link through the door of each latrine, and to every toilet.
#[test]
fn one_can_walk_to_all_latrines() {
    let house = mark_one();
    let (_, link) = house.blocks().last().expect("a link");
    let toilets = link
        .solids
        .iter()
        .filter(|s| s.material == Material::Enamel);
    let toilets: Vec<IBox> = toilets.map(|s| s.bounds).collect();
    assert_eq!(toilets.len(), link.rooms.len() * 4);

    for door in &link.doors {
        let room = door.rooms.into_iter().flatten().next().expect("a room");
        let space = link.rooms[room as usize].volumes[0];
        let floor = float(space.min.y);
        let x = float(door.bounds.min.x + door.bounds.max.x) / 2.0;
        let mut walker = Walker::new(link.bend.to_world(Vec3::new(x, floor, -10.0)));
        let mut go = |x: f32, z: f32| go(&mut walker, link, Vec2::new(x, z));
        go(x, 14.0);
        for toilet in toilets.iter().filter(|t| t.intersect(&space).is_some()) {
            let at = float(toilet.min.x + toilet.max.x) / 2.0;
            go(at, 14.0);
            let level = go(at, float(toilet.min.z) - 5.0);
            assert!((level - floor).abs() < 0.1, "fell to {level}");
            go(at, 14.0);
        }
    }
}
