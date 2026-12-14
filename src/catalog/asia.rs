//! Types of Asia.
//!
//! # Japan: danchi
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
//!
//! # China: Type 2 of Beijing
//!
//! Sourced: the design of 1955 in figure 1 of an article in the Docomomo Journal, No. 74
//! (<https://docomomojournal.com/index.php/journal/article/download/723/550/3490>, page 71), redrawn by
//! its author after a book of the Beijing Institute of Architectural Design. It is based on the Soviet
//! plan of five bays, has only rooms of 3.2 by 6 m, and three flats around each stairwell. A section is
//! 16.32 m long and 12.00 m deep. Where kitchens, bathrooms and halls are is from the drawing, which
//! has no balconies. The roof is pitched
//! (<https://ind-building.cscec.com/zjlt/zjgd/201608/2957370.html>).
//!
//! Scaled from the drawing, which has no numbers there: depths of kitchens, bathrooms and halls, and
//! the width of the bathrooms.
//!
//! Not as in the source, for the sake of the generator: all bays are 3.25 m wide, where the drawing has
//! slightly different ones, so a section is 7 cm shorter.
//!
//! Estimated: number of storeys, storey height, brick walls and their colours, windows, and everything
//! else. The article only says that most houses in China had walls of brick until 1970.
//!
//! # Singapore: slab of the Housing and Development Board
//!
//! Sourced: the "3-Room Improved (Corridor)" flat, built from 1966 on, from a drawing at
//! <https://www.housingmap.sg/hdb-floor-plans/HDB-1966-1980-3I-corridor-60sqm.png>. It is 6.00 m wide
//! and 10.75 m deep, behind an access balcony of 1.95 m. One enters the living room, 3.00 by 5.50 m, next
//! to a bedroom that is 4.00 m deep. Behind them are a kitchen, 2.90 m wide, and another bedroom, 4.20 m
//! deep, then bath and toilet, 1.80 m wide and 2.55 m deep together. Blocks of the 1960s mostly had ten
//! storeys and twelve flats on each (<https://www.housingmap.sg/hdb-1960/>). Parapets along the
//! corridors were mostly of concrete
//! (<https://www.docomomo.sg/happenings/hdb-public-housing-1960-1980-the-first-two-decades>).
//!
//! Sourced for about half of the seeds, which stand on pillars: flats started on the second level only in
//! the 1970s, above an open space with columns, its floor grey and its walls white
//! (<https://en.wikipedia.org/wiki/Void_deck>). Such "void decks" are first mentioned in 1967
//! (<https://www.docomomo.sg/happenings/hdb-public-housing-1960-1980-the-first-two-decades>), and flats
//! of the type above were built until the late 1970s, in blocks of mostly 10 to 16 storeys
//! (<https://www.housingmap.sg/hdb-1970/>). The other seeds have the ground floor that was lived in, as
//! usual before.
//!
//! Sourced, but for later houses: 2.80 m from floor to floor, page 6 of a guide to precast parts
//! (<https://bca.gov.sg/publications/BuildabilitySeries/others/HDB_Precast_pictorial_guide_BCA.PDF>).
//!
//! Sourced: laundry hangs on bamboo poles outside the kitchen windows
//! (<https://biblioasia.nlb.gov.sg/vol-12/issue-3/oct-dec-2016/publichouse-pvtlives/>). Outdoor units of
//! air conditioners have to hang from steel brackets, or stand on a ledge made for them
//! (<https://www1.bca.gov.sg/safety-and-standards/periodic-building-inspections/air-conditioning-safety/>).
//! Only from an excerpt in search results: older blocks have no such ledges, so there they hang on the
//! outer wall (<https://www.mnd.gov.sg/newsroom/speeches/view/written-answer-by-ministry-of-national-development-on-measures-in-place-to-ensure-owners-of-older-hdb-flats-maintain-and-ensure-their-air-conditioner-brackets-are-securely-affixed>).
//!
//! Not as in the source, for the sake of the generator: storeys are 2.75 m high, the kitchen is 3.00 m
//! wide, and the recess of 1.30 m beside the bath is a part of the bedroom, which has its window there.
//! Refuse chutes are missing.
//!
//! Estimated: where stairs and lifts are and how large, that every second flat is mirrored, colours,
//! windows, roof edge, the share of flats with laundry out (60 %) and with an outdoor unit (50 %), how
//! long the poles are, how many, and where the units hang, and everything else. On pillars: that those
//! houses have as many storeys, the open one among them, and it is as high as the others; the size of
//! the pillars, their places below the walls between flats, and that both ends are open, too.

use super::layouts::{legend, mirrored};
use super::{Balcony, Cladding, Design, Roof, cm};
use crate::noise;
use crate::paint::palette;
use crate::plan::RoomKind::{Bath, Bedroom, Hall, Kitchen, Lift, Living, Stair};
use crate::plan::SectionPlan;
use crate::solids::Material;
use crate::solids::add_ons::AddOns;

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
        balcony: Balcony::Shared(Material::Bars),
        balcony_depth: cm(110),
        balconies_from: 0,
        roof: Roof::Parapet(4),
        ..Design::block(two_dk(), 5)
    }
}

/// Three flats of two rooms each. `L` and `M` are the rooms of the one beside the stairs, `N` and `n`
/// those of the one behind them, with the kitchen `Q`, the hall `Y` and the bathroom `X`.
fn five_bays() -> SectionPlan {
    let mut legend = legend(
        &[
            ('L', 1, Living),
            ('M', 1, Bedroom),
            ('K', 1, Kitchen),
            ('H', 1, Hall),
            ('B', 1, Bath),
        ],
        3,
    );
    legend.extend([
        ('N', 2, Living),
        ('n', 2, Bedroom),
        ('Y', 2, Hall),
        ('X', 2, Bath),
        ('Q', 2, Kitchen),
    ]);

    SectionPlan {
        cols: mirrored(&[52, 20, 32], 52),
        rows: vec![28, 36, 32, 22, 38, 36],
        map: [
            "LKKSSkkl", "LHBSSbhl", "LHHSShhl", "MNNYYnnm", "MNNYXnnm", "MNNQQnnm",
        ]
        .map(str::to_owned)
        .to_vec(),
        legend,
        balconies: String::new(),
        bends: Vec::new(),
    }
}

/// The brick house of 1955.
pub(super) fn beijing_type2() -> Design {
    Design {
        storey_height: 48,
        // As low as leaves headroom below the first flight.
        plinth: 12,
        head: 38,
        cladding: Cladding::Brick,
        walls: &palette::BEIJING,
        roof: Roof::Hip,
        ..Design::block(five_bays(), 4)
    }
}

/// Flats of three rooms side by side along a corridor, every second one mirrored, with stairs and a
/// lift in their middle.
fn three_room_flats() -> SectionPlan {
    /// Letters for the rooms of a flat and, as small letters, of the mirrored one next to it: living
    /// room, kitchen, bedrooms at the corridor and at the back, bath, toilet.
    const PAIRS: [&str; 3] = ["ABCDFG", "HIJKLM", "NOPQRT"];
    let mut plan = SectionPlan {
        cols: Vec::new(),
        // From the corridor, these end: lift, front bedroom, living room, back bedroom, bath, toilet.
        rows: vec![36, 28, 24, 44, 18, 22],
        map: vec![String::new(); 6],
        legend: vec![('S', 0, Stair), ('E', 0, Lift)],
        balconies: String::new(),
        bends: Vec::new(),
    };
    let flats = PAIRS.map(|pair| [pair.to_owned(), pair.to_ascii_lowercase()]);
    for (number, keys) in (0_u8..).zip(flats.iter().flatten()) {
        let is_mirrored = number % 2 == 1;
        if number == 3 {
            add_core(&mut plan, keys);
        }
        add_flat(&mut plan, keys, is_mirrored);

        let rooms = [Living, Kitchen, Bedroom, Bedroom, Bath, Bath];
        let rooms = keys.chars().zip(rooms);
        plan.legend
            .extend(rooms.map(|(key, kind)| (key, number + 1, kind)));
    }

    plan
}

/// Adds the columns of a flat whose rooms are drawn as `keys`.
fn add_flat(plan: &mut SectionPlan, keys: &str, is_mirrored: bool) {
    /// Which rooms lie in the three columns of each row.
    const ROOMS: [[usize; 3]; 6] = [
        [0, 2, 2],
        [0, 2, 2],
        [0, 3, 3],
        [1, 3, 3],
        [1, 4, 3],
        [1, 5, 3],
    ];
    let order = if is_mirrored { [2, 1, 0] } else { [0, 1, 2] };
    let keys: Vec<char> = keys.chars().collect();

    plan.cols.extend(order.map(|col| [48, 28, 20][col]));
    for (line, rooms) in plan.map.iter_mut().zip(ROOMS) {
        line.extend(order.map(|col| keys[rooms[col]]));
    }
}

/// Adds the columns of the stairs, at the end of a way through the house, and of the lift. Behind that
/// go the bedrooms of the next flat, whose rooms are drawn as `keys`.
fn add_core(plan: &mut SectionPlan, keys: &str) {
    let room = |index| keys.chars().nth(index).unwrap_or('S');
    let behind = ['E', room(2), room(3), room(3), room(3), room(3)];

    plan.cols.extend([26; 3]);
    for (line, key) in plan.map.iter_mut().zip(behind) {
        line.extend(['S', 'S', key]);
    }
}

/// The slab of the 1960s, with ten storeys and twelve flats on each if it has two sections. About half of
/// the seeds give one of the 1970s, on pillars.
pub(super) fn hdb_slab(seed: u32) -> Design {
    let design = Design {
        storey_height: 44,
        gallery: Some(32),
        plinth: 4,
        cladding: Cladding::Cast,
        walls: &palette::WHITEWASH,
        roof: Roof::Parapet(8),
        add_ons: AddOns {
            poles: 0.6,
            coolers: 0.5,
            ..AddOns::NONE
        },
        ..Design::block(three_room_flats(), 10)
    };

    if noise::chance(noise::mix(seed, 72), 0.5) {
        design.on_pillars()
    } else {
        design
    }
}
