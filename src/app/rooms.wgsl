// Whether the rooms behind a pane are on display. `place` is (faces a room, section, storey),
// the storey being -1 for the stairwell, which goes with every storey; `open` is the first and
// last section, and the first and last storey, on display.
fn is_open(place: vec3<f32>, open: vec4<f32>) -> bool {
    let section = place.y > open.x - 0.5 && place.y < open.y + 0.5;
    let storey = place.z > open.z - 0.5 && place.z < open.w + 0.5;
    return section && (storey || place.z < -0.5);
}

// A 4 x 4 ordered pattern, 0..1, to thin out half-covered pixels.
fn pattern(p: vec2<f32>) -> f32 {
    let a = vec2<i32>(p) & vec2<i32>(3);
    let b = a >> vec2<u32>(1u);
    let c = a & vec2<i32>(1);
    let fine = (c.x * 2 + c.y * 3) & 3;
    let wide = (b.x * 2 + b.y * 3) & 3;
    return (f32(fine * 4 + wide) + 0.5) / 16.0;
}
