//! What tenants hang out of their windows over the years: cages of steel bars, poles with laundry, and
//! the outdoor units of air conditioners.
//!
//! A flat has a kind of them or not, see [`AddOns`], at all of its windows that suit it. Cages also close
//! the balconies of a flat that lie between walls; nothing else goes before a balcony, and nothing at all
//! before a gallery or a terrace. There is no room for them between the dressed stone of
//! [`Cladding::Ceramic`](crate::catalog::Cladding::Ceramic).

use crate::building::Parts;
use crate::noise;
use crate::plan::{Front, RoomKind};
use crate::solids::Material;
use crate::spec::Wear;
use crate::units::index;

/// How far a cage reaches from the facade, in units. It starts in front of sills and mouldings.
const CAGE: [i32; 2] = [1, 8];
/// Width, height and depth of an outdoor unit, in units.
const COOLER: [i32; 3] = [12, 9, 5];
/// How far below the sill it hangs, in units.
const BELOW: i32 = 3;
/// How far a pole reaches from the facade, in units.
const POLE: i32 = 36;
/// From one holder of a pole to the next, in units.
const APART: i32 = 5;

/// The share of flats with each kind of add-on, 0 to 1. Houses as good as new have none.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct AddOns {
    /// Cages of steel bars around all windows and before [shared](crate::catalog::Balcony::Shared)
    /// balconies.
    pub cages: f32,
    /// Poles with laundry before the kitchen, from the first storey up. Not through a cage.
    pub poles: f32,
    /// Outdoor units of air conditioners below the windows of living rooms and bedrooms.
    pub coolers: f32,
}

impl AddOns {
    /// The facade stays as it was built.
    pub const NONE: Self = Self {
        cages: 0.0,
        poles: 0.0,
        coolers: 0.0,
    };
}

/// Whether the tenants of the flat of the room at `front` have put up cages.
pub(super) fn has_cages(parts: &Parts, front: &Front, (section, storey): (i32, i32)) -> bool {
    let (flat, _) = parts.design.section.room(front.key);
    let flat = parts.flat(flat, section, storey);
    let is_used = parts.spec.wear != Wear::New;

    is_used && flat.is_some_and(|flat| has(parts, flat, 1, parts.design.add_ons.cages))
}

/// Whether `flat` has what is told apart by `key`, as `share` of all flats do.
pub(super) fn has(parts: &Parts, flat: u32, key: u32, share: f32) -> bool {
    let household = noise::mix(noise::mix(parts.spec.seed, 90), flat);

    noise::chance(noise::mix(household, key), share)
}

/// Add what the tenants of a flat have at the window `x` of the room at `front`.
pub(super) fn add(
    parts: &mut Parts,
    front: &Front,
    (section, storey): (i32, i32),
    (x, seed): ([i32; 2], u32),
) {
    let (flat, kind) = parts.design.section.room(front.key);
    let Some(flat) = parts.flat(flat, section, storey) else {
        return;
    };
    if parts.spec.wear == Wear::New {
        return;
    }

    let AddOns { poles, coolers, .. } = parts.design.add_ons;
    let is_caged = has_cages(parts, front, (section, storey));
    let sill = parts.floor(storey) + parts.design.sill;

    if is_caged {
        let head = parts.floor(storey) + parts.design.head;
        add_cage(parts, (storey, front.far), x, [sill, head]);
    }
    if kind == RoomKind::Kitchen && storey > 0 && !is_caged && has(parts, flat, 2, poles) {
        add_poles(parts, (storey, front.far), (x, sill - 2), seed);
    }
    if matches!(kind, RoomKind::Living | RoomKind::Bedroom) && has(parts, flat, 3, coolers) {
        add_cooler(parts, (storey, front.far), (x, sill), seed);
    }
}

/// A cage around the window over `x` and `y`.
fn add_cage(
    parts: &mut Parts,
    (storey, far): (i32, bool),
    [left, right]: [i32; 2],
    [sill, head]: [i32; 2],
) {
    let [near, front] = [[CAGE[0], CAGE[1] - 1], [CAGE[1] - 1, CAGE[1]]];
    let whole = [left, right];
    for (x, y, out) in [
        (whole, [sill, head], front),
        ([left, left + 1], [sill, head], near),
        ([right - 1, right], [sill, head], near),
        (whole, [sill - 1, sill], CAGE),
        (whole, [head, head + 1], CAGE),
    ] {
        let bars = parts.outside_of(storey, far, x, y, out);
        parts.add(Material::Bars, bars, 0);
    }
}

/// An outdoor unit below the `sill` of the window `x`, at one end of it.
fn add_cooler(
    parts: &mut Parts,
    (storey, far): (i32, bool),
    ([left, right], sill): ([i32; 2], i32),
    seed: u32,
) {
    let [width, height, depth] = COOLER;
    let spare = (right - left - width).max(0);
    let start = left + noise::pick(noise::mix(seed, 91), &[0, spare]);
    let top = sill - BELOW;
    let bounds = parts.outside_of(
        storey,
        far,
        [start, start + width],
        [top - height, top],
        [0, depth],
    );
    parts.add(Material::Cooler, bounds, seed);
}

/// Poles at the height `y` in some of the holders below the window `x`, most of them with laundry.
fn add_poles(
    parts: &mut Parts,
    (storey, far): (i32, bool),
    ([left, right], y): ([i32; 2], i32),
    seed: u32,
) {
    for (number, at) in (0..).zip((left + 2..right).step_by(index(APART))) {
        let seed = noise::mix(noise::mix(seed, 92), number);
        if !noise::chance(seed, 0.6) {
            continue;
        }

        let pole = parts.outside_of(storey, far, [at, at + 1], [y, y + 1], [0, POLE]);
        parts.add(Material::Pole, pole, 0);
        if noise::chance(noise::mix(seed, 1), 0.8) {
            add_laundry(parts, (storey, far), [at, y], seed);
        }
    }
}

/// Laundry on the pole at `x` and `y`: one piece after the other, from its tip inwards.
fn add_laundry(parts: &mut Parts, (storey, far): (i32, bool), [x, y]: [i32; 2], seed: u32) {
    /// Widths and lengths of a piece, in units.
    const SIZES: [[i32; 2]; 5] = [[7, 10], [9, 8], [8, 13], [12, 12], [6, 6]];
    /// Where the last piece may start, as it has to be clear of the window, in units.
    const FIRST: i32 = 6;
    let mut end = POLE - 1;
    for number in 2.. {
        let seed = noise::mix(seed, number);
        let [width, length] = noise::pick(seed, &SIZES);
        if end - width < FIRST {
            break;
        }

        let piece = parts.outside_of(storey, far, [x, x + 1], [y - length, y], [end - width, end]);
        parts.add(Material::Laundry, piece, seed);
        end -= width + 1;
    }
}
