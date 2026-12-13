//! The outside: panels and their joints, plinth, balconies, roof.

use super::palette::{self, ENAMELS, Rgb};
use super::part::Slot;
use super::{Rgba, Texel, cladding};
use crate::building::Building;
use crate::catalog::Cladding;
use crate::noise;
use crate::units::{Dir, IBox, Rect};

/// The outer wall, as its cladding has it.
pub(super) fn wall(t: &Texel) -> Rgb {
    match t.building.design.cladding {
        Cladding::Panels => panels(t),
        Cladding::Tiles => cladding::tiles(t),
        Cladding::Stucco => cladding::stucco(t),
        Cladding::Cast => cast(t),
        Cladding::Brick => brick(t, &wall_paint(t)),
        Cladding::Tuff => cladding::tuff(t, &wall_paint(t)),
        Cladding::Ceramic => cladding::ceramic(t),
    }
}

/// Concrete panels one bay wide and one storey high, with sealed joints.
fn panels(t: &Texel) -> Rgb {
    let ramp = wall_paint(t);
    let panel = Panel::of(t);
    // Panels were cast on different days.
    let batch = noise::unit(noise::at(
        noise::mix(t.seed(), 31),
        glam::IVec3::new(panel.bay, panel.storey, i32::from(t.dir.positive())),
    ));
    let level = 2.6 + (batch - 0.5) * 0.9;

    if panel.joint {
        return palette::CONCRETE.at(1.0 + t.grain(32, 6));
    }
    if panel.edge {
        return ramp.at(level - 0.9);
    }

    t.rough(&ramp, level, 33)
}

/// A sprayed coat, with streaks below each floor where water has run down.
fn cast(t: &Texel) -> Rgb {
    let [along, up] = t.at();
    let design = &t.building.design;
    let below = -(up - design.plinth).rem_euclid(design.storey_height) + design.storey_height;
    let seed = noise::mix(t.seed(), 67);
    let streak = noise::blobs(seed, [along, up.div_euclid(design.storey_height) * 64], 5);
    let reach = 14.0 * t.wear().share(1.0);
    let is_wet = crate::units::float(below) < (streak - 0.55) * 2.0 * reach;

    t.rough(&wall_paint(t), if is_wet { 1.9 } else { 2.9 }, 33)
}

/// What the panels of this building are covered with.
pub(super) fn wall_paint(t: &Texel) -> palette::Ramp {
    t.paint(Slot::Wall, || own_wall_paint(t.building))
}

/// The same, whatever is being painted.
pub(super) fn own_wall_paint(building: &Building) -> palette::Ramp {
    noise::pick(noise::mix(building.spec.seed, 30), building.design.walls)
}

/// The panel `t` is on, from joint to joint.
pub(super) fn panel_frame(t: &Texel) -> Rect {
    let [along, up] = t.at();
    let design = &t.building.design;
    let section = &design.section;
    let gable = t.dir.axis() == 0;
    let widths = if gable { &section.rows } else { &section.cols };
    let length: i32 = widths.iter().sum();
    let start = along.div_euclid(length) * length;
    let (mut from, mut to) = (start, start + length);
    for line in panel_lines(widths, gable).map(|line| start + line) {
        if line <= along {
            from = from.max(line);
        } else {
            to = to.min(line);
        }
    }

    // The last panel reaches up to the roof.
    let base = design.plinth - 2;
    let storey = (up - base).div_euclid(design.storey_height);
    let last = storey >= design.storeys - 1;
    let storey = storey.min(design.storeys - 1);
    let bottom = base + storey * design.storey_height;
    let top = if last {
        t.building.top() + design.roof.wall()
    } else {
        bottom + design.storey_height
    };

    Rect {
        min: [from, bottom],
        max: [to, top],
    }
}

/// The place of a texel within the panels of a wall.
pub(super) struct Panel {
    /// Which panel along the wall.
    pub bay: i32,
    /// Which storey, 0 below the first joint.
    pub storey: i32,
    /// On the sealed joint between panels.
    pub joint: bool,
    /// Right below or beside a joint, where panels are chipped and shaded.
    pub edge: bool,
}

impl Panel {
    /// Locate `t`.
    pub fn of(t: &Texel) -> Self {
        let [along, up] = t.at();
        let design = &t.building.design;
        let section = &design.section;
        let gable = t.dir.axis() == 0;
        let (widths, length) = if gable {
            (&section.rows, section.depth())
        } else {
            (&section.cols, section.length())
        };
        let repeat = along.div_euclid(length);
        let within = along.rem_euclid(length);
        let mut bay = repeat * 16;
        let (mut joint, mut edge) = (false, false);
        for line in std::iter::once(0).chain(panel_lines(widths, gable)) {
            joint |= t.hits(within, line);
            edge |= t.hits(within, line + 1) || t.hits(within, line - 1);
            bay += i32::from(line > 0 && within >= line);
        }

        let level = up - (design.plinth - 2);
        // As in `panel_frame`, the last panel reaches up to the roof. Under eaves there is a joint
        // all the same: the Khrushchyovka has to stay as it is.
        let last = if design.roof.wall() > 0 {
            design.storeys - 1
        } else {
            i32::MAX
        };
        let storey = level.div_euclid(design.storey_height).min(last);
        let is_jointed = |level: i32| {
            let next = (level + t.size - 1).div_euclid(design.storey_height);
            t.hits_every(level, design.storey_height) && next <= last
        };
        joint |= level >= 0 && is_jointed(level);
        edge |= level >= 0 && is_jointed(level + 1);

        Self {
            bay,
            storey,
            joint,
            edge,
        }
    }
}

/// The grid lines between `widths` that are also joints, without both ends: narrow rooms share a
/// panel, so those where the columns around add up to panels of at least 2.4 m from the last joint.
/// A `gable` has at most one, in its middle.
pub(super) fn panel_lines(widths: &[i32], gable: bool) -> impl Iterator<Item = i32> {
    /// The narrowest panel, in units.
    const NARROWEST: i32 = 38;
    let total: i32 = widths.iter().sum();
    let (mut at, mut last) = (0, 0);

    widths.iter().filter_map(move |width| {
        at += width;
        let is_joint = at - last >= NARROWEST && total - at >= NARROWEST;
        if is_joint {
            last = at;
        }

        (is_joint && (!gable || at == total / 2)).then_some(at)
    })
}

/// The plinth: dark render, darker towards the ground.
pub(super) fn plinth(t: &Texel) -> Rgb {
    let [_, up] = t.at();
    let damp = if up < 4 { t.wear().share(0.8) } else { 0.0 };

    t.rough(&palette::CONCRETE, 1.3 - damp, 40)
}

/// Roofing felt in strips.
pub(super) fn roof(t: &Texel) -> Rgb {
    if t.dir.is_side() {
        return palette::METAL.at(1.4 + t.grain(41, 8) * 0.6);
    }
    if t.dir == Dir::Down {
        return t.rough(&palette::CONCRETE, 2.0, 42);
    }

    let seam = t.hits_every(t.at()[0], 16);
    t.rough(&palette::FELT, if seam { 0.6 } else { 2.2 }, 43)
}

/// Brick courses of 12.5 cm, coarse enough to read as bricks.
pub(super) fn brick(t: &Texel, ramp: &palette::Ramp) -> Rgb {
    let [along, up] = t.at();
    let course = up.div_euclid(3);
    let shift = if course % 2 == 0 { 0 } else { 3 };
    if t.size == 1 && (up.rem_euclid(3) == 0 || (along + shift).rem_euclid(6) == 0) {
        return palette::CONCRETE.at(1.6);
    }

    let brick = glam::IVec3::new((along + shift).div_euclid(6), course, 0);
    ramp.at(1.0 + noise::unit(noise::at(44, brick)) * 2.2)
}

/// Painted slats of a bench.
pub(super) fn slats(t: &Texel) -> Rgb {
    let paint = slats_paint(t);
    if noise::chance(t.noise(45), t.wear().share(0.12)) {
        return palette::WOOD.at(2.0);
    }

    paint.at(if t.at()[1].rem_euclid(3) == 0 {
        1.0
    } else {
        2.6
    })
}

/// What a bench is painted with.
pub(super) fn slats_paint(t: &Texel) -> palette::Ramp {
    t.paint(Slot::Enamel, || noise::pick(t.solid.seed, &ENAMELS))
}

/// The colours balcony fronts come in here: the original one, and what tenants painted over.
pub(super) fn balcony_paint(t: &Texel) -> palette::Ramp {
    let building = noise::mix(t.seed(), 46);
    let own = noise::mix(t.solid.seed, 47);
    let seed = if noise::chance(own, t.wear().share(0.22)) {
        own
    } else {
        building
    };

    t.paint(Slot::Enamel, || noise::pick(noise::mix(seed, 48), &ENAMELS))
}

/// A closed balcony front: corrugated sheet in a frame.
pub(super) fn sheet(t: &Texel) -> Rgb {
    let paint = balcony_paint(t);
    let [along, up] = t.local();
    let [_, height] = t.extent();
    if t.dir == Dir::Up || up >= height - 2 {
        return paint.at(1.0);
    }

    let wave = if along.rem_euclid(4) < 2 { 2.9 } else { 2.0 };
    paint.at(wave + t.grain(49, 10) * 0.7)
}

/// Bars between two rails; what is not metal is a hole.
pub(super) fn bars(t: &Texel) -> Rgba {
    let [along, up] = t.local();
    let [_, height] = t.extent();
    let top = up + t.size >= height - 1;
    let inside = in_stairwell(&t.solid.bounds, t);
    // Anchored to the building so the bars of neighbouring pieces line up.
    let at = if inside { t.at()[0] } else { along };
    let bar = at.rem_euclid(4) < t.size;
    let foot = !inside && t.hits(up, 1);
    if !(top || bar || foot) {
        return Rgba::NOTHING;
    }
    if inside {
        let handrail = palette::WOOD.at(1.0);
        return if top {
            handrail.into()
        } else {
            palette::METAL.at(0.4).into()
        };
    }

    balcony_paint(t).at(if top { 1.2 } else { 2.2 }).into()
}

/// Whether a railing is a banister: those stand inside the facades.
pub(super) fn in_stairwell(bounds: &IBox, t: &Texel) -> bool {
    bounds.min.z >= -t.building.design.stair_bay && bounds.max.z <= t.building.depth()
}
