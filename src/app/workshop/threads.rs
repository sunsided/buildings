//! Making meshes on threads of their own.

use std::collections::HashSet;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use super::Job;
use crate::mesh::Zone;
use crate::mesh::bake::{Chunk, Grade, Making};

/// More threads than this hardly make it faster: they wait for memory.
const MOST: usize = 8;

/// Work between two looks at whether it is still wanted, in painted texels.
const PORTION: i32 = 50_000;

/// What may be handed over for upload per frame, in bytes of texels. One chunk always may.
const UPLOADS: usize = 3 << 20;

/// A job or its result, with the number of the batch it belongs to.
type Numbered<T> = (u32, T);

/// Threads that make chunks.
pub(in crate::app) struct Workshop {
    /// To the threads. They end when this is dropped.
    jobs: Sender<Numbered<Job>>,
    /// From the threads.
    chunks: Receiver<Numbered<(Zone, Grade, Chunk)>>,
    /// The batch that is wanted; all before have been cancelled.
    batch: Arc<AtomicU32>,
    /// What of this batch has begun and was not handed over yet.
    making: HashSet<Zone>,
    /// How many threads there are.
    threads: usize,
    /// What may still be handed over in this frame, in bytes.
    uploads: usize,
}

impl Workshop {
    /// Start the threads. Some cores are left to draw and to the rest of the computer.
    ///
    /// # Panics
    ///
    /// If the system has no threads left.
    pub fn new() -> Self {
        let cores = thread::available_parallelism().map_or(2, usize::from);
        let threads = cores.saturating_sub(2).clamp(1, MOST);
        let (jobs, inbox) = channel();
        let (outbox, chunks) = channel();
        let inbox = Arc::new(Mutex::new(inbox));
        let batch = Arc::new(AtomicU32::new(0));
        for number in 0..threads {
            let (inbox, outbox, batch) = (inbox.clone(), outbox.clone(), batch.clone());
            thread::Builder::new()
                .name(format!("meshes {number}"))
                .spawn(move || work(&inbox, &outbox, &batch))
                .expect("a thread for making meshes");
        }

        Self {
            jobs,
            chunks,
            batch,
            making: HashSet::new(),
            threads,
            uploads: UPLOADS,
        }
    }

    /// A new frame has begun.
    pub const fn next_frame(&mut self) {
        self.uploads = UPLOADS;
    }

    /// Whether it can begin a chunk of that `grade` now. Fine ones take long and nobody waits for
    /// them, so they leave some threads to the others.
    pub fn has_room(&self, grade: Grade) -> bool {
        let most = match grade {
            Grade::Rough => self.threads,
            Grade::Fine => self.threads.div_ceil(2),
        };

        self.making.len() < most
    }

    /// Whether `zone` is being made.
    pub fn is_making(&self, zone: Zone) -> bool {
        self.making.contains(&zone)
    }

    /// Make a chunk. Waits for a free thread if there [is no room](Self::has_room).
    ///
    /// # Panics
    ///
    /// If all threads have panicked.
    pub fn begin(&mut self, job: Job) {
        self.making.insert(job.zone);
        self.jobs
            .send((self.batch.load(Ordering::Relaxed), job))
            .expect("threads that make meshes");
    }

    /// The next finished chunk, if there is one and this frame has time to upload it.
    pub fn finished(&mut self) -> Option<(Zone, Grade, Chunk)> {
        while self.uploads > 0 {
            let (batch, (zone, grade, chunk)) = self.chunks.try_recv().ok()?;
            if batch == self.batch.load(Ordering::Relaxed) {
                self.making.remove(&zone);
                self.uploads = self.uploads.saturating_sub(chunk.texels.len());
                return Some((zone, grade, chunk));
            }
        }

        None
    }

    /// Forget all work.
    pub fn cancel(&mut self) {
        self.batch.fetch_add(1, Ordering::Relaxed);
        self.making.clear();
    }
}

/// What a thread does: one job after the other, until the workshop closes.
fn work(
    inbox: &Mutex<Receiver<Numbered<Job>>>,
    outbox: &Sender<Numbered<(Zone, Grade, Chunk)>>,
    wanted: &AtomicU32,
) {
    loop {
        let next = inbox.lock().unwrap_or_else(PoisonError::into_inner).recv();
        let Ok((batch, job)) = next else {
            return;
        };
        let is_wanted = || wanted.load(Ordering::Relaxed) == batch;
        let Some(chunk) = make(&job, is_wanted) else {
            continue;
        };

        if outbox.send((batch, (job.zone, job.grade, chunk))).is_err() {
            return;
        }
    }
}

/// Make the chunk of `job`; `None` if it is not wanted any more.
fn make(job: &Job, is_wanted: impl Fn() -> bool) -> Option<Chunk> {
    if !is_wanted() {
        return None;
    }

    let mut making = Making::new(&job.building, job.zone, job.look, job.grade);
    while is_wanted() {
        let mut budget = PORTION;
        if making.work(&job.building, &mut budget) {
            return Some(making.finish());
        }
    }

    None
}
