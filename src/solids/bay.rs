//! Stairwells that stand out from the facade, as narrow as they are inside.

use super::facade;
use crate::building::Parts;
use crate::plan::{INNER, OUTER};
use crate::solids::Material;
use crate::units::{IBox, Rect};

/// What the stairwell of `section` leaves open in the facade behind it; `None` if it does not stand
/// out.
pub(super) fn hole(parts: &Parts, section: i32) -> Option<Rect> {
    if parts.design.stair_bay == 0 {
        return None;
    }

    let [from, to] = clear(parts, section);
    let ceiling = parts.floor(parts.design.storeys) - INNER;

    Some(Rect {
        min: [from, 0],
        max: [to, ceiling],
    })
}

/// The inside of the stairwell of `section`, along the building.
fn clear(parts: &Parts, section: i32) -> [i32; 2] {
    let start = parts.section_start(section);
    let [[from, to], _] = parts.stairwell();

    [start + from + INNER, start + to]
}

/// Build the walls, the ceiling and the roof of a stairwell in front of the facade.
pub(super) fn build(parts: &mut Parts, section: i32) {
    let out = parts.design.stair_bay;
    let [from, to] = clear(parts, section);
    let windows: Vec<Rect> = facade::holes(parts, false, [from, to], 0);
    let base = parts.design.wall_base();
    let top = parts.floor(parts.design.storeys);
    for (material, y) in [
        (Material::Plinth, [0, base]),
        (Material::Facade, [base, top]),
    ] {
        for side in [[from - OUTER, from], [to, to + OUTER]] {
            parts.add(material, IBox::new(side, y, [-out, 0]), 0);
        }

        let front = Rect {
            min: [from, y[0]],
            max: [to, y[1]],
        };
        for piece in front.without(&windows) {
            let [x, y] = [0, 1].map(|axis| [piece.min[axis], piece.max[axis]]);
            parts.add(material, IBox::new(x, y, [-out, OUTER - out]), 0);
        }
    }

    let ceiling = IBox::new([from, to], [top - INNER, top], [OUTER - out, 0]);
    parts.add(Material::Inner, ceiling, 0);
    let roof = [from - OUTER - 1, to + OUTER + 1];
    let roof = IBox::new(roof, [top, top + 2], [-out - 1, 0]);
    parts.add(Material::Roof, roof, 0);
}
