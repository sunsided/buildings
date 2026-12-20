//! The aerials on the roofs once more, never thinner than a pixel of the picture. Their masts are only
//! six centimetres wide: from about 80 m on, a pixel of the coarse picture holds so little of them
//! that they fade out, and far houses in the city are boxes without them.

use game_toolkit::prelude::{
    Graphics, MaterialDesc, MaterialId, MeshId, MeshInstance, MeshVertex, Painter,
};
use glam::{Mat4, Vec3};

use crate::building::Building;

use super::lanterns;
use super::materials::AERIAL;

/// Corners of a box in [`lanterns::boxes`]: four on each side.
const CORNERS: usize = 24;

/// The material all of them are drawn with.
pub(super) fn material(gfx: &mut Graphics) -> MaterialId {
    gfx.create_material(&MaterialDesc::new("aerial", AERIAL))
}

/// The aerials of `building` and its wings as one mesh, in metres as the building stands; `None` for
/// a building without any.
pub(super) fn mesh(gfx: &mut Graphics, building: &Building) -> Option<MeshId> {
    upload(gfx, &shape(building))
}

/// Send a [`shape`] to the GPU; `None` if it has no aerials.
pub(super) fn upload(
    gfx: &mut Graphics,
    (vertices, indices): &(Vec<MeshVertex>, Vec<u32>),
) -> Option<MeshId> {
    (!indices.is_empty()).then(|| gfx.create_mesh(vertices, indices))
}

/// Draw `mesh` at `place`. A pixel of the picture is `pixel` metres wide a metre away. Like far
/// houses, they fade into the haze toward [`super::town::VIEW`].
pub(super) fn draw(
    painter: &mut Painter<'_>,
    (mesh, material): (MeshId, MaterialId),
    place: Mat4,
    pixel: f32,
) {
    // The far boxes fade into the haze toward `VIEW`; their aerials have to go with them.
    let instance = MeshInstance::new(place.to_cols_array_2d(), [1.0, 1.0, 1.0, super::town::VIEW]);
    painter.mesh_ex(mesh, instance.with_params([pixel, 0.0, 0.0, 0.0]), material);
}

/// The boxes of all aerials of `building`, from their lowest to their highest corner in metres.
fn boxes(building: &Building) -> Vec<([f32; 3], [f32; 3], f32)> {
    let boxes = building.blocks().flat_map(|(_, block)| {
        block.aerials.iter().map(|part| {
            let [low, high] = [part.min, part.max].map(|c| block.bend.to_world(c.as_vec3()));
            (low.min(high).to_array(), low.max(high).to_array(), 0.0)
        })
    });

    boxes.collect()
}

/// The corners and triangles of all aerials of `building`. Each vertex says in `data` where the
/// middle of its box is.
pub(super) fn shape(building: &Building) -> (Vec<MeshVertex>, Vec<u32>) {
    let boxes = boxes(building);
    let (mut vertices, indices) = lanterns::boxes(&boxes);
    let corners = vertices.chunks_mut(CORNERS).zip(&boxes);
    for (corners, (low, high, _)) in corners {
        let middle = (Vec3::from(*low) + Vec3::from(*high)) / 2.0;
        for corner in corners {
            corner.data = middle.extend(0.0).to_array();
        }
    }

    (vertices, indices)
}
