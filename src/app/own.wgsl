// Texels of a building with meshes of its own, for `surface.wgsl`: `params` are the open rooms.

fn is_hole(texel: vec4<f32>, in: VsOut) -> bool {
    return texel.a < 0.25 || (texel.a < 0.75 && is_open(in.color.xyz, in.params));
}

fn paint(texel: vec4<f32>, in: VsOut) -> vec3<f32> {
    return texel.rgb;
}
