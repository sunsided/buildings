//! East German panel blocks.
//!
//! Sourced: WBS 70 has storeys of 2.80 m, a grid of 6 m, a depth of 10.8, 12 or 14.4 m, and 5, 6
//! or 11 storeys (<https://en.wikipedia.org/wiki/WBS_70>). QP stands for cross walls and large
//! panels with ceramic tiles
//! (<https://www.berlin.de/ost-west-ost-kulturbahnhoefe/en/history-walk/artikel.1604343.en.php>),
//! built with ten storeys and four flats per landing
//! (<https://magdeburg.de/media/custom/698_5799_1.PDF>).
//!
//! Estimated: everything else. Room layouts follow what each type is known for, such as the inner
//! stairs and kitchens of the P2, not a drawing.

use super::layouts::{four_flats, inner_stairs, redrawn, tower_flats, two_flats};
use super::{Balcony, Cladding, Design, Roof, choice, cm};
use crate::paint::palette;

/// Height of the ground floor above the street, in units: the cellars have windows.
const PLINTH: i32 = 22;
/// Height of the street doors, in units: four steps up.
const PORCH: i32 = 8;

/// Sections of three 6 m bays, 12 m deep; the tall ones with a lift.
pub(super) fn wbs70(seed: u32) -> Design {
    let storeys = choice(seed, &[5, 6, 11]);
    let section = two_flats([48, 40, 32], 48, [48, 20, 24, 24, 76], storeys > 6);

    Design {
        walls: &palette::AGGREGATE,
        balcony: Balcony::Loggia,
        balcony_depth: 20,
        balconies_from: 0,
        roof: Roof::Parapet(6),
        plinth: PLINTH,
        porch: PORCH,
        playgrounds: true,
        ..Design::block(section, storeys)
    }
}

/// Three 6 m bays with everything without a window in the middle.
pub(super) fn p2() -> Design {
    let section = inner_stairs([48, 48, 22], 52, [52, 44, 24, 20, 22, 42]);
    // The way from the street to the stairs passes under the rooms at the front.
    let ground = redrawn(&section, |row, col, key| match (row, col) {
        (0, 3 | 4) => 'S',
        _ => key,
    });

    Design {
        ground: Some(ground),
        walls: &palette::AGGREGATE,
        balcony: Balcony::Loggia,
        balcony_depth: 20,
        balconies_from: 0,
        roof: Roof::Parapet(6),
        plinth: PLINTH,
        porch: PORCH,
        playgrounds: true,
        ..Design::block(section, 5)
    }
}

/// Ten storeys with white or yellow tiles and balconies in pairs.
pub(super) fn qp64() -> Design {
    let section = four_flats([56, 40, 36], 52, [48, 20, 20, 24, 26, 56], 1);

    Design {
        cladding: Cladding::Tiles,
        walls: &palette::TILES_BERLIN,
        balcony_depth: 18,
        roof: Roof::Parapet(10),
        plinth: PLINTH,
        porch: PORCH,
        playgrounds: true,
        ..Design::block(section, 10)
    }
}

/// The tower house: 18 m square, two flats around the stairs on each storey.
///
/// One of the pair at the square of that name, clad in tiles from Meissen
/// (<https://en.wikipedia.org/wiki/Frankfurter_Tor>). Ceilings of 2.80 to 3.50 m and windows to
/// all sides are those of a flat on the tenth floor
/// (<https://www.bbfc-cloud.de/de/public/locations/klassizistische-wohnung-im-frankfurter-tor-10-og>).
/// The size, the layout and the number of storeys below the tower are estimates from photos. The
/// lower wings to both sides are missing.
pub(super) fn frankfurter_tor() -> Design {
    let section = tower_flats();
    // The way in from the avenue, with one large shop beside it.
    let ground = redrawn(&section, |row, col, key| match (row, col) {
        (0 | 1, 2 | 3) => 'S',
        (0, 1) => 'L',
        (0..=2, 4 | 5) => 't',
        _ => key,
    });

    Design {
        ground: Some(ground),
        storey_height: cm(350),
        plinth: 14,
        sill: 12,
        head: cm(262),
        cladding: Cladding::Ceramic,
        walls: &palette::MEISSEN,
        roof: Roof::Dome,
        end_windows: true,
        ..Design::block(section, 11)
    }
}
