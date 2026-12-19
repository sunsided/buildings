//! House number plates: boxes of milk glass beside the street doors, lit from inside at night. Only German
//! houses have them; what others have is in `fittings.rs`.
//!
//! They hang in front of the facade on their own, so they are the same however the house behind them is
//! drawn.

use game_toolkit::prelude::{Graphics, MaterialId, MeshId, MeshInstance, Painter};
use glam::{IVec3, Mat4};

use super::materials::{PLATE, still};
use super::{fittings, lanterns};
use crate::building::{Building, OpeningKind};
use crate::noise;
use crate::units::float;

/// The length of a dot of the number, in metres. `plate.wgsl` has the same number, and those of [`SIZE`].
const DOT: f32 = 0.034;
/// Half the width and height of a plate, and how far it stands out, in metres.
const SIZE: [f32; 3] = [9.0 * DOT, 4.5 * DOT, 0.07];
/// From the door to the middle of its plate, and from the top of the door down to it, in units.
const BESIDE: [i32; 2] = [8, 5];
/// The space it takes up on the wall around its middle, in units.
const HALF: [i32; 2] = [5, 3];
/// What is told apart by [`Plate::lamp`], as few as a shader can count.
const LAMPS: u32 = 4096;

/// Where a plate hangs, and what it is like.
#[derive(Copy, Clone, Debug)]
pub(super) struct Plate {
    /// From its mesh to the world.
    pub place: Mat4,
    /// The number on it: the last four digits of the seed.
    pub number: u32,
    /// Its lamp, from 0 up: `plate_light` in `lamps.wgsl` works out with it whether the tube is failing.
    pub lamp: u32,
    /// The number of the house as that wants it, see [`super::number_for_lamps`].
    pub house: f32,
    /// The share of its pixels to draw.
    pub share: f32,
}

/// All plates in reach.
pub(super) struct Plates {
    /// Where they are.
    shown: Vec<Plate>,
    /// One of them, its back to the wall at the origin.
    mesh: MeshId,
    /// Glass with a number on it.
    material: MaterialId,
}

impl Plates {
    /// Put them up for `building`.
    pub fn new(gfx: &mut Graphics, building: &Building) -> Self {
        let [width, height, depth] = SIZE;
        let glass = ([-width, -height, -depth], [width, height, 0.0], 1.0);
        let (vertices, indices) = lanterns::boxes(&[glass]);

        Self {
            shown: of(building),
            mesh: gfx.create_mesh(&vertices, &indices),
            material: gfx.create_material(&still("plate", PLATE)),
        }
    }

    /// Put up these `plates` instead.
    pub fn replace(&mut self, plates: Vec<Plate>) {
        self.shown = plates;
    }

    /// Draw them all.
    pub fn draw(&self, painter: &mut Painter<'_>) {
        for plate in &self.shown {
            let [number, lamp] = [plate.number, plate.lamp].map(|n| float(n.cast_signed()));
            let instance = MeshInstance::new(plate.place.to_cols_array_2d(), [1.0; 4]);
            let instance = instance.with_params([plate.share, number, lamp, plate.house]);
            painter.mesh_ex(self.mesh, instance, self.material);
        }
    }
}

/// The plates of a single `building`: one beside each street door where its region has them, see
/// [`fittings::has_plates`]. All of its blocks have its number.
pub(super) fn of(building: &Building) -> Vec<Plate> {
    if !fittings::has_plates(building.spec.kind) {
        return Vec::new();
    }

    let blocks = building.blocks();
    let number = building.spec.seed % 10_000;

    blocks
        .flat_map(|(_, block)| of_block(block).into_iter())
        .map(|plate| Plate { number, ..plate })
        .collect()
}

/// Those of the first block of `building`.
fn of_block(building: &Building) -> Vec<Plate> {
    let doors = building.openings.iter();
    let doors = doors.filter(|o| o.kind == OpeningKind::StreetDoor);
    let seed = building.spec.seed;

    (0..)
        .zip(doors)
        .map(|(number, door)| {
            let [beside, below] = BESIDE;
            let middle = IVec3::new(door.x[1] + beside, door.y[1] - below, -door.out);

            Plate {
                place: building.bend.frame(on_wall(building, middle).as_vec3()),
                number: seed % 10_000,
                lamp: noise::mix(noise::mix(seed, 81), number) % LAMPS,
                house: super::number_for_lamps(1),
                share: 1.0,
            }
        })
        .collect()
}

/// `middle`, moved out of the facade until nothing is in the way: some have cladding.
fn on_wall(building: &Building, middle: IVec3) -> IVec3 {
    let [half_x, half_y] = HALF;
    let is_free = |at: &IVec3| {
        let cells = (-half_y..half_y).flat_map(|y| (-half_x..half_x).map(move |x| [x, y]));
        let mut cells = cells.map(|[x, y]| *at + IVec3::new(x, y, -1));
        cells.all(|cell| !building.is_opaque(cell))
    };

    (0..8)
        .map(|out| middle - IVec3::Z * out)
        .find(is_free)
        .unwrap_or(middle)
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::*;
    use crate::plan::RoomKind;
    use crate::spec::{Kind, Spec};
    use crate::units::id;

    #[test]
    fn plates_hang_on_the_wall_of_every_building_that_has_them() {
        for kind in Kind::ALL {
            if !fittings::has_plates(kind) {
                assert!(of(&Building::generate(Spec::usual(kind, 17))).is_empty());
                continue;
            }

            let building = Building::generate(Spec::usual(kind, 17));
            let blocks: Vec<_> = building.blocks().map(|(_, block)| block).collect();
            let with_stairs = blocks
                .iter()
                .filter(|block| block.design.section.has(RoomKind::Stair));
            let entrances: i32 = with_stairs.map(|block| block.spec.sections).sum();
            assert_eq!(id(of(&building).len()).cast_signed(), entrances, "{kind:?}");
            let plates = blocks
                .iter()
                .flat_map(|block| of_block(block).into_iter().map(move |plate| (block, plate)));
            for (block, plate) in plates {
                let [width, height, _] = SIZE;
                for [x, y] in [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]] {
                    let is_wall = |z: f32| {
                        let corner = Vec3::new(x * width, y * height, z);
                        let p = block.bend.to_local(plate.place.transform_point3(corner));
                        block.is_opaque(p.floor().as_ivec3())
                    };
                    assert!(is_wall(0.02) && !is_wall(-0.02), "{kind:?}: {plate:?}");
                }
            }
        }
    }

    #[test]
    fn the_shader_knows_the_size_of_a_plate() {
        let shader = include_str!("../plate.wgsl");
        let [width, height, depth] = SIZE;
        let dots = [width, height].map(|half| half * 2.0 / DOT);
        for line in [
            format!("const DOT: f32 = {DOT};"),
            format!("vec2<f32>({:.1}, {:.1});", dots[0], dots[1]),
            format!("const DEPTH: f32 = {depth};"),
        ] {
            assert!(shader.contains(&line), "{line}");
        }
    }

    /// The light of a tube only changes from one step of time to the next. A flash takes two changes, so
    /// steps that are long enough keep them below three per second.
    #[test]
    fn failing_tubes_flash_less_than_three_times_per_second() {
        let shader = include_str!("../lamps.wgsl");
        let (_, rest) = shader.split_once("const STEP: f32 = ").unwrap_or_default();
        let (step, _) = rest.split_once(';').unwrap_or_default();
        let step: f32 = step.parse().unwrap_or_default();

        assert!(step * 2.0 > 1.0 / 3.0, "{step}");
        assert_eq!(shader.matches("scene.eye_time.w / STEP").count(), 1);
    }
}
