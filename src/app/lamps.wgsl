// The lamps in rooms and stairwells, see `src/lamps.rs`: which are on, and how windows glow. They
// give no real light. Everything here depends only on the number of the lamp, that of the house and
// the time, so it is the same in whatever way a house is drawn. By day all are off.

// The lowest number of a stairwell. Those of living rooms are odd.
const STAIRS: i32 = 200;
// The lowest number of the lamps of corridors, which are lit all night.
const CORRIDORS: i32 = 240;

// From here on the number of a house says that all of it is dark, but for the lamp that comes on top.
const QUIET: i32 = 8192;

// Seconds between two moments at which someone may switch the lamp of a room, and the share of
// them that are on.
const EVENING: f32 = 900.0;
const AWAKE: f32 = 0.13;
// The share of living rooms with only the television on, of those that are lit.
const TELEVISION: f32 = 0.4;
// Seconds between two moments at which someone may enter a stairwell, the share of them at which
// someone does, and for how much of the time until the next one the lamps stay on.
const WALK: f32 = 64.0;
const ENTERED: f32 = 0.40;
const TIMER: f32 = 0.45;
// The share of house numbers with a failing tube. The seconds it keeps its state for at least: it takes two
// changes to flash, so it cannot do that three times per second. How many of those steps make up a spell,
// and the share of the spells in which it fails.
const FAILING: f32 = 0.03;
const STEP: f32 = 0.2;
const SPELL: u32 = 17u;
const RESTLESS: f32 = 0.5;
// The share of tubes and bulbs in corridors, on galleries and on landings that fail, and of those that
// are dead.
const TIRED: f32 = 0.08;
const DEAD: f32 = 0.05;

fn mixed(a: u32, b: u32) -> u32 {
    var h = (a ^ (a >> 16u)) * 0x85ebca6bu + b * 0x9e3779b1u;
    h = (h ^ (h >> 15u)) * 0xc2b2ae35u;
    h = (h ^ (h >> 13u)) * 0x27d4eb2fu;
    return h ^ (h >> 16u);
}

// A hash as a number from 0 to 1.
fn share_of(hash: u32) -> f32 {
    return f32(hash >> 8u) / 16777216.0;
}

// How bright a television is, 0 to 1. It changes softly and never flashes: less than once per second
// from dark to bright and back.
fn television(own: u32) -> f32 {
    let time = scene.eye_time.w * 1.6 + 20.0 * share_of(own);
    let step = u32(time);
    let change = smoothstep(0.0, 1.0, fract(time));
    return 0.45 + 0.55 * mix(share_of(mixed(own, step)), share_of(mixed(own, step + 1u)), change);
}

// What a lamp does now: 0 off, up to 1 the tone of its light, below 0 how bright a television is, and 2
// the light of a stairwell. The number of the house is negative for people who want to see nothing
// flicker.
fn lamp_state(lamp: i32, house: f32) -> f32 {
    if lamp < 1 || scene.ambient.b >= 0.15 {
        return 0.0;
    }
    let left = i32(abs(house) + 0.5) - QUIET;
    if left >= 0 {
        return select(0.0, 0.6, lamp == left);
    }
    let own = mixed(u32(lamp), u32(abs(house) + 0.5));
    if lamp >= CORRIDORS {
        return select(0.0, 2.0, tube_light(f32(lamp), house) > 0.5);
    }
    if lamp >= STAIRS {
        let time = scene.eye_time.w / WALK + share_of(own);
        let is_on = share_of(mixed(own, u32(time))) < ENTERED && fract(time) < TIMER;
        return select(0.0, 2.0, is_on);
    }
    let now = mixed(own, u32(scene.eye_time.w / EVENING + share_of(own)));
    if share_of(now) >= AWAKE {
        return 0.0;
    }
    if lamp % 2 == 1 && share_of(mixed(now, 1u)) < TELEVISION {
        return -select(television(own), 0.7, house < 0.0);
    }
    return 0.1 + 0.9 * share_of(mixed(now, 2u));
}

// How bright the tube behind a house number is, 0 to 1, for its lamp and that of the house. A failing one
// has quiet spells and others in which it goes out at random.
fn plate_light(lamp: f32, house: f32) -> f32 {
    if scene.ambient.b >= 0.15 {
        return 0.0;
    }
    return failing(mixed(u32(lamp + 0.5), u32(abs(house) + 0.5)), FAILING, house);
}

// How bright a tube or bulb of a corridor, gallery or landing is at night, 0 to 1, for its lamp and that of
// the house: some are dead, and more fail than the tubes behind house numbers.
fn tube_light(lamp: f32, house: f32) -> f32 {
    if scene.ambient.b >= 0.15 {
        return 0.0;
    }
    let own = mixed(u32(lamp + 0.5), u32(abs(house) + 0.5));
    if share_of(mixed(own, 3u)) < DEAD {
        return 0.0;
    }
    return failing(own, TIRED, house);
}

// How bright the lamp `own` is, 0 to 1, if that `share` of all fail. A failing one has quiet spells and
// others in which it goes out at random. The number of the house is negative for people who want to see
// nothing flicker.
fn failing(own: u32, share: f32, house: f32) -> f32 {
    if share_of(own) >= share || house < 0.0 {
        return 1.0;
    }
    let step = u32(scene.eye_time.w / STEP);
    let is_restless = share_of(mixed(own, step / SPELL)) < RESTLESS;
    let is_out = is_restless && share_of(mixed(own + 1u, step)) < 0.55;
    return select(1.0, 0.07, is_out);
}

// The light of a lamp in that state.
fn lamp_light(state: f32) -> vec3<f32> {
    if state > 1.5 {
        return vec3<f32>(0.62, 0.66, 0.42);
    }
    if state > 0.05 {
        return mix(vec3<f32>(0.95, 0.46, 0.14), vec3<f32>(1.0, 0.74, 0.42), state);
    }
    if state < -0.05 {
        return vec3<f32>(0.22, 0.38, 0.90) * -state;
    }
    return vec3<f32>(0.0);
}

// How much of that reaches a surface in the room that faces `n`: lamps hang from the ceiling.
fn lamp_reach(n: vec3<f32>) -> f32 {
    return 0.62 + 0.22 * n.y + 0.07 * abs(n.x);
}
