//! Series 1-464: the five-storey panel block without a lift.
//!
//! Sourced: cross walls at 2.6 and 3.2 m, floor spans of 5.76 m
//! (<https://world-housing.net/?p=46152>), four sections with 80 flats in 5 storeys, so four
//! flats per landing (<https://t-j.ru/1-464-plan/>).
//!
//! Estimated: storey height, sill and head, plinth, and the room layout, which follows the usual
//! pattern (walk-through living rooms, tiny bathrooms) without copying a drawing.

use super::{Design, cm, layouts::mirrored};
use crate::plan::RoomKind::{Bath, Bedroom, Hall, Kitchen, Living, Stair};
use crate::plan::SectionPlan;

/// Four flats around a landing: two-room flats at the sides, one-room flats at the back. Rows
/// run from the entrance side to the back.
fn section() -> SectionPlan {
    SectionPlan {
        cols: mirrored(&[cm(320), 22, 20], 2 * cm(160)),
        rows: vec![48, 22, 18, 24, 80],
        map: ["LKKSSkkl", "LBHSShbl", "LHHSShhl", "MXYYyyxm", "MRRQqrrm"]
            .map(str::to_owned)
            .to_vec(),
        legend: vec![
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
        balconies: "LlRr".to_owned(),
        bends: Vec::new(),
    }
}

/// The design of the type.
pub(super) fn design() -> Design {
    Design::block(section(), 5)
}
