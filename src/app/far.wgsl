// Houses far away: boxes with a picture on every side, see `mesh/far.rs`. `uv` is in texels, `data` the
// rectangle of the side in the texture, `color.a` where the land has faded, in metres.

@vertex
fn vs_main(in: MeshVertexIn) -> VsOut {
    var out = mesh_vertex(in);
    // The corners have no tint, which would leave nothing of that of the house.
    out.color = in.inst_color;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let dx = dpdx(in.uv);
    let dy = dpdy(in.uv);
    let reach = max(abs(dx) + abs(dy), vec2<f32>(0.0));
    let taps = clamp(i32(ceil(max(reach.x, reach.y))), 1, 5);
    var sum = vec3<f32>(0.0);
    for (var i = 0; i < taps; i++) {
        for (var j = 0; j < taps; j++) {
            let off = (vec2<f32>(f32(i), f32(j)) + 0.5) / f32(taps) - 0.5;
            let at = clamp(in.uv + dx * off.x + dy * off.y, in.data.xy, in.data.zw - 0.01);
            sum += textureLoad(mesh_texture, vec2<i32>(at), 0).rgb;
        }
    }
    let n = normalize(in.normal);
    let light = scene_light(in.world, n) - scene.ambient.rgb * (0.25 - 0.25 * n.y);
    let seen = scene_fog(in.world, sum / f32(taps * taps) * light);
    // The land fades the same way.
    let away = distance(in.world, scene.eye_time.xyz);
    return vec4<f32>(mix(seen, scene.fog.rgb, smoothstep(in.color.a * 0.15, in.color.a, away)), 1.0);
}
