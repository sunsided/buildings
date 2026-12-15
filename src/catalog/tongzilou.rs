//! Dormitories of Chinese work units.
//!
//! "Tongzilou" (筒子楼), tube house, is what houses with one room per household along a corridor are
//! called. Kitchens, water taps and toilets are for a whole storey.
//!
//! # Beijing: a block of 1953
//!
//! Sourced: figure 12.35 in Hui Xiaoxi's thesis on public housing in Beijing, TU Delft 2013, page 635
//! (<https://journals.open.tudelft.nl/abe/article/download/hui/pdf/610>). Rooms lie on both sides of a
//! corridor with a window at each end. The house has 17 bays, with stairs in the fifth from each end. On
//! the side of the stairs there are ten rooms, two kitchens beside the stairs, a water room and toilets
//! for women and men; on the other side there are fifteen rooms, and opposite to the stairs two halls that
//! are open to the corridor. Corner rooms have a window in the end wall, too. Such houses had two or three
//! storeys (page 217), and storeys of the 1950s in Beijing were up to 3.3 m high (page 244, about flats).
//!
//! Derived, as the drawing has neither dimensions nor a scale: each room is marked with 18.95 m². If that is
//! the area between its walls, a room is 3.46 m wide and 5.48 m deep, a bay is 3.69 m wide, the house
//! 13.98 m deep, the corridor 2.00 m wide between the middles of its walls, and the stairs stand out by
//! 0.62 m.
//!
//! Not as in the source, for the sake of the generator: a section of nine bays with one stairwell repeats,
//! so a house of two sections has 18 bays and 28 rooms on each storey. Each section has one kitchen, one
//! water room and one room with toilets. One enters the house through the stairwell, while the drawing has
//! doors in the halls opposite, too. Bathrooms beside the toilets are missing, and so are the shafts behind
//! the stairs. Storeys are 3.25 m high.
//!
//! Sourced: tenants have filled the corridors with storage and kitchens of their own (page 635, about all
//! such houses of that estate). Estimated: that six in ten have a stove there, and as many a cupboard. They
//! stand on one side only, to leave a way.
//!
//! Estimated: three storeys rather than two, brick walls and their colours, the roof, windows, the plinth,
//! and everything else.
//!
//! # Changsha: the dormitory of a transport fleet
//!
//! Sourced: a survey by students in the Docomomo E-proceedings 8, 2017, pages 75 to 82
//! (<https://blogs.ed.ac.uk/docomomoiscul/wp-content/uploads/sites/8300/2018/07/Docomomo-E-proceedings-8.pdf>).
//! They call it a tongzilou and date it to the 1950s, though rooms lie on one side of the corridor only. Two
//! mirrored halves have six bays each, 3400, 3500, 3500, 3400, 3500 and 3400 mm wide, 41.4 m in all. Rooms
//! are 4700 mm deep, the corridor has 1300 mm, and what lies opposite 3000 mm. The stairwell is in the third
//! bay, next to a kitchen. The corridor ends at the first and last bay of each half, whose rooms go through
//! to the other facade. There are three storeys of 2950 mm under a pitched roof. The outer brick is grey.
//!
//! Hardly legible in the drawing: how far the stairwells stand out, about 700 mm, which is also what the
//! proportions say. The text gives the depth of a room as 4.7 m on one page and as 4.9 m on another; the
//! drawing has the former.
//!
//! Not as in the source, for the sake of the generator: both halves are the same instead of mirrored.
//! Stairs have two flights instead of a straight one along the corridor, so the stairwell stands out by
//! 1.25 m. Storeys are 3.00 m high. The ground floor lies 88 cm above the street instead of 18, for headroom
//! below the first half landing. The roof slopes to all sides and is of sheet metal, instead of a gable with
//! red tiles. The toilets are in a room of their own; those in the drawing are in the stairwell.
//!
//! Estimated: that the rooms in the second and the fifth bay, opposite to the corridor, were for toilets and
//! for washing. The survey shows how they are used today, mostly as private kitchens, and that differs from
//! storey to storey. Windows, and everything else.

use super::{Cladding, Design, Roof, cm};
use crate::paint::palette;
use crate::plan::RoomKind::{Bedroom, Corridor, Kitchen, Living, Stair, Toilets, Washroom};
use crate::plan::SectionPlan;

/// A plan with a household in each room of `singles`, and shared rooms: the stairs `S`, the corridor `-`, a
/// kitchen `K`, a washroom `W` and toilets `T`.
fn dormitory(cols: &[i32], rows: [i32; 3], map: [&str; 3], singles: &str) -> SectionPlan {
    let shared = [
        ('S', 0, Stair),
        ('-', 0, Corridor),
        ('K', 0, Kitchen),
        ('W', 0, Washroom),
        ('T', 0, Toilets),
    ];
    let singles = singles.chars().zip(1..);

    SectionPlan {
        cols: cols.to_vec(),
        rows: rows.to_vec(),
        map: map.map(str::to_owned).to_vec(),
        legend: shared
            .into_iter()
            .chain(singles.map(|(key, flat)| (key, flat, Living)))
            .collect(),
        balconies: String::new(),
        bends: Vec::new(),
    }
}

/// Nine bays of the house in Beijing. The corridor widens to a hall opposite to the stairs.
fn nine_bays() -> SectionPlan {
    dormitory(
        // Even, and 3.69 m on average.
        &[60, 58, 60, 58, 60, 58, 60, 58, 60],
        [96, 32, 96],
        ["ABCDSKWTE", "---------", "FGHI-JLMN"],
        "ABCDEFGHIJLMN",
    )
}

/// The block of 1953 in Beijing.
pub(super) fn beijing() -> Design {
    Design {
        storey_height: 52,
        // As low as leaves headroom below the first flight.
        plinth: 12,
        head: 40,
        end_windows: true,
        stair_bay: cm(62),
        cladding: Cladding::Brick,
        walls: &palette::BEIJING,
        roof: Roof::Hip,
        corridor_things: 0.6,
        ..Design::block(nine_bays(), 3)
    }
}

/// Half of the house in Changsha. `P` and `Q` are the parts of the rooms `A` and `F` beside the corridor.
fn six_bays() -> SectionPlan {
    let mut plan = dormitory(
        &[54, 56, 56, 54, 56, 54],
        [48, 20, 76],
        ["PTSKWQ", "P----Q", "ABCDEF"],
        "PBCDEQ",
    );
    plan.legend.extend([('A', 1, Bedroom), ('F', 6, Bedroom)]);

    plan
}

/// The house of the transport fleet in Changsha.
pub(super) fn changsha() -> Design {
    Design {
        storey_height: 48,
        // As low as leaves headroom below the first flight.
        plinth: 14,
        steep_stairs: true,
        stair_bay: cm(125),
        cladding: Cladding::Brick,
        walls: &palette::GREY_BRICK,
        roof: Roof::Hip,
        ..Design::block(six_bays(), 3)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::{INNER, OUTER};

    /// Each axis of the drawing is within 8 cm of a line of the grid.
    #[test]
    fn the_house_in_changsha_is_as_large_as_drawn() {
        let plan = six_bays();
        let is_near = |units: i32, millimetres: i32| (units * 125 - millimetres * 2).abs() < 160;
        let mut line = [0; 2];
        for (units, millimetres) in plan.cols.iter().zip([3400, 3500, 3500, 3400, 3500, 3400]) {
            line = [line[0] + units, line[1] + millimetres];
            assert!(is_near(line[0], line[1]), "{line:?}");
        }
        for (units, millimetres) in plan.rows.iter().zip([3000, 1300, 4700]) {
            assert!(is_near(*units, millimetres), "{units}");
        }
    }

    /// The rooms in Beijing have the area in the drawing, as far as walls are as thick as there.
    #[test]
    fn rooms_in_beijing_are_as_large_as_marked() {
        let plan = nine_bays();
        let depth = plan.rows[0] - OUTER;
        for bay in &plan.cols {
            // A unit has 6.25 cm.
            let area = f64::from((bay - INNER) * depth) * 0.0625 * 0.0625;
            assert!((area - 18.95).abs() < 2.0, "{area} m²");
        }
    }
}
