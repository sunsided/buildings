//! Hong Kong: the Mark I resettlement block.
//!
//! Sourced: the plan in the annual report of the Commissioner for Resettlement for 1954-55, reprinted as
//! figure 2 of an article in Architecture 2024, 4, page 92
//! (<https://researchonline.rca.ac.uk/5721/1/architecture-04-00007-with-cover.pdf>). Two wings lie beside
//! each other, 33'-10" apart. Each is 26'-0" deep and has bays of 10'-0" with two rooms back to back, and
//! an access balcony of 3'-10" along both sides. A link between the middles of the wings has an open
//! passage and flush latrines, one room for females and one for males. The wings have stairs at their ends
//! and, next to the link, a washing area and a bath. The article gives 120 square feet for a room, six or
//! seven storeys, and 60 units on each.
//!
//! Counted in the drawing: 17 bays in each wing, so it is 51.8 m long, and eight risers in each flight.
//!
//! Scaled from the drawing, which has no numbers there: the balconies around the gables are as wide as the
//! others, the passage is 1.30 m wide, the latrines are 2.98 m deep, and where the link stands.
//!
//! Not as in the source, for the sake of the generator:
//!
//! * Back to back, the rooms of a wing are two blocks with an outer wall each, 50 cm together, where the
//!   drawing has one thin partition. A wing is 8.00 m deep rather than 7.92, and a room has 3.50 m of
//!   that inside its walls, which leaves it about a square metre less. The walls between the blocks
//!   on the roof come from this, too.
//! * The row with the stairs is two blocks end to end, so the wall between washing area and bath has 50 cm,
//!   too. The drawing has the same wall as elsewhere.
//! * Washing area, bath and stairs are open to the balcony or partly so in the drawing. Here they have
//!   walls with doors. The washing area has sinks rather than a standpipe, and so has the bath, which has
//!   cubicles in the drawing.
//! * The latrines are entered from the passage rather than from the balconies, and have four cubicles each
//!   instead of six. The pillars beside the link are missing.
//! * Steps are 12.5 by 18.75 cm, where the drawing has fewer that are about 27 cm deep, and half landings
//!   are 88 cm deep rather than 1.27 m.
//! * People cooked on the balconies, according to excerpts in search results. Nothing stands there.
//!
//! Estimated: the height of the storeys, 2.75 m, which makes each of the 16 risers 17 cm high; that half of
//! the houses have six storeys; that all of them, the link too, are equally high; windows, colours, plinth,
//! parapets, and everything else.

use glam::IVec2;

use super::{Cladding, Design, Roof, cm};
use crate::noise;
use crate::paint::palette;
use crate::plan::RoomKind::{Living, Stair, Toilets, Washroom};
use crate::plan::SectionPlan;
use crate::units::PER_METRE;
use crate::wing::{Place, Wing};

/// Bays of a wing.
const BAYS: i32 = 17;
/// Where the washing area ends and the bath begins.
const MIDDLE: i32 = 8;
/// Depth of half a wing, one row of rooms, in units.
const ROW: i32 = 64;
/// Width of the balconies, in units.
const BALCONY: i32 = cm(117);
/// Between the balconies of both wings, in units.
const APART: i32 = cm(1031);
/// The link in units: where the latrines begin along the wings, how deep they are, and how wide the
/// passage beside them is.
const LINK: [i32; 3] = [404, cm(298), cm(130)];

/// The rooms of a row without stairs.
const OUTSIDE: &str = "ACDEFGHIJKLMNOPQR";

/// The line before bay number `bay` in units, even and as near to the drawing as possible.
const fn line(bay: i32) -> i32 {
    /// Width of a bay in millimetres: ten feet.
    const BAY: i32 = 3048;

    (bay * BAY * PER_METRE + 1000) / 2000 * 2
}

/// A row of rooms with a letter for each bay between the lines `from` and `to`. It is drawn as seen from
/// the link if it is `turned` around, so its first bay is the last one then. `S` are stairs, `W` and `B`
/// washing area and bath, all others rooms. Doors are beside the next room, or in the wing of `small`
/// letters beside the previous one.
fn row([from, to]: [i32; 2], keys: &str, is_turned: bool, is_small: bool) -> SectionPlan {
    let mut cols: Vec<i32> = (from..to).map(|bay| line(bay + 1) - line(bay)).collect();
    if is_turned {
        cols.reverse();
    }

    let mut legend = Vec::new();
    let mut flat = 0;
    for key in keys.chars() {
        let kind = match key {
            'S' => Stair,
            'W' | 'B' => Washroom,
            _ => Living,
        };
        flat += u8::from(kind == Living);
        let key = if is_small && kind != Stair {
            key.to_ascii_lowercase()
        } else {
            key
        };
        legend.push((key, if kind == Living { flat } else { 0 }, kind));
    }

    SectionPlan {
        cols,
        rows: vec![ROW],
        map: vec![legend.iter().map(|(key, ..)| key).collect()],
        legend,
        balconies: String::new(),
        bends: Vec::new(),
    }
}

/// The latrines for males and females, in the link.
fn latrines() -> SectionPlan {
    let half = APART / 4 * 2;

    SectionPlan {
        cols: vec![half, APART - half],
        rows: vec![LINK[1]],
        map: vec!["mF".to_owned()],
        legend: vec![('m', 0, Toilets), ('F', 0, Toilets)],
        balconies: String::new(),
        bends: Vec::new(),
    }
}

/// A part of the house of so many `storeys`, with balconies that go on around its first and second end as
/// `around` says.
fn block(section: SectionPlan, storeys: i32, around: [bool; 2]) -> Design {
    Design {
        gallery: Some(BALCONY),
        gallery_beyond: around.map(|goes_around| if goes_around { BALCONY } else { 0 }),
        gallery_ends: around,
        steep_stairs: true,
        plinth: 4,
        cladding: Cladding::Cast,
        walls: &palette::WHITEWASH,
        roof: Roof::Parapet(14),
        ..Design::block(section, storeys)
    }
}

/// Everything but the row of rooms that [`design`] begins with, as seen from that.
fn others(storeys: i32) -> Vec<Wing> {
    let [length, middle] = [line(BAYS), line(MIDDLE)];
    let yard = 2 * ROW + BALCONY;
    let second = yard + APART + BALCONY;
    let (left, right) = ([0, MIDDLE], [MIDDLE, BAYS]);
    let (first_end, last_end) = ([true, false], [false, true]);
    let latrines = Design {
        gallery: Some(LINK[2]),
        ..block(latrines(), storeys, [false; 2])
    };
    let rows = [
        (
            row(left, "WACDEFGS", true, false),
            last_end,
            [middle, 2 * ROW],
            2,
        ),
        (
            row(right, "SACDEFGHB", true, false),
            first_end,
            [length, 2 * ROW],
            2,
        ),
        (
            row(left, "SACDEFGW", false, true),
            first_end,
            [0, second],
            0,
        ),
        (
            row(right, "BACDEFGHS", false, true),
            last_end,
            [middle, second],
            0,
        ),
        (
            row([0, BAYS], OUTSIDE, true, true),
            [true; 2],
            [length, second + 2 * ROW],
            2,
        ),
    ];
    let rows = rows.map(|(section, around, at, turn)| (block(section, storeys, around), at, turn));
    let link = (latrines, [LINK[0], yard + APART], 3);

    rows.into_iter()
        .chain([link])
        .map(|(design, at, turn)| Wing {
            design,
            sections: 1,
            place: Place {
                at: IVec2::from(at),
                turn,
            },
        })
        .collect()
}

/// The block with both wings. It begins with the row of rooms that faces away from the link.
pub(super) fn design(seed: u32) -> Design {
    let storeys = if noise::chance(noise::mix(seed, 73), 0.5) {
        6
    } else {
        7
    };

    Design {
        wings: others(storeys),
        ..block(row([0, BAYS], OUTSIDE, false, false), storeys, [true; 2])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How far `units` are from a length in the drawing in inches, in millimetres.
    fn off(units: i32, inches: i32) -> f64 {
        f64::from(units) * 62.5 - f64::from(inches) * 25.4
    }

    #[test]
    fn the_house_is_as_large_as_drawn() {
        let house = design(0);
        for bay in 1..=BAYS {
            assert!(off(line(bay), 120 * bay).abs() < 62.5, "bay {bay}");
        }
        // The outer walls in the middle of each wing add to its depth.
        assert!(off(2 * ROW, 26 * 12).abs() < 80.0);
        assert!(off(BALCONY, 46).abs() < 62.5);
        assert!(off(APART, 33 * 12 + 10).abs() < 62.5);

        let whole = house.outline(1).size() + 2 * BALCONY;
        let drawn = [2 * 46 + BAYS * 120, 4 * 46 + 2 * 26 * 12 + 33 * 12 + 10];
        assert!(off(whole.x, drawn[0]).abs() < 125.0, "{whole}");
        assert!(off(whole.z, drawn[1]).abs() < 125.0, "{whole}");
    }

    #[test]
    fn each_storey_has_sixty_rooms() {
        let house = design(0);
        let wings = house.wings.iter().map(|wing| &wing.design);
        let plans = std::iter::once(&house).chain(wings).map(|d| &d.section);
        let flats = plans.map(|plan| plan.legend.iter().filter(|room| room.1 > 0).count());

        assert_eq!(flats.sum::<usize>(), 60);
    }
}
