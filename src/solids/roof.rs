//! The flat roof and what stands on it.

use crate::building::Parts;
use crate::noise;
use crate::solids::Material;
use crate::units::IBox;

/// How far the eaves stick out, in units.
const EAVES: i32 = 6;

/// Build the roof slab, shafts and aerials.
pub fn build(parts: &mut Parts) {
    let top = parts.floor(parts.design.storeys);
    let x = [-4, parts.length() + 4];
    let z = [-EAVES, parts.depth() + EAVES];
    parts.add(Material::Roof, IBox::new(x, [top, top + 2], z), 0);

    for section in 0..parts.spec.sections {
        add_shafts(parts, section, top + 2);
        add_aerial(parts, section, top + 2);
    }
}

/// The ventilation shafts above the bathrooms, with their caps.
fn add_shafts(parts: &mut Parts, section: i32, level: i32) {
    let start = parts.section_start(section);
    let length = parts.design.section.length();
    let z = parts.depth() / 2;
    for x in [start + length / 4, start + length * 3 / 4] {
        let x = x / 2 * 2;
        let shaft = IBox::new([x - 10, x + 10], [level, level + 18], [z - 6, z + 6]);
        parts.add(Material::Brick, shaft, 0);
        let cap = IBox::new([x - 12, x + 12], [level + 18, level + 20], [z - 8, z + 8]);
        parts.add(Material::Concrete, cap, 0);
    }
}

/// A television aerial on some sections: a mast with crossbars.
fn add_aerial(parts: &mut Parts, section: i32, level: i32) {
    let seed = parts.seed(5, section, 0);
    if noise::chance(seed, 0.3) {
        return;
    }

    let x = parts.section_start(section) + parts.design.section.length() / 2;
    let z = parts.depth() / 2 + 20;
    let height = 40 + noise::pick(seed, &[0, 8, 16]);
    parts.add(
        Material::Metal,
        IBox::new([x, x + 1], [level, level + height], [z, z + 1]),
        0,
    );
    for (below, reach) in [(3, 6), (8, 8), (13, 10)] {
        let y = level + height - below;
        let bar = IBox::new([x - reach, x + reach + 1], [y, y + 1], [z, z + 1]);
        parts.add(Material::Metal, bar, 0);
    }
}
