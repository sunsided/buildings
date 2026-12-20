//! Outer walls that are more than bare panels: ceramic tiles, stucco, and stone.

use super::Texel;
use super::facade::{Panel, wall_paint};
use super::palette::{self, CHALK, Ramp, Rgb};
use super::part::Slot;
use crate::catalog::Cladding;
use crate::noise;
use crate::solids::Material;
use crate::spec::Wear;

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
    let own = noise::unit(noise::at(noise::mix(t.seed(), 34), tile));
    if own < t.wear().share(0.006) {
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
    let foot = t.building.design.wall_base();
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

    let seed = noise::mix(t.seed(), 38);
    let bare = match t.wear() {
        Wear::New => f32::INFINITY,
        Wear::Worn => 0.95,
        Wear::Neglected => 0.84,
    };
    if noise::blobs(seed, [along, up], 18) > bare {
        return palette::BRICK.at(1.6 + t.grain(39, 3));
    }

    t.rough(&ramp, 2.9, 33)
}

/// Large glazed tiles, of which some have come off.
pub(super) fn ceramic(t: &Texel) -> Rgb {
    /// Width and height of a tile, in units.
    const TILE: [i32; 2] = [7, 5];
    let ramp = wall_paint(t);
    let [along, up] = t.at();
    if t.hits_every(along, TILE[0]) || t.hits_every(up, TILE[1]) {
        return ramp.at(1.6);
    }

    let tile = glam::IVec3::new(
        along.div_euclid(TILE[0]),
        up.div_euclid(TILE[1]),
        t.dir.step().x,
    );
    let seed = noise::mix(t.seed(), 58);
    let own = noise::unit(noise::at(seed, tile));
    let patch = noise::blobs(seed, [tile.x, tile.y], 5);
    if patch * 0.7 + own * 0.3 > 1.0 - t.wear().share(0.10) {
        return palette::CONCRETE.at(2.2 + t.grain(59, 4));
    }

    ramp.at(2.9 + (own - 0.5) * 0.9 + t.grain(60, 20) * 0.4)
}

/// Squared blocks of stone, each from its own place in the quarry.
pub(super) fn tuff(t: &Texel, ramp: &Ramp) -> Rgb {
    let [along, up] = t.at();
    let course = up.div_euclid(COURSE);
    let start = noise::mix(course.cast_unsigned(), 50) % 13;
    let along = along + start.cast_signed();
    if t.hits_every(up, COURSE) || t.hits_every(along, 2 * COURSE) {
        return ramp.at(0.7);
    }

    let block = glam::IVec3::new(along.div_euclid(2 * COURSE), course, t.dir.step().x);
    let own = noise::unit(noise::at(noise::mix(t.seed(), 51), block));
    t.rough(ramp, 1.5 + own * 1.9, 52)
}

/// The colour of ornaments: white on stucco, the wall's own stone on tuff.
pub(super) fn moulding_paint(t: &Texel) -> Ramp {
    match t.building.design.cladding {
        Cladding::Tuff => wall_paint(t),
        Cladding::Ceramic => palette::STONE,
        _ => CHALK,
    }
}

/// Plaster or dressed stone, light on top.
pub(super) fn moulding(t: &Texel) -> Rgb {
    let level = if t.dir.is_side() { 2.7 } else { 2.0 };

    t.rough(&moulding_paint(t), level, 53)
}

/// What a roof of sheet metal is painted with, or the green of old copper.
pub(super) fn seamed_paint(t: &Texel) -> Ramp {
    if t.solid.material == Material::Copper {
        return palette::COPPER;
    }

    let seed = noise::mix(t.seed(), 55);
    t.paint(Slot::Enamel, || {
        noise::pick(
            seed,
            &[palette::ENAMELS[3], palette::ENAMELS[1], palette::METAL],
        )
    })
}

/// Sheet metal with standing seams that run up the slope.
pub(super) fn seamed(t: &Texel) -> Rgb {
    /// Distance of the seams, in units.
    const SEAM: i32 = 10;
    let along = t.at()[0];
    let rust = t.wear().share(0.05);
    let seed = noise::mix(t.seed(), 56);
    let is_bare = t.solid.material == Material::Tin && noise::blobs(seed, t.at(), 9) > 1.0 - rust;
    let ramp = if is_bare {
        palette::BRICK
    } else {
        seamed_paint(t)
    };
    let level = if t.hits_every(along, SEAM) {
        3.4
    } else if t.hits_every(along - 1, SEAM) {
        1.2
    } else {
        2.2
    };

    ramp.at(level + t.grain(57, 14) * 0.7)
}
