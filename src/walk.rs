//! Walking: a person as an upright box that slides along walls and climbs steps.
//!
//! All collision runs in straight building space, where everything is an axis-aligned box. The
//! person's position is kept in the world, so they can walk from one building to the next.

use glam::{Vec2, Vec3};

use crate::building::Building;
use crate::units::{IBox, PER_METRE, cell, float, metres};

/// Half the width of a person, in units.
const HALF_WIDTH: f32 = 3.5;
/// Height of a person, in units.
const HEIGHT: f32 = 28.0;
/// The highest step one climbs or descends without falling, in units.
const STEP: f32 = 5.0;
/// Eye level above the feet, in metres.
pub const EYE: f32 = 1.62;
/// Downward acceleration, in metres per second squared.
const GRAVITY: f32 = 9.81;
/// Movement is checked at least every so many units, less than the thinnest wall.
const STRIDE: f32 = 1.5;

/// Someone walking around.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Walker {
    /// Where the feet are, in the world.
    pub feet: Vec3,
    /// Falling speed, in metres per second.
    fall: f32,
}

impl Walker {
    /// Someone standing at `feet` (world, metres).
    #[must_use]
    pub const fn new(feet: Vec3) -> Self {
        Self { feet, fall: 0.0 }
    }

    /// Walk by `step` metres (world x and z) during `dt` seconds, then fall or stand.
    pub fn walk(&mut self, building: &Building, step: Vec2, dt: f32) {
        let start = building.bend.to_local(self.feet);
        let goal = building
            .bend
            .to_local(self.feet + Vec3::new(step.x, 0.0, step.y));
        let mut body = Body {
            building,
            feet: start,
        };
        let mut delta = goal - start;
        if building.is_closed() {
            // The short way across the place where the ends of a ring meet.
            let lap = float(building.length());
            delta.x -= (delta.x / lap).round() * lap;
        }
        let strides = (delta.length() / STRIDE).ceil().max(1.0);
        for _ in 0..cell(strides) {
            body.slide(delta / strides);
        }

        self.drop(&mut body, dt);
        body.feet.x = building.wrapped(body.feet.x);
        self.feet = building.bend.to_world(body.feet);
    }

    /// Take the lift up or down by `storeys`. Returns whether there is one here that goes there.
    ///
    /// A cabin waits at every storey, so a ride only changes the height.
    pub fn ride(&mut self, building: &Building, storeys: i32) -> bool {
        let here = building.bend.to_local(self.feet);
        let Some((block, lift)) = building.lift_at(here) else {
            return false;
        };
        let goal = lift.storey.map(|storey| storey + storeys);
        if !goal.is_some_and(|storey| (0..block.design.storeys).contains(&storey)) {
            return false;
        }

        self.feet.y += metres(storeys * block.design.storey_height);
        true
    }

    /// Follow the ground down a step, or fall.
    fn drop(&mut self, body: &mut Body, dt: f32) {
        self.fall += GRAVITY * dt;
        let down =
            (self.fall * dt * float(PER_METRE)).max(if self.fall < 1.0 { STEP } else { 0.0 });
        let ground = body.ground(down);
        if let Some(level) = ground {
            body.feet.y = level;
            self.fall = 0.0;
        } else {
            body.feet.y -= self.fall * dt * float(PER_METRE);
        }
    }
}

/// A person's box in building space.
struct Body<'a> {
    /// The building they are in or next to.
    building: &'a Building,
    /// The middle of the box's bottom, in units.
    feet: Vec3,
}

impl Body<'_> {
    /// Move horizontally by `delta`, one axis at a time so walls only stop the part of the
    /// movement that goes into them.
    fn slide(&mut self, delta: Vec3) {
        for axis in [0, 2] {
            let mut next = self.feet;
            next[axis] += delta[axis];
            if let Some(level) = self.level_at(next) {
                self.feet = next.with_y(level);
            }
        }
    }

    /// The height at which one can stand at `feet` coming from its height: the same, or up a
    /// step. `None` if something is in the way.
    fn level_at(&self, feet: Vec3) -> Option<f32> {
        let Some(top) = self.obstacle(feet) else {
            return Some(feet.y);
        };
        let climbed = feet.with_y(top);

        (top - feet.y <= STEP && self.obstacle(climbed).is_none()).then_some(top)
    }

    /// The level of the ground within `down` units below, if there is any.
    fn ground(&self, down: f32) -> Option<f32> {
        let mut probe = self.feet;
        probe.y -= down;
        let solid = self.tops(probe, self.feet.y - probe.y).reduce(f32::max);

        solid.or((probe.y <= 0.0).then_some(0.0))
    }

    /// The top of the highest box overlapping a person standing at `feet`.
    fn obstacle(&self, feet: Vec3) -> Option<f32> {
        self.tops(feet, HEIGHT).reduce(f32::max)
    }

    /// The tops of all boxes overlapping the space from `feet` to `height` units above.
    fn tops(&self, feet: Vec3, height: f32) -> impl Iterator<Item = f32> {
        /// Touching is not overlapping, whatever the rounding.
        const SLACK: f32 = 0.01;
        let length = float(self.building.length());
        // Near the ends of a ring, what is at the other end is just as near.
        let laps: &[f32] = if !self.building.is_closed() {
            &[0.0]
        } else if feet.x < length * 0.5 {
            &[0.0, 1.0]
        } else {
            &[0.0, -1.0]
        };

        laps.iter().flat_map(move |lap| {
            let feet = feet + Vec3::X * lap * length;
            let low = feet - Vec3::new(HALF_WIDTH, -SLACK, HALF_WIDTH);
            let high = feet + Vec3::new(HALF_WIDTH, height - SLACK, HALF_WIDTH);
            let blocks = self.building.blocks();
            blocks.flat_map(move |(place, block)| {
                // Only quarter turns: the same box, though maybe with other corners first.
                let [a, b] = [low, high].map(|p| place.point_inwards(p));
                solids_between(block, a.min(b), a.max(b))
            })
        })
    }
}

/// The tops of all boxes of `building` overlapping the space between two corners.
fn solids_between(building: &Building, low: Vec3, high: Vec3) -> impl Iterator<Item = f32> {
    let reach = IBox {
        min: low.floor().as_ivec3(),
        max: high.ceil().as_ivec3(),
    };
    let solids = &building.solids;
    let near = building.index.touching(&reach).into_iter();
    let hit = near.map(|i| &solids[i as usize]).filter(move |solid| {
        let [min, max] = solid.bounds.corners();
        !solid.material.passable() && low.cmplt(max).all() && high.cmpgt(min).all()
    });

    hit.map(|solid| float(solid.bounds.max.y))
}
