// Painted building surfaces. `uv` is in texels, `data` the face's rectangle in the texture,
// `color` is (faces a room, section, storey). What `params` are, and what a texel means, is up to
// `own.wgsl` or `kit.wgsl`.

@vertex
fn vs_main(in: MeshVertexIn) -> VsOut {
    var out = mesh_vertex(in);
    // Not a colour: keep it from being converted.
    out.color = carried(in.color, in.inst_color);
    return out;
}

// Light inside: daylight bounced around, a bit darker towards the floor, plus patches of sun or
// moonlight.
fn room_light(world: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let bounced = 0.70 + 0.10 * n.y + 0.07 * abs(n.x);
    let facing = max(dot(n, scene.dir_direction.xyz), 0.0);
    var sun = 0.0;
    if facing > 0.0 {
        sun = facing * scene_dir_lit(world, n);
    }
    return vec3<f32>(1.0, 0.95, 0.86) * indoors() * bounced + scene.dir_color.rgb * sun;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let dx = dpdx(in.uv);
    let dy = dpdy(in.uv);
    let reach = max(abs(dx) + abs(dy), vec2<f32>(0.0));
    // There are no mipmaps: average the texels a pixel covers, up to 5 x 5 of them.
    let taps = clamp(i32(ceil(max(reach.x, reach.y))), 1, 5);

    var sum = vec3<f32>(0.0);
    var covered = 0.0;
    for (var i = 0; i < taps; i++) {
        for (var j = 0; j < taps; j++) {
            let off = (vec2<f32>(f32(i), f32(j)) + 0.5) / f32(taps) - 0.5;
            let at = clamp(in.uv + dx * off.x + dy * off.y, in.data.xy, in.data.zw - 0.01);
            let texel = textureLoad(mesh_texture, vec2<i32>(at), 0);
            if !is_hole(texel, in) {
                sum += paint(texel, in);
                covered += 1.0;
            }
        }
    }
    let threshold = pattern(in.clip.xy);
    if covered / f32(taps * taps) <= threshold || !is_there(in, threshold) {
        discard;
    }

    let albedo = sum / covered;
    let n = normalize(in.normal);
    var light: vec3<f32>;
    if in.color.x > 0.5 {
        light = room_light(in.world, n);
    } else {
        // Less sky from below, so ledges and balconies stand out.
        light = scene_light(in.world, n) - scene.ambient.rgb * (0.25 - 0.25 * n.y);
    }
    let lit = albedo * (light + lamp(in.world, n));
    let fog = scene_fog_amount(in.world) * misty(in.color.x > 0.5);
    return vec4<f32>(mix(lit, scene.fog.rgb, fog), 1.0);
}
