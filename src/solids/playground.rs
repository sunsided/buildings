//! Playgrounds across the service road: a few things to play with, side by side.

use glam::IVec3;

use crate::building::Parts;
use crate::catalog::Shape;
use crate::noise;
use crate::solids::Material;
use crate::units::IBox;

/// Width of the ground each thing gets, in units.
const PLOT: i32 = 92;
/// How far from the facade they stand, in units: beyond the service road.
const AWAY: i32 = 290;
/// Sections per playground.
const EVERY: i32 = 3;

/// Something to play with. Places are in units from the middle of its plot.
type Toy = fn(&mut Plot<'_>);

/// Where one thing stands.
struct Plot<'a> {
    /// The building the playground belongs to.
    parts: &'a mut Parts,
    /// The middle of the plot, on the ground.
    middle: IVec3,
    /// Picks its paint.
    seed: u32,
}

impl Plot<'_> {
    /// Add a box.
    fn add(&mut self, material: Material, x: [i32; 2], y: [i32; 2], z: [i32; 2]) {
        let seed = self.seed;

        self.parts.add(material, self.place(x, y, z), seed);
    }

    /// A box on this plot, in building space.
    fn place(&self, x: [i32; 2], y: [i32; 2], z: [i32; 2]) -> IBox {
        IBox::new(
            x.map(|x| self.middle.x + x),
            y,
            z.map(|z| self.middle.z + z),
        )
    }
}

/// How far playgrounds reach beyond the end of a building of `sections` sections that are `length`
/// long, in units. The last one may have a single section in front of which to stand.
#[must_use]
pub fn overhang(length: i32, sections: i32) -> i32 {
    /// Half the width of all things side by side.
    const HALF: i32 = PLOT * 5 / 2;
    let last = (sections - 1) % EVERY + 1;

    (HALF - last * length / 2).max(0)
}

/// Build all playgrounds.
pub fn build(parts: &mut Parts) {
    // shortcut: none inside bends, where their pieces would overlap; needs a site plan first.
    if !parts.design.playgrounds || parts.design.shape != Shape::Straight {
        return;
    }

    for section in (0..parts.spec.sections).step_by(usize::try_from(EVERY).unwrap_or(1)) {
        let last = (section + EVERY).min(parts.spec.sections);
        let middle = i32::midpoint(parts.section_start(section), parts.section_start(last));
        let seed = parts.seed(90, section, 0);
        add(parts, middle / 2 * 2, seed);
    }
}

/// One playground around `middle`: all things in an order of its own, and a bench on each side.
fn add(parts: &mut Parts, middle: i32, seed: u32) {
    let mut toys: [Toy; 5] = [add_sandbox, add_slide, add_swing, add_frame, add_table];
    let count = i32::try_from(toys.len()).unwrap_or(0);
    for i in 1..toys.len() {
        let other = noise::mix(seed, crate::units::id(i)) as usize % (i + 1);
        toys.swap(i, other);
    }

    for (i, toy) in (0..).zip(toys) {
        let off = i * PLOT - (count - 1) * PLOT / 2;
        toy(&mut Plot {
            parts,
            middle: IVec3::new(middle + off, 0, -AWAY),
            seed: noise::mix(seed, 10 + i.cast_unsigned()),
        });
    }

    for side in [-1, 1] {
        let mut plot = Plot {
            parts,
            middle: IVec3::new(middle + side * PLOT, 0, -AWAY + 56),
            seed,
        };
        plot.add(Material::Wood, [-14, 14], [6, 8], [-3, 3]);
        for x in [[-12, -10], [10, 12]] {
            plot.add(Material::Concrete, x, [0, 6], [-3, 3]);
        }
    }
}

/// Sand in a frame of boards.
fn add_sandbox(plot: &mut Plot<'_>) {
    /// Half its width and depth, with the boards.
    const HALF: [i32; 2] = [32, 24];
    let [w, d] = HALF;
    plot.add(Material::Sand, [4 - w, w - 4], [0, 2], [4 - d, d - 4]);
    for side in [[-d, 4 - d], [d - 4, d]] {
        plot.add(Material::Wood, [-w, w], [0, 4], side);
    }
    for side in [[-w, 4 - w], [w - 4, w]] {
        plot.add(Material::Wood, side, [0, 4], [4 - d, d - 4]);
    }
}

/// A platform on posts with a ladder, and a chute down from it.
fn add_slide(plot: &mut Plot<'_>) {
    /// Height of the platform.
    const HIGH: i32 = 26;
    /// How far the chute reaches.
    const RUN: i32 = 48;
    for x in [[-34, -33], [-23, -22]] {
        for z in [[-6, -5], [5, 6]] {
            plot.add(Material::Metal, x, [0, HIGH + 14], z);
        }
    }
    plot.add(Material::Wood, [-34, -22], [HIGH - 2, HIGH], [-6, 6]);
    plot.add(Material::Bars, [-35, -34], [0, HIGH + 14], [-5, 5]);

    let start = -22;
    let at = |x: i32, y: i32, z: i32| (plot.middle + IVec3::new(x, y, z)).as_vec3();
    let below = at(start, 0, 0);
    let bed = [
        at(start + RUN, 4, -5),
        at(start + RUN, 4, 5),
        at(start, HIGH, 5),
        at(start, HIGH, -5),
    ];
    let sides = [-5, 5].map(|z| {
        [
            at(start, HIGH - 1, z),
            at(start + RUN, 3, z),
            at(start + RUN, 7, z),
            at(start, HIGH + 3, z),
        ]
    });
    plot.parts.add_sheet(Material::Metal, bed, below, 0);
    for corners in sides {
        plot.parts.add_sheet(Material::Tin, corners, below, 0);
    }
    for step in 0..RUN / 4 {
        let x = [start + step * 4, start + step * 4 + 4];
        let y = (HIGH - 2 - step * 2).max(2);
        let layer = plot.place(x, [y, y + 2], [-5, 5]);
        plot.parts.add_stand_in(Material::Metal, layer);
    }
    plot.add(
        Material::Metal,
        [start + RUN - 2, start + RUN - 1],
        [0, 4],
        [-4, 4],
    );
}

/// Two seats hanging from a bar.
fn add_swing(plot: &mut Plot<'_>) {
    /// Height of the bar.
    const HIGH: i32 = 36;
    for x in [[-30, -28], [28, 30]] {
        for z in [[-12, -10], [10, 12]] {
            plot.add(Material::Metal, x, [0, HIGH], z);
        }
        plot.add(Material::Metal, x, [HIGH, HIGH + 2], [-12, 12]);
    }
    plot.add(Material::Metal, [-28, 28], [HIGH, HIGH + 2], [-1, 1]);
    for middle in [-14, 14] {
        for x in [middle - 5, middle + 4] {
            plot.add(Material::Metal, [x, x + 1], [8, HIGH], [0, 1]);
        }
        let seat = [middle - 5, middle + 5];
        plot.add(Material::Wood, seat, [7, 8], [-2, 3]);
    }
}

/// Bars to climb on, in three layers.
fn add_frame(plot: &mut Plot<'_>) {
    /// Distance of the bars.
    const CELL: i32 = 12;
    /// Where they stand.
    const LINES: [i32; 4] = [-18, -6, 6, 18];
    let [first, last] = [LINES[0], LINES[3] + 1];
    for x in LINES {
        for z in LINES {
            plot.add(Material::Wood, [x, x + 1], [0, 3 * CELL], [z, z + 1]);
        }
    }
    for y in (1..4).map(|layer| layer * CELL) {
        for line in LINES {
            plot.add(Material::Wood, [first, last], [y, y + 1], [line, line + 1]);
            for gap in LINES.windows(2) {
                let z = [gap[0] + 1, gap[1]];
                plot.add(Material::Wood, [line, line + 1], [y, y + 1], z);
            }
        }
    }
}

/// A table for table tennis, cast in concrete.
fn add_table(plot: &mut Plot<'_>) {
    plot.add(Material::Concrete, [-22, 22], [10, 12], [-12, 12]);
    for x in [[-16, -12], [12, 16]] {
        plot.add(Material::Concrete, x, [0, 10], [-9, 9]);
    }
    plot.add(Material::Metal, [0, 1], [12, 15], [-13, 13]);
}
