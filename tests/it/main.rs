//! Checks every building type over many seeds: layouts make sense, meshes agree, and one can
//! walk everywhere.

mod layout;
mod surface;
mod walking;

use buildings::building::Building;
use buildings::spec::{Kind, Spec};

/// Every type with a few seeds and sizes.
fn samples() -> impl Iterator<Item = Building> {
    Kind::ALL.into_iter().flat_map(|kind| {
        (0..6).map(move |seed: u32| {
            let sections = 1 + seed.cast_signed() % 3;
            Building::generate(Spec {
                kind,
                seed,
                sections,
            })
        })
    })
}
