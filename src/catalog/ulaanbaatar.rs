//! Types of Ulaanbaatar.
//!
//! # Ugsarmal
//!
//! "Ugsarmal bair" is what prefabricated houses of any series are called in Mongolia
//! (<https://en.wikipedia.org/wiki/Ugsarmal_bair>). This is one type of them. How many of the houses of
//! nine storeys are of this very type is not known.
//!
//! Sourced: type 92-07C-UB, drawn in Moscow in 1973 for Ulaanbaatar, from the plan in figure 14 of
//! Nikolay Erofeev and Łukasz Stanek, "Integrate, Adapt, Collaborate: Comecon Architecture in Socialist
//! Mongolia", ABE Journal 19, 2021, page 28 (<https://journals.openedition.org/abe/12604>). The sheet
//! shows the usual storey of a section of nine storeys and 36 flats. Bays are 3.00, 3.60, 3.00, 4.20,
//! 2.70, 3.60 and 3.00 m wide along the stairs, and 3.00, 3.60, 3.60, 3.60, 2.70, 3.60 and 3.00 m on
//! the other side. The depth is 5.40, 1.80 and 5.40 m. On each storey there are flats of three, one, two
//! and three rooms around the stairs and one lift. One enters them from two lobbies beside the landing.
//! Balconies lie side by side before the two bays at each end, on the side without the stairs. They
//! have 2.95 and 3.45 m², which makes them about 1.04 m deep.
//!
//! Scaled from the drawing, as its smaller numbers are hard to read: depths of kitchens, bathrooms,
//! toilets and halls, and where the lobbies end.
//!
//! Not as in the source, for the sake of the generator: the lift stands next to the stairwell, in place of a
//! storeroom, so that flights are wider than 1.05 m. No wall with a door divides the landing from the
//! stairs, but one divides it from each lobby. Loggias at both ends of the side with the stairs are parts of
//! their rooms, as are cupboards. Two storerooms of one flat are a single one. All windows of a
//! kind of room are equally wide, and the stairwell has one instead of two next to each other.
//!
//! Sourced, but for another type of the city: 2.80 m from floor to floor, printed for the low type 92-10C-UBD
//! of 1975, figure 6.12 in Nikolay Erofeev's thesis, Oxford, 2020
//! (<https://ora.ox.ac.uk/objects/uuid:397693d3-1847-4d72-b799-65c74c8f47d6>). Storeys are 2.75 m high
//! here, as their height has to be a multiple of 25 cm.
//!
//! Sourced, but not for a known type: pale grey panels and closed balcony fronts, from a photo
//! of houses in the Gandan district, figure 13 of the article.
//!
//! Estimated: the exact colours, a plain ground floor without balconies, plinth, roof edge, how many
//! sections stand in a row, and everything else.

use super::{Balcony, Design, Roof, cm};
use crate::paint::palette;
use crate::plan::RoomKind::{Bath, Bedroom, Hall, Kitchen, Landing, Lift, Living, Stair, Store};
use crate::plan::SectionPlan;
use crate::solids::Material;

/// Four flats. At the ends, those of three rooms: `t`, `l` and `u` on the left, with the kitchen `k`,
/// the storeroom `j`, the bath `b`, the toilet `w` and the hall `h`, and their capitals on the right.
/// Between them, that of one room, `O`, with the kitchen `Q`, the storeroom `V`, the bathroom `X` and
/// the hall `N`, and that of two, `m` and `p`, with `q`, the bath `x`, the toilet `c` and the hall `y`.
/// `D` and `G` are the lobbies.
fn seven_bays() -> SectionPlan {
    SectionPlan {
        // Rounded so that each printed line is off by less than a unit. The bays along the stairs end
        // at 154, those on the other side at 164.
        cols: vec![28, 20, 58, 16, 6, 4, 10, 12, 10, 24, 32, 24, 20, 58, 18, 30],
        rows: vec![56, 30, 30, 16, 4, 12, 16, 38],
        map: [
            "ttlkkkkkSSSKKLTT",
            "ttlhhhjjSSSEHLTT",
            "bhhhDDDDSSSGHHHB",
            "whONNNNVVxcyymHW",
            "uuONNNNNNxyyymUU",
            "uuONNXXXXxyyymUU",
            "uuONNXXXXppqqmUU",
            "uuOQQQQQQppqqmUU",
        ]
        .map(str::to_owned)
        .to_vec(),
        legend: vec![
            ('S', 0, Stair),
            ('E', 0, Lift),
            ('D', 0, Landing),
            ('G', 0, Landing),
            ('t', 1, Bedroom),
            ('l', 1, Living),
            ('u', 1, Bedroom),
            ('k', 1, Kitchen),
            ('j', 1, Store),
            ('b', 1, Bath),
            ('w', 1, Bath),
            ('h', 1, Hall),
            ('O', 2, Living),
            ('Q', 2, Kitchen),
            ('V', 2, Store),
            ('X', 2, Bath),
            ('N', 2, Hall),
            ('m', 3, Living),
            ('p', 3, Bedroom),
            ('q', 3, Kitchen),
            ('x', 3, Bath),
            ('c', 3, Bath),
            ('y', 3, Hall),
            ('T', 4, Bedroom),
            ('L', 4, Living),
            ('U', 4, Bedroom),
            ('K', 4, Kitchen),
            ('B', 4, Bath),
            ('W', 4, Bath),
            ('H', 4, Hall),
        ],
        balconies: "uOmU".to_owned(),
        bends: Vec::new(),
    }
}

/// The block of 1973 with nine storeys.
pub(super) fn ugsarmal() -> Design {
    Design {
        walls: &palette::ULAANBAATAR,
        balcony: Balcony::Shared(Material::Concrete),
        balcony_depth: cm(110),
        roof: Roof::Parapet(8),
        ..Design::block(seven_bays(), 9)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::RoomKind;

    /// The sums of `widths` from the first on.
    fn lines(widths: &[i32]) -> Vec<i32> {
        (1..=widths.len())
            .map(|n| widths[..n].iter().sum())
            .collect()
    }

    /// Each printed line is within a unit of one of the grid, in order.
    #[test]
    fn the_grid_follows_the_sheet() {
        let plan = seven_bays();
        let printed: [(&[i32], &[i32]); 3] = [
            (&plan.cols, &[3000, 3600, 3000, 4200, 2700, 3600, 3000]),
            (&plan.cols, &[3000, 3600, 3600, 3600, 2700, 3600, 3000]),
            (&plan.rows, &[5400, 1800, 5400]),
        ];
        for (widths, bays) in printed {
            let grid = lines(widths);
            for line in lines(bays) {
                // A unit has 62.5 mm.
                let is_near = |at: &i32| (at * 125 - line * 2).abs() < 125;
                assert!(grid.iter().any(is_near), "{line} mm");
            }
        }

        assert_eq!([plan.length(), plan.depth()], [370, 202]);
    }

    /// "1Б-2Б-3Б-3Б", as the sheet calls the section.
    #[test]
    fn flats_have_as_many_rooms_as_on_the_sheet() {
        let plan = seven_bays();
        let rooms = [1, 2, 3, 4].map(|flat| {
            let own = plan.legend.iter().filter(|(_, f, _)| *f == flat);
            own.filter(|(.., kind)| matches!(kind, RoomKind::Living | RoomKind::Bedroom))
                .count()
        });

        assert_eq!(rooms, [3, 1, 2, 3]);
        assert_eq!(ugsarmal().storeys * 4, 36);
    }
}
