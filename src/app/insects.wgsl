// Insects around the lamp of a street lantern, at night. `pos` is how far one strays from it, in
// metres; `data` are two random numbers and its radius in metres. `params` are how bright the lamp
// is, a random number per lantern, and how many pixels of the canvas one of the picture takes each way.

@vertex
fn vs_main(in: MeshVertexIn) -> VsOut {
    let start = (in.data.x + in.params.y) * 100.0;
    let time = scene.eye_time.w * (0.8 + 0.9 * in.data.y) + start;
    // Loops that never repeat, and the jitter of something that keeps running into the lamp.
    let loops = sin(time * vec3<f32>(1.7, 2.3, 1.9) + start * vec3<f32>(1.0, 2.0, 3.0))
        + 0.5 * sin(time * vec3<f32>(4.1, 3.1, 4.7) + start * vec3<f32>(5.0, 7.0, 6.0));
    let jitter = 0.05 * sin(time * vec3<f32>(13.0, 17.0, 11.0) + start);
    let world = mesh_model(in) * vec4<f32>(in.pos * loops + jitter, 1.0);

    var out = speck(in, world.xyz, in.data.z, in.params.z);
    let lamp = in.model_3.xyz;
    let off = distance(world.xyz, lamp);
    // Wings catch the light at every other beat.
    let wings = 0.65 + 0.35 * sin(time * 47.0);
    let away = distance(world.xyz, scene.eye_time.xyz);
    out.data.x = in.params.x * wings * (0.25 + 0.75 / (1.0 + 3.0 * off * off)) * (1.0 - smoothstep(25.0, 45.0, away));
    if scene.ambient.b >= 0.15 {
        // By day there are none: beyond the far plane, whichever way depth runs.
        out.clip = vec4<f32>(0.0, 0.0, 2.0, 1.0);
    }
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(scene_fog(in.world, vec3<f32>(1.0, 0.80, 0.50)), spot(in) * in.data.x);
}
