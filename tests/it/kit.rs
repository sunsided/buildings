//! Buildings from shared parts are the buildings they stand for.

use std::collections::{BTreeSet, HashMap};

use buildings::building::Building;
use buildings::kit::{Copy, Kit};
use buildings::lamps;
use buildings::mesh::Zone;
use buildings::mesh::bake::{Chunk, Geometry, OVERLAP};
use buildings::mesh::far;
use buildings::spec::{Kind, Look, Spec};
use glam::Vec3;

/// The area of all triangles, and the sum of their middles weighted by it.
fn extent<'a>(geometry: impl IntoIterator<Item = &'a Geometry>) -> (f32, Vec3) {
    let mut sum = (0.0, Vec3::ZERO);
    for geometry in geometry {
        for corners in geometry.indices.as_chunks::<3>().0 {
            let [a, b, c] = corners.map(|i| geometry.vertices[i as usize].position);
            let area = (b - a).cross(c - a).length() * 0.5;
            sum = (sum.0 + area, sum.1 + (a + b + c) / 3.0 * area);
        }
    }

    sum
}

/// `geometry` of a part without what makes its faces overlap.
fn trimmed(geometry: &Geometry) -> Geometry {
    let mut geometry = geometry.clone();
    for face in geometry.vertices.as_chunks_mut::<4>().0 {
        let corners = face.map(|v| v.position);
        for (i, vertex) in face.iter_mut().enumerate() {
            for next in [1, 3] {
                let away = corners[i] - corners[(i + next) % 4];
                vertex.position -= away.normalize_or_zero() * OVERLAP;
            }
        }
    }

    geometry
}

/// The same for parts where their copies stand.
fn extent_of_copies(copies: &[Copy], parts: &[Chunk]) -> (f32, Vec3) {
    let mut sum = (0.0, Vec3::ZERO);
    for copy in copies {
        let part = &parts[copy.part as usize];
        let (area, middle) = extent(&[&part.solid, &part.open].map(trimmed));
        sum.0 += area;
        sum.1 += copy.place.transform_vector3(middle) + copy.place.w_axis.truncate() * area;
    }

    sum
}

/// Nothing is missing, doubled or out of place, also where a building bends.
#[test]
fn copies_cover_the_whole_outside() {
    let looks = [Look::Painted, Look::Detailed];
    for (building, look) in super::samples().flat_map(|b| looks.map(|look| (b.clone(), look))) {
        let (copies, parts) = Kit::new(look).assemble(&building);
        let blocks = building.blocks().map(|(_, block)| block);
        let chunks: Vec<_> = blocks
            .flat_map(|block| {
                let zones = Zone::outside(block).into_iter();
                zones.map(move |zone| Chunk::new(block, zone, look))
            })
            .collect();

        let own = extent(chunks.iter().flat_map(|c| [&c.solid, &c.open]));
        let shared = extent_of_copies(&copies, &parts);
        let spec = building.spec;
        assert!(
            (own.0 - shared.0).abs() < own.0 * 1e-3,
            "{spec:?}, {look:?}: {} instead of {} square metres",
            shared.0,
            own.0
        );
        let off = own.1.distance(shared.1) / own.0;
        assert!(off < 0.05, "{spec:?}, {look:?}: off by {off} m");
    }
}

/// If the key of a part left out anything the painter looks at, it would depend on which building
/// came first.
#[test]
fn a_part_is_the_same_whoever_needs_it_first() {
    let kinds = Kind::ALL.into_iter().filter(|k| *k != Kind::RingHouse);
    for (kind, look) in kinds.flat_map(|k| [(k, Look::Painted), (k, Look::Detailed)]) {
        let buildings = [3, 4, 5].map(|seed| {
            Building::generate(Spec {
                sections: 2,
                ..Spec::usual(kind, seed)
            })
        });
        let mut kit = Kit::new(look);
        let mut shared = Vec::new();
        for building in &buildings {
            let (copies, new) = kit.assemble(building);
            shared.extend(new);
            let (own_copies, own) = Kit::new(look).assemble(building);
            assert_eq!(copies.len(), own_copies.len());

            let mut pairs = HashMap::new();
            for (copy, own_copy) in copies.iter().zip(&own_copies) {
                pairs.insert(copy.part, own_copy.part);
                assert_eq!(copy.colours, own_copy.colours);
            }
            for (one, other) in pairs {
                assert_same(&shared[one as usize], &own[other as usize], kind);
            }
        }
    }
}

/// Windows must not go on or off when a building gets meshes of its own, or turns into a box.
#[test]
fn windows_keep_their_lamps() {
    for kind in [Kind::Khrushchyovka, Kind::HdbSlab, Kind::RingHouse] {
        let building = Building::generate(Spec::usual(kind, 17));
        let lamps_of = |lamps: Vec<u8>| -> BTreeSet<u8> {
            let lamps = lamps.into_iter();
            lamps.filter(|lamp| *lamp != lamps::NONE).collect()
        };

        let (copies, _) = Kit::new(Look::Painted).assemble(&building);
        let of_copies = lamps_of(copies.iter().map(|c| c.lamp).collect());
        // Sets, as a landing in front of a window splits it into two faces.
        let own = Zone::outside(&building).into_iter().flat_map(|zone| {
            let chunk = Chunk::new(&building, zone, Look::Painted);
            let panes = chunk.open.vertices.into_iter().filter(|v| v.record > 0.0);
            panes.map(|v| v.lamp).collect::<Vec<_>>()
        });
        assert_eq!(of_copies, lamps_of(own.collect()), "{kind:?}");

        let far = far::chunk(&building);
        let of_far = far.texels.chunks(4).map(|texel| texel[3]);
        let of_far = lamps_of(of_far.filter(|lamp| *lamp < 255).collect());
        assert!(of_far.len() > 20, "{kind:?}");
        assert!(of_far.is_subset(&of_copies), "{kind:?}");
    }
}

/// Check that two bakings of a part are equal.
fn assert_same(one: &Chunk, other: &Chunk, kind: Kind) {
    assert_eq!(one.size, other.size, "{kind:?}");
    assert!(one.texels == other.texels, "{kind:?}: painted differently");
    for (one, other) in [(&one.solid, &other.solid), (&one.open, &other.open)] {
        assert_eq!(one.indices, other.indices, "{kind:?}");
        for (a, b) in one.vertices.iter().zip(&other.vertices) {
            assert!(a.position.distance(b.position) < 1e-3, "{kind:?}");
            assert_eq!((a.texel, a.record), (b.texel, b.record), "{kind:?}");
            let off = [0, 1, 2, 3].map(|i| (a.area[i] - b.area[i]).abs());
            assert!(off.iter().all(|off| *off < 1e-2), "{kind:?}: {off:?}");
        }
    }
}

/// The point of it all: the tenth building needs hardly anything new.
#[test]
fn buildings_of_a_type_share_parts() {
    for (kind, look) in [
        (Kind::Khrushchyovka, Look::Painted),
        (Kind::P44, Look::Painted),
        (Kind::Danchi, Look::Painted),
        // Its laundry hangs differently at every window.
        (Kind::HdbSlab, Look::Painted),
        (Kind::HdbSlab, Look::Detailed),
    ] {
        let mut kit = Kit::new(look);
        let new = (1..=10).map(|seed| {
            let building = Building::generate(Spec::usual(kind, seed));
            let (copies, new) = kit.assemble(&building);
            (copies.len(), new.len())
        });
        let (copies, new) = new.last().unwrap_or_default();

        assert!(
            new * 10 < copies,
            "{kind:?} {look:?}: {new} new of {copies}"
        );
    }
}

/// A forgotten part is baked again when it is needed, the same as before and under its old number,
/// while those of others stay as they are.
#[test]
fn forgotten_parts_come_back_the_same() {
    let kind = Kind::Khrushchyovka;
    let [one, other] = [1, 2].map(|seed| Building::generate(Spec::usual(kind, seed)));
    let mut kit = Kit::new(Look::Painted);
    let (first, baked) = kit.assemble(&one);
    let (second, _) = kit.assemble(&other);
    let shared: BTreeSet<u32> = second.iter().map(|copy| copy.part).collect();
    let own = first.iter().map(|copy| copy.part);
    let own: BTreeSet<u32> = own.filter(|part| !shared.contains(part)).collect();
    let own: Vec<u32> = own.into_iter().collect();
    assert!(!own.is_empty() && own.len() < baked.len());
    let known = kit.len();

    kit.forget(&own);
    assert_eq!(kit.len(), known - own.len());
    let (again, rebaked) = kit.assemble(&one);
    assert_eq!(again, first);
    assert_eq!(rebaked.len(), own.len());
    for (number, chunk) in own.iter().zip(&rebaked) {
        assert_same(&baked[*number as usize], chunk, kind);
    }
    assert_eq!(kit.assemble(&other).0, second);
    assert_eq!(kit.len(), known);
}
