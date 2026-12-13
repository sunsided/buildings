// The sky of the detailed look: the same light and colours, with soft clouds. Windows mirror it.
// `px` is what a pixel covers of it.
fn sky_fine(dir: vec3<f32>, count: i32, px: f32) -> vec3<f32> {
    let haze = scene.fog.rgb;
    let up = clamp(dir.y, 0.0, 1.0);
    let sun = max(dot(dir, scene.dir_direction.xyz), 0.0);
    let left = dusk();
    var color = mix(haze, vec3<f32>(0.115, 0.275, 0.540) * left, pow(up, 0.5));
    color += scene.dir_color.rgb * (0.10 * pow(sun, 12.0) + 0.35 * pow(sun, 600.0));
    if night() > 0.5 {
        // `px` is 0 in panes, whose glass is too dull for stars.
        let disc = moon(dir, px);
        if px > 0.0 { color += stars(dir, px) * smoothstep(0.03, 0.30, up); }
        color = mix(color, vec3<f32>(0.0), disc.a) + disc.rgb;
    }
    if dir.y <= 0.015 {
        return color;
    }

    let p = dir.xz / (dir.y + 0.12) * 1.3 + vec2<f32>(scene.eye_time.w * 0.004, 3.0);
    let bent = p + 0.35 * bumps(p * 1.7).yz * 0.25;
    let puff = layers(bent, 0.002, count).x;
    let cover = smoothstep(0.00, 0.30, puff) * smoothstep(0.015, 0.20, dir.y);
    // Thicker towards the sun: darker there below, bright at the rim.
    let toward = layers(bent + scene.dir_direction.xz * 0.14, 0.002, min(count, 4)).x;
    let shade = clamp(0.62 + (puff - toward) * 1.3 - puff * 0.25, 0.0, 1.0);
    let cloud = mix(vec3<f32>(0.47, 0.54, 0.63), vec3<f32>(1.0, 0.98, 0.94), shade);
    return mix(color, mix(haze, cloud * left, 0.85), cover * 0.92);
}
