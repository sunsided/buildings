// Aerials once more, never thinner than half a pixel of the picture: `data.xyz` is the middle of a
// vertex's box in the mesh, `params.x` how wide a pixel of the picture is a metre away. Where the
// aerial itself is wide enough, and while shadows are drawn, nothing is left of them.

@vertex
fn vs_main(in: MeshVertexIn) -> VsOut {
    let middle = in.data.xyz;
    let half = in.pos - middle;
    let away = distance(scene.eye_time.xyz, (mesh_model(in) * vec4<f32>(middle, 1.0)).xyz);
    // Half a pixel: a whole one mostly lies across two of them, which makes aerials too heavy.
    let least = 0.25 * in.params.x * away;
    var widened = in;
    // A centimetre more on every side keeps them in front of the aerial they cover.
    widened.pos = middle + sign(half) * (max(abs(half), vec3<f32>(least)) + 0.01);
    var out = mesh_vertex(widened);
    let thinnest = min(abs(half.x), min(abs(half.y), abs(half.z)));
    if thinnest >= least || mesh_shadow_texel() > 0.0 {
        out.clip = vec4<f32>(0.0);
    }
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    // The middle of the ramp of painted metal, as sRGB 0x66707a.
    let metal = vec3<f32>(0.133, 0.162, 0.195);
    let color = metal * scene_light(in.world, normalize(in.normal));
    return vec4<f32>(scene_fog(in.world, color), 1.0);
}
