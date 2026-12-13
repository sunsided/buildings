// A 4 x 4 ordered pattern, 0..1, to thin out half-covered pixels.
fn pattern(p: vec2<f32>) -> f32 {
    let a = vec2<i32>(p) & vec2<i32>(3);
    let b = a >> vec2<u32>(1u);
    let c = a & vec2<i32>(1);
    let fine = (c.x * 2 + c.y * 3) & 3;
    let wide = (b.x * 2 + b.y * 3) & 3;
    return (f32(fine * 4 + wide) + 0.5) / 16.0;
}
