// Night, in both looks. By day every function here changes nothing.

// 1 at night, 0 by day: only at night does the sky give this little light.
fn night() -> f32 {
    return select(0.0, 1.0, scene.ambient.b < 0.15);
}

// What is left of the daylight in rooms: at night next to nothing, so that one needs a lamp.
fn indoors() -> vec3<f32> {
    return mix(vec3<f32>(1.0), vec3<f32>(0.011, 0.015, 0.025), night());
}

// The same at a place that the share `level` of the light at a window gets to, see `daylight.rs`. One always
// finds the way. At night it is the same everywhere.
fn indoors_at(level: f32) -> vec3<f32> {
    let bright = 0.16 + 1.15 * level / (level + 0.32);
    return indoors() * mix(bright, 1.0, night());
}

// How much of the fog there is in front of a surface that faces a room, if `inside`: at night its
// glow would light up the dark.
fn misty(inside: bool) -> f32 {
    return select(1.0, 1.0 - night(), inside);
}

// What is left of the colours of sky and clouds.
fn dusk() -> vec3<f32> {
    return mix(vec3<f32>(1.0), vec3<f32>(0.026, 0.038, 0.066), night());
}

fn star_hash(cell: vec3<f32>) -> vec3<f32> {
    var q = fract(cell * vec3<f32>(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yxz + 33.33);
    return fract((q.xxy + q.yzz) * q.zyx);
}

// The light of the stars in the direction `dir`, of which a pixel covers `px`. Milky air hides
// the faint ones.
fn stars(dir: vec3<f32>, px: f32) -> vec3<f32> {
    // Cells on the sides of a cube around the eye, at most one star in each.
    let count = 34.0;
    let a = abs(dir);
    var side = vec3<f32>(dir.xy / a.z, select(0.0, 1.0, dir.z > 0.0));
    if a.x >= a.y && a.x >= a.z {
        side = vec3<f32>(dir.yz / a.x, select(2.0, 3.0, dir.x > 0.0));
    } else if a.y >= a.z {
        side = vec3<f32>(dir.xz / a.y, 4.0);
    }
    let p = side.xy * count;
    let h = star_hash(vec3<f32>(floor(p) + 40.0, side.z * 7.0 + 1.0));
    let off = length(fract(p) - 0.2 - 0.6 * h.xy) / count;
    let size = max(px * 0.75, 0.0007);
    let faintest = mix(0.62, 0.90, smoothstep(0.0006, 0.0015, scene.fog.a));
    let power = clamp((h.z - faintest) / (1.0 - faintest), 0.0, 1.0);
    let tint = mix(vec3<f32>(1.0, 0.86, 0.70), vec3<f32>(0.74, 0.85, 1.0), h.x);
    return tint * (power * power * 0.9 + 0.06 * step(0.001, power)) * (1.0 - smoothstep(size * 0.6, size * 1.4, off));
}

// The moon and its glow in the direction `dir`, and in alpha how much it covers of what is behind
// it.
fn moon(dir: vec3<f32>, px: f32) -> vec4<f32> {
    // Larger than the real one, as one remembers it.
    let radius = 0.021;
    let toward = scene.dir_direction.xyz;
    let side = normalize(cross(toward, vec3<f32>(0.0, 1.0, 0.0)));
    let p = vec2<f32>(dot(dir, side), dot(dir, cross(side, toward))) / radius;
    let ahead = dot(dir, toward);
    if ahead < 0.0 {
        return vec4<f32>(0.0);
    }
    let edge = max(px / radius, 0.02);
    let disc = 1.0 - smoothstep(1.0 - edge, 1.0 + edge, length(p));
    // Its dark plains.
    let plains = max(max(
        1.0 - smoothstep(0.22, 0.42, length(p - vec2<f32>(-0.30, 0.35))),
        1.0 - smoothstep(0.16, 0.34, length(p - vec2<f32>(0.30, 0.38)))),
        1.0 - smoothstep(0.20, 0.48, length((p - vec2<f32>(-0.42, -0.12)) * vec2<f32>(1.0, 0.8))));
    let face = vec3<f32>(0.90, 0.88, 0.79) * (1.0 - 0.38 * plains);
    let near = max(ahead, 0.0);
    let glow = vec3<f32>(0.42, 0.52, 0.70) * (0.030 * pow(near, 40.0) + 0.11 * pow(near, 900.0));
    return vec4<f32>(mix(glow, face, disc), disc);
}
