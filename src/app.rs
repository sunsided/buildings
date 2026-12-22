//! The viewer: look at a building from all sides, or walk through it.

use std::sync::Arc;

use game_toolkit::prelude::*;
use glam::Vec3;

use crate::building::Building;
use crate::spec::Look;

mod camera;
mod occlusion;
mod options;
mod pace;
mod panel;
mod stage;
mod steady;
mod theme;
mod tour;
mod weather;
mod worker;
mod workshop;

use camera::View;
use occlusion::{Occlusion, Sight};
use options::Options;
use pace::Pace;
use panel::Panel;
use stage::Stage;
use steady::Steady;
use tour::Tour;
use weather::Conditions;

/// What the window is called.
const TITLE: &str = "Microdistrict";
/// Window height in canvas rows when the picture is coarse.
const COARSE_ROWS: u32 = 300;

/// How many pixels, in quarters, the detailed look draws per pixel of the window each way: the
/// more, the smoother its edges. It starts with the first that [`MANY_PIXELS`] allows, and goes on
/// to the next when that is too slow.
const SMOOTHING: [u32; 4] = [8, 6, 4, 3];
/// The same per pixel of the coarse picture, only whole ones. With the last, it looks at a single
/// place per pixel, and whatever is thinner than one comes and goes while walking.
const CALMING: [u32; 3] = [12, 8, 4];
/// More pixels than this are only drawn if the picture itself has that many.
const MANY_PIXELS: u32 = 4_200_000;

/// Run the viewer until its window closes.
///
/// # Errors
///
/// If no window or GPU is available.
pub fn start() -> Result<()> {
    let config = AppConfig::new(TITLE)
        .with_size(1280, 800)
        // A tour measures how long frames take, not how often the screen shows them.
        .with_vsync(Options::from_start().tour.is_none())
        .with_depth_format(wgpu::TextureFormat::Depth32Float)
        .with_reversed_z(true)
        .with_canvas_id("game")
        .with_web_css_size(true)
        .with_web_preload(Vec::new())
        // Laptops with two GPUs would otherwise draw the city on the slower one.
        .with_power_preference(wgpu::PowerPreference::HighPerformance);
    run::<App>(config)
}

/// What determines the canvas.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
struct Canvas {
    /// Width of the window in pixels.
    width: u32,
    /// Its height.
    height: u32,
    /// Coarse pixels.
    coarse: bool,
    /// Pixels drawn per pixel of the picture each way, in quarters.
    smoothing: u32,
}

impl Canvas {
    /// How wide a pixel of the picture is a metre away, in metres, with a camera that sees `fov_y`
    /// radians from top to bottom.
    #[expect(
        clippy::cast_precision_loss,
        reason = "a picture is far less than 2^24 pixels high"
    )]
    fn pixel(self, fov_y: f32) -> f32 {
        let (_, height) = picture(self.width, self.height, self.coarse);

        2.0 * (fov_y / 2.0).tan() / height.max(1) as f32
    }

    /// How many pixels of the canvas a large one of the coarse picture takes each way; 1 for a fine
    /// picture.
    fn block(self) -> u16 {
        let block = if self.coarse { self.smoothing / 4 } else { 1 };

        block.try_into().unwrap_or(1)
    }

    /// Whether the picture is the mean of the last frames. With a single place per large pixel it
    /// would turn soft.
    fn is_steady(self) -> bool {
        !self.coarse || self.block() > 1
    }

    /// Its size in pixels.
    fn size(self) -> (u32, u32) {
        let (width, height) = picture(self.width, self.height, self.coarse);

        (width * self.smoothing / 4, height * self.smoothing / 4)
    }
}

/// How many pixels the picture has in a window of this size: all of them, or fewer, large ones.
fn picture(width: u32, height: u32, coarse: bool) -> (u32, u32) {
    let scale = if coarse {
        (height / COARSE_ROWS).max(1)
    } else {
        1
    };

    (width.div_ceil(scale), height.div_ceil(scale))
}

/// What may be drawn per pixel of the picture each way, in quarters, the best first.
const fn choices(look: Look, coarse: bool) -> &'static [u32] {
    match look {
        _ if coarse => &CALMING,
        Look::Detailed => &SMOOTHING,
        Look::Painted | Look::Voxel => &[4],
    }
}

/// The first of `choices` that is not too much for a picture of this size.
fn affordable(choices: &[u32], (width, height): (u32, u32)) -> usize {
    let fits = |s: &u32| *s <= 4 || width * height / 16 * s * s <= MANY_PIXELS;

    choices.iter().position(fits).unwrap_or_default()
}

/// The running viewer.
struct App {
    /// What the user chose.
    options: Options,
    /// The building on display.
    building: Arc<Building>,
    /// Its meshes.
    stage: Stage,
    /// Where one looks from.
    view: View,
    /// The control panel.
    panel: Panel,
    /// Evens out edges and whatever is thinner than a pixel.
    steady: Steady,
    /// Darkens corners.
    occlusion: Occlusion,
    /// Makes the large pixels of the coarse picture, with few colours.
    dither: PostEffectId,
    /// Which of the [`choices`] this computer can keep up with.
    pace: Pace,
    /// The last frame worked on meshes, so how long it took says nothing about drawing.
    has_loaded: bool,
    /// What the canvas was last set up for.
    canvas: Option<Canvas>,
    /// The flight through the city, if one was asked for.
    tour: Option<Tour>,
}

impl Game for App {
    fn init(ctx: &mut Context) -> Result<Self> {
        let options = Options::from_start();
        let building = Arc::new(Building::generate(options.spec));
        let effect = ShaderEffect::with_params(
            &ctx.gfx,
            "dither",
            include_str!("app/dither.wgsl"),
            &options.weather.at(options.time).dither(1),
        )
        .with_history();
        ctx.gfx.set_scale_mode(ScaleMode::Stretch);

        let stage = Stage::new(&mut ctx.gfx, &building, options.look);
        let mut app = Self {
            stage,
            view: View::new(&options, &building),
            panel: Panel::new(&ctx.gfx)?,
            steady: Steady::new(),
            occlusion: Occlusion::new(),
            dither: ctx.gfx.add_post_effect(PostStage::Canvas, effect),
            pace: Pace::default(),
            has_loaded: false,
            canvas: None,
            tour: options.tour.map(|length| Tour::new(&mut ctx.gfx, length)),
            options,
            building,
        };
        app.enter_town(&mut ctx.gfx);

        Ok(app)
    }

    fn raw_window_event(&mut self, _ctx: &mut Context, event: &winit::event::WindowEvent) -> bool {
        self.panel.on_event(event)
    }

    fn update(&mut self, ctx: &mut Context, dt: f32) {
        if let Some(tour) = &mut self.tour {
            tour.begin();
        }
        tour::span("update", || self.update_timed(ctx, dt));
    }

    fn render(&mut self, ctx: &mut Context, frame: &mut Frame) {
        tour::span("render", || self.render_timed(ctx, frame));
        if let Some(tour) = &mut self.tour {
            tour.end();
        }
    }
}

impl App {
    /// See [`Game::update`].
    fn update_timed(&mut self, ctx: &mut Context, dt: f32) {
        // `dt` is the time the last frame took.
        // A tour compares builds, so it keeps to the best quality the picture allows.
        if !self.has_loaded && self.tour.is_none() {
            self.watch_speed(dt, ctx.gfx.window_size());
        }

        self.read_keys(ctx);
        self.view.update(ctx, &self.building, dt);
        if let Some(tour) = &mut self.tour {
            match tour.step(&mut ctx.gfx, dt, self.has_loaded) {
                Some(by) => self.view.fly(by),
                None => ctx.quit(),
            }
        }
        tour::span("move home", || self.move_home(&mut ctx.gfx));
        // Here and not in `render`: the frame takes the camera before that runs.
        let aside = self.hidden_share(&ctx.gfx);
        self.view.aim(&mut ctx.gfx.camera3d, aside);
        let eye = Vec3::from(ctx.gfx.camera3d.eye);
        let walker = self.view.walker();
        self.has_loaded = tour::span("load", || {
            self.stage.load(&mut ctx.gfx, &self.building, walker, eye)
        });
        self.stage.adapt(&self.building, self.view.walker(), dt);
        self.stage.stir(&self.building, self.view.walker(), eye);
        // Here and not in `render` either: the frame takes the lights before that runs, so they would
        // lag a frame behind, and when the origin moves with the home they would shine somewhere else.
        let weather = self.options.weather.at(self.options.time);
        tour::span("light up", || self.light_up(&mut ctx.gfx, &weather, eye));
        self.fit_canvas(&mut ctx.gfx);
        self.nudge(&mut ctx.gfx);
    }

    /// See [`Game::render`].
    fn render_timed(&mut self, ctx: &mut Context, frame: &mut Frame) {
        let weather = self.options.weather.at(self.options.time);
        let toward = weather.toward(self.options.sun);
        let block = self.canvas.map_or(1, Canvas::block);
        if let Some(dither) = ctx.gfx.post_effect_mut::<ShaderEffect>(self.dither) {
            dither.set_params(&weather.dither(block));
        }

        let camera = ctx.gfx.camera3d;
        let sight = self.sight(&ctx.gfx);
        let mut painter = frame.painter(&mut ctx.gfx);
        painter.clear(weather.haze());
        let pixel = self.canvas.map_or(0.0, |canvas| canvas.pixel(camera.fov_y));
        let view = (block, pixel);
        tour::span("draw", || {
            self.stage
                .draw(&mut painter, &camera, weather.horizon(), toward, view);
        });
        let is_steady = self.canvas.is_some_and(Canvas::is_steady);
        if is_steady || sight.is_some() {
            // The scene is drawn when its painter goes.
            tour::span("flush scene", || drop(painter));
            let scene = ctx.gfx.scene_bind_group_layout().clone();
            frame.custom(&mut ctx.gfx, |pass| {
                if let Some(sight) = sight {
                    self.occlusion.draw(pass, &scene, sight);
                }
                if is_steady {
                    self.steady.draw(pass);
                }
            });
            painter = frame.painter(&mut ctx.gfx);
        }
        self.stage
            .draw_specks(&mut painter, camera.eye.into(), block);
        tour::span("flush scene", || drop(painter));

        let before = self.options;
        let lift = self.view.lift_storey(&self.building);
        self.panel.show(
            &mut ctx.gfx,
            frame,
            &mut self.options,
            (&self.building, lift),
        );
        self.apply(before, ctx);
    }

    /// Keyboard shortcuts.
    fn read_keys(&mut self, ctx: &mut Context) {
        let before = self.options;
        if ctx.input.key_pressed(Key::KeyH) {
            self.options.panel = !self.options.panel;
        }
        if ctx.input.key_pressed(Key::KeyV) {
            self.options.look = match self.options.look {
                Look::Painted => Look::Detailed,
                Look::Detailed => Look::Voxel,
                Look::Voxel => Look::Painted,
            };
        }
        if ctx.input.key_pressed(Key::Enter) {
            self.options.walking = true;
        }
        if ctx.input.key_pressed(Key::Escape) {
            self.options.walking = false;
        }

        self.apply(before, ctx);
    }

    /// React to what changed since `before`.
    fn apply(&mut self, before: Options, ctx: &mut Context) {
        let detailed = self.options.look == Look::Detailed;
        if detailed != (before.look == Look::Detailed) {
            self.options.coarse = !detailed;
        }
        if self.options.look != before.look || self.options.coarse != before.coarse {
            // What was too slow for one picture may not be for another.
            self.pace = Pace::default();
        }
        if self.options.spec != before.spec {
            // A building of one's own choice stands alone.
            self.options.city = 0;
            self.building = Arc::new(Building::generate(self.options.spec));
            self.view.move_to(&self.building);
        }
        if self.options.spec != before.spec || self.options.look != before.look {
            self.stage.replace(&self.building, self.options.look);
        }
        if self.options.city != before.city {
            self.enter_town(&mut ctx.gfx);
        } else if self.options.look != before.look {
            self.stage.repaint_town(&mut ctx.gfx);
        }
        if self.options.walking != before.walking {
            self.view
                .set_walking(self.options.walking, &self.building, ctx);
        }
    }

    /// Put up the city if there should be one, around a building of the chosen type, or else take it
    /// down.
    fn enter_town(&mut self, gfx: &mut Graphics) {
        let Options { city, spec, .. } = self.options;
        let lot = if city > 0 {
            self.stage.enter_town(gfx, city, spec.kind)
        } else {
            self.stage.leave_town(gfx);
            None
        };
        if let Some(lot) = lot {
            self.options.spec = lot.spec;
            self.building = Arc::new(lot.building());
            self.view.move_to(&self.building);
        }
        self.stage.replace(&self.building, self.options.look);
    }

    /// In the city, the building nearest to the viewer is the one on display.
    fn move_home(&mut self, gfx: &mut Graphics) {
        if let Some((building, moved)) = self.stage.move_home(gfx, self.view.middle()) {
            self.options.spec = building.spec;
            self.building = Arc::new(building);
            self.view.shift(-moved, &self.building);
            self.steady.shift(-moved);
        }
    }

    /// Look at slightly different places within the pixels of the canvas in every frame.
    fn nudge(&mut self, gfx: &mut Graphics) {
        gfx.camera3d.shift = [0.0; 2];
        match self.canvas {
            Some(canvas) if canvas.is_steady() => {
                self.steady.nudge(&mut gfx.camera3d, canvas.size().1);
            }
            _ => self.steady.forget(),
        }
    }

    /// Put up the lights of `weather`, and the lanterns near `eye`.
    fn light_up(&mut self, gfx: &mut Graphics, weather: &Conditions, eye: Vec3) {
        let in_city = self.options.city > 0;
        let mut shadows = self.view.shadow_areas(weather, in_city).into_iter();
        let mut lights = weather.lights(self.options.sun, shadows.next(), self.view.lamp());
        gfx.outer_shadows = shadows.collect();
        self.stage.put_up_lanterns(eye);
        if weather.has_lanterns() {
            // Browsers with WebGL2 only are often on computers that could not keep up.
            let all = gfx.backend() != wgpu::Backend::Gl;
            lights.points.extend(self.stage.lantern_light(eye, all));
            self.stage.put_out_windows(&gfx.camera3d);
        }
        gfx.lights = lights;
    }

    /// How the picture is seen, if corners are to be darkened. Not with WebGL2: computers that have
    /// only that could seldom keep up.
    fn sight(&self, gfx: &Graphics) -> Option<Sight> {
        let canvas = self.canvas?;
        if !self.options.occlusion || gfx.backend() == wgpu::Backend::Gl {
            return None;
        }

        let view_proj = gfx
            .camera3d
            .view_proj_reversed_z()
            .map(|c| c.map(f64::from));
        let (width, height) = picture(canvas.width, canvas.height, canvas.coarse);
        Some(Sight {
            view_proj: glam::DMat4::from_cols_array_2d(&view_proj),
            fov_y: gfx.camera3d.fov_y,
            picture: [width, height],
            painted: self.options.look != Look::Detailed,
        })
    }

    /// How far to the right the building has to move to stay clear of the panel, as a share of
    /// the window's height.
    fn hidden_share(&self, gfx: &Graphics) -> f32 {
        let window = glam::UVec2::from(gfx.window_size()).as_vec2();
        let covered = self.panel.covers();
        if !self.options.panel || covered * 2.0 > window.x {
            return 0.0;
        }

        covered * 0.5 / window.y
    }

    /// Settle for less work per pixel if this computer cannot keep up.
    fn watch_speed(&mut self, dt: f32, (width, height): (u32, u32)) {
        let Options { coarse, look, .. } = self.options;
        let choices = choices(look, coarse);
        let first = affordable(choices, picture(width, height, coarse));
        let before = self.pace.step;
        self.pace.watch(dt, &(first..choices.len()));
        if self.pace.step != before {
            log::info!("drawing {} / 4 pixels per pixel", choices[self.pace.step]);
        }
    }

    /// Match the canvas to the window: as many pixels as the picture has, or more for smooth edges.
    fn fit_canvas(&mut self, gfx: &mut Graphics) {
        let (width, height) = gfx.window_size();
        let Options { coarse, look, .. } = self.options;
        let choices = choices(look, coarse);
        let first = affordable(choices, picture(width, height, coarse));
        self.pace.step = self.pace.step.max(first);
        let wanted = Canvas {
            width,
            height,
            coarse,
            smoothing: choices[self.pace.step],
        };
        if self.canvas == Some(wanted) {
            return;
        }

        self.canvas = Some(wanted);
        // Also when its size is that of the window: `Steady` can only read a canvas.
        gfx.set_virtual_resolution(Some(wanted.size()));
        gfx.set_scale_filter(if coarse {
            ScaleFilter::Nearest
        } else {
            ScaleFilter::Linear
        });
        gfx.set_post_effect_enabled(self.dither, coarse);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the canvas of a coarse picture in a window of this size starts with.
    fn coarse(width: u32, height: u32) -> Canvas {
        let choices = choices(Look::Painted, true);
        let first = affordable(choices, picture(width, height, true));

        Canvas {
            width,
            height,
            coarse: true,
            smoothing: choices[first],
        }
    }

    #[test]
    fn the_coarse_picture_looks_at_several_places_per_pixel() {
        for (width, height) in [(1280, 800), (1920, 1080), (2560, 1440), (3840, 2160)] {
            let canvas = coarse(width, height);
            assert_eq!(canvas.block(), 3, "{width} x {height}");
            assert!(canvas.is_steady(), "{width} x {height}");

            let (columns, rows) = canvas.size();
            assert!(columns * rows <= MANY_PIXELS, "{columns} x {rows}");
            assert_eq!((columns % 3, rows % 3), (0, 0), "a pixel is cut off");
        }
    }

    #[test]
    fn a_slow_computer_gets_the_plain_coarse_picture() {
        let last = Canvas {
            smoothing: CALMING[CALMING.len() - 1],
            ..coarse(1280, 800)
        };

        assert_eq!(last.size(), (640, 400));
        assert!(!last.is_steady());
    }
}
