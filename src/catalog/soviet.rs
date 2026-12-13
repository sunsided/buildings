//! Soviet types after and before the Khrushchyovka.
//!
//! Sourced: the ring house has 9 storeys, 26 stairwells and 913 flats, so about four per landing.
//! It is 155 m across, and its panels of series I-515/9M meet at 6 degrees
//! (<https://realty.rbc.ru/news/67a514459a79470cff9f6a34>).
//!
//! Only from excerpts in search results, as the page itself could not be read: a P-44 has 17
//! storeys, four flats per floor and ceilings of 2.64 to 2.75 m
//! (<https://www.cian.ru/stati-doma-serii-p-44-287084/>).
//!
//! Estimated: everything else, above all bay widths, depths and room layouts, and all of the
//! Stalinka and the Kommunalka. Their brick walls should be thicker than these.

use super::layouts::{four_flats, two_flats, with_passage};
use super::{Balcony, Cladding, Design, Roof, Shape, choice, cm};
use crate::paint::palette;

/// The block of series 1-515/9: 17.25 m per section, so that 26 of them make the ring.
pub(super) fn brezhnevka() -> Design {
    let section = four_flats([46, 36, 30], 52, [48, 20, 20, 22, 26, 56], 1);

    Design {
        roof: Roof::Parapet(8),
        glazed: 0.25,
        playgrounds: true,
        ..Design::block(section, 9)
    }
}

/// The same panels in a circle of 78 flat pieces, with passages into the yard.
pub(super) fn ring_house() -> Design {
    let mut design = brezhnevka();
    design.section.bends = vec![0, 82, 194];
    design.ground = Some(with_passage(&design.section));

    Design {
        ground_every: 5,
        shape: Shape::Ring,
        ..design
    }
}

/// Seventeen storeys with two lifts, small tiles and stacked loggias.
pub(super) fn p44() -> Design {
    let section = four_flats([58, 48, 34], 52, [52, 20, 20, 22, 26, 60], 2);

    Design {
        cladding: Cladding::Tiles,
        walls: &palette::TILES_MOSCOW,
        balcony: Balcony::Loggia,
        balcony_depth: 20,
        glazed: 0.6,
        playgrounds: true,
        roof: Roof::Parapet(18),
        ..Design::block(section, 17)
    }
}

/// High rooms behind stucco; from six storeys on with a lift.
pub(super) fn stalinka(seed: u32) -> Design {
    let storeys = choice(seed, &[5, 6, 7]);
    let section = two_flats([60, 52, 36], 56, [56, 20, 24, 26, 84], storeys > 5);

    Design {
        ground: Some(with_passage(&section)),
        ground_every: 3,
        storey_height: 52,
        plinth: 14,
        sill: cm(75),
        head: 42,
        balcony_depth: 16,
        balconies_from: 2,
        cladding: Cladding::Stucco,
        walls: &palette::STUCCO,
        roof: Roof::Hip,
        mouldings: true,
        ..Design::block(section, storeys)
    }
}

/// A brick tenement from before the revolution, crowded since: higher rooms than in a Stalinka, no
/// balconies and no lift.
pub(super) fn kommunalka(seed: u32) -> Design {
    let storeys = choice(seed, &[4, 5]);
    let section = two_flats([52, 48, 36], 56, [56, 20, 24, 26, 84], false);

    Design {
        ground: Some(with_passage(&section)),
        storey_height: 56,
        head: 46,
        balconies_from: storeys,
        cladding: Cladding::Brick,
        walls: &palette::TENEMENT,
        shared_flats: true,
        section,
        storeys,
        ..stalinka(seed)
    }
}
