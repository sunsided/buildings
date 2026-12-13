//! The round tower on the roof of Frankfurter Tor: a pedestal, a drum behind columns, a narrower
//! one with the dome room, and a copper dome with a lantern. Stairs wind up along its wall.
//!
//! Heights and radii are estimates from photos; the twelve piers and windows, the ring balcony and
//! the stairs along the outer wall are those of the plans at <https://lounge-im-turm.de/kuppelraum>.

use std::f32::consts::{FRAC_PI_2, TAU};

use glam::Vec2;

use super::super::stone::{BALUSTRADE, add_balustrade};
use crate::building::{Door, Parts, Room};
use crate::plan::{DOOR_HEIGHT, RoomKind};
use crate::solids::Material;
use crate::solids::sheet::{Facing, Lathe};
use crate::units::{IBox, cell, float, id};

mod inside;

/// Height of one of the three lower storeys, in units.
const STOREY: i32 = 56;
/// Height of the dome room up to where its ceiling begins to curve, in units.
const HALL: i32 = 96;
/// Height of the dome above that, in units.
const DOME: i32 = 92;
/// Height of the lantern with its ball and spike, in units.
const LANTERN: i32 = 106;
/// Height of everything above the roof, in units.
pub const HEIGHT: i32 = 3 * STOREY + HALL + DOME + LANTERN;

/// Inner radius of all rooms, in units.
const ROOM: i32 = 66;
/// Outer radius of the lower drum, in units.
const DRUM: i32 = 80;
/// Outer radius of the dome room, in units.
const UPPER: i32 = 72;
/// Distance of the columns from the middle, in units.
const COLUMNS: f32 = 90.0;
/// Radius of the ring balcony, in units.
const BALCONY: i32 = 100;

/// Flat pieces around the tower: three per window, the first of which is a pier.
const SIDES: i32 = 36;
/// The window that is the door to the ring balcony, looking down the avenue.
const DOOR: i32 = 9;

/// A round wall, or a storey of one.
struct Wall {
    /// Its outer radius.
    outer: i32,
    /// Its lowest and highest place.
    y: [i32; 2],
    /// The lowest and highest place of its windows.
    glass: [i32; 2],
    /// One of the windows goes down to the floor and stands open.
    has_door: bool,
}

/// The tower being built.
struct Tower<'a> {
    /// The building below.
    parts: &'a mut Parts,
    /// The middle: `x` and `z`.
    centre: [i32; 2],
    /// Level of the roof.
    base: i32,
    /// For round things.
    lathe: Lathe,
}

/// Build the tower on the roof at the height `base`.
pub fn build(parts: &mut Parts, base: i32) {
    let centre = [parts.length() / 2, parts.depth() / 2];
    let lathe = Lathe {
        centre: centre.map(float),
        sides: SIDES,
    };
    let mut tower = Tower {
        parts,
        centre,
        base,
        lathe,
    };
    tower.add_room();
    tower.add_pedestal();
    tower.add_lower_drum();
    tower.add_balcony();
    tower.add_dome_room();
    tower.add_dome();
    tower.add_lantern();
    inside::build(&mut tower);
}

/// Whether a piece of the walls is a pier rather than part of a window.
const fn is_pier(side: i32) -> bool {
    side.rem_euclid(3) == 0
}

impl Tower<'_> {
    /// Level of the tower's storey `n`, 0 to 3, from the roof up.
    const fn floor(&self, n: i32) -> i32 {
        self.base + n * STOREY
    }

    /// The rooms, all in one, and the way in over the stairs.
    fn add_room(&mut self) {
        /// Depth of the boxes it consists of.
        const ROW: i32 = 4;
        // Into the walls, but not through them.
        let hall = [self.base, self.floor(3) + HALL];
        let ceiling = [hall[1], hall[1] + DOME / 2];
        let mut volumes = Vec::new();
        for (radius, y) in [(ROOM + 4, hall), (ROOM * 3 / 4, ceiling)] {
            let rows = radius / ROW * ROW;
            for z in (-rows..rows).step_by(4) {
                let off = float(z) + float(ROW) * 0.5;
                let reach = (float(radius * radius) - off * off).max(0.0).sqrt();
                let reach = cell(reach * 0.5) * 2;
                let [x, middle] = self.centre;
                if reach > 0 {
                    let z = [middle + z, middle + z + ROW];
                    volumes.push(IBox::new([x - reach, x + reach], y, z));
                }
            }
        }

        let room = id(self.parts.rooms.len());
        self.parts.rooms.push(Room {
            kind: RoomKind::Tower,
            flat: None,
            household: 0,
            section: 0,
            storey: None,
            volumes,
        });
        let stairs = self
            .parts
            .rooms
            .iter()
            .position(|r| r.kind == RoomKind::Stair);
        let [x, z] = self.centre;
        let y = [self.base, self.base + DOOR_HEIGHT];
        self.parts.doors.push(Door {
            rooms: [stairs.map(id), Some(room)],
            bounds: IBox::new([x - 6, x + 8], y, [z + 40, z + 52]),
        });
    }

    /// Whether a place, seen from the middle, is between two radii.
    fn is_between(place: Vec2, inner: i32, outer: i32) -> bool {
        (float(inner)..float(outer)).contains(&place.length())
    }

    /// Stand-ins between two radii and two heights.
    fn fill(&mut self, material: Material, [inner, outer]: [i32; 2], y: [i32; 2]) {
        self.parts.add_cells(material, self.centre, outer, y, |p| {
            Self::is_between(p, inner, outer)
        });
    }

    /// The roof around the tower with its balustrade, and the square steps the tower stands on.
    fn add_pedestal(&mut self) {
        /// Half the size of each step, and its height.
        const STEPS: [[i32; 2]; 2] = [[106, 34], [98, STOREY - 34]];
        /// Half the size of the space within, around the round room.
        const WITHIN: i32 = 70;
        let [x, z] = self.centre;
        let frame = |half: i32, within: i32, y: [i32; 2]| {
            [
                IBox::new([x - half, x + half], y, [z - half, z - within]),
                IBox::new([x - half, x + half], y, [z + within, z + half]),
                IBox::new([x - half, x - within], y, [z - within, z + within]),
                IBox::new([x + within, x + half], y, [z - within, z + within]),
            ]
        };
        for piece in frame(x, WITHIN, [self.base, self.base + 2]) {
            self.parts.add(Material::Roof, piece, 0);
        }

        let mut foot = self.base;
        for [half, height] in STEPS {
            for piece in frame(half, WITHIN, [foot, foot + height - 3]) {
                self.parts.add(Material::Stone, piece, 0);
            }
            for piece in frame(half + 2, WITHIN, [foot + height - 3, foot + height]) {
                self.parts.add(Material::Moulding, piece, 0);
            }
            foot += height;
        }

        for wall in [(false, false), (false, true), (true, false), (true, true)] {
            let along = if wall.0 {
                [2, 2 * z - 2]
            } else {
                [-4, 2 * x + 4]
            };
            add_balustrade(self.parts, wall, along, self.base + 2, [2, 4]);
        }

        let y = [self.base, self.floor(1)];
        let room = float(ROOM);
        let line = y.map(|y| [room, float(y)]);
        let lathe = self.lathe;
        self.parts
            .inside(|p| lathe.add_round(p, Material::Moulding, line, Facing::In));
        self.fill(Material::Inner, [ROOM, UPPER], y);
        // Covers the corners between the round and the square.
        let [inner, outer] = [room, float(BALCONY)];
        let level = float(self.floor(1)) + 1.0;
        lathe.add_profile(
            self.parts,
            Material::Moulding,
            &[[outer, level - 1.0], [outer, level], [inner, level]],
            Facing::Out,
        );
    }

    /// Two storeys of windows behind twelve columns.
    fn add_lower_drum(&mut self) {
        let [low, middle, high] = [1, 2, 3].map(|n| self.floor(n));
        for (y, glass) in [
            ([low, middle], [low + 6, middle - 6]),
            ([middle, high], [middle + 4, high - 14]),
        ] {
            self.add_wall(&Wall {
                outer: DRUM,
                y,
                glass,
                has_door: false,
            });
        }

        for pier in 0..SIDES / 3 {
            self.add_column(pier * 3, [low + 1, high - 12]);
        }
    }

    /// One of the columns in front of the drum.
    fn add_column(&mut self, side: i32, y: [i32; 2]) {
        let angle = TAU * float(side) / float(SIDES);
        let [foot, top] = y.map(float);
        let place = self.lathe.at(angle, [COLUMNS, foot]);
        let column = Lathe {
            centre: [place.x, place.z],
            sides: 10,
        };
        let profile = [
            [7.0, foot],
            [7.0, foot + 3.0],
            [5.0, foot + 5.0],
            [4.2, top - 7.0],
            [4.2, top - 5.0],
            [6.5, top - 2.0],
            [6.5, top],
        ];
        column.add_profile(self.parts, Material::Moulding, &profile, Facing::Out);

        let [x, z] = column.centre.map(|c| cell(c * 0.5) * 2);
        let stand_in = IBox::new([x - 4, x + 4], [y[0] - 1, y[1]], [z - 4, z + 4]);
        self.parts.add_stand_in(Material::Moulding, stand_in);
    }

    /// The ring on the columns, with a balustrade.
    fn add_balcony(&mut self) {
        let level = self.floor(3);
        let top = float(level);
        let edge = float(BALCONY);
        let profile = [
            [edge - 3.0, top - 12.0],
            [edge - 3.0, top - 4.0],
            [edge, top - 3.0],
            [edge, top],
            [float(UPPER) - 1.0, top],
        ];
        let lathe = self.lathe;
        lathe.add_profile(self.parts, Material::Moulding, &profile, Facing::Out);
        let soffit = [[float(DRUM), top - 12.0], [edge - 3.0, top - 12.0]];
        lathe.add_round(self.parts, Material::Moulding, soffit, Facing::In);
        self.fill(Material::Moulding, [DRUM, BALCONY], [level - 12, level]);
        self.fill(Material::Moulding, [UPPER, DRUM], [level - 2, level]);

        let rail = level + BALUSTRADE;
        let [near, far] = [edge - 6.0, edge - 3.0];
        let [under, over] = [rail - 2, rail].map(float);
        for (line, facing) in [
            ([[far, under], [far, over]], Facing::Out),
            ([[near, under], [near, over]], Facing::In),
            ([[near, over], [far, over]], Facing::Out),
            ([[near, under], [far, under]], Facing::In),
        ] {
            lathe.add_round(self.parts, Material::Moulding, line, facing);
        }
        for post in 0..2 * SIDES {
            let angle = TAU * float(post) / float(2 * SIDES);
            let place = lathe.at(angle, [f32::midpoint(near, far), top]);
            let baluster = Lathe {
                centre: [place.x, place.z],
                sides: 4,
            };
            let line = [[1.3, top], [1.3, under]];
            baluster.add_round(self.parts, Material::Moulding, line, Facing::Out);
        }
        self.fill(
            Material::Moulding,
            [BALCONY - 6, BALCONY - 3],
            [level, rail],
        );
    }

    /// The wall of the room under the dome, and the mouldings on it.
    fn add_dome_room(&mut self) {
        let level = self.floor(3);
        let top = level + HALL;
        self.add_wall(&Wall {
            outer: UPPER,
            y: [level, top],
            glass: [level + 4, top - 12],
            has_door: true,
        });

        let [wall, eaves] = [float(UPPER), float(top)];
        let profile = [
            [wall, eaves - 5.0],
            [wall + 3.0, eaves - 3.0],
            [wall + 7.0, eaves],
            [wall + 7.0, eaves + 3.0],
            [wall + 1.0, eaves + 3.0],
        ];
        self.lathe
            .add_profile(self.parts, Material::Moulding, &profile, Facing::Out);
        self.fill(Material::Moulding, [ROOM, UPPER + 7], [top, top + 4]);
    }

    /// A round wall with a window between every two piers.
    fn add_wall(&mut self, wall: &Wall) {
        let [bottom, top] = wall.y;
        let [sill, head] = wall.glass;
        let lathe = self.lathe;
        for side in 0..SIDES {
            let is_door = wall.has_door && side.div_euclid(3) == DOOR && !is_pier(side);
            let opening = [if is_door { bottom } else { sill }, head];
            let solid: &[[i32; 2]] = if is_pier(side) {
                &[[bottom, top]]
            } else {
                &[[bottom, opening[0]], [head, top]]
            };
            for y in solid.iter().filter(|y| y[0] < y[1]) {
                self.add_skins(wall.outer, *y, side);
            }
            if is_pier(side) {
                for (angle, back) in [(side, true), (side + 1, false)] {
                    self.add_reveal(wall.outer, lathe.edge(angle), [bottom, head], back);
                }
                continue;
            }

            // A threshold hides the stepped end of the floor.
            let sill = float(opening[0]) + if is_door { 0.25 } else { 0.0 };
            self.add_ledges(wall.outer, [sill, float(head)], side);
            let foot = if is_door {
                bottom + DOOR_HEIGHT + 4
            } else {
                opening[0]
            };
            let middle = float(ROOM + wall.outer) * 0.5;
            let line = [foot, head].map(|y| [middle, float(y)]);
            lathe.add_piece(self.parts, Material::Sash, line, side, Facing::Out);
        }

        self.add_wall_stand_ins(wall);
    }

    /// The outer and inner surface of a piece of wall between the heights `y`.
    fn add_skins(&mut self, outer: i32, y: [i32; 2], side: i32) {
        let lathe = self.lathe;
        let line = |radius: i32| y.map(|y| [float(radius), float(y)]);
        lathe.add_piece(
            self.parts,
            Material::Moulding,
            line(outer),
            side,
            Facing::Out,
        );
        self.parts.inside(|p| {
            lathe.add_piece(p, Material::Inner, line(ROOM), side, Facing::In);
        });
    }

    /// The side of a pier, on both sides of the glass.
    fn add_reveal(&mut self, outer: i32, angle: f32, y: [i32; 2], back: bool) {
        let lathe = self.lathe;
        let [inner, outer] = [ROOM, outer].map(float);
        let glass = f32::midpoint(inner, outer);
        let y = y.map(float);
        lathe.add_fin(
            self.parts,
            Material::Moulding,
            angle,
            [[glass, outer], y],
            back,
        );
        self.parts.inside(|p| {
            lathe.add_fin(p, Material::Inner, angle, [[inner, glass], y], back);
        });
    }

    /// The sill and the lintel of a piece of a window, on both sides of the glass.
    fn add_ledges(&mut self, outer: i32, [sill, head]: [f32; 2], side: i32) {
        let lathe = self.lathe;
        let [inner, outer] = [ROOM, outer].map(float);
        let glass = f32::midpoint(inner, outer);
        for (y, facing) in [(sill, Facing::Out), (head, Facing::In)] {
            let line = |radii: [f32; 2]| radii.map(|r| [r, y]);
            let without = line([glass, outer]);
            lathe.add_piece(self.parts, Material::Moulding, without, side, facing);
            self.parts.inside(|p| {
                lathe.add_piece(p, Material::Inner, line([inner, glass]), side, facing);
            });
        }
    }

    /// What one bumps into at a wall, and what voxels show of it.
    fn add_wall_stand_ins(&mut self, wall: &Wall) {
        let lathe = self.lathe;
        let [bottom, top] = wall.y;
        let [sill, head] = wall.glass.map(|y| y / 2 * 2);
        let is_wall = move |p: Vec2| Self::is_between(p, ROOM, wall.outer);
        let is_door = move |p: Vec2| {
            let side = lathe.side(p);
            wall.has_door && side.div_euclid(3) == DOOR && !is_pier(side)
        };
        let centre = self.centre;
        let parts = &mut *self.parts;
        parts.add_cells(
            Material::Moulding,
            centre,
            wall.outer,
            [bottom, sill],
            |p| is_wall(p) && !is_door(p),
        );
        parts.add_cells(Material::Moulding, centre, wall.outer, [sill, head], |p| {
            is_wall(p) && is_pier(lathe.side(p))
        });
        parts.add_cells(Material::Moulding, centre, wall.outer, [head, top], is_wall);
        let glass = i32::midpoint(ROOM, wall.outer);
        parts.add_cells(Material::Sash, centre, glass + 1, [sill, head], |p| {
            Self::is_between(p, glass - 1, glass + 1) && !is_pier(lathe.side(p)) && !is_door(p)
        });
    }

    /// The copper dome.
    fn add_dome(&mut self) {
        /// How many rounds it has from the eaves to the lantern.
        const ROUNDS: i32 = 9;
        /// Height of the upright ring it stands on.
        const RING: i32 = 12;
        let foot = self.floor(3) + HALL + 3;
        let radius = float(UPPER);
        let rise = float(DOME - RING);
        let mut profile = vec![[radius, float(foot)], [radius, float(foot + RING)]];
        profile.extend((1..=ROUNDS).map(|round| {
            let turn = FRAC_PI_2 * 0.89 * float(round) / float(ROUNDS);
            let up = turn.sin().mul_add(rise, float(foot + RING));
            [radius * turn.cos(), up]
        }));
        self.lathe
            .add_profile(self.parts, Material::Copper, &profile, Facing::Out);

        for up in (0..DOME).step_by(4) {
            let over = (float(up + 2 - RING) / rise).clamp(0.0, 1.0);
            let reach = cell((1.0 - over * over).sqrt() * radius * 0.5) * 2;
            let y = [foot + 1 + up, foot + 5 + up];
            let inner = if up * 2 < DOME { ROOM * 3 / 4 } else { 0 };
            self.fill(Material::Copper, [inner.min(reach), reach], y);
        }
    }

    /// The lantern on the dome: small columns under a dome of their own, a ball and a spike.
    fn add_lantern(&mut self) {
        let foot = float(self.floor(3) + HALL + DOME);
        let lathe = Lathe {
            sides: 12,
            ..self.lathe
        };
        let base = [[13.0, foot - 2.0], [13.0, foot + 6.0], [0.5, foot + 6.0]];
        lathe.add_profile(self.parts, Material::Copper, &base, Facing::Out);
        for column in 0..8 {
            let place = lathe.at(TAU * float(column) / 8.0, [9.5, foot]);
            let post = Lathe {
                centre: [place.x, place.z],
                sides: 6,
            };
            let line = [[1.5, foot + 6.0], [1.5, foot + 30.0]];
            post.add_round(self.parts, Material::Copper, line, Facing::Out);
        }

        let soffit = [[0.5, foot + 30.0], [13.5, foot + 30.0]];
        lathe.add_round(self.parts, Material::Copper, soffit, Facing::In);
        let roof = [
            [13.5, foot + 30.0],
            [13.5, foot + 33.0],
            [11.0, foot + 39.0],
            [6.5, foot + 44.0],
            [2.0, foot + 46.0],
            [1.0, foot + 54.0],
        ];
        lathe.add_profile(self.parts, Material::Copper, &roof, Facing::Out);
        let ball = [
            [0.5, foot + 54.0],
            [3.5, foot + 56.0],
            [4.5, foot + 59.0],
            [3.5, foot + 62.0],
            [0.7, foot + 64.0],
            [0.3, foot + float(LANTERN)],
        ];
        lathe.add_profile(self.parts, Material::Gold, &ball, Facing::Out);

        let level = cell(foot * 0.5) * 2;
        for (radius, y, material) in [
            (12, [0, 6], Material::Copper),
            (6, [6, 30], Material::Copper),
            (14, [30, 34], Material::Copper),
            (10, [34, 42], Material::Copper),
            (4, [42, 54], Material::Copper),
            (4, [54, 64], Material::Gold),
            (2, [64, LANTERN], Material::Gold),
        ] {
            self.fill(material, [0, radius], y.map(|y| level + y));
        }
    }
}
