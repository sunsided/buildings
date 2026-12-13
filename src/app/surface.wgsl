// Painted building surfaces. `uv` is in texels, `data` the face's rectangle in the texture,
// `color` is (faces a room, section, storey), `params` the open rooms: first and last section,
// first and last storey.

@vertex
fn vs_main(in: MeshVertexIn) -> VsOut {
    var out = mesh_vertex(in);
    // Not a colour: keep it from being converted.
    out.color = in.color;
    return out;
}

// Whether the rooms behind this pane are on display.
fn is_open(place: vec3<f32>, open: vec4<f32>) -> bool {
    let section = place.y > open.x - 0.5 && place.y < open.y + 0.5;
    let storey = place.z > open.z - 0.5 && place.z < open.w + 0.5;
    return section && (storey || place.z < -0.5);
}

// Light inside: daylight bounced around, a bit darker towards the floor, plus sun patches.
fn room_light(world: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let bounced = 0.70 + 0.10 * n.y + 0.07 * abs(n.x);
    let facing = max(dot(n, scene.dir_direction.xyz), 0.0);
    var sun = 0.0;
    if facing > 0.0 {
        sun = facing * scene_dir_lit(world, n);
    }
    return vec3<f32>(1.0, 0.95, 0.86) * bounced + scene.dir_color.rgb * sun;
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

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let dx = dpdx(in.uv);
    let dy = dpdy(in.uv);
    let reach = max(abs(dx) + abs(dy), vec2<f32>(0.0));
    // There are no mipmaps: average the texels a pixel covers, up to 5 x 5 of them.
    let taps = clamp(i32(ceil(max(reach.x, reach.y))), 1, 5);
    let open = is_open(in.color.xyz, in.params);

    var sum = vec3<f32>(0.0);
    var covered = 0.0;
    for (var i = 0; i < taps; i++) {
        for (var j = 0; j < taps; j++) {
            let off = (vec2<f32>(f32(i), f32(j)) + 0.5) / f32(taps) - 0.5;
            let at = clamp(in.uv + dx * off.x + dy * off.y, in.data.xy, in.data.zw - 0.01);
            let texel = textureLoad(mesh_texture, vec2<i32>(at), 0);
            let glass = texel.a < 0.75;
            let hole = texel.a < 0.25 || (glass && open);
            if !hole {
                sum += texel.rgb;
                covered += 1.0;
            }
        }
    }
    if covered / f32(taps * taps) <= pattern(in.clip.xy) {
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
    return vec4<f32>(scene_fog(in.world, albedo * light), 1.0);
}
