//! Chunks of the detailed look: no painted texels, but a record per face that tells the shader
//! what to draw, and a coarse map of how open each place is to the sky.

use glam::{IVec3, Vec3};

use super::bake::{Atlas, Chunk, Geometry, add_quad, split_at_kinks, texels};
use super::space::Space;
use super::{Face, Zone};
use crate::building::Building;
use crate::paint::finish::Finish;
use crate::paint::{Rgb, Texel};
use crate::solids::{Material, Opacity};
use crate::spec::Look;
use crate::units::{Dir, IBox, Rect, cell, float, id, index, metres};

mod banister;

/// How far around a place shadows come from, in units.
const REACH: i32 = 15;

/// Texels per record. The shader uses the same number.
const RECORD: i32 = 8;

/// Build the chunk of `zone`.
pub(super) fn chunk(building: &Building, zone: Zone) -> Chunk {
    let mut faces = split_at_kinks(building, super::faces(building, zone, Look::Detailed));
    faces.retain(|f| banister::is_banister(building, f) || !is_back_of_bars(building, f));
    let faces = banister::with_whole_banisters(building, faces);
    let faces = split_at_panels(building, faces);
    let finishes: Vec<Finish> = faces.iter().map(|f| finish(building, f)).collect();

    let texel = Look::Detailed.texel();
    // A rim around each face lets the shader blend neighbouring texels.
    let sizes: Vec<_> = faces
        .iter()
        .map(|f| texels(&f.rect, texel).map(|s| s + 2))
        .collect();
    let atlas = Atlas::pack(&sizes);
    let [width, height] = atlas.size;
    let records = (id(faces.len()).cast_signed() * RECORD + width - 1) / width;
    let mut chunk = Chunk {
        solid: Geometry::default(),
        open: Geometry::default(),
        glazing: Geometry::default(),
        size: [width, records + height].map(i32::cast_unsigned),
        texels: vec![255; index(width * (records + height)) * 4],
    };

    let space = Space::new(building, surroundings(&faces));
    for (i, (face, finish)) in faces.iter().zip(&finishes).enumerate() {
        let number = id(i).cast_signed();
        let at = index(number * RECORD) * 4;
        chunk.texels[at..at + 20].copy_from_slice(&record(finish));
        let [x, y] = atlas.corners[i];
        let corner = [x, y + records];
        add_openness(&mut chunk, &space, face, corner, sizes[i]);

        let inner = corner.map(|c| c + 1);
        if banister::is_banister(building, face) {
            banister::add(&mut chunk.open, building, face, inner, number);
            continue;
        }

        for geometry in targets(&mut chunk, building, face).into_iter().flatten() {
            add_quad(geometry, building, face, inner, texel);
            fit_pattern(geometry, face, finish, inner, number);
        }
    }

    chunk
}

/// The box around `faces`, and as far as shadows on them come from.
fn surroundings(faces: &[Face]) -> IBox {
    let boxes = faces.iter().map(|f| {
        let mut bounds = IBox::new([f.plane; 2], [f.plane; 2], [f.plane; 2]);
        for (i, axis) in f.dir.tangents().into_iter().enumerate() {
            bounds.min[axis] = f.rect.min[i];
            bounds.max[axis] = f.rect.max[i];
        }

        bounds
    });
    let all = boxes.reduce(|a, b| a.union(&b));

    all.map_or(IBox::new([0; 2], [0; 2], [0; 2]), |b| b.grown(REACH))
}

/// The geometries `face` goes to.
fn targets<'a>(
    chunk: &'a mut Chunk,
    building: &Building,
    face: &Face,
) -> [Option<&'a mut Geometry>; 2] {
    let opacity = building.solids[face.solid as usize].material.opacity();
    match opacity {
        Opacity::Opaque => [Some(&mut chunk.solid), None],
        Opacity::Glass if face.room.is_none() => [Some(&mut chunk.open), Some(&mut chunk.glazing)],
        Opacity::Glass | Opacity::Cutout => [Some(&mut chunk.open), None],
    }
}

/// Whether `face` is a side of a railing that its front already stands for. The shader draws
/// round bars seen from both sides.
fn is_back_of_bars(building: &Building, face: &Face) -> bool {
    let solid = &building.solids[face.solid as usize];
    let [u, v] = face.dir.tangents().map(|axis| solid.bounds.size()[axis]);
    let front = face.dir.positive() && u.min(v) > 1;

    solid.material == Material::Bars && !front && face.dir != Dir::Up
}

/// Cut outer walls at the joints between panels.
fn split_at_panels(building: &Building, faces: Vec<Face>) -> Vec<Face> {
    let mut out = Vec::with_capacity(faces.len());
    let mut left = faces;
    while let Some(face) = left.pop() {
        let panel = finish(building, &face).frame;
        let wall = building.solids[face.solid as usize].material == Material::Facade;
        let Some(rect) = face
            .rect
            .intersect(&panel)
            .filter(|_| wall && face.room.is_none())
        else {
            out.push(face);
            continue;
        };

        let mut others = Vec::new();
        face.rect.subtract(&panel, &mut others);
        left.extend(others.into_iter().map(|rect| Face { rect, ..face }));
        out.push(Face { rect, ..face });
    }

    out
}

/// What `face` is made of.
fn finish(building: &Building, face: &Face) -> Finish {
    let [u, v] = face.dir.tangents();
    let mut cell = IVec3::ZERO;
    cell[face.dir.axis()] = face.plane - i32::from(face.dir.positive());
    cell[u] = face.rect.min[0];
    cell[v] = face.rect.min[1];

    Finish::of(&Texel {
        building,
        solid: &building.solids[face.solid as usize],
        dir: face.dir,
        room: face.room.map(|r| &building.rooms[r as usize]),
        cell,
        size: 1,
    })
}

/// The first five texels of a record: colours, with the numbers in alpha.
fn record(finish: &Finish) -> [u8; 20] {
    let [seed_low, seed_high, ..] = finish.seed.to_le_bytes();
    let [dark, medium, light] = finish.shades;
    let [first, second] = finish.accents;
    let texels = [
        (dark, finish.pattern as u8),
        (medium, seed_low),
        (light, seed_high),
        (first, finish.details[0]),
        (second, finish.details[1]),
    ];

    let mut bytes = [0; 20];
    let (out, _) = bytes.as_chunks_mut();
    for (out, (Rgb([r, g, b]), number)) in out.iter_mut().zip(texels) {
        *out = [r, g, b, number];
    }

    bytes
}

/// Give the last four vertices their place in the pattern instead of the texture's rectangle.
fn fit_pattern(out: &mut Geometry, face: &Face, finish: &Finish, corner: [i32; 2], record: i32) {
    let Rect { min, max } = finish.frame;
    let first = out.vertices.len() - 4;
    for vertex in &mut out.vertices[first..] {
        let at = [0, 1].map(|axis| {
            let units = (vertex.texel[axis] - float(corner[axis])) * float(Look::Detailed.texel());
            (units + float(face.rect.min[axis] - min[axis])) / float(crate::units::PER_METRE)
        });
        vertex.area = [
            at[0],
            at[1],
            metres(max[0] - min[0]),
            metres(max[1] - min[1]),
        ];
        vertex.record = float(record);
    }
}

/// Fill in how open each place on `face` is, rim included.
fn add_openness(chunk: &mut Chunk, space: &Space, face: &Face, corner: [i32; 2], size: [i32; 2]) {
    let [u, v] = face.dir.tangents();
    let texel = float(Look::Detailed.texel());
    let width = chunk.size[0].cast_signed();
    for b in 0..size[1] {
        for a in 0..size[0] {
            let inner = [a.clamp(1, size[0] - 2) - 1, b.clamp(1, size[1] - 2) - 1];
            let mut p = Vec3::ZERO;
            p[face.dir.axis()] = float(face.plane);
            p[u] = (float(inner[0]) + 0.5).mul_add(texel, float(face.rect.min[0]));
            p[v] = (float(inner[1]) + 0.5).mul_add(texel, float(face.rect.min[1]));
            let at = index((corner[1] + b) * width + corner[0] + a) * 4;
            chunk.texels[at + 3] = openness(space, face.dir, p);
        }
    }
}

/// The share of open space around a point on a surface, 255 for all.
fn openness(space: &Space, dir: Dir, p: Vec3) -> u8 {
    /// Distance along the surface, height above it, and how much a blocked place counts. Many
    /// small steps make a smooth shadow.
    const RINGS: [(f32, f32, f32); 6] = [
        (1.2, 0.7, 0.22),
        (2.4, 1.2, 0.20),
        (4.0, 2.0, 0.18),
        (6.0, 3.0, 0.16),
        (9.0, 4.5, 0.13),
        (13.0, 6.5, 0.11),
    ];
    let normal = dir.step().as_vec3();
    let mut blocked = 0.0;
    for (reach, height, weight) in RINGS {
        for (a, b) in [
            (1.0, 0.0),
            (0.7, 0.7),
            (0.0, 1.0),
            (-0.7, 0.7),
            (-1.0, 0.0),
            (-0.7, -0.7),
            (0.0, -1.0),
            (0.7, -0.7),
        ] {
            let mut q = p + normal * height;
            let [u, v] = dir.tangents();
            q[u] += a * reach;
            q[v] += b * reach;
            if space.is_opaque(IVec3::new(cell(q.x), cell(q.y), cell(q.z))) {
                blocked += weight / 8.0;
            }
        }
    }

    byte(1.0 - blocked)
}

/// `share` (0 to 1) as a byte.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "clamped to 0..=255"
)]
fn byte(share: f32) -> u8 {
    (share * 255.0).clamp(0.0, 255.0) as u8
}
