//! Checks every building type over many seeds: layouts make sense, meshes agree, and one can
//! walk everywhere.

mod add_ons;
mod balconies;
mod corridor;
mod kit;
mod layout;
mod pinned;
mod shared;
mod surface;
mod terraces;
mod walking;
mod wings;

use buildings::building::Building;
use buildings::solids::add_ons::AddOns;
use buildings::spec::{Kind, Spec};

/// A house on pillars, and one of the same type with a ground floor that is lived in.
fn with_and_without_pillars() -> [Building; 2] {
    [true, false].map(|is_on_pillars| {
        let mut seeds = (0..).map(|seed| Building::generate(Spec::usual(Kind::HdbSlab, seed)));
        let found = seeds.find(|b| b.design.is_on_pillars() == is_on_pillars);

        found.expect("seeds without end")
    })
}

/// Every type with a few seeds and sizes; those that come in one size have that. Then a house with cages
/// before its windows, one with a corridor and two with shared rooms:
/// what no type has, or only one of several blocks.
fn samples() -> impl Iterator<Item = Building> {
    let caged = AddOns {
        cages: 0.5,
        ..AddOns::NONE
    };
    let caged = add_ons::with(Spec::usual(Kind::BeijingType2, 17), caged);
    let types = Kind::ALL.into_iter().flat_map(|kind| {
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
    });

    types
        .chain([caged, corridor::house(3)])
        .chain(shared::houses())
}

/// Every type with as many sections as it can have, which [`samples`] leave out as they take long:
/// only from four sections on do houses get a second playground.
fn largest() -> impl Iterator<Item = Building> {
    Kind::ALL.into_iter().map(|kind| {
        Building::generate(Spec {
            sections: *kind.sections().end(),
            ..Spec::usual(kind, 0)
        })
    })
}

/// All blocks of each of [`samples`], for checks that look at one at a time.
fn blocks() -> impl Iterator<Item = Building> {
    samples().flat_map(|house| blocks_of(&house))
}

/// The blocks of `house`, each as a building of its own.
fn blocks_of(house: &Building) -> Vec<Building> {
    house.blocks().map(|(_, block)| block.clone()).collect()
}
