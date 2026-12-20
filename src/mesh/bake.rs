//! Packs the faces of a zone into one texture, paints every texel and builds the triangles.

use glam::{IVec3, Mat4, Vec3};

use super::behind::{self, Behind};
use super::daylight::Daylight;
use super::space::Space;
use super::{Face, Zone, detailed};
use crate::building::Building;
use crate::lamps;
use crate::paint::finish::Finish;
use crate::paint::part::{self, Part};
use crate::paint::{self, Pane, Rgba, Texel};
use crate::plan::RoomKind;
use crate::solids::Opacity;
use crate::solids::sheet::Sheet;
use crate::spec::Look;
use crate::units::{Rect, cell, float, id, index};

/// Width limit of a chunk's texture. Every WebGL2 device supports it.
pub(super) const MAX_WIDTH: i32 = 2048;

/// A corner of a face, in the world.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Vertex {
    /// Position in metres.
    pub position: Vec3,
    /// Unit normal.
    pub normal: Vec3,
    /// Position in the texture, in texels.
    pub texel: [f32; 2],
    /// The face's rectangle in the texture, in texels: `[u0, v0, u1, v1]`. In the detailed look
    /// the place within the pattern instead, then the size of the pattern, both in metres.
    pub area: [f32; 4],
    /// `[room, section, storey]`: whether it faces a room, and which flat it belongs to. The
    /// storey is -1 for stairwell windows, which go with every storey.
    pub place: [f32; 3],
    /// The number of its record at the start of the texture, see [`Chunk::texels`]. In the looks made
    /// of texels the number of a [`Pane`] instead, 0 for what is no window.
    pub record: f32,
    /// The lamp of the room it faces, or of the one behind its glass, see [`crate::lamps`].
    pub lamp: u8,
}

/// Triangles.
#[derive(Clone, Debug, Default)]
pub struct Geometry {
    /// Four per face.
    pub vertices: Vec<Vertex>,
    /// Three per triangle.
    pub indices: Vec<u32>,
}

/// A zone ready for upload.
#[derive(Clone, Debug)]
pub struct Chunk {
    /// Surfaces that are solid all over, and so cast proper shadows.
    pub solid: Geometry,
    /// Surfaces with glass or holes.
    pub open: Geometry,
    /// The glazed ones of `open` once more, as seen from the street: what has to keep the sun out
    /// as long as there are no rooms behind them.
    pub glazing: Geometry,
    /// Width and height of the texture, in texels.
    pub size: [u32; 2],
    /// The texture: sRGB rows, see [`paint`] for the meaning of alpha. In the detailed look it
    /// starts with one record per face, saying what it is made of; the rest holds in alpha how
    /// much of the sky each place sees, and in red how much daylight gets there in a room.
    ///
    /// In the other looks [`Making::finish`] adds that light to what is solid and faces a room: alpha then
    /// runs from 192, where none gets, to 255.
    pub texels: Vec<u8>,
    /// The rooms behind its windows, which go into the texture as well, see [`behind::texture`].
    pub behind: Option<Behind>,
    /// The rows at the start of the texture that hold records, in the detailed look: 0 in the others.
    pub records: i32,
}

/// By how much the faces of shared parts are larger on each side than what they show, in metres: a
/// tenth of a painted texel.
pub const OVERLAP: f32 = 0.006;

/// The same for what is seen from the street of buildings with meshes of their own. One comes closer to
/// them, and more than this would stick out at the corners of windows.
const THIN_OVERLAP: f32 = 0.0005;

/// How far from a surface the painter looks for what casts soft shadows on it, in units.
const SHADOWS: i32 = 6;

/// Alpha of solid texels that face a room and get no daylight at all. `own.wgsl` has the same number.
const DARK: u8 = 192;

/// Work per face besides its texels, counted in texels.
const PER_FACE: i32 = 12;
/// Work for the soft shadow on a texel of the detailed look, counted in painted texels.
const PER_SHADOW: i32 = 4;

impl Chunk {
    /// Build the chunk of `zone`, with faces exactly as large as they are. What is drawn comes from
    /// [`Making::finish`], which lets them overlap.
    #[must_use]
    pub fn new(building: &Building, zone: Zone, look: Look) -> Self {
        let mut making = Making::new(building, zone, look, Grade::Fine);
        let mut unlimited = i32::MAX;
        making.work(building, &mut unlimited);

        making.chunk
    }

    /// A chunk without triangles yet.
    fn empty(size: [i32; 2], fill: u8) -> Self {
        Self {
            solid: Geometry::default(),
            open: Geometry::default(),
            glazing: Geometry::default(),
            size: size.map(i32::cast_unsigned),
            texels: vec![fill; index(size[0] * size[1]) * 4],
            behind: None,
            records: 0,
        }
    }
}

/// Bake `faces` and `sheets` of `building` as a part that others share, with its corners in metres
/// from `frame`.
pub(crate) fn part(
    building: &Building,
    (faces, sheets): (Vec<Face>, Vec<u32>),
    look: Look,
    (frame, part): (Mat4, Part),
) -> Chunk {
    let mut making = Making::of(building, (faces, sheets), (look, Grade::Fine), Some(part));
    let mut unlimited = i32::MAX;
    making.work(building, &mut unlimited);

    let mut chunk = making.finish();
    let back = frame.inverse();
    for geometry in [&mut chunk.solid, &mut chunk.open, &mut chunk.glazing] {
        for vertex in &mut geometry.vertices {
            vertex.position = back.transform_point3(vertex.position);
            vertex.normal = back.transform_vector3(vertex.normal);
        }
    }

    chunk
}

/// What the number of the box of a room adds to [`Vertex::record`] per step: all [`Pane`]s are below
/// it. `surface.wgsl` has the same number.
pub(super) const ROOM_CODE: i32 = 8;

/// Take the boxes of rooms from `chunk` again, as its texture would be too large with them: out of
/// its first `records` records if it has any, as in the detailed look, else out of its vertices.
fn forget_rooms(chunk: &mut Chunk, records: Option<usize>) {
    chunk.behind = None;
    if let Some(records) = records {
        let texels = index(detailed::RECORD) * 4;
        for record in chunk.texels.chunks_exact_mut(texels).take(records) {
            record[detailed::ROOM_BYTE] = 0;
        }
        return;
    }

    for geometry in [&mut chunk.solid, &mut chunk.open, &mut chunk.glazing] {
        for vertex in &mut geometry.vertices {
            vertex.record %= float(ROOM_CODE);
        }
    }
}

/// Make a face larger by `by` metres on each side. Faces meet where others have no corners, and
/// rounding would leave gaps of single pixels there, through which the sky shines.
fn grow(face: &mut [Vertex; 4], by: f32) {
    let corners = face.map(|v| v.position);
    for (i, vertex) in face.iter_mut().enumerate() {
        for next in [1, 3] {
            let away = corners[i] - corners[(i + next) % 4];
            vertex.position += away.normalize_or_zero() * by;
        }
    }
}

/// How much care goes into a chunk.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Grade {
    /// Made in a fraction of the time, to have something to show at once and for what is far
    /// away: large texels, or in the detailed look no soft shadows.
    Rough,
    /// As it should be.
    Fine,
}

/// A chunk in the making. It is built in small portions, so that no frame has to wait for it.
#[derive(Debug)]
pub struct Making {
    /// What is done so far.
    chunk: Chunk,
    /// Its faces.
    faces: Vec<Face>,
    /// Its sheets, as indices into [`Building::sheets`]. They come after the faces, but for
    /// `finishes`.
    sheets: Vec<u32>,
    /// What each is made of; `None` but for the detailed look.
    finishes: Option<Vec<Finish>>,
    /// Size of each in the texture.
    sizes: Vec<[i32; 2]>,
    /// Lowest corner of each in the texture.
    corners: Vec<[i32; 2]>,
    /// What casts soft shadows on them, unless there are to be none.
    space: Option<Space>,
    /// The daylight in the rooms, if it shows any.
    daylight: Option<Daylight>,
    /// How it adds to alpha in the looks made of texels, one entry each: 255 where it does not. It only goes there
    /// in [`Self::finish`], as it is none of the paint.
    light: Vec<u8>,
    /// Edge length of a texel, in units.
    texel: i32,
    /// Set if this becomes a part that many buildings share.
    part: Option<Part>,
    /// By how much its faces grow on each side in the end, in metres.
    overlap: f32,
    /// The next face to add.
    next: usize,
}

impl Making {
    /// Find the faces of `zone` and lay out its texture.
    #[must_use]
    pub fn new(building: &Building, zone: Zone, look: Look, grade: Grade) -> Self {
        let faces = split_at_kinks(building, super::faces(building, zone, look));
        let sheets = match look {
            Look::Voxel => Vec::new(),
            Look::Painted | Look::Detailed => zone.sheets(building),
        };

        let mut making = Self::of(building, (faces, sheets), (look, grade), None);
        // Not indoors: the sky is not behind those faces, and one gets closest to them.
        making.overlap = match zone {
            Zone::Outside { .. } => THIN_OVERLAP,
            Zone::Flats { .. } | Zone::Stairwell { .. } => 0.0,
        };
        making.daylight = Daylight::new(building, zone);
        if making.daylight.is_some() && making.finishes.is_none() {
            making.light = vec![255; making.chunk.texels.len() / 4];
        }

        making
    }

    /// Lay out the texture for `faces` and `sheets`. If they are a `part` that others share, they
    /// are painted as such.
    fn of(
        building: &Building,
        (faces, sheets): (Vec<Face>, Vec<u32>),
        (look, grade): (Look, Grade),
        part: Option<Part>,
    ) -> Self {
        if look == Look::Detailed {
            return Self::detailed(building, (faces, sheets), grade, part);
        }

        let texel = match grade {
            Grade::Fine => look.texel(),
            Grade::Rough => 4,
        };
        let flat = |s: &u32| side(&building.sheets[*s as usize]);
        let rects = faces.iter().map(|f| f.rect).chain(sheets.iter().map(flat));
        let sizes: Vec<_> = rects.map(|r| texels(&r, texel)).collect();
        let atlas = Atlas::pack(&sizes);
        let atlas = if part.is_some() {
            atlas.trimmed(&sizes)
        } else {
            atlas
        };

        let mut chunk = Chunk::empty(atlas.size, 0);
        if look == Look::Painted {
            chunk.behind = Some(Behind::new(texel));
        }

        Self {
            chunk,
            finishes: None,
            sizes,
            corners: atlas.corners,
            space: Some(Space::around(building, &faces, SHADOWS)),
            daylight: None,
            light: Vec::new(),
            texel,
            overlap: part.map_or(0.0, |_| OVERLAP),
            part,
            next: 0,
            faces,
            sheets,
        }
    }

    /// The same for the detailed look, whose texture starts with a record per face.
    fn detailed(
        building: &Building,
        (faces, sheets): (Vec<Face>, Vec<u32>),
        grade: Grade,
        part: Option<Part>,
    ) -> Self {
        let (faces, finishes) = detailed::prepare(building, faces, part);
        let texel = Look::Detailed.texel();
        let fine = grade == Grade::Fine;
        // A rim around each face lets the shader blend neighbouring texels. Rough ones are evenly lit.
        let size = |f: &Face| match grade {
            Grade::Fine => texels(&f.rect, texel).map(|s| s + 2),
            Grade::Rough => [2; 2],
        };
        let is_inside = |f: &&Face| f.room.is_some();
        let mut sizes: Vec<_> = faces
            .iter()
            .filter(|f| fine || is_inside(f))
            .map(size)
            .collect();
        // The last one is for everything without shadows.
        sizes.push([2; 2]);
        let atlas = Atlas::pack(&sizes);
        let [width, height] = atlas.size;
        let records = detailed::rows(faces.len() + sheets.len(), width);
        let corner = |[x, y]: [i32; 2]| [x, y + records];

        let mut chunk = Chunk::empty([width, records + height], 255);
        chunk.behind = Some(Behind::new(1));
        chunk.records = records;

        Self {
            chunk,
            finishes: Some(finishes),
            sizes,
            corners: atlas.corners.into_iter().map(corner).collect(),
            space: fine.then(|| Space::around(building, &faces, detailed::REACH)),
            daylight: None,
            light: Vec::new(),
            texel,
            overlap: part.map_or(0.0, |_| OVERLAP),
            part,
            next: 0,
            faces,
            sheets,
        }
    }

    /// Go on until `budget`, counted in texels, is used up. Whether the chunk is complete.
    pub fn work(&mut self, building: &Building, budget: &mut i32) -> bool {
        let all = self.faces.len() + self.sheets.len();
        while self.next < all && *budget > 0 {
            *budget -= PER_FACE + self.texels_of_next();
            match (&self.finishes, self.next < self.faces.len()) {
                (None, true) => self.add_painted(building),
                (None, false) => self.add_painted_sheet(building),
                (Some(finishes), true) => {
                    let finish = finishes[self.next];
                    self.add_detailed(building, &finish);
                }
                (Some(_), false) => self.add_detailed_sheet(building),
            }

            self.next += 1;
        }

        self.next == all
    }

    /// The work for the texels of the next face or sheet.
    fn texels_of_next(&self) -> i32 {
        let area = self.sizes.get(self.next).map_or(0, |[w, h]| w * h);
        match (&self.finishes, &self.space) {
            (None, _) => area,
            (Some(_), Some(_)) if self.next < self.faces.len() => area * PER_SHADOW,
            (Some(_), _) => 0,
        }
    }

    /// The work that went into the preparation, counted in texels.
    #[must_use]
    pub fn cost(&self) -> i32 {
        id(self.faces.len() + self.sheets.len()).cast_signed() * PER_FACE
    }

    /// The chunk as far as it got: all of it, once [`Self::work`] says so.
    #[must_use]
    pub fn finish(self) -> Chunk {
        let mut chunk = self.chunk;
        if behind::size(&chunk).is_none() {
            let records = self.faces.len() + self.sheets.len();
            forget_rooms(&mut chunk, self.finishes.as_ref().map(|_| records));
        }
        let (texels, _) = chunk.texels.as_chunks_mut::<4>();
        for ([.., alpha], light) in texels.iter_mut().zip(self.light) {
            if *alpha == 255 {
                *alpha = light;
            }
        }
        if self.overlap > 0.0 {
            for geometry in [&mut chunk.solid, &mut chunk.open, &mut chunk.glazing] {
                let (faces, _) = geometry.vertices.as_chunks_mut::<4>();
                for face in faces {
                    grow(face, self.overlap);
                }
            }
        }

        chunk
    }

    /// Add the next face and paint its texels.
    fn add_painted(&mut self, building: &Building) {
        let (face, corner) = (&self.faces[self.next], self.corners[self.next]);
        let chunk = &mut self.chunk;
        let opacity = building.solids[face.solid as usize].material.opacity();
        if opacity == Opacity::Glass && face.room.is_none() {
            add_quad(&mut chunk.glazing, building, face, corner, self.texel);
        }

        let geometry = match opacity {
            Opacity::Opaque => &mut chunk.solid,
            Opacity::Glass | Opacity::Cutout => &mut chunk.open,
        };
        add_quad(geometry, building, face, corner, self.texel);
        if let Some(space) = &self.space {
            paint_face(
                chunk,
                (building, space, self.part),
                face,
                corner,
                self.texel,
            );
        }
        self.light_painted(building);
        let origin = self.faces[self.next].rect.min;
        self.add_room(building, origin);
    }

    /// Note the daylight on every texel of the next face, if it faces a room.
    fn light_painted(&mut self, building: &Building) {
        let (face, corner) = (&self.faces[self.next], self.corners[self.next]);
        let Some(daylight) = daylight_on(self.daylight.as_ref(), building, face) else {
            return;
        };

        let [w, h] = self.sizes[self.next];
        let width = self.chunk.size[0].cast_signed();
        for row in 0..h {
            let start = index((corner[1] + row) * width + corner[0]);
            let texels = &mut self.light[start..start + index(w)];
            for (texel, light) in texels.iter_mut().zip(daylight.on(face, self.texel, row)) {
                // Steps are finer in the dark, where one would see them.
                *texel = DARK + detailed::byte(light.sqrt()) / 4;
            }
        }
    }

    /// Add the next face with its record and soft shadows.
    fn add_detailed(&mut self, building: &Building, finish: &Finish) {
        let i = self.next;
        let face = &self.faces[i];
        let shadows = match &self.space {
            Some(space) => Ok((space, self.corners[i], self.sizes[i])),
            None if face.room.is_some() => Err(self.corners[i].map(|c| float(c + 1))),
            None => Err(self.open_place()),
        };

        detailed::add(&mut self.chunk, building, (face, finish), id(i), shadows);
        if let Some(daylight) = daylight_on(self.daylight.as_ref(), building, face) {
            let place = (self.corners[i], self.sizes[i]);
            detailed::add_daylight(&mut self.chunk, daylight, face, place);
        }
        self.add_room(building, finish.frame.min);
    }

    /// Give the last face added the box of the room behind its glass, measured from `origin`, if it is
    /// a window or balcony door with a room behind it. In the looks made of texels its vertices take
    /// the number of the box in their [`Vertex::record`], beside that of the [`Pane`]; in the detailed
    /// look its record does, in the alpha of its last texel.
    fn add_room(&mut self, building: &Building, origin: [i32; 2]) {
        let face = &self.faces[self.next];
        let solid = &building.solids[face.solid as usize];
        let is_window = face.room.is_none()
            && matches!(
                Pane::of(building, solid, face.dir),
                Some(p) if !matches!(p, Pane::StreetDoor)
            );
        let Some(behind) = self.chunk.behind.as_mut().filter(|_| is_window) else {
            return;
        };
        let room = behind.find(building, (solid, face.dir, face.plane), origin);
        let Some(number) = room.and_then(|room| behind.add(room)) else {
            return;
        };

        if self.finishes.is_some() {
            let at = self.next * index(detailed::RECORD) * 4 + detailed::ROOM_BYTE;
            self.chunk.texels[at] = u8::try_from(number).unwrap_or_default();
            return;
        }
        let code = float(number.cast_signed() * ROOM_CODE);
        for geometry in [&mut self.chunk.open, &mut self.chunk.glazing] {
            let last = geometry.vertices.len().saturating_sub(4);
            let added = geometry.vertices[last..].iter_mut();
            for vertex in added.filter(|v| v.record > 0.0 && v.record < float(ROOM_CODE)) {
                vertex.record += code;
            }
        }
    }

    /// Where the texture says that a place lies open.
    fn open_place(&self) -> [f32; 2] {
        let last = self.corners.last().copied().unwrap_or_default();

        last.map(|c| float(c + 1))
    }

    /// Add the next sheet and paint its texels.
    fn add_painted_sheet(&mut self, building: &Building) {
        let number = self.sheets[self.next - self.faces.len()];
        let sheet = &building.sheets[number as usize];
        let corner = self.corners[self.next];
        let [w, h] = self.sizes[self.next];
        let area = [corner[0], corner[1], corner[0] + w, corner[1] + h].map(float);
        let texel = self.texel;
        let place = |p: [f32; 2]| [0, 1].map(|i| float(corner[i]) + p[i] / float(texel));
        for out in targets(&mut self.chunk, sheet) {
            add_sheet(out, building, sheet, |p| (place(p), area, 0.0));
        }

        paint_sheet(&mut self.chunk, (building, self.part), sheet, corner, texel);
    }

    /// Add the next sheet with its record.
    fn add_detailed_sheet(&mut self, building: &Building) {
        let number = self.sheets[self.next - self.faces.len()];
        let sheet = &building.sheets[number as usize];
        let open = self.open_place();
        let place = (building, self.part);
        detailed::add_sheet(&mut self.chunk, place, sheet, id(self.next), open);
    }
}

/// The geometries a sheet goes to.
pub(super) fn targets<'a>(
    chunk: &'a mut Chunk,
    sheet: &Sheet,
) -> impl Iterator<Item = &'a mut Geometry> + use<'a> {
    let solid = sheet.solid.material.opacity() == Opacity::Opaque;
    let [first, second] = if solid {
        [Some(&mut chunk.solid), None]
    } else {
        [Some(&mut chunk.open), Some(&mut chunk.glazing)]
    };

    first.into_iter().chain(second)
}

/// The side of its flat box that stands for `sheet`.
fn side(sheet: &Sheet) -> Rect {
    super::project(&sheet.solid.bounds, Sheet::DIR)
}

/// Add the two triangles of `sheet`. `look_up` turns a place on it, in units, into the vertex's
/// `texel`, `area` and `record`.
pub(super) fn add_sheet(
    out: &mut Geometry,
    building: &Building,
    sheet: &Sheet,
    look_up: impl Fn([f32; 2]) -> ([f32; 2], [f32; 4], f32),
) {
    let middle = sheet.middle().x;
    let normal = building.bend.normal_to_world(middle, sheet.normal);
    let section = (cell(middle)).div_euclid(building.design.section.length());
    let inside = if sheet.inside { 1.0 } else { 0.0 };
    let base = id(out.vertices.len());
    for (corner, place) in sheet.corners.into_iter().zip(sheet.places) {
        let (texel, area, record) = look_up(place);
        out.vertices.push(Vertex {
            position: building.bend.to_world(corner),
            normal,
            texel,
            area,
            place: [inside, float(section), -1.0],
            record,
            lamp: lamps::NONE,
        });
    }

    out.indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
}

/// Paint all texels of `sheet`, whose place in the texture starts at `corner`.
fn paint_sheet(
    chunk: &mut Chunk,
    (building, part): (&Building, Option<Part>),
    sheet: &Sheet,
    corner: [i32; 2],
    texel: i32,
) {
    let [w, h] = texels(&side(sheet), texel);
    let low = sheet.solid.bounds.min;
    let width = chunk.size[0].cast_signed();
    for b in 0..h {
        for a in 0..w {
            let place = Texel {
                building,
                solid: &sheet.solid,
                dir: Sheet::DIR,
                room: building.tower().filter(|_| sheet.inside),
                cell: low + IVec3::new(a * texel, b * texel, 0),
                size: texel,
                part,
            };
            let Rgba(color) = paint::texel(&place, |_| false);
            let at = index((corner[1] + b) * width + corner[0] + a) * 4;
            chunk.texels[at..at + 4].copy_from_slice(&color);
        }
    }
}

/// Cut faces where a bent building turns, so each stays flat in the world.
pub(crate) fn split_at_kinks(building: &Building, faces: Vec<Face>) -> Vec<Face> {
    let kinks: Vec<i32> = building.bend.kinks().collect();
    let mut out = Vec::with_capacity(faces.len());
    for mut face in faces {
        // Faces looking along the building span no `x`.
        if face.dir.axis() != 0 {
            let [from, to] = [face.rect.min[0], face.rect.max[0]];
            for &x in kinks.iter().filter(|&&x| from < x && x < to) {
                let mut before = face;
                before.rect.max[0] = x;
                face.rect.min[0] = x;
                out.push(before);
            }
        }

        out.push(face);
    }

    out
}

/// What says how much `daylight` there is on `face`: nothing outside, nor in a tower, which has windows all around.
fn daylight_on<'a>(
    daylight: Option<&'a Daylight>,
    building: &Building,
    face: &Face,
) -> Option<&'a Daylight> {
    let room = &building.rooms[face.room? as usize];

    daylight.filter(|_| room.kind != RoomKind::Tower)
}

/// Where each face's texels go.
pub(super) struct Atlas {
    /// Width and height.
    pub size: [i32; 2],
    /// The lowest corner of each face.
    pub corners: Vec<[i32; 2]>,
}

impl Atlas {
    /// Place rectangles of the given sizes on shelves, tallest first.
    pub fn pack(sizes: &[[i32; 2]]) -> Self {
        let area: i32 = sizes.iter().map(|s| s[0] * s[1]).sum();
        let widest = sizes.iter().map(|s| s[0]).max().unwrap_or(1);
        let mut width = 64;
        while width < MAX_WIDTH && (width * width < area || width < widest) {
            width *= 2;
        }

        let mut order: Vec<usize> = (0..sizes.len()).collect();
        order.sort_by_key(|&i| (-sizes[i][1], i));
        let mut corners = vec![[0; 2]; sizes.len()];
        let (mut x, mut y, mut shelf) = (0, 0, 0);
        for i in order {
            let [w, h] = sizes[i];
            if x + w > width {
                y += shelf;
                x = 0;
                shelf = 0;
            }

            corners[i] = [x, y];
            x += w;
            shelf = shelf.max(h);
        }

        Self {
            size: [width, (y + shelf).max(1)],
            corners,
        }
    }

    /// The same without the columns that stay empty. `sizes` are what it was packed from.
    fn trimmed(self, sizes: &[[i32; 2]]) -> Self {
        let ends = self.corners.iter().zip(sizes).map(|(c, s)| c[0] + s[0]);

        Self {
            size: [ends.max().unwrap_or(1), self.size[1]],
            ..self
        }
    }
}

/// Size of `rect` in texels. Rectangles that do not fit the texel grid get a partial last one.
pub(super) fn texels(rect: &Rect, texel: i32) -> [i32; 2] {
    [0, 1].map(|axis| (rect.max[axis] - rect.min[axis] + texel - 1) / texel)
}

/// Add the two triangles of `face`, whose texels start at `corner`.
pub(super) fn add_quad(
    out: &mut Geometry,
    building: &Building,
    face: &Face,
    corner: [i32; 2],
    texel: i32,
) {
    let [u, v] = face.dir.tangents();
    let middle = float(face.rect.min[0] + face.rect.max[0]) * 0.5;
    let along = if u == 0 { middle } else { float(face.plane) };
    let normal = building
        .bend
        .normal_to_world(along, face.dir.step().as_vec3());
    let size = texels(&face.rect, texel);
    let area = [
        corner[0],
        corner[1],
        corner[0] + size[0],
        corner[1] + size[1],
    ]
    .map(float);
    let place = place(building, face);
    let (pane, lamp) = (pane(building, face, texel), lamp(building, face));
    let base = id(out.vertices.len());
    for [a, b] in [[0, 0], [1, 0], [1, 1], [0, 1]] {
        let pick = |t: i32, axis: usize| {
            if t == 0 {
                face.rect.min[axis]
            } else {
                face.rect.max[axis]
            }
        };
        let at = [pick(a, 0), pick(b, 1)];
        let mut p = Vec3::ZERO;
        p[face.dir.axis()] = float(face.plane);
        p[u] = float(at[0]);
        p[v] = float(at[1]);
        let offset = [0, 1].map(|axis| float(at[axis] - face.rect.min[axis]) / float(texel));
        out.vertices.push(Vertex {
            position: building.bend.to_world(p),
            normal,
            texel: [area[0] + offset[0], area[1] + offset[1]],
            area,
            place,
            record: pane,
            lamp,
        });
    }

    out.indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
}

/// See [`Vertex::place`].
pub(super) fn place(building: &Building, face: &Face) -> [f32; 3] {
    let design = &building.design;
    let bounds = building.solids[face.solid as usize].bounds;
    let middle = (bounds.min + bounds.max) / 2;
    let section = middle.x.div_euclid(design.section.length());
    let of_tower = |r: u32| building.rooms[r as usize].kind == RoomKind::Tower;
    let stairs = building.in_stairwell(&bounds) || face.room.is_some_and(of_tower);
    let storey = (middle.y - design.plinth).div_euclid(design.storey_height);
    let room = i32::from(face.room.is_some());

    [room, section, if stairs { -1 } else { storey.max(0) }].map(float)
}

/// See [`Vertex::lamp`].
pub(super) fn lamp(building: &Building, face: &Face) -> u8 {
    match face.room {
        Some(room) => lamps::in_room(building, room),
        None => lamps::behind(building, &building.solids[face.solid as usize]),
    }
}

/// What [`Vertex::record`] says about a face in the looks made of texels: the number of its [`Pane`].
fn pane(building: &Building, face: &Face, texel: i32) -> f32 {
    let solid = &building.solids[face.solid as usize];
    let is_whole = face.rect == super::project(&solid.bounds, face.dir);
    let pane = Pane::of(building, solid, face.dir).map(|pane| match pane {
        // The shader measures it in texels of one unit.
        _ if texel > 1 || !is_whole => Pane::Whole,
        pane => pane,
    });

    pane.map_or(0.0, |pane| float(pane as i32))
}

/// Paint all texels of `face`.
fn paint_face(
    chunk: &mut Chunk,
    (building, space, part): (&Building, &Space, Option<Part>),
    face: &Face,
    corner: [i32; 2],
    texel: i32,
) {
    let [u, v] = face.dir.tangents();
    let [w, h] = texels(&face.rect, texel);
    let width = chunk.size[0].cast_signed();
    let mut cell = IVec3::ZERO;
    cell[face.dir.axis()] = face.plane - i32::from(face.dir.positive());
    let solid = building.solids[face.solid as usize];
    let solid = part.map_or(solid, |_| part::plain(&solid));
    let first = Texel {
        building,
        solid: &solid,
        dir: face.dir,
        room: face.room.map(|r| &building.rooms[r as usize]),
        cell,
        size: texel,
        part,
    };
    for b in 0..h {
        for a in 0..w {
            cell[u] = face.rect.min[0] + a * texel;
            cell[v] = face.rect.min[1] + b * texel;
            let place = Texel { cell, ..first };
            let Rgba(color) = paint::texel(&place, |p| space.is_opaque(p));
            let at = index((corner[1] + b) * width + corner[0] + a) * 4;
            chunk.texels[at..at + 4].copy_from_slice(&color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec::{Kind, Spec};

    /// The area of all faces of a chunk, in square metres.
    fn area(chunk: &Chunk) -> f32 {
        let faces = chunk.solid.vertices.as_chunks::<4>().0.iter();
        let sides = faces.map(|f| [1, 3].map(|i| f[i].position.distance(f[0].position)));

        sides.map(|[a, b]| a * b).sum()
    }

    /// Windows of a house whose rooms are not loaded carry the boxes of their rooms, in both looks, and
    /// every texture keeps within what WebGL2 takes.
    #[test]
    fn windows_carry_the_rooms_behind_them() {
        let shader = include_str!("../app/surface.wgsl");
        assert!(shader.contains(&format!("const ROOM_CODE: i32 = {ROOM_CODE};")));

        for kind in [Kind::Khrushchyovka, Kind::Wbs70, Kind::TwinTower] {
            let building = Building::generate(Spec::usual(kind, 17));
            for zone in Zone::outside(&building) {
                let painted = Chunk::new(&building, zone, Look::Painted);
                let numbers = painted.open.vertices.iter().map(|v| v.record);
                let with_room = numbers.filter(|r| *r >= float(ROOM_CODE)).count();
                let rooms = painted.behind.as_ref().map_or(0, Behind::len);
                assert!(with_room > 0 && rooms > 0, "{kind:?} {zone:?}");
                assert!(behind::size(&painted).is_some(), "{kind:?} {zone:?}");

                let detailed = Chunk::new(&building, zone, Look::Detailed);
                let records = detailed.texels.chunks(index(detailed::RECORD) * 4);
                let numbered = records.filter(|r| r[detailed::ROOM_BYTE] > 0).count();
                assert!(numbered > 0, "{kind:?} {zone:?}");
                assert!(behind::size(&detailed).is_some(), "{kind:?} {zone:?}");
            }
        }
    }

    #[test]
    fn rooms_get_daylight_and_the_outside_does_not() {
        let shader = include_str!("../app/own.wgsl");
        assert!(shader.contains(&format!("alpha * 255.0 - {DARK}.0")));

        let building = Building::generate(Spec::usual(Kind::Wbs70, 17));
        let [section, storey, band] = [0, 2, 0];
        for (zone, is_lit) in [
            (Zone::Outside { section, band }, false),
            (Zone::Flats { section, storey }, true),
        ] {
            let mut making = Making::new(&building, zone, Look::Painted, Grade::Rough);
            let mut unlimited = i32::MAX;
            making.work(&building, &mut unlimited);
            let chunk = making.finish();
            let alphas = chunk.texels.iter().skip(3).step_by(4);
            let between = alphas.filter(|a| (DARK..255).contains(a)).count();

            assert_eq!(between > 1000, is_lit, "{zone:?}: {between}");
            assert!(is_lit || between == 0, "{zone:?}: {between}");
        }
    }

    #[test]
    fn only_faces_outside_overlap() {
        let building = Building::generate(Spec::usual(Kind::HdbSlab, 3));
        let outside = Zone::Outside {
            section: 0,
            band: 0,
        };
        let flats = Zone::Flats {
            section: 0,
            storey: 2,
        };
        for look in [Look::Painted, Look::Detailed] {
            for (zone, grows) in [(outside, true), (flats, false)] {
                let mut making = Making::new(&building, zone, look, Grade::Rough);
                let mut unlimited = i32::MAX;
                making.work(&building, &mut unlimited);
                let exact = area(&Chunk::new(&building, zone, look));
                let drawn = area(&making.finish());

                assert_eq!(drawn > exact * 1.00005, grows, "{zone:?}: {exact}, {drawn}");
            }
        }
    }
}
