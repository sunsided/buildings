//! How much daylight gets to each place in the rooms of a zone, bounced off walls, floors and ceilings.
//!
//! Light comes in through all openings and spreads like heat: evenly from place to place, through open doors
//! but not through walls, and everything takes some of it away on its way. That is not how light travels, but it
//! makes rooms bright at their windows and dim at the back, kitchens without a window live on what the hall gets,
//! and the light changes nowhere at once, so there are no seams between faces, rooms or zones.
//!
//! It is found on a coarse grid whose lines follow all walls, so none of them leaks.

use glam::Vec3;

use super::{Face, Zone};
use crate::building::{Building, Opening, Room};
use crate::plan::RoomKind;
use crate::solids::Material;
use crate::units::{IBox, float, id};

/// Largest size of a cell along each axis, in units. No room is so high that light changes much from the floor
/// to the ceiling.
const STEPS: [i32; 3] = [16, 32, 16];

/// How far light gets before a bit less than two thirds of it are gone, in units.
const REACH: f32 = 44.0;

/// How easily light gets through an opening, per unit of length: with more, it is as bright as outside right
/// behind even the smallest one.
const PASSAGE: f32 = 0.06;

/// The share of the light that may be missing in the end.
const ERROR: f32 = 0.002;

/// How far around the rooms of a zone others matter, in units. Nothing is left of their light there.
const FAR: i32 = 128;

/// The daylight in the rooms of a zone.
#[derive(Debug)]
pub(super) struct Daylight {
    /// Where the cells end along each axis, in units: the first one's start, then the end of each.
    lines: [Vec<i32>; 3],
    /// The middles of the cells along each axis.
    middles: [Vec<f32>; 3],
    /// How bright each cell is, from 0 to 1, and 1; both 0 where there is no air. `x` runs fastest, then `y`.
    levels: Vec<[f32; 2]>,
}

impl Daylight {
    /// The light in the rooms of `zone`; `None` outside and where there are no rooms.
    pub fn new(building: &Building, zone: Zone) -> Option<Self> {
        let air = air(building, zone);
        let region = air.iter().copied().reduce(|a, b| a.union(&b))?;
        let solids = building.index.touching(&region).into_iter();
        let solids = solids.map(|i| &building.solids[i as usize]);
        let walls = solids.filter(|s| s.material == Material::Inner);
        let walls: Vec<_> = walls.filter_map(|s| s.bounds.intersect(&region)).collect();

        let lines = [0, 1, 2].map(|axis| lines(air.iter().chain(&walls), axis));
        let middle = |l: &[i32]| float(l[0] + l[1]) * 0.5;
        let middles = lines.each_ref().map(|l| l.windows(2).map(middle).collect());
        let cells = lines.iter().map(|l| l.len() - 1).product();
        let mut light = Self {
            lines,
            middles,
            levels: vec![[0.0; 2]; cells],
        };
        light.fill(&air, 1.0);
        light.fill(&walls, 0.0);
        light.spread(&sources(building, &region));
        Some(light)
    }

    /// Note whether there is air in all of `boxes`: 1 if so, otherwise 0.
    fn fill(&mut self, boxes: &[IBox], is_air: f32) {
        for space in boxes {
            for (place, _) in self.cells(space) {
                self.levels[place][1] = is_air;
            }
        }
    }

    /// The number of cells along each axis.
    fn size(&self) -> [usize; 3] {
        self.middles.each_ref().map(Vec::len)
    }

    /// The cells that `bounds` touches, with the size of what they share in units of volume.
    fn cells(&self, bounds: &IBox) -> Vec<(usize, f32)> {
        let shares = [0, 1, 2].map(|axis| {
            let [from, to] = [bounds.min[axis], bounds.max[axis]];
            let cells = self.lines[axis].windows(2).enumerate();
            let shares = cells.map(|(i, l)| (i, l[1].min(to) - l[0].max(from)));

            shares.filter(|(_, s)| *s > 0).collect::<Vec<_>>()
        });
        let [width, height, _] = self.size();
        let mut found = Vec::new();
        for (z, deep) in &shares[2] {
            for (y, high) in &shares[1] {
                let row = (z * height + y) * width;
                let cells = shares[0].iter();
                found.extend(cells.map(|(x, wide)| (row + x, float(wide * high * deep))));
            }
        }

        found
    }

    /// Let the light of `sources`, layers one unit thick behind the openings, spread until it changes no more.
    fn spread(&mut self, sources: &[IBox]) {
        let exchange = Exchange::new(self, sources);
        for (place, level) in exchange.places.iter().zip(exchange.settle()) {
            self.levels[*place][0] = level.clamp(0.0, 1.0);
        }
    }

    /// The light on `face`, at the middles of places `size` units wide and high: those in the given `row`, from the
    /// first one on without an end.
    pub fn on(&self, face: &Face, size: i32, row: i32) -> impl Iterator<Item = f32> + '_ {
        let [u, v] = face.dir.tangents();
        let half = float(size) * 0.5;
        let mut first = Vec3::ZERO;
        first[face.dir.axis()] = float(face.plane + face.dir.step()[face.dir.axis()]);
        first[u] = float(face.rect.min[0]) + half;
        first[v] = float(face.rect.min[1] + row * size) + half;

        self.along(first, u, float(size))
    }

    /// The light at `first`, in units, and at every place `step` further along `axis`. Between the middles of
    /// cells it changes evenly. What is behind walls does not count. Where there is nothing else, behind the
    /// very panes, it is as bright as it gets.
    fn along(&self, first: Vec3, axis: usize, step: f32) -> impl Iterator<Item = f32> + '_ {
        let [width, height, _] = self.size();
        let strides = [1, width, width * height];
        let [u, v] = [[1, 2], [0, 2], [0, 1]][axis];
        let [a, b] = [u, v].map(|axis| between(&self.middles[axis], first[axis]));
        let corners = [
            (a.0, b.0, (1.0 - a.1) * (1.0 - b.1)),
            (a.0 + 1, b.0, a.1 * (1.0 - b.1)),
            (a.0, b.0 + 1, (1.0 - a.1) * b.1),
            (a.0 + 1, b.0 + 1, a.1 * b.1),
        ];
        // The light of a cell along `axis`, and how much of it is air.
        let at = move |i: usize| {
            let near = corners.iter().filter(|(.., weight)| *weight > 0.0);
            near.fold([0.0; 2], |sum, (a, b, weight)| {
                let [level, air] = self.levels[i * strides[axis] + a * strides[u] + b * strides[v]];
                [sum[0] + level * weight, sum[1] + air * weight]
            })
        };

        let middles = &self.middles[axis];
        let mut place = first[axis];
        let mut cell = 0;
        // The middle ahead, where the one behind is, the light there, and how it changes on the way.
        let (mut ahead, mut behind) = (f32::MIN, 0.0);
        let [mut start, mut change] = [[0.0; 2]; 2];
        std::iter::from_fn(move || {
            if place >= ahead {
                let passed = middles[cell..].iter().take_while(|m| **m <= place);
                let next = cell + passed.count();
                cell = next.saturating_sub(1);
                ahead = middles.get(next).copied().unwrap_or(f32::MAX);
                behind = middles[cell];
                start = at(cell);
                change = [0.0; 2];
                if next > cell && next < middles.len() {
                    let end = at(next);
                    change = [0, 1].map(|i| (end[i] - start[i]) / (ahead - behind));
                }
            }
            let [level, air] = [0, 1].map(|i| start[i] + change[i] * (place - behind));
            place += step;

            Some(if air > 0.0 { level / air } else { 1.0 })
        })
    }
}

/// How light gets from cell to cell.
struct Exchange {
    /// Where each cell with air is stored in [`Daylight::levels`].
    places: Vec<usize>,
    /// Pairs of those cells, by their numbers here, and how easily light gets from one to the other.
    ways: Vec<(u32, u32, f32)>,
    /// How fast each loses light, by what it takes away and to all sides.
    lost: Vec<f32>,
    /// What each gets from outside.
    gained: Vec<f32>,
}

impl Exchange {
    /// That between the cells of `light`, with `sources` as in [`Daylight::spread`].
    fn new(light: &Daylight, sources: &[IBox]) -> Self {
        let size = light.size();
        let strides = [1, size[0], size[0] * size[1]];
        let wide =
            |axis: usize, at: usize| float(light.lines[axis][at + 1] - light.lines[axis][at]);
        let is_air = |place: &usize| light.levels[*place][1] > 0.0;
        let places: Vec<usize> = (0..light.levels.len()).filter(is_air).collect();
        let mut numbers = vec![u32::MAX; light.levels.len()];
        for (number, place) in (0..).zip(&places) {
            numbers[*place] = number;
        }
        let mut this = Self {
            lost: vec![0.0; places.len()],
            gained: vec![0.0; places.len()],
            ways: Vec::with_capacity(places.len() * 3),
            places,
        };
        for (number, place) in this.places.iter().enumerate() {
            let at = [0, 1, 2].map(|axis| place / strides[axis] % size[axis]);
            let own = [0, 1, 2].map(|axis| wide(axis, at[axis]));
            let volume = own[0] * own[1] * own[2];
            this.lost[number] += volume / (REACH * REACH);
            for axis in (0..3).filter(|axis| at[*axis] + 1 < size[*axis]) {
                let next = numbers[place + strides[axis]];
                if next != u32::MAX {
                    let apart = f32::midpoint(own[axis], wide(axis, at[axis] + 1));
                    let way = volume / own[axis] / apart;
                    this.ways.push((id(number), next, way));
                    this.lost[number] += way;
                    this.lost[next as usize] += way;
                }
            }
        }
        for (place, area) in sources.iter().flat_map(|source| light.cells(source)) {
            let number = numbers[place];
            if number != u32::MAX {
                this.lost[number as usize] += area * PASSAGE;
                this.gained[number as usize] += area * PASSAGE;
            }
        }

        this
    }

    /// What each cell would lose on balance if they were as bright as `levels` say.
    fn balance(&self, levels: &[f32], out: &mut [f32]) {
        for ((out, level), lost) in out.iter_mut().zip(levels).zip(&self.lost) {
            *out = level * lost;
        }
        for &(a, b, way) in &self.ways {
            let [a, b] = [a, b].map(|number| number as usize);
            out[a] -= way * levels[b];
            out[b] -= way * levels[a];
        }
    }

    /// How bright each cell becomes in the end: conjugate gradients.
    fn settle(&self) -> Vec<f32> {
        /// Far more rounds than it ever takes.
        const ROUNDS: usize = 500;
        let dot = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f32>();
        let scaled = |(missing, lost): (&f32, &f32)| missing / lost;
        let mut levels = vec![0.0; self.lost.len()];
        let mut missing = self.gained.clone();
        let mut better: Vec<f32> = missing.iter().zip(&self.lost).map(scaled).collect();
        let mut step = better.clone();
        let mut left = dot(&missing, &step);
        let enough = left * ERROR * ERROR;
        let mut change = vec![0.0; levels.len()];
        for _ in 0..ROUNDS {
            if left <= enough {
                break;
            }

            self.balance(&step, &mut change);
            let far = left / dot(&step, &change);
            for (level, step) in levels.iter_mut().zip(&step) {
                *level += far * step;
            }
            for (missing, change) in missing.iter_mut().zip(&change) {
                *missing -= far * change;
            }
            for (better, pair) in better.iter_mut().zip(missing.iter().zip(&self.lost)) {
                *better = scaled(pair);
            }
            let rest = dot(&missing, &better);
            for (step, better) in step.iter_mut().zip(&better) {
                *step = better + *step * rest / left;
            }
            left = rest;
        }

        levels
    }
}

/// The last of the `middles` that is not beyond `place`, and how far it is from there to the next one, from 0 to 1.
fn between(middles: &[f32], place: f32) -> (usize, f32) {
    let passed = middles.iter().take_while(|m| **m <= place).count();
    let Some(last) = passed.checked_sub(1) else {
        return (0, 0.0);
    };
    let share = middles
        .get(last + 1)
        .map_or(0.0, |next| (place - middles[last]) / (next - middles[last]));

    (last, share)
}

/// Where cells begin and end along `axis` so that none is cut by any of `boxes` or larger than [`STEPS`].
fn lines<'a>(boxes: impl Iterator<Item = &'a IBox>, axis: usize) -> Vec<i32> {
    let mut ends: Vec<i32> = boxes.flat_map(|b| [b.min[axis], b.max[axis]]).collect();
    ends.sort_unstable();
    ends.dedup();
    let mut lines = vec![ends[0]];
    for pair in ends.windows(2) {
        let size = pair[1] - pair[0];
        let count = (size + STEPS[axis] - 1) / STEPS[axis];
        lines.extend((1..=count).map(|i| pair[0] + size * i / count));
    }

    lines
}

/// The space that matters for the light in `zone`: its rooms and those around them, as far as light gets.
fn air(building: &Building, zone: Zone) -> Vec<IBox> {
    let design = &building.design;
    let own = zone.rooms(building).into_iter();
    let own = own.map(|r| &building.rooms[r as usize]);
    let own = own.filter(|room| room.kind != RoomKind::Tower);
    let Some(mut near) = own
        .flat_map(|r| r.volumes.clone())
        .reduce(|a, b| a.union(&b))
    else {
        return Vec::new();
    };

    near = near.grown(FAR);
    let storey = match zone {
        Zone::Flats { storey, .. } => Some(storey),
        Zone::Outside { .. } | Zone::Stairwell { .. } => None,
    };
    if let Some(storey) = storey {
        // What lies above and below only matters in the stairwell.
        let floor = design.plinth + storey * design.storey_height;
        near.min.y = floor - 2 * design.storey_height;
        near.max.y = floor + 3 * design.storey_height;
    }
    // In the middle of the house all its light comes through flats.
    let is_inner = design.has_stairs() && design.stairwell()[1][0] > 0;
    let beside = i32::from(is_inner);

    // Only corridors go on in other sections.
    let reach = i32::from(design.section.has(RoomKind::Corridor));
    let is_near = |room: &&Room| {
        let is_level = |(a, b): (i32, i32)| (a - b).abs() <= beside;
        let is_level = storey.zip(room.storey).is_none_or(is_level);
        room.kind != RoomKind::Tower && (room.section - zone.section()).abs() <= reach && is_level
    };
    let rooms = building.rooms.iter().filter(is_near);
    let volumes = rooms.flat_map(|room| &room.volumes);

    volumes
        .filter_map(|v| v.intersect(&near))
        .map(clear)
        .collect()
}

/// `volume` without the last unit right behind a pane, where rooms touch beside their walls. All walls are whole
/// steps of two units away from each other.
fn clear(mut volume: IBox) -> IBox {
    for axis in [0, 2] {
        volume.min[axis] += volume.min[axis].rem_euclid(2);
        volume.max[axis] -= volume.max[axis].rem_euclid(2);
    }

    volume
}

/// Where light comes into `region`: layers one unit thick.
fn sources(building: &Building, region: &IBox) -> Vec<IBox> {
    let within = |opening: &Opening| {
        // Right behind the wall, see `air`.
        let mut layer = building.behind(opening);
        let axis = if opening.end { 0 } else { 2 };
        let by = if opening.far { -1 } else { 1 };
        layer.min[axis] += by;
        layer.max[axis] += by;
        layer
    };
    let openings = building.openings.iter().map(within);
    // A tower has windows all around, and no floor above the stairs.
    let has_tower = building.tower().is_some();
    let stairs = building.rooms.iter().filter(|r| r.kind == RoomKind::Stair);
    let wells = stairs.flat_map(|r| &r.volumes);
    let below_tower = wells.filter(|v| has_tower && v.max.y == building.top());
    let below_tower = below_tower.map(|v| IBox {
        min: v.min.with_y(v.max.y - 1),
        max: v.max,
    });

    openings
        .chain(below_tower)
        .filter(|layer| layer.intersect(region).is_some())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec::{Kind, Spec};

    /// All blocks of a house of each type.
    fn blocks() -> impl Iterator<Item = Building> {
        let houses = Kind::ALL.into_iter();
        let houses = houses.map(|kind| Building::generate(Spec::usual(kind, 17)));

        houses.flat_map(|house| {
            let blocks = house.blocks().map(|(_, block)| block.clone());
            blocks.collect::<Vec<_>>()
        })
    }

    /// The light at the middle of `bounds`.
    fn at(light: &Daylight, bounds: &IBox) -> f32 {
        let [low, high] = bounds.corners();
        let first = light.along((low + high) * 0.5, 0, 1.0).next();

        first.expect("rows never end")
    }

    #[test]
    fn rooms_are_bright_at_windows_and_dim_without() {
        for building in blocks() {
            let kind = building.spec.kind;
            let [section, storey] = [0, 1];
            let zone = Zone::Flats { section, storey };
            let light = Daylight::new(&building, zone).expect("rooms upstairs");
            let rooms = zone.rooms(&building).into_iter();
            for room in rooms.map(|i| &building.rooms[i as usize]) {
                let place = at(&light, &room.volumes[0]);
                let openings = building.openings.iter().map(|o| building.behind(o));
                let own = openings.filter(|o| room.volumes.iter().any(|v| v.contains(o.min)));
                let panes: Vec<f32> = own.map(|o| at(&light, &o)).collect();
                for pane in &panes {
                    assert!(*pane > 0.25 && *pane <= 1.0, "{kind:?} {room:?}: {pane}");
                }
                if panes.is_empty() {
                    assert!((0.0..0.3).contains(&place), "{kind:?} {room:?}: {place}");
                } else {
                    // With several windows the middle may be brighter than the dimmest one.
                    let is_brightest = panes.iter().any(|pane| *pane > place);
                    assert!(is_brightest, "{kind:?} {room:?}: {panes:?}, {place}");
                }
            }
        }
    }

    /// The stairwell is another zone than the flats around it.
    #[test]
    fn zones_agree_in_the_doors_between_them() {
        for building in blocks().filter(|block| block.design.has_stairs()) {
            let kind = building.spec.kind;
            let stairs = Daylight::new(&building, Zone::Stairwell { section: 0 });
            let stairs = stairs.expect("a stairwell");
            for storey in 0..building.design.storeys {
                let zone = Zone::Flats { section: 0, storey };
                let rooms = zone.rooms(&building);
                let Some(flats) = Daylight::new(&building, zone) else {
                    continue;
                };
                let between = building.doors.iter().filter(|door| {
                    let [a, b] = door
                        .rooms
                        .map(|r| r.map(|r| (r, &building.rooms[r as usize])));
                    let is_stair =
                        |r: Option<(u32, &Room)>| r.is_some_and(|r| r.1.kind == RoomKind::Stair);
                    let is_own = |r: Option<(u32, &Room)>| r.is_some_and(|r| rooms.contains(&r.0));
                    is_stair(a) && is_own(b) || is_stair(b) && is_own(a)
                });
                for door in between {
                    let [a, b] = [&stairs, &flats].map(|light| at(light, &door.bounds));
                    assert!((a - b).abs() < 0.015, "{kind:?} {zone:?}: {a}, {b}");
                }
            }
        }
    }
}
