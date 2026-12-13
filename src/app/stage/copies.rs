//! Many buildings of one type, drawn from a kit of shared parts.

use game_toolkit::prelude::{Graphics, MeshInstance, Painter, TextureId};
use glam::{Mat4, Vec3};

use super::materials::Parts;
use super::{Geometry, MeshId, upload_mesh};
use crate::building::Building;
use crate::kit::{self, Copy, Kit};
use crate::mesh::bake::Chunk;
use crate::spec::{Look, Spec};
use crate::units::{float, metres};

/// Free space between buildings, along and across them, in metres.
const GAPS: [f32; 2] = [14.0, 26.0];

/// A part on the GPU, with all its copies.
struct Loaded {
    /// The solid surfaces.
    solid: Option<MeshId>,
    /// The surfaces with glass or holes.
    open: Option<MeshId>,
    /// What keeps the sun out of windows.
    glazing: Option<MeshId>,
    /// What they are painted with.
    texture: TextureId,
    /// One per copy.
    instances: Vec<MeshInstance>,
}

/// The copies, put up one per frame.
pub(super) struct Copies {
    /// What the first one was generated from. The others have the next seeds.
    first: Spec,
    /// How many there will be.
    wanted: u32,
    /// How many there are.
    count: u32,
    /// What parts there are.
    kit: Kit,
    /// The parts, by number.
    parts: Vec<Loaded>,
    /// Bytes of the parts on the GPU: textures and meshes.
    bytes: [usize; 2],
}

impl Copies {
    /// Nothing yet of `wanted` buildings, the first of which is that of `first`.
    pub fn new(first: Spec, wanted: u32, look: Look) -> Self {
        Self {
            first,
            wanted,
            count: 0,
            kit: Kit::new(look),
            parts: Vec::new(),
            bytes: [0; 2],
        }
    }

    /// Put up the next one, if any is missing. Whether there was.
    pub fn load(&mut self, gfx: &mut Graphics) -> bool {
        if self.count == self.wanted {
            return false;
        }

        let building = Building::generate(Spec {
            seed: self.first.seed.wrapping_add(self.count),
            ..self.first
        });
        let place = Mat4::from_translation(place(&building, self.count));
        let (copies, new) = self.kit.assemble(&building);
        for chunk in &new {
            let size = kit::size(chunk);
            self.bytes = [0, 1].map(|i| self.bytes[i] + size[i]);
            self.parts.push(upload(gfx, chunk));
        }
        for copy in copies {
            let part = &mut self.parts[copy.part as usize];
            part.instances.push(instance(place, &copy));
        }

        self.count += 1;
        if self.count == self.wanted {
            let [texture, mesh] = self.bytes.map(|b| b / 1000);
            let copies: usize = self.parts.iter().map(|p| p.instances.len()).sum();
            log::info!(
                "{} buildings: {copies} copies of {} parts, {texture} kB of texture, {mesh} kB of mesh",
                self.count,
                self.parts.len()
            );
        }

        true
    }

    /// Draw all of them but, if `skips_first`, the one that is on display with its rooms.
    /// `adapted` is how used to the light indoors the eye is.
    ///
    /// shortcut: hands every copy to the painter each frame, which takes a few milliseconds for a
    /// hundred thousand; keep them on the GPU once there is culling.
    pub fn draw(
        &self,
        painter: &mut Painter<'_>,
        materials: &Parts,
        skips_first: bool,
        adapted: f32,
    ) {
        for part in &self.parts {
            let copies = part
                .instances
                .iter()
                .filter(|i| !skips_first || i.color[1] > 0.5);
            for copy in copies {
                let [_, rest @ ..] = copy.color;
                let copy = MeshInstance {
                    color: [adapted, rest[0], rest[1], rest[2]],
                    ..*copy
                };
                if let Some(mesh) = part.solid {
                    painter.mesh_textured(mesh, copy, materials.solid, part.texture);
                }
                if let Some(mesh) = part.open {
                    painter.mesh_textured(mesh, copy, materials.open, part.texture);
                }
                if let Some(mesh) = part.glazing {
                    painter.mesh_ex(mesh, copy, materials.blind);
                }
            }
        }
    }

    /// Remove them from the GPU.
    pub fn clear(self, gfx: &mut Graphics) {
        for part in self.parts {
            for mesh in [part.solid, part.open, part.glazing].into_iter().flatten() {
                gfx.remove_mesh(mesh);
            }

            gfx.remove_texture(part.texture);
        }
    }
}

/// Where building `number` stands: on a square spiral around the first.
fn place(building: &Building, number: u32) -> Vec3 {
    let [low, high] = [0, building.length()].map(|x| {
        let ends = [0, building.depth()].map(|z| {
            let corner = Vec3::new(float(x), 0.0, float(z));
            building.bend.to_world(corner)
        });
        (ends[0].min(ends[1]), ends[0].max(ends[1]))
    });
    let straight = high.1 - low.0;
    let is_straight = building.bend.kinks().next().is_none();
    // A bent one takes up as much space as it is long, at most.
    let length = metres(building.length());
    let size = if is_straight {
        straight
    } else {
        Vec3::splat(length)
    };
    let [x, z] = spiral(number);

    Vec3::new(
        float(x) * (size.x + GAPS[0]),
        0.0,
        float(z) * (size.z + GAPS[1]),
    )
}

/// The cell that comes `number`th on a square spiral that starts at the origin.
fn spiral(number: u32) -> [i32; 2] {
    let [mut x, mut z] = [0_i32; 2];
    let [mut dx, mut dz] = [1, 0];
    for _ in 0..number {
        x += dx;
        z += dz;
        let is_corner = x == z || (x < 0 && x == -z) || (x > 0 && x == 1 - z);
        if is_corner {
            [dx, dz] = [-dz, dx];
        }
    }

    [x, z]
}

/// What the painter needs for a copy of a building at `place`. The second number of its tint tells
/// the first building from the others; shaders do not use it.
fn instance(place: Mat4, copy: &Copy) -> MeshInstance {
    let model = (place * copy.place).to_cols_array_2d();
    let is_first = place == Mat4::IDENTITY;

    MeshInstance::new(model, [1.0, if is_first { 0.0 } else { 1.0 }, 1.0, 1.0])
        .with_params(copy.colours.map(f32::from))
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
        instances: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_two_buildings_stand_in_the_same_place() {
        let mut places: Vec<_> = (0..81).map(spiral).collect();
        assert_eq!(places[0], [0, 0]);
        assert!(places.iter().flatten().all(|c| c.abs() <= 4));
        places.sort_unstable();
        places.dedup();

        assert_eq!(places.len(), 81);
    }
}
