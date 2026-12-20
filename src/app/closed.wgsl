// In place of `rooms.wgsl` for parts that many buildings share: there are never rooms behind them.
fn is_open(place: vec3<f32>, open: vec4<f32>) -> bool {
    return false;
}

// As in `rooms.wgsl`, but instead of the second comes the share of pixels that the copy fills while it
// takes the place of a box from afar, see `far.wgsl`. The number of the lamp comes with the copy.
fn carried(in: MeshVertexIn) -> vec4<f32> {
    let room = in.color.x - 2.0 * floor(in.color.x * 0.5);
    return vec4<f32>(room, in.inst_color.y, lamp_state(i32(in.inst_color.w + 0.5), in.inst_color.z), in.color.w);
}

fn is_shown(in: VsOut) -> bool {
    return false;
}

// Nor does one see into any.
fn is_seen_into(in: VsOut) -> bool {
    return false;
}

// Whether the pixel with that `threshold` is one of them.
fn is_there(in: VsOut, threshold: f32) -> bool {
    return threshold < in.color.y;
}
