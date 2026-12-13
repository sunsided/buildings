//! Types of Asia.
//!
//! Sourced: the 2DK flat of the Japan Housing Corporation's standard designs of 1967, from figure 1
//! and the text of the Concrete Journal, Vol. 6 No. 1, January 1968, pages 34 to 39
//! (<https://www.jstage.jst.go.jp/article/coj1963/6/1/6_34/_pdf/-char/ja>). Two mirrored flats share
//! a stairwell. On its side a flat has a closet, a room, toilet and washroom, bath and entrance
//! (990, 2700, 1200 and 1350 mm wide), then half of the stairwell, 1140 mm; on the other side a room and a
//! kitchen to dine in, 3690 mm each, behind a balcony along both that is 1100 mm deep. The rooms are
//! 3230 and 2880 mm deep. The stairwell stands out by 1010 mm, its flights are about 1 m wide, and one
//! enters the second room through the kitchen. Storeys are 2.60 m high with ceilings at about 2.35 m.
//!
//! Not as in the source, for the sake of the generator: storeys are 2.50 m high, as their height has
//! to be a multiple of 25 cm, which leaves ceilings at 2.38 m. Stairs are flatter than real ones and
//! so reach about 60 cm further into the house, and the entrance with them, at the expense of the
//! kitchen. The closet is a part of its room, and the store at the end of the balcony is missing.
//!
//! Estimated: number of storeys in this block (the paper is from a time when five were usual), windows,
//! plinth, roof edge, colours and railings, and everything else.

use super::layouts::{legend, mirrored};
use super::{Balcony, Cladding, Design, Roof, cm};
use crate::paint::palette;
use crate::plan::RoomKind::{Bath, Bedroom, Hall, Kitchen};
use crate::plan::SectionPlan;

/// Two flats of type 2DK. `M` is the room on the side of the stairs, with the closet, `W` the toilet
/// and washroom, `B` the bath, `D` the kitchen.
fn two_dk() -> SectionPlan {
    SectionPlan {
        // Rounded so that each line is off by less than a unit.
        cols: mirrored(&[62, 18, 22], 36),
        rows: vec![34, 22, 10, 40],
        map: ["MWBSSbwm", "MHHSShhm", "RHHSShhr", "RDDDdddr"]
            .map(str::to_owned)
            .to_vec(),
        legend: legend(
            &[
                ('M', 1, Bedroom),
                ('W', 1, Bath),
                ('B', 1, Bath),
                ('H', 1, Hall),
                ('D', 1, Kitchen),
                ('R', 1, Bedroom),
            ],
            2,
        ),
        balconies: "RrDd".to_owned(),
        bends: Vec::new(),
    }
}

/// The five-storey walk-up block of the type of 1967.
pub(super) fn danchi() -> Design {
    Design {
        storey_height: 40,
        // As low as leaves headroom below the first flight.
        plinth: 16,
        sill: 14,
        head: 34,
        stair_bay: cm(101),
        cladding: Cladding::Cast,
        walls: &palette::DANCHI,
        balcony: Balcony::Shared,
        balcony_depth: cm(110),
        balconies_from: 0,
        roof: Roof::Parapet(4),
        ..Design::block(two_dk(), 5)
    }
}
