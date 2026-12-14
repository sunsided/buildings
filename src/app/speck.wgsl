// Things so small that they cover hardly a pixel: cards that face the eye, for `dust.wgsl` and
// `insects.wgsl`. `pos` says where one belongs, `uv` which corner of the card this is.

// A card around `world` for something with a radius of `size` metres.
fn speck(in: MeshVertexIn, world: vec3<f32>, size: f32) -> VsOut {
    var out = mesh_vertex(in);
    let off = scene.eye_time.xyz - world;
    let ahead = normalize(off + vec3<f32>(0.0, 0.0, 1e-5));
    let side = normalize(cross(vec3<f32>(0.0, 1.0, 1e-4), ahead));
    // At least a few pixels, also of the coarse picture, so that `spot` finds one to fill.
    let reach = in.uv * max(size * 1.5, length(off) * 0.008);
    out.world = world;
    out.uv = reach;
    out.data.w = size;
    out.clip = camera.view_proj * vec4<f32>(world + side * reach.x + cross(ahead, side) * reach.y, 1.0);
    out.clip -= vec4<f32>(nudge() * out.clip.w, 0.0, 0.0);
    return out;
}

// How far `steady.rs` has moved the picture within a pixel. Specks are drawn after the mean has been
// taken, and would tremble.
fn nudge() -> vec2<f32> {
    let m = transpose(camera.view_proj);
    return vec2<f32>(dot(m[0].xyz, m[3].xyz), dot(m[1].xyz, m[3].xyz));
}

// How much of this pixel it covers. What is smaller than a pixel fills exactly one, faintly, or it
// would come and go as it moves.
fn spot(in: VsOut) -> f32 {
    let half_pixel = 0.5 * max(length(dpdx(in.uv)), length(dpdy(in.uv)));
    let size = in.data.w;
    if size < half_pixel {
        let off = max(abs(in.uv.x), abs(in.uv.y));
        return select(0.0, sqrt(size / half_pixel), off <= half_pixel);
    }
    return 1.0 - smoothstep(size - half_pixel, size + half_pixel, length(in.uv));
}
