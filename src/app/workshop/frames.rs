//! Making meshes between frames, one at a time.

use super::Job;
use crate::mesh::Zone;
use crate::mesh::bake::{Chunk, Grade, Making};

/// Work per frame, in painted texels. Takes a few milliseconds.
const BUDGET: i32 = 14_000;

/// Makes one chunk at a time, a bit per frame.
pub(in crate::app) struct Workshop {
    /// What is being made.
    current: Option<(Job, Making)>,
    /// What is left of this frame's [`BUDGET`].
    budget: i32,
}

impl Workshop {
    /// An idle one.
    pub fn new() -> Self {
        Self {
            current: None,
            budget: BUDGET,
        }
    }

    /// A new frame has begun.
    pub const fn next_frame(&mut self) {
        self.budget = BUDGET;
    }

    /// Whether it can begin a chunk of that `grade` now.
    pub const fn has_room(&self, _grade: Grade) -> bool {
        self.current.is_none() && self.budget > 0
    }

    /// Whether `zone` is being made.
    pub fn is_making(&self, zone: Zone) -> bool {
        self.current
            .as_ref()
            .is_some_and(|(job, _)| job.zone == zone)
    }

    /// Make a chunk. Only if there [is room](Self::has_room).
    pub fn begin(&mut self, job: Job) {
        let making = Making::new(&job.building, job.zone, job.look, job.grade);
        self.budget -= making.cost();
        self.current = Some((job, making));
    }

    /// The next finished chunk, if this frame has time for one.
    pub fn finished(&mut self) -> Option<(Zone, Grade, Chunk)> {
        let (job, making) = self.current.as_mut()?;
        if !making.work(&job.building, &mut self.budget) {
            return None;
        }

        let (job, making) = self.current.take()?;
        Some((job.zone, job.grade, making.finish()))
    }

    /// Forget all work.
    pub fn cancel(&mut self) {
        self.current = None;
    }
}
