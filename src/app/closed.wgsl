// In place of `rooms.wgsl` for parts that many buildings share: there are never rooms behind them.
fn is_open(place: vec3<f32>, open: vec4<f32>) -> bool {
    return false;
}

// As in `rooms.wgsl`, but instead of the second comes the share of pixels that the copies fill while
// they take the place of a box from afar, see `far.wgsl`.
fn carried(in: MeshVertexIn) -> vec4<f32> {
    let lamp = floor(in.color.x * 0.5);
    return vec4<f32>(in.color.x - 2.0 * lamp, in.inst_color.y, lamp_state(i32(lamp), in.inst_color.z), in.color.w);
}

// The numbers of the colour ramps of the copy a corner belongs to, see `paint::part::Slot`: two in
// each of the places where buildings of their own have their section and storey.
fn colours(in: MeshVertexIn) -> vec4<f32> {
    let pairs = in.color.yz;
    let high = floor(pairs / 256.0);
    let low = pairs - 256.0 * high;
    return vec4<f32>(low.x, high.x, low.y, high.y);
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
