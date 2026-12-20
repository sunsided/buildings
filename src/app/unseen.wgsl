// Parts of houses that others hide from the camera: they only cast their shadows, see `town.rs`.

@vertex
fn vs_main(in: MeshVertexIn) -> VsOut {
    var out = mesh_vertex(in);
    out.clip = placed(out.world, out.normal);
    if !casts() {
        // No area, so the camera sees none of it.
        out.clip = vec4<f32>(0.0);
    }
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    // Never reached. Compilers must not find out: they would drop the colour, and WebGL reports an
    // error for each draw without one.
    if in.clip.x >= 0.0 {
        discard;
    }
    return vec4<f32>(0.0);
}
