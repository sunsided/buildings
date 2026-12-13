//! Meshes of both looks.

use buildings::building::Building;
use buildings::mesh::bake::Chunk;
use buildings::mesh::{self, Face, Zone};
use buildings::spec::{Kind, Look, Spec, Wear};
use buildings::units::IBox;

use glam::Vec3;

use crate::samples;

/// Two faces in the same place flicker, whichever way they look and whatever they are made of:
/// back faces are drawn as well.
#[test]
fn no_two_faces_are_in_the_same_place() {
    for (kind, look) in each_kind_and_look() {
        let building = Building::generate(Spec {
            sections: 1,
            ..Spec::usual(kind, 3)
        });
        let mut faces: Vec<_> = zones(&building)
            .into_iter()
            .flat_map(|zone| mesh::faces(&building, zone, look))
            .collect();
        faces.sort_by_key(|f| (f.dir.axis(), f.plane));
        for plane in faces.chunk_by(|a, b| (a.dir.axis(), a.plane) == (b.dir.axis(), b.plane)) {
            assert_disjoint(plane, (kind, look));
        }
    }
}

/// Fails if two of `faces`, all in one plane, share a cell.
fn assert_disjoint(faces: &[Face], case: (Kind, Look)) {
    for (i, a) in faces.iter().enumerate() {
        for b in &faces[i + 1..] {
            assert_eq!(a.rect.intersect(&b.rect), None, "{case:?}: {a:?} and {b:?}");
        }
    }
}

/// Every type in every look.
fn each_kind_and_look() -> impl Iterator<Item = (Kind, Look)> {
    Kind::ALL
        .into_iter()
        .flat_map(|kind| Look::ALL.map(|look| (kind, look)))
}

/// All zones of the first section.
fn zones(building: &Building) -> Vec<Zone> {
    let flats = (0..building.design.storeys).map(|storey| Zone::Flats { section: 0, storey });
    let mut zones = Zone::outside(building);
    zones.retain(|z| z.section() == 0);
    zones.extend(flats);
    zones.push(Zone::Stairwell { section: 0 });
    zones
}

#[test]
fn both_looks_have_the_same_bounds() {
    for building in samples() {
        let [painted, voxel] = [Look::Painted, Look::Voxel].map(|look| outline(&building, look));
        let off = (painted.min - voxel.min)
            .abs()
            .max((painted.max - voxel.max).abs());

        assert!(off.max_element() <= 1, "{painted:?} and {voxel:?}");
    }
}

/// The bounds of everything visible from outside.
fn outline(building: &Building, look: Look) -> IBox {
    let zones = Zone::outside(building);
    let faces = zones
        .into_iter()
        .flat_map(|zone| mesh::faces(building, zone, look));
    let boxes = faces.map(|f| {
        let mut bounds = IBox::new([f.plane; 2], [f.plane; 2], [f.plane; 2]);
        for (i, axis) in f.dir.tangents().into_iter().enumerate() {
            bounds.min[axis] = f.rect.min[i];
            bounds.max[axis] = f.rect.max[i];
        }

        bounds
    });

    let sheets = building.sheets.iter().filter(|_| look != Look::Voxel);
    let sheets = sheets.map(|s| {
        let low = s.corners.into_iter().reduce(Vec3::min).expect("corners");
        let high = s.corners.into_iter().reduce(Vec3::max).expect("corners");
        IBox {
            min: low.floor().as_ivec3(),
            max: high.ceil().as_ivec3(),
        }
    });

    boxes
        .chain(sheets)
        .reduce(|a, b| a.union(&b))
        .expect("a building is visible")
}

#[test]
fn chunks_fit_webgl2_textures() {
    for (kind, look) in each_kind_and_look() {
        let building = Building::generate(Spec::usual(kind, 3));
        for zone in zones(&building) {
            let chunk = Chunk::new(&building, zone, look);

            assert!(
                chunk.size.iter().all(|&s| s <= 2048),
                "{kind:?} {look:?} {zone:?}: {:?}",
                chunk.size
            );
            assert_eq!(
                chunk.texels.len(),
                (chunk.size[0] * chunk.size[1] * 4) as usize
            );
            assert_ne!(chunk.solid.indices.len(), 0, "{zone:?}");
        }
    }
}

/// The detailed look's shader finds what to draw by the record number of each vertex.
#[test]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "record numbers and texture sizes are small whole numbers"
)]
fn detailed_vertices_have_records() {
    for kind in Kind::ALL {
        let building = Building::generate(Spec::usual(kind, 3));
        for zone in zones(&building) {
            let chunk = Chunk::new(&building, zone, Look::Detailed);
            for vertex in chunk.solid.vertices.iter().chain(&chunk.open.vertices) {
                // Eight texels each, the first with the number of a pattern in alpha.
                let pattern = chunk.texels[vertex.record as usize * 8 * 4 + 3];

                assert!((1..=30).contains(&pattern), "{zone:?}: {vertex:?}");
                assert!(vertex.texel[1] < chunk.size[1] as f32, "{zone:?}");
            }
        }
    }
}

#[test]
fn every_condition_looks_different() {
    let texels = |wear, look| {
        let spec = Spec {
            wear,
            ..Spec::usual(Kind::Wbs70, 4)
        };
        let zone = Zone::Outside {
            section: 0,
            band: 0,
        };

        Chunk::new(&Building::generate(spec), zone, look).texels
    };

    for look in Look::ALL {
        let [new, worn, neglected] =
            [Wear::New, Wear::Worn, Wear::Neglected].map(|wear| texels(wear, look));
        assert!(
            new != worn && worn != neglected && new != neglected,
            "{look:?}"
        );
    }
}
