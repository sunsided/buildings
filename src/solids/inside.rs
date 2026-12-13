//! Floors and inner walls of the flats, with open doors.

use crate::building::{Door, Parts};
use crate::plan::{self, DOOR_HEIGHT, DOOR_WIDTH, INNER, OUTER, Partition, RoomKind};
use crate::solids::Material;
use crate::units::{IBox, Rect};

/// Build all storeys of all sections.
pub fn build(parts: &mut Parts) {
    for section in 0..parts.spec.sections {
        for storey in 0..=parts.design.storeys {
            add_slab(parts, section, storey);
        }

        for wall in parts.layout.partitions.clone() {
            for storey in 0..parts.design.storeys {
                add_partition(parts, &wall, section, storey);
            }
        }
    }
}

/// The slab below `storey` (the ceiling of the last one for the top), open at the stairwell.
fn add_slab(parts: &mut Parts, section: i32, storey: i32) {
    let start = parts.section_start(section);
    let floor = parts.floor(storey);
    let [from, to] = parts.stairwell();
    let slab = Rect {
        min: [start, OUTER],
        max: [parts.section_start(section + 1), parts.depth() - OUTER],
    };
    let well = Rect {
        min: [start + from + INNER, OUTER],
        max: [start + to, plan::reach(&parts.design.section, 'S')],
    };
    let hole = (storey < parts.design.storeys).then_some(well);
    for piece in slab.without(hole.iter()) {
        let [x, z] = [0, 1].map(|axis| [piece.min[axis], piece.max[axis]]);
        parts.add(Material::Inner, IBox::new(x, [floor - INNER, floor], z), 0);
    }
}

/// One wall of one storey, with its door.
fn add_partition(parts: &mut Parts, wall: &Partition, section: i32, storey: i32) {
    // The outermost wall of the first section is the gable.
    if wall.sides[0].is_none() && section == 0 {
        return;
    }

    let floor = parts.floor(storey);
    let bottom = if storey == 0 { 0 } else { floor };
    let y = [bottom, floor + parts.design.storey_height - INNER];
    // Into the corner with the next wall, but not into the facade.
    let end = (wall.span[1] + INNER).min(limit(parts, wall));
    let first = if wall.across {
        wall.span[0].max(OUTER)
    } else {
        wall.span[0]
    };
    let doorway = wall.door.map(|d| Rect {
        min: [d[0], floor],
        max: [d[1], floor + DOOR_HEIGHT],
    });
    let whole = Rect {
        min: [first, y[0]],
        max: [end, y[1]],
    };
    for piece in whole.without(doorway.iter()) {
        let [along, y] = [0, 1].map(|axis| [piece.min[axis], piece.max[axis]]);
        let bounds = place(parts, wall, section, along, y, [0, INNER]);
        parts.add(Material::Inner, bounds, 0);
    }

    if let Some(door) = wall.door {
        add_door(parts, wall, door, section, storey);
    }
}

/// How far a wall may reach along its axis.
fn limit(parts: &Parts, wall: &Partition) -> i32 {
    if wall.across {
        parts.depth() - OUTER
    } else {
        parts.design.section.length()
    }
}

/// A box along `wall`, `off` units from its lower face.
fn place(
    parts: &Parts,
    wall: &Partition,
    section: i32,
    along: [i32; 2],
    y: [i32; 2],
    off: [i32; 2],
) -> IBox {
    let start = parts.section_start(section);
    let off = off.map(|o| wall.line + o);
    if wall.across {
        IBox::new(off.map(|x| start + x), y, along)
    } else {
        IBox::new(along.map(|x| start + x), y, off)
    }
}

/// Register a door and stand its leaf open on the side of the room it belongs to.
fn add_door(parts: &mut Parts, wall: &Partition, door: [i32; 2], section: i32, storey: i32) {
    let [Some(before), Some(after)] = wall.sides else {
        return;
    };
    let floor = parts.floor(storey);
    let y = [floor, floor + DOOR_HEIGHT];
    let bounds = place(parts, wall, section, door, y, [0, INNER]);
    let rooms = [before, after].map(|key| parts.room(key, section, storey));
    parts.doors.push(Door { rooms, bounds });

    let kinds = [before, after].map(|key| parts.design.section.room(key).1);
    let opens_back = match kinds {
        [RoomKind::Stair, _] => false,
        [_, RoomKind::Stair] => true,
        [RoomKind::Hall, _] => false,
        _ => true,
    };
    let leaf = DOOR_WIDTH - 2;
    let off = if opens_back {
        [-leaf, 0]
    } else {
        [INNER, INNER + leaf]
    };
    let hinge = [door[0], door[0] + 1];
    let bounds = place(
        parts,
        wall,
        section,
        hinge,
        [floor, floor + DOOR_HEIGHT - 1],
        off,
    );
    let outer_door = kinds.contains(&RoomKind::Stair);
    parts.add(Material::Leaf, bounds, u32::from(outer_door));
}
