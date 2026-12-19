//! The control panel and the hints for walking.

use egui::{Align2, Pos2, Rect, Role, Sense, Vec2, pos2, vec2};
use game_toolkit::prelude::egui;
use game_toolkit::prelude::{Frame, Graphics, Result, Ui, winit};

use super::TITLE;
use super::options::Options;
use super::theme;
use super::weather::{Time, Weather};
use crate::building::Building;
use crate::spec::{Kind, Look, Spec, Wear};
use crate::thumbnail;

mod widgets;

use widgets::Turn;

/// Distance from the window's edges.
const MARGIN: f32 = 16.0;
/// Width of the panel.
const WIDTH: f32 = 296.0;
/// Space between its edges and contents.
const PADDING: f32 = 16.0;
/// Height of the whitewashed part.
const WALL: f32 = 206.0;
/// Height of the painted part.
const DADO: f32 = 454.0;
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
    /// The register of all types is open.
    register: bool,
}

impl Panel {
    /// Set up the panel.
    pub fn new(gfx: &Graphics) -> Result<Self> {
        let ui = Ui::new(gfx)?;
        theme::install(&ui.ctx);

        Ok(Self {
            ui,
            picture: None,
            register: false,
        })
    }

    /// How much of the window's left side the open panel covers, in window pixels.
    pub fn covers(&self) -> f32 {
        (MARGIN + WIDTH) * self.ui.ctx.pixels_per_point()
    }

    /// Offer a window event to the panel; whether it was meant for it.
    pub fn on_event(&mut self, event: &winit::event::WindowEvent) -> bool {
        self.ui.on_window_event(event)
    }

    /// Draw the panel over the frame and apply what the user does with it. Someone walking may be
    /// in a lift, given by its storey.
    pub fn show(
        &mut self,
        gfx: &mut Graphics,
        frame: &mut Frame,
        options: &mut Options,
        (building, lift): (&Building, Option<i32>),
    ) {
        let picture = self.picture_of(building);
        let register = &mut self.register;
        self.ui.run(gfx, frame, |ctx| {
            show_all(ctx, options, &picture, register, lift);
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

/// Whatever is over the picture at the moment: the hints for walking, the panel, or its tab.
fn show_all(
    ctx: &egui::Context,
    options: &mut Options,
    picture: &egui::TextureHandle,
    register: &mut bool,
    lift: Option<i32>,
) {
    ctx.accesskit_node_builder(egui::accesskit_root_id(), |node| node.set_label(TITLE));
    if options.walking {
        show_hints(ctx, lift);
    } else if options.panel {
        let was_open = *register;
        show_panel(ctx, options, picture, register);
        if *register {
            show_register(ctx, options, register, !was_open);
        }
    } else {
        show_tab(ctx, options);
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

/// How high something can be that starts at the top margin.
fn room_below(ctx: &egui::Context) -> f32 {
    ctx.content_rect().height() - 2.0 * MARGIN
}

/// The open panel.
fn show_panel(
    ctx: &egui::Context,
    options: &mut Options,
    picture: &egui::TextureHandle,
    register: &mut bool,
) {
    area(ctx, "panel", Align2::LEFT_TOP, Vec2::splat(MARGIN), |ui| {
        widgets::paint_scroll_bar(ui.style_mut());
        // Areas are 400 points high unless told otherwise.
        ui.set_max_height(room_below(ui.ctx()));
        let shown = egui::ScrollArea::vertical().show(ui, |ui| {
            let size = vec2(WIDTH, WALL + LINE + DADO);
            // Keeps the mouse from the scene, but is nothing to stop at with the keyboard.
            let (rect, _) = ui.allocate_exact_size(size, Sense::CLICK | Sense::DRAG);
            let [wall, dado] = widgets::backdrop(ui, rect, WALL, LINE);
            show_building(ui, wall.shrink(PADDING), options, picture, wall.bottom());
            show_controls(ui, dado.shrink(PADDING), options, register);
        });
        widgets::name_scroll_bar(ui, &shown, "Panel");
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
    if widgets::house_number(ui, plate, options.spec.seed, "Another building").clicked() {
        options.spec.seed = next_number(options.spec.seed);
    }

    let text = pos2(plate.right() + 14.0, rect.top() - 2.0);
    let kind = options.spec.kind;
    let font = widgets::fitted(ui, kind.name(), theme::bold(23.0), rect.right() - text.x);
    widgets::text(ui, text, kind.name(), font, theme::INK);
    let (series, city) = kind
        .origin()
        .split_once(", ")
        .unwrap_or((kind.origin(), ""));
    let caption = format!("{series}\n{}", city.replacen(", ", "\n", 1));
    let below = text + vec2(0.0, 28.0);
    widgets::text(ui, below, &caption, theme::plain(13.0), theme::INK_SOFT);
    let written = Rect::from_min_max(text, pos2(rect.right(), plate.bottom()));
    let spoken = format!(
        "House number {}, {}, {}",
        options.spec.seed,
        kind.name(),
        kind.origin()
    );
    widgets::announce_changes(ui, written, "building", &spoken);

    let size = picture.resolution_vec2();
    let corner = pos2((rect.center().x - size.x * 0.5).round(), ground - size.y);
    let whole = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
    let target = Rect::from_min_size(corner, size);
    ui.painter()
        .image(picture.id(), target, whole, egui::Color32::WHITE);
    let spoken = format!("{} as seen from the street", kind.name());
    widgets::announce(ui, target, "picture", Role::Image, &spoken);
}

/// The house number after `number`: down the street from 1 to 199, then from 1 again, so that
/// clicking on reaches every one.
const fn next_number(number: u32) -> u32 {
    number % 199 + 1
}

/// The register of all types beside the panel. A choice closes it. Whoever has `just_opened` it sees the
/// current type first.
fn show_register(ctx: &egui::Context, options: &mut Options, open: &mut bool, just_opened: bool) {
    /// Where each part of the register starts, with its heading.
    const PARTS: [(usize, &str); 6] = [
        (0, "Ukraine"),
        (2, "Soviet Union"),
        (8, "East Germany"),
        (12, "Poland, Latvia, Armenia"),
        (16, "Asia"),
        (25, "The West"),
    ];
    /// Width of the register.
    const BOARD: f32 = 344.0;
    let offset = vec2(MARGIN + WIDTH + 12.0, MARGIN);
    area(ctx, "register", Align2::LEFT_TOP, offset, |ui| {
        let entries = Kind::ALL.map(|kind| {
            let origin = kind.origin();
            (
                kind.name(),
                origin.rsplit_once(", ").map_or(origin, |o| o.1),
            )
        });
        let whole = widgets::register_height(entries.len(), PARTS.len());
        let height = whole.min(room_below(ui.ctx()));
        let (rect, _) = ui.allocate_exact_size(vec2(BOARD, height), Sense::CLICK);
        let chosen = Kind::ALL.iter().position(|k| *k == options.spec.kind);
        let chosen = (chosen.unwrap_or(0), just_opened);
        let choice = widgets::register(ui, rect, &PARTS, &entries, chosen);
        if let Some(i) = choice {
            choose(options, Kind::ALL[i]);
            *open = false;
        }
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            *open = false;
        }
    });
}

/// Switch to a building of `kind` with its usual number of stairwells.
const fn choose(options: &mut Options, kind: Kind) {
    options.spec = Spec {
        wear: options.spec.wear,
        ..Spec::usual(kind, options.spec.seed)
    };
}

/// The lower part: everything one can set.
fn show_controls(ui: &mut egui::Ui, rect: Rect, options: &mut Options, register: &mut bool) {
    let row = |i: f32| {
        let top = rect.top() + i * (ROW + 10.0);
        Rect::from_min_size(pos2(rect.left(), top), vec2(rect.width(), ROW))
    };

    let control = widgets::label(ui, row(0.0), "Type");
    let kind = options.spec.kind;
    let at = Kind::ALL.iter().position(|k| *k == kind).unwrap_or(0);
    match widgets::chooser(ui, control, "Type", kind.name(), *register) {
        Some(Turn::Back) => choose(
            options,
            Kind::ALL[(at + Kind::ALL.len() - 1) % Kind::ALL.len()],
        ),
        Some(Turn::On) => choose(options, Kind::ALL[(at + 1) % Kind::ALL.len()]),
        Some(Turn::List) => *register = !*register,
        None => {}
    }

    let control = widgets::label(ui, row(1.0), "Stairwells");
    let range = options.spec.kind.sections();
    options.spec.sections =
        widgets::stepper(ui, control, "Stairwells", options.spec.sections, range);

    let control = widgets::label(ui, row(2.0), "Condition");
    let names = Wear::ALL.map(Wear::name);
    let chosen = Wear::ALL.iter().position(|w| *w == options.spec.wear);
    options.spec.wear =
        Wear::ALL[widgets::switch(ui, control, "Condition", names, chosen.unwrap_or(1))];

    let control = widgets::label(ui, row(3.0), "Finish");
    let names = Look::ALL.map(Look::name);
    let chosen = Look::ALL.iter().position(|l| *l == options.look);
    options.look = Look::ALL[widgets::switch(ui, control, "Finish", names, chosen.unwrap_or(0))];

    let control = widgets::label(ui, row(4.0), "Picture");
    let chosen = usize::from(!options.coarse);
    options.coarse = widgets::switch(ui, control, "Picture", ["Coarse", "Fine"], chosen) == 0;

    let control = widgets::label(ui, row(5.0), "Weather");
    let names = Weather::ALL.map(Weather::name);
    let chosen = usize::from(options.weather == Weather::Clear);
    options.weather = Weather::ALL[widgets::switch(ui, control, "Weather", names, chosen)];

    let control = widgets::label(ui, row(6.0), "Time");
    let names = Time::ALL.map(Time::name);
    let chosen = usize::from(options.time == Time::Night);
    options.time = Time::ALL[widgets::switch(ui, control, "Time", names, chosen)];

    let is_moon = options.time == Time::Night;
    let control = widgets::label(ui, row(7.0), if is_moon { "Moon" } else { "Sun" });
    widgets::sun(ui, control, is_moon, &mut options.sun);

    let control = widgets::label(ui, row(8.0), "Around it");
    let chosen = usize::from(options.city > 0);
    let choice = widgets::switch(ui, control, "Around it", ["Land", "City"], chosen);
    if choice != chosen {
        options.city = u32::from(choice == 1);
    }

    let button = Rect::from_min_max(pos2(rect.left(), rect.bottom() - 44.0), rect.max);
    if widgets::button(ui, button, "Walk inside").clicked() {
        options.walking = true;
    }
}

/// What remains of the closed panel: the house number, which opens it.
fn show_tab(ctx: &egui::Context, options: &mut Options) {
    area(ctx, "tab", Align2::LEFT_TOP, Vec2::splat(MARGIN), |ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(74.0, 50.0), Sense::hover());
        let plate = widgets::house_number(ui, rect, options.spec.seed, "Open the panel");
        if plate.on_hover_text("Open the panel").clicked() {
            options.panel = true;
        }
    });
}

/// The keys for walking, or for the lift one is in, at the bottom of the window.
fn show_hints(ctx: &egui::Context, lift: Option<i32>) {
    const HINTS: [(&str, &str); 5] = [
        ("W A S D", "walk"),
        ("Shift", "run"),
        ("Mouse", "look"),
        ("F", "flashlight"),
        ("Esc", "leave"),
    ];
    area(
        ctx,
        "hints",
        Align2::CENTER_BOTTOM,
        vec2(0.0, -MARGIN),
        |ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(476.0, 34.0), Sense::hover());
            let Some(storey) = lift else {
                widgets::key_hints(ui, rect, &HINTS);
                return;
            };

            let storey = format!("storey {}", storey + 1);
            let hints = [("E", "up"), ("Q", "down"), ("Lift", storey.as_str())];
            widgets::key_hints(ui, rect, &hints);
        },
    );
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use egui::accesskit::{Action, Live, Node, Toggled};

    use super::*;

    /// What a screen reader gets to know of everything that is shown, with events of its own.
    fn tree(
        options: &mut Options,
        (mut register, lift): (bool, Option<i32>),
        events: Vec<egui::Event>,
    ) -> Vec<(egui::accesskit::NodeId, Node)> {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        ctx.enable_accesskit();
        let image = egui::ColorImage::filled([8, 8], egui::Color32::WHITE);
        let picture = ctx.load_texture("test", image, egui::TextureOptions::NEAREST);
        let mut nodes = Vec::new();
        // Areas only appear in the second pass, once their size is known.
        for events in [Vec::new(), Vec::new(), events, Vec::new()] {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 600.0))),
                events,
                ..egui::RawInput::default()
            };
            let mut output = ctx.run_pass(input, |ctx| {
                show_all(ctx, options, &picture, &mut register, lift);
            });
            output.textures_delta.clear();
            let update = output.platform_output.accesskit_update;
            nodes = update.expect("it is switched on").nodes;
        }

        nodes
    }

    /// What a node is called.
    fn name(node: &Node) -> &str {
        node.label().or(node.value()).unwrap_or_default()
    }

    /// The node called `wanted`.
    fn find<'a, I>(nodes: &'a [(I, Node)], wanted: &str) -> &'a (I, Node) {
        let found = nodes.iter().find(|(_, node)| name(node) == wanted);
        let names: Vec<_> = nodes.iter().map(|(_, node)| name(node)).collect();

        found.unwrap_or_else(|| panic!("no {wanted} in {names:?}"))
    }

    #[test]
    fn every_control_has_a_name() {
        let panel = Options::default();
        let closed = Options {
            panel: false,
            ..panel
        };
        let walking = Options {
            walking: true,
            ..panel
        };
        let cases = [
            (panel, (false, None), 22 + 1),
            // Both are higher than the window, so each has a scroll bar.
            (panel, (true, None), 22 + Kind::ALL.len() + 2),
            (closed, (false, None), 1),
            (walking, (false, None), 0),
            (walking, (false, Some(2)), 0),
        ];
        for (mut options, state, controls) in cases {
            let nodes = tree(&mut options, state, Vec::new());
            let of_use = |node: &Node| {
                node.supports_action(Action::Focus) || node.supports_action(Action::Click)
            };
            let found: Vec<_> = nodes.iter().filter(|(_, node)| of_use(node)).collect();
            let names: BTreeSet<_> = found.iter().map(|(_, node)| name(node)).collect();

            assert_eq!(found.len(), controls, "{state:?}: {names:?}");
            assert_eq!(names.len(), controls, "{state:?}: {names:?}");
            assert!(!names.contains(""), "{state:?}: {names:?}");
            assert!(found.iter().all(|(_, node)| node.role() != Role::Unknown));
        }
    }

    #[test]
    fn values_are_announced() {
        let mut options = Options {
            spec: Spec {
                sections: 1,
                ..Spec::usual(Kind::P44, 17)
            },
            ..Options::default()
        };
        let nodes = tree(&mut options, (true, None), Vec::new());
        let node = |name| &find(&nodes, name).1;

        node("House number 17: Another building");
        for text in [
            "House number 17, P-44, 17 storeys, Moscow, from 1978",
            "Stairwells: 1",
        ] {
            assert_eq!(node(text).live(), Some(Live::Polite), "{text}");
        }
        node("P-44 as seen from the street");
        node("Type: P-44, close the list");
        assert!(node("Stairwells: 1, fewer").is_disabled());
        assert!(!node("Stairwells: 1, more").is_disabled());
        assert_eq!(node("Picture: Coarse").toggled(), Some(Toggled::False));
        assert_eq!(node("Picture: Fine").toggled(), Some(Toggled::True));
        assert_eq!(node("P-44, from 1978").toggled(), Some(Toggled::True));
        assert_eq!(node("East Germany").role(), Role::Heading);
        let sun = node("Sun");
        assert_eq!(sun.numeric_value(), Some(0.62));
        assert_eq!(sun.min_numeric_value(), Some(0.0));
        assert_eq!(sun.max_numeric_value(), Some(1.0));

        options.walking = true;
        find(
            &tree(&mut options, (false, Some(2)), Vec::new()),
            "E: up, Q: down, Lift: storey 3",
        );
    }

    #[test]
    fn screen_readers_move_the_sun() {
        use egui::accesskit::{ActionData, ActionRequest, TreeId};

        let mut options = Options {
            sun: 0.5,
            ..Options::default()
        };
        let sun = find(&tree(&mut options, (false, None), Vec::new()), "Sun").0;
        for (action, data, place) in [
            (Action::SetValue, Some(ActionData::NumericValue(0.25)), 0.25),
            (Action::SetValue, Some(ActionData::NumericValue(7.0)), 1.0),
            (Action::Decrement, None, 0.96),
            (Action::Increment, None, 1.0),
        ] {
            let request = ActionRequest {
                action,
                target_tree: TreeId::ROOT,
                target_node: sun,
                data,
            };
            let event = egui::Event::AccessKitActionRequest(request);
            tree(&mut options, (false, None), vec![event]);

            assert!((options.sun - place).abs() < 1e-6, "{action:?}");
        }
    }

    #[test]
    fn clicking_on_reaches_every_house_number() {
        for start in [17, 110, 199, u32::MAX] {
            let numbers = std::iter::successors(Some(start), |n| Some(next_number(*n)));
            let seen: BTreeSet<u32> = numbers.skip(1).take(199).collect();

            assert_eq!(seen, (1..=199).collect(), "from {start}");
        }
    }
}
