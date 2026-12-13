//! The viewer: look at a building from all sides, or walk through it.

use game_toolkit::prelude::*;

use crate::building::Building;
use crate::spec::Look;

mod camera;
mod options;
mod panel;
mod stage;
mod theme;
mod weather;

use camera::View;
use options::Options;
use panel::Panel;
use stage::Stage;

/// Window height in canvas rows when the picture is coarse.
const COARSE_ROWS: u32 = 300;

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

/// The running viewer.
struct App {
    /// What the user chose.
    options: Options,
    /// The building on display.
    building: Building,
    /// Its meshes.
    stage: Stage,
    /// Where one looks from.
    view: View,
    /// The control panel.
    panel: Panel,
    /// Reduces the colours of the coarse picture.
    dither: PostEffectId,
    /// Picture size and coarseness the canvas was last set up for.
    canvas: (u32, u32, bool),
}

impl Game for App {
    fn init(ctx: &mut Context) -> Result<Self> {
        let options = Options::from_start();
        let building = Building::generate(options.spec);
        let effect = ShaderEffect::with_params(
            &ctx.gfx,
            "dither",
            include_str!("app/dither.wgsl"),
            &options.weather.dither(),
        );
        ctx.gfx.set_scale_mode(ScaleMode::Stretch);

        Ok(Self {
            stage: Stage::new(&mut ctx.gfx, &building, options.look),
            view: View::new(&options, &building),
            panel: Panel::new(&ctx.gfx, &options)?,
            dither: ctx.gfx.add_post_effect(PostStage::Canvas, effect),
            canvas: (0, 0, false),
            options,
            building,
        })
    }

    fn raw_window_event(&mut self, _ctx: &mut Context, event: &winit::event::WindowEvent) -> bool {
        self.panel.on_event(event)
    }

    fn update(&mut self, ctx: &mut Context, dt: f32) {
        self.read_keys(ctx);
        self.view.update(ctx, &self.building, dt);
        self.stage
            .load(&mut ctx.gfx, &self.building, self.view.walker());
        self.fit_canvas(&mut ctx.gfx);
    }

    fn render(&mut self, ctx: &mut Context, frame: &mut Frame) {
        let aside = self.hidden_share(&ctx.gfx);
        self.view.aim(&mut ctx.gfx.camera3d, aside);
        let weather = self.options.weather;
        ctx.gfx.lights = weather.lights(self.options.sun, self.view.focus());
        if let Some(dither) = ctx.gfx.post_effect_mut::<ShaderEffect>(self.dither) {
            dither.set_params(&weather.dither());
        }

        {
            let camera = ctx.gfx.camera3d;
            let mut painter = frame.painter(&mut ctx.gfx);
            painter.clear(weather.haze());
            self.stage
                .draw(&mut painter, &self.building, &camera, weather.horizon());
        }

        let before = self.options;
        self.panel
            .show(&mut ctx.gfx, frame, &mut self.options, &self.building);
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
                Look::Painted => Look::Voxel,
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
        if self.options.spec != before.spec {
            self.building = Building::generate(self.options.spec);
            self.view.move_to(&self.building);
        }
        if self.options.spec != before.spec || self.options.look != before.look {
            self.stage.replace(&self.building, self.options.look);
        }
        if self.options.walking != before.walking {
            self.view
                .set_walking(self.options.walking, &self.building, ctx);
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

    /// Match the canvas to the window: full size, or a fraction of it for coarse pixels.
    fn fit_canvas(&mut self, gfx: &mut Graphics) {
        let (width, height) = gfx.window_size();
        let wanted = (width, height, self.options.coarse);
        if self.canvas == wanted {
            return;
        }

        self.canvas = wanted;
        let scale = (height / COARSE_ROWS).max(1);
        let small = (width.div_ceil(scale), height.div_ceil(scale));
        gfx.set_virtual_resolution(self.options.coarse.then_some(small));
        gfx.set_post_effect_enabled(self.dither, self.options.coarse);
    }
}
