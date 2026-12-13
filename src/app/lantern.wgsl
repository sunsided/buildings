// A street lantern: `data.x` is 1 on its lamp, which glows at night. `color.r`
// is the share of its pixels to draw.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    if pattern(in.clip.xy) >= in.color.r { discard; }
    let n = normalize(in.normal);
    let is_night = scene.ambient.b < 0.15;
    var color = vec3<f32>(0.105, 0.125, 0.120) * scene_light(in.world, n);
    if in.data.x > 0.5 {
        color = vec3<f32>(0.62, 0.60, 0.52) * scene_light(in.world, n);
        if is_night {
            color = vec3<f32>(1.0, 0.66, 0.27);
        }
    }
    return vec4<f32>(scene_fog(in.world, color), 1.0);
}
