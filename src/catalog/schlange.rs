//! The house over the motorway on Schlangenbader Straße in Berlin-Wilmersdorf, "die Schlange".
//!
//! Built from 1976 to 1980 by Georg Heinrichs with Gerhard and Klaus Krebs for degewo, it carries flats
//! over the A104, which runs through its lowest storeys.
//!
//! Sourced:
//!
//! - Cross walls of concrete stand 6.40 m apart, which is the width of a flat; the motorway runs through
//!   the house in two tubes of two lanes each ("durch den ersten und dritten Stock"), and there are two
//!   garage decks. Flats above the tunnel lie along corridors in the middle of the house, long ones with
//!   doors that can be locked, and the stairwells have daylight. Half of the flats have terraces of about
//!   15 m², the storeys above them loggias, and 30 % are maisonettes on the two top storeys with terraces
//!   to the west and the east. Most flats have one or two rooms, 46 m² on average. Panels were white,
//!   windows and details bright yellow and blue. Corner windows to the terraces, and ribbon windows.
//!   (<https://blogs.fu-berlin.de/plattenbau/die-schlange/>)
//! - 46 m high, with 14 storeys in the middle blocks
//!   (<https://de.wikipedia.org/wiki/Autobahn%C3%BCberbauung_Schlangenbader_Stra%C3%9Fe>).
//! - About 600 m long, up to 15 storeys: "Aus terrassierten fünfgeschossigen Sockeln steigen bis zu
//!   siebengeschossige Riegel auf", several blocks along a curve with stair towers between them
//!   (Denkmaldatenbank Berlin, object 09097848,
//!   <https://denkmaldatenbank.berlin.de/daobj.php?obj_dok_nr=09097848>).
//!
//! Only from excerpts: that the lift does not stop on the second and third storey, those of the tunnel
//! (the magazine of the Berliner Mieterverein, issue 11/2017), and that the lower storeys step out into
//! terraces (the Berlinische Galerie on Heinrichs).
//!
//! Estimated, as there is no drawing with dimensions online: the whole cross-section. Storeys are 3.0 m
//! high. The lowest two hold the tunnel and closed garages in front of it, and five storeys of flats above
//! them step back by a row of about 2.4 m each on both sides (15 m² over the 6.40 m of a flat), so the
//! house is 42.5 m wide at the street and 18.75 m above the steps. Seven storeys go up straight from
//! there: 5 + 7 flats over 2 storeys of tunnel make the 14 storeys and about 46 m. The size of the tubes
//! and where they lie, which is under the far side, as the stairs take the middle. A stairwell after
//! every four bays, so 19 sections are as long as the house. The rooms of a flat, its hall along a corridor
//! that moves out with the facade from storey to storey and meets the stairs behind them.
//!
//! Not as in the source, for the sake of the generator: the house is straight. The lift stops on every
//! storey, there are no maisonettes, and windows have frames of the usual colours. Where the stepped storeys leave space in
//! the middle, there are closed rooms nobody gets into, which stand for the garages; the garage decks
//! themselves are missing. Terraces of neighbours are not walled off from each other.

use super::{Balcony, Cladding, Design, Level, Roof};
use crate::paint::palette;
use crate::plan::RoomKind::{
    Bath, Bedroom, Corridor, Hall, Kitchen, Lift, Living, Stair, Store, Tunnel,
};
use crate::plan::SectionPlan;

/// Widths of the columns: four bays of 6.40 m, each a flat with a wide and a narrow column, around the
/// bay of the stairs in the middle.
const COLS: [i32; 10] = [60, 42, 60, 42, 64, 38, 42, 60, 42, 60];
/// Depths of the rows. Five steps on either side; the stairs take the two rows before the corridor.
const ROWS: [i32; 17] = [
    38, 38, 38, 38, 38, 38, 48, 48, 32, 48, 48, 38, 38, 38, 38, 38, 38,
];
/// How many rows the storeys of flats step back, on each side.
const STEPS: usize = 5;
/// Storeys of the tunnel, below the flats.
const TUNNEL: i32 = 2;
/// The column of the stairs.
const STAIRS: usize = 4;
/// The rows of the stairs.
const STAIR_ROWS: [usize; 2] = [6, 7];
/// The row of the corridor in the middle, behind the stairs.
const MIDDLE: usize = 8;

/// The flats on a landing: their first column, whether they are on the far side, and the letters of their
/// living room, kitchen, bath and hall. Small letters are mirrored, with the narrow column first.
const FLATS: [(usize, bool, [char; 4]); 9] = [
    (0, false, ['A', 'B', 'C', 'D']),
    (2, false, ['E', 'F', 'H', 'I']),
    (6, false, ['a', 'b', 'c', 'd']),
    (8, false, ['e', 'f', 'h', 'i']),
    (0, true, ['J', 'K', 'L', 'M']),
    (2, true, ['N', 'O', 'P', 'R']),
    (4, true, ['V', 'W', 'X', 'Y']),
    (6, true, ['j', 'k', 'l', 'm']),
    (8, true, ['n', 'o', 'p', 'r']),
];
/// The bedroom of the second flat, before the stairs, and that of the third, beside them.
const BEDROOMS: [char; 2] = ['Z', 'z'];

/// A drawing of all rows, one letter per cell.
type Grid = [[char; COLS.len()]; ROWS.len()];

/// The house on Schlangenbader Straße.
pub(super) fn design() -> Design {
    let levels = (TUNNEL..).zip(0..=STEPS).map(|(from, step)| Level {
        from,
        plan: plan(&flats(step), step),
        inset: ROWS[..step].iter().sum(),
    });
    let levels: Vec<Level> = levels.collect();
    // Loggias above the last terrace.
    let balconies_from = levels.last().map_or(0, |level| level.from + 1);

    Design {
        ground: Some(plan(&tunnel(true), 0)),
        levels,
        storey_height: 48,
        balcony: Balcony::Loggia,
        balcony_depth: 20,
        balconies_from,
        cladding: Cladding::Panels,
        walls: &palette::WHITEWASH,
        roof: Roof::Parapet(8),
        ..Design::block(plan(&tunnel(false), 0), 14)
    }
}

/// A storey of the tunnel: the tubes under the far side, the stairs, and closed garages. On the ground
/// floor, the way to the stairs leads in from the street.
fn tunnel(lobby: bool) -> Grid {
    let mut grid = [['G'; COLS.len()]; ROWS.len()];
    for (number, row) in grid.iter_mut().enumerate().skip(MIDDLE) {
        row.fill(if number < 12 { 'T' } else { 'U' });
    }
    let lobby = if lobby { 0 } else { STAIR_ROWS[0] };
    for row in &mut grid[lobby..=STAIR_ROWS[1]] {
        row[STAIRS] = 'S';
    }
    grid[STAIR_ROWS[1]][STAIRS - 1] = 'Q';

    grid
}

/// A storey of flats that has stepped back by `step` rows on both sides. Each flat has its hall on a
/// corridor along the facade. Both corridors meet behind the stairs, which they reach beside their landing,
/// where the lift is.
fn flats(step: usize) -> Grid {
    let mut grid = [['G'; COLS.len()]; ROWS.len()];
    for (col, far, keys) in FLATS {
        let facade = if far { ROWS.len() - 1 - step } else { step };
        add_flat(&mut grid, (col, far, facade), keys);
    }
    for (number, row) in grid.iter_mut().enumerate().skip(step).take(3) {
        if number < STAIR_ROWS[0] {
            row[STAIRS] = BEDROOMS[0];
        }
        row[STAIRS + 1] = BEDROOMS[1];
    }

    let [near, back] = [step + 3, ROWS.len() - 4 - step];
    for row in [near, back] {
        grid[row].fill('-');
    }
    for row in &mut grid[near..=MIDDLE] {
        row[STAIRS - 2] = '-';
    }
    for row in &mut grid[near..=back] {
        row[STAIRS + 1] = '-';
    }
    grid[MIDDLE][STAIRS - 2..=STAIRS + 1].fill('-');
    for row in STAIR_ROWS {
        grid[row][STAIRS] = 'S';
    }
    grid[STAIR_ROWS[1]][STAIRS - 1] = 'Q';

    grid
}

/// The rooms of a flat in the bay at `col`, from its row at the `facade` inwards: living room and kitchen,
/// living room and bath, then the hall across the bay.
fn add_flat(grid: &mut Grid, (col, far, facade): (usize, bool, usize), keys: [char; 4]) {
    let [living, kitchen, bath, hall] = keys;
    let (wide, narrow) = if living.is_lowercase() {
        (col + 1, col)
    } else {
        (col, col + 1)
    };
    let rows = [0, 1, 2].map(|i| if far { facade - i } else { facade + i });
    grid[rows[0]][wide] = living;
    grid[rows[0]][narrow] = kitchen;
    grid[rows[1]][wide] = living;
    grid[rows[1]][narrow] = bath;
    grid[rows[2]][wide] = hall;
    grid[rows[2]][narrow] = hall;
}

/// The plan of `grid` without the `step` rows that lie outside on either side.
fn plan(grid: &Grid, step: usize) -> SectionPlan {
    let rows = step..ROWS.len() - step;
    let flats = FLATS.iter().zip(1..).flat_map(|(&(.., keys), flat)| {
        let [living, kitchen, bath, hall] = keys;
        [
            (living, Living),
            (kitchen, Kitchen),
            (bath, Bath),
            (hall, Hall),
        ]
        .map(|(key, kind)| (key, flat, kind))
    });
    let shared = [
        ('S', 0, Stair),
        ('Q', 0, Lift),
        ('-', 0, Corridor),
        ('G', 0, Store),
        ('T', 0, Tunnel),
        ('U', 0, Tunnel),
        (BEDROOMS[0], 2, Bedroom),
        (BEDROOMS[1], 3, Bedroom),
    ];

    SectionPlan {
        cols: COLS.to_vec(),
        rows: ROWS[rows.clone()].to_vec(),
        map: grid[rows].iter().map(|row| row.iter().collect()).collect(),
        legend: shared.into_iter().chain(flats).collect(),
        balconies: FLATS.iter().map(|(.., keys)| keys[0]).collect(),
        bends: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A section is four flats of 6.40 m and a bay for the stairs, within 8 cm.
    #[test]
    fn bays_are_as_wide_as_the_cross_walls_are_apart() {
        for bay in COLS.chunks(2) {
            let width = (bay[0] + bay[1]) * 625;
            assert!((width - 64_000).abs() < 800, "{width}");
        }
    }

    /// Every storey of flats has nine of them, each with all its rooms, and the stairs stay where they are.
    #[test]
    fn every_storey_has_all_flats_and_the_stairs() {
        for step in 0..=STEPS {
            let grid = flats(step);
            let keys: String = grid.iter().flatten().collect();
            for (.., letters) in FLATS {
                assert!(letters.iter().all(|key| keys.contains(*key)), "{step}");
            }
            for row in STAIR_ROWS {
                assert_eq!(grid[row][STAIRS], 'S', "{step}");
            }
        }
    }
}
