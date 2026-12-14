//! From straight building space to the world.
//!
//! Every building is generated straight. A curved one (ring house, wave block) was never really
//! curved: it is flat panels meeting at small angles. [`Bend`] places the straight grid along
//! such a chain of segments with mitred joints. Within a segment flat walls stay flat, and the
//! mapping has an exact inverse, so collision runs in straight space too.

use glam::{IVec3, Mat4, Vec2, Vec3, Vec4};

use crate::units::{PER_METRE, cell, float};
use crate::wing::Place;

/// A place where the centre line turns.
#[derive(Copy, Clone, Debug)]
struct Joint {
    /// Where along the building, in units.
    x: f32,
    /// The world position (x, z) of the centre line, in metres.
    centre: Vec2,
    /// Across the building at the joint: `centre + across * d` is `d` metres off the centre.
    across: Vec2,
}

/// The mapping between building space (units) and the world (metres).
#[derive(Clone, Debug)]
pub struct Bend {
    /// At least two, with rising `x`.
    joints: Vec<Joint>,
    /// The `z` of the centre line, in units. Lengths along it are kept.
    middle: f32,
    /// The ends meet, so nothing lies beyond them.
    closed: bool,
}

impl Bend {
    /// A straight building from `x = 0` to `length`, centred on the world origin.
    #[must_use]
    pub fn straight(length: i32, depth: i32) -> Self {
        Self::chain(&[(0, 0.0), (length, 0.0)], depth)
    }

    /// A building turning by `angle` radians at each joint `(x, angle)`. The first and last
    /// joint are the ends; an angle there only mitres the end, which closes a ring.
    ///
    /// # Panics
    ///
    /// With fewer than two joints.
    #[must_use]
    pub fn chain(turns: &[(i32, f32)], depth: i32) -> Self {
        assert!(turns.len() >= 2, "a building has two ends");
        let mut heading = 0.0;
        let mut centre = Vec2::ZERO;
        let mut joints: Vec<Joint> = Vec::with_capacity(turns.len());
        for &(x, angle) in turns {
            if let Some(last) = joints.last() {
                centre += Vec2::from_angle(heading) * (float(x) - last.x) / float(PER_METRE);
            }

            let half = angle * 0.5;
            let across = Vec2::from_angle(heading + half).perp() / half.cos();
            joints.push(Joint {
                x: float(x),
                centre,
                across,
            });
            heading += angle;
        }

        let closed = turns[0].1 != 0.0;
        let mut bend = Self {
            joints,
            middle: float(depth) * 0.5,
            closed,
        };
        bend.recentre();
        bend
    }

    /// Move the middle of the bounding box to the world origin.
    fn recentre(&mut self) {
        let low = self.joints.iter().map(|j| j.centre).reduce(Vec2::min);
        let high = self.joints.iter().map(|j| j.centre).reduce(Vec2::max);
        let offset = (low.unwrap_or_default() + high.unwrap_or_default()) * 0.5;
        for joint in &mut self.joints {
            joint.centre -= offset;
        }
    }

    /// The same for a block of this length and depth that stands beside this one, see [`Place`].
    #[must_use]
    pub fn beside(&self, place: Place, length: i32, depth: i32) -> Self {
        let middle = float(depth) * 0.5;
        let at = |x: i32, z: f32| {
            let p = self.to_world(place.point_outwards(Vec3::new(float(x), 0.0, z)));
            Vec2::new(p.x, p.z)
        };
        let joints = [0, length].map(|x| {
            let centre = at(x, middle);
            Joint {
                x: float(x),
                centre,
                across: at(x, middle + float(PER_METRE)) - centre,
            }
        });

        Self {
            joints: joints.into(),
            middle,
            closed: false,
        }
    }

    /// Move the middle of `outline`, two opposite corners in units, to the world origin.
    pub fn centre_on(&mut self, outline: [Vec3; 2]) {
        let middle = self.to_world((outline[0] + outline[1]) * 0.5);
        for joint in &mut self.joints {
            joint.centre -= Vec2::new(middle.x, middle.z);
        }
    }

    /// Turn everything around the world origin by `quarters` of a circle, from `x` to `z`.
    pub fn turn(&mut self, quarters: u8) {
        for joint in &mut self.joints {
            joint.centre = crate::city::turned(joint.centre, quarters);
            joint.across = crate::city::turned(joint.across, quarters);
        }
    }

    /// Where the centre line turns, in units, without the two ends: faces must not span these.
    pub fn kinks(&self) -> impl Iterator<Item = i32> + '_ {
        let inner = &self.joints[1..self.joints.len() - 1];
        inner.iter().map(|j| crate::units::cell(j.x))
    }

    /// The segment between two joints that holds `x`; the end ones continue outwards.
    fn segment(&self, x: f32) -> [&Joint; 2] {
        let after = self.joints.partition_point(|j| j.x <= x);
        let i = after.clamp(1, self.joints.len() - 1);
        [&self.joints[i - 1], &self.joints[i]]
    }

    /// The place of `anchor` in the world and how the segment there is turned, without its mitres:
    /// takes metres from `anchor` to the world.
    #[must_use]
    pub fn frame(&self, anchor: Vec3) -> Mat4 {
        let [a, b] = self.segment(anchor.x);
        let along = (b.centre - a.centre).normalize();
        let across = along.perp();
        let t = (anchor.x - a.x) / (b.x - a.x);
        let off = (anchor.z - self.middle) / float(PER_METRE);
        let at = a.centre.lerp(b.centre, t) + across * off;

        Mat4::from_cols(
            Vec4::new(along.x, 0.0, along.y, 0.0),
            Vec4::Y,
            Vec4::new(across.x, 0.0, across.y, 0.0),
            Vec4::new(at.x, anchor.y / float(PER_METRE), at.y, 1.0),
        )
    }

    /// All that decides how the segment around `anchor` is mitred, as seen from there: nothing if it
    /// is not.
    #[must_use]
    pub fn mitres(&self, anchor: IVec3) -> Option<[i32; 5]> {
        let [a, b] = self.segment(float(anchor.x));
        let along = (b.centre - a.centre).normalize();
        let lean = [a, b].map(|j| cell((j.across.dot(along) * 4096.0).round()));
        let off = cell(float(anchor.z) - self.middle);

        (lean != [0; 2]).then(|| {
            let [from, to] = [a, b].map(|j| cell(j.x) - anchor.x);
            [lean[0], lean[1], from, to, off]
        })
    }

    /// Building space (units) to the world (metres).
    #[must_use]
    pub fn to_world(&self, p: Vec3) -> Vec3 {
        let [a, b] = self.segment(p.x);
        let t = (p.x - a.x) / (b.x - a.x);
        let off = (p.z - self.middle) / float(PER_METRE);
        let flat = (a.centre + a.across * off).lerp(b.centre + b.across * off, t);

        Vec3::new(flat.x, p.y / float(PER_METRE), flat.y)
    }

    /// The world direction of `normal`, a unit vector in building space, at `x`. Walls across the
    /// building follow the mitre there, so theirs is not quite the direction of the segment.
    #[must_use]
    pub fn normal_to_world(&self, x: f32, normal: Vec3) -> Vec3 {
        let [a, b] = self.segment(x);
        let along = (b.centre - a.centre).normalize();
        let across = a.across.lerp(b.across, (x - a.x) / (b.x - a.x));
        let flat = -across.perp().normalize() * normal.x + along.perp() * normal.z;

        Vec3::new(flat.x, normal.y, flat.y)
    }

    /// The world (metres) to building space (units): the inverse of [`Self::to_world`] near the
    /// building. Far off a bent one, a point may belong to several segments; the closest wins.
    #[must_use]
    pub fn to_local(&self, world: Vec3) -> Vec3 {
        let flat = Vec2::new(world.x, world.z);
        let candidates = (1..self.joints.len()).map(|i| self.unproject(i, flat));
        let best = candidates.min_by(|a, b| {
            let key = |c: &(f32, Vec2)| (c.0, (c.1.y - self.middle).abs());
            key(a)
                .partial_cmp(&key(b))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let local = best.map_or(Vec2::ZERO, |(_, p)| p);

        Vec3::new(local.x, world.y * float(PER_METRE), local.y)
    }

    /// `world` in the coordinates of the segment ending at joint `i`, and how far outside that
    /// segment it lies (0 inside). The outer segments reach on beyond the building's ends.
    fn unproject(&self, i: usize, world: Vec2) -> (f32, Vec2) {
        let (a, b) = (&self.joints[i - 1], &self.joints[i]);
        let along = (b.centre - a.centre).normalize();
        let offset = world - a.centre;
        let off = offset.dot(along.perp());
        let start = a.across.dot(along) * off;
        let end = (b.centre + b.across * off - a.centre).dot(along);
        let t = (offset.dot(along) - start) / (end - start);
        let before = if i == 1 && !self.closed {
            0.0
        } else {
            (-t).max(0.0)
        };
        let after = if i == self.joints.len() - 1 && !self.closed {
            0.0
        } else {
            (t - 1.0).max(0.0)
        };
        // Inside out: beyond the point where the mitres cross there is no such place.
        let outside = if end > start {
            before + after
        } else {
            f32::MAX
        };
        let local = Vec2::new(a.x + t * (b.x - a.x), self.middle + off * float(PER_METRE));

        (outside, local)
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::TAU;

    use super::*;

    /// A ring of 72 bays.
    fn ring() -> Bend {
        let turns: Vec<_> = (0..=72).map(|i| (i * 100, TAU / 72.0)).collect();
        Bend::chain(&turns, 192)
    }

    #[test]
    fn the_inverse_returns_the_same_point() {
        for bend in [Bend::straight(960, 192), ring()] {
            for (x, z) in [(3.0, -20.0), (99.0, 5.0), (101.0, 190.0), (955.0, 210.0)] {
                let p = Vec3::new(x, 40.0, z);
                let back = bend.to_local(bend.to_world(p));
                assert!(back.distance(p) < 0.05, "{p} came back as {back}");
            }
        }
    }

    #[test]
    fn a_ring_closes() {
        let bend = ring();
        for z in [0.0, 192.0] {
            let start = bend.to_world(Vec3::new(0.0, 0.0, z));
            let end = bend.to_world(Vec3::new(7200.0, 0.0, z));
            assert!(start.distance(end) < 0.01, "gap of {}", start.distance(end));
        }
    }

    #[test]
    fn straight_buildings_keep_their_size() {
        let bend = Bend::straight(960, 192);
        let corner = bend.to_world(Vec3::new(0.0, 32.0, 0.0));

        assert!(
            corner.distance(Vec3::new(-30.0, 2.0, -6.0)) < 1e-4,
            "{corner}"
        );
    }
}
