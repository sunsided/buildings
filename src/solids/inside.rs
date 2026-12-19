//! Floors and inner walls of the flats, with open doors.

use crate::building::{Door, Parts};
use crate::catalog::Roof;
use crate::noise;
use crate::plan::{DOOR_HEIGHT, DOOR_WIDTH, INNER, OUTER, Partition, RoomKind};
use crate::solids::{Material, stairs};
use crate::units::{IBox, Rect};

/// Build all storeys of all sections.
pub fn build(parts: &mut Parts) {
    for section in 0..parts.spec.sections {
        for storey in 0..=parts.design.storeys {
            add_slab(parts, section, storey);
        }

        let own_ground = parts.design.has_own_ground(section);
        let levels = parts.design.first_level();
        for wall in parts.layouts[0].partitions.clone() {
            for storey in i32::from(own_ground)..levels {
                add_partition(parts, &wall, section, storey);
            }
        }

        if own_ground {
            for wall in parts.layout(section, 0).partitions.clone() {
                add_partition(parts, &wall, section, 0);
            }
        }
        for storey in levels..parts.design.storeys {
            for wall in parts.layout(section, storey).partitions.clone() {
                add_partition(parts, &wall, section, storey);
            }
        }
    }
}

/// The slab below `storey` (the ceiling of the last one for the top), open at the stairwell, above
/// what leads in from the street and above tunnels. Where the storey steps back, the roof of the one below
/// is a terrace.
fn add_slab(parts: &mut Parts, section: i32, storey: i32) {
    let start = parts.section_start(section);
    let floor = parts.floor(storey);
    let [front, back] = parts.design.insets(storey.min(parts.design.storeys - 1));
    let slab = Rect {
        min: [start, front + OUTER],
        max: [
            parts.section_start(section + 1),
            parts.depth() - back - OUTER,
        ],
    };
    add_terraces(parts, section, storey);
    let mut holes = Vec::new();
    let goes_up = storey < parts.design.storeys || parts.design.roof == Roof::Dome;
    if goes_up && parts.design.has_stairs() {
        let [[from, to], depth] = parts.stairwell();
        holes.push(Rect {
            min: [start + from + INNER, stairs::front(depth)],
            max: [start + to, depth[1]],
        });
    }
    if storey == 0 {
        holes.extend(parts.ways_in(section));
    } else {
        let through = parts.passages.iter().filter(|p| {
            let x = [start, parts.section_start(section + 1)];
            p.min.y <= floor - INNER && p.max.y >= floor && p.min.x < x[1] && p.max.x > x[0]
        });
        holes.extend(through.map(|p| Rect {
            min: [p.min.x, p.min.z],
            max: [p.max.x, p.max.z],
        }));
    }

    // Only its lower side can tell: rooms have floors of their own.
    let material = if storey == 1 && parts.design.is_on_pillars() {
        Material::Concrete
    } else {
        Material::Inner
    };
    for piece in slab.without(holes.iter()) {
        let [x, z] = [0, 1].map(|axis| [piece.min[axis], piece.max[axis]]);
        parts.add(material, IBox::new(x, [floor - INNER, floor], z), 0);
    }
}

/// The roof before `storey` where it steps back from the one below, between the outer walls below and
/// those of the storey.
fn add_terraces(parts: &mut Parts, section: i32, storey: i32) {
    let floor = parts.floor(storey);
    let start = parts.section_start(section);
    let x = [
        start.max(OUTER),
        parts.section_start(section + 1).min(parts.length() - OUTER),
    ];
    for far in [false, true] {
        if !parts.design.has_terrace(storey, far) {
            continue;
        }

        let side = usize::from(far);
        let [below, above] = [storey - 1, storey].map(|s| parts.design.insets(s)[side]);
        let terrace = parts.outside(far, x, [floor - INNER, floor], [-above, -below - OUTER]);
        parts.add(Material::Roof, terrace, 0);
    }
}

/// One wall of one storey, with its door.
fn add_partition(parts: &mut Parts, wall: &Partition, section: i32, storey: i32) {
    // The outermost wall of the first section is the gable.
    if wall.sides[0].is_none() && section == 0 && !parts.is_closed() {
        return;
    }

    let floor = parts.floor(storey);
    let bottom = if storey == 0 { 0 } else { floor };
    let y = [bottom, floor + parts.design.storey_height - INNER];
    // Into the corner with the next wall, but not into the facade.
    let end = (wall.span[1] + INNER).min(limit(parts, wall, storey));
    let first = if wall.across {
        wall.span[0].max(parts.design.insets(storey)[0] + OUTER)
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
        if wall.sides[0].is_none() && section == 0 {
            // The last section of a ring looks at the same wall from the other end.
            let mut again = bounds;
            again.min.x += parts.length();
            again.max.x += parts.length();
            parts.add(Material::Inner, again, 0);
        }
    }

    if let Some(door) = wall.door {
        add_door(parts, wall, door, section, storey);
    }
}

/// How far a wall of `storey` may reach along its axis.
fn limit(parts: &Parts, wall: &Partition, storey: i32) -> i32 {
    if wall.across {
        parts.depth() - parts.design.insets(storey)[1] - OUTER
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
    let rooms = [before, after].map(|key| Some(parts.room(key, section, storey)));
    parts.doors.push(Door { rooms, bounds });

    let kinds = [before, after].map(|key| parts.design.section.room(key).1);
    let ways = kinds.map(RoomKind::is_way);
    if ways == [true, true] {
        return;
    }

    let opens_back = !ways[0] && (ways[1] || kinds[0] != RoomKind::Hall);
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
    // Doors of shared rooms look like those within a flat.
    let flats = [before, after].map(|key| parts.design.section.room(key).0);
    let outer_door = flats[0] != flats[1];
    parts.add(Material::Leaf, bounds, u32::from(outer_door));

    if outer_door && parts.design.shared_flats {
        add_bells(parts, &bounds, if opens_back { 1 } else { -1 });
    }
}

/// One doorbell per household beside the flat door whose open leaf is `leaf`, on the landing,
/// which lies `towards` that way along the axis of the leaf.
fn add_bells(parts: &mut Parts, leaf: &IBox, towards: i32) {
    /// The bells beside each other, then above each other.
    const GRID: [i32; 2] = [2, 3];
    let size = leaf.size();
    let along_x = size.x < size.z;
    let axis = if along_x { 2 } else { 0 };
    let wall = if towards > 0 {
        leaf.max[axis] + INNER
    } else {
        leaf.min[axis] - INNER
    };
    let out = if towards > 0 {
        [wall, wall + 1]
    } else {
        [wall - 1, wall]
    };
    let door_seed = noise::at(parts.spec.seed, leaf.min);
    let edge = if along_x { leaf.min.x } else { leaf.min.z } + DOOR_WIDTH;
    for column in 0..GRID[0] {
        for row in 0..GRID[1] {
            let at = edge + column * 2;
            let y = leaf.min.y + 20 + row * 3;
            let (x, z) = if along_x {
                ([at, at + 1], out)
            } else {
                (out, [at, at + 1])
            };
            // Each household brought its own.
            let own = noise::mix(door_seed, (column * GRID[1] + row).cast_unsigned());
            parts.add(Material::Wood, IBox::new(x, [y, y + 2], z), own);
        }
    }
}
