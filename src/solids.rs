//! The boxes a building consists of, and the parts that place them.
//!
//! Both looks, collision and the thumbnails all derive from this one list.

use crate::units::IBox;

pub mod add_ons;
pub(crate) mod balcony;
mod bay;
pub mod facade;
pub(crate) mod furniture;
pub mod inside;
pub mod pillars;
pub mod playground;
mod porch;
pub mod roof;
pub mod sheet;
pub mod stairs;
mod stone;
mod trim;

/// How light passes a surface, which decides how it is drawn and what it hides.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Opacity {
    /// Solid all over: hides what touches it.
    Opaque,
    /// Opaque from afar. Once the rooms behind it are loaded, its glass texels disappear.
    Glass,
    /// Some texels are holes, as in a railing, or it is too thin to hide anything.
    Cutout,
}

/// What a box is made of. The painter decides how that looks.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Material {
    /// Outer wall above the plinth.
    Facade,
    /// Outer wall below the ground floor.
    Plinth,
    /// Plaster or dressed stone around windows, along ledges and cornices.
    Moulding,
    /// Bare concrete: balcony slabs, canopies, steps outside.
    Concrete,
    /// Sheet metal: window sills, flashing, aerials.
    Metal,
    /// Roofing felt.
    Roof,
    /// Brickwork of chimneys and shafts.
    Brick,
    /// Blocks of dressed stone.
    Stone,
    /// Gilded metal.
    Gold,
    /// Painted sheet metal with standing seams, on pitched roofs.
    Tin,
    /// Weathered copper with standing seams, on domes.
    Copper,
    /// A tall window of many small panes, without anything behind it.
    Sash,
    /// Wooden slats of a bench.
    Wood,
    /// Sand to play in.
    Sand,
    /// Closed balcony front.
    BalconySheet,
    /// Balcony front or banister made of bars.
    Bars,
    /// A glazed opening: frame, glass, curtains.
    Window,
    /// A glazed balcony door.
    BalconyDoor,
    /// The closed street door, as seen from afar.
    StreetDoor,
    /// An open door leaf inside.
    Leaf,
    /// Inner walls and slabs: each side looks like the room it faces.
    Inner,
    /// Stairs and landings.
    Stair,
    /// The outdoor unit of an air conditioner.
    Cooler,
    /// A bamboo pole to hang laundry on.
    Pole,
    /// A piece of laundry.
    Laundry,
    /// White enamel of sinks, stoves and toilets.
    Enamel,
}

impl Material {
    /// How light passes it.
    #[must_use]
    pub const fn opacity(self) -> Opacity {
        match self {
            Self::Window | Self::BalconyDoor | Self::StreetDoor | Self::Sash => Opacity::Glass,
            Self::Bars | Self::Pole => Opacity::Cutout,
            _ => Opacity::Opaque,
        }
    }

    /// Whether it casts soft shadows on what is near. Laundry does not: no two pieces have the same
    /// neighbours, so houses could share none of them, see [`crate::kit`].
    #[must_use]
    pub fn darkens(self) -> bool {
        self.opacity() == Opacity::Opaque && self != Self::Laundry
    }

    /// Whether one can walk through it: doors stand open.
    #[must_use]
    pub const fn passable(self) -> bool {
        matches!(self, Self::BalconyDoor | Self::StreetDoor | Self::Leaf)
    }
}

/// A box of one material.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Solid {
    /// Its cells, in building space.
    pub bounds: IBox,
    /// What it is made of.
    pub material: Material,
    /// Varies its look among others of the same material; for pieces of banister, which way they
    /// climb.
    pub seed: u32,
    /// Only a blocky stand-in for a [`sheet::Sheet`], for the voxels and for walking into.
    pub stands_in: bool,
}
