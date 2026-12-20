//! Meshes of both looks.

use std::collections::BTreeSet;

use buildings::building::Building;
use buildings::mesh::bake::Chunk;
use buildings::mesh::{self, Face, Zone};
use buildings::paint::finish::Pattern;
use buildings::plan::OUTER;
use buildings::solids::Material;
use buildings::spec::{Kind, Look, Spec, Wear};
use buildings::units::{Dir, IBox};

use glam::Vec3;

use crate::{blocks, blocks_of, shared, with_and_without_pillars};

/// Two faces in the same place flicker, whichever way they look and whatever they are made of:
/// back faces are drawn as well.
#[test]
fn no_two_faces_are_in_the_same_place() {
    let types = each_kind_and_look().map(|(kind, seed, look)| {
        let spec = Spec {
            sections: 1,
            ..Spec::usual(kind, seed)
        };
        (Building::generate(spec), look)
    });
    let types =
        types.flat_map(|(house, look)| blocks_of(&house).into_iter().map(move |b| (b, look)));
    let furnished = shared::houses().into_iter();
    let furnished = furnished.flat_map(|b| Look::ALL.map(|look| (b.clone(), look)));
    for (building, look) in types.chain(furnished) {
        let mut faces: Vec<_> = zones(&building)
            .into_iter()
            .flat_map(|zone| mesh::faces(&building, zone, look))
            .collect();
        faces.sort_by_key(|f| (f.dir.axis(), f.plane));
        for plane in faces.chunk_by(|a, b| (a.dir.axis(), a.plane) == (b.dir.axis(), b.plane)) {
            assert_disjoint(plane, (building.spec.kind, look));
        }
    }
}

/// Below a house on pillars one sees its underside, the floor and all sides of what stands there: the
/// faces around each open cell are all there.
#[test]
fn nothing_is_missing_between_pillars() {
    let [building, _] = with_and_without_pillars();
    let faces: Vec<_> = Zone::outside(&building)
        .into_iter()
        .flat_map(|zone| mesh::faces(&building, zone, Look::Painted))
        .collect();
    let space = |x, y, z| building.is_opaque(glam::IVec3::new(x, y, z));
    let has_face = |p: glam::IVec3, dir: Dir| {
        faces.iter().any(|f| {
            let axis = dir.axis();
            let [u, v] = dir.tangents();
            let cell = [p[u], p[v]];
            f.dir == dir
                && f.plane == p[axis] + i32::from(!dir.positive())
                && (0..2).all(|i| f.rect.min[i] <= cell[i] && cell[i] < f.rect.max[i])
        })
    };

    let mut seen = 0;
    for passage in &building.passages {
        for x in (passage.min.x..passage.max.x).step_by(3) {
            for y in [4, 20, 45] {
                for z in (passage.min.z..passage.max.z).step_by(3) {
                    if space(x, y, z) {
                        continue;
                    }
                    for dir in Dir::ALL {
                        let p = glam::IVec3::new(x, y, z);
                        let behind = p - dir.step();
                        if space(behind.x, behind.y, behind.z) {
                            assert!(has_face(p, dir), "{dir:?} at {p} is missing");
                            seen += 1;
                        }
                    }
                }
            }
        }
    }
    assert!(seen > 10_000, "only {seen} places");
}

/// Stairs end at the inside of the outer walls, or they show from the street in every look.
#[test]
fn stairs_stay_out_of_the_outer_walls() {
    for building in blocks() {
        let inside = IBox::new(
            [OUTER, building.length() - OUTER],
            [0, i32::MAX],
            [OUTER - building.design.stair_bay, building.depth() - OUTER],
        );
        let stairs = building.solids.iter();
        // What lies in the ground does not show.
        let stairs = stairs.filter(|s| s.material == Material::Stair && s.bounds.max.y > 0);
        for stair in stairs {
            let reach = IBox {
                min: stair.bounds.min.with_y(0),
                ..stair.bounds
            };
            assert_eq!(reach.intersect(&inside), Some(reach), "{:?}", building.spec);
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

/// Every type with a seed, in every look. One of them comes with and without pillars.
fn each_kind_and_look() -> impl Iterator<Item = (Kind, u32, Look)> {
    let seeds = Kind::ALL.map(|kind| (kind, 3)).into_iter();

    seeds
        .chain([(Kind::HdbSlab, 5)])
        .flat_map(|(kind, seed)| Look::ALL.map(|look| (kind, seed, look)))
}

/// All zones of the first section.
fn zones(building: &Building) -> Vec<Zone> {
    let flats = (0..building.design.storeys).map(|storey| Zone::Flats { section: 0, storey });
    let mut zones = Zone::outside(building);
    zones.retain(|z| z.section() == 0);
    zones.extend(flats.filter(|zone| zone.has_rooms(building)));
    if building.design.has_stairs() {
        zones.push(Zone::Stairwell { section: 0 });
    }
    zones
}

#[test]
fn both_looks_have_the_same_bounds() {
    for building in blocks() {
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
    for (kind, seed, look) in each_kind_and_look() {
        let blocks = blocks_of(&Building::generate(Spec::usual(kind, seed)));
        for (building, zone) in blocks
            .iter()
            .flat_map(|b| zones(b).into_iter().map(move |z| (b, z)))
        {
            let chunk = Chunk::new(building, zone, look);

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

/// The detailed look skips what faces away, corner by corner. With a normal that is off, as at the
/// mitred joints of a bent building, a wall seen edge-on would lose only some of its corners.
#[test]
fn normals_are_square_to_their_faces() {
    for kind in [Kind::Khrushchyovka, Kind::RingHouse, Kind::Falowiec] {
        let building = Building::generate(Spec::usual(kind, 17));
        for section in 0..4 {
            let flats = Zone::Flats { section, storey: 1 };
            for zone in [flats, Zone::Stairwell { section }] {
                let chunk = Chunk::new(&building, zone, Look::Detailed);
                for quad in chunk.solid.vertices.as_chunks::<4>().0 {
                    for corner in quad {
                        let off = (corner.position - quad[0].position).dot(quad[0].normal);

                        assert!(off.abs() < 1e-3, "{kind:?} {zone:?}: {off} m at {corner:?}");
                    }
                }
            }
        }
    }
}

/// The numbers of the patterns that `shader` has a case for, and of plain wood, its default.
fn drawn_patterns(shader: &str) -> BTreeSet<u8> {
    let cases = shader.lines().filter_map(|line| {
        let (number, _) = line.trim().strip_prefix("case ")?.split_once(':')?;
        number.parse().ok()
    });

    cases.chain([Pattern::Plain as u8]).collect()
}

/// The detailed look's shader finds what to draw by the record number of each vertex. A pattern it
/// does not know would look like plain wood.
#[test]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "record numbers and texture sizes are small whole numbers"
)]
fn detailed_vertices_have_records() {
    let solid = drawn_patterns(include_str!("../../src/app/detail_solid.wgsl"));
    let open = drawn_patterns(include_str!("../../src/app/detail_open.wgsl"));
    let detailed = each_kind_and_look().filter(|(.., look)| *look == Look::Detailed);
    for (kind, seed, look) in detailed {
        let blocks = blocks_of(&Building::generate(Spec::usual(kind, seed)));
        for (building, zone) in blocks
            .iter()
            .flat_map(|b| zones(b).into_iter().map(move |z| (b, z)))
        {
            let chunk = Chunk::new(building, zone, look);
            for (geometry, drawn) in [(&chunk.solid, &solid), (&chunk.open, &open)] {
                for vertex in &geometry.vertices {
                    // Eight texels each, the first with the number of a pattern in alpha.
                    let pattern = chunk.texels[vertex.record as usize * 8 * 4 + 3];

                    assert!(
                        drawn.contains(&pattern),
                        "{zone:?}: {pattern} of {vertex:?}"
                    );
                    assert!(vertex.texel[1] < chunk.size[1] as f32, "{zone:?}");
                }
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

/// A storey without rooms, as the ground floor of a house on pillars, has no faces in any look.
#[test]
fn storeys_without_rooms_have_no_faces() {
    let [on_pillars, _] = crate::with_and_without_pillars();
    let zone = Zone::Flats {
        section: 0,
        storey: 0,
    };
    assert!(!zone.has_rooms(&on_pillars));
    for look in Look::ALL {
        assert!(mesh::faces(&on_pillars, zone, look).is_empty(), "{look:?}");
    }
}
