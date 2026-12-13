//! What a surface is, instead of how each texel of it looks: the detailed finish is computed per
//! pixel by a shader, which only needs to know the material, its colours and its shape.
//!
//! All choices are those of the painter, so a building keeps its curtains, colours and wallpapers
//! in every look.

use super::palette::{self, CHALK, CONCRETE, ENAMELS, Ramp, Rgb, WOOD};
use super::{Texel, cladding, facade, inside, window};
use crate::catalog::Cladding;
use crate::noise;
use crate::plan::RoomKind;
use crate::solids::Material;
use crate::spec::Wear;
use crate::units::{Dir, Rect};

/// The patterns `detail.wgsl` can draw. The numbers are shared with it.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Pattern {
    /// A concrete wall panel with sealed joints. Detail: 1 if painted, 0 if covered with grit.
    Panel = 1,
    /// Smooth cast concrete.
    Concrete = 2,
    /// Rough render at the foot of the building.
    Plinth = 3,
    /// Roofing felt.
    Felt = 4,
    /// Brickwork.
    Brick = 5,
    /// Painted slats.
    Slats = 6,
    /// Sheet metal.
    Metal = 7,
    /// A corrugated balcony front.
    Sheet = 8,
    /// Bars. Detail: 1 for a banister with a wooden handrail.
    Bars = 9,
    /// A window. Detail: casements, plus four times the one with the airing pane; then
    /// what hangs behind it, numbered as in `window::curtain`.
    Window = 10,
    /// A balcony door, with the same second detail.
    BalconyDoor = 11,
    /// The street door.
    StreetDoor = 12,
    /// The quilted door of a flat.
    FlatDoor = 13,
    /// A white panelled door.
    RoomDoor = 14,
    /// Stairs: terrazzo above, whitewash below.
    Stair = 15,
    /// Wallpaper. Detail: the motif.
    Wallpaper = 16,
    /// Tiles up to a height, paint above. Detail: the height in units.
    Tiles = 17,
    /// The stairwell's oil paint and whitewash.
    OilPaint = 18,
    /// A whitewashed ceiling.
    Ceiling = 19,
    /// Parquet.
    Parquet = 20,
    /// A chequered tile floor.
    TileFloor = 21,
    /// Linoleum.
    Linoleum = 22,
    /// Plain painted wood: the edges of windows and doors.
    Plain = 23,
    /// Panels with small ceramic tiles.
    Mosaic = 24,
    /// Plaster. Detail: 1 if it imitates large stones.
    Stucco = 25,
    /// Blocks of stone.
    Stone = 26,
    /// Laminated panels with a steel rail: the cabin of a lift.
    Cabin = 27,
    /// Sheet metal with standing seams. Detail: 1 if it is copper, which does not rust.
    Seamed = 28,
    /// A window of many small panes.
    Sash = 29,
    /// Large glazed tiles.
    Ceramic = 30,
}

/// Everything the shader has to know about a surface.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Finish {
    /// What it is.
    pub pattern: Pattern,
    /// Its main colour: dark, medium and light.
    pub shades: [Rgb; 3],
    /// Two more colours, if the pattern has parts that differ.
    pub accents: [Rgb; 2],
    /// Two numbers with a meaning of their own in each [`Pattern`].
    pub details: [u8; 2],
    /// Varies it among others of its pattern.
    pub seed: u32,
    /// How far it has come down.
    pub wear: Wear,
    /// The rectangle the pattern is fitted to, on the surface's plane in building units.
    pub frame: Rect,
}

impl Finish {
    /// The finish of the surface `t` is on. The place of `t` only matters for walls made of
    /// panels: it has to be within one.
    #[must_use]
    pub fn of(t: &Texel) -> Self {
        match t.solid.material {
            Material::Window | Material::BalconyDoor | Material::StreetDoor => glazed(t),
            Material::Bars => bars(t),
            Material::Leaf => leaf(t),
            Material::Stair => Self::new(t, Pattern::Stair, CONCRETE).accents(CHALK, CHALK),
            Material::Wood => {
                let paint = noise::pick(t.solid.seed, &ENAMELS);
                Self::new(t, Pattern::Slats, paint).accents(WOOD, WOOD)
            }
            _ if t.room.is_some() => room(t),
            Material::Facade | Material::Inner => wall(t),
            Material::Moulding => Self::new(t, Pattern::Concrete, cladding::moulding_paint(t)),
            Material::Plinth => Self::new(t, Pattern::Plinth, CONCRETE).endless(),
            Material::BalconySheet => Self::new(t, Pattern::Sheet, facade::balcony_paint(t)),
            Material::Concrete => Self::new(t, Pattern::Concrete, CONCRETE),
            Material::Stone => Self::new(t, Pattern::Stone, palette::STONE)
                .accents(CONCRETE, palette::BRICK)
                .endless(),
            Material::Gold => Self::new(t, Pattern::Metal, ENAMELS[2]),
            Material::Sand => Self::new(t, Pattern::Concrete, palette::SAND).endless(),
            Material::Metal => Self::new(t, Pattern::Metal, palette::METAL),
            Material::Tin | Material::Copper => {
                let copper = u8::from(t.solid.material == Material::Copper);
                Self::new(t, Pattern::Seamed, cladding::seamed_paint(t))
                    .details([copper, 0])
                    .endless()
            }
            Material::Sash => Self::new(t, Pattern::Sash, CHALK),
            Material::Roof if t.dir == Dir::Up => {
                Self::new(t, Pattern::Felt, palette::FELT).endless()
            }
            Material::Roof => Self::new(t, Pattern::Metal, palette::METAL).endless(),
            Material::Brick => Self::new(t, Pattern::Brick, palette::BRICK),
        }
    }

    /// A finish fitted to the side of the box `t` is on.
    fn new(t: &Texel, pattern: Pattern, ramp: Ramp) -> Self {
        let bounds = t.solid.bounds;
        let [u, v] = t.dir.tangents();

        Self {
            pattern,
            shades: [1.0, 2.0, 3.0].map(|level| ramp.at(level)),
            accents: [Rgb([0; 3]); 2],
            details: [0; 2],
            seed: t.solid.seed,
            wear: t.wear(),
            frame: Rect {
                min: [bounds.min[u], bounds.min[v]],
                max: [bounds.max[u], bounds.max[v]],
            },
        }
    }

    /// With the medium shades of two more colours.
    fn accents(self, first: Ramp, second: Ramp) -> Self {
        Self {
            accents: [first.at(2.6), second.at(2.6)],
            ..self
        }
    }

    /// With these details.
    fn details(self, details: [u8; 2]) -> Self {
        Self { details, ..self }
    }

    /// Running on across all boxes, measured from the building's corner.
    fn endless(self) -> Self {
        self.above(0)
    }

    /// Running on across all boxes, measured from the height (or depth) `origin`.
    fn above(self, origin: i32) -> Self {
        let frame = Rect {
            min: [0, origin],
            max: [4096, origin + 4096],
        };

        Self { frame, ..self }
    }
}

/// The outer wall, as its cladding has it.
fn wall(t: &Texel) -> Finish {
    let ramp = facade::wall_paint(t);
    let seed = t.building.spec.seed;
    let coat = |pattern| Finish::new(t, pattern, ramp).accents(CONCRETE, palette::BRICK);
    match t.building.design.cladding {
        Cladding::Panels => panel(t),
        Cladding::Tiles => Finish {
            pattern: Pattern::Mosaic,
            ..panel(t)
        },
        Cladding::Stucco => {
            let limit = cladding::rusticated_up_to(t);
            let low = t.cell.y < limit;
            let base = t.building.design.plinth - 2;
            let finish = coat(Pattern::Stucco).details([u8::from(low), 0]);
            let mut finish = Finish { seed, ..finish }.above(if low { base } else { limit });
            if low {
                finish.frame.max[1] = limit;
            }

            finish
        }
        Cladding::Brick => coat(Pattern::Brick).endless(),
        Cladding::Ceramic => coat(Pattern::Ceramic).endless(),
        Cladding::Tuff => Finish {
            seed,
            ..coat(Pattern::Stone)
        }
        .endless(),
    }
}

/// A wall panel: every panel was cast on a different day.
fn panel(t: &Texel) -> Finish {
    let ramp = facade::wall_paint(t);
    let frame = facade::panel_frame(t);
    let place = glam::IVec3::new(frame.min[0], frame.min[1], t.dir.step().x + 2);
    let bare = [
        palette::WALLS[0],
        palette::AGGREGATE[1],
        palette::AGGREGATE[2],
    ];
    let painted = !bare.contains(&ramp);

    Finish {
        seed: noise::at(noise::mix(t.building.spec.seed, 31), place),
        frame,
        ..Finish::new(t, Pattern::Panel, ramp)
            .accents(CONCRETE, CONCRETE)
            .details([u8::from(painted), 0])
    }
}

/// Windows and outer doors; their narrow sides are plain wood.
fn glazed(t: &Texel) -> Finish {
    let frame = window::frame_paint(t);
    if !window::is_front(t) {
        return Finish::new(t, Pattern::Plain, frame);
    }

    let (curtain, cloth) = window::curtain(t);
    let hung = |pattern, first| {
        let finish = Finish::new(t, pattern, frame).details([first, curtain]);
        Finish {
            accents: [cloth, CHALK.at(3.0)],
            ..finish
        }
    };
    match t.solid.material {
        Material::Window => {
            let (parts, vent) = window::casements(t);
            hung(Pattern::Window, parts + 4 * vent)
        }
        Material::BalconyDoor => hung(Pattern::BalconyDoor, 1),
        _ => {
            let paint = window::street_door_paint(t);
            Finish::new(t, Pattern::StreetDoor, paint).accents(palette::METAL, palette::METAL)
        }
    }
}

/// Railings. Banisters run on from step to step.
fn bars(t: &Texel) -> Finish {
    if facade::in_stairwell(&t.solid.bounds, t) {
        return Finish::new(t, Pattern::Bars, palette::METAL)
            .accents(WOOD, WOOD)
            .details([1, 0]);
    }

    let paint = facade::balcony_paint(t);
    Finish::new(t, Pattern::Bars, paint).accents(paint, paint)
}

/// An inner door.
fn leaf(t: &Texel) -> Finish {
    if t.solid.seed == 1 {
        return Finish::new(t, Pattern::FlatDoor, ENAMELS[3]).accents(WOOD, WOOD);
    }
    if t.solid.seed > 1 {
        let paint = window::street_door_paint(t);
        return Finish::new(t, Pattern::RoomDoor, paint).accents(palette::METAL, palette::METAL);
    }

    Finish::new(t, Pattern::RoomDoor, CHALK).accents(palette::METAL, palette::METAL)
}

/// Walls, floors and ceilings as the room in front of them has them.
fn room(t: &Texel) -> Finish {
    let Some(room) = t.room else {
        return Finish::new(t, Pattern::Ceiling, CHALK);
    };
    let flat = room.flat.unwrap_or(0);
    let seeded = |finish: Finish| Finish {
        seed: noise::mix(flat, room.kind as u32),
        ..finish
    };
    let taste = |key| inside::taste(room, key);
    let finish = match (t.dir, room.kind) {
        (Dir::Up, RoomKind::Living | RoomKind::Bedroom | RoomKind::Tower) => {
            Finish::new(t, Pattern::Parquet, WOOD).endless()
        }
        (Dir::Up, RoomKind::Bath | RoomKind::InnerKitchen) => {
            Finish::new(t, Pattern::TileFloor, CHALK)
                .accents(ENAMELS[3], CHALK)
                .endless()
        }
        (Dir::Up, _) => Finish::new(t, Pattern::Linoleum, WOOD).endless(),
        (Dir::Down, _) | (_, RoomKind::Tower) => Finish::new(t, Pattern::Ceiling, CHALK).endless(),
        (_, RoomKind::Stair) => Finish::new(t, Pattern::OilPaint, inside::stair_paint(t))
            .accents(ENAMELS[3], CHALK)
            .above(inside::stair_level(t)),
        (_, RoomKind::Bath) => Finish::new(t, Pattern::Tiles, taste(81))
            .accents(CHALK, CHALK)
            .details([u8::MAX, 0])
            .above(inside::floor(t, room)),
        (_, RoomKind::Lift) => Finish::new(t, Pattern::Cabin, WOOD)
            .accents(palette::METAL, palette::METAL)
            .above(inside::floor(t, room)),
        (_, RoomKind::Kitchen | RoomKind::InnerKitchen) => {
            Finish::new(t, Pattern::Tiles, taste(82))
                .accents(taste(83), WOOD)
                .details([inside::TILES, 0])
                .above(inside::floor(t, room))
        }
        _ => {
            let (motif, paper) = inside::paper(room);
            Finish::new(t, Pattern::Wallpaper, paper)
                .accents(WOOD, WOOD)
                .details([motif, 0])
                .above(inside::floor(t, room))
        }
    };

    seeded(finish)
}
