//! Exact surfaces: every face of every box, minus what other boxes hide.

use super::{Face, Zone, hollow, project};
use crate::building::Building;
use crate::solids::pillars::is_pillar;
use crate::solids::{Opacity, Solid};
use crate::units::{Dir, IBox, Rect};

/// The visible faces of `zone`.
pub(super) fn faces(building: &Building, zone: Zone) -> Vec<Face> {
    let region = zone.region(building);
    let scene = Scene {
        building,
        zone,
        region,
        rooms: rooms_around(building, zone, &region),
        hollow: hollow(building),
    };

    let mut faces = Vec::new();
    let real = |i: &u32| !building.solids[*i as usize].stands_in;
    for solid in building.index.touching(&region).into_iter().filter(real) {
        for dir in Dir::ALL {
            scene.add_faces(solid, dir, &mut faces);
        }
    }

    faces
}

/// Rooms whose volumes may touch the region: those of the zone, none if it has none, or for the
/// outside all that have to be left out.
fn rooms_around(building: &Building, zone: Zone, region: &IBox) -> Vec<(u32, IBox)> {
    let own = zone.rooms(building);
    let outside = matches!(zone, Zone::Outside { .. });
    let reach = region.grown(1);
    let mut rooms = Vec::new();
    for (i, room) in (0..).zip(&building.rooms) {
        if !outside && !own.contains(&i) {
            continue;
        }

        let near = room
            .volumes
            .iter()
            .filter(|v| v.intersect(&reach).is_some());
        rooms.extend(near.map(|v| (i, *v)));
    }

    rooms
}

/// What the faces of one zone are found in.
struct Scene<'a> {
    /// The building.
    building: &'a Building,
    /// The zone.
    zone: Zone,
    /// See [`Zone::region`].
    region: IBox,
    /// See [`rooms_around`].
    rooms: Vec<(u32, IBox)>,
    /// See [`hollow`].
    hollow: Vec<IBox>,
}

impl Scene<'_> {
    /// Add the visible parts of one side of a box.
    fn add_faces(&self, solid: u32, dir: Dir, out: &mut Vec<Face>) {
        let bounds = self.building.solids[solid as usize].bounds;
        let (plane, layer) = outer_layer(&bounds, dir);
        let outside = matches!(self.zone, Zone::Outside { .. });
        if outside && self.is_buried(&layer) {
            return;
        }

        let rect = project(&bounds, dir);
        let touched = self.rooms.iter().filter_map(|(room, volume)| {
            let overlap = volume.intersect(&layer)?;
            Some((*room, project(&overlap, dir)))
        });
        let rooms: Vec<(u32, Rect)> = touched.collect();
        if rooms.is_empty() && !outside {
            return;
        }

        for part in rect.without(&self.hidden(solid, &layer, dir)) {
            let face = Face {
                solid,
                dir,
                plane,
                rect: part,
                room: None,
            };
            if outside {
                self.add_outside(face, &layer, &rooms, out);
                continue;
            }

            let seen = rooms
                .iter()
                .filter_map(|(room, r)| Some((*room, part.intersect(r)?)));
            let faces = seen.map(|(room, rect)| Face {
                rect,
                room: Some(room),
                ..face
            });
            out.extend(faces);
        }
    }

    /// Whether nothing of `layer` can be seen from outside: all of it lies in the closed inside of
    /// the building. That is most of them, and much quicker to find out than what covers them.
    fn is_buried(&self, layer: &IBox) -> bool {
        let mut passages = self.building.passages.iter();

        let left = self.hollow.iter().fold(vec![*layer], |pieces, hollow| {
            pieces.into_iter().flat_map(|p| p.without(hollow)).collect()
        });

        left.is_empty() && !passages.any(|p| p.intersect(layer).is_some())
    }

    /// Add the part of `face` that neither looks into a room nor into a cavity, and that belongs
    /// to this zone's share of the outside.
    fn add_outside(&self, face: Face, layer: &IBox, rooms: &[(u32, Rect)], out: &mut Vec<Face>) {
        let dir = face.dir;
        let own = IBox {
            min: layer.min - dir.step(),
            max: layer.max - dir.step(),
        };
        let Some(share) = self.region.intersect(&own) else {
            return;
        };
        let Some(rect) = face.rect.intersect(&project(&share, dir)) else {
            return;
        };
        let cavities = self.hollow.iter();
        let cavities = cavities.filter_map(|hollow| hollow.intersect(layer));
        let passages = self.building.passages.iter();
        let open = passages.filter_map(|p| Some(project(&p.intersect(layer)?, dir)));
        let open: Vec<Rect> = open.collect();
        let cavity = cavities.flat_map(|c| project(&c, dir).without(&open));
        let cavity: Vec<Rect> = cavity.collect();
        let holes = rooms.iter().map(|(_, r)| r).chain(cavity.iter());

        out.extend(
            rect.without(holes)
                .into_iter()
                .map(|rect| Face { rect, ..face }),
        );
    }

    /// The parts of a side covered by other boxes: those in front of it, and later ones that
    /// replace the surface itself. See-through boxes cover only each other: where two touch, as the
    /// pieces of a banister do, both sides would be drawn in the same place.
    fn hidden(&self, solid: u32, layer: &IBox, dir: Dir) -> Vec<Rect> {
        let own = IBox {
            min: layer.min - dir.step(),
            max: layer.max - dir.step(),
        };
        let solid_itself =
            self.building.solids[solid as usize].material.opacity() == Opacity::Opaque;
        let near = self.building.index.touching(&layer.union(&own));
        let others = near.into_iter().filter(|&i| i != solid).filter_map(|i| {
            let other: &Solid = &self.building.solids[i as usize];
            if other.stands_in {
                return None;
            }
            if solid_itself && other.material.opacity() != Opacity::Opaque {
                return None;
            }
            // Cut around every pillar, floor and ceiling would fall into pieces, with gaps of single
            // pixels between them.
            if !dir.is_side() && is_pillar(self.building, other) {
                return None;
            }

            let in_front = other.bounds.intersect(layer);
            let replaced = (i > solid).then(|| other.bounds.intersect(&own)).flatten();
            in_front.or(replaced)
        });

        others.map(|b| project(&b, dir)).collect()
    }
}

/// The plane of a box's side and the layer of cells just in front of it.
fn outer_layer(bounds: &IBox, dir: Dir) -> (i32, IBox) {
    let axis = dir.axis();
    let mut layer = *bounds;
    let plane = if dir.positive() {
        bounds.max[axis]
    } else {
        bounds.min[axis]
    };
    let low = if dir.positive() { plane } else { plane - 1 };
    layer.min[axis] = low;
    layer.max[axis] = low + 1;

    (plane, layer)
}
