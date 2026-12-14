//! Where meshes are made: on threads of their own, or in the browser, whose build has none, a bit
//! in each frame.
//!
//! ```mermaid
//! flowchart LR
//!   stage[Stage] -- begin --> workshop[Workshop]
//!   workshop -- finished --> stage
//!   stage -- replace --> cancel[cancel: forget all work]
//! ```

use std::sync::Arc;

use crate::building::Building;
use crate::mesh::Zone;
use crate::mesh::bake::Grade;
use crate::spec::Look;

#[cfg(any(test, target_arch = "wasm32"))]
mod frames;
#[cfg(not(target_arch = "wasm32"))]
mod threads;

#[cfg(target_arch = "wasm32")]
pub(super) use frames::Workshop;
#[cfg(not(target_arch = "wasm32"))]
pub(super) use threads::Workshop;

/// A zone and the number of its block, of those of a house.
pub(super) type Spot = (usize, Zone);

/// A chunk to make.
#[derive(Clone, Debug)]
pub(super) struct Job {
    /// Of which block.
    pub building: Arc<Building>,
    /// The part of it.
    pub spot: Spot,
    /// How it is built.
    pub look: Look,
    /// How well.
    pub grade: Grade,
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;
    use crate::mesh::bake::Chunk;
    use crate::spec::Spec;

    /// Let a workshop of either kind begin all outside zones in one look, change its mind, and make
    /// them in another. Compares what it hands over with chunks made in one go.
    macro_rules! check_workshop {
        ($workshop:expr) => {
            let building = Arc::new(Building::generate(Spec::default()));
            let zones = Zone::outside(&building);
            let job = |zone, look| Job {
                building: building.clone(),
                spot: (0, zone),
                look,
                grade: Grade::Fine,
            };
            let mut workshop = $workshop;
            workshop.begin(job(zones[0], Look::Painted));
            workshop.cancel();

            let start = Instant::now();
            let mut left = zones.clone();
            let mut done = Vec::new();
            while done.len() < zones.len() {
                assert!(start.elapsed() < Duration::from_mins(1), "nothing comes");
                workshop.next_frame();
                if let Some(((_, zone), grade, chunk)) = workshop.finished() {
                    let alone = Chunk::new(&building, zone, Look::Detailed);
                    assert!(!workshop.is_making((0, zone)));
                    assert_eq!((grade, chunk.size), (Grade::Fine, alone.size));
                    assert!(chunk.texels == alone.texels, "{zone:?} differs");
                    done.push(zone);
                }
                if let Some(zone) = left.pop_if(|_| workshop.has_room(Grade::Fine)) {
                    workshop.begin(job(zone, Look::Detailed));
                    assert!(workshop.is_making((0, zone)));
                }
            }

            done.sort();
            let mut zones = zones;
            zones.sort();
            assert_eq!(done, zones);
        };
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn threads_make_what_was_asked_for_last() {
        check_workshop!(threads::Workshop::new());
    }

    #[test]
    fn frames_make_what_was_asked_for_last() {
        check_workshop!(frames::Workshop::new());
    }
}
