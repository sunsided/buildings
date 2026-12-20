//! Lamps and signs on a house: lamps over the street doors and in stairwells, corridors and galleries, and
//! the signs that tell its number, each the way its region has them.
//!
//! They are meshes of their own, apart from the solids of the house, so they look the same however it is
//! drawn. A house gets two: what hangs outside, which the city shows on every house nearby, and what hangs
//! inside, only for the house one is at. Their lamps give no real light. They glow, and do so when the lamp
//! of their room is on, see `fitting.wgsl`; so the lamp on a landing is lit while its stairwell is.
//!
//! Signs show a face of dots with their text. The faces of a house are put together into one picture.

use game_toolkit::prelude::{
    Graphics, MaterialDesc, MaterialId, MeshId, MeshInstance, MeshVertex, Painter, TextureId,
};
use glam::{IVec3, Mat4, Vec3};

use super::materials::FITTING;
use crate::building::Building;
use crate::units::{Dir, id};

mod font;
mod hallway;
mod signs;

use font::{Face, Texel};
pub(super) use signs::{Region, has_plates};

/// The width of the picture the faces of a house are put together in, in texels.
const ATLAS: u32 = 512;

/// The numbers of lamps of fittings, as few as a shader can tell apart exactly.
const LAMPS: u32 = 1 << 20;

/// What the light of a fitting follows.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(super) enum Light {
    /// It has none: a painted sign.
    Dark,
    /// Lit all night, as house numbers are, with the share of failing tubes they have.
    Sign(u32),
    /// On while the lamp of its room is: those of stairwells on their timer, those of corridors all night.
    /// Its own bulb or tube may be dead or failing.
    Room {
        /// The lamp of the room, see [`crate::lamps`].
        lamp: u8,
        /// Its own number.
        own: u32,
    },
    /// On all night, but it may be dead or failing: a tube on a gallery.
    Tube(u32),
}

impl Light {
    /// As `fitting.wgsl` wants it: the lamp of the room, what the light follows, and the number of its own
    /// lamp.
    fn data(self) -> [f32; 3] {
        let [room, follows, own] = match self {
            Self::Dark => [0, 0, 0],
            Self::Sign(own) => [0, 1, own],
            Self::Room { lamp, own } => [u32::from(lamp), 2, own],
            Self::Tube(own) => [0, 3, own],
        };

        [room, follows, own % LAMPS].map(|n| crate::units::float(n.cast_signed()))
    }
}

/// A box that a fitting is made of, in metres in the frame of the fitting.
#[derive(Clone, Debug)]
pub(super) struct Piece {
    /// Its lowest corner.
    pub low: Vec3,
    /// Its highest corner.
    pub high: Vec3,
    /// Its colour and how much it glows, as a texel.
    pub colour: Texel,
    /// What its front, the side towards lower `z`, shows, if not its colour.
    pub face: Option<Face>,
    /// Whether it is only its front: paint on a wall.
    pub flat: bool,
}

impl Piece {
    /// A plain box between `low` and `high`.
    pub fn new(low: [f32; 3], high: [f32; 3], colour: Texel) -> Self {
        Self {
            low: Vec3::from(low),
            high: Vec3::from(high),
            colour,
            face: None,
            flat: false,
        }
    }

    /// The same, with `face` on its front.
    pub fn with_face(self, face: Face) -> Self {
        let (colour, _) = face.mean();
        Self {
            colour,
            face: Some(face),
            ..self
        }
    }
}

/// A lamp or a sign: where it is, what it is made of and what its light follows.
#[derive(Clone, Debug)]
pub(super) struct Fitting {
    /// From its own frame, in metres, to the world of the house. `z` points into the wall or ceiling it is
    /// fixed to.
    pub place: Mat4,
    /// Its boxes.
    pub pieces: Vec<Piece>,
    /// What its light follows.
    pub light: Light,
}

/// The fittings outside a house: on its galleries, at its doors and on its walls.
pub(super) fn outside(building: &Building) -> Vec<Fitting> {
    let region = Region::of(building.spec.kind);
    let blocks = building.blocks();
    let mut fittings: Vec<Fitting> = blocks
        .flat_map(|(_, block)| hallway::on_galleries(block, region))
        .collect();
    fittings.extend(signs::at_doors(building, region));
    fittings.extend(signs::on_the_house(building, region));

    fittings
}

/// The fittings inside a house: on its landings and in its corridors.
pub(super) fn inside(building: &Building) -> Vec<Fitting> {
    let region = Region::of(building.spec.kind);
    let blocks = building.blocks();

    blocks
        .flat_map(|(_, block)| {
            let landings = hallway::on_landings(block, region);
            landings
                .into_iter()
                .chain(hallway::in_corridors(block, region))
        })
        .collect()
}

/// The number of the `index`th lamp of `building` of some `kind`.
pub(super) fn own_lamp(building: &Building, kind: u32, index: usize) -> u32 {
    let seed = crate::noise::mix(building.spec.seed, kind);

    crate::noise::mix(seed, id(index))
}

/// Fittings ready for the GPU.
#[derive(Debug, PartialEq)]
pub(super) struct Prepared {
    /// The corners of all of them.
    vertices: Vec<MeshVertex>,
    /// Three per triangle.
    indices: Vec<u32>,
    /// The faces of their signs, row by row.
    texels: Vec<u8>,
    /// How many rows of texels there are.
    height: u32,
}

/// Fittings on the GPU.
#[derive(Copy, Clone, Debug)]
pub(super) struct Made {
    /// All of them.
    mesh: MeshId,
    /// The faces of their signs.
    texture: TextureId,
}

/// The lamps and signs of the house on display.
pub(super) struct Fittings {
    /// What hangs outside, and inside.
    made: [Option<Made>; 2],
    /// What they are drawn with.
    material: MaterialId,
}

impl Fittings {
    /// Put them up for `building`.
    pub fn new(gfx: &mut Graphics, building: &Building) -> Self {
        let mut fittings = Self {
            made: [None; 2],
            material: material(gfx),
        };
        fittings.replace(gfx, building);

        fittings
    }

    /// Put up those of `building` instead.
    pub fn replace(&mut self, gfx: &mut Graphics, building: &Building) {
        for made in self.made.iter_mut().filter_map(Option::take) {
            made.free(gfx);
        }

        self.made = [outside(building), inside(building)].map(|fittings| upload(gfx, &fittings));
    }

    /// What they are drawn with.
    pub fn material(&self) -> MaterialId {
        self.material
    }

    /// Draw them for the house with that number for lamps, the share `handed` of it drawn from its own
    /// zones. Those outside are the same as the city draws for its home: they take over at once.
    pub fn draw(&self, painter: &mut Painter<'_>, house: f32, handed: f32) {
        let [outside, inside] = self.made;
        let outside = outside.filter(|_| handed >= 1.0).map(|made| (made, 1.0));
        let inside = inside.filter(|_| handed > 0.0).map(|made| (made, handed));
        for (made, share) in [outside, inside].into_iter().flatten() {
            made.draw(painter, self.material, Mat4::IDENTITY, [share, house]);
        }
    }
}

impl Made {
    /// Draw them at `place`, with the share of their pixels to draw and the number of the house for lamps.
    pub fn draw(
        self,
        painter: &mut Painter<'_>,
        material: MaterialId,
        place: Mat4,
        [share, house]: [f32; 2],
    ) {
        let instance = MeshInstance::new(place.to_cols_array_2d(), [1.0; 4]);
        let instance = instance.with_params([share, house, 0.0, 0.0]);
        painter.mesh_textured(self.mesh, instance, material, self.texture);
    }

    /// Remove them from the GPU.
    pub fn free(self, gfx: &mut Graphics) {
        gfx.remove_mesh(self.mesh);
        gfx.remove_texture(self.texture);
    }
}

/// What fittings are drawn with. They are too small to cast shadows worth their time.
pub(super) fn material(gfx: &mut Graphics) -> MaterialId {
    let desc = MaterialDesc::new("fitting", FITTING)
        .with_texture()
        .with_casts_shadows(false);

    gfx.create_material(&desc)
}

/// Send `fittings` to the GPU; `None` if there are none.
pub(super) fn upload(gfx: &mut Graphics, fittings: &[Fitting]) -> Option<Made> {
    Some(upload_prepared(gfx, prepare(fittings)?))
}

/// What [`upload`] sends to the GPU, worked out where that takes no time from a frame. `None` if there
/// are no fittings.
pub(super) fn prepare(fittings: &[Fitting]) -> Option<Prepared> {
    if fittings.is_empty() {
        return None;
    }

    let (vertices, indices, mut atlas) = geometry(fittings);
    let height = atlas.height();
    atlas.texels.resize((ATLAS * height) as usize, font::HOLE);
    let texels: Vec<u8> = atlas.texels.iter().flatten().copied().collect();

    Some(Prepared {
        vertices,
        indices,
        texels,
        height,
    })
}

/// Send what was [prepared](prepare) to the GPU.
pub(super) fn upload_prepared(gfx: &mut Graphics, prepared: Prepared) -> Made {
    let Prepared {
        vertices,
        indices,
        texels,
        height,
    } = prepared;

    Made {
        mesh: gfx.create_mesh(&vertices, &indices),
        texture: gfx.create_texture_rgba(ATLAS, height, &texels, Some("fittings")),
    }
}

/// The corners and triangles of all `fittings`, and the picture of their faces.
fn geometry(fittings: &[Fitting]) -> (Vec<MeshVertex>, Vec<u32>, Atlas) {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    let mut atlas = Atlas::default();
    for fitting in fittings {
        let [room, follows, own] = fitting.light.data();
        for piece in &fitting.pieces {
            let rect = piece.face.as_ref().map(|face| atlas.add(face));
            let colour = piece.colour.map(|c| f32::from(c) / 255.0);
            for dir in Dir::ALL
                .into_iter()
                .filter(|d| !piece.flat || *d == Dir::ZNeg)
            {
                let base = id(vertices.len());
                let front = rect.filter(|_| dir == Dir::ZNeg);
                for corner in corners(piece, dir) {
                    let uv = front.map_or([0.0; 2], |rect| rect.uv(piece, corner));
                    let normal = fitting.place.transform_vector3(dir.step().as_vec3());
                    let vertex = MeshVertex::new(
                        fitting.place.transform_point3(corner).to_array(),
                        normal.normalize_or_zero().to_array(),
                    );
                    let is_front = if front.is_some() { 1.0 } else { 0.0 };
                    vertices.push(
                        vertex
                            .with_uv(uv)
                            .with_color(colour)
                            .with_data([room, follows, is_front, own]),
                    );
                }

                indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
            }
        }
    }

    (vertices, indices, atlas)
}

/// The corners of the side of `piece` that looks towards `dir`, around it.
fn corners(piece: &Piece, dir: Dir) -> [Vec3; 4] {
    let [u, v] = dir.tangents();
    [[false, false], [true, false], [true, true], [false, true]].map(|[a, b]| {
        let mut corner = if dir.positive() {
            piece.high
        } else {
            piece.low
        };
        corner[u] = if a { piece.high[u] } else { piece.low[u] };
        corner[v] = if b { piece.high[v] } else { piece.low[v] };

        corner
    })
}

/// Where a face is in the picture.
#[derive(Copy, Clone, Debug, PartialEq)]
struct Rect {
    /// Its top left texel.
    corner: [u32; 2],
    /// Its size, in texels.
    size: [u32; 2],
}

impl Rect {
    /// Where `corner` of the front of `piece` is in the picture, in texels. Seen from the front, lower `x`
    /// is to the right.
    fn uv(self, piece: &Piece, corner: Vec3) -> [f32; 2] {
        let span = piece.high - piece.low;
        let across = (piece.high.x - corner.x) / span.x.max(1e-6);
        let down = (piece.high.y - corner.y) / span.y.max(1e-6);
        let [x, y] = self.corner.map(f32_of);
        let [width, height] = self.size.map(f32_of);

        [x + across * width, y + down * height]
    }
}

/// A count as a float; they stay far below where that loses precision.
fn f32_of(n: u32) -> f32 {
    crate::units::float(n.cast_signed())
}

/// A count of things as a `u32`.
fn count(n: usize) -> u32 {
    id(n)
}

/// The picture of the faces of a house: rows of them, [`ATLAS`] texels wide. Each has a border that
/// repeats its edge, so that no pixel of it shows another one.
#[derive(Clone, Debug, Default)]
struct Atlas {
    /// Its texels, row by row.
    texels: Vec<Texel>,
    /// Where the next face goes, and how high the row is.
    next: [u32; 3],
}

impl Atlas {
    /// Its height, in texels: at least one.
    fn height(&self) -> u32 {
        count(self.texels.len()).div_ceil(ATLAS).max(1)
    }

    /// Put in `face`. Returns where it is.
    fn add(&mut self, face: &Face) -> Rect {
        let [width, height] = face.size;
        let [mut x, mut y, mut row] = self.next;
        if x + width + 2 > ATLAS {
            [x, y, row] = [0, y + row, 0];
        }
        row = row.max(height + 2);
        let rows = (y + row) as usize;
        self.texels.resize(rows * ATLAS as usize, font::HOLE);
        for dy in 0..height + 2 {
            for dx in 0..width + 2 {
                let from = [
                    dx.saturating_sub(1).min(width - 1),
                    dy.saturating_sub(1).min(height - 1),
                ];
                let texel = face.texels[(from[1] * width + from[0]) as usize];
                self.texels[((y + dy) * ATLAS + x + dx) as usize] = texel;
            }
        }
        self.next = [x + width + 2, y, row];

        Rect {
            corner: [x + 1, y + 1],
            size: face.size,
        }
    }
}

/// The frame of a fitting on the wall of `block` that looks towards `out`, with its middle at `at`, in
/// units: `z` of the frame points into the wall.
pub(super) fn on_wall(block: &Building, at: IVec3, out: IVec3) -> Mat4 {
    let turn = match out {
        IVec3::NEG_X => Mat4::from_rotation_y(std::f32::consts::FRAC_PI_2),
        IVec3::X => Mat4::from_rotation_y(-std::f32::consts::FRAC_PI_2),
        _ => Mat4::IDENTITY,
    };

    block.bend.frame(at.as_vec3()) * turn
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec::{Kind, Spec};

    #[test]
    fn faces_keep_their_texels_in_the_picture() {
        let mut faces = Vec::new();
        for (i, width) in (0..60).zip([3, 40, 250, 7, 500].into_iter().cycle()) {
            let mut face = Face::new([width, 2 + i % 9], [1, 2, 3, 255]);
            face.dot([width - 1, 0], [9, 9, 9, 200]);
            faces.push(face);
        }
        let mut atlas = Atlas::default();
        let rects: Vec<Rect> = faces.iter().map(|face| atlas.add(face)).collect();
        for (face, rect) in faces.iter().zip(&rects) {
            let [x, y] = rect.corner;
            for (i, texel) in face.texels.iter().enumerate() {
                let [dx, dy] = [count(i) % face.size[0], count(i) / face.size[0]];
                let at = ((y + dy) * ATLAS + x + dx) as usize;
                assert_eq!(atlas.texels[at], *texel);
            }
            assert!(x + face.size[0] < ATLAS);
        }
        // None overlaps another, borders included.
        for (i, a) in rects.iter().enumerate() {
            for b in &rects[..i] {
                let apart = |a: &Rect, b: &Rect, axis: usize| {
                    a.corner[axis] + a.size[axis] + 2 <= b.corner[axis]
                };
                let is_apart = (0..2).any(|axis| apart(a, b, axis) || apart(b, a, axis));
                assert!(is_apart, "{a:?} {b:?}");
            }
        }
    }

    #[test]
    fn the_front_of_a_face_reads_from_left_to_right_seen_from_the_street() {
        let piece = Piece::new([-1.0, -0.5, -0.1], [1.0, 0.5, 0.0], [0; 4]);
        let rect = Rect {
            corner: [10, 20],
            size: [40, 20],
        };
        // Seen from the street, the building runs to the left.
        assert_eq!(rect.uv(&piece, Vec3::new(1.0, 0.5, -0.1)), [10.0, 20.0]);
        assert_eq!(rect.uv(&piece, Vec3::new(-1.0, -0.5, -0.1)), [50.0, 40.0]);
    }

    #[test]
    fn every_house_has_fittings_and_a_mesh_for_them() {
        for kind in Kind::ALL {
            let building = Building::generate(Spec::usual(kind, 17));
            let [outside, inside] = [outside(&building), inside(&building)];
            assert!(!outside.is_empty(), "{kind:?}");
            let (vertices, indices, atlas) = geometry(&outside);
            assert_eq!(vertices.len() % 4, 0, "{kind:?}");
            assert_eq!(indices.len() / 6, vertices.len() / 4, "{kind:?}");
            assert!(atlas.height() <= 2048, "{kind:?}: {}", atlas.height());
            let blocks: Vec<_> = building.blocks().map(|(_, block)| &block.design).collect();
            let is_shared = |design: &&crate::catalog::Design| {
                design.has_stairs() || design.section.has(crate::plan::RoomKind::Corridor)
            };
            assert_eq!(!inside.is_empty(), blocks.iter().any(is_shared), "{kind:?}");
        }
    }
}
