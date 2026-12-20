//! The light of all street lanterns on the ground of a city block, as a picture.
//!
//! On the ground each lantern always shines the same, which can be worked out once. So the ground looks at
//! one picture rather than at each lamp, and gets the light of all even where the scene has only a few.

use game_toolkit::prelude::{Graphics, TextureId};
use glam::{Vec2, Vec3};

use super::lanterns::{POWER, RANGE};
use crate::units::{cell, float};

/// Texels along each side, a metre apart: those of the block and one beyond each edge, to blend with.
const SIDE: u32 = 252;
/// The light that the brightest texel stands for. `glow.wgsl` has the same number.
const BRIGHTEST: f32 = 2.0;

/// The texels of the picture of a block that `lamps` shine on, given in metres from its lowest corner.
/// Takes too long for a frame: see [`upload`].
pub(super) fn picture(lamps: &[Vec3]) -> Vec<u8> {
    let light = light(lamps);
    // Roots, so that there are enough steps where it is dark.
    let texels = light.iter().flat_map(|light| {
        let root = (light / BRIGHTEST).clamp(0.0, 1.0).sqrt();
        [255, 255, 255, byte(root)]
    });

    texels.collect()
}

/// Send the texels of a [`picture`] to the GPU.
pub(super) fn upload(gfx: &mut Graphics, texels: &[u8]) -> TextureId {
    gfx.create_texture_rgba(SIDE, SIDE, texels, Some("glow"))
}

/// A share, 0 to 1, as a byte.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the share is from 0 to 1"
)]
fn byte(share: f32) -> u8 {
    (share * 255.0).round() as u8
}

/// How much light each texel gets, row by row.
fn light(lamps: &[Vec3]) -> Vec<f32> {
    let side = SIDE.cast_signed();
    let mut light = vec![0.0; (SIDE * SIDE) as usize];
    for lamp in lamps {
        let around = |at: f32| {
            let [low, high] = [at - RANGE, at + RANGE].map(|edge| cell(edge) + 1);
            low.max(0)..(high + 1).min(side)
        };
        for z in around(lamp.z) {
            for x in around(lamp.x) {
                light[(z * side + x).cast_unsigned() as usize] += shine(*lamp, middle(x, z));
            }
        }
    }

    light
}

/// Where the middle of a texel lies on the block, in metres.
fn middle(x: i32, z: i32) -> Vec2 {
    Vec2::from([x, z].map(float)) - 0.5
}

/// The light of `lamp` on the ground at `place`, as `scene_points_light` of the toolkit has it.
fn shine(lamp: Vec3, place: Vec2) -> f32 {
    let far = lamp.distance(Vec3::new(place.x, 0.0, place.y));
    let window = (1.0 - far / RANGE).max(0.0);

    POWER * window * window / (1.0 + far * far) * lamp.y / far
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::BLOCK;

    #[test]
    fn pictures_cover_a_block() {
        assert!((float(SIDE.cast_signed()) - (BLOCK + 2.0)).abs() < 1e-6);
    }

    #[test]
    fn neighbouring_blocks_agree_on_their_edge() {
        let lamp = Vec3::new(BLOCK - 4.0, 5.0, 100.0);
        let here = light(&[lamp]);
        let next = light(&[lamp - Vec3::X * BLOCK]);
        let side = SIDE as usize;
        for row in 90..110 {
            for (a, b) in [(side - 2, 0), (side - 1, 1)] {
                let [a, b] = [here[row * side + a], next[row * side + b]];
                assert!(a > 0.0 && (a - b).abs() < 1e-4, "{a} {b}");
            }
        }
    }
}
