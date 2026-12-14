//! What a house without a ground floor stands on: a floor of concrete, and pillars below the walls
//! between its flats.

use crate::building::{Building, Parts};
use crate::plan::{INNER, Partition};
use crate::solids::{Material, Solid};
use crate::units::IBox;

/// Width of a pillar along the building and across it, in units: across, as the wall it carries.
const SIZE: [i32; 2] = [6, 12];
/// The furthest from one pillar below a wall to the next, in units from middle to middle.
const APART: i32 = 96;

/// Build floor and pillars, if the house stands on any.
pub fn build(parts: &mut Parts) {
    if !parts.design.is_on_pillars() {
        return;
    }

    for mut floor in parts.passages.clone() {
        floor.max.y = parts.design.plinth;
        parts.add(Material::Concrete, floor, 0);
    }
    for section in 0..parts.spec.sections {
        for line in carrying(parts, section) {
            add_row(parts, parts.section_start(section) + line);
        }
    }

    add_row(parts, parts.length());
}

/// Whether `solid` is one of the pillars of `building`.
#[must_use]
pub fn is_pillar(building: &Building, solid: &Solid) -> bool {
    let size = solid.bounds.size();

    solid.material == Material::Concrete
        && [size.x, size.z] == SIZE
        && solid.bounds.min.y == building.design.plinth
        && building.design.is_on_pillars()
}

/// The grid lines of `section` with walls from facade to facade on the storey above that part flats,
/// or sections.
fn carrying(parts: &Parts, section: i32) -> Vec<i32> {
    let flat = |key: Option<char>| key.map(|key| parts.design.section.room(key).0);
    let parts_flats = |w: &&Partition| w.across && flat(w.sides[0]) != flat(w.sides[1]);
    let walls = parts.layout(section, 1).partitions.iter();
    let walls: Vec<_> = walls.filter(parts_flats).collect();
    let mut lines: Vec<i32> = walls.iter().map(|w| w.line).collect();
    lines.dedup();
    lines.retain(|line| {
        let own = walls.iter().filter(|w| w.line == *line);
        own.map(|w| w.span[1] - w.span[0]).sum::<i32>() == parts.depth()
    });

    lines
}

/// The pillars below the wall at `x`, from facade to facade, but for those in the way of other walls.
fn add_row(parts: &mut Parts, x: i32) {
    let [width, depth] = SIZE;
    let left = (x + (INNER - width) / 2).clamp(0, parts.length() - width);
    let reach = parts.depth() - depth;
    let gaps = (reach + APART - 1) / APART;
    for i in 0..=gaps {
        let z = reach * i / gaps / 2 * 2;
        let y = [parts.design.plinth, parts.floor(1) - INNER];
        let pillar = IBox::new([left, left + width], y, [z, z + depth]);
        let is_free = [pillar.min, pillar.max.with_y(pillar.min.y + 1) - 1]
            .iter()
            .all(|corner| parts.passages.iter().any(|p| p.contains(*corner)));
        if is_free {
            parts.add(Material::Concrete, pillar, 0);
        }
    }
}
