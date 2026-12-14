// Casting shadows. The shadow map and what the camera sees go through the same vertex shader.

// Whether this is the shadow map: then the camera is the sun or moon.
fn casts() -> bool {
    return all(camera.view_proj[0] == scene.dir_shadow[0]);
}

// Where a corner at `world` of a face with that normal goes. The toolkit pushes what casts shadows away
// from the light, by twice as much as the face slopes over a texel of the map. Under a low sun that is
// more than a slab is thick, and the wall right below it would be lit. Level faces need no push: what
// they shade is looked up one and a half texels off its surface, so they do not shade themselves.
// So they start nearer to the light by just as much.
fn placed(world: vec3<f32>, normal: vec3<f32>) -> vec4<f32> {
    let toward = scene.dir_direction.xyz;
    if !casts() || normal.y < 0.999 || toward.y < 0.1 {
        return camera.view_proj * vec4<f32>(world, 1.0);
    }
    let texel = scene.dir_shadow_params.y / 1.5;
    let push = 2.0 * texel * length(toward.xz) / toward.y;
    return camera.view_proj * vec4<f32>(world + toward * push, 1.0);
}
