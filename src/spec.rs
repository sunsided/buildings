//! What to build: the few choices that, with a seed, determine a whole building.

/// A building type of the catalogue.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Five-storey panel block of series 1-464, the typical "Khrushchyovka".
    Khrushchyovka,
}

impl Kind {
    /// Every type, in catalogue order.
    pub const ALL: [Self; 1] = [Self::Khrushchyovka];

    /// The name people use for it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Khrushchyovka => "Khrushchyovka",
        }
    }

    /// Series, place and time, for the caption under the name.
    #[must_use]
    pub const fn origin(self) -> &'static str {
        match self {
            Self::Khrushchyovka => "Series 1-464, Soviet Union, from 1960",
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

/// Everything that determines a building. Equal specs give identical buildings.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Spec {
    /// The type.
    pub kind: Kind,
    /// Drives every variation within the type.
    pub seed: u32,
    /// Number of sections, each around its own stairwell. At least 1.
    pub sections: i32,
}

impl Default for Spec {
    fn default() -> Self {
        Self {
            kind: Kind::Khrushchyovka,
            seed: 17,
            sections: 4,
        }
    }
}
