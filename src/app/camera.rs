//! Looking: circling a building, or through the eyes of someone walking.

use game_toolkit::prelude::{
    Camera3D, Context, DirectionalShadow, Key, MAX_DIRECTIONAL_SHADOWS, MouseButton,
};
use glam::{Vec2, Vec3};

use super::options::Options;
use super::weather::Conditions;
use crate::building::Building;
use crate::units::{IBox, float, metres};
use crate::walk::{EYE, Walker};

/// Steepest look up or down, in radians: just short of vertical, where "up" would flip.
const STEEPEST: f32 = 1.5;
/// Field of view while circling, from top to bottom in degrees.
const CIRCLING: f32 = 42.0;
/// Walking speed, in metres per second.
const WALK: f32 = 1.9;
/// Running speed, in metres per second.
const RUN: f32 = 5.0;

/// The radius of the finest area with shadows around someone on foot, in metres. A texel of its map is
/// 1.4 cm wide.
const FINEST: f32 = 14.0;
/// The same while circling, as a share of the distance: about what is in view there, so a texel is
/// about a pixel.
const FINEST_CIRCLING: f32 = 0.8;
/// The radius of the largest area with shadows in the city, in metres. Houses further away are deep in
/// the haze, and the fewer that cast shadows, the fewer are drawn into their maps in each frame.
const CITY_SHADOWS: f32 = 300.0;
/// How many times as large as the one before it an area with shadows is at most.
const COARSER: f32 = 4.0;

/// Where one looks from.
pub(super) struct View {
    /// On foot?
    walking: bool,
    /// Circling the building.
    orbit: Orbit,
    /// The person on foot.
    walker: Walker,
    /// Their gaze: yaw and pitch, in radians.
    gaze: Vec2,
    /// Height of their eyes, which follows steps smoothly.
    eyes: f32,
    /// The mouse is captured for looking around.
    captured: bool,
    /// The flashlight is on.
    lamp: bool,
    /// See [`extent`].
    extent: Vec2,
}

/// A camera circling a point.
struct Orbit {
    /// The point.
    centre: Vec3,
    /// Yaw and pitch from the point to the camera, in radians.
    angle: Vec2,
    /// Metres from the point.
    distance: f32,
    /// The distance from which the whole building is in view.
    overview: f32,
}

impl View {
    /// The view the program starts with.
    pub fn new(options: &Options, building: &Building) -> Self {
        let from_afar = [32.0, 16.0, overview(building)];
        let [yaw, pitch, distance] = options.view.unwrap_or(from_afar);
        let angle = Vec2::new(yaw.to_radians(), pitch.to_radians());
        // As steep as the mouse can turn them, or the picture would stand on its head.
        let gaze = Vec2::new(angle.x, angle.y.clamp(-STEEPEST, STEEPEST));
        let angle = Vec2::new(angle.x, angle.y.clamp(-0.1, STEEPEST));
        let walker = match options.at {
            Some(at) => Walker::new(building.bend.to_world(Vec3::from(at))),
            None => visitor(building),
        };

        Self {
            walking: options.walking,
            orbit: Orbit {
                centre: centre(building),
                angle,
                distance,
                overview: overview(building),
            },
            gaze: if options.walking {
                gaze
            } else {
                Vec2::new(0.0, 0.2)
            },
            eyes: walker.feet.y + EYE,
            walker,
            captured: false,
            lamp: false,
            extent: extent(building),
        }
    }

    /// Another building has taken the place of the last.
    pub fn move_to(&mut self, building: &Building) {
        self.orbit.centre = centre(building);
        self.extent = extent(building);
        let overview = overview(building);
        if (overview - self.orbit.overview).abs() > 1.0 {
            self.orbit.distance = overview;
            self.orbit.overview = overview;
        }
        self.start_walk(building);
    }

    /// Stand in front of the building, looking at the door.
    fn start_walk(&mut self, building: &Building) {
        self.walker = visitor(building);
        self.eyes = self.walker.feet.y + EYE;
        self.gaze = Vec2::new(0.0, 0.2);
    }

    /// Start or stop walking. The first walk starts where the program was told to, every later one in
    /// front of the door.
    pub fn set_walking(&mut self, walking: bool, building: &Building, ctx: &Context) {
        self.walking = walking;
        if !walking {
            self.start_walk(building);
        }

        self.capture(walking, ctx);
    }

    /// Capture or release the mouse. Without capture one looks around by dragging.
    fn capture(&mut self, on: bool, ctx: &Context) {
        if on == self.captured {
            return;
        }

        self.captured = match ctx.capture_mouse(on) {
            Ok(()) => on,
            Err(why) => {
                log::info!("{why}; drag to look around");
                false
            }
        };
    }

    /// The person walking, if one is.
    pub fn walker(&self) -> Option<&Walker> {
        self.walking.then_some(&self.walker)
    }

    /// The storey of the lift the walking person stands in, if any.
    pub fn lift_storey(&self, building: &Building) -> Option<i32> {
        let walker = self.walker()?;

        let (_, lift) = building.lift_at(building.bend.to_local(walker.feet))?;

        lift.storey
    }

    /// Where the flashlight is and a point it shines at, if it is on: one carries it at the eye.
    pub fn lamp(&self) -> Option<[Vec3; 2]> {
        let eye = self.walker.feet.with_y(self.eyes);

        (self.walking && self.lamp).then(|| [eye, eye + gaze_direction(self.gaze)])
    }

    /// What one is most interested in: the place one stands at, or circles around.
    pub const fn middle(&self) -> Vec3 {
        if self.walking {
            self.walker.feet
        } else {
            self.orbit.centre
        }
    }

    /// Fly the circling camera by `by`, as a tour does.
    pub fn fly(&mut self, by: Vec3) {
        self.orbit.centre += by;
    }

    /// Everything, the viewer included, has moved by `by`, and `building` is at the origin now.
    pub fn shift(&mut self, by: Vec3, building: &Building) {
        self.walker.feet += by;
        self.orbit.centre += by;
        self.orbit.overview = overview(building);
        self.extent = extent(building);
    }

    /// The areas with shadows, the finest first. Those are around what one looks at, and the last one
    /// holds the whole building wherever one stands, or [`CITY_SHADOWS`] around it if one is
    /// `in_city`.
    ///
    /// On foot they always have the same sizes, indoors as well. So shadows neither change nor crawl
    /// on the way.
    pub fn shadow_areas(&self, weather: &Conditions, in_city: bool) -> Vec<DirectionalShadow> {
        let middle = self.middle();
        let finest = if self.walking {
            FINEST
        } else {
            (self.orbit.distance * FINEST_CIRCLING).max(FINEST)
        };
        let largest = if in_city {
            area(middle, CITY_SHADOWS)
        } else {
            shadows(self.extent, weather.sun_height())
        };

        nested(middle, finest, largest)
    }

    /// Move by mouse and keyboard.
    pub fn update(&mut self, ctx: &Context, building: &Building, dt: f32) {
        if self.walking {
            if ctx.input.key_pressed(Key::KeyF) {
                self.lamp = !self.lamp;
            }

            self.look(ctx);
            self.ride(ctx, building);
            self.step(ctx, building, dt);
        } else {
            self.circle(ctx);
        }
    }

    /// Turn, move and zoom the circling camera.
    fn circle(&mut self, ctx: &Context) {
        let drag = window_drag(ctx);
        let orbit = &mut self.orbit;
        if ctx.input.mouse_held(MouseButton::Left) {
            orbit.angle += Vec2::new(drag.x, drag.y) * 0.006;
            orbit.angle.y = orbit.angle.y.clamp(-0.1, STEEPEST);
        }
        if ctx.input.mouse_held(MouseButton::Right) {
            let side = Vec2::from_angle(orbit.angle.x);
            let pace = orbit.distance * 0.0015;
            orbit.centre += Vec3::new(-side.x * drag.x, drag.y, -side.y * drag.x) * pace;
            orbit.centre.y = orbit.centre.y.max(0.5);
        }

        let zoom = 0.9_f32.powf(ctx.input.scroll().1);
        orbit.distance = (orbit.distance * zoom).clamp(3.0, (orbit.overview * 1.8).max(260.0));
    }

    /// Turn the head with the captured mouse, or by dragging. Either way the gaze follows the
    /// mouse: up is up.
    fn look(&mut self, ctx: &Context) {
        let captured = self.captured && holds_mouse();
        if !captured && ctx.input.mouse_pressed(MouseButton::Left) {
            self.captured = false;
            self.capture(true, ctx);
        }

        let turn = if captured {
            Vec2::from(ctx.input.mouse_motion()) * 0.0024
        } else if ctx.input.mouse_held(MouseButton::Left) {
            window_drag(ctx) * 0.005
        } else {
            Vec2::ZERO
        };

        self.gaze += Vec2::new(turn.x, -turn.y);
        self.gaze.y = self.gaze.y.clamp(-STEEPEST, STEEPEST);
    }

    /// Take the lift one storey with E (up) or Q (down).
    fn ride(&mut self, ctx: &Context, building: &Building) {
        let pressed = |key| i32::from(ctx.input.key_pressed(key));
        let storeys = pressed(Key::KeyE) - pressed(Key::KeyQ);
        if storeys != 0 && self.walker.ride(building, storeys) {
            self.eyes = self.walker.feet.y + EYE;
        }
    }

    /// Walk with WASD or the arrow keys.
    fn step(&mut self, ctx: &Context, building: &Building, dt: f32) {
        let held = |a, b| f32::from(ctx.input.key_held(a) || ctx.input.key_held(b));
        let ahead = held(Key::KeyW, Key::ArrowUp) - held(Key::KeyS, Key::ArrowDown);
        let aside = held(Key::KeyD, Key::ArrowRight) - held(Key::KeyA, Key::ArrowLeft);
        let front = Vec2::from_angle(self.gaze.x).perp();
        let way = (front * ahead - front.perp() * -aside).clamp_length_max(1.0);
        let pace = if ctx.input.key_held(Key::ShiftLeft) {
            RUN
        } else {
            WALK
        };
        self.walker.walk(building, way * pace * dt, dt);

        let target = self.walker.feet.y + EYE;
        self.eyes += (target - self.eyes) * (1.0 - (-14.0 * dt).exp());
    }

    /// Point `camera` where this view looks. When circling, the building appears to the right of
    /// the window's middle by `aside`, a share of the window's height.
    pub fn aim(&self, camera: &mut Camera3D, aside: f32) {
        let (eye, target) = if self.walking {
            let eye = self.walker.feet.with_y(self.eyes);
            (eye, eye + gaze_direction(self.gaze))
        } else {
            let Orbit {
                centre,
                angle,
                distance,
                ..
            } = self.orbit;
            let back = gaze_direction(Vec2::new(angle.x, -angle.y));
            let eye = centre - back * distance;
            let visible = 2.0 * distance * (CIRCLING * 0.5).to_radians().tan();
            let left = back.cross(Vec3::Y).normalize_or_zero() * -visible * aside;
            (eye.with_y(eye.y.max(0.3)) + left, centre + left)
        };

        camera.eye = eye.to_array();
        camera.target = target.to_array();
        camera.fov_y = if self.walking { 72.0 } else { CIRCLING }.to_radians();
        // As far off as nothing is nearer: depth is finest close to the near plane, and with
        // WebGL, which cannot use all of reversed depth, window frames would flicker otherwise.
        camera.near = if self.walking {
            0.08
        } else {
            (self.orbit.distance * 0.03).max(0.08)
        };
        camera.far = 2000.0;
    }
}

/// The direction of a gaze with yaw and pitch; yaw 0 looks along `z`.
fn gaze_direction(gaze: Vec2) -> Vec3 {
    let flat = Vec2::from_angle(gaze.x).perp() * gaze.y.cos();
    Vec3::new(flat.x, gaze.y.sin(), flat.y)
}

/// Whether the mouse is still captured. Browsers release it on Escape without telling the page's
/// keyboard handlers.
#[cfg(target_arch = "wasm32")]
fn holds_mouse() -> bool {
    let document = web_sys::window().and_then(|w| w.document());
    document.is_some_and(|d| d.pointer_lock_element().is_some())
}

/// Whether the mouse is still captured: until it is released.
#[cfg(not(target_arch = "wasm32"))]
const fn holds_mouse() -> bool {
    true
}

/// How far the mouse was moved, in window pixels whatever the canvas size.
fn window_drag(ctx: &Context) -> Vec2 {
    let (x, y) = ctx.input.mouse_delta();
    let scale = ctx.input.pointer_mapping().map_or((1.0, 1.0), |m| m.scale);

    Vec2::new(x / scale.0, y / scale.1)
}

/// The point to circle around: a bit below the middle of the building.
fn centre(building: &Building) -> Vec3 {
    Vec3::new(0.0, metres(building.highest()) * 0.45, 0.0)
}

/// The distance from which all of `building` is in view.
fn overview(building: &Building) -> f32 {
    let IBox { min, max } = building.outline();
    let ends = (0..=32).flat_map(|i| [min.z, max.z].map(|z| (min.x + (max.x - min.x) * i / 32, z)));
    let reach = ends
        .map(|(x, z)| building.bend.to_world(Vec3::new(float(x), 0.0, float(z))))
        .map(|p| p.x.abs().max(p.z.abs()))
        .fold(0.0, f32::max);

    (reach * 2.07).max(metres(building.highest()) * 1.7 + 12.0)
}

/// How far `building` reaches from the middle in plan, and its height, in metres.
fn extent(building: &Building) -> Vec2 {
    let solids = building.blocks().flat_map(|(_, block)| {
        let solids = block.solids.iter();
        solids.map(move |solid| (block, solid.bounds.corners()))
    });
    let corners = solids.flat_map(|(block, [low, high])| {
        let ends = [
            (low.x, low.z),
            (low.x, high.z),
            (high.x, low.z),
            (high.x, high.z),
        ];
        ends.map(|(x, z)| block.bend.to_world(Vec3::new(x, high.y, z)))
    });
    let (reach, height) = corners.fold((0.0_f32, 0.0_f32), |(reach, height), p| {
        (reach.max(Vec2::new(p.x, p.z).length()), height.max(p.y))
    });

    Vec2::new(reach, height)
}

/// The area with shadows within `radius` metres of `middle`.
const fn area(middle: Vec3, radius: f32) -> DirectionalShadow {
    DirectionalShadow {
        center: middle.to_array(),
        radius,
    }
}

/// Areas around `middle`, from `finest` metres on, each as many times larger than the one before as the
/// next, and then the `largest`. Only that one if it is no larger than `finest`.
fn nested(middle: Vec3, finest: f32, largest: DirectionalShadow) -> Vec<DirectionalShadow> {
    let range = (largest.radius / finest).max(1.0);
    let most = i32::try_from(MAX_DIRECTIONAL_SHADOWS - 1).unwrap_or(0);
    let is_enough = |count: &i32| COARSER.powi(*count) >= range;
    let count = (0..most).find(is_enough).unwrap_or(most);
    let finer = (0..count).map(|i| finest * range.powf(float(i) / float(count)));

    finer
        .map(|radius| area(middle, radius))
        .chain([largest])
        .collect()
}

/// The area that holds a building of that [`extent`] and its shadow on the
/// ground, whatever side the light comes from. `sun` is the height of the sun or moon, relative to its
/// distance in plan. The middle lies below the ground, as the shadow reaches further than the
/// building.
fn shadows(extent: Vec2, sun: f32) -> DirectionalShadow {
    let [reach, height] = extent.to_array();
    let light = Vec2::new(1.0, sun).normalize();
    // Along the light from the top of the building, and to the end of its shadow.
    let above = 1.5 * light.y;
    let below = 1.0 / light.y - above;
    // Sideways, along the light and across it. The map is a box, so no corner needs all three.
    let along = reach.mul_add(light.x, height * above.max(below));
    let across = reach.mul_add(light.y, height * 1.5 * light.x);

    area(Vec3::Y * height * -0.5, reach.max(along).max(across))
}

/// Someone in front of a street door near the middle, or of the middle if there is none on this side.
fn visitor(building: &Building) -> Walker {
    let outline = building.outline();
    // With another block before it, those of the first one lead to a court.
    let is_in_front = outline.min.z == 0;
    let doors: Vec<_> = building
        .openings
        .iter()
        .filter(|o| is_in_front && o.kind == crate::building::OpeningKind::StreetDoor)
        .collect();
    let x = doors
        .get(doors.len() / 2)
        .map_or(float(outline.min.x + outline.max.x) * 0.5, |d| {
            float(d.x[0] + d.x[1]) * 0.5
        });

    let z = outline.min.z - 160;

    Walker::new(building.bend.to_world(Vec3::new(x, 0.0, float(z))))
}

#[cfg(test)]
mod tests {
    use super::super::weather::{Time, Weather};
    use super::*;
    use crate::spec::{Kind, Spec};

    /// Whether `p` is in the map of `area` for light from `sun`.
    fn is_mapped(p: Vec3, sun: Vec3, area: &DirectionalShadow) -> bool {
        let side = sun.cross(Vec3::Y).normalize();
        let axes = [sun, side, side.cross(sun)];
        let off = p - Vec3::from(area.center);

        axes.iter()
            .all(|axis| off.dot(*axis).abs() <= area.radius + 0.01)
    }

    /// The options to walk at a place, in building units.
    fn walking_at(at: [f32; 3]) -> Options {
        Options {
            walking: true,
            at: Some(at),
            ..Options::default()
        }
    }

    #[test]
    fn whole_buildings_and_their_shadows_are_mapped() {
        let usual = Kind::ALL.map(|kind| Spec::usual(kind, 17));
        let longest = Kind::ALL.map(|kind| Spec {
            sections: *kind.sections().end(),
            ..Spec::usual(kind, 17)
        });
        for spec in usual.into_iter().chain(longest) {
            let building = Building::generate(spec);
            // From one end, the other one is the furthest.
            let view = View::new(&walking_at([0.0, 0.0, -200.0]), &building);
            let skies = Weather::ALL
                .into_iter()
                .flat_map(|w| Time::ALL.map(|time| w.at(time)));
            for (weather, turn) in skies.flat_map(|w| [0.0, 0.2, 0.62].map(|t| (w.clone(), t))) {
                let areas = view.shadow_areas(&weather, false);
                let largest = areas.last().expect("there always is one");
                let sun = weather.toward(turn);
                let corners = building.blocks().flat_map(|(_, block)| {
                    let corners = block.solids.iter().flat_map(|s| s.bounds.corners());
                    corners.map(|corner| block.bend.to_world(corner))
                });
                for p in corners {
                    let shadow = p - sun * (p.y / sun.y);

                    assert!(is_mapped(p, sun, largest), "{spec:?}: {p} of {largest:?}");
                    assert!(is_mapped(shadow, sun, largest), "{spec:?}: shadow of {p}");
                }
            }
        }
    }

    #[test]
    fn areas_with_shadows_grow_in_even_steps() {
        for largest in [5.0, 14.0, 60.0, 150.0, CITY_SHADOWS, 330.0, 700.0] {
            let areas = nested(Vec3::X, FINEST, area(Vec3::ZERO, largest));
            assert!(areas.len() <= MAX_DIRECTIONAL_SHADOWS);
            assert!(areas[0].radius <= FINEST.max(largest));
            assert_eq!(areas.last().map(|a| a.radius), Some(largest));

            for pair in areas.windows(2) {
                let step = pair[1].radius / pair[0].radius;
                assert!((1.0..=COARSER).contains(&step), "{step} up to {largest}");
            }
        }
    }

    /// Their maps move in steps of their texels, which must be the same ones.
    #[test]
    fn walking_does_not_resize_areas_with_shadows() {
        let building = Building::generate(Spec::usual(Kind::Falowiec, 17));
        let weather = Weather::default().at(Time::default());
        for in_city in [false, true] {
            let mut radii = [[0.0, 0.0, -200.0], [40.0, 20.0, 60.0], [4000.0, 0.0, 900.0]]
                .map(|at| View::new(&walking_at(at), &building))
                .map(|view| view.shadow_areas(&weather, in_city))
                .map(|areas| areas.iter().map(|a| a.radius).collect::<Vec<_>>())
                .into_iter();
            let first = radii.next();

            assert!(radii.all(|other| Some(other) == first));
        }
    }

    #[test]
    fn walks_start_close_to_the_front() {
        for kind in Kind::ALL {
            let building = Building::generate(Spec::usual(kind, 17));
            let feet = building.bend.to_local(visitor(&building).feet);
            assert!(!building.is_indoors(feet), "{kind:?}");

            // Straight ahead there is a wall, or a door in it, not far behind the front.
            let ahead = building.blocks().filter_map(|(place, block)| {
                let body = IBox::new([0, block.length()], [0, 1], [0, block.depth()]);
                let [low, high] = place.outwards(&body).corners();
                (low.x..high.x).contains(&feet.x).then_some(low.z - feet.z)
            });
            let nearest = ahead.fold(f32::MAX, f32::min);
            assert!((0.0..200.0).contains(&nearest), "{kind:?}: {nearest}");
        }
    }
}
