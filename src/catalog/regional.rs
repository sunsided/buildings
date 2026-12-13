//! Types of Poland, Latvia and Armenia.
//!
//! Sourced: the longest falowiec is 860 m long and has 11 storeys, 16 stairwells and about 1790
//! flats (<https://en.wikipedia.org/wiki/Falowiec>,
//! <https://www.national-geographic.pl/ludzie/gdansk-mikroklimaty-betonowej-fali/>), so about ten
//! flats per stairwell and storey, reached along galleries. Series 119 was built from the early
//! 1980s on (<https://cityreal.lv/en/info/apartment-projects/119-serija>). Armenian tuff houses
//! have walls of 50 cm and 4 or 5 storeys
//! (<https://world-housing.net/wp-content/uploads/2024/09/record_204.pdf>), frame houses of the
//! time a depth of 11 m (<https://world-housing.net/wp-content/uploads/2024/09/record_202.pdf>).
//!
//! Only from an excerpt in search results, as the page itself could not be read: series 111 has
//! nine storeys (<https://doaj.org/article/4d4e998a8f714663895af09cdbfe3529>).
//!
//! Estimated: everything else, above all room layouts, bay widths and how sharply the wave turns.

use super::layouts::{four_flats, gallery_flats, two_flats};
use super::{Balcony, Cladding, Design, Roof, Shape, choice};
use crate::paint::palette;

/// Ten small flats per section along open galleries.
pub(super) fn falowiec() -> Design {
    let mut section = gallery_flats(5, [32, 46], [52, 26], [40, 28, 20, 72]);
    section.bends = vec![0, 156, 312, 546, 702];

    Design {
        gallery: Some(26),
        plinth: 4,
        walls: &palette::WHITEWASH,
        shape: Shape::Wave,
        roof: Roof::Parapet(8),
        ..Design::block(section, 11)
    }
}

/// Nine storeys with a stack of loggias at every living room.
pub(super) fn series119() -> Design {
    let section = four_flats([56, 42, 32], 52, [48, 20, 20, 22, 26, 60], 1);

    Design {
        walls: &palette::RIGA,
        balcony: Balcony::Loggia,
        balcony_depth: 20,
        glazed: 0.35,
        playgrounds: true,
        roof: Roof::Parapet(12),
        ..Design::block(section, 9)
    }
}

/// Four or five storeys of pink, ochre or black stone.
pub(super) fn tuff_house(seed: u32) -> Design {
    let section = two_flats([56, 44, 34], 52, [48, 24, 20, 20, 64], false);

    Design {
        storey_height: 48,
        head: 38,
        cladding: Cladding::Tuff,
        walls: &palette::TUFF,
        balcony_depth: 18,
        glazed: 0.5,
        roof: Roof::Cornice,
        mouldings: true,
        ..Design::block(section, choice(seed, &[4, 5]))
    }
}

/// Nine storeys, where every second balcony has become a room.
pub(super) fn series111() -> Design {
    let mut section = two_flats([56, 48, 36], 52, [52, 20, 20, 26, 74], true);
    section.balconies.push_str("Ll");

    Design {
        storey_height: 48,
        head: 38,
        walls: &palette::YEREVAN,
        balcony: Balcony::Loggia,
        balcony_depth: 22,
        glazed: 0.55,
        roof: Roof::Parapet(10),
        ..Design::block(section, 9)
    }
}
