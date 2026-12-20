//! The land around a building, whose paths and streets follow its line.
//!
//! The shader lays them out in the coordinates of the straight building: metres along and across
//! it from its middle. Every vertex carries them, next to its place in the world.

use game_toolkit::prelude::{Graphics, MeshId, MeshVertex};
use glam::{Vec2, Vec3};

use crate::building::Building;
use crate::city::{BACK, BLOCK, LANE, Plot, SIDE};
use crate::units::{cell, float, id, metres};

/// Half the size of the ground, in metres.
const SIZE: f32 = 700.0;
/// Around a bent building, how far from its middle line the streets follow it, in metres.
/// Further off, the land inside a bend would overlap itself.
const REACH: i32 = 60;
/// Size of the steps that takes, in metres: small enough for lines to look straight.
const STEP: usize = 5;
/// Across coordinate of land without any paths.
const NOWHERE: f32 = 5000.0;
/// How much lower that lies, in metres, not to flicker through the rest.
const BELOW: f32 = 0.04;

/// The land around `building` at street level.
pub(super) fn mesh(gfx: &mut Graphics, building: &Building) -> MeshId {
    let mut land = Land::default();
    let kinks: Vec<i32> = building.bend.kinks().collect();
    if kinks.is_empty() {
        land.add_square(|p| (0.0, p));
    } else {
        land.add_square(|_| (-BELOW, Vec2::new(0.0, NOWHERE)));
        let rows: Vec<f32> = (-REACH..=REACH).step_by(STEP).map(float).collect();
        let beyond = if building.is_closed() { 0.0 } else { 500.0 };
        land.add_strips(building, &kinks, (beyond, &rows));
    }

    gfx.create_mesh(&land.vertices, &land.indices)
}

/// The land of `building` in the city, around its middle and not turned.
/// The corners and triangles of the land of a building, which take too long to work out in a frame of
/// the city.
pub(super) fn lot(building: &Building) -> (Vec<MeshVertex>, Vec<u32>) {
    let plot = Plot::of(building.spec);
    let mut land = Land::default();
    let kinks: Vec<i32> = building.bend.kinks().collect();
    if kinks.is_empty() {
        let size = plot.size();
        land.add_rectangle([plot.low, plot.low + size]);
    } else {
        let depth = metres(building.depth()) * 0.5;
        let rows = [-depth - plot.front, depth + BACK];
        let side = if building.is_closed() { 0.0 } else { SIDE };
        land.add_strips(building, &kinks, (side, &rows));
    }

    (land.vertices, land.indices)
}

/// The ground of a whole block with its roads, from its lowest corner on.
pub(super) fn block(gfx: &mut Graphics) -> MeshId {
    let mut land = Land::default();
    land.add_rectangle([Vec2::ZERO, Vec2::splat(BLOCK)]);
    for vertex in &mut land.vertices {
        // Tells the shader that these are no places around a building.
        vertex.data[2] = 1.0;
    }

    gfx.create_mesh(&land.vertices, &land.indices)
}

/// A metre of service road, from the facade of its building at 0 on.
pub(super) fn lane(gfx: &mut Graphics) -> MeshId {
    let mut land = Land::default();
    land.add_rectangle([Vec2::new(0.0, -LANE), Vec2::new(1.0, -6.8)]);

    gfx.create_mesh(&land.vertices, &land.indices)
}

/// Triangles being collected.
#[derive(Default)]
struct Land {
    /// Their corners.
    vertices: Vec<MeshVertex>,
    /// Three per triangle.
    indices: Vec<u32>,
}

impl Land {
    /// Add four corners given in order around a surface: places in the world (x, z), their
    /// height, and their coordinates along and across the building.
    fn add(&mut self, corners: [(Vec2, f32, Vec2); 4]) {
        let base = id(self.vertices.len());
        self.vertices.extend(corners.map(|(p, y, at)| {
            MeshVertex::new([p.x, y, p.y], [0.0, 1.0, 0.0]).with_data([at.x, at.y, 0.0, 0.0])
        }));
        self.indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
    }

    /// Add a square as large as the land, with the height and coordinates `lay` gives a place.
    fn add_square(&mut self, lay: impl Fn(Vec2) -> (f32, Vec2)) {
        let corners = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
        self.add(corners.map(|corner| {
            let p = Vec2::from(corner) * SIZE;
            let (height, at) = lay(p);
            (p, height, at)
        }));
    }

    /// Add a rectangle given by its lowest and highest corner, which lie where they are.
    fn add_rectangle(&mut self, [low, high]: [Vec2; 2]) {
        let corners = [
            low,
            Vec2::new(high.x, low.y),
            high,
            Vec2::new(low.x, high.y),
        ];
        self.add(corners.map(|p| (p, 0.0, p)));
    }

    /// Add strips along each straight piece of a bent building, and beyond its ends unless those
    /// meet: they go on there by `beyond` metres. `rows` are the lines between the strips, in metres
    /// from the middle of the building.
    fn add_strips(&mut self, building: &Building, kinks: &[i32], (beyond, rows): (f32, &[f32])) {
        let length = building.length();
        let beyond = cell(beyond / metres(1));
        let mut lines = vec![-beyond];
        lines.extend(kinks);
        lines.push(length + beyond);

        let middle = Vec2::new(metres(length), metres(building.depth())) * 0.5;
        let corner = |x: i32, off: f32| {
            let at = Vec2::new(metres(x), off + middle.y);
            let world = building
                .bend
                .to_world(Vec3::new(at.x, 0.0, at.y) / metres(1));
            (Vec2::new(world.x, world.z), 0.0, at - middle)
        };
        for piece in lines.windows(2) {
            for row in rows.windows(2) {
                self.add([
                    corner(piece[0], row[0]),
                    corner(piece[1], row[0]),
                    corner(piece[1], row[1]),
                    corner(piece[0], row[1]),
                ]);
            }
        }
    }
}
