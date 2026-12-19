//! A building as seen from far away: a plain box with a picture on every side.
//!
//! Its walls are flat where the real ones have balconies and bays, which from a few hundred metres
//! away is less than a pixel. Below a house on pillars one can look through, so there the box starts
//! at the first storey, and everything that stands under it is a box of its own, as is all laundry.

use std::sync::Arc;

use glam::{IVec3, Vec3};

use super::bake::{Chunk, Geometry, Vertex};
use super::behind::{self, Behind};
use crate::building::Building;
use crate::catalog::Roof;
use crate::lamps;
use crate::paint::{self, Rgba, Texel};
use crate::solids::sheet::Sheet;
use crate::solids::{Material, Opacity, Solid};
use crate::thumbnail;
use crate::units::{Dir, IBox, VOXEL, float, id, index};

/// What it takes to paint a side: the building, and the rooms its windows show.
type Painting<'a> = (&'a Building, &'a behind::Atlas);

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
    /// What each texel says about the room behind it, see [`behind::far_texel`].
    beside: Vec<[u8; 2]>,
}

impl Atlas {
    /// Add a picture of `size` (in units) whose colour and lamp at the middle of each texel come from
    /// `colour`, along with what it says about the room behind it. Returns its first row.
    fn add(&mut self, size: [i32; 2], colour: impl Fn([i32; 2]) -> ([u8; 4], [u8; 2])) -> i32 {
        let first = self.height();
        let [width, height] = size.map(texels);
        for row in 0..height {
            for col in 0..self.width {
                let (colour, room) = if col < width {
                    colour([col, row].map(|i| i * TEXEL + TEXEL / 2))
                } else {
                    ([0, 0, 0, DARK], [0; 2])
                };
                self.texels.extend(colour);
                self.beside.push(room);
            }
        }

        first
    }

    /// Add single texels without lamps, row by row. Returns the first row.
    fn add_colours(&mut self, colours: impl Iterator<Item = [u8; 3]>) -> i32 {
        let colours: Vec<_> = colours.collect();
        let width = self.width;
        let rows = (id(colours.len()).cast_signed() + width - 1) / width;

        self.add([width * TEXEL, rows * TEXEL], |at| {
            let [col, row] = at.map(|i| i / TEXEL);
            let colour = colours.get(index(row * width + col));
            let [r, g, b] = colour.copied().unwrap_or_default();

            ([r, g, b, DARK], [0; 2])
        })
    }

    /// The middle of the texel with that `number`, of those that start at row `first`.
    fn middle(&self, first: i32, number: i32) -> [f32; 2] {
        let [col, row] = [number % self.width, first + number / self.width].map(float);

        [col + 0.5, row + 0.5]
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
        beside: Vec::new(),
    };
    let rooms = Arc::new(behind::Atlas::of(building));
    let mut far = Geometry::default();
    let foot = if building.design.is_on_pillars() {
        building.design.plinth + building.design.storey_height
    } else {
        0
    };
    let bounds = IBox::new([0, size.x], [foot, size.y], [0, size.z]);
    for dir in [Dir::ZNeg, Dir::ZPos, Dir::Up, Dir::XNeg, Dir::XPos] {
        if dir.axis() != 0 || !building.is_closed() {
            add_side(&mut far, &mut atlas, (building, &rooms), (dir, bounds));
        }
    }
    let below = IBox::new([0, size.x], [0, foot], [0, size.z]);
    let standing = below_house(building, below);
    add_boxes(
        &mut far,
        &mut atlas,
        building,
        standing.chain(laundry(building)),
    );
    add_sheets(&mut far, &mut atlas, building);

    let width = atlas.width;
    let mut chunk = Chunk {
        solid: far,
        open: Geometry::default(),
        glazing: Geometry::default(),
        size: [atlas.width, atlas.height()].map(i32::cast_unsigned),
        texels: atlas.texels,
        behind: Some(Behind::far(rooms, atlas.beside)),
    };
    if behind::size(&chunk).is_none() {
        chunk.behind = None;
    }
    let design = &building.design;
    let beside = if chunk.behind.is_some() { width } else { 0 };
    let place = [foot - design.plinth, design.storey_height, beside].map(float);
    for vertex in &mut chunk.solid.vertices {
        vertex.place = place;
    }

    chunk
}

/// How many texels `units` take up.
const fn texels(units: i32) -> i32 {
    (units + TEXEL - 1) / TEXEL
}

/// Add the side `dir` of the box `bounds`, one rectangle per straight piece of the building.
fn add_side(
    far: &mut Geometry,
    atlas: &mut Atlas,
    (building, rooms): Painting<'_>,
    (dir, bounds): (Dir, IBox),
) {
    let axis = dir.axis();
    let [u, v] = dir.tangents();
    let foot = bounds.min[v];
    let plane = if dir.positive() { bounds.max[axis] } else { 0 };
    let first = atlas.add([bounds.max[u], bounds.max[v] - foot], |[along, up]| {
        around((building, rooms), (dir, plane), [along, foot + up])
    });
    let mut lines = vec![0];
    if u == 0 {
        lines.extend(building.bend.kinks());
    }
    lines.push(bounds.max[u]);

    for piece in lines.windows(2) {
        let corners = [[0, 0], [1, 0], [1, 1], [0, 1]].map(|[a, b]| {
            let at = [piece[a], [foot, bounds.max[v]][b]];
            let mut corner = IVec3::ZERO;
            corner[axis] = if dir.positive() { bounds.max[axis] } else { 0 };
            corner[u] = at[0];
            corner[v] = at[1];
            (corner, [at[0], at[1] - foot])
        });
        let x = if u == 0 { piece[0] } else { corners[0].0.x };
        add_quad(far, building, (dir, x), corners, first);
    }
}

/// Every box within `space` that one cannot see through, as far as it is in there. Not the stairs,
/// which are behind walls.
fn below_house(building: &Building, space: IBox) -> impl Iterator<Item = (&Solid, IBox)> {
    let is_seen = |solid: &&Solid| {
        solid.material.opacity() != Opacity::Cutout
            && !matches!(solid.material, Material::Stair | Material::Leaf)
    };
    let solids = building.solids.iter().filter(is_seen);

    solids.filter_map(move |solid| Some((solid, solid.bounds.intersect(&space)?)))
}

/// All laundry, which hangs too far from the facade to be a part of its picture.
fn laundry(building: &Building) -> impl Iterator<Item = (&Solid, IBox)> {
    let solids = building.solids.iter();
    let own = solids.filter(|solid| solid.material == Material::Laundry);

    own.map(|solid| (solid, solid.bounds))
}

/// Add `boxes`, as large as given, each side in a single colour.
fn add_boxes<'a>(
    far: &mut Geometry,
    atlas: &mut Atlas,
    building: &Building,
    boxes: impl Iterator<Item = (&'a Solid, IBox)>,
) {
    let sides = boxes.flat_map(|(solid, bounds)| Dir::ALL.map(|dir| (solid, bounds, dir)));
    // The edges of doors are too thin to be seen.
    let sides = sides.filter(|(_, bounds, dir)| {
        let [u, v] = dir.tangents();
        bounds.size()[u].min(bounds.size()[v]) > 1
    });
    let sides: Vec<_> = sides.collect();
    let first = atlas.add_colours(sides.iter().map(|(solid, bounds, dir)| {
        let middle = (bounds.min + bounds.max) / 2;
        colour_of(building, (solid, *dir), middle)
    }));

    for (i, (_, bounds, dir)) in (0..).zip(sides) {
        let middle = atlas.middle(first, i);
        let [u, v] = dir.tangents();
        let corners = [[false, false], [true, false], [true, true], [false, true]].map(|[a, b]| {
            let pick = |high: bool, axis: usize| if high { bounds.max } else { bounds.min }[axis];
            let mut corner = IVec3::ZERO;
            corner[dir.axis()] = pick(dir.positive(), dir.axis());
            corner[u] = pick(a, u);
            corner[v] = pick(b, v);
            (building.bend.to_world(corner.as_vec3()), middle)
        });
        let normal = building
            .bend
            .normal_to_world(float(bounds.min.x), dir.step().as_vec3());
        add(far, corners, normal, texel_around(middle));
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
    let first = atlas.add_colours(sheets.iter().map(|sheet| {
        let bounds = sheet.solid.bounds;
        let middle = (bounds.min + bounds.max) / 2;
        colour_of(building, (&sheet.solid, Sheet::DIR), middle)
    }));

    for (i, sheet) in (0..).zip(sheets) {
        let middle = atlas.middle(first, i);
        let vertices = sheet.corners.map(|c| (building.bend.to_world(c), middle));
        let normal = building
            .bend
            .normal_to_world(sheet.middle().x, sheet.normal);
        add(far, vertices, normal, texel_around(middle));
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

/// The texel whose middle is at `middle`, from corner to corner.
fn texel_around([u, v]: [f32; 2]) -> [f32; 4] {
    [u - 0.5, v - 0.5, u + 0.5, v + 0.5]
}

/// The colour of the side `dir` of a box at `cell`.
fn colour_of(building: &Building, (solid, dir): (&Solid, Dir), cell: IVec3) -> [u8; 3] {
    let texel = Texel {
        building,
        solid,
        dir,
        room: None,
        cell,
        size: VOXEL,
        part: None,
    };
    let Rgba([r, g, b, _]) = paint::texel(&texel, |_| false);

    [r, g, b]
}

/// What one sees at a place on one side of the building, if anything.
type Seen<'a> = Option<([u8; 3], &'a Solid)>;

/// The colour around a place on the side `dir` of the building, whose plane lies at `plane`, and its
/// lamp: four looks, or details would come and go at random. Then what it says about the room
/// behind it, see [`behind::far_texel`].
fn around(
    (building, rooms): Painting<'_>,
    (dir, plane): (Dir, i32),
    [u, v]: [i32; 2],
) -> ([u8; 4], [u8; 2]) {
    let off = TEXEL / 4;
    let looks = [[-off, -off], [off, -off], [-off, off], [off, off]]
        .map(|[a, b]| thumbnail::look(building, dir, [u + a, v + b]));
    let [red, green, blue] = average(looks);
    let room = window(looks).map_or([0; 2], |window| {
        behind::far_texel(building, rooms, (window, dir, plane), (u, TEXEL))
    });

    ([red, green, blue, lamp(building, looks)], room)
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

/// The lamp behind what `looks` see, if any of it is a window, else [`DARK`]. If more of it had to be,
/// the corners of windows would be dark and lit ones look like crosses.
fn lamp(building: &Building, looks: [Seen<'_>; 4]) -> u8 {
    window(looks).map_or(DARK, |window| lamps::behind(building, window))
}

/// The first window or balcony door that `looks` see, if any.
fn window(looks: [Seen<'_>; 4]) -> Option<&Solid> {
    let seen = looks.into_iter().flatten().map(|(_, solid)| solid);
    let mut windows =
        seen.filter(|s| matches!(s.material, Material::Window | Material::BalconyDoor));

    windows.next()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec::{Kind, Spec, Wear};

    /// Whether a side of `far` that looks at the street or away from it covers the place `p`.
    fn is_covered(far: &Geometry, p: Vec3) -> bool {
        far.vertices.as_chunks::<4>().0.iter().any(|side| {
            let corners = side.map(|v| v.position);
            let low = corners.into_iter().fold(Vec3::MAX, Vec3::min);
            let high = corners.into_iter().fold(Vec3::MIN, Vec3::max);

            side[0].normal.z.abs() > 0.9
                && p.truncate().cmpge(low.truncate()).all()
                && p.truncate().cmple(high.truncate()).all()
        })
    }

    #[test]
    fn one_can_look_between_pillars_from_afar() {
        for (seed, is_open) in [(17, true), (3, false)] {
            let building = Building::generate(Spec::usual(Kind::HdbSlab, seed));
            let far = chunk(&building).solid;
            let covered = |x: i32, y: i32| {
                let p = IVec3::new(x, y, 0).as_vec3();
                is_covered(&far, building.bend.to_world(p))
            };

            assert_eq!(building.design.is_on_pillars(), is_open);
            assert_eq!(covered(50, 25), !is_open, "below the slab");
            assert!(covered(97, 25), "a pillar, or a wall");
            assert!(covered(315, 25), "the stairs");
            assert!(covered(50, 60), "the first storey");
        }
    }

    #[test]
    fn laundry_hangs_before_the_facade_from_afar() {
        for (wear, has_laundry) in [(Wear::Worn, true), (Wear::New, false)] {
            let building = Building::generate(Spec {
                wear,
                ..Spec::usual(Kind::HdbSlab, 3)
            });
            let far = chunk(&building).solid;
            let reach = far.vertices.iter().map(|v| {
                let p = building.bend.to_local(v.position);
                p.z - float(building.depth())
            });

            assert_eq!(reach.fold(0.0, f32::max) > 20.0, has_laundry, "{wear:?}");
        }
    }

    #[test]
    fn windows_of_stairwells_keep_their_corners() {
        let building = Building::generate(Spec::usual(Kind::Khrushchyovka, 17));
        let far = chunk(&building);
        let width = far.size[0] as usize;
        let lamps: Vec<u8> = far.texels.iter().skip(3).step_by(4).copied().collect();
        let is_window = |x: usize, y: usize| {
            let lamp = lamps.get(y * width + x);
            lamp.is_some_and(|lamp| (lamps::STAIRS..DARK).contains(lamp))
        };
        // A dark texel with windows on two sides that meet is a corner that was cut off.
        let is_cut = |x: usize, y: usize| {
            let aside = is_window(x - 1, y) || is_window(x + 1, y);
            let above = is_window(x, y - 1) || is_window(x, y + 1);

            !is_window(x, y) && aside && above
        };
        let places =
            (1..far.size[1] as usize - 1).flat_map(|y| (1..width - 1).map(move |x| (x, y)));
        let cut = places.filter(|(x, y)| is_cut(*x, *y)).count();

        // No balcony door stands beside these windows, so they are plain rectangles.
        assert_eq!(cut, 0);
    }

    #[test]
    fn it_covers_the_building() {
        // Of the slab also one without pillars. A plain box cannot show the steps of the house over the
        // motorway, which is not in the city.
        let kinds = Kind::ALL.into_iter().filter(|k| *k != Kind::Schlangenbader);
        let seeds = kinds.map(|kind| (kind, 17));
        let houses = seeds.chain([(Kind::HdbSlab, 3)]);
        let houses: Vec<_> = houses
            .map(|(kind, seed)| Building::generate(Spec::usual(kind, seed)))
            .collect();
        for (_, building) in houses.iter().flat_map(Building::blocks) {
            let kind = building.spec.kind;
            let far = chunk(building);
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
