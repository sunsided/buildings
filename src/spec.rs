//! What to build: the few choices that, with a seed, determine a whole building.

use std::ops::RangeInclusive;

/// A building type of the catalogue.
///
/// New ones go to the end: the houses of the city depend on the number of their type. [`Kind::ALL`] has the
/// order for display.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// The tall panel block of Kyiv, with stairwells that stand out.
    Kt,
    /// Five-storey panel block of series 1-464 as built in Kyiv.
    Khrushchivka,
    /// Five-storey panel block of series 1-464, the typical "Khrushchyovka".
    Khrushchyovka,
    /// Nine-storey panel block of series 1-515/9 with a lift, a "Brezhnevka".
    Brezhnevka,
    /// Plastered brick house with high ceilings and a cornice, a "Stalinka".
    Stalinka,
    /// A Stalinka whose flats are shared: one household per room.
    Kommunalka,
    /// Seventeen-storey Moscow panel tower block.
    P44,
    /// Panels of series 1-515/9 set up in a closed circle.
    RingHouse,
    /// The most common East German panel block.
    Wbs70,
    /// Its forerunner with stairs and kitchens in the middle of the house.
    P2,
    /// The tiled ten-storey blocks of central East Berlin.
    Qp64,
    /// A tower house with a dome, one of the pair on Berlin's Karl-Marx-Allee.
    FrankfurterTor,
    /// The wave of Gdańsk, reached along open galleries.
    Falowiec,
    /// Latvian nine-storey block with stacked loggias.
    Series119,
    /// Armenian house of tuff blocks.
    TuffHouse,
    /// Armenian nine-storey block.
    Series111,
    /// Walk-up block of the Japan Housing Corporation's standard designs of 1967.
    Danchi,
    /// The first standard design of Beijing: brick walk-ups of equal bays.
    BeijingType2,
    /// Long block of the Housing and Development Board, its flats in a row along open corridors.
    HdbSlab,
    /// Nine-storey panel block designed in Moscow for Ulaanbaatar.
    Ugsarmal,
    /// Five-storey block of Hanoi's collective housing, its flats entered through the kitchen.
    KhuTapThe,
    /// Two high-rise towers of Hong Kong around a court each, which share a lobby at one corner.
    TwinTower,
    /// Resettlement block of Hong Kong: two wings of single rooms, with latrines in the link between them.
    MarkOne,
    /// Dormitory of Beijing with a room per household on both sides of a corridor.
    Tongzilou,
    /// Dormitory of a transport fleet in Changsha, its rooms on one side of a corridor.
    ChangshaDormitory,
    /// The terraced house of West Berlin that a motorway runs through, on Schlangenbader Straße.
    Schlangenbader,
}

impl Kind {
    /// Every type, in catalogue order.
    pub const ALL: [Self; 26] = [
        Self::Kt,
        Self::Khrushchivka,
        Self::Khrushchyovka,
        Self::Brezhnevka,
        Self::Stalinka,
        Self::Kommunalka,
        Self::P44,
        Self::RingHouse,
        Self::Wbs70,
        Self::P2,
        Self::Qp64,
        Self::FrankfurterTor,
        Self::Falowiec,
        Self::Series119,
        Self::TuffHouse,
        Self::Series111,
        Self::Danchi,
        Self::BeijingType2,
        Self::Tongzilou,
        Self::ChangshaDormitory,
        Self::HdbSlab,
        Self::Ugsarmal,
        Self::KhuTapThe,
        Self::TwinTower,
        Self::MarkOne,
        Self::Schlangenbader,
    ];

    /// The name people use for it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Kt => "KT",
            Self::Khrushchivka => "Khrushchivka",
            Self::Khrushchyovka => "Khrushchyovka",
            Self::Brezhnevka => "Brezhnevka",
            Self::Stalinka => "Stalinka",
            Self::Kommunalka => "Kommunalka",
            Self::P44 => "P-44",
            Self::RingHouse => "Ring house",
            Self::Wbs70 => "WBS 70",
            Self::P2 => "P2",
            Self::Qp64 => "QP 64",
            Self::FrankfurterTor => "Frankfurter Tor",
            Self::Falowiec => "Falowiec",
            Self::Series119 => "Series 119",
            Self::TuffHouse => "Tuff house",
            Self::Series111 => "Series 111",
            Self::Danchi => "Danchi",
            Self::BeijingType2 => "Beijing Type 2",
            Self::Tongzilou => "Tongzilou",
            Self::ChangshaDormitory => "Changsha dorm",
            Self::HdbSlab => "HDB slab",
            Self::Ugsarmal => "Ugsarmal",
            Self::KhuTapThe => "Khu tap the",
            Self::TwinTower => "Twin Tower",
            Self::MarkOne => "Mark I",
            Self::Schlangenbader => "Schlangenbader Str.",
        }
    }

    /// Series, place and time, for the caption under the name.
    #[must_use]
    pub const fn origin(self) -> &'static str {
        match self {
            Self::Kt => "Series 111-161, Kyiv, from 1975",
            Self::Khrushchivka => "Series 1-464, Kyiv, 1960s",
            Self::Khrushchyovka => "Series 1-464, Soviet Union, from 1960",
            Self::Brezhnevka => "Series 1-515/9, Soviet Union, 1970s",
            Self::Stalinka => "Brick and stucco, Soviet Union, until 1950s",
            Self::Kommunalka => "One household per room, Old brick tenement, Russia, from 1918",
            Self::P44 => "17 storeys, Moscow, from 1978",
            Self::RingHouse => "155 m across, Moscow, 1972",
            Self::Wbs70 => "Wohnungsbauserie 70, East Germany, from 1972",
            Self::P2 => "Stairs inside, East Germany, 1960s",
            Self::Qp64 => "Tiled cross-wall block, East Berlin, 1960s",
            Self::FrankfurterTor => "Tower with a dome, East Berlin, 1950s",
            Self::Falowiec => "860 m long, Gdańsk, around 1970",
            Self::Series119 => "Stacked loggias, Latvia, 1980s",
            Self::TuffHouse => "Volcanic stone, Armenia, around 1960",
            Self::Series111 => "Frame and panels, Armenia, from 1975",
            Self::Danchi => "Kodan type 67, Japan, from 1967",
            Self::BeijingType2 => "Five equal bays, Beijing, 1955",
            Self::Tongzilou => "One room per household, Beijing, 1953",
            Self::ChangshaDormitory => "Home of a transport fleet, Changsha, 1950s",
            Self::HdbSlab => "Flats along a corridor, Singapore, from 1966",
            Self::Ugsarmal => "Type 92-07C-UB, Ulaanbaatar, 1973",
            Self::KhuTapThe => "Thanh Cong estate, Hanoi, 1974",
            Self::TwinTower => "Galleries around two courts, Hong Kong, 1970",
            Self::MarkOne => "Resettlement block, Hong Kong, from 1954",
            Self::Schlangenbader => "Over a motorway, West Berlin, from 1976",
        }
    }

    /// How many sections, each around its own stairwell, a building of this type can have.
    #[must_use]
    pub const fn sections(self) -> RangeInclusive<i32> {
        match self {
            Self::RingHouse => 26..=26,
            Self::Falowiec => 1..=16,
            // As long as the whole house.
            Self::Schlangenbader => 1..=19,
            Self::FrankfurterTor | Self::TwinTower | Self::MarkOne => 1..=1,
            _ => 1..=8,
        }
    }

    /// How many it usually has.
    #[must_use]
    pub const fn usual_sections(self) -> i32 {
        match self {
            Self::RingHouse => 26,
            Self::Falowiec => 5,
            Self::FrankfurterTor | Self::TwinTower | Self::MarkOne => 1,
            Self::Kt
            | Self::HdbSlab
            | Self::Tongzilou
            | Self::ChangshaDormitory
            | Self::Schlangenbader => 2,
            Self::Stalinka
            | Self::Kommunalka
            | Self::P44
            | Self::Wbs70
            | Self::P2
            | Self::TuffHouse
            | Self::KhuTapThe => 3,
            _ => 4,
        }
    }
}

/// How a building is turned into geometry.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum Look {
    /// Flat surfaces with painted texels of 6.25 cm.
    #[default]
    Painted,
    /// Flat surfaces with materials computed per pixel, as fine as the screen.
    Detailed,
    /// Cubes of 12.5 cm. An experiment.
    Voxel,
}

impl Look {
    /// Every look, in display order.
    pub const ALL: [Self; 3] = [Self::Painted, Self::Detailed, Self::Voxel];

    /// The name shown on its switch.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Painted => "Painted",
            Self::Detailed => "Detailed",
            Self::Voxel => "Voxels",
        }
    }

    /// Edge length of a texel, in units. Detailed surfaces only keep soft shadows in texels.
    #[must_use]
    pub const fn texel(self) -> i32 {
        match self {
            Self::Painted => 1,
            Self::Detailed | Self::Voxel => crate::units::VOXEL,
        }
    }
}

/// What time has done to a building.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum Wear {
    /// As handed over to its first tenants.
    New,
    /// Some decades later: dirt, flaking paint, and what tenants made of their balconies.
    #[default]
    Worn,
    /// Given up.
    Neglected,
}

impl Wear {
    /// Every degree, from clean to dirty.
    pub const ALL: [Self; 3] = [Self::New, Self::Worn, Self::Neglected];

    /// The name shown on its switch.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::New => "New",
            Self::Worn => "Worn",
            Self::Neglected => "Grimy",
        }
    }

    /// `usual`, the share of something that is damaged when [`Self::Worn`], for this degree.
    #[must_use]
    pub const fn share(self, usual: f32) -> f32 {
        match self {
            Self::New => 0.0,
            Self::Worn => usual,
            Self::Neglected => usual * 2.5,
        }
    }
}

/// Everything that determines a building. Equal specs give identical buildings.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Spec {
    /// The type.
    pub kind: Kind,
    /// Drives every variation within the type.
    pub seed: u32,
    /// Number of sections, each around its own stairwell. Kept within [`Kind::sections`].
    pub sections: i32,
    /// How far it has come down.
    pub wear: Wear,
}

impl Spec {
    /// A building of `kind` with the usual number of sections.
    #[must_use]
    pub const fn usual(kind: Kind, seed: u32) -> Self {
        Self {
            kind,
            seed,
            sections: kind.usual_sections(),
            wear: Wear::Worn,
        }
    }

    /// The same with a number of sections the type can have.
    #[must_use]
    pub fn valid(self) -> Self {
        let range = self.kind.sections();

        Self {
            sections: self.sections.clamp(*range.start(), *range.end()),
            ..self
        }
    }
}

impl Default for Spec {
    fn default() -> Self {
        Self::usual(Kind::Kt, 17)
    }
}
