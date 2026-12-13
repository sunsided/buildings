// The land of the detailed look: the same paths and streets, with grass, stones and cracks.

fn lawn(p: vec2<f32>, px: f32) -> vec3<f32> {
    let wide = layers(p * 0.16, px * 0.16, 4).x;
    let tufts = layers(p * 2.3 + 9.0, px * 2.3, 4);
    // Blades lean every way: thin noise along two directions.
    let a = bumps(vec2<f32>(p.x * 62.0 + p.y * 21.0, p.y * 17.0 - p.x * 6.0));
    let b = bumps(vec2<f32>(p.y * 58.0 - p.x * 19.0, p.x * 15.0 + p.y * 5.0));
    let blades = max(a.x, b.x) * keep(px, 0.05);
    var color = mix(vec3<f32>(0.070, 0.112, 0.030), vec3<f32>(0.190, 0.235, 0.075),
        clamp(0.45 + wide * 0.9 + tufts.x * 0.5, 0.0, 1.0));
    color *= 1.0 + blades * 0.55;
    // Dandelions and dry spots.
    let dry = smoothstep(0.12, 0.42, layers(p * 0.45 + 40.0, px * 0.45, 4).x + tufts.x * 0.12);
    color = mix(color, vec3<f32>(0.250, 0.215, 0.120) * (1.0 + blades * 0.35), dry * 0.55);
    let bare = smoothstep(0.20, 0.34, layers(p * 0.31 + 80.0, px * 0.31, 5).x - tufts.x * 0.15);
    let soil = vec3<f32>(0.175, 0.130, 0.085) * (1.0 + 0.6 * layers(p * 9.0, px * 9.0, 4).x);
    let f = pebble(p * 7.0);
    let bloom = below(f.dist, 0.10, px * 7.0) * step(0.86, f.id.x) * keep(px, 0.08);
    color = mix(color, vec3<f32>(0.78, 0.60, 0.05), bloom * (1.0 - dry));
    return mix(color, soil, bare);
}

// Asphalt: stones in tar, patches, and cracks.
fn asphalt_fine(p: vec2<f32>, px: f32) -> vec3<f32> {
    let stone = pebble(p * 70.0);
    let k = keep(px, 0.02);
    let wear = layers(p * 0.5, px * 0.5, 5).x;
    var color = vec3<f32>(0.105, 0.107, 0.112) * (1.0 + wear * 0.5);
    color *= 1.0 + k * (0.75 * (stone.id.x - 0.45) - 0.35 * smoothstep(0.35, 0.6, stone.dist));
    let line = abs(layers(p * 0.42 + 13.0, px * 0.42, 5).x);
    let crack = (1.0 - smoothstep(0.0, 0.006 + px * 0.4, line)) * keep(px, 0.12);
    return color * (1.0 - 0.65 * crack * step(0.0, wear));
}

// Square concrete slabs with joints.
fn slabs(p: vec2<f32>, size: f32, px: f32) -> vec3<f32> {
    let q = p / size;
    let id = hash_cell(floor(q));
    let f = fract(q);
    let edge = min(min(f.x, 1.0 - f.x), min(f.y, 1.0 - f.y)) * size;
    let joint = below(edge, 0.008, px);
    let dirt = layers(p * 1.7, px * 1.7, 5).x;
    let grit = layers(p * 55.0, px * 55.0, 2).x;
    var color = vec3<f32>(0.300, 0.295, 0.275) * (0.86 + 0.26 * id.x + dirt * 0.45 + grit * 0.3);
    let moss = smoothstep(0.02, 0.0, edge) * smoothstep(0.0, 0.35, dirt + 0.1);
    color = mix(color, vec3<f32>(0.10, 0.13, 0.05), moss * 0.7);
    return mix(color, vec3<f32>(0.075, 0.072, 0.060), joint * 0.85);
}

// A block of the city between its roads.
fn street_fine(q: vec2<f32>, p: vec2<f32>, px: f32, lanes: vec4<f32>) -> vec3<f32> {
    let road = street_at(q, lanes);
    let rough = layers(p * 1.1, px * 1.1, 4).x;
    if road.edge < -px {
        let dash = below(road.middle, 0.06, px) * step(fract(road.along / 6.0), 0.5) * step(6.0, road.crossing);
        let worn = smoothstep(-0.5, 0.1, layers(p * 6.0, px * 6.0, 3).x + 0.12);
        return mix(asphalt_fine(p, px), vec3<f32>(0.60, 0.60, 0.56), dash * worn * 0.85);
    }
    var color = vec3<f32>(0.0);
    let paved = below(road.paved, rough * 0.06, px);
    if paved < 1.0 { color = lawn(p, px); }
    if paved > 0.0 { color = mix(color, slabs(q, 0.5, px), paved); }
    let joint = below(min(fract(road.along), 1.0 - fract(road.along)), 0.006, px);
    let stone = vec3<f32>(0.42, 0.415, 0.39) * (1.0 - 0.5 * joint) * (1.0 + rough * 0.4);
    return mix(color, stone, below(road.edge, 0.15, px));
}

// `params`, `color.gb` and `color.a` are those of `ground.wgsl`, `color.r` how used to the light indoors the eye
// is.
@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    // The footprint of a pixel, in metres.
    let px = 0.5 * (length(dpdx(in.world.xz)) + length(dpdy(in.world.xz)));
    let p = in.world.xz + in.color.gb;
    let rough = layers(p * 1.1, px * 1.1, 4).x;
    // The same place as the building sees it, which may be bent.
    let q = in.data.xy;
    let off = vec2<f32>(abs(q.x) - in.params.x, abs(q.y) - in.params.y);
    let beyond = max(off.x, off.y);
    let door = abs(fract((q.x + in.params.x - in.params.w) / in.params.z + 0.5) - 0.5) * in.params.z;
    let yard = -q.y - in.params.y;
    let street = q.y - in.params.y;
    let along = off.x < 12.0;
    // Grass grows over the edges.
    let fringe = rough * 0.06;

    let path = yard > 0.0 && yard < 7.0 && off.x < 0.0;
    var paved = below(beyond, 0.9 + fringe, px);
    if path { paved = max(paved, below(door, 1.2 + fringe, px)); }
    if along && yard > 6.8 && yard < 12.0 { paved = 1.0; }
    if street > 10.0 && street < 12.75 { paved = max(paved, below(10.06 - fringe, street, px)); }
    let lane = along && yard > 7.0 && yard < 11.8;
    let road = street > 12.75 && street < 22.5;
    var color = vec3<f32>(0.0);
    if lane || road {
        color = asphalt_fine(p, px);
    } else {
        if paved < 1.0 { color = lawn(p, px); }
        if paved > 0.0 { color = mix(color, slabs(q, 0.5, px), paved); }
    }
    // Kerb stones, a metre long each.
    let kerb = max(
        select(0.0, max(band(yard, 6.85, 7.0, px), band(yard, 11.8, 11.95, px)), along),
        band(street, 12.6, 12.75, px));
    let stone = 1.0 - 0.5 * below(abs(fract(q.x) - 0.5) * -1.0 + 0.5, 0.006, px);
    color = mix(color, vec3<f32>(0.42, 0.415, 0.39) * stone * (1.0 + rough * 0.4), kerb);
    let dash = band(street, 17.44, 17.56, px) * step(fract(q.x / 6.0), 0.5);
    let worn = smoothstep(-0.5, 0.1, layers(p * 6.0, px * 6.0, 3).x + 0.12);
    color = mix(color, vec3<f32>(0.60, 0.60, 0.56), dash * worn * 0.85);

    if in.data.z > 0.5 { color = street_fine(q, p, px, in.params); }

    // Near the walls less sky is left.
    let near = 1.0 - 0.45 * exp(-max(beyond, 0.0) * 0.9) * (1.0 - in.data.z);
    let n = vec3<f32>(0.0, 1.0, 0.0);
    let sun = scene.dir_color.rgb * max(scene.dir_direction.y, 0.0) * scene_dir_lit(in.world, n);
    let lit = color * (scene.ambient.rgb * near + sun + lamp(in.world, n) + street_light(in.world, p));
    let away = distance(in.world, scene.eye_time.xyz);
    let faded = smoothstep(in.color.a * 0.15, in.color.a, away);
    let seen = mix(scene_fog(in.world, lit), scene.fog.rgb, faded);
    return vec4<f32>(seen * daylight(in.color.r), 1.0);
}
