// The ground around a building: lawn, paths to the doors, a service road on the entrance side
// and the street on the other. `params`: half the building's length and depth, the length of a
// section, and where in it the door is. `color.a`: where the land has faded, in metres.
// `data.xy`: the place counted along and across the building from its middle, in metres; where
// `data.z` is 1 that from the corner of a city block instead, with `params` as `street_at` takes them.
// `color.gb`: from the world to the pattern of the ground.

fn hash(p: vec2<f32>) -> f32 {
    var q = vec2<u32>(vec2<i32>(p) + vec2<i32>(65536));
    q = q * vec2<u32>(1664525u, 1013904223u) + vec2<u32>(1013904223u, 1664525u);
    q.x += q.y * 1664525u;
    q.y += q.x * 1664525u;
    q = q ^ (q >> vec2<u32>(16u));
    q.x += q.y * 1664525u;
    return f32((q.x ^ (q.x >> 16u)) & 65535u) / 65536.0;
}

fn blobs(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    let low = mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), s.x);
    let high = mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), s.x);
    return mix(low, high, s.y);
}

// Four shades, picked by `level` from 0 (dark) to 1 (light).
fn shade(level: f32, a: vec3<f32>, b: vec3<f32>, c: vec3<f32>, d: vec3<f32>) -> vec3<f32> {
    if level < 0.3 { return a; }
    if level < 0.55 { return b; }
    if level < 0.82 { return c; }
    return d;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    // Texels of 1/8 m; single grains fade out where they would flicker.
    let place = in.world.xz + in.color.gb;
    let texel = floor(place * 8.0);
    let p = (texel + 0.5) / 8.0;
    let reach = max(fwidth(in.world.x), fwidth(in.world.z)) * 8.0;
    let grain = (hash(texel) - 0.5) * clamp(2.0 - reach, 0.0, 1.0);

    // The same place as the building sees it, which may be bent.
    let q = (floor(in.data.xy * 8.0) + 0.5) / 8.0;
    let off = vec2<f32>(abs(q.x) - in.params.x, abs(q.y) - in.params.y);
    let beyond = max(off.x, off.y);
    let door = abs(fract((q.x + in.params.x - in.params.w) / in.params.z + 0.5) - 0.5) * in.params.z;
    let yard = -q.y - in.params.y;
    let street = q.y - in.params.y;
    let along = off.x < 12.0;

    let patches = blobs(p * 0.22) * 0.6 + blobs(p * 0.9) * 0.4;
    var color = shade(patches + grain * 0.5,
        vec3<f32>(0.100, 0.150, 0.062), vec3<f32>(0.150, 0.205, 0.080),
        vec3<f32>(0.210, 0.255, 0.105), vec3<f32>(0.300, 0.300, 0.150));
    // Bare earth where people take short cuts.
    if patches < 0.27 + grain * 0.2 {
        color = vec3<f32>(0.235, 0.185, 0.125);
    }

    let worn = patches * 0.7 + 0.2 + grain * 0.45;
    let paving = shade(worn,
        vec3<f32>(0.205, 0.205, 0.200), vec3<f32>(0.265, 0.262, 0.250),
        vec3<f32>(0.320, 0.315, 0.295), vec3<f32>(0.390, 0.380, 0.350));
    let asphalt = shade(worn,
        vec3<f32>(0.070, 0.074, 0.085), vec3<f32>(0.092, 0.095, 0.105),
        vec3<f32>(0.120, 0.122, 0.128), vec3<f32>(0.160, 0.158, 0.155));
    if in.data.z > 0.5 {
        let road = street_at(q, in.params);
        if road.paved < 0.0 {
            color = paving;
            if any(fract(q) < vec2<f32>(0.125)) { color *= 0.8; }
        }
        if road.edge < 0.25 { color = paving * 1.15; }
        if road.edge < 0.0 {
            color = asphalt;
            if road.middle < 0.13 && road.crossing > 6.0 && fract(road.along / 6.0) < 0.5 {
                color = vec3<f32>(0.62, 0.62, 0.58);
            }
        }
        return seen(in, color);
    }

    let path = yard > 0.0 && yard < 7.0 && door < 1.2 && off.x < 0.0;
    if beyond < 0.9 || path {
        color = paving;
        let joints = fract(q * 1.0) < vec2<f32>(0.125);
        if any(joints) { color *= 0.8; }
    }
    if along && yard > 6.8 && yard < 12.0 {
        color = asphalt;
        if yard < 7.0 || yard > 11.8 { color = paving; }
    }
    if street > 10.0 && street < 12.5 { color = paving; }
    if street > 12.5 && street < 22.5 {
        color = asphalt;
        if street < 12.75 { color = paving * 1.15; }
        if abs(street - 17.5) < 0.07 && fract(q.x / 6.0) < 0.5 {
            color = vec3<f32>(0.62, 0.62, 0.58);
        }
    }

    return seen(in, color);
}

// Ground of a colour in the light that is there.
fn seen(in: VsOut, color: vec3<f32>) -> vec4<f32> {
    let up = vec3<f32>(0.0, 1.0, 0.0);
    let sun = scene.dir_color.rgb * max(scene.dir_direction.y, 0.0) * scene_dir_lit(in.world, up);
    let people = lamp(in.world, up) + street_light(in.world, in.world.xz + in.color.gb);
    let lit = color * (scene.ambient.rgb + sun + people);
    // Fade before the land ends.
    let away = distance(in.world, scene.eye_time.xyz);
    let faded = smoothstep(in.color.a * 0.15, in.color.a, away);
    return vec4<f32>(mix(scene_fog(in.world, lit), scene.fog.rgb, faded), 1.0);
}
