// A house number plate, see `stage/plates.rs`: a box of milk glass whose front, at the lowest z, has the
// number on it. `data.yzw` is the place on it in metres. `params` are the share of its pixels to draw,
// the number, its lamp and the number of the house.

// The length of a dot of the number, in metres, and the dots of the whole front.
const DOT: f32 = 0.034;
const DOTS: vec2<f32> = vec2<f32>(18.0, 9.0);
// How far the front is from the wall, in metres.
const DEPTH: f32 = 0.07;

@vertex
fn vs_main(in: MeshVertexIn) -> VsOut {
    var out = mesh_vertex(in);
    // The same all over, so there is no need to work it out for every pixel.
    out.color.r = plate_light(in.params.z, in.params.w);
    return out;
}

// Whether the dot `at` of a digit, 3 wide and 5 high from its top left, is part of it.
fn is_digit(digit: u32, at: vec2<u32>) -> bool {
    var rows = array<u32, 10>(
        0x7b6fu, 0x249au, 0x73e7u, 0x79e7u, 0x49edu, 0x79cfu, 0x7bcfu, 0x4927u, 0x7befu, 0x79efu
    );
    return ((rows[digit] >> (at.y * 3u + at.x)) & 1u) == 1u;
}

// Whether the dot `p` of the front, from its top left, is painted: the rim, or a digit.
fn is_painted(p: vec2<f32>, number: u32) -> bool {
    if any(p < vec2<f32>(1.0)) || any(p >= DOTS - 1.0) {
        return true;
    }
    let digits = 1u + u32(number > 9u) + u32(number > 99u) + u32(number > 999u);
    let width = 4.0 * f32(digits) - 1.0;
    let at = floor(p - vec2<f32>((DOTS.x - width) * 0.5, 2.0));
    if any(at < vec2<f32>(0.0)) || at.x >= width || at.y >= 5.0 {
        return false;
    }
    let column = u32(at.x);
    if column % 4u == 3u {
        return false;
    }
    var rest = number;
    for (var i = column / 4u + 1u; i < digits; i++) {
        rest = rest / 10u;
    }
    return is_digit(rest % 10u, vec2<u32>(column % 4u, u32(at.y)));
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    // Seen from the street, the building runs to the left.
    let p = DOTS * 0.5 - in.data.yz / DOT;
    let blur = max(length(dpdx(p)), length(dpdy(p)));
    if pattern(in.clip.xy) >= in.params.x { discard; }

    let is_front = in.data.w < 0.001 - DEPTH;
    // Too far away to tell one dot from another.
    let far = smoothstep(0.8, 1.6, blur);
    let ink = select(0.0, mix(f32(is_painted(p, u32(in.params.y + 0.5))), 0.35, far), is_front);
    let color = mix(vec3<f32>(0.62, 0.66, 0.66), vec3<f32>(0.03, 0.07, 0.22), ink);
    let light = scene_light(in.world, normalize(in.normal));
    let glow = mix(vec3<f32>(0.66, 0.86, 1.0), vec3<f32>(0.02, 0.06, 0.20), ink) * select(0.45, 1.0, is_front);
    return vec4<f32>(scene_fog(in.world, color * light + glow * in.color.r), 1.0);
}
