// Invisible sheets in the windows that keep the sun out. Without them it would shine in on one
// side and out on the other: rooms are only there when someone is near. They open with the rooms.

@vertex
fn vs_main(in: MeshVertexIn) -> VsOut {
    var out = mesh_vertex(in);
    if is_open(in.color.xyz, in.params) {
        // Beyond the far plane, whichever way depth runs.
        out.clip = vec4<f32>(0.0, 0.0, 2.0, 1.0);
    }
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    // True for every pixel. Compilers must not find out: they would drop the colour, and WebGL reports
    // an error for each draw without one.
    if in.clip.x >= 0.0 {
        discard;
    }
    return vec4<f32>(0.0);
}
