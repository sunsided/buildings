// Temporal anti-aliasing: every frame looks at slightly different places within its pixels, and the
// picture is the mean of the last frames. Distant railings and joints neither flicker nor crawl.

struct Steady {
    // From where something is in this picture to where it was in the last one, in clip space.
    motion: mat4x4<f32>,
    // The share of the new frame, and by how many standard deviations old colours may differ from what
    // is around a pixel now: where nothing moves, and from one pixel per frame on.
    rest: vec2<f32>,
    moving: vec2<f32>,
};

@group(0) @binding(0) var input_tex: texture_2d<f32>;
@group(0) @binding(1) var depth_tex: texture_2d<f32>;
@group(0) @binding(2) var history_tex: texture_2d<f32>;
@group(0) @binding(3) var smooth_sampler: sampler;
@group(0) @binding(4) var<uniform> steady: Steady;

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let corner = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(corner * 2.0 - 1.0, 0.0, 1.0);
}

// The mean of the last frames at a place in pixels. A cubic curve through 4 by 4 pixels: with only the
// nearest 2 by 2, everything would get a little softer with each frame while moving. The outermost
// corners hardly count.
fn kept(place: vec2<f32>) -> vec3<f32> {
    let middle = floor(place - 0.5) + 0.5;
    let f = place - middle;
    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    let w3 = f * f * (-0.5 + 0.5 * f);
    let w = w1 + w2;
    let size = vec2<f32>(textureDimensions(history_tex));
    let a = (middle - 1.0) / size;
    let b = (middle + w2 / w) / size;
    let c = (middle + 2.0) / size;

    let sum = vec4<f32>(old(b), 1.0) * w.x * w.y
        + vec4<f32>(old(vec2<f32>(a.x, b.y)), 1.0) * w0.x * w.y
        + vec4<f32>(old(vec2<f32>(c.x, b.y)), 1.0) * w3.x * w.y
        + vec4<f32>(old(vec2<f32>(b.x, a.y)), 1.0) * w.x * w0.y
        + vec4<f32>(old(vec2<f32>(b.x, c.y)), 1.0) * w.x * w3.y;
    return max(sum.rgb / sum.a, vec3<f32>(0.0));
}

// Between the pixels of the last mean.
fn old(uv: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(history_tex, smooth_sampler, uv, 0.0).rgb;
}

@fragment
fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let size = vec2<i32>(textureDimensions(input_tex));
    let at = vec2<i32>(pos.xy);
    let fresh = textureLoad(input_tex, at, 0).rgb;

    // The colours around, and how near the nearest thing there is: the edge of something moves
    // along with it, not with what is behind.
    var sum = vec3<f32>(0.0);
    var squares = vec3<f32>(0.0);
    var depth = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let there = clamp(at + vec2<i32>(x, y), vec2<i32>(0), size - 1);
            let c = sqrt(textureLoad(input_tex, there, 0).rgb);
            sum += c;
            squares += c * c;
            depth = max(depth, textureLoad(depth_tex, there, 0).x);
        }
    }
    let mean = sum / 9.0;
    let spread = sqrt(max(squares / 9.0 - mean * mean, vec3<f32>(0.0)));

    let here = pos.xy / vec2<f32>(size) * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0);
    let was = steady.motion * vec4<f32>(here, depth, 1.0);
    let before = was.xy / max(was.w, 1e-6) * vec2<f32>(0.5, -0.5) + 0.5;
    var color = fresh;
    if was.w > 0.0 && all(before > vec2<f32>(0.0)) && all(before < vec2<f32>(1.0)) {
        // What was hidden, or has changed since, has other colours than anything around it now.
        let then = sqrt(kept(before * vec2<f32>(size)));
        // A thin bright edge is not in every frame. As long as it stands still, the mean knows better.
        let moved = min(distance(before * vec2<f32>(size), pos.xy), 1.0);
        let trust = mix(steady.rest, steady.moving, moved);
        let most = spread * trust.y;
        let near = clamp(then, mean - most, mean + most);
        color = mix(near * near, fresh, trust.x);
    }
    return vec4<f32>(color, 1.0);
}

// Shows the mean, which is `input_tex` then.
@fragment
fn fs_show(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    return textureLoad(input_tex, vec2<i32>(pos.xy), 0);
}
