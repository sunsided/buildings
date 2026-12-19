//! The colours everything is painted with: short ramps from dark to light, as a pixel artist
//! would set them up, with shadows leaning to blue and lights to yellow.

use super::part::Slot;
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

    /// What [`super::OPEN`] describes, if this is a shade of [`Ramp::open`].
    pub(super) fn open_code(self) -> Option<u8> {
        let Self([r, g, b]) = self;

        (r == 255 && g == 0).then_some(b)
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

    /// Stands for the paint that each copy of a part brings along: no real colours, see
    /// [`Rgb::open_code`].
    pub(super) const fn open(slot: Slot) -> Self {
        let first = slot as u8 * 5 + 1;

        Self([
            Rgb([255, 0, first]),
            Rgb([255, 0, first + 1]),
            Rgb([255, 0, first + 2]),
            Rgb([255, 0, first + 3]),
            Rgb([255, 0, first + 4]),
        ])
    }

    /// Its colours, dark to light.
    #[must_use]
    pub const fn shades(&self) -> [Rgb; 5] {
        self.0
    }

    /// The shades of a cloth: behind glass in its folds, then between them, and the cloth itself.
    pub(super) fn cloth(cloth: Rgb) -> Self {
        let [fold, open] = [0.38, 0.18].map(|share| cloth.mix(Rgb::hex(0x1d_2430), share));

        Self([fold, open, cloth, cloth, cloth])
    }

    /// The same, `steps` shades darker.
    pub(super) fn darker(self, steps: usize) -> Self {
        Self(std::array::from_fn(|i| self.0[i.saturating_sub(steps)]))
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
/// Copper after decades in the rain.
pub const COPPER: Ramp = Ramp::new([0x3f_6b62, 0x56_8777, 0x70_a18d, 0x8d_b8a2, 0xad_cdb8]);
/// Sand that children dig in.
pub const SAND: Ramp = Ramp::new([0x96_7c55, 0xb0_966a, 0xc6_ad7e, 0xd6_c194, 0xe4_d3ac]);
/// Roofing felt.
pub const FELT: Ramp = Ramp::new([0x2f_3138, 0x3b_3d43, 0x47_494c, 0x55_5655, 0x66_6560]);
/// Silicate and clay brick.
pub const BRICK: Ramp = Ramp::new([0x6d_3f3a, 0x8a_4f42, 0xa2_6350, 0xb5_7860, 0xc9_9077]);
/// Wood, painted or bare.
pub const WOOD: Ramp = Ramp::new([0x4a_3430, 0x66_4a3c, 0x85_634a, 0xa2_7e5b, 0xbd_9b73]);
/// Bamboo, dried by the sun.
pub const BAMBOO: Ramp = Ramp::new([0x73_5c38, 0x91_784a, 0xae_9460, 0xc6_ae7a, 0xd9_c697]);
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

/// Grit and whitewash of East German panels: grey, sand, and a warm brown.
pub const AGGREGATE: [Ramp; 4] = [
    WALLS[0],
    Ramp::new([0x86_8175, 0x9f_988a, 0xb5_ad9c, 0xc6_bfad, 0xd6_d0c0]),
    Ramp::new([0x7a_6657, 0x94_7d6a, 0xab_927d, 0xbf_a791, 0xd0_bba7]),
    WALLS[1],
];

/// Fine gravel on the panels of Kyiv: olive, sand.
pub const KYIV: [Ramp; 2] = [
    Ramp::new([0x6f_6a58, 0x86_806b, 0x9c_957e, 0xaf_a890, 0xc3_bda6]),
    AGGREGATE[1],
];

/// Small tiles of Moscow towers: white, pale blue, sand.
pub const TILES_MOSCOW: [Ramp; 3] = [
    Ramp::new([0x93_9a9f, 0xae_b4b6, 0xc6_cac9, 0xd8_dad6, 0xe8_e8e2]),
    Ramp::new([0x6b_8ba0, 0x86_a5b6, 0xa2_bdc9, 0xbb_d0d6, 0xd2_e0e1]),
    Ramp::new([0x9a_8a6c, 0xb6_a583, 0xcd_bd9a, 0xde_d0b0, 0xec_e1c7]),
];

/// Tiles of central East Berlin: white or yellow.
pub const TILES_BERLIN: [Ramp; 2] = [
    Ramp::new([0x94_9690, 0xb0_b1a9, 0xc9_c9bf, 0xdb_dad0, 0xea_e8de]),
    Ramp::new([0xa0_8742, 0xbc_a055, 0xd3_b76a, 0xe2_ca85, 0xee_dca6]),
];

/// Stucco: ochre, pink, pale green, sand.
pub const STUCCO: [Ramp; 4] = [
    Ramp::new([0x93_7034, 0xb0_8945, 0xc8_a159, 0xd9_b672, 0xe7_cb92]),
    Ramp::new([0x93_6253, 0xb0_7a68, 0xc6_9280, 0xd7_aa98, 0xe5_c2b2]),
    Ramp::new([0x69_7c66, 0x82_967d, 0x9b_ae94, 0xb3_c3ab, 0xca_d6c2]),
    Ramp::new([0x8e_7f66, 0xaa_9a7e, 0xc2_b297, 0xd4_c6ad, 0xe3_d8c3]),
];

/// Bricks of old tenements: red, dark red, yellow.
pub const TENEMENT: [Ramp; 3] = [
    BRICK,
    Ramp::new([0x55_3230, 0x6f_3f39, 0x88_4f46, 0x9d_6455, 0xb3_7d6b]),
    Ramp::new([0x86_6a44, 0xa2_8456, 0xba_9c6b, 0xcd_b283, 0xdd_c79d]),
];

/// Whitewash of the falowiec.
pub const WHITEWASH: [Ramp; 2] = [
    Ramp::new([0x8b_9093, 0xa8_acac, 0xc1_c4c1, 0xd5_d6d0, 0xe6_e5dd]),
    WALLS[1],
];

/// Pale panels of Ulaanbaatar: off-white and grey.
pub const ULAANBAATAR: [Ramp; 2] = [WHITEWASH[0], WALLS[0]];

/// Plaster of Hanoi's estates: off-white, cream, ochre.
pub const HANOI: [Ramp; 3] = [WHITEWASH[0], WALLS[1], STUCCO[0]];

/// Sprayed coats of Japanese estates: off-white, cream, pale grey.
pub const DANCHI: [Ramp; 3] = [
    Ramp::new([0x93_9490, 0xae_aea8, 0xc7_c6be, 0xd9_d7cd, 0xe8_e5da]),
    WALLS[1],
    Ramp::new([0x83_898d, 0x9c_a1a3, 0xb3_b6b5, 0xc5_c7c3, 0xd6_d6d0]),
];

/// Grey brick of China.
pub const GREY_BRICK: [Ramp; 1] = [Ramp::new([
    0x4f_5458, 0x66_6b6d, 0x7c_8080, 0x90_9391, 0xa6_a7a2,
])];

/// Brick of Beijing: grey or red.
pub const BEIJING: [Ramp; 2] = [GREY_BRICK[0], BRICK];

/// White and brown grit of Riga's estates.
pub const RIGA: [Ramp; 3] = [
    Ramp::new([0x88_8984, 0xa3_a39c, 0xbb_bab1, 0xcd_cbc1, 0xde_dbd1]),
    AGGREGATE[2],
    WALLS[0],
];

/// Glazed tiles of Karl-Marx-Allee: cream.
pub const MEISSEN: [Ramp; 1] = [Ramp::new([
    0x9f_9885, 0xbb_b5a0, 0xd2_cdb9, 0xe1_ddcb, 0xed_eadb,
])];

/// Dressed stone next to them.
pub const STONE: Ramp = Ramp::new([0x7b_766c, 0x96_9184, 0xae_a99a, 0xc2_bdac, 0xd5_d0bf]);

/// Tuff: pink, ochre, and the dark stone of Gyumri.
pub const TUFF: [Ramp; 3] = [
    Ramp::new([0x7d_4f48, 0x9a_675d, 0xb3_7f73, 0xc7_978a, 0xd9_b1a4]),
    Ramp::new([0x80_6248, 0x9b_7b5c, 0xb2_9372, 0xc6_aa8a, 0xd8_c1a4]),
    Ramp::new([0x3c_3839, 0x50_4a4a, 0x66_5e5c, 0x7c_7370, 0x93_8a85]),
];

/// Pink and grey panels of Yerevan.
pub const YEREVAN: [Ramp; 3] = [WALLS[3], WALLS[0], AGGREGATE[1]];

/// Wallpaper of flats, as sold from the 1960s to the 1980s: warm beige, 1970s orange-brown, olive,
/// dusty rose, blue. The colours are estimates.
pub const PAPERS: [Ramp; 5] = [
    Ramp::new([0x8c_7a62, 0xa8_967a, 0xc2_b093, 0xd6_c6a9, 0xe6_d9bf]),
    Ramp::new([0x7a_4a26, 0x9a_6230, 0xb8_7c42, 0xcf_9a60, 0xe0_b888]),
    Ramp::new([0x5f_6338, 0x78_7c48, 0x92_955c, 0xaa_ac78, 0xc2_c398]),
    Ramp::new([0x8a_5e60, 0xa8_7676, 0xc2_9290, 0xd6_aeaa, 0xe6_c8c2]),
    Ramp::new([0x4e_6688, 0x66_80a0, 0x82_9cb8, 0xa2_b8cc, 0xc2_d2de]),
];

/// Pale paint and white woodchip paper: off-white, cream, pale grey, pale blue. Estimates.
pub const PALES: [Ramp; 4] = [
    Ramp::new([0xa4_a6a2, 0xc0_c1bb, 0xd7_d6ce, 0xe6_e4db, 0xf1_efe6]),
    Ramp::new([0xa8_a08c, 0xc4_bca5, 0xda_d2bb, 0xe8_e1cc, 0xf2_ecdb]),
    Ramp::new([0x96_9a9c, 0xb2_b5b5, 0xc9_cbc9, 0xda_dbd7, 0xe8_e8e3]),
    Ramp::new([0x92_a0aa, 0xae_bac1, 0xc6_d0d4, 0xd8_e0e1, 0xe7_eceb]),
];

/// Glazed tiles of bathrooms and kitchens: white, pale blue, pale green, beige. Estimates.
pub const GLAZES: [Ramp; 4] = [
    Ramp::new([0x9c_a2a4, 0xba_bfbf, 0xd2_d5d2, 0xe2_e4e0, 0xef_f0ec]),
    Ramp::new([0x6e_8ea4, 0x8a_a8bb, 0xa6_c0ce, 0xbe_d2dc, 0xd4_e2e8]),
    Ramp::new([0x6e_9282, 0x8a_ac9a, 0xa6_c4b2, 0xbe_d6c6, 0xd4_e6d8]),
    Ramp::new([0x9a_8c72, 0xb6_a88c, 0xcc_bfa4, 0xdc_d1b8, 0xea_e1cc]),
];

/// Laminate planks of the 1990s and 2000s: light oak, beech, grey. Estimates.
pub const LAMINATES: [Ramp; 3] = [
    Ramp::new([0x7c_6244, 0x9a_7c58, 0xb6_986e, 0xca_b086, 0xdc_c6a0]),
    Ramp::new([0x8a_5e3e, 0xa8_7652, 0xc2_8e66, 0xd4_a67e, 0xe2_bc98]),
    Ramp::new([0x6a_6a66, 0x84_8480, 0x9c_9b96, 0xb2_b0aa, 0xc6_c4bd]),
];

/// Linoleum: brown, red-brown, grey-green, ochre. Estimates.
pub const LINOS: [Ramp; 4] = [
    WOOD,
    Ramp::new([0x5a_2e28, 0x74_3c32, 0x8e_5040, 0xa4_6652, 0xb8_7e68]),
    Ramp::new([0x56_5e52, 0x6e_7666, 0x86_8e7c, 0x9c_a492, 0xb2_b8a6]),
    Ramp::new([0x7a_5e30, 0x96_783e, 0xb0_9050, 0xc4_a668, 0xd6_bc86]),
];

/// More oil paint of Soviet stairwells: brown, beige. Estimates.
pub const DADOS: [Ramp; 2] = [
    Ramp::new([0x4a_3226, 0x60_4232, 0x78_5642, 0x8e_6c56, 0xa4_846c]),
    Ramp::new([0x8a_7a5e, 0xa6_9474, 0xbe_ac8a, 0xd0_c0a0, 0xe0_d2b6]),
];

/// The green dado of Chinese stairwells and corridors. An estimate.
pub const DADO_GREEN: Ramp = Ramp::new([0x3e_6450, 0x52_7c64, 0x68_967a, 0x82_ac92, 0x9e_c2aa]);

/// The yellow wash of Hanoi's stairwells, around `#d8b860`. An estimate.
pub const WASH_HANOI: Ramp = Ramp::new([0x8c_7234, 0xae_9040, 0xc8_a650, 0xd8_b860, 0xe6_cc84]);

/// Green terrazzo of HDB flats, around `#6f8f74`. An estimate.
pub const TERRAZZO_GREEN: Ramp = Ramp::new([0x48_5e4c, 0x5a_7460, 0x6f_8f74, 0x88_a68c, 0xa2_bca6]);

/// Straw of tatami mats. An estimate.
pub const TATAMI: Ramp = Ramp::new([0x7a_7340, 0x96_8e52, 0xb0_a666, 0xc4_ba7e, 0xd6_cc98]);

/// Varnished timber of doors.
pub const TIMBER: Ramp = Ramp::new([0x5c_3a22, 0x7a_4e2e, 0x98_663c, 0xb2_7e50, 0xc8_9a6a]);
