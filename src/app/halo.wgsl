// The faint light in the air around the lamp of a street lantern, at night: a card that faces the eye.
// `params.x` is the share of the lantern that is drawn, its radius `data.z` in metres.

@vertex
fn vs_main(in: MeshVertexIn) -> VsOut {
    let lamp = in.model_3.xyz;
    let off = scene.eye_time.xyz - lamp;
    let away = length(off);
    // In front of the lantern, whose arm would cut it in half.
    var out = speck(in, lamp + off / max(away, 0.001) * min(0.6, away * 0.5), in.data.z, 1.0);
    out.data.x = in.params.x * smoothstep(1.5, 5.0, away);
    if scene.ambient.b >= 0.15 {
        // By day there is none: beyond the far plane, whichever way depth runs.
        out.clip = vec4<f32>(0.0, 0.0, 2.0, 1.0);
    }
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let far = clamp(1.0 - length(in.uv) / in.data.w, 0.0, 1.0);
    let seen = 0.34 * far * far * far * (1.0 - scene_fog_amount(in.world));
    return vec4<f32>(1.0, 0.66, 0.30, seen * in.data.x);
}
