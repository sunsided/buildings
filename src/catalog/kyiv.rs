//! Types of Kyiv.
//!
//! # KT
//!
//! Sourced: project 111-161-1/1.2, a house of twelve storeys, from scans of its sheet and the text of
//! <https://uk.wikipedia.org/wiki/КТ_(серія_будинків)>. A section has eight bays of 3.30 m and a depth
//! of 1.60, 4.10, 1.60, 4.10 and 1.60 m. Two flats of three rooms reach from facade to facade, two of
//! two rooms lie between them. Kitchens have 8.3 m², balconies are 1.60 m deep and two bays wide, the
//! stairwells stand out as far, flats have storerooms, gables have no windows, and fine gravel covers
//! the panels. Houses of 16 storeys are made of the same parts. The first was built in 1975.
//!
//! Scaled from the drawing, which has no numbers there: depths of kitchens, bathrooms and halls.
//!
//! Not as in the source, for the sake of the generator: storeys are 2.75 m high instead of 2.80 m. The
//! part that stands out is as wide as the stairs, not two bays, as it has no open balconies that lead to
//! the stairs. The two lifts are on both sides of the landing instead of next to each other, with
//! storerooms in place of the lobby, and the corridor belongs to the halls. Loggias at the ends of a
//! section are parts of their rooms. Both rooms at a balcony have a door to it.
//!
//! Estimated: colours (from photos), windows, plinth, roof edge, and everything else.
//!
//! # Khrushchivka
//!
//! Sourced: series 1-464 as it stands in a district of Kyiv, from the plan on page 147 of Illia
//! Mitalov's thesis "Kyiv residential upgrade", TU Wien, 2021
//! (<https://repositum.tuwien.at/handle/20.500.12708/17937>). Bays are 2.6, 3.2, 2.6, 2.6, 2.6, 3.2 and
//! 2.6 m wide, storeys 2.70 m high. Around each stairwell there are three flats of two rooms and one of
//! three, all with a living room one walks through and a balcony at it. The depth of 11.5 m is from
//! there and from two floor spans of 5.76 m (<https://world-housing.net/?p=46152>).
//!
//! Scaled from the drawing: depths of kitchens, bathrooms and halls.
//!
//! Not as in the source, for the sake of the generator: storeys are 2.75 m high, the stairwell is 15 cm
//! wider, and bathrooms are narrower, so that doors fit beside them.
//!
//! Estimated: colours, windows, plinth, roof edge, and everything else.

use super::layouts::{legend, mirrored};
use super::{Balcony, Design, Roof, choice};
use crate::paint::palette;
use crate::plan::RoomKind::{Bath, Bedroom, Hall, Kitchen, Living, Store};
use crate::plan::SectionPlan;
use crate::solids::Material;

/// Four flats. `A`, `M` and `C` are the rooms of the one at the end, with the kitchen `K`, the storeroom
/// `T`, the bathroom `B` and the hall `H`; `P` and `R` those of the one between, with the kitchen `Q`,
/// the bathrooms `W` and `X` and the hall `Y`.
fn eight_bays() -> SectionPlan {
    SectionPlan {
        // Rounded so that each line is off by less than a unit. The third and fourth bay are split.
        cols: mirrored(&[52, 54, 26, 26, 24], 60),
        rows: vec![42, 26, 24, 24, 26, 26, 40],
        map: [
            "AMKKTSStkkma",
            "AMBHHSShhbma",
            "AHHHESSFhhha",
            "CHYYYYyyyyhc",
            "CPYYYWwyyypc",
            "CPRRYXxyrrpc",
            "CPRRQQqqrrpc",
        ]
        .map(str::to_owned)
        .to_vec(),
        legend: legend(
            &[
                ('A', 1, Bedroom),
                ('M', 1, Bedroom),
                ('C', 1, Living),
                ('K', 1, Kitchen),
                ('T', 1, Store),
                ('B', 1, Bath),
                ('H', 1, Hall),
                ('P', 2, Living),
                ('R', 2, Bedroom),
                ('Q', 2, Kitchen),
                ('W', 2, Bath),
                ('X', 2, Bath),
                ('Y', 2, Hall),
            ],
            4,
        ),
        balconies: "PpRr".to_owned(),
        bends: Vec::new(),
    }
}

/// The tall block of the 1970s and later, with 12 or 16 storeys.
pub(super) fn kt(seed: u32) -> Design {
    Design {
        walls: &palette::KYIV,
        balcony: Balcony::Shared(Material::Concrete),
        balcony_depth: 26,
        balconies_from: 0,
        stair_bay: 26,
        playgrounds: true,
        roof: Roof::Parapet(14),
        ..Design::block(eight_bays(), choice(seed, &[12, 16]))
    }
}

/// Four flats, of which the one behind the stairs on the right has a room more. `L` and `N` are the
/// rooms of those at the front, `Q` and `P` of the one behind on the left, `U`, `V` and `T` of the one
/// on the right.
fn seven_bays() -> SectionPlan {
    let mut legend = legend(
        &[
            ('L', 1, Living),
            ('N', 1, Bedroom),
            ('K', 1, Kitchen),
            ('B', 1, Bath),
            ('H', 1, Hall),
        ],
        4,
    );
    legend.extend([
        ('Q', 2, Living),
        ('P', 2, Bedroom),
        ('G', 2, Kitchen),
        ('X', 2, Bath),
        ('Y', 2, Hall),
        ('U', 3, Living),
        ('V', 3, Bedroom),
        ('T', 3, Bedroom),
        ('J', 3, Kitchen),
        ('W', 3, Bath),
        ('Z', 3, Hall),
    ]);

    SectionPlan {
        cols: mirrored(&[42, 50, 18, 24], 44),
        rows: vec![36, 36, 20, 20, 36, 36],
        map: [
            "NLKKSSkkln",
            "NLHBSSbhln",
            "NLHHSShhln",
            "PQYYYZZZUV",
            "PQYXWZTTUV",
            "PQGGJJTTUV",
        ]
        .map(str::to_owned)
        .to_vec(),
        legend,
        balconies: "LlQU".to_owned(),
        bends: Vec::new(),
    }
}

/// The five-storey walk-up block of the 1960s.
pub(super) fn khrushchivka() -> Design {
    Design::block(seven_bays(), 5)
}
