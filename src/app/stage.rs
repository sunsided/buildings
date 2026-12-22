//! The meshes on display: built a few at a time, inside only where someone walks.

use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;

use game_toolkit::prelude::{
    Camera as _, Camera3D, Graphics, MaterialId, MeshId, MeshInstance, MeshVertex, Painter,
    PointLight, TextureId, transform,
};
use glam::{Mat4, Vec3, Vec4};

use super::options::is_calm;
use super::workshop::{Job, Spot, Workshop};
use crate::building::Building;
use crate::city::Lot;
use crate::mesh::Zone;
use crate::mesh::bake::{Chunk, Geometry, Grade};
use crate::mesh::behind;
use crate::plan::RoomKind;
use crate::spec::{Kind, Look};
use crate::units::{Dir, float, metres};
use crate::walk::Walker;

mod aerials;
mod fittings;
mod glow;
mod ground;
mod hidden;
mod lanterns;
mod materials;
mod plates;
mod specks;
mod town;

use fittings::Fittings;
use lanterns::Lanterns;
use materials::Materials;
use plates::Plates;
use specks::Specks;
use town::Town;
pub(super) use town::VIEW;

/// Distance from the facade, in units, at which the rooms behind it get loaded: 20 m, a little beyond
/// where they begin to show through the glass, see `SEEN_INTO` in `rooms.wgsl`.
const NEARBY: f32 = 320.0;

/// Beyond this distance from the camera, in metres, rough meshes are good enough.
const FAR: f32 = 320.0;

/// In the city, the building gets meshes of its own once the walker is this close to it, in units.
const PREPARED: f32 = 800.0;

/// Buildings with more outside zones than this take long enough to watch them grow.
const MANY_ZONES: usize = 20;

/// In the city, how long the home takes to change from shared parts to its own zones, pixel by pixel,
/// in seconds.
const HANDING: f32 = 0.5;

/// Closer than this to the facades of the home, in units, its own zones take over before they are
/// fine: one could walk in otherwise.
const CLOSE: f32 = 32.0;

/// A chunk on the GPU: its meshes, and the texture they are painted with.
struct Meshes {
    /// The solid surfaces.
    solid: Option<MeshId>,
    /// The surfaces with glass or holes.
    open: Option<MeshId>,
    /// What keeps the sun out of closed windows.
    glazing: Option<MeshId>,
    /// What the first two are painted with, with the rooms behind its windows.
    texture: TextureId,
}

impl Meshes {
    /// Send `chunk` to the GPU; `label` names its texture.
    fn upload(gfx: &mut Graphics, chunk: &Chunk, label: &str) -> Self {
        let ([width, height], texels) = behind::texture(chunk);

        Self {
            solid: upload_mesh(gfx, &chunk.solid),
            open: upload_mesh(gfx, &chunk.open),
            glazing: upload_mesh(gfx, &chunk.glazing),
            texture: gfx.create_texture_rgba(width, height, &texels, Some(label)),
        }
    }

    /// Remove it from the GPU.
    fn free(&self, gfx: &mut Graphics) {
        for mesh in [self.solid, self.open, self.glazing].into_iter().flatten() {
            gfx.remove_mesh(mesh);
        }

        gfx.remove_texture(self.texture);
    }
}

/// A zone on the GPU.
struct Loaded {
    /// What it is drawn with.
    meshes: Meshes,
    /// The corners of the box around it, in the world.
    bounds: [Vec3; 2],
    /// How well it is made.
    grade: Grade,
}

impl Loaded {
    /// How far the closest point of it is from `eye`, in metres.
    fn distance(&self, eye: Vec3) -> f32 {
        let [low, high] = self.bounds;

        eye.clamp(low, high).distance(eye)
    }
}

/// Which rooms are shown through their windows: sections and storeys, both inclusive.
#[derive(Copy, Clone, Debug, PartialEq)]
struct Open {
    /// First and last section.
    sections: [i32; 2],
    /// First and last storey.
    storeys: [i32; 2],
}

impl Open {
    /// The same and one more each way. Some of it may not exist.
    fn grown(self) -> Self {
        let wider = |[from, to]: [i32; 2]| [from - 1, to + 1];

        Self {
            sections: wider(self.sections),
            storeys: wider(self.storeys),
        }
    }
}

/// The building's meshes, ground and sky.
pub(super) struct Stage {
    /// How zones are built.
    look: Look,
    /// Zones on display.
    shown: BTreeMap<Spot, Loaded>,
    /// The outside of the next building, while it is being built. The last one stays up until
    /// it is complete, unless it is `rising`.
    coming: BTreeMap<Spot, Loaded>,
    /// The next building is large, or nothing else is on display: show what there is of it, as it
    /// grows.
    rising: bool,
    /// Outside zones still to begin, roughly. They get refined once all are there.
    queue: VecDeque<Spot>,
    /// How many outside zones of the next building are not there yet. 0 if there is no next one.
    awaited: usize,
    /// Where zones are built.
    workshop: Workshop,
    /// The type on display.
    kind: Option<Kind>,
    /// The rooms around the walker, with the numbers of their blocks.
    open: Vec<(usize, Open)>,
    /// The look of what is on display; `look` is that of what is being built.
    shown_look: Look,
    /// How used to the light indoors the eye is, 0 to 1. Only the detailed look shows it.
    adapted: f32,
    /// For the looks made of texels.
    pixels: Materials,
    /// For the detailed look, once it has been asked for.
    detailed: Option<Materials>,
    /// Only casts the shadows of closed windows.
    blind: MaterialId,
    /// The city around the building, if there is one.
    town: Option<Town>,
    /// For houses far away in the city, once there is one.
    far: Option<MaterialId>,
    /// The materials of shared parts for the looks that were asked for.
    parts: Vec<(Look, materials::Parts)>,
    /// The land, laid out around the building on display.
    ground: MeshId,
    /// See [`site`].
    site: [f32; 4],
    /// Street lanterns in front of the building on display.
    lanterns: Lanterns,
    /// The aerials of the building on display, if it has any, and what all aerials are drawn with.
    aerials: (Option<MeshId>, MaterialId),
    /// House numbers beside its street doors.
    plates: Plates,
    /// Its lamps and signs.
    fittings: Fittings,
    /// Dust in rooms, and insects around the lanterns.
    specks: Specks,
    /// A cube to draw the sky on.
    sky: MeshId,
    /// The share of the pixels of the home drawn from its own zones rather than from the city's shared
    /// parts, 0 to 1. Always 1 outside a city.
    handed: f32,
    /// Counts up whenever something was put up or torn down, which may cast other shadows: the street
    /// lanterns keep their shadows while it stays the same.
    casters: u64,
}

impl Stage {
    /// Set up for `building` and queue its meshes.
    pub fn new(gfx: &mut Graphics, building: &Building, look: Look) -> Self {
        let mut stage = Self {
            look,
            shown_look: look,
            shown: BTreeMap::new(),
            coming: BTreeMap::new(),
            rising: true,
            queue: VecDeque::new(),
            awaited: 0,
            workshop: Workshop::new(),
            kind: None,
            open: Vec::new(),
            adapted: 0.0,
            pixels: Materials::pixels(gfx),
            detailed: None,
            blind: gfx.create_material(&materials::still("blind", materials::BLIND)),
            town: None,
            far: None,
            parts: Vec::new(),
            ground: ground::mesh(gfx, building),
            site: site(building),
            lanterns: Lanterns::new(gfx, building),
            aerials: (aerials::mesh(gfx, building), aerials::material(gfx)),
            plates: Plates::new(gfx, building),
            fittings: Fittings::new(gfx, building),
            specks: Specks::new(gfx),
            sky: sky_mesh(gfx),
            handed: 1.0,
            casters: 0,
        };
        stage.replace(building, look);

        stage
    }

    /// Show `building` instead, as soon as there is a rough version of all of its outside.
    pub fn replace(&mut self, building: &Building, look: Look) {
        self.look = look;
        self.workshop.cancel();
        self.queue = outside_zones(building).into();
        self.awaited = self.queue.len();
        let is_other = self.kind.replace(building.spec.kind) != Some(building.spec.kind);
        // With nothing on display there is nothing to keep up until the new one is complete.
        let is_empty = self.shown.is_empty();
        self.rising = is_other || is_empty || self.queue.len() > MANY_ZONES;
        self.open.clear();
    }

    /// Show the city of `seed` around a building of `kind`. Returns the lot of that building; `None`
    /// if there is no such city.
    pub fn enter_town(&mut self, gfx: &mut Graphics, seed: u32, kind: Kind) -> Option<Lot> {
        self.leave_town(gfx);
        let paint = self.paint(gfx);
        let (town, lot) = Town::around(gfx, seed, kind, paint)?;
        self.town = Some(town);
        self.handed = 0.0;

        Some(lot)
    }

    /// Draw the city, if there is one, in the look of the building.
    pub fn repaint_town(&mut self, gfx: &mut Graphics) {
        if self.town.is_some() {
            let paint = self.paint(gfx);
            if let Some(town) = &mut self.town {
                town.repaint(gfx, paint);
            }
        }
    }

    /// The look of the city, as voxel houses stand among painted ones, with the materials of its parts
    /// and its far houses.
    fn paint(&mut self, gfx: &mut Graphics) -> (Look, materials::Parts, MaterialId) {
        let look = if self.look == Look::Detailed {
            self.prepare_detailed(gfx);
            Look::Detailed
        } else {
            Look::Painted
        };
        let far = *self.far.get_or_insert_with(|| {
            let far = materials::still("far", materials::FAR).with_texture();
            gfx.create_material(&far)
        });

        (look, self.parts_for(gfx, look), far)
    }

    /// Compile what the detailed look is drawn with, unless that has been done.
    fn prepare_detailed(&mut self, gfx: &mut Graphics) {
        self.detailed
            .get_or_insert_with(|| Materials::detailed(gfx));
    }

    /// Show the building alone.
    pub fn leave_town(&mut self, gfx: &mut Graphics) {
        if let Some(town) = self.town.take() {
            town.clear(gfx);
        }
        self.handed = 1.0;
    }

    /// In the city, go on with the building nearest to `place` if that is another one. Returns it and
    /// where its middle was, which is the origin now.
    pub fn move_home(&mut self, gfx: &mut Graphics, place: Vec3) -> Option<(Building, Vec3)> {
        let (building, moved) = self.town.as_mut()?.move_home(place)?;
        // Everything moved with the origin: a lamp may now stand where another stood, whose shadows
        // fell elsewhere.
        self.casters += 1;
        for old in std::mem::take(&mut self.shown).into_values() {
            old.meshes.free(gfx);
        }
        self.handed = 0.0;
        self.replace(&building, self.look);

        Some((building, moved))
    }

    /// What shared parts are drawn with in `look`.
    fn parts_for(&mut self, gfx: &mut Graphics, look: Look) -> materials::Parts {
        if let Some((_, materials)) = self.parts.iter().find(|(l, _)| *l == look) {
            return *materials;
        }

        let materials = materials::Parts::new(gfx, look);
        self.parts.push((look, materials));
        materials
    }

    /// Put up the zones that are finished and begin missing ones. What is close to `eye` comes
    /// first. Returns whether there was anything to do, which can take longer than a frame should.
    pub fn load(
        &mut self,
        gfx: &mut Graphics,
        building: &Arc<Building>,
        walker: Option<&Walker>,
        eye: Vec3,
    ) -> bool {
        let (has_worked, is_close) = self.load_zones(gfx, building, walker, eye);
        if is_close {
            self.casters += 1;
        }

        has_worked
    }

    /// [`Self::load`], without counting what changed. Also returns whether what was put up may cast
    /// shadows of the lanterns: the zones of the home, or houses of the town close by.
    fn load_zones(
        &mut self,
        gfx: &mut Graphics,
        building: &Arc<Building>,
        walker: Option<&Walker>,
        eye: Vec3,
    ) -> (bool, bool) {
        let (mut has_worked, mut is_close) = (false, false);
        if let Some(town) = &mut self.town {
            (has_worked, is_close) = crate::app::tour::span("town load", || town.load(gfx, eye));
            let is_near = walker.is_some_and(|w| distance(building, w) < PREPARED);
            if !is_near {
                self.open.clear();
                return (has_worked, is_close);
            }
        }
        self.workshop.next_frame();
        loop {
            if let Some(finished) = self.workshop.finished() {
                crate::app::tour::span("zones put up", || self.put_up(gfx, building, finished));
                (has_worked, is_close) = (true, true);
                continue;
            }
            if !self.workshop.has_room(Grade::Rough) {
                return (has_worked, is_close);
            }
            let next =
                crate::app::tour::span("zones next", || self.next_job(gfx, building, walker, eye));
            let Some((spot, grade)) = next else {
                return (has_worked, is_close);
            };

            self.workshop.begin(Job {
                building: match spot.0 {
                    0 => building.clone(),
                    number => building.wings[number - 1].1.clone(),
                },
                spot,
                look: self.look,
                grade,
            });
            has_worked = true;
        }
    }

    /// What to build next, if anything is missing.
    fn next_job(
        &mut self,
        gfx: &mut Graphics,
        building: &Building,
        walker: Option<&Walker>,
        eye: Vec3,
    ) -> Option<(Spot, Grade)> {
        if !self.queue.is_empty() {
            self.start_over(gfx, building);
            return self.queue.pop_front().map(|spot| (spot, Grade::Rough));
        }
        if self.awaited > 0 {
            return None;
        }

        let wanted = walker.map(|w| rooms_around(building, w));
        let wanted = wanted.unwrap_or_default();
        let mut zones = inside_zones(&wanted);
        zones.retain(|(number, zone)| {
            let block = building.blocks().nth(*number);
            block.is_some_and(|(_, block)| zone.has_rooms(block))
        });
        let mut missing = zones.iter().filter(|z| !self.shown.contains_key(z));
        if let Some(zone) = missing.clone().find(|z| !self.workshop.is_making(**z)) {
            // Doors stay shut until the rooms behind them are there, so be quick.
            return Some((*zone, Grade::Rough));
        }
        if missing.next().is_some() {
            return None;
        }

        // Everything in sight is there: show it. What lies one storey or section further off is
        // kept, for those who walk up and down a stairwell.
        let grown = wanted.iter().map(|(number, open)| (*number, open.grown()));
        let kept = inside_zones(&grown.collect::<Vec<_>>());
        self.open = wanted;
        let gone =
            |z: &Spot, _: &mut Loaded| !matches!(z.1, Zone::Outside { .. }) && !kept.contains(z);
        for (_, old) in self.shown.extract_if(.., gone) {
            old.meshes.free(gfx);
        }

        if !self.workshop.has_room(Grade::Fine) {
            return None;
        }

        let is_rough = |(spot, loaded): &(&Spot, &Loaded)| {
            loaded.grade == Grade::Rough && !self.workshop.is_making(**spot)
        };
        let rough = self.shown.iter().filter(is_rough);
        let near = rough.map(|(spot, loaded)| (*spot, loaded.distance(eye)));
        let (spot, distance) = near.min_by(|a, b| a.1.total_cmp(&b.1))?;

        (distance < FAR).then_some((spot, Grade::Fine))
    }

    /// Before the first of a building's zones: drop what was finished of one nobody will see.
    fn start_over(&mut self, gfx: &mut Graphics, building: &Building) {
        if self.queue.len() != outside_zones(building).len() {
            return;
        }

        for old in std::mem::take(&mut self.coming).into_values() {
            old.meshes.free(gfx);
        }
        if self.rising {
            self.clear_site(gfx, building);
        }
        if self.look == Look::Detailed {
            self.prepare_detailed(gfx);
        }
    }

    /// Put the finished zone in its place; after the last rough one, swap the buildings.
    fn put_up(
        &mut self,
        gfx: &mut Graphics,
        building: &Building,
        (spot, grade, chunk): (Spot, Grade, Chunk),
    ) {
        let loaded = upload(gfx, &chunk, grade);
        if grade == Grade::Fine || !matches!(spot.1, Zone::Outside { .. }) {
            if let Some(old) = self.shown.insert(spot, loaded) {
                old.meshes.free(gfx);
            }
            return;
        }

        self.coming.insert(spot, loaded);
        self.awaited -= 1;
        if self.awaited == 0 {
            if !self.rising {
                self.clear_site(gfx, building);
            }
            self.shown = std::mem::take(&mut self.coming);
            self.rising = false;
        }
    }

    /// Tear down what is on display, and lay out the land for `building`.
    fn clear_site(&mut self, gfx: &mut Graphics, building: &Building) {
        self.casters += 1;
        for old in std::mem::take(&mut self.shown).into_values() {
            old.meshes.free(gfx);
        }

        self.shown_look = self.look;
        gfx.remove_mesh(self.ground);
        self.ground = ground::mesh(gfx, building);
        self.site = site(building);
        self.lanterns.move_to(building);
        if let Some(mesh) = self.aerials.0.take() {
            gfx.remove_mesh(mesh);
        }
        self.aerials.0 = aerials::mesh(gfx, building);
        self.plates.replace(plates::of(building));
        self.fittings.replace(gfx, building);
    }

    /// In the city, put up the lanterns and house numbers around `eye`.
    pub fn put_up_lanterns(&mut self, eye: Vec3) {
        if let Some(town) = &self.town {
            self.lanterns.spread(town.lanterns(eye));
            self.plates.replace(town.plates(eye));
        }
    }

    /// At night, in the city: put out the windows that do not want to be seen from close by.
    pub fn put_out_windows(&mut self, camera: &Camera3D) {
        if let Some(town) = &mut self.town {
            let frustum = Frustum::new(Mat4::from_cols_array_2d(&camera.view_proj()));
            town.put_out(camera.eye.into(), &frustum);
        }
    }

    /// The light of `all` street lanterns, or only of those nearest to `eye`. With `all`, the nearest
    /// also cast shadows.
    pub fn lantern_light(&self, eye: Vec3, all: bool) -> Vec<PointLight> {
        self.lanterns.lights(eye, all, self.casters)
    }

    /// Stir up the dust around a `walker` whose eye is at `eye`. There is none where no rooms are.
    pub fn stir(&mut self, building: &Building, walker: Option<&Walker>, eye: Vec3) {
        if walker.is_some() && !self.open.is_empty() {
            self.specks.fill(building, eye);
        } else {
            self.specks.clear();
        }
    }

    /// Let the eye get used to the light where it is, and in the city the home change between shared
    /// parts and its own zones, over `dt` seconds.
    pub fn adapt(&mut self, building: &Building, walker: Option<&Walker>, dt: f32) {
        /// How long most of that takes, in seconds.
        const DELAY: f32 = 0.35;
        let inside = walker.is_some_and(|w| building.is_indoors(building.bend.to_local(w.feet)));
        let goal = if inside { 1.0 } else { 0.0 };
        self.adapted += (goal - self.adapted) * (1.0 - (-dt / DELAY).exp());
        self.hand_over(building, walker, dt);
    }

    /// Move the home `dt` seconds further from shared parts to its own zones, or back. Its own take
    /// over once the rooms around `walker` are there and all is fine, so nothing changes but the parts
    /// and the zones themselves.
    fn hand_over(&mut self, building: &Building, walker: Option<&Walker>, dt: f32) {
        if self.town.is_none() {
            self.handed = 1.0;
            return;
        }

        let before = self.handed;
        let is_close = walker.is_some_and(|w| distance(building, w) < CLOSE);
        let is_ready = is_close || self.is_complete(walker);
        let goal = is_handed(!self.open.is_empty(), is_ready, self.handed);
        // Without zones of its own there is nothing to fade to.
        self.handed = if self.shown.is_empty() {
            0.0
        } else {
            fade(self.handed, goal, dt)
        };
        // The glass of the parts stops keeping the sun out, and then the parts stop casting shadows.
        if (before > 0.0) != (self.handed > 0.0) || (before < 1.0) != (self.handed < 1.0) {
            self.casters += 1;
        }
    }

    /// Whether all outside zones are there and fine, as are those of the rooms around `walker`. Those
    /// beyond [`FAR`] stay rough.
    fn is_complete(&self, walker: Option<&Walker>) -> bool {
        let Some(walker) = walker else {
            return false;
        };
        let is_done =
            |zone: &Loaded| zone.grade == Grade::Fine || zone.distance(walker.feet) >= FAR;

        self.awaited == 0 && self.shown.values().all(is_done)
    }

    /// Draw a zone of the block `number` of the home, with what of it is open, as one of `materials`.
    fn draw_zone(
        &self,
        painter: &mut Painter<'_>,
        (number, zone): (usize, &Loaded),
        place: MeshInstance,
        (materials, frustum): (&Materials, &Frustum),
    ) {
        let open = self.open.iter().find(|(block, _)| *block == number);
        let open = open.map_or([1.0, 0.0, 0.0, 0.0], |(_, o)| {
            [o.sections[0], o.sections[1], o.storeys[0], o.storeys[1]].map(float)
        });
        let place = place.with_params(open);
        let meshes = &zone.meshes;
        // What is out of view may still cast shadows into it.
        if let Some(mesh) = meshes.solid {
            painter.mesh_textured(mesh, place, materials.solid, meshes.texture);
        }
        if let Some(mesh) = meshes.glazing {
            painter.mesh_ex(mesh, place, self.blind);
        }
        if let Some(mesh) = meshes.open.filter(|_| frustum.sees(zone.bounds)) {
            painter.mesh_textured(mesh, place, materials.open, meshes.texture);
        }
    }

    /// Draw everything in view. The land fades completely within `horizon` metres. The sun or
    /// moon is `toward` there. A pixel of the picture takes `block` of the canvas each way, and is
    /// `pixel` metres wide a metre away.
    pub fn draw(
        &self,
        painter: &mut Painter<'_>,
        camera: &Camera3D,
        horizon: f32,
        toward: Vec3,
        (block, pixel): (u16, f32),
    ) {
        let eye = camera.eye;
        let frustum = Frustum::new(Mat4::from_cols_array_2d(&camera.view_proj()));
        let growing = self.coming.iter().filter(|_| self.rising);
        // Whoever is close to the rooms gets to see them, once they are complete.
        let has_rooms = self.handed > 0.0;
        // A city changes its look at once, and its home may have no meshes of its own.
        let look = if has_rooms {
            self.shown_look
        } else {
            self.look
        };
        let detailed = self.detailed.filter(|_| look == Look::Detailed);
        let materials = detailed.unwrap_or(self.pixels);
        let adapted = detailed.map_or(1.0, |_| self.adapted);
        let house = self.town.as_ref().map_or(1, Town::home_number);
        let house = number_for_lamps(house);
        let place = MeshInstance::new(transform::identity(), [adapted, self.handed, house, 1.0]);
        if let Some(town) = &self.town {
            let view = (eye.into(), &frustum);
            let aerial = (self.aerials.1, pixel);
            let drawn_with = (aerial, self.fittings.material());
            crate::app::tour::span("town draw", || {
                town.draw(painter, view, toward, (self.handed, adapted), drawn_with);
            });
            town.tally(view, toward, self.handed);
            let horizon = horizon.min(VIEW);
            town.draw_land(painter, view, (materials.ground, horizon), adapted);
        }
        let own = self.shown.iter().chain(growing).filter(|_| has_rooms);
        for ((number, _), zone) in own {
            self.draw_zone(painter, (*number, zone), place, (&materials, &frustum));
        }

        // The same as those of the city's home, which are drawn until it has been handed over.
        if let Some(mesh) = self.aerials.0.filter(|_| self.handed >= 1.0) {
            aerials::draw(painter, (mesh, self.aerials.1), Mat4::IDENTITY, pixel);
        }
        self.draw_lamps(painter, house);

        if self.town.is_none() {
            // A touch below the floors at street level, which would flicker with it otherwise.
            let land = MeshInstance::new(
                transform::translation([0.0, -0.02, 0.0]),
                [adapted, 0.0, 0.0, horizon],
            );
            painter.mesh_ex(self.ground, land.with_params(self.site), materials.ground);
        }
        let sky = MeshInstance::new(transform::translation(eye), [1.0; 4]).with_params([
            adapted,
            f32::from(block),
            0.0,
            0.0,
        ]);
        painter.mesh_ex(self.sky, sky, materials.sky);
    }

    /// Draw the street lanterns, the house numbers and the fittings of the house with that number for
    /// lamps, as far as it has been handed over.
    fn draw_lamps(&self, painter: &mut Painter<'_>, house: f32) {
        self.lanterns.draw(painter);
        self.plates.draw(painter);
        self.fittings.draw(painter, house, self.handed);
        self.specks.draw_halos(painter, self.lanterns.all_lamps());
    }

    /// Draw what is so small and quick that the mean of several frames would lose it. A
    /// pixel of the picture takes `block` of the canvas each way.
    pub fn draw_specks(&self, painter: &mut Painter<'_>, eye: Vec3, block: u16) {
        let lamps = self.lanterns.lamps(eye);
        self.specks.draw_dust(painter, block);
        self.specks.draw_insects(painter, &lamps, block);
    }
}

/// Whether the home should be drawn from its own zones: if it `has_rooms` on display and they
/// `is_ready`, or if that has begun with `handed`. Rooms that come in later as one walks on are rough
/// for a moment, as everywhere outside the city, rather than parts again.
fn is_handed(has_rooms: bool, is_ready: bool, handed: f32) -> bool {
    has_rooms && (is_ready || handed > 0.0)
}

/// How much of the home is drawn from its own zones `dt` seconds after `handed`, going toward all of it
/// if it `is_handed`, and toward none otherwise, over [`HANDING`].
fn fade(handed: f32, is_handed: bool, dt: f32) -> f32 {
    let step = dt / HANDING;
    let goal = if is_handed { 1.0 } else { 0.0 };

    handed + (goal - handed).clamp(-step, step)
}

/// The number of a house as `lamps.wgsl` wants it: negative if nothing should flicker.
fn number_for_lamps(house: i32) -> f32 {
    float(if is_calm() { -house } else { house })
}

/// What the ground shader needs to lay paths: half the building's length and depth, the length
/// of a section, and where in it the door is. In metres.
///
/// A house of several blocks is one to it, as large as all of them and without any doors: the only one is
/// too far away to be seen.
fn site(building: &Building) -> [f32; 4] {
    if !building.wings.is_empty() {
        let size = building.outline().size();
        return [metres(size.x) * 0.5, metres(size.z) * 0.5, 2000.0, 1000.0];
    }

    let door = building
        .openings
        .iter()
        .find(|o| o.kind == crate::building::OpeningKind::StreetDoor)
        .map_or(0, |o| i32::midpoint(o.x[0], o.x[1]));

    [
        metres(building.length()) * 0.5,
        metres(building.depth()) * 0.5,
        metres(building.design.section.length()),
        metres(door),
    ]
}

/// How far someone is from the facades of `building`, in units: negative inside.
fn distance(building: &Building, walker: &Walker) -> f32 {
    let blocks = building.blocks();

    blocks
        .map(|(_, block)| distance_to_block(block, walker))
        .fold(f32::MAX, f32::min)
}

/// The same for the first block of `building` alone.
fn distance_to_block(building: &Building, walker: &Walker) -> f32 {
    let p = building.bend.to_local(walker.feet);
    let off_x = (-p.x).max(p.x - float(building.length()));
    let off_z = (-p.z).max(p.z - float(building.depth()));

    off_x.max(off_z)
}

/// The rooms someone at `walker` can look into, in each block that is close, with its number.
fn rooms_around(building: &Building, walker: &Walker) -> Vec<(usize, Open)> {
    let blocks = building.blocks().enumerate();

    blocks
        .filter_map(|(number, (_, block))| Some((number, rooms_of_block(block, walker)?)))
        .collect()
}

/// Those in the first block of `building`; `None` away from it.
fn rooms_of_block(building: &Building, walker: &Walker) -> Option<Open> {
    if distance_to_block(building, walker) > NEARBY {
        return None;
    }

    let p = building.bend.to_local(walker.feet);
    let design = &building.design;
    let at = |v: f32, size: i32| crate::units::cell(v / float(size));
    let section = at(p.x, design.section.length()).clamp(0, building.spec.sections - 1);
    let height = p.y + 2.0 - float(design.plinth);
    let storey = at(height, design.storey_height).clamp(0, design.storeys - 1);

    let last = building.spec.sections - 1;

    Some(Open {
        // Along a corridor one sees the whole house.
        sections: if design.section.has(RoomKind::Corridor) {
            [0, last]
        } else {
            [(section - 1).max(0), (section + 1).min(last)]
        },
        storeys: [(storey - 1).max(0), (storey + 1).min(design.storeys - 1)],
    })
}

/// The outside zones of all blocks.
fn outside_zones(building: &Building) -> Vec<Spot> {
    let blocks = building.blocks().enumerate();

    blocks
        .flat_map(|(number, (_, block))| {
            let zones = Zone::outside(block).into_iter();
            zones.map(move |zone| (number, zone))
        })
        .collect()
}

/// The zones of open rooms, by block.
fn inside_zones(open: &[(usize, Open)]) -> Vec<Spot> {
    let mut zones = Vec::new();
    for (number, open) in open {
        for section in open.sections[0]..=open.sections[1] {
            zones.push((*number, Zone::Stairwell { section }));
            let storeys = open.storeys[0]..=open.storeys[1];
            zones.extend(storeys.map(|storey| (*number, Zone::Flats { section, storey })));
        }
    }

    zones
}

/// Send a chunk to the GPU.
fn upload(gfx: &mut Graphics, chunk: &Chunk, grade: Grade) -> Loaded {
    let positions = [&chunk.solid, &chunk.open]
        .into_iter()
        .flat_map(|g| &g.vertices);
    let (low, high) = positions.fold((Vec3::MAX, Vec3::MIN), |(low, high), v| {
        (low.min(v.position), high.max(v.position))
    });

    Loaded {
        meshes: Meshes::upload(gfx, chunk, "chunk"),
        bounds: [low, high],
        grade,
    }
}

/// Send triangles to the GPU; `None` if there are none.
fn upload_mesh(gfx: &mut Graphics, geometry: &Geometry) -> Option<MeshId> {
    let vertex = |v: &crate::mesh::bake::Vertex| {
        let [room, section, storey] = v.place;
        MeshVertex::new(v.position.to_array(), v.normal.to_array())
            .with_uv(v.texel)
            .with_data(v.area)
            // See `carried` in `rooms.wgsl`.
            .with_color([room + 2.0 * f32::from(v.lamp), section, storey, v.record])
    };
    let vertices: Vec<MeshVertex> = geometry.vertices.iter().map(vertex).collect();

    (!vertices.is_empty()).then(|| gfx.create_mesh(&vertices, &geometry.indices))
}

/// A cube around the camera, beyond everything else.
fn sky_mesh(gfx: &mut Graphics) -> MeshId {
    /// Half its edge length, in metres.
    const FAR: f32 = 1000.0;
    let mut vertices = Vec::new();
    let mut indices: Vec<u16> = Vec::new();
    for (base, dir) in (0..).step_by(4).zip(Dir::ALL) {
        let normal = dir.step().as_vec3();
        let [u, v] = dir.tangents();
        for [a, b] in [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]] {
            let mut p = normal;
            p[u] = a;
            p[v] = b;
            vertices.push(MeshVertex::new((p * FAR).to_array(), normal.to_array()));
        }

        indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
    }

    gfx.create_mesh(&vertices, &indices)
}

/// The space the camera sees.
struct Frustum {
    /// Its sides, pointing inwards. Near and far do not matter here.
    planes: [Vec4; 4],
}

impl Frustum {
    /// From the camera's matrix.
    fn new(view_proj: Mat4) -> Self {
        let [x, y, w] = [view_proj.row(0), view_proj.row(1), view_proj.row(3)];
        Self {
            planes: [w + x, w - x, w + y, w - y],
        }
    }

    /// Whether any of the box with the given corners may be in view.
    fn sees(&self, [low, high]: [Vec3; 2]) -> bool {
        self.planes.iter().all(|plane| {
            let towards = plane.truncate().cmpgt(Vec3::ZERO);
            Vec3::select(towards, high, low).extend(1.0).dot(*plane) > 0.0
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec::Spec;

    /// The parts stay until the zones are complete, then give way over [`HANDING`] and do not come back
    /// while rooms are on display.
    #[test]
    fn the_home_fades_to_its_own_zones_once_they_are_complete() {
        let frame = HANDING / 4.0;
        let mut handed = 0.0;
        let mut step = |has_rooms, is_ready| {
            handed = fade(handed, is_handed(has_rooms, is_ready, handed), frame);
            handed
        };

        assert_eq!(step(true, false), 0.0, "rough rooms");
        assert_eq!(step(false, true), 0.0, "no rooms");
        let fading = [true; 4].map(|_| step(true, true));
        assert_eq!(fading, [0.25, 0.5, 0.75, 1.0]);
        assert_eq!(step(true, false), 1.0, "rough rooms further on");
        assert_eq!(step(false, true), 0.75, "walking off");
        assert_eq!(step(true, false), 1.0, "back before it is gone");
    }

    /// The shader lays a path in front of each door it knows.
    #[test]
    fn paths_lead_to_doors() {
        for kind in Kind::ALL {
            let building = Building::generate(Spec::usual(kind, 17));
            let [half, _, every, door] = site(&building);
            // The same as in `ground.wgsl`.
            let is_path = |x: f32| {
                let away = ((x - door) / every + 0.5).rem_euclid(1.0) - 0.5;
                away.abs() * every < 1.2
            };
            let doors = building.openings.iter();
            let doors = doors.filter(|o| o.kind == crate::building::OpeningKind::StreetDoor);
            let doors: Vec<f32> = doors.map(|o| metres(o.x[0] + o.x[1]) * 0.5).collect();

            for x in (0..)
                .map(|i| float(i) * 0.5)
                .take_while(|x| *x < 2.0 * half)
            {
                let is_at_door = doors.iter().any(|at| (at - x).abs() < 1.5);
                let is_wrong = is_path(x) && (!building.wings.is_empty() || !is_at_door);
                assert!(!is_wrong, "{kind:?}: a path at {x} m");
            }
        }
    }
}
