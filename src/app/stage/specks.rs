//! What hangs in the air: dust in rooms, insects around street lanterns, and the light around their
//! lamps. Shaders do the rest.

use game_toolkit::prelude::{
    Graphics, MaterialBlend, MaterialDesc, MaterialId, MeshId, MeshInstance, MeshVertex, Painter,
    transform,
};
use glam::{IVec3, Mat4, Vec3};

use super::materials;
use crate::building::Building;
use crate::noise;
use crate::units::{IBox, float, id, metres};

/// Specks of dust in a cubic metre of air.
const DENSITY: f32 = 30.0;
/// Specks in a batch, of which a room takes as many as it needs. Those too many still cost time.
const BATCH: u16 = 400;
/// How far away dust is still drawn, in metres; `dust.wgsl` fades it until there.
const REACH: f32 = 6.0;
/// The height of the slices that stairwells are cut into, in units: no flat is as high.
const SLICE: i32 = 64;
/// How far the light in the air around a lamp reaches, in metres.
const HALO: f32 = 1.7;
/// Insects around each lamp.
const SWARM: u16 = 40;

/// The specks of a room and of a lantern, to be drawn at many places.
pub(super) struct Specks {
    /// Dust, spread over a room of any size.
    dust: (MeshId, MaterialId),
    /// Insects around a lamp at the origin.
    insects: (MeshId, MaterialId),
    /// The light in the air around a lamp at the origin.
    halo: (MeshId, MaterialId),
    /// The air of the rooms around the eye.
    rooms: Vec<Air>,
}

/// The air in a room, or in a slice of a stairwell.
struct Air {
    /// From its middle to the world, in metres.
    place: Mat4,
    /// Its size in metres.
    size: Vec3,
    /// How many batches of specks are in it.
    batches: u16,
    /// The share of each batch that is in it, the rest is left out.
    share: f32,
}

impl Specks {
    /// Make them, with no rooms yet.
    pub fn new(gfx: &mut Graphics) -> Self {
        let mut make = |label, source, specks: Vec<Speck>| {
            let (vertices, indices) = cards(&specks);
            let desc = MaterialDesc::new(label, source).with_blend(MaterialBlend::Transparent);

            (
                gfx.create_mesh(&vertices, &indices),
                gfx.create_material(&desc),
            )
        };

        Self {
            dust: make("dust", materials::DUST, (0..BATCH).map(mote).collect()),
            insects: make(
                "insects",
                materials::INSECTS,
                (0..SWARM).map(insect).collect(),
            ),
            halo: make(
                "halo",
                materials::HALO,
                vec![(Vec3::ZERO, [0.0, 0.0, HALO, 0.0])],
            ),
            rooms: Vec::new(),
        }
    }

    /// Fill the rooms of `building` around `eye` with dust, and no others.
    pub fn fill(&mut self, building: &Building, eye: Vec3) {
        let close = building.blocks().flat_map(|(_, block)| {
            let here = block.bend.to_local(eye);
            let volumes = block.rooms.iter().flat_map(|room| &room.volumes);
            let close = volumes.flat_map(slices);

            close
                .filter(move |slice| is_close(slice, here))
                .map(move |slice| Air::new(block, &slice))
        });

        self.rooms = close.collect();
    }

    /// Take the dust out of all rooms.
    pub fn clear(&mut self) {
        self.rooms.clear();
    }

    /// Draw the dust. A pixel of the picture takes `block` of the canvas each way.
    pub fn draw_dust(&self, painter: &mut Painter<'_>, block: u16) {
        let (mesh, material) = self.dust;
        for air in &self.rooms {
            let params = air.size.extend(air.share).to_array();
            for batch in 0..air.batches {
                let place = air.place.to_cols_array_2d();
                let numbers = [f32::from(batch), f32::from(block), 0.0, 1.0];
                let instance = MeshInstance::new(place, numbers);
                painter.mesh_ex(mesh, instance.with_params(params), material);
            }
        }
    }

    /// Draw the light in the air around `lamps`, each with the share of its lantern that is drawn.
    pub fn draw_halos(&self, painter: &mut Painter<'_>, lamps: impl Iterator<Item = (Vec3, f32)>) {
        let (mesh, material) = self.halo;
        for (lamp, share) in lamps {
            let instance = MeshInstance::new(transform::translation(lamp.to_array()), [1.0; 4]);
            painter.mesh_ex(mesh, instance.with_params([share, 0.0, 0.0, 0.0]), material);
        }
    }

    /// Draw insects around `lamps`, each with how bright it is. A pixel of the picture takes `block` of
    /// the canvas each way.
    pub fn draw_insects(&self, painter: &mut Painter<'_>, lamps: &[(Vec3, f32)], block: u16) {
        let (mesh, material) = self.insects;
        for (lamp, share) in lamps {
            let own = (lamp.x * 0.37 + lamp.z * 0.73).rem_euclid(1.0);
            let instance = MeshInstance::new(transform::translation(lamp.to_array()), [1.0; 4]);
            painter.mesh_ex(
                mesh,
                instance.with_params([*share, own, f32::from(block), 0.0]),
                material,
            );
        }
    }
}

impl Air {
    /// The air in a `slice` of a room of `building`.
    fn new(building: &Building, slice: &IBox) -> Self {
        let [low, high] = slice.corners();
        let size = (high - low) * metres(1);
        let amount = size.element_product() * DENSITY / f32::from(BATCH);
        let batches = (1..=u16::MAX)
            .find(|n| f32::from(*n) >= amount)
            .unwrap_or(1);

        Self {
            place: building.bend.frame((low + high) * 0.5),
            size,
            batches,
            share: amount / f32::from(batches),
        }
    }
}

/// `volume` cut into slices of a storey or so; one that is not higher stays whole.
fn slices(volume: &IBox) -> impl Iterator<Item = IBox> {
    let IBox { min, max } = *volume;
    let floors = (min.y..max.y).step_by(SLICE.unsigned_abs() as usize);

    floors.map(move |y| IBox {
        min: min.with_y(y),
        max: max.with_y(max.y.min(y + SLICE)),
    })
}

/// Whether one might see dust in a `slice` of a room from `eye`, in units. What lies wholly above or
/// below is behind a ceiling or floor, except in stairwells, where the next slice is close enough.
fn is_close(slice: &IBox, eye: Vec3) -> bool {
    /// How far above or below the eye it may begin, in metres.
    const LEVEL: f32 = 1.2;
    let [low, high] = slice.corners();
    let off = (eye.clamp(low, high) - eye) * metres(1);

    off.length() < REACH && off.y.abs() < LEVEL
}

/// Something tiny: its place, and the numbers its shader wants.
type Speck = (Vec3, [f32; 4]);

/// A speck of dust, see `dust.wgsl`.
fn mote(i: u16) -> Speck {
    let [x, y, z, own] = randoms(1, i);
    // Most are tiny.
    let radius = 0.0005 + 0.0011 * own * own;

    (
        Vec3::new(x, y, z),
        [
            f32::from(i) / f32::from(BATCH),
            (own * 57.0).fract(),
            radius,
            0.0,
        ],
    )
}

/// An insect, see `insects.wgsl`.
fn insect(i: u16) -> Speck {
    let [far, own, pace, size] = randoms(2, i);
    // Gnats, and a few moths.
    let radius = if size > 0.85 {
        0.013
    } else {
        0.004 + 0.003 * size
    };
    let reach = 0.15 + 0.75 * far;

    (
        Vec3::new(reach, reach * 0.6, reach),
        [own, pace, radius, 0.0],
    )
}

/// Four random numbers from 0 to 1 for the speck `i` of a `kind`.
fn randoms(kind: u32, i: u16) -> [f32; 4] {
    [0, 1, 2, 3].map(|n| {
        let hash = noise::at(noise::mix(kind, 77), IVec3::new(i32::from(i), n, 0));

        float(i32::from(hash.to_le_bytes()[1]) * 256 + i32::from(hash.to_le_bytes()[2])) / 65536.0
    })
}

/// A card with four corners for each speck.
fn cards(specks: &[Speck]) -> (Vec<MeshVertex>, Vec<u32>) {
    const CORNERS: [[f32; 2]; 4] = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
    let corners = specks.iter().flat_map(|(place, data)| {
        CORNERS.map(|corner| {
            MeshVertex::new(place.to_array(), [0.0, 1.0, 0.0])
                .with_uv(corner)
                .with_data(*data)
        })
    });
    let faces = (0..specks.len()).flat_map(|i| [0, 1, 2, 0, 2, 3].map(|corner| id(i * 4) + corner));

    (corners.collect(), faces.collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec::{Kind, Spec};

    /// Dust outside would give away that it hangs in boxes.
    #[test]
    fn dust_stays_indoors() {
        for kind in Kind::ALL {
            let house = Building::generate(Spec::usual(kind, 17));
            let volumes = house.blocks().flat_map(|(_, block)| {
                let volumes = block.rooms.iter().flat_map(|room| &room.volumes);
                volumes.flat_map(slices).map(move |slice| (block, slice))
            });
            for (building, volume) in volumes {
                let air = Air::new(building, &volume);
                let share = air.share;
                assert!(share > 0.0 && share <= 1.0, "{kind:?}: {share}");
                // It is unseen within 6 cm of the walls, and sways by 5 cm.
                let half = (air.size * 0.5 - 0.06).max(Vec3::ZERO);
                for corner in [Vec3::ONE, -Vec3::ONE, Vec3::new(1.0, -1.0, -1.0)] {
                    let p = building
                        .bend
                        .to_local(air.place.transform_point3(corner * half));
                    // Rooms of bent buildings are wedges: along those it ends in the wall to the next.
                    let p = p.with_x(volume.corners().map(|c| c.x).iter().sum::<f32>() * 0.5);
                    assert!(building.is_indoors(p), "{kind:?}: {volume:?}, {p}");
                }
            }
        }
    }
}
