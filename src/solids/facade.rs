//! Outer walls with their openings, balconies, and what hangs on them.

use crate::building::{Door, Opening, OpeningKind, Parts};
use crate::catalog::{Balcony, Cladding, Design};
use crate::noise;
use crate::plan::{DOOR_HEIGHT, DOOR_WIDTH, Front, INNER, OUTER, RoomKind};
use crate::solids::{Material, add_ons, balcony, bay, porch, stairs, stone, trim};
use crate::units::{IBox, Rect};

/// How deep panes sit behind the facade, in units.
const RECESS: i32 = 2;
/// Width of a balcony door, in units.
const BALCONY_DOOR: i32 = 12;
/// Clear width of the street door, in units.
const STREET_DOOR: i32 = 18;
/// Width of the windows in the walls at the ends, in units.
const SIDE_WINDOW: i32 = 20;

/// Build all outer walls, with everything that belongs to the facades.
pub fn build(parts: &mut Parts) {
    for section in 0..parts.spec.sections {
        add_stair_openings(parts, section);
        add_lift_doors(parts, section);
        add_rooms_openings(parts, section);
    }

    if !parts.is_closed() {
        add_end_openings(parts);
    }

    for section in 0..parts.spec.sections {
        add_walls(parts, section);
        if parts.design.stair_bay > 0 {
            bay::build(parts, section);
        }
        add_entrance(parts, section);
    }

    if !parts.is_closed() {
        add_gables(parts);
    }
    if let Some(depth) = parts.design.gallery.filter(|depth| *depth > 0) {
        balcony::add_galleries(parts, depth);
    }
    if parts.design.mouldings {
        trim::build(parts);
    }
    if parts.design.cladding == Cladding::Ceramic {
        stone::build(parts);
    }
    for opening in parts.openings.clone() {
        add_filling(parts, &opening);
    }
}

/// The openings of all rooms of a section in both facades: those of the storeys that have the layout of
/// the section, then those of the ground floor if it has its own, then those of the levels.
fn add_rooms_openings(parts: &mut Parts, section: i32) {
    let own_ground = parts.design.has_own_ground(section);
    let levels = parts.design.first_level();
    for front in parts.layouts[0].fronts.clone() {
        for storey in i32::from(own_ground)..levels {
            add_room_openings(parts, &front, section, storey);
        }
    }

    if own_ground {
        for front in parts.layout(section, 0).fronts.clone() {
            add_room_openings(parts, &front, section, 0);
        }
    }
    for storey in levels..parts.design.storeys {
        for front in parts.layout(section, storey).fronts.clone() {
            add_room_openings(parts, &front, section, storey);
        }
    }
}

/// The street door of a section and its stairwell windows, one per half landing, or behind a
/// gallery one door per storey.
fn add_stair_openings(parts: &mut Parts, section: i32) {
    if !parts.design.has_stairs() {
        return;
    }

    let has_gallery = parts.design.gallery.is_some();
    let street = if has_gallery {
        parts.design.plinth
    } else {
        parts.design.porch
    };
    let door = [street, street + DOOR_HEIGHT];
    add_stair_opening(parts, OpeningKind::StreetDoor, section, 0, door);
    if has_gallery {
        for storey in 1..parts.design.storeys {
            let floor = parts.floor(storey);
            let door = [floor, floor + DOOR_HEIGHT];
            add_stair_opening(parts, OpeningKind::GalleryDoor, section, storey, door);
        }

        return;
    }

    let [_, depth] = parts.stairwell();
    if depth[0] > 0 {
        return;
    }

    for storey in 0..parts.design.storeys - 1 {
        let landing = parts.floor(storey) + stairs::half(&parts.design);
        let window = [landing + parts.design.sill, landing + parts.design.head];
        add_stair_opening(parts, OpeningKind::StairWindow, section, storey, window);
    }
}

/// An opening between the heights `y` in the middle of a stairwell.
fn add_stair_opening(parts: &mut Parts, kind: OpeningKind, section: i32, storey: i32, y: [i32; 2]) {
    let [[from, to], _] = parts.stairwell();
    let middle = parts.section_start(section) + i32::midpoint(from, to);
    let (width, key) = match kind {
        OpeningKind::StairWindow => (24, 2),
        _ => (STREET_DOOR, 1),
    };
    let x = [middle - width / 2, middle + width / 2];
    if parts.free((false, false), x, storey).is_none() {
        return;
    }

    parts.openings.push(Opening {
        kind,
        end: false,
        far: false,
        x,
        y,
        out: parts.design.stair_bay,
        seed: parts.seed(key, section, storey),
    });
}

/// The door of a flat, a shared room or a lift to the gallery, in the middle of the part `run` of the facade.
fn add_gallery_door(
    parts: &mut Parts,
    (front, run): (&Front, [i32; 2]),
    section: i32,
    storey: i32,
) {
    let floor = parts.floor(storey);
    let left = i32::midpoint(run[0], run[1]) - DOOR_WIDTH / 2;
    let x = [left, left + DOOR_WIDTH];
    let y = [floor, floor + DOOR_HEIGHT];
    let hall = parts.room(front.key, section, storey);

    parts.openings.push(Opening {
        kind: OpeningKind::GalleryDoor,
        end: false,
        far: false,
        x,
        y,
        out: 0,
        seed: parts.seed(u32::from(front.key), section, storey),
    });
    parts.doors.push(Door {
        rooms: [None, Some(hall)],
        bounds: IBox::new(x, y, [0, OUTER]),
    });
    // Those of lifts slide into the wall.
    if parts.design.section.room(front.key).1 == RoomKind::Lift {
        return;
    }

    let leaf = IBox::new(
        [x[0], x[0] + 1],
        [y[0], y[1] - 1],
        [OUTER, OUTER + DOOR_WIDTH - 2],
    );
    let is_flat = parts.design.section.room(front.key).0 > 0;
    parts.add(Material::Leaf, leaf, u32::from(is_flat));
}

/// The doors of lifts to the gallery, of those that have none to the landing of the stairs.
fn add_lift_doors(parts: &mut Parts, section: i32) {
    if parts.design.gallery.is_none() {
        return;
    }

    let start = parts.section_start(section);
    for storey in 0..parts.design.storeys {
        let layout = parts.layout(section, storey);
        let has_door = |key| {
            let mut doors = layout.partitions.iter().filter(|wall| wall.door.is_some());
            doors.any(|wall| wall.sides.contains(&Some(key)))
        };
        let lifts = layout.fronts.iter().filter(|front| {
            let (_, kind) = parts.design.section.room(front.key);
            kind == RoomKind::Lift && !front.far && !has_door(front.key)
        });
        for front in lifts.copied().collect::<Vec<_>>() {
            let run = front.run.map(|x| start + x);
            add_gallery_door(parts, (&front, run), section, storey);
        }
    }
}

/// Splits the facade `run` of a room other than a hall into the space for its door to the gallery and
/// the rest. The door comes last, in mirrored flats first.
const fn beside_window([from, to]: [i32; 2], is_mirrored: bool) -> ([i32; 2], [i32; 2]) {
    /// Width of a door with the wall on both sides of it, in units.
    const SPACE: i32 = DOOR_WIDTH + 4;
    if is_mirrored {
        ([from, from + SPACE], [from + SPACE, to])
    } else {
        ([to - SPACE, to], [from, to - SPACE])
    }
}

/// The part of the facade where a room has its balcony. If those start on a ground floor where the room
/// is narrower, as the way to the stairs takes some of it, all keep to that: they stand above each other.
fn above_ground(parts: &Parts, front: &Front, section: i32) -> [i32; 2] {
    let fronts = &parts.layout(section, 0).fronts;
    let below = fronts
        .iter()
        .find(|f| f.key == front.key && f.far == front.far);

    match below {
        Some(f) if parts.design.balconies_from == 0 => {
            [f.run[0].max(front.run[0]), f.run[1].min(front.run[1])]
        }
        _ => front.run,
    }
}

/// The part of `front` that no other block of the house stands before at `storey`, if there is one.
fn free_part(parts: &Parts, front: &Front, section: i32, storey: i32) -> Option<Front> {
    let start = parts.section_start(section);
    let whole = front.run.map(|x| start + x);
    let free = parts.free((false, front.far), whole, storey)?;

    Some(Front {
        run: free.map(|x| x - start),
        ..*front
    })
}

/// Whether the room drawn as `key` has a balcony at `storey`, wherever it has a window but not a gallery.
fn has_balcony(design: &Design, key: char, storey: i32) -> bool {
    design.section.balconies.contains(key) && storey >= design.balconies_from
}

/// The openings of one room on one facade, with its balcony if it has one. Where the storey steps back,
/// those rooms that would have a balcony have a door to the terrace instead.
fn add_room_openings(parts: &mut Parts, front: &Front, section: i32, storey: i32) {
    let (_, kind) = parts.design.section.room(front.key);
    let free = free_part(parts, front, section, storey);
    let Some(front) = &free.filter(|_| kind.is_lit()) else {
        return;
    };
    let start = parts.section_start(section);
    let is_gallery = parts.design.gallery.is_some() && !front.far;
    let has_terrace = parts.design.has_terrace(storey, front.far)
        && parts.design.section.balconies.contains(front.key);
    let has_balcony = !is_gallery && !has_terrace && has_balcony(&parts.design, front.key, storey);
    let out = -parts.design.insets(storey)[usize::from(front.far)];
    let mut run = front.run;
    if has_balcony {
        run = above_ground(parts, front, section);
    }
    run = run.map(|x| start + x);
    let is_entered = parts.design.section.is_entered(front.key);
    if is_gallery && is_entered {
        if kind == RoomKind::Hall {
            add_gallery_door(parts, (front, run), section, storey);
            return;
        }

        let (door, rest) = beside_window(run, front.key.is_lowercase());
        add_gallery_door(parts, (front, door), section, storey);
        run = rest;
    }

    let seed = parts.seed(u32::from(front.key), section, storey);
    let door = door_width(has_terrace, has_balcony);
    let width = window_width(kind).min(run[1] - run[0] - 6 - door);
    let x0 = run[0] + (run[1] - run[0] - width - door) / 4 * 2;
    // Mirrored flats have mirrored balconies.
    let door_first = front.key.is_lowercase();
    let window = if door_first { x0 + door } else { x0 };
    let floor = parts.floor(storey);

    parts.openings.push(Opening {
        kind: OpeningKind::Window,
        end: false,
        far: front.far,
        x: [window, window + width],
        y: [floor + parts.design.sill, floor + parts.design.head],
        out,
        seed,
    });
    if has_terrace {
        let x = if door_first { x0 } else { x0 + width };
        add_terrace_door(parts, front, (section, storey), [x, x + door]);
    } else if has_balcony {
        let x = if door_first { x0 } else { x0 + width };
        let reach = [x0 - 4, x0 + width + door + 4];
        add_balcony(
            parts,
            front,
            (section, storey),
            ([x, x + door], reach),
            seed,
        );
    } else if !is_gallery && !parts.design.has_terrace(storey, front.far) {
        let window = [window, window + width];
        add_ons::add(parts, front, (section, storey), (window, seed));
    }
}

/// The width of the door beside a window, to a terrace or a balcony; 0 if there is none.
const fn door_width(has_terrace: bool, has_balcony: bool) -> i32 {
    if has_terrace {
        DOOR_WIDTH
    } else if has_balcony {
        BALCONY_DOOR
    } else {
        0
    }
}

/// The door at `x` from the room at `front` to its balcony, and the balcony, which reaches over `reach`.
fn add_balcony(
    parts: &mut Parts,
    front: &Front,
    (section, storey): (i32, i32),
    (x, reach): ([i32; 2], [i32; 2]),
    seed: u32,
) {
    let floor = parts.floor(storey);
    parts.openings.push(Opening {
        kind: OpeningKind::BalconyDoor,
        end: false,
        far: front.far,
        x,
        y: [floor + 2, floor + parts.design.head],
        out: -parts.design.insets(storey)[usize::from(front.far)],
        seed,
    });
    if let Balcony::Shared(material) = parts.design.balcony {
        balcony::add_shared(parts, front, (section, storey), material);
        return;
    }

    balcony::add(parts, front.far, reach, storey, seed);
}

/// The door at `x` from the room at `front` to the terrace before it, standing open inside.
fn add_terrace_door(parts: &mut Parts, front: &Front, (section, storey): (i32, i32), x: [i32; 2]) {
    let floor = parts.floor(storey);
    let y = [floor, floor + DOOR_HEIGHT];
    let out = -parts.design.insets(storey)[usize::from(front.far)];
    parts.openings.push(Opening {
        kind: OpeningKind::GalleryDoor,
        end: false,
        far: front.far,
        x,
        y,
        out,
        seed: parts.seed(u32::from(front.key), section, storey),
    });

    let room = parts.room(front.key, section, storey);
    let wall = parts.outside(front.far, x, y, [out - OUTER, out]);
    parts.doors.push(Door {
        rooms: [None, Some(room)],
        bounds: wall,
    });
    let leaf = [out - OUTER - DOOR_WIDTH + 2, out - OUTER];
    let leaf = parts.outside(front.far, [x[0], x[0] + 1], [y[0], y[1] - 1], leaf);
    parts.add(Material::Leaf, leaf, 0);
}

/// The windows in the walls at both ends of the building: those of corridors, and of rooms where the
/// design has them.
fn add_end_openings(parts: &mut Parts) {
    let last = parts.spec.sections - 1;
    for storey in 0..parts.design.storeys {
        for front in parts.layout(0, storey).ends.clone() {
            let section = if front.far { last } else { 0 };
            let (_, kind) = parts.design.section.room(front.key);
            let has_window = parts.design.end_windows && kind.is_lit();
            if !has_window && kind != RoomKind::Corridor {
                continue;
            }
            let Some(run) = parts.free((true, front.far), front.run, storey) else {
                continue;
            };

            let floor = parts.floor(storey);
            parts.openings.push(Opening {
                kind: OpeningKind::Window,
                end: true,
                far: front.far,
                x: centred(run, SIDE_WINDOW),
                y: [floor + parts.design.sill, floor + parts.design.head],
                out: 0,
                seed: noise::mix(parts.seed(u32::from(front.key), section, storey), 9),
            });
        }
    }
}

/// `width` units in the middle of `run`.
const fn centred(run: [i32; 2], width: i32) -> [i32; 2] {
    let start = run[0] + (run[1] - run[0] - width) / 4 * 2;

    [start, start + width]
}

/// The preferred width of a room's window.
const fn window_width(kind: RoomKind) -> i32 {
    match kind {
        RoomKind::Living => 28,
        RoomKind::Bedroom => 24,
        _ => 18,
    }
}

/// Both facades of a section: plinth and wall, with the openings cut out. Where storeys step back, each
/// step has a wall of its own, and that below goes on as the parapet of the terrace.
fn add_walls(parts: &mut Parts, section: i32) {
    let x = [
        parts.section_start(section),
        parts.section_start(section + 1),
    ];
    let steps = parts.design.steps();
    for far in [false, true] {
        let side = usize::from(far);
        for (i, &(from, insets)) in steps.iter().enumerate() {
            let inset = insets[side];
            let mut holes = holes(parts, far, x, inset);
            holes.extend(bay::hole(parts, section).filter(|_| !far && inset == 0));
            let top = match steps.get(i + 1) {
                Some(&(next, above)) if above[side] > inset => parts.floor(next) + balcony::PARAPET,
                Some(&(next, _)) => parts.floor(next) - INNER,
                None => wall_top(parts),
            };
            for (material, y) in bands(parts, from, top) {
                let wall = Rect {
                    min: [x[0], y[0]],
                    max: [x[1], y[1]],
                };
                for piece in wall.without(&holes) {
                    let [x, y] = [0, 1].map(|axis| [piece.min[axis], piece.max[axis]]);
                    let bounds = parts.outside(far, x, y, [-OUTER - inset, -inset]);
                    parts.add(material, bounds, 0);
                }
            }
        }
    }
}

/// What an outer wall is made of between the heights in each band, from the storey `from` up to `top`:
/// from the ground the plinth, then the wall. A wall of a higher step stands on the slab below it.
fn bands(parts: &Parts, from: i32, top: i32) -> Vec<(Material, [i32; 2])> {
    let base = parts.design.wall_base();
    if from > 0 {
        return vec![(Material::Facade, [parts.floor(from) - INNER, top])];
    }

    vec![
        (Material::Plinth, [0, base]),
        (Material::Facade, [base, top]),
    ]
}

/// How high the outer walls go.
fn wall_top(parts: &Parts) -> i32 {
    parts.floor(parts.design.storeys) + parts.design.roof.wall()
}

/// The openings in a wall, given whether it is at an end and whether it is the far one.
pub(super) fn cut(parts: &Parts, wall: (bool, bool)) -> impl Iterator<Item = Rect> {
    let openings = parts
        .openings
        .iter()
        .filter(move |o| (o.end, o.far) == wall);

    openings.map(|o| Rect {
        min: [o.x[0], o.y[0]],
        max: [o.x[1], o.y[1]],
    })
}

/// The openings and passages in a facade that touch the stretch `x`, in its part that lies `inset` units
/// further in.
pub(super) fn holes(parts: &Parts, far: bool, x: [i32; 2], inset: i32) -> Vec<Rect> {
    let in_wall = move |o: &&Opening| {
        let is_out = if inset == 0 {
            o.out >= 0
        } else {
            o.out == -inset
        };
        (o.end, o.far) == (false, far) && is_out
    };
    let openings = parts.openings.iter().filter(in_wall).map(|o| Rect {
        min: [o.x[0], o.y[0]],
        max: [o.x[1], o.y[1]],
    });
    let passages = parts.passages.iter().filter(move |_| inset == 0);
    let depth = parts.depth();
    let open = passages.filter(move |p| if far { p.max.z == depth } else { p.min.z == 0 });
    let passages = open.map(|p| Rect {
        min: [p.min.x, 0],
        max: [p.max.x, p.max.y],
    });

    openings
        .chain(passages)
        .filter(|hole| hole.min[0] < x[1] && hole.max[0] > x[0])
        .collect()
}

/// The walls at both ends. Where storeys step back, those below go on as the parapets at the ends of the
/// terraces.
fn add_gables(parts: &mut Parts) {
    let depth = parts.depth();
    let steps = parts.design.steps();
    for far in [false, true] {
        let holes: Vec<Rect> = cut(parts, (true, far))
            .chain(open_ends(parts, far))
            .collect();
        for (i, &(from, [front, back])) in steps.iter().enumerate() {
            let z = [front + OUTER, depth - back - OUTER];
            let mut walls = Vec::new();
            let top = match steps.get(i + 1) {
                Some(&(next, [above, behind])) => {
                    let floor = parts.floor(next);
                    let parapet = [floor - INNER, floor + balcony::PARAPET];
                    walls.extend([([z[0], above], parapet), ([depth - behind, z[1]], parapet)]);
                    floor - INNER
                }
                None => wall_top(parts),
            };
            let bands = bands(parts, from, top).into_iter();
            let walls = bands
                .map(|(material, y)| (material, z, y))
                .chain(walls.into_iter().map(|(z, y)| (Material::Facade, z, y)));
            for (material, z, y) in walls.collect::<Vec<_>>() {
                let wall = Rect {
                    min: [z[0], y[0]],
                    max: [z[1], y[1]],
                };
                for piece in wall.without(&holes) {
                    let [z, y] = [0, 1].map(|axis| [piece.min[axis], piece.max[axis]]);
                    let bounds = parts.beyond(far, z, y, [-OUTER, 0]);
                    parts.add(material, bounds, 0);
                }
            }
        }
    }
}

/// Where the space between the pillars reaches an end of the house.
fn open_ends(parts: &Parts, far: bool) -> impl Iterator<Item = Rect> {
    let length = parts.length();
    let spaces = parts.passages.iter();
    let open = spaces.filter(move |p| if far { p.max.x == length } else { p.min.x == 0 });

    open.map(|p| Rect {
        min: [p.min.z, 0],
        max: [p.max.z, p.max.y],
    })
}

/// The canopy over a street door, and the bench next to it.
fn add_entrance(parts: &mut Parts, section: i32) {
    if parts.design.gallery.is_some() || !parts.design.has_stairs() {
        return;
    }

    let [[from, to], _] = parts.stairwell();
    let middle = parts.section_start(section) + i32::midpoint(from, to);
    let seed = parts.seed(4, section, 0);
    let canopy = [middle - 18, middle + 18];
    let porch = parts.design.porch;
    let out = parts.design.stair_bay;
    parts.add(
        Material::Concrete,
        IBox::new(canopy, [porch + 36, porch + 38], [-20 - out, -out]),
        seed,
    );
    if porch > 0 {
        porch::build(parts, middle, porch);
    }

    // Balconies on the ground floor take its place.
    if parts.design.balconies_from == 0 {
        return;
    }

    let side = if noise::chance(seed, 0.5) { 1 } else { -1 };
    let centre = middle + side * 40;
    let seat = [centre - 14, centre + 14];
    parts.add(Material::Wood, IBox::new(seat, [6, 8], [-14, -8]), seed);
    for x in [[seat[0] + 2, seat[0] + 4], [seat[1] - 4, seat[1] - 2]] {
        parts.add(Material::Concrete, IBox::new(x, [0, 6], [-14, -8]), seed);
    }
}

/// Both leaves of a street door, standing open inside. From afar the door is shut, see
/// [`Material::StreetDoor`].
fn add_street_leaves(parts: &mut Parts, opening: &Opening) {
    let [left, right] = opening.x;
    let y = [opening.y[0], opening.y[1] - 1];
    let front = OUTER - opening.out;
    let z = [front, front + STREET_DOOR / 2];
    for x in [[left, left + 1], [right - 1, right]] {
        // The seeds 0 and 1 are for other doors.
        let seed = opening.seed.max(2);
        parts.add(Material::Leaf, IBox::new(x, y, z), seed);
    }
}

/// The pane or door leaf in an opening, and the sheet metal below a window.
fn add_filling(parts: &mut Parts, opening: &Opening) {
    let &Opening {
        kind,
        end,
        far,
        x,
        y,
        out,
        seed,
    } = opening;
    let material = match kind {
        OpeningKind::Window | OpeningKind::StairWindow => Material::Window,
        OpeningKind::BalconyDoor => Material::BalconyDoor,
        OpeningKind::StreetDoor | OpeningKind::GalleryDoor => Material::StreetDoor,
    };
    let pane = parts.against((end, far), x, y, [out - RECESS - 1, out - RECESS]);
    parts.add(material, pane, seed);
    // Gallery doors of flats are narrower, and have a leaf of their own.
    if material == Material::StreetDoor && x[1] - x[0] == STREET_DOOR {
        add_street_leaves(parts, opening);
    }

    if material == Material::Window {
        let ledge = parts.against((end, far), x, [y[0] - 1, y[0]], [out, out + 1]);
        parts.add(Material::Metal, ledge, seed);
    }
}
