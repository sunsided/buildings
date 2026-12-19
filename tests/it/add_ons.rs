//! What tenants hang out of their windows.

use std::collections::BTreeSet;

use buildings::building::{Building, OpeningKind};
use buildings::catalog::Design;
use buildings::solids::add_ons::AddOns;
use buildings::solids::{Material, Solid};
use buildings::spec::{Kind, Spec, Wear};
use glam::IVec3;

/// Every flat has everything.
const ALL: AddOns = AddOns {
    cages: 1.0,
    poles: 1.0,
    coolers: 1.0,
};

/// The building of `spec` with other add-ons than its type has.
pub fn with(spec: Spec, add_ons: AddOns) -> Building {
    let design = Design {
        add_ons,
        ..Design::of(spec)
    };

    Building::with_design(spec, design)
}

/// What `building` has because of its add-ons: all that the same one without them does not have.
fn added(building: &Building) -> Vec<Solid> {
    let plain = with(building.spec, AddOns::NONE);
    let before: BTreeSet<_> = plain.solids.iter().map(key).collect();
    let kept = building.solids.iter().filter(|s| before.contains(&key(s)));
    assert!(kept.eq(&plain.solids), "{:?}", building.spec);

    let new = building.solids.iter().filter(|s| !before.contains(&key(s)));
    new.copied().collect()
}

/// A solid as something that can be sorted.
fn key(solid: &Solid) -> ([i32; 3], [i32; 3], u8, u32) {
    let [min, max] = [solid.bounds.min, solid.bounds.max].map(|p| p.to_array());

    (min, max, solid.material as u8, solid.seed)
}

#[test]
fn add_ons_are_in_nobodys_way() {
    // Poles only go where there is no cage.
    let without_cages = AddOns { cages: 0.0, ..ALL };
    // The dressed stone of this one stands out too far for them.
    let kinds = Kind::ALL.into_iter().filter(|k| *k != Kind::FrankfurterTor);
    for (kind, add_ons) in
        kinds.flat_map(|kind| [ALL, without_cages].map(|add_ons| (kind, add_ons)))
    {
        let building = with(
            Spec {
                sections: 2,
                ..Spec::usual(kind, 17)
            },
            add_ons,
        );
        let added = added(&building);
        assert!(!added.is_empty(), "{kind:?}");

        let design = &building.design;
        for solid in &added {
            let bounds = solid.bounds;
            // Before the facade of their storey, which may step back.
            let storey = (bounds.max.y - 1 - design.plinth).div_euclid(design.storey_height);
            let [front, back] = design.insets(storey);
            assert!(
                bounds.max.z <= front || bounds.min.z >= building.depth() - back,
                "{kind:?}: {solid:?} is in the house"
            );
            let near = building.index.touching(&bounds).into_iter();
            let others = near.map(|i| &building.solids[i as usize]);
            for other in others.filter(|other| *other != solid) {
                // The corners of a cage are one.
                let is_one = [solid, other].iter().all(|s| s.material == Material::Bars)
                    && added.contains(other);
                assert!(
                    is_one || bounds.intersect(&other.bounds).is_none(),
                    "{kind:?}: {solid:?} and {other:?}"
                );
            }
        }
    }
}

/// Nothing but a cage hangs right before an opening.
#[test]
fn add_ons_leave_windows_free() {
    let spec = Spec::usual(Kind::HdbSlab, 17);
    let building = with(spec, AddOns { cages: 0.0, ..ALL });
    for solid in added(&building) {
        let bounds = solid.bounds;
        let is_before = building.openings.iter().any(|o| {
            o.far
                && o.x[0] < bounds.max.x
                && bounds.min.x < o.x[1]
                && o.y[0] < bounds.max.y
                && bounds.min.y < o.y[1]
        });

        assert!(!is_before, "{solid:?}");
    }
}

#[test]
fn flats_of_one_facade_differ() {
    let spec = Spec::usual(Kind::HdbSlab, 17);
    let building = Building::generate(spec);
    let length = building.design.section.length();
    let added = added(&building);
    let on_storey = |storey: i32, material| {
        let low = building.design.plinth + storey * building.design.storey_height;
        let own = added.iter().filter(|s| {
            s.material == material
                && s.bounds.min.x < length
                && (low..low + building.design.storey_height).contains(&s.bounds.max.y)
        });
        own.map(|s| s.bounds.min.x).collect::<BTreeSet<_>>()
    };

    for material in [Material::Pole, Material::Cooler] {
        let places: BTreeSet<_> = (1..10).map(|storey| on_storey(storey, material)).collect();
        assert!(places.len() > 5, "{material:?}: {places:?}");
    }
    let new = Building::generate(Spec {
        wear: Wear::New,
        ..spec
    });
    assert_eq!(self::added(&new), [], "nobody has moved in yet");
}

/// One cannot climb from one caged balcony to the next, nor into the last one from the roof.
#[test]
fn cages_close_balconies() {
    let spec = Spec::usual(Kind::KhuTapThe, 17);
    let building = with(
        spec,
        AddOns {
            cages: 1.0,
            ..AddOns::NONE
        },
    );
    let design = &building.design;
    let added = added(&building);
    let doors = building.openings.iter();
    let doors = doors.filter(|o| o.kind == OpeningKind::BalconyDoor);
    for door in doors {
        let storey = (door.y[0] - design.plinth) / design.storey_height;
        let x = i32::midpoint(door.x[0], door.x[1]);
        let edge = building.depth() + design.balcony_depth;
        let is_filled = |p: IVec3| added.iter().any(|s| s.bounds.contains(p));
        let floor = design.plinth + storey * design.storey_height;
        let top = floor + design.storey_height - 2;
        let height = (floor..top).find(|y| is_filled(IVec3::new(x, *y, edge - 1)));
        let height = height.expect("a cage");
        assert!((height..top).all(|y| is_filled(IVec3::new(x, y, edge - 1))));
        assert!(
            building.is_opaque(IVec3::new(x, height - 1, edge - 1)),
            "{door:?}"
        );

        let is_last = storey + 1 == design.storeys;
        let above = IVec3::new(x, top - 1, edge - 2);
        assert_eq!(is_filled(above), is_last, "{door:?}");
    }
}
