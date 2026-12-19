//! An endless city: square blocks between roads, each laid out from its own place and the seed.
//!
//! ```mermaid
//! flowchart LR
//!   place[seed, x, z] --> district[district: which types]
//!   place --> block[block: type, rows or a court]
//!   district --> block
//!   block --> lots[lots: spec, middle, turn]
//!   line[grid line] --> road[road: how wide]
//!   road --> block
//! ```
//!
//! No block asks for another one, so they come out the same in whatever order they are needed.
//! What both sides of a road have to agree on depends on its grid line alone.
//!
//! The plan is made up. What it takes from real ones: rows of equal slabs that all face the same
//! way, courts of low houses with the entrances inside, taller houses standing further apart, and
//! types only next to others of their region.

use glam::{IVec3, Mat4, Vec2, Vec3, Vec4};

use crate::building::Building;
use crate::catalog::{Design, Shape};
use crate::noise;
use crate::solids::playground;
use crate::spec::{Kind, Spec, Wear};
use crate::units::{IBox, float, id, metres};

/// From the middle of a road to that of the next, in metres.
pub const BLOCK: f32 = 250.0;

/// How far the service road reaches from the facade, in metres. Lanterns stand just beyond.
pub const LANE: f32 = 12.0;

/// Blocks per district, each way. Avenues run between districts.
const DISTRICT: i32 = 4;

/// What types stand together.
const REGIONS: [&[Kind]; 12] = [
    &[Kind::Kt, Kind::Khrushchivka],
    &[Kind::Khrushchyovka, Kind::Brezhnevka, Kind::P44],
    &[Kind::Stalinka, Kind::Kommunalka, Kind::Khrushchyovka],
    &[Kind::Wbs70, Kind::P2, Kind::Qp64],
    &[Kind::Falowiec, Kind::Series119],
    &[Kind::TuffHouse, Kind::Series111],
    &[Kind::Danchi],
    &[Kind::BeijingType2, Kind::Tongzilou, Kind::ChangshaDormitory],
    &[Kind::HdbSlab],
    &[Kind::Ugsarmal],
    &[Kind::KhuTapThe],
    &[Kind::MarkOne, Kind::TwinTower],
];

/// Different buildings of one type and length. Few enough that all of them fit into memory: a walk
/// of any length never needs more.
const VARIANTS: u32 = 3;

/// Places are whole multiples of this, in metres: the texels of the ground.
const GRID: f32 = 0.125;

/// Land that belongs to a building, in metres: at its ends, behind it, and in front of it without
/// and with a playground.
pub const SIDE: f32 = 3.0;
/// See [`SIDE`].
pub const BACK: f32 = 3.5;
/// See [`SIDE`]. In front, lanterns stand just beyond the service road.
const FRONT: f32 = LANE + 1.5;
/// See [`SIDE`].
const FRONT_PLAYGROUND: f32 = 24.0;

/// A road along a grid line, whose middle is the line itself.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Road {
    /// Half the width of its roadway, in metres.
    pub lane: f32,
    /// Width of the pavement on each side, in metres.
    pub pavement: f32,
}

impl Road {
    /// The road along grid line number `line`. Block `b` lies between lines `b` and `b + 1`.
    #[must_use]
    pub const fn at(line: i32) -> Self {
        if line.rem_euclid(DISTRICT) == 0 {
            Self {
                lane: 8.0,
                pavement: 4.0,
            }
        } else {
            Self {
                lane: 4.5,
                pavement: 3.0,
            }
        }
    }

    /// From its middle to where the block begins, in metres.
    #[must_use]
    pub const fn half(self) -> f32 {
        self.lane + self.pavement
    }
}

/// The land a building takes up, in metres around its middle and before it is turned: the corners
/// with the lowest and highest coordinates.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Plot {
    /// The corner on the entrance side.
    pub low: Vec2,
    /// The opposite one.
    pub high: Vec2,
    /// How much of it lies in front of the facade.
    pub front: f32,
}

impl Plot {
    /// That of the building of `spec`.
    #[must_use]
    pub fn of(spec: Spec) -> Self {
        let spec = spec.valid();
        let design = Design::of(spec);
        let IBox { min, max } = design.outline(spec.sections);
        let bend = design.bend(spec.sections);
        let front = if design.playgrounds {
            FRONT_PLAYGROUND
        } else {
            FRONT
        };
        let reach = [
            float(min.z) - front * metres(1).recip(),
            float(max.z) + BACK * metres(1).recip(),
        ];
        let lines = [min.x, max.x].into_iter().chain(bend.kinks());
        let corners = lines.flat_map(|x| reach.map(|z| bend.to_world(Vec3::new(float(x), 0.0, z))));
        let (low, high) = corners.fold((Vec2::MAX, Vec2::MIN), |(low, high), p| {
            let p = Vec2::new(p.x, p.z);
            (low.min(p), high.max(p))
        });
        // The ends of a ring meet.
        let side = if design.shape == Shape::Ring {
            Vec2::ZERO
        } else {
            let length = design.section.length();
            let overhang = if design.playgrounds {
                playground::overhang(length, spec.sections)
            } else {
                0
            };
            Vec2::X * metres(overhang).max(SIDE)
        };

        Self {
            low: low - side,
            high: high + side,
            front,
        }
    }

    /// Its size, along and across the building.
    #[must_use]
    pub fn size(self) -> Vec2 {
        self.high - self.low
    }
}

/// A building and where it stands.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Lot {
    /// What stands there.
    pub spec: Spec,
    /// Where its middle is, in metres from the block's lowest corner.
    pub middle: Vec2,
    /// How often it is turned by a quarter, see [`turned`].
    pub turn: u8,
    /// How far its service road goes on beyond both ends of the plot, in metres.
    pub lanes: [f32; 2],
}

impl Lot {
    /// From the building's world space to the block.
    #[must_use]
    pub fn place(&self) -> Mat4 {
        placed(self.middle, self.turn)
    }

    /// The land it takes up: the corners with the lowest and highest coordinates within the block.
    #[must_use]
    pub fn land(&self) -> [Vec2; 2] {
        let plot = Plot::of(self.spec);
        let [a, b] = [plot.low, plot.high].map(|p| self.middle + turned(p, self.turn));

        [a.min(b), a.max(b)]
    }

    /// Generate the building, turned but with its middle at the origin.
    #[must_use]
    pub fn building(&self) -> Building {
        let mut building = Building::generate(self.spec);
        building.turn(self.turn);

        building
    }
}

/// Turns by `quarters` around the origin, then moves that to `middle`.
#[must_use]
pub fn placed(middle: Vec2, quarters: u8) -> Mat4 {
    let [x, z] = [Vec2::X, Vec2::Y].map(|axis| turned(axis, quarters));

    Mat4::from_cols(
        Vec4::new(x.x, 0.0, x.y, 0.0),
        Vec4::Y,
        Vec4::new(z.x, 0.0, z.y, 0.0),
        Vec4::new(middle.x, 0.0, middle.y, 1.0),
    )
}

/// `p` turned around the origin by `quarters` of a circle.
#[must_use]
pub fn turned(p: Vec2, quarters: u8) -> Vec2 {
    (0..quarters % 4).fold(p, |p, _| p.perp())
}

/// A lot somewhere in the city.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Address {
    /// The block.
    pub block: [i32; 2],
    /// Index into what [`City::block`] returns.
    pub lot: usize,
}

/// A whole city.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct City {
    /// Determines all of it.
    pub seed: u32,
}

impl City {
    /// What stands on a block; nothing in a park.
    #[must_use]
    pub fn block(self, block: [i32; 2]) -> Vec<Lot> {
        let seed = self.hash(1, block);
        if noise::chance(noise::mix(seed, 1), 0.07) {
            return Vec::new();
        }

        arrange(self.kind(block, seed), seed, Area::of(block))
    }

    /// The first building of `kind` on the way out from the middle of the city, or any if there is
    /// none for many blocks.
    #[must_use]
    pub fn find(self, kind: Kind) -> Option<Address> {
        /// How many blocks away to look.
        const FAR: i32 = 24;
        let mut any = None;
        for block in (0..FAR).flat_map(ring) {
            for (lot, found) in self.block(block).iter().enumerate() {
                let address = Address { block, lot };
                if found.spec.kind == kind {
                    return Some(address);
                }
                any = any.or(Some(address));
            }
        }

        any
    }

    /// The number of the house at `address`, from 1 up. It tells equal houses apart, whose lamps would go
    /// on and off together otherwise.
    #[must_use]
    pub fn number(self, address: Address) -> i32 {
        /// As few as a shader can count.
        const MOST: u32 = 4096;
        let Address { block, lot } = address;

        (noise::mix(self.hash(3, block), id(lot)) % MOST).cast_signed() + 1
    }

    /// Whether the house at `address` is one of the few that are dark but for one window, see
    /// [`crate::lamps::lone_window`].
    #[must_use]
    pub fn is_quiet(self, address: Address) -> bool {
        let Address { block, lot } = address;

        noise::chance(noise::mix(self.hash(4, block), id(lot)), 0.005)
    }

    /// The type that stands on a block.
    fn kind(self, block: [i32; 2], seed: u32) -> Kind {
        let district = block.map(|b| b.div_euclid(DISTRICT));
        let region = noise::pick(self.hash(2, district), &REGIONS);
        let rare = noise::chance(noise::mix(seed, 2), 0.06);
        match region[0] {
            Kind::Khrushchyovka if rare => Kind::RingHouse,
            Kind::Wbs70 if rare => Kind::FrankfurterTor,
            _ => noise::pick(noise::mix(seed, 3), region),
        }
    }

    /// A number for a place, different for every `purpose`.
    const fn hash(self, purpose: u32, [x, z]: [i32; 2]) -> u32 {
        noise::at(noise::mix(self.seed, purpose), IVec3::new(x, 0, z))
    }
}

/// All blocks `distance` blocks away from that at the origin.
fn ring(distance: i32) -> impl Iterator<Item = [i32; 2]> {
    let range = -distance..=distance;
    let all = range
        .clone()
        .flat_map(move |z| range.clone().map(move |x| [x, z]));

    all.filter(move |b| b[0].abs().max(b[1].abs()) == distance)
}

/// Where one can build on a block: its corners with the lowest and highest coordinates.
#[derive(Copy, Clone, Debug)]
struct Area {
    /// The middle.
    middle: Vec2,
    /// The size.
    size: Vec2,
    /// The width of the pavement around it, where that is widest.
    pavement: f32,
}

impl Area {
    /// That of a block: all between its roads.
    fn of(block: [i32; 2]) -> Self {
        let low = block.map(|b| Road::at(b).half());
        let high = block.map(|b| BLOCK - Road::at(b + 1).half());
        let [low, high] = [low, high].map(Vec2::from);
        let roads = block.into_iter().flat_map(|b| [b, b + 1]);

        Self {
            middle: (low + high) * 0.5,
            size: high - low,
            pavement: roads.map(|l| Road::at(l).pavement).fold(0.0, f32::max),
        }
    }

    /// Its size as buildings see it that are turned by `turn` quarters.
    fn size(&self, turn: u8) -> Vec2 {
        turned(self.size, turn).abs()
    }

    /// The lot for `spec` with its middle at `at`, counted from the middle of the area and before
    /// everything is turned by `turn`.
    fn lot(&self, spec: Spec, at: Vec2, turn: u8, lanes: [f32; 2]) -> Lot {
        let middle = self.middle + turned(at, turn);

        Lot {
            spec,
            middle: (middle / GRID).round() * GRID,
            turn,
            lanes,
        }
    }
}

/// Fill a block with buildings of `kind`.
fn arrange(kind: Kind, seed: u32, area: Area) -> Vec<Lot> {
    let turn = (noise::mix(seed, 4) % 4) as u8;
    let design = Design::of(Spec::usual(kind, 0));
    let is_low = design.storeys < 7 && !design.playgrounds && design.shape == Shape::Straight;
    let is_single = matches!(kind, Kind::RingHouse | Kind::FrankfurterTor);
    if is_low && !is_single && noise::chance(noise::mix(seed, 5), 0.4) {
        court(kind, seed, &area)
    } else {
        rows(kind, seed, &area, turn)
    }
}

/// One of the few buildings there are of `kind`, as long as possible but at most `length` metres
/// with its plot. `None` if none fits.
fn choose(kind: Kind, seed: u32, length: f32) -> Option<Spec> {
    let variant = noise::mix(seed, 6) % VARIANTS;
    let looks = noise::mix(noise::mix(variant, 7), kind as u32);
    let usual = Spec {
        seed: looks % 199 + 1,
        wear: if variant == 0 {
            Wear::Neglected
        } else {
            Wear::Worn
        },
        ..Spec::usual(kind, 0)
    };
    let most = usual.sections + i32::from(noise::chance(noise::mix(seed, 8), 0.5));
    let all = (1..=most).rev().map(|sections| Spec { sections, ..usual });

    all.map(Spec::valid)
        .find(|spec| Plot::of(*spec).size().x <= length)
}

/// Rows of equal buildings that all face the same way, `turn` quarters from the first.
fn rows(kind: Kind, seed: u32, area: &Area, turn: u8) -> Vec<Lot> {
    /// Free space between the plots in a row, in metres.
    const BETWEEN: f32 = 8.0;
    let size = area.size(turn);
    let Some(spec) = choose(kind, seed, size.x) else {
        return Vec::new();
    };

    let plot = Plot::of(spec);
    let own = plot.size();
    // A pair of towers is enough.
    let most = if kind == Kind::FrankfurterTor {
        2.0
    } else {
        9.0
    };
    let per_row = ((size.x + BETWEEN) / (own.x + BETWEEN)).floor().min(most);
    let count = if matches!(kind, Kind::FrankfurterTor | Kind::RingHouse) {
        1.0
    } else {
        ((size.y - own.y) / pitch(spec, own.y)).floor().max(0.0) + 1.0
    };
    if own.y > size.y {
        return Vec::new();
    }

    let between = (size.x - per_row * own.x) / per_row;
    let spare = (size.y - count * own.y) / count;
    let step = own + Vec2::new(between, spare);
    let mut lots = Vec::new();
    for row in steps(count) {
        for number in steps(per_row) {
            let corner = Vec2::new(number, row) * step + Vec2::new(between, spare) * 0.5;
            let lane = |is_last: bool| between * 0.5 + if is_last { area.pavement } else { 0.0 };
            let lanes = [lane(number < 0.5), lane(number > per_row - 1.5)];
            lots.push(
                area.lot(
                    choose(kind, noise::mix(seed, id(lots.len())), own.x)
                        .filter(|other| other.sections == spec.sections)
                        .unwrap_or(spec),
                    corner - size * 0.5 - plot.low,
                    turn,
                    lanes,
                ),
            );
        }
    }

    lots
}

/// The numbers from 0 to just below `count`, a small whole number.
fn steps(count: f32) -> impl Iterator<Item = f32> {
    (0_u8..).map(f32::from).take_while(move |n| *n < count)
}

/// From one row to the next, in metres: at least the plot's size, and far enough for the sun to
/// get to the lower storeys.
fn pitch(spec: Spec, plot: f32) -> f32 {
    /// Free space between facades for every metre of height.
    const SUN: f32 = 1.3;
    let design = Design::of(spec);
    let height = design.storeys * design.storey_height;

    let depth = design.outline(spec.sections).size().z;

    plot.max(metres(depth) + SUN * metres(height))
}

/// Four houses around a court, with their entrances inside.
fn court(kind: Kind, seed: u32, area: &Area) -> Vec<Lot> {
    let mut lots = Vec::new();
    let depth = Plot::of(Spec::usual(kind, 0)).size().y;
    for turn in 0..4 {
        // Two take the corners, the others fit in between.
        let size = area.size(turn);
        let has_corners = turn % 2 == 0;
        let length = size.x - if has_corners { 0.0 } else { 2.0 * depth };
        let Some(spec) = longest(kind, noise::mix(seed, u32::from(turn)), length) else {
            continue;
        };

        let plot = Plot::of(spec);
        let at = Vec2::new(0.0, size.y * 0.5 - plot.high.y);
        let spare = (length - plot.size().x) * 0.5;
        // On to the road, or to the service road of the next house.
        let more = if has_corners {
            area.pavement
        } else {
            FRONT - LANE
        };
        lots.push(area.lot(spec, at, turn, [spare + more; 2]));
    }

    lots
}

/// The same as [`choose`], but of any number of sections that fits.
fn longest(kind: Kind, seed: u32, length: f32) -> Option<Spec> {
    let usual = choose(kind, seed, length)?;
    let all = kind
        .sections()
        .rev()
        .map(|sections| Spec { sections, ..usual });

    all.into_iter()
        .find(|spec| Plot::of(*spec).size().x <= length)
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, HashMap};

    use super::*;

    /// Some blocks on both sides of the origin and one far off.
    fn blocks() -> Vec<[i32; 2]> {
        let mut blocks: Vec<_> = (0..9).flat_map(ring).collect();
        blocks.push([400_000, -400_001]);

        blocks
    }

    /// Every type on an ordinary block and on one between two avenues, in several ways.
    fn arranged() -> impl Iterator<Item = (Area, Vec<Lot>)> {
        let areas = [[1, 2], [0, 3]].map(Area::of);
        let ways = Kind::ALL
            .into_iter()
            .flat_map(|k| (0..12).map(move |s| (k, s)));

        ways.flat_map(move |(kind, seed)| areas.map(|area| (area, arrange(kind, seed, area))))
    }

    #[test]
    fn few_houses_are_quiet() {
        let city = City { seed: 1 };
        let houses = (0..20).flat_map(ring).flat_map(|block| {
            let lots = 0..city.block(block).len();
            lots.map(move |lot| Address { block, lot })
        });
        let houses: Vec<_> = houses.collect();
        let quiet = houses.iter().filter(|a| city.is_quiet(**a)).count();

        assert!(quiet > 0 && quiet * 100 < houses.len(), "{quiet}");
        // Their numbers are told apart from those of all others.
        let is_usual = |a: &Address| city.number(*a) < crate::lamps::QUIET;
        assert!(houses.iter().all(is_usual));
    }

    #[test]
    fn a_block_is_the_same_in_any_order() {
        let city = City { seed: 5 };
        let first: BTreeMap<_, _> = blocks().into_iter().map(|b| (b, city.block(b))).collect();
        for block in blocks().into_iter().rev() {
            assert_eq!(first[&block], city.block(block), "{block:?}");
        }

        let other = City { seed: 6 };
        assert!(blocks().into_iter().any(|b| first[&b] != other.block(b)));
    }

    #[test]
    fn plots_do_not_overlap_each_other_or_roads() {
        for (area, lots) in arranged() {
            assert!(!lots.is_empty(), "{area:?}");
            let lands: Vec<_> = lots.iter().map(Lot::land).collect();
            let half = area.size * 0.5 + GRID;
            for (i, [low, high]) in lands.iter().enumerate() {
                let is_inside = low.cmpge(area.middle - half) & high.cmple(area.middle + half);
                assert!(is_inside.all(), "{:?} on {area:?}", lots[i]);
                for [a, b] in &lands[..i] {
                    let common = high.min(*b) - low.max(*a);
                    assert!(common.min_element() <= GRID, "{:?}: {common}", lots[i]);
                }
            }
        }
    }

    #[test]
    fn buildings_stay_on_their_plots() {
        let mut lots: HashMap<(Kind, i32), Lot> = HashMap::new();
        for lot in arranged().flat_map(|(_, lots)| lots) {
            lots.entry((lot.spec.kind, lot.spec.sections))
                .or_insert(lot);
        }

        for lot in lots.values() {
            let building = lot.building();
            let [low, high] = lot.land().map(|p| p - lot.middle);
            let corners = building.blocks().flat_map(|(_, block)| {
                let corners = block.solids.iter().flat_map(|s| s.bounds.corners());
                corners.map(|corner| block.bend.to_world(corner))
            });
            for p in corners {
                let p = Vec2::new(p.x, p.z);
                assert!((p.cmpge(low) & p.cmple(high)).all(), "{lot:?}: {p}");
            }
        }
    }

    #[test]
    fn there_are_few_different_buildings() {
        let city = City { seed: 5 };
        let mut specs: Vec<Spec> = Vec::new();
        for lot in blocks().into_iter().flat_map(|b| city.block(b)) {
            if !specs.contains(&lot.spec) {
                specs.push(lot.spec);
            }
        }

        assert!(specs.len() < 150, "{}", specs.len());
    }

    #[test]
    fn every_type_can_be_found() {
        // The house over the motorway is too long for a lot.
        for kind in Kind::ALL.into_iter().filter(|k| *k != Kind::Schlangenbader) {
            let city = City { seed: 5 };
            let found = city
                .find(kind)
                .map(|a| city.block(a.block)[a.lot].spec.kind);
            assert_eq!(found, Some(kind));
        }
    }
}
