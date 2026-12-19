// The rooms behind windows whose rooms are not loaded, see `mesh/behind.rs`. Below the texture is an
// atlas of rooms, a band of `ROOM_FACE` rows each, and above it, in alpha, a table of the boxes of the
// windows. The first byte of that says how many units a step of the coordinates of a face is.

const ROOM_FACE: i32 = 16;
const ROOM_ROWS: i32 = 128;
const ROOM_ENTRY: i32 = 6;
// Steps in which far pictures tell how deep a room is, in units.
const FAR_DEPTH: f32 = 4.0;

// The room behind a window: its corners along the axes of the face, and from the glass into the
// room, all in the same units; and the band of the atlas it looks like.
struct RoomBox {
    low: vec3<f32>,
    high: vec3<f32>,
    variant: i32,
};

// How much one sees of the room behind a window, from how steeply one looks up into it: `up` is how
// far the gaze rises along the wall per step into the room. Nearly level, all of it; from further
// below, little but the ceiling would show, so the glass as it is painted takes over, and at 0 there
// is no need to look into the room at all.
fn room_shown(up: f32) -> f32 {
    return 1.0 - smoothstep(0.8, 1.6, up);
}

// The same, for a face with normal `n` at `world`.
fn room_shown_at(n: vec3<f32>, world: vec3<f32>) -> f32 {
    let gaze = normalize(world - scene.eye_time.xyz);
    return room_shown(gaze.y / max(-dot(gaze, n), 0.05));
}

// Byte `k` of the table. Kept within the texture, so a wrong number gives a wrong room, not an
// indeterminate texel.
fn room_byte(k: i32) -> f32 {
    let size = vec2<i32>(textureDimensions(mesh_texture));
    let at = clamp(vec2<i32>(k % size.x, size.y - ROOM_ROWS - 1 - k / size.x), vec2<i32>(0), size - 1);
    return floor(textureLoad(mesh_texture, at, 0).a * 255.0 + 0.5);
}

// The box with that number, which counts from 1, in units from where the coordinates of its face start.
fn room_box(number: i32) -> RoomBox {
    let k = 1 + (number - 1) * ROOM_ENTRY;
    var room: RoomBox;
    room.low = vec3<f32>(room_byte(k) - 128.0, room_byte(k + 1) - 128.0, 0.0);
    room.high = room.low + vec3<f32>(room_byte(k + 2), room_byte(k + 3), room_byte(k + 4));
    room.variant = i32(room_byte(k + 5));
    return room;
}

// The axes of a face in the world, from how the world and `uv` on it change across the screen: along
// `uv.x`, then along `uv.y`.
fn room_axes(uv: vec2<f32>, world: vec3<f32>) -> mat2x3<f32> {
    let dx = dpdx(uv);
    let dy = dpdy(uv);
    let wx = dpdx(world);
    let wy = dpdy(world);
    let turn = select(-1.0, 1.0, dx.x * dy.y - dx.y * dy.x > 0.0);
    let u = normalize((wx * dy.y - wy * dx.y) * turn + vec3<f32>(1e-9, 0.0, 0.0));
    let v = normalize((wy * dx.x - wx * dy.x) * turn + vec3<f32>(0.0, 1e-9, 0.0));
    return mat2x3<f32>(u, v);
}

// The direction of the gaze through a face with those `axes` and normal `n`, at `world`: along its axes,
// then into the room.
fn room_gaze(axes: mat2x3<f32>, n: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    let gaze = normalize(world - scene.eye_time.xyz);
    return vec3<f32>(dot(gaze, axes[0]), dot(gaze, axes[1]), max(-dot(gaze, n), 0.05));
}

// Where the gaze from `p` along `dir` meets the walls of `room`: the face, numbered as in
// `behind::paint_at`, and the place on it from 0 to 1 along its axes.
fn room_hit(room: RoomBox, p: vec3<f32>, dir: vec3<f32>) -> vec3<f32> {
    let d = dir + select(vec3<f32>(-1e-5), vec3<f32>(1e-5), dir >= vec3<f32>(0.0));
    let t = (select(room.low, room.high, d > vec3<f32>(0.0)) - p) / d;
    let q = (p + d * min(min(t.x, t.y), t.z) - room.low) / max(room.high - room.low, vec3<f32>(1.0));
    if t.z <= t.x && t.z <= t.y {
        return vec3<f32>(0.0, q.x, q.y);
    }
    if t.x <= t.y {
        return vec3<f32>(select(1.0, 2.0, d.x > 0.0), q.z, q.y);
    }
    return vec3<f32>(select(3.0, 4.0, d.y > 0.0), q.x, q.z);
}

// The colour of `room` where the gaze from `p` along `dir` meets it, darker towards the back and the
// ceiling, where less daylight gets. In alpha, how far back that is, from 0 at the glass to 1.
fn room_seen(room: RoomBox, p: vec3<f32>, dir: vec3<f32>) -> vec4<f32> {
    let hit = room_hit(room, clamp(p, room.low, room.high), dir);
    let face = i32(hit.x + 0.5);
    let size = vec2<i32>(textureDimensions(mesh_texture));
    let at = clamp(vec2<i32>(floor(hit.yz * f32(ROOM_FACE))), vec2<i32>(0), vec2<i32>(ROOM_FACE - 1));
    let texel = vec2<i32>(face * ROOM_FACE + at.x, size.y - ROOM_ROWS + room.variant * ROOM_FACE + at.y);
    let paint = textureLoad(mesh_texture, texel, 0).rgb;
    var deep = 1.0;
    if face == 1 || face == 2 {
        deep = hit.y;
    } else if face > 2 {
        deep = hit.z;
    }
    let shade = mix(1.0, 0.5, deep) * select(1.0, 0.8, face == 4);
    return vec4<f32>(paint * shade, deep);
}
