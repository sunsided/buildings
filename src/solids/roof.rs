//! The roof and what stands on it.

use crate::building::Parts;
use crate::catalog::{Cladding, Roof};
use crate::noise;
use crate::plan::OUTER;
use crate::solids::Material;
use crate::units::IBox;

pub mod hip;
pub mod tower;

/// How far the eaves stick out, in units.
const EAVES: i32 = 6;

/// Build the roof slab, its edge, shafts and aerials.
pub fn build(parts: &mut Parts) {
    let top = parts.floor(parts.design.storeys);
    match parts.design.roof {
        Roof::Eaves => {
            let x = [-4, parts.length() + 4];
            let [front, back] = parts.design.insets(parts.design.storeys - 1);
            let z = [front - EAVES, parts.depth() - back + EAVES];
            parts.add(Material::Roof, IBox::new(x, [top, top + 2], z), 0);
        }
        Roof::Parapet(height) => {
            add_sunk_roof(parts, top);
            add_rim(
                parts,
                Material::Metal,
                [top + height, top + height + 1],
                [-OUTER, 1],
            );
        }
        Roof::Cornice => {
            add_sunk_roof(parts, top);
            add_cornice(parts, top);
            for (y, out) in [([top + 2, top + 10], -1), ([top + 10, top + 12], 1)] {
                add_rim(parts, Material::Moulding, y, [-OUTER, out]);
            }
        }
        Roof::Hip => {
            add_cornice(parts, top);
            hip::build(parts, top + 2);
        }
        Roof::Dome => {
            add_cornice(parts, top);
            tower::build(parts, top);
            return;
        }
    }

    for section in 0..parts.spec.sections {
        let ridge = match parts.design.roof {
            Roof::Hip => hip::rise(parts.depth()),
            _ => 0,
        };
        add_shafts(parts, section, top + 2 + (ridge - 6).max(0));
        add_aerial(parts, section, top + 2 + (ridge - 12).max(0));
    }
}

/// Mouldings that step outwards below the roof.
fn add_cornice(parts: &mut Parts, top: i32) {
    for (y, out) in [
        ([top - 6, top - 4], 2),
        ([top - 4, top - 2], 4),
        ([top - 2, top + 2], 8),
    ] {
        add_rim(parts, Material::Moulding, y, [0, out]);
    }
}

/// A roof slab between the outer walls.
fn add_sunk_roof(parts: &mut Parts, top: i32) {
    let [front, back] = parts.design.insets(parts.design.storeys - 1);
    let [x, z] = [
        [OUTER, parts.length() - OUTER],
        [front + OUTER, parts.depth() - back - OUTER],
    ];
    let x = if parts.is_closed() {
        [0, parts.length()]
    } else {
        x
    };
    parts.add(Material::Roof, IBox::new(x, [top, top + 2], z), 0);
}

/// A band around the building, reaching `out` units out of the facades of the last storey. A closed one has
/// no ends.
fn add_rim(parts: &mut Parts, material: Material, y: [i32; 2], out: [i32; 2]) {
    let reach = if parts.is_closed() { 0 } else { out[1] };
    let x = [-reach, parts.length() + reach];
    let last = parts.design.storeys - 1;
    for far in [false, true] {
        let bounds = parts.outside_of(last, far, x, y, out);
        parts.add(material, bounds, 0);
    }
    if parts.is_closed() {
        return;
    }

    let [front, back] = parts.design.insets(last);
    let z = [front - out[0], parts.depth() - back + out[0]];
    let length = parts.length();
    for x in [[-out[1], -out[0]], [length + out[0], length + out[1]]] {
        parts.add(material, IBox::new(x, y, z), 0);
    }
}

/// The ventilation shafts above the bathrooms, with their caps.
fn add_shafts(parts: &mut Parts, section: i32, level: i32) {
    let start = parts.section_start(section);
    let length = parts.design.section.length();
    let z = parts.depth() / 2;
    let material = match parts.design.cladding {
        Cladding::Cast => Material::Concrete,
        _ => Material::Brick,
    };
    for x in [start + length / 4, start + length * 3 / 4] {
        let x = x / 2 * 2;
        let shaft = IBox::new([x - 10, x + 10], [level, level + 18], [z - 6, z + 6]);
        parts.add(material, shaft, 0);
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
    let mast = IBox::new([x, x + 1], [level, level + height], [z, z + 1]);
    let bars = [(3, 6), (8, 8), (13, 10)].map(|(below, reach)| {
        let y = level + height - below;
        IBox::new([x - reach, x + reach + 1], [y, y + 1], [z, z + 1])
    });
    for part in std::iter::once(mast).chain(bars) {
        parts.add(Material::Metal, part, 0);
        parts.aerials.push(part);
    }
}

#[cfg(test)]
mod tests {
    use crate::building::Building;
    use crate::solids::Material;
    use crate::spec::{Kind, Spec};

    /// What is drawn again far away is the metal on the roof, and most types have some.
    #[test]
    fn aerials_are_metal_solids() {
        let mut with_aerials = 0;
        for kind in Kind::ALL {
            let building = Building::generate(Spec::usual(kind, 17));
            for part in &building.aerials {
                let solid = building.solids.iter().find(|s| s.bounds == *part);
                assert_eq!(solid.map(|s| s.material), Some(Material::Metal), "{kind:?}");
            }
            with_aerials += usize::from(!building.aerials.is_empty());
        }

        assert!(with_aerials > Kind::ALL.len() / 2, "{with_aerials}");
    }
}
