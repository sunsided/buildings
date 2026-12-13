//! The meshes on display: built a few at a time, inside only where someone walks.

use std::collections::{BTreeMap, VecDeque};

use game_toolkit::prelude::{
    Camera as _, Camera3D, Graphics, MaterialDesc, MaterialId, MeshId, MeshInstance, MeshVertex,
    Painter, TextureId, transform,
};
use glam::{Mat4, Vec3, Vec4};

use crate::building::Building;
use crate::mesh::Zone;
use crate::mesh::bake::{Chunk, Geometry};
use crate::spec::Look;
use crate::units::{Dir, float, metres};
use crate::walk::Walker;

/// Distance from the facade, in units, at which the rooms behind it get loaded.
const NEARBY: f32 = 170.0;

/// Half the size of the ground, in metres.
const GROUND: f32 = 700.0;

/// A zone on the GPU.
struct Loaded {
    /// The solid surfaces.
    solid: Option<MeshId>,
    /// The surfaces with glass or holes.
    open: Option<MeshId>,
    /// What both are painted with.
    texture: TextureId,
    /// The corners of the box around it, in the world.
    bounds: [Vec3; 2],
}

/// Which rooms are shown through their windows: sections and storeys, both inclusive.
#[derive(Copy, Clone, Debug, PartialEq)]
struct Open {
    /// First and last section.
    sections: [i32; 2],
    /// First and last storey.
    storeys: [i32; 2],
}

/// The building's meshes, ground and sky.
pub(super) struct Stage {
    /// How zones are built.
    look: Look,
    /// Zones on display.
    shown: BTreeMap<Zone, Loaded>,
    /// The outside of the next building, while it is being built. The last one stays up until
    /// it is complete.
    coming: BTreeMap<Zone, Loaded>,
    /// Outside zones still to build.
    queue: VecDeque<Zone>,
    /// The rooms around the walker.
    open: Option<Open>,
    /// Draws painted surfaces.
    surface: MaterialId,
    /// The same without shadows, for glass and bars.
    pane: MaterialId,
    /// The ground and its material.
    ground: (MeshId, MaterialId),
    /// The sky and its material.
    sky: (MeshId, MaterialId),
}

impl Stage {
    /// Set up for `building` and queue its meshes.
    pub fn new(gfx: &mut Graphics, building: &Building, look: Look) -> Self {
        let surface = MaterialDesc::new("surface", include_str!("surface.wgsl")).with_texture();
        let ground = MaterialDesc::new("ground", include_str!("ground.wgsl"));
        let sky = MaterialDesc::new("sky", include_str!("sky.wgsl"));
        let mut stage = Self {
            look,
            shown: BTreeMap::new(),
            coming: BTreeMap::new(),
            queue: VecDeque::new(),
            open: None,
            pane: gfx.create_material(&surface.clone().with_casts_shadows(false)),
            surface: gfx.create_material(&surface),
            ground: (
                ground_mesh(gfx),
                gfx.create_material(&ground.with_casts_shadows(false)),
            ),
            sky: (
                sky_mesh(gfx),
                gfx.create_material(&sky.with_casts_shadows(false)),
            ),
        };
        stage.replace(building, look);

        stage
    }

    /// Show `building` instead, as soon as its outside is complete.
    pub fn replace(&mut self, building: &Building, look: Look) {
        self.look = look;
        self.queue = Zone::outside(building).into();
        self.open = None;
    }

    /// Build the next missing zone, if any. One per frame keeps the picture moving.
    pub fn load(&mut self, gfx: &mut Graphics, building: &Building, walker: Option<&Walker>) {
        if !self.queue.is_empty() || !self.coming.is_empty() {
            self.load_outside(gfx, building);
            return;
        }

        let wanted = walker.and_then(|w| rooms_around(building, w));
        let zones = wanted.map(|open| inside_zones(&open)).unwrap_or_default();
        if let Some(zone) = zones.iter().find(|z| !self.shown.contains_key(z)) {
            let chunk = Chunk::new(building, *zone, self.look);
            self.shown.insert(*zone, upload(gfx, &chunk));
            return;
        }

        // Everything in sight is there: show it, and drop what is out of sight.
        self.open = wanted;
        let gone =
            |z: &Zone, _: &mut Loaded| !matches!(z, Zone::Outside { .. }) && !zones.contains(z);
        for (_, old) in self.shown.extract_if(.., gone) {
            free(gfx, &old);
        }
    }

    /// Build the next outside zone; after the last one, swap the buildings.
    fn load_outside(&mut self, gfx: &mut Graphics, building: &Building) {
        // Started over: what was finished belongs to a building nobody will see.
        if self.queue.len() == Zone::outside(building).len() {
            for old in std::mem::take(&mut self.coming).into_values() {
                free(gfx, &old);
            }
        }
        if let Some(zone) = self.queue.pop_front() {
            let chunk = Chunk::new(building, zone, self.look);
            self.coming.insert(zone, upload(gfx, &chunk));
        }
        if self.queue.is_empty() {
            let last = std::mem::replace(&mut self.shown, std::mem::take(&mut self.coming));
            for old in last.into_values() {
                free(gfx, &old);
            }
        }
    }

    /// Draw everything in view. The land fades completely within `horizon` metres.
    pub fn draw(
        &self,
        painter: &mut Painter<'_>,
        building: &Building,
        camera: &Camera3D,
        horizon: f32,
    ) {
        let eye = camera.eye;
        let frustum = Frustum::new(Mat4::from_cols_array_2d(&camera.view_proj()));
        let place = MeshInstance::new(transform::identity(), [1.0; 4]);
        let open = self.open.map_or([1.0, 0.0, 0.0, 0.0], |o| {
            [o.sections[0], o.sections[1], o.storeys[0], o.storeys[1]].map(float)
        });
        for zone in self.shown.values() {
            // Hidden walls may still cast shadows into view.
            if let Some(mesh) = zone.solid {
                painter.mesh_textured(mesh, place.with_params(open), self.surface, zone.texture);
            }
            if let Some(mesh) = zone.open.filter(|_| frustum.sees(zone.bounds)) {
                painter.mesh_textured(mesh, place.with_params(open), self.pane, zone.texture);
            }
        }

        let land = MeshInstance::new(transform::identity(), [1.0, 1.0, 1.0, horizon]);
        painter.mesh_ex(
            self.ground.0,
            land.with_params(site(building)),
            self.ground.1,
        );
        let sky = MeshInstance::new(transform::translation(eye), [1.0; 4]);
        painter.mesh_ex(self.sky.0, sky, self.sky.1);
    }
}

/// What the ground shader needs to lay paths: half the building's length and depth, the length
/// of a section, and where in it the door is. In metres.
fn site(building: &Building) -> [f32; 4] {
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

/// The rooms someone at `walker` can look into; `None` away from the building.
fn rooms_around(building: &Building, walker: &Walker) -> Option<Open> {
    let p = building.bend.to_local(walker.feet);
    let off_x = (-p.x).max(p.x - float(building.length()));
    let off_z = (-p.z).max(p.z - float(building.depth()));
    if off_x.max(off_z) > NEARBY {
        return None;
    }

    let design = &building.design;
    let at = |v: f32, size: i32| crate::units::cell(v / float(size));
    let section = at(p.x, design.section.length()).clamp(0, building.spec.sections - 1);
    let height = p.y + 2.0 - float(design.plinth);
    let storey = at(height, design.storey_height).clamp(0, design.storeys - 1);

    Some(Open {
        sections: [
            (section - 1).max(0),
            (section + 1).min(building.spec.sections - 1),
        ],
        storeys: [(storey - 1).max(0), (storey + 1).min(design.storeys - 1)],
    })
}

/// The zones of open rooms.
fn inside_zones(open: &Open) -> Vec<Zone> {
    let mut zones = Vec::new();
    for section in open.sections[0]..=open.sections[1] {
        zones.push(Zone::Stairwell { section });
        let storeys = open.storeys[0]..=open.storeys[1];
        zones.extend(storeys.map(|storey| Zone::Flats { section, storey }));
    }

    zones
}

/// Send a chunk to the GPU.
fn upload(gfx: &mut Graphics, chunk: &Chunk) -> Loaded {
    let [width, height] = chunk.size;
    let positions = [&chunk.solid, &chunk.open]
        .into_iter()
        .flat_map(|g| &g.vertices);
    let (low, high) = positions.fold((Vec3::MAX, Vec3::MIN), |(low, high), v| {
        (low.min(v.position), high.max(v.position))
    });

    Loaded {
        solid: upload_mesh(gfx, &chunk.solid),
        open: upload_mesh(gfx, &chunk.open),
        texture: gfx.create_texture_rgba(width, height, &chunk.texels, Some("chunk")),
        bounds: [low, high],
    }
}

/// Send triangles to the GPU; `None` if there are none.
fn upload_mesh(gfx: &mut Graphics, geometry: &Geometry) -> Option<MeshId> {
    let vertex = |v: &crate::mesh::bake::Vertex| {
        let [room, section, storey] = v.place;
        MeshVertex::new(v.position.to_array(), v.normal.to_array())
            .with_uv(v.texel)
            .with_data(v.area)
            .with_color([room, section, storey, 1.0])
    };
    let vertices: Vec<MeshVertex> = geometry.vertices.iter().map(vertex).collect();

    (!vertices.is_empty()).then(|| gfx.create_mesh(&vertices, &geometry.indices))
}

/// Remove a zone from the GPU.
fn free(gfx: &mut Graphics, zone: &Loaded) {
    for mesh in [zone.solid, zone.open].into_iter().flatten() {
        gfx.remove_mesh(mesh);
    }

    gfx.remove_texture(zone.texture);
}

/// A large square at street level.
fn ground_mesh(gfx: &mut Graphics) -> MeshId {
    let corners = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
    let vertices = corners
        .map(|[x, z]: [f32; 2]| MeshVertex::new([x * GROUND, 0.0, z * GROUND], [0.0, 1.0, 0.0]));

    gfx.create_mesh(&vertices, &[0_u16, 1, 2, 0, 2, 3])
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
