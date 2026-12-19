//! Street lanterns: their shape, their light, and where they stand along the service road in front of
//! a building.

use game_toolkit::prelude::{
    Color, Graphics, MaterialDesc, MaterialId, MeshId, MeshInstance, MeshVertex, Painter,
    PointLight,
};
use glam::{Mat4, Vec3};

use crate::bend::Bend;
use crate::building::Building;
use crate::catalog::{Design, Shape};
use crate::units::{Dir, PER_METRE, float, id, metres};

use super::materials::LANTERN;

/// How far in front of the facade they stand, in metres: just beyond the road.
const OFF: f32 = 12.6;
/// Where the lamp hangs from the foot of its post: up, and back over the road. In metres.
const LAMP: [f32; 2] = [5.6, 1.5];
/// How many light walls where only few lights are fast enough: eight, and the flashlight needs two. The
/// ground of the city gets the light of all by `glow.rs`.
const LIT: usize = 6;
/// Over how many metres a lamp fades out before another one takes its place.
const FADING: f32 = 12.0;
/// How bright a lamp is, as the toolkit counts it.
pub(super) const POWER: f32 = 75.0;
/// How far its light reaches, in metres.
pub(super) const RANGE: f32 = 19.0;

/// All lanterns around a building.
pub(super) struct Lanterns {
    /// From the mesh of one to each place in the world, and the share of its pixels to draw.
    places: Vec<(Mat4, f32)>,
    /// One of them, with its foot at the origin and the building towards `z`.
    mesh: MeshId,
    /// Painted metal, and a lamp that glows at night.
    material: MaterialId,
}

impl Lanterns {
    /// Put them up for `building`.
    pub fn new(gfx: &mut Graphics, building: &Building) -> Self {
        let (vertices, indices) = shape();

        Self {
            places: whole(building),
            mesh: gfx.create_mesh(&vertices, &indices),
            material: gfx.create_material(&MaterialDesc::new("lantern", LANTERN)),
        }
    }

    /// Put them up around `building` instead.
    pub fn move_to(&mut self, building: &Building) {
        self.places = whole(building);
    }

    /// Put them up at `places` instead: from the mesh of one to the world, and the share of its pixels
    /// to draw.
    pub fn spread(&mut self, places: Vec<(Mat4, f32)>) {
        self.places = places;
    }

    /// Draw them all.
    pub fn draw(&self, painter: &mut Painter<'_>) {
        for (place, share) in &self.places {
            let instance = MeshInstance::new(place.to_cols_array_2d(), [*share, 1.0, 1.0, 1.0]);
            painter.mesh_ex(self.mesh, instance, self.material);
        }
    }

    /// All lamps, with the share of the pixels of their lanterns to draw.
    pub fn all_lamps(&self) -> impl Iterator<Item = (Vec3, f32)> {
        self.places
            .iter()
            .map(|(place, share)| (lamp(place), *share))
    }

    /// The lamps nearest to `eye`, and how bright each is, 0 to 1.
    pub fn lamps(&self, eye: Vec3) -> Vec<(Vec3, f32)> {
        let lamps = self.places.iter().map(|(place, _)| lamp(place));

        nearest(lamps.collect(), eye)
    }

    /// The light of `all` of them, which fade in like the lanterns, or only of those nearest to `eye`.
    pub fn lights(&self, eye: Vec3, all: bool) -> Vec<PointLight> {
        let lamps = if all {
            self.all_lamps().collect()
        } else {
            self.lamps(eye)
        };

        lamps
            .into_iter()
            .map(|(lamp, share)| PointLight {
                position: lamp.to_array(),
                color: Color::hex(0xff_b45e),
                intensity: POWER * share,
                range: RANGE,
                shadow: None,
                cone: None,
            })
            .collect()
    }
}

/// The [`LIT`] of `lamps` nearest to `eye`, and how bright each is: they fade out before another one
/// takes their place.
fn nearest(mut lamps: Vec<Vec3>, eye: Vec3) -> Vec<(Vec3, f32)> {
    lamps.sort_by(|a, b| a.distance(eye).total_cmp(&b.distance(eye)));
    let end = lamps.get(LIT).map_or(f32::INFINITY, |l| l.distance(eye));
    let share = |lamp: &Vec3| ((end - lamp.distance(eye)) / FADING).clamp(0.0, 1.0);

    lamps.iter().take(LIT).map(|l| (*l, share(l))).collect()
}

/// Where the lamp of the lantern at `place` shines from.
pub(super) fn lamp(place: &Mat4) -> Vec3 {
    let [up, back] = LAMP;

    place.transform_point3(Vec3::new(0.0, up - 0.25, back))
}

/// Those of a single building, drawn with all their pixels.
fn whole(building: &Building) -> Vec<(Mat4, f32)> {
    let places = places(&building.design, building.spec.sections, &building.bend);

    places.into_iter().map(|place| (place, 1.0)).collect()
}

/// Where they stand around a building of so many `sections`: between the entrances, and at both ends. In
/// front of several blocks they are spread over the whole width.
pub(super) fn places(design: &Design, sections: i32, bend: &Bend) -> Vec<Mat4> {
    /// How far apart they are at most in front of several blocks, in units.
    const APART: i32 = 30 * PER_METRE;
    let outline = design.outline(sections);
    let width = outline.size().x;
    let gaps = if design.wings.is_empty() {
        sections
    } else {
        (width + APART - 1) / APART
    };
    // The ends of a ring are the same place.
    let last = gaps - i32::from(design.shape == Shape::Ring);
    // In front of all wings.
    let off = float(outline.min.z) - OFF / metres(1);
    let foot = |i| Vec3::new(float(outline.min.x + width * i / gaps), 0.0, off);

    (0..=last).map(|i| bend.frame(foot(i))).collect()
}

/// The corners and triangles of a lantern.
fn shape() -> (Vec<MeshVertex>, Vec<u32>) {
    let [up, back] = LAMP;

    boxes(&[
        // Foot, post, arm, hood and lamp.
        ([-0.14, 0.0, -0.14], [0.14, 0.9, 0.14], 0.0),
        ([-0.06, 0.9, -0.06], [0.06, up, 0.06], 0.0),
        ([-0.04, up - 0.08, 0.06], [0.04, up, back], 0.0),
        (
            [-0.17, up - 0.10, back - 0.35],
            [0.17, up + 0.06, back + 0.35],
            0.0,
        ),
        (
            [-0.13, up - 0.20, back - 0.30],
            [0.13, up - 0.10, back + 0.30],
            1.0,
        ),
    ])
}

/// The corners and triangles of some boxes, each from its lowest to its highest corner. The vertices say
/// in `data` whether they glow, which is the last number of a box, then where they are.
pub(super) fn boxes(boxes: &[([f32; 3], [f32; 3], f32)]) -> (Vec<MeshVertex>, Vec<u32>) {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for (low, high, glow) in boxes {
        let [low, high] = [low, high].map(|corner| Vec3::from(*corner));
        for dir in Dir::ALL {
            let base = id(vertices.len());
            let [u, v] = dir.tangents();
            for [a, b] in [[false, false], [true, false], [true, true], [false, true]] {
                let mut corner = if dir.positive() { high } else { low };
                corner[u] = if a { high[u] } else { low[u] };
                corner[v] = if b { high[v] } else { low[v] };
                let normal = dir.step().as_vec3().to_array();
                let vertex = MeshVertex::new(corner.to_array(), normal);
                vertices.push(vertex.with_data([*glow, corner.x, corner.y, corner.z]));
            }

            indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
        }
    }

    (vertices, indices)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec::{Kind, Spec};

    #[test]
    fn lanterns_stand_clear_of_all_buildings() {
        for kind in Kind::ALL {
            let building = Building::generate(Spec::usual(kind, 17));
            for (place, _) in whole(&building) {
                for (_, block) in building.blocks() {
                    let foot = block.bend.to_local(place.w_axis.truncate());
                    for y in [0.0, 60.0] {
                        let cell = foot.with_y(y).floor().as_ivec3();
                        assert!(!block.is_opaque(cell), "{kind:?}: {cell}");
                    }
                }
            }
        }
    }

    #[test]
    fn lanterns_stand_along_the_whole_front() {
        for kind in Kind::ALL {
            let building = Building::generate(Spec::usual(kind, 17));
            if building.bend.kinks().next().is_some() {
                continue;
            }

            let feet = whole(&building)
                .into_iter()
                .map(|(place, _)| place.w_axis.x);
            let feet: Vec<f32> = feet.collect();
            let half = metres(building.outline().size().x) * 0.5;
            assert!((feet[0] + half).abs() < 0.1, "{kind:?}: {feet:?}");
            assert!(
                (feet[feet.len() - 1] - half).abs() < 0.1,
                "{kind:?}: {feet:?}"
            );
            assert!(
                feet.windows(2).all(|f| f[1] - f[0] < 41.0),
                "{kind:?}: {feet:?}"
            );
        }
    }

    #[test]
    fn lamps_fade_before_others_take_over() {
        let lamps: Vec<Vec3> = (0..10_u8).map(|i| Vec3::X * 20.0 * f32::from(i)).collect();
        let lit = nearest(lamps.clone(), Vec3::X * 2.0);
        assert_eq!(lit.len(), LIT);
        assert!((lit[0].1 - 1.0).abs() < 1e-6);

        // Right between two candidates for the last place neither gives light.
        let between = nearest(lamps, Vec3::X * 60.0);
        assert!(between[LIT - 1].1 < 1e-3);
    }
}
