//! The look of the control panel, taken from the stairwells the program is about: whitewash
//! above, oil paint below, a thin red line where they meet, and an enamel house number.

use std::sync::Arc;

use egui::{Color32, FontData, FontDefinitions, FontFamily, FontId};
use game_toolkit::prelude::egui;

/// Upper half of the wall.
pub(super) const WHITEWASH: Color32 = Color32::from_rgb(0xe9, 0xeb, 0xe6);
/// Shaded whitewash, for edges and troughs on it.
pub(super) const WHITEWASH_SHADE: Color32 = Color32::from_rgb(0xcb, 0xd1, 0xcc);
/// Lower half of the wall.
pub(super) const OIL_PAINT: Color32 = Color32::from_rgb(0x2c, 0x5c, 0x55);
/// Troughs in the oil paint.
pub(super) const OIL_PAINT_DEEP: Color32 = Color32::from_rgb(0x1e, 0x45, 0x40);
/// Raised or hovered oil paint.
pub(super) const OIL_PAINT_LIGHT: Color32 = Color32::from_rgb(0x3c, 0x72, 0x69);
/// The line between both, and the main button.
pub(super) const OXIDE: Color32 = Color32::from_rgb(0xa8, 0x43, 0x35);
/// The main button under the pointer.
pub(super) const OXIDE_LIGHT: Color32 = Color32::from_rgb(0xc0, 0x55, 0x44);
/// House number plates.
pub(super) const ENAMEL: Color32 = Color32::from_rgb(0x1d, 0x3d, 0x8c);
/// Text on whitewash.
pub(super) const INK: Color32 = Color32::from_rgb(0x1f, 0x2b, 0x33);
/// Less important text on whitewash.
pub(super) const INK_SOFT: Color32 = Color32::from_rgb(0x4f, 0x5f, 0x66);
/// Text on oil paint and enamel.
pub(super) const CHALK: Color32 = Color32::from_rgb(0xf6, 0xf7, 0xf2);
/// The sun.
pub(super) const SUN: Color32 = Color32::from_rgb(0xf2, 0xc1, 0x4e);

/// The moon.
pub(super) const MOON: Color32 = Color32::from_rgb(0xdd, 0xe4, 0xee);

/// The family of headings, numbers and buttons.
const NARROW: &str = "narrow";

/// Text in PT Sans, for labels and captions.
pub(super) const fn plain(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

/// Text in PT Sans Narrow Bold, for headings, numbers and buttons.
pub(super) fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(NARROW.into()))
}

/// Install the fonts. PT Sans was drawn in Moscow for the alphabets of all of Russia's
/// languages, after the sign lettering of the 20th century.
pub(super) fn install(ctx: &egui::Context) {
    let files: [(&str, FontFamily, &'static [u8]); 2] = [
        (
            "pt-sans",
            FontFamily::Proportional,
            include_bytes!("../../assets/fonts/PT_Sans-Web-Regular.ttf"),
        ),
        (
            "pt-sans-narrow",
            FontFamily::Name(NARROW.into()),
            include_bytes!("../../assets/fonts/PT_Sans-Narrow-Web-Bold.ttf"),
        ),
    ];
    let mut fonts = FontDefinitions::empty();
    for (name, family, bytes) in files {
        let data = Arc::new(FontData::from_static(bytes));
        fonts.font_data.insert(name.to_owned(), data);
        fonts.families.insert(family, vec![name.to_owned()]);
    }

    fonts
        .families
        .insert(FontFamily::Monospace, vec!["pt-sans".to_owned()]);
    ctx.set_fonts(fonts);
}
