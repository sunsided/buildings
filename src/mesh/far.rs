//! A building as seen from far away: a plain box with a picture on every side.
//!
//! Its walls are flat where the real ones have balconies and bays, which from a few hundred metres
//! away is less than a pixel.

use glam::{IVec3, Vec3};

use super::bake::{Chunk, Geometry, Vertex};
use crate::building::Building;
use crate::catalog::Roof;
use crate::lamps;
use crate::paint::{self, Rgba, Texel};
use crate::solids::sheet::Sheet;
use crate::solids::{Material, Solid};
use crate::thumbnail;
use crate::units::{Dir, VOXEL, float, id, index};

/// Edge length of a texel, in units.
const TEXEL: i32 = 8;

/// Alpha of texels that are no window; that of the others is the number of the lamp behind it, see
/// [`crate::lamps`].
const DARK: u8 = 255;

/// The pictures, one above the other in one texture.
struct Atlas {
    /// Its width, in texels.
    width: i32,
    /// The finished rows.
    texels: Vec<u8>,
}

impl Atlas {
    /// Add a picture of `size` (in units) whose colour and lamp at the middle of each texel come from
    /// `colour`. Returns its first row.
    fn add(&mut self, size: [i32; 2], colour: impl Fn([i32; 2]) -> [u8; 4]) -> i32 {
        let first = self.height();
        let [width, height] = size.map(texels);
        for row in 0..height {
            for col in 0..self.width {
                let colour = if col < width {
                    colour([col, row].map(|i| i * TEXEL + TEXEL / 2))
                } else {
                    [0, 0, 0, DARK]
                };
                self.texels.extend(colour);
            }
        }

        first
    }

    /// How many rows there are.
    fn height(&self) -> i32 {
        id(self.texels.len()).cast_signed() / (4 * self.width)
    }
}

/// Build that of `building`.
#[must_use]
pub fn chunk(building: &Building) -> Chunk {
    // Pitched roofs and domes come on top.
    let height = if matches!(building.design.roof, Roof::Hip | Roof::Dome) {
        building.top()
    } else {
        building.crown()
    };
    let size = IVec3::new(building.length(), height, building.depth());
    let mut atlas = Atlas {
        width: texels(size.x.max(size.z)),
        texels: Vec::new(),
    };
    let mut far = Geometry::default();
    for dir in [Dir::ZNeg, Dir::ZPos, Dir::Up, Dir::XNeg, Dir::XPos] {
        if dir.axis() != 0 || !building.is_closed() {
            add_side(&mut far, &mut atlas, building, (dir, size));
        }
    }
    add_sheets(&mut far, &mut atlas, building);

    Chunk {
        solid: far,
        open: Geometry::default(),
        glazing: Geometry::default(),
        size: [atlas.width, atlas.height()].map(i32::cast_unsigned),
        texels: atlas.texels,
    }
}

/// How many texels `units` take up.
const fn texels(units: i32) -> i32 {
    (units + TEXEL - 1) / TEXEL
}

/// Add the side `dir` of a box of `size`, one rectangle per straight piece of the building.
fn add_side(far: &mut Geometry, atlas: &mut Atlas, building: &Building, (dir, size): (Dir, IVec3)) {
    let axis = dir.axis();
    let [u, v] = dir.tangents();
    let first = atlas.add([size[u], size[v]], |at| around(building, dir, at));
    let mut lines = vec![0];
    if u == 0 {
        lines.extend(building.bend.kinks());
    }
    lines.push(size[u]);

    for piece in lines.windows(2) {
        let corners = [[0, 0], [1, 0], [1, 1], [0, 1]].map(|[a, b]| {
            let at = [piece[a], [0, size[v]][b]];
            let mut corner = IVec3::ZERO;
            corner[axis] = if dir.positive() { size[axis] } else { 0 };
            corner[u] = at[0];
            corner[v] = at[1];
            (corner, at)
        });
        let x = if u == 0 { piece[0] } else { corners[0].0.x };
        add_quad(far, building, (dir, x), corners, first);
    }
}

/// Add a rectangle that looks in direction `dir` of the segment at `x`. Its corners come with their
/// places in its picture, in units, which starts at row `first`.
fn add_quad(
    far: &mut Geometry,
    building: &Building,
    (dir, x): (Dir, i32),
    corners: [(IVec3, [i32; 2]); 4],
    first: i32,
) {
    let normal = building
        .bend
        .normal_to_world(float(x), dir.step().as_vec3());
    let low = corners[0].1;
    let high = corners[2].1;
    let texel = |at: [i32; 2]| at.map(|i| float(i) / float(TEXEL));
    let [[u0, v0], [u1, v1]] = [texel(low), texel(high)];
    let row = float(first);
    let area = [u0, v0 + row, u1, v1 + row];
    let vertices = corners.map(|(corner, at)| {
        let [u, v] = texel(at);
        (building.bend.to_world(corner.as_vec3()), [u, v + row])
    });

    add(far, vertices, normal, area);
}

/// Add pitched roofs and domes, each piece in a single colour.
fn add_sheets(far: &mut Geometry, atlas: &mut Atlas, building: &Building) {
    let outside = building.sheets.iter().filter(|s| !s.inside);
    let sheets: Vec<&Sheet> = outside.collect();
    let rows = (id(sheets.len()).cast_signed() + atlas.width - 1) / atlas.width;
    let width = atlas.width;
    let first = atlas.add([width * TEXEL, rows * TEXEL], |at| {
        let [col, row] = at.map(|i| i / TEXEL);
        let sheet = sheets.get(index(row * width + col));
        let [r, g, b] = sheet.map_or([0; 3], |sheet| colour_of(building, sheet));

        [r, g, b, DARK]
    });

    for (i, sheet) in (0..).zip(sheets) {
        let [u, v] = [i % width, first + i / width].map(float);
        let middle = [u + 0.5, v + 0.5];
        let vertices = sheet.corners.map(|c| (building.bend.to_world(c), middle));
        let normal = building
            .bend
            .normal_to_world(sheet.middle().x, sheet.normal);
        add(far, vertices, normal, [u, v, u + 1.0, v + 1.0]);
    }
}

/// Add four corners in the world with their texels.
fn add(far: &mut Geometry, corners: [(Vec3, [f32; 2]); 4], normal: Vec3, area: [f32; 4]) {
    let base = id(far.vertices.len());
    far.vertices.extend(corners.map(|(position, texel)| Vertex {
        position,
        normal,
        texel,
        area,
        place: [0.0; 3],
        record: 0.0,
        lamp: lamps::NONE,
    }));
    far.indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
}

/// The colour of a piece of roof, in its middle.
fn colour_of(building: &Building, sheet: &Sheet) -> [u8; 3] {
    let bounds = sheet.solid.bounds;
    let texel = Texel {
        building,
        solid: &sheet.solid,
        dir: Sheet::DIR,
        room: None,
        cell: (bounds.min + bounds.max) / 2,
        size: VOXEL,
        part: None,
    };
    let Rgba([r, g, b, _]) = paint::texel(&texel, |_| false);

    [r, g, b]
}

/// What one sees at a place on one side of the building, if anything.
type Seen<'a> = Option<([u8; 3], &'a Solid)>;

/// The colour around a place on one side of the building, and its lamp: four looks, or details would
/// come and go at random.
fn around(building: &Building, dir: Dir, [u, v]: [i32; 2]) -> [u8; 4] {
    let off = TEXEL / 4;
    let looks = [[-off, -off], [off, -off], [-off, off], [off, off]]
        .map(|[a, b]| thumbnail::look(building, dir, [u + a, v + b]));
    let [red, green, blue] = average(looks);

    [red, green, blue, lamp(building, looks)]
}

/// The average colour of some `looks`.
fn average(looks: [Seen<'_>; 4]) -> [u8; 3] {
    /// What is open: a passage, or beside a narrower part.
    const NOTHING: [u8; 3] = [40, 42, 46];
    let colours = looks.map(|look| look.map_or(NOTHING, |(colour, _)| colour));

    [0, 1, 2].map(|i| {
        let sum: u16 = colours.iter().map(|colour| u16::from(colour[i])).sum();
        u8::try_from(sum / 4).unwrap_or(u8::MAX)
    })
}

/// The lamp behind what `looks` see, if at least half of it is a window, else [`DARK`].
fn lamp(building: &Building, looks: [Seen<'_>; 4]) -> u8 {
    let seen = looks.iter().flatten().map(|(_, solid)| *solid);
    let windows = seen.filter(|s| matches!(s.material, Material::Window | Material::BalconyDoor));
    let windows: Vec<&Solid> = windows.collect();

    match windows[..] {
        [first, _, ..] => lamps::behind(building, first),
        _ => DARK,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec::{Kind, Spec};

    #[test]
    fn it_covers_the_building() {
        for kind in Kind::ALL {
            let building = Building::generate(Spec::usual(kind, 17));
            let far = chunk(&building);
            let high = far.solid.vertices.iter().map(|v| v.position.y);
            let high = high.fold(0.0, f32::max);
            let top = crate::units::metres(building.crown());

            assert!((high - top).abs() < 1.0, "{kind:?}: {high} of {top} m");
            assert!(far.solid.indices.len() < 30_000, "{kind:?}");
            assert!(
                far.size.iter().all(|s| *s <= 2048),
                "{kind:?}: {:?}",
                far.size
            );
            assert_eq!(id(far.texels.len()), far.size[0] * far.size[1] * 4);
            let dark = far.texels.chunks(4).filter(|t| t[..3] == [40, 42, 46]);
            assert!(dark.count() * 40 < far.texels.len(), "{kind:?} has holes");
        }
    }
}
