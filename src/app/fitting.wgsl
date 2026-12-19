// Lamps and signs on a house, see `stage/fittings.rs`. `data` is the lamp of the room it is in, what its
// light follows (0 nothing, 1 as house numbers, 2 the lamp of its room, 3 a tube on a gallery), whether
// the face at `uv`, in texels of the texture, is on it, and the number of its own lamp. `color.a` is how
// much of the light it gives off, as is the alpha of a texel of a face, coded as in `font.rs`. `params`
// are the share of its pixels to draw and the number of the house.

// How bright what glows is, at full light.
const GLOW: f32 = 1.25;

@vertex
fn vs_main(in: MeshVertexIn) -> VsOut {
    var out = mesh_vertex(in);
    // The same all over, so there is no need to work it out for every pixel.
    out.data.y = fitting_light(in.data, in.params.y);
    return out;
}

// How bright the lamp of a fitting is, 0 to 1.
fn fitting_light(data: vec4<f32>, house: f32) -> f32 {
    let follows = u32(data.y + 0.5);
    if follows == 1u {
        return plate_light(data.w, house);
    }
    if follows == 2u {
        let room = lamp_state(i32(data.x + 0.5), house);
        return select(0.0, tube_light(data.w, house), room > 1.5);
    }
    if follows == 3u {
        return tube_light(data.w, house);
    }
    return 0.0;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let blur = max(length(dpdx(in.uv)), length(dpdy(in.uv)));
    if pattern(in.clip.xy) >= in.params.x { discard; }

    var surface = in.color;
    if in.data.z > 0.5 {
        let texel = textureLoad(mesh_texture, vec2<i32>(floor(in.uv)), 0);
        if texel.a < 0.5 / 255.0 { discard; }
        let own = vec4<f32>(texel.rgb, (texel.a * 255.0 - 1.0) / 254.0);
        // Too far away to tell one dot from another.
        surface = mix(own, in.color, smoothstep(0.8, 1.6, blur));
    }
    let light = scene_light(in.world, normalize(in.normal));
    let glow = surface.rgb * surface.a * in.data.y * GLOW;
    return vec4<f32>(scene_fog(in.world, surface.rgb * light + glow), 1.0);
}
