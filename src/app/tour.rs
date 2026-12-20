//! A flight through the city at a steady pace that notes how long frames take, to compare one build
//! with another: see the `tour` start option.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use game_toolkit::prelude::Graphics;
use glam::Vec3;

/// How fast it flies, in metres per second: a block in ten seconds.
const SPEED: f32 = 25.0;

thread_local! {
    /// The time taken by each [`span`] on this thread: in all, the longest, and how often.
    static SPANS: RefCell<BTreeMap<&'static str, (Duration, Duration, u32)>> =
        const { RefCell::new(BTreeMap::new()) };
}

/// Do `work` and note how long it took under `label`, for the report of a tour. Browsers have no
/// clock for that: there it only does the work.
pub(super) fn span<T>(label: &'static str, work: impl FnOnce() -> T) -> T {
    if cfg!(target_arch = "wasm32") {
        return work();
    }

    let start = Instant::now();
    let result = work();
    let taken = start.elapsed();
    SPANS.with_borrow_mut(|spans| {
        let (all, longest, times) = spans.entry(label).or_default();
        *all += taken;
        *longest = (*longest).max(taken);
        *times += 1;
    });

    result
}

/// A flight in progress.
pub(super) struct Tour {
    /// How long it lasts, in seconds.
    length: f32,
    /// How long it has lasted.
    since: f32,
    /// How long each frame took, in seconds.
    frames: Vec<f32>,
    /// How long the main thread worked on each frame, in seconds: what a frame takes when the
    /// window system does not hold it back, as it does with windows out of sight.
    work: Vec<f32>,
    /// When the work on this frame began.
    begun: Option<Instant>,
    /// Whether [`Self::step`] was called before, so the last frame was one of the tour.
    started: bool,
    /// Of the frames that loaded something.
    loading: Vec<f32>,
    /// Milliseconds spent in each pass, summed over the sampled frames, and their number.
    passes: (BTreeMap<String, f32>, u32),
}

impl Tour {
    /// One of `length` seconds; pass timing is turned on for it.
    pub fn new(gfx: &mut Graphics, length: f32) -> Self {
        if !gfx.set_pass_timing(true) {
            log::warn!("this GPU cannot time its passes");
        }

        Self {
            length,
            since: 0.0,
            frames: Vec::new(),
            work: Vec::new(),
            begun: None,
            started: false,
            loading: Vec::new(),
            passes: (BTreeMap::new(), 0),
        }
    }

    /// The work on a frame begins.
    pub fn begin(&mut self) {
        if cfg!(target_arch = "wasm32") {
            return;
        }
        self.begun = Some(Instant::now());
    }

    /// The work on a frame has ended.
    pub fn end(&mut self) {
        if let Some(begun) = self.begun.take() {
            self.work.push(begun.elapsed().as_secs_f32());
        }
    }

    /// The last frame took `dt` seconds and `has_loaded` or not. Returns how far to fly, or `None`
    /// once the tour is over, after the report. Both describe the frame before this one, so the first
    /// call, which describes the one before the tour, is not counted.
    pub fn step(&mut self, gfx: &mut Graphics, dt: f32, has_loaded: bool) -> Option<Vec3> {
        if self.started {
            self.since += dt;
            self.frames.push(dt);
            if has_loaded {
                self.loading.push(dt);
            }
        }
        self.started = true;
        if let Some(passes) = gfx.take_pass_timings() {
            for pass in passes {
                *self.passes.0.entry(pass.label).or_default() += pass.duration_ms;
            }
            self.passes.1 += 1;
        }
        if self.since < self.length {
            return Some(Vec3::X * SPEED * dt);
        }

        self.report();
        None
    }

    /// Log what the frames took.
    fn report(&self) {
        log::warn!("work per frame: {}", summary(&self.work));
        let all = summary(&self.frames);
        let loading = summary(&self.loading);
        log::warn!(
            "tour of {:.0} s, {} frames: {all}; {} loading frames: {loading}",
            self.since,
            self.frames.len(),
            self.loading.len()
        );
        log::warn!("on the main thread, in all / longest / times:");
        SPANS.with_borrow(|spans| {
            for (label, (all, longest, times)) in spans {
                let [all, longest] = [all, longest].map(|d| d.as_secs_f32() * 1000.0);
                log::warn!("  {all:9.1} ms {longest:7.1} ms {times:6}  {label}");
            }
        });
        let (sums, sampled) = &self.passes;
        if *sampled == 0 {
            return;
        }
        let count = f32::from(u16::try_from(*sampled).unwrap_or(u16::MAX)).max(1.0);
        let mut passes: Vec<_> = sums.iter().map(|(l, ms)| (ms / count, l)).collect();
        passes.sort_by(|a, b| b.0.total_cmp(&a.0));
        let total: f32 = passes.iter().map(|p| p.0).sum();
        log::warn!("GPU per frame {total:.2} ms over {sampled} sampled frames:");
        for (ms, label) in passes {
            log::warn!("  {ms:7.2} ms  {label}");
        }
    }
}

/// Median, 95th and 99th percentile and the longest of `frames`, in milliseconds.
fn summary(frames: &[f32]) -> String {
    if frames.is_empty() {
        return "none".to_owned();
    }

    let mut sorted = frames.to_vec();
    sorted.sort_by(f32::total_cmp);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss,
        reason = "an index into a short list"
    )]
    let at = |share: f32| sorted[((sorted.len() - 1) as f32 * share) as usize] * 1000.0;
    let slow = frames.iter().filter(|dt| **dt > 1.0 / 30.0).count();

    format!(
        "median {:.1} ms, p95 {:.1}, p99 {:.1}, max {:.1}, {slow} over 33 ms",
        at(0.5),
        at(0.95),
        at(0.99),
        at(1.0)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_summary_ranks_frames() {
        let frames: Vec<f32> = (1..=100u8).map(|ms| f32::from(ms) / 1000.0).collect();

        assert_eq!(
            summary(&frames),
            "median 50.0 ms, p95 95.0, p99 99.0, max 100.0, 67 over 33 ms"
        );
        assert_eq!(summary(&[]), "none");
    }
}
