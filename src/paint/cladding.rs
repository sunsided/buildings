//! Outer walls that are more than bare panels: ceramic tiles, stucco, and stone.

use super::Texel;
use super::facade::{Panel, wall_paint};
use super::palette::{self, CHALK, Ramp, Rgb};
use crate::catalog::Cladding;
use crate::noise;

/// Height of the deep joints in the lowest storey of stucco, in units.
pub(super) const RUSTICATION: i32 = 9;
/// Courses of stone, in units.
pub(super) const COURSE: i32 = 7;

/// Panels covered with small tiles: a fine grid with single tiles off in colour or gone.
pub(super) fn tiles(t: &Texel) -> Rgb {
    let ramp = wall_paint(t);
    let panel = Panel::of(t);
    if panel.joint {
        return palette::CONCRETE.at(1.0 + t.grain(32, 6));
    }

    let [along, up] = t.at();
    let tile = glam::IVec3::new(along.div_euclid(2), up.div_euclid(2), t.dir.step().x);
    let own = noise::unit(noise::at(noise::mix(t.building.spec.seed, 34), tile));
    if own < 0.006 {
        return palette::CONCRETE.at(1.6);
    }

    let batch = noise::unit(noise::at(35, glam::IVec3::new(panel.bay, panel.storey, 0)));
    let level = 2.7 + (batch - 0.5) * 0.5 + (own - 0.5) * 1.1;
    ramp.at(level + t.grain(36, 24) * 0.35)
}

/// Where the rusticated part of a stucco facade ends: above the ground floor.
pub(super) fn rusticated_up_to(t: &Texel) -> i32 {
    let design = &t.building.design;

    design.plinth + design.storey_height
}

/// Smooth plaster, flaking here and there, above a ground floor made to look like large stones.
pub(super) fn stucco(t: &Texel) -> Rgb {
    let ramp = wall_paint(t);
    let [along, up] = t.at();
    let foot = t.building.design.plinth - 2;
    if up < rusticated_up_to(t) {
        let up = up - foot;
        let course = up.div_euclid(RUSTICATION);
        let shift = if course % 2 == 0 { 0 } else { RUSTICATION };
        let upright = t.hits_every(along + shift, 2 * RUSTICATION);
        if t.hits_every(up, RUSTICATION) || upright {
            return ramp.at(0.6);
        }
        if t.hits_every(up + 1, RUSTICATION) {
            return ramp.at(3.4);
        }

        return t.rough(&ramp, 2.2, 37);
    }

    let seed = noise::mix(t.building.spec.seed, 38);
    if noise::blobs(seed, [along, up], 18) > 0.95 {
        return palette::BRICK.at(1.6 + t.grain(39, 3));
    }

    t.rough(&ramp, 2.9, 33)
}

/// Squared blocks of stone, each from its own place in the quarry.
pub(super) fn tuff(t: &Texel) -> Rgb {
    let ramp = wall_paint(t);
    let [along, up] = t.at();
    let course = up.div_euclid(COURSE);
    let start = noise::mix(course.cast_unsigned(), 50) % 13;
    let along = along + start.cast_signed();
    if t.hits_every(up, COURSE) || t.hits_every(along, 2 * COURSE) {
        return ramp.at(0.7);
    }

    let block = glam::IVec3::new(along.div_euclid(2 * COURSE), course, t.dir.step().x);
    let own = noise::unit(noise::at(noise::mix(t.building.spec.seed, 51), block));
    t.rough(&ramp, 1.5 + own * 1.9, 52)
}

/// The colour of ornaments: white on stucco, the wall's own stone on tuff.
pub(super) fn moulding_paint(t: &Texel) -> Ramp {
    if t.building.design.cladding == Cladding::Tuff {
        wall_paint(t)
    } else {
        CHALK
    }
}

/// Plaster or dressed stone, light on top.
pub(super) fn moulding(t: &Texel) -> Rgb {
    let level = if t.dir.is_side() { 2.7 } else { 2.0 };

    t.rough(&moulding_paint(t), level, 53)
}
