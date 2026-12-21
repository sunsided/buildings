//! Chunks made of the copies of shared parts, so that a block of a house is drawn with a few meshes
//! instead of a few for every copy. Where the copies go, their colours and their lamps go into the
//! corners, and the textures of their parts into one.

use std::sync::Arc;

use glam::Vec3;

use super::bake::{Atlas as Texture, Chunk, Geometry, MAX_WIDTH, ROOM_CODE, Vertex};
use super::behind::{self, Atlas, Behind};
use super::detailed::{RECORD, ROOM_BYTE, rows};
use crate::kit::Copy;
use crate::units::{cell, float, index};

/// The copies as few chunks as their textures allow. `part` gives the part of a number; copies of
/// parts it does not know are left out. The rooms behind their windows are those of `rooms`, the
/// atlas of the building they are of: parts may have been made for another one.
#[must_use]
pub fn merge<'a>(
    copies: &[Copy],
    part: &impl Fn(u32) -> Option<&'a Chunk>,
    rooms: &Arc<Atlas>,
) -> Vec<Chunk> {
    if let Some(chunk) = merged(copies, part, Some(rooms)) {
        return vec![chunk];
    }
    if copies.len() < 2 {
        // Its part alone fitted, but perhaps only without the rooms behind its windows.
        return merged(copies, part, None).into_iter().collect();
    }

    let mut copies = copies.to_vec();
    let at = |copy: &Copy| copy.place.w_axis.truncate();
    let (low, high) = copies
        .iter()
        .fold((Vec3::MAX, Vec3::MIN), |(low, high), copy| {
            (low.min(at(copy)), high.max(at(copy)))
        });
    let axis = (high - low).max_position();
    copies.sort_by(|a, b| at(a)[axis].total_cmp(&at(b)[axis]));
    let (first, second) = copies.split_at(copies.len() / 2);

    let mut chunks = merge(first, part, rooms);
    chunks.extend(merge(second, part, rooms));
    chunks
}

/// A part among those of a merged chunk: its number, its chunk, where its texels went and, in the
/// detailed look, the number of its first record.
struct Placed<'a> {
    /// Its number.
    number: u32,
    /// Its chunk.
    chunk: &'a Chunk,
    /// The lowest corner of its texels below the records.
    corner: [i32; 2],
    /// The number of its first record.
    first: i32,
    /// The new number of each of its rooms, by the old one.
    rooms: Vec<u32>,
}

/// The copies as one chunk, with the rooms behind their windows from `rooms` if there are any; `None`
/// if its texture would be too large.
fn merged<'a>(
    copies: &[Copy],
    part: &impl Fn(u32) -> Option<&'a Chunk>,
    rooms: Option<&Arc<Atlas>>,
) -> Option<Chunk> {
    let mut numbers: Vec<u32> = copies.iter().map(|copy| copy.part).collect();
    numbers.sort_unstable();
    numbers.dedup();
    let chunks: Vec<(u32, &Chunk)> = numbers
        .iter()
        .filter_map(|&n| Some((n, part(n)?)))
        .collect();
    let is_detailed = chunks.iter().any(|(_, chunk)| chunk.records > 0);
    let (placed, rooms, [width, height], first) = place(&chunks, rooms)?;
    let records = if is_detailed {
        rows(index(first), width)
    } else {
        0
    };
    if width > MAX_WIDTH || records + height > MAX_WIDTH {
        return None;
    }

    let fill = if is_detailed { 255 } else { 0 };
    let mut out = Chunk {
        solid: Geometry::default(),
        open: Geometry::default(),
        glazing: Geometry::default(),
        size: [width, records + height].map(i32::cast_unsigned),
        texels: vec![fill; index(width * (records + height)) * 4],
        behind: rooms,
        records,
    };
    behind::size(&out)?;

    for placed in &placed {
        copy_texels(&mut out, placed);
    }
    for copy in copies {
        let Ok(at) = placed.binary_search_by_key(&copy.part, |p| p.number) else {
            continue;
        };
        add_copy(&mut out, copy, &placed[at], is_detailed);
    }

    Some(out)
}

/// The parts of a merged chunk, the boxes of their rooms, the size of their texels below the records,
/// and how many records there are.
type Layout<'a> = (Vec<Placed<'a>>, Option<Behind>, [i32; 2], i32);

/// Where the texels of `chunks` go in a merged texture, and the boxes of the rooms behind their
/// windows if there are `rooms`. With them come the size of what they take up below the records, and how
/// many records there are. `None` if the rooms do not fit.
fn place<'a>(chunks: &[(u32, &'a Chunk)], rooms: Option<&Arc<Atlas>>) -> Option<Layout<'a>> {
    let size = |chunk: &Chunk| chunk.size.map(u32::cast_signed);
    let below = |chunk: &Chunk| {
        let [width, height] = size(chunk);
        [width, height - chunk.records]
    };
    let sizes: Vec<[i32; 2]> = chunks.iter().map(|(_, chunk)| below(chunk)).collect();
    let atlas = Texture::pack(&sizes);

    // Records of the detailed look fill whole rows of a part, as its width is a multiple of theirs.
    let capacity = |chunk: &Chunk| chunk.records * size(chunk)[0] / RECORD;
    let mut first = 0;
    let behind = chunks.iter().find_map(|(_, chunk)| chunk.behind.as_ref());
    let mut rooms = rooms.and_then(|atlas| Some(Behind::like(behind?, atlas)));
    let mut placed = Vec::with_capacity(chunks.len());
    for ((number, chunk), corner) in chunks.iter().zip(atlas.corners) {
        let numbers = match (&mut rooms, &chunk.behind) {
            (Some(rooms), Some(behind)) => rooms.adopt(behind)?,
            _ => Vec::new(),
        };
        placed.push(Placed {
            number: *number,
            chunk,
            corner,
            first,
            rooms: numbers,
        });
        first += capacity(chunk);
    }

    Some((placed, rooms, atlas.size, first))
}

/// Copy the texels of a part to where they went in `out`, and in the detailed look its records too,
/// with the new numbers of their rooms.
fn copy_texels(out: &mut Chunk, placed: &Placed<'_>) {
    let chunk = placed.chunk;
    let [width, height] = chunk.size.map(u32::cast_signed);
    let new_width = out.size[0].cast_signed();
    let line = index(width) * 4;
    let [x, y] = placed.corner;
    for row in 0..height - chunk.records {
        let from = index((chunk.records + row) * width) * 4;
        let to = index((out.records + y + row) * new_width + x) * 4;
        out.texels[to..to + line].copy_from_slice(&chunk.texels[from..from + line]);
    }

    let bytes = index(RECORD) * 4;
    let count = index(chunk.records * width / RECORD);
    let start = index(placed.first) * bytes;
    let records = &chunk.texels[..count * bytes];
    out.texels[start..start + records.len()].copy_from_slice(records);
    for record in out.texels[start..start + records.len()].chunks_exact_mut(bytes) {
        let room = &mut record[ROOM_BYTE];
        let new = placed.rooms.get(usize::from(*room)).copied().unwrap_or(0);
        *room = u8::try_from(new).unwrap_or(0);
    }
}

/// Add the triangles of `copy` of the `placed` part to `out`.
fn add_copy(out: &mut Chunk, copy: &Copy, placed: &Placed<'_>, is_detailed: bool) {
    let chunk = placed.chunk;
    let [x, y] = placed.corner.map(float);
    let down = float(out.records - chunk.records);
    let [c0, c1, c2, c3] = copy.colours.map(f32::from);
    let vertex = |v: &Vertex| {
        let mut v = *v;
        v.position = copy.place.transform_point3(v.position);
        v.normal = copy.place.transform_vector3(v.normal);
        v.texel = [v.texel[0] + x, v.texel[1] + y + down];
        if is_detailed {
            v.record += float(placed.first);
        } else {
            let [u0, v0, u1, v1] = v.area;
            v.area = [u0 + x, v0 + y, u1 + x, v1 + y];
            let room = cell(v.record / float(ROOM_CODE));
            let pane = v.record - float(room * ROOM_CODE);
            let new = placed.rooms.get(index(room)).copied().unwrap_or(0);
            v.record = pane + float(ROOM_CODE) * f32::from(u16::try_from(new).unwrap_or(0));
        }
        // See `colours` in `closed.wgsl`: there are no rooms behind parts, so no flats to know of.
        v.place = [v.place[0], c0 + 256.0 * c1, c2 + 256.0 * c3];
        v.lamp = copy.lamp;
        v
    };

    let pairs = [
        (&chunk.solid, &mut out.solid),
        (&chunk.open, &mut out.open),
        (&chunk.glazing, &mut out.glazing),
    ];
    for (from, to) in pairs {
        let base = u32::try_from(to.vertices.len()).unwrap_or(u32::MAX);
        to.vertices.extend(from.vertices.iter().map(vertex));
        to.indices.extend(from.indices.iter().map(|i| i + base));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::building::Building;
    use crate::kit::Kit;
    use crate::spec::{Kind, Look, Spec};

    /// The texel of `chunk` in the middle of each face of `geometry`.
    fn middles(chunk: &Chunk, geometry: &Geometry) -> Vec<[u8; 4]> {
        let width = chunk.size[0].cast_signed();
        let faces = geometry.vertices.as_chunks::<4>().0;
        let middle = |face: &[Vertex; 4]| {
            let [u, v] = [0, 1].map(|axis| face.iter().map(|v| v.texel[axis]).sum::<f32>() / 4.0);
            let at = index(cell(v) * width + cell(u)) * 4;
            chunk.texels[at..at + 4].try_into().unwrap_or_default()
        };

        faces.iter().map(middle).collect()
    }

    /// The bytes of the record of each face of `geometry`, but for the number of its room.
    fn records(chunk: &Chunk, geometry: &Geometry) -> Vec<Vec<u8>> {
        let bytes = index(RECORD) * 4;
        let faces = geometry.vertices.as_chunks::<4>().0;
        let record = |face: &[Vertex; 4]| {
            let at = index(cell(face[0].record)) * bytes;
            chunk.texels[at..at + ROOM_BYTE].to_vec()
        };

        faces.iter().map(record).collect()
    }

    /// A block merged into one chunk shows every copy as its part does: the same texels in the middle
    /// of each face, and in the detailed look the same records, in the same places.
    #[test]
    fn merged_copies_look_like_their_parts() {
        for look in [Look::Painted, Look::Detailed] {
            let building = Building::generate(Spec::usual(Kind::Khrushchyovka, 17));
            let (copies, parts) = Kit::new(look).assemble_blocks(&building);
            let parts: std::collections::HashMap<u32, Chunk> = parts.into_iter().collect();
            let part = |number| parts.get(&number);
            let copies = &copies[0];
            let merged = merge(copies, &part, &behind::Atlas::shared(&building));
            assert!(copies.len() > 50, "{look:?}: {}", copies.len());
            assert_eq!(merged.len(), 1, "{look:?}");
            let merged = &merged[0];

            let geometries = |chunk: &Chunk| {
                [
                    chunk.solid.clone(),
                    chunk.open.clone(),
                    chunk.glazing.clone(),
                ]
            };
            let mut expected: [(Vec<_>, Vec<_>, Vec<_>); 3] = Default::default();
            for copy in copies {
                let chunk = &parts[&copy.part];
                for (expected, geometry) in expected.iter_mut().zip(geometries(chunk)) {
                    expected.0.extend(middles(chunk, &geometry));
                    if look == Look::Detailed {
                        expected.1.extend(records(chunk, &geometry));
                    }
                    let at = geometry
                        .vertices
                        .iter()
                        .map(|v| copy.place.transform_point3(v.position));
                    expected.2.extend(at);
                }
            }
            for ((texels, records, at), geometry) in expected.iter().zip(geometries(merged)) {
                assert!(*texels == middles(merged, &geometry), "{look:?}");
                if look == Look::Detailed {
                    assert!(
                        *records == self::tests::records(merged, &geometry),
                        "{look:?}"
                    );
                }
                assert!(!texels.is_empty() || geometry.vertices.is_empty());
                let merged_at: Vec<Vec3> = geometry.vertices.iter().map(|v| v.position).collect();
                assert!(*at == merged_at, "{look:?}");
            }
        }
    }
}
