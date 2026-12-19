// Dust in the air of a room. `pos` is where a speck starts, 0 to 1 along each side of the room;
// `data` are its number among all, 0 to 1, a random number and its radius in metres. `params` are the
// size of the room in metres, and the share of these specks in it. A large one gets several batches of
// them, whose number is the first of `inst_color`. The second is how many pixels of the canvas one of
// the picture takes each way.

@vertex
fn vs_main(in: MeshVertexIn) -> VsOut {
    let size = in.params.xyz;
    let time = scene.eye_time.w;
    let turn = in.data.y * 6.2832;
    // It sinks slowly and drifts along. What leaves on one side comes back on the other.
    let wind = vec3<f32>(cos(turn) * 0.020, -0.004 - 0.010 * in.data.y, sin(turn) * 0.020);
    let batch = in.inst_color.x * vec3<f32>(0.381, 0.277, 0.619);
    let at = fract(in.pos + batch + wind * time / size);
    let sway = 0.05 * sin(time * vec3<f32>(0.23, 0.17, 0.29) + turn * vec3<f32>(1.0, 3.0, 5.0));
    let world = mesh_model(in) * vec4<f32>((at - 0.5) * size + sway, 1.0);

    var out = speck(in, world.xyz, in.data.z, in.inst_color.y);
    // Unseen near the walls, where it would jump from one side to the other, or stick out.
    let wall = min(at, 1.0 - at) * size;
    out.data.x = smoothstep(0.06, 0.30, min(wall.x, min(wall.y, wall.z)));
    if in.data.x >= in.params.w {
        // Beyond the far plane, whichever way depth runs.
        out.clip = vec4<f32>(0.0, 0.0, 2.0, 1.0);
    }
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let off = in.world - scene.eye_time.xyz;
    let away = length(off);
    let ahead = off / max(away, 0.001);
    // Dust mostly passes light on: it shines against the sun or moon.
    let against = max(dot(ahead, scene.dir_direction.xyz), 0.0);
    let beam = scene_dir_lit(in.world, vec3<f32>(0.0)) * (1.0 + 2.0 * against * against * against);
    // By day the sun would light every speck to the full; half of that is enough to notice them.
    let sun = max(scene.dir_color.r, max(scene.dir_color.g, scene.dir_color.b));
    let day = 1.0 - 0.5 * smoothstep(0.4, 1.0, sun);
    let light = scene.dir_color.rgb * beam * day + 1.5 * lamp(in.world, -ahead) + 0.20 * indoors();

    // It has no colour but that of the light, and without any it cannot be seen.
    let bright = max(light.r, max(light.g, light.b));
    let near = smoothstep(0.2, 0.6, away) * (1.0 - smoothstep(3.5, 6.0, away));
    let seen = min(bright, 1.0) * spot(in) * near * in.data.x;
    return vec4<f32>(light / max(bright, 1.0e-4), seen);
}
