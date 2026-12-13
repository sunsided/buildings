// Few shades per channel, with an ordered pattern in between, as on an old display.

// x: the number of shades.
@group(1) @binding(0) var<uniform> params: vec4<f32>;

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let color = textureLoad(input_tex, vec2<i32>(in.pos.xy), 0).rgb;
    // Steps of equal lightness, not of equal energy.
    let soft = pow(color, vec3<f32>(1.0 / 2.2));
    let steps = floor(soft * params.x + bayer4(vec2<i32>(in.pos.xy)));
    return vec4<f32>(pow(steps / params.x, vec3<f32>(2.2)), 1.0);
}
