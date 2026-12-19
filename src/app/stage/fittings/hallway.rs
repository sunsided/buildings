//! The lamps of what tenants share: the landings of stairwells, corridors and open galleries.
//!
//! Each hangs from the ceiling. Those on landings and in corridors go on and off with the lamp of their
//! room, those on galleries are lit all night. Of all of them, a few are dead or failing.

use glam::IVec3;

use super::{Fitting, Light, Piece, Region, own_lamp};
use crate::building::Building;
use crate::lamps;
use crate::plan::RoomKind;
use crate::solids::stairs;
use crate::units::{IBox, PER_METRE};

/// From one lamp to the next along corridors and galleries, in units.
const APART: i32 = 6 * PER_METRE;

/// How far below the floor above the lamp of a storey is found, at most, in units.
const REACH: i32 = 5 * PER_METRE;

/// Half the length of a tube, in units, which has to fit below the ceiling.
const HALF_TUBE: i32 = 11;

/// Kinds of lamps, for their numbers.
const LANDINGS: u32 = 83;
/// See [`LANDINGS`].
const CORRIDORS: u32 = 84;
/// See [`LANDINGS`].
const GALLERIES: u32 = 85;
/// See [`LANDINGS`].
const SWITCHES: u32 = 86;

/// What hangs from a ceiling to light what tenants share.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(in crate::app::stage) enum Lamp {
    /// A bulb without a shade, warm.
    Bulb,
    /// A flat dome of opal glass, warm.
    Dome,
    /// A fluorescent tube under a strip of metal, cold and a little green, along `x`.
    Tube,
}

impl Lamp {
    /// What it is made of, hanging from the origin, in metres.
    pub fn pieces(self) -> Vec<Piece> {
        match self {
            Self::Bulb => vec![
                Piece::new([-0.02, -0.07, -0.02], [0.02, 0.0, 0.02], [40, 38, 34, 1]),
                Piece::new(
                    [-0.035, -0.14, -0.035],
                    [0.035, -0.07, 0.035],
                    [255, 205, 130, 255],
                ),
            ],
            Self::Dome => vec![Piece::new(
                [-0.14, -0.08, -0.14],
                [0.14, 0.0, 0.14],
                [255, 222, 168, 255],
            )],
            Self::Tube => vec![
                Piece::new(
                    [-0.64, -0.035, -0.06],
                    [0.64, 0.0, 0.06],
                    [196, 198, 194, 1],
                ),
                Piece::new(
                    [-0.6, -0.07, -0.025],
                    [0.6, -0.035, 0.025],
                    [222, 244, 232, 255],
                ),
            ],
        }
    }
}

/// The lamps on the landings of `building`, a block, one on each storey of each stairwell.
pub(super) fn on_landings(building: &Building, region: Region) -> Vec<Fitting> {
    let design = &building.design;
    if !design.has_stairs() {
        return Vec::new();
    }

    let [[from, to], _] = design.stairwell();
    let [front, back] = stairs::landing(design);
    let z = i32::midpoint(front, back);
    let lamp = region.landing();
    let mut fittings = Vec::new();
    for section in 0..building.spec.sections {
        let x = building.design.section.length() * section + i32::midpoint(from, to);
        let Some(room) = stairwell(building, section) else {
            continue;
        };
        for storey in 0..design.storeys {
            let floor = design.plinth + storey * design.storey_height;
            let own = own_lamp(building, LANDINGS, fittings.len());
            let light = Light::Room { lamp: room, own };
            fittings.extend(hanging(building, IVec3::new(x, floor, z), lamp, light));
            if region.has_glowing_switches() {
                let switch = IVec3::new(x, floor + PER_METRE * 11 / 10, back);
                fittings.extend(glowing_switch(building, switch, fittings.len()));
            }
        }
    }

    fittings
}

/// The lamp of the stairwell of a section, if it has one.
fn stairwell(building: &Building, section: i32) -> Option<u8> {
    let rooms = (0..).zip(&building.rooms);
    let mut wells = rooms.filter(|(_, r)| r.kind == RoomKind::Stair && r.section == section);

    wells
        .next()
        .map(|(index, _)| lamps::in_room(building, index))
}

/// The lamp hanging from the ceiling above `floor`, if there is room for it. It goes on with `light`.
fn hanging(building: &Building, floor: IVec3, lamp: Lamp, light: Light) -> Option<Fitting> {
    let start = floor + IVec3::Y * 4;
    if building.is_opaque(start) {
        return None;
    }

    let up = (start.y..start.y + REACH).map(|y| start.with_y(y));
    let ceiling = up.clone().find(|at| building.is_opaque(*at))?;
    // A tube must not reach into a wall.
    let ends = [-HALF_TUBE, HALF_TUBE].map(|dx| ceiling + IVec3::new(dx, -1, 0));
    if lamp == Lamp::Tube && ends.iter().any(|end| building.is_opaque(*end)) {
        return None;
    }

    Some(Fitting {
        place: building.bend.frame(ceiling.as_vec3()),
        pieces: lamp.pieces(),
        light,
    })
}

/// The glow lamp in the switch of the stairwell timer on the wall at `at`, which shows where it is in the
/// dark. `index` tells it apart.
fn glowing_switch(building: &Building, at: IVec3, index: usize) -> Option<Fitting> {
    let is_wall = building.is_opaque(at) && !building.is_opaque(at - IVec3::Z);
    let own = own_lamp(building, SWITCHES, index);

    is_wall.then(|| Fitting {
        place: building.bend.frame(at.as_vec3()),
        pieces: vec![
            Piece::new(
                [-0.04, -0.04, -0.015],
                [0.04, 0.04, 0.0],
                [214, 210, 200, 1],
            ),
            Piece::new(
                [-0.006, 0.02, -0.02],
                [0.006, 0.03, -0.015],
                [255, 120, 40, 255],
            ),
        ],
        light: Light::Sign(own),
    })
}

/// The lamps along the corridors of `building`, a block.
pub(super) fn in_corridors(building: &Building, region: Region) -> Vec<Fitting> {
    let rooms = (0..).zip(&building.rooms);
    let corridors = rooms.filter(|(_, room)| room.kind == RoomKind::Corridor);
    let lamp = region.corridor();
    let mut fittings = Vec::new();
    for (index, room) in corridors {
        let room_lamp = lamps::in_room(building, index);
        for volume in &room.volumes {
            for at in along(volume) {
                let own = own_lamp(building, CORRIDORS, fittings.len());
                let light = Light::Room {
                    lamp: room_lamp,
                    own,
                };
                fittings.extend(hanging(building, at, lamp, light));
            }
        }
    }

    fittings
}

/// Where lamps go along `volume`, on its floor: [`APART`] from each other along its longer side, half that
/// from its ends, in its middle across.
fn along(volume: &IBox) -> Vec<IVec3> {
    let size = volume.size();
    let axis = if size.x >= size.z { 0 } else { 2 };
    let length = size[axis];
    let lamps = (length / APART).max(1);
    let step = length / lamps;
    let middle = (volume.min + volume.max) / 2;

    (0..lamps)
        .map(|i| {
            let mut at = middle.with_y(volume.min.y);
            at[axis] = volume.min[axis] + step / 2 + i * step;
            at
        })
        .collect()
}

/// The lamps under the galleries of `building`, a block: under each floor and under the cover above the
/// last. They are lit all night.
pub(super) fn on_galleries(building: &Building, region: Region) -> Vec<Fitting> {
    let design = &building.design;
    let Some(depth) = design.gallery.filter(|depth| *depth >= PER_METRE) else {
        return Vec::new();
    };

    let [before, after] = design.gallery_beyond;
    let x = [-before, building.length() + after];
    let lamp = region.gallery();
    let mut fittings = Vec::new();
    for storey in 0..design.storeys {
        let floor = design.plinth + storey * design.storey_height;
        let gallery = IBox::new(x, [floor, floor + 1], [-depth, 0]);
        for at in along(&gallery) {
            let own = own_lamp(building, GALLERIES, fittings.len());
            fittings.extend(hanging(building, at, lamp, Light::Tube(own)));
        }
    }

    fittings
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec::{Kind, Spec};

    /// What hangs from a ceiling is below it, with air around it.
    fn hangs_freely(building: &Building, fitting: &Fitting) -> bool {
        let to_local = |p: glam::Vec3| building.bend.to_local(fitting.place.transform_point3(p));
        let top = to_local(glam::Vec3::ZERO);
        let below = to_local(glam::Vec3::new(0.0, -0.03, 0.0))
            .floor()
            .as_ivec3();

        building.is_opaque(top.floor().as_ivec3()) && !building.is_opaque(below)
    }

    #[test]
    fn every_storey_of_a_stairwell_has_a_lamp() {
        for kind in [Kind::Khrushchyovka, Kind::Wbs70, Kind::Danchi, Kind::Kt] {
            let building = Building::generate(Spec::usual(kind, 17));
            let fittings = on_landings(&building, Region::of(kind));
            let lamps = fittings
                .iter()
                .filter(|f| matches!(f.light, Light::Room { .. }));
            let expected = building.spec.sections * building.design.storeys;
            assert_eq!(
                super::super::count(lamps.count()).cast_signed(),
                expected,
                "{kind:?}"
            );
            for fitting in fittings
                .iter()
                .filter(|f| matches!(f.light, Light::Room { .. }))
            {
                assert!(hangs_freely(&building, fitting), "{kind:?}");
            }
        }
    }

    #[test]
    fn galleries_and_corridors_are_lit_along_their_length() {
        for kind in Kind::ALL {
            let building = Building::generate(Spec::usual(kind, 17));
            for (_, block) in building.blocks() {
                let region = Region::of(kind);
                let galleries = on_galleries(block, region);
                let corridors = in_corridors(block, region);
                if block.design.gallery.is_some_and(|depth| depth >= PER_METRE) {
                    let metres = block.length() / PER_METRE;
                    let least = block.design.storeys * (metres / 12).max(1);
                    let lit = super::super::count(galleries.len()).cast_signed();
                    assert!(lit >= least, "{kind:?}: {lit} < {least}");
                }
                if block.design.section.has(RoomKind::Corridor) {
                    assert!(!corridors.is_empty(), "{kind:?}");
                }
                for fitting in galleries.iter().chain(&corridors) {
                    assert!(hangs_freely(block, fitting), "{kind:?}");
                }
            }
        }
    }

    #[test]
    fn lamps_follow_the_lamp_of_their_room() {
        let building = Building::generate(Spec::usual(Kind::Tongzilou, 17));
        for fitting in in_corridors(&building, Region::of(Kind::Tongzilou)) {
            let Light::Room { lamp, .. } = fitting.light else {
                panic!("{:?}", fitting.light);
            };
            assert!(lamp >= lamps::CORRIDORS);
        }
        for fitting in on_landings(&building, Region::of(Kind::Tongzilou)) {
            let Light::Room { lamp, .. } = fitting.light else {
                panic!("{:?}", fitting.light);
            };
            assert!((lamps::STAIRS..lamps::CORRIDORS).contains(&lamp));
        }
    }
}
