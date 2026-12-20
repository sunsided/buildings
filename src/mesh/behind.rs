//! The rooms behind windows whose rooms are not loaded: interior mapping.
//!
//! From afar, the glass of a window would be a flat picture. Instead, each window gets the box of the
//! real room behind it, measured from its glass, and the number of a variant: one of a few rooms of
//! the building, whose walls, floor and ceiling [`crate::paint`] paints once into an [`Atlas`]. The
//! shaders (`behind.wgsl`) trace one ray per pixel through the glass into that box, take the colour
//! where it hits, and light it: by day with what comes in through the window, at night with the lamp
//! of the room, see [`crate::lamps`]. When the real rooms load, they are where the box was and look
//! like it.
//!
//! The atlas goes below the texture of a chunk, and above it a table of the boxes of its windows, in
//! alpha only, as the texture is sRGB, see [`texture`]. Faces find their entry by a number that comes
//! with their vertices, see [`Behind::add`]. Far boxes have no table: two copies of their picture
//! beside it say in alpha how deep the room behind each texel is, its variant, and how far it reaches
//! to each side, see [`far_texel`].
//!
//! The atlas is flat and part of the chunk's texture, as a material has only that one texture and
//! WebGL2 has no arrays of cube maps.

use std::borrow::Cow;
use std::sync::Arc;

use glam::IVec3;

use super::bake::Chunk;
use crate::building::{Building, Room};
use crate::lamps;
use crate::paint::{self, Rgba, Texel};
use crate::plan::RoomKind;
use crate::solids::{Material, Solid};
use crate::units::{Dir, IBox, float, index};

/// Edge length of a face of a room in the atlas, in texels. `behind.wgsl` has the same number.
pub const FACE: i32 = 16;
/// How many rooms each atlas holds. `behind.wgsl` has the same number.
pub const VARIANTS: usize = 8;
/// Faces per room: the back wall, the walls on the low and high side along the window, the floor
/// and the ceiling, in this order. `behind.wgsl` knows them by these numbers.
const FACES: i32 = 5;
/// Width of the atlas, in texels.
const WIDTH: i32 = FACE * FACES;
/// Height of the atlas, in texels.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    reason = "a handful of variants"
)]
const ROWS: i32 = FACE * VARIANTS as i32;
/// Bytes of an entry of the table. `behind.wgsl` has the same number.
const ENTRY: usize = 6;
/// How many windows a chunk can have entries for: the detailed look has one byte for the number.
const MAX_ROOMS: usize = 255;
/// The largest texture every WebGL2 device takes, in texels along each side.
const MAX_SIZE: i32 = 2048;
/// Steps in which the far picture tells how deep a room is, in units.
const FAR_DEPTH: i32 = 4;

/// The box of the room behind a window, in units. `low` and `size` run along the face's axes, see
/// [`Dir::tangents`], from where its coordinates start; `depth` goes from the glass into the room.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct RoomBox {
    /// Its lowest corner.
    pub low: [i32; 2],
    /// Its size.
    pub size: [i32; 2],
    /// How far its back wall is behind the glass.
    pub depth: i32,
    /// The room of the atlas it looks like.
    pub variant: u8,
}

impl RoomBox {
    /// The entry of the table: `low` off by 128, then `size`, `depth` and the variant. Each fits
    /// into a byte, as rooms are smaller than 16 metres and windows lie within them.
    fn bytes(self) -> [u8; ENTRY] {
        let byte = |n: i32| u8::try_from(n.clamp(0, 255)).unwrap_or_default();
        let [u, v] = self.low.map(|l| byte(l + 128));
        let [w, h] = self.size.map(byte);

        [u, v, w, h, byte(self.depth), self.variant]
    }

    /// Read an entry of the table.
    #[cfg(test)]
    fn from_bytes([u, v, w, h, depth, variant]: [u8; ENTRY]) -> Self {
        Self {
            low: [u, v].map(|l| i32::from(l) - 128),
            size: [w, h].map(i32::from),
            depth: i32::from(depth),
            variant,
        }
    }

    /// The same, made to fit an entry: what lies further than a byte from the start of the
    /// coordinates is cut off, keeping the far side.
    fn fitted(self) -> Self {
        let fit = |low: i32, size: i32| {
            let high = (low + size).clamp(-127, 255 - 128);
            let low = low.clamp(-128, high - 1);
            (low, (high - low).min(255))
        };
        let [(u, w), (v, h)] = [0, 1].map(|i| fit(self.low[i], self.size[i]));

        Self {
            low: [u, v],
            size: [w, h],
            depth: self.depth.clamp(1, 255),
            ..self
        }
    }
}

/// The rooms of a building that its windows show from afar, painted, and which of them each room
/// looks most like.
#[derive(Debug, PartialEq, Eq)]
pub struct Atlas {
    /// `WIDTH` by `ROWS` sRGB texels: one room per band of `FACE` rows.
    texels: Vec<u8>,
    /// The variant of each room of [`Building::rooms`], if one can see it through a window.
    variants: Vec<Option<u8>>,
}

/// A room seen through a window: its index, the volume behind the glass, and where the window looks.
type Seen = (u32, IBox, Dir);

/// What a room looks like in brief, to tell how alike two are: the colour of a wall and the floor.
type Look = [[u8; 3]; 2];

impl Atlas {
    /// That of `building`.
    #[must_use]
    pub fn of(building: &Building) -> Self {
        let seen = seen_rooms(building);
        let looks: Vec<Look> = seen.iter().map(|s| look(building, *s)).collect();
        let chosen = choose(&looks);
        let mut variants = vec![None; building.rooms.len()];
        for ((room, ..), look) in seen.iter().zip(&looks) {
            let nearest = (0_u8..)
                .zip(&chosen)
                .min_by_key(|(_, c)| apart(*look, looks[**c]));
            variants[index(room.cast_signed())] = nearest.map(|(variant, _)| variant);
        }

        let mut texels = vec![0; index(WIDTH * ROWS * 4)];
        // Variants that no room needs repeat the first.
        let rooms = chosen.iter().cycle().take(VARIANTS);
        for (variant, number) in (0..).zip(rooms) {
            paint_room(&mut texels, building, seen[*number], variant);
        }

        Self { texels, variants }
    }

    /// That of `building`, painted only the first time any chunk of it asks.
    #[must_use]
    pub fn shared(building: &Building) -> Arc<Self> {
        let atlas = building.atlas.get_or_init(|| Arc::new(Self::of(building)));

        Arc::clone(atlas)
    }

    /// The variant that looks like room `room`, if one sees it through a window.
    #[must_use]
    pub fn variant(&self, room: u32) -> Option<u8> {
        self.variants
            .get(index(room.cast_signed()))
            .copied()
            .flatten()
    }
}

/// The rooms one sees through the windows and balcony doors of `building`, each once, with the
/// first window it was seen through.
fn seen_rooms(building: &Building) -> Vec<Seen> {
    let mut seen: Vec<Seen> = Vec::new();
    for solid in &building.solids {
        let Some((room, volume, dir)) = seen_through(building, solid) else {
            continue;
        };
        if seen.iter().all(|(other, ..)| *other != room) {
            seen.push((room, volume, dir));
        }
    }

    seen
}

/// The room one sees through `solid` if it is a window or balcony door, as [`behind`] has it, and
/// where the glass looks: out of its thinner side, towards the outside of the building.
fn seen_through(building: &Building, solid: &Solid) -> Option<Seen> {
    if !matches!(solid.material, Material::Window | Material::BalconyDoor) {
        return None;
    }
    let (room, volume) = behind(building, solid)?;
    let size = solid.bounds.size();
    let axis = if size.x < size.z { 0 } else { 2 };
    let middle = (solid.bounds.min + solid.bounds.max) / 2;
    let inside = (volume.min + volume.max) / 2;

    Some((room, volume, Dir::along(axis, middle[axis] > inside[axis])))
}

/// The room behind the glass of `solid`, and the volume of it next to the glass, cut to one storey:
/// a stairwell spans them all. `None` where there is no room to see, as in passages.
#[must_use]
pub fn behind(building: &Building, solid: &Solid) -> Option<(u32, IBox)> {
    let number = lamps::room_behind(building, solid)?;
    let room = &building.rooms[index(number.cast_signed())];
    let open = matches!(
        room.kind,
        RoomKind::Passage | RoomKind::Undercroft | RoomKind::Tunnel | RoomKind::Tower
    );
    if open {
        return None;
    }
    let middle = (solid.bounds.min + solid.bounds.max) / 2;
    let (_, mut volume) = lamps::nearest(room, middle)?;
    let storey = building.design.storey_height;
    if volume.size().y > storey {
        volume.min.y = volume.min.y.max(solid.bounds.min.y - storey / 3);
        volume.max.y = volume.max.y.min(volume.min.y + storey);
    }

    Some((number, volume))
}

/// The box of the room behind the glass of `solid` on its side `dir`, whose plane lies at `plane`
/// along the axis of `dir`, measured from `origin` along its tangents. `None` if there is no room to
/// see or it looks like none of the atlas.
#[must_use]
pub fn room_box(
    building: &Building,
    atlas: &Atlas,
    (solid, dir, plane): (&Solid, Dir, i32),
    origin: [i32; 2],
) -> Option<RoomBox> {
    boxed(atlas, behind(building, solid)?, (dir, plane), origin)
}

/// The same for the room `room` whose `volume` is behind the glass, as [`behind`] found them.
fn boxed(
    atlas: &Atlas,
    (room, volume): (u32, IBox),
    (dir, plane): (Dir, i32),
    origin: [i32; 2],
) -> Option<RoomBox> {
    let variant = atlas.variant(room)?;
    let [u, v] = dir.tangents();
    let axis = dir.axis();
    let depth = if dir.positive() {
        plane - volume.min[axis]
    } else {
        volume.max[axis] - plane
    };
    let found = RoomBox {
        low: [volume.min[u] - origin[0], volume.min[v] - origin[1]],
        size: [volume.size()[u], volume.size()[v]],
        depth,
        variant,
    };

    (depth > 0).then(|| found.fitted())
}

/// What the two copies beside the far picture say in alpha about the room `found` behind glass on
/// its side `dir`, as [`behind`] has it, at `along` units along the side, in the middle of a texel of `texel`
/// units. The first: the variant in the lowest three bits, and in the rest how deep the room is, in
/// steps of four units from `plane`. The second: in its high four bits how many texels the room
/// reaches from that middle towards lower coordinates along the side, in the low four bits towards
/// higher ones. Zeros if one sees no room.
#[must_use]
pub fn far_texel(
    atlas: &Atlas,
    found: (u32, IBox),
    (dir, plane): (Dir, i32),
    (along, texel): (i32, i32),
) -> [u8; 2] {
    // Measured from `along`, so the box stays near 0 where it is fitted into bytes.
    let found = boxed(atlas, found, (dir, plane), [along, 0]);
    let bytes = found.map(|room| {
        let depth = (room.depth / FAR_DEPTH).clamp(1, 31);
        let reach = |units: i32| u8::try_from(((units + texel / 2) / texel).clamp(0, 15));
        let low = reach(-room.low[0]).unwrap_or_default();
        let high = reach(room.low[0] + room.size[0]).unwrap_or_default();

        [
            (u8::try_from(depth).unwrap_or(31) << 3) | room.variant,
            (low << 4) | high,
        ]
    });

    bytes.unwrap_or_default()
}

/// What a chunk shows behind its windows.
#[derive(Clone, Debug)]
pub struct Behind {
    /// The rooms that may be shown, once a window needs them.
    atlas: Option<Arc<Atlas>>,
    /// Units per step of the coordinates that the boxes are measured in: the texel of the painted
    /// look, 1 for the detailed one.
    scale: u8,
    /// The boxes of the windows, in the order of their numbers.
    rooms: Vec<RoomBox>,
    /// For far boxes, the alpha of two copies of the picture beside it, see [`far_texel`].
    beside: Option<Vec<[u8; 2]>>,
}

impl Behind {
    /// None yet, for a chunk whose boxes are measured in steps of `scale` units.
    #[must_use]
    pub fn new(scale: i32) -> Self {
        Self {
            atlas: None,
            scale: u8::try_from(scale).unwrap_or(1),
            rooms: Vec::new(),
            beside: None,
        }
    }

    /// The same for a far box, with `beside`: what [`far_texel`] says about each of its texels.
    #[must_use]
    pub fn far(atlas: Arc<Atlas>, beside: Vec<[u8; 2]>) -> Self {
        Self {
            atlas: Some(atlas),
            beside: Some(beside),
            ..Self::new(1)
        }
    }

    /// The box of the room behind the glass of `solid` on its side `dir`, as [`room_box`] has it. The
    /// first one paints the atlas.
    pub fn find(
        &mut self,
        building: &Building,
        (solid, dir, plane): (&Solid, Dir, i32),
        origin: [i32; 2],
    ) -> Option<RoomBox> {
        let atlas = self.atlas.get_or_insert_with(|| Atlas::shared(building));

        room_box(building, atlas, (solid, dir, plane), origin)
    }

    /// Add `room`, returning the number its faces go with: one more than its entry, as 0 stands for
    /// none. `None` if there is no room for more.
    pub fn add(&mut self, room: RoomBox) -> Option<u32> {
        if let Some(i) = self.rooms.iter().position(|r| *r == room) {
            return u32::try_from(i + 1).ok();
        }
        if self.rooms.len() >= MAX_ROOMS {
            return None;
        }
        self.rooms.push(room);

        u32::try_from(self.rooms.len()).ok()
    }

    /// None yet, measured as those of `other`.
    #[must_use]
    pub fn like(other: &Self) -> Self {
        Self::new(other.scale.into())
    }

    /// Take over the boxes of `other`, measured the same way, and the rooms it shows if there are none
    /// yet. Returns the new number of each of its numbers, 0 for none as before; `None` if there is no
    /// room for them all.
    pub fn adopt(&mut self, other: &Self) -> Option<Vec<u32>> {
        debug_assert_eq!(self.scale, other.scale);
        if self.atlas.is_none() {
            self.atlas.clone_from(&other.atlas);
        }
        let numbers = other.rooms.iter().map(|room| self.add(*room));

        std::iter::once(Some(0)).chain(numbers).collect()
    }

    /// How many boxes there are.
    #[must_use]
    pub fn len(&self) -> usize {
        self.rooms.len()
    }

    /// Whether there are none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rooms.is_empty()
    }

    /// The rows of the table, `width` texels wide.
    fn table_rows(&self, width: i32) -> i32 {
        let bytes = i32::try_from(1 + self.rooms.len() * ENTRY).unwrap_or(i32::MAX);

        (bytes + width - 1) / width
    }
}

/// The size of the texture of `chunk` with what [`Chunk::behind`] adds: beside it the far picture's
/// copy, below it the table and the atlas. `None` if that would not fit into a texture.
#[must_use]
pub fn size(chunk: &Chunk) -> Option<[i32; 2]> {
    let [width, height] = chunk.size.map(u32::cast_signed);
    let Some(behind) = chunk.behind.as_ref().filter(|b| b.atlas.is_some()) else {
        return Some([width, height]);
    };
    let copies = if behind.beside.is_some() { 3 } else { 1 };
    let width = (copies * width).max(WIDTH);
    let height = height + behind.table_rows(width) + ROWS;

    (width <= MAX_SIZE && height <= MAX_SIZE).then_some([width, height])
}

/// The texture of `chunk`, as it goes to the GPU: its texels, with what [`Chunk::behind`] adds.
#[must_use]
pub fn texture(chunk: &Chunk) -> ([u32; 2], Cow<'_, [u8]>) {
    let shown = chunk
        .behind
        .as_ref()
        .and_then(|b| Some((b, b.atlas.as_ref()?)));
    let (Some((behind, atlas)), Some([width, height])) = (shown, size(chunk)) else {
        return (chunk.size, Cow::Borrowed(&chunk.texels));
    };
    let [old_width, old_height] = chunk.size.map(u32::cast_signed);
    debug_assert!(
        behind
            .beside
            .as_ref()
            .is_none_or(|b| b.len() == index(old_width * old_height))
    );
    let mut texels = vec![0; index(width * height * 4)];
    let row = |y: i32| index(y * width * 4);
    let lines = chunk.texels.chunks(index(old_width * 4));
    for (y, line) in (0..).zip(lines) {
        texels[row(y)..row(y) + line.len()].copy_from_slice(line);
        let Some(beside) = &behind.beside else {
            continue;
        };
        let alphas = &beside[index(y * old_width)..index((y + 1) * old_width)];
        for (x, pair) in (0..).zip(alphas) {
            for (copy, alpha) in (1..).zip(pair) {
                texels[row(y) + index(copy * old_width + x) * 4 + 3] = *alpha;
            }
        }
    }

    let first = height - ROWS;
    let mut table = vec![behind.scale];
    table.extend(behind.rooms.iter().flat_map(|r| r.bytes()));
    for (k, byte) in (0..).zip(table) {
        // Upwards from the atlas, so the shader finds the start without knowing its size.
        let y = first - 1 - k / width;
        texels[row(y) + index(k % width) * 4 + 3] = byte;
    }
    debug_assert!(first - behind.table_rows(width) >= old_height);

    for y in 0..ROWS {
        let from = index(y * WIDTH * 4);
        let line = &atlas.texels[from..from + index(WIDTH * 4)];
        texels[row(first + y)..row(first + y) + line.len()].copy_from_slice(line);
    }

    ([width, height].map(i32::cast_unsigned), Cow::Owned(texels))
}

/// What `room` looks like in brief.
fn look(building: &Building, seen: Seen) -> Look {
    let wall = paint_at(building, seen, (0, [0.5, 0.7]));
    let floor = paint_at(building, seen, (3, [0.5, 0.5]));

    [wall, floor]
}

/// At most [`VARIANTS`] of `looks` that differ as much as they can: each next one is the one furthest
/// from all chosen before. Their indices.
fn choose(looks: &[Look]) -> Vec<usize> {
    let mut chosen: Vec<usize> = Vec::new();
    while chosen.len() < VARIANTS {
        let distance = |i: &usize| chosen.iter().map(|c| apart(looks[*i], looks[*c])).min();
        let next =
            (0..looks.len()).max_by_key(|i| (distance(i).unwrap_or(u32::MAX), usize::MAX - i));
        match next {
            Some(next) if chosen.is_empty() || distance(&next) > Some(0) => chosen.push(next),
            _ => break,
        }
    }

    chosen
}

/// How different two looks are.
fn apart(one: Look, other: Look) -> u32 {
    let pairs = one.iter().flatten().zip(other.iter().flatten());

    pairs.map(|(a, b)| u32::from(a.abs_diff(*b))).sum()
}

/// Paint all faces of the room `seen` as `variant` into the atlas `texels`.
fn paint_room(texels: &mut [u8], building: &Building, seen: Seen, variant: i32) {
    for face in 0..FACES {
        for row in 0..FACE {
            for col in 0..FACE {
                let at = [col, row].map(|n| (float(n) + 0.5) / float(FACE));
                let [red, green, blue] = paint_at(building, seen, (face, at));
                let start = index(((variant * FACE + row) * WIDTH + face * FACE + col) * 4);
                texels[start..start + 4].copy_from_slice(&[red, green, blue, 255]);
            }
        }
    }
}

/// The colour of the face `face` of the room `seen` at `at`, from 0 to 1 along its axes as
/// `behind.wgsl` has them: along the window and up for the back wall, into the room and up for the
/// side walls, along the window and into the room for floor and ceiling.
#[expect(
    clippy::cast_possible_truncation,
    reason = "places within a room of a few metres"
)]
fn paint_at(
    building: &Building,
    (number, volume, dir): Seen,
    (face, [a, b]): (i32, [f32; 2]),
) -> [u8; 3] {
    let room = &building.rooms[index(number.cast_signed())];
    let axis = dir.axis();
    let [u, _] = dir.tangents();
    let low = volume.min.as_vec3();
    let size = volume.size().as_vec3();
    let at = |axis: usize, share: f32| (low[axis] + share * size[axis]).floor() as i32;
    // Into the room from the window.
    let deep = |share: f32| {
        if dir.positive() {
            (low[axis] + (1.0 - share) * size[axis]).floor() as i32
        } else {
            at(axis, share)
        }
    };
    let mut cell = IVec3::ZERO;
    let looking = match face {
        0 => {
            cell[u] = at(u, a);
            cell.y = at(1, b);
            cell[axis] = if dir.positive() {
                volume.min[axis] - 1
            } else {
                volume.max[axis]
            };
            dir
        }
        1 | 2 => {
            let high = face == 2;
            cell[u] = if high {
                volume.max[u]
            } else {
                volume.min[u] - 1
            };
            cell.y = at(1, b);
            cell[axis] = deep(a);
            Dir::along(u, !high)
        }
        _ => {
            let up = face == 3;
            cell[u] = at(u, a);
            cell.y = if up { volume.min.y - 1 } else { volume.max.y };
            cell[axis] = deep(b);
            if up { Dir::Up } else { Dir::Down }
        }
    };

    paint_inside(building, room, volume, (looking, cell))
}

/// The colour that `room` has on the surface looking `dir` just above `cell`.
fn paint_inside(
    building: &Building,
    room: &Room,
    volume: IBox,
    (dir, cell): (Dir, IVec3),
) -> [u8; 3] {
    let wall = Solid {
        bounds: volume,
        material: Material::Inner,
        seed: 0,
        stands_in: false,
    };
    let texel = Texel {
        building,
        solid: &wall,
        dir,
        room: Some(room),
        cell,
        size: 1,
        part: None,
    };
    let Rgba([r, g, b, _]) = paint::texel(&texel, |_| false);

    [r, g, b]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::Zone;
    use crate::spec::{Kind, Look as Finish, Spec};
    use crate::units::id;

    #[test]
    fn boxes_survive_the_table() {
        let room = RoomBox {
            low: [-40, -14],
            size: [72, 43],
            depth: 90,
            variant: 5,
        };
        assert_eq!(RoomBox::from_bytes(room.bytes()), room);

        // Too far from the start: cut off, keeping the far side.
        let wide = RoomBox {
            low: [-300, 2],
            size: [340, 500],
            ..room
        }
        .fitted();
        assert_eq!(wide.low, [-128, 2]);
        assert_eq!(wide.size, [168, 125]);
        assert_eq!(RoomBox::from_bytes(wide.bytes()), wide);
    }

    /// A full table still finds what is in it, and takes nothing new.
    #[test]
    fn a_full_table_finds_its_boxes() {
        let room = |depth| RoomBox {
            low: [0; 2],
            size: [8; 2],
            depth,
            variant: 0,
        };
        let mut behind = Behind::new(1);
        for depth in (0..).take(MAX_ROOMS) {
            behind.add(room(depth));
        }

        assert_eq!(behind.add(room(7)), Some(8));
        assert_eq!(behind.add(room(-1)), None);
    }

    #[test]
    fn the_shader_knows_the_numbers() {
        let shader = include_str!("../app/behind.wgsl");
        for line in [
            format!("const ROOM_FACE: i32 = {FACE};"),
            format!("const ROOM_ROWS: i32 = {ROWS};"),
            format!("const ROOM_ENTRY: i32 = {ENTRY};"),
            format!("const FAR_DEPTH: f32 = {FAR_DEPTH}.0;"),
        ] {
            assert!(shader.contains(&line), "{line}");
        }
    }

    #[test]
    fn the_atlas_holds_different_rooms() {
        let building = Building::generate(Spec::usual(Kind::Brezhnevka, 3));
        let atlas = Atlas::of(&building);
        assert_eq!(atlas.texels.len(), index(WIDTH * ROWS * 4));

        let bands = atlas.texels.chunks(index(WIDTH * FACE * 4));
        let distinct: std::collections::HashSet<&[u8]> = bands.collect();
        assert!(distinct.len() > 3, "{}", distinct.len());

        // Every room behind a window has a variant, and the rooms painted into the atlas their own.
        let seen = seen_rooms(&building);
        assert!(seen.iter().all(|(room, ..)| atlas.variant(*room).is_some()));
        let looks: Vec<Look> = seen.iter().map(|s| look(&building, *s)).collect();
        for (variant, number) in (0..).zip(choose(&looks)) {
            assert_eq!(atlas.variant(seen[number].0), Some(variant));
        }
    }

    #[test]
    fn a_window_gets_the_room_behind_it() {
        let building = Building::generate(Spec::usual(Kind::Khrushchyovka, 17));
        let atlas = Atlas::of(&building);
        let windows = building.solids.iter();
        let windows = windows.filter(|s| s.material == Material::Window && !building.is_shared(s));
        let mut checked = 0;
        for window in windows {
            let Some((.., dir)) = seen_through(&building, window) else {
                continue;
            };
            let Some(number) = lamps::room_behind(&building, window) else {
                continue;
            };
            let plane = if dir.positive() {
                window.bounds.max[dir.axis()]
            } else {
                window.bounds.min[dir.axis()]
            };
            let [u, v] = dir.tangents();
            let origin = [window.bounds.min[u], window.bounds.min[v]];
            let Some(found) = room_box(&building, &atlas, (window, dir, plane), origin) else {
                continue;
            };
            let room = &building.rooms[index(number.cast_signed())];
            let (_, volume) = lamps::nearest(room, (window.bounds.min + window.bounds.max) / 2)
                .expect("a volume");

            // The window lies within the width and height of its room, and the room behind it.
            assert!(found.low[0] <= 0 && found.low[1] <= 0, "{found:?}");
            assert!(
                found.low[0] + found.size[0] >= window.bounds.size()[u],
                "{found:?}"
            );
            assert_eq!(found.size[0], volume.size()[u]);
            assert_eq!(found.size[1], volume.size().y);
            let behind_glass = if dir.positive() {
                plane - volume.min[dir.axis()]
            } else {
                volume.max[dir.axis()] - plane
            };
            assert_eq!(found.depth, behind_glass);
            // Rooms of a Khrushchyovka are between two and seven metres deep.
            assert!((32..=112).contains(&found.depth), "{found:?}");

            // From afar the same room, in texels from the middle of the window.
            let middle = i32::midpoint(window.bounds.min[u], window.bounds.max[u]);
            let room = behind(&building, window).expect("a room");
            let [kind, reach] = far_texel(&atlas, room, (dir, plane), (middle, 8));
            assert_eq!(kind & 7, found.variant);
            assert_eq!(i32::from(kind >> 3), (found.depth / FAR_DEPTH).clamp(1, 31));
            let steps = |units: i32| ((units + 4) / 8).clamp(0, 15);
            let reaches = [middle - volume.min[u], volume.max[u] - middle].map(steps);
            assert_eq!([i32::from(reach >> 4), i32::from(reach & 15)], reaches);
            checked += 1;
        }
        assert!(checked > 40, "{checked}");
    }

    #[test]
    fn the_table_and_atlas_go_below_the_texture() {
        let building = Building::generate(Spec::usual(Kind::Khrushchyovka, 17));
        let zone = Zone::Outside {
            section: 0,
            band: 0,
        };
        let chunk = Chunk::new(&building, zone, Finish::Painted);
        let behind = chunk.behind.as_ref().expect("rooms behind its windows");
        assert!(behind.len() > 3, "{}", behind.len());
        let ([width, height], texels) = texture(&chunk);
        let [width, height] = [width, height].map(u32::cast_signed);
        assert_eq!(texels.len(), index(width * height * 4));
        let old_width = index(chunk.size[0].cast_signed() * 4);
        assert_eq!(texels[..old_width], chunk.texels[..old_width]);

        // Read the table back as the shader does.
        let first = height - ROWS;
        let byte = |k: i32| texels[index(((first - 1 - k / width) * width + k % width) * 4 + 3)];
        assert_eq!(byte(0), 1, "texels of one unit");
        for (i, room) in (0..).zip(&behind.rooms) {
            let entry: [u8; ENTRY] = std::array::from_fn(|b| byte(1 + i * 6 + id(b).cast_signed()));
            assert_eq!(RoomBox::from_bytes(entry), *room);
        }

        // The atlas fills the last rows.
        let atlas_start = index(first * width * 4);
        assert_eq!(
            &texels[atlas_start..atlas_start + index(WIDTH * 4)],
            &behind.atlas.as_ref().expect("an atlas").texels[..index(WIDTH * 4)]
        );
    }
}
