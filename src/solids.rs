//! The boxes a building consists of, and the parts that place them.
//!
//! Both looks, collision and the thumbnails all derive from this one list.

use crate::units::IBox;

mod balcony;
pub mod facade;
pub mod inside;
pub mod roof;
pub mod stairs;
mod trim;

/// How light passes a surface, which decides how it is drawn and what it hides.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Opacity {
    /// Solid all over: hides what touches it.
    Opaque,
    /// Opaque from afar. Once the rooms behind it are loaded, its glass texels disappear.
    Glass,
    /// Some texels are holes, as in a railing.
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
    /// Wooden slats of a bench.
    Wood,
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
}

impl Material {
    /// How light passes it.
    #[must_use]
    pub const fn opacity(self) -> Opacity {
        match self {
            Self::Window | Self::BalconyDoor | Self::StreetDoor => Opacity::Glass,
            Self::Bars => Opacity::Cutout,
            _ => Opacity::Opaque,
        }
    }

    /// Whether one can walk through it: doors stand open.
    #[must_use]
    pub const fn passable(self) -> bool {
        matches!(self, Self::StreetDoor | Self::Leaf)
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
}
