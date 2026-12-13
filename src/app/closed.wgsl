// In place of `rooms.wgsl` for parts that many buildings share: there are never rooms behind them.
fn is_open(place: vec3<f32>, open: vec4<f32>) -> bool {
    return false;
}
