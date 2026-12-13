//! Outer walls with their openings, balconies, and what hangs on them.

use crate::building::{Opening, OpeningKind, Parts};
use crate::noise;
use crate::plan::{DOOR_HEIGHT, Front, OUTER, RoomKind};
use crate::solids::{Material, stairs};
use crate::units::{IBox, Rect};

/// How deep panes sit behind the facade, in units.
const RECESS: i32 = 2;
/// Height of balcony fronts, in units.
const PARAPET: i32 = 16;
/// Width of a balcony door, in units.
const BALCONY_DOOR: i32 = 12;
/// Clear width of the street door, in units.
const STREET_DOOR: i32 = 18;

/// Build all outer walls, with everything that belongs to the facades.
pub fn build(parts: &mut Parts) {
    for section in 0..parts.spec.sections {
        add_stair_openings(parts, section);
        for front in parts.layout.fronts.clone() {
            for storey in 0..parts.design.storeys {
                add_room_openings(parts, &front, section, storey);
            }
        }
    }

    for section in 0..parts.spec.sections {
        add_walls(parts, section);
        add_entrance(parts, section);
    }

    add_gables(parts);
    for opening in parts.openings.clone() {
        add_filling(parts, &opening);
    }
}

/// The street door of a section and its stairwell windows, one per half landing.
fn add_stair_openings(parts: &mut Parts, section: i32) {
    let start = parts.section_start(section);
    let [from, to] = parts.stairwell();
    let middle = start + i32::midpoint(from, to);
    let centred = |width: i32| [middle - width / 2, middle + width / 2];

    parts.openings.push(Opening {
        kind: OpeningKind::StreetDoor,
        far: false,
        x: centred(STREET_DOOR),
        y: [0, DOOR_HEIGHT],
        seed: parts.seed(1, section, 0),
    });
    for storey in 0..parts.design.storeys - 1 {
        let landing = parts.floor(storey) + stairs::half(&parts.design);
        parts.openings.push(Opening {
            kind: OpeningKind::StairWindow,
            far: false,
            x: centred(24),
            y: [landing + parts.design.sill, landing + parts.design.head],
            seed: parts.seed(2, section, storey),
        });
    }
}

/// The openings of one room on one facade, with its balcony if it has one.
fn add_room_openings(parts: &mut Parts, front: &Front, section: i32, storey: i32) {
    let (_, kind) = parts.design.section.room(front.key);
    if kind == RoomKind::Stair {
        return;
    }

    let start = parts.section_start(section);
    let run = front.run.map(|x| start + x);
    let has_balcony =
        parts.design.section.balconies.contains(front.key) && storey >= parts.design.balconies_from;
    let seed = parts.seed(u32::from(front.key), section, storey);
    let door = if has_balcony { BALCONY_DOOR } else { 0 };
    let width = window_width(kind).min(run[1] - run[0] - 6 - door);
    let x0 = run[0] + (run[1] - run[0] - width - door) / 4 * 2;
    // Mirrored flats have mirrored balconies.
    let door_first = front.key.is_lowercase();
    let window = if door_first { x0 + door } else { x0 };
    let floor = parts.floor(storey);

    parts.openings.push(Opening {
        kind: OpeningKind::Window,
        far: front.far,
        x: [window, window + width],
        y: [floor + parts.design.sill, floor + parts.design.head],
        seed,
    });
    if has_balcony {
        let x = if door_first { x0 } else { x0 + width };
        parts.openings.push(Opening {
            kind: OpeningKind::BalconyDoor,
            far: front.far,
            x: [x, x + door],
            y: [floor + 2, floor + parts.design.head],
            seed,
        });
        add_balcony(
            parts,
            front.far,
            [x0 - 4, x0 + width + door + 4],
            floor,
            seed,
        );
    }
}

/// The preferred width of a room's window.
const fn window_width(kind: RoomKind) -> i32 {
    match kind {
        RoomKind::Living => 28,
        RoomKind::Bedroom => 24,
        _ => 18,
    }
}

/// A balcony slab with its front and sides, level with `floor`.
fn add_balcony(parts: &mut Parts, far: bool, x: [i32; 2], floor: i32, seed: u32) {
    let depth = parts.design.balcony_depth;
    let slab = parts.outside(far, x, [floor - 2, floor], [0, depth]);
    parts.add(Material::Concrete, slab, seed);

    let material = if noise::chance(noise::mix(seed, 3), 0.6) {
        Material::BalconySheet
    } else {
        Material::Bars
    };
    let y = [floor, floor + PARAPET];
    let front = parts.outside(far, x, y, [depth - 1, depth]);
    parts.add(material, front, seed);
    for side in [[x[0], x[0] + 1], [x[1] - 1, x[1]]] {
        let bounds = parts.outside(far, side, y, [0, depth - 1]);
        parts.add(material, bounds, seed);
    }
}

/// Both facades of a section: plinth and wall, with the openings cut out.
fn add_walls(parts: &mut Parts, section: i32) {
    let x = [
        parts.section_start(section),
        parts.section_start(section + 1),
    ];
    let base = parts.design.plinth - 2;
    let top = parts.floor(parts.design.storeys);
    for far in [false, true] {
        let cut = parts.openings.iter().filter(|o| o.far == far);
        let holes: Vec<Rect> = cut
            .map(|o| Rect {
                min: [o.x[0], o.y[0]],
                max: [o.x[1], o.y[1]],
            })
            .collect();
        for (material, y) in [
            (Material::Plinth, [0, base]),
            (Material::Facade, [base, top]),
        ] {
            let wall = Rect {
                min: [x[0], y[0]],
                max: [x[1], y[1]],
            };
            for piece in wall.without(&holes) {
                let [x, y] = [0, 1].map(|axis| [piece.min[axis], piece.max[axis]]);
                let bounds = parts.outside(far, x, y, [-OUTER, 0]);
                parts.add(material, bounds, 0);
            }
        }
    }
}

/// The blank walls at both ends.
fn add_gables(parts: &mut Parts) {
    let base = parts.design.plinth - 2;
    let top = parts.floor(parts.design.storeys);
    let z = [OUTER, parts.depth() - OUTER];
    for x in [[0, OUTER], [parts.length() - OUTER, parts.length()]] {
        parts.add(Material::Plinth, IBox::new(x, [0, base], z), 0);
        parts.add(Material::Facade, IBox::new(x, [base, top], z), 0);
    }
}

/// The canopy over a street door, and the bench next to it.
fn add_entrance(parts: &mut Parts, section: i32) {
    let [from, to] = parts.stairwell();
    let middle = parts.section_start(section) + i32::midpoint(from, to);
    let seed = parts.seed(4, section, 0);
    let canopy = [middle - 18, middle + 18];
    parts.add(
        Material::Concrete,
        IBox::new(canopy, [36, 38], [-20, 0]),
        seed,
    );

    let side = if noise::chance(seed, 0.5) { 1 } else { -1 };
    let centre = middle + side * 40;
    let seat = [centre - 14, centre + 14];
    parts.add(Material::Wood, IBox::new(seat, [6, 8], [-14, -8]), seed);
    for x in [[seat[0] + 2, seat[0] + 4], [seat[1] - 4, seat[1] - 2]] {
        parts.add(Material::Concrete, IBox::new(x, [0, 6], [-14, -8]), seed);
    }
}

/// The pane or door leaf in an opening, and the sheet metal below a window.
fn add_filling(parts: &mut Parts, opening: &Opening) {
    let &Opening {
        kind,
        far,
        x,
        y,
        seed,
    } = opening;
    let material = match kind {
        OpeningKind::Window | OpeningKind::StairWindow => Material::Window,
        OpeningKind::BalconyDoor => Material::BalconyDoor,
        OpeningKind::StreetDoor => Material::StreetDoor,
    };
    let pane = parts.outside(far, x, y, [-RECESS - 1, -RECESS]);
    parts.add(material, pane, seed);

    if material == Material::Window {
        let ledge = parts.outside(far, [x[0], x[1]], [y[0] - 1, y[0]], [0, 1]);
        parts.add(Material::Metal, ledge, seed);
    }
}
