//! The building types: their dimensions, flat layouts and facade rules, with a note on where the
//! numbers come from.

use crate::bend::Bend;
use crate::noise;
use crate::paint::palette::{Ramp, WALLS};
use crate::plan::{self, RoomKind, SectionPlan};
use crate::solids::Material;
use crate::solids::add_ons::AddOns;
use crate::spec::{Kind, Spec};
use crate::units::{IBox, PER_METRE, float, id};
use crate::wing::Wing;

mod asia;
mod gdr;
mod hanoi;
mod hong_kong;
mod khrushchyovka;
mod kyiv;
mod layouts;
mod mark_one;
mod regional;
mod schlange;
mod soviet;
mod tongzilou;
mod ulaanbaatar;

/// What covers the outer walls.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Cladding {
    /// Concrete panels with sealed joints, gritty or whitewashed.
    Panels,
    /// Panels covered with small ceramic tiles.
    Tiles,
    /// Smooth plaster, with deep joints as of large stones on the lowest storeys.
    Stucco,
    /// Bare brickwork.
    Brick,
    /// Squared blocks of tuff.
    Tuff,
    /// Concrete cast in place, under a sprayed coat without joints.
    Cast,
    /// Large glazed tiles as from Meissen, above and between dressed stone.
    Ceramic,
}

/// What hangs on the facade where the plan asks for balconies.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Balcony {
    /// A slab with a railing or a closed front.
    Open,
    /// Stacked between walls as high as the storey.
    Loggia,
    /// One along neighbouring rooms of a flat, between walls as high as the storey, with a front of
    /// this material.
    Shared(Material),
}

/// How the top of the facade ends.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Roof {
    /// The roof slab sticks out.
    Eaves,
    /// The outer walls go on for so many units above the roof.
    Parapet(i32),
    /// Stepped mouldings and a low wall.
    Cornice,
    /// Stepped mouldings under a pitched roof of sheet metal, with slopes to all sides.
    Hip,
    /// A flat roof behind a balustrade, with a round tower under a dome in its middle.
    Dome,
}

impl Roof {
    /// How far the outer walls go on above the storeys, in units.
    #[must_use]
    pub const fn wall(self) -> i32 {
        match self {
            Self::Parapet(height) => height,
            Self::Eaves | Self::Cornice | Self::Hip | Self::Dome => 0,
        }
    }
}

/// The line a building follows.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Shape {
    /// A straight block.
    Straight,
    /// A closed circle around a yard on the entrance side.
    Ring,
    /// Gentle turns to alternating sides.
    Wave,
}

/// Storeys with a layout of their own, whose facades may lie further in than those below, so that the
/// roof before them is a terrace.
#[derive(Clone, Debug)]
pub struct Level {
    /// The lowest storey it applies to. It goes on up to the next level, or to the roof.
    pub from: i32,
    /// The layout, with the columns of [`Design::section`] but rows of its own. Its letters are in the legend
    /// of that one.
    pub plan: SectionPlan,
    /// How far its facade on the entrance side lies behind that of [`Design::section`]. That on the far side
    /// lies as far in as the plan leaves.
    pub inset: i32,
}

/// The rules of one building type. Lengths are in units (see [`crate::units`]).
#[derive(Clone, Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "they are traits of a type that do not depend on each other"
)]
pub struct Design {
    /// The layout of every storey, except where `ground` applies.
    pub section: SectionPlan,
    /// Another layout for the ground floor, on the same grid. Where it is open on all sides, its floor
    /// is concrete at the height of the plinth, which must then be a single step.
    pub ground: Option<SectionPlan>,
    /// It applies to every so many sections.
    pub ground_every: i32,
    /// Storeys from some height on with layouts of their own, from the lowest one up. Further up, facades
    /// lie no further out than below. None of them is the ground floor, and there are no galleries.
    pub levels: Vec<Level>,
    /// Number of storeys.
    pub storeys: i32,
    /// Floor to floor. A multiple of 4, so both flights of a storey have whole steps.
    pub storey_height: i32,
    /// Ground floor level above the street. Even.
    pub plinth: i32,
    /// How high the street doors lie above the ground, at the top of steps outside. Even.
    pub porch: i32,
    /// Windows in the walls at both ends, too.
    pub end_windows: bool,
    /// Playgrounds on the entrance side.
    pub playgrounds: bool,
    /// Window sill above the floor.
    pub sill: i32,
    /// Window and balcony door head above the floor.
    pub head: i32,
    /// What balconies are.
    pub balcony: Balcony,
    /// How far balconies stick out.
    pub balcony_depth: i32,
    /// The lowest storey with balconies, counted from 0.
    pub balconies_from: i32,
    /// The share of balconies that tenants have glazed, 0 to 1.
    pub glazed: f32,
    /// What tenants have added to their windows, and how many of them.
    pub add_ons: AddOns,
    /// The share of households on the far side of a corridor that keep a stove there, and of those that
    /// keep a cupboard, 0 to 1. Only where it is wide enough.
    pub corridor_things: f32,
    /// Width of the open galleries along the entrance side that lead to the flats, if there are
    /// any. The stairs then start at the facade.
    ///
    /// A block beside the gallery of another one can have one that is 0 wide: its doors lead to that.
    pub gallery: Option<i32>,
    /// How far the galleries go on before the first section and after the last one, to reach those of
    /// another block.
    pub gallery_beyond: [i32; 2],
    /// Whether what goes on there leads around the first and the second end, as far as the back of the
    /// block. Such galleries have no posts.
    pub gallery_ends: [bool; 2],
    /// Steps are less deep, and so are the half landings, for a block that is not deep enough for others.
    pub steep_stairs: bool,
    /// How far the stairwells stand out of the facade. Even, and more than the wall is thick, or 0.
    pub stair_bay: i32,
    /// What covers the outer walls.
    pub cladding: Cladding,
    /// The colours they come in.
    pub walls: &'static [Ramp],
    /// How the top of the facade ends.
    pub roof: Roof,
    /// Frames around windows and a ledge above the lowest storeys.
    pub mouldings: bool,
    /// Every room is the home of another household.
    pub shared_flats: bool,
    /// The line the building follows.
    pub shape: Shape,
    /// More blocks that stand at right angles to this one, or beside it. Only next to a straight one.
    pub wings: Vec<Wing>,
}

impl Design {
    /// The design for `spec`.
    #[must_use]
    pub fn of(spec: Spec) -> Self {
        match spec.kind {
            Kind::Kt => kyiv::kt(spec.seed),
            Kind::Khrushchivka => kyiv::khrushchivka(),
            Kind::Khrushchyovka => khrushchyovka::design(),
            Kind::Brezhnevka => soviet::brezhnevka(),
            Kind::Stalinka => soviet::stalinka(spec.seed),
            Kind::Kommunalka => soviet::kommunalka(spec.seed),
            Kind::P44 => soviet::p44(),
            Kind::RingHouse => soviet::ring_house(),
            Kind::Wbs70 => gdr::wbs70(spec.seed),
            Kind::P2 => gdr::p2(),
            Kind::Qp64 => gdr::qp64(),
            Kind::FrankfurterTor => gdr::frankfurter_tor(),
            Kind::Falowiec => regional::falowiec(),
            Kind::Series119 => regional::series119(),
            Kind::TuffHouse => regional::tuff_house(spec.seed),
            Kind::Series111 => regional::series111(),
            Kind::Danchi => asia::danchi(),
            Kind::BeijingType2 => asia::beijing_type2(),
            Kind::Tongzilou => tongzilou::beijing(),
            Kind::ChangshaDormitory => tongzilou::changsha(),
            Kind::HdbSlab => asia::hdb_slab(spec.seed),
            Kind::Ugsarmal => ulaanbaatar::ugsarmal(),
            Kind::KhuTapThe => hanoi::khu_tap_the(),
            Kind::TwinTower => hong_kong::twin_tower(),
            Kind::MarkOne => mark_one::design(spec.seed),
            Kind::Schlangenbader => schlange::design(),
        }
    }

    /// A panel block with `section`, to be adjusted by the types.
    fn block(section: SectionPlan, storeys: i32) -> Self {
        Self {
            section,
            ground: None,
            ground_every: 1,
            levels: Vec::new(),
            storeys,
            storey_height: cm(275),
            plinth: cm(88),
            porch: 0,
            end_windows: false,
            playgrounds: false,
            sill: cm(88),
            head: cm(225),
            balcony: Balcony::Open,
            balcony_depth: cm(88),
            balconies_from: 1,
            glazed: 0.0,
            add_ons: AddOns::NONE,
            corridor_things: 0.0,
            gallery: None,
            gallery_beyond: [0; 2],
            gallery_ends: [false; 2],
            steep_stairs: false,
            stair_bay: 0,
            cladding: Cladding::Panels,
            walls: &WALLS,
            roof: Roof::Eaves,
            mouldings: false,
            shared_flats: false,
            shape: Shape::Straight,
            wings: Vec::new(),
        }
    }

    /// The same house on pillars: of the ground floor, only stairs and lifts are left.
    fn on_pillars(mut self) -> Self {
        /// Stands for what is open in the drawing.
        const OPEN: char = '_';
        self.section.legend.push((OPEN, 0, RoomKind::Undercroft));
        let ground = layouts::redrawn(&self.section, |_, _, key| {
            let is_shared = self.section.room(key).0 == 0;
            if is_shared { key } else { OPEN }
        });

        Self {
            ground: Some(ground),
            ground_every: 1,
            ..self
        }
    }

    /// The depths at which a gallery ends beyond the first and the second end of the block: the facade, or
    /// the back if it goes around.
    #[must_use]
    pub fn gallery_backs(&self) -> [i32; 2] {
        self.gallery_ends
            .map(|goes_around| if goes_around { self.section.depth() } else { 0 })
    }

    /// Whether the house stands on pillars, with a ground floor one can walk through.
    #[must_use]
    pub fn is_on_pillars(&self) -> bool {
        self.ground
            .as_ref()
            .is_some_and(|plan| plan.has(RoomKind::Undercroft))
    }

    /// Whether the ground floor of `section` has the layout [`Self::ground`].
    #[must_use]
    pub const fn has_own_ground(&self, section: i32) -> bool {
        self.ground.is_some() && section % self.ground_every == self.ground_every / 2
    }

    /// The layout of a storey.
    #[must_use]
    pub fn plan(&self, section: i32, storey: i32) -> &SectionPlan {
        let ground = self.ground.as_ref();
        let level = self.level(storey).map(|(_, level)| &level.plan);
        ground
            .filter(|_| storey == 0 && self.has_own_ground(section))
            .or(level)
            .unwrap_or(&self.section)
    }

    /// The level `storey` belongs to, with its number, if it belongs to one.
    #[must_use]
    pub fn level(&self, storey: i32) -> Option<(usize, &Level)> {
        let below = self.levels.iter().take_while(|level| level.from <= storey);

        below.enumerate().last()
    }

    /// The lowest storey of the first level; the number of storeys if there are none.
    #[must_use]
    pub fn first_level(&self) -> i32 {
        self.levels.first().map_or(self.storeys, |level| level.from)
    }

    /// How far the facades of `storey` lie behind those of the ground floor: on the entrance side and on the
    /// far side.
    #[must_use]
    pub fn insets(&self, storey: i32) -> [i32; 2] {
        self.level(storey).map_or([0; 2], |(_, level)| {
            let back = self.section.depth() - level.inset - level.plan.depth();
            [level.inset, back]
        })
    }

    /// The storeys in steps whose facades lie equally far in: the lowest storey of each, and how far in they
    /// lie on both sides. Without levels, there is one.
    #[must_use]
    pub fn steps(&self) -> Vec<(i32, [i32; 2])> {
        let mut steps: Vec<(i32, [i32; 2])> = Vec::new();
        for storey in 0..self.storeys {
            let insets = self.insets(storey);
            if steps.last().is_none_or(|(_, below)| *below != insets) {
                steps.push((storey, insets));
            }
        }

        steps
    }

    /// Whether `storey` steps back from the one below on the `far` side, so that one walks out on its roof.
    #[must_use]
    pub fn has_terrace(&self, storey: i32, far: bool) -> bool {
        let side = usize::from(far);

        storey > 0 && self.insets(storey)[side] > self.insets(storey - 1)[side]
    }

    /// Where the outer walls start, which is where panels meet: on the ground floor slab, below its
    /// floor level.
    #[must_use]
    pub const fn wall_base(&self) -> i32 {
        self.plinth - plan::INNER
    }

    /// Whether there is a stairwell in every section. A wing may have none where its galleries lead to
    /// those of another block.
    #[must_use]
    pub fn has_stairs(&self) -> bool {
        let mut legend = self.section.legend.iter();

        legend.any(|(.., kind)| *kind == RoomKind::Stair)
    }

    /// Where the stairwell lies within a section, `[x, z]` from grid line to grid line. If it stands
    /// out, its depth starts below 0.
    ///
    /// # Panics
    ///
    /// If it [has none](Self::has_stairs).
    #[must_use]
    pub fn stairwell(&self) -> [[i32; 2]; 2] {
        let [x, [front, back]] = plan::stairwell(&self.section);

        [x, [front - self.stair_bay, back]]
    }

    /// What the panels of the house with that `seed` are painted with: one of [`walls`](Self::walls).
    #[must_use]
    pub fn wall_paint(&self, seed: u32) -> &'static Ramp {
        &self.walls[noise::mix(seed, 30) as usize % self.walls.len()]
    }

    /// The box around the ground that `sections` sections and all wings stand on, a unit high.
    #[must_use]
    pub fn outline(&self, sections: i32) -> IBox {
        let ground = |design: &Self, sections| {
            let length = design.section.length() * sections;
            IBox::new([0, length], [0, 1], [0, design.section.depth()])
        };
        let wings = self.wings.iter();
        let wings = wings.map(|w| w.place.outwards(&ground(&w.design, w.sections)));

        wings.fold(ground(self, sections), |a, b| a.union(&b))
    }

    /// Place `sections` sections in the world, with the middle of the house at its origin.
    #[must_use]
    pub fn bend(&self, sections: i32) -> Bend {
        let length = self.section.length();
        let depth = self.section.depth();
        let whole = length * sections;
        match self.shape {
            Shape::Straight => {
                let mut bend = Bend::straight(whole, depth);
                if !self.wings.is_empty() {
                    bend.centre_on(self.outline(sections).corners());
                }
                bend
            }
            Shape::Ring => {
                let lines = self.section.bends.iter();
                let count = id(lines.len()).cast_signed() * sections;
                let angle = -std::f32::consts::TAU / float(count);
                let turns = joints(&self.section, sections).map(|(x, _)| (x, angle));

                Bend::chain(&turns.chain([(whole, angle)]).collect::<Vec<_>>(), depth)
            }
            Shape::Wave => {
                /// Turn at each joint, in radians.
                const TURN: f32 = 0.052;
                let turns = joints(&self.section, sections).map(|(x, section)| {
                    let left = matches!(section % 4, 0 | 3);
                    let angle = if left { TURN } else { -TURN };
                    (x, if x == 0 { 0.0 } else { angle })
                });

                Bend::chain(&turns.chain([(whole, 0.0)]).collect::<Vec<_>>(), depth)
            }
        }
    }
}

/// Every place where a building of `sections` sections may turn, with its section.
fn joints(plan: &SectionPlan, sections: i32) -> impl Iterator<Item = (i32, i32)> + '_ {
    let length = plan.length();

    (0..sections).flat_map(move |s| plan.bends.iter().map(move |x| (s * length + x, s)))
}

/// `n` centimetres in units, rounded to the voxel grid.
const fn cm(n: i32) -> i32 {
    (n * PER_METRE + 100) / 200 * 2
}

/// One of `options`, by the building's seed.
fn choice(seed: u32, options: &[i32]) -> i32 {
    noise::pick(noise::mix(seed, 70), options)
}
