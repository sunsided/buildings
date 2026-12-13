//! The control panel and the hints for walking.

use egui::{Align2, Pos2, Rect, Sense, Vec2, pos2, vec2};
use game_toolkit::prelude::egui;
use game_toolkit::prelude::{Frame, Graphics, Result, Ui, winit};

use super::options::Options;
use super::theme;
use super::weather::Weather;
use crate::building::Building;
use crate::spec::{Look, Spec};
use crate::thumbnail;

mod widgets;

/// Distance from the window's edges.
const MARGIN: f32 = 16.0;
/// Width of the panel.
const WIDTH: f32 = 296.0;
/// Space between its edges and contents.
const PADDING: f32 = 16.0;
/// Height of the whitewashed part.
const WALL: f32 = 206.0;
/// Height of the painted part.
const DADO: f32 = 294.0;
/// Thickness of the line between them.
const LINE: f32 = 4.0;
/// Height of a row of controls.
const ROW: f32 = 30.0;

/// The panel with its fonts and pictures.
pub(super) struct Panel {
    /// Connects egui to the window and the GPU.
    ui: Ui,
    /// The picture of the building on display.
    picture: Option<(Spec, egui::TextureHandle)>,
}

impl Panel {
    /// Set up the panel.
    pub fn new(gfx: &Graphics, _options: &Options) -> Result<Self> {
        let ui = Ui::new(gfx)?;
        theme::install(&ui.ctx);

        Ok(Self { ui, picture: None })
    }

    /// How much of the window's left side the open panel covers, in window pixels.
    pub fn covers(&self) -> f32 {
        (MARGIN + WIDTH) * self.ui.ctx.pixels_per_point()
    }

    /// Offer a window event to the panel; whether it was meant for it.
    pub fn on_event(&mut self, event: &winit::event::WindowEvent) -> bool {
        self.ui.on_window_event(event)
    }

    /// Draw the panel over the frame and apply what the user does with it.
    pub fn show(
        &mut self,
        gfx: &mut Graphics,
        frame: &mut Frame,
        options: &mut Options,
        building: &Building,
    ) {
        let picture = self.picture_of(building);
        self.ui.run(gfx, frame, |ctx| {
            if options.walking {
                show_hints(ctx);
            } else if options.panel {
                show_panel(ctx, options, &picture);
            } else {
                show_tab(ctx, options);
            }
        });
    }

    /// The picture of `building`, drawn anew only when it changes.
    fn picture_of(&mut self, building: &Building) -> egui::TextureHandle {
        /// The largest size that fits the panel.
        const LIMIT: [i32; 2] = [264, 84];
        if let Some((spec, picture)) = &self.picture
            && *spec == building.spec
        {
            return picture.clone();
        }

        let drawn = thumbnail::elevation(building, LIMIT);
        let image = egui::ColorImage::from_rgba_unmultiplied(drawn.size, &drawn.rgba);
        let picture = self
            .ui
            .ctx
            .load_texture("elevation", image, egui::TextureOptions::NEAREST);
        self.picture = Some((building.spec, picture.clone()));

        picture
    }
}

/// An area at a fixed place that contents are drawn into.
fn area(
    ctx: &egui::Context,
    name: &str,
    anchor: Align2,
    offset: Vec2,
    add: impl FnOnce(&mut egui::Ui),
) {
    egui::Area::new(egui::Id::unique(name))
        .anchor(anchor, offset)
        .order(egui::Order::Middle)
        .show(ctx, |ui| add(ui));
}

/// The open panel.
fn show_panel(ctx: &egui::Context, options: &mut Options, picture: &egui::TextureHandle) {
    area(ctx, "panel", Align2::LEFT_TOP, Vec2::splat(MARGIN), |ui| {
        let size = vec2(WIDTH, WALL + LINE + DADO);
        let (rect, _) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let [wall, dado] = widgets::backdrop(ui, rect, WALL, LINE);
        show_building(ui, wall.shrink(PADDING), options, picture, wall.bottom());
        show_controls(ui, dado.shrink(PADDING), options);
    });
}

/// The upper part: house number, name, and the building standing on the line.
fn show_building(
    ui: &mut egui::Ui,
    rect: Rect,
    options: &mut Options,
    picture: &egui::TextureHandle,
    ground: f32,
) {
    let plate = Rect::from_min_size(rect.min, vec2(106.0, 72.0));
    if widgets::house_number(ui, plate, options.spec.seed).clicked() {
        options.spec.seed = crate::noise::mix(options.spec.seed, 99) % 199 + 1;
    }

    let text = pos2(plate.right() + 14.0, rect.top() - 2.0);
    let kind = options.spec.kind;
    widgets::text(ui, text, kind.name(), theme::bold(23.0), theme::INK);
    let (series, city) = kind
        .origin()
        .split_once(", ")
        .unwrap_or((kind.origin(), ""));
    let caption = format!("{series}\n{}", city.replacen(", ", "\n", 1));
    let below = text + vec2(0.0, 28.0);
    widgets::text(ui, below, &caption, theme::plain(13.0), theme::INK_SOFT);

    let size = picture.resolution_vec2();
    let corner = pos2((rect.center().x - size.x * 0.5).round(), ground - size.y);
    let whole = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
    let target = Rect::from_min_size(corner, size);
    ui.painter()
        .image(picture.id(), target, whole, egui::Color32::WHITE);
}

/// The lower part: everything one can set.
fn show_controls(ui: &mut egui::Ui, rect: Rect, options: &mut Options) {
    let row = |i: f32| {
        let top = rect.top() + i * (ROW + 10.0);
        Rect::from_min_size(pos2(rect.left(), top), vec2(rect.width(), ROW))
    };

    let control = widgets::label(ui, row(0.0), "Stairwells");
    options.spec.sections =
        widgets::stepper(ui, control, "Stairwells", options.spec.sections, 1..=8);

    let control = widgets::label(ui, row(1.0), "Finish");
    let names = Look::ALL.map(Look::name);
    let chosen = Look::ALL.iter().position(|l| *l == options.look);
    options.look = Look::ALL[widgets::switch(ui, control, "Finish", names, chosen.unwrap_or(0))];

    let control = widgets::label(ui, row(2.0), "Picture");
    let chosen = usize::from(!options.coarse);
    options.coarse = widgets::switch(ui, control, "Picture", ["Coarse", "Fine"], chosen) == 0;

    let control = widgets::label(ui, row(3.0), "Weather");
    let names = Weather::ALL.map(Weather::name);
    let chosen = usize::from(options.weather == Weather::Clear);
    options.weather = Weather::ALL[widgets::switch(ui, control, "Weather", names, chosen)];

    let control = widgets::label(ui, row(4.0), "Sun");
    widgets::sun(ui, control, &mut options.sun);

    let button = Rect::from_min_max(pos2(rect.left(), rect.bottom() - 44.0), rect.max);
    if widgets::button(ui, button, "Walk inside").clicked() {
        options.walking = true;
    }
}

/// What remains of the closed panel: the house number, which opens it.
fn show_tab(ctx: &egui::Context, options: &mut Options) {
    area(ctx, "tab", Align2::LEFT_TOP, Vec2::splat(MARGIN), |ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(74.0, 50.0), Sense::hover());
        let plate = widgets::house_number(ui, rect, options.spec.seed);
        if plate.on_hover_text("Open the panel").clicked() {
            options.panel = true;
        }
    });
}

/// The keys for walking, at the bottom of the window.
fn show_hints(ctx: &egui::Context) {
    const HINTS: [(&str, &str); 4] = [
        ("W A S D", "walk"),
        ("Shift", "run"),
        ("Mouse", "look"),
        ("Esc", "leave"),
    ];
    area(
        ctx,
        "hints",
        Align2::CENTER_BOTTOM,
        vec2(0.0, -MARGIN),
        |ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(372.0, 34.0), Sense::hover());
            widgets::key_hints(ui, rect, &HINTS);
        },
    );
}
