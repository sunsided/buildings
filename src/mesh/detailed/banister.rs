//! Banisters with a sloping handrail.
//!
//! The solids have an upright piece of banister on every step, which suits the looks made of
//! cubes and texels. Here each piece is drawn anew, as a row of bars below a closed handrail that
//! runs on into the next piece.

use std::collections::BTreeSet;

use glam::{IVec3, Vec3};

use crate::building::Building;
use crate::mesh::Face;
use crate::mesh::bake::{Geometry, Vertex, lamp, place};
use crate::solids::{Material, stairs};
use crate::spec::Look;
use crate::units::{Dir, Rect, float, id, metres};

/// Height of the handrail, in units. The shader draws the bars up to it.
const RAIL: f32 = 0.88;
/// Half its width, in units. Less than the space for it, so that the rails of two flights stay
/// apart.
const HALF: f32 = 0.4;

/// Replace the faces of banisters, which may have been cut where two flights meet, by a single
/// whole one for each piece: its long side.
pub(super) fn with_whole_banisters(building: &Building, mut faces: Vec<Face>) -> Vec<Face> {
    let mut seen = BTreeSet::new();
    let pieces: Vec<Face> = faces
        .iter()
        .filter(|f| is_banister(building, f) && seen.insert(f.solid))
        .map(|f| long_side(building, f))
        .collect();
    faces.retain(|f| !is_banister(building, f));
    faces.extend(pieces);

    faces
}

/// Whether `face` belongs to a banister.
pub(super) fn is_banister(building: &Building, face: &Face) -> bool {
    let solid = &building.solids[face.solid as usize];

    solid.material == Material::Bars && building.in_stairwell(&solid.bounds)
}

/// The whole long side of the piece `face` belongs to.
fn long_side(building: &Building, face: &Face) -> Face {
    let bounds = building.solids[face.solid as usize].bounds;
    let wanted = if bounds.size().x == 1 {
        IVec3::X
    } else {
        IVec3::Z
    };
    let dir = Dir::ALL
        .into_iter()
        .find(|d| d.step() == wanted)
        .expect("there is a direction along each axis");
    let [u, v] = dir.tangents();

    Face {
        dir,
        plane: bounds.max[dir.axis()],
        rect: Rect {
            min: [bounds.min[u], bounds.min[v]],
            max: [bounds.max[u], bounds.max[v]],
        },
        ..*face
    }
}

/// One piece being drawn. Positions are `[along the piece, up, across it]` in units, from its
/// lowest corner.
struct Piece<'a> {
    /// The building it is in.
    building: &'a Building,
    /// Its long side.
    face: &'a Face,
    /// Where its shadows are in the texture.
    corner: [i32; 2],
    /// The number of its record.
    record: i32,
    /// Its length.
    length: f32,
    /// Height of its upper edge at either end.
    tops: [f32; 2],
}

/// Add the banister piece whose long side is `face`.
pub(super) fn add(
    out: &mut Geometry,
    building: &Building,
    face: &Face,
    corner: [i32; 2],
    record: i32,
) {
    let height = float(face.rect.max[1] - face.rect.min[1]);
    let low = height - float(stairs::RISE);
    let piece = Piece {
        building,
        face,
        corner,
        record,
        length: float(face.rect.max[0] - face.rect.min[0]),
        tops: match building.solids[face.solid as usize].seed {
            stairs::CLIMBS_IN => [low, height],
            stairs::CLIMBS_OUT => [height, low],
            _ => [height; 2],
        },
    };

    let [first, last] = piece.tops;
    let side = Vec3::X;
    piece.add_strip(out, side, [[0.0; 2], piece.tops], [0.5; 2]);
    let under = [first - RAIL, last - RAIL];
    let [left, right] = [0.5 - HALF, 0.5 + HALF];
    piece.add_strip(out, side, [under, piece.tops], [right; 2]);
    piece.add_strip(out, -side, [under, piece.tops], [left; 2]);
    piece.add_strip(out, Vec3::Y, [piece.tops; 2], [left, right]);
    piece.add_strip(out, Vec3::NEG_Y, [under; 2], [left, right]);
}

impl Piece<'_> {
    /// Add a surface running along the piece between two edges, given the heights of both ends of
    /// each edge, and how far across each edge is. `normal` is `[across, up, _]`.
    fn add_strip(
        &self,
        out: &mut Geometry,
        normal: Vec3,
        heights: [[f32; 2]; 2],
        across: [f32; 2],
    ) {
        let flat = normal.y.abs() > 0.5;
        // Counted from a fixed place, so that the grain runs on. Bars are two units apart.
        let start = float(self.face.rect.min[0].div_euclid(2) * 2);
        let base = id(out.vertices.len());
        for [end, edge] in [[0, 0], [1, 0], [1, 1], [0, 1]] {
            let along = if end == 0 { 0.0 } else { self.length };
            let height = heights[edge][end];
            let area = if flat {
                [start + along, across[edge], self.length, 2.0 * HALF]
            } else {
                [start + along, height, self.length, self.tops[end]]
            };
            let mut vertex = self.vertex([along, height, across[edge]], normal);
            vertex.area = area.map(|units| units * metres(1));
            out.vertices.push(vertex);
        }

        out.indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
    }

    /// The vertex at `p`, without its place in the pattern.
    fn vertex(&self, p: [f32; 3], normal: Vec3) -> Vertex {
        let Face {
            dir, plane, rect, ..
        } = self.face;
        let [u, v] = dir.tangents();
        let mut at = Vec3::ZERO;
        at[u] = float(rect.min[0]) + p[0];
        at[v] = float(rect.min[1]) + p[1];
        at[dir.axis()] = float(plane - 1) + p[2];
        let facing = dir.step().as_vec3() * normal.x + Vec3::Y * normal.y;
        let texel = float(Look::Detailed.texel());

        Vertex {
            position: self.building.bend.to_world(at),
            normal: self.building.bend.normal_to_world(at.x, facing),
            texel: [0, 1].map(|i| float(self.corner[i]) + p[i] / texel),
            area: [0.0; 4],
            place: place(self.building, self.face),
            record: float(self.record),
            lamp: lamp(self.building, self.face),
        }
    }
}
