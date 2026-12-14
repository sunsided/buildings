//! A seeded generator for socialist-era housing: from a [`Spec`](spec::Spec) to a walkable
//! building in two looks, painted surfaces or voxels.
//!
//! ```mermaid
//! flowchart LR
//!   spec[Spec] --> parts[rooms and boxes]
//!   catalog[catalog: types] --> parts
//!   parts --> building[Building]
//!   building --> mesh[mesh: chunks]
//!   paint[paint: texels] --> mesh
//!   city[city: blocks] --> spec
//!   building --> walk[walk: collision]
//!   mesh --> app
//!   walk --> app
//! ```
//!
//! Only `app` knows about windows and the GPU.

pub mod app;
pub mod bend;
pub mod building;
pub mod catalog;
pub mod city;
pub mod index;
pub mod kit;
pub mod lamps;
pub mod mesh;
pub mod noise;
pub mod paint;
pub mod plan;
pub mod solids;
pub mod spec;
pub mod thumbnail;
pub mod units;
pub mod walk;
pub mod wing;
