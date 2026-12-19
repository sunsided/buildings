//! Plaster and stone ornament: window surrounds, ledges, cornices and arches.

use super::facade::holes;
use crate::building::{OpeningKind, Parts};
use crate::solids::Material;
use crate::units::Rect;

/// Dress both facades.
pub(super) fn build(parts: &mut Parts) {
    let first = parts.floor(1);
    for far in [false, true] {
        add_ledge(parts, far, [first - 5, first - 1], 2);
        add_surrounds(parts, far);
        add_arches(parts, far);
    }
}

/// A ledge along a whole facade, interrupted by windows.
fn add_ledge(parts: &mut Parts, far: bool, y: [i32; 2], out: i32) {
    let x = [0, parts.length()];
    let ledge = Rect {
        min: [x[0], y[0]],
        max: [x[1], y[1]],
    };
    for piece in ledge.without(&holes(parts, far, x, 0)) {
        let [x, y] = [0, 1].map(|axis| [piece.min[axis], piece.max[axis]]);
        let bounds = parts.outside(far, x, y, [0, out]);
        parts.add(Material::Moulding, bounds, 0);
    }
}

/// Frames around the windows of rooms, with a ledge above each.
fn add_surrounds(parts: &mut Parts, far: bool) {
    let windows = parts.openings.iter();
    let windows = windows.filter(|o| o.far == far && o.kind == OpeningKind::Window);
    for window in windows.copied().collect::<Vec<_>>() {
        let ([left, right], [sill, head]) = (window.x, window.y);
        for (x, y, out) in [
            ([left - 2, left], [sill, head], 1),
            ([right, right + 2], [sill, head], 1),
            ([left - 2, right + 2], [head, head + 2], 1),
            ([left - 4, right + 4], [head + 2, head + 4], 2),
        ] {
            let bounds = parts.outside(far, x, y, [0, out]);
            parts.add(Material::Moulding, bounds, 0);
        }
    }
}

/// Round the upper corners of passages, in steps of one voxel.
fn add_arches(parts: &mut Parts, far: bool) {
    /// Inset of each step, from the top down.
    const INSETS: [i32; 5] = [14, 8, 6, 4, 2];
    for passage in parts.passages.clone() {
        let [left, right] = [passage.min.x, passage.max.x];
        for (step, inset) in (0..).zip(INSETS) {
            let top = passage.max.y - 2 * step;
            for x in [[left, left + inset], [right - inset, right]] {
                let bounds = parts.outside(far, x, [top - 2, top], [-crate::plan::OUTER, 0]);
                parts.add(Material::Facade, bounds, 0);
            }
        }
    }
}
