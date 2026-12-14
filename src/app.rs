//! The viewer: look at a building from all sides, or walk through it.

use std::sync::Arc;

use game_toolkit::prelude::*;
use glam::Vec3;

use crate::building::Building;
use crate::spec::Look;

mod camera;
mod options;
mod panel;
mod stage;
mod steady;
mod theme;
mod weather;
mod worker;
mod workshop;

use camera::View;
use options::Options;
use panel::Panel;
use stage::Stage;
use steady::Steady;

/// Window height in canvas rows when the picture is coarse.
const COARSE_ROWS: u32 = 300;

/// How many pixels, in quarters, the detailed look draws per pixel of the window each way: the
/// more, the smoother its edges. It starts with the first that [`MANY_PIXELS`] allows, and goes on
/// to the next when that is too slow.
const SMOOTHING: [u32; 4] = [8, 6, 4, 3];
/// More pixels than this are only drawn if the window itself has that many.
const MANY_PIXELS: u32 = 4_200_000;
/// Frames longer than this, in seconds, are slow: below 45 per second.
const SLOW: f32 = 1.0 / 45.0;
/// Slow frames for this long in total, in seconds, are no coincidence.
const PATIENCE: f32 = 0.8;

/// Run the viewer until its window closes.
///
/// # Errors
///
/// If no window or GPU is available.
pub fn start() -> Result<()> {
    run::<App>(AppConfig {
        title: "Microdistrict".into(),
        width: 1280,
        height: 800,
        depth_format: Some(wgpu::TextureFormat::Depth32Float),
        reversed_z: true,
        canvas_id: Some("game".into()),
        web_css_size: true,
        web_preload: Some(Vec::new()),
        power_preference: wgpu::PowerPreference::LowPower,
        ..AppConfig::default()
    })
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
    /// Pixels drawn per pixel of the window each way, in quarters.
    smoothing: u32,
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
    /// Evens out the edges of the fine picture.
    steady: Steady,
    /// Reduces the colours of the coarse picture.
    dither: PostEffectId,
    /// Index into [`SMOOTHING`].
    smoothing: usize,
    /// For how long frames have been slow, in seconds. Runs down while they are not.
    slow: f32,
    /// The last frame worked on meshes, so how long it took says nothing about drawing.
    has_loaded: bool,
    /// What the canvas was last set up for.
    canvas: Option<Canvas>,
}

impl Game for App {
    fn init(ctx: &mut Context) -> Result<Self> {
        let options = Options::from_start();
        let building = Arc::new(Building::generate(options.spec));
        let effect = ShaderEffect::with_params(
            &ctx.gfx,
            "dither",
            include_str!("app/dither.wgsl"),
            &options.weather.at(options.time).dither(),
        );
        ctx.gfx.set_scale_mode(ScaleMode::Stretch);

        let stage = Stage::new(&mut ctx.gfx, &building, options.look);
        let mut app = Self {
            stage,
            view: View::new(&options, &building),
            panel: Panel::new(&ctx.gfx)?,
            steady: Steady::new(),
            dither: ctx.gfx.add_post_effect(PostStage::Canvas, effect),
            smoothing: 0,
            slow: 0.0,
            has_loaded: false,
            canvas: None,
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
        // `dt` is the time the last frame took.
        if !self.has_loaded {
            self.watch_speed(dt);
        }

        self.read_keys(ctx);
        self.view.update(ctx, &self.building, dt);
        self.move_home(&mut ctx.gfx);
        let eye = Vec3::from(ctx.gfx.camera3d.eye);
        let walker = self.view.walker();
        self.has_loaded = self.stage.load(&mut ctx.gfx, &self.building, walker, eye);
        self.stage.adapt(&self.building, self.view.walker(), dt);
        self.stage.stir(&self.building, self.view.walker(), eye);
        self.fit_canvas(&mut ctx.gfx);
    }

    fn render(&mut self, ctx: &mut Context, frame: &mut Frame) {
        let aside = self.hidden_share(&ctx.gfx);
        self.view.aim(&mut ctx.gfx.camera3d, aside);
        self.nudge(&mut ctx.gfx);
        let weather = self.options.weather.at(self.options.time);
        let toward = weather.toward(self.options.sun);
        let in_city = self.options.city > 0;
        let mut shadows = self.view.shadow_areas(&weather, in_city).into_iter();
        let mut lights = weather.lights(self.options.sun, shadows.next(), self.view.lamp());
        ctx.gfx.outer_shadows = shadows.collect();
        let eye = ctx.gfx.camera3d.eye.into();
        self.stage.put_up_lanterns(eye);
        if weather.has_lanterns() {
            // Browsers with WebGL2 only are often on computers that could not keep up.
            let all = ctx.gfx.backend() != wgpu::Backend::Gl;
            lights.points.extend(self.stage.lantern_light(eye, all));
            self.stage.put_out_windows(&ctx.gfx.camera3d);
        }
        ctx.gfx.lights = lights;
        if let Some(dither) = ctx.gfx.post_effect_mut::<ShaderEffect>(self.dither) {
            dither.set_params(&weather.dither());
        }

        let camera = ctx.gfx.camera3d;
        let mut painter = frame.painter(&mut ctx.gfx);
        painter.clear(weather.haze());
        self.stage
            .draw(&mut painter, &camera, weather.horizon(), toward);
        if !self.options.coarse {
            drop(painter);
            frame.custom(&mut ctx.gfx, |pass| self.steady.draw(pass));
            painter = frame.painter(&mut ctx.gfx);
        }
        self.stage.draw_specks(&mut painter, eye);
        drop(painter);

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
}

impl App {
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

    /// Look at slightly different places within the pixels of a fine picture in every frame. The
    /// coarse one is about its pixels: evened out, they would turn soft.
    fn nudge(&mut self, gfx: &mut Graphics) {
        gfx.camera3d.shift = [0.0; 2];
        if self.options.coarse {
            self.steady.forget();
        } else if let Some((_, rows)) = gfx.virtual_resolution() {
            self.steady.nudge(&mut gfx.camera3d, rows);
        }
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

    /// Settle for rougher edges if this computer cannot keep up.
    fn watch_speed(&mut self, dt: f32) {
        // A single long one, as while compiling shaders, says little.
        self.slow = if dt > SLOW {
            self.slow + dt.min(0.2)
        } else {
            // Not back to nothing: every third frame being slow is a constant stutter, too.
            (self.slow - dt * 0.3).max(0.0)
        };
        let detailed = self.options.look == Look::Detailed && !self.options.coarse;
        if self.slow > PATIENCE && detailed && self.smoothing + 1 < SMOOTHING.len() {
            self.smoothing += 1;
            self.slow = 0.0;
            log::info!("drawing {} / 4 pixels per pixel", SMOOTHING[self.smoothing]);
        }
    }

    /// Match the canvas to the window: full size, a fraction of it for coarse pixels, or more for
    /// smooth edges.
    fn fit_canvas(&mut self, gfx: &mut Graphics) {
        let (width, height) = gfx.window_size();
        let Options { coarse, look, .. } = self.options;
        let detailed = look == Look::Detailed && !coarse;
        if detailed {
            let fits = |s: &u32| *s <= 4 || width * height / 16 * s * s <= MANY_PIXELS;
            let first = SMOOTHING.iter().position(fits).unwrap_or_default();
            self.smoothing = self.smoothing.max(first);
        }
        let smoothing = if detailed {
            SMOOTHING[self.smoothing]
        } else {
            4
        };
        let wanted = Canvas {
            width,
            height,
            coarse,
            smoothing,
        };
        if self.canvas == Some(wanted) {
            return;
        }

        self.canvas = Some(wanted);
        let scale = (height / COARSE_ROWS).max(1);
        let small = (width.div_ceil(scale), height.div_ceil(scale));
        let size = if coarse {
            small
        } else {
            // Also when it is that of the window: `Steady` can only read a canvas.
            (width * smoothing / 4, height * smoothing / 4)
        };
        gfx.set_virtual_resolution(Some(size));
        gfx.set_scale_filter(if coarse {
            ScaleFilter::Nearest
        } else {
            ScaleFilter::Linear
        });
        gfx.set_post_effect_enabled(self.dither, coarse);
    }
}
