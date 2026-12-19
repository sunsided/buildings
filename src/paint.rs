//! Colours every texel of a building's surface.
//!
//! [`texel`] is a pure function of the building and a place on it. Both looks use it, only with
//! different texel sizes, so every detail is painted once. Lines one unit thin must therefore be
//! tested with `Texel::hits`, not by comparing coordinates, or the voxel look would skip them.
//!
//! Alpha carries meaning: see [`GLASS`] and [`HOLE`]; everything else is solid (255).

use glam::IVec3;

use crate::building::{Building, Room};
use crate::noise;
use crate::plan::RoomKind;
use crate::solids::{Material, Solid};
use crate::spec::Wear;
use crate::units::Dir;

mod add_ons;
mod cladding;
mod facade;
pub mod finish;
mod inside;
mod interior;
pub mod palette;
pub mod part;
mod window;

use palette::Ramp;
pub use palette::Rgb;
use part::{Part, Slot};
pub use window::Pane;

/// Alpha of texels that disappear once the rooms behind them are loaded.
pub const GLASS: u8 = 128;
/// Alpha of texels that are never there.
pub const HOLE: u8 = 0;

/// Alpha up to this, but for [`HOLE`], stands for a colour that each copy of a part brings along:
/// one more than five times the [`Slot`] plus the shade. The texel itself is grey then, and says how
/// much light gets there.
pub const OPEN: u8 = 20;

/// An sRGB colour with the alpha described in the [module documentation](self).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Rgba(pub [u8; 4]);

impl Rgba {
    /// No surface here.
    const NOTHING: Self = Self([0, 0, 0, HOLE]);

    /// See-through glass of this colour.
    const fn glass(Rgb([r, g, b]): Rgb) -> Self {
        Self([r, g, b, GLASS])
    }
}

impl From<Rgb> for Rgba {
    fn from(Rgb([r, g, b]): Rgb) -> Self {
        Self([r, g, b, 255])
    }
}

/// A texel to paint.
#[derive(Copy, Clone, Debug)]
pub struct Texel<'a> {
    /// The building.
    pub building: &'a Building,
    /// The box it is on.
    pub solid: &'a Solid,
    /// Where the surface looks.
    pub dir: Dir,
    /// The room it faces, if any.
    pub room: Option<&'a Room>,
    /// The lowest cell it covers, just below the surface.
    pub cell: IVec3,
    /// Its edge length, in units.
    pub size: i32,
    /// Set if this is painted for a part that many buildings share.
    pub part: Option<Part>,
}

impl Texel<'_> {
    /// Whether the room in front of it decides how it looks, as for walls and floors. Furniture is the
    /// same everywhere.
    fn is_side_of_room(&self) -> bool {
        let is_furniture = match self.solid.material {
            Material::Enamel => true,
            // What is in the tower is painted over.
            Material::Metal => self.room.is_some_and(|room| room.kind != RoomKind::Tower),
            _ => false,
        };

        self.room.is_some() && !is_furniture
    }

    /// Position on the surface in units: along and up for walls, along and across for floors.
    fn at(&self) -> [i32; 2] {
        let cell = self.place();
        self.dir.tangents().map(|axis| cell[axis])
    }

    /// Its cell, from where patterns and noise start.
    fn place(&self) -> IVec3 {
        self.cell - self.part.map_or(IVec3::ZERO, |part| part.origin)
    }

    /// What noise on the building as a whole starts from.
    fn seed(&self) -> u32 {
        self.part
            .map_or(self.building.spec.seed, |part| part.variant)
    }

    /// The paint of `slot`: `own`, unless each copy of a shared part brings its own.
    fn paint(&self, slot: Slot, own: impl FnOnce() -> Ramp) -> Ramp {
        if self.part.is_some() {
            Ramp::open(slot)
        } else {
            own()
        }
    }

    /// Position from the lower corner of its box.
    fn local(&self) -> [i32; 2] {
        self.dir
            .tangents()
            .map(|axis| self.cell[axis] - self.solid.bounds.min[axis])
    }

    /// Size of its box's side.
    fn extent(&self) -> [i32; 2] {
        self.dir
            .tangents()
            .map(|axis| self.solid.bounds.size()[axis])
    }

    /// Whether a texel starting at `coordinate` covers the unit at `line`.
    const fn hits(&self, coordinate: i32, line: i32) -> bool {
        coordinate <= line && line < coordinate + self.size
    }

    /// Whether the texel covers a line repeating every `period` units.
    const fn hits_every(&self, coordinate: i32, period: i32) -> bool {
        (-coordinate).rem_euclid(period) < self.size
    }

    /// How far the building has come down.
    const fn wear(&self) -> Wear {
        self.building.spec.wear
    }

    /// A hash of this place, for the effect `key`.
    fn noise(&self, key: u32) -> u32 {
        noise::at(noise::mix(self.seed(), key), self.place())
    }

    /// A shade for a rough surface: patches of `scale` units with some single grains. Around 0,
    /// within about -1..1.
    fn grain(&self, key: u32, scale: i32) -> f32 {
        let seed = noise::mix(self.seed(), key);
        let patch = noise::blobs(seed, self.at(), scale) * 2.0 - 1.0;
        let speck = noise::unit(self.noise(key)) * 2.0 - 1.0;
        let grain = patch * 0.8 + speck * speck * speck * 0.8;

        match self.wear() {
            Wear::New => grain * 0.4,
            Wear::Worn => grain,
            Wear::Neglected => grain * 1.4,
        }
    }

    /// A rough surface in the colours of `ramp` around `level`.
    fn rough(&self, ramp: &Ramp, level: f32, key: u32) -> Rgb {
        ramp.at(level + self.grain(key, 12) * 0.9)
    }
}

/// The colour of `t`, with soft shadows in corners. `is_opaque` is [`Building::is_opaque`] or a
/// faster way to ask the same.
#[must_use]
pub fn texel(t: &Texel, is_opaque: impl Fn(IVec3) -> bool) -> Rgba {
    let Rgba([r, g, b, alpha]) = surface(t);
    if alpha == HOLE {
        return Rgba::NOTHING;
    }

    let light = 1.0 - occlusion(t, is_opaque);
    if let Some(code) = Rgb([r, g, b]).open_code() {
        let Rgb([r, g, b]) = Rgb([255; 3]).scaled(light);
        return Rgba([r, g, b, code]);
    }

    let Rgb([r, g, b]) = Rgb([r, g, b]).scaled(light);
    Rgba([r, g, b, alpha])
}

/// The colour of `t` by its material.
fn surface(t: &Texel) -> Rgba {
    match t.solid.material {
        Material::Window => window::window(t),
        Material::Sash => window::sash(t),
        Material::BalconyDoor => window::balcony_door(t),
        Material::StreetDoor => window::street_door(t),
        Material::Bars => facade::bars(t),
        Material::Leaf => inside::leaf(t).into(),
        Material::Stair => inside::stair(t).into(),
        Material::Wood => facade::slats(t).into(),
        _ if t.is_side_of_room() => inside::room(t).into(),
        Material::Facade | Material::Inner => facade::wall(t).into(),
        Material::Plinth => facade::plinth(t).into(),
        Material::Moulding => cladding::moulding(t).into(),
        Material::BalconySheet => facade::sheet(t).into(),
        Material::Concrete => t.rough(&palette::CONCRETE, 2.4, 20).into(),
        Material::Stone => cladding::tuff(t, &palette::STONE).into(),
        Material::Gold => t.rough(&palette::ENAMELS[2], 3.0, 23).into(),
        Material::Sand => t.rough(&palette::SAND, 2.6, 22).into(),
        Material::Metal => t.rough(&palette::METAL, 2.0, 21).into(),
        Material::Enamel => t.rough(&palette::CHALK, 3.2, 24).into(),
        Material::Roof => facade::roof(t).into(),
        Material::Tin | Material::Copper => cladding::seamed(t).into(),
        Material::Brick => facade::brick(t, &palette::BRICK).into(),
        Material::Cooler => add_ons::cooler(t).into(),
        Material::Pole => palette::BAMBOO.at(2.5).into(),
        Material::Laundry => add_ons::laundry(t).into(),
    }
}

/// How much darker a place is for being near a corner: 0 in the open, in visible steps.
fn occlusion(t: &Texel, is_opaque: impl Fn(IVec3) -> bool) -> f32 {
    /// Darkening per blocked direction.
    const STEP: f32 = 0.09;
    let front = t.cell + t.dir.step() * 2;
    let around = t.dir.tangents().into_iter().flat_map(|axis| {
        [-3, 3].map(|off| {
            let mut p = front;
            p[axis] += off;
            p
        })
    });
    let near = around.filter(|p| is_opaque(*p)).count();

    [0.0, STEP, STEP * 2.0, STEP * 2.5, STEP * 3.0][near]
}
