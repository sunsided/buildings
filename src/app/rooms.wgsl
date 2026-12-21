// Whether the rooms behind a pane are on display. `place` is (faces a room, section, storey),
// the storey being -1 for the stairwell, which goes with every storey; `open` is the first and
// last section, and the first and last storey, on display.
fn is_open(place: vec3<f32>, open: vec4<f32>) -> bool {
    let section = place.y > open.x - 0.5 && place.y < open.y + 0.5;
    let storey = place.z > open.z - 0.5 && place.z < open.w + 0.5;
    return section && (storey || place.z < -0.5);
}

// What the fragments of a building with meshes of its own need to know: whether they face a room,
// whether the rooms are on display, what the lamp does, and the last number of the corner as it is.
// Corners give the first and the number of the lamp in one: the latter counts twice. The second also
// has the share of pixels that the building fills while it takes the place of shared parts, the
// instance's second: 4 more if the rooms are on display.
fn carried(in: MeshVertexIn) -> vec4<f32> {
    let lamp = floor(in.color.x * 0.5);
    let shown = select(0.0, 4.0, is_open(in.color.xyz, in.params));
    return vec4<f32>(in.color.x - 2.0 * lamp, shown + in.inst_color.y, lamp_state(i32(lamp), in.inst_color.z), in.color.w);
}

// What the fragments get as `params`: the rooms on display, as they came.
fn colours(in: MeshVertexIn) -> vec4<f32> {
    return in.params;
}

// Whether the rooms behind a fragment are on display.
fn is_shown(in: VsOut) -> bool {
    return in.color.y > 2.0;
}

// From the eye, in metres: within the first, one sees into the rooms on display through all of their
// glass, beyond the second through none of it, and the boxes painted behind the glass show instead.
const SEEN_INTO: vec2<f32> = vec2<f32>(8.0, 18.0);

// Whether this pixel shows the room on display behind it rather than the box painted behind the glass.
// In between the two distances of `SEEN_INTO`, `pattern.wgsl` thins out the first, so walking up the
// rooms take over gradually.
fn is_seen_into(in: VsOut) -> bool {
    let near = 1.0 - smoothstep(SEEN_INTO.x, SEEN_INTO.y, distance(in.world, scene.eye_time.xyz));
    return is_shown(in) && pattern(in.clip.xy) < near;
}

// Whether the pixel with that `threshold` is one of its share. The parts take the others, see
// `closed.wgsl`.
fn is_there(in: VsOut, threshold: f32) -> bool {
    let share = in.color.y - select(0.0, 4.0, is_shown(in));
    return threshold >= 1.0 - share;
}
