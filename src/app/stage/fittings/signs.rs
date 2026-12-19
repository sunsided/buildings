//! What is lit or written at the doors and on the walls of a house, the way its region has it.
//!
//! Sources, read for this; what they do not say is estimated:
//! - Moscow, the history of its house signs: from the late 1970s light boxes of milky white plastic with
//!   blue letters in an aluminium frame, an oblong one with the name of the street and a square one with
//!   the number. They were everywhere until the mid-1990s.
//!   <https://www.mos.ru/news/item/85059073/>; the light panel for corners was approved in 1976:
//!   <https://www.mos.ru/news/item/12768073/>.
//! - Entrances have a canopy over the door: <https://ru.wikipedia.org/wiki/Подъезд>.
//! - Berlin wants house numbers lit by a light of the house, at the entrance and seen from the street; West
//!   Berlin since 1985, the East by 2000. So those of the GDR need not have been lit when new:
//!   <https://www.berlin.de/ba-tempelhof-schoeneberg/_assets/politik-und-verwaltung/aemter/stadtentwicklungsamt/vermessung/grundstuecksnummerierung/nummerierungsflyer_a4.pdf>.
//! - The switch of a German stairwell timer has a glow lamp that shows it in the dark:
//!   <https://de.wikipedia.org/wiki/Treppenlicht-Zeitschalter>.
//! - Each HDB block has two lit block signs, with letters 300 mm high:
//!   <https://www.mnd.gov.sg/newsroom/speeches/view/written-answer-by-ministry-of-national-development-on-whether-hdb-can-consider-painting-hdb-block-numbers-in-large-fonts-and-ensuring-that-hdb-block-numbers-or-block-number-light-boxes-are-visible-to-both-pedestrians-and-motorists>.
//! - Hong Kong's public housing had tungsten bulbs first, from the 1980s small twin fluorescent tubes:
//!   <https://www.legco.gov.hk/yr09-10/chinese/panels/hg/papers/hg0607cb1-2099-6-c.pdf>.
//! - The corridors of a tongzilou are dim: <https://zh.wikipedia.org/wiki/筒子楼>.
//!
//! Estimated: sizes and heights of all signs, the plate with the flats over Soviet doors, the bell panel
//! of German doors, which lamps hang where, the street names, and that block numbers in Japan, mainland
//! China, Hong Kong and Hanoi are painted on the end walls and not lit.

use std::collections::BTreeSet;

use glam::IVec3;

use super::font::{self, Face, HOLE, Texel};
use super::hallway::Lamp;
use super::{Fitting, Light, Piece, on_wall, own_lamp};
use crate::building::{Building, OpeningKind};
use crate::noise;
use crate::spec::Kind;
use crate::units::{PER_METRE, float};

/// Kinds of lamps, for their numbers.
const ENTRANCES: u32 = 90;
/// See [`ENTRANCES`].
const SIGNS: u32 = 91;

/// Milky white plastic, lit from inside.
const MILKY: Texel = [236, 236, 226, 255];
/// Blue letters of transparent film on it.
const BLUE_FILM: Texel = [34, 74, 196, 120];
/// An aluminium frame.
const ALUMINIUM: Texel = [168, 170, 172, 1];
/// White enamel.
const ENAMEL: Texel = [228, 230, 232, 1];
/// Blue paint.
const BLUE: Texel = [26, 56, 150, 1];

/// Where a house stands, as far as its lamps and signs are concerned.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(in crate::app::stage) enum Region {
    /// Russia, and what was built like it in the Soviet Union.
    Russia,
    /// Ukraine, with signs in Ukrainian.
    Ukraine,
    /// Poland.
    Poland,
    /// Latvia.
    Latvia,
    /// Armenia.
    Armenia,
    /// Mongolia.
    Mongolia,
    /// East and West Germany.
    Germany,
    /// Japan.
    Japan,
    /// Mainland China.
    China,
    /// Singapore.
    Singapore,
    /// Hong Kong.
    HongKong,
    /// Vietnam.
    Vietnam,
}

impl Region {
    /// That of a type.
    pub fn of(kind: Kind) -> Self {
        match kind {
            Kind::Kt | Kind::Khrushchivka => Self::Ukraine,
            Kind::Khrushchyovka
            | Kind::Brezhnevka
            | Kind::Stalinka
            | Kind::Kommunalka
            | Kind::P44
            | Kind::RingHouse => Self::Russia,
            Kind::Wbs70 | Kind::P2 | Kind::Qp64 | Kind::FrankfurterTor | Kind::Schlangenbader => {
                Self::Germany
            }
            Kind::Falowiec => Self::Poland,
            Kind::Series119 => Self::Latvia,
            Kind::TuffHouse | Kind::Series111 => Self::Armenia,
            Kind::Ugsarmal => Self::Mongolia,
            Kind::Danchi => Self::Japan,
            Kind::BeijingType2 | Kind::Tongzilou | Kind::ChangshaDormitory => Self::China,
            Kind::HdbSlab => Self::Singapore,
            Kind::TwinTower | Kind::MarkOne => Self::HongKong,
            Kind::KhuTapThe => Self::Vietnam,
        }
    }

    /// Whether its houses have light boxes with the street and number at their corners, as the Soviet
    /// Union had them.
    const fn has_light_boxes(self) -> bool {
        matches!(
            self,
            Self::Russia
                | Self::Ukraine
                | Self::Poland
                | Self::Latvia
                | Self::Armenia
                | Self::Mongolia
        )
    }

    /// The street on the light boxes, in the language of the region; `None` for only the number.
    const fn street(self) -> Option<&'static str> {
        match self {
            Self::Russia => Some("ул. САДОВАЯ"),
            Self::Ukraine => Some("вул. САДОВА"),
            Self::Poland => Some("UL. SZKOLNA"),
            Self::Latvia => Some("SKOLAS IELA"),
            _ => None,
        }
    }

    /// What hangs on the landings of stairwells.
    pub const fn landing(self) -> Lamp {
        match self {
            Self::Japan | Self::Singapore | Self::HongKong => Lamp::Tube,
            Self::China | Self::Vietnam => Lamp::Bulb,
            _ => Lamp::Dome,
        }
    }

    /// What hangs in corridors.
    pub const fn corridor(self) -> Lamp {
        match self {
            Self::China | Self::Vietnam => Lamp::Bulb,
            _ => Lamp::Tube,
        }
    }

    /// What hangs under galleries.
    pub const fn gallery(self) -> Lamp {
        match self {
            Self::Vietnam => Lamp::Bulb,
            _ => Lamp::Tube,
        }
    }

    /// What hangs over street doors.
    const fn entrance(self) -> Lamp {
        match self {
            Self::Japan | Self::Singapore | Self::HongKong => Lamp::Tube,
            Self::China | Self::Vietnam => Lamp::Bulb,
            _ => Lamp::Dome,
        }
    }

    /// Whether the switches of the stairwell timer glow.
    pub const fn has_glowing_switches(self) -> bool {
        matches!(self, Self::Germany)
    }
}

/// Whether the lit house number plates of `plates.rs` hang beside the street doors of a type: only in
/// Germany.
pub(in crate::app::stage) fn has_plates(kind: Kind) -> bool {
    Region::of(kind) == Region::Germany
}

/// The lamps over the street doors of all blocks of `house`, and the signs at them.
pub(super) fn at_doors(house: &Building, region: Region) -> Vec<Fitting> {
    let mut fittings = Vec::new();
    let mut flats = 0;
    for (_, block) in house.blocks() {
        let doors = block.openings.iter();
        let doors = doors.filter(|o| o.kind == OpeningKind::StreetDoor);
        for (number, door) in (0..).zip(doors) {
            let section = door.x[0].div_euclid(block.design.section.length());
            let middle = IVec3::new(i32::midpoint(door.x[0], door.x[1]), door.y[1], -door.out);
            let own = own_lamp(house, ENTRANCES, fittings.len());
            fittings.extend(entrance_lamp(house, block, middle, region, own));

            let first = flats + 1;
            flats += flats_of(block, section);
            if matches!(region, Region::Russia | Region::Ukraine) {
                let entrance = block.stairwells_before + number + 1;
                let face = entrance_plate(entrance, [first, flats]);
                fittings.extend(over_door(house, block, middle, face, Light::Dark));
            }
            if region == Region::Germany {
                let seed = noise::mix(house.spec.seed, noise::mix(SIGNS, first));
                let panel = bell_panel(seed, flats + 1 - first);
                let lit = if noise::chance(house.spec.seed, 0.5) {
                    Light::Sign(own_lamp(house, SIGNS, fittings.len()))
                } else {
                    Light::Dark
                };
                fittings.extend(beside_door(house, block, door.x[0], middle, panel, lit));
            }
        }
    }

    fittings
}

/// How many flats are reached from the stairwell of `section`.
fn flats_of(building: &Building, section: i32) -> u32 {
    let rooms = building.rooms.iter().filter(|room| room.section == section);
    let flats: BTreeSet<u32> = rooms.filter_map(|room| room.flat).collect();

    super::count(flats.len())
}

/// The lamp over the street door whose head is in the middle at `middle`: under its canopy if it has one,
/// else on the wall above it.
fn entrance_lamp(
    house: &Building,
    block: &Building,
    middle: IVec3,
    region: Region,
    own: u32,
) -> Option<Fitting> {
    let lamp = region.entrance();
    let light = Light::Sign(own);
    let canopy = (middle.y..middle.y + 10).map(|y| IVec3::new(middle.x, y, middle.z - 10));
    let canopy = canopy.take_while(|at| !block.is_opaque(*at)).last();
    if let Some(below) = canopy.filter(|at| block.is_opaque(*at + IVec3::Y)) {
        return Some(Fitting {
            place: block.bend.frame((below + IVec3::Y).as_vec3()),
            pieces: lamp.pieces(),
            light,
        });
    }

    let at = mount(
        house,
        block,
        IVec3::NEG_Z,
        middle + IVec3::Y * 4,
        [4, 3],
        [8, 6],
    )?;
    let mut pieces = vec![Piece::new(
        [-0.03, 0.0, -0.2],
        [0.03, 0.05, 0.0],
        [44, 44, 40, 1],
    )];
    pieces.extend(lamp.pieces().into_iter().map(|piece| Piece {
        low: piece.low + glam::Vec3::new(0.0, 0.0, -0.2),
        high: piece.high + glam::Vec3::new(0.0, 0.0, -0.2),
        ..piece
    }));

    Some(Fitting {
        place: on_wall(block, at, IVec3::NEG_Z),
        pieces,
        light,
    })
}

/// A sign over the door whose head is in the middle at `middle`, above its canopy if it has one.
fn over_door(
    house: &Building,
    block: &Building,
    middle: IVec3,
    (face, dot): (Face, f32),
    light: Light,
) -> Option<Fitting> {
    let half = half_of(&face, dot);
    let above = middle + IVec3::Y * (half[1] + 12);
    let at = mount(house, block, IVec3::NEG_Z, above, half, [24, 10])?;

    Some(sign(block, at, IVec3::NEG_Z, (face, dot), light, 0.02))
}

/// A sign beside the door that starts at `x`, a hand above the step.
fn beside_door(
    house: &Building,
    block: &Building,
    x: i32,
    middle: IVec3,
    (face, dot): (Face, f32),
    light: Light,
) -> Option<Fitting> {
    let half = half_of(&face, dot);
    let low = middle.y - crate::plan::DOOR_HEIGHT;
    let at = IVec3::new(x - 6 - half[0], low + PER_METRE * 13 / 10, middle.z);
    let at = mount(house, block, IVec3::NEG_Z, at, half, [10, 6])?;

    Some(sign(block, at, IVec3::NEG_Z, (face, dot), light, 0.025))
}

/// Half the size of `face`, written with dots `dot` metres large, in units, rounded up.
fn half_of(face: &Face, dot: f32) -> [i32; 2] {
    face.size.map(|dots| {
        let half = super::f32_of(dots) * dot * 0.5 * float(PER_METRE);
        crate::units::cell(half.ceil()) + 1
    })
}

/// A sign with `face` and dots `dot` metres large, on the wall at `at` that looks towards `out`, `deep`
/// metres deep. With no depth it is paint.
fn sign(
    block: &Building,
    at: IVec3,
    out: IVec3,
    (face, dot): (Face, f32),
    light: Light,
    deep: f32,
) -> Fitting {
    let [width, height] = face.size.map(|dots| super::f32_of(dots) * dot * 0.5);
    let piece = if deep > 0.0 {
        Piece::new([-width, -height, -deep], [width, height, 0.0], ALUMINIUM)
    } else {
        // A little in front of the wall, which would show through it.
        let piece = Piece::new([-width, -height, -0.015], [width, height, -0.015], HOLE);
        Piece {
            flat: true,
            ..piece
        }
    };

    Fitting {
        place: on_wall(block, at, out),
        pieces: vec![piece.with_face(face)],
        light,
    }
}

/// The plate over a Soviet door: the number of the entrance, and the first and last flat. White enamel
/// with blue letters, unlit, and dots of 1.5 cm.
fn entrance_plate(entrance: i32, [first, last]: [u32; 2]) -> (Face, f32) {
    let number = entrance.to_string();
    let flats = format!("кв. {first}-{last}");
    let width = font::measure(&number, 2).max(font::measure(&flats, 1)) + 6;
    let mut face = Face::new([width, 2 * font::HEIGHT + font::HEIGHT + 8], ENAMEL);
    rim(&mut face, BLUE);
    let big = font::measure(&number, 2);
    face.write([(width - big) / 2, 3], &number, 2, BLUE);
    let small = font::measure(&flats, 1);
    face.write([(width - small) / 2, 2 * font::HEIGHT + 5], &flats, 1, BLUE);

    (face, 0.015)
}

/// Some names that are often found in Germany, for bells.
const NAMES: [&str; 16] = [
    "MEIER", "SCHULZ", "WOLF", "LANGE", "BECKER", "KRAUSE", "VOGEL", "KOCH", "HAHN", "WEBER",
    "BAUER", "RICHTER", "LEHMANN", "FISCHER", "SCHMIDT", "NEUMANN",
];

/// The panel beside a German door: a grille to speak through, and a strip with a name and a button for
/// each of `flats` flats, in two columns where there are many. Names of 2 cm with dots of 4 mm.
fn bell_panel(seed: u32, flats: u32) -> (Face, f32) {
    /// Rows in a column at most.
    const ROWS: u32 = 12;
    /// Paper behind glass, lit from behind if the panel is lit.
    const PAPER: Texel = [236, 228, 196, 200];
    /// Black ink.
    const INK: Texel = [28, 28, 30, 20];
    /// A button.
    const BUTTON: Texel = [70, 72, 74, 1];
    /// The holes of the grille.
    const GRILLE: Texel = [40, 42, 44, 1];
    let flats = flats.max(1);
    let columns = flats.div_ceil(ROWS);
    let rows = flats.div_ceil(columns);
    let strip = NAMES
        .iter()
        .map(|name| font::measure(name, 1))
        .max()
        .unwrap_or(0)
        + 2;
    let column = strip + 6;
    let size = [columns * column + 3, rows * (font::HEIGHT + 3) + 12];
    let mut face = Face::new(size, ALUMINIUM);
    for x in (6..size[0] - 6).step_by(2) {
        for y in [3, 5, 7] {
            face.dot([x, y], GRILLE);
        }
    }

    for flat in 0..flats {
        let [x, y] = [
            2 + flat / rows * column,
            11 + flat % rows * (font::HEIGHT + 3),
        ];
        face.fill([x, y - 1], [x + strip - 1, y + font::HEIGHT], PAPER);
        let own = noise::mix(seed, flat);
        // Some have moved out.
        if !noise::chance(own, 0.12) {
            face.write([x + 1, y], noise::pick(own, &NAMES), 1, INK);
        }
        face.fill([x + strip + 1, y], [x + strip + 3, y + 2], BUTTON);
    }

    (face, 0.004)
}

/// A frame of one dot around `face`.
fn rim(face: &mut Face, texel: Texel) {
    let [width, height] = face.size.map(|s| s - 1);
    face.fill([0, 0], [width, 0], texel);
    face.fill([0, height], [width, height], texel);
    face.fill([0, 0], [0, height], texel);
    face.fill([width, 0], [width, height], texel);
}

/// What tells the number of `house` on its walls: light boxes at the corners of its first block, or the
/// number of the block on its ends.
pub(super) fn on_the_house(house: &Building, region: Region) -> Vec<Fitting> {
    let seed = house.spec.seed;
    if region.has_light_boxes() {
        return corners(house, region, seed % 10_000);
    }

    let (face, dots, light) = match region {
        Region::Japan => {
            let number = (seed % 40 + 1).to_string();
            (painted(&[(&number, 2), ("号棟", 1)], INDIGO), PAINT, false)
        }
        Region::China => {
            let number = (seed % 30 + 1).to_string();
            (painted(&[(&number, 2), ("号楼", 1)], RED), PAINT, false)
        }
        Region::HongKong => {
            let block = format!("BLOCK {}", seed % 60 + 1);
            (painted(&[(&block, 2)], RED), PAINT, false)
        }
        Region::Vietnam => {
            let letter = noise::pick(seed, &['A', 'B', 'C', 'D', 'E']);
            let block = format!("{letter}{}", seed / 5 % 9 + 1);
            (painted(&[(&block, 2)], INDIGO), PAINT, false)
        }
        Region::Singapore => (block_sign(seed % 900 + 100), &[0.03][..], true),
        _ => return Vec::new(),
    };

    let light = if light {
        Light::Sign(own_lamp(house, SIGNS, 0))
    } else {
        Light::Dark
    };
    let depth = if light == Light::Dark { 0.0 } else { 0.12 };
    let ends = [IVec3::NEG_X, IVec3::X];
    let placed = ends.map(|out| {
        let x = if out == IVec3::X { house.length() } else { 0 };
        dots.iter().find_map(|dot| {
            let half = half_of(&face, *dot);
            let top = house.top() - house.design.storey_height * 3 / 4 - half[1];
            let middle = IVec3::new(x, top, house.depth() / 2);
            let reach = [house.depth() / 2, house.design.storey_height * 3];
            let at = mount(house, house, out, middle, half, reach)?;

            Some(sign(house, at, out, (face.clone(), *dot), light, depth))
        })
    });

    placed.into_iter().flatten().collect()
}

/// The sizes of the dots of large letters painted on a wall, in metres: as large as there is room for.
const PAINT: &[f32] = &[0.12, 0.09, 0.06, 0.045];

/// Dark blue paint.
const INDIGO: Texel = [52, 62, 92, 1];
/// Red paint.
const RED: Texel = [150, 40, 32, 1];

/// Large letters painted on a wall: each text at its scale, side by side, their tops level.
fn painted(texts: &[(&str, u32)], ink: Texel) -> Face {
    let gap = 2;
    let widths: Vec<u32> = texts
        .iter()
        .map(|(text, scale)| font::measure(text, *scale))
        .collect();
    let width = widths.iter().sum::<u32>() + gap * super::count(texts.len());
    let mut face = Face::new([width, 2 * font::HEIGHT], HOLE);
    let mut x = 0;
    for ((text, scale), wide) in texts.iter().zip(widths) {
        face.write([x, 0], text, *scale, ink);
        x += wide + gap;
    }

    face
}

/// A lit block number of the HDB: white numbers on a dark box.
fn block_sign(number: u32) -> Face {
    /// The box.
    const DARK: Texel = [36, 40, 44, 1];
    /// The numbers, lit from behind.
    const WHITE: Texel = [250, 250, 240, 255];
    let text = number.to_string();
    let width = font::measure(&text, 2) + 6;
    let mut face = Face::new([width, 2 * font::HEIGHT + 6], DARK);
    face.write([3, 3], &text, 2, WHITE);

    face
}

/// The light boxes at both ends of the entrance side of the first block of `house`: the street, if the
/// region writes it, and the `number` beside it, nearer the corner.
fn corners(house: &Building, region: Region, number: u32) -> Vec<Fitting> {
    /// Dots of the boxes, in metres.
    const DOT: f32 = 0.02;
    let mut boxes = Vec::new();
    let number_face = light_box(&number.to_string(), 2);
    let street_face = region.street().map(|street| light_box(street, 1));
    let [number_half, street_half] = [Some(&number_face), street_face.as_ref()]
        .map(|face| face.map_or([0, 0], |face| half_of(face, DOT)));
    let half = [
        number_half[0] + street_half[0],
        number_half[1].max(street_half[1]),
    ];
    let low = house.design.plinth.max(PER_METRE) + PER_METRE * 2 + half[1];

    for (end, x) in [
        (-1, half[0] + PER_METRE / 2),
        (1, house.length() - half[0] - PER_METRE / 2),
    ] {
        let middle = IVec3::new(x, low, 0);
        let Some(at) = mount(
            house,
            house,
            IVec3::NEG_Z,
            middle,
            half,
            [PER_METRE * 6, PER_METRE * 2],
        ) else {
            continue;
        };

        let corner = at.x + end * (half[0] - number_half[0]);
        let own = own_lamp(house, SIGNS, boxes.len());
        let number = (number_face.clone(), DOT);
        boxes.push(sign(
            house,
            at.with_x(corner),
            IVec3::NEG_Z,
            number,
            Light::Sign(own),
            0.1,
        ));
        if let Some(face) = &street_face {
            let street = at.x - end * (half[0] - street_half[0]);
            let face = (face.clone(), DOT);
            boxes.push(sign(
                house,
                at.with_x(street),
                IVec3::NEG_Z,
                face,
                Light::Sign(own),
                0.1,
            ));
        }
    }

    boxes
}

/// A Soviet light box with `text` at `scale`: milky white, blue letters, an aluminium frame.
fn light_box(text: &str, scale: u32) -> Face {
    let width = font::measure(text, scale) + 6;
    let height = font::HEIGHT * scale + 6;
    let mut face = Face::new([width.max(height), height], MILKY);
    rim(&mut face, ALUMINIUM);
    let x = (face.size[0] - font::measure(text, scale)) / 2;
    face.write([x, 3], text, scale, BLUE_FILM);

    face
}

/// Where a sign `half` units large each way can hang on the wall of `block` that looks towards `out`,
/// within `reach` units of `middle` along the wall: the middle of its back, with the wall behind all of it
/// and nothing of `house` in front. `None` if there is no such place.
fn mount(
    house: &Building,
    block: &Building,
    out: IVec3,
    middle: IVec3,
    half: [i32; 2],
    reach: [i32; 2],
) -> Option<IVec3> {
    let along = if out.z == 0 { IVec3::Z } else { IVec3::X };
    let is_positive = out.x + out.y + out.z > 0;
    let cells = move |at: IVec3| {
        let rows = (-half[1]..half[1]).flat_map(move |y| (-half[0]..half[0]).map(move |u| [u, y]));
        rows.map(move |[u, y]| at + along * u + IVec3::Y * y)
    };
    let fits = |at: &IVec3| {
        let (wall, front) = if is_positive {
            (*at - out, *at)
        } else {
            (*at, *at + out)
        };
        cells(wall).all(|cell| block.is_opaque(cell))
            && cells(front).all(|cell| is_free(house, block, cell))
    };
    let offsets = |reach: i32| {
        let mut offsets: Vec<i32> = (-reach..=reach).step_by(2).collect();
        offsets.sort_by_key(|o| o.abs());
        offsets
    };

    let [across, up] = reach.map(offsets);
    let places = up.iter().flat_map(|y| across.iter().map(move |u| [*u, *y]));
    let places = places
        .flat_map(|[u, y]| (-6..10).map(move |o| middle + along * u + IVec3::Y * y + out * o));
    let mut places = places;

    places.find(fits)
}

/// Whether nothing of any block of `house` fills `cell` of `block`.
fn is_free(house: &Building, block: &Building, cell: IVec3) -> bool {
    let world = block.bend.to_world(cell.as_vec3() + 0.5);
    !block.is_opaque(cell)
        && house.blocks().all(|(_, other)| {
            let local = other.bend.to_local(world).floor().as_ivec3();
            !other.is_opaque(local)
        })
}

/// Whether the back of `fitting` touches a wall of `block`, and its front does not.
#[cfg(test)]
fn is_on_wall(block: &Building, fitting: &Fitting) -> bool {
    let back = fitting
        .place
        .transform_point3(glam::Vec3::new(0.0, 0.0, 0.03));
    let back = block.bend.to_local(back).floor().as_ivec3();
    let front = fitting
        .place
        .transform_point3(glam::Vec3::new(0.0, 0.0, -0.03));
    let front = block.bend.to_local(front).floor().as_ivec3();

    block.is_opaque(back) && !block.is_opaque(front)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec::Spec;

    #[test]
    fn each_region_has_its_own_signs() {
        assert_eq!(Region::of(Kind::Khrushchyovka), Region::Russia);
        assert_eq!(Region::of(Kind::Kt), Region::Ukraine);
        assert_eq!(Region::of(Kind::Schlangenbader), Region::Germany);
        assert_eq!(Region::of(Kind::Danchi), Region::Japan);
        assert_eq!(Region::of(Kind::HdbSlab), Region::Singapore);
        assert!(has_plates(Kind::Wbs70) && !has_plates(Kind::Danchi) && !has_plates(Kind::P44));
        assert!(!Region::Japan.has_light_boxes() && Region::Mongolia.has_light_boxes());
    }

    #[test]
    fn signs_hang_on_walls_and_not_in_them() {
        for kind in Kind::ALL {
            let house = Building::generate(Spec::usual(kind, 17));
            let region = Region::of(kind);
            let doors = at_doors(&house, region);
            let walls = on_the_house(&house, region);
            if region.has_light_boxes() {
                assert!(!walls.is_empty(), "{kind:?}");
            }
            if matches!(region, Region::Japan | Region::Singapore | Region::China) {
                assert!(!walls.is_empty(), "{kind:?}");
            }

            let entrances = house.blocks().map(|(_, block)| {
                let doors = block.openings.iter();
                doors.filter(|o| o.kind == OpeningKind::StreetDoor).count()
            });
            let lamps = doors.iter().filter(|f| matches!(f.light, Light::Sign(_)));
            assert!(lamps.count() >= entrances.sum(), "{kind:?}");

            for fitting in doors.iter().chain(&walls) {
                let is_flat = fitting.pieces.iter().all(|piece| piece.face.is_some());
                if !is_flat {
                    continue;
                }

                let on_some = house.blocks().any(|(_, block)| is_on_wall(block, fitting));
                assert!(on_some, "{kind:?}: {:?}", fitting.place.w_axis);
            }
        }
    }

    #[test]
    fn soviet_doors_say_which_flats_are_behind_them() {
        let house = Building::generate(Spec::usual(Kind::Khrushchyovka, 17));
        let plates = at_doors(&house, Region::Russia);
        let plates = plates.iter().filter(|f| f.light == Light::Dark);
        assert_eq!(plates.count(), 4);
        let flats: u32 = (0..4).map(|section| flats_of(&house, section)).sum();
        let all: BTreeSet<u32> = house.rooms.iter().filter_map(|room| room.flat).collect();
        assert_eq!(flats, super::super::count(all.len()));
    }

    /// Behind every street door of a type with entrance plates there are flats, so no plate reads like
    /// `кв. 21-20`, in every block and section of several houses.
    #[test]
    fn every_entrance_plate_has_flats() {
        let kinds = Kind::ALL.into_iter();
        let kinds = kinds.filter(|k| matches!(Region::of(*k), Region::Russia | Region::Ukraine));
        for kind in kinds {
            for seed in [1, 17, 99] {
                let house = Building::generate(Spec::usual(kind, seed));
                for (_, block) in house.blocks() {
                    let doors = block.openings.iter();
                    for door in doors.filter(|o| o.kind == OpeningKind::StreetDoor) {
                        let section = door.x[0].div_euclid(block.design.section.length());
                        assert!(flats_of(block, section) > 0, "{kind:?} {seed}: {door:?}");
                    }
                }
            }
        }
    }
}
