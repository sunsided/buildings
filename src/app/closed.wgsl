// In place of `rooms.wgsl` for parts that many buildings share: there are never rooms behind them.
fn is_open(place: vec3<f32>, open: vec4<f32>) -> bool {
    return false;
}

// The section does not matter here: in its place comes the share of pixels that the copy fills while
// it takes the place of a box from afar, see `far.wgsl`.
fn carried(color: vec4<f32>, tint: vec4<f32>) -> vec4<f32> {
    return vec4<f32>(color.x, tint.y, color.zw);
}

// Whether the pixel with that `threshold` is one of them.
fn is_there(in: VsOut, threshold: f32) -> bool {
    return threshold < in.color.y;
}
