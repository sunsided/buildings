//! The building types: one submodule each, holding its dimensions, flat layouts and facade
//! rules, with a note on where the numbers come from.

use crate::plan::SectionPlan;
use crate::spec::Kind;
use crate::units::PER_METRE;

mod khrushchyovka;

/// The rules of one building type. Lengths are in units (see [`crate::units`]).
#[derive(Clone, Debug)]
pub struct Design {
    /// The layout every section and storey repeats.
    pub section: SectionPlan,
    /// Number of storeys.
    pub storeys: i32,
    /// Floor to floor. A multiple of 4, so both flights of a storey have whole steps.
    pub storey_height: i32,
    /// Ground floor level above the street. Even.
    pub plinth: i32,
    /// Window sill above the floor.
    pub sill: i32,
    /// Window and balcony door head above the floor.
    pub head: i32,
    /// How far balconies stick out.
    pub balcony_depth: i32,
    /// The lowest storey with balconies, counted from 0.
    pub balconies_from: i32,
}

impl Design {
    /// The design of `kind`.
    #[must_use]
    pub fn of(kind: Kind) -> Self {
        match kind {
            Kind::Khrushchyovka => khrushchyovka::design(),
        }
    }
}

/// `n` centimetres in units, rounded to the voxel grid.
const fn cm(n: i32) -> i32 {
    (n * PER_METRE + 100) / 200 * 2
}
