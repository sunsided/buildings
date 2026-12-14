//! Glazed openings: frames, glass, curtains, and the street door.

use super::palette::{self, ENAMELS, Ramp, Rgb};
use super::part::Slot;
use super::{Rgba, Texel};
use crate::building::Building;
use crate::noise;
use crate::solids::{Material, Solid};
use crate::units::Dir;
use glam::IVec3;

/// What hangs behind a window.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Curtain {
    /// Nothing, or drawn aside.
    None,
    /// Thin net over the whole window.
    Net,
    /// Two drapes at the sides.
    Drapes,
    /// A short one in front of the lower half.
    Half,
}

/// Where the glass and cloth of a window or door are, for shaders that have to tell them from the
/// frame. `surface.wgsl` knows the numbers and shapes.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Pane {
    /// A window whose first casement has the airing pane.
    First = 1,
    /// The same with the second one.
    Second = 2,
    /// The same with the third one.
    Third = 3,
    /// A window of a stairwell or corridor, without any.
    Stairwell = 4,
    /// A balcony door.
    BalconyDoor = 5,
    /// A street door.
    StreetDoor = 6,
    /// All of it, for texels too large for details.
    Whole = 7,
}

/// The width from which a window has three casements, in units.
const THREE: i32 = 24;
/// From the top of a window down to the bar below its airing pane, in units.
const AIRING: i32 = 9;
/// Height of the wooden panel of a balcony door, in units. Above it is a bar of two units.
const PANEL: i32 = 12;
/// Between which heights the street door has its small windows, in units.
const LIGHT: [i32; 2] = [22, 28];

impl Pane {
    /// That of the side `dir` of `solid`, if it has one.
    #[must_use]
    pub fn of(building: &Building, solid: &Solid, dir: Dir) -> Option<Self> {
        let size = solid.bounds.size();
        if dir.axis() != thin(size) {
            return None;
        }

        match solid.material {
            Material::BalconyDoor => Some(Self::BalconyDoor),
            Material::StreetDoor => Some(Self::StreetDoor),
            Material::Window if building.is_shared_window(&solid.bounds) => Some(Self::Stairwell),
            Material::Window => Some(match vent(solid.seed, parts(size.x.max(size.z))) {
                0 => Self::First,
                1 => Self::Second,
                _ => Self::Third,
            }),
            _ => None,
        }
    }
}

/// A window: white frame with one or two casements and the little "fortochka" for airing.
pub(super) fn window(t: &Texel) -> Rgba {
    let Some([along, up]) = front(t) else {
        return frame(t, 2.0).into();
    };
    let [width, height] = t.extent();
    let stairwell = t.building.is_shared_window(&t.solid.bounds);
    let (parts, vent) = casements(t);
    let [parts, vent] = [parts, vent].map(i32::from);
    let part = width / parts;
    let mullion = (1..parts).any(|i| t.hits(along, i * part) || t.hits(along, i * part - 1));
    let transom = !stairwell && along / part == vent && t.hits(up, height - AIRING);
    if is_border(t) || mullion || transom {
        return frame(t, if up < 2 { 1.6 } else { 3.2 }).into();
    }

    if stairwell {
        return Rgba::glass(reflection(t, [along, up], height).mix(palette::METAL.at(2.0), 0.4));
    }

    pane(t, [along, up], [width, height])
}

/// How many casements a window has, and which of them has the airing pane in its top.
pub(super) fn casements(t: &Texel) -> (u8, u8) {
    let parts = parts(t.extent()[0]);

    (parts, vent(t.solid.seed, parts))
}

/// How many casements a window of that `width` has.
const fn parts(width: i32) -> u8 {
    if width >= THREE { 3 } else { 2 }
}

/// Which of `parts` casements has the airing pane.
fn vent(seed: u32, parts: u8) -> u8 {
    let vent = noise::mix(seed, 60)
        .cast_signed()
        .rem_euclid(i32::from(parts));

    u8::try_from(vent).unwrap_or(0)
}

/// The lowest seed that gives the same curtain and airing pane as that of `solid`, and about the
/// same reflection. There are few of those.
pub(super) fn plain_seed(solid: &Solid) -> u32 {
    let size = solid.bounds.size();
    let parts = parts(size.x.max(size.z));
    let look = |seed| (hung(seed), vent(seed, parts), shine(seed) / 12);
    let wanted = look(solid.seed);

    (0..4096)
        .find(|seed| look(*seed) == wanted)
        .unwrap_or_default()
}

/// A balcony door: glass above, a wooden panel below.
pub(super) fn balcony_door(t: &Texel) -> Rgba {
    let Some([along, up]) = front(t) else {
        return frame(t, 2.0).into();
    };
    let [width, height] = t.extent();
    let panel = up < PANEL;
    if is_border(t) || t.hits(up, PANEL) || t.hits(up, PANEL + 1) {
        return frame(t, 3.0).into();
    }
    if panel {
        return frame(t, if up.rem_euclid(5) == 0 { 2.0 } else { 2.8 }).into();
    }

    pane(t, [along, up], [width, height])
}

/// The street door: two painted leaves with a small window each. It stands open when one gets
/// close, so all of it disappears like glass.
pub(super) fn street_door(t: &Texel) -> Rgba {
    let [along, up] = t.local();
    let [width, height] = t.extent();
    let paint = street_door_paint(t);
    let half = width / 2;
    let in_leaf = along.rem_euclid(half);
    let seam = t.hits(along, half) || is_border(t);
    let light = (LIGHT[0]..LIGHT[1]).contains(&up) && (2..half - 2).contains(&in_leaf);
    let handle = t.hits(up, 15) && (half - 3..half - 1).contains(&along);
    let color = if handle {
        palette::METAL.at(3.5)
    } else if light {
        palette::METAL.at(0.2)
    } else if seam || up > height - 3 {
        paint.at(0.4)
    } else {
        paint.at(1.8 - if up < 5 { 0.8 } else { 0.0 } + t.grain(62, 6) * 0.6)
    };

    Rgba::glass(color)
}

/// What the street door is painted with.
pub(super) fn street_door_paint(t: &Texel) -> Ramp {
    t.paint(Slot::Enamel, || {
        noise::pick(noise::mix(t.solid.seed, 61), &ENAMELS[..4])
    })
}

/// A window of many small panes: their frame and the sky in the glass.
pub(super) fn sash(t: &Texel) -> Rgba {
    /// Distance of the bars, in units.
    const PANE: [i32; 2] = [8, 10];
    let [along, up] = t.local();
    let [width, height] = t.extent();
    let bar = [(along, width, PANE[0]), (up, height, PANE[1])]
        .into_iter()
        .any(|(at, size, pane)| {
            let panes = (size / pane).max(1);
            (0..=panes).any(|i| t.hits(at, (i * size / panes).min(size - 1)))
        });
    if bar {
        return palette::CHALK.at(2.8).into();
    }

    Rgba::glass(reflection(t, [along, up], height))
}

/// The position on the pane, if the texel is on its front or back rather than its rim.
fn front(t: &Texel) -> Option<[i32; 2]> {
    is_front(t).then(|| t.local())
}

/// Whether the texel is on the front or back of its box, the two large sides.
pub(super) fn is_front(t: &Texel) -> bool {
    t.dir.axis() == thin(t.solid.bounds.size())
}

/// The axis that a pane of that `size` looks along.
const fn thin(size: IVec3) -> usize {
    if size.x < size.z { 0 } else { 2 }
}

/// Whether the texel is on the outermost unit of its box.
fn is_border(t: &Texel) -> bool {
    let at = t.local();
    let size = t.extent();

    (0..2).any(|i| at[i] < 1 || at[i] + t.size >= size[i])
}

/// The frame's paint. Some tenants chose brown.
fn frame(t: &Texel, level: f32) -> Rgb {
    let ramp = frame_paint(t);
    let brown = ramp == palette::WOOD;
    let peeling = if noise::chance(t.noise(64), t.wear().share(0.08)) {
        1.0
    } else {
        0.0
    };

    ramp.at(level - if brown { 1.2 } else { 0.0 } - peeling)
}

/// What the frame is painted with.
pub(super) fn frame_paint(t: &Texel) -> Ramp {
    let brown = noise::chance(noise::mix(t.solid.seed, 63), 0.18);

    let own = if brown { palette::WOOD } else { palette::CHALK };
    t.paint(Slot::Frame, || own)
}

/// What hangs behind a window, and the colour of drapes. As a number: 0 nothing, 1 a net, 2
/// drapes, 3 a short curtain, 4 nothing as in stairwells and corridors, whose windows have no airing pane
/// either.
pub(super) fn curtain(t: &Texel) -> (u8, Rgb) {
    let (curtain, cloth) = hangings(t);
    if t.building.is_shared_window(&t.solid.bounds) {
        return (4, cloth);
    }

    let number = match curtain {
        Curtain::None => 0,
        Curtain::Net => 1,
        Curtain::Drapes => 2,
        Curtain::Half => 3,
    };
    (number, cloth)
}

/// What hangs behind a window, and the colour of drapes.
fn hangings(t: &Texel) -> (Curtain, Rgb) {
    let seed = noise::mix(t.solid.seed, 65);

    (
        hung(t.solid.seed),
        noise::pick(noise::mix(seed, 1), &DRAPES),
    )
}

/// What hangs behind the window with that `seed`.
fn hung(seed: u32) -> Curtain {
    noise::pick(
        noise::mix(seed, 65),
        &[
            Curtain::None,
            Curtain::Net,
            Curtain::Net,
            Curtain::Drapes,
            Curtain::Drapes,
            Curtain::Half,
        ],
    )
}

/// Glass with whatever hangs behind it.
fn pane(t: &Texel, [along, up]: [i32; 2], [width, height]: [i32; 2]) -> Rgba {
    let glass = reflection(t, [along, up], height);
    let (curtain, cloth) = hangings(t);
    let side = along.min(width - 1 - along);
    // Cloth widens towards the top, where it is gathered.
    let drape = 3 + width / 8 + up * 2 / height;
    match curtain {
        Curtain::Drapes if side < drape => {
            let between = f32::from(u8::from(along.rem_euclid(3) != 0));
            let cloth = t.paint(Slot::Cloth, || Ramp::cloth(cloth));
            cloth.at(between).into()
        }
        Curtain::Half if up < height / 2 => palette::CHALK
            .at(if along.rem_euclid(3) == 0 { 1.0 } else { 2.2 })
            .into(),
        Curtain::Net => {
            let fold = if along.rem_euclid(4) < 2 { 0.62 } else { 0.48 };
            Rgba::glass(glass.mix(palette::CHALK.at(3.0), fold))
        }
        _ => Rgba::glass(glass),
    }
}

/// Curtain colours.
pub(super) const DRAPES: [Rgb; 6] = [
    Rgb::hex(0xb8_5c48),
    Rgb::hex(0xc9_a253),
    Rgb::hex(0x6f_8f6a),
    Rgb::hex(0x5c_7fa3),
    Rgb::hex(0xd8_cdb4),
    Rgb::hex(0x9c_6b86),
];

/// Where the streaks of a reflection start, 0 to 23.
fn shine(seed: u32) -> i32 {
    noise::mix(seed, 66).cast_signed().rem_euclid(24)
}

/// The sky in a dark pane: lighter at the top, with a diagonal streak.
fn reflection(t: &Texel, [along, up]: [i32; 2], height: i32) -> Rgb {
    const SHADES: [Rgb; 4] = [
        Rgb::hex(0x27_3140),
        Rgb::hex(0x34_4355),
        Rgb::hex(0x4b_6073),
        Rgb::hex(0x7c_95a3),
    ];
    let streak = (along + up + shine(t.solid.seed)).rem_euclid(24);
    let high = usize::from(up * 3 > height * 2);
    let shine = match streak {
        0..3 => 2,
        5 => 1,
        _ => 0,
    };

    SHADES[(high + shine).min(3)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shader_knows_the_panes() {
        let shader = include_str!("../app/surface.wgsl");
        let [whole, street, balcony] =
            [Pane::Whole, Pane::StreetDoor, Pane::BalconyDoor].map(|p| p as u8);
        let glass = PANEL + 2;
        let [low, high] = LIGHT;
        for line in [
            format!("if pane < 1 || pane == {whole} {{"),
            format!("if pane == {street} {{"),
            format!("return p.y >= {low}.0 && p.y < {high}.0 && x >= 2.0"),
            format!("if pane == {balcony} {{\n        return p.y >= {glass}.0;"),
            format!("select(2.0, 3.0, size.x >= {THREE}.0)"),
            format!("select(1.0, 2.0, size.x >= {THREE}.0)"),
            format!("p.y == size.y - {AIRING}.0;"),
        ] {
            assert!(shader.contains(&line), "{line}");
        }
        let casements = [Pane::First, Pane::Second, Pane::Third].map(|p| p as u8);
        assert_eq!(casements, [1, 2, 3], "`pane - 1` is the casement");
    }
}
