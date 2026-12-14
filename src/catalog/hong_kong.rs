//! Types of Hong Kong.
//!
//! # Twin Tower
//!
//! Two hollow squares of different height that share the lobby of their lifts at one corner. The flats
//! open from galleries around the courts and have balconies on the outside.
//!
//! Sourced: 34 flats on each storey, a taller part of 24 to 28 storeys and a lower one of 21, built from
//! 1970 to 1984, and flats of 36 to 46 m² (<https://en.wikipedia.org/wiki/Twin_Tower>). The courts of Wah Fu
//! are 50 by 50 feet, which is 15.24 m
//! (<https://en.wikipedia.org/wiki/Types_of_public_housing_estate_blocks_in_Hong_Kong>). Another source
//! gives the towers of Wah Fu 23 and 20 storeys (Architecture 2024, 4, page 94,
//! <https://researchonline.rca.ac.uk/5721/1/architecture-04-00007-with-cover.pdf>).
//!
//! Sourced: where everything is, from the typical floor plan of the Housing Authority
//! (<https://www.housingauthority.gov.hk/common/pdf/global-elements/estate-locator/standard-block-typical-floor-plans/15-TwinTower.pdf>).
//! It shows the 34 flats, four lifts in two pairs on both sides of a lobby, and three stairs: one at the
//! lobby and one at the far corner of each tower.
//!
//! Scaled from that drawing, which has a scale bar but no numbers, to about 7 cm: bays of 4.56 m, flats
//! 6.05 m deep, balconies of 1.68 m, kitchens of about 1.9 by 2.1 m, galleries of 1.5 m, a lobby about 3.2 m
//! wide. Each tower is about 33.7 by 33.9 m, and the second one lies 26.1 m beside and 23.7 m behind the
//! first.
//!
//! Not as in the drawing, for the sake of the generator:
//! - Bays are 4.50 m wide, flats 6.00 m deep, courts 15.0 m wide and the lobby 3.0 m. A tower with its
//!   balconies is 33.4 m wide.
//! - Toilets are on the balconies in the drawing. Here each flat has a bath beside its kitchen.
//! - Flats at the corners have an angle in the drawing, with kitchens that reach out of the corner. Here they
//!   are rectangles at the end of a row, and one enters the last one from the gallery where that goes on to
//!   the outside.
//! - The stairs at the lobby need 6.0 m instead of 4.8 m. So the second tower lies 24.75 m behind the first
//!   one, and 25.9 m beside it.
//! - Refuse chutes are missing.
//! - Walls show joints as if they were made of panels. All storeys look alike that way and share their
//!   parts, which takes a third of the memory.
//!
//! Estimated: storey height, that flats start on the ground floor, laundry and outdoor units, parapets
//! and railings, windows, roof edge, colours, and everything else.

use glam::IVec2;

use super::{Balcony, Cladding, Design, Roof, cm};
use crate::paint::palette;
use crate::plan::RoomKind::{Bath, Kitchen, Lift, Living, Stair, Store};
use crate::plan::SectionPlan;
use crate::solids::Material;
use crate::solids::add_ons::AddOns;
use crate::wing::{Place, Wing};

/// Width of a bay, which is a flat.
const BAY: i32 = 72;
/// Depth of the flats, and width of what is at the corners.
const DEPTH: i32 = 96;
/// From facade to facade across a court, with the galleries on both sides.
const COURT: i32 = 4 * BAY;
/// Length of the last flat or the stairs of a row, up to the corner of the house.
const CORNER: i32 = DEPTH - BAY / 2;
/// Width of the galleries.
const GALLERY: i32 = 24;
/// What is left between a gallery and the end of the row beside it.
const GAP: i32 = BAY / 2 - GALLERY;
/// Width of the lobby.
const LOBBY: i32 = 48;
/// Depth of the lifts on the side of the first tower, and how long both blocks at the lobby are.
const LIFTS: [i32; 2] = [36, 126];

/// Storeys of the first tower and of the second one.
const STOREYS: [i32; 2] = [24, 21];

/// A row of flats `widths` wide, one room and a kitchen each, with stairs at the end if it
/// `has_stairs`. Every second flat is mirrored.
fn row(widths: &[i32], has_stairs: bool) -> SectionPlan {
    /// Letters for living room, bath and kitchen of each flat.
    const ROOMS: [&str; 6] = ["ABC", "DGH", "IJK", "LMN", "OPQ", "RTU"];
    /// Width of the kitchen in a whole bay and in anything less.
    const KITCHEN: [i32; 2] = [30, 26];
    let mut plan = SectionPlan {
        cols: Vec::new(),
        rows: vec![42, 20, 34],
        map: vec![String::new(); 3],
        legend: Vec::new(),
        balconies: String::new(),
        bends: Vec::new(),
    };
    for ((flat, width), rooms) in (1_u8..).zip(widths).zip(ROOMS) {
        let is_mirrored = flat % 2 == 0;
        let rooms = if is_mirrored {
            rooms.to_ascii_lowercase()
        } else {
            rooms.to_owned()
        };
        let keys: Vec<char> = rooms.chars().collect();
        let kitchen = KITCHEN[usize::from(*width < BAY)];
        let mut cols = [width - kitchen, kitchen];
        let mut lines = keys
            .iter()
            .map(|beside| [keys[0], *beside])
            .collect::<Vec<_>>();
        if is_mirrored {
            cols.reverse();
            lines = lines.into_iter().map(|[a, b]| [b, a]).collect();
        }

        plan.cols.extend(cols);
        for (line, more) in plan.map.iter_mut().zip(lines) {
            line.extend(more);
        }
        let kinds = [Living, Bath, Kitchen];
        plan.legend
            .extend(keys.iter().zip(kinds).map(|(key, kind)| (*key, flat, kind)));
        plan.balconies.push(keys[0]);
        if *width == BAY {
            plan.balconies.push(keys[2]);
        }
    }
    if has_stairs {
        plan.cols.push(CORNER);
        for line in &mut plan.map {
            line.push('S');
        }
        plan.legend.push(('S', 0, Stair));
    }

    plan
}

/// A block with that `section`, whose gallery goes on by `beyond` at both ends.
fn block(section: SectionPlan, storeys: i32, beyond: [i32; 2]) -> Design {
    Design {
        storey_height: 44,
        gallery: Some(GALLERY),
        gallery_beyond: beyond,
        plinth: 4,
        cladding: Cladding::Panels,
        walls: &palette::WHITEWASH,
        roof: Roof::Parapet(8),
        balcony: Balcony::Shared(Material::Concrete),
        balcony_depth: cm(168),
        add_ons: AddOns {
            poles: 0.3,
            coolers: 0.4,
            ..AddOns::NONE
        },
        ..Design::block(section, storeys)
    }
}

/// The wing with that `design`, its origin `at` and `turn` quarters.
const fn wing(design: Design, at: [i32; 2], turn: u8) -> Wing {
    Wing {
        design,
        sections: 1,
        place: Place {
            at: IVec2::new(at[0], at[1]),
            turn,
        },
    }
}

/// The two blocks at the lobby: lifts alone, whose doors lead to the gallery of the other one, and lifts
/// beside stairs. What is left of both are shafts and closets nobody gets into.
fn lobby() -> [Design; 2] {
    let [depth, _] = LIFTS;
    let legend = [
        ('S', 0, Stair),
        ('E', 0, Lift),
        ('F', 0, Lift),
        ('G', 0, Store),
    ];
    let plan = |cols: &[i32], rows: &[i32], map: &[&str]| SectionPlan {
        cols: cols.to_vec(),
        rows: rows.to_vec(),
        map: map.iter().map(|&line| line.to_owned()).collect(),
        legend: legend
            .iter()
            .filter(|(key, ..)| map.iter().any(|line| line.contains(*key)))
            .copied()
            .collect(),
        balconies: String::new(),
        bends: Vec::new(),
    };
    let lifts = plan(&[46, 40, 40], &[depth], &["GEF"]);
    let stairs = plan(
        &[52, 10, 32, 32],
        &[depth, DEPTH - depth],
        &["SGEF", "SGGG"],
    );

    [
        Design {
            gallery: Some(0),
            ..block(lifts, STOREYS[0], [0; 2])
        },
        Design {
            gallery: Some(LOBBY),
            ..block(stairs, STOREYS[0], [0; 2])
        },
    ]
}

/// Both towers.
///
/// The first block is the row of the taller one that is furthest from the lobby. Seen from its end, the
/// court lies at `x` from [`DEPTH`] on and at negative `z`. The second tower is the first one turned by
/// half a circle.
pub(super) fn twin_tower() -> Design {
    let long = row(&[CORNER, BAY, BAY, BAY, BAY, BAY], true);
    let side = row(&[BAY; 3], false);
    let last = row(&[CORNER, BAY, BAY, BAY, BAY], false);
    let [depth, length] = LIFTS;
    let [left, right] = [DEPTH, DEPTH + COURT];
    let half = BAY / 2;
    // Past the lifts and the lobby.
    let way = depth + LOBBY;
    let rows = |storeys, beyond| {
        [
            block(side.clone(), storeys, beyond),
            block(side.clone(), storeys, [GAP; 2]),
            block(last.clone(), storeys, [0, GAP]),
        ]
    };

    let [tall, low] = STOREYS;
    let [near, across, behind] = rows(tall, [way, GAP]);
    let mut wings = vec![
        wing(near, [left, half - COURT], 1),
        wing(across, [right, -half], 3),
        wing(behind, [right + DEPTH, -COURT], 2),
    ];

    // Both blocks at the lobby lie between the facades of both towers that lead to it.
    let start = left - length;
    let [lifts, stairs] = lobby();
    let front = half - COURT - depth;
    wings.push(wing(lifts, [start, front], 0));
    wings.push(wing(stairs, [left, front - LOBBY], 2));

    // The second tower starts behind the stairs.
    let back = front - LOBBY - DEPTH;
    let court = back + half;
    let [near, across, behind] = rows(low, [back.abs() - front.abs(), GAP]);
    wings.extend([
        wing(near, [start, back], 3),
        wing(across, [start - COURT, half + court - COURT], 1),
        wing(behind, [start - COURT - DEPTH, court], 0),
        wing(
            block(long.clone(), low, [0; 2]),
            [start + DEPTH, court - COURT],
            2,
        ),
    ]);

    Design {
        wings,
        ..block(long, tall, [0; 2])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::RoomKind;

    /// Whether `units` are `cm` long, give or take `off`.
    fn is_near(units: i32, cm: i32, off: i32) -> bool {
        (units * 25 - cm * 4).abs() <= off * 4
    }

    /// The numbers that were sourced or scaled, and how far off they are at most.
    #[test]
    fn the_towers_follow_the_drawing() {
        assert!(is_near(BAY, 456, 7) && is_near(DEPTH, 605, 7));
        assert!(is_near(GALLERY, 150, 7) && is_near(cm(168), 168, 7));
        assert!(is_near(COURT - 2 * GALLERY, 1524, 25));

        let design = twin_tower();
        let place = |number: usize| design.wings[number - 1].place.at;
        // The same corner of both towers, once they are turned alike.
        let [first, second] = [place(3), place(8)];
        let first = first - IVec2::new(DEPTH + COURT / 2, -COURT / 2);
        let second = second + IVec2::new(DEPTH + COURT / 2, -COURT / 2);
        let off = first - second;
        assert!(is_near(off.x, 2610, 25), "{off}");
        assert!(is_near(off.y, 2370, 110), "{off}");
    }

    #[test]
    fn a_storey_has_34_flats_4_lifts_and_3_stairs() {
        let design = twin_tower();
        let wings = design.wings.iter().map(|wing| &wing.design);
        let plans: Vec<_> = std::iter::once(&design)
            .chain(wings)
            .map(|design| &design.section)
            .collect();
        let count = |kind| {
            let rooms = plans.iter().flat_map(|plan| &plan.legend);
            rooms.filter(|(.., k)| *k == kind).count()
        };

        assert_eq!(count(RoomKind::Living), 34);
        assert_eq!(count(RoomKind::Lift), 4);
        assert_eq!(count(RoomKind::Stair), 3);
    }
}
