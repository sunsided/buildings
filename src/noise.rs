//! Deterministic randomness: hashes of a seed and a position, so any wall texel can be computed
//! on its own, in any order, with the same result.

use glam::IVec3;

/// Mix `value` into `seed`: the finalizer of `SplitMix64`, folded to 32 bits.
#[must_use]
pub const fn mix(seed: u32, value: u32) -> u32 {
    let mut z = ((seed as u64) << 32 | value as u64).wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    fold(z ^ (z >> 31))
}

/// The upper and lower half of `z` combined.
#[expect(clippy::cast_possible_truncation, reason = "both halves are kept")]
const fn fold(z: u64) -> u32 {
    (z ^ (z >> 32)) as u32
}

/// Hash the cell `p`.
#[must_use]
pub const fn at(seed: u32, p: IVec3) -> u32 {
    mix(
        mix(mix(seed, p.x.cast_unsigned()), p.y.cast_unsigned()),
        p.z.cast_unsigned(),
    )
}

/// A hash as a number in `0.0..1.0`.
#[must_use]
#[expect(clippy::cast_precision_loss, reason = "24 bits fit an f32 exactly")]
pub const fn unit(hash: u32) -> f32 {
    (hash >> 8) as f32 / 16_777_216.0
}

/// Whether an event of the given `chance` (`0.0..=1.0`) happens for `hash`.
#[must_use]
pub const fn chance(hash: u32, chance: f32) -> bool {
    unit(hash) < chance
}

/// Pick one of `options`.
///
/// # Panics
///
/// If `options` is empty.
#[must_use]
pub fn pick<T: Copy>(hash: u32, options: &[T]) -> T {
    options[hash as usize % options.len()]
}

/// Smooth noise in `0.0..1.0` with blobs of about `scale` units, over a plane.
#[must_use]
pub fn blobs(seed: u32, p: [i32; 2], scale: i32) -> f32 {
    let cell = p.map(|c| c.div_euclid(scale));
    let [u, v] = p.map(|c| {
        let t = crate::units::float(c.rem_euclid(scale)) / crate::units::float(scale);
        t * t * (3.0 - 2.0 * t)
    });
    let corner = |dx, dy| unit(at(seed, IVec3::new(cell[0] + dx, cell[1] + dy, scale)));
    let low = corner(0, 0) * (1.0 - u) + corner(1, 0) * u;
    let high = corner(0, 1) * (1.0 - u) + corner(1, 1) * u;

    low * (1.0 - v) + high * v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blobs_stay_in_range_and_are_continuous() {
        let mut last = blobs(7, [-40, 3], 16);
        for x in -39..40 {
            let now = blobs(7, [x, 3], 16);
            assert!((0.0..1.0).contains(&now));
            assert!((now - last).abs() < 0.12, "jump at {x}");
            last = now;
        }
    }
}
