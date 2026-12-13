//! The land around a building, whose paths and streets follow its line.
//!
//! The shader lays them out in the coordinates of the straight building: metres along and across
//! it from its middle. Every vertex carries them, next to its place in the world.

use game_toolkit::prelude::{Graphics, MeshId, MeshVertex};
use glam::{Vec2, Vec3};

use crate::building::Building;
use crate::units::{float, id, metres};

/// Half the size of the ground, in metres.
const SIZE: f32 = 700.0;
/// Around a bent building, how far from its middle line the streets follow it, in metres.
/// Further off, the land inside a bend would overlap itself.
const REACH: i32 = 60;
/// Size of the steps that takes, in metres: small enough for lines to look straight.
const STEP: i32 = 5;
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
        land.add_strips(building, &kinks);
    }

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

    /// Add strips along each straight piece of a bent building, and beyond its ends unless those
    /// meet.
    fn add_strips(&mut self, building: &Building, kinks: &[i32]) {
        let length = building.length();
        let beyond = if building.is_closed() { 0 } else { 8000 };
        let mut lines = vec![-beyond];
        lines.extend(kinks);
        lines.push(length + beyond);

        let middle = Vec2::new(metres(length), metres(building.depth())) * 0.5;
        let corner = |x: i32, off: i32| {
            let at = Vec2::new(metres(x), float(off) + middle.y);
            let world = building
                .bend
                .to_world(Vec3::new(at.x, 0.0, at.y) / metres(1));
            (Vec2::new(world.x, world.z), 0.0, at - middle)
        };
        for piece in lines.windows(2) {
            let mut off = -REACH;
            while off < REACH {
                let next = off + STEP;
                self.add([
                    corner(piece[0], off),
                    corner(piece[1], off),
                    corner(piece[1], next),
                    corner(piece[0], next),
                ]);
                off = next;
            }
        }
    }
}
