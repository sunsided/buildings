// The solid surfaces of the detailed look: walls, floors, roofs, doors.

@vertex
fn vs_main(in: MeshVertexIn) -> VsOut {
    var out = mesh_vertex(in);
    // Not a colour: keep it from being converted.
    out.color = carried(in);
    out.params = colours(in);
    out.color.x += 0.5 * in.inst_color.x;
    out.clip = placed(out.world, out.normal);
    // Boxes hide their own far sides, so skip those; but they do cast shadows.
    if !casts() && dot(out.normal, scene.eye_time.xyz - out.world) < 0.0 {
        // Seen edge-on, rounding may skip only some corners of a face. With this one the rest of it
        // has no area; any real place would stretch it across the picture.
        out.clip = vec4<f32>(0.0);
    }
    return out;
}

fn panel(s: Spot) -> Surface {
    let q = s.p + s.seed * 50.0;
    let wide = layers(q * 0.8, s.px * 0.8, 5);
    let edge = edge_of(s.p, vec2<f32>(0.0), s.size);
    let batch = (s.seed.x - 0.5) * 0.30;
    var out: Surface;
    if s.details.x < 0.5 {
        // Stones of about 1.5 cm pressed into the face.
        let k = keep(s.px, 0.02);
        let stone = pebble(q * 62.0);
        let round = smoothstep(0.62, 0.20, stone.dist);
        let level = 0.62 + batch + wide.x * 0.45 * stained(s.wear) + k * (stone.id.x - 0.5) * 0.85;
        var color = tone(s, level) * (1.0 - k * 0.38 * (1.0 - round));
        // A few are brown or nearly black.
        let odd = step(0.88, stone.id.y) * k * round;
        color = mix(color, vec3<f32>(0.20, 0.13, 0.09), odd * 0.55);
        out = matt(color, -stone.off * 1.5 * k * round + wide.yz * 0.02);
    } else {
        // Whitewash over concrete, flaking off here and there.
        let grain = layers(q * 26.0, s.px * 26.0, 3);
        let flake = layers(q * 1.9 + 31.0, s.px * 1.9, 6).x + wide.x * 0.25 + spread(s.wear, 0.09);
        let bare = smoothstep(0.37, 0.38 + s.px * 1.5, flake);
        let rim = smoothstep(0.34, 0.37, flake) * (1.0 - bare);
        let paint = tone(s, 0.72 + batch + wide.x * 0.5 * stained(s.wear) + grain.x * 0.10) * (1.0 + rim * 0.06);
        let color = mix(paint, s.first * (0.95 + grain.x * 0.5), bare);
        out = matt(color, grain.yz * 0.010 + wide.yz * 0.02);
    }

    return jointed(s, out, edge, wide.x);
}

// A panel with the dirt that gathers on it, framed by its joints: `edge` is the way to the nearest.
fn jointed(s: Spot, face: Surface, edge: vec3<f32>, wide: f32) -> Surface {
    let q = s.p + s.seed * 50.0;
    var out = face;
    // Rain washes dirt down from the joints, in streaks.
    let streak = bumps(vec2<f32>(q.x * 7.0, q.y * 0.45)).x + bumps(vec2<f32>(q.x * 23.0, q.y)).x * 0.5;
    let reach = smoothstep(s.size.y * 0.35, s.size.y, s.p.y) + 0.35;
    out.color *= 1.0 - 0.16 * s.wear * smoothstep(0.1, 1.1, streak) * reach;
    out.color *= 1.0 - 0.14 * s.wear * smoothstep(0.5, 0.0, edge.x) * (0.6 + wide);

    // The joint: a chamfer, then grey sealant smeared along it by hand.
    let smear = 0.014 + 0.006 * bumps(q * 9.0).x;
    let joint = below(edge.x, smear, s.px);
    let chamfer = band(edge.x, smear, smear + 0.022, s.px);
    out.slope += edge.yz * chamfer * 0.9;
    let seal = vec3<f32>(0.115, 0.118, 0.122) * (1.0 + 0.5 * bumps(q * 31.0).x * keep(s.px, 0.05));
    out.color = mix(out.color, seal, joint * 0.9);
    out.slope = mix(out.slope, edge.yz * 0.3, joint);
    return out;
}

// Panels with ceramic tiles of about 6 cm, finer than `cladding::tiles` paints them.
fn mosaic(s: Spot) -> Surface {
    let wide = layers((s.p + s.seed * 50.0) * 0.8, s.px * 0.8, 5);
    let edge = edge_of(s.p, vec2<f32>(0.0), s.size);
    let pitch = 0.0625;
    let q = s.p / pitch;
    let id = hash_cell(floor(q) + floor(s.seed * 90.0));
    let rim = edge_of(fract(q) * pitch, vec2<f32>(0.0), vec2<f32>(pitch));
    let k = keep(s.px, pitch);
    let joint = below(rim.x, 0.003, s.px) * k;
    let level = 0.66 + (s.seed.x - 0.5) * 0.14 + (id.x - 0.5) * 0.34 * k + wide.x * 0.22 * stained(s.wear);
    let lean = rim.yz * band(rim.x, 0.003, 0.008, s.px) * 0.5 * k + (id - 0.5) * 0.05 * k;
    var out = glossy(tone(s, level), lean, 0.34, 42.0);
    out.color = mix(out.color, s.first * 0.72, joint * 0.8);
    // Some have come off.
    let patch_noise = bumps(floor(q) * 0.23 + s.seed * 40.0).x;
    let gone = step(0.62, patch_noise + (id.y - 0.5) * 0.5 + spread(s.wear, 0.10)) * k;
    out.color = mix(out.color, s.first * (0.62 + 0.3 * id.x), gone);
    out.gloss *= (1.0 - joint) * (1.0 - gone);
    return jointed(s, out, edge, wide.x);
}

// Plaster over brick; low down cut into large stones, as `cladding::stucco` paints them.
fn stucco(s: Spot) -> Surface {
    let q = s.p + s.seed * 20.0;
    let wide = layers(q * 0.6, s.px * 0.6, 5);
    let fine = layers(q * 30.0, s.px * 30.0, 3);
    var out = matt(tone(s, 0.74 + wide.x * 0.35 * stained(s.wear) + fine.x * 0.08), wide.yz * 0.012 + fine.yz * 0.006);
    let streak = bumps(vec2<f32>(q.x * 5.0, q.y * 0.3)).x;
    out.color *= 1.0 - 0.14 * s.wear * smoothstep(0.15, 0.9, streak);
    if s.details.x > 0.5 {
        let size = vec2<f32>(1.125, 0.5625);
        let row = floor(s.p.y / size.y);
        let at = vec2<f32>(fract(s.p.x / size.x + fract(row * 0.5)), fract(s.p.y / size.y)) * size;
        let edge = edge_of(at, vec2<f32>(0.0), size);
        let groove = below(edge.x, 0.016, s.px);
        out.slope += edge.yz * band(edge.x, 0.016, 0.055, s.px) * 1.1;
        out.color *= 1.0 - 0.45 * groove;
        return out;
    }
    let flake = layers(q * 0.9 + 11.0, s.px * 0.9, 6).x + spread(s.wear, 0.12);
    let bare = smoothstep(0.43, 0.44 + s.px, flake);
    let rim = smoothstep(0.405, 0.43, flake) * (1.0 - bare);
    let course = vec2<f32>(0.26, 0.077);
    let line = floor(s.p.y / course.y);
    let part = fract(vec2<f32>(s.p.x / course.x + fract(line * 0.5), s.p.y / course.y)) * course;
    let mortar = below(edge_of(part, vec2<f32>(0.0), course).x, 0.006, s.px);
    let stones = mix(s.second * (0.8 + fine.x * 0.5), s.first * 0.9, mortar);
    out.color = mix(out.color * (1.0 + rim * 0.12), stones, bare);
    return out;
}

// Blocks of tuff: porous, each of its own shade.
fn stone(s: Spot) -> Surface {
    let size = vec2<f32>(0.875, 0.4375);
    let row = floor(s.p.y / size.y);
    let across = s.p.x / size.x + hash_cell(vec2<f32>(row, 50.0)).x;
    let id = hash_cell(vec2<f32>(floor(across), row) + floor(s.seed * 60.0));
    let at = vec2<f32>(fract(across), fract(s.p.y / size.y)) * size;
    let edge = edge_of(at, vec2<f32>(0.0), size);
    let rough = layers(s.p * 7.0 + id * 30.0, s.px * 7.0, 6);
    let pore = pebble(s.p * 34.0);
    let hole = below(pore.dist, 0.08 + 0.2 * pore.id.x, s.px * 34.0) * step(0.55, pore.id.y)
        * keep(s.px, 0.02);
    let joint = below(edge.x, 0.009 + 0.003 * rough.x, s.px);
    let color = tone(s, 0.22 + id.x * 0.62 + rough.x * 0.35) * (1.0 - 0.45 * hole);
    let slope = rough.yz * 0.016 - pore.off * hole + edge.yz * band(edge.x, 0.009, 0.026, s.px) * 0.6;
    return matt(mix(color, s.first * 0.55, joint * 0.8), slope * (1.0 - joint));
}

// Inside a lift: laminate like wood, a steel rail at hip height, and a kick plate.
fn cabin(s: Spot) -> Surface {
    let g = grain(s.p.yx, s.px, floor(s.p.x / 0.5625) * 0.37);
    let seam = below(abs(fract(s.p.x / 0.5625) - 0.5) * -0.5625 + 0.28125, 0.004, s.px);
    var out = glossy(tone(s, 0.5 + g * 0.35) * (1.0 - 0.6 * seam), vec2<f32>(0.0), 0.30, 40.0);
    let rail = band(s.p.y, 0.875, 1.0, s.px);
    let steel = max(rail, below(s.p.y, 0.19, s.px));
    let brushed = bumps(vec2<f32>(s.p.x * 3.0, s.p.y * 300.0)).x * keep(s.px, 0.004);
    out.color = mix(out.color, s.first * (0.85 + 0.15 * brushed), steel);
    out.slope.y = rail * (0.94 - s.p.y) * -8.0;
    out.gloss = mix(out.gloss, 0.55, steel);
    return out;
}

// Cast concrete with pores and the marks of the boards it was cast in.
fn concrete(s: Spot) -> Surface {
    let q = s.p + s.seed * 20.0;
    let wide = layers(q * 1.6, s.px * 1.6, 6);
    let pore = pebble(q * 24.0);
    let hole = below(pore.dist, 0.10 + 0.12 * pore.id.x, s.px * 24.0) * step(0.72, pore.id.y)
        * keep(s.px, 0.02);
    let color = tone(s, 0.55 + wide.x * 0.75 * stained(s.wear)) * (1.0 - 0.5 * hole);
    return matt(color, wide.yz * 0.025 - pore.off * hole * 1.4);
}

fn plinth(s: Spot) -> Surface {
    let coarse = layers(s.p * 13.0, s.px * 13.0, 5);
    let wide = layers(s.p * 0.7, s.px * 0.7, 4).x;
    // Splashed mud and rising damp.
    let damp = smoothstep(0.55, 0.0, s.p.y + wide * 0.45) * min(s.wear, 1.4);
    var color = tone(s, 0.32 + wide * 0.4 + coarse.x * 0.35);
    color = mix(color, vec3<f32>(0.095, 0.088, 0.070), damp * 0.6);
    let moss = smoothstep(0.12, 0.45, layers(s.p * 3.1 + 5.0, s.px * 3.1, 4).x + damp * 0.3 - 0.1);
    color = mix(color, vec3<f32>(0.090, 0.110, 0.045), moss * damp * 0.8);
    return matt(color, coarse.yz * 0.035);
}

fn felt(s: Spot) -> Surface {
    let strip = floor(s.p.x);
    let x = fract(s.p.x);
    let own = hash_cell(vec2<f32>(strip, 4.0)).x;
    let grit = layers(s.p * 70.0, s.px * 70.0, 2);
    let wide = layers(s.p * 0.6, s.px * 0.6, 5).x;
    let wave = 0.012 * bumps(vec2<f32>(s.p.y * 1.3, strip)).x;
    let lap = band(x, 0.05 + wave, 0.085 + wave, s.px);
    var out = glossy(tone(s, 0.45 + (own - 0.5) * 0.3 + wide * 0.6 + grit.x * 0.45), grit.yz * 0.004, 0.05, 6.0);
    out.color *= 1.0 - 0.55 * lap;
    out.slope.x -= lap * 0.5;
    // Puddles dried to pale rims; seams mended with tar.
    let pool = layers(s.p * 0.35 + 7.0, s.px * 0.35, 4).x;
    out.color = mix(out.color, s.light * 1.5, 0.35 * band(pool, 0.16, 0.20, s.px * 0.5 + 0.02));
    let tar = smoothstep(0.09, 0.04, abs(x - 0.07 - wave))
        * smoothstep(0.12, 0.22, bumps(vec2<f32>(s.p.y * 0.5, strip * 7.0)).x + grit.x * 0.1);
    out.color = mix(out.color, vec3<f32>(0.018, 0.018, 0.020), tar * 0.8);
    out.gloss = mix(out.gloss, 0.09, tar);
    return out;
}

fn brick(s: Spot) -> Surface {
    let size = vec2<f32>(0.26, 0.077);
    let row = floor(s.p.y / size.y);
    let q = vec2<f32>(s.p.x + fract(row * 0.5) * size.x, s.p.y) / size;
    let id = hash_cell(vec2<f32>(floor(q.x), row));
    let edge = edge_of(fract(q) * size, vec2<f32>(0.0), size);
    let rough = layers(s.p * 45.0 + id * 9.0, s.px * 45.0, 3);
    let mortar = below(edge.x, 0.006, s.px);
    let color = tone(s, 0.15 + id.x * 0.75 + rough.x * 0.35);
    let slope = rough.yz * 0.006 + edge.yz * band(edge.x, 0.004, 0.011, s.px) * 0.8;
    return matt(mix(color, vec3<f32>(0.34, 0.33, 0.30) * (1.0 + rough.x * 0.4), mortar), slope * (1.0 - mortar));
}

fn slats(s: Spot) -> Surface {
    let along = s.size.x > s.size.y;
    let p = select(s.p.yx, s.p, along);
    let pitch = 0.094;
    let row = floor(p.y / pitch);
    let y = p.y - row * pitch;
    let g = grain(p, s.px, row * 0.37 + s.seed.x);
    let gap = below(min(y, pitch - y), 0.007, s.px);
    let worn = smoothstep(0.10, 0.24, layers(vec2<f32>(p.x * 3.0, p.y * 12.0) + s.seed * 9.0, s.px * 12.0, 4).x + spread(s.wear, 0.12));
    let paint = tone(s, 0.6 + g * 0.25);
    let wood = s.first * (0.75 + g * 0.5);
    var slope = vec2<f32>(0.0, g * 0.08 + (band(y, 0.0, 0.014, s.px) - band(y, pitch - 0.014, pitch, s.px)) * 0.7);
    if !along { slope = slope.yx; }
    return glossy(mix(paint, wood, worn) * (1.0 - 0.85 * gap), slope, 0.12 * (1.0 - worn), 20.0);
}

fn metal(s: Spot) -> Surface {
    let spangle = pebble(s.p * 38.0);
    let wide = layers(s.p * 2.3 + s.seed * 9.0, s.px * 2.3, 5).x;
    let k = keep(s.px, 0.03);
    let rust = smoothstep(0.17, 0.32, wide + spread(s.wear, 0.12));
    let color = tone(s, 0.5 + (spangle.id.x - 0.5) * 0.35 * k + wide * 0.4);
    return glossy(mix(color, vec3<f32>(0.20, 0.085, 0.035), rust * 0.8), vec2<f32>(0.0), 0.35 * (1.0 - rust), 24.0);
}

// Glazed tiles of 44 x 31 cm. Where they have come off, the mortar shows.
fn ceramic(s: Spot) -> Surface {
    let size = vec2<f32>(0.4375, 0.3125);
    let cell = floor(s.p / size);
    let id = hash_cell(cell + floor(s.seed * 70.0));
    let edge = edge_of(fract(s.p / size) * size, vec2<f32>(0.0), size);
    let joint = below(edge.x, 0.004, s.px);
    let wide = layers(s.p * 0.5, s.px * 0.5, 5).x;
    let glaze = layers(s.p * 4.0 + id * 30.0, s.px * 4.0, 3);
    let k = keep(s.px, 0.5);
    let streak = bumps(vec2<f32>(s.p.x * 5.0, s.p.y * 0.3)).x;
    var color = tone(s, 0.80 + (id.x - 0.5) * 0.30 * k + wide * 0.25 * stained(s.wear) + glaze.x * 0.06);
    color *= 1.0 - 0.12 * s.wear * smoothstep(0.15, 0.9, streak);
    var out = glossy(color, edge.yz * band(edge.x, 0.004, 0.014, s.px) * 0.5 + (glaze.yz * 0.006 + (id - 0.5) * 0.018) * k, 0.45, 46.0);
    out.color = mix(out.color, s.dark * 0.55, joint * 0.7);
    let patches = layers((cell + 0.5) * size * 0.55 + 7.0, 0.0, 4).x + (id.y - 0.5) * 0.18 + spread(s.wear, 0.10);
    let gone = step(0.60, patches);
    let mortar = s.first * (0.75 + 0.5 * layers(s.p * 6.0, s.px * 6.0, 4).x);
    out.color = mix(out.color, mortar, gone);
    out.gloss *= (1.0 - joint) * (1.0 - gone);
    out.slope = mix(out.slope, edge.yz * band(edge.x, 0.0, 0.02, s.px) * 0.4, gone);
    return out;
}

// Sheets folded together along seams that run up a slope. Copper turns green, paint rusts.
fn seamed(s: Spot) -> Surface {
    let pitch = 0.625;
    let x = (fract(s.p.x / pitch) - 0.5) * pitch;
    let off = pitch * 0.5 - abs(x);
    let id = hash_cell(vec2<f32>(floor(s.p.x / pitch), floor(s.p.y / 1.9)));
    let seam = below(off, 0.018, s.px);
    // Cross joints, and the sheets between them not quite flat.
    let joint = below(abs(fract(s.p.y / 1.9) - 0.5) * 1.9, 0.006, s.px);
    let dents = layers(s.p * 1.3 + id * 20.0, s.px * 1.3, 3);
    let wide = layers(s.p * vec2<f32>(0.9, 0.5), s.px * 0.9, 5).x;
    let run = bumps(vec2<f32>(s.p.x * 9.0, s.p.y * 0.4)).x;
    let level = 0.5 + (id.x - 0.5) * 0.20 + wide * 0.45 * stained(s.wear) - run * 0.10 * s.wear;
    let side = sign(x) * band(off, 0.010, 0.030, s.px);
    var out = glossy(tone(s, level) * (1.0 - 0.45 * joint) * (1.0 - 0.35 * band(off, 0.018, 0.04, s.px)), vec2<f32>(-side * 0.8, 0.0) + dents.yz * 0.010, 0.22, 20.0);
    out.color = mix(out.color, s.light, seam * 0.5);
    if s.details.x < 0.5 {
        let rust = rusty(s.p, s.px, -0.04 + spread(s.wear, 0.08));
        out.color = mix(out.color, vec3<f32>(0.20, 0.085, 0.035), rust * 0.8);
        out.gloss *= 1.0 - rust;
    }
    return out;
}

fn sheet(s: Spot) -> Surface {
    let p = s.p;
    let turns = 6.2832 / 0.11;
    let k = keep(s.px, 0.11);
    // Flattened waves, as rolled.
    let wave = sin(p.x * turns);
    let slope = cos(p.x * turns) * (1.0 - 0.6 * wave * wave);
    let rail = max(below(s.size.y - p.y, 0.045, s.px), below(p.y, 0.035, s.px));
    let wide = layers(p * 1.5 + s.seed * 30.0, s.px * 1.5, 5).x;
    var out = glossy(tone(s, 0.62 + wide * 0.45 + wave * 0.10 * k), vec2<f32>(slope * 0.85 * k, 0.0), 0.16, 18.0);
    let low = smoothstep(0.30, 0.0, p.y) * 0.22 + smoothstep(0.10, 0.0, s.size.y - p.y) * 0.10;
    let rust = rusty(p + s.seed * 30.0, s.px, low - 0.06 + spread(s.wear, 0.10));
    let run = smoothstep(0.35, 1.0, bumps(vec2<f32>(p.x * 19.0, p.y * 1.1) + s.seed * 30.0).x) * 0.35 * s.wear;
    let brown = mix(vec3<f32>(0.24, 0.095, 0.035), vec3<f32>(0.11, 0.045, 0.025), 0.5 + wide);
    out.color = mix(out.color, s.dark * 0.9, rail * 0.8);
    out.slope = mix(out.slope, vec2<f32>(0.0), rail);
    out.color = mix(out.color, brown, max(rust, run * smoothstep(0.9, 0.2, p.y)) * 0.85);
    out.gloss *= 1.0 - rust;
    // Screws at the rails.
    let nail = length(vec2<f32>((fract(p.x / 0.33) - 0.5) * 0.33, min(p.y - 0.07, 0.0) + max(p.y - s.size.y + 0.08, 0.0) + select(0.0, 9.0, p.y > 0.08 && p.y < s.size.y - 0.09)));
    out.color *= 1.0 - 0.5 * below(nail, 0.007, s.px) * keep(s.px, 0.02);
    return out;
}

// The front door of a flat: quilted (detail 0), hardboard (1) or timber with a mail slot (2).
fn flat_door(s: Spot) -> Surface {
    if s.details.x > 0.5 {
        return flush_door(s);
    }
    // Vinyl over wadding, held by tacks on a lattice.
    let p = s.p - vec2<f32>(s.size.x * 0.5, 0.0);
    let q = vec2<f32>(p.x + p.y, p.x - p.y) / 0.22;
    let cell = abs(fract(q) - 0.5);
    let away = min(0.5 - cell.x, 0.5 - cell.y);
    let toward = sign(fract(q) - 0.5);
    var lean = vec2<f32>(0.0);
    if cell.x > cell.y { lean = vec2<f32>(toward.x, toward.x); } else { lean = vec2<f32>(toward.y, -toward.y); }
    let puff = smoothstep(0.30, 0.0, away);
    let wrinkle = layers(s.p * 17.0, s.px * 17.0, 3);
    var out = glossy(tone(s, 0.25 + wrinkle.x * 0.15), -lean * puff * 0.55 + wrinkle.yz * 0.012, 0.35, 30.0);
    out.color *= 1.0 - 0.45 * smoothstep(0.06, 0.0, away);
    let tack = below(length(fract(q + 0.5) - 0.5) * 0.22, 0.011, s.px);
    out.color = mix(out.color, vec3<f32>(0.55, 0.40, 0.16), tack);
    return out;
}

// A flush leaf, with a spy hole; the timber one also with a mail slot.
fn flush_door(s: Spot) -> Surface {
    let g = grain(vec2<f32>(s.p.y, s.p.x), s.px, s.seed.x);
    let timber = s.details.x > 1.5;
    let level = select(0.30 + g * 0.08, 0.45 + g * 0.30, timber);
    let edge = edge_of(s.p, vec2<f32>(0.0), s.size);
    var out = glossy(tone(s, level), edge.yz * band(edge.x, 0.0, 0.012, s.px) * 0.6, select(0.10, 0.22, timber), 24.0);
    let spy = length(s.p - vec2<f32>(s.size.x * 0.5, 1.55));
    out.color = mix(out.color, s.second * 0.7, below(spy, 0.012, s.px));
    if timber {
        let slot = edge_of(s.p, vec2<f32>(s.size.x * 0.5 - 0.15, 1.0), vec2<f32>(s.size.x * 0.5 + 0.15, 1.05));
        out.color = mix(out.color, vec3<f32>(0.05), below(-slot.x, 0.0, s.px));
        out.color = mix(out.color, s.second * 0.8, band(-slot.x, 0.0, 0.012, s.px));
    }
    let knob = length(s.p - vec2<f32>(s.size.x - 0.08, 0.98));
    out.color = mix(out.color, s.second, below(knob, 0.026, s.px));
    return out;
}

fn room_door(s: Spot) -> Surface {
    let middle = s.size.y * 0.46;
    let low = vec2<f32>(0.13, select(0.18, middle + 0.07, s.p.y > middle));
    let high = vec2<f32>(s.size.x - 0.13, select(middle - 0.07, s.size.y - 0.14, s.p.y > middle));
    let edge = edge_of(s.p, low, high);
    var out = glossy(painted_wood(s, 0.5), vec2<f32>(0.0), 0.16, 30.0);
    out.slope = edge.yz * (band(edge.x, 0.030, 0.060, s.px) - band(edge.x, 0.0, 0.020, s.px)) * 0.9;
    let knob = length(s.p - vec2<f32>(s.size.x - 0.07, 0.98));
    out.color = mix(out.color, s.first, below(knob, 0.024, s.px));
    return out;
}

// Stone chips in polished cement.
fn terrazzo(s: Spot) -> Surface {
    let chip = pebble(s.p * 58.0);
    let k = keep(s.px, 0.02);
    let wide = layers(s.p * 1.4, s.px * 1.4, 5).x;
    let base = tone(s, 0.40 + wide * 0.5);
    var stone = mix(vec3<f32>(0.55, 0.53, 0.48), vec3<f32>(0.13, 0.12, 0.12), step(0.62, chip.id.x));
    stone = mix(stone, vec3<f32>(0.35, 0.16, 0.10), step(0.85, chip.id.x));
    let shown = below(chip.dist, 0.18 + 0.26 * chip.id.y, s.px * 58.0);
    let color = mix(mix(base, base * 1.12, 0.4), mix(base, stone, shown), k);
    return glossy(color, vec2<f32>(0.0), 0.14, 40.0);
}

// Whitewash: brushed on in layers, with hairline cracks.
fn whitewash(p: vec2<f32>, px: f32, color: vec3<f32>, wear: f32) -> Surface {
    let wide = layers(p * 0.9, px * 0.9, 5);
    let brush = bumps(vec2<f32>(p.x * 4.0 + p.y * 1.5, p.y * 48.0)).x * keep(px, 0.03);
    let line = abs(layers(p * 0.45 + 21.0, px * 0.45, 5).x);
    let crack = (1.0 - smoothstep(0.0, 0.0022 + px * 0.5, line)) * keep(px, 0.05) * smoothstep(0.05, 0.2, wide.x);
    return matt(color * (1.02 + wide.x * 0.14 * stained(wear) + brush * 0.025) * (1.0 - 0.4 * min(wear, 1.6) * crack), wide.yz * 0.012);
}

fn stair(s: Spot, level: bool, down: bool) -> Surface {
    if down {
        return whitewash(s.p, s.px, s.first, s.wear);
    }
    if level {
        return terrazzo(s);
    }
    let wide = layers(s.p * 5.0, s.px * 5.0, 4);
    let nose = below(s.size.y - s.p.y, 0.02, s.px);
    return matt(tone(s, 0.35 + wide.x * 0.5 + nose * 0.5), vec2<f32>(0.0, -0.5 * nose) + wide.yz * 0.02);
}

// The skirting board in front of a wall.
fn skirted(wall: Surface, s: Spot, wood: vec3<f32>) -> Surface {
    let board = below(s.p.y, 0.09, s.px);
    let lip = band(s.p.y, 0.070, 0.09, s.px);
    var out = wall;
    let line = band(s.p.y, 0.09, 0.094, s.px);
    out.color = mix(out.color * (1.0 - 0.5 * line), wood * (0.62 + 0.4 * grain(s.p, s.px, 0.7)), board);
    out.slope = mix(out.slope, vec2<f32>(0.0, -0.9 * lip), board);
    out.gloss = mix(out.gloss, 0.18, board);
    return out;
}

fn wallpaper(s: Spot) -> Surface {
    let p = s.p;
    let sheet_number = floor(p.x / 0.53);
    let seam = below(abs(fract(p.x / 0.53) - 0.5) * -0.53 + 0.265, 0.0012, s.px);
    let fade = layers(p * 0.7 + s.seed * 9.0, s.px * 0.7, 4).x;
    let fibre = layers(p * 90.0, s.px * 90.0, 2).x;
    let ground = tone(s, 0.86 + fade * 0.25);
    let ink = s.dark * 1.15;
    var mark = 0.0;
    if s.details.x < 0.5 {
        let x = fract(p.x / 0.1325) * 0.1325;
        mark = 0.45 * band(x, 0.02, 0.065, s.px) + band(x, 0.074, 0.078, s.px) + band(x, 0.007, 0.011, s.px);
    } else if s.details.x < 1.5 {
        let q = p / 0.1325;
        let d = abs(fract(q) - 0.5);
        let lattice = abs(d.x + d.y - 0.5) * 0.1325;
        mark = 0.8 * below(lattice, 0.0035, s.px);
        mark += below(length(fract(q + 0.5) - 0.5) * 0.1325, 0.011, s.px);
        mark += 0.55 * below(abs(length(fract(q) - 0.5) * 0.1325 - 0.022), 0.004, s.px);
    } else if s.details.x > 4.5 {
        // Plain: white woodchip paper, or paint.
        mark = 0.0;
    } else if s.details.x > 3.5 {
        // Rings of the 1970s, every other row shifted.
        let row = floor(p.y / 0.2);
        let q = vec2<f32>(fract(p.x / 0.2 + 0.5 * fract(row * 0.5) * 2.0) - 0.5, fract(p.y / 0.2) - 0.5) * 0.2;
        let r = length(q);
        mark = band(r, 0.045, 0.075, s.px) + 0.6 * below(r, 0.022, s.px);
    } else if s.details.x > 2.5 {
        // Large flowers, every other row shifted.
        let row = floor(p.y / 0.4);
        let q = vec2<f32>(fract(p.x / 0.4 + 0.5 * fract(row * 0.5) * 2.0) - 0.5, fract(p.y / 0.4) - 0.5) * 0.4;
        let r = length(q);
        let turn = atan2(q.y, q.x);
        let petals = below(r, 0.07 + 0.05 * cos(turn * 5.0), s.px);
        mark = petals * (0.7 + 0.3 * smoothstep(0.0, 0.1, r)) - 0.5 * below(r, 0.025, s.px);
        mark += 0.5 * band(abs(q.x - q.y * 0.6), 0.0, 0.004, s.px) * step(0.1, -q.y) * step(-0.2, q.y);
    } else {
        // Sprigs, shifted in every other row.
        let row = floor(p.y / 0.16);
        let q = vec2<f32>(fract(p.x / 0.1767 + 0.5 * fract(row * 0.5) * 2.0) - 0.5, fract(p.y / 0.16) - 0.5) * 0.17;
        let r = length(q - vec2<f32>(0.0, 0.018));
        let turn = atan2(q.y - 0.018, q.x);
        mark = below(r, 0.018 + 0.008 * cos(turn * 5.0), s.px) * 0.85;
        mark -= 0.6 * below(r, 0.006, s.px);
        mark += 0.9 * band(q.x + 0.15 * q.y, -0.0018, 0.0018, s.px) * band(q.y, -0.05, 0.0, s.px);
        let leaf_at = abs(q - vec2<f32>(0.014, -0.026));
        mark += 0.7 * below(leaf_at.x * 0.7 + leaf_at.y * 1.6, 0.011, s.px);
    }
    // Faded: the print bleaches towards the paper, which yellows.
    let faded = s.details.y > 0.5;
    let ink_share = select(0.55, 0.25, faded);
    var color = mix(ground, ink, clamp(mark, 0.0, 1.0) * ink_share) * (1.0 + fibre * 0.06);
    if faded {
        color = mix(color, vec3<f32>(0.62, 0.55, 0.40), 0.12 + 0.12 * fade);
    }
    if s.details.x > 4.5 {
        // Woodchips under the paint.
        let chip = pebble(p * 140.0);
        color *= 1.0 - 0.05 * below(chip.dist, 0.3, s.px * 140.0) * keep(s.px, 0.004);
    }
    let dirt = 1.0 - 0.12 * s.wear * smoothstep(1.4, 0.2, p.y) * smoothstep(0.0, 0.5, fade + 0.2);
    let wall = matt(color * dirt * (1.0 - 0.3 * seam) * (0.985 + 0.03 * fract(sheet_number * 0.37)), vec2<f32>(0.0));
    return skirted(wall, s, s.first);
}

fn tiles(s: Spot) -> Surface {
    let top = select(s.details.x / 16.0, 99.0, s.details.x > 250.0);
    if s.p.y > top {
        var above = whitewash(s.p, s.px, s.first, s.wear);
        above.gloss = 0.08;
        above.sharp = 12.0;
        return above;
    }
    // Small, large, or upright plastic panels.
    let size = select(select(vec2<f32>(0.15), vec2<f32>(0.30), s.details.y > 0.5), vec2<f32>(0.25, 99.0), s.details.y > 1.5);
    let q = s.p / size;
    let id = hash_cell(floor(q) + floor(s.seed * 70.0));
    let edge = edge_of(fract(q) * size, vec2<f32>(0.0), size);
    let joint = below(edge.x, 0.0018, s.px);
    let glaze = layers(s.p * 5.0 + id * 30.0, s.px * 5.0, 3);
    let color = tone(s, 0.78 + (id.x - 0.5) * 0.22 + glaze.x * 0.12);
    var out = glossy(color, edge.yz * band(edge.x, 0.0018, 0.007, s.px) * 0.7 + glaze.yz * 0.004 + (id - 0.5) * 0.02, 0.5, 60.0);
    out.color = mix(out.color, vec3<f32>(0.30, 0.29, 0.26), joint * 0.8);
    out.gloss *= 1.0 - joint;
    return out;
}

fn oil_paint(s: Spot) -> Surface {
    // Landings repeat every storey; below the ground floor it is paint all the way.
    let y = s.p.y;
    if s.details.x < 0.5 {
        // No dado: the wash all the way up.
        return whitewash(s.p, s.px, s.second, s.wear);
    }
    let wobble = 0.004 * bumps(vec2<f32>(s.p.x * 3.0, 1.0)).x;
    let edge = s.details.x / 16.0 + wobble;
    let sag = layers(s.p * 3.2, s.px * 3.2, 5);
    let chip = smoothstep(0.37, 0.385, layers(s.p * 4.4 + 60.0, s.px * 4.4, 6).x + 0.08 * smoothstep(0.5, 0.0, y) + spread(s.wear, 0.09));
    var paint = glossy(tone(s, 0.52 + sag.x * 0.35 * stained(s.wear)), sag.yz * 0.016, 0.42, 34.0);
    paint.color = mix(paint.color, s.second * 0.8, chip * 0.85);
    paint.slope *= 1.0 - chip;
    paint.gloss *= 1.0 - chip;
    let white = whitewash(s.p, s.px, s.second, s.wear);
    let upper = below(edge, y, s.px);
    let line = band(y, edge - 0.012, edge + 0.018, s.px);
    var out = paint;
    out.color = mix(mix(paint.color, white.color, upper), s.first * 0.9, line);
    out.slope = mix(paint.slope, white.slope, upper);
    out.gloss = paint.gloss * (1.0 - upper);
    return out;
}

fn parquet(s: Spot) -> Surface {
    let size = 0.42;
    let block = floor(s.p / size);
    let turned = fract((block.x + block.y) * 0.5) > 0.25;
    let inner = s.p - block * size;
    // `x` along the staves, `y` across.
    let q = select(inner.xy, inner.yx, turned);
    let stave = floor(q.y / (size / 6.0));
    let across = q.y - stave * size / 6.0;
    let id = hash_cell(block * 7.0 + vec2<f32>(stave, 2.0));
    let g = grain(q + id * 9.0, s.px, id.y);
    let joint = below(min(min(across, size / 6.0 - across), min(q.x, size - q.x)), 0.0012, s.px);
    let worn = layers(s.p * 0.8, s.px * 0.8, 4).x;
    let color = tone(s, 0.42 + (id.x - 0.5) * 0.55 + g * 0.35) * (1.0 + worn * 0.15 * stained(s.wear));
    return glossy(color * (1.0 - 0.7 * joint), (id - 0.5) * 0.012, 0.30 * (0.8 + worn), 36.0);
}

// Small tiles in a check (detail 0), or large ones of the first accent (1).
fn tile_floor(s: Spot) -> Surface {
    let large = s.details.x > 0.5;
    let pitch = select(0.10, 0.33, large);
    let q = floor(s.p / pitch);
    let id = hash_cell(q);
    let edge = edge_of(fract(s.p / pitch) * pitch, vec2<f32>(0.0), vec2<f32>(pitch));
    let joint = below(edge.x, 0.0016, s.px);
    let dark = fract((q.x + q.y) * 0.5) < 0.25 && !large;
    var color = select(select(s.medium, s.first, large), s.first * 0.8, dark) * (0.9 + 0.2 * id.x);
    color *= 1.0 + 0.2 * layers(s.p * 8.0, s.px * 8.0, 3).x;
    return glossy(mix(color, vec3<f32>(0.16, 0.15, 0.13), joint * 0.85), edge.yz * band(edge.x, 0.0016, 0.005, s.px) * 0.5, 0.35 * (1.0 - joint), 50.0);
}

// Diamonds (detail 0), speckles (1), or square tiles (2).
fn linoleum(s: Spot) -> Surface {
    let pitch = 0.25;
    let q = s.p / pitch;
    let f = abs(fract(q) - 0.5);
    var diamond = below((f.x + f.y - 0.22) * pitch, 0.0, s.px);
    var line = below(abs(f.x + f.y - 0.5) * pitch, 0.004, s.px);
    let speck = layers(s.p * 60.0, s.px * 60.0, 2).x;
    let worn = layers(s.p * 0.9, s.px * 0.9, 5).x;
    if s.details.x > 1.5 {
        diamond = 0.0;
        line = -0.6 * below((0.5 - max(f.x, f.y)) * pitch, 0.003, s.px);
    } else if s.details.x > 0.5 {
        diamond = 0.6 * smoothstep(0.1, 0.4, layers(s.p * 14.0, s.px * 14.0, 3).x);
        line = 0.0;
    }
    let color = tone(s, 0.72 - diamond * 0.45 - line * 0.5 + speck * 0.25 + worn * 0.3);
    return glossy(color, vec2<f32>(0.0), 0.22, 30.0);
}

// Herringbone parquet: staves of 7 by 42 cm, at right angles in columns.
fn herringbone(s: Spot) -> Surface {
    let w = 0.07;
    let len = 0.42;
    let column = floor(s.p.x / (len * 0.7071));
    let flip = select(1.0, -1.0, fract(column * 0.5) > 0.25);
    let r = vec2<f32>(s.p.x * flip + s.p.y, s.p.y - s.p.x * flip) * 0.7071;
    let stave = floor(vec2<f32>(r.x / len + floor(r.y / w) * 0.1667, r.y / w));
    let id = hash_cell(stave + vec2<f32>(column * 13.0, 0.0));
    let inner = vec2<f32>(fract(r.x / len + floor(r.y / w) * 0.1667) * len, fract(r.y / w) * w);
    let joint = below(min(min(inner.x, len - inner.x), min(inner.y, w - inner.y)), 0.0012, s.px);
    let g = grain(inner + id * 9.0, s.px, id.y);
    let worn = layers(s.p * 0.8, s.px * 0.8, 4).x;
    let color = tone(s, 0.40 + (id.x - 0.5) * 0.5 + g * 0.35) * (1.0 + worn * 0.15 * stained(s.wear));
    return glossy(color * (1.0 - 0.7 * joint), (id - 0.5) * 0.012, 0.32 * (0.8 + worn), 36.0);
}

// Tatami: mats of 0.9 by 1.8 m in offset rows, dark cloth along their long sides, the rush across.
fn tatami(s: Spot) -> Surface {
    let row = floor(s.p.y / 0.9);
    let x = s.p.x + fract(row * 0.5) * 1.8;
    let inner = vec2<f32>(fract(x / 1.8) * 1.8, s.p.y - row * 0.9);
    let id = hash_cell(vec2<f32>(floor(x / 1.8), row));
    let rush = bumps(vec2<f32>(inner.x * 160.0, inner.y * 3.0)).x * keep(s.px, 0.006);
    let sun = layers(s.p * 0.5, s.px * 0.5, 3).x;
    var color = tone(s, 0.55 + (id.x - 0.5) * 0.25 + rush * 0.12 + sun * 0.2);
    let cloth = below(min(inner.y, 0.9 - inner.y), 0.03, s.px);
    let end = below(min(inner.x, 1.8 - inner.x), 0.002, s.px);
    color = mix(color * (1.0 - 0.5 * end), s.first * 0.6, cloth);
    return matt(color, vec2<f32>(rush * 0.08, 0.0) * (1.0 - cloth));
}

// Laminate: planks of 19 by 128 cm, each row shifted, printed with a wood grain.
fn laminate(s: Spot) -> Surface {
    let size = vec2<f32>(1.28, 0.19);
    let row = floor(s.p.y / size.y);
    let x = s.p.x + fract(row * 0.37) * size.x;
    let inner = vec2<f32>(fract(x / size.x) * size.x, s.p.y - row * size.y);
    let id = hash_cell(vec2<f32>(floor(x / size.x), row));
    let g = grain(inner + id * 9.0, s.px, id.y);
    let joint = below(min(min(inner.x, size.x - inner.x), min(inner.y, size.y - inner.y)), 0.001, s.px);
    let color = tone(s, 0.55 + (id.x - 0.5) * 0.18 + g * 0.25);
    return glossy(color * (1.0 - 0.5 * joint), vec2<f32>(0.0), 0.35, 40.0);
}

// The casing of an outdoor unit; on the side with the fan a grille of wire rings before it.
fn cooler(s: Spot) -> Surface {
    let wide = layers(s.p * 4.0 + s.seed * 9.0, s.px * 4.0, 4).x;
    let edge = edge_of(s.p, vec2<f32>(0.0), s.size);
    var out = glossy(tone(s, 0.72 + wide * 0.5 * stained(s.wear)), edge.yz * below(edge.x, 0.012, s.px) * -0.8, 0.14, 20.0);
    let rust = rusty(s.p + s.seed * 30.0, s.px, smoothstep(0.12, 0.0, s.p.y) * 0.15 - 0.06 + spread(s.wear, 0.08));
    out.color = mix(out.color, vec3<f32>(0.24, 0.095, 0.035), rust * 0.8);
    if s.details.x < 0.5 { return out; }
    let reach = s.size.y * 0.5;
    let off = s.p - vec2<f32>(reach);
    let away = length(off);
    let fan = below(away, reach - 0.035, s.px);
    let wire = max(
        below(abs(fract(away / 0.032) - 0.5) * 0.032, 0.005, s.px),
        max(below(away, 0.05, s.px), below(min(abs(off.x), abs(off.y)), 0.006, s.px)),
    );
    out.color = mix(out.color, mix(vec3<f32>(0.015), s.first * 0.8, wire), fan);
    out.gloss *= 1.0 - fan;
    return out;
}

// Cloth hanging from a pole, in folds that get deeper towards its lower hem.
fn laundry(s: Spot) -> Surface {
    let sway = bumps(vec2<f32>(s.p.x * 4.0, s.p.y * 1.5) + s.seed * 30.0);
    let turn = s.p.x * 40.0 + sway.x * 3.0;
    let k = keep(s.px, 0.15) * smoothstep(0.0, 0.3, s.size.y - s.p.y);
    let hem = band(s.p.y, 0.02, 0.026, s.px);
    let color = tone(s, 0.62 + 0.16 * sin(turn) * k) * (1.0 - 0.3 * hem);
    return matt(color, vec2<f32>(cos(turn) * 0.35 * k, 0.0));
}

// `kind` is the number of a `Pattern`, `up` how far the surface faces upwards.
fn surface(s: Spot, kind: i32, up: f32) -> Surface {
    switch kind {
        case 1: { return panel(s); }
        case 2: { return concrete(s); }
        case 3: { return plinth(s); }
        case 4: { return felt(s); }
        case 5: { return brick(s); }
        case 6: { return slats(s); }
        case 7: { return metal(s); }
        case 8: { return sheet(s); }
        case 13: { return flat_door(s); }
        case 14: { return room_door(s); }
        case 15: { return stair(s, up > 0.5, up < -0.5); }
        case 16: { return wallpaper(s); }
        case 17: { return tiles(s); }
        case 18: { return oil_paint(s); }
        case 19: { return whitewash(s.p, s.px, s.light, s.wear); }
        case 20: { return parquet(s); }
        case 21: { return tile_floor(s); }
        case 22: { return linoleum(s); }
        case 24: { return mosaic(s); }
        case 25: { return stucco(s); }
        case 26: { return stone(s); }
        case 27: { return cabin(s); }
        case 28: { return seamed(s); }
        case 30: { return ceramic(s); }
        case 31: { return cooler(s); }
        case 32: { return laundry(s); }
        case 33: { return herringbone(s); }
        case 34: { return tatami(s); }
        case 35: { return laminate(s); }
        default: { return matt(painted_wood(s, 0.4), vec2<f32>(0.0)); }
    }
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let drawn = draw(in);
    if !is_there(in, pattern(in.clip.xy)) {
        discard;
    }
    return vec4<f32>(drawn.rgb, 1.0);
}
