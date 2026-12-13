//! The first building type is finished: pictures of it are kept in `docs/looks`, so work on other
//! types must not change it.

use std::hash::{Hash, Hasher};

use buildings::building::Building;
use buildings::spec::{Kind, Spec};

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
        });
        let mut print = Fnv(0xcbf2_9ce4_8422_2325);
        for solid in &building.solids {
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
