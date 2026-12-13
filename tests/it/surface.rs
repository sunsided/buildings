//! Meshes of both looks.

use buildings::building::Building;
use buildings::mesh::bake::Chunk;
use buildings::mesh::{self, Zone};
use buildings::spec::{Look, Spec};
use buildings::units::{IBox, Rect};

use crate::samples;

#[test]
fn faces_of_one_plane_do_not_overlap() {
    let building = Building::generate(Spec {
        sections: 1,
        ..Spec::default()
    });
    for look in Look::ALL {
        for zone in zones(&building) {
            let mut faces = mesh::faces(&building, zone, look);
            faces.retain(|f| {
                let material = building.solids[f.solid as usize].material;
                material.opacity() == buildings::solids::Opacity::Opaque
            });
            faces.sort_by_key(|f| (f.dir.axis(), f.dir.positive(), f.plane));
            for plane in faces.chunk_by(|a, b| (a.dir, a.plane) == (b.dir, b.plane)) {
                assert_disjoint(
                    &plane.iter().map(|f| f.rect).collect::<Vec<_>>(),
                    zone,
                    look,
                );
            }
        }
    }
}

/// Fails if two of `rects` share a cell.
fn assert_disjoint(rects: &[Rect], zone: Zone, look: Look) {
    for (i, a) in rects.iter().enumerate() {
        for b in &rects[i + 1..] {
            assert_eq!(a.intersect(b), None, "{zone:?} {look:?}: {a:?} and {b:?}");
        }
    }
}

/// All zones of the first section.
fn zones(building: &Building) -> Vec<Zone> {
    let flats = (0..building.design.storeys).map(|storey| Zone::Flats { section: 0, storey });
    let mut zones = Zone::outside(building);
    zones.extend(flats);
    zones.push(Zone::Stairwell { section: 0 });
    zones
}

#[test]
fn both_looks_have_the_same_bounds() {
    for building in samples() {
        let [painted, voxel] = Look::ALL.map(|look| outline(&building, look));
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

    boxes
        .reduce(|a, b| a.union(&b))
        .expect("a building is visible")
}

#[test]
fn chunks_fit_webgl2_textures() {
    let building = Building::generate(Spec::default());
    for look in Look::ALL {
        for zone in zones(&building) {
            let chunk = Chunk::new(&building, zone, look);

            assert!(
                chunk.size.iter().all(|&s| s <= 2048),
                "{zone:?}: {:?}",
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
