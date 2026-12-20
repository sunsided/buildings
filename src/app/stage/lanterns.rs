//! Street lanterns: their shape, their light, and where they stand along the service road in front of
//! a building.

use game_toolkit::prelude::{
    Color, Graphics, MaterialDesc, MaterialId, MeshId, MeshInstance, MeshVertex, Painter,
    PointLight, PointShadow,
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
/// Up to how far from the eye lamps light walls, in metres, and over how many before that they fade.
/// The toolkit gives up the last of too many lights, so further ones would come and go a block at a
/// time. Beyond, only the ground is lit, by `glow.rs`.
const LIGHTING: [f32; 2] = [160.0, 40.0];
/// How many of the nearest lamps cast shadows: all the toolkit allows. Their shadows are drawn once
/// and kept, so only a lamp that becomes one of them costs a frame some time.
const SHADOWED: usize = 4;
/// From how far from the lamp things cast shadows, in metres: beyond its own housing.
const SHADOW_NEAR: f32 = 0.4;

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
    /// With `all`, the [`SHADOWED`] nearest cast shadows, kept while `casters` stays the same.
    pub fn lights(&self, eye: Vec3, all: bool, casters: u64) -> Vec<PointLight> {
        let lamps = if all {
            let [reach, fading] = LIGHTING;
            let lamps = self.all_lamps().map(|(lamp, share)| {
                let near = ((reach - lamp.distance(eye)) / fading).clamp(0.0, 1.0);
                (lamp, share.min(near))
            });
            lamps.filter(|(_, share)| *share > 0.0).collect()
        } else {
            self.lamps(eye)
        };

        light_of(lamps, eye, all.then_some(casters))
    }
}

/// The light of `lamps`, each with how bright it is. With `casters`, the [`SHADOWED`] nearest to `eye`
/// cast shadows that are kept while it stays the same, and come first: only lights among the first few
/// of the scene can cast shadows.
fn light_of(lamps: Vec<(Vec3, f32)>, eye: Vec3, casters: Option<u64>) -> Vec<PointLight> {
    let shadowed = casters.map_or_else(Vec::new, |_| nearest_shadowed(&lamps, eye));
    let mut lamps: Vec<_> = lamps.into_iter().enumerate().collect();
    // Nearest first, so that if the toolkit has to give up some, it is the furthest.
    lamps.sort_by(|(i, (a, _)), (j, (b, _))| {
        let order = (!shadowed.contains(i)).cmp(&!shadowed.contains(j));
        order.then(a.distance_squared(eye).total_cmp(&b.distance_squared(eye)))
    });

    lamps
        .into_iter()
        .map(|(i, (lamp, share))| PointLight {
            position: lamp.to_array(),
            color: Color::hex(0xff_b45e),
            intensity: POWER * share,
            range: RANGE,
            shadow: shadowed.contains(&i).then_some(PointShadow {
                near: SHADOW_NEAR,
                keep: casters,
            }),
            cone: None,
        })
        .collect()
}

/// The [`LIT`] of `lamps` nearest to `eye`, and how bright each is: they fade out before another one
/// takes their place.
fn nearest(mut lamps: Vec<Vec3>, eye: Vec3) -> Vec<(Vec3, f32)> {
    lamps.sort_by(|a, b| a.distance(eye).total_cmp(&b.distance(eye)));
    let end = lamps.get(LIT).map_or(f32::INFINITY, |l| l.distance(eye));
    let share = |lamp: &Vec3| ((end - lamp.distance(eye)) / FADING).clamp(0.0, 1.0);

    lamps.iter().take(LIT).map(|l| (*l, share(l))).collect()
}

/// The numbers of the [`SHADOWED`] `lamps` nearest to `eye` among those that are drawn at all.
fn nearest_shadowed(lamps: &[(Vec3, f32)], eye: Vec3) -> Vec<usize> {
    let mut lit: Vec<_> = (0..lamps.len()).filter(|&i| lamps[i].1 > 0.0).collect();
    lit.sort_by(|&a, &b| {
        lamps[a]
            .0
            .distance(eye)
            .total_cmp(&lamps[b].0.distance(eye))
    });
    lit.truncate(SHADOWED);

    lit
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

    /// Behind those that cast shadows, lights come nearest first: the toolkit gives up the last of
    /// too many.
    #[test]
    fn lights_come_nearest_first() {
        let lamps: Vec<_> = (0..20).map(|i| (Vec3::X * float(i) * 30.0, 1.0)).collect();
        let eye = Vec3::X * 300.0;
        let lights = light_of(lamps, eye, Some(1));
        let away: Vec<f32> = lights[SHADOWED..]
            .iter()
            .map(|l| Vec3::from(l.position).distance(eye))
            .collect();

        assert!(away.is_sorted(), "{away:?}");
    }

    /// The nearest lamps that are drawn cast shadows, and come first, where the toolkit looks for them.
    #[test]
    fn nearest_lamps_cast_shadows_first() {
        let mut lamps: Vec<_> = (0..20).map(|i| (Vec3::X * float(i) * 30.0, 1.0)).collect();
        lamps[19].1 = 0.0;
        let eye = Vec3::X * 570.0;
        let lights = light_of(lamps, eye, Some(7));
        let casting: Vec<_> = lights.iter().take_while(|l| l.shadow.is_some()).collect();

        assert_eq!(casting.len(), SHADOWED);
        assert_eq!(
            lights.iter().filter(|l| l.shadow.is_some()).count(),
            SHADOWED
        );
        assert!(
            casting
                .iter()
                .all(|l| l.shadow.is_some_and(|s| s.keep == Some(7)))
        );
        // The one at the eye is not drawn, so it casts none.
        assert!(
            casting
                .iter()
                .all(|l| l.position[0] < 560.0 && l.position[0] > 440.0)
        );
        assert!(
            light_of(vec![(Vec3::ZERO, 1.0)], eye, None)[0]
                .shadow
                .is_none()
        );
    }
}
