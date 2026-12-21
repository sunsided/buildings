//! From boxes to drawable chunks.
//!
//! ```mermaid
//! flowchart LR
//!   building[Building] --> painted[painted: exact surfaces]
//!   building --> voxel[voxel: cube surfaces]
//!   painted --> faces[faces of a zone]
//!   voxel --> faces
//!   faces --> bake[bake: pack and paint texels]
//!   faces --> detailed[detailed: describe materials and shadows]
//!   building --> daylight[daylight: light in the rooms] --> bake
//!   daylight --> detailed
//!   bake --> chunk[Chunk]
//!   detailed --> chunk
//! ```
//!
//! The painted look and the voxels only differ in how they find the visible faces. The detailed
//! look has the faces of the painted one, but leaves the painting to its shader. Packing and
//! bending to the world are shared.

use crate::building::{Building, Room};
use crate::plan::RoomKind;
use crate::spec::Look;
use crate::units::{Dir, IBox, Rect};

pub mod bake;
pub mod behind;
mod daylight;
mod detailed;
pub mod far;
pub mod merge;
mod painted;
mod space;
mod voxel;

/// Storeys sharing one outside chunk.
const BAND: i32 = 4;

/// A part of a building that is loaded and drawn as one.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Zone {
    /// Everything visible from the street, for a section and a band of storeys.
    Outside {
        /// The section.
        section: i32,
        /// The band, counted from the ground.
        band: i32,
    },
    /// The flats of one storey of a section.
    Flats {
        /// The section.
        section: i32,
        /// The storey.
        storey: i32,
    },
    /// The whole stairwell of a section, with its lifts.
    Stairwell {
        /// The section.
        section: i32,
    },
}

impl Zone {
    /// All outside zones of `building`, from the ground up.
    #[must_use]
    pub fn outside(building: &Building) -> Vec<Self> {
        let bands = (building.design.storeys + BAND - 1) / BAND;
        let sections = 0..building.spec.sections;
        let zones = (0..bands).flat_map(|band| {
            let sections = sections.clone();
            sections.map(move |section| Self::Outside { section, band })
        });

        zones.collect()
    }

    /// The section it belongs to.
    #[must_use]
    pub const fn section(self) -> i32 {
        match self {
            Self::Outside { section, .. }
            | Self::Flats { section, .. }
            | Self::Stairwell { section } => section,
        }
    }

    /// Whether it shows any rooms: there are no flats between the pillars of a house.
    #[must_use]
    pub fn has_rooms(self, building: &Building) -> bool {
        !self.rooms(building).is_empty()
    }

    /// Indices of the rooms it shows; none for the outside.
    fn rooms(self, building: &Building) -> Vec<u32> {
        let wanted = match self {
            Self::Outside { .. } => return Vec::new(),
            Self::Flats { section, storey } => (section, Some(storey)),
            Self::Stairwell { section } => (section, None),
        };
        let all = (0..).zip(&building.rooms);
        let place = |r: &Room| {
            let storey = r.storey.filter(|_| r.kind != RoomKind::Lift);
            (r.section, storey)
        };

        all.filter(|(_, r)| place(r) == wanted)
            .map(|(i, _)| i)
            .collect()
    }

    /// Indices of the sheets it shows. Those inside all belong to the stairwell.
    pub(crate) fn sheets(self, building: &Building) -> Vec<u32> {
        let inside = matches!(self, Self::Stairwell { .. });
        let share = match self {
            Self::Outside { section, band } => outside_region(building, section, band),
            Self::Stairwell { .. } => self.region(building),
            Self::Flats { .. } => return Vec::new(),
        };
        let all = (0..).zip(&building.sheets);
        let own = all
            .filter(|(_, s)| s.inside == inside && share.contains(s.middle().floor().as_ivec3()));

        own.map(|(i, _)| i).collect()
    }

    /// The cells whose boxes may contribute faces. Zones at the rim of the building include what
    /// sticks out there.
    fn region(self, building: &Building) -> IBox {
        if let Self::Outside { section, band } = self {
            return outside_region(building, section, band);
        }

        let rooms = self.rooms(building);
        let volumes = rooms
            .iter()
            .flat_map(|&r| &building.rooms[r as usize].volumes);
        let all = volumes.copied().reduce(|a, b| a.union(&b));

        all.unwrap_or(IBox::new([0, 0], [0, 0], [0, 0]))
            .grown(crate::units::VOXEL)
    }
}

/// The share of the outside belonging to a section and band. Shares do not overlap.
fn outside_region(building: &Building, section: i32, band: i32) -> IBox {
    /// Beyond anything attached to a building.
    const FAR: i32 = 1024;
    let length = building.design.section.length();
    let height = building.design.storey_height * BAND;
    let last_band = (building.design.storeys - 1) / BAND;
    let mut x = [section * length, (section + 1) * length];
    let mut y = [0, 1].map(|b| building.design.plinth + (band + b) * height);
    if section == 0 && !building.is_closed() {
        x[0] -= FAR;
    }
    if section == building.spec.sections - 1 && !building.is_closed() {
        x[1] += FAR;
    }
    if band == 0 {
        y[0] = 0;
    }
    if band == last_band {
        y[1] = building.top() + FAR;
    }

    IBox::new(x, y, [-FAR, building.depth() + FAR])
}

/// A visible piece of a box's surface.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Face {
    /// The box it belongs to, an index into [`Building::solids`].
    pub solid: u32,
    /// Where it looks.
    pub dir: Dir,
    /// Its position along the axis of `dir`.
    pub plane: i32,
    /// Its extent along [`Dir::tangents`].
    pub rect: Rect,
    /// The room it faces, an index into [`Building::rooms`]; `None` outside.
    pub room: Option<u32>,
}

/// The visible faces of a zone.
#[must_use]
pub fn faces(building: &Building, zone: Zone, look: Look) -> Vec<Face> {
    match look {
        Look::Painted | Look::Detailed => painted::faces(building, zone),
        Look::Voxel => voxel::faces(building, zone),
    }
}

/// The closed inside of the building, where faces that see no room are never visible, except in
/// passages and between pillars: a box for each step of storeys whose facades lie equally far in.
fn hollow(building: &Building) -> Vec<IBox> {
    let outer = crate::plan::OUTER;
    // Beyond the ends of a ring is the inside of its other end.
    let end = if building.is_closed() { -outer } else { outer };
    let design = &building.design;
    let steps = design.steps();
    let floor = |storey| design.plinth + storey * design.storey_height;
    let tops = steps.iter().skip(1).map(|&(next, _)| floor(next));
    let tops = tops.chain([building.top()]);

    steps
        .iter()
        .zip(tops)
        .map(|(&(from, [front, back]), top)| {
            let bottom = if from == 0 { 0 } else { floor(from) };
            IBox::new(
                [end, building.length() - end],
                [bottom, top],
                [front + outer, building.depth() - back - outer],
            )
        })
        .collect()
}

/// The rectangle of `bounds` seen along `dir`.
fn project(bounds: &IBox, dir: Dir) -> Rect {
    let [u, v] = dir.tangents();
    Rect {
        min: [bounds.min[u], bounds.min[v]],
        max: [bounds.max[u], bounds.max[v]],
    }
}
