// Light that people make. First the flashlight, in both looks. The scene has no cones of light, so it comes as two point lights that
// give no light themselves: the first is where the lamp is, the second a metre ahead of it. It is at
// the eye, from where its shadows cannot be seen.
//
// shortcut: takes two of the eight point lights, replace it once the scene knows cones of light.

// Its light at the point `world` on a surface facing `n`.
fn lamp(world: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    // Lanterns reach much further.
    if scene.counts.x < 2u || scene.points[0].pos_range.w > 1.5 {
        return vec3<f32>(0.0);
    }
    let hand = scene.points[0].pos_range.xyz;
    let ahead = normalize(scene.points[1].pos_range.xyz - hand);
    let off = world - hand;
    let far = max(length(off), 0.001);
    let way = off / far;
    let lean = dot(way, ahead);
    // A bright spot, and a faint ring of stray light.
    let cone = 0.80 * smoothstep(0.900, 0.975, lean) + 0.16 * smoothstep(0.72, 0.90, lean);
    let facing = 0.15 + 0.85 * max(dot(n, -way), 0.0);
    return vec3<f32>(1.0, 0.90, 0.70) * cone * facing * 1.5 / (1.0 + 0.045 * far * far);
}

// The light of street lanterns there, for shaders that do not use `scene_light`, which has it.
fn lanterns(world: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    var light = vec3<f32>(0.0);
    for (var i = 0u; i < min(scene.counts.x, 8u); i++) {
        let p = scene.points[i];
        let off = p.pos_range.xyz - world;
        let far = max(length(off), 0.001);
        let window = clamp(1.0 - far / p.pos_range.w, 0.0, 1.0);
        light += p.color.rgb * window * window / (1.0 + far * far) * max(dot(n, off / far), 0.0);
    }
    return light;
}
