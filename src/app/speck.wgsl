// Things so small that they cover hardly a pixel: cards that face the eye, for `dust.wgsl` and
// `insects.wgsl`. `pos` says where one belongs, `uv` which corner of the card this is.

// A card around `world` for something with a radius of `size` metres. A pixel of the picture takes
// `block` of the canvas each way.
fn speck(in: MeshVertexIn, world: vec3<f32>, size: f32, block: f32) -> VsOut {
    var out = mesh_vertex(in);
    let off = scene.eye_time.xyz - world;
    let ahead = normalize(off + vec3<f32>(0.0, 0.0, 1e-5));
    let side = normalize(cross(vec3<f32>(0.0, 1.0, 1e-4), ahead));
    // At least a few pixels, also of the coarse picture, so that `spot` finds one to fill.
    let reach = in.uv * max(size * 1.5, length(off) * 0.008);
    out.world = world;
    out.uv = reach;
    out.data.z = block;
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

// How much of this pixel of the picture it covers. What is smaller than a pixel fills exactly one, faintly, or it
// would come and go as it moves.
fn spot(in: VsOut) -> f32 {
    let dx = dpdx(in.uv);
    let dy = dpdy(in.uv);
    let block = round(in.data.z);
    let half_pixel = 0.5 * block * max(length(dx), length(dy));
    let size = in.data.w;
    if size < half_pixel {
        let to_middle = (floor(in.clip.xy / block) + 0.5) * block - in.clip.xy;
        let middle = in.uv + dx * to_middle.x + dy * to_middle.y;
        let off = max(abs(middle.x), abs(middle.y));
        return select(0.0, sqrt(size / half_pixel), off <= half_pixel);
    }
    return 1.0 - smoothstep(size - half_pixel, size + half_pixel, length(in.uv));
}
