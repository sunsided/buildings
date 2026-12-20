//! The city around the viewer: houses of shared parts nearby, plain boxes further off, and the
//! land they stand on.
//!
//! ```mermaid
//! flowchart LR
//!   eye --> blocks[blocks in reach]
//!   blocks --> model[model of each house]
//!   model -- first --> far[far: boxes and land]
//!   model -- when near --> parts[copies of shared parts]
//! ```
//!
//! A house may have several blocks, see [`crate::wing`]. Each of them is drawn from its parts or as a
//! box on its own.
//!
//! The house one is at, the home, stands at the origin, so numbers stay small and exact however far
//! one walks. Another one becomes the home when it is nearer; everything moves over then.

use std::cell::Cell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::Range;
use std::sync::Arc;

use game_toolkit::prelude::{
    Camera, Graphics, MaterialId, MeshId, MeshInstance, MeshVertex, Painter, TextureId,
};
use glam::{BVec3, Mat4, Vec2, Vec3};

use super::fittings::{self, Made};
use super::hidden::{self, Bounds, Outline};
use super::materials::Parts;
use super::plates::{self, Plate};
use super::{Frustum, Meshes, aerials, glow, ground, lanterns, number_for_lamps, site};
use crate::app::worker::Worker;
use crate::building::Building;
use crate::catalog::Design;
use crate::city::{self, Address, BLOCK, City, Lot, Plot, Road};
use crate::kit::{self, Copy, Kit};
use crate::lamps::{self, LoneWindow};
use crate::mesh::bake::Chunk;
use crate::mesh::far;
use crate::spec::{Kind, Look, Spec};
use crate::units::{float, metres};

/// How far one can see, in metres: nothing is loaded beyond.
pub(in crate::app) const VIEW: f32 = 700.0;
/// Up to this distance from the eye, in metres, the blocks of houses are made of their parts.
const NEAR: f32 = 200.0;
/// The same for those out of view, which only cast shadows into it.
const NEAR_UNSEEN: f32 = 30.0;
/// Over how many metres before [`NEAR`] the parts take the place of the box, pixel by pixel.
const FADING: f32 = 15.0;
/// How many blocks of houses, the nearest ones, are asked whether they hide others, and up to which
/// distance.
const HIDING: (usize, f32) = (32, 250.0);
/// Parts are made when a house is this much further away.
const AHEAD: f32 = 110.0;
/// Houses further away than this, in metres, give up their copies of parts, and the town forgets parts
/// that none of the others use. Further than parts are made, so nothing comes and goes at the edge.
const KEPT: f32 = NEAR + 2.0 * AHEAD;
/// Every how many loads what is out of reach is forgotten.
const FORGETTING: u32 = 60;
/// The size of the cells, in metres, by which the copies of a block are asked whether houses in front
/// hide them: about a section long and four storeys high, and thin enough across a house that its
/// facades are not in one.
const CELL: Vec3 = Vec3::new(12.0, 12.0, 4.0);
/// Up to this distance lanterns are drawn, and over how many metres before they appear pixel by pixel.
const LANTERNS: [f32; 2] = [320.0, 80.0];
/// The same for house numbers, which are hardly a pixel there.
const PLATES: [f32; 2] = [200.0, 60.0];
/// From one lantern on a street to the next, in metres.
const APART: f32 = BLOCK / 8.0;
/// Another house must be this much nearer to become the home, in metres.
const RELUCTANCE: f32 = 2.0;
/// How close one gets to a lone window before it goes dark, in metres.
const SHY: f32 = 45.0;
/// Threads that make far houses. Browsers have none, there each would make a house in every frame.
const THREADS: usize = if cfg!(target_arch = "wasm32") { 1 } else { 3 };
/// Houses up to this far from the eye, in metres, may cast shadows of the lanterns that cast any: those
/// are among the nearest to the eye, and light up to [`lanterns::RANGE`] around them.
const CASTING: f32 = 80.0;
/// Bytes of new parts sent to the GPU per frame at most. One part always may be.
const UPLOADS: usize = 1 << 20;
/// Every how many frames what the town draws is logged, when debug logging is on.
const TALLY: u32 = 120;

/// A part on the GPU.
struct Loaded {
    /// What it is drawn with.
    meshes: Meshes,
    /// Triangles in all its meshes.
    triangles: usize,
    /// Its bytes on the GPU: texture and meshes.
    bytes: [usize; 2],
    /// The box around all its meshes.
    bounds: Bounds,
}

/// The copies of parts that a block is made of nearby, in cells.
struct Pieces {
    /// The copies, those of each cell together.
    copies: Vec<Copy>,
    /// The cells.
    cells: Vec<Cluster>,
}

/// Copies of parts near each other.
#[derive(Clone, Debug, PartialEq)]
struct Cluster {
    /// The box around them, in the house, not turned.
    bounds: Bounds,
    /// Where they are among [`Pieces::copies`].
    copies: Range<usize>,
}

/// What all houses generated from the same spec share.
struct Model {
    /// The house as a shell, not turned: see [`Building::shell`].
    building: Arc<Building>,
    /// All of it as boxes, one for each block.
    far: Vec<Loaded>,
    /// The box around all of it, not turned.
    bounds: Bounds,
    /// The boxes of its blocks, not turned.
    outlines: Vec<Outline>,
    /// Its land, and what the ground shader needs to know about it.
    land: (MeshId, [f32; 4]),
    /// Its aerials, drawn at least a pixel wide; `None` if it has none.
    aerials: Option<MeshId>,
    /// Its house numbers, not turned.
    plates: Vec<Plate>,
    /// Its lamps and signs outside, not turned; `None` if it has none.
    fittings: Option<Made>,
    /// The windows that can be lit alone if it is quiet, see [`lamps::lone_windows`].
    lone: Vec<LoneWindow>,
    /// What each of its blocks is made of nearby, once that has been made.
    copies: Option<Vec<Pieces>>,
    /// The house in full that those were made of, ready to become the home. Kept as long as they are.
    full: Option<Arc<Building>>,
}

/// What comes from the threads for the far houses, worked out there as it takes too long between two
/// frames: all that [`Model`] needs, ready for the GPU.
struct MadeFar {
    /// The house as a shell.
    building: Arc<Building>,
    /// Its boxes, one for each block.
    chunks: Vec<Chunk>,
    /// Its lamps and signs outside, ready for the GPU.
    fittings: Option<fittings::Prepared>,
    /// The windows that can be lit alone, see [`lamps::lone_windows`].
    lone: Vec<LoneWindow>,
    /// See [`Model::outlines`].
    outlines: Vec<Outline>,
    /// The corners and triangles of its land.
    land: (Vec<MeshVertex>, Vec<u32>),
    /// Those of its aerials.
    aerials: (Vec<MeshVertex>, Vec<u32>),
    /// See [`Model::plates`].
    plates: Vec<Plate>,
}
/// What comes from the thread for the near ones: the house in full, the copies of each block and the
/// parts that are new.
type MadeNear = (Arc<Building>, Vec<Vec<Copy>>, Vec<(u32, Chunk)>);

impl Tally {
    /// Note `copies` that were not drawn, as they are out of view or hidden.
    fn skip(&mut self, copies: usize, is_out_of_view: bool) {
        if is_out_of_view {
            self.out_of_view += copies;
        } else {
            self.hidden += copies;
        }
    }
}

/// A lot, with what would take too long to find out in every frame.
#[derive(Clone)]
struct Site {
    /// The lot.
    lot: Lot,
    /// Its land before it is turned.
    plot: Plot,
    /// The corners of its land within the block.
    land: [Vec2; 2],
}

impl Site {
    /// That of `lot`.
    fn new(lot: Lot) -> Self {
        Self {
            plot: Plot::of(lot.spec),
            land: lot.land(),
            lot,
        }
    }
}

/// A block in reach.
struct Block {
    /// What stands on it.
    sites: Vec<Site>,
    /// The lanterns on it, from the mesh of one to the block.
    lanterns: Vec<Mat4>,
    /// The light of those and of its neighbours' on its ground.
    glow: TextureId,
}

/// A house in reach, with the corners of the space it takes up in the world.
struct House<'a> {
    /// The block it stands on.
    block: [i32; 2],
    /// The lot.
    lot: &'a Lot,
    /// Its land before it is turned.
    plot: &'a Plot,
    /// Its number on the block.
    number: usize,
    /// The corners of its land.
    land: [Vec2; 2],
    /// Metres from the viewer to its land.
    distance: f32,
}

impl House<'_> {
    /// Where it stands.
    const fn address(&self) -> Address {
        Address {
            block: self.block,
            lot: self.number,
        }
    }
}

/// A house to be drawn.
struct Standing<'a> {
    /// Its meshes.
    model: &'a Model,
    /// From it to the world.
    place: Mat4,
    /// The house.
    address: Address,
    /// The box around it in the world.
    bounds: Bounds,
    /// Metres from the viewer to its land.
    distance: f32,
    /// The viewer may look through its windows, or into it: its rooms are there.
    is_open: bool,
}

/// Everything in reach.
pub(super) struct Town {
    /// The plan.
    city: City,
    /// Which house stands at the origin.
    home: Address,
    /// Where the middle of that is, in metres from the corner of its block.
    middle: Vec2,
    /// Blocks in reach.
    blocks: BTreeMap<[i32; 2], Block>,
    /// Everything that is loaded about the houses.
    models: HashMap<Spec, Model>,
    /// Models that have been ordered at least as boxes.
    ordered: HashSet<Spec>,
    /// The windows of quiet houses, for those that have one that can be lit alone. Their lamps are
    /// [`lamps::NONE`] once they went out.
    lone: BTreeMap<Address, Option<LoneWindow>>,
    /// The parts, by number; `None` where they were forgotten.
    parts: Vec<Option<Loaded>>,
    /// Numbers of parts that were forgotten since the last order to the near thread, which forgets them
    /// with the next one.
    forgotten: Vec<u32>,
    /// How many times it was loaded.
    loads: u32,
    /// Bytes on the GPU: textures and meshes.
    bytes: [usize; 2],
    /// Make boxes.
    far: Vec<Worker<Spec, MadeFar>>,
    /// Makes parts of the house of a spec, generated in full. One thread numbers them, as each part is
    /// made only once; it bakes new ones on several.
    near: Worker<(Spec, Vec<u32>), MadeNear>,
    /// The look of the parts [`Self::near`] makes.
    look: Look,
    /// The ground of a block, with its roads.
    streets: MeshId,
    /// A piece of service road, a metre long.
    lane: MeshId,
    /// What parts are drawn with.
    materials: Parts,
    /// What boxes are drawn with.
    plain: MaterialId,
    /// Frames drawn, for [`Self::tally`].
    frames: Cell<u32>,
    /// Copies were dropped since parts were last forgotten, so some may be out of use.
    dropped: bool,
    /// What came from [`Self::near`] and is going to the GPU, a few parts per frame. The copies of
    /// its house are drawn once all of them are there.
    arriving: Option<MadeNear>,
    /// Plans blocks: too slow for a frame, as each needs its neighbours' lanterns for its glow.
    planner: Worker<[i32; 2], ([i32; 2], Planned)>,
}

/// A block as [`Town::planner`] makes it, ready for the GPU.
struct Planned {
    /// What stands on it.
    sites: Vec<Site>,
    /// The lanterns on it, from the mesh of one to the block.
    lanterns: Vec<Mat4>,
    /// The texels of its [`Block::glow`].
    glow: Vec<u8>,
}

/// What [`Town::draw`] draws in a frame, counted for debugging.
#[derive(Debug, Default)]
struct Tally {
    /// Blocks drawn as boxes, wholly or in part.
    boxes: usize,
    /// Blocks drawn from parts, wholly or in part.
    from_parts: usize,
    /// Copies of parts drawn.
    copies: usize,
    /// The parts those are copies of.
    parts: HashSet<u32>,
    /// Triangles of the boxes and copies drawn.
    triangles: usize,
    /// Copies that would be drawn if their block were in view.
    out_of_view: usize,
    /// Copies that would be drawn if no house in front hid their block.
    hidden: usize,
}

impl Town {
    /// The same as [`Self::new`] for a house of `kind`. `None` if the city of `seed` has no houses.
    pub fn around(
        gfx: &mut Graphics,
        seed: u32,
        kind: Kind,
        paint: (Look, Parts, MaterialId),
    ) -> Option<(Self, Lot)> {
        let city = City { seed };
        let home = city.find(kind)?;
        let lot = *city.block(home.block).get(home.lot)?;

        Some((Self::new(gfx, (city, home, lot.middle), paint), lot))
    }

    /// Draw the same place in another look. Only the parts of near houses depend on it: they are
    /// forgotten and made again, while boxes, land and fittings stay.
    pub fn repaint(
        &mut self,
        gfx: &mut Graphics,
        (look, materials, plain): (Look, Parts, MaterialId),
    ) {
        self.materials = materials;
        self.plain = plain;
        if look == self.look {
            return;
        }

        // What the old thread is still making is dropped with it.
        self.near = near_worker(look);
        self.arriving = None;
        self.look = look;
        self.forgotten.clear();
        for model in self.models.values_mut() {
            model.copies = None;
            model.full = None;
        }
        for part in std::mem::take(&mut self.parts).into_iter().flatten() {
            self.uncount(&part);
            part.free(gfx);
        }
    }

    /// A city around a house that stands in its block at `middle`. `paint` is the look of parts, with
    /// what they and far houses are drawn with.
    fn new(
        gfx: &mut Graphics,
        (city, home, middle): (City, Address, Vec2),
        (look, materials, plain): (Look, Parts, MaterialId),
    ) -> Self {
        let far = |number| Worker::new(&format!("far houses {number}"), far_house);

        Self {
            city,
            home,
            middle,
            blocks: BTreeMap::new(),
            models: HashMap::new(),
            ordered: HashSet::new(),
            lone: BTreeMap::new(),
            parts: Vec::new(),
            forgotten: Vec::new(),
            loads: 0,
            bytes: [0; 2],
            far: (0..THREADS).map(far).collect(),
            near: near_worker(look),
            dropped: false,
            arriving: None,
            planner: planner(city),
            look,
            streets: ground::block(gfx),
            lane: ground::lane(gfx),
            materials,
            plain,
            frames: Cell::new(0),
        }
    }

    /// The lowest corner of a block, in the world.
    fn corner(&self, block: [i32; 2]) -> Vec2 {
        corner((self.home, self.middle), block)
    }

    /// All houses in reach, seen from `eye`.
    fn houses(&self, eye: Vec3) -> impl Iterator<Item = House<'_>> {
        let eye = Vec2::new(eye.x, eye.z);
        self.blocks.iter().flat_map(move |(block, content)| {
            let corner = self.corner(*block);
            content.sites.iter().enumerate().map(move |(number, site)| {
                let land = site.land.map(|p| p + corner);
                House {
                    block: *block,
                    lot: &site.lot,
                    plot: &site.plot,
                    number,
                    land,
                    distance: eye.clamp(land[0], land[1]).distance(eye),
                }
            })
        })
    }

    /// Put up what is finished and order what is missing, nearest first. Returns whether anything was
    /// put up, and whether that changed a house close enough to `eye` to cast shadows of lanterns.
    pub fn load(&mut self, gfx: &mut Graphics, eye: Vec3) -> (bool, bool) {
        crate::app::tour::span("town plan", || self.plan(gfx, eye));
        let frustum = Frustum::new(Mat4::from_cols_array_2d(&gfx.camera3d.view_proj()));
        self.loads = self.loads.wrapping_add(1);
        if self.loads.is_multiple_of(FORGETTING) {
            crate::app::tour::span("town forget", || self.forget(gfx, eye));
        }
        let (mut has_worked, mut is_close) = (false, false);
        for i in 0..self.far.len() {
            if let Some(made) = self.far[i].finished() {
                is_close |= self.is_close(eye, made.building.spec);
                crate::app::tour::span("town put up far", || self.put_up(gfx, made));
                has_worked = true;
            }
            if !self.far[i].is_busy() {
                let is_missing = |h: &House<'_>| !self.ordered.contains(&h.lot.spec);
                if let Some(spec) = self.nearest(eye, VIEW, is_missing, |_| true) {
                    self.ordered.insert(spec);
                    self.far[i].begin(spec);
                }
            }
        }

        if self.arriving.is_none() {
            self.arriving = self.near.finished();
        }
        if self.arriving.is_some() {
            if let Some(spec) = crate::app::tour::span("town add parts", || self.add_parts(gfx)) {
                is_close |= self.is_close(eye, spec);
            }
            has_worked = true;
        }
        if !self.near.is_busy() && self.arriving.is_none() {
            let model = |h: &House<'_>| self.models.get(&h.lot.spec);
            let is_missing = |h: &House<'_>| model(h).is_some_and(|m| m.copies.is_none());
            let is_seen = |h: &House<'_>| {
                let bounds = model(h).map(|m| hidden::placed(m.bounds, &self.lot_place(h)));
                bounds.is_some_and(|bounds| frustum.sees(bounds))
            };
            let next = self.nearest(eye, NEAR + AHEAD, is_missing, is_seen);
            if let Some(spec) = next {
                self.near.begin((spec, std::mem::take(&mut self.forgotten)));
            }
        }

        crate::app::tour::span("town light quiet", || self.light_quiet_houses(eye));

        (has_worked, is_close)
    }

    /// Whether a house of `spec` stands within [`CASTING`] of `eye`.
    fn is_close(&self, eye: Vec3, spec: Spec) -> bool {
        self.houses(eye)
            .any(|h| h.lot.spec == spec && h.distance < CASTING)
    }

    /// Choose the windows of quiet houses whose models came in.
    fn light_quiet_houses(&mut self, eye: Vec3) {
        let is_new = |a: &Address| self.city.is_quiet(*a) && !self.lone.contains_key(a);
        let quiet = self.houses(eye).filter(|h| is_new(&h.address()));
        let found = quiet.filter_map(|house| {
            let (model, address) = (self.models.get(&house.lot.spec)?, house.address());
            let seed = self.city.number(address).cast_unsigned();

            Some((address, lamps::pick(&model.lone, seed)))
        });
        let found: Vec<_> = found.collect();
        self.lone.extend(found);
    }

    /// At night: put out lone windows that someone at `eye` comes close to while they are in view. They
    /// stay dark.
    pub fn put_out(&mut self, eye: Vec3, frustum: &Frustum) {
        let is_lit = |h: &Standing<'_>| self.lone_window(h.address).is_some();
        if !self
            .standing(eye, false)
            .any(|h| h.distance < SHY && is_lit(&h))
        {
            return;
        }

        let houses: Vec<_> = self.standing(eye, false).collect();
        let bodies = bodies(&houses, eye);
        let is_noticed = |house: &&Standing<'_>| {
            self.lone_window(house.address).is_some_and(|window| {
                let [middle, front] =
                    [window.middle, window.front].map(|p| house.place.transform_point3(p));
                let spot = [middle; 2];

                middle.distance(eye) < SHY
                    && (eye - middle).dot(front - middle) > 0.0
                    && frustum.sees(spot)
                    && !is_hidden(spot, &bodies, eye)
            })
        };
        let noticed: Vec<_> = houses
            .iter()
            .filter(is_noticed)
            .map(|h| h.address)
            .collect();
        for address in noticed {
            if let Some(Some(window)) = self.lone.get_mut(&address) {
                window.lamp = lamps::NONE;
            }
        }
    }

    /// The lone window of a house, if that is still lit.
    fn lone_window(&self, address: Address) -> Option<LoneWindow> {
        let window = self.lone.get(&address).copied().flatten();

        window.filter(|window| window.lamp != lamps::NONE)
    }

    /// The number of a house for its lamps: see [`City::number`] and [`lamps::QUIET`].
    fn number(&self, address: Address) -> i32 {
        match self.lone.get(&address) {
            Some(Some(window)) => lamps::QUIET + i32::from(window.lamp),
            _ => self.city.number(address),
        }
    }

    /// The spec of the house closest to `eye` that is `wanted`, up to `reach` metres away, among those
    /// that come `first` if there are any. The home comes before all wherever it stands: the camera
    /// circling it is further from it than from houses behind the camera.
    fn nearest(
        &self,
        eye: Vec3,
        reach: f32,
        wanted: impl Fn(&House<'_>) -> bool,
        first: impl Fn(&House<'_>) -> bool,
    ) -> Option<Spec> {
        let wanted = self.houses(eye).filter(|h| h.distance < reach && wanted(h));
        let rank = |h: &House<'_>| (h.address() != self.home, !first(h));
        let nearest = wanted.min_by(|a, b| {
            let order = rank(a).cmp(&rank(b));
            order.then(a.distance.total_cmp(&b.distance))
        });

        nearest.map(|h| h.lot.spec)
    }

    /// Forget what is out of reach of `eye`: models of houses that stand on no block in reach, the
    /// copies of houses further away than [`KEPT`], and the parts that no copies use any longer. Parts
    /// are only forgotten while the near thread has no order, so none of its copies may use them; it
    /// hears of them with the next one.
    fn forget(&mut self, gfx: &mut Graphics, eye: Vec3) {
        let sites = self.blocks.values().flat_map(|block| &block.sites);
        let in_reach: HashSet<Spec> = sites.map(|site| site.lot.spec).collect();
        let near = self.houses(eye).filter(|h| h.distance < KEPT);
        let near: HashSet<Spec> = near.map(|h| h.lot.spec).collect();
        let gone = self.models.keys().copied();
        let gone: Vec<Spec> = gone.filter(|spec| !in_reach.contains(spec)).collect();
        for spec in &gone {
            if let Some(model) = self.models.remove(spec) {
                self.dropped |= model.copies.is_some();
                self.ordered.remove(spec);
                for part in &model.far {
                    self.uncount(part);
                }
                model.free(gfx);
            }
        }
        for (spec, model) in &mut self.models {
            if !near.contains(spec) && model.copies.take().is_some() {
                model.full = None;
                self.dropped = true;
            }
        }
        // Parts can only have fallen out of use if copies went.
        if !self.dropped || self.near.is_busy() || self.arriving.is_some() {
            return;
        }
        self.dropped = false;

        let copies = self.models.values().filter_map(|m| m.copies.as_ref());
        let copies = copies.flatten().flat_map(|pieces| &pieces.copies);
        let unused = unused(&self.parts, copies);
        for number in &unused {
            if let Some(part) = self.parts[*number as usize].take() {
                self.uncount(&part);
                part.free(gfx);
            }
        }
        if !gone.is_empty() || !unused.is_empty() {
            log::info!(
                "forgot {} types of house and {} parts out of reach",
                gone.len(),
                unused.len()
            );
        }
        self.forgotten.extend(unused);
    }

    /// Plan blocks that came into reach, and forget those that are out of it. Blocks are kept one
    /// further than they are planned, so that walking along the edge does not plan them again and
    /// again.
    fn plan(&mut self, gfx: &mut Graphics, eye: Vec3) {
        let at = (Vec2::new(eye.x, eye.z) + self.middle) / BLOCK;
        let [x, z] = [at.x, at.y].map(crate::units::cell);
        let reach = crate::units::cell(VIEW / BLOCK) + 1;
        let near = |b: &[i32; 2], reach: i32| {
            let away = [b[0] - self.home.block[0] - x, b[1] - self.home.block[1] - z];
            away.iter().all(|d| d.abs() <= reach)
        };
        self.blocks.retain(|block, content| {
            let is_near = near(block, reach + 1);
            if !is_near {
                gfx.remove_texture(content.glow);
            }

            is_near
        });

        if let Some((block, planned)) = self.planner.finished()
            && near(&block, reach + 1)
            && !self.blocks.contains_key(&block)
        {
            let glow = glow::upload(gfx, &planned.glow);
            let Planned {
                sites, lanterns, ..
            } = planned;
            self.blocks.insert(
                block,
                Block {
                    sites,
                    lanterns,
                    glow,
                },
            );
        }
        if self.planner.is_busy() {
            return;
        }

        // The nearest missing one, ring by ring.
        let square = (-reach..=reach).flat_map(|dz| (-reach..=reach).map(move |dx| [dx, dz]));
        let missing = square
            .map(|[dx, dz]| [self.home.block[0] + x + dx, self.home.block[1] + z + dz])
            .filter(|block| !self.blocks.contains_key(block));
        let ring = |b: &[i32; 2]| {
            let away = [b[0] - self.home.block[0] - x, b[1] - self.home.block[1] - z];
            (
                away[0].abs().max(away[1].abs()),
                away[0].abs() + away[1].abs(),
            )
        };
        if let Some(block) = missing.min_by_key(ring) {
            self.planner.begin(block);
        }
    }

    /// Put up a new model as a box.
    fn put_up(&mut self, gfx: &mut Graphics, made: MadeFar) {
        let MadeFar {
            building,
            chunks,
            fittings,
            lone,
            outlines,
            land,
            aerials,
            plates,
            ..
        } = made;
        for chunk in &chunks {
            self.count(chunk);
        }
        let model = Model {
            far: chunks.iter().map(|chunk| upload(gfx, chunk)).collect(),
            bounds: hidden::around_all(&outlines),
            outlines,
            land: (gfx.create_mesh(&land.0, &land.1), site(&building)),
            aerials: aerials::upload(gfx, &aerials),
            plates,
            fittings: fittings.map(|f| fittings::upload_prepared(gfx, f)),
            lone,
            copies: None,
            full: None,
            building,
        };
        self.models.insert(model.building.spec, model);
    }

    /// Send what fits into this frame of the parts that are [arriving](Self::arriving) to the GPU.
    /// Returns the house whose copies could be put up as the last of their parts arrived, if they were.
    fn add_parts(&mut self, gfx: &mut Graphics) -> Option<Spec> {
        let mut budget = UPLOADS;
        while budget > 0 {
            let Some((number, chunk)) = self.arriving.as_mut()?.2.pop() else {
                break;
            };
            self.count(&chunk);
            budget = budget.saturating_sub(kit::size(&chunk).iter().sum());
            let number = number as usize;
            if self.parts.len() <= number {
                self.parts.resize_with(number + 1, || None);
            }
            debug_assert!(self.parts[number].is_none(), "part {number} is there");
            self.parts[number] = Some(upload(gfx, &chunk));
        }
        if !self.arriving.as_ref()?.2.is_empty() {
            return None;
        }

        let (full, copies, _) = self.arriving.take()?;
        let spec = full.spec;
        let bounds = |number| self.parts.get(number as usize)?.as_ref().map(|p| p.bounds);
        let pieces = copies.into_iter().map(|copies| Pieces::new(copies, bounds));
        let pieces = pieces.collect();
        if let Some(model) = self.models.get_mut(&spec) {
            model.copies = Some(pieces);
            model.full = Some(full);
        }

        let [texture, mesh] = self.bytes.map(|b| b / 1000);
        log::info!(
            "{} types of house, {} parts: {texture} kB of texture, {mesh} kB of mesh",
            self.models.len(),
            self.parts.iter().flatten().count()
        );

        Some(spec)
    }

    /// Note the size of a chunk.
    fn count(&mut self, chunk: &Chunk) {
        let size = kit::size(chunk);
        self.bytes = [0, 1].map(|i| self.bytes[i] + size[i]);
    }

    /// Note that `loaded` is no longer on the GPU.
    fn uncount(&mut self, loaded: &Loaded) {
        self.bytes = [0, 1].map(|i| self.bytes[i] - loaded.bytes[i]);
    }

    /// If another house is nearer to `place` than the home, make it the home. Returns that house and
    /// where its middle was in the world, which is now the origin.
    pub fn move_home(&mut self, place: Vec3) -> Option<(Building, Vec3)> {
        let nearest = nearer_home(self.houses(place).collect(), self.home)?;
        // In full, as one walks through it. Until the near thread has made that, the old one will do.
        let model = self.models.get(&nearest.lot.spec)?;
        let mut building = Building::clone(model.full.as_ref()?);
        building.turn(nearest.lot.turn);
        let (middle, home) = (nearest.lot.middle, nearest.address());
        let moved = self.corner(home.block) + middle;
        self.home = home;
        self.middle = middle;

        Some((building, Vec3::new(moved.x, 0.0, moved.y)))
    }

    /// Where the lanterns near `eye` stand, and the share of their pixels to draw.
    pub fn lanterns(&self, eye: Vec3) -> Vec<(Mat4, f32)> {
        let [reach, fading] = LANTERNS;
        let places = self.blocks.iter().flat_map(|(block, content)| {
            let place = self.place(*block);
            content.lanterns.iter().map(move |lantern| place * *lantern)
        });

        places
            .map(|place| {
                let away = place.w_axis.truncate().distance(eye);
                (place, ((reach - away) / fading).min(1.0))
            })
            .filter(|(_, share)| *share > 0.0)
            .collect()
    }

    /// The house numbers near `eye`.
    pub fn plates(&self, eye: Vec3) -> Vec<Plate> {
        let [reach, fading] = PLATES;
        let near = |house: &Standing<'_>| house.distance < reach;
        let houses = self.standing(eye, false).filter(near);
        let plates = houses.flat_map(
            |Standing {
                 model,
                 place,
                 address,
                 ..
             }| {
                let house = number_for_lamps(self.city.number(address));
                model.plates.iter().map(move |plate| {
                    let place = place * plate.place;
                    let away = place.w_axis.truncate().distance(eye);
                    Plate {
                        place,
                        house,
                        share: ((reach - away) / fading).min(1.0),
                        ..*plate
                    }
                })
            },
        );

        plates.filter(|plate| plate.share > 0.0).collect()
    }

    /// The number of the home for its lamps, see [`Self::number`].
    pub fn home_number(&self) -> i32 {
        self.number(self.home)
    }

    /// From the lot of `house` to the world.
    fn lot_place(&self, house: &House<'_>) -> Mat4 {
        self.place(house.block) * house.lot.place()
    }

    /// From a block to the world.
    fn place(&self, block: [i32; 2]) -> Mat4 {
        let corner = self.corner(block);

        Mat4::from_translation(Vec3::new(corner.x, 0.0, corner.y))
    }

    /// Draw all houses in view or whose shadow may be, with the sun or moon `toward` there. Of the home
    /// only the pixels that its own zones do not take, the share `handed`, see [`kept`]. `adapted` is
    /// how used to the light indoors the eye is. Aerials are drawn with `aerial`, and a pixel of the picture is so many metres wide a
    /// metre away.
    ///
    /// shortcut: hands every copy to the painter each frame; keep them on the GPU once the number of
    /// near houses grows.
    pub fn draw(
        &self,
        painter: &mut Painter<'_>,
        (eye, frustum): (Vec3, &Frustum),
        toward: Vec3,
        (handed, adapted): (f32, f32),
        ((aerial, pixel), fitting): ((MaterialId, f32), MaterialId),
    ) {
        let houses: Vec<_> = self.standing(eye, handed >= 1.0).collect();
        let bodies = bodies(&houses, eye);
        let is_seen = |bounds| frustum.sees(bounds) && !is_hidden(bounds, &bodies, eye);
        let (mut drawn, mut copies) = (0, 0);
        for house in houses.iter().filter(|h| !h.is_open) {
            let is_house_seen = is_seen(house.bounds);

            if let Some(mesh) = house.model.aerials.filter(|_| is_house_seen) {
                aerials::draw(painter, (mesh, aerial), house.place, pixel);
            }
            let number = number_for_lamps(self.number(house.address));
            let is_home = house.address == self.home;
            let kept = if is_home { kept(handed) } else { 1.0 };
            let [reach, fading] = PLATES;
            let near = ((reach - house.distance) / fading).min(1.0);
            if let Some(made) = house.model.fittings.filter(|_| is_house_seen && near > 0.0) {
                made.draw(painter, fitting, house.place, [near, number]);
            }
            for block in house.drawn((eye, frustum, toward), &bodies) {
                if !block.is_drawn {
                    continue;
                }

                drawn += 1;
                let parts = house.model.copies.as_ref();
                let shown = block.share.min(kept);
                if let Some(pieces) = parts.map(|p| &p[block.number]).filter(|_| shown > 0.0) {
                    copies += pieces.copies.len();
                    let tint = [adapted, shown, number];
                    // Their glass would keep the sun out of the rooms that come in.
                    let has_glass = !is_home || handed <= 0.0;
                    for cell in &pieces.cells {
                        let is_unseen =
                            is_unseen(cell, &house.place, block.is_seen, (&bodies, eye));
                        let copies = &pieces.copies[cell.copies.clone()];
                        let how = (has_glass, is_unseen);
                        self.draw_parts(painter, copies, house.place, tint, how);
                    }
                }
                let far = &house.model.far[block.number];
                if let Some(mesh) = far.meshes.solid.filter(|_| block.share < 1.0) {
                    let tint = [adapted, block.share, number, VIEW];
                    let box_ = MeshInstance::new(house.place.to_cols_array_2d(), tint);
                    painter.mesh_textured(mesh, box_, self.plain, far.meshes.texture);
                }
            }
        }

        log::trace!("{drawn} blocks drawn; {copies} copies of parts");
    }

    /// Every [`TALLY`]th frame, log what [`Self::draw`] draws with the same arguments, if debug
    /// logging is on. Otherwise it costs nothing.
    pub fn tally(&self, (eye, frustum): (Vec3, &Frustum), toward: Vec3, handed: f32) {
        let frame = self.frames.get();
        self.frames.set(frame.wrapping_add(1));
        if !frame.is_multiple_of(TALLY) || !log::log_enabled!(log::Level::Debug) {
            return;
        }

        let houses: Vec<_> = self.standing(eye, handed >= 1.0).collect();
        let bodies = bodies(&houses, eye);
        let mut tally = Tally::default();
        for house in houses.iter().filter(|h| !h.is_open) {
            let kept = if house.address == self.home {
                kept(handed)
            } else {
                1.0
            };
            self.tally_house(&mut tally, (house, kept), (eye, frustum, toward), &bodies);
        }

        let Tally {
            boxes,
            from_parts,
            copies,
            parts,
            triangles,
            out_of_view,
            hidden,
        } = tally;
        log::debug!(
            "{boxes} blocks as boxes, {from_parts} from parts: {copies} copies of {} parts, \
             {triangles} triangles; {out_of_view} copies out of view and {hidden} hidden skipped",
            parts.len()
        );
    }

    /// Count the blocks of `house` the way [`Self::draw`] draws them, seen from `eye` with the sun or
    /// moon `toward` there and `bodies` in front. Its parts take at most the share `kept` of its pixels.
    fn tally_house(
        &self,
        tally: &mut Tally,
        (house, kept): (&Standing<'_>, f32),
        (eye, frustum, toward): (Vec3, &Frustum, Vec3),
        bodies: &[Bounds],
    ) {
        for block in house.drawn((eye, frustum, toward), bodies) {
            let drawn = block.share.min(kept);
            let is_in_view = frustum.sees(block.outline.bounds);
            if let Some(pieces) = house
                .model
                .copies
                .as_ref()
                .map(|parts| &parts[block.number])
            {
                if drawn > 0.0 {
                    tally.from_parts += 1;
                    for cell in &pieces.cells {
                        let copies = &pieces.copies[cell.copies.clone()];
                        if is_unseen(cell, &house.place, block.is_seen, (bodies, eye)) {
                            tally.skip(copies.len(), !block.is_seen && !is_in_view);
                            continue;
                        }
                        tally.copies += copies.len();
                        for copy in copies {
                            tally.parts.insert(copy.part);
                            tally.triangles += self.part(copy).map_or(0, |part| part.triangles);
                        }
                    }
                } else if share(block.distance, true) > 0.0 {
                    tally.skip(pieces.copies.len(), !is_in_view);
                }
            }
            let far = &house.model.far[block.number];
            if block.is_drawn && block.share < 1.0 && far.meshes.solid.is_some() {
                tally.boxes += 1;
                tally.triangles += far.triangles;
            }
        }
    }

    /// All houses in reach of `eye` that are loaded. The home is open if it `has_rooms`.
    fn standing(&self, eye: Vec3, has_rooms: bool) -> impl Iterator<Item = Standing<'_>> {
        let houses = self.houses(eye).filter(|h| h.distance < VIEW);

        houses.filter_map(move |house| {
            let model = self.models.get(&house.lot.spec)?;
            let place = self.lot_place(&house);
            let address = house.address();

            Some(Standing {
                model,
                place,
                address,
                bounds: hidden::placed(model.bounds, &place),
                distance: house.distance,
                is_open: address == self.home && has_rooms,
            })
        })
    }

    /// Draw a block of a house at `place` from its parts. With them go how used to the light indoors the
    /// eye is, the share of pixels to draw, and the number of the house. Their glass keeps the sun out
    /// if it `has_glass`. If they are `unseen`, they only cast shadows.
    fn draw_parts(
        &self,
        painter: &mut Painter<'_>,
        copies: &[Copy],
        place: Mat4,
        [adapted, share, number]: [f32; 3],
        (has_glass, is_unseen): (bool, bool),
    ) {
        for copy in copies {
            let Some(part) = self.part(copy).map(|part| &part.meshes) else {
                continue;
            };
            let model = (place * copy.place).to_cols_array_2d();
            let copy = MeshInstance::new(model, [adapted, share, number, f32::from(copy.lamp)])
                .with_params(copy.colours.map(f32::from));
            if is_unseen {
                // Open surfaces cast no shadows.
                if let Some(mesh) = part.solid {
                    painter.mesh_ex(mesh, copy, self.materials.unseen);
                }
            } else {
                if let Some(mesh) = part.solid {
                    painter.mesh_textured(mesh, copy, self.materials.solid, part.texture);
                }
                if let Some(mesh) = part.open {
                    painter.mesh_textured(mesh, copy, self.materials.open, part.texture);
                }
            }
            if let Some(mesh) = part.glazing.filter(|_| has_glass) {
                painter.mesh_ex(mesh, copy, self.materials.blind);
            }
        }
    }

    /// The part `copy` is of, unless it was forgotten.
    fn part(&self, copy: &Copy) -> Option<&Loaded> {
        self.parts.get(copy.part as usize).and_then(Option::as_ref)
    }

    /// Draw the land in view.
    pub fn draw_land(
        &self,
        painter: &mut Painter<'_>,
        (eye, frustum): (Vec3, &Frustum),
        (material, horizon): (MaterialId, f32),
        adapted: f32,
    ) {
        /// What to tell the shader about a service road: an endless building without any doors.
        const LANE: [f32; 4] = [1000.0, 0.0, 2000.0, 0.0];
        let mut draw = |mesh, place: Mat4, block: [i32; 2], params| {
            let Some(Block { glow, .. }) = self.blocks.get(&block) else {
                return;
            };
            let pattern = pattern(block) - self.corner(block);
            let tint = [adapted, pattern.x, pattern.y, horizon];
            let land = MeshInstance::new(place.to_cols_array_2d(), tint);
            painter.mesh_textured(mesh, land.with_params(params), material, *glow);
        };
        for block in self.blocks.keys() {
            let corner = self.corner(*block);
            if frustum.sees([corner, corner + BLOCK].map(|p| Vec3::new(p.x, 0.0, p.y))) {
                let [x, z] = *block;
                let roads = [x, x + 1, z, z + 1].map(|line| Road::at(line).lane);
                let below = Mat4::from_translation(Vec3::Y * -0.06);
                draw(self.streets, self.place(*block) * below, *block, roads);
            }
        }
        for house in self.houses(eye).filter(|h| h.distance < VIEW) {
            let Some(model) = self.models.get(&house.lot.spec) else {
                continue;
            };
            let place = self.lot_place(&house);
            if frustum.sees(house.land.map(|p| Vec3::new(p.x, 0.0, p.y))) {
                // A touch below the floors at street level, which would flicker with it otherwise.
                let below = Mat4::from_translation(Vec3::Y * -0.02);
                draw(model.land.0, place * below, house.block, model.land.1);
            }
            for lane in lanes(&house, &model.building) {
                draw(self.lane, place * lane, house.block, LANE);
            }
        }
    }

    /// Remove everything from the GPU.
    pub fn clear(self, gfx: &mut Graphics) {
        for model in self.models.into_values() {
            model.free(gfx);
        }
        for part in self.parts.into_iter().flatten() {
            part.free(gfx);
        }
        for mesh in [self.streets, self.lane] {
            gfx.remove_mesh(mesh);
        }
        for block in self.blocks.into_values() {
            gfx.remove_texture(block.glow);
        }
    }
}

impl Loaded {
    /// Remove it from the GPU.
    fn free(self, gfx: &mut Graphics) {
        self.meshes.free(gfx);
    }
}

impl Model {
    /// Remove it from the GPU, but for the parts its copies use.
    fn free(self, gfx: &mut Graphics) {
        if let Some(fittings) = self.fittings {
            fittings.free(gfx);
        }
        for mesh in [Some(self.land.0), self.aerials].into_iter().flatten() {
            gfx.remove_mesh(mesh);
        }
        for part in self.far {
            part.free(gfx);
        }
    }
}

/// A worker that plans the blocks of `city`. It keeps what it found out about the blocks around the
/// last ones, as each block needs those of its eight neighbours.
fn planner(city: City) -> Worker<[i32; 2], ([i32; 2], Planned)> {
    /// Blocks it keeps at most before it forgets those far from the one asked for.
    const KEPT: usize = 400;
    let mut known: HashMap<[i32; 2], (Vec<Site>, Vec<Mat4>)> = HashMap::new();

    Worker::new("blocks", move |block: [i32; 2]| {
        if known.len() > KEPT {
            known.retain(|b, _| (b[0] - block[0]).abs().max((b[1] - block[1]).abs()) <= 2);
        }
        let mut lamps = Vec::new();
        for [x, z] in (-1..=1).flat_map(|z| [-1, 0, 1].map(|x| [x, z])) {
            let next = [block[0] + x, block[1] + z];
            let (_, places) = known.entry(next).or_insert_with(|| {
                let sites: Vec<_> = city.block(next).into_iter().map(Site::new).collect();
                let places = block_lanterns(next, &sites);
                (sites, places)
            });
            let off = Vec3::new(float(x), 0.0, float(z)) * BLOCK;
            lamps.extend(places.iter().map(|place| lanterns::lamp(place) + off));
        }
        let (sites, lanterns) = &known[&block];

        (
            block,
            Planned {
                sites: sites.clone(),
                lanterns: lanterns.clone(),
                glow: glow::picture(&lamps),
            },
        )
    })
}

impl<'a> Standing<'a> {
    /// The boxes of its blocks in the world, each with the metres from `eye` to it.
    fn blocks(&self, eye: Vec3) -> impl Iterator<Item = (Outline, f32)> + use<'a> {
        blocks(
            &self.model.outlines,
            (self.place, self.bounds, self.distance),
            eye,
        )
    }

    /// Its blocks as [`Town::draw`] draws them, seen from `eye` through `frustum` with the sun or moon
    /// `toward` there and `bodies` in front.
    fn drawn<'b>(
        &'b self,
        (eye, frustum, toward): (Vec3, &'b Frustum, Vec3),
        bodies: &'b [Bounds],
    ) -> impl Iterator<Item = Showing> + 'b {
        let is_seen = move |bounds| frustum.sees(bounds) && !is_hidden(bounds, bodies, eye);
        // Also true for all in view.
        let is_shading = move |bounds| frustum.sees(with_shadow(bounds, toward));
        let is_house_seen = is_seen(self.bounds);
        let is_house_shading = is_shading(self.bounds);
        // shortcut: draws hidden blocks of houses further away, as boxes; ask for each of them once
        // boxes cost more than the 35 µs per frame that this takes between Twin Towers.
        let is_mixed = self.model.outlines.len() > 1 && self.distance < NEAR;

        let blocks = self.blocks(eye).enumerate();
        blocks.map(move |(number, (outline, distance))| {
            let is_seen = is_house_seen && (!is_mixed || is_seen(outline.bounds));
            let is_drawn = is_house_shading && is_shading(outline.bounds);
            let has_parts = self.model.copies.is_some() && is_drawn;
            Showing {
                number,
                outline,
                distance,
                is_seen,
                is_drawn,
                share: if has_parts {
                    share(distance, is_seen)
                } else {
                    0.0
                },
            }
        })
    }
}

/// A block of a house, as [`Town::draw`] draws it.
struct Showing {
    /// Its number in the house.
    number: usize,
    /// Its box in the world.
    outline: Outline,
    /// Metres from the eye to it.
    distance: f32,
    /// Whether one may see it: in view, and not hidden by houses in front.
    is_seen: bool,
    /// Whether it is drawn at all: it is in view or casts shadows into it.
    is_drawn: bool,
    /// The share of its pixels drawn from parts, the rest as a box; 0 if it has no parts yet.
    share: f32,
}

/// `outlines` of a house at `place`, each with the metres from `eye` to it. `bounds` is the box around
/// all of them there, and `distance` how far away the land of the house is, which is also that of its
/// nearest block.
fn blocks(
    outlines: &[Outline],
    (place, bounds, distance): (Mat4, Bounds, f32),
    eye: Vec3,
) -> impl Iterator<Item = (Outline, f32)> {
    let whole = flat_distance(bounds, eye);

    outlines.iter().map(move |outline| {
        let outline = outline.placed(&place);
        // In this order nothing is rounded for a house of one block.
        let further = flat_distance(outline.bounds, eye) - whole;
        (outline, distance + further)
    })
}

/// The share of its pixels for which a block is drawn from its parts; the box fills the others. 0 if the
/// box is enough, as it is for its shadow alone, unless one stands right before it.
fn share(distance: f32, is_seen: bool) -> f32 {
    if is_seen {
        ((NEAR - distance) / FADING).clamp(0.0, 1.0)
    } else {
        f32::from(u8::from(distance < NEAR_UNSEEN))
    }
}

/// The share of the pixels of the home that its parts may take while the share `handed` is drawn from its
/// own zones. These take the others of the same pattern, see `is_there` in `rooms.wgsl`.
fn kept(handed: f32) -> f32 {
    1.0 - handed
}

/// What hides others: the bodies of the nearest blocks of `houses`, unless one can look into them.
fn bodies(houses: &[Standing<'_>], eye: Vec3) -> Vec<Bounds> {
    let close = houses
        .iter()
        .filter(|h| h.distance < HIDING.1 && !h.is_open);

    nearest_bodies(close.flat_map(|h| h.blocks(eye)))
}

/// The bodies of the nearest of `blocks`, which come with their distance.
fn nearest_bodies(blocks: impl Iterator<Item = (Outline, f32)>) -> Vec<Bounds> {
    let (most, reach) = HIDING;
    let bodies = blocks.filter(|(_, distance)| *distance < reach);
    let bodies = bodies.filter_map(|(outline, distance)| Some((distance, outline.body?)));
    let mut bodies: Vec<_> = bodies.collect();
    bodies.sort_by(|a, b| a.0.total_cmp(&b.0));

    bodies
        .into_iter()
        .take(most)
        .map(|(_, body)| body)
        .collect()
}

/// Whether the copies in `cell` of a block of a house at `place` only cast shadows: the block is not
/// seen, or one of `bodies` hides the cell from `eye`.
fn is_unseen(
    cell: &Cluster,
    place: &Mat4,
    is_seen: bool,
    (bodies, eye): (&[Bounds], Vec3),
) -> bool {
    !is_seen || is_hidden(hidden::placed(cell.bounds, place), bodies, eye)
}

impl Pieces {
    /// `copies` in cells of [`CELL`]. `bounds` gives the box around a part by its number, if it is
    /// there.
    fn new(copies: Vec<Copy>, bounds: impl Fn(u32) -> Option<Bounds>) -> Self {
        let mut keyed: Vec<_> = copies
            .into_iter()
            .map(|copy| {
                let place = copy.place.w_axis.truncate();
                let around = bounds(copy.part).map_or([place; 2], |b| turned(b, &copy.place));
                let middle = (around[0] + around[1]) * 0.5;
                ((middle / CELL).floor().as_ivec3().to_array(), around, copy)
            })
            .collect();
        keyed.sort_by_key(|(cell, ..)| *cell);

        let mut cells: Vec<Cluster> = Vec::new();
        for (i, (cell, around, _)) in keyed.iter().enumerate() {
            let is_same = i > 0 && keyed[i - 1].0 == *cell;
            match cells.last_mut() {
                Some(last) if is_same => {
                    last.copies.end = i + 1;
                    last.bounds = [last.bounds[0].min(around[0]), last.bounds[1].max(around[1])];
                }
                _ => cells.push(Cluster {
                    bounds: *around,
                    copies: i..i + 1,
                }),
            }
        }

        Self {
            copies: keyed.into_iter().map(|(_, _, copy)| copy).collect(),
            cells,
        }
    }
}

/// The box around `bounds` where `place` takes it, which may turn it any way.
fn turned([low, high]: Bounds, place: &Mat4) -> Bounds {
    let corner = |i: u8| Vec3::select(BVec3::new(i & 1 > 0, i & 2 > 0, i & 4 > 0), high, low);
    let corners = (0..8).map(|i| place.transform_point3(corner(i)));

    corners.fold([Vec3::MAX, Vec3::MIN], |[low, high], p| {
        [low.min(p), high.max(p)]
    })
}

/// Whether one of `bodies` hides all within `bounds` from `eye`.
fn is_hidden(bounds: Bounds, bodies: &[Bounds], eye: Vec3) -> bool {
    bodies.iter().any(|b| hidden::is_behind(bounds, *b, eye))
}

/// How far `eye` is from a box in metres, seen from above.
fn flat_distance([low, high]: Bounds, eye: Vec3) -> f32 {
    let flat = |p: Vec3| Vec2::new(p.x, p.z);

    flat(eye).clamp(flat(low), flat(high)).distance(flat(eye))
}

/// The box around a house within `bounds` and its shadow, down to the ground. The sun or moon is
/// `toward` there.
fn with_shadow([low, high]: Bounds, toward: Vec3) -> Bounds {
    let off = toward * (-high.y.max(0.0) / toward.y);

    [low.min(low + off), high.max(high + off)]
}

/// Where the pattern of the ground starts on a block: it goes on from one to the next, and only
/// repeats where nobody can see it.
fn pattern(block: [i32; 2]) -> Vec2 {
    Vec2::from(block.map(|b| float(b.rem_euclid(16)))) * BLOCK
}

/// The pieces of service road on both sides of a lot, from a metre of road to the space of its house.
fn lanes(house: &House<'_>, building: &Building) -> impl Iterator<Item = Mat4> {
    let (lot, plot) = (house.lot, house.plot);
    let facade = metres(building.outline().size().z) * -0.5;
    let is_straight = building.bend.kinks().next().is_none();
    let ends = [
        (plot.low.x - lot.lanes[0], lot.lanes[0]),
        (plot.high.x, lot.lanes[1]),
    ];

    ends.into_iter()
        .filter(move |_| is_straight)
        .map(move |(from, length)| {
            Mat4::from_translation(Vec3::new(from, -0.01, facade))
                * Mat4::from_scale(Vec3::new(length, 1.0, 1.0))
        })
}

/// All lanterns on a block: along its streets and in front of its houses.
fn block_lanterns(block: [i32; 2], sites: &[Site]) -> Vec<Mat4> {
    let yards = sites.iter().flat_map(|Site { lot, .. }| {
        let design = Design::of(lot.spec);
        let bend = design.bend(lot.spec.sections);
        let places = lanterns::places(&design, lot.spec.sections, &bend);
        places.into_iter().map(|lantern| lot.place() * lantern)
    });

    street_lanterns(block, sites).chain(yards).collect()
}

/// The lanterns on the four pavements of a block, but not in the way of cars.
fn street_lanterns(block: [i32; 2], sites: &[Site]) -> impl Iterator<Item = Mat4> {
    /// The grid line along each side, as its axis and which of the two it is: that where `z` is
    /// highest, then always a quarter on.
    const SIDES: [[usize; 2]; 4] = [[1, 1], [0, 0], [1, 0], [0, 1]];
    let drives: Vec<Vec2> = sites.iter().flat_map(drives).collect();
    let places = (0_u8..).zip(SIDES).flat_map(move |(turn, [axis, end])| {
        let line = block[axis] + [0, 1][end];
        // At the kerb, with the lamp over the road.
        let off = BLOCK * 0.5 - Road::at(line).lane - 0.5;
        (0_u8..8).map(move |i| {
            let along = (f32::from(i) + 0.5) * APART - BLOCK * 0.5;
            (
                city::turned(Vec2::new(along, off), turn) + BLOCK * 0.5,
                turn,
            )
        })
    });

    places
        .filter(move |(foot, _)| drives.iter().all(|d| d.distance(*foot) > 6.0))
        .map(|(foot, turn)| city::placed(foot, turn))
}

/// Where the service road of a lot ends, within the block.
fn drives(site: &Site) -> [Vec2; 2] {
    /// From the facade to the middle of the service road, in metres.
    const MIDDLE: f32 = 9.5;
    let Site { lot, plot, .. } = site;
    let off = plot.low.y + plot.front - MIDDLE;

    [plot.low.x - lot.lanes[0], plot.high.x + lot.lanes[1]]
        .map(|x| lot.middle + city::turned(Vec2::new(x, off), lot.turn))
}

/// The box around the meshes of `chunk`.
fn bounds_of(chunk: &Chunk) -> Bounds {
    let meshes = [&chunk.solid, &chunk.open, &chunk.glazing];
    let corners = meshes
        .into_iter()
        .flat_map(|m| &m.vertices)
        .map(|v| v.position);

    corners.fold([Vec3::MAX, Vec3::MIN], |[low, high], p| {
        [low.min(p), high.max(p)]
    })
}

/// The numbers of the `parts` on the GPU that none of `copies` is of.
fn unused<'a>(parts: &[Option<Loaded>], copies: impl Iterator<Item = &'a Copy>) -> Vec<u32> {
    let mut used = vec![false; parts.len()];
    for copy in copies {
        if let Some(used) = used.get_mut(copy.part as usize) {
            *used = true;
        }
    }
    let unused = (0_u32..).zip(parts.iter().zip(used));

    unused
        .filter(|(_, (part, used))| part.is_some() && !used)
        .map(|(number, _)| number)
        .collect()
}

/// The lowest corner of `block` in the world, whose origin is the middle of the house `home`, which
/// stands at `middle` in its block.
fn corner((home, middle): (Address, Vec2), block: [i32; 2]) -> Vec2 {
    let away = [0, 1].map(|i| float(block[i] - home.block[i]));

    Vec2::from(away) * BLOCK - middle
}

/// Of `houses`, the one to make the home instead of `home`: the nearest, if it is nearer by
/// [`RELUCTANCE`], so that the home does not change back and forth along the line between two.
fn nearer_home(houses: Vec<House<'_>>, home: Address) -> Option<House<'_>> {
    let is_home = |h: &House<'_>| h.address() == home;
    let now = houses
        .iter()
        .find(|h| is_home(h))
        .map_or(f32::MAX, |h| h.distance);
    let nearest = houses
        .into_iter()
        .min_by(|a, b| a.distance.total_cmp(&b.distance))?;

    (!is_home(&nearest) && nearest.distance + RELUCTANCE <= now).then_some(nearest)
}

/// The thread that makes the parts of near houses in `look`, and numbers them.
fn near_worker(look: Look) -> Worker<(Spec, Vec<u32>), MadeNear> {
    let mut kit = Kit::new(look);

    Worker::new("near houses", move |(spec, forgotten): (Spec, Vec<u32>)| {
        kit.forget(&forgotten);
        // The shell would do without what one sees through doors and stair windows.
        let building = Building::generate(spec);
        let (copies, parts) = kit.assemble_blocks(&building);
        (Arc::new(building), copies, parts)
    })
}

/// What the threads for far houses make of `spec`.
fn far_house(spec: Spec) -> MadeFar {
    let building = Building::shell(spec);
    let chunks = building.blocks().map(|(_, block)| far::chunk(block));
    let chunks = chunks.collect();
    let outside = fittings::outside(&building);

    MadeFar {
        fittings: fittings::prepare(&outside),
        lone: lamps::lone_windows(&building),
        outlines: Outline::of(&building),
        land: ground::lot(&building),
        aerials: aerials::shape(&building),
        plates: plates::of(&building),
        chunks,
        building: Arc::new(building),
    }
}

/// Send a part to the GPU.
fn upload(gfx: &mut Graphics, chunk: &Chunk) -> Loaded {
    let meshes = [&chunk.solid, &chunk.open, &chunk.glazing];

    Loaded {
        meshes: Meshes::upload(gfx, chunk, "part"),
        bounds: bounds_of(chunk),
        bytes: kit::size(chunk),
        triangles: meshes.iter().map(|m| m.indices.len() / 3).sum(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How far the land reaches beyond a house here, in metres.
    const YARD: f32 = 10.0;

    /// The blocks of a house of `kind` that begins `distance` metres before an eye at the origin.
    fn before(kind: Kind, distance: f32) -> Vec<(Outline, f32)> {
        let outlines = Outline::of(&Building::generate(Spec::usual(kind, 17)));
        let bounds = hidden::around_all(&outlines);
        let place = Mat4::from_translation(Vec3::Z * (YARD + distance - bounds[0].z));
        let house = (place, hidden::placed(bounds, &place), distance);

        blocks(&outlines, house, EYE).collect()
    }

    /// The home changes only to a house that is clearly nearer.
    #[test]
    fn the_home_changes_only_for_a_nearer_house() {
        let city = City { seed: 5 };
        let block = (0..100)
            .map(|x| [x, 0])
            .find(|b| city.block(*b).len() > 1)
            .expect("houses");
        let lots = city.block(block);
        let plots = lots
            .iter()
            .map(|lot| Plot::of(lot.spec))
            .collect::<Vec<_>>();
        let houses = |distances: [f32; 2]| {
            (0..2)
                .map(|number| House {
                    block,
                    lot: &lots[number],
                    plot: &plots[number],
                    number,
                    land: [Vec2::ZERO; 2],
                    distance: distances[number],
                })
                .collect()
        };
        let home = Address { block, lot: 0 };

        let found = |distances| nearer_home(houses(distances), home).map(|h| h.address());
        assert_eq!(found([10.0, 9.0]), None);
        assert_eq!(found([10.0, 7.0]), Some(Address { block, lot: 1 }));
        assert_eq!(found([3.0, 30.0]), None);
    }

    /// When the home changes, everything moves by what [`Town::move_home`] says.
    #[test]
    fn blocks_move_with_the_home() {
        let old = (
            Address {
                block: [3, -2],
                lot: 0,
            },
            Vec2::new(40.0, 70.0),
        );
        let new = (
            Address {
                block: [4, -2],
                lot: 2,
            },
            Vec2::new(120.5, 30.0),
        );
        let moved = corner(old, new.0.block) + new.1;
        for block in [[3, -2], [4, -2], [-7, 9]] {
            let shifted = corner(old, block) - moved;
            assert!((corner(new, block) - shifted).length() < 1e-3, "{block:?}");
        }
    }

    #[test]
    fn shadows_fall_away_from_the_sun() {
        let house = [Vec3::new(-5.0, -2.0, 10.0), Vec3::new(5.0, 20.0, 30.0)];
        let sun = Vec3::new(2.0, 1.0, 0.0).normalize();

        // Twice as long as the house is high, and that is all.
        let [low, high] = with_shadow(house, sun);
        assert!(
            (low - Vec3::new(-45.0, -22.0, 10.0)).length() < 1e-3,
            "{low}"
        );
        assert_eq!(high, house[1]);
    }

    /// Someone on the street.
    const EYE: Vec3 = Vec3::new(0.0, 1.7, 0.0);

    #[test]
    fn each_block_turns_into_parts_on_its_own() {
        let tower = before(Kind::TwinTower, NEAR - 30.0);
        let shares: Vec<f32> = tower.iter().map(|(_, d)| share(*d, true)).collect();

        let count = |is_wanted: fn(f32) -> bool| shares.iter().filter(|s| is_wanted(**s)).count();
        assert!(count(|s| s >= 1.0) > 0, "{shares:?}");
        assert!(count(|s| s <= 0.0) > 0, "{shares:?}");
        let nearest = tower.iter().map(|(_, d)| *d).fold(f32::MAX, f32::min);
        assert!((nearest - (NEAR - 30.0)).abs() < 1e-3, "{nearest}");
    }

    #[test]
    fn a_house_hides_its_own_blocks() {
        let tower = before(Kind::TwinTower, 10.0);
        let bodies = nearest_bodies(tower.iter().copied());

        let is_hidden = |(outline, _): &&(Outline, f32)| is_hidden(outline.bounds, &bodies, EYE);
        let hidden = tower.iter().filter(is_hidden).count();
        assert!((1..tower.len()).contains(&hidden), "{hidden}");
    }

    /// Not a bit of it may change, or it would be drawn differently.
    #[test]
    fn a_single_block_is_as_far_away_as_its_land() {
        for kind in Kind::ALL {
            for distance in [0.3, 17.7, 80.1, 333.3] {
                let blocks = before(kind, distance);
                if let [(_, own)] = blocks[..] {
                    assert_eq!(own.to_bits(), distance.to_bits(), "{kind:?}");
                }
            }
        }
    }

    #[test]
    fn what_is_out_of_view_turns_into_parts_later() {
        let shares =
            |is_seen| [29.0, 31.0, NEAR - FADING / 2.0, NEAR + 1.0].map(|d| share(d, is_seen));

        assert_eq!(shares(true), [1.0, 1.0, 0.5, 0.0]);
        assert_eq!(shares(false), [1.0, 0.0, 0.0, 0.0]);
    }

    /// Every pixel of the home is drawn once, from its parts or from its own zones, as `pattern.wgsl`
    /// thins them out, see `is_there` in `closed.wgsl` and `rooms.wgsl`.
    #[test]
    fn parts_and_own_zones_share_the_pixels_of_the_home() {
        let thresholds = (0_u8..16).map(|i| (f32::from(i) + 0.5) / 16.0);
        for handed in [0.0, 0.1, 0.5, 0.93, 1.0] {
            let parts = share(0.0, true).min(kept(handed));
            for threshold in thresholds.clone() {
                let is_part = threshold < parts;
                let is_own = threshold >= 1.0 - handed;
                assert!(is_part != is_own, "{handed} at {threshold}");
            }
        }
    }

    /// Far houses are made from shells, which must look the same from afar as the houses in full.
    #[test]
    fn a_shell_looks_like_its_house_from_afar() {
        for kind in Kind::ALL {
            let spec = Spec::usual(kind, 17);
            let MadeFar {
                building: shell,
                chunks,
                lone,
                ..
            } = far_house(spec);
            let full = Building::generate(spec);
            if !full.design.is_on_pillars() {
                assert!(shell.solids.len() < full.solids.len(), "{kind:?}");
            }

            let pairs: Vec<_> = full.blocks().zip(shell.blocks()).collect();
            assert_eq!(pairs.len(), chunks.len(), "{kind:?}");
            for (((_, full), (_, shell)), chunk) in pairs.into_iter().zip(&chunks) {
                assert_eq!(full.rooms, shell.rooms, "{kind:?}");
                assert_eq!(full.openings, shell.openings, "{kind:?}");
                assert_eq!(full.passages, shell.passages, "{kind:?}");
                assert_eq!(full.aerials, shell.aerials, "{kind:?}");
                assert_same_far(&far::chunk(full), chunk, kind);
            }
            let same = |of: fn(&Building) -> String| assert_eq!(of(&full), of(&shell), "{kind:?}");
            // Stairs into the cellar reach below the ground, where nobody sees them.
            same(outlines_above_ground);
            same(|b| format!("{:?}", plates::of(b)));
            same(|b| format!("{:?}", lamps::lone_window(b, 5)));
            assert_eq!(lone, lamps::lone_windows(&full), "{kind:?}");
            assert_eq!(
                format!("{:?}", fittings::outside(&full)),
                format!("{:?}", fittings::outside(&shell)),
                "{kind:?}"
            );
        }
    }

    /// The outlines of the blocks of `building` without what is below the ground, written out.
    fn outlines_above_ground(building: &Building) -> String {
        let above = Outline::of(building).into_iter().map(|outline| {
            let [mut low, high] = outline.bounds;
            low.y = low.y.max(0.0);
            Outline {
                bounds: [low, high],
                ..outline
            }
        });

        format!("{:?}", above.collect::<Vec<_>>())
    }

    /// Check that two far boxes are equal to the bit.
    fn assert_same_far(one: &Chunk, other: &Chunk, kind: Kind) {
        assert!(one.texels == other.texels, "{kind:?}: painted differently");
        for (one, other) in [
            (&one.solid, &other.solid),
            (&one.open, &other.open),
            (&one.glazing, &other.glazing),
        ] {
            assert_eq!(one.indices, other.indices, "{kind:?}");
            assert!(one.vertices == other.vertices, "{kind:?}");
        }
    }

    /// Parts that no copy is of are forgotten, but only those still on the GPU.
    #[test]
    fn parts_that_no_copy_needs_are_forgotten() {
        let part = |number| {
            Some(Loaded {
                meshes: Meshes {
                    solid: Some(MeshId(number)),
                    open: None,
                    glazing: None,
                    texture: TextureId(number),
                },
                triangles: 2,
                bytes: [4, 4],
                bounds: [Vec3::ZERO; 2],
            })
        };
        let parts = [part(0), part(1), None, part(3), part(4)];
        let copy = |part| Copy {
            part,
            place: Mat4::IDENTITY,
            colours: [0; 4],
            lamp: 0,
        };
        // One that is not on the GPU any more, and one it never heard of.
        let copies = [0, 3, 3, 2, 9].map(copy);

        assert_eq!(unused(&parts, copies.iter()), [1, 4]);
        assert_eq!(unused(&parts, [].iter()), [0, 1, 3, 4]);
        assert_eq!(unused(&[], copies.iter()), [0_u32; 0]);
    }

    /// The first block of a house of `kind` in cells, with the box around each of its parts.
    fn pieces(kind: Kind) -> (Building, Pieces, HashMap<u32, Bounds>) {
        let building = Building::generate(Spec::usual(kind, 17));
        let (mut copies, parts) = Kit::new(Look::Painted).assemble_blocks(&building);
        let bounds: HashMap<u32, Bounds> = parts.iter().map(|(n, c)| (*n, bounds_of(c))).collect();
        let pieces = Pieces::new(copies.swap_remove(0), |n| bounds.get(&n).copied());

        (building, pieces, bounds)
    }

    /// Cells take every copy of a block once, and each lies within the box of its cell.
    #[test]
    fn cells_hold_every_copy_of_a_block() {
        let (building, pieces, bounds) = pieces(Kind::Khrushchyovka);
        let (copies, _) = Kit::new(Look::Painted).assemble(&building);
        assert!(pieces.cells.len() > 4, "{}", pieces.cells.len());

        let mut end = 0;
        for cell in &pieces.cells {
            assert_eq!(cell.copies.start, end);
            end = cell.copies.end;
            let [low, high] = cell.bounds;
            for copy in &pieces.copies[cell.copies.clone()] {
                let [l, h] = turned(bounds[&copy.part], &copy.place);
                assert!(
                    low.cmple(l).all() && h.cmple(high).all(),
                    "{copy:?} out of {cell:?}"
                );
            }
        }
        assert_eq!(end, pieces.copies.len());
        assert_eq!(end, copies.len());
        assert!(copies.iter().all(|copy| pieces.copies.contains(copy)));
    }

    /// A house seen whole hides some of its own cells behind it, those on its far side.
    #[test]
    fn a_house_hides_its_far_side_cell_by_cell() {
        let (building, pieces, _) = pieces(Kind::Khrushchyovka);
        let outlines = Outline::of(&building);
        let bounds = hidden::around_all(&outlines);
        let place = Mat4::from_translation(Vec3::Z * (YARD + 20.0 - bounds[0].z));
        let house = (place, hidden::placed(bounds, &place), 20.0);
        let blocks: Vec<_> = blocks(&outlines, house, EYE).collect();
        let bodies = nearest_bodies(blocks.iter().copied());
        assert!(!is_hidden(blocks[0].0.bounds, &bodies, EYE));

        let is_hidden = |cell: &&Cluster| is_unseen(cell, &place, true, (&bodies, EYE));
        let unseen = pieces.cells.iter().filter(is_hidden).count();
        assert!((1..pieces.cells.len()).contains(&unseen), "{unseen}");
        assert!(
            pieces
                .cells
                .iter()
                .all(|cell| is_unseen(cell, &place, false, (&[], EYE)))
        );
    }

    /// Houses whose parts are made keep them a good way further on.
    #[test]
    fn copies_are_kept_beyond_where_they_are_made() {
        let made = NEAR + AHEAD;
        assert!(KEPT >= made + 100.0, "{KEPT} against {made}");
    }

    #[test]
    fn the_nearest_blocks_hide_others() {
        let [near, far] = [10.0, 60.0].map(|d| before(Kind::TwinTower, d));
        // Mixed, as the last block of the near one is further away than the first of the far one.
        let mut blocks = [far, near].concat();
        let many: Vec<_> = (0..4).flat_map(|_| blocks.clone()).collect();
        let bodies = nearest_bodies(many.iter().copied());
        assert_eq!(bodies.len(), HIDING.0);

        blocks.retain(|(outline, _)| outline.body.is_some());
        blocks.sort_by(|a, b| a.1.total_cmp(&b.1));
        let nearest = blocks.iter().filter_map(|(outline, _)| outline.body);
        let nearest: Vec<_> = nearest.take(HIDING.0 / 4).collect();
        assert!(bodies.iter().all(|body| nearest.contains(body)));
    }
}
