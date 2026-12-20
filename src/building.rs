//! A generated building: rooms, boxes and openings, with the spatial index over the boxes.

use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use glam::{IVec3, Vec3};

use crate::bend::Bend;
use crate::catalog::{Design, Roof, Shape};
use crate::index::Index;
use crate::mesh::behind::Atlas;
use crate::noise;
use crate::plan::{INNER, Layout, OUTER, RoomKind};
use crate::solids::sheet::Sheet;
use crate::solids::{
    Material, Solid, facade, furniture, inside, pillars, playground, roof, stairs,
};
use crate::spec::Spec;
use crate::units::{IBox, Rect, float, id};
use crate::wing::{self, Neighbour, Place};

/// A room somewhere in the building.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Room {
    /// What it is for.
    pub kind: RoomKind,
    /// The flat it belongs to, unique in the building; `None` for a stairwell.
    pub flat: Option<u32>,
    /// Who furnished it, for choices of taste: that of the flat, see [`Parts::household`], or in a
    /// shared one that of the room.
    pub household: u32,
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
    /// A door to the gallery, of a flat or the stairs, or one to a terrace.
    GalleryDoor,
}

/// An opening in the outer wall.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Opening {
    /// What fills it.
    pub kind: OpeningKind,
    /// In a wall at the ends of the building rather than in a facade.
    pub end: bool,
    /// In the far facade rather than on the entrance side, or at the second end.
    pub far: bool,
    /// Extent along the building; across it at the ends.
    pub x: [i32; 2],
    /// Extent above the street.
    pub y: [i32; 2],
    /// How far the wall it is in stands out of the facade.
    pub out: i32,
    /// Varies its look.
    pub seed: u32,
}

/// A door inside the building.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Door {
    /// Indices into [`Building::rooms`] of the rooms it connects; `None` is the gallery or a terrace.
    pub rooms: [Option<u32>; 2],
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
    /// All rooms, stairwells included.
    pub rooms: Vec<Room>,
    /// All doors between rooms.
    pub doors: Vec<Door>,
    /// All openings in the outer walls.
    pub openings: Vec<Opening>,
    /// Open spaces within the outline: passages through the house, and what lies between its pillars.
    pub passages: Vec<IBox>,
    /// All boxes. Where two overlap, the later one is visible.
    pub solids: Vec<Solid>,
    /// Surfaces that are no sides of boxes.
    pub sheets: Vec<Sheet>,
    /// The masts and crossbars of the aerials on the roof, which are also among [`Self::solids`]. Far
    /// away they are drawn again, at least a pixel wide.
    pub aerials: Vec<IBox>,
    /// Finds solids by place.
    pub index: Index,
    /// Places the building in the world.
    pub bend: Bend,
    /// Its other blocks, each a building of its own, with their places as seen from this one. All else here
    /// is about the first block alone.
    pub wings: Vec<(Place, Arc<Self>)>,
    /// How many stairwells the blocks before this one have together. It tells apart their lamps. Lifts in a
    /// block without stairs go with the stairwell of the next one.
    pub stairwells_before: i32,
    /// The rooms one sees through its windows, painted once the first chunk needs them: see
    /// [`crate::mesh::behind::Atlas::shared`].
    pub atlas: OnceLock<Arc<Atlas>>,
}

impl Building {
    /// Generate the building of `spec`.
    #[must_use]
    pub fn generate(spec: Spec) -> Self {
        let spec = spec.valid();

        Self::with_design(spec, Design::of(spec))
    }

    /// The outside of the building of `spec` and its rooms, without what is in them: inner walls,
    /// stairs and furniture. Its far boxes are those of [`Self::generate`], so where it stands on
    /// pillars, and one sees in under it, it is generated in full.
    #[must_use]
    pub fn shell(spec: Spec) -> Self {
        let spec = spec.valid();
        let design = Design::of(spec);
        let inside = design.is_on_pillars();

        Self::made(spec, design, inside)
    }

    /// The building of a valid `spec` by the rules of `design` instead of those of its type.
    #[must_use]
    pub fn with_design(spec: Spec, design: Design) -> Self {
        Self::made(spec, design, true)
    }

    /// The same as [`Self::with_design`], with what is `inside` the rooms or without it.
    fn made(spec: Spec, design: Design, inside: bool) -> Self {
        let bend = design.bend(spec.sections);
        let mut blocks = wing::build(spec, design, inside);
        let wings = blocks.split_off(1);
        let (_, first) = blocks.remove(0);
        let stairwells = |parts: &Parts| i32::from(parts.design.has_stairs()) * parts.spec.sections;
        let mut before = stairwells(&first);
        let wings = wings.into_iter().map(|(place, parts)| {
            let bend = bend.beside(place, parts.length(), parts.depth());
            let stairwells_before = before;
            before += stairwells(&parts);
            let wing = Self {
                stairwells_before,
                ..Self::finished(parts, bend, Vec::new())
            };

            (place, Arc::new(wing))
        });
        let wings = wings.collect();

        Self::finished(first, bend, wings)
    }

    /// What was made in `parts`, with its other blocks.
    fn finished(parts: Parts, bend: Bend, wings: Vec<(Place, Arc<Self>)>) -> Self {
        Self {
            spec: parts.spec,
            index: Index::new(&parts.solids),
            design: parts.design,
            rooms: parts.rooms,
            doors: parts.doors,
            openings: parts.openings,
            passages: parts.passages,
            solids: parts.solids,
            sheets: parts.sheets,
            aerials: parts.aerials,
            bend,
            wings,
            stairwells_before: 0,
            atlas: OnceLock::new(),
        }
    }

    /// Turn it around its middle by `quarters` of a circle, from `x` to `z`.
    pub fn turn(&mut self, quarters: u8) {
        self.bend.turn(quarters);
        for (_, wing) in &mut self.wings {
            Arc::make_mut(wing).bend.turn(quarters);
        }
    }

    /// The building itself and its wings, each with its place as seen from here.
    pub fn blocks(&self) -> impl Iterator<Item = (Place, &Self)> {
        let wings = self.wings.iter().map(|(place, wing)| (*place, &**wing));

        std::iter::once((Place::default(), self)).chain(wings)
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

    /// The box around the ground that all blocks stand on, a unit high.
    #[must_use]
    pub fn outline(&self) -> IBox {
        self.design.outline(self.spec.sections)
    }

    /// Height of the roof above the street, in units.
    #[must_use]
    pub fn top(&self) -> i32 {
        self.design.plinth + self.design.storeys * self.design.storey_height
    }

    /// Height of everything but what stands on the roof, in units.
    #[must_use]
    pub fn crown(&self) -> i32 {
        let rise = match self.design.roof {
            Roof::Hip => roof::hip::rise(self.depth()),
            Roof::Dome => roof::tower::HEIGHT,
            roof => roof.wall(),
        };

        self.top() + rise
    }

    /// The height of its highest block, see [`Self::crown`].
    #[must_use]
    pub fn highest(&self) -> i32 {
        let crowns = self.blocks().map(|(_, block)| block.crown());

        crowns.max().unwrap_or(0)
    }

    /// The section that the middle of `bounds` lies in; the first or last one beyond the ends.
    #[must_use]
    pub fn section_at(&self, bounds: &IBox) -> i32 {
        let middle = i32::midpoint(bounds.min.x, bounds.max.x);
        let section = middle.div_euclid(self.design.section.length());

        section.clamp(0, self.spec.sections - 1)
    }

    /// Whether `bounds` lies in a stairwell, as its windows and the street door do.
    #[must_use]
    pub fn in_stairwell(&self, bounds: &IBox) -> bool {
        let design = &self.design;
        if !design.has_stairs() {
            return false;
        }

        let [x, z] = design.stairwell();
        let length = design.section.length();
        let start = (bounds.min.x + bounds.size().x / 2).div_euclid(length) * length;
        // On the ground floor, stairs within the house are reached through a lobby.
        let lobby = bounds.min.y < design.plinth + design.storey_height;
        let front = if lobby { z[0].min(0) } else { z[0] };
        let front = if front > 0 { front } else { front + OUTER - 1 };
        let well = IBox::new(x.map(|x| start + x), [0, self.top()], [front, z[1]]);

        well.intersect(&bounds.grown(1)).is_some()
    }

    /// Whether `solid` is in a stairwell, or a window of another room that belongs to nobody, so that no
    /// curtains hang there.
    #[must_use]
    pub fn is_shared(&self, solid: &Solid) -> bool {
        let IBox { min, max } = solid.bounds;
        let design = &self.design;
        let length = design.section.length();
        let [x, z] = [i32::midpoint(min.x, max.x), i32::midpoint(min.z, max.z)];
        let storey = (min.y - design.plinth).div_euclid(design.storey_height);
        let storey = storey.clamp(0, design.storeys - 1);
        // Plans of levels start where their facade lies in.
        let place = [x.rem_euclid(length), z - design.insets(storey)[0]];
        let plan = design.plan(x.div_euclid(length), storey);
        let of_nobody = || plan.flat_at(place) == Some(0);

        self.in_stairwell(&solid.bounds) || solid.material == Material::Window && of_nobody()
    }

    /// The layer of cells right behind the wall that `opening` is in.
    #[must_use]
    pub fn behind(&self, opening: &Opening) -> IBox {
        let size = if opening.end {
            self.length()
        } else {
            self.depth()
        };
        let at = if opening.far {
            size - OUTER + opening.out
        } else {
            OUTER - 1 - opening.out
        };
        let layer = [at, at + 1];
        if opening.end {
            IBox::new(layer, opening.y, opening.x)
        } else {
            IBox::new(opening.x, opening.y, layer)
        }
    }

    /// Whether the place `p`, in units, is in a room or in a doorway between two. Not on the terrace
    /// that is the roof of a room.
    #[must_use]
    pub fn is_indoors(&self, p: Vec3) -> bool {
        /// Less than the walls are thick.
        const WALL: f32 = 3.0;
        // Sideways through walls and down through floors, but not up through a ceiling.
        let above = Vec3::new(WALL, 0.0, WALL);
        self.blocks().any(|(place, block)| {
            let p = place.point_inwards(p);
            let mut volumes = block.rooms.iter().flat_map(|room| &room.volumes);

            volumes.any(|volume| {
                let [min, max] = volume.corners();
                p.cmpgt(min - WALL).all() && p.cmplt(max + above).all()
            })
        })
    }

    /// The rooms in the tower, if it has one.
    #[must_use]
    pub fn tower(&self) -> Option<&Room> {
        self.rooms.iter().find(|r| r.kind == RoomKind::Tower)
    }

    /// Whether the ends of the building meet.
    #[must_use]
    pub fn is_closed(&self) -> bool {
        self.design.shape == Shape::Ring
    }

    /// `x`, counted around a ring past its ends, as the same place between them. Straight
    /// buildings have nothing beyond their ends, so there it stays what it is.
    #[must_use]
    pub fn wrapped(&self, x: f32) -> f32 {
        if self.is_closed() {
            x.rem_euclid(float(self.length()))
        } else {
            x
        }
    }

    /// The lift whose cabin the place `p` (building space) is in.
    #[must_use]
    pub fn lift_at(&self, p: Vec3) -> Option<(&Self, &Room)> {
        self.blocks().find_map(|(place, block)| {
            let cell = place.point_inwards(p).floor().as_ivec3();
            let mut lifts = block.rooms.iter().filter(|r| r.kind == RoomKind::Lift);

            let lift = lifts.find(|r| r.volumes.iter().any(|v| v.contains(cell)))?;
            Some((block, lift))
        })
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
    /// The layout of every storey, then that of the ground floor where it has its own.
    pub layouts: Vec<Layout>,
    /// See [`Building::rooms`].
    pub rooms: Vec<Room>,
    /// The rooms by letter, section and storey (0 for a stairwell).
    places: BTreeMap<(char, i32, i32), u32>,
    /// See [`Building::doors`].
    pub doors: Vec<Door>,
    /// See [`Building::openings`].
    pub openings: Vec<Opening>,
    /// See [`Building::passages`].
    pub passages: Vec<IBox>,
    /// See [`Building::solids`].
    pub solids: Vec<Solid>,
    /// See [`Building::sheets`].
    pub sheets: Vec<Sheet>,
    /// See [`Building::aerials`].
    pub aerials: Vec<IBox>,
    /// The other blocks of the same house.
    pub neighbours: Vec<Neighbour>,
}

impl Parts {
    /// An empty site for `spec`.
    pub(crate) fn new(spec: Spec, design: Design) -> Self {
        let landing = if design.has_stairs() {
            stairs::landing(&design)
        } else {
            [0; 2]
        };
        let plans = std::iter::once(&design.section).chain(&design.ground);
        let plans = plans.map(|plan| (plan, 0));
        let levels = design.levels.iter().map(|level| (&level.plan, level.inset));
        let layouts = plans.chain(levels).map(|(plan, inset)| {
            let landing = landing.map(|z| z - inset);
            Layout::new(plan, landing, design.gallery.is_some()).shifted(inset)
        });
        let layouts = layouts.collect();

        Self {
            spec,
            design,
            layouts,
            rooms: Vec::new(),
            places: BTreeMap::new(),
            doors: Vec::new(),
            openings: Vec::new(),
            passages: Vec::new(),
            solids: Vec::new(),
            sheets: Vec::new(),
            aerials: Vec::new(),
            neighbours: Vec::new(),
        }
    }

    /// Make everything, with what is `inside` the rooms or without it.
    pub(crate) fn build(&mut self, inside: bool) {
        self.add_rooms();
        facade::build(self);
        pillars::build(self);
        if inside {
            inside::build(self);
            stairs::build(self);
            furniture::build(self);
        }
        roof::build(self);
        playground::build(self);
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

    /// The layout of a storey.
    #[must_use]
    pub fn layout(&self, section: i32, storey: i32) -> &Layout {
        if storey == 0 && self.design.has_own_ground(section) {
            return &self.layouts[1];
        }

        let after = 1 + usize::from(self.design.ground.is_some());
        let level = self.design.level(storey).map(|(i, _)| after + i);
        &self.layouts[level.unwrap_or(0)]
    }

    /// Whether the ends of the building meet.
    #[must_use]
    pub fn is_closed(&self) -> bool {
        self.design.shape == Shape::Ring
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
                stands_in: false,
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

    /// The same before the facade of `storey`, which may lie further in.
    #[must_use]
    pub fn outside_of(
        &self,
        storey: i32,
        far: bool,
        x: [i32; 2],
        y: [i32; 2],
        out: [i32; 2],
    ) -> IBox {
        let inset = self.design.insets(storey)[usize::from(far)];

        self.outside(far, x, y, out.map(|o| o - inset))
    }

    /// The same at the ends of the building, over `z` across it; `far` is the second end.
    #[must_use]
    pub fn beyond(&self, far: bool, z: [i32; 2], y: [i32; 2], out: [i32; 2]) -> IBox {
        let x = if far {
            [self.length() + out[0], self.length() + out[1]]
        } else {
            [-out[1], -out[0]]
        };

        IBox::new(x, y, z)
    }

    /// [`Self::beyond`] at an `end`, else [`Self::outside`].
    #[must_use]
    pub fn against(
        &self,
        (end, far): (bool, bool),
        along: [i32; 2],
        y: [i32; 2],
        out: [i32; 2],
    ) -> IBox {
        if end {
            self.beyond(far, along, y, out)
        } else {
            self.outside(far, along, y, out)
        }
    }

    /// What other blocks of the house leave free of `bounds`.
    #[must_use]
    pub fn clear(&self, bounds: IBox) -> Vec<IBox> {
        Neighbour::clear(&self.neighbours, bounds)
    }

    /// The part of `run`, a stretch of a wall as in [`Self::against`], that no other block stands before
    /// at `storey`.
    #[must_use]
    pub fn free(&self, wall: (bool, bool), run: [i32; 2], storey: i32) -> Option<[i32; 2]> {
        // Windows look over the edge of a lower roof.
        let y = [
            self.floor(storey) + self.design.sill,
            self.floor(storey + 1),
        ];
        let layer = self.against(wall, run, y, [0, 1]);

        Neighbour::leaves(&self.neighbours, layer, if wall.0 { 2 } else { 0 })
    }

    /// The index of the room drawn as `key`.
    ///
    /// # Panics
    ///
    /// If the storey has no such room.
    #[must_use]
    pub fn room(&self, key: char, section: i32, storey: i32) -> u32 {
        let stairs = self.design.section.room(key).1 == RoomKind::Stair;

        self.places[&(key, section, if stairs { 0 } else { storey })]
    }

    /// The building-wide number of the flat at position `flat` on a landing; `None` for 0.
    #[must_use]
    pub fn flat(&self, flat: u8, section: i32, storey: i32) -> Option<u32> {
        let per_landing = self.design.section.legend.iter().map(|l| l.1).max()?;
        let landing = section * self.design.storeys + storey;
        let before = landing.cast_unsigned() * u32::from(per_landing);

        (flat > 0).then(|| before + u32::from(flat))
    }

    /// Who lives in the building-wide flat `flat`: different in every house, as flat numbers repeat
    /// from one house to the next and from one wing to the next.
    #[must_use]
    pub fn household(&self, flat: u32) -> u32 {
        noise::mix(noise::mix(self.spec.seed, 90), flat)
    }

    /// Create every room with its volumes, and the passages.
    fn add_rooms(&mut self) {
        for section in 0..self.spec.sections {
            for (key, flat, kind) in self.design.section.legend.clone() {
                let storeys = if kind == RoomKind::Stair {
                    1
                } else {
                    self.design.storeys
                };
                for storey in 0..storeys {
                    self.add_room(key, flat, kind, section, storey);
                }
            }
        }
    }

    /// Create one room, if the storey has it. Its volume includes doorways in the walls at its
    /// lower sides and ends behind the window panes.
    fn add_room(&mut self, key: char, flat: u8, kind: RoomKind, section: i32, storey: i32) {
        let is_stair = kind == RoomKind::Stair;
        let volumes = if is_stair {
            self.stair_volumes(key, section)
        } else {
            let y = [self.floor(storey), self.floor(storey + 1) - INNER];
            self.volumes(key, section, storey, y)
        };
        if volumes.is_empty() {
            return;
        }
        if kind == RoomKind::Passage {
            self.add_passage(&volumes);
            return;
        }
        if kind == RoomKind::Undercroft {
            self.add_undercroft(key, section);
            return;
        }
        if kind == RoomKind::Tunnel {
            self.add_tunnel(&volumes, storey);
            return;
        }

        let flat = self.flat(flat, section, storey);
        let private = matches!(kind, RoomKind::Living | RoomKind::Bedroom);
        let household = match flat.map(|flat| self.household(flat)) {
            Some(household) if private && self.design.shared_flats => {
                noise::mix(household, u32::from(key))
            }
            Some(household) => household,
            // Nobody's taste, but not the same in every house.
            None if kind.is_lit() => self.spec.seed,
            None => 0,
        };
        let place = (key, section, storey);
        self.places.insert(place, id(self.rooms.len()));
        self.rooms.push(Room {
            kind,
            flat,
            household,
            section,
            storey: (!is_stair).then_some(storey),
            volumes,
        });
    }

    /// The space over the cells drawn as `key` on a storey, between the heights `y`.
    fn volumes(&self, key: char, section: i32, storey: i32, y: [i32; 2]) -> Vec<IBox> {
        let [front, back] = self.design.insets(storey);
        let inside = [front + OUTER - 1, self.depth() - back - OUTER + 1];
        let start = self.section_start(section);
        let (_, kind) = self.design.section.room(key);
        let areas = &self.layout(section, storey).areas;
        let own = areas.iter().filter(|(k, ..)| *k == key);

        own.map(|(_, x, z)| {
            let z = [z[0].max(inside[0]), z[1].min(inside[1])];
            let mut x = [start + x[0], start + x[1]];
            if self.design.end_windows || kind == RoomKind::Corridor {
                x = [x[0].max(OUTER - 1), x[1].min(self.length() - OUTER + 1)];
            }

            IBox::new(x, y, z)
        })
        .collect()
    }

    /// The space of a stairwell: the well itself, and where it lies within the house the way in
    /// from the street.
    fn stair_volumes(&self, key: char, section: i32) -> Vec<IBox> {
        // With a tower above, there is no ceiling.
        let ceiling = if self.design.roof == Roof::Dome {
            0
        } else {
            INNER
        };
        let well = [0, self.floor(self.design.storeys) - ceiling];
        let mut volumes = self.volumes(key, section, 1, well);
        let [_, depth] = self.stairwell();
        for volume in &mut volumes {
            volume.min.z = volume.min.z.min(stairs::front(depth) - 1);
        }
        if depth[0] > 0 {
            let low = [0, self.floor(1) - INNER];
            let way = self.volumes(key, section, 0, low).into_iter();
            volumes.extend(way.filter_map(|v| {
                let mut way = v;
                way.max.z = depth[0];
                (!way.is_empty()).then_some(way)
            }));
        }

        volumes
    }

    /// What the ground floor of a section leaves open down to the street, `[x, z]`: the way to
    /// stairs within the house, and passages.
    #[must_use]
    pub fn ways_in(&self, section: i32) -> Vec<Rect> {
        let start = self.section_start(section);
        let well = self.design.has_stairs().then(|| self.stairwell());
        let inside = well.filter(|[_, depth]| depth[0] > 0);
        let way = inside.map(|[[from, to], depth]| Rect {
            min: [start + from + INNER, OUTER],
            max: [start + to, stairs::front(depth)],
        });
        let end = self.section_start(section + 1);
        let passages = self.passages.iter();
        let own = passages.filter(|p| (start..end).contains(&p.min.x));

        way.into_iter()
            .chain(own.map(|p| Rect {
                min: [p.min.x, p.min.z],
                max: [p.max.x, p.max.z],
            }))
            .collect()
    }

    /// Note an open passage from facade to facade.
    fn add_passage(&mut self, volumes: &[IBox]) {
        let depth = self.depth();
        let is_closed = self.is_closed();
        self.passages.extend(volumes.iter().map(|v| {
            let first = v.min.x == 0 && !is_closed;
            let from = v.min.x + if first { OUTER } else { INNER };
            IBox::new([from, v.max.x], [0, v.max.y], [0, depth])
        }));
    }

    /// Note the part of a tunnel on `storey` that lies in `volumes`. It reaches down to the street, or to
    /// that part on the storey below, and stays clear of the walls beside it. On the street, it has a road
    /// of asphalt.
    fn add_tunnel(&mut self, volumes: &[IBox], storey: i32) {
        let bottom = if storey == 0 {
            0
        } else {
            self.floor(storey) - INNER
        };
        let depth = self.depth();
        let tubes = volumes.iter().map(|v| {
            let front = v.min.z + if v.min.z < OUTER { 1 } else { INNER };
            let back = v.max.z.min(depth - OUTER);
            IBox::new([v.min.x, v.max.x], [bottom, v.max.y], [front, back])
        });
        let tubes: Vec<IBox> = tubes.collect();
        if storey == 0 {
            for tube in &tubes {
                let road = IBox::new([tube.min.x, tube.max.x], [0, 1], [tube.min.z, tube.max.z]);
                self.add(Material::Roof, road, 0);
            }
        }

        self.passages.extend(tubes);
    }

    /// Note the open space drawn as `key` on the ground floor, beside the walls that stand there.
    fn add_undercroft(&mut self, key: char, section: i32) {
        let y = [0, self.floor(1) - INNER];
        let start = self.section_start(section);
        let layout = self.layout(section, 0);
        let own = layout.areas.iter().filter(|(k, ..)| *k == key);
        let spaces = own.map(|&(_, x, z)| {
            let mut walls = layout.partitions.iter().filter(|w| w.across);
            let has_wall = walls.any(|w| w.line == x[0] && w.span[0] < z[1] && w.span[1] > z[0]);
            let from = x[0] + if has_wall { INNER } else { 0 };

            IBox::new([start + from, start + x[1]], y, z)
        });

        let spaces: Vec<_> = spaces.collect();
        self.passages.extend(spaces);
    }

    /// Where the stairwell lies within a section, see [`Design::stairwell`].
    #[must_use]
    pub fn stairwell(&self) -> [[i32; 2]; 2] {
        self.design.stairwell()
    }
}
