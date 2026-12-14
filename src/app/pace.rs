//! How much work a frame may be: less where this computer cannot keep up, but only if that helps.

use std::ops::Range;

/// Frames longer than this, in seconds, are slow: below 45 per second.
const SLOW: f32 = 1.0 / 45.0;
/// Slow frames for this long in total, in seconds, are no coincidence.
const PATIENCE: f32 = 0.8;
/// A step down has helped if slow frames take less than this share of the time they took before.
const HELPS: f32 = 0.8;
/// After this time, in seconds, slow frames have nothing to do with the last step any more.
const MEMORY: f32 = 5.0;
/// After this time, in seconds, what was slow may be another: a city is built by then, or another
/// program has ended. Twice as long after each time it did not help, as a new size shows.
const REST: f32 = 10.0;

/// Goes down steps of quality while frames are slow, and back up when they no longer are.
#[derive(Debug)]
pub(super) struct Pace {
    /// The step, 0 for the best quality.
    pub step: usize,
    /// For how long frames have been slow, in seconds. Runs down while they are not.
    slow: f32,
    /// The time slow frames have taken since `slow` was 0, in seconds, and their number.
    taken: (f32, f32),
    /// The mean length of slow frames before the last step down, in seconds, if there was one.
    before: Option<f32>,
    /// The time since the last step, in seconds.
    since: f32,
    /// Something else than drawing is slow, so there is no point in going down for now.
    held: bool,
    /// How long to wait before the next try, in seconds.
    rest: f32,
}

impl Default for Pace {
    fn default() -> Self {
        Self {
            step: 0,
            slow: 0.0,
            taken: (0.0, 0.0),
            before: None,
            since: 0.0,
            held: false,
            rest: REST,
        }
    }
}

impl Pace {
    /// The last frame took `dt` seconds. There are these `steps` to choose from.
    pub fn watch(&mut self, dt: f32, steps: &Range<usize>) {
        self.since += dt;
        if dt > SLOW {
            // A few very long ones, as while compiling shaders at the start, say little.
            self.slow += dt.min(0.1);
            self.taken = (self.taken.0 + dt, self.taken.1 + 1.0);
        } else {
            // Not back to nothing: every third frame being slow is a constant stutter, too.
            self.slow = (self.slow - dt * 0.3).max(0.0);
        }
        if self.slow <= 0.0 {
            self.taken = (0.0, 0.0);
        }

        let has_rested = self.since > self.rest;
        if self.slow > PATIENCE {
            if !self.held || has_rested {
                self.decide(self.taken.0 / self.taken.1, steps);
                self.since = 0.0;
            }
            self.slow = 0.0;
            self.taken = (0.0, 0.0);
        } else if has_rested && self.slow <= 0.0 && self.step > steps.start {
            self.step -= 1;
            self.before = None;
            self.since = 0.0;
            self.rest *= 2.0;
        }
    }

    /// Slow frames take `length` seconds: go down, or back up if the last step was for nothing.
    fn decide(&mut self, length: f32, steps: &Range<usize>) {
        let before = self.before.filter(|_| self.since < MEMORY);
        let was_for_nothing = before.is_some_and(|before| length > before * HELPS);
        if was_for_nothing && self.step > steps.start {
            self.step -= 1;
            self.held = true;
            self.rest *= 2.0;
        } else if self.step + 1 < steps.end {
            self.step += 1;
            self.before = Some(length);
            self.held = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The step after a minute of frames that take as long as `length` says for each step.
    fn step_after(length: impl Fn(usize) -> f32) -> usize {
        step_from(Pace::default(), length)
    }

    /// The same, when it starts with this `pace`.
    fn step_from(mut pace: Pace, length: impl Fn(usize) -> f32) -> usize {
        let mut time = 0.0;
        while time < 60.0 {
            let dt = length(pace.step);
            pace.watch(dt, &(0..3));
            time += dt;
        }

        pace.step
    }

    #[test]
    fn a_fast_computer_keeps_the_best() {
        assert_eq!(step_after(|_| 1.0 / 60.0), 0);
    }

    #[test]
    fn a_rough_start_does_not_count() {
        let mut pace = Pace::default();
        for dt in [0.033, 0.034, 0.350, 1.303, 0.255, 0.150] {
            pace.watch(dt, &(0..3));
        }

        assert_eq!(pace.step, 0);
    }

    #[test]
    fn slow_drawing_goes_down_as_far_as_needed() {
        assert_eq!(step_after(|step| [0.040, 0.020, 0.010][step]), 1);
        assert_eq!(step_after(|step| [0.200, 0.090, 0.030][step]), 2);
    }

    #[test]
    fn quality_comes_back_after_a_slow_start() {
        let busy = || {
            let mut pace = Pace::default();
            while pace.step < 2 {
                pace.watch(
                    0.4 / f32::from(u8::try_from(pace.step + 1).unwrap()),
                    &(0..3),
                );
            }

            pace
        };

        assert_eq!(step_from(busy(), |_| 0.016), 0);
        assert_eq!(step_from(busy(), |step| [0.050, 0.016, 0.016][step]), 1);
    }

    #[test]
    fn a_slow_start_does_not_rule_out_going_down_later() {
        let mut pace = Pace::default();
        for _ in 0..100 {
            pace.watch(0.06, &(0..3));
        }
        assert_eq!(pace.step, 0, "that did not help");

        assert_eq!(step_from(pace, |step| [0.030, 0.016, 0.016][step]), 1);
    }

    #[test]
    fn quality_stays_if_something_else_is_slow() {
        assert_eq!(step_after(|_| 0.030), 0);
        assert_eq!(step_after(|step| [0.080, 0.050, 0.049][step]), 1);
    }
}
