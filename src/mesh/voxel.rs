//! Cube surfaces: the zone is filled into a voxel grid, and equal neighbouring cube faces are
//! joined to rectangles.

use glam::IVec3;

use super::{Face, Zone, hollow};
use crate::building::Building;
use crate::solids::Opacity;
use crate::units::{Dir, IBox, Rect, VOXEL, index};

/// Marks an empty cell, or one outside any room.
const NONE: u32 = u32::MAX;

/// The visible faces of `zone`.
pub(super) fn faces(building: &Building, zone: Zone) -> Vec<Face> {
    let grid = Grid::fill(building, zone);
    let mut faces = Vec::new();
    for dir in Dir::ALL {
        let axis = dir.axis();
        for layer in grid.cells.min[axis]..grid.cells.max[axis] {
            grid.add_layer(dir, layer, &mut faces);
        }
    }

    faces
}

/// A zone as voxels. Coordinates are in voxels.
struct Grid<'a> {
    /// The building.
    building: &'a Building,
    /// Shows the outside rather than rooms.
    outside: bool,
    /// The voxels whose faces count.
    cells: IBox,
    /// The stored voxels: `cells` and their neighbours.
    stored: IBox,
    /// The solid in each stored voxel.
    solids: Vec<u32>,
    /// The room around each stored voxel.
    rooms: Vec<u32>,
    /// See [`hollow`].
    hollow: Vec<IBox>,
}

impl<'a> Grid<'a> {
    /// Fill a grid with the boxes and rooms of `zone`.
    fn fill(building: &'a Building, zone: Zone) -> Self {
        let outside = matches!(zone, Zone::Outside { .. });
        let region = zone.region(building);
        let touching = building.index.touching(&region.grown(VOXEL));
        // The outside regions are generous; only go as far as there is something.
        let bounds = touching.iter().map(|&i| building.solids[i as usize].bounds);
        let filled = bounds
            .reduce(|a, b| a.union(&b))
            .and_then(|b| b.intersect(&region));
        let cells = voxels(&filled.unwrap_or(IBox::new([0, 0], [0, 0], [0, 0])));
        let stored = cells.grown(1);
        let size = stored.size();
        let count = index(size.x * size.y * size.z);
        let mut grid = Self {
            building,
            outside,
            cells,
            stored,
            solids: vec![NONE; count],
            rooms: vec![NONE; count],
            hollow: hollow(building),
        };

        for i in touching {
            let bounds = voxels(&building.solids[i as usize].bounds);
            grid.paint(&bounds, |grid, at| grid.solids[at] = i);
        }

        let own = zone.rooms(building);
        for (i, room) in (0..).zip(&building.rooms) {
            if outside || own.contains(&i) {
                for volume in &room.volumes {
                    grid.paint(&room_voxels(volume), |grid, at| grid.rooms[at] = i);
                }
            }
        }

        grid
    }

    /// Call `set` for every stored voxel of `bounds`.
    fn paint(&mut self, bounds: &IBox, set: impl Fn(&mut Self, usize)) {
        let Some(IBox { min, max }) = bounds.intersect(&self.stored) else {
            return;
        };
        for y in min.y..max.y {
            for z in min.z..max.z {
                let start = self.slot(IVec3::new(min.x, y, z));
                for at in start..start + index(max.x - min.x) {
                    set(self, at);
                }
            }
        }
    }

    /// The position of a stored voxel.
    fn slot(&self, p: IVec3) -> usize {
        let size = self.stored.size();
        let p = p - self.stored.min;
        index((p.y * size.z + p.z) * size.x + p.x)
    }

    /// Whether the cell `p` is closed in, see [`hollow`].
    fn is_hollow(&self, p: IVec3) -> bool {
        let mut passages = self.building.passages.iter();

        self.hollow.iter().any(|hollow| hollow.contains(p))
            && !passages.any(|passage| passage.contains(p))
    }

    /// How light passes a solid.
    fn opacity(&self, solid: u32) -> Opacity {
        self.building.solids[solid as usize].material.opacity()
    }

    /// The solid and room (or [`NONE`]) of the cube face of voxel `p` towards `dir`, if visible.
    fn face(&self, p: IVec3, dir: Dir) -> Option<[u32; 2]> {
        let solid = self.solids[self.slot(p)];
        if solid == NONE {
            return None;
        }

        let next = p + dir.step();
        let front = self.solids[self.slot(next)];
        let covered = front != NONE
            && (self.opacity(front) == Opacity::Opaque || self.opacity(solid) != Opacity::Opaque);
        if covered {
            return None;
        }

        let room = self.rooms[self.slot(next)];
        let wanted = if self.outside {
            room == NONE && !self.is_hollow(next * VOXEL)
        } else {
            room != NONE
        };
        wanted.then_some([solid, room])
    }

    /// Add the joined faces of one layer of voxels.
    fn add_layer(&self, dir: Dir, layer: i32, out: &mut Vec<Face>) {
        let [u, v] = dir.tangents();
        let low = [self.cells.min[u], self.cells.min[v]];
        let size = [self.cells.max[u] - low[0], self.cells.max[v] - low[1]];
        let mut mask = Vec::with_capacity(index(size[0] * size[1]));
        for b in 0..size[1] {
            for a in 0..size[0] {
                let mut p = IVec3::splat(layer);
                p[u] = low[0] + a;
                p[v] = low[1] + b;
                mask.push(self.face(p, dir));
            }
        }

        let plane = (layer + i32::from(dir.positive())) * VOXEL;
        for ([solid, room], rect) in join(&mut mask, size) {
            let shifted = |p: [i32; 2]| [(p[0] + low[0]) * VOXEL, (p[1] + low[1]) * VOXEL];
            out.push(Face {
                solid,
                dir,
                plane,
                rect: Rect {
                    min: shifted(rect.min),
                    max: shifted(rect.max),
                },
                room: (room != NONE).then_some(room),
            });
        }
    }
}

/// `bounds` in voxels, covering it fully.
fn voxels(bounds: &IBox) -> IBox {
    let IBox { min, max } = bounds.to_voxels();
    IBox {
        min: min / VOXEL,
        max: max / VOXEL,
    }
}

/// The voxels starting inside a room's volume, which may have odd bounds.
fn room_voxels(volume: &IBox) -> IBox {
    let up = |p: IVec3| (p + VOXEL - 1).div_euclid(IVec3::splat(VOXEL));
    IBox {
        min: up(volume.min),
        max: up(volume.max),
    }
}

/// Take equal cells out of `mask` as rectangles, as wide and then as high as they go.
fn join<T: Copy + PartialEq>(mask: &mut [Option<T>], size: [i32; 2]) -> Vec<(T, Rect)> {
    let at = |a: i32, b: i32| index(b * size[0] + a);
    let mut found = Vec::new();
    for b in 0..size[1] {
        for a in 0..size[0] {
            let Some(key) = mask[at(a, b)] else {
                continue;
            };
            let same = |cell: &Option<T>| *cell == Some(key);
            let a_end = (a..size[0])
                .find(|&x| !same(&mask[at(x, b)]))
                .unwrap_or(size[0]);
            let row_fits = |y: &i32| {
                mask[at(a, *y)..at(a, *y) + index(a_end - a)]
                    .iter()
                    .all(same)
            };
            let b_end = (b..size[1]).find(|y| !row_fits(y)).unwrap_or(size[1]);
            for y in b..b_end {
                mask[at(a, y)..at(a, y) + index(a_end - a)].fill(None);
            }

            found.push((
                key,
                Rect {
                    min: [a, b],
                    max: [a_end, b_end],
                },
            ));
        }
    }

    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joining_covers_every_cell_once() {
        let drawing = ["aab.", "aab.", "cabb"];
        let cells = drawing.iter().flat_map(|row| row.chars());
        let mut mask: Vec<Option<char>> = cells.map(|c| (c != '.').then_some(c)).collect();
        let rects = join(&mut mask, [4, 3]);

        let area = |r: &Rect| (r.max[0] - r.min[0]) * (r.max[1] - r.min[1]);
        assert_eq!(rects.iter().map(|(_, r)| area(r)).sum::<i32>(), 10);
        assert_eq!(
            rects[0],
            (
                'a',
                Rect {
                    min: [0, 0],
                    max: [2, 2]
                }
            )
        );
    }
}
