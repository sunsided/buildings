//! Flat surfaces that are no side of a box: pitched roofs, domes, round walls.
//!
//! Voxels and collision know only boxes, so wherever there are sheets, boxes marked
//! [`Solid::stands_in`] fill about the same space.

use glam::{IVec3, Vec2, Vec3};

use super::{Material, Solid};
use crate::building::Parts;
use crate::units::{Dir, IBox, VOXEL, cell, float};

/// The pattern of a sheet is laid out this far off, where no room or stairwell is.
const ELSEWHERE: i32 = -100_000;

/// A flat piece with three or four corners.
#[derive(Copy, Clone, Debug)]
pub struct Sheet {
    /// Its corners in building space, in units, around it. Two may be the same.
    pub corners: [Vec3; 4],
    /// Where it looks. A unit vector.
    pub normal: Vec3,
    /// The place of each corner on [`Self::DIR`] of `solid`, from its lowest corner, in units.
    pub places: [[f32; 2]; 4],
    /// A flat box as large as the sheet, which is painted in its stead.
    pub solid: Solid,
    /// It faces the rooms of the tower rather than the street.
    pub inside: bool,
}

impl Sheet {
    /// The side of its `solid` that stands for it: `x` runs along the lower edge, `y` up.
    pub const DIR: Dir = Dir::ZNeg;

    /// One as [`Parts::add_sheet`] adds it.
    fn new(material: Material, corners: [Vec3; 4], inside: Vec3, from: i32) -> Self {
        let along = (corners[1] - corners[0]).normalize_or_zero();
        let rise = corners[2] - corners[0];
        let up = (rise - along * rise.dot(along)).normalize_or_zero();
        let across = along.cross(up);
        let middle = corners.iter().sum::<Vec3>() * 0.25;
        let outwards = (middle - inside).dot(across) >= 0.0;

        let flat = corners.map(|c| [(c - corners[0]).dot(along), (c - corners[0]).dot(up)]);
        let low = [0, 1].map(|i| flat.iter().map(|p| p[i]).fold(0.0, f32::min));
        let places = flat.map(|p| [p[0] - low[0], p[1] - low[1]]);
        let size = [0, 1].map(|i| {
            let most = places.iter().map(|p| p[i]).fold(1.0, f32::max);
            cell(most.ceil())
        });
        let start = ELSEWHERE + from;

        Self {
            corners,
            normal: if outwards { across } else { -across },
            places,
            solid: Solid {
                bounds: IBox::new([start, start + size[0]], [0, size[1]], [0, 1]),
                material,
                seed: 0,
                stands_in: false,
            },
            inside: false,
        }
    }

    /// Its middle, in units.
    #[must_use]
    pub fn middle(&self) -> Vec3 {
        self.corners.iter().sum::<Vec3>() * 0.25
    }
}

impl Parts {
    /// Add a sheet whose corners are given around it, starting with both ends of its lower edge.
    /// It looks away from `inside`. The pattern starts `from` units along it.
    pub fn add_sheet(&mut self, material: Material, corners: [Vec3; 4], inside: Vec3, from: i32) {
        self.sheets
            .push(Sheet::new(material, corners, inside, from));
    }

    /// Add a piece of railing on the line between two places: upright bars, even where it climbs,
    /// under a handrail. It counts as `size` units long and high, and starts `from` units along.
    pub fn add_railing(&mut self, [start, end]: [Vec3; 2], from: i32, size: [i32; 2]) {
        /// Half the width of the handrail, and its height.
        const HANDRAIL: [f32; 2] = [0.6, 0.9];
        let [length, height] = size.map(float);
        let across = (end - start).cross(Vec3::Y).normalize_or_zero() * HANDRAIL[0];
        let [over, under] = [height, height - HANDRAIL[1]].map(|y| Vec3::Y * y);
        // Places on the pattern of the bars: all of it, or only the handrail at its top.
        let mut add = |corners: [Vec3; 4], inside, [low, high]: [f32; 2]| {
            let mut sheet = Sheet::new(Material::Bars, corners, inside, from);
            sheet.places = [[0.0, low], [length, low], [length, high], [0.0, high]];
            let corner = sheet.solid.bounds.min;
            sheet.solid.bounds.max = corner + IVec3::new(size[0], size[1], 1);
            self.sheets.push(sheet);
        };

        add(
            [start, end, end + over, start + over],
            start - across,
            [0.0, height],
        );
        let wood = [height - 0.8, height - 0.1];
        let edges = [
            -across + under,
            across + under,
            across + over,
            -across + over,
        ];
        let middle = start.midpoint(end) + under.midpoint(over);
        for (one, other) in edges.into_iter().zip(edges.into_iter().cycle().skip(1)) {
            add(
                [start + one, end + one, end + other, start + other],
                middle,
                wood,
            );
        }
    }

    /// Add a box that only stands in for sheets.
    pub fn add_stand_in(&mut self, material: Material, bounds: IBox) {
        if !bounds.is_empty() {
            self.solids.push(Solid {
                bounds,
                material,
                seed: 0,
                stands_in: true,
            });
        }
    }

    /// Let `build` add things, then mark the sheets among them as facing the rooms of the tower.
    pub fn inside(&mut self, build: impl FnOnce(&mut Self)) {
        let first = self.sheets.len();
        build(self);
        for sheet in &mut self.sheets[first..] {
            sheet.inside = true;
        }
    }

    /// Add stand-ins between the heights `y` for everything within `radius` of `centre` where
    /// `is_filled` says so, given the place from there. Runs are joined along the building.
    pub fn add_cells(
        &mut self,
        material: Material,
        centre: [i32; 2],
        radius: i32,
        y: [i32; 2],
        is_filled: impl Fn(Vec2) -> bool,
    ) {
        for z in (-radius..radius).step_by(2) {
            let mut run: Option<[i32; 2]> = None;
            for x in (-radius..=radius).step_by(2) {
                let place = Vec2::new(float(x), float(z)) + 1.0;
                if place.length() < float(radius) && is_filled(place) {
                    run = Some([run.map_or(x, |r| r[0]), x + VOXEL]);
                } else if let Some(x) = run.take() {
                    let x = x.map(|x| centre[0] + x);
                    let z = [centre[1] + z, centre[1] + z + VOXEL];
                    self.add_stand_in(material, IBox::new(x, y, z));
                }
            }
        }
    }
}

/// An upright axis with flat pieces around it, as a lathe would turn them.
#[derive(Copy, Clone, Debug)]
pub struct Lathe {
    /// Where the axis stands: `x` and `z`, in units.
    pub centre: [f32; 2],
    /// How many pieces make a round.
    pub sides: i32,
}

/// Where a turned piece looks.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Facing {
    /// Away from the axis; level pieces up.
    Out,
    /// Towards the axis; level pieces down.
    In,
}

impl Lathe {
    /// The direction of the edge before piece `side`, in radians from `x` towards `z`.
    #[must_use]
    pub fn edge(&self, side: i32) -> f32 {
        std::f32::consts::TAU * (float(side) - 0.5) / float(self.sides)
    }

    /// The piece that a place, seen from the axis, belongs to.
    #[must_use]
    pub fn side(&self, place: Vec2) -> i32 {
        let turn = place.y.atan2(place.x) / std::f32::consts::TAU;

        cell((turn * float(self.sides) + 0.5).floor()).rem_euclid(self.sides)
    }

    /// The place at the direction `angle` and `[radius, height]`.
    #[must_use]
    pub fn at(&self, angle: f32, [radius, height]: [f32; 2]) -> Vec3 {
        let [x, z] = self.centre;

        Vec3::new(
            angle.cos().mul_add(radius, x),
            height,
            angle.sin().mul_add(radius, z),
        )
    }

    /// Add piece `side` of a surface from a `[radius, height]` at its foot to one at its top.
    pub fn add_piece(
        &self,
        parts: &mut Parts,
        material: Material,
        [foot, top]: [[f32; 2]; 2],
        side: i32,
        facing: Facing,
    ) {
        let [from, to] = [self.edge(side), self.edge(side + 1)];
        let corners = [
            self.at(from, foot),
            self.at(to, foot),
            self.at(to, top),
            self.at(from, top),
        ];
        let middle = corners.iter().sum::<Vec3>() * 0.25;
        let axis = Vec3::new(self.centre[0], middle.y, self.centre[1]);
        let is_level = (foot[1] - top[1]).abs() < 0.01;
        let away = if is_level { Vec3::Y } else { middle - axis };
        let inside = match facing {
            Facing::Out => middle - away,
            Facing::In => middle + away,
        };
        let width = (corners[1] - corners[0]).length().max(1.0);

        parts.add_sheet(material, corners, inside, side * cell(width.ceil()));
    }

    /// Add a whole round of them.
    pub fn add_round(
        &self,
        parts: &mut Parts,
        material: Material,
        line: [[f32; 2]; 2],
        facing: Facing,
    ) {
        for side in 0..self.sides {
            self.add_piece(parts, material, line, side, facing);
        }
    }

    /// Add rounds along a profile, from its foot to its top.
    pub fn add_profile(
        &self,
        parts: &mut Parts,
        material: Material,
        profile: &[[f32; 2]],
        facing: Facing,
    ) {
        for line in profile.windows(2) {
            self.add_round(parts, material, [line[0], line[1]], facing);
        }
    }

    /// Add an upright piece along the direction `angle` between two radii and two heights. It
    /// looks towards greater angles, or smaller ones if `back`.
    pub fn add_fin(
        &self,
        parts: &mut Parts,
        material: Material,
        angle: f32,
        [radii, heights]: [[f32; 2]; 2],
        back: bool,
    ) {
        let [near, far] = radii;
        let corners = [
            [near, heights[0]],
            [far, heights[0]],
            [far, heights[1]],
            [near, heights[1]],
        ]
        .map(|p| self.at(angle, p));
        let off = if back { 0.1 } else { -0.1 };
        let middle = [
            f32::midpoint(near, far),
            f32::midpoint(heights[0], heights[1]),
        ];

        parts.add_sheet(material, corners, self.at(angle + off, middle), 0);
    }
}
