//! The city around the viewer: houses of shared parts nearby, plain boxes further off, and the
//! land they stand on.
//!
//! ```mermaid
//! flowchart LR
//!   eye --> blocks[blocks in reach]
//!   blocks --> model[model of each house]
//!   model -- first --> far[far: box and land]
//!   model -- when near --> parts[copies of shared parts]
//! ```
//!
//! The house one is at, the home, stands at the origin, so numbers stay small and exact however far
//! one walks. Another one becomes the home when it is nearer; everything moves over then.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use game_toolkit::prelude::{Graphics, MaterialId, MeshId, MeshInstance, Painter, TextureId};
use glam::{Mat4, Vec2, Vec3};

use super::materials::Parts;
use super::{Frustum, Geometry, ground, lanterns, site, upload_mesh};
use crate::app::worker::Worker;
use crate::building::Building;
use crate::city::{self, Address, BLOCK, City, Lot, Plot, Road};
use crate::kit::{self, Copy, Kit};
use crate::mesh::bake::Chunk;
use crate::mesh::far;
use crate::spec::{Kind, Look, Spec};
use crate::units::{float, metres};

/// How far one can see, in metres: nothing is loaded beyond.
pub(in crate::app) const VIEW: f32 = 700.0;
/// Up to this distance from the eye, in metres, houses are made of their parts.
const NEAR: f32 = 90.0;
/// The same for houses out of view, which only cast shadows into it.
const NEAR_UNSEEN: f32 = 30.0;
/// Parts are made when a house is this much further away.
const AHEAD: f32 = 110.0;
/// Up to this distance lanterns are drawn.
const LANTERNS: f32 = 320.0;
/// From one lantern on a street to the next, in metres.
const APART: f32 = BLOCK / 8.0;
/// Another house must be this much nearer to become the home, in metres.
const RELUCTANCE: f32 = 2.0;
/// Threads that make far houses.
const THREADS: usize = 3;

/// A part on the GPU.
struct Loaded {
    /// The solid surfaces.
    solid: Option<MeshId>,
    /// The surfaces with glass or holes.
    open: Option<MeshId>,
    /// What keeps the sun out of windows.
    glazing: Option<MeshId>,
    /// What they are painted with.
    texture: TextureId,
}

/// What all houses generated from the same spec share.
struct Model {
    /// The house, not turned.
    building: Arc<Building>,
    /// All of it as a box.
    far: Loaded,
    /// Its land, and what the ground shader needs to know about it.
    land: (MeshId, [f32; 4]),
    /// Its lanterns.
    lanterns: Vec<Mat4>,
    /// What it is made of nearby, once that has been made.
    copies: Option<Vec<Copy>>,
}

/// What comes from the threads for the far houses.
type MadeFar = (Arc<Building>, Chunk);
/// What comes from the thread for the near ones: the copies and the parts that are new.
type MadeNear = (Spec, Vec<Copy>, Vec<Chunk>);

/// A lot, with what would take too long to find out in every frame.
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

/// Everything in reach.
pub(super) struct Town {
    /// The plan.
    city: City,
    /// Which house stands at the origin.
    home: Address,
    /// Where the middle of that is, in metres from the corner of its block.
    middle: Vec2,
    /// Blocks in reach.
    blocks: BTreeMap<[i32; 2], Vec<Site>>,
    /// Everything that is loaded about the houses.
    models: HashMap<Spec, Model>,
    /// Models that have been ordered at least as boxes.
    ordered: HashSet<Spec>,
    /// The parts, by number.
    parts: Vec<Loaded>,
    /// Bytes on the GPU: textures and meshes.
    bytes: [usize; 2],
    /// Make boxes.
    far: Vec<Worker<Spec, MadeFar>>,
    /// Makes parts. One thread, as each part is made only once.
    near: Worker<Arc<Building>, MadeNear>,
    /// The ground of a block, with its roads.
    streets: MeshId,
    /// A piece of service road, a metre long.
    lane: MeshId,
    /// What parts are drawn with.
    materials: Parts,
    /// What boxes are drawn with.
    plain: MaterialId,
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

    /// The same place, drawn in another look.
    pub fn repainted(&self, gfx: &mut Graphics, paint: (Look, Parts, MaterialId)) -> Self {
        Self::new(gfx, (self.city, self.home, self.middle), paint)
    }

    /// A city around a house that stands in its block at `middle`. `paint` is the look of parts, with
    /// what they and far houses are drawn with.
    fn new(
        gfx: &mut Graphics,
        (city, home, middle): (City, Address, Vec2),
        (look, materials, plain): (Look, Parts, MaterialId),
    ) -> Self {
        let mut kit = Kit::new(look);
        let near = Worker::new("near houses", move |building: Arc<Building>| {
            let (copies, parts) = kit.assemble(&building);
            (building.spec, copies, parts)
        });
        let far = |number| {
            Worker::new(&format!("far houses {number}"), |spec| {
                let building = Building::generate(spec);
                let chunk = far::chunk(&building);
                (Arc::new(building), chunk)
            })
        };

        Self {
            city,
            home,
            middle,
            blocks: BTreeMap::new(),
            models: HashMap::new(),
            ordered: HashSet::new(),
            parts: Vec::new(),
            bytes: [0; 2],
            far: (0..THREADS).map(far).collect(),
            near,
            streets: ground::block(gfx),
            lane: ground::lane(gfx),
            materials,
            plain,
        }
    }

    /// The lowest corner of a block, in the world.
    fn corner(&self, block: [i32; 2]) -> Vec2 {
        let away = [0, 1].map(|i| float(block[i] - self.home.block[i]));

        Vec2::from(away) * BLOCK - self.middle
    }

    /// All houses in reach, seen from `eye`.
    fn houses(&self, eye: Vec3) -> impl Iterator<Item = House<'_>> {
        let eye = Vec2::new(eye.x, eye.z);
        self.blocks.iter().flat_map(move |(block, lots)| {
            let corner = self.corner(*block);
            lots.iter().enumerate().map(move |(number, site)| {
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
    /// put up.
    pub fn load(&mut self, gfx: &mut Graphics, eye: Vec3) -> bool {
        self.plan(eye);
        let mut has_worked = false;
        for i in 0..self.far.len() {
            if let Some(made) = self.far[i].finished() {
                self.put_up(gfx, made);
                has_worked = true;
            }
            if !self.far[i].is_busy() {
                let is_missing = |h: &House<'_>| !self.ordered.contains(&h.lot.spec);
                if let Some(spec) = self.nearest(eye, VIEW, is_missing) {
                    self.ordered.insert(spec);
                    self.far[i].begin(spec);
                }
            }
        }

        if let Some((spec, copies, parts)) = self.near.finished() {
            self.add_parts(gfx, &parts);
            if let Some(model) = self.models.get_mut(&spec) {
                model.copies = Some(copies);
            }
            has_worked = true;
        }
        if !self.near.is_busy() {
            let model = |h: &House<'_>| self.models.get(&h.lot.spec);
            let is_missing = |h: &House<'_>| model(h).is_some_and(|m| m.copies.is_none());
            let next = self.nearest(eye, NEAR + AHEAD, is_missing);
            if let Some(model) = next.and_then(|spec| self.models.get(&spec)) {
                self.near.begin(model.building.clone());
            }
        }

        has_worked
    }

    /// The spec of the house closest to `eye` that is `wanted`, up to `reach` metres away.
    fn nearest(&self, eye: Vec3, reach: f32, wanted: impl Fn(&House<'_>) -> bool) -> Option<Spec> {
        let wanted = self.houses(eye).filter(|h| h.distance < reach && wanted(h));
        let nearest = wanted.min_by(|a, b| a.distance.total_cmp(&b.distance));

        nearest.map(|h| h.lot.spec)
    }

    /// Plan blocks that came into reach, and forget those that are out of it.
    fn plan(&mut self, eye: Vec3) {
        let at = (Vec2::new(eye.x, eye.z) + self.middle) / BLOCK;
        let [x, z] = [at.x, at.y].map(crate::units::cell);
        let reach = crate::units::cell(VIEW / BLOCK) + 1;
        let near = |b: &[i32; 2]| {
            let away = [b[0] - self.home.block[0] - x, b[1] - self.home.block[1] - z];
            away.iter().all(|d| d.abs() <= reach)
        };
        self.blocks.retain(|block, _| near(block));

        for dz in -reach..=reach {
            for dx in -reach..=reach {
                let block = [self.home.block[0] + x + dx, self.home.block[1] + z + dz];
                self.blocks.entry(block).or_insert_with(|| {
                    let lots = self.city.block(block).into_iter();
                    lots.map(Site::new).collect()
                });
            }
        }
    }

    /// Put up a new model as a box.
    fn put_up(&mut self, gfx: &mut Graphics, (building, chunk): MadeFar) {
        self.count(&chunk);
        let model = Model {
            far: upload(gfx, &chunk),
            land: (ground::lot(gfx, &building), site(&building)),
            lanterns: lanterns::places(&building),
            copies: None,
            building,
        };
        self.models.insert(model.building.spec, model);
    }

    /// Send new parts to the GPU.
    fn add_parts(&mut self, gfx: &mut Graphics, parts: &[Chunk]) {
        for chunk in parts {
            self.count(chunk);
            self.parts.push(upload(gfx, chunk));
        }

        let [texture, mesh] = self.bytes.map(|b| b / 1000);
        log::info!(
            "{} types of house, {} parts: {texture} kB of texture, {mesh} kB of mesh",
            self.models.len(),
            self.parts.len()
        );
    }

    /// Note the size of a chunk.
    fn count(&mut self, chunk: &Chunk) {
        let size = kit::size(chunk);
        self.bytes = [0, 1].map(|i| self.bytes[i] + size[i]);
    }

    /// If another house is nearer to `place` than the home, make it the home. Returns that house and
    /// where its middle was in the world, which is now the origin.
    pub fn move_home(&mut self, place: Vec3) -> Option<(Building, Vec3)> {
        let is_home = |h: &House<'_>| h.block == self.home.block && h.number == self.home.lot;
        let now = self.houses(place).find(is_home);
        let now = now.map_or(f32::MAX, |h| h.distance);
        let nearest = self
            .houses(place)
            .min_by(|a, b| a.distance.total_cmp(&b.distance))?;
        if is_home(&nearest) || nearest.distance + RELUCTANCE > now {
            return None;
        }

        // Until it has been made, the old one will do.
        let model = self.models.get(&nearest.lot.spec)?;
        let mut building = Building::clone(&model.building);
        building.bend.turn(nearest.lot.turn);
        let (middle, home) = (
            nearest.lot.middle,
            Address {
                block: nearest.block,
                lot: nearest.number,
            },
        );
        let moved = self.corner(home.block) + middle;
        self.home = home;
        self.middle = middle;

        Some((building, Vec3::new(moved.x, 0.0, moved.y)))
    }

    /// Where the lanterns near `eye` stand.
    pub fn lanterns(&self, eye: Vec3) -> Vec<Mat4> {
        let mut places = Vec::new();
        for house in self.houses(eye).filter(|h| h.distance < LANTERNS) {
            if let Some(model) = self.models.get(&house.lot.spec) {
                let place = self.place(house.block) * house.lot.place();
                places.extend(model.lanterns.iter().map(|lantern| place * *lantern));
            }
        }
        for (block, lots) in &self.blocks {
            let middle = self.corner(*block) + BLOCK * 0.5;
            if middle.distance(Vec2::new(eye.x, eye.z)) < LANTERNS + BLOCK {
                let place = self.place(*block);
                places.extend(street_lanterns(*block, lots).map(|lantern| place * lantern));
            }
        }

        places
    }

    /// From a block to the world.
    fn place(&self, block: [i32; 2]) -> Mat4 {
        let corner = self.corner(block);

        Mat4::from_translation(Vec3::new(corner.x, 0.0, corner.y))
    }

    /// Draw all houses in view or whose shadow may be, which is within `focus`, a point and the radius
    /// around it. Without the home if it `has_rooms`. `adapted` is how used to the light indoors the
    /// eye is.
    ///
    /// shortcut: hands every copy to the painter each frame; keep them on the GPU once the number of
    /// near houses grows.
    pub fn draw(
        &self,
        painter: &mut Painter<'_>,
        (eye, frustum): (Vec3, &Frustum),
        focus: (Vec3, f32),
        (has_rooms, adapted): (bool, f32),
    ) {
        for house in self.houses(eye).filter(|h| h.distance < VIEW) {
            let Some(model) = self.models.get(&house.lot.spec) else {
                continue;
            };
            let is_home = house.block == self.home.block && house.number == self.home.lot;
            let is_seen = is_in_view(&house, model, frustum);
            if (is_home && has_rooms) || !(is_seen || is_close(&house, focus)) {
                continue;
            }

            let place = self.place(house.block) * house.lot.place();
            // For nothing but its shadow a box is enough, unless one stands right before it.
            let reach = if is_seen { NEAR } else { NEAR_UNSEEN };
            if let Some(copies) = model.copies.as_ref().filter(|_| house.distance < reach) {
                self.draw_parts(painter, copies, place, adapted);
            } else if let Some(mesh) = model.far.solid {
                let box_ = MeshInstance::new(place.to_cols_array_2d(), [adapted, 1.0, 1.0, VIEW]);
                painter.mesh_textured(mesh, box_, self.plain, model.far.texture);
            }
        }
    }

    /// Draw a house at `place` from its parts.
    fn draw_parts(&self, painter: &mut Painter<'_>, copies: &[Copy], place: Mat4, adapted: f32) {
        for copy in copies {
            let part = &self.parts[copy.part as usize];
            let model = (place * copy.place).to_cols_array_2d();
            let copy = MeshInstance::new(model, [adapted, 1.0, 1.0, 1.0])
                .with_params(copy.colours.map(f32::from));
            if let Some(mesh) = part.solid {
                painter.mesh_textured(mesh, copy, self.materials.solid, part.texture);
            }
            if let Some(mesh) = part.open {
                painter.mesh_textured(mesh, copy, self.materials.open, part.texture);
            }
            if let Some(mesh) = part.glazing {
                painter.mesh_ex(mesh, copy, self.materials.blind);
            }
        }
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
            let pattern = pattern(block) - self.corner(block);
            let tint = [adapted, pattern.x, pattern.y, horizon];
            let land = MeshInstance::new(place.to_cols_array_2d(), tint);
            painter.mesh_ex(mesh, land.with_params(params), material);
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
            let place = self.place(house.block) * house.lot.place();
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
        let (boxes, lands): (Vec<_>, Vec<_>) =
            self.models.into_values().map(|m| (m.far, m.land.0)).unzip();
        for part in self.parts.into_iter().chain(boxes) {
            for mesh in [part.solid, part.open, part.glazing].into_iter().flatten() {
                gfx.remove_mesh(mesh);
            }

            gfx.remove_texture(part.texture);
        }
        for mesh in lands.into_iter().chain([self.streets, self.lane]) {
            gfx.remove_mesh(mesh);
        }
    }
}

/// Whether any of a house may be in view.
fn is_in_view(house: &House<'_>, model: &Model, frustum: &Frustum) -> bool {
    /// What stands on the roof, in metres.
    const MORE: f32 = 5.0;
    let top = metres(model.building.crown()) + MORE;
    let [low, high] = house.land;

    frustum.sees([
        Vec3::new(low.x, -1.0, low.y),
        Vec3::new(high.x, top, high.y),
    ])
}

/// Whether a house is close enough to `focus`, a point and the radius of what is shown around it, to
/// cast a shadow there.
fn is_close(house: &House<'_>, (middle, radius): (Vec3, f32)) -> bool {
    let middle = Vec2::new(middle.x, middle.z);
    let [low, high] = house.land;

    middle.clamp(low, high).distance(middle) < radius
}

/// Where the pattern of the ground starts on a block: it goes on from one to the next, and only
/// repeats where nobody can see it.
fn pattern(block: [i32; 2]) -> Vec2 {
    Vec2::from(block.map(|b| float(b.rem_euclid(16)))) * BLOCK
}

/// The pieces of service road on both sides of a lot, from a metre of road to the space of its house.
fn lanes(house: &House<'_>, building: &Building) -> impl Iterator<Item = Mat4> {
    let (lot, plot) = (house.lot, house.plot);
    let facade = metres(building.depth()) * -0.5;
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

/// Send a part to the GPU.
fn upload(gfx: &mut Graphics, chunk: &Chunk) -> Loaded {
    let mut mesh = |geometry: &Geometry| upload_mesh(gfx, geometry);
    let [solid, open, glazing] = [&chunk.solid, &chunk.open, &chunk.glazing].map(&mut mesh);
    let [width, height] = chunk.size;

    Loaded {
        solid,
        open,
        glazing,
        texture: gfx.create_texture_rgba(width, height, &chunk.texels, Some("part")),
    }
}
