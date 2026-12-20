// Texels of a building with meshes of its own, for `surface.wgsl`: `params` are the open rooms.

fn is_hole(texel: vec4<f32>, in: VsOut) -> bool {
    return texel.a < 0.25 || (texel.a < 0.75 && is_seen_into(in));
}

fn paint(texel: vec4<f32>, in: VsOut) -> vec3<f32> {
    return texel.rgb;
}

// How much of the daylight a solid texel gets, see `bake::DARK`.
fn reached(alpha: f32) -> f32 {
    let level = clamp((alpha * 255.0 - 192.0) / 63.0, 0.0, 1.0);
    return level * level;
}
