// The surfaces of the detailed look one can see through: windows, street doors, railings.

@vertex
fn vs_main(in: MeshVertexIn) -> VsOut {
    var out = mesh_vertex(in);
    // Not a colour: keep it from being converted.
    out.color = carried(in);
    out.params = colours(in);
    out.color.x += 0.5 * in.inst_color.x;
    return out;
}

fn bars(s: Spot) -> Surface {
    let banister = s.details.x > 0.5;
    if s.size.y < 0.1 {
        // The rail from above.
        return glossy(s.first * select(1.0, 0.8 + 0.5 * grain(s.p, s.px, 0.3), banister), vec2<f32>(0.0), 0.2, 24.0);
    }
    let pitch = 0.125;
    let off = (fract(s.p.x / pitch) - 0.5) * pitch;
    let width = 0.009;
    let bar = band(off, -width, width, s.px);
    let height = select(0.045, 0.055, banister);
    let rail = below(s.size.y - s.p.y, height, s.px);
    let foot = select(band(s.p.y, 0.05, 0.085, s.px), 0.0, banister);
    let flat_part = max(rail, foot);
    var out = glossy(tone(s, 0.6), vec2<f32>(-clamp(off / width, -0.95, 0.95) * 1.6, 0.0), 0.2, 24.0);
    let across = (s.size.y - s.p.y) / height - 0.5;
    out.slope = mix(out.slope, vec2<f32>(0.0, clamp(across, -0.5, 0.5) * 2.2), flat_part);
    let rust = rusty(s.p + s.seed * 30.0, s.px, 0.02 + spread(s.wear, 0.10));
    out.color = mix(out.color, vec3<f32>(0.20, 0.085, 0.035), rust * 0.8);
    if banister {
        out.color = mix(s.dark * 0.5, s.first * (0.8 + 0.5 * grain(vec2<f32>(s.p.x, s.size.y - s.p.y), s.px, 0.3)), rail);
    }
    out.cover = max(bar, flat_part);
    return out;
}

// The room behind a window, seen along the gaze through the glass: an empty box with a floor,
// a ceiling and papered walls. Its light is what the window lets in, or that of its lamp, which gets
// everywhere but through the doorway. Where the window has the box of its real room, that and the
// colours of the room, see `behind.wgsl`.
fn room_behind(s: Spot) -> vec3<f32> {
    let is_lit = any(s.lamp > vec3<f32>(0.0));
    // Seen steeply from below, the room without a box does.
    let shown = select(0.0, room_shown(-s.eye.y / max(s.eye.z, 0.08)), s.room > 0);
    if shown >= 1.0 {
        return room_boxed(s, is_lit);
    }
    let plain = room_plain(s, is_lit);
    if shown > 0.0 {
        return mix(plain, room_boxed(s, is_lit), shown);
    }
    return plain;
}

// The room of `s` in its box, see `behind.wgsl`.
fn room_boxed(s: Spot, is_lit: bool) -> vec3<f32> {
    // In units, as the box.
    let p = vec3<f32>(s.p * 16.0, 0.0);
    let seen = room_seen(room_box(s.room), p, vec3<f32>(-s.eye.xy, max(s.eye.z, 0.08)));
    // As dim as the rooms without boxes by day.
    return seen.rgb * select(0.32, 1.4 - 0.4 * seen.a, is_lit);
}

// The room of `s` without a box: whitewashed for a stairwell, else the same box for every window.
fn room_plain(s: Spot, is_lit: bool) -> vec3<f32> {
    if is_lit && s.details.y > 3.5 {
        // A stairwell is whitewashed.
        return vec3<f32>(0.40 + 0.12 * smoothstep(0.0, s.size.y, s.p.y));
    }
    let dir = vec3<f32>(-s.eye.xy, max(s.eye.z, 0.08));
    let low = vec2<f32>(-0.7 - s.seed.x, -0.88);
    let high = vec2<f32>(s.size.x + 0.5 + s.seed.y, s.size.y + 0.32);
    let depth = 4.2;
    let wall = select(low, high, dir.xy > vec2<f32>(0.0));
    let steps = (wall - s.p) / (dir.xy + select(vec2<f32>(-1e-4), vec2<f32>(1e-4), dir.xy > vec2<f32>(0.0)));
    let back = depth / dir.z;
    let t = min(min(steps.x, steps.y), back);
    let hit = vec3<f32>(s.p, 0.0) + dir * t;
    var color = mix(vec3<f32>(0.50, 0.46, 0.38), vec3<f32>(0.40, 0.45, 0.42), s.seed.x);
    var light = 0.30;
    if t == steps.y {
        color = select(vec3<f32>(0.20, 0.115, 0.065), vec3<f32>(0.62, 0.61, 0.57), dir.y > 0.0);
        light = select(0.55, 0.36, dir.y > 0.0);
    } else if t == back {
        // A dark doorway in the back wall.
        let door = abs(hit.x - s.size.x * (0.2 + 0.6 * s.seed.y));
        light = select(0.26, 0.05, door < 0.42 && hit.y < 1.15);
    }
    if is_lit { return color * (0.25 + 1.6 * light); }
    return color * light * exp(-hit.z * 0.38);
}

// What hangs in a window: its colour, and how much it covers in alpha. `p` is the place on it.
fn curtain(s: Spot, p: vec2<f32>) -> vec4<f32> {
    let kind = s.details.y;
    let q = p + s.seed * 13.0;
    let sway = bumps(vec2<f32>(q.x * 4.0, q.y * 0.6));
    let k = keep(s.px, 0.07);
    if kind < 0.5 || kind > 3.5 {
        return vec4<f32>(0.0);
    }
    if kind < 1.5 {
        // Lace: folds, a woven border, and dots.
        let fold = 0.5 + 0.5 * sin(q.x * 70.0 + sway.x * 5.0);
        let d = fract(p * vec2<f32>(12.0, 12.0)) - 0.5;
        let dots = below(length(d), 0.16, s.px * 12.0) * keep(s.px, 0.05);
        let border = band(p.y, 0.06, 0.20, s.px);
        let weave = 0.50 + 0.16 * fold * k + 0.16 * dots + 0.22 * border;
        return vec4<f32>(s.second * (0.72 + 0.28 * fold * k), weave);
    }
    let fold = 0.5 + 0.5 * sin(q.x * 88.0 + sway.x * 4.0 + 1.2 * sin(q.x * 31.0));
    let shade = mix(0.78, 0.50 + 0.55 * fold, k);
    if kind < 2.5 {
        let side = min(p.x, s.size.x - p.x);
        // Gathered by a band below the middle.
        let waist = 0.07 * exp(-pow((p.y - s.size.y * 0.36) * 4.0, 2.0));
        let width = 0.17 + s.size.x * 0.125 + p.y * 0.05 - waist + 0.012 * sway.x;
        return vec4<f32>(s.first * shade, below(side, width, s.px));
    }
    let rod = s.size.y * 0.5;
    let hem = rod + 0.010 * sin(q.x * 44.0);
    return vec4<f32>(s.second * shade, below(p.y, hem, s.px));
}

// Panes of glass between `low` and `high`, in a frame around them.
fn glazed(s: Spot, low: vec2<f32>, high: vec2<f32>, pane: f32) -> Surface {
    let edge = edge_of(s.p, low, high);
    let frame = below(edge.x, 0.0, s.px);
    var out = glossy(painted_wood(s, s.seed.x + pane * 0.21), vec2<f32>(0.0), 0.10, 24.0);
    // The bead holding the glass, and the gap around the casement.
    out.slope -= edge.yz * band(edge.x, -0.018, 0.0, s.px) * 0.9;
    let gap = band(edge.x, -0.040, -0.034, s.px);
    out.color *= 1.0 - 0.75 * gap;

    out.glass = 1.0 - frame;
    let h = hash_cell(vec2<f32>(pane, 3.0) + floor(s.seed * 900.0)) - 0.5;
    out.tilt = h * 0.035 + bumps(s.p * 2.6 + s.seed * 40.0).yz * 0.006;
    if s.open {
        let cloth = curtain(s, s.p);
        // Lace would hide the view; leave it out like the glass.
        let hung = select(0.0, cloth.a * out.glass, s.details.y > 1.5);
        out.color = mix(out.color, cloth.rgb, out.glass);
        out.slope *= frame;
        out.gloss *= frame;
        out.cover = max(frame, hung);
        out.cloth = hung;
        out.glass = 0.0;
        return out;
    } else {
        let far = s.eye.xy / max(s.eye.z, 0.15);
        let cloth = curtain(s, s.p - far * 0.14);
        out.behind = mix(room_behind(s), cloth.rgb, cloth.a);
        out.cloth = cloth.a;
        // The frame shades the edge of what is behind it.
        out.behind *= 0.55 + 0.45 * smoothstep(0.0, 0.07, edge.x);
    }
    return out;
}

fn window(s: Spot) -> Surface {
    let vent = floor(s.details.x / 4.0);
    let parts = s.details.x - vent * 4.0;
    let each = s.size.x / parts;
    let i = clamp(floor(s.p.x / each), 0.0, parts - 1.0);
    var low = vec2<f32>(i * each + select(0.052, 0.085, i < 0.5), 0.09);
    var high = vec2<f32>((i + 1.0) * each - select(0.052, 0.085, i > parts - 1.5), s.size.y - 0.085);
    var pane = i;
    if i == vent && s.details.y < 3.5 {
        let bar = s.size.y - 0.53;
        if s.p.y > bar {
            low.y = bar + 0.045;
            pane += 7.0;
        } else {
            high.y = bar - 0.045;
        }
    }
    var out = glazed(s, low, high, pane);
    // A handle on the middle post.
    let at = abs(s.p - vec2<f32>(each * max(parts - 1.0, 1.0) - 0.0, s.size.y * 0.42));
    let handle = below(max(at.x - 0.008, at.y - 0.045), 0.0, s.px);
    out.color = mix(out.color, vec3<f32>(0.30, 0.29, 0.26), handle * step(out.glass, 0.5));
    return out;
}

// A window of many small panes, in a frame.
fn sash(s: Spot) -> Surface {
    let panes = max(floor(s.size / vec2<f32>(0.5, 0.62) + 0.5), vec2<f32>(1.0));
    let each = s.size / panes;
    let q = fract(s.p / each) * each;
    let inner = edge_of(q, vec2<f32>(0.022), each - 0.022);
    let outer = edge_of(s.p, vec2<f32>(0.06), s.size - 0.06);
    let edge = select(outer, inner, inner.x < outer.x);
    let frame = below(edge.x, 0.0, s.px);
    var out = glossy(painted_wood(s, 0.4), -edge.yz * band(edge.x, -0.018, 0.0, s.px) * 0.9, 0.10, 24.0);
    out.glass = 1.0 - frame;
    let h = hash_cell(floor(s.p / each) + floor(s.seed * 90.0)) - 0.5;
    out.tilt = h * 0.03;
    out.behind = vec3<f32>(0.030, 0.034, 0.032);
    if s.open {
        out.cover = frame;
        out.glass = 0.0;
    }
    return out;
}

fn balcony_door(s: Spot) -> Surface {
    let sill = 0.80;
    let low = vec2<f32>(0.10, sill + 0.06);
    let high = s.size - vec2<f32>(0.10, 0.09);
    if s.p.y > sill {
        return glazed(s, low, high, 0.0);
    }
    let edge = edge_of(s.p, vec2<f32>(0.11, 0.12), vec2<f32>(s.size.x - 0.11, sill - 0.05));
    var out = glossy(painted_wood(s, s.seed.y), vec2<f32>(0.0), 0.10, 24.0);
    out.slope = edge.yz * (band(edge.x, 0.0, 0.025, s.px) - band(edge.x, 0.04, 0.055, s.px)) * 0.8;
    out.color *= 1.0 - 0.35 * band(edge.x, -0.003, 0.004, s.px);
    return out;
}

fn street_door(s: Spot) -> Surface {
    if s.open {
        var gone = matt(vec3<f32>(0.0), vec2<f32>(0.0));
        gone.cover = 0.0;
        return gone;
    }
    let half_width = s.size.x * 0.5;
    let x = s.p.x - floor(s.p.x / half_width) * half_width;
    let p = vec2<f32>(x, s.p.y);
    // Tongue and groove boards.
    let board = fract(x / 0.094) * 0.094;
    let groove = below(min(board, 0.094 - board), 0.004, s.px);
    let g = grain(s.p.yx, s.px, floor(s.p.x / 0.094) * 0.31);
    let worn = smoothstep(0.22, 0.40, layers(s.p * 3.0 + s.seed * 9.0, s.px * 3.0, 5).x + smoothstep(0.35, 0.0, s.p.y) * 0.3 + spread(s.wear, 0.12));
    var out = glossy(tone(s, 0.5 + g * 0.22), vec2<f32>(0.0), 0.22, 26.0);
    out.color = mix(out.color, vec3<f32>(0.16, 0.105, 0.065) * (1.0 + g * 0.5), worn * 0.8);
    out.color *= 1.0 - 0.75 * groove;
    let gap = below(min(x, half_width - x), 0.006, s.px);
    out.color *= 1.0 - 0.9 * gap;
    // A steel plate at the foot, a pull handle, and a small pane.
    let plate = below(s.p.y, 0.22, s.px);
    out.color = mix(out.color, s.first * (0.8 + 0.3 * layers(s.p * 5.0, s.px * 5.0, 4).x), plate);
    out.gloss = mix(out.gloss, 0.4, plate);
    let grip = abs(vec2<f32>(abs(s.p.x - half_width) - 0.07, s.p.y - 1.0)) - vec2<f32>(0.011, 0.13);
    let handle = below(max(grip.x, grip.y), 0.0, s.px);
    out.color = mix(out.color, s.second * 1.3, handle);
    let edge = edge_of(p, vec2<f32>(0.14, 1.32), vec2<f32>(half_width - 0.14, 1.74));
    let pane = below(0.0, edge.x, s.px);
    out.color *= 1.0 - 0.5 * band(edge.x, -0.012, 0.0, s.px);
    out.glass = pane;
    out.behind = select(vec3<f32>(0.018, 0.024, 0.022), vec3<f32>(0.45), any(s.lamp > vec3<f32>(0.0)));
    return out;
}

// `kind` is the number of a `Pattern`, `up` how far the surface faces upwards.
fn surface(s: Spot, kind: i32, up: f32) -> Surface {
    switch kind {
        case 9: { return bars(s); }
        case 10: { return window(s); }
        case 11: { return balcony_door(s); }
        case 12: { return street_door(s); }
        case 29: { return sash(s); }
        default: { return matt(painted_wood(s, 0.4), vec2<f32>(0.0)); }
    }
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let drawn = draw(in);
    let threshold = pattern(in.clip.xy);
    if drawn.a <= threshold || !is_there(in, threshold) {
        discard;
    }
    return vec4<f32>(drawn.rgb, 1.0);
}
