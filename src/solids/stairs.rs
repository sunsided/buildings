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
use crate::catalog::Design;
use crate::plan::{self, INNER, OUTER};
use crate::solids::Material;
use crate::units::IBox;

/// Height of a step, in units: one voxel.
pub(crate) const RISE: i32 = 2;
/// Depth of a step, in units.
const TREAD: i32 = 4;
/// Depth of the half landing, in units.
const HALF_LANDING: i32 = 20;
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

/// The depth at which the storey landings begin.
#[must_use]
pub const fn landing(design: &Design) -> i32 {
    OUTER + HALF_LANDING + half(design) / RISE * TREAD
}

/// Where things are in one stairwell.
struct Well {
    /// Clear width.
    x: [i32; 2],
    /// The `A` flights.
    a: [i32; 2],
    /// The `B` flights.
    b: [i32; 2],
    /// The flights, from the half landing to the storey landing.
    run: [i32; 2],
    /// The wall behind the landing.
    back: i32,
}

/// Build the stairwells of all sections.
pub fn build(parts: &mut Parts) {
    let [from, to] = parts.stairwell();
    let back = plan::reach(&parts.design.section, 'S');
    for section in 0..parts.spec.sections {
        let start = parts.section_start(section);
        let x = [start + from + INNER, start + to];
        let lane = (x[1] - x[0] - GAP) / 2;
        let well = Well {
            x,
            a: [x[0], x[0] + lane],
            b: [x[1] - lane, x[1]],
            run: [OUTER + HALF_LANDING, landing(&parts.design)],
            back,
        };

        add_entry(parts, &well);
        for storey in 0..parts.design.storeys {
            add_storey(parts, &well, storey);
        }
    }
}

/// From the street door to the ground floor: the lobby, the first steps, and the solid base
/// below everything else.
fn add_entry(parts: &mut Parts, well: &Well) {
    let plinth = parts.design.plinth;
    let steps = plinth / RISE;
    let [run_start, run_end] = well.run;
    let level = run_start + steps * TREAD;
    let mut base = |x, y, z| parts.add(Material::Stair, IBox::new(x, y, z), 0);

    base(well.x, [-2, 0], [0, run_start]);
    base([well.x[0], well.b[0]], [0, plinth], [run_start, run_end]);
    base(well.b, [0, plinth], [level, run_end]);
    for step in 0..steps {
        let z = run_start + step * TREAD;
        base(well.b, [0, (step + 1) * RISE], [z, z + TREAD]);
    }

    base(well.x, [0, plinth], [run_end, well.back]);
}

/// The landing of a storey and, below the top one, both flights to the next.
fn add_storey(parts: &mut Parts, well: &Well, storey: i32) {
    let floor = parts.floor(storey);
    let half = half(&parts.design);
    let landing = IBox::new(well.x, [floor - INNER, floor], [well.run[1], well.back]);
    parts.add(Material::Stair, landing, 0);
    if storey + 1 == parts.design.storeys {
        let guard = [well.run[1] - 1, well.run[1]];
        let rail = IBox::new([well.x[0], well.b[0]], [floor, floor + BANISTER], guard);
        parts.add(Material::Bars, rail, 0);
        return;
    }

    let middle = floor + half;
    let turn = IBox::new(well.x, [middle - INNER, middle], [OUTER, well.run[0]]);
    parts.add(Material::Stair, turn, 0);
    for step in 0..half / RISE {
        let up = (step + 1) * RISE;
        let z = well.run[1] - (step + 1) * TREAD;
        let rail = (well.a[1], CLIMBS_OUT);
        add_step(parts, well.a, rail, [z, z + TREAD], floor + up);
        let z = well.run[0] + step * TREAD;
        let rail = (well.b[0] - 1, CLIMBS_IN);
        add_step(parts, well.b, rail, [z, z + TREAD], middle + up);
    }
}

/// One step with its top at `top`, and the piece of banister on it, given where that is and which
/// way it climbs.
fn add_step(parts: &mut Parts, lane: [i32; 2], (rail, climb): (i32, u32), z: [i32; 2], top: i32) {
    let step = IBox::new(lane, [top - 2 * RISE, top], z);
    parts.add(Material::Stair, step, 0);
    let banister = IBox::new([rail, rail + 1], [top, top + BANISTER], z);
    parts.add(Material::Bars, banister, climb);
}
