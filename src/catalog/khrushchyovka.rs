//! Series 1-464: the five-storey panel block without a lift.
//!
//! Sourced: cross walls at 2.6 and 3.2 m, floor spans of 5.76 m
//! (<https://world-housing.net/?p=46152>), four sections with 80 flats in 5 storeys, so four
//! flats per landing (<https://t-j.ru/1-464-plan/>).
//!
//! Estimated: storey height, sill and head, plinth, and the room layout, which follows the usual
//! pattern (walk-through living rooms, tiny bathrooms) without copying a drawing.

use super::{Design, cm};
use crate::plan::RoomKind::{Bath, Bedroom, Hall, Kitchen, Living, Stair};
use crate::plan::SectionPlan;

/// Four flats around a landing: two-room flats at the sides, one-room flats at the back. Rows
/// run from the entrance side to the back.
const SECTION: SectionPlan = SectionPlan {
    cols: &[cm(320), 22, 20, cm(160), cm(160), 20, 22, cm(320)],
    rows: &[48, 22, 18, 24, 80],
    map: &[
        "LKKSSkkl", //
        "LBHSShbl", "LHHSShhl", "MXYYyyxm", "MRRQqrrm",
    ],
    legend: &[
        ('S', 0, Stair),
        ('L', 1, Living),
        ('K', 1, Kitchen),
        ('B', 1, Bath),
        ('H', 1, Hall),
        ('M', 1, Bedroom),
        ('X', 2, Bath),
        ('Y', 2, Hall),
        ('R', 2, Living),
        ('Q', 2, Kitchen),
        ('x', 3, Bath),
        ('y', 3, Hall),
        ('r', 3, Living),
        ('q', 3, Kitchen),
        ('l', 4, Living),
        ('k', 4, Kitchen),
        ('b', 4, Bath),
        ('h', 4, Hall),
        ('m', 4, Bedroom),
    ],
    balconies: "LlRr",
};

/// The design of the type.
pub(super) fn design() -> Design {
    Design {
        section: SECTION,
        storeys: 5,
        storey_height: cm(275),
        plinth: cm(88),
        sill: cm(88),
        head: cm(225),
        balcony_depth: cm(88),
        balconies_from: 1,
    }
}
