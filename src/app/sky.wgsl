// The sky: bands from haze to blue, with flat clouds drifting by; at night the moon and stars.
// `params.y`: how many pixels of the canvas one of the picture takes each way.

fn hash(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(0.1031, 0.1030) + vec2<f32>(0.71, 0.113));
    let d = dot(q, q.yx + 33.33);
    return fract((q.x + d) * (q.y + d) * 41.7);
}

fn blobs(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    let low = mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), s.x);
    let high = mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), s.x);
    return mix(low, high, s.y);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let dir = normalize(in.world - scene.eye_time.xyz);
    let haze = scene.fog.rgb;
    let up = clamp(dir.y, 0.0, 1.0);
    let left = dusk();
    // Stars fill a pixel of the picture, however many are drawn for it: they would fade otherwise.
    let px = length(fwidth(dir)) * in.params.y * 0.6;
    var color = mix(haze, vec3<f32>(0.165, 0.335, 0.560) * left, pow(up, 0.55));
    if night() > 0.5 {
        let disc = moon(dir, px);
        color = mix(color + stars(dir, px) * smoothstep(0.03, 0.30, up), vec3<f32>(0.0), disc.a) + disc.rgb;
    }

    if dir.y > 0.02 {
        // A flat layer overhead, denser near the horizon.
        let p = dir.xz / (dir.y + 0.12) * 1.6 + vec2<f32>(scene.eye_time.w * 0.004, 0.0);
        let puff = blobs(p) * 0.5 + blobs(p * 2.1 + 5.0) * 0.28 + blobs(p * 4.3) * 0.14
            + blobs(p * 9.0) * 0.08;
        let cover = smoothstep(0.02, 0.22, dir.y);
        if puff > 0.60 {
            color = mix(haze, vec3<f32>(0.88, 0.88, 0.85) * left, cover);
        } else if puff > 0.53 {
            color = mix(haze, vec3<f32>(0.64, 0.70, 0.74) * left, cover);
        } else if puff > 0.49 {
            color = mix(color, vec3<f32>(0.64, 0.70, 0.74) * left, 0.45 * cover);
        }
    }
    return vec4<f32>(color, 1.0);
}
