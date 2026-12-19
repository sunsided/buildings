//! What sticks out of the facade to stand on: balconies, loggias and galleries.

use glam::IVec3;

use crate::building::Parts;
use crate::catalog::Balcony;
use crate::noise;
use crate::plan::{Front, INNER};
use crate::solids::{Material, add_ons};
use crate::spec::Wear;
use crate::units::IBox;

/// Height of balcony fronts, in units.
pub(super) const PARAPET: i32 = 16;
/// Height of the panes tenants put on top of them, in units.
const PANES: i32 = 20;
/// Thickness of the walls beside a loggia and of the parapet of a gallery, in units.
pub(crate) const SIDE: i32 = 2;

/// The balcony of the room behind `x` at `storey`.
pub(super) fn add(parts: &mut Parts, far: bool, x: [i32; 2], storey: i32, seed: u32) {
    let floor = parts.floor(storey);
    let depth = parts.design.balcony_depth;
    let slab = parts.outside_of(storey, far, x, [floor - 2, floor], [0, depth]);
    parts.add(Material::Concrete, slab, seed);

    let is_glazed =
        parts.spec.wear != Wear::New && noise::chance(noise::mix(seed, 7), parts.design.glazed);
    let material = if is_glazed || noise::chance(noise::mix(seed, 3), 0.6) {
        Material::BalconySheet
    } else {
        Material::Bars
    };
    match parts.design.balcony {
        Balcony::Open | Balcony::Shared(_) => {
            add_open(parts, (far, x, storey), (material, is_glazed), seed);
        }
        Balcony::Loggia => add_loggia(parts, (far, x, storey), (material, is_glazed), seed),
    }
}

/// The stretch of a balcony in front of the room at `front`, with a front of `material`. It goes on
/// before the next room of the same flat if that has a balcony, too; elsewhere it ends at a wall. Tenants
/// with cages have closed it up to the next one.
pub(super) fn add_shared(
    parts: &mut Parts,
    front: &Front,
    (section, storey): (i32, i32),
    material: Material,
) {
    let depth = parts.design.balcony_depth;
    let start = parts.section_start(section);
    let [floor, next] = [0, 1].map(|s| parts.floor(storey + s));
    let mut x = [start + front.run[0] - INNER, start + front.run[1]];
    let slab = parts.outside_of(storey, front.far, x, [floor - 2, floor], [0, depth]);
    parts.add(Material::Concrete, slab, 0);

    let flat = |front: &Front| parts.design.section.room(front.key).0;
    let has_balcony = |front: &Front| parts.design.section.balconies.contains(front.key);
    let fronts = &parts.layout(section, storey).fronts;
    let beside = |end: i32, start: i32| {
        let mut same_side = fronts.iter().filter(|f| f.far == front.far);
        same_side.find(|f| f.run[1] == end || f.run[0] == start)
    };
    let before = beside(front.run[0] - INNER, i32::MIN).filter(|f| has_balcony(f));
    let ends_here = beside(i32::MIN, front.run[1] + INNER).is_some_and(|f| !has_balcony(f));
    let mut partitions = Vec::new();
    if before.is_none_or(|f| flat(f) != flat(front)) {
        partitions.push([x[0], x[0] + INNER]);
        x[0] += INNER;
    }
    if ends_here || x[1] == parts.length() {
        partitions.push([x[1] - INNER, x[1]]);
        x[1] -= INNER;
    }

    for x in partitions {
        let wall = parts.outside_of(storey, front.far, x, [floor, next - 2], [0, depth]);
        parts.add(Material::Concrete, wall, 0);
    }
    let railing = parts.outside_of(
        storey,
        front.far,
        x,
        [floor, floor + PARAPET],
        [depth - 1, depth],
    );
    parts.add(material, railing, 0);

    if add_ons::has_cages(parts, front, (section, storey)) {
        let top = next - 2;
        let bars = parts.outside_of(
            storey,
            front.far,
            x,
            [floor + PARAPET, top],
            [depth - 1, depth],
        );
        parts.add(Material::Bars, bars, 0);
        // There is no balcony above the last one.
        if storey + 1 == parts.design.storeys {
            let cover = parts.outside_of(storey, front.far, x, [top - 1, top], [0, depth - 1]);
            parts.add(Material::Bars, cover, 0);
        }
    }
}

/// Front and sides of a balcony that hangs free, and the box tenants made of it if it is glazed.
fn add_open(
    parts: &mut Parts,
    (far, x, storey): (bool, [i32; 2], i32),
    (material, is_glazed): (Material, bool),
    seed: u32,
) {
    let floor = parts.floor(storey);
    let depth = parts.design.balcony_depth;
    let y = [floor, floor + PARAPET];
    let front = parts.outside_of(storey, far, x, y, [depth - 1, depth]);
    parts.add(material, front, seed);
    for side in [[x[0], x[0] + 1], [x[1] - 1, x[1]]] {
        let bounds = parts.outside_of(storey, far, side, y, [0, depth - 1]);
        parts.add(material, bounds, seed);
    }

    if !is_glazed {
        return;
    }

    let y = [y[1], y[1] + PANES];
    for side in [[x[0], x[0] + 1], [x[1] - 1, x[1]]] {
        let bounds = parts.outside_of(storey, far, side, y, [0, depth - 1]);
        parts.add(material, bounds, seed);
    }
    let panes = parts.outside_of(storey, far, x, y, [depth - 1, depth]);
    parts.add(Material::Window, panes, seed);
    let cover = parts.outside_of(storey, far, x, [y[1], y[1] + 1], [0, depth]);
    parts.add(Material::Metal, cover, seed);
}

/// Front, side walls and, on the last storey, the cover of a loggia.
fn add_loggia(
    parts: &mut Parts,
    (far, x, storey): (bool, [i32; 2], i32),
    (material, is_glazed): (Material, bool),
    seed: u32,
) {
    let depth = parts.design.balcony_depth;
    let [floor, next] = [0, 1].map(|s| parts.floor(storey + s));
    let foot = if storey == 0 { 0 } else { floor };
    for side in [[x[0], x[0] + SIDE], [x[1] - SIDE, x[1]]] {
        let wall = parts.outside_of(storey, far, side, [foot, next - 2], [0, depth]);
        parts.add(Material::Concrete, wall, 0);
    }
    if storey + 1 == parts.design.storeys {
        let cover = parts.outside_of(storey, far, x, [next - 2, next], [0, depth]);
        parts.add(Material::Concrete, cover, 0);
    }

    let between = [x[0] + SIDE, x[1] - SIDE];
    let front = [depth - 1, depth];
    let parapet = parts.outside_of(storey, far, between, [floor, floor + PARAPET], front);
    parts.add(material, parapet, seed);
    if is_glazed {
        let panes = parts.outside_of(storey, far, between, [floor + PARAPET, next - 2], front);
        parts.add(Material::Window, panes, seed);
    }
}

/// The open galleries of all storeys along the entrance side, `depth` deep. The lowest is a step
/// above the street, the last has a cover. They can go on around the ends.
pub(super) fn add_galleries(parts: &mut Parts, depth: i32) {
    let [before, after] = parts.design.gallery_beyond;
    let x = [-before, parts.length() + after];
    let storeys = parts.design.storeys;
    add_floor(parts, x, [0, parts.floor(0)], depth);
    for storey in 1..=storeys {
        let floor = parts.floor(storey);
        add_floor(parts, x, [floor - 2, floor], depth);
        if storey < storeys {
            add_parapet(parts, x, floor, depth);
        }
    }
    if parts.design.gallery_ends != [false; 2] {
        return;
    }

    for section in 0..=parts.spec.sections {
        let edge = match section {
            0 => x[0],
            last if last == parts.spec.sections => x[1],
            _ => parts.section_start(section),
        };
        let post = edge.clamp(x[0] + SIDE, x[1] - SIDE);
        for storey in 0..storeys {
            let y = [parts.floor(storey), parts.floor(storey + 1) - 2];
            let post = IBox::new([post - SIDE, post + SIDE], y, [-depth, 4 - depth]);
            parts.add(Material::Concrete, post, 0);
        }
    }
}

/// The floor of a gallery from `x[0]` to `x[1]` over the heights `y`, and of what leads around the ends.
fn add_floor(parts: &mut Parts, x: [i32; 2], y: [i32; 2], depth: i32) {
    let [first, last] = parts.design.gallery_backs();
    for (x, z) in [
        (x, [-depth, 0]),
        ([x[0], 0], [0, first]),
        ([parts.length(), x[1]], [0, last]),
    ] {
        parts.add(Material::Concrete, IBox::new(x, y, z), 0);
    }
}

/// The closed sides of a gallery from `x[0]` to `x[1]` at `floor`: its front, its ends, and its back where it
/// goes on beyond the house. None goes where the wall of another block closes it.
fn add_parapet(parts: &mut Parts, x: [i32; 2], floor: i32, depth: i32) {
    let y = [floor, floor + PARAPET + 2];
    let length = parts.length();
    let [first, last] = parts.design.gallery_backs();
    let sides = [
        (x, [-depth, SIDE - depth], IVec3::NEG_Z),
        ([x[0], x[0] + SIDE], [SIDE - depth, first], IVec3::NEG_X),
        ([x[1] - SIDE, x[1]], [SIDE - depth, last], IVec3::X),
        ([x[0] + SIDE, 0], [first - SIDE, first], IVec3::Z),
        ([length, x[1] - SIDE], [last - SIDE, last], IVec3::Z),
    ];
    for (x, z, out) in sides {
        if x[0] >= x[1] {
            continue;
        }

        // A lower house closes nothing.
        let before = IBox::new(x, [y[1], y[1] + 1], z);
        let before = IBox {
            min: before.min + out * SIDE,
            max: before.max + out * SIDE,
        };
        for open in parts.clear(before) {
            let min = (open.min - out * SIDE).with_y(y[0]);
            let max = (open.max - out * SIDE).with_y(y[1]);
            parts.add(Material::Concrete, IBox { min, max }, 0);
        }
    }
}
