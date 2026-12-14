// Texels of parts that many buildings share, for `surface.wgsl`. There are no rooms behind them, and
// some colours come with the copy: `params` are the numbers of its ramps, see `paint::part::Slot`.
// `RAMPS` is made from the painter's palette.

fn is_hole(texel: vec4<f32>, in: VsOut) -> bool {
    return texel.a < 0.5 / 255.0;
}

fn paint(texel: vec4<f32>, in: VsOut) -> vec3<f32> {
    let code = i32(round(texel.a * 255.0)) - 1;
    if code >= OPEN {
        return texel.rgb;
    }
    let ramp = i32(round(in.params[code / 5]));
    return RAMPS[ramp * 5 + code % 5] * texel.rgb;
}

// None of them faces a room.
fn reached(alpha: f32) -> f32 {
    return 1.0;
}
