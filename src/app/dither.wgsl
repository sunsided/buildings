// Puts the large pixels of the coarse picture together, and leaves few shades per channel, with an
// ordered pattern in between, as on an old display.

// x: the number of shades, y: how many pixels of the canvas a large one takes each way.
@group(1) @binding(0) var<uniform> params: vec4<f32>;

// How much a large pixel stands out from those next to it, so that window bars stay as dark as with a
// single look per pixel.
const CRISP: f32 = 0.6;
// How much darker than the darkest of them it may get, and how much lighter than the lightest, as a share
// of what lies between these. With more of the second, houses have a bright seam against the sky.
const ROOM = vec2<f32>(0.25, 0.1);
// By how much of a shade the last one may be off before it changes. A mean of frames is never quite at
// rest, and single pixels would go back and forth between two shades.
const HOLD: f32 = 0.3;

// The mean of what is in a large pixel, as lightness rather than energy.
fn large(pixel: vec2<f32>) -> vec3<f32> {
    // Between the first two pixels, and in the middle of a third one if there is any.
    let a = (pixel * params.y + 1.0) / post.size;
    let b = ((pixel + 1.0) * params.y - 0.5) / post.size;
    let rest = 1.0 - 2.0 / params.y;
    let upper = mix(canvas(a), canvas(vec2<f32>(b.x, a.y)), rest);
    let lower = mix(canvas(vec2<f32>(a.x, b.y)), canvas(b), rest);
    return pow(mix(upper, lower, rest), vec3<f32>(1.0 / 2.2));
}

// Between the pixels of the canvas.
fn canvas(uv: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(input_tex, linear_sampler, uv, 0.0).rgb;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let pixel = floor(in.pos.xy / params.y);
    var color: vec3<f32>;
    if params.y < 2.0 {
        color = pow(textureLoad(input_tex, vec2<i32>(pixel), 0).rgb, vec3<f32>(1.0 / 2.2));
    } else {
        color = large(pixel);
        let left = large(pixel - vec2<f32>(1.0, 0.0));
        let right = large(pixel + vec2<f32>(1.0, 0.0));
        let above = large(pixel - vec2<f32>(0.0, 1.0));
        let below = large(pixel + vec2<f32>(0.0, 1.0));
        let low = min(color, min(min(left, right), min(above, below)));
        let high = max(color, max(max(left, right), max(above, below)));
        color += (color - (left + right + above + below) * 0.25) * CRISP;
        let room = high - low;
        color = clamp(color, max(low - room * ROOM.x, vec3<f32>(0.0)), high + room * ROOM.y);
    }

    // Steps of equal lightness, not of equal energy.
    let exact = color * params.x + bayer4(vec2<i32>(pixel));
    var steps = floor(exact);
    if params.y > 1.0 {
        let shown = textureLoad(history_tex, vec2<i32>(in.pos.xy), 0).rgb;
        let last = round(pow(shown, vec3<f32>(1.0 / 2.2)) * params.x);
        let is_close = abs(exact - last - 0.5) < vec3<f32>(0.5 + HOLD);
        steps = select(steps, last, is_close);
    }
    return vec4<f32>(pow(steps / params.x, vec3<f32>(2.2)), 1.0);
}
