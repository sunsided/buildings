//! The outside of many buildings from few parts.
//!
//! ```mermaid
//! flowchart LR
//!   building[Building] --> faces[visible faces]
//!   faces --> groups[groups: fixtures, walls of a storey, roofs]
//!   groups --> key[key: all that decides how a part looks]
//!   key -->|new| bake[bake once]
//!   key -->|known| copy[Copy: part, place, colours]
//!   bake --> copy
//! ```
//!
//! Two groups with equal keys look the same but for their colours, so they share one part. The
//! key holds everything the painter looks at; what it would take from the seed of the building is
//! either cut down to a few variants or left to the copy, see [`crate::paint::part`].

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::num::NonZero;
use std::sync::Mutex;

use glam::{IVec3, Mat4, Vec3};

use crate::building::Building;
use crate::lamps;
use crate::mesh::bake::{self, Chunk};
use crate::mesh::{self, Face, Zone};
use crate::noise;
use crate::paint::Texel;
use crate::paint::finish::is_painted;
use crate::paint::part::{self, Part};
use crate::solids::sheet::Sheet;
use crate::spec::Look;
use crate::units::{IBox, cell, id};

/// How many differently weathered walls there are of one shape.
const WALLS: u32 = 3;

/// How far around a face things darken it, in units, and between which heights above it, where 0 is
/// the layer below its surface.
const NEAR: (i32, [i32; 2]) = (3, [2, 2]);
/// The same for the detailed look.
const NEAR_DETAILED: (i32, [i32; 2]) = (14, [1, 7]);

/// Everything that decides how a part looks, as numbers.
type Key = Vec<i32>;

/// One use of a part.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Copy {
    /// The number of the part, counted in the order the kit got them.
    pub part: u32,
    /// From the part to the building's world space.
    pub place: Mat4,
    /// Its colours: numbers into [`part::ramps`], by [`part::Slot`].
    pub colours: [u8; 4],
    /// The lamp behind its glass, see [`crate::lamps`].
    pub lamp: u8,
}

/// All parts seen so far, for one look.
#[derive(Debug)]
pub struct Kit {
    /// How they are baked.
    look: Look,
    /// The number of each part.
    numbers: HashMap<Key, u32>,
    /// Numbers of forgotten parts, which new ones get first.
    free: BTreeSet<u32>,
    /// How many numbers there have been.
    count: u32,
}

/// Faces that go into one part together.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Group {
    /// Walls, slabs and whatever else cannot move: those of a storey between two cuts through the
    /// building, see [`cuts`].
    Walls {
        /// Where it starts along the building.
        start: i32,
        /// The storey.
        storey: i32,
        /// On the entrance side, in between, or on the far side.
        side: Side,
    },
    /// A window, door, railing or the like.
    Fixture {
        /// The cut before it.
        start: i32,
        /// Its box, an index into [`Building::solids`].
        solid: u32,
    },
    /// Pitched roofs and domes of one material.
    Sheets {
        /// The section.
        section: i32,
        /// The [`Material`](crate::solids::Material) as a number.
        material: u8,
    },
}

/// Where something is across the building.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Side {
    /// In or in front of the facade with the entrances.
    Near,
    /// Neither.
    Between,
    /// In or in front of the other facade.
    Far,
}

/// A part that is still to be baked.
struct Missing<'a> {
    /// Its number.
    number: u32,
    /// The block it is in.
    building: &'a Building,
    /// What it is made of.
    content: Content,
    /// From the part to the building's world space.
    frame: Mat4,
    /// How it is painted.
    part: Part,
}

/// What a group is made of.
#[derive(Clone, Debug, Default)]
struct Content {
    /// Sides of boxes.
    faces: Vec<Face>,
    /// Indices into [`Building::sheets`].
    sheets: Vec<u32>,
}

impl Kit {
    /// No parts yet.
    #[must_use]
    pub fn new(look: Look) -> Self {
        Self {
            look,
            numbers: HashMap::new(),
            free: BTreeSet::new(),
            count: 0,
        }
    }

    /// How many parts there are.
    #[must_use]
    pub fn len(&self) -> usize {
        self.numbers.len()
    }

    /// Whether there are none yet.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.numbers.is_empty()
    }

    /// Put the outside of `building` together. Returns its copies, and the parts that were missing in
    /// the order of their numbers: the next ones, unless parts were forgotten.
    pub fn assemble(&mut self, building: &Building) -> (Vec<Copy>, Vec<Chunk>) {
        let (copies, baked) = self.assemble_blocks(building);

        (
            copies.concat(),
            baked.into_iter().map(|(_, chunk)| chunk).collect(),
        )
    }

    /// Forget the parts of `numbers`. They are baked again when they are needed, and new parts get
    /// their numbers first.
    pub fn forget(&mut self, numbers: &[u32]) {
        if numbers.is_empty() {
            return;
        }
        let gone: HashSet<u32> = numbers.iter().copied().collect();
        self.numbers.retain(|_, number| !gone.contains(number));
        self.free.extend(gone);
    }

    /// The same with the copies of each block on their own, in the order of [`Building::blocks`], and
    /// each missing part with its number. The missing parts are baked on several threads where there
    /// are any; they come in the order they were numbered in all the same.
    pub fn assemble_blocks(&mut self, building: &Building) -> (Vec<Vec<Copy>>, Vec<(u32, Chunk)>) {
        let mut missing = Vec::new();
        let blocks = building.blocks();
        let copies = blocks.map(|(_, block)| self.assemble_block(block, &mut missing));
        let copies = copies.collect();
        let numbers: Vec<u32> = missing.iter().map(|m| m.number).collect();
        let baked = bake_all(missing, self.look, bakers());

        (copies, numbers.into_iter().zip(baked).collect())
    }

    /// The copies of the first block of `building` alone. Parts that were missing go to `missing`,
    /// in the order of their numbers.
    fn assemble_block<'a>(
        &mut self,
        building: &'a Building,
        missing: &mut Vec<Missing<'a>>,
    ) -> Vec<Copy> {
        let mut copies = Vec::new();
        for (group, content) in groups(building) {
            let (anchor, part) = painting(building, group);
            let key = key((building, self.look), group, &content, (anchor, part));
            let frame = building.bend.frame(anchor.as_vec3());
            let colours = colours(building, &content, self.look);
            let lamp = lamp(building, &content);
            let number = *self.numbers.entry(key).or_insert_with(|| {
                let number = self.free.pop_first().unwrap_or_else(|| {
                    self.count += 1;
                    self.count - 1
                });
                missing.push(Missing {
                    number,
                    building,
                    content,
                    frame,
                    part,
                });
                number
            });

            copies.push(Copy {
                part: number,
                place: frame,
                colours,
                lamp,
            });
        }

        copies
    }
}

/// How many threads bake parts: all but one of the computer's, and only this one in the browser,
/// whose build has no threads.
fn bakers() -> usize {
    if cfg!(target_arch = "wasm32") {
        return 1;
    }
    let all = std::thread::available_parallelism().map_or(1, NonZero::get);

    all.saturating_sub(1).max(1)
}

/// Bake `missing` in `look` on up to `threads` threads. The chunks come in the order of `missing`.
fn bake_all(missing: Vec<Missing<'_>>, look: Look, threads: usize) -> Vec<Chunk> {
    let bake = |m: Missing<'_>| {
        let content = (m.content.faces, m.content.sheets);
        bake::part(m.building, content, look, (m.frame, m.part))
    };
    let threads = threads.min(missing.len());
    if threads <= 1 {
        return missing.into_iter().map(bake).collect();
    }

    let queue = Mutex::new(missing.into_iter().enumerate());
    let mut baked: Vec<(usize, Chunk)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut baked = Vec::new();
                    while let Some((i, missing)) = next(&queue) {
                        baked.push((i, bake(missing)));
                    }
                    baked
                })
            })
            .collect();
        let workers = workers.into_iter();

        workers.flat_map(|w| w.join().expect("a baker")).collect()
    });
    baked.sort_unstable_by_key(|(i, _)| *i);

    baked.into_iter().map(|(_, chunk)| chunk).collect()
}

/// The next of `queue`, without holding the lock any longer.
fn next<T>(queue: &Mutex<impl Iterator<Item = T>>) -> Option<T> {
    queue.lock().expect("no baker panicked").next()
}

/// Where the building is cut along its length: where sections meet, where panels do, and where it
/// turns.
fn cuts(building: &Building) -> Vec<i32> {
    let length = building.design.section.length();
    let mut joints = part::joints(&building.design);
    joints.push(0);
    let sections = 0..building.spec.sections;
    let joints = sections.flat_map(|s| joints.iter().map(move |line| s * length + line));
    let mut cuts: Vec<i32> = joints.chain(building.bend.kinks()).collect();
    cuts.sort_unstable();
    cuts.dedup();

    cuts
}

/// All that is visible of `building` from outside, in groups.
fn groups(building: &Building) -> BTreeMap<Group, Content> {
    let cuts = cuts(building);
    let mut groups: BTreeMap<Group, Content> = BTreeMap::new();
    for zone in Zone::outside(building) {
        let faces = mesh::faces(building, zone, Look::Painted);
        let faces = bake::split_at_kinks(building, faces);
        for face in faces
            .into_iter()
            .flat_map(|f| in_pieces(building, &cuts, f))
        {
            let group = group_of(building, &cuts, &face);
            groups.entry(group).or_default().faces.push(face);
        }
        for number in zone.sheets(building) {
            let group = Group::Sheets {
                section: zone.section(),
                material: building.sheets[number as usize].solid.material as u8,
            };
            groups.entry(group).or_default().sheets.push(number);
        }
    }

    groups
}

/// `face` in pieces that each belong to one group.
fn in_pieces(building: &Building, cuts: &[i32], face: Face) -> Vec<Face> {
    if part::is_fixture(building.solids[face.solid as usize].material) {
        return vec![face];
    }

    let storeys = (1..=building.design.storeys).map(|storey| base(building, storey));
    let storeys: Vec<i32> = storeys.collect();
    let [along, up] = match face.dir.axis() {
        0 => [&[][..], &storeys],
        1 => [cuts, &[]],
        _ => [cuts, &storeys],
    };
    let pieces = cut(face, 0, along).into_iter();

    pieces.flat_map(|piece| cut(piece, 1, up)).collect()
}

/// `face` cut at `lines`, which are sorted, along the side `axis` of its rectangle.
fn cut(face: Face, axis: usize, lines: &[i32]) -> Vec<Face> {
    let mut pieces = Vec::new();
    let mut rest = face;
    for &line in lines {
        if rest.rect.min[axis] < line && line < rest.rect.max[axis] {
            let mut before = rest;
            before.rect.max[axis] = line;
            rest.rect.min[axis] = line;
            pieces.push(before);
        }
    }
    pieces.push(rest);

    pieces
}

/// Where the walls of `storey` start, which is where panels meet.
const fn base(building: &Building, storey: i32) -> i32 {
    building.design.wall_base() + storey * building.design.storey_height
}

/// The group `face` belongs to.
fn group_of(building: &Building, cuts: &[i32], face: &Face) -> Group {
    let room = space(face);
    let after = cuts.partition_point(|cut| *cut <= room.min.x);
    let start = cuts[after.max(1) - 1];
    if part::is_fixture(building.solids[face.solid as usize].material) {
        let solid = face.solid;
        return Group::Fixture { start, solid };
    }

    let wall = crate::plan::OUTER;
    let side = if room.max.z <= wall {
        Side::Near
    } else if room.min.z >= building.depth() - wall {
        Side::Far
    } else {
        Side::Between
    };
    let storey = (room.min.y - base(building, 0)).div_euclid(building.design.storey_height);

    Group::Walls {
        start,
        storey: storey.clamp(0, building.design.storeys),
        side,
    }
}

/// The cells just below `face`.
fn space(face: &Face) -> IBox {
    let axis = face.dir.axis();
    let [u, v] = face.dir.tangents();
    let mut space = IBox {
        min: IVec3::splat(face.plane - i32::from(face.dir.positive())),
        max: IVec3::ZERO,
    };
    space.max[axis] = space.min[axis] + 1;
    for (i, axis) in [u, v].into_iter().enumerate() {
        space.min[axis] = face.rect.min[i];
        space.max[axis] = face.rect.max[i];
    }

    space
}

/// Where a group is anchored, which is where its copies are placed from, and how it is painted.
fn painting(building: &Building, group: Group) -> (IVec3, Part) {
    let part = |origin, variant| Part { origin, variant };
    match group {
        Group::Walls { start, storey, .. } => {
            let length = building.design.section.length();
            let section = start.div_euclid(length) * length;
            let seed = noise::mix(building.spec.seed, 100);
            if !part::has_joints(&building.design) {
                // What runs along and up the wall must not break off at a cut.
                let origin = IVec3::new(section, 0, 0);
                let variant = noise::at(seed, origin) % WALLS;
                return (IVec3::new(start, 0, 0), part(origin, variant));
            }

            // Every panel is of its own variant, and those in between look like the second storey.
            let is_between = (1..building.design.storeys - 1).contains(&storey);
            let above = if is_between { storey - 1 } else { 0 };
            let up = above * building.design.storey_height;
            let variant = noise::at(seed, IVec3::new(start, storey, 0)) % WALLS;
            (
                IVec3::new(start, up, 0),
                part(IVec3::new(section, up, 0), variant),
            )
        }
        Group::Fixture { solid, .. } => {
            let corner = building.solids[solid as usize].bounds.min;
            (corner, part(corner, 0))
        }
        Group::Sheets { .. } => (IVec3::ZERO, part(IVec3::ZERO, 0)),
    }
}

/// What decides how a group looks, but for the colours of its copies.
fn key(
    (building, look): (&Building, Look),
    group: Group,
    content: &Content,
    (anchor, part): (IVec3, Part),
) -> Key {
    let mut key = vec![building.spec.wear as i32, part.variant.cast_signed()];
    key.extend((part.origin - anchor).to_array());
    key.extend(building.bend.mitres(anchor).into_iter().flatten());
    if !matches!(group, Group::Fixture { .. }) {
        add_design(&mut key, building);
        // The only thing about its colour that is more than a colour.
        key.push(i32::from(look == Look::Detailed && is_painted(building)));
    }
    for face in &content.faces {
        add_face(&mut key, (building, look), face, anchor);
    }
    for number in &content.sheets {
        add_sheet(&mut key, &building.sheets[*number as usize]);
    }

    key
}

/// What the painter asks the design for.
fn add_design(key: &mut Key, building: &Building) {
    let design = &building.design;
    key.extend([
        building.spec.kind as i32,
        design.plinth,
        design.storey_height,
        design.storeys,
    ]);
    key.extend(&design.section.cols);
    key.extend(&design.section.rows);
}

/// A face seen from `origin`, with what casts soft shadows on it.
fn add_face(key: &mut Key, (building, look): (&Building, Look), face: &Face, origin: IVec3) {
    let solid = part::plain(&building.solids[face.solid as usize]);
    let mut add_box = |bounds: IBox| {
        key.extend((bounds.min - origin).to_array());
        key.extend((bounds.max - origin).to_array());
    };
    let own = space(face);
    add_box(own);
    if part::is_fixture(solid.material) {
        add_box(solid.bounds);
    }

    key.extend([
        face.dir as i32,
        solid.material as i32,
        solid.seed.cast_signed(),
        i32::from(building.is_shared(&solid)),
    ]);
    let around = around(building, face, look);
    key.push(id(around.len()).cast_signed());
    for [min, max] in around {
        key.extend((min - origin).to_array());
        key.extend((max - origin).to_array());
    }
}

/// What may darken `face`: the corners of all boxes near it that do so, as far as they are near.
fn around(building: &Building, face: &Face, look: Look) -> Vec<[IVec3; 2]> {
    let own = space(face);
    let (reach, above) = match look {
        Look::Detailed => NEAR_DETAILED,
        Look::Painted | Look::Voxel => NEAR,
    };
    let mut near = own.grown(reach);
    let axis = face.dir.axis();
    let [low, high] = if face.dir.positive() {
        above.map(|step| own.min[axis] + step)
    } else {
        [own.min[axis] - above[1], own.min[axis] - above[0]]
    };
    (near.min[axis], near.max[axis]) = (low, high + 1);

    let ground = IBox {
        max: near.max.with_y(near.max.y.min(0)),
        ..near
    };
    let touching = building.index.touching(&near).into_iter();
    let solids = touching.map(|solid| &building.solids[solid as usize]);
    let opaque = solids.filter(|s| s.material.darkens());
    let common = opaque.filter_map(|s| s.bounds.intersect(&near));
    let ground = (!ground.is_empty()).then_some(ground);
    let corners = common.chain(ground).map(|b| [b.min, b.max]);
    let mut around: Vec<_> = corners.collect();
    around.sort_unstable_by_key(|corners| corners.map(|p| p.to_array()));
    around.dedup();

    around
}

/// A sheet, where it is in the building.
fn add_sheet(key: &mut Key, sheet: &Sheet) {
    let fine = |v: Vec3| (v * 64.0).round().to_array().map(cell);
    key.extend(
        sheet
            .corners
            .into_iter()
            .chain([sheet.normal])
            .flat_map(fine),
    );
    let places = sheet.places.into_iter().flatten();
    key.extend(places.map(|p| cell((p * 64.0).round())));
    key.extend(sheet.solid.bounds.min.to_array());
    key.extend(sheet.solid.bounds.max.to_array());
    key.push(sheet.solid.material as i32);
}

/// The colours of a copy: those of its first box, as only fixtures have colours of their own.
fn colours(building: &Building, content: &Content, look: Look) -> [u8; 4] {
    let of_face = content.faces.first().map(|f| {
        let solid = &building.solids[f.solid as usize];
        (solid, f.dir)
    });
    let of_sheet = content.sheets.first().map(|s| {
        let solid = &building.sheets[*s as usize].solid;
        (solid, Sheet::DIR)
    });
    let Some((solid, dir)) = of_face.or(of_sheet) else {
        return [0; 4];
    };

    let t = Texel {
        building,
        solid,
        dir,
        room: None,
        cell: solid.bounds.min,
        size: 1,
        part: None,
    };

    part::colours(&t, look)
}

/// The lamp behind the glass of a group; only fixtures have any.
fn lamp(building: &Building, content: &Content) -> u8 {
    let face = content.faces.first();

    face.map_or(lamps::NONE, |face| {
        lamps::behind(building, &building.solids[face.solid as usize])
    })
}

/// How large a part is on the GPU, in bytes: texture and mesh.
#[must_use]
pub fn size(chunk: &Chunk) -> [usize; 2] {
    /// Bytes of a vertex and an index as the toolkit stores them.
    const EACH: [usize; 2] = [64, 4];
    let meshes = [&chunk.solid, &chunk.open, &chunk.glazing];
    let mesh = meshes.map(|m| m.vertices.len() * EACH[0] + m.indices.len() * EACH[1]);

    [chunk.texels.len(), mesh.iter().sum()]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec::{Kind, Spec};

    /// Baked on several threads, the parts come out the same and in the same order as on one.
    #[test]
    fn parts_baked_together_are_those_baked_alone() {
        let building = Building::generate(Spec::usual(Kind::Khrushchyovka, 17));
        let assemble = |threads| {
            let mut kit = Kit::new(Look::Painted);
            let mut missing = Vec::new();
            let blocks = building.blocks();
            let copies = blocks.map(|(_, block)| kit.assemble_block(block, &mut missing));
            let copies: Vec<_> = copies.collect();

            (copies, bake_all(missing, Look::Painted, threads))
        };

        let (copies, alone) = assemble(1);
        let (again, together) = assemble(4);
        assert_eq!(copies, again);
        assert_eq!(alone.len(), together.len());
        for (one, other) in alone.iter().zip(&together) {
            assert_eq!(one.size, other.size);
            assert!(one.texels == other.texels);
            let meshes = |c: &Chunk| [c.solid.clone(), c.open.clone(), c.glazing.clone()];
            for (one, other) in meshes(one).iter().zip(&meshes(other)) {
                assert_eq!(one.vertices, other.vertices);
                assert_eq!(one.indices, other.indices);
            }
        }
    }
}
