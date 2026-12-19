//! The panel's own controls, drawn to match [`theme`].
//!
//! Each reports itself to egui like the standard ones, so keyboard focus and screen readers work.
//! They only know what is reported: painted text means nothing to them. So a control's name says
//! what it belongs to and what is set, e.g. "Picture: Fine" or "Stairwells: 4, more".

use std::ops::RangeInclusive;

use egui::accesskit::{Action, ActionData, Live};
use egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontId, Id, Pos2, Rect, Response, Role, Sense,
    Shape, Stroke, StrokeKind, WidgetInfo, pos2, vec2,
};
use game_toolkit::prelude::egui;

use super::super::theme;

/// Corners of the panel and of buttons.
const ROUND: u8 = 3;
/// Width of the labels left of the controls.
const LABELS: f32 = 92.0;

/// The panel's background: a piece of stairwell wall. Returns its upper and lower part.
pub(super) fn backdrop(ui: &egui::Ui, rect: Rect, wall: f32, line: f32) -> [Rect; 2] {
    let painter = ui.painter();
    let upper = Rect::from_min_size(rect.min, vec2(rect.width(), wall));
    let lower = Rect::from_min_max(pos2(rect.left(), upper.bottom() + line), rect.max);
    // A hard shadow: the panel is a board, not a cloud.
    let shadow = rect.translate(vec2(4.0, 4.0));
    painter.rect_filled(
        shadow,
        CornerRadius::same(ROUND),
        Color32::from_black_alpha(70),
    );
    painter.rect_filled(rect, CornerRadius::same(ROUND), theme::OIL_PAINT);
    let top = CornerRadius {
        nw: ROUND,
        ne: ROUND,
        sw: 0,
        se: 0,
    };
    painter.rect_filled(upper, top, theme::WHITEWASH);
    let middle = Rect::from_min_max(upper.left_bottom(), lower.right_top());
    painter.rect_filled(middle, CornerRadius::ZERO, theme::OXIDE);

    [upper, lower]
}

/// Tell screen readers about something painted within `rect` that is not a control. `id` has to be
/// unique within `ui`.
pub(super) fn announce(ui: &egui::Ui, rect: Rect, id: &str, kind: Role, text: &str) -> Response {
    let response = ui.interact(rect, ui.scope_id().with(id), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(kind, true, text));

    response
}

/// Like [`announce`], for a text that is read out whenever it changes. Screen readers don't say so
/// when a button gets another name.
pub(super) fn announce_changes(ui: &egui::Ui, rect: Rect, id: &str, text: &str) {
    let response = announce(ui, rect, id, Role::Label, text);
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_live(Live::Polite));
}

/// Text with its upper left corner at `at`.
pub(super) fn text(ui: &egui::Ui, at: Pos2, text: &str, font: FontId, color: Color32) {
    ui.painter().text(at, Align2::LEFT_TOP, text, font, color);
}

/// `font`, made smaller if needed so that `text` fits in `width` points, e.g. a long type name.
pub(super) fn fitted(ui: &egui::Ui, text: &str, font: FontId, width: f32) -> FontId {
    let wide = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font.clone(), Color32::WHITE)
        .size()
        .x;
    if wide <= width {
        return font;
    }

    FontId::new((font.size * width / wide).floor(), font.family)
}

/// The label of a row; returns the space left for its control.
pub(super) fn label(ui: &egui::Ui, row: Rect, name: &str) -> Rect {
    let at = row.left_center();
    ui.painter().text(
        at,
        Align2::LEFT_CENTER,
        name,
        theme::plain(15.0),
        theme::CHALK,
    );

    Rect::from_min_max(pos2(row.left() + LABELS, row.top()), row.max)
}

/// Make `rect` a button, announced with `name`. `id` has to be unique within `ui`, and stay when
/// the name changes: the keyboard focus goes with it.
fn interact(ui: &egui::Ui, rect: Rect, id: &str, name: &str) -> Response {
    let response = clickable(ui, rect, id);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));

    response
}

/// Make `rect` clickable as one of several options, announced with whether it is the `chosen` one.
/// `name` has to be unique within `ui`.
fn interact_option(ui: &egui::Ui, rect: Rect, name: &str, chosen: bool) -> Response {
    let response = clickable(ui, rect, name);
    response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, chosen, name));

    response
}

/// Make `rect` clickable without announcing it. `id` has to be unique within `ui`.
fn clickable(ui: &egui::Ui, rect: Rect, id: &str) -> Response {
    let id: Id = ui.scope_id().with(id);

    ui.interact(rect, id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
}

/// Outline a control that has the keyboard focus.
fn focus_ring(ui: &egui::Ui, response: &Response, rect: Rect) {
    if response.has_focus() {
        let stroke = Stroke::new(2.0, theme::SUN);
        ui.painter().rect_stroke(
            rect.expand(2.0),
            CornerRadius::same(ROUND + 2),
            stroke,
            StrokeKind::Outside,
        );
    }
}

/// The building's number on an enamel plate. `action` announces what a click on it does.
pub(super) fn house_number(ui: &egui::Ui, rect: Rect, number: u32, action: &str) -> Response {
    let name = format!("House number {number}: {action}");
    let response = interact(ui, rect, action, &name);
    let pressed = response.is_pointer_button_down_on();
    let plate = rect.translate(vec2(0.0, if pressed { 2.0 } else { 0.0 }));
    let painter = ui.painter();
    let corners = CornerRadius::same(7);
    if !pressed {
        let shadow = plate.translate(vec2(2.0, 3.0));
        painter.rect_filled(shadow, corners, Color32::from_black_alpha(80));
    }

    let lit = if response.hovered() { 0.12 } else { 0.0 };
    painter.rect_filled(
        plate,
        corners,
        theme::ENAMEL.lerp_to_gamma(Color32::WHITE, lit),
    );
    let rim = Stroke::new(2.0, theme::CHALK);
    painter.rect_stroke(
        plate.shrink(4.0),
        CornerRadius::same(4),
        rim,
        StrokeKind::Inside,
    );
    let size = plate.height() * 0.68;
    let font = theme::bold(size);
    painter.text(
        plate.center(),
        Align2::CENTER_CENTER,
        number,
        font,
        theme::CHALK,
    );
    add_sheen(ui, plate);
    focus_ring(ui, &response, plate);

    response
}

/// Screws and the slanted reflection that make a plate look like enamel.
fn add_sheen(ui: &egui::Ui, plate: Rect) {
    let painter = ui.painter();
    for x in [plate.left() + 10.0, plate.right() - 10.0] {
        let screw = pos2(x, plate.center().y);
        painter.circle_filled(screw, 2.5, theme::WHITEWASH_SHADE);
        painter.circle_stroke(screw, 2.5, Stroke::new(1.0, Color32::from_black_alpha(110)));
    }

    let (top, bottom) = (plate.top() + 1.0, plate.bottom() - 1.0);
    let at = |share: f32| plate.left() + plate.width() * share;
    let gleam = vec![
        pos2(at(0.60), top),
        pos2(at(0.80), top),
        pos2(at(0.56), bottom),
        pos2(at(0.36), bottom),
    ];
    let white = Color32::from_white_alpha(20);
    painter.add(Shape::convex_polygon(gleam, white, Stroke::NONE));
}

/// One of a few options, side by side in a trough. Returns the chosen one.
pub(super) fn switch<const N: usize>(
    ui: &egui::Ui,
    rect: Rect,
    name: &str,
    options: [&str; N],
    chosen: usize,
) -> usize {
    ui.painter()
        .rect_filled(rect, CornerRadius::same(ROUND), theme::OIL_PAINT_DEEP);
    let share = vec2(rect.width() / units(N), rect.height());
    let mut result = chosen;
    let slide =
        ui.ctx()
            .animate_value_with_time(ui.scope_id().with((name, "slide")), units(chosen), 0.1);
    let knob = Rect::from_min_size(rect.min + vec2(share.x * slide, 0.0), share).shrink(3.0);
    ui.painter()
        .rect_filled(knob, CornerRadius::same(2), theme::WHITEWASH);
    for (i, option) in options.into_iter().enumerate() {
        let left = rect.left() + share.x * units(i);
        let part = Rect::from_min_size(pos2(left, rect.top()), share);
        let response = interact_option(ui, part, &format!("{name}: {option}"), i == chosen);
        if response.clicked() {
            result = i;
        }

        let color = if i == chosen {
            theme::INK
        } else {
            theme::CHALK
        };
        ui.painter().text(
            part.center(),
            Align2::CENTER_CENTER,
            option,
            theme::bold(16.0),
            color,
        );
        focus_ring(ui, &response, part);
    }

    result
}

/// A small count for layout.
fn units(n: usize) -> f32 {
    u8::try_from(n).map_or(0.0, f32::from)
}

/// A number with buttons for one less and one more. Returns the new number.
pub(super) fn stepper(
    ui: &egui::Ui,
    rect: Rect,
    name: &str,
    value: i32,
    range: RangeInclusive<i32>,
) -> i32 {
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(ROUND), theme::OIL_PAINT_DEEP);
    let font = theme::bold(18.0);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        value,
        font,
        theme::CHALK,
    );
    announce_changes(ui, rect, name, &format!("{name}: {value}"));

    let mut result = value;
    for (delta, verb, side) in [(-1, "fewer", rect.left()), (1, "more", rect.right())] {
        let left = if delta < 0 { side } else { side - 40.0 };
        let part = Rect::from_min_size(pos2(left, rect.top()), vec2(40.0, rect.height()));
        let response = clickable(ui, part, &format!("{name}: {verb}"));
        let next = value + delta;
        let possible = range.contains(&next);
        response.widget_info(|| {
            let name = format!("{name}: {value}, {verb}");
            WidgetInfo::labeled(Role::Button, possible, name)
        });
        if response.clicked() && possible {
            result = next;
        }

        let button = part.shrink(3.0);
        let fill = if response.hovered() && possible {
            theme::OIL_PAINT_LIGHT
        } else {
            theme::OIL_PAINT
        };
        painter.rect_filled(button, CornerRadius::same(2), fill);
        let color = if possible {
            theme::CHALK
        } else {
            theme::CHALK.gamma_multiply(0.35)
        };
        add_sign(ui, button.center(), delta > 0, color);
        focus_ring(ui, &response, part);
    }

    result
}

/// What a click on a [`chooser`] asks for.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(super) enum Turn {
    /// The entry before.
    Back,
    /// The next entry.
    On,
    /// The whole list, or to close it.
    List,
}

/// One of many: its name between arrows to its neighbours. The name opens the list.
pub(super) fn chooser(
    ui: &egui::Ui,
    rect: Rect,
    name: &str,
    value: &str,
    open: bool,
) -> Option<Turn> {
    /// Width of the arrows.
    const ARROW: f32 = 28.0;
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(ROUND), theme::OIL_PAINT_DEEP);
    let mut turn = None;
    let middle = rect.shrink2(vec2(ARROW, 0.0));
    let verb = if open { "close the list" } else { "show all" };
    let list = interact(ui, middle, name, &format!("{name}: {value}, {verb}"));
    if list.clicked() {
        turn = Some(Turn::List);
    }

    let face = middle.shrink2(vec2(0.0, 3.0));
    if open || list.hovered() {
        let fill = if open {
            theme::WHITEWASH
        } else {
            theme::OIL_PAINT_LIGHT
        };
        painter.rect_filled(face, CornerRadius::same(2), fill);
    }
    let color = if open { theme::INK } else { theme::CHALK };
    let centre = middle.center();
    let font = fitted(ui, value, theme::bold(17.0), face.width() - 8.0);
    painter.text(centre, Align2::CENTER_CENTER, value, font, color);
    focus_ring(ui, &list, middle);

    for (way, verb, left) in [
        (Turn::Back, "previous", rect.left()),
        (Turn::On, "next", rect.right() - ARROW),
    ] {
        let part = Rect::from_min_size(pos2(left, rect.top()), vec2(ARROW, rect.height()));
        let name = format!("{name}: {verb}");
        let response = interact(ui, part, &name, &name);
        if response.clicked() {
            turn = Some(way);
        }

        let button = part.shrink(3.0);
        let fill = if response.hovered() {
            theme::OIL_PAINT_LIGHT
        } else {
            theme::OIL_PAINT
        };
        painter.rect_filled(button, CornerRadius::same(2), fill);
        let side = if way == Turn::On { 3.0 } else { -3.0 };
        let tip = button.center() + vec2(side, 0.0);
        let stroke = Stroke::new(2.0, theme::CHALK);
        for end in [-5.5, 5.5] {
            painter.line_segment([tip, tip + vec2(-side * 1.8, end)], stroke);
        }
        focus_ring(ui, &response, part);
    }

    turn
}

/// Height of an entry of a [`register`].
const ENTRY: f32 = 28.0;
/// Height of a heading in it.
const HEADING: f32 = 34.0;
/// Space around its contents.
const FRAME: f32 = 14.0;

/// The height of a register with so many entries and headings.
pub(super) fn register_height(entries: usize, headings: usize) -> f32 {
    units(entries) * ENTRY + units(headings) * HEADING + 2.0 * FRAME
}

/// A board like the register of tenants beside a street door: each of `entries` is a name and a
/// remark, `parts` say before which of them a heading goes. Scrolls if `rect` is lower than
/// [`register_height`]. The entry `chosen` stands out, and comes into view if `is_sought`. Returns the one
/// clicked.
pub(super) fn register(
    ui: &mut egui::Ui,
    rect: Rect,
    parts: &[(usize, &str)],
    entries: &[(&str, &str)],
    (chosen, is_sought): (usize, bool),
) -> Option<usize> {
    let painter = ui.painter();
    let corners = CornerRadius::same(ROUND);
    let shadow = rect.translate(vec2(4.0, 4.0));
    painter.rect_filled(shadow, corners, Color32::from_black_alpha(70));
    painter.rect_filled(rect, corners, theme::WHITEWASH);
    let rim = Stroke::new(2.0, theme::OIL_PAINT);
    painter.rect_stroke(rect.shrink(4.0), corners, rim, StrokeKind::Inside);

    let inside = egui::UiBuilder::new().max_rect(rect.shrink(FRAME));
    let scrolled = ui.scope_builder(inside, |ui| {
        paint_scroll_bar(ui.style_mut());
        let list = egui::ScrollArea::vertical().auto_shrink(false);
        let shown = list.show(ui, |ui| {
            let height = register_height(entries.len(), parts.len()) - 2.0 * FRAME;
            let size = vec2(ui.available_width(), height);
            let (list, _) = ui.allocate_exact_size(size, egui::Sense::hover());
            register_entries(ui, list, parts, entries, (chosen, is_sought))
        });
        name_scroll_bar(ui, &shown, "All types");

        shown.inner
    });

    scrolled.inner
}

/// A scroll bar in the colours of the panel, and is in plain sight whenever there is more to see.
pub(super) fn paint_scroll_bar(style: &mut egui::Style) {
    style.spacing.scroll = egui::style::ScrollStyle {
        bar_width: 8.0,
        ..egui::style::ScrollStyle::solid()
    };
    style.visuals.extreme_bg_color = theme::WHITEWASH_SHADE;
    let widgets = &mut style.visuals.widgets;
    widgets.inactive.bg_fill = theme::OIL_PAINT;
    widgets.hovered.bg_fill = theme::OIL_PAINT_LIGHT;
    widgets.active.bg_fill = theme::OIL_PAINT_DEEP;
}

/// Tell screen readers what the scroll bar of `area` is for and how far down it is, from 0 to 1.
/// egui only says that it is one.
pub(super) fn name_scroll_bar<R>(
    ui: &egui::Ui,
    area: &egui::scroll_area::ScrollAreaOutput<R>,
    name: &str,
) {
    // egui numbers the directions: 1 is down.
    let bar = area.id.with(1_usize);
    if !ui.ctx().has_accesskit_node(bar) {
        return;
    }

    let hidden = (area.content_size.y - area.inner_rect.height()).max(1.0);
    ui.ctx().accesskit_node_builder(bar, |node| {
        node.set_label(name);
        node.set_numeric_value(f64::from(area.state.clamped_offset().y / hidden));
        node.set_min_numeric_value(0.0);
        node.set_max_numeric_value(1.0);
    });
}

/// The headings and entries of a register within `rect`. Returns the one clicked.
fn register_entries(
    ui: &egui::Ui,
    rect: Rect,
    parts: &[(usize, &str)],
    entries: &[(&str, &str)],
    (chosen, is_sought): (usize, bool),
) -> Option<usize> {
    let painter = ui.painter();
    let mut clicked = None;
    let mut top = rect.top() - 4.0;
    for (i, (name, remark)) in entries.iter().enumerate() {
        if let Some((_, heading)) = parts.iter().find(|(first, _)| *first == i) {
            let at = pos2(rect.left() + 8.0, top + HEADING - 6.0);
            let font = theme::bold(15.0);
            let written = painter.text(at, Align2::LEFT_BOTTOM, heading, font, theme::OXIDE);
            announce(ui, written, heading, Role::Heading, heading);
            top += HEADING;
        }

        let row = Rect::from_min_size(pos2(rect.left(), top), vec2(rect.width(), ENTRY));
        let entry = register_entry(ui, row, [name, remark], i == chosen);
        if entry.clicked() {
            clicked = Some(i);
        }
        // Whoever uses the keyboard has to see where they are.
        if entry.gained_focus() || is_sought && i == chosen {
            entry.scroll_to_me(None);
        }
        top += ENTRY;
    }

    clicked
}

/// One line of a register: the name at the left, a remark at the right.
fn register_entry(ui: &egui::Ui, row: Rect, [name, remark]: [&str; 2], chosen: bool) -> Response {
    let response = interact_option(ui, row, &format!("{name}, {remark}"), chosen);
    let painter = ui.painter();
    let (fill, ink, soft) = if chosen {
        (theme::ENAMEL, theme::CHALK, theme::CHALK)
    } else if response.hovered() {
        (theme::WHITEWASH_SHADE, theme::INK, theme::INK)
    } else {
        (Color32::TRANSPARENT, theme::INK, theme::INK_SOFT)
    };
    let face = row.shrink2(vec2(0.0, 1.0));
    painter.rect_filled(face, CornerRadius::same(ROUND), fill);
    let left = row.left_center() + vec2(8.0, 0.0);
    painter.text(left, Align2::LEFT_CENTER, name, theme::bold(18.0), ink);
    let right = row.right_center() - vec2(8.0, 0.0);
    painter.text(
        right,
        Align2::RIGHT_CENTER,
        remark,
        theme::plain(13.0),
        soft,
    );
    focus_ring(ui, &response, face);

    response
}

/// A plus or minus sign around `at`.
fn add_sign(ui: &egui::Ui, at: Pos2, plus: bool, color: Color32) {
    let stroke = Stroke::new(2.0, color);
    ui.painter()
        .line_segment([at - vec2(5.0, 0.0), at + vec2(5.0, 0.0)], stroke);
    if plus {
        ui.painter()
            .line_segment([at - vec2(0.0, 5.0), at + vec2(0.0, 5.0)], stroke);
    }
}

/// A slider moving the sun, or the moon, around the sky; `turn` is 0 to 1.
pub(super) fn sun(ui: &egui::Ui, rect: Rect, is_moon: bool, turn: &mut f32) {
    /// How far an arrow key goes.
    const STEP: f32 = 0.04;
    let response = ui.interact(rect, ui.scope_id().with("sun"), Sense::click_and_drag());
    let response = response.on_hover_cursor(CursorIcon::Grab);
    let track = rect.shrink2(vec2(10.0, 0.0));
    if let Some(pointer) = response.interact_pointer_pos() {
        *turn = ((pointer.x - track.left()) / track.width()).clamp(0.0, 1.0);
    }
    if response.has_focus() {
        let step = ui.input(|i| {
            let pressed = |key| f32::from(i.key_pressed(key));
            pressed(egui::Key::ArrowRight) - pressed(egui::Key::ArrowLeft)
        });
        *turn = (*turn + step * STEP).clamp(0.0, 1.0);
    }
    if let Some(wish) = wish_of_screen_reader(ui, response.id, *turn, STEP) {
        *turn = wish.clamp(0.0, 1.0);
    }

    let (name, color) = if is_moon {
        ("Moon", theme::MOON)
    } else {
        ("Sun", theme::SUN)
    };
    // Rounded, as some read out all the digits.
    let rounded = (f64::from(*turn) * 100.0).round() / 100.0;
    response.widget_info(|| WidgetInfo::slider(true, rounded, name));
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_min_numeric_value(0.0);
        node.set_max_numeric_value(1.0);
        node.set_numeric_value_step(f64::from(STEP));
        node.add_action(Action::SetValue);
        node.add_action(Action::Increment);
        node.add_action(Action::Decrement);
    });
    let painter = ui.painter();
    let trough = Rect::from_center_size(rect.center(), vec2(rect.width(), 6.0));
    painter.rect_filled(trough, CornerRadius::same(3), theme::OIL_PAINT_DEEP);
    let at = pos2(track.left() + track.width() * *turn, rect.center().y);
    let grown = if response.hovered() || response.dragged() {
        1.5
    } else {
        0.0
    };
    for i in 0..if is_moon { 0 } else { 8_u8 } {
        let ray = egui::Vec2::angled(f32::from(i) * std::f32::consts::FRAC_PI_4);
        let ends = [at + ray * (8.5 + grown), at + ray * (12.0 + grown)];
        painter.line_segment(ends, Stroke::new(1.5, color));
    }

    painter.circle_filled(at, 6.5 + grown, color);
    focus_ring(ui, &response, rect);
}

/// Where a screen reader wants the slider `id`, which is at `value` and moves in steps of `step`.
fn wish_of_screen_reader(ui: &egui::Ui, id: Id, value: f32, step: f32) -> Option<f32> {
    ui.input(|i| {
        let wishes = [Action::SetValue, Action::Increment, Action::Decrement]
            .into_iter()
            .flat_map(|action| i.accesskit_action_requests(id, action));

        wishes
            .last()
            .and_then(|wish| match (wish.action, &wish.data) {
                (Action::Increment, _) => Some(value + step),
                (Action::Decrement, _) => Some(value - step),
                #[expect(clippy::cast_possible_truncation, reason = "it is 0 to 1")]
                (_, Some(ActionData::NumericValue(wish))) => Some(*wish as f32),
                _ => None,
            })
    })
}

/// The panel's main button.
pub(super) fn button(ui: &egui::Ui, rect: Rect, name: &str) -> Response {
    let response = interact(ui, rect, name, name);
    let pressed = response.is_pointer_button_down_on();
    let face = rect.translate(vec2(0.0, if pressed { 2.0 } else { 0.0 }));
    let painter = ui.painter();
    if !pressed {
        let edge = rect.translate(vec2(0.0, 3.0));
        painter.rect_filled(edge, CornerRadius::same(ROUND), theme::OIL_PAINT_DEEP);
    }

    let fill = if response.hovered() {
        theme::OXIDE_LIGHT
    } else {
        theme::OXIDE
    };
    painter.rect_filled(face, CornerRadius::same(ROUND), fill);
    painter.text(
        face.center(),
        Align2::CENTER_CENTER,
        name,
        theme::bold(20.0),
        theme::CHALK,
    );
    focus_ring(ui, &response, face);

    response
}

/// Keys and what they do, in a row.
pub(super) fn key_hints(ui: &egui::Ui, rect: Rect, hints: &[(&str, &str)]) {
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(ROUND), theme::OIL_PAINT);
    let spoken: Vec<_> = hints.iter().map(|(k, a)| format!("{k}: {a}")).collect();
    announce_changes(ui, rect, "hints", &spoken.join(", "));
    let mut pieces = Vec::new();
    for &(key, action) in hints {
        let key = painter.layout_no_wrap(key.to_owned(), theme::bold(15.0), theme::INK);
        let action = painter.layout_no_wrap(action.to_owned(), theme::plain(14.0), theme::CHALK);
        pieces.push((key, action));
    }

    // Padding of a key cap, then the gaps after a key and after an action.
    let (cap, near, far) = (6.0, 6.0, 18.0);
    let width = |(key, action): &(_, _)| {
        let (key, action): (&std::sync::Arc<egui::Galley>, &std::sync::Arc<egui::Galley>) =
            (key, action);
        key.size().x + 2.0 * cap + near + action.size().x + far
    };
    let total: f32 = pieces.iter().map(width).sum::<f32>() - far;
    let mut x = rect.center().x - total * 0.5;
    for (key, action) in pieces {
        let size = vec2(key.size().x + 2.0 * cap, 22.0);
        let face = Rect::from_min_size(pos2(x, rect.center().y - 11.0), size);
        painter.rect_filled(face, CornerRadius::same(2), theme::WHITEWASH);
        let centre = face.center() - key.size() * 0.5;
        painter.galley(centre, key, theme::INK);
        x = face.right() + near;
        let advance = action.size().x;
        let at = pos2(x, rect.center().y - action.size().y * 0.5);
        painter.galley(at, action, theme::CHALK);
        x += advance + far;
    }
}
