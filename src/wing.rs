//! Houses with corners: straight blocks that stand at right angles to each other.
//!
//! An H, or four wings around a court, is no long block that was bent: at a bend of 90 degrees, rooms
//! would become wedges, and no chain of bends leads to a crossing. So each [`Wing`] is a building of
//! its own in its own straight space, with its own plan and height, and a [`Place`] beside the others.
//! As they only turn by quarters, boxes stay boxes on the same grid in the space of any other.
//!
//! Where an end or a facade touches that of another wing, both keep their walls. What changes is all that
//! lies outside the walls: no window and no door goes where another wing stands, see
//! [`Neighbour::leaves`], and `join` cuts off what would reach into another one, and opens the
//! parapets where two galleries meet.

use glam::{IVec2, IVec3, Vec3, Vec3Swizzles};

use crate::building::Parts;
use crate::catalog::{Design, Roof};
use crate::noise;
use crate::solids::Solid;
use crate::solids::balcony::SIDE;
use crate::spec::Spec;
use crate::units::IBox;

/// A block of a house beside its first one.
#[derive(Clone, Debug)]
pub struct Wing {
    /// Its own rules, but for the paint of the walls, which is that of the first block. It has no wings
    /// itself.
    pub design: Design,
    /// How many sections it has.
    pub sections: i32,
    /// Where it stands, as seen from the first block.
    pub place: Place,
}

/// Where the space of a block lies in that of the first one.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct Place {
    /// Its origin, `x` and `z` in units.
    pub at: IVec2,
    /// How often it is turned by a quarter, from `x` to `z`.
    pub turn: u8,
}

impl Place {
    /// `bounds` of the block in the space of the first one.
    #[must_use]
    pub fn outwards(self, bounds: &IBox) -> IBox {
        sorted([bounds.min, bounds.max].map(|p| {
            let flat = (0..self.turn % 4).fold(p.xz(), |p, _| p.perp()) + self.at;
            IVec3::new(flat.x, p.y, flat.y)
        }))
    }

    /// `bounds` in the space of the first block as seen from this one.
    #[must_use]
    pub fn inwards(self, bounds: &IBox) -> IBox {
        sorted([bounds.min, bounds.max].map(|p| {
            let flat = (0..self.turn % 4).fold(p.xz() - self.at, |p, _| -p.perp());
            IVec3::new(flat.x, p.y, flat.y)
        }))
    }

    /// The same as [`Self::outwards`] for a point.
    #[must_use]
    pub fn point_outwards(self, p: Vec3) -> Vec3 {
        let flat = (0..self.turn % 4).fold(p.xz(), |p, _| p.perp());
        let flat = flat + self.at.as_vec2();

        Vec3::new(flat.x, p.y, flat.y)
    }

    /// The same as [`Self::inwards`] for a point.
    #[must_use]
    pub fn point_inwards(self, p: Vec3) -> Vec3 {
        let flat = p.xz() - self.at.as_vec2();
        let flat = (0..self.turn % 4).fold(flat, |p, _| -p.perp());

        Vec3::new(flat.x, p.y, flat.y)
    }
}

/// The box between two opposite corners.
fn sorted([a, b]: [IVec3; 2]) -> IBox {
    IBox {
        min: a.min(b),
        max: a.max(b),
    }
}

/// Another block of the same house, as seen from the one that is being built.
#[derive(Clone, Debug)]
pub struct Neighbour {
    /// From facade to facade, end to end and street to roof.
    body: IBox,
}

impl Neighbour {
    /// What `neighbours` leave free of `bounds`.
    #[must_use]
    pub fn clear(neighbours: &[Self], bounds: IBox) -> Vec<IBox> {
        without(bounds, neighbours.iter().map(|n| &n.body))
    }

    /// The largest stretch along `axis` that `neighbours` leave of `layer`, a thin box before a wall. All
    /// of it if none stands there; `None` if what is left is too short for anything.
    #[must_use]
    pub fn leaves(neighbours: &[Self], layer: IBox, axis: usize) -> Option<[i32; 2]> {
        /// Room for a door and a small window, in units.
        const LEAST: i32 = 32;
        let near = neighbours.iter().filter_map(|n| n.body.intersect(&layer));
        // Whatever stands there takes the whole height.
        let near: Vec<IBox> = near
            .map(|b| IBox {
                min: b.min.with_y(layer.min.y),
                max: b.max.with_y(layer.max.y),
            })
            .collect();
        let left = without(layer, &near);
        if left == [layer] {
            return Some([layer.min[axis], layer.max[axis]]);
        }

        let stretches = left.iter().map(|b| [b.min[axis], b.max[axis]]);
        let longest = stretches.max_by_key(|[from, to]| to - from)?;
        (longest[1] - longest[0] >= LEAST).then_some(longest)
    }
}

/// All blocks of the house of `spec`, the first of them in the place it has by default. They are built,
/// with what is `inside` their rooms or without it, and joined.
///
/// # Panics
///
/// If wings are asked for where they cannot be, which is a mistake in the catalogue.
#[must_use]
pub fn build(spec: Spec, design: Design, inside: bool) -> Vec<(Place, Parts)> {
    let wings = design.wings.clone();
    let paint = std::slice::from_ref(design.wall_paint(spec.seed));
    let mut blocks = vec![(Place::default(), Parts::new(spec, design))];
    for (number, wing) in (1..).zip(wings) {
        let spec = Spec {
            seed: noise::mix(noise::mix(spec.seed, 95), number),
            sections: wing.sections,
            ..spec
        };
        let design = Design {
            walls: paint,
            ..wing.design
        };
        blocks.push((wing.place, Parts::new(spec, design)));
    }
    if blocks.len() == 1 {
        blocks[0].1.build(inside);
        return blocks;
    }

    for i in 0..blocks.len() {
        let design = &blocks[i].1.design;
        let is_flat = matches!(design.roof, Roof::Eaves | Roof::Parapet(_) | Roof::Cornice);
        assert!(is_flat && !blocks[i].1.is_closed(), "wings have flat roofs");

        let is_reached = design.has_stairs() || design.gallery.is_some() && design.stair_bay == 0;
        assert!(
            is_reached,
            "blocks without stairs have galleries and no stair bays"
        );

        let neighbours = seen_from(&blocks, i, |other| vec![body(other)]);
        blocks[i].1.neighbours = neighbours
            .into_iter()
            .map(|body| Neighbour { body })
            .collect();
        blocks[i].1.build(inside);
    }
    join(&mut blocks);

    blocks
}

/// What `of` finds in all `blocks` but number `i`, as seen from that one.
fn seen_from(blocks: &[(Place, Parts)], i: usize, of: impl Fn(&Parts) -> Vec<IBox>) -> Vec<IBox> {
    let place = blocks[i].0;
    let others = blocks.iter().enumerate().filter(|(j, _)| *j != i);

    others
        .flat_map(|(_, (other, parts))| of(parts).into_iter().map(|b| other.outwards(&b)))
        .map(|bounds| place.inwards(&bounds))
        .collect()
}

/// The space of a block between its facades and ends, up to the edge of its roof.
fn body(parts: &Parts) -> IBox {
    let edge = parts.design.roof.wall() + 2;
    let top = parts.floor(parts.design.storeys) + edge;

    IBox::new([0, parts.length()], [0, top], [0, parts.depth()])
}

/// Where one walks on the galleries of a block: between its facade and the parapet, as far as no other
/// block stands there.
fn walks(parts: &Parts) -> Vec<IBox> {
    let Some(depth) = parts.design.gallery.filter(|depth| *depth > 0) else {
        return Vec::new();
    };
    let [before, after] = parts.design.gallery_beyond;
    let [first, last] = parts.design.gallery_backs();
    let length = parts.length();
    // Beyond the house there are parapets at the end and at the back, too.
    let stretches = [
        ([0, length], 0),
        ([SIDE - before, 0], first - SIDE),
        ([length, length + after - SIDE], last - SIDE),
    ];

    (0..parts.design.storeys)
        .flat_map(|storey| {
            let y = [parts.floor(storey), parts.floor(storey + 1) - 2];
            let boxes = stretches.map(|(x, back)| IBox::new(x, y, [SIDE - depth, back]));
            let boxes = boxes.into_iter().filter(|b| !b.is_empty());

            boxes.flat_map(|b| parts.clear(b))
        })
        .collect()
}

/// The way from the gallery `a` to `b` at the same height, if they meet with nothing but their parapets in
/// between: what has to be open there.
fn way(a: &IBox, b: &IBox) -> Option<IBox> {
    let (low, high) = (a.min.max(b.min), a.max.min(b.max));
    let gap = low - high;
    let across = [0, 2]
        .into_iter()
        .find(|axis| (0..=2 * SIDE).contains(&gap[*axis]))?;
    let mut way = IBox {
        min: low,
        max: high,
    };
    // Each has a parapet on its side.
    [way.min[across], way.max[across]] = [high[across] - SIDE, low[across] + SIDE];

    (!way.is_empty()).then_some(way)
}

/// Cut off what reaches out of a block into another one or across its galleries. Where things outside of
/// two blocks would overlap, the earlier one has them. Where galleries meet, the parapets open.
fn join(blocks: &mut [(Place, Parts)]) {
    for i in 0..blocks.len() {
        let mut holes: Vec<IBox> = seen_from(blocks, i, |p| [vec![body(p)], walks(p)].concat());
        let others = seen_from(blocks, i, walks);
        for own in walks(&blocks[i].1) {
            holes.extend(others.iter().filter_map(|other| way(&own, other)));
        }
        holes.extend(seen_from(&blocks[..=i], i, outside));
        let parts = &mut blocks[i].1;
        let own = body(parts);
        let solids = std::mem::take(&mut parts.solids);
        for solid in solids {
            if is_within(&solid.bounds, &own) {
                parts.solids.push(solid);
                continue;
            }

            let near = holes
                .iter()
                .filter(|h| h.intersect(&solid.bounds).is_some());
            let left = without(solid.bounds, near).into_iter();
            parts
                .solids
                .extend(left.map(|bounds| Solid { bounds, ..solid }));
        }
    }
}

/// The boxes of a block that reach out of it.
fn outside(parts: &Parts) -> Vec<IBox> {
    let own = body(parts);
    let bounds = parts.solids.iter().map(|s| s.bounds);

    bounds.filter(|b| !is_within(b, &own)).collect()
}

/// Whether `bounds` lies between the facades and ends of `body`, at any height.
fn is_within(bounds: &IBox, body: &IBox) -> bool {
    bounds.min.xz().cmpge(body.min.xz()).all() && bounds.max.xz().cmple(body.max.xz()).all()
}

/// What is left of `bounds` outside of all `holes`, in boxes that do not overlap.
fn without<'a>(bounds: IBox, holes: impl IntoIterator<Item = &'a IBox>) -> Vec<IBox> {
    holes.into_iter().fold(vec![bounds], |pieces, hole| {
        pieces.into_iter().flat_map(|b| b.without(hole)).collect()
    })
}
