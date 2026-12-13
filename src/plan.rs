//! Flat layouts: from a drawn section plan to rooms, partitions, doors and window positions.
//!
//! A [`SectionPlan`] is a small drawing: a grid of cells, one letter per room. [`Layout`] derives
//! everything else from it once; the storeys and sections of a building repeat it.

use std::collections::BTreeSet;

use crate::units::index;

/// Thickness of inner walls and floor slabs, in units.
pub const INNER: i32 = 2;
/// Thickness of the outer walls, in units.
pub const OUTER: i32 = 4;
/// Clear width of inner doors, in units.
pub const DOOR_WIDTH: i32 = 14;
/// Clear height of doors, in units.
pub const DOOR_HEIGHT: i32 = 32;

/// What a room is for.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum RoomKind {
    /// The stairwell of a section, shared by all its flats.
    Stair,
    /// Entrance hall of a flat; the other rooms open from it.
    Hall,
    /// Living room, which may lead on to others.
    Living,
    /// Bedroom.
    Bedroom,
    /// Kitchen.
    Kitchen,
    /// Bath and toilet.
    Bath,
}

impl RoomKind {
    /// Whether other rooms of the flat may be entered through it.
    const fn leads_on(self) -> bool {
        matches!(self, Self::Hall | Self::Living)
    }
}

/// The drawing of one section: the part of a building around one stairwell.
#[derive(Clone, Debug)]
pub struct SectionPlan {
    /// Column widths in units, along the building. Even.
    pub cols: &'static [i32],
    /// Row depths in units, from the entrance side. Even.
    pub rows: &'static [i32],
    /// One string per row, one letter per column.
    pub map: &'static [&'static str],
    /// What each letter means: the flat on the landing (0 for shared space) and the room kind.
    pub legend: &'static [(char, u8, RoomKind)],
    /// Letters of rooms with a balcony.
    pub balconies: &'static str,
}

impl SectionPlan {
    /// Length along the building.
    #[must_use]
    pub fn length(&self) -> i32 {
        self.cols.iter().sum()
    }

    /// Depth from facade to facade.
    #[must_use]
    pub fn depth(&self) -> i32 {
        self.rows.iter().sum()
    }

    /// The flat and kind of the room drawn as `key`.
    ///
    /// # Panics
    ///
    /// If the letter is missing from the legend, which is a mistake in the catalogue.
    #[must_use]
    pub fn room(&self, key: char) -> (u8, RoomKind) {
        let entry = self.legend.iter().find(|(k, ..)| *k == key);
        let &(_, flat, kind) = entry.expect("every letter of a plan is in its legend");

        (flat, kind)
    }

    /// The letter at a cell, `None` outside the plan.
    fn key(&self, col: i32, row: i32) -> Option<char> {
        let row = self.map.get(usize::try_from(row).ok()?)?;
        row.chars().nth(usize::try_from(col).ok()?)
    }

    /// The grid lines before, between and after `widths`.
    fn lines(widths: &[i32]) -> Vec<i32> {
        let mut at = 0;
        let after = widths.iter().map(|w| {
            at += w;
            at
        });

        std::iter::once(0).chain(after).collect()
    }
}

/// A wall between two rooms, or between a room and the neighbouring section.
#[derive(Clone, Debug)]
pub struct Partition {
    /// Runs across the building (constant `x`) rather than along it (constant `z`).
    pub across: bool,
    /// Its lower face; it occupies `line..line + INNER`.
    pub line: i32,
    /// Its extent along the other axis, from grid line to grid line.
    pub span: [i32; 2],
    /// The rooms before and after it; `None` is the neighbouring section.
    pub sides: [Option<char>; 2],
    /// The extent of its door, along `span`.
    pub door: Option<[i32; 2]>,
}

/// The part of a room along a facade.
#[derive(Copy, Clone, Debug)]
pub struct Front {
    /// The room.
    pub key: char,
    /// On the far facade rather than the entrance side.
    pub far: bool,
    /// Clear extent along the building, between the cross walls.
    pub run: [i32; 2],
}

/// Everything derived from a [`SectionPlan`], relative to the section's corner.
#[derive(Clone, Debug)]
pub struct Layout {
    /// Inner walls with their doors.
    pub partitions: Vec<Partition>,
    /// Facade sections, per room.
    pub fronts: Vec<Front>,
    /// Extents `[x, z]` of each room's cells, from grid line to grid line. A room has several
    /// entries unless it is a rectangle.
    pub areas: Vec<(char, [i32; 2], [i32; 2])>,
}

impl Layout {
    /// Derive the layout of `plan`. Flat doors open onto the landing, the part of the stairwell
    /// from `landing` (a depth in units) on.
    #[must_use]
    pub fn new(plan: &SectionPlan, landing: i32) -> Self {
        let mut partitions = partitions(plan, true);
        partitions.extend(partitions_along(plan));
        place_doors(plan, &mut partitions, landing);

        Self {
            partitions,
            fronts: fronts(plan),
            areas: areas(plan),
        }
    }
}

/// The walls along the building: those of the transposed plan.
fn partitions_along(plan: &SectionPlan) -> Vec<Partition> {
    partitions(plan, false)
}

/// The walls in one direction, joined where the same two rooms meet in consecutive cells.
fn partitions(plan: &SectionPlan, across: bool) -> Vec<Partition> {
    let (lines, steps) = if across {
        (SectionPlan::lines(plan.cols), SectionPlan::lines(plan.rows))
    } else {
        (SectionPlan::lines(plan.rows), SectionPlan::lines(plan.cols))
    };
    let key = |line: i32, step: i32| {
        if across {
            plan.key(line, step)
        } else {
            plan.key(step, line)
        }
    };
    let mut walls: Vec<Partition> = Vec::new();
    // Along the building, the first and last line are the facades, not partitions.
    let first = usize::from(!across);
    for (i, &line) in lines.iter().enumerate().take(lines.len() - 1).skip(first) {
        let at = crate::units::id(i).cast_signed();
        for (step, span) in (0..).zip(steps.windows(2)) {
            let sides = [key(at - 1, step), key(at, step)];
            if sides[0] == sides[1] {
                continue;
            }

            match walls.last_mut() {
                Some(w) if w.line == line && w.sides == sides && w.span[1] == span[0] => {
                    w.span[1] = span[1];
                }
                _ => walls.push(Partition {
                    across,
                    line,
                    span: [span[0], span[1]],
                    sides,
                    door: None,
                }),
            }
        }
    }

    walls
}

/// Give every flat a door to the landing and connect all its rooms: from the hall where they
/// touch it, else through a room that leads on.
fn place_doors(plan: &SectionPlan, walls: &mut [Partition], landing: i32) {
    let mut reached: BTreeSet<char> = BTreeSet::new();
    for &(key, _, kind) in plan.legend {
        if kind == RoomKind::Stair {
            reached.insert(key);
        }
    }

    while let Some((wall, door, room)) = next_door(plan, walls, landing, &reached) {
        walls[wall].door = Some(door);
        reached.insert(room);
    }
}

/// The best wall for the next door from a reached room to a new one: its index, the extent of
/// the door and the new room.
fn next_door(
    plan: &SectionPlan,
    walls: &[Partition],
    landing: i32,
    reached: &BTreeSet<char>,
) -> Option<(usize, [i32; 2], char)> {
    let options = walls.iter().enumerate().filter_map(|(i, wall)| {
        let [Some(a), Some(b)] = wall.sides else {
            return None;
        };
        let (from, to) = match (reached.contains(&a), reached.contains(&b)) {
            (true, false) => (a, b),
            (false, true) => (b, a),
            _ => return None,
        };
        let rank = door_rank(plan, from, to)?;
        let door = door_extent(wall, plan.room(from).1, landing)?;

        Some((rank, i, door, to))
    });

    options
        .min_by_key(|&(rank, i, ..)| (rank, i))
        .map(|(_, i, door, to)| (i, door, to))
}

/// How good a door from the reached room `from` to `to` is, lower first; `None` for never.
fn door_rank(plan: &SectionPlan, from: char, to: char) -> Option<u8> {
    let (from_flat, from_kind) = plan.room(from);
    let (to_flat, to_kind) = plan.room(to);
    match from_kind {
        RoomKind::Stair => (to_kind == RoomKind::Hall).then_some(0),
        _ if from_flat != to_flat || !from_kind.leads_on() => None,
        RoomKind::Hall => Some(1),
        _ => Some(2),
    }
}

/// Where a door fits into `wall`, next to its near end so the rest of the wall stays free.
/// From a stairwell it has to be on the landing.
fn door_extent(wall: &Partition, from: RoomKind, landing: i32) -> Option<[i32; 2]> {
    let mut clear = [wall.span[0] + INNER, wall.span[1]];
    if from == RoomKind::Stair && wall.across {
        clear[0] = clear[0].max(landing);
    }

    let spare = clear[1] - clear[0] - DOOR_WIDTH;
    let start = clear[0] + (spare / 2).min(4) / 2 * 2;
    (spare >= 0).then_some([start, start + DOOR_WIDTH])
}

/// The rooms along both facades.
fn fronts(plan: &SectionPlan) -> Vec<Front> {
    let lines = SectionPlan::lines(plan.cols);
    let mut fronts: Vec<Front> = Vec::new();
    for (far, row) in [(false, plan.map.first()), (true, plan.map.last())] {
        let start = fronts.len();
        for (key, span) in row.unwrap_or(&"").chars().zip(lines.windows(2)) {
            match fronts[start..].last_mut() {
                Some(f) if f.key == key => f.run[1] = span[1],
                _ => fronts.push(Front {
                    key,
                    far,
                    run: [span[0] + INNER, span[1]],
                }),
            }
        }
    }

    fronts
}

/// Each room's cells as rectangles: runs within a row, joined over rows where they line up.
fn areas(plan: &SectionPlan) -> Vec<(char, [i32; 2], [i32; 2])> {
    let cols = SectionPlan::lines(plan.cols);
    let rows = SectionPlan::lines(plan.rows);
    let mut areas: Vec<(char, [i32; 2], [i32; 2])> = Vec::new();
    for (row, z) in plan.map.iter().zip(rows.windows(2)) {
        for (key, x) in runs(row, &cols) {
            let above = areas
                .iter_mut()
                .find(|(k, ax, az)| *k == key && *ax == x && az[1] == z[0]);
            match above {
                Some((.., az)) => az[1] = z[1],
                None => areas.push((key, x, [z[0], z[1]])),
            }
        }
    }

    areas
}

/// The runs of equal letters in `row`, with their extents between the grid lines `cols`.
fn runs(row: &str, cols: &[i32]) -> Vec<(char, [i32; 2])> {
    let keys: Vec<char> = row.chars().collect();
    let mut start = 0;
    let mut runs = Vec::new();
    for group in keys.chunk_by(|a, b| a == b) {
        runs.push((group[0], [cols[start], cols[start + group.len()]]));
        start += group.len();
    }

    runs
}

/// The extent of a letter along the building; used for the stairwell.
///
/// # Panics
///
/// If the plan has no such letter.
#[must_use]
pub fn extent(plan: &SectionPlan, key: char) -> [i32; 2] {
    let lines = SectionPlan::lines(plan.cols);
    let cols = plan.map.iter().flat_map(|row| row.chars().enumerate());
    let (low, high) = cols
        .filter(|(_, k)| *k == key)
        .fold((i32::MAX, i32::MIN), |(low, high), (i, _)| {
            (low.min(lines[i]), high.max(lines[i + 1]))
        });

    assert!(low < high, "no room {key} in the plan");
    [low, high]
}

/// The depth up to which a letter reaches from the entrance side.
#[must_use]
pub fn reach(plan: &SectionPlan, key: char) -> i32 {
    let rows = (0..).zip(plan.map).filter(|(_, row)| row.contains(key));
    let last = rows.map(|(i, _)| i).max().unwrap_or(0);

    plan.rows[..=index(last)].iter().sum()
}
