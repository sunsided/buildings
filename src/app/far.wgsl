// Houses far away: boxes with a picture on every side, see `mesh/far.rs`. `uv` is in texels, `data` the
// rectangle of the side in the texture. Of the instance's colour, `g` is the share of pixels that its
// parts already fill as one comes closer, `b` the number of the house, and `a` where the land has faded,
// in metres. The texture says in alpha which lamp is behind a window, 255 for none.

@vertex
fn vs_main(in: MeshVertexIn) -> VsOut {
    var out = mesh_vertex(in);
    // The corners have no tint, which would leave nothing of that of the house.
    out.color = in.inst_color;
    // Its parts cast their own shadows. While shadows are drawn, the camera is the sun.
    if in.inst_color.g > 0.0 && all(camera.view_proj[0] == scene.dir_shadow[0]) {
        out.clip = vec4<f32>(0.0);
    }
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let dx = dpdx(in.uv);
    let dy = dpdy(in.uv);
    let reach = max(abs(dx) + abs(dy), vec2<f32>(0.0));
    let taps = clamp(i32(ceil(max(reach.x, reach.y))), 1, 5);
    var sum = vec3<f32>(0.0);
    var passing = vec3<f32>(0.0);
    for (var i = 0; i < taps; i++) {
        for (var j = 0; j < taps; j++) {
            let off = (vec2<f32>(f32(i), f32(j)) + 0.5) / f32(taps) - 0.5;
            // A little less than the corner would be a texel of another side.
            let at = clamp(in.uv + dx * off.x + dy * off.y, in.data.xy + 0.01, in.data.zw - 0.01);
            let texel = textureLoad(mesh_texture, vec2<i32>(at), 0);
            sum += texel.rgb;
            if texel.a < 0.999 {
                passing += lamp_light(lamp_state(i32(texel.a * 255.0 + 0.5), in.color.b));
            }
        }
    }
    // Exactly the pixels that the parts leave out.
    if pattern(in.clip.xy) < in.color.g {
        discard;
    }
    let n = normalize(in.normal);
    // In front of bays and balconies: the wall of the box lies in the shadow of those of its parts.
    let light = scene_light(in.world + n * 2.0, n) - scene.ambient.rgb * (0.25 - 0.25 * n.y);
    let seen = scene_fog(in.world, (sum * light + passing * 0.5) / f32(taps * taps));
    // The land fades the same way.
    let away = distance(in.world, scene.eye_time.xyz);
    return vec4<f32>(mix(seen, scene.fog.rgb, smoothstep(in.color.a * 0.15, in.color.a, away)), 1.0);
}
