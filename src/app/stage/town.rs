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

use super::hidden::{self, Bounds};
use super::materials::Parts;
use super::plates::{self, Plate};
use super::{Frustum, Geometry, glow, ground, lanterns, number_for_lamps, site, upload_mesh};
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
/// Up to this distance from the eye, in metres, houses are made of their parts.
const NEAR: f32 = 90.0;
/// The same for houses out of view, which only cast shadows into it.
const NEAR_UNSEEN: f32 = 30.0;
/// Over how many metres before [`NEAR`] the parts take the place of the box, pixel by pixel.
const FADING: f32 = 15.0;
/// How many houses, the nearest ones, are asked whether they hide others, and up to which distance.
const HIDING: (usize, f32) = (16, 250.0);
/// Parts are made when a house is this much further away.
const AHEAD: f32 = 110.0;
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
    /// All of it as boxes, one for each block.
    far: Vec<Loaded>,
    /// The box around all of it, not turned.
    bounds: Bounds,
    /// Boxes within it that hide what is behind them, one for each block that has one.
    bodies: Vec<Bounds>,
    /// Its land, and what the ground shader needs to know about it.
    land: (MeshId, [f32; 4]),
    /// Its house numbers, not turned.
    plates: Vec<Plate>,
    /// What it is made of nearby, once that has been made.
    copies: Option<Vec<Copy>>,
}

/// What comes from the threads for the far houses.
type MadeFar = (Arc<Building>, Vec<Chunk>);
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
        Self {
            lone: self.lone.clone(),
            ..Self::new(gfx, (self.city, self.home, self.middle), paint)
        }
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
                let chunks = building.blocks().map(|(_, block)| far::chunk(block));
                let chunks = chunks.collect();
                (Arc::new(building), chunks)
            })
        };

        Self {
            city,
            home,
            middle,
            blocks: BTreeMap::new(),
            models: HashMap::new(),
            ordered: HashSet::new(),
            lone: BTreeMap::new(),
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
    /// put up.
    pub fn load(&mut self, gfx: &mut Graphics, eye: Vec3) -> bool {
        self.plan(gfx, eye);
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

        self.light_quiet_houses(eye);

        has_worked
    }

    /// Choose the windows of quiet houses whose models came in.
    fn light_quiet_houses(&mut self, eye: Vec3) {
        let is_new = |a: &Address| self.city.is_quiet(*a) && !self.lone.contains_key(a);
        let quiet = self.houses(eye).filter(|h| is_new(&h.address()));
        let found = quiet.filter_map(|house| {
            let (model, address) = (self.models.get(&house.lot.spec)?, house.address());
            let seed = self.city.number(address).cast_unsigned();

            Some((address, lamps::lone_window(&model.building, seed)))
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
        let bodies = bodies(&houses);
        let is_noticed = |house: &&Standing<'_>| {
            self.lone_window(house.address).is_some_and(|window| {
                let [middle, front] =
                    [window.middle, window.front].map(|p| house.place.transform_point3(p));
                let spot = [middle; 2];

                middle.distance(eye) < SHY
                    && (eye - middle).dot(front - middle) > 0.0
                    && frustum.sees(spot)
                    && !bodies.iter().any(|b| hidden::is_behind(spot, *b, eye))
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

    /// The spec of the house closest to `eye` that is `wanted`, up to `reach` metres away.
    fn nearest(&self, eye: Vec3, reach: f32, wanted: impl Fn(&House<'_>) -> bool) -> Option<Spec> {
        let wanted = self.houses(eye).filter(|h| h.distance < reach && wanted(h));
        let nearest = wanted.min_by(|a, b| a.distance.total_cmp(&b.distance));

        nearest.map(|h| h.lot.spec)
    }

    /// Plan blocks that came into reach, and forget those that are out of it.
    fn plan(&mut self, gfx: &mut Graphics, eye: Vec3) {
        let at = (Vec2::new(eye.x, eye.z) + self.middle) / BLOCK;
        let [x, z] = [at.x, at.y].map(crate::units::cell);
        let reach = crate::units::cell(VIEW / BLOCK) + 1;
        let near = |b: &[i32; 2]| {
            let away = [b[0] - self.home.block[0] - x, b[1] - self.home.block[1] - z];
            away.iter().all(|d| d.abs() <= reach)
        };
        self.blocks.retain(|block, content| {
            let is_near = near(block);
            if !is_near {
                gfx.remove_texture(content.glow);
            }

            is_near
        });

        for dz in -reach..=reach {
            for dx in -reach..=reach {
                let block = [self.home.block[0] + x + dx, self.home.block[1] + z + dz];
                self.blocks
                    .entry(block)
                    .or_insert_with(|| Block::new(gfx, self.city, block));
            }
        }
    }

    /// Put up a new model as a box.
    fn put_up(&mut self, gfx: &mut Graphics, (building, chunks): MadeFar) {
        for chunk in &chunks {
            self.count(chunk);
        }
        let model = Model {
            far: chunks.iter().map(|chunk| upload(gfx, chunk)).collect(),
            bounds: hidden::around(&building),
            bodies: hidden::bodies(&building),
            land: (ground::lot(gfx, &building), site(&building)),
            plates: plates::of(&building),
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
        let is_home = |h: &House<'_>| h.address() == self.home;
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
        let houses: Vec<_> = self.standing(eye, has_rooms).collect();
        let bodies = bodies(&houses);
        let (mut drawn, mut hidden, mut copies) = (0, 0, 0);
        for house in houses.iter().filter(|h| !h.is_open) {
            let is_ahead = frustum.sees(house.bounds);
            let is_hidden = is_ahead
                && bodies
                    .iter()
                    .any(|body| hidden::is_behind(house.bounds, *body, eye));
            hidden += u32::from(is_hidden);
            let is_seen = is_ahead && !is_hidden;
            if !is_seen && !is_close(house.bounds, focus) {
                continue;
            }

            drawn += 1;
            let number = number_for_lamps(self.number(house.address));
            let share = house.parts(is_seen).map_or(0.0, |(parts, share)| {
                copies += parts.len();
                self.draw_parts(painter, parts, house.place, [adapted, share, number]);
                share
            });
            for far in house.model.far.iter().filter(|_| share < 1.0) {
                let tint = [adapted, share, number, VIEW];
                let box_ = MeshInstance::new(house.place.to_cols_array_2d(), tint);
                if let Some(mesh) = far.solid {
                    painter.mesh_textured(mesh, box_, self.plain, far.texture);
                }
            }
        }

        log::trace!("{drawn} houses drawn, {hidden} hidden; {copies} copies of parts");
    }

    /// All houses in reach of `eye` that are loaded. The home is open if it `has_rooms`.
    fn standing(&self, eye: Vec3, has_rooms: bool) -> impl Iterator<Item = Standing<'_>> {
        let houses = self.houses(eye).filter(|h| h.distance < VIEW);

        houses.filter_map(move |house| {
            let model = self.models.get(&house.lot.spec)?;
            let place = self.place(house.block) * house.lot.place();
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

    /// Draw a house at `place` from its parts. With them go how used to the light indoors the eye is, the
    /// share of pixels to draw, and the number of the house.
    fn draw_parts(
        &self,
        painter: &mut Painter<'_>,
        copies: &[Copy],
        place: Mat4,
        [adapted, share, number]: [f32; 3],
    ) {
        for copy in copies {
            let part = &self.parts[copy.part as usize];
            let model = (place * copy.place).to_cols_array_2d();
            let copy = MeshInstance::new(model, [adapted, share, number, f32::from(copy.lamp)])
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
        for part in self.parts.into_iter().chain(boxes.into_iter().flatten()) {
            for mesh in [part.solid, part.open, part.glazing].into_iter().flatten() {
                gfx.remove_mesh(mesh);
            }

            gfx.remove_texture(part.texture);
        }
        for mesh in lands.into_iter().chain([self.streets, self.lane]) {
            gfx.remove_mesh(mesh);
        }
        for block in self.blocks.into_values() {
            gfx.remove_texture(block.glow);
        }
    }
}

impl Block {
    /// What the plan of `city` has there.
    fn new(gfx: &mut Graphics, city: City, block: [i32; 2]) -> Self {
        let sites: Vec<_> = city.block(block).into_iter().map(Site::new).collect();
        let mut lamps = Vec::new();
        for [x, z] in (-1..=1).flat_map(|z| [-1, 0, 1].map(|x| [x, z])) {
            let next = [block[0] + x, block[1] + z];
            let sites: Vec<_> = city.block(next).into_iter().map(Site::new).collect();
            let off = Vec3::new(float(x), 0.0, float(z)) * BLOCK;
            let places = block_lanterns(next, &sites);
            lamps.extend(places.iter().map(|place| lanterns::lamp(place) + off));
        }

        Self {
            lanterns: block_lanterns(block, &sites),
            glow: glow::picture(gfx, &lamps),
            sites,
        }
    }
}

impl Standing<'_> {
    /// The parts to draw it from, and for which share of its pixels; the box fills the others. `None`
    /// if the box is enough, as it is for its shadow alone, unless one stands right before it.
    fn parts(&self, is_seen: bool) -> Option<(&[Copy], f32)> {
        let copies = self.model.copies.as_deref()?;
        let share = if is_seen {
            ((NEAR - self.distance) / FADING).min(1.0)
        } else {
            NEAR_UNSEEN - self.distance
        };

        (share > 0.0).then_some((copies, if is_seen { share } else { 1.0 }))
    }
}

/// What hides others: the bodies of the nearest `houses`, unless one can look into them.
fn bodies(houses: &[Standing<'_>]) -> Vec<Bounds> {
    let (most, reach) = HIDING;
    let close = houses.iter().filter(|h| h.distance < reach && !h.is_open);
    let mut close: Vec<_> = close
        .flat_map(|h| {
            let bodies = h.model.bodies.iter();
            bodies.map(|body| (h.distance, hidden::placed(*body, &h.place)))
        })
        .collect();
    close.sort_by(|a, b| a.0.total_cmp(&b.0));

    close.into_iter().take(most).map(|(_, body)| body).collect()
}

/// Whether a house is close enough to `focus`, a point and the radius of what is shown around it, to
/// cast a shadow there.
fn is_close([low, high]: Bounds, (middle, radius): (Vec3, f32)) -> bool {
    let flat = |p: Vec3| Vec2::new(p.x, p.z);

    flat(middle)
        .clamp(flat(low), flat(high))
        .distance(flat(middle))
        < radius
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
