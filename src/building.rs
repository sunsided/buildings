//! A generated building: rooms, boxes and openings, with the spatial index over the boxes.

use glam::IVec3;

use crate::bend::Bend;
use crate::catalog::Design;
use crate::index::Index;
use crate::noise;
use crate::plan::{self, INNER, Layout, OUTER, RoomKind};
use crate::solids::{Material, Solid, facade, inside, roof, stairs};
use crate::spec::Spec;
use crate::units::{IBox, id};

/// A room somewhere in the building.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Room {
    /// What it is for.
    pub kind: RoomKind,
    /// The flat it belongs to, unique in the building; `None` for a stairwell.
    pub flat: Option<u32>,
    /// The section, counted along the building.
    pub section: i32,
    /// The storey, counted from 0; `None` for a stairwell, which spans all of them.
    pub storey: Option<i32>,
    /// The space it takes up. Several boxes unless it is a plain rectangle.
    pub volumes: Vec<IBox>,
}

/// What fills an opening in the outer wall.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum OpeningKind {
    /// A window of a room.
    Window,
    /// The door to a balcony.
    BalconyDoor,
    /// A stairwell window, halfway between two storeys.
    StairWindow,
    /// The street door of a section.
    StreetDoor,
}

/// An opening in the outer wall.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Opening {
    /// What fills it.
    pub kind: OpeningKind,
    /// In the far facade rather than on the entrance side.
    pub far: bool,
    /// Extent along the building.
    pub x: [i32; 2],
    /// Extent above the street.
    pub y: [i32; 2],
    /// Varies its look.
    pub seed: u32,
}

/// A door inside the building.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Door {
    /// Indices into [`Building::rooms`] of the rooms it connects.
    pub rooms: [u32; 2],
    /// The opening in the wall.
    pub bounds: IBox,
}

/// A building, complete and immutable.
#[derive(Clone, Debug)]
pub struct Building {
    /// What it was generated from.
    pub spec: Spec,
    /// The rules of its type.
    pub design: Design,
    /// The layout every section and storey repeats.
    pub layout: Layout,
    /// All rooms, stairwells included.
    pub rooms: Vec<Room>,
    /// All doors between rooms.
    pub doors: Vec<Door>,
    /// All openings in the outer walls.
    pub openings: Vec<Opening>,
    /// All boxes. Where two overlap, the later one is visible.
    pub solids: Vec<Solid>,
    /// Finds solids by place.
    pub index: Index,
    /// Places the building in the world.
    pub bend: Bend,
}

impl Building {
    /// Generate the building of `spec`.
    #[must_use]
    pub fn generate(spec: Spec) -> Self {
        let design = Design::of(spec.kind);
        let mut parts = Parts::new(spec, design);
        parts.add_rooms();
        facade::build(&mut parts);
        inside::build(&mut parts);
        stairs::build(&mut parts);
        roof::build(&mut parts);

        let bend = Bend::straight(parts.length(), parts.depth());
        Self {
            spec,
            index: Index::new(&parts.solids),
            design: parts.design,
            layout: parts.layout,
            rooms: parts.rooms,
            doors: parts.doors,
            openings: parts.openings,
            solids: parts.solids,
            bend,
        }
    }

    /// Length along the building, in units.
    #[must_use]
    pub fn length(&self) -> i32 {
        self.design.section.length() * self.spec.sections
    }

    /// Depth from facade to facade, in units.
    #[must_use]
    pub fn depth(&self) -> i32 {
        self.design.section.depth()
    }

    /// Height of the roof above the street, in units.
    #[must_use]
    pub fn top(&self) -> i32 {
        self.design.plinth + self.design.storeys * self.design.storey_height
    }

    /// Whether `bounds` lies in a stairwell, as its windows and the street door do.
    #[must_use]
    pub fn in_stairwell(&self, bounds: &IBox) -> bool {
        let mut stairwells = self.rooms.iter().filter(|r| r.kind == RoomKind::Stair);
        let reach = bounds.grown(1);

        stairwells.any(|r| r.volumes.iter().any(|v| v.intersect(&reach).is_some()))
    }

    /// Whether the cell `p` is filled by something that hides what is behind it. The ground
    /// counts.
    #[must_use]
    pub fn is_opaque(&self, p: IVec3) -> bool {
        p.y < 0
            || self.index.near(p).iter().any(|&i| {
                let solid = &self.solids[i as usize];
                solid.bounds.contains(p)
                    && solid.material.opacity() == crate::solids::Opacity::Opaque
            })
    }
}

/// A building under construction, handed from one part to the next.
#[derive(Debug)]
pub struct Parts {
    /// What is being built.
    pub spec: Spec,
    /// The rules of its type.
    pub design: Design,
    /// The layout every section and storey repeats.
    pub layout: Layout,
    /// See [`Building::rooms`].
    pub rooms: Vec<Room>,
    /// See [`Building::doors`].
    pub doors: Vec<Door>,
    /// See [`Building::openings`].
    pub openings: Vec<Opening>,
    /// See [`Building::solids`].
    pub solids: Vec<Solid>,
}

impl Parts {
    /// An empty site for `spec`.
    fn new(spec: Spec, design: Design) -> Self {
        let layout = Layout::new(&design.section, stairs::landing(&design));

        Self {
            spec,
            design,
            layout,
            rooms: Vec::new(),
            doors: Vec::new(),
            openings: Vec::new(),
            solids: Vec::new(),
        }
    }

    /// Length along the building.
    #[must_use]
    pub fn length(&self) -> i32 {
        self.design.section.length() * self.spec.sections
    }

    /// Depth from facade to facade.
    #[must_use]
    pub fn depth(&self) -> i32 {
        self.design.section.depth()
    }

    /// Where section `section` starts.
    #[must_use]
    pub fn section_start(&self, section: i32) -> i32 {
        self.design.section.length() * section
    }

    /// Floor level of `storey`; the roof's for the number of storeys.
    #[must_use]
    pub fn floor(&self, storey: i32) -> i32 {
        self.design.plinth + storey * self.design.storey_height
    }

    /// A seed for the element `key` at a section and storey.
    #[must_use]
    pub fn seed(&self, key: u32, section: i32, storey: i32) -> u32 {
        noise::at(
            noise::mix(self.spec.seed, key),
            IVec3::new(section, storey, 0),
        )
    }

    /// Add a box, unless it is empty.
    pub fn add(&mut self, material: Material, bounds: IBox, seed: u32) {
        if !bounds.is_empty() {
            self.solids.push(Solid {
                bounds,
                material,
                seed,
            });
        }
    }

    /// The box over `x` and `y` that lies `out` units outside the facade: negative values reach
    /// into the wall.
    #[must_use]
    pub fn outside(&self, far: bool, x: [i32; 2], y: [i32; 2], out: [i32; 2]) -> IBox {
        let z = if far {
            [self.depth() + out[0], self.depth() + out[1]]
        } else {
            [-out[1], -out[0]]
        };

        IBox::new(x, y, z)
    }

    /// The index of the room drawn as `key`.
    #[must_use]
    pub fn room(&self, key: char, section: i32, storey: i32) -> u32 {
        let (flat, kind) = self.design.section.room(key);
        let flat = self.flat(flat, section, storey);
        let storey = (kind != RoomKind::Stair).then_some(storey);
        let found = self.rooms.iter().position(|r| {
            r.flat == flat && r.kind == kind && r.section == section && r.storey == storey
        });

        id(found.unwrap_or_default())
    }

    /// The building-wide number of the flat at position `flat` on a landing; `None` for 0.
    fn flat(&self, flat: u8, section: i32, storey: i32) -> Option<u32> {
        let per_landing = self.design.section.legend.iter().map(|l| l.1).max()?;
        let landing = section * self.design.storeys + storey;
        let before = landing.cast_unsigned() * u32::from(per_landing);

        (flat > 0).then(|| before + u32::from(flat))
    }

    /// Create every room with its volumes, stairwells first.
    fn add_rooms(&mut self) {
        for section in 0..self.spec.sections {
            for &(key, flat, kind) in self.design.section.legend {
                if kind == RoomKind::Stair {
                    self.add_room(key, flat, kind, section, None);
                    continue;
                }

                for storey in 0..self.design.storeys {
                    self.add_room(key, flat, kind, section, Some(storey));
                }
            }
        }
    }

    /// Create one room. Its volume includes doorways in the walls at its lower sides and ends
    /// behind the window panes.
    fn add_room(&mut self, key: char, flat: u8, kind: RoomKind, section: i32, storey: Option<i32>) {
        let y = match storey {
            Some(storey) => [self.floor(storey), self.floor(storey + 1) - INNER],
            None => [0, self.floor(self.design.storeys) - INNER],
        };
        let inside = [OUTER - 1, self.depth() - OUTER + 1];
        let start = self.section_start(section);
        let areas = self.layout.areas.iter().filter(|(k, ..)| *k == key);
        let volumes = areas.map(|(_, x, z)| {
            let z = [z[0].max(inside[0]), z[1].min(inside[1])];
            IBox::new([start + x[0], start + x[1]], y, z)
        });

        self.rooms.push(Room {
            kind,
            flat: self.flat(flat, section, storey.unwrap_or(0)),
            section,
            storey,
            volumes: volumes.collect(),
        });
    }

    /// Where the stairwell lies within a section, from grid line to grid line.
    ///
    /// # Panics
    ///
    /// If the plan has no stairwell.
    #[must_use]
    pub fn stairwell(&self) -> [i32; 2] {
        let mut legend = self.design.section.legend.iter();
        let stair = legend.find(|l| l.2 == RoomKind::Stair);

        plan::extent(
            &self.design.section,
            stair.expect("a section has a stairwell").0,
        )
    }
}
