//! Painting parts that many buildings share: the same wherever they are used, with the colours that
//! differ between copies left open.

use std::sync::LazyLock;

use glam::IVec3;

use super::palette::{self, Ramp};
use super::{Texel, add_ons, cladding, facade, window};
use crate::catalog::{Cladding, Design};
use crate::solids::{Material, Solid};
use crate::spec::Look;

/// How a part is painted.
#[derive(Copy, Clone, Debug)]
pub struct Part {
    /// Where its patterns and noise start, in building space.
    pub origin: IVec3,
    /// Tells it from others of the same shape.
    pub variant: u32,
}

/// A colour that differs between the copies of a part.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Slot {
    /// The outer wall.
    Wall = 0,
    /// Balcony, street door, bench, tin roof or laundry.
    Enamel = 1,
    /// Window frames.
    Frame = 2,
    /// Drapes.
    Cloth = 3,
}

/// Whether something of this material is painted as measured from the corner of its box, so that it
/// looks the same wherever it is.
#[must_use]
pub const fn is_fixture(material: Material) -> bool {
    matches!(
        material,
        Material::Window
            | Material::BalconyDoor
            | Material::StreetDoor
            | Material::Sash
            | Material::BalconySheet
            | Material::Bars
            | Material::Wood
            | Material::Cooler
            | Material::Pole
            | Material::Laundry
    )
}

/// `solid` as it is in a part: only those choices of its seed are left that are no colours.
#[must_use]
pub fn plain(solid: &Solid) -> Solid {
    let seed = match solid.material {
        Material::Window | Material::BalconyDoor => window::plain_seed(solid),
        _ => 0,
    };

    Solid { seed, ..*solid }
}

/// The grid lines within a section at which its facades can be cut: the joints between panels, or
/// where those would be.
#[must_use]
pub fn joints(design: &Design) -> Vec<i32> {
    facade::panel_lines(&design.section.cols, false).collect()
}

/// Whether all storeys between the lowest and the highest look alike, so their walls can come from
/// the same parts. Otherwise patterns run on from storey to storey.
#[must_use]
pub const fn has_joints(design: &Design) -> bool {
    matches!(design.cladding, Cladding::Panels | Cladding::Tiles)
}

/// The colours a copy brings along for what `t` is on, by [`Slot`], as numbers into [`ramps`].
#[must_use]
pub fn colours(t: &Texel, look: Look) -> [u8; 4] {
    let enamel = match t.solid.material {
        Material::StreetDoor => window::street_door_paint(t),
        Material::Wood => facade::slats_paint(t),
        Material::Tin => cladding::seamed_paint(t),
        Material::Laundry => add_ons::laundry_paint(t),
        _ => facade::balcony_paint(t),
    };
    let frame = match window::frame_paint(t) {
        // The detailed look does not make that difference.
        palette::WOOD if look != Look::Detailed => brown(),
        other => other,
    };
    let (_, cloth) = window::curtain(t);
    let all = ramps();
    let number = |ramp: Ramp| {
        let found = all.iter().position(|r| *r == ramp).unwrap_or_default();
        u8::try_from(found).unwrap_or_default()
    };

    [facade::wall_paint(t), enamel, frame, Ramp::cloth(cloth)].map(number)
}

/// Brown window frames, which the painter sets a shade darker than white ones.
fn brown() -> Ramp {
    palette::WOOD.darker(1)
}

/// All colours that copies of a part can have, each once, gathered the first time they are asked
/// for.
#[must_use]
pub fn ramps() -> &'static [Ramp] {
    /// See [`ramps`].
    static RAMPS: LazyLock<Vec<Ramp>> = LazyLock::new(gather_ramps);

    &RAMPS
}

/// See [`ramps`].
fn gather_ramps() -> Vec<Ramp> {
    let walls: [&[Ramp]; 13] = [
        &palette::WALLS,
        &palette::AGGREGATE,
        &palette::TILES_MOSCOW,
        &palette::TILES_BERLIN,
        &palette::STUCCO,
        &palette::TENEMENT,
        &palette::WHITEWASH,
        &palette::DANCHI,
        &palette::BEIJING,
        &palette::RIGA,
        &palette::TUFF,
        &palette::MEISSEN,
        &palette::KYIV,
    ];
    let others = [palette::METAL, palette::CHALK, palette::WOOD, brown()];
    let all = walls
        .into_iter()
        .flatten()
        .chain(&palette::ENAMELS)
        .chain(&others)
        .copied()
        .chain(window::DRAPES.map(Ramp::cloth));
    let mut ramps = Vec::new();
    for ramp in all {
        if !ramps.contains(&ramp) {
            ramps.push(ramp);
        }
    }

    ramps
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::building::Building;
    use crate::spec::{Kind, Spec};
    use crate::units::Dir;

    /// Otherwise a copy would silently get the first one instead.
    #[test]
    fn every_wall_has_a_number() {
        let all = ramps();
        assert!(all.len() <= 256);
        for kind in Kind::ALL {
            let design = Design::of(Spec::usual(kind, 1));
            assert!(design.walls.iter().all(|w| all.contains(w)), "{kind:?}");
        }
    }

    /// The marks of open colours must not be mistaken for real ones.
    #[test]
    fn no_real_colour_looks_open() {
        let mut shades = ramps().iter().flat_map(Ramp::shades);
        assert!(shades.all(|c| c.open_code().is_none()));
        assert_eq!(
            Ramp::open(Slot::Cloth).shades()[4].open_code(),
            Some(super::super::OPEN)
        );
    }

    /// A window keeps its curtain when a building is drawn from parts, but there are few different
    /// ones.
    #[test]
    fn windows_keep_their_curtains() {
        let building = Building::generate(Spec::default());
        let is_window = |s: &&Solid| s.material == Material::Window;
        let mut seeds = Vec::new();
        for solid in building.solids.iter().filter(is_window) {
            let plain = plain(solid);
            let hangings = [solid, &plain].map(|solid| {
                let t = Texel {
                    building: &building,
                    solid,
                    dir: Dir::ZNeg,
                    room: None,
                    cell: solid.bounds.min,
                    size: 1,
                    part: None,
                };
                (window::curtain(&t).0, window::casements(&t))
            });
            assert_eq!(hangings[0], hangings[1]);
            seeds.push(plain.seed);
        }

        seeds.sort_unstable();
        seeds.dedup();
        assert!(seeds.len() <= 48, "{} kinds of windows", seeds.len());
    }
}
