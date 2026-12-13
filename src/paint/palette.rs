//! The colours everything is painted with: short ramps from dark to light, as a pixel artist
//! would set them up, with shadows leaning to blue and lights to yellow.

use crate::units::{cell, index};

/// An sRGB colour.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Rgb(pub [u8; 3]);

impl Rgb {
    /// The colour written as `0xrrggbb`.
    #[must_use]
    pub const fn hex(code: u32) -> Self {
        let [_, r, g, b] = code.to_be_bytes();
        Self([r, g, b])
    }

    /// The colour darkened to `share` (`0.0..=1.0`) of its values.
    #[must_use]
    pub fn scaled(self, share: f32) -> Self {
        Self(self.0.map(|c| byte(f32::from(c) * share)))
    }

    /// The colour `share` (`0.0..=1.0`) of the way to `other`.
    #[must_use]
    pub fn mix(self, other: Self, share: f32) -> Self {
        let mut out = self.0;
        for (c, o) in out.iter_mut().zip(other.0) {
            *c = byte(f32::from(*c) * (1.0 - share) + f32::from(o) * share);
        }

        Self(out)
    }
}

/// `value` as a colour component, clamped.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "clamped to 0..=255"
)]
fn byte(value: f32) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}

/// Five shades of one material, dark to light.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Ramp([Rgb; 5]);

impl Ramp {
    /// A ramp from its colours, dark to light.
    const fn new(codes: [u32; 5]) -> Self {
        let mut shades = [Rgb([0; 3]); 5];
        let mut i = 0;
        while i < shades.len() {
            shades[i] = Rgb::hex(codes[i]);
            i += 1;
        }

        Self(shades)
    }

    /// The shade nearest to `level`, from 0 (dark) to 4 (light). Never in between, which is what
    /// keeps surfaces looking drawn.
    #[must_use]
    pub fn at(&self, level: f32) -> Rgb {
        self.0[index(cell(level + 0.5).clamp(0, 4))]
    }
}

/// Raw concrete.
pub const CONCRETE: Ramp = Ramp::new([0x62_6770, 0x7c_8085, 0x94_9797, 0xa8_a9a5, 0xbc_bab2]);
/// Galvanized or painted sheet metal.
pub const METAL: Ramp = Ramp::new([0x4c_5560, 0x66_707a, 0x82_8c93, 0xa0_a9ab, 0xc0_c6c3]);
/// Roofing felt.
pub const FELT: Ramp = Ramp::new([0x2f_3138, 0x3b_3d43, 0x47_494c, 0x55_5655, 0x66_6560]);
/// Silicate and clay brick.
pub const BRICK: Ramp = Ramp::new([0x6d_3f3a, 0x8a_4f42, 0xa2_6350, 0xb5_7860, 0xc9_9077]);
/// Wood, painted or bare.
pub const WOOD: Ramp = Ramp::new([0x4a_3430, 0x66_4a3c, 0x85_634a, 0xa2_7e5b, 0xbd_9b73]);
/// Whitewash.
pub const CHALK: Ramp = Ramp::new([0xa3_a9ae, 0xbf_c2c0, 0xd3_d3cb, 0xe2_e0d5, 0xee_ebdf]);

/// Outer wall colours: what the panel factory had that year.
pub const WALLS: [Ramp; 5] = [
    // Bare grey panels with light grit.
    Ramp::new([0x78_7d84, 0x90_9497, 0xa5_a7a6, 0xb6_b6b0, 0xc8_c6bc]),
    // Cream whitewash.
    Ramp::new([0x8f_8a80, 0xae_a692, 0xc8_bda0, 0xd8_cfb2, 0xe6_dec4]),
    // Faded sky blue.
    Ramp::new([0x68_7f8e, 0x80_99a3, 0x98_b0b5, 0xad_c2c2, 0xc2_d2cc]),
    // Dusty pink.
    Ramp::new([0x8a_6d6c, 0xa8_8780, 0xc0_9f93, 0xd0_b4a4, 0xdf_c9b7]),
    // Pale green.
    Ramp::new([0x6d_8274, 0x87_9b87, 0x9f_b19a, 0xb4_c3ab, 0xc9_d4bd]),
];

/// Painted balcony fronts and doors.
pub const ENAMELS: [Ramp; 5] = [
    // Signal blue.
    Ramp::new([0x24_4266, 0x30_5a85, 0x42_74a0, 0x5b_8fb5, 0x7d_abc6]),
    // Bottle green.
    Ramp::new([0x24_4a40, 0x31_6152, 0x44_7a66, 0x5c_947c, 0x7d_ae94]),
    // Ochre.
    Ramp::new([0x7d_5426, 0x9e_6f30, 0xbb_8a40, 0xd0_a45a, 0xe0_bd7c]),
    // Oxide red.
    Ramp::new([0x5e_2c2c, 0x7c_3a34, 0x98_4c40, 0xb0_6452, 0xc5_806b]),
    // White that was.
    Ramp::new([0x8a_9296, 0xa6_acac, 0xbf_c3bf, 0xd2_d3cb, 0xe3_e2d6]),
];
