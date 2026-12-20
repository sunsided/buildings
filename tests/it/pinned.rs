//! The first building type is finished: pictures of it are kept in `docs/looks`, so work on other
//! types must not change it.

use std::hash::{Hash, Hasher};

use buildings::building::Building;
use buildings::mesh::Zone;
use buildings::mesh::bake::Chunk;
use buildings::solids::{Material, Solid};
use buildings::spec::{Kind, Look, Spec, Wear};

/// A hash that stays the same between compiler versions: FNV-1a.
struct Fnv(u64);

impl Hasher for Fnv {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 = (self.0 ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3);
        }
    }
}

#[test]
fn the_khrushchyovka_stays_as_it_is() {
    let prints = [(17, 4), (1, 1), (37, 4), (99, 8)].map(|(seed, sections)| {
        let building = Building::generate(Spec {
            kind: Kind::Khrushchyovka,
            seed,
            sections,
            wear: Wear::Worn,
        });
        let mut print = Fnv(0xcbf2_9ce4_8422_2325);
        // The leaves of the street doors came later, and stand inside.
        let later = |s: &&Solid| s.material == Material::Leaf && s.seed > 1;
        for solid in building.solids.iter().filter(|s| !later(s)) {
            let [min, max] = [solid.bounds.min, solid.bounds.max].map(|p| p.to_array());
            (min, max, format!("{:?}", solid.material), solid.seed).hash(&mut print);
        }
        for o in &building.openings {
            (format!("{:?}", o.kind), o.far, o.x, o.y, o.seed).hash(&mut print);
        }

        print.finish()
    });

    assert_eq!(
        prints,
        [
            300_528_119_370_335_914,
            15_685_152_560_164_497_082,
            12_829_672_185_180_648_475,
            9_942_640_250_209_230_769
        ]
    );
}

/// Its painted texels, and where they go. The detailed look is drawn by a shader, so only pictures
/// can tell about that.
#[test]
fn the_paint_of_the_khrushchyovka_stays_as_it_is() {
    let building = Building::generate(Spec::usual(Kind::Khrushchyovka, 17));
    let zones = [
        Zone::Outside {
            section: 0,
            band: 0,
        },
        Zone::Outside {
            section: 3,
            band: 1,
        },
        Zone::Flats {
            section: 1,
            storey: 2,
        },
    ];
    let prints = [Look::Painted, Look::Voxel].map(|look| {
        let mut print = Fnv(0xcbf2_9ce4_8422_2325);
        for zone in zones {
            let chunk = Chunk::new(&building, zone, look);
            print.write(&chunk.texels);
            for vertex in chunk.solid.vertices.iter().chain(&chunk.open.vertices) {
                let numbers = vertex.position.to_array().into_iter().chain(vertex.texel);
                numbers.for_each(|n| print.write(&n.to_le_bytes()));
            }
        }

        print.finish()
    });

    // Changed on purpose three times: when street doors got open leaves, in the first zone and there
    // only in the reveals of the doors; when its flats got the Soviet style of the others, in the third
    // zone only; and when the tastes of its households came to differ from house to house.
    assert_eq!(
        prints,
        [7_893_184_137_894_392_838, 4_579_021_628_763_689_132]
    );
}
