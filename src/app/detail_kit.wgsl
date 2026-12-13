// The colours of parts that many buildings share. Record texel 6 says in alpha which of them come
// with the copy, see `Finish::open`; `params` are the numbers of its ramps. `RAMPS` is made from the
// painter's palette.
fn tinted(s: Spot, number: i32, params: vec4<f32>) -> Spot {
    let code = i32(record(number, 6).a * 255.0 + 0.5);
    let slots = vec3<i32>(code % 5, (code / 5) % 5, code / 25) - 1;
    var out = s;
    if slots.x >= 0 {
        let ramp = i32(params[slots.x] + 0.5) * 5;
        out.dark = RAMPS[ramp + 1];
        out.medium = RAMPS[ramp + 2];
        out.light = RAMPS[ramp + 3];
    }
    if slots.y >= 0 {
        out.first = RAMPS[i32(params[slots.y] + 0.5) * 5 + 3];
    }
    if slots.z >= 0 {
        out.second = RAMPS[i32(params[slots.z] + 0.5) * 5 + 3];
    }
    return out;
}
