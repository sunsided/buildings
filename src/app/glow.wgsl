// The light of street lanterns on the ground. In the city it comes from the picture of the block, see
// `glow.rs`; a building that stands alone has none, and few enough lanterns for the lights of the scene.
// `place` is where that is in the pattern of the ground, in which blocks are 250 m long.
fn street_light(world: vec3<f32>, place: vec2<f32>) -> vec3<f32> {
    if scene.ambient.b >= 0.15 { return vec3<f32>(0.0); }
    if textureDimensions(mesh_texture).x < 252u { return lanterns(world, vec3<f32>(0.0, 1.0, 0.0)); }

    let at = place - floor(place / 250.0) * 250.0 + 0.5;
    let texel = vec2<i32>(floor(at));
    let share = at - floor(at);
    let low = mix(root(texel), root(texel + vec2<i32>(1, 0)), share.x);
    let high = mix(root(texel + vec2<i32>(0, 1)), root(texel + vec2<i32>(1, 1)), share.x);
    let light = mix(low, high, share.y);
    return vec3<f32>(1.0, 0.456, 0.112) * 2.0 * light * light;
}

// The root of the light of a texel.
fn root(texel: vec2<i32>) -> f32 {
    return textureLoad(mesh_texture, texel, 0).a;
}
