// Noise for the detailed look. Every function takes the footprint of a pixel and leaves out what
// is finer, so nothing flickers in the distance.

// Two random numbers for a cell. Repeats after 1024 cells, which keeps it exact.
fn hash_cell(cell: vec2<f32>) -> vec2<f32> {
    let p = cell - floor(cell / 1024.0) * 1024.0;
    var q = fract(p.xyx * vec3<f32>(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yzx + 33.33);
    return fract((q.xx + q.yz) * q.zy);
}

// How much of a detail of the given size survives a pixel covering `px`.
fn keep(px: f32, size: f32) -> f32 {
    return clamp(1.5 - 2.0 * px / size, 0.0, 1.0);
}

// Smooth noise around 0, within -1..1, and its slope.
fn bumps(p: vec2<f32>) -> vec3<f32> {
    let i = floor(p);
    let f = p - i;
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let du = 30.0 * f * f * (f * (f - 2.0) + 1.0);
    let a = hash_cell(i).x;
    let b = hash_cell(i + vec2<f32>(1.0, 0.0)).x;
    let c = hash_cell(i + vec2<f32>(0.0, 1.0)).x;
    let d = hash_cell(i + vec2<f32>(1.0, 1.0)).x;
    let k = a - b - c + d;
    let value = a + (b - a) * u.x + (c - a) * u.y + k * u.x * u.y;
    let slope = du * vec2<f32>(b - a + k * u.y, c - a + k * u.x);
    return vec3<f32>(value * 2.0 - 1.0, slope * 2.0);
}

// Layers of noise, each twice as fine and half as strong as the last. `px` in the units of `p`.
fn layers(p: vec2<f32>, px: f32, count: i32) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    var scale = 1.0;
    var weight = 0.5;
    // `counts.w` is 0. Compilers cannot know, and so do not unroll this loop everywhere, which
    // would take them many seconds.
    let end = count + i32(scene.counts.w);
    for (var i = 0; i < end; i++) {
        let k = keep(px * scale, 1.0);
        if k <= 0.0 { break; }
        let n = bumps(p * scale + f32(i) * 17.3);
        sum += weight * k * vec3<f32>(n.x, n.yz * scale);
        scale *= 2.03;
        weight *= 0.5;
    }
    return sum;
}

struct Pebble {
    // From its centre.
    off: vec2<f32>,
    // Distance from the centre, 0 to about 0.8.
    dist: f32,
    // Two random numbers of its own.
    id: vec2<f32>,
};

// The pebble of size 1 nearest to `p`.
fn pebble(p: vec2<f32>) -> Pebble {
    let i = floor(p);
    var best = Pebble(vec2<f32>(0.0), 9.0, vec2<f32>(0.0));
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let at = i + vec2<f32>(f32(x), f32(y));
            let h = hash_cell(at);
            let off = p - at - 0.15 - 0.7 * h;
            let d = length(off);
            if d < best.dist {
                best = Pebble(off, d, h);
            }
        }
    }
    return best;
}

// The share of a pixel between `low` and `high`.
fn band(x: f32, low: f32, high: f32, px: f32) -> f32 {
    return clamp((x - low) / px + 0.5, 0.0, 1.0) - clamp((x - high) / px + 0.5, 0.0, 1.0);
}

// The share of a pixel below `edge`.
fn below(x: f32, edge: f32, px: f32) -> f32 {
    return clamp((edge - x) / px + 0.5, 0.0, 1.0);
}

// How bright daylight seems: more so when the eye is used to the light indoors, `adapted` 1.
fn daylight(adapted: f32) -> f32 {
    return mix(1.0, 2.4, adapted);
}
