// Ambient occlusion: corners, the foot of walls and the inside of loggias see less of the sky, so the
// light that comes from all around reaches them less. Worked out from the depth of the canvas, once per
// pixel of the picture, then laid over the canvas.

struct Occlusion {
    // From clip space to the world, and back.
    to_world: mat4x4<f32>,
    to_clip: mat4x4<f32>,
    // xy: the size of the shade, a texel per pixel of the picture; zw: that of the canvas.
    sizes: vec4<f32>,
    // x: how many pixels of the picture high something one metre high is, a metre before the eye;
    // y: the number of shades in the painted finish, 0 for smooth; z: turns the taps from frame to frame.
    lens: vec4<f32>,
};

@group(0) @binding(0) var depth_tex: texture_2d<f32>;
@group(0) @binding(1) var<uniform> occlusion: Occlusion;
@group(0) @binding(2) var shade_tex: texture_2d<f32>;

// How far around a place things count, in metres.
const REACH: f32 = 1.5;
// How many places around are looked at.
const TAPS: i32 = 8;
// How often they go round the place.
const TURNS: f32 = 3.0;
// How dark a place in a corner gets, of the light from all around.
const STRENGTH: f32 = 3.0;
// So little of the sky hidden that it is only the inexactness of depth, and ignored.
const FAINT: f32 = 0.015;
// Below this cosine, something is beside the surface rather than above it: depth is not exact.
const BIAS: f32 = 0.1;
// The most pixels of the picture the taps may spread over, as a share of its height, so that a wall
// right before the eye costs no more than one further away.
const WIDEST: f32 = 0.12;

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let corner = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(corner * 2.0 - 1.0, 0.0, 1.0);
}

// The place seen at `texel` of the shade, and its depth: 0 for the sky.
fn place(texel: vec2<f32>) -> vec4<f32> {
    let canvas = occlusion.sizes.zw;
    let pixel = clamp(floor(texel * canvas / occlusion.sizes.xy), vec2<f32>(0.0), canvas - 1.0);
    let depth = textureLoad(depth_tex, vec2<i32>(pixel), 0).x;
    let uv = (pixel + 0.5) / canvas;
    // The sky lies at infinity: there it is only very far.
    let clip = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, max(depth, 1e-7), 1.0);
    let world = occlusion.to_world * clip;
    return vec4<f32>(world.xyz / world.w, depth);
}

// Of the two steps to the neighbours on either side, the shorter: the other may lead off an edge.
fn shorter(at: vec3<f32>, before: vec3<f32>, after: vec3<f32>) -> vec3<f32> {
    let back = at - before;
    let ahead = after - at;
    return select(ahead, back, dot(back, back) < dot(ahead, ahead));
}

// The same dither as that of the coarse picture, from 0 to 1.
fn ordered(p: vec2<i32>) -> f32 {
    let m = array<f32, 16>(0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0);
    let q = p & vec2<i32>(3);
    return (m[q.y * 4 + q.x] + 0.5) / 16.0;
}

// Noise without a pattern the eye picks up, from 0 to 1.
fn scattered(p: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(p, vec2<f32>(0.06711056, 0.00583715))));
}

// The share of the light at `world`, facing `n`, that comes from all around rather than from the sun.
fn from_around(world: vec3<f32>, n: vec3<f32>) -> f32 {
    let weights = vec3<f32>(0.2126, 0.7152, 0.0722);
    let around = dot(scene.ambient.rgb, weights);
    let facing = max(dot(n, scene.dir_direction.xyz), 0.0);
    let sun = dot(scene.dir_color.rgb, weights) * facing * scene_dir_lit(world, n);
    return around / max(around + sun, 1e-4);
}

// How much light from all around reaches the place at a pixel of the picture: 1 for all of it.
@fragment
fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let texel = pos.xy;
    let here = place(texel);
    if here.w <= 0.0 {
        return vec4<f32>(1.0);
    }

    let at = here.xyz;
    let across = shorter(at, place(texel - vec2<f32>(1.0, 0.0)).xyz, place(texel + vec2<f32>(1.0, 0.0)).xyz);
    let down = shorter(at, place(texel - vec2<f32>(0.0, 1.0)).xyz, place(texel + vec2<f32>(0.0, 1.0)).xyz);
    var n = normalize(cross(across, down));
    let eye = scene.eye_time.xyz;
    n = select(n, -n, dot(n, eye - at) < 0.0);

    let away = (occlusion.to_clip * vec4<f32>(at, 1.0)).w;
    let wide = REACH * occlusion.lens.x / away;
    if wide < 1.0 {
        return vec4<f32>(1.0);
    }
    let reach = min(wide, occlusion.sizes.y * WIDEST);

    // The painted finish keeps an ordered pattern on the screen; the detailed one changes it each frame,
    // and the mean of the frames is smooth.
    let painted = occlusion.lens.y > 0.0;
    let noise = select(scattered(texel + occlusion.lens.z * 5.588238), ordered(vec2<i32>(texel)), painted);
    let turn = noise * 6.2831853;
    var hidden = 0.0;
    for (var i = 0; i < TAPS; i++) {
        let along = (f32(i) + 0.5) / f32(TAPS);
        let angle = along * TURNS * 6.2831853 + turn;
        let there = place(texel + vec2<f32>(cos(angle), sin(angle)) * along * reach).xyz;
        let v = there - at;
        let length2 = dot(v, v);
        let near = max(1.0 - length2 / (REACH * REACH), 0.0);
        hidden += max(dot(v, n) * inverseSqrt(max(length2, 1e-6)) - BIAS, 0.0) * near;
    }
    let open = clamp(1.0 - STRENGTH * (hidden / f32(TAPS) - FAINT), 0.0, 1.0);

    // Only the light from all around is held back, and the fog in front of a place is not.
    var seen = 1.0 - (1.0 - open) * from_around(at, n);
    seen = mix(seen, 1.0, scene_fog_amount(at));
    if painted {
        // A few shades, with the same pattern in between as the colours of the picture.
        let steps = occlusion.lens.y;
        seen = min(floor(seen * steps + ordered(vec2<i32>(texel))) / steps, 1.0);
    }
    return vec4<f32>(seen);
}

// Lays the shade over the canvas: each of its texels over the pixels of the canvas of one pixel of the
// picture. The blend multiplies.
@fragment
fn fs_apply(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let texel = floor(pos.xy * occlusion.sizes.xy / occlusion.sizes.zw);
    let shade = textureLoad(shade_tex, vec2<i32>(texel), 0).x;
    return vec4<f32>(vec3<f32>(shade), 1.0);
}
