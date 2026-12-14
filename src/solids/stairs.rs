//! The stairwell: two flights per storey around a narrow gap, from the street door to the top
//! landing.
//!
//! Seen from above, with the street door at the top. `A` flights lead from a storey's landing up
//! to the half landing at the facade, `B` flights from there to the next storey. On the ground
//! floor, the space below the first `B` flight holds the steps up from the street door.
//!
//! ```text
//!   ___door___
//!  |  half    |
//!  |  A || B  |
//!  |  A || B  |
//!  |  landing |
//! ```

use crate::building::Parts;
use crate::catalog::{Design, Roof};
use crate::plan::{INNER, OUTER};
use crate::solids::Material;
use crate::units::IBox;

/// Height of a step, in units: one voxel.
pub(crate) const RISE: i32 = 2;
/// Width of the gap between the flights, in units.
const GAP: i32 = 2;
/// Height of the banister above a step, in units.
const BANISTER: i32 = 15;

/// The seed of a banister piece whose flight climbs away from the entrance side.
pub(crate) const CLIMBS_IN: u32 = 1;
/// The seed of one whose flight climbs towards it. Level pieces have 0.
pub(crate) const CLIMBS_OUT: u32 = 2;

/// Height of a flight: half a storey.
#[must_use]
pub const fn half(design: &Design) -> i32 {
    design.storey_height / 2
}

/// Depth of a step, in units.
const fn tread(design: &Design) -> i32 {
    if design.steep_stairs { 3 } else { 4 }
}

/// Depth of the half landing, in units.
const fn half_landing(design: &Design) -> i32 {
    if design.steep_stairs { 14 } else { 20 }
}

/// Depth of a flight, in units.
const fn flight(design: &Design) -> i32 {
    half(design) / RISE * tread(design)
}

/// The depths between which the storey landings lie.
#[must_use]
pub fn landing(design: &Design) -> [i32; 2] {
    let [_, depth] = design.stairwell();
    let reach = half_landing(design) + flight(design);
    let (front, back) = (front(depth), back(depth, design.section.depth()));
    if design.gallery.is_some() {
        [front, back - reach]
    } else {
        [front + reach, back]
    }
}

/// Where the clear space of a stairwell within the depths `depth` begins: behind the facade, or
/// behind an inner wall.
#[must_use]
pub const fn front(depth: [i32; 2]) -> i32 {
    if depth[0] <= 0 {
        depth[0] + OUTER
    } else {
        depth[0] + INNER
    }
}

/// Where the clear space of a stairwell within the depths `depth` ends, in a house that is `whole`
/// units deep: at an inner wall, or at the far facade.
fn back(depth: [i32; 2], whole: i32) -> i32 {
    depth[1].min(whole - OUTER)
}

/// Where things are in one stairwell. Depths are counted from the half landings; behind a gallery
/// those are at the back.
struct Well {
    /// Clear width.
    x: [i32; 2],
    /// The `A` flights.
    a: [i32; 2],
    /// The `B` flights.
    b: [i32; 2],
    /// The depth where the half landings begin.
    front: i32,
    /// The flights, from the half landing to the storey landing.
    run: [i32; 2],
    /// The wall behind the landing.
    back: i32,
    /// Depths are counted from the back.
    turned: bool,
}

impl Well {
    /// The well of the section starting at `start`.
    fn new(parts: &Parts, start: i32) -> Self {
        let [[from, to], depth] = parts.stairwell();
        // At an end of the house the wall is an outer one.
        let x = [
            (start + from + INNER).max(OUTER),
            (start + to).min(parts.length() - OUTER),
        ];
        let lane = (x[1] - x[0] - GAP) / 2;
        let front = front(depth);
        let first = front + half_landing(&parts.design);

        Self {
            x,
            a: [x[0], x[0] + lane],
            b: [x[1] - lane, x[1]],
            front,
            run: [first, first + flight(&parts.design)],
            back: back(depth, parts.depth()),
            turned: parts.design.gallery.is_some(),
        }
    }

    /// A box in the stairwell.
    fn place(&self, x: [i32; 2], y: [i32; 2], z: [i32; 2]) -> IBox {
        let z = if self.turned {
            [self.front + self.back - z[1], self.front + self.back - z[0]]
        } else {
            z
        };

        IBox::new(x, y, z)
    }

    /// Which way a flight climbs that leads away from the half landings, then one towards them.
    const fn climbs(&self) -> [u32; 2] {
        if self.turned {
            [CLIMBS_OUT, CLIMBS_IN]
        } else {
            [CLIMBS_IN, CLIMBS_OUT]
        }
    }
}

/// Build the stairwells of all sections, if they have any.
pub fn build(parts: &mut Parts) {
    if !parts.design.has_stairs() {
        return;
    }

    for section in 0..parts.spec.sections {
        let well = Well::new(parts, parts.section_start(section));
        if well.turned {
            let base = IBox::new(well.x, [0, parts.design.plinth], [well.front, well.back]);
            parts.add(Material::Stair, base, 0);
        } else {
            add_entry(parts, &well);
        }
        // With a tower above, they go on to the roof.
        let top = parts.design.storeys - i32::from(parts.design.roof != Roof::Dome);
        for storey in 0..=top {
            add_storey(parts, &well, storey, storey == top);
        }
    }
}

/// From the street door to the ground floor: the lobby, the first steps, and the solid base
/// below everything else.
fn add_entry(parts: &mut Parts, well: &Well) {
    let plinth = parts.design.plinth;
    let porch = parts.design.porch;
    let steps = (plinth - porch) / RISE;
    let [run_start, run_end] = well.run;
    let tread = tread(&parts.design);
    let level = run_start + steps * tread;
    let [_, depth] = parts.stairwell();
    let mut base = |x, y, z| parts.add(Material::Stair, IBox::new(x, y, z), 0);

    // It would show on the facade beside the steps to a door above the street.
    let behind = if porch > 0 { OUTER } else { 0 };
    base(well.x, [-2, porch], [depth[0].min(0) + behind, run_start]);
    base([well.x[0], well.b[0]], [0, plinth], [run_start, run_end]);
    base(well.b, [0, plinth], [level, run_end]);
    for step in 0..steps {
        let z = run_start + step * tread;
        base(well.b, [0, porch + (step + 1) * RISE], [z, z + tread]);
    }

    base(well.x, [0, plinth], [run_end, well.back]);

    // Where a hall leads to the stairs, no facade closes the first half landing.
    if depth[0] > 0 {
        let level = plinth + half(&parts.design);
        let front = [well.front, well.front + 1];
        let rail = IBox::new(well.x, [level, level + BANISTER], front);
        parts.add(Material::Bars, rail, 0);
    }
}

/// The landing of a storey and, below the `last` one, both flights to the next.
fn add_storey(parts: &mut Parts, well: &Well, storey: i32, last: bool) {
    let floor = parts.floor(storey);
    let (half, tread) = (half(&parts.design), tread(&parts.design));
    let landing = well.place(well.x, [floor - INNER, floor], [well.run[1], well.back]);
    parts.add(Material::Stair, landing, 0);
    if last {
        let guard = [well.run[1] - 1, well.run[1]];
        // Where stairs are turned around, the banister of the last flight takes the corner.
        let x = [well.x[0], well.b[0] - i32::from(well.turned)];
        let rail = well.place(x, [floor, floor + BANISTER], guard);
        parts.add(Material::Bars, rail, 0);
        return;
    }

    let middle = floor + half;
    let turn = well.place(well.x, [middle - INNER, middle], [well.front, well.run[0]]);
    parts.add(Material::Stair, turn, 0);
    let [inwards, outwards] = well.climbs();
    for step in 0..half / RISE {
        let up = (step + 1) * RISE;
        let z = well.run[1] - (step + 1) * tread;
        let rail = (well.a[1], outwards);
        let spot = well.place(well.a, [0, floor + up], [z, z + tread]);
        add_step(parts, spot, rail);
        let z = well.run[0] + step * tread;
        let rail = (well.b[0] - 1, inwards);
        let spot = well.place(well.b, [0, middle + up], [z, z + tread]);
        add_step(parts, spot, rail);
    }
}

/// The step on top of the column `spot`, and the piece of banister on it, given where that is and
/// which way it climbs.
fn add_step(parts: &mut Parts, spot: IBox, (rail, climb): (i32, u32)) {
    let top = spot.max.y;
    let mut step = spot;
    step.min.y = top - 2 * RISE;
    parts.add(Material::Stair, step, 0);

    let z = [spot.min.z, spot.max.z];
    let banister = IBox::new([rail, rail + 1], [top, top + BANISTER], z);
    parts.add(Material::Bars, banister, climb);
}
