//! What tenants hang out of their windows: outdoor units and laundry.

use super::palette::{CHALK, ENAMELS, METAL, Ramp, Rgb};
use super::part::Slot;
use super::{Texel, window};
use crate::noise;

/// The casing of an outdoor unit, with a round grille before its fan.
pub(super) fn cooler(t: &Texel) -> Rgb {
    let [along, up] = t.local();
    let [width, height] = t.extent();
    if has_fan(t) {
        // Twice the way from the middle of the fan, which is nearer to one end.
        let [x, y] = [2 * along + t.size - height, 2 * up + t.size - height];
        let off = x * x + y * y;
        let reach = height - 1;
        if off <= reach * reach {
            let is_gap = (along + up).rem_euclid(2) == 0;
            return METAL.at(if is_gap { 0.2 } else { 1.4 });
        }
    }

    let is_rim = along == 0 || up == 0 || along + t.size >= width || up + t.size >= height;
    CHALK.at(if is_rim { 0.8 } else { 3.6 } + t.grain(93, 6) * 0.5)
}

/// Whether `t` is on the side of an outdoor unit that the fan blows out of.
pub(super) fn has_fan(t: &Texel) -> bool {
    t.dir.axis() == 2
}

/// A piece of laundry with its folds.
pub(super) fn laundry(t: &Texel) -> Rgb {
    let [along, up] = t.local();
    let fold = if along.rem_euclid(4) < 2 { 2.9 } else { 2.2 };

    laundry_paint(t).at(if up == 0 { 1.6 } else { fold })
}

/// Its colour: white, or one that other things here come in, too.
pub(super) fn laundry_paint(t: &Texel) -> Ramp {
    t.paint(Slot::Enamel, || {
        let seed = noise::mix(t.solid.seed, 94);
        let cloth = Ramp::cloth(noise::pick(seed, &window::DRAPES));

        noise::pick(noise::mix(seed, 1), &[CHALK, ENAMELS[0], cloth, cloth])
    })
}
