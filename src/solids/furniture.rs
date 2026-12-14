//! What stands in the rooms that a whole storey shares: rows of sinks, stoves and cubicles. Flats are
//! empty.

use crate::building::{Parts, Room};
use crate::plan::{DOOR_WIDTH, INNER, OUTER, RoomKind};
use crate::solids::Material;
use crate::units::IBox;

/// Left free between two rows, or between a row and the wall, in units.
const AISLE: i32 = 20;
/// Left free inside of the door, in units.
const ENTRANCE: i32 = DOOR_WIDTH + 2;

/// Furnish all rooms that belong to no flat.
pub fn build(parts: &mut Parts) {
    for (number, room) in (0..).zip(parts.rooms.clone()) {
        let Some(piece) = Piece::of(&room) else {
            continue;
        };
        let doors = parts.doors.iter();
        let mut own = doors.filter(|door| door.rooms.contains(&Some(number)));
        let Some(door) = own.next().map(|door| door.bounds) else {
            continue;
        };
        for row in rows(parts, room.volumes[0], door, piece) {
            for start in row.starts() {
                row.add(parts, start);
            }
        }
    }
}

/// What a row consists of.
#[derive(Copy, Clone, Debug)]
enum Piece {
    /// A sink below its tap.
    Sink,
    /// A stove.
    Stove,
    /// A cubicle with a toilet.
    Cubicle,
}

impl Piece {
    /// What `room` is for, if it is shared.
    fn of(room: &Room) -> Option<Self> {
        let kind = match room.kind {
            RoomKind::Washroom => Self::Sink,
            RoomKind::Kitchen => Self::Stove,
            RoomKind::Toilets => Self::Cubicle,
            _ => return None,
        };

        room.flat.is_none().then_some(kind)
    }

    /// Length along the wall, with the gap to the next one, and depth, in units.
    const fn size(self) -> [i32; 2] {
        match self {
            Self::Sink => [12, 8],
            Self::Stove => [14, 10],
            Self::Cubicle => [16, 20],
        }
    }
}

/// Pieces next to each other along a wall.
#[derive(Copy, Clone, Debug)]
struct Row {
    /// What it consists of.
    piece: Piece,
    /// The wall is a facade, rather than one that runs across the building.
    at_facade: bool,
    /// The inside of the wall.
    wall: i32,
    /// It stands on the side of higher coordinates of that wall, rather than lower.
    after: bool,
    /// Floor level.
    floor: i32,
    /// Its extent along the wall.
    run: [i32; 2],
    /// The door is at the lower end of it, rather than at the higher one.
    door_first: bool,
}

/// The rows in the room `space`, whose door is at `door`: one along the wall away from the door, and
/// another one opposite if one can walk between them. If the room is wider than deep, the only one is
/// opposite of the door.
fn rows(parts: &Parts, space: IBox, door: IBox, piece: Piece) -> Vec<Row> {
    // Volumes include the walls at their lower sides.
    let clear = |from: i32, to: i32, whole: i32| {
        let from = if from < OUTER { OUTER } else { from + INNER };
        [from, to.min(whole - OUTER)]
    };
    let [left, right] = clear(space.min.x, space.max.x, parts.length());
    let mut run = clear(space.min.z, space.max.z, parts.depth());
    let [length, depth] = piece.size();
    let is_near = door.min.z < i32::midpoint(run[0], run[1]);
    let is_left = door.min.x < i32::midpoint(left, right);
    if right - left > run[1] - run[0] {
        return vec![Row {
            piece,
            at_facade: true,
            wall: run[usize::from(is_near)],
            after: !is_near,
            floor: space.min.y,
            run: [left, right],
            door_first: is_left,
        }];
    }

    let rest = (run[1] - run[0] - ENTRANCE) % length;
    if is_near {
        run[0] += ENTRANCE + rest;
    } else {
        run[1] -= ENTRANCE + rest;
    }

    let row = |after: bool| Row {
        piece,
        at_facade: false,
        wall: if after { left } else { right },
        after,
        floor: space.min.y,
        run,
        door_first: is_near,
    };
    let mut rows = vec![row(!is_left)];
    if right - left >= 2 * depth + AISLE {
        rows.push(row(is_left));
    }

    rows
}

impl Row {
    /// Where its pieces start.
    fn starts(&self) -> impl Iterator<Item = i32> + use<> {
        let [length, _] = self.piece.size();
        let [from, to] = self.run;

        (0..(to - from) / length).map(move |i| from + i * length)
    }

    /// Add the piece that starts at `start`.
    fn add(&self, parts: &mut Parts, start: i32) {
        match self.piece {
            Piece::Sink => self.add_sink(parts, start),
            Piece::Stove => self.add_stove(parts, start),
            Piece::Cubicle => self.add_cubicle(parts, start),
        }
    }

    /// A box in the piece that starts at `start`: so many units `out` from the wall, `up` from the floor
    /// and `along` from the side of the piece towards the door.
    fn place(&self, start: i32, out: [i32; 2], up: [i32; 2], along: [i32; 2]) -> IBox {
        let across = if self.after {
            out.map(|o| self.wall + o)
        } else {
            [self.wall - out[1], self.wall - out[0]]
        };

        let [length, _] = self.piece.size();
        let along = if self.door_first {
            along.map(|a| start + a)
        } else {
            [start + length - along[1], start + length - along[0]]
        };

        let up = up.map(|y| self.floor + y);
        if self.at_facade {
            IBox::new(along, up, across)
        } else {
            IBox::new(across, up, along)
        }
    }

    /// A basin on the wall, which touches the next one, and a tap on the pipe along all of them.
    fn add_sink(&self, parts: &mut Parts, start: i32) {
        for (out, up, along) in [
            ([0, 8], [8, 10], [0, 12]),
            ([7, 8], [10, 14], [0, 12]),
            ([0, 7], [10, 14], [0, 1]),
            ([0, 7], [10, 14], [11, 12]),
        ] {
            let side = self.place(start, out, up, along);
            parts.add(Material::Enamel, side, 0);
        }
        for (out, up, along) in [([0, 1], [20, 21], [0, 12]), ([1, 4], [19, 21], [5, 7])] {
            let pipe = self.place(start, out, up, along);
            parts.add(Material::Metal, pipe, 0);
        }
    }

    /// A stove with a dark top and the handle of its oven.
    fn add_stove(&self, parts: &mut Parts, start: i32) {
        let body = self.place(start, [0, 10], [0, 13], [2, 12]);
        parts.add(Material::Enamel, body, 0);
        for (out, up, along) in [([0, 10], [13, 14], [2, 12]), ([10, 11], [9, 10], [3, 11])] {
            let part = self.place(start, out, up, along);
            parts.add(Material::Metal, part, 0);
        }
    }

    /// A toilet behind a wall that does not reach the ceiling, and a door that stands open along it.
    fn add_cubicle(&self, parts: &mut Parts, start: i32) {
        /// Height of the walls, in units.
        const HEIGHT: i32 = 30;
        let [_, depth] = self.piece.size();
        for (material, out, up, along) in [
            (Material::Inner, [0, depth], [0, HEIGHT], [0, INNER]),
            (
                Material::Leaf,
                [depth - 12, depth],
                [2, HEIGHT - 1],
                [INNER, INNER + 1],
            ),
            (Material::Enamel, [0, 10], [0, 6], [6, 12]),
            (Material::Metal, [0, 1], [6, 26], [8, 10]),
        ] {
            let part = self.place(start, out, up, along);
            parts.add(material, part, 0);
        }
    }
}
