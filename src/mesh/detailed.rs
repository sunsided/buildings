//! Chunks of the detailed look: no painted texels, but a record per face that tells the shader
//! what to draw, and a coarse map of how open each place is to the sky.

use glam::{IVec3, Vec3};

use super::Face;
use super::bake::{
    Chunk, Geometry, add_quad, add_sheet as bake_sheet, targets as targets_of_sheet, texels,
};
use super::daylight::Daylight;
use super::space::Space;
use crate::building::Building;
use crate::paint::finish::Finish;
use crate::paint::part::{Part, plain};
use crate::paint::{Rgb, Texel};
use crate::solids::sheet::Sheet;
use crate::solids::{Material, Opacity};
use crate::spec::Look;
use crate::units::{Dir, Rect, float, id, index, metres};

mod banister;

/// How far around a place shadows come from, in units.
pub(super) const REACH: i32 = 15;

/// Texels per record. The shader uses the same number.
pub(super) const RECORD: i32 = 8;

/// The byte of a record, counted from its start, with the number of the box of the room behind it:
/// the alpha of its last texel. The shader looks there too.
pub(super) const ROOM_BYTE: usize = RECORD as usize * 4 - 1;

/// The faces to draw, with what they are made of: whole banisters, and outer walls in panels.
pub(super) fn prepare(
    building: &Building,
    mut faces: Vec<Face>,
    part: Option<Part>,
) -> (Vec<Face>, Vec<Finish>) {
    faces.retain(|f| banister::is_banister(building, f) || !is_back_of_bars(building, f));
    let faces = banister::with_whole_banisters(building, faces);
    let faces = split_at_panels(building, faces, part);
    let finishes = faces.iter().map(|f| finish(building, f, part)).collect();

    (faces, finishes)
}

/// How many rows of a texture `width` wide the records of so many faces take up.
pub(super) fn rows(faces: usize, width: i32) -> i32 {
    (id(faces).cast_signed() * RECORD + width - 1) / width
}

/// What casts the shadows on a face, and the corner and size of their place in the texture.
type Shadows<'a> = (&'a Space, [i32; 2], [i32; 2]);

/// Add a face with its record, the one of that `number`. `shadows` are what casts them, and the
/// corner and size of their place in the texture; or else where that says a face lies open.
pub(super) fn add(
    chunk: &mut Chunk,
    building: &Building,
    (face, finish): (&Face, &Finish),
    number: u32,
    shadows: Result<Shadows<'_>, [f32; 2]>,
) {
    let number = put_record(chunk, number, finish);
    if let Ok((space, corner, size)) = shadows {
        add_openness(chunk, space, face, corner, size);
    }

    let texel = Look::Detailed.texel();
    let inner = shadows.map_or([0; 2], |(_, corner, _)| corner.map(|c| c + 1));
    let before = [&chunk.solid, &chunk.open, &chunk.glazing].map(|g| g.vertices.len());
    if banister::is_banister(building, face) {
        banister::add(&mut chunk.open, building, face, inner, number);
    } else {
        for geometry in targets(chunk, building, face).into_iter().flatten() {
            add_quad(geometry, building, face, inner, texel);
            fit_pattern(geometry, face, finish, inner, number);
        }
    }

    if let Err(open) = shadows {
        let geometries = [&mut chunk.solid, &mut chunk.open, &mut chunk.glazing];
        for (geometry, before) in geometries.into_iter().zip(before) {
            for vertex in &mut geometry.vertices[before..] {
                vertex.texel = open;
            }
        }
    }
}

/// Write the record with that `number`. Returns the number.
fn put_record(chunk: &mut Chunk, number: u32, finish: &Finish) -> i32 {
    let number = number.cast_signed();
    let at = index(number * RECORD) * 4;
    chunk.texels[at..at + 28].copy_from_slice(&record(finish));
    // The number of the box of the room behind it, see `bake::Making::add_room`: none yet.
    chunk.texels[at + ROOM_BYTE] = 0;

    number
}

/// Add a sheet with its record, the one of that `number`. The texture says at `open` that a place
/// lies open.
pub(super) fn add_sheet(
    chunk: &mut Chunk,
    (building, part): (&Building, Option<Part>),
    sheet: &Sheet,
    number: u32,
    open: [f32; 2],
) {
    let low = sheet.solid.bounds.min;
    let finish = Finish::of(&Texel {
        building,
        solid: &sheet.solid,
        dir: Sheet::DIR,
        room: building.tower().filter(|_| sheet.inside),
        cell: low,
        size: 1,
        part,
    });
    let number = put_record(chunk, number, &finish);
    let Rect { min, max } = finish.frame;
    let start = [low.x - min[0], low.y - min[1]].map(float);
    let size = [metres(max[0] - min[0]), metres(max[1] - min[1])];
    for out in targets_of_sheet(chunk, sheet) {
        bake_sheet(out, building, sheet, |p| {
            let at = [0, 1].map(|i| (start[i] + p[i]) * metres(1));
            (open, [at[0], at[1], size[0], size[1]], float(number))
        });
    }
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

/// Cut outer walls at the joints between panels, or where one coat ends and the next begins.
fn split_at_panels(building: &Building, faces: Vec<Face>, part: Option<Part>) -> Vec<Face> {
    let mut out = Vec::with_capacity(faces.len());
    let mut left = faces;
    while let Some(face) = left.pop() {
        let panel = finish(building, &face, part).frame;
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
fn finish(building: &Building, face: &Face, part: Option<Part>) -> Finish {
    let [u, v] = face.dir.tangents();
    let mut cell = IVec3::ZERO;
    cell[face.dir.axis()] = face.plane - i32::from(face.dir.positive());
    cell[u] = face.rect.min[0];
    cell[v] = face.rect.min[1];

    let solid = building.solids[face.solid as usize];
    let solid = part.map_or(solid, |_| plain(&solid));
    Finish::of(&Texel {
        building,
        solid: &solid,
        dir: face.dir,
        room: face.room.map(|r| &building.rooms[r as usize]),
        cell,
        size: 1,
        part,
    })
}

/// The first seven texels of a record: colours, with the numbers in alpha. The last one says which
/// colours are left open, see [`Finish::open`].
fn record(finish: &Finish) -> [u8; 28] {
    let [seed_low, seed_high, ..] = finish.seed.to_le_bytes();
    let [dark, medium, light] = finish.shades;
    let [first, second] = finish.accents;
    let texels = [
        (dark, finish.pattern as u8),
        (medium, seed_low),
        (light, seed_high),
        (first, finish.details[0]),
        (second, finish.details[1]),
        (Rgb([0; 3]), finish.wear as u8),
        (Rgb([0; 3]), finish.open()),
    ];

    let mut bytes = [0; 28];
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
    let width = chunk.size[0].cast_signed();
    let inner = size.map(|s| s - 2);
    let blocked = blocked(space, face, inner);
    for b in 0..size[1] {
        for a in 0..size[0] {
            let [x, y] = [a.clamp(1, inner[0]) - 1, b.clamp(1, inner[1]) - 1];
            let at = index((corner[1] + b) * width + corner[0] + a) * 4;
            chunk.texels[at + 3] = byte(1.0 - blocked[index(y * inner[0] + x)]);
        }
    }
}

/// Fill in how much daylight gets to each place on `face`, rim included, given its corner and size in the texture.
/// Where that is less than the whole face, all of it is as bright as its middle.
pub(super) fn add_daylight(
    chunk: &mut Chunk,
    daylight: &Daylight,
    face: &Face,
    (corner, size): ([i32; 2], [i32; 2]),
) {
    let width = chunk.size[0].cast_signed();
    let texel = Look::Detailed.texel();
    let whole = texels(&face.rect, texel);
    let is_whole = size == whole.map(|s| s + 2);
    let place = |at: i32, axis: usize| {
        if is_whole {
            at.clamp(1, whole[axis]) - 1
        } else {
            whole[axis] / 2
        }
    };
    for b in 0..size[1] {
        let row = daylight.on(face, texel, place(b, 1));
        // The shader gets back about the square of it. Steps are finer in the dark, where one would see them.
        let row: Vec<u8> = row
            .take(index(whole[0]))
            .map(|light| byte(light.sqrt()))
            .collect();
        for a in 0..size[0] {
            let at = index((corner[1] + b) * width + corner[0] + a) * 4;
            chunk.texels[at] = row[index(place(a, 0))];
        }
    }
}

/// The share of blocked space around each of `width` by `height` places on `face`, 0 for none.
fn blocked(space: &Space, face: &Face, [width, height]: [i32; 2]) -> Vec<f32> {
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
    /// The ways to look along the surface.
    const AROUND: [(f32, f32); 8] = [
        (1.0, 0.0),
        (0.7, 0.7),
        (0.0, 1.0),
        (-0.7, 0.7),
        (-1.0, 0.0),
        (-0.7, -0.7),
        (0.0, -1.0),
        (0.7, -0.7),
    ];
    let texel = Look::Detailed.texel();
    let [u, v] = face.dir.tangents();
    let mut first = Vec3::ZERO;
    first[face.dir.axis()] = float(face.plane);
    first[u] = float(texel).mul_add(0.5, float(face.rect.min[0]));
    first[v] = float(texel).mul_add(0.5, float(face.rect.min[1]));

    // Places are whole texels apart, so each step looks at cells just as far apart.
    let mut blocked = vec![0.0; index(width * height)];
    for (reach, up, weight) in RINGS {
        for (a, b) in AROUND {
            let mut q = first + face.dir.step().as_vec3() * up;
            q[u] += a * reach;
            q[v] += b * reach;
            let mut start = q.floor().as_ivec3();
            for row in blocked.chunks_exact_mut(index(width)) {
                for (sum, filled) in row.iter_mut().zip(space.line(start, u, texel)) {
                    *sum += if filled { weight / 8.0 } else { 0.0 };
                }

                start[v] += texel;
            }
        }
    }

    blocked
}

/// `share` (0 to 1) as a byte.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "clamped to 0..=255"
)]
pub(super) fn byte(share: f32) -> u8 {
    (share * 255.0).clamp(0.0, 255.0) as u8
}
