//! Packs the faces of a zone into one texture, paints every texel and builds the triangles.

use glam::{IVec3, Vec3};

use super::space::Space;
use super::{Face, Zone};
use crate::building::Building;
use crate::paint::{self, Rgba, Texel};
use crate::solids::Opacity;
use crate::spec::Look;
use crate::units::{Rect, float, id, index};

/// Width limit of a chunk's texture. Every WebGL2 device supports it.
const MAX_WIDTH: i32 = 2048;

/// A corner of a face, in the world.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Vertex {
    /// Position in metres.
    pub position: Vec3,
    /// Unit normal.
    pub normal: Vec3,
    /// Position in the texture, in texels.
    pub texel: [f32; 2],
    /// The face's rectangle in the texture, in texels: `[u0, v0, u1, v1]`. In the detailed look
    /// the place within the pattern instead, then the size of the pattern, both in metres.
    pub area: [f32; 4],
    /// `[room, section, storey]`: whether it faces a room, and which flat it belongs to. The
    /// storey is -1 for stairwell windows, which go with every storey.
    pub place: [f32; 3],
    /// The number of its record at the start of the texture; only in the detailed look, see
    /// [`Chunk::texels`].
    pub record: f32,
}

/// Triangles.
#[derive(Clone, Debug, Default)]
pub struct Geometry {
    /// Four per face.
    pub vertices: Vec<Vertex>,
    /// Three per triangle.
    pub indices: Vec<u32>,
}

/// A zone ready for upload.
#[derive(Clone, Debug)]
pub struct Chunk {
    /// Surfaces that are solid all over, and so cast proper shadows.
    pub solid: Geometry,
    /// Surfaces with glass or holes.
    pub open: Geometry,
    /// The glazed ones of `open` once more, as seen from the street: what has to keep the sun out
    /// as long as there are no rooms behind them.
    pub glazing: Geometry,
    /// Width and height of the texture, in texels.
    pub size: [u32; 2],
    /// The texture: sRGB rows, see [`paint`] for the meaning of alpha. In the detailed look it
    /// starts with one record per face, saying what it is made of; the rest holds in alpha how
    /// much of the sky each place sees.
    pub texels: Vec<u8>,
}

/// How far from a surface the painter looks for what casts soft shadows on it, in units.
const SHADOWS: i32 = 6;

impl Chunk {
    /// Build the chunk of `zone`.
    #[must_use]
    pub fn new(building: &Building, zone: Zone, look: Look) -> Self {
        if look == Look::Detailed {
            return super::detailed::chunk(building, zone);
        }

        let faces = split_at_kinks(building, super::faces(building, zone, look));
        let sizes: Vec<_> = faces
            .iter()
            .map(|f| texels(&f.rect, look.texel()))
            .collect();
        let atlas = Atlas::pack(&sizes);
        let space = Space::around(building, &faces, SHADOWS);
        let mut chunk = Self {
            solid: Geometry::default(),
            open: Geometry::default(),
            glazing: Geometry::default(),
            size: atlas.size.map(i32::cast_unsigned),
            texels: vec![0; index(atlas.size[0] * atlas.size[1]) * 4],
        };
        for (face, &corner) in faces.iter().zip(&atlas.corners) {
            let opacity = building.solids[face.solid as usize].material.opacity();
            if opacity == Opacity::Glass && face.room.is_none() {
                add_quad(&mut chunk.glazing, building, face, corner, look.texel());
            }

            let geometry = match opacity {
                Opacity::Opaque => &mut chunk.solid,
                Opacity::Glass | Opacity::Cutout => &mut chunk.open,
            };
            add_quad(geometry, building, face, corner, look.texel());
            paint_face(&mut chunk, (building, &space), face, corner, look.texel());
        }

        chunk
    }
}

/// Cut faces where a bent building turns, so each stays flat in the world.
pub(super) fn split_at_kinks(building: &Building, faces: Vec<Face>) -> Vec<Face> {
    let kinks: Vec<i32> = building.bend.kinks().collect();
    let mut out = Vec::with_capacity(faces.len());
    for mut face in faces {
        // Faces looking along the building span no `x`.
        if face.dir.axis() != 0 {
            let [from, to] = [face.rect.min[0], face.rect.max[0]];
            for &x in kinks.iter().filter(|&&x| from < x && x < to) {
                let mut before = face;
                before.rect.max[0] = x;
                face.rect.min[0] = x;
                out.push(before);
            }
        }

        out.push(face);
    }

    out
}

/// Where each face's texels go.
pub(super) struct Atlas {
    /// Width and height.
    pub size: [i32; 2],
    /// The lowest corner of each face.
    pub corners: Vec<[i32; 2]>,
}

impl Atlas {
    /// Place rectangles of the given sizes on shelves, tallest first.
    pub fn pack(sizes: &[[i32; 2]]) -> Self {
        let area: i32 = sizes.iter().map(|s| s[0] * s[1]).sum();
        let widest = sizes.iter().map(|s| s[0]).max().unwrap_or(1);
        let mut width = 64;
        while width < MAX_WIDTH && (width * width < area || width < widest) {
            width *= 2;
        }

        let mut order: Vec<usize> = (0..sizes.len()).collect();
        order.sort_by_key(|&i| (-sizes[i][1], i));
        let mut corners = vec![[0; 2]; sizes.len()];
        let (mut x, mut y, mut shelf) = (0, 0, 0);
        for i in order {
            let [w, h] = sizes[i];
            if x + w > width {
                y += shelf;
                x = 0;
                shelf = 0;
            }

            corners[i] = [x, y];
            x += w;
            shelf = shelf.max(h);
        }

        Self {
            size: [width, (y + shelf).max(1)],
            corners,
        }
    }
}

/// Size of `rect` in texels. Rectangles that do not fit the texel grid get a partial last one.
pub(super) fn texels(rect: &Rect, texel: i32) -> [i32; 2] {
    [0, 1].map(|axis| (rect.max[axis] - rect.min[axis] + texel - 1) / texel)
}

/// Add the two triangles of `face`, whose texels start at `corner`.
pub(super) fn add_quad(
    out: &mut Geometry,
    building: &Building,
    face: &Face,
    corner: [i32; 2],
    texel: i32,
) {
    let [u, v] = face.dir.tangents();
    let middle = float(face.rect.min[0] + face.rect.max[0]) * 0.5;
    let along = if u == 0 { middle } else { float(face.plane) };
    let normal = building
        .bend
        .normal_to_world(along, face.dir.step().as_vec3());
    let size = texels(&face.rect, texel);
    let area = [
        corner[0],
        corner[1],
        corner[0] + size[0],
        corner[1] + size[1],
    ]
    .map(float);
    let place = place(building, face);
    let base = id(out.vertices.len());
    for [a, b] in [[0, 0], [1, 0], [1, 1], [0, 1]] {
        let pick = |t: i32, axis: usize| {
            if t == 0 {
                face.rect.min[axis]
            } else {
                face.rect.max[axis]
            }
        };
        let at = [pick(a, 0), pick(b, 1)];
        let mut p = Vec3::ZERO;
        p[face.dir.axis()] = float(face.plane);
        p[u] = float(at[0]);
        p[v] = float(at[1]);
        let offset = [0, 1].map(|axis| float(at[axis] - face.rect.min[axis]) / float(texel));
        out.vertices.push(Vertex {
            position: building.bend.to_world(p),
            normal,
            texel: [area[0] + offset[0], area[1] + offset[1]],
            area,
            place,
            record: 0.0,
        });
    }

    out.indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
}

/// See [`Vertex::place`].
pub(super) fn place(building: &Building, face: &Face) -> [f32; 3] {
    let design = &building.design;
    let bounds = building.solids[face.solid as usize].bounds;
    let middle = (bounds.min + bounds.max) / 2;
    let section = middle.x.div_euclid(design.section.length());
    let stairs = building.in_stairwell(&bounds);
    let storey = (middle.y - design.plinth).div_euclid(design.storey_height);
    let room = i32::from(face.room.is_some());

    [room, section, if stairs { -1 } else { storey.max(0) }].map(float)
}

/// Paint all texels of `face`.
fn paint_face(
    chunk: &mut Chunk,
    (building, space): (&Building, &Space),
    face: &Face,
    corner: [i32; 2],
    texel: i32,
) {
    let [u, v] = face.dir.tangents();
    let [w, h] = texels(&face.rect, texel);
    let width = chunk.size[0].cast_signed();
    let mut cell = IVec3::ZERO;
    cell[face.dir.axis()] = face.plane - i32::from(face.dir.positive());
    let first = Texel {
        building,
        solid: &building.solids[face.solid as usize],
        dir: face.dir,
        room: face.room.map(|r| &building.rooms[r as usize]),
        cell,
        size: texel,
    };
    for b in 0..h {
        for a in 0..w {
            cell[u] = face.rect.min[0] + a * texel;
            cell[v] = face.rect.min[1] + b * texel;
            let place = Texel { cell, ..first };
            let Rgba(color) = paint::texel(&place, |p| space.is_opaque(p));
            let at = index((corner[1] + b) * width + corner[0] + a) * 4;
            chunk.texels[at..at + 4].copy_from_slice(&color);
        }
    }
}
