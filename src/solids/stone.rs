//! The dress of East Berlin's palaces for workers: a base of stone two storeys high, stone along
//! the corners, and small balconies with balusters.

use super::facade::cut;
use crate::building::Parts;
use crate::solids::Material;
use crate::units::Rect;

/// Width of the stone along the corners, in units.
const CORNER: i32 = 22;
/// Height of a balustrade, in units.
pub(super) const BALUSTRADE: i32 = 15;
/// Balconies are on every so many storeys.
const BALCONIES: i32 = 3;

/// A wall: whether it is at an end of the building, and whether it is the far one of both.
type Wall = (bool, bool);

/// Dress all four walls.
pub(super) fn build(parts: &mut Parts) {
    for wall in [(false, false), (false, true), (true, false), (true, true)] {
        let length = if wall.0 {
            parts.depth()
        } else {
            parts.length()
        };
        add_base(parts, wall, length);
        add_corners(parts, wall, length);
        for storey in (1..parts.design.storeys).filter(|storey| storey % BALCONIES == 0) {
            add_balcony(parts, wall, length / 2, storey);
        }
    }

    add_portal(parts);
}

/// The stone in front of the lowest two storeys, and the ledge on it.
fn add_base(parts: &mut Parts, wall: Wall, length: i32) {
    /// How far the stone lies before the wall.
    const OUT: i32 = 2;
    let top = parts.floor(2) - 4;
    // The facades reach around the corners.
    let beyond = |out: i32| if wall.0 { 0 } else { out };
    let stone = Rect {
        min: [-beyond(OUT), 0],
        max: [length + beyond(OUT), top - 4],
    };
    let holes: Vec<Rect> = cut(parts, wall).collect();
    for piece in stone.without(&holes) {
        let [along, y] = [0, 1].map(|axis| [piece.min[axis], piece.max[axis]]);
        let bounds = parts.against(wall, along, y, [0, OUT]);
        parts.add(Material::Stone, bounds, 0);
    }

    let along = [-beyond(OUT + 2), length + beyond(OUT + 2)];
    let ledge = parts.against(wall, along, [top - 4, top], [0, OUT + 2]);
    parts.add(Material::Moulding, ledge, 0);
}

/// Stone along both corners above the base.
fn add_corners(parts: &mut Parts, wall: Wall, length: i32) {
    let y = [parts.floor(2) - 4, parts.floor(parts.design.storeys) - 6];
    let around = i32::from(!wall.0);
    for along in [[-around, CORNER], [length - CORNER, length + around]] {
        let bounds = parts.against(wall, along, y, [0, 1]);
        parts.add(Material::Stone, bounds, 0);
    }
}

/// A shallow balcony in front of the window around `middle`.
fn add_balcony(parts: &mut Parts, wall: Wall, middle: i32, storey: i32) {
    /// How far it sticks out.
    const DEPTH: i32 = 12;
    let floor = parts.floor(storey);
    let along = [middle - 22, middle + 22];
    let slab = parts.against(wall, along, [floor - 3, floor], [0, DEPTH]);
    parts.add(Material::Moulding, slab, 0);
    for bracket in [[along[0] + 3, along[0] + 7], [along[1] - 7, along[1] - 3]] {
        let bounds = parts.against(wall, bracket, [floor - 9, floor - 3], [0, DEPTH - 4]);
        parts.add(Material::Moulding, bounds, 0);
    }

    add_balustrade(parts, wall, along, floor, [DEPTH - 2, DEPTH]);
    for side in [[along[0], along[0] + 2], [along[1] - 2, along[1]]] {
        let rail = [floor, floor + BALUSTRADE];
        let bounds = parts.against(wall, side, rail, [0, DEPTH - 2]);
        parts.add(Material::Moulding, bounds, 0);
    }
}

/// A row of balusters under a rail along a wall, on the level `floor` and `out` units before it.
pub(super) fn add_balustrade(
    parts: &mut Parts,
    wall: Wall,
    along: [i32; 2],
    floor: i32,
    out: [i32; 2],
) {
    let rail = floor + BALUSTRADE;
    let top = parts.against(wall, along, [rail - 3, rail], out);
    parts.add(Material::Moulding, top, 0);
    for start in (along[0]..along[1] - 1).step_by(5) {
        let post = parts.against(wall, [start, start + 2], [floor, rail - 3], out);
        parts.add(Material::Moulding, post, 0);
    }
}

/// Two pillars and a lintel around the street door.
fn add_portal(parts: &mut Parts) {
    /// Distance of the pillars' outer sides from the middle, and their width.
    const PILLAR: [i32; 2] = [32, 8];
    /// Height of the pillars.
    const HIGH: i32 = 56;
    let [[from, to], _] = parts.stairwell();
    let middle = i32::midpoint(from, to);
    let [reach, width] = PILLAR;
    for x in [
        [middle - reach, middle - reach + width],
        [middle + reach - width, middle + reach],
    ] {
        let pillar = parts.outside(false, x, [0, HIGH], [2, 10]);
        parts.add(Material::Moulding, pillar, 0);
    }

    for (y, out, more) in [([HIGH, HIGH + 6], 11, 1), ([HIGH + 6, HIGH + 9], 14, 4)] {
        let x = [middle - reach - more, middle + reach + more];
        let lintel = parts.outside(false, x, y, [2, out]);
        parts.add(Material::Moulding, lintel, 0);
    }
}
