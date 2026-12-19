// Houses far away: boxes with a picture on every side, see `mesh/far.rs`. `uv` is in texels, `data` the
// rectangle of the side in the texture. Of the instance's colour, `g` is the share of pixels that its
// parts already fill as one comes closer, `b` the number of the house, and `a` where the land has faded,
// in metres. The texture says in alpha which lamp is behind a window, 255 for none. Beside it, `params.z`
// texels further on, a copy says in alpha what is behind it, see `behind::far_texel`; `params.x` is
// how far the foot of the box is above the lowest storey, `params.y` how high a storey is, both in
// units. Texels are `FAR_TEXEL` units.

const FAR_TEXEL: f32 = 8.0;
// How much wider a room is than its window on each side, in texels.
const FAR_MARGIN: f32 = 1.5;

// Whether there is a window at `x` in the row `y`.
fn is_window(x: i32, y: i32) -> bool {
    return textureLoad(mesh_texture, vec2<i32>(x, y), 0).a < 0.999;
}

// The room behind the window at `uv`, seen through the middle of its texel. Its box is as wide as the
// window and a bit, as high as the storey and as deep as the picture beside says. Lit by what
// daylight gets in and by the lamp in state `lamp`. In alpha, whether there is one.
fn far_room(in: VsOut, axes: mat2x3<f32>, lamp: f32) -> vec4<f32> {
    let cell = vec2<i32>(floor(in.uv));
    let beside = i32(in.params.z + 0.5);
    let byte = i32(textureLoad(mesh_texture, cell + vec2<i32>(beside, 0), 0).a * 255.0 + 0.5);
    if beside == 0 || byte == 0 {
        return vec4<f32>(0.0);
    }
    var left = cell.x;
    var right = cell.x;
    let low = i32(in.data.x);
    let high = i32(in.data.z) - 1;
    for (var i = 0; i < 6; i++) {
        if left > low && is_window(left - 1, cell.y) { left -= 1; }
        if right < high && is_window(right + 1, cell.y) { right += 1; }
    }
    let p = floor(in.uv) + 0.5;
    let up = (p.y - in.data.y) * FAR_TEXEL + in.params.x;
    let floor_at = p.y - (up - floor(up / in.params.y) * in.params.y) / FAR_TEXEL;
    var room: RoomBox;
    room.low = vec3<f32>(f32(left) - FAR_MARGIN, floor_at, 0.0);
    room.high = vec3<f32>(f32(right + 1) + FAR_MARGIN, floor_at + in.params.y / FAR_TEXEL, f32(byte >> 3u) * FAR_DEPTH / FAR_TEXEL);
    room.variant = byte & 7;
    let seen = room_seen(room, vec3<f32>(p, 0.0), room_gaze(axes, normalize(in.normal), in.world));
    return vec4<f32>(seen.rgb * (vec3<f32>(0.34) * indoors() + lamp_light(lamp) * 1.3), 1.0);
}

@vertex
fn vs_main(in: MeshVertexIn) -> VsOut {
    var out = mesh_vertex(in);
    // The corners have no tint, which would leave nothing of that of the house.
    out.color = in.inst_color;
    // What the corners say about the rooms behind windows, as they are.
    out.params = in.color;
    // Its parts cast their own shadows. While shadows are drawn, the camera is the sun.
    if in.inst_color.g > 0.0 && mesh_shadow_texel() > 0.0 {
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
    let axes = room_axes(in.uv, in.world);
    var room = vec4<f32>(0.0);
    let middle = textureLoad(mesh_texture, vec2<i32>(in.uv), 0).a;
    if middle < 0.999 {
        room = far_room(in, axes, lamp_state(i32(middle * 255.0 + 0.5), in.color.b));
    }
    var sum = vec3<f32>(0.0);
    var passing = vec3<f32>(0.0);
    var through = 0.0;
    for (var i = 0; i < taps; i++) {
        for (var j = 0; j < taps; j++) {
            let off = (vec2<f32>(f32(i), f32(j)) + 0.5) / f32(taps) - 0.5;
            // A little less than the corner would be a texel of another side.
            let at = clamp(in.uv + dx * off.x + dy * off.y, in.data.xy + 0.01, in.data.zw - 0.01);
            let texel = textureLoad(mesh_texture, vec2<i32>(at), 0);
            if texel.a < 0.999 {
                // The window, with a frame and perhaps curtains, hides a part of the room.
                let hides = mix(1.0, 0.3 + 0.7 * smoothstep(0.06, 0.32, dot(texel.rgb, vec3<f32>(0.2126, 0.7152, 0.0722))), room.a);
                through += 1.0 - hides;
                sum += texel.rgb * hides;
                passing += lamp_light(lamp_state(i32(texel.a * 255.0 + 0.5), in.color.b)) * hides;
            } else {
                sum += texel.rgb;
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
    let seen = scene_fog(in.world, (sum * light + passing * 0.5 + room.rgb * through) / f32(taps * taps));
    // The land fades the same way.
    let away = distance(in.world, scene.eye_time.xyz);
    return vec4<f32>(mix(seen, scene.fog.rgb, smoothstep(in.color.a * 0.15, in.color.a, away)), 1.0);
}
