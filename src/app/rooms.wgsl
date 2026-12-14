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
// Corners give the first and the number of the lamp in one: the latter counts twice.
fn carried(in: MeshVertexIn) -> vec4<f32> {
    let lamp = floor(in.color.x * 0.5);
    let shown = select(0.0, 1.0, is_open(in.color.xyz, in.params));
    return vec4<f32>(in.color.x - 2.0 * lamp, shown, lamp_state(i32(lamp), in.inst_color.z), in.color.w);
}

// Whether the rooms behind a fragment are on display.
fn is_shown(in: VsOut) -> bool {
    return in.color.y > 0.5;
}

// It is always there as a whole.
fn is_there(in: VsOut, threshold: f32) -> bool {
    return true;
}
