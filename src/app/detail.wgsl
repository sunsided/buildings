// Building surfaces of the detailed look, computed per pixel: what `detail_solid.wgsl` and
// `detail_open.wgsl` share, each of which draws a part of the patterns. The texture starts with a record
// per face: what it is, its colours and numbers (see `paint::finish`). The rest of it holds how
// open to the sky each place is, and how much daylight gets there in rooms. `uv` is the place in that
// map, `data` the place in the pattern and the pattern's size in metres, `color` what `carried` makes of
// it, with the number of the record at the end. The vertex shaders add to the first of `color` half of
// how used to the light indoors the eye is.

// What to draw, and from where it is seen.
struct Spot {
    // Place in the pattern, and the pattern's size, in metres.
    p: vec2<f32>,
    size: vec2<f32>,
    // Footprint of a pixel, in metres.
    px: f32,
    // Direction to the eye: along the pattern's axes, then away from the surface.
    eye: vec3<f32>,
    dark: vec3<f32>,
    medium: vec3<f32>,
    light: vec3<f32>,
    first: vec3<f32>,
    second: vec3<f32>,
    // Two numbers with a meaning per pattern.
    details: vec2<f32>,
    // Different for each piece.
    seed: vec2<f32>,
    // What time has done: 0 nothing, 1 the usual, 2 the worst. See `spec::Wear`.
    wear: f32,
    // Faces a room; the rooms behind it are on display.
    inside: bool,
    open: bool,
    // The light of the lamp in the room it faces or that is behind it.
    lamp: vec3<f32>,
    // The number of the box of the room behind its glass, 0 for none, see `behind.wgsl`.
    room: i32,
};

struct Surface {
    color: vec3<f32>,
    // How its height changes along the pattern's axes.
    slope: vec2<f32>,
    // Strength and sharpness of highlights.
    gloss: f32,
    sharp: f32,
    // Share of the pixel that is there at all.
    cover: f32,
    // Share that is glass, and how that is tilted.
    glass: f32,
    tilt: vec2<f32>,
    // What is behind the glass, and how much of it is cloth in daylight.
    behind: vec3<f32>,
    cloth: f32,
};

fn matt(color: vec3<f32>, slope: vec2<f32>) -> Surface {
    return Surface(color, slope, 0.0, 8.0, 1.0, 0.0, vec2<f32>(0.0), vec3<f32>(0.0), 0.0);
}

fn glossy(color: vec3<f32>, slope: vec2<f32>, gloss: f32, sharp: f32) -> Surface {
    return Surface(color, slope, gloss, sharp, 1.0, 0.0, vec2<f32>(0.0), vec3<f32>(0.0), 0.0);
}

// Distance to the edge of a rectangle (positive inside), and the direction away from that edge.
fn edge_of(p: vec2<f32>, low: vec2<f32>, high: vec2<f32>) -> vec3<f32> {
    let a = p - low;
    let b = high - p;
    var best = vec3<f32>(a.x, 1.0, 0.0);
    if b.x < best.x { best = vec3<f32>(b.x, -1.0, 0.0); }
    if a.y < best.x { best = vec3<f32>(a.y, 0.0, 1.0); }
    if b.y < best.x { best = vec3<f32>(b.y, 0.0, -1.0); }
    return best;
}

// The tone `level`, 0 to 1, between the three shades.
fn tone(s: Spot, level: f32) -> vec3<f32> {
    let l = clamp(level, 0.0, 1.0) * 2.0;
    return mix(mix(s.dark, s.medium, min(l, 1.0)), s.light, max(l - 1.0, 0.0));
}

// What to add to a noise that decides where something flakes or rusts: the more wear, the further
// it spreads, and without any it does nowhere.
fn spread(wear: f32, step: f32) -> f32 {
    return select((wear - 1.0) * step, -9.0, wear < 0.5);
}

// How uneven the colour of something is that weathers.
fn stained(wear: f32) -> f32 {
    return select(0.8 + 0.2 * wear, 0.45, wear < 0.5);
}

// Wood: its grain runs along x.
fn grain(p: vec2<f32>, px: f32, seed: f32) -> f32 {
    let ring = layers(vec2<f32>(p.x * 1.4, p.y * 26.0) + seed * 40.0, px * 26.0, 4).x;
    let fibre = bumps(vec2<f32>(p.x * 14.0, p.y * 260.0)).x * keep(px, 0.004);
    return ring + fibre * 0.3;
}

// Rust creeping over paint: how much of it, 0 to 1.
fn rusty(p: vec2<f32>, px: f32, amount: f32) -> f32 {
    return smoothstep(0.30, 0.40, layers(p * 5.5, px * 5.5, 5).x + amount);
}

// Painted wood of frames: brush marks, dirt and flaking.
fn painted_wood(s: Spot, seed: f32) -> vec3<f32> {
    let g = grain(s.p, s.px, seed);
    // Paint goes first where water stands: low down.
    let wet = 0.10 * smoothstep(0.25, 0.0, s.p.y);
    let flake = smoothstep(0.34, 0.37, layers(s.p * vec2<f32>(9.0, 5.0) + seed * 30.0, s.px * 9.0, 5).x + wet + spread(s.wear, 0.10));
    let dirt = layers(s.p * 2.0 + seed * 11.0, s.px * 2.0, 3).x;
    let paint = tone(s, 0.80 + g * 0.12 + dirt * 0.35 * stained(s.wear));
    return mix(paint, vec3<f32>(0.22, 0.17, 0.12) * (1.0 + g * 0.5), flake * 0.75);
}

// One texel of record `number`.
fn record(number: i32, texel: i32) -> vec4<f32> {
    let at = number * 8 + texel;
    let width = i32(textureDimensions(mesh_texture).x);
    return textureLoad(mesh_texture, vec2<i32>(at % width, at / width), 0);
}

// How much daylight gets to the place `uv` in a room, then how open it is, blended between texels.
fn openness(uv: vec2<f32>) -> vec2<f32> {
    let p = uv - 0.5;
    let i = vec2<i32>(floor(p));
    let f = p - floor(p);
    let a = textureLoad(mesh_texture, i, 0).ra;
    let b = textureLoad(mesh_texture, i + vec2<i32>(1, 0), 0).ra;
    let c = textureLoad(mesh_texture, i + vec2<i32>(0, 1), 0).ra;
    let d = textureLoad(mesh_texture, i + vec2<i32>(1, 1), 0).ra;
    return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

// The light from all around, without the sun: sky above, sunlit ground below; inside, daylight
// bounced between the walls, of which `level` says how much gets there.
fn around(n: vec3<f32>, inside: bool, level: f32) -> vec3<f32> {
    if inside {
        return vec3<f32>(0.98, 0.94, 0.86) * indoors_at(level) * (0.66 + 0.10 * n.y + 0.06 * abs(n.x));
    }
    let ground = scene.ambient.rgb * 0.30 + scene.dir_color.rgb * vec3<f32>(0.070, 0.072, 0.045);
    return mix(ground, scene.ambient.rgb * 1.08, 0.5 + 0.5 * n.y);
}

// Bright parts level off instead of burning out.
fn rolled(c: vec3<f32>) -> vec3<f32> {
    let over = max(c - 0.7, vec3<f32>(0.0));
    return min(c, vec3<f32>(0.7)) + 0.3 * (1.0 - exp(-over / 0.3));
}

// The colour of a pixel, and in alpha how much of it is there.
fn draw(in: VsOut) -> vec4<f32> {
    // The pattern's axes in the world, from how both change across the screen.
    let dx = dpdx(in.data.xy);
    let dy = dpdy(in.data.xy);
    let wx = dpdx(in.world);
    let wy = dpdy(in.world);
    let det = dx.x * dy.y - dx.y * dy.x;
    let turn = select(-1.0, 1.0, det > 0.0);
    let u = normalize((wx * dy.y - wy * dx.y) * turn + vec3<f32>(1e-9, 0.0, 0.0));
    let v = normalize((wy * dx.x - wx * dy.x) * turn + vec3<f32>(0.0, 1e-9, 0.0));

    let number = i32(in.color.a + 0.5);
    let a = record(number, 0);
    let b = record(number, 1);
    let c = record(number, 2);
    let d = record(number, 3);
    let e = record(number, 4);
    let kind = i32(a.a * 255.0 + 0.5);

    let eye = normalize(scene.eye_time.xyz - in.world);
    var flat_normal = normalize(in.normal);
    // Railings and the windows of towers are cards seen from both sides.
    if (kind == 9 || kind == 29) && dot(flat_normal, eye) < 0.0 { flat_normal = -flat_normal; }

    var s: Spot;
    s.p = in.data.xy;
    s.size = in.data.zw;
    s.px = max(0.5 * (length(dx) + length(dy)), 1e-5);
    s.eye = vec3<f32>(dot(eye, u), dot(eye, v), abs(dot(eye, flat_normal)));
    s.dark = a.rgb;
    s.medium = b.rgb;
    s.light = c.rgb;
    s.first = d.rgb;
    s.second = e.rgb;
    s.details = floor(vec2<f32>(d.a, e.a) * 255.0 + 0.5);
    s.seed = vec2<f32>(b.a, c.a);
    s.wear = floor(record(number, 5).a * 255.0 + 0.5);
    s.room = i32(record(number, 7).a * 255.0 + 0.5);
    s.inside = in.color.x > 0.75;
    let adapted = 2.0 * (in.color.x - select(0.0, 1.0, s.inside));
    let bright = daylight(adapted);
    s.open = is_seen_into(in);
    s.lamp = lamp_light(in.color.z);
    s = tinted(s, number, in.params);
    let look = surface(s, kind, flat_normal.y);

    let n = normalize(flat_normal - u * look.slope.x - v * look.slope.y);
    let place = openness(in.uv);
    let free = place.y;
    let toward = scene.dir_direction.xyz;
    var lit = 0.0;
    if dot(flat_normal, toward) > 0.0 {
        lit = scene_dir_lit(in.world, flat_normal);
    }
    // Rooms get a small part of the daylight, which is plenty for an eye used to it.
    let share = select(bright, mix(0.11, 1.0, adapted), s.inside);
    let sun = scene.dir_color.rgb * lit * bright;
    var sky = around(n, s.inside, place.x) * share * free * free;
    if s.inside { sky += s.lamp * lamp_reach(n) * free; }
    var color = look.color * (sky + sun * max(dot(n, toward), 0.0) * mix(1.0, free, 0.3));
    let shine = pow(max(dot(n, normalize(toward + eye)), 0.0), look.sharp);
    color += sun * look.gloss * shine * 0.6;
    if look.gloss > 0.0 {
        let grazing = pow(1.0 - max(dot(n, eye), 0.0), 5.0);
        color += around(reflect(-eye, n), s.inside, place.x) * share * free * look.gloss * (0.04 + 0.4 * grazing);
    }

    if look.glass > 0.0 {
        let m = normalize(flat_normal - u * look.tilt.x - v * look.tilt.y);
        // Where the room behind is in its box and in view, it shows through more than the sky
        // mirrors, as through the glass of a room on display, which has none.
        let boxed = select(0.0, room_shown(-s.eye.y / max(s.eye.z, 0.08)), s.room > 0);
        let mirror = min(0.09 + 0.91 * pow(1.0 - max(dot(m, eye), 0.0), 5.0), 1.0 - 0.7 * boxed);
        let r = reflect(-eye, m);
        var seen = scene.ambient.rgb * vec3<f32>(0.24, 0.27, 0.18);
        if r.y > 0.0 { seen = sky_fine(normalize(r), 4, 0.0); }
        let day = scene.ambient.rgb * 0.75 * bright * free + sun * max(dot(flat_normal, toward), 0.0) * 0.6;
        let back = look.behind * mix(vec3<f32>(0.34) * indoors(), day, look.cloth)
            + look.behind * s.lamp * 1.3;
        let glass = mix(back, seen * bright * (0.4 + 0.6 * free), mirror);
        color = mix(color, glass, look.glass);
    } else if s.open && !s.inside {
        // Cloth in front of a room on display.
        color += look.color * s.lamp * 1.3 * look.cloth;
    }
    var lamps = lamp(in.world, n);
    // Without shadows they would shine through the walls into rooms.
    if !s.inside { lamps += scene_points_light(in.world, n) * bright; }
    color += look.color * lamps * mix(1.0, free, 0.3) * (1.0 - 0.6 * look.glass);
    let haze = scene.fog.rgb * bright;
    let fog = scene_fog_amount(in.world) * misty(s.inside);
    return vec4<f32>(mix(rolled(color), haze, fog), look.cover);
}
