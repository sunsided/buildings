//! Checks every building type over many seeds: layouts make sense, meshes agree, and one can
//! walk everywhere.

mod kit;
mod layout;
mod pinned;
mod surface;
mod walking;

use buildings::building::Building;
use buildings::spec::{Kind, Spec};

/// Every type with a few seeds and sizes; those that come in one size have that.
fn samples() -> impl Iterator<Item = Building> {
    Kind::ALL.into_iter().flat_map(|kind| {
        // The ring always has all of its 26 sections: one is as much work as many others.
        let seeds = if kind == Kind::RingHouse { 1 } else { 6 };
        (0..seeds).map(move |seed: u32| {
            let sections = 1 + seed.cast_signed() % 3;
            Building::generate(Spec {
                kind,
                seed,
                sections,
                ..Spec::usual(kind, seed)
            })
        })
    })
}
