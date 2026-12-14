//! Types of Hanoi.
//!
//! # Khu tap the
//!
//! "Khu tập thể", or KTT, is what the estates of collective housing in Hanoi are called. This is a
//! block of the estate Thành Công.
//!
//! The source is weak: no survey and no sheet of the architects, but a reconstruction. The authors of
//! the thesis "RE-KTT", Politecnico di Torino (<https://webthesis.biblio.polito.it/30179/1/tesi.pdf>),
//! drew the plan from four earlier studies and an interview with the owner of a shop in the house. It
//! also contradicts itself. Beside the plan it says "built 1950s", but page 71 gives the year 1974,
//! five storeys, and large panels made on the site, while the plan shows columns on every axis. Here it
//! is a panel house of 1974.
//!
//! Another text confirms the scheme, though not the sizes, as it is about the older estate Kim Liên: an
//! open gallery along one side, two flats on each side of the stairs, two rooms each, with a kitchen
//! and a toilet at the entrance. Bays have 3.6 m there, the stairs 2.7 m and the gallery 1.5 m (Tạp chí
//! Dân tộc học 2/2024, page 78,
//! <https://vjol.info.vn/tapchiviendantochoc/article/download/125412/103037/>).
//!
//! As printed in the reconstruction, pages 75 to 80: a block of four bays of 3.45 m, stairs of 2.80 m
//! and four more bays, three of them in a row. It is 11.55 m deep, with a gallery of 1.11 m. Rooms are
//! 3.23 m wide and 7.58 m deep, or 6.69 m behind a balcony of 0.89 m. Kitchens have 4.60 by 2.31 m,
//! showers and toilets 1.97 by 1.10 m each. One enters a flat through its kitchen. The stairs lie
//! behind a hall of 6.11 m.
//!
//! Sourced from the photos on pages 72 and 73: pale and ochre plaster, outdoor units of air
//! conditioners, cages, and walls between the balconies. Cages are also among the problems that page 73
//! lists.
//!
//! Not as in the source, for the sake of the generator: the gallery is straight and as long as the
//! house. In the drawing, the kitchen of the first and the last flat takes the end of it, with a
//! slanted door. Posts stand only where sections meet, not at every axis. Balconies stand out from the
//! facade instead of lying behind it, so the rooms behind them are as deep as the others. No door joins
//! the two rooms of a flat, and the stairs are closed at the back and have a door to the gallery, while
//! both sides are open in the drawing. Flats fill the ground floor, too, where there are shops today.
//! The ramp for motorbikes beside the steps and the water tanks on the roof are missing, and so is all
//! that tenants have built on, except for cages. Those are flush with the parapets of the balconies, while
//! some on the photos stand out further, with a floor of their own. Windows are wider than the 1.00 m of the drawing.
//!
//! Estimated: the height of the storeys, windows in both end walls instead of one, the exact colours,
//! how many flats have cages and air conditioners, plinth, roof edge, and everything else.

use super::{Balcony, Design, cm};
use crate::paint::palette;
use crate::plan::RoomKind::{Bath, Bedroom, Kitchen, Stair};
use crate::plan::SectionPlan;
use crate::solids::Material;
use crate::solids::add_ons::AddOns;

/// Four flats in a row, two on each side of the stairs. From the first on, their kitchens are `K`, `k`, `M`
/// and `m`, toilets `T`, `t`, `V` and `v`, and showers `W`, `w`, `X` and `x`. Rooms are `A` and `C` in their
/// letter case, and `B` and `D` behind the balconies.
fn four_flats() -> SectionPlan {
    let mut legend = vec![('S', 0, Stair)];
    for (flat, rooms) in (1..).zip(["KTWAB", "ktwab", "MVXCD", "mvxcd"]) {
        let kinds = [Kitchen, Bath, Bath, Bedroom, Bedroom];
        legend.extend(
            rooms
                .chars()
                .zip(kinds)
                .map(|(key, kind)| (key, flat, kind)),
        );
    }

    SectionPlan {
        // Widths are even, so bays are 3.50 or 3.38 m wide.
        cols: vec![56, 20, 34, 34, 22, 54, 46, 54, 22, 34, 34, 20, 56],
        rows: vec![22, 20, 126],
        map: ["KKTtkkSMMVvmm", "KKWwkkSMMXxmm", "ABBbbaSCDDddc"]
            .map(str::to_owned)
            .to_vec(),
        legend,
        balconies: "BbDd".to_owned(),
        bends: Vec::new(),
    }
}

/// The block of Thành Công.
pub(super) fn khu_tap_the() -> Design {
    Design {
        walls: &palette::HANOI,
        gallery: Some(cm(111)),
        plinth: 4,
        end_windows: true,
        balcony: Balcony::Shared(Material::Concrete),
        balcony_depth: cm(89),
        add_ons: AddOns {
            cages: 0.5,
            coolers: 0.4,
            ..AddOns::NONE
        },
        ..Design::block(four_flats(), 5)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each axis of the drawing is within 8 cm of a line of the grid, and the house as deep as printed.
    #[test]
    fn the_grid_follows_the_drawing() {
        let design = khu_tap_the();
        let plan = &design.section;
        let lines: Vec<i32> = (1..=plan.cols.len())
            .map(|n| plan.cols[..n].iter().sum())
            .collect();
        let mut axis = 0;
        for bay in [345, 345, 345, 345, 280, 345, 345, 345, 345] {
            axis += bay;
            // A unit has 6.25 cm.
            let is_near = |line: &i32| (line * 25 - axis * 4).abs() < 32;
            assert!(lines.iter().any(is_near), "{axis} cm");
        }

        let depth = plan.depth() + design.gallery.unwrap_or(0);
        assert!((depth * 25 - 1155 * 4).abs() < 32, "{depth} units");
    }

    /// One steps from the gallery into the kitchen of each flat, and into nothing else.
    #[test]
    fn flats_are_entered_through_the_kitchen() {
        let plan = four_flats();
        let entered: String = plan
            .legend
            .iter()
            .filter(|(key, ..)| plan.is_entered(*key))
            .map(|(key, ..)| *key)
            .collect();

        assert_eq!(entered, "KkMm");
    }
}
