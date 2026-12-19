//! How the flats and stairwells of each type are finished: the choices that the painted and the
//! detailed finish share, so that both show the same wallpaper, floor and door.
//!
//! A type has a [`Style`], what it had when it was new, and each flat a [`State`]: as built,
//! renovated in the 1990s or 2000s, or let go.
//!
//! Sources, where a choice rests on one:
//! - Soviet stairwells in two-tone oil paint, green or blue below and whitewash above:
//!   <https://www.gw2ru.com/lifestyle/3270-5-unexpected-facts-about-soviet-panel-buildings>, and
//!   an article on 112.ua.
//! - Floors of the Khrushchyovka (planks, fibreboard, parquet, linoleum, PVC tiles), its bathrooms
//!   in tiles or linoleum: <https://en.wikipedia.org/wiki/Khrushchyovka>.
//! - Wallpaper of the P2, from loud abstract flowers to plain white, and tenants tiling and laying
//!   floors themselves: an article on the P2 on berliner-zeitung.de.
//! - The brown hardboard flat door of the GDR: the museum flat in Hellersdorf,
//!   <https://www.berliner-kurier.de/ddr/20-jahre-ddr-museumswohnung-in-hellersdorf-li.2189354>.
//! - Tatami and fusuma in danchi: articles on archdaily.com and on Tokiwadaira at soranews24.com.
//! - Terrazzo of HDB flats, green in Toa Payoh and Tampines: articles on citynomads.com,
//!   homeanddecor.com.sg and qanvast.com.
//! - The yellow paint of Hanoi's collective housing: an article on news.laodong.vn.
//! - The long tidy corridors of Schlangenbader Straße: the Berliner Mieterverein's magazine on
//!   berliner-mieterverein.de.
//!
//! All colours, the shares of renovated flats and the choices for the other types are estimates.

use super::palette::{
    self, CHALK, DADO_GREEN, DADOS, ENAMELS, GLAZES, LAMINATES, LINOS, PALES, PAPERS, Ramp,
    TERRAZZO_GREEN, WALLS, WASH_HANOI, WOOD,
};
use crate::building::{Building, Room};
use crate::noise;
use crate::plan::RoomKind;
use crate::spec::Kind;

/// The wallpaper motif that is none: plain paint, or white woodchip paper painted over.
pub(super) const PLAIN: u8 = 5;

/// How a type's flats and stairwells were finished when they were new.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(super) struct Style {
    /// The oil paint of the stairwell up to chest height, one of these per building; none if it is
    /// painted [`Self::wash`] all the way up.
    pub dados: &'static [Ramp],
    /// The paint above the dado.
    pub wash: Ramp,
    /// The front doors of the flats.
    pub door: Door,
    /// The floor of living rooms and bedrooms.
    pub rooms: Ground,
    /// The floor of halls, kitchens and the rest.
    pub halls: Ground,
    /// The floor of bathrooms and toilets.
    pub wet: Ground,
    /// The wallpapers of living rooms and bedrooms.
    pub papers: &'static [Ramp],
    /// Their motifs, as numbered in [`Paper::motif`].
    pub motifs: &'static [u8],
    /// Paint of kitchens above the tiles.
    pub paints: &'static [Ramp],
    /// Glazed tiles.
    pub tiles: &'static [Ramp],
    /// Linoleum, if a floor has any.
    pub linos: &'static [Ramp],
    /// Its patterns, as numbered in [`Floor::Linoleum`].
    pub lino_motifs: &'static [u8],
    /// Terrazzo, if a floor has any.
    pub terrazzos: &'static [Ramp],
    /// Out of 100 flats, how many are as built, and how many renovated; the rest are let go.
    pub shares: [u8; 2],
}

/// The front door of a flat.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Door {
    /// Vinyl quilted over wadding, held by brass tacks.
    Quilted = 0,
    /// A flush leaf of hardboard.
    Hardboard = 1,
    /// Plain timber with a mail slot.
    Timber = 2,
}

/// A floor as a type has it, before the flat chooses its colours.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(super) enum Ground {
    /// Basket-weave parquet.
    Parquet,
    /// Herringbone parquet.
    Herringbone,
    /// Tatami mats.
    Tatami,
    /// Linoleum.
    Linoleum,
    /// Terrazzo.
    Terrazzo,
    /// Bare cement.
    Cement,
    /// Small chequered tiles.
    Tiles,
}

/// The floor of a room.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(super) enum Floor {
    /// Basket-weave parquet.
    Parquet,
    /// Herringbone parquet.
    Herringbone,
    /// Tatami mats of 90 by 180 cm with dark cloth along their long sides.
    Tatami,
    /// Laminate planks.
    Laminate(Ramp),
    /// Terrazzo.
    Terrazzo(Ramp),
    /// Bare cement.
    Cement,
    /// Linoleum of a colour, with a pattern: 0 a check (diamonds when detailed), 1 speckles, 2
    /// square tiles.
    Linoleum(Ramp, u8),
    /// Tiles: small in a check of the colour and white, or large ones of the colour alone.
    Tiles(Ramp, bool),
}

/// What a flat has become.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(super) enum State {
    /// As built.
    Original,
    /// Renovated in the 1990s or 2000s: pale walls, laminate, large white tiles, plastic panels in
    /// the bathroom.
    Renovated,
    /// Let go: the wallpaper faded and stained.
    Neglected,
}

/// Wallpaper, or the paint that stands in for it.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(super) struct Paper {
    /// Stripes 0, diamonds 1, sprigs 2, large flowers 3, circles 4, or [`PLAIN`].
    pub motif: u8,
    /// Its colours.
    pub ramp: Ramp,
    /// Whether it has faded.
    pub faded: bool,
}

/// How tiles on a wall are laid.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(super) enum Laid {
    /// Squares of 25 cm, or 15 cm when detailed.
    Small = 0,
    /// Squares twice as large.
    Large = 1,
    /// Upright plastic panels.
    Panels = 2,
}

/// The stairwell's walls.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(super) struct Hall {
    /// Oil paint up to chest height, if any.
    pub dado: Option<Ramp>,
    /// The paint above it, or of the whole wall.
    pub wash: Ramp,
}

/// The Khrushchyovka, as it was painted before types had styles of their own. Its pictures are kept,
/// so it stays as it is.
const KHRUSHCHYOVKA: Style = Style {
    dados: &[ENAMELS[0], ENAMELS[1], ENAMELS[2]],
    wash: CHALK,
    door: Door::Quilted,
    rooms: Ground::Parquet,
    halls: Ground::Linoleum,
    wet: Ground::Tiles,
    papers: &WALLS,
    motifs: &[0, 1, 2],
    paints: &WALLS,
    tiles: &WALLS,
    linos: &[WOOD],
    lino_motifs: &[0],
    terrazzos: &[palette::CONCRETE],
    shares: [100, 0],
};

/// Other Soviet panel blocks: blue, green, ochre, brown or beige oil paint, and of their flats 45
/// as built, 30 renovated, 10 renovated anew of late and 15 let go.
const SOVIET: Style = Style {
    dados: &[ENAMELS[0], ENAMELS[1], ENAMELS[2], DADOS[0], DADOS[1]],
    papers: &PAPERS,
    motifs: &[0, 1, 2, 3, 4],
    paints: &PALES,
    tiles: &GLAZES,
    linos: &LINOS,
    lino_motifs: &[0, 1, 2],
    shares: [45, 40],
    ..KHRUSHCHYOVKA
};

/// The GDR: brown hardboard doors, and as many flats with white woodchip and laminate as as built.
const GDR: Style = Style {
    dados: &[DADOS[1], DADOS[0], ENAMELS[1]],
    door: Door::Hardboard,
    shares: [40, 45],
    ..SOVIET
};

/// West Berlin in 1980: plain light paint, white woodchip, linoleum.
const WEST_BERLIN: Style = Style {
    dados: &[],
    wash: PALES[0],
    door: Door::Hardboard,
    papers: &PALES,
    motifs: &[PLAIN],
    lino_motifs: &[1, 2],
    shares: [60, 35],
    ..SOVIET
};

/// The danchi: tatami in the rooms, plain painted walls and stairs.
const DANCHI: Style = Style {
    dados: &[],
    wash: PALES[1],
    door: Door::Hardboard,
    rooms: Ground::Tatami,
    papers: &PALES,
    motifs: &[PLAIN],
    lino_motifs: &[1],
    shares: [50, 40],
    ..SOVIET
};

/// China: green dado, whitewash, bare cement.
const CHINA: Style = Style {
    dados: &[DADO_GREEN],
    door: Door::Timber,
    rooms: Ground::Cement,
    halls: Ground::Cement,
    wet: Ground::Cement,
    papers: &[CHALK, PALES[0], PALES[2]],
    motifs: &[PLAIN],
    shares: [50, 35],
    ..SOVIET
};

/// Singapore: terrazzo throughout, green or grey, and plain light paint.
const HDB: Style = Style {
    dados: &[],
    door: Door::Timber,
    rooms: Ground::Terrazzo,
    halls: Ground::Terrazzo,
    papers: &PALES,
    motifs: &[PLAIN],
    terrazzos: &[TERRAZZO_GREEN, palette::CONCRETE],
    shares: [40, 55],
    ..SOVIET
};

/// Hong Kong: plain light paint and grey terrazzo.
const HONG_KONG: Style = Style {
    halls: Ground::Terrazzo,
    rooms: Ground::Terrazzo,
    shares: [50, 40],
    ..HDB
};

/// Hanoi: yellow wash and cement.
const HANOI: Style = Style {
    dados: &[],
    wash: WASH_HANOI,
    papers: &[WASH_HANOI, PALES[1], CHALK],
    shares: [50, 30],
    ..CHINA
};

/// How flats and stairwells of `kind` were finished when new.
pub(super) const fn style(kind: Kind) -> Style {
    match kind {
        Kind::Khrushchyovka => KHRUSHCHYOVKA,
        Kind::Kt
        | Kind::Khrushchivka
        | Kind::Brezhnevka
        | Kind::P44
        | Kind::RingHouse
        | Kind::Falowiec
        | Kind::Series119
        | Kind::TuffHouse
        | Kind::Series111
        | Kind::Ugsarmal => SOVIET,
        Kind::Stalinka | Kind::Kommunalka => Style {
            rooms: Ground::Herringbone,
            ..SOVIET
        },
        Kind::Wbs70 | Kind::P2 | Kind::Qp64 | Kind::FrankfurterTor => GDR,
        Kind::Schlangenbader => WEST_BERLIN,
        Kind::Danchi => DANCHI,
        Kind::BeijingType2 | Kind::Tongzilou | Kind::ChangshaDormitory => CHINA,
        Kind::HdbSlab => HDB,
        Kind::TwinTower => HONG_KONG,
        Kind::MarkOne => Style {
            rooms: Ground::Cement,
            halls: Ground::Cement,
            wet: Ground::Cement,
            ..HONG_KONG
        },
        Kind::KhuTapThe => HANOI,
    }
}

/// The style of `building`.
fn of(building: &Building) -> Style {
    style(building.spec.kind)
}

/// What has become of the flat `room` is in.
pub(super) fn state(building: &Building, room: &Room) -> State {
    let [original, renovated] = of(building).shares;
    let roll = noise::mix(room.household, 97) % 100;
    if roll < u32::from(original) {
        State::Original
    } else if roll < u32::from(original) + u32::from(renovated) {
        State::Renovated
    } else {
        State::Neglected
    }
}

/// The stairwell paint of `building`.
pub(super) fn hall(building: &Building) -> Hall {
    let style = of(building);
    let dado = (!style.dados.is_empty())
        .then(|| noise::pick(noise::mix(building.spec.seed, 88), style.dados));

    Hall {
        dado,
        wash: style.wash,
    }
}

/// The front doors of the flats of `building`.
pub(super) fn door(building: &Building) -> Door {
    of(building).door
}

/// The colour of a front door like `door`.
pub(super) const fn door_paint(door: Door) -> Ramp {
    match door {
        Door::Quilted => ENAMELS[3],
        Door::Hardboard => WOOD,
        Door::Timber => palette::TIMBER,
    }
}

/// A colour this household chose for `key`, among `options`.
fn taste(room: &Room, key: u32, options: &[Ramp]) -> Ramp {
    noise::pick(noise::mix(room.household, key), options)
}

/// The paper on the walls of `room`, a living room, bedroom or hall.
pub(super) fn paper(building: &Building, room: &Room) -> Paper {
    let style = of(building);
    let seed = noise::mix(room.household, 92 + room.kind as u32);
    let state = state(building, room);
    if state == State::Renovated {
        return Paper {
            motif: PLAIN,
            ramp: noise::pick(seed, &PALES),
            faded: false,
        };
    }
    let motifs = style.motifs;
    let motif = motifs[noise::mix(seed, 1) as usize % motifs.len()];

    Paper {
        motif,
        ramp: noise::pick(seed, style.papers),
        faded: state == State::Neglected,
    }
}

/// The tiles of a bathroom or kitchen, for `key`: their colour and how they are laid.
pub(super) fn tiles(building: &Building, room: &Room, key: u32) -> (Ramp, Laid) {
    let style = of(building);
    if state(building, room) != State::Renovated {
        return (taste(room, key, style.tiles), Laid::Small);
    }
    let kitchen = matches!(room.kind, RoomKind::Kitchen | RoomKind::InnerKitchen);
    let laid = if !kitchen && noise::chance(noise::mix(room.household, key + 1), 0.5) {
        Laid::Panels
    } else {
        Laid::Large
    };

    (GLAZES[0], laid)
}

/// The paint of a kitchen above its tiles.
pub(super) fn kitchen_paint(building: &Building, room: &Room) -> Ramp {
    let options = match state(building, room) {
        State::Renovated => &PALES[..],
        _ => of(building).paints,
    };

    taste(room, 83, options)
}

/// The floor of `room`, unless it is a landing or corridor, which are terrazzo like the stairs.
pub(super) fn floor(building: &Building, room: &Room) -> Floor {
    let style = of(building);
    let wet = matches!(
        room.kind,
        RoomKind::Bath | RoomKind::InnerKitchen | RoomKind::Washroom | RoomKind::Toilets
    );
    let dry = matches!(
        room.kind,
        RoomKind::Living | RoomKind::Bedroom | RoomKind::Tower
    );
    let ground = match room.kind {
        _ if wet => style.wet,
        _ if dry => style.rooms,
        _ => style.halls,
    };
    // Tenants laid floors themselves, but not where there is cement or stone.
    let laid = !matches!(ground, Ground::Cement | Ground::Terrazzo);
    if laid && room.flat.is_some() && state(building, room) == State::Renovated {
        return if wet {
            Floor::Tiles(noise::pick(noise::mix(room.household, 98), &GLAZES), true)
        } else {
            Floor::Laminate(noise::pick(noise::mix(room.household, 99), &LAMINATES))
        };
    }

    let seed = |key| noise::mix(room.household, key);
    match ground {
        Ground::Parquet => Floor::Parquet,
        Ground::Herringbone => Floor::Herringbone,
        Ground::Tatami => Floor::Tatami,
        Ground::Linoleum => Floor::Linoleum(
            noise::pick(seed(100), style.linos),
            noise::pick(seed(101), style.lino_motifs),
        ),
        Ground::Terrazzo => Floor::Terrazzo(noise::pick(seed(102), style.terrazzos)),
        Ground::Cement => Floor::Cement,
        Ground::Tiles => Floor::Tiles(ENAMELS[3], false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec::Spec;

    /// The Khrushchyovka keeps what it had before types had styles.
    #[test]
    fn the_khrushchyovka_keeps_its_look() {
        let style = style(Kind::Khrushchyovka);
        assert_eq!(style.shares, [100, 0]);
        assert_eq!(style.dados, &ENAMELS[..3]);
        assert_eq!(style.papers, &WALLS);
        assert_eq!(style.door, Door::Quilted);
    }

    /// Types of different regions differ, and some have no dado.
    #[test]
    fn regions_differ() {
        let soviet = style(Kind::Brezhnevka);
        assert_ne!(soviet, style(Kind::Wbs70));
        assert_eq!(style(Kind::Wbs70).door, Door::Hardboard);
        assert_eq!(style(Kind::Danchi).rooms, Ground::Tatami);
        assert_eq!(style(Kind::Stalinka).rooms, Ground::Herringbone);
        for kind in [
            Kind::HdbSlab,
            Kind::TwinTower,
            Kind::Schlangenbader,
            Kind::KhuTapThe,
        ] {
            assert!(style(kind).dados.is_empty(), "{kind:?}");
        }
        assert_eq!(style(Kind::Tongzilou).dados, &[DADO_GREEN]);
    }

    /// Of many flats of a Brezhnevka, about as many are renovated and let go as intended.
    #[test]
    fn renovation_shares_are_about_right() {
        let building = Building::generate(Spec::usual(Kind::Brezhnevka, 3));
        let mut counts = [0_u32; 3];
        for household in 0..2000 {
            let room = Room {
                household,
                ..building.rooms[0].clone()
            };
            counts[state(&building, &room) as usize] += 1;
        }
        let [original, renovated, neglected] = counts.map(|n| n * 100 / 2000);
        assert!((40..=50).contains(&original), "{counts:?}");
        assert!((35..=45).contains(&renovated), "{counts:?}");
        assert!((10..=20).contains(&neglected), "{counts:?}");
    }

    /// Renovated flats have laminate where others have parquet or linoleum, and nothing has
    /// laminate in the Khrushchyovka.
    #[test]
    fn renovated_flats_have_laminate() {
        let building = Building::generate(Spec::usual(Kind::Wbs70, 5));
        let mut laminate = 0;
        for room in building.rooms.iter().filter(|r| r.kind == RoomKind::Living) {
            let renovated = state(&building, room) == State::Renovated;
            let has = matches!(floor(&building, room), Floor::Laminate(_));
            assert_eq!(renovated, has);
            laminate += usize::from(has);
        }
        assert!(laminate > 0);

        let old = Building::generate(Spec::usual(Kind::Khrushchyovka, 5));
        assert!(
            old.rooms
                .iter()
                .all(|room| !matches!(floor(&old, room), Floor::Laminate(_)))
        );
    }
}
