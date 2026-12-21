// Painted building surfaces. `uv` is in texels, `data` the face's rectangle in the texture,
// `color` what `carried` makes of it, with the number of a `Pane` at the end, plus `ROOM_CODE` times
// that of the box of the room behind its glass, see `behind.wgsl`. What `params` are, and
// what a texel means, is up to `own.wgsl` or `kit.wgsl`.

@vertex
fn vs_main(in: MeshVertexIn) -> VsOut {
    var out = mesh_vertex(in);
    // Not a colour: keep it from being converted.
    out.color = carried(in);
    out.params = colours(in);
    out.clip = placed(out.world, out.normal);
    return out;
}

// Whether the texel `p` of `size` is glass or cloth, of the `Pane` with that number, rather than its
// frame. The numbers are those of `window::window` and the like.
fn is_pane(p: vec2<f32>, size: vec2<f32>, pane: i32) -> bool {
    if pane < 1 || pane == 7 {
        return pane == 7;
    }
    if pane == 6 {
        let half_width = floor(size.x * 0.5);
        let x = p.x - floor(p.x / half_width) * half_width;
        return p.y >= 22.0 && p.y < 28.0 && x >= 2.0 && x < half_width - 2.0;
    }
    if any(p < vec2<f32>(1.0)) || any(p >= size - 1.0) {
        return false;
    }
    if pane == 5 {
        return p.y >= 14.0;
    }
    let part = floor(size.x / select(2.0, 3.0, size.x >= 24.0));
    let i = floor(p.x / part);
    let x = p.x - i * part;
    let last = select(1.0, 2.0, size.x >= 24.0);
    let is_mullion = (x < 1.0 && i <= last) || (x >= part - 1.0 && i < last);
    let is_transom = i == f32(pane - 1) && p.y == size.y - 9.0;
    return !is_mullion && !is_transom;
}

// How much of the light behind a pane comes through a texel: there is little to see through glass, and
// cloth takes on the light.
fn passed(texel: vec4<f32>, color: vec3<f32>) -> vec3<f32> {
    if abs(texel.a - 0.5) < 0.1 {
        return vec3<f32>(0.42 + 0.55 * color.g);
    }
    return 0.08 + 0.95 * color;
}

// Light inside: daylight bounced around, a bit darker towards the floor, plus patches of sun or
// moonlight. `level` is how much of the former gets there.
fn room_light(world: vec3<f32>, n: vec3<f32>, level: f32) -> vec3<f32> {
    let bounced = 0.70 + 0.10 * n.y + 0.07 * abs(n.x);
    let facing = max(dot(n, scene.dir_direction.xyz), 0.0);
    var sun = 0.0;
    if facing > 0.0 {
        sun = facing * scene_dir_lit(world, n);
    }
    return vec3<f32>(1.0, 0.95, 0.86) * indoors_at(level) * bounced + scene.dir_color.rgb * sun;
}

// What the number of the box of a room adds to that of the `Pane` per step.
const ROOM_CODE: i32 = 8;

// How much of a texel of glass hides the room behind it: dark glass little, a reflection of the sky
// or net curtains more.
fn hiding(color: vec3<f32>) -> f32 {
    return 0.15 + 0.85 * smoothstep(0.06, 0.28, dot(color, vec3<f32>(0.2126, 0.7152, 0.0722)));
}

// The room with box `number` behind the face at the place `uv` on it, which starts at `corner`, seen
// through the middle of its texel, so that it moves in whole texels. Lit by what daylight gets in, and
// by the lamp in state `lamp`.
fn room_behind(number: i32, uv: vec2<f32>, corner: vec2<f32>, axes: mat2x3<f32>, in: VsOut) -> vec3<f32> {
    let room = room_box(number);
    let p = vec3<f32>((floor(uv) + 0.5 - corner) * room_byte(0), 0.0);
    let seen = room_seen(room, p, room_gaze(axes, normalize(in.normal), in.world));
    return seen.rgb * (vec3<f32>(0.34) * indoors() + lamp_light(in.color.z) * 1.3);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let dx = dpdx(in.uv);
    let dy = dpdy(in.uv);
    let axes = room_axes(in.uv, in.world);
    let reach = max(abs(dx) + abs(dy), vec2<f32>(0.0));
    // There are no mipmaps: average the texels a pixel covers, up to 5 x 5 of them.
    let taps = clamp(i32(ceil(max(reach.x, reach.y))), 1, 5);

    var sum = vec3<f32>(0.0);
    var covered = 0.0;
    var level = 0.0;
    var passing = vec3<f32>(0.0);
    let is_lit = abs(in.color.z) > 0.05;
    // The same at all corners, but not exactly once it has been interpolated.
    let area = round(in.data);
    let code = i32(in.color.w + 0.5);
    let pane = code % ROOM_CODE;
    // Glass in front of a room that is not on display shows the room as it would be, unless one looks
    // up at it so steeply that the glass as it is painted, lit or not, would do.
    let shown = room_shown_at(normalize(in.normal), in.world);
    let number = select(0, code / ROOM_CODE, in.color.x < 0.5 && pane > 0 && shown > 0.0 && !is_seen_into(in));
    var room = vec3<f32>(0.0);
    if number > 0 {
        room = room_behind(number, in.uv, area.xy, axes, in);
    }
    var through = 0.0;
    for (var i = 0; i < taps; i++) {
        for (var j = 0; j < taps; j++) {
            let off = (vec2<f32>(f32(i), f32(j)) + 0.5) / f32(taps) - 0.5;
            // Not `in.data`: a little less would be a texel of another face, perhaps a hole.
            let at = clamp(in.uv + dx * off.x + dy * off.y, area.xy, area.zw - 0.01);
            let texel = textureLoad(mesh_texture, vec2<i32>(at), 0);
            if !is_hole(texel, in) {
                let color = paint(texel, in);
                let is_glass = (is_lit || number > 0) && in.color.x < 0.5 && is_pane(floor(at) - area.xy, area.zw - area.xy, pane);
                var hides = 1.0;
                if number > 0 && is_glass && abs(texel.a - 0.5) < 0.1 {
                    hides = mix(1.0, hiding(color), shown);
                    through += 1.0 - hides;
                }
                sum += color * hides;
                covered += 1.0;
                level += reached(texel.a);
                if is_lit && is_glass {
                    passing += passed(texel, color) * hides;
                }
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
        light = room_light(in.world, n, level / covered) + lamp_light(in.color.z) * lamp_reach(n);
    } else {
        // Less sky from below, so ledges and balconies stand out.
        light = scene_light(in.world, n) - scene.ambient.rgb * (0.25 - 0.25 * n.y);
    }
    let lit = albedo * (light + lamp(in.world, n)) + (passing * lamp_light(in.color.z) + room * through) / covered;
    let fog = scene_fog_amount(in.world) * misty(in.color.x > 0.5);
    return vec4<f32>(mix(lit, scene.fog.rgb, fog), 1.0);
}
