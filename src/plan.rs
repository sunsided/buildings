//! Flat layouts: from a drawn section plan to rooms, partitions, doors and window positions.
//!
//! A [`SectionPlan`] is a small drawing: a grid of cells, one letter per room. [`Layout`] derives
//! everything else from it once; the storeys and sections of a building repeat it.

use std::collections::BTreeSet;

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
    /// Kitchen. If it belongs to no flat, it has stoves for a whole storey.
    Kitchen,
    /// Bath and toilet.
    Bath,
    /// Kitchen in the middle of the house, without a window.
    InnerKitchen,
    /// Storeroom of a flat, without a window.
    Store,
    /// The cabin of a lift, waiting at every storey.
    Lift,
    /// A way through the house on the ground floor, open at both ends.
    Passage,
    /// The round rooms of a tower above each other, up to its dome.
    Tower,
    /// The space between the pillars of a house that stands on them, open on all sides.
    Undercroft,
    /// A part of the landing beside the stairwell, shared by the flats around it.
    Landing,
    /// A corridor in the middle of the house, shared by the flats on both sides of it. Where it reaches
    /// both ends of a section it goes on through all of them, with a window at each end of the house.
    Corridor,
    /// A row of sinks for a whole storey.
    Washroom,
    /// Cubicles with toilets for a whole storey.
    Toilets,
    /// A road through the lowest storeys along the whole house, open at both ends. Where it is drawn on
    /// storeys above each other, it is as high as all of them.
    Tunnel,
}

impl RoomKind {
    /// Whether other rooms of the flat may be entered through it.
    const fn leads_on(self) -> bool {
        matches!(self, Self::Hall | Self::Living | Self::Kitchen)
    }

    /// Whether it only leads to rooms, flats or other storeys.
    pub(crate) const fn is_way(self) -> bool {
        matches!(
            self,
            Self::Stair | Self::Lift | Self::Landing | Self::Corridor
        )
    }

    /// Whether it can have a window.
    #[must_use]
    pub const fn is_lit(self) -> bool {
        !matches!(
            self,
            Self::Stair
                | Self::InnerKitchen
                | Self::Store
                | Self::Lift
                | Self::Passage
                | Self::Tower
                | Self::Undercroft
                | Self::Landing
                | Self::Tunnel
        )
    }
}

/// The drawing of one section: the part of a building around one stairwell.
#[derive(Clone, Debug)]
pub struct SectionPlan {
    /// Column widths in units, along the building. Even.
    pub cols: Vec<i32>,
    /// Row depths in units, from the entrance side. Even.
    pub rows: Vec<i32>,
    /// One string per row, one letter per column.
    pub map: Vec<String>,
    /// What each letter means: the flat on the landing (0 for shared space) and the room kind.
    pub legend: Vec<(char, u8, RoomKind)>,
    /// Letters of rooms with a balcony.
    pub balconies: String,
    /// Grid lines between columns where a curved building turns.
    pub bends: Vec<i32>,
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

    /// Whether one steps from a gallery or corridor into the room drawn as `key`: the hall of a flat, its
    /// living room if it has none, or its kitchen if it has neither; or a room for the whole storey.
    #[must_use]
    pub fn is_entered(&self, key: char) -> bool {
        let (flat, kind) = self.room(key);
        let has = |kind| self.legend.iter().any(|&(_, f, k)| f == flat && k == kind);

        match kind {
            RoomKind::Hall | RoomKind::Washroom | RoomKind::Toilets => true,
            RoomKind::Living => !has(RoomKind::Hall),
            RoomKind::Kitchen => !has(RoomKind::Hall) && !has(RoomKind::Living),
            _ => false,
        }
    }

    /// The letter at a cell, `None` outside the plan.
    fn key(&self, col: i32, row: i32) -> Option<char> {
        let row = self.map.get(usize::try_from(row).ok()?)?;
        row.chars().nth(usize::try_from(col).ok()?)
    }

    /// The flat that has the room at the place `[x, z]`, or the room nearest to it; 0 for shared space.
    #[must_use]
    pub fn flat_at(&self, [x, z]: [i32; 2]) -> Option<u8> {
        let cell = |widths: &[i32], at: i32| {
            let after = Self::lines(widths).into_iter().skip(1);
            let passed = after.take_while(|line| *line <= at).count();
            passed.min(widths.len() - 1)
        };
        let row = self.map.get(cell(&self.rows, z))?;

        row.chars()
            .nth(cell(&self.cols, x))
            .map(|key| self.room(key).0)
    }

    /// Whether it has a room of this `kind`.
    #[must_use]
    pub fn has(&self, kind: RoomKind) -> bool {
        let mut keys = self.map.iter().flat_map(|row| row.chars());

        keys.any(|key| self.room(key).1 == kind)
    }

    /// Whether the space at one end of `row` is open to that at the other end, which is where the next
    /// section starts.
    fn goes_on(&self, row: &str) -> bool {
        let kinds = [row.chars().next(), row.chars().last()].map(|key| key.map(|k| self.room(k).1));

        [RoomKind::Undercroft, RoomKind::Corridor, RoomKind::Tunnel]
            .into_iter()
            .any(|kind| kinds == [Some(kind); 2])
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
    /// The same for the walls at both ends: `far` is the second, and runs lie across the building.
    pub ends: Vec<Front>,
    /// Extents `[x, z]` of each room's cells, from grid line to grid line. A room has several
    /// entries unless it is a rectangle.
    pub areas: Vec<(char, [i32; 2], [i32; 2])>,
}

impl Layout {
    /// Derive the layout of `plan`. Flat doors open onto the landing, the part of the stairwell
    /// within the depths `landing`, or onto a `gallery` outside.
    #[must_use]
    pub fn new(plan: &SectionPlan, landing: [i32; 2], gallery: bool) -> Self {
        let mut partitions = partitions(plan, true);
        partitions.extend(self::partitions(plan, false));
        place_doors(plan, &mut partitions, landing, gallery);

        Self {
            partitions,
            fronts: fronts(plan),
            ends: ends(plan),
            areas: areas(plan),
        }
    }

    /// The same, `depth` units further from the entrance side: that of a storey whose facades are set
    /// back.
    #[must_use]
    pub fn shifted(mut self, depth: i32) -> Self {
        for wall in &mut self.partitions {
            if wall.across {
                wall.span = wall.span.map(|z| z + depth);
                wall.door = wall.door.map(|door| door.map(|z| z + depth));
            } else {
                wall.line += depth;
            }
        }
        for end in &mut self.ends {
            end.run = end.run.map(|z| z + depth);
        }
        for (_, _, z) in &mut self.areas {
            *z = z.map(|z| z + depth);
        }

        self
    }
}

/// The walls in one direction, `across` the building or along it, joined where the same two rooms meet in consecutive cells.
fn partitions(plan: &SectionPlan, across: bool) -> Vec<Partition> {
    let (lines, steps) = if across {
        (
            SectionPlan::lines(&plan.cols),
            SectionPlan::lines(&plan.rows),
        )
    } else {
        (
            SectionPlan::lines(&plan.rows),
            SectionPlan::lines(&plan.cols),
        )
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
        for (step, span) in steps.windows(2).enumerate() {
            let cell = crate::units::id(step).cast_signed();
            let sides = [key(at - 1, cell), key(at, cell)];
            let is_open = || plan.goes_on(&plan.map[step]);
            if sides[0] == sides[1] || sides[0].is_none() && is_open() {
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
fn place_doors(plan: &SectionPlan, walls: &mut [Partition], landing: [i32; 2], gallery: bool) {
    let mut reached: BTreeSet<char> = BTreeSet::new();
    for &(key, _, kind) in &plan.legend {
        if kind == RoomKind::Stair || gallery && plan.is_entered(key) {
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
    landing: [i32; 2],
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
        RoomKind::Stair => matches!(
            to_kind,
            RoomKind::Hall | RoomKind::Lift | RoomKind::Landing | RoomKind::Corridor
        )
        .then_some(0),
        RoomKind::Corridor => plan.is_entered(to).then_some(0),
        RoomKind::Landing => (to_kind == RoomKind::Hall).then_some(0),
        _ if from_flat != to_flat || !from_kind.leads_on() => None,
        RoomKind::Hall => Some(1),
        // Only where there is no other way.
        RoomKind::Kitchen => Some(3),
        _ => Some(2),
    }
}

/// Where a door fits into `wall`, next to its near end so the rest of the wall stays free.
/// From a stairwell it has to be on the landing.
fn door_extent(wall: &Partition, from: RoomKind, landing: [i32; 2]) -> Option<[i32; 2]> {
    let mut clear = [wall.span[0] + INNER, wall.span[1]];
    if from == RoomKind::Stair && wall.across {
        clear = [clear[0].max(landing[0]), clear[1].min(landing[1])];
    }

    let spare = clear[1] - clear[0] - DOOR_WIDTH;
    let start = clear[0] + (spare / 2).min(4) / 2 * 2;
    (spare >= 0).then_some([start, start + DOOR_WIDTH])
}

/// The rooms along both facades.
fn fronts(plan: &SectionPlan) -> Vec<Front> {
    let keys = |row: Option<&String>| row.cloned().unwrap_or_default();
    let sides = [keys(plan.map.first()), keys(plan.map.last())];

    along(&sides, &SectionPlan::lines(&plan.cols))
}

/// The rooms along the walls at both ends.
fn ends(plan: &SectionPlan) -> Vec<Front> {
    let first = plan.map.iter().filter_map(|row| row.chars().next());
    let last = plan.map.iter().filter_map(|row| row.chars().last());
    let sides = [first.collect(), last.collect()];

    along(&sides, &SectionPlan::lines(&plan.rows))
}

/// The rooms along a wall and the one opposite, given a letter for each cell between `lines`.
fn along(sides: &[String; 2], lines: &[i32]) -> Vec<Front> {
    let mut fronts: Vec<Front> = Vec::new();
    for (far, row) in [(false, &sides[0]), (true, &sides[1])] {
        let start = fronts.len();
        for (key, span) in row.chars().zip(lines.windows(2)) {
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
    let cols = SectionPlan::lines(&plan.cols);
    let rows = SectionPlan::lines(&plan.rows);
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

/// The extent `[x, z]` of the stairwell in `plan`, from grid line to grid line.
///
/// # Panics
///
/// If the plan has none.
#[must_use]
pub fn stairwell(plan: &SectionPlan) -> [[i32; 2]; 2] {
    let areas = areas(plan).into_iter();
    let own = areas.filter(|(key, ..)| plan.room(*key).1 == RoomKind::Stair);
    let around = |a: [i32; 2], b: [i32; 2]| [a[0].min(b[0]), a[1].max(b[1])];

    own.map(|(_, x, z)| [x, z])
        .reduce(|a, b| [around(a[0], b[0]), around(a[1], b[1])])
        .expect("a section has a stairwell")
}
