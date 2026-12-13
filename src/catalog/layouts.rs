//! Section plans that several types share, drawn for given widths.
//!
//! Capitals are flats on the left of the stairs, small letters their mirror images. `S` is the
//! stairwell, `E` and `F` are lifts, `O` is a passage through the house.

use crate::plan::RoomKind::{
    Bath, Bedroom, Hall, InnerKitchen, Kitchen, Lift, Living, Passage, Stair,
};
use crate::plan::{RoomKind, SectionPlan};

/// The columns `side`, two for the stairs, and `side` mirrored.
pub(super) fn mirrored(side: &[i32], stair: i32) -> Vec<i32> {
    let middle = [stair / 2, stair / 2];
    let mirror = side.iter().rev();

    side.iter().chain(&middle).chain(mirror).copied().collect()
}

/// The legend of a symmetric section: `rooms` with their flats, then their mirror images in the
/// flats `flats + 1 - flat`, then the shared spaces.
pub(super) fn legend(rooms: &[(char, u8, RoomKind)], flats: u8) -> Vec<(char, u8, RoomKind)> {
    let shared = [
        ('S', 0, Stair),
        ('E', 0, Lift),
        ('F', 0, Lift),
        ('O', 0, Passage),
    ];
    let mirror = rooms
        .iter()
        .map(|&(key, flat, kind)| (key.to_ascii_lowercase(), flats + 1 - flat, kind));

    shared
        .into_iter()
        .chain(rooms.iter().copied())
        .chain(mirror)
        .collect()
}

/// Four two-room flats around a landing with one lift, or two. Widths of the three columns at
/// each side, then of the stairs.
pub(super) fn four_flats(side: [i32; 3], stair: i32, rows: [i32; 6], lifts: i32) -> SectionPlan {
    let shafts = if lifts > 1 { "PYYEFyyp" } else { "PYYEyyyp" };

    SectionPlan {
        cols: mirrored(&side, stair),
        rows: rows.to_vec(),
        map: [
            "LMKSSkml", "LHHSShhl", "LBHSShbl", "PVYSSyvp", shafts, "PQRRrrqp",
        ]
        .map(str::to_owned)
        .to_vec(),
        legend: legend(
            &[
                ('L', 1, Living),
                ('M', 1, Bedroom),
                ('K', 1, Kitchen),
                ('H', 1, Hall),
                ('B', 1, Bath),
                ('P', 2, Living),
                ('Q', 2, Kitchen),
                ('R', 2, Bedroom),
                ('Y', 2, Hall),
                ('V', 2, Bath),
            ],
            4,
        ),
        balconies: "LlPp".to_owned(),
        bends: Vec::new(),
    }
}

/// Two large flats per landing whose rooms all open from a corridor, with or without a lift.
pub(super) fn two_flats(side: [i32; 3], stair: i32, rows: [i32; 5], lift: bool) -> SectionPlan {
    let shaft = if lift { "HHHEvhhh" } else { "HHHVvhhh" };

    SectionPlan {
        cols: mirrored(&side, stair),
        rows: rows.to_vec(),
        map: ["LMKSSkml", "LHHSShhl", "BHHSShhb", shaft, "NPRRrrpn"]
            .map(str::to_owned)
            .to_vec(),
        legend: legend(
            &[
                ('L', 1, Bedroom),
                ('M', 1, Bedroom),
                ('K', 1, Kitchen),
                ('H', 1, Hall),
                ('B', 1, Bath),
                ('V', 1, Bath),
                ('N', 1, Bedroom),
                ('P', 1, Bedroom),
                ('R', 1, Living),
            ],
            2,
        ),
        balconies: "Rr".to_owned(),
        bends: Vec::new(),
    }
}

/// Stairs and kitchens in the middle of the house, rooms along both facades: two large flats and
/// a small one between them.
pub(super) fn inner_stairs(side: [i32; 3], stair: i32, rows: [i32; 6]) -> SectionPlan {
    let mut legend = legend(
        &[
            ('L', 1, Living),
            ('M', 1, Bedroom),
            ('K', 1, InnerKitchen),
            ('B', 1, Bath),
            ('H', 1, Hall),
            ('N', 1, Bedroom),
            ('P', 1, Bedroom),
        ],
        3,
    );
    legend.extend([
        ('R', 2, Living),
        ('Y', 2, Hall),
        ('X', 2, Bath),
        ('W', 2, InnerKitchen),
    ]);

    SectionPlan {
        cols: mirrored(&side, stair),
        rows: rows.to_vec(),
        map: [
            "MLLLlllm", "KBHSShbk", "KHHSShhk", "HHHSShhh", "NPXYYWpn", "NPRRRRpn",
        ]
        .map(str::to_owned)
        .to_vec(),
        legend,
        balconies: "LlR".to_owned(),
        bends: Vec::new(),
    }
}

/// A square house with rooms along all four sides of it: one flat at the front and one at the back
/// of the stairs and the lift in its middle.
pub(super) fn tower_flats() -> SectionPlan {
    SectionPlan {
        cols: vec![96, 22, 26, 24, 24, 96],
        rows: vec![72, 32, 78, 24, 22, 60],
        map: ["LMMMMN", "LHHHHN", "KHSSBt", "qHSSEp", "qbyyyp", "qrrrrp"]
            .map(str::to_owned)
            .to_vec(),
        legend: vec![
            ('S', 0, Stair),
            ('E', 0, Lift),
            ('L', 1, Bedroom),
            ('M', 1, Living),
            ('N', 1, Bedroom),
            ('H', 1, Hall),
            ('K', 1, Kitchen),
            ('B', 1, Bath),
            ('y', 2, Hall),
            ('b', 2, Bath),
            ('r', 2, Living),
            ('p', 2, Living),
            ('q', 2, Bedroom),
            ('t', 2, Kitchen),
        ],
        balconies: String::new(),
        bends: Vec::new(),
    }
}

/// `plan` with other `rows` of the map, for the ground floor.
pub(super) fn redrawn(
    plan: &SectionPlan,
    draw: impl Fn(usize, usize, char) -> char,
) -> SectionPlan {
    let map = plan.map.iter().enumerate().map(|(row, keys)| {
        let keys = keys.chars().enumerate();
        keys.map(|(col, key)| draw(row, col, key)).collect()
    });

    SectionPlan {
        map: map.collect(),
        ..plan.clone()
    }
}

/// `plan` with a passage through the house in its first column.
pub(super) fn with_passage(plan: &SectionPlan) -> SectionPlan {
    redrawn(plan, |_, col, key| if col == 0 { 'O' } else { key })
}

/// Small flats side by side, entered from a gallery along the entrance side, `beside` of them on
/// each side of a stairwell with a lift. `flat` are the widths of a flat's two columns, `core` those
/// of the stairs and of the lift.
pub(super) fn gallery_flats(
    beside: u8,
    flat: [i32; 2],
    core: [i32; 2],
    rows: [i32; 4],
) -> SectionPlan {
    let mut legend = vec![('S', 0, Stair), ('E', 0, Lift)];
    let mut map = vec![String::new(); rows.len()];
    let mut cols = Vec::new();
    let mut balconies = String::new();
    for number in 0..2 * beside {
        if number == beside {
            // The last flat has a room behind the stairs, the next one storage behind the lift.
            let extra = 'Z';
            let storage = letter(number, 0);
            cols.extend([core[0] / 2, core[0] / 2, core[1]]);
            map[0].push_str("SSE");
            for row in &mut map[1..3] {
                row.extend(['S', 'S', storage]);
            }
            map[3].extend([extra; 3]);
            legend.push((extra, number, RoomKind::Bedroom));
        }

        let [hall, kitchen, bath, living, bedroom] = [0, 1, 2, 3, 4].map(|i| letter(number, i));
        cols.extend(flat);
        balconies.push(living);
        for (row, keys) in [
            [hall, kitchen],
            [hall, bath],
            [hall, hall],
            [bedroom, living],
        ]
        .into_iter()
        .enumerate()
        {
            map[row].extend(keys);
        }
        legend.extend([
            (hall, number + 1, Hall),
            (kitchen, number + 1, Kitchen),
            (bath, number + 1, Bath),
            (living, number + 1, Living),
            (bedroom, number + 1, Bedroom),
        ]);
    }

    SectionPlan {
        cols,
        rows: rows.to_vec(),
        map,
        legend,
        balconies,
        bends: Vec::new(),
    }
}

/// The letter of room `room` (0 to 4) of flat `flat`: beyond the Latin alphabet there is plenty of
/// space.
fn letter(flat: u8, room: u8) -> char {
    char::from_u32(0x0400 + u32::from(flat) * 8 + u32::from(room)).unwrap_or('?')
}
