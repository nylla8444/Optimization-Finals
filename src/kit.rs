//! Custom-painted widgets from the Figma component set: cards, buttons, chips, fields and popovers.

use eframe::egui::{
    self, Align, Color32, Context, CornerRadius, FontFamily, FontId, Frame, Galley, Id, Margin, Popup,
    PopupCloseBehavior, Pos2, Rect, Response, RichText, Sense, Shape, Stroke, StrokeKind, TextEdit, Ui, Vec2,
    emath::{TSTransform, easing},
    epaint::RectShape,
    pos2, vec2,
};
use std::sync::Arc;

use crate::icons::Icon;
use crate::theme::{Palette, medium, mono_medium, semibold};

pub const CARD_RADIUS: u8 = 22;

pub fn font(size: f32, family: FontFamily) -> FontId {
    FontId::new(size, family)
}

pub fn text(ui: &Ui, s: impl Into<String>, font: FontId, color: Color32) -> Arc<Galley> {
    ui.painter().layout_no_wrap(s.into(), font, color)
}

/// Paint a galley with its left edge at `x`, vertically centered on `y`.
pub fn paint_text(ui: &Ui, galley: &Arc<Galley>, x: f32, y: f32) {
    ui.painter().galley(pos2(x, y - galley.size().y / 2.0), galley.clone(), Color32::PLACEHOLDER);
}

pub fn heading(ui: &mut Ui, s: &str, size: f32, color: Color32) -> Response {
    ui.label(RichText::new(s).font(font(size, semibold())).color(color))
}

/// White card with a hairline and a soft shadow.
pub fn card(ui: &Ui, rect: Rect, pal: &Palette) {
    let painter = ui.painter();
    painter.add(pal.card_shadow().as_shape(rect, CornerRadius::same(CARD_RADIUS)));
    painter.rect(rect, CARD_RADIUS, pal.card, Stroke::new(1.0, pal.border), StrokeKind::Inside);
}

/// A card that grows with its content, for the stacked right column.
pub fn flow_card<R>(ui: &mut Ui, pal: &Palette, fill: Color32, min_height: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let stroke = if fill == pal.card { Stroke::new(1.0, pal.border) } else { Stroke::NONE };
    Frame::new()
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CARD_RADIUS)
        .shadow(pal.card_shadow())
        .inner_margin(Margin::same(20))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height((min_height - 40.0).max(0.0));
            add(ui)
        })
        .inner
}

/// Run `add` in a top-down child Ui that fills `rect` and is clipped to it.
pub fn inside<R>(ui: &mut Ui, rect: Rect, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::top_down(Align::Min)), |ui| {
        ui.shrink_clip_rect(rect.expand(2.0));
        add(ui)
    })
    .inner
}

#[derive(Clone, Copy)]
struct Tween {
    from: f64,
    to: f64,
    start: f64,
}

/// Ease toward `target` over `duration` seconds (strong ease-out), starting from the value on screen,
/// so a new target mid-flight never jumps. With `animate` false the value snaps.
pub fn tween(ctx: &Context, id: Id, target: f64, duration: f64, animate: bool) -> f64 {
    let now = ctx.input(|i| i.time);
    let value_at = |t: &Tween| {
        let p = ((now - t.start) / duration).clamp(0.0, 1.0);
        let eased = 1.0 - (1.0 - p).powi(4);
        t.from + (t.to - t.from) * eased
    };
    let value = ctx.data_mut(|d| {
        let t = d.get_temp_mut_or_insert_with(id, || Tween { from: target, to: target, start: now });
        if t.to != target {
            let from = if animate { value_at(t) } else { target };
            *t = Tween { from, to: target, start: now };
        }
        value_at(t)
    });
    if value != target {
        ctx.request_repaint();
    }
    value
}

/// 0..1 hover and press amounts for custom widgets. Press responds on pointer-down.
fn interaction(ui: &Ui, response: &Response) -> (f32, f32) {
    let ctx = ui.ctx();
    let hovered = response.hovered() && ui.is_enabled();
    let hover = ctx.animate_bool_with_time_and_easing(response.id.with("hover"), hovered, 0.12, easing::cubic_out);
    let pressed = response.is_pointer_button_down_on();
    let press = ctx.animate_bool_with_time_and_easing(response.id.with("press"), pressed, 0.10, easing::cubic_out);
    (hover, press)
}

/// Shrink by `press` toward the center: scale 0.97 at full press.
fn pressed(rect: Rect, press: f32) -> Rect {
    rect.shrink2(rect.size() * 0.015 * press)
}

fn focus_ring(ui: &Ui, response: &Response, rect: Rect, radius: impl Into<CornerRadius>, pal: &Palette) {
    if response.has_focus() {
        ui.painter().rect_stroke(rect.expand(2.0), radius, Stroke::new(2.0, pal.mint), StrokeKind::Outside);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Primary,
    Secondary,
    Ghost,
}

pub const BUTTON_HEIGHT: f32 = 40.0;

fn button_parts(ui: &Ui, label: &str, icon: bool, keycap: bool) -> (Arc<Galley>, f32) {
    let galley = text(ui, label, font(14.0, medium()), Color32::PLACEHOLDER);
    let width = 16.0 + if icon { 26.0 } else { 0.0 } + galley.size().x + if keycap { 36.0 } else { 0.0 } + 16.0;
    (galley, width)
}

pub fn button_width(ui: &Ui, label: &str, icon: bool, keycap: bool) -> f32 {
    button_parts(ui, label, icon, keycap).1
}

/// Pill button. `keycap` shows the Enter key on the right (the primary action's shortcut).
pub fn button(ui: &mut Ui, pal: &Palette, kind: Kind, icon: Option<Icon>, label: &str, keycap: bool) -> Response {
    let (galley, width) = button_parts(ui, label, icon.is_some(), keycap);
    let (rect, response) = ui.allocate_exact_size(vec2(width, BUTTON_HEIGHT), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label));
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let (hover, press) = interaction(ui, &response);
    let enabled = ui.is_enabled();
    let (fill, fg, stroke) = match kind {
        Kind::Primary => (pal.primary.lerp_to_gamma(pal.text2, 0.18 * hover), pal.on_primary, Stroke::NONE),
        Kind::Secondary => (pal.card.lerp_to_gamma(pal.hover, hover), pal.text, Stroke::new(1.0, pal.border)),
        Kind::Ghost => (pal.hover.gamma_multiply(hover), pal.text, Stroke::NONE),
    };
    let fg = if enabled { fg } else { fg.gamma_multiply(0.4) };
    let body = pressed(rect, press);
    let painter = ui.painter();
    painter.rect(body, CornerRadius::same(255), fill, stroke, StrokeKind::Inside);
    let mut x = body.left() + 16.0;
    if let Some(icon) = icon {
        icon.paint(painter, pos2(x + 9.0, body.center().y), fg);
        x += 26.0;
    }
    painter.galley(pos2(x, body.center().y - galley.size().y / 2.0), galley.clone(), fg);
    if keycap {
        let cap = Rect::from_center_size(pos2(body.right() - 16.0 - 13.0, body.center().y), vec2(26.0, 20.0));
        painter.rect_stroke(cap, 6, Stroke::new(1.0, fg.gamma_multiply(0.45)), StrokeKind::Inside);
        Icon::Enter.paint_scaled(painter, cap.center(), fg, 0.75);
    }
    focus_ring(ui, &response, rect, 255, pal);
    response
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum IconStyle {
    Ghost,
    Outline,
    Filled,
}

/// Round icon-only button with a tooltip that doubles as its accessible label.
pub fn icon_button(ui: &mut Ui, pal: &Palette, icon: Icon, label: &str, style: IconStyle, size: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label));
    let (hover, press) = interaction(ui, &response);
    let enabled = ui.is_enabled();
    let (fill, fg, stroke) = match style {
        IconStyle::Ghost => (pal.hover.gamma_multiply(hover), pal.text2.lerp_to_gamma(pal.text, hover), Stroke::NONE),
        IconStyle::Outline => (pal.card.lerp_to_gamma(pal.hover, hover), pal.text, Stroke::new(1.0, pal.border)),
        IconStyle::Filled => (pal.primary.lerp_to_gamma(pal.text2, 0.18 * hover), pal.on_primary, Stroke::NONE),
    };
    let fg = if enabled { fg } else { fg.gamma_multiply(0.35) };
    let body = pressed(rect, press);
    ui.painter().rect(body, CornerRadius::same(255), fill, stroke, StrokeKind::Inside);
    icon.paint(ui.painter(), body.center(), fg);
    focus_ring(ui, &response, rect, 255, pal);
    response.on_hover_text(label)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Neutral,
    Mint,
    Orange,
    Negative,
    Positive,
    Dark,
}

fn tone_colors(pal: &Palette, tone: Tone) -> (Color32, Color32, Color32) {
    match tone {
        Tone::Neutral => (pal.inset, pal.text2, pal.text3),
        Tone::Mint => (pal.mint_soft, pal.mint_text, pal.mint),
        Tone::Orange => (pal.orange_soft, pal.orange_text, pal.orange),
        Tone::Negative => (pal.neg_soft, pal.neg_text, pal.neg),
        Tone::Positive => (pal.pos_soft, pal.pos_text, pal.pos),
        Tone::Dark => (pal.primary, pal.on_primary, pal.mint),
    }
}

pub fn chip_width(ui: &Ui, label: &str, dot: bool) -> f32 {
    text(ui, label, font(12.0, medium()), Color32::PLACEHOLDER).size().x + 20.0 + if dot { 12.0 } else { 0.0 }
}

/// Paint a chip whose left edge is `x`, centered on `y`, without allocating space. Returns its rect.
#[allow(clippy::too_many_arguments)]
pub fn paint_chip_with(ui: &Ui, pal: &Palette, tone: Tone, label: &str, dot: bool, mono: bool, x: f32, y: f32) -> Rect {
    let (bg, fg, dot_color) = tone_colors(pal, tone);
    let family = if mono { mono_medium() } else { medium() };
    let galley = text(ui, label, font(12.0, family), fg);
    let width = galley.size().x + 20.0 + if dot { 12.0 } else { 0.0 };
    let rect = Rect::from_min_size(pos2(x, y - 12.0), vec2(width, 24.0));
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(255), bg);
    let mut tx = rect.left() + 10.0;
    if dot {
        painter.circle_filled(pos2(tx + 3.0, y), 3.0, dot_color);
        tx += 12.0;
    }
    paint_text(ui, &galley, tx, y);
    rect
}

pub fn paint_chip(ui: &Ui, pal: &Palette, tone: Tone, label: &str, dot: bool, x: f32, y: f32) -> Rect {
    paint_chip_with(ui, pal, tone, label, dot, false, x, y)
}

/// Small status pill. Pass `mono` for values such as "f(a) = −1".
pub fn chip(ui: &mut Ui, pal: &Palette, tone: Tone, label: &str, dot: bool, mono: bool) -> Response {
    let family = if mono { mono_medium() } else { medium() };
    let width = text(ui, label, font(12.0, family), Color32::PLACEHOLDER).size().x + 20.0 + if dot { 12.0 } else { 0.0 };
    let (rect, response) = ui.allocate_exact_size(vec2(width, 24.0), Sense::hover());
    paint_chip_with(ui, pal, tone, label, dot, mono, rect.left(), rect.center().y);
    response
}

/// Text cut to `max_width` with an ellipsis.
pub fn text_truncated(ui: &Ui, s: &str, font: FontId, color: Color32, max_width: f32) -> Arc<Galley> {
    let mut job = egui::text::LayoutJob::single_section(s.to_owned(), egui::TextFormat::simple(font, color));
    job.wrap = egui::text::TextWrapping::truncate_at_width(max_width.max(10.0));
    ui.painter().layout_job(job)
}

/// "3" → "³", "-4" → "⁻⁴".
pub fn superscript(n: i64) -> String {
    n.to_string()
        .chars()
        .map(|c| match c {
            '-' => '⁻',
            d => "⁰¹²³⁴⁵⁶⁷⁸⁹".chars().nth(d.to_digit(10).unwrap_or(0) as usize).unwrap_or(d),
        })
        .collect()
}

pub fn subscript(n: usize) -> String {
    n.to_string().chars().map(|d| "₀₁₂₃₄₅₆₇₈₉".chars().nth(d.to_digit(10).unwrap_or(0) as usize).unwrap_or(d)).collect()
}

/// Small pill with a chevron that opens a menu (e.g. Expression / Polynomial).
pub fn dropdown(ui: &mut Ui, pal: &Palette, label: &str, size: Vec2) -> Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, ui.is_enabled(), label));
    let (hover, press) = interaction(ui, &response);
    let body = pressed(rect, press);
    ui.painter().rect(body, CornerRadius::same(255), pal.card.lerp_to_gamma(pal.hover, hover), Stroke::new(1.0, pal.border), StrokeKind::Inside);
    let galley = text(ui, label, font(12.0, medium()), pal.text);
    paint_text(ui, &galley, body.left() + 12.0, body.center().y);
    Icon::ChevronDown.paint_scaled(ui.painter(), pos2(body.right() - 16.0, body.center().y), pal.text2, 0.9);
    focus_ring(ui, &response, rect, 255, pal);
    response
}

/// A page in the rail: icon tile with the label underneath. The active page sits on a raised tile.
pub fn rail_item(ui: &mut Ui, pal: &Palette, rect: Rect, icon: Icon, label: &str, active: bool) -> Response {
    let response = ui.interact(rect, Id::new(("rail", label)), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, active, label));
    let (hover, press) = interaction(ui, &response);
    let tile = pressed(Rect::from_center_size(pos2(rect.center().x, rect.top() + 22.0), vec2(44.0, 44.0)), press);
    let painter = ui.painter();
    if active {
        painter.add(pal.card_shadow().as_shape(tile, CornerRadius::same(14)));
        painter.rect(tile, 14, pal.card, Stroke::new(1.0, pal.border), StrokeKind::Inside);
    } else {
        painter.rect_filled(tile, 14, pal.hover.gamma_multiply(hover));
    }
    let fg = if active { pal.text } else { pal.text2.lerp_to_gamma(pal.text, hover) };
    icon.paint(painter, tile.center(), fg);
    let galley = text(ui, label, font(12.0, medium()), fg);
    painter.galley(pos2(rect.center().x - galley.size().x / 2.0, tile.bottom() + 6.0), galley, Color32::PLACEHOLDER);
    focus_ring(ui, &response, tile, 14, pal);
    response
}

/// Segmented control. The selected pill slides between options when clicked.
pub fn segmented(ui: &mut Ui, pal: &Palette, id: Id, options: &[&str], selected: usize, height: f32) -> Option<usize> {
    let galleys: Vec<_> = options.iter().map(|o| text(ui, *o, font(13.0, medium()), pal.text)).collect();
    let widths: Vec<f32> = galleys.iter().map(|g| g.size().x + 28.0).collect();
    let total = widths.iter().sum::<f32>() + 6.0;
    let (rect, _) = ui.allocate_exact_size(vec2(total, height), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(255), pal.inset);
    let mut x = rect.left() + 3.0;
    let mut segments = Vec::new();
    for w in &widths {
        segments.push(Rect::from_min_size(pos2(x, rect.top() + 3.0), vec2(*w, height - 6.0)));
        x += w;
    }
    let mut clicked = None;
    let responses: Vec<Response> = segments
        .iter()
        .enumerate()
        .map(|(i, r)| ui.interact(*r, id.with(i), Sense::click()))
        .collect();
    for (i, r) in responses.iter().enumerate() {
        if r.clicked() && i != selected {
            clicked = Some(i);
        }
    }
    let target = segments[clicked.unwrap_or(selected)];
    let left = tween(ui.ctx(), id.with("left"), target.left() as f64, 0.18, true) as f32;
    let width = tween(ui.ctx(), id.with("width"), target.width() as f64, 0.18, true) as f32;
    let pill = Rect::from_min_size(pos2(left, target.top()), vec2(width, target.height()));
    let painter = ui.painter();
    painter.add(egui::Shadow { offset: [0, 1], blur: 3, spread: 0, color: Color32::from_black_alpha(20) }
        .as_shape(pill, CornerRadius::same(255)));
    painter.rect_filled(pill, CornerRadius::same(255), pal.card);
    for (i, (r, g)) in segments.iter().zip(&galleys).enumerate() {
        let active = i == clicked.unwrap_or(selected);
        let color = if active { pal.text } else if responses[i].hovered() { pal.text } else { pal.text2 };
        painter.galley(r.center() - g.size() / 2.0, g.clone(), color);
        focus_ring(ui, &responses[i], *r, 255, pal);
    }
    clicked
}

/// The inset text box used by every input. `prefix` is painted before the text (e.g. "f(x) =").
#[allow(clippy::too_many_arguments)]
pub fn input_box(
    ui: &mut Ui,
    pal: &Palette,
    rect: Rect,
    id: Id,
    value: &mut String,
    hint: &str,
    prefix: Option<&str>,
    error: bool,
    right_pad: f32,
) -> Response {
    let background = ui.painter().add(Shape::Noop);
    // Registered before the text edit so the text edit stays on top for hit-testing.
    let box_response = ui.interact(rect, id.with("box"), Sense::click());
    let mut left = rect.left() + 12.0;
    if let Some(prefix) = prefix {
        let galley = text(ui, prefix, font(14.0, FontFamily::Monospace), pal.text3);
        paint_text(ui, &galley, left, rect.center().y);
        left += galley.size().x + 8.0;
    }
    let text_rect = Rect::from_min_max(pos2(left, rect.top()), pos2(rect.right() - 12.0 - right_pad, rect.bottom()));
    let response = ui.place(
        text_rect,
        TextEdit::singleline(value)
            .id(id)
            .frame(Frame::NONE)
            .margin(Margin::ZERO)
            .font(font(14.0, FontFamily::Monospace))
            .text_color(pal.text)
            .hint_text(RichText::new(hint).color(pal.text3))
            .vertical_align(Align::Center)
            .desired_width(text_rect.width()),
    );
    if box_response.clicked() {
        response.request_focus();
    }
    let hovered = ui.rect_contains_pointer(rect);
    let (fill, stroke) = if error {
        (pal.neg_soft, Stroke::new(1.0, pal.neg))
    } else if response.has_focus() {
        (pal.card, Stroke::new(1.5, pal.text))
    } else if hovered {
        (pal.hover, Stroke::NONE)
    } else {
        (pal.inset, Stroke::NONE)
    };
    ui.painter().set(background, RectShape::new(rect, 14, fill, stroke, StrokeKind::Inside));
    response
}

pub const FIELD_HEIGHT: f32 = 62.0;

/// Label above an input box, laid out in a fixed-width column.
pub fn field_label(ui: &Ui, pal: &Palette, rect: Rect, label: &str) {
    let galley = text(ui, label, font(12.0, medium()), pal.text2);
    ui.painter().galley(rect.left_top(), galley, Color32::PLACEHOLDER);
}

/// A labelled single-line field occupying `rect` (label 16 px, gap 6, box 40). Returns true when edited.
pub fn field(ui: &mut Ui, pal: &Palette, rect: Rect, id: Id, label: &str, value: &mut String, hint: &str, error: bool) -> bool {
    field_label(ui, pal, rect, label);
    let input = Rect::from_min_max(pos2(rect.left(), rect.bottom() - 40.0), rect.max);
    input_box(ui, pal, input, id, value, hint, None, error, 0.0).changed()
}

/// Small keycap, e.g. "Space".
pub fn keycap(ui: &mut Ui, pal: &Palette, label: &str) -> Response {
    let galley = text(ui, label, font(11.0, mono_medium()), pal.text2);
    let (rect, response) = ui.allocate_exact_size(vec2((galley.size().x + 12.0).max(22.0), 22.0), Sense::hover());
    ui.painter().rect(rect, 6, pal.card, Stroke::new(1.0, pal.border_strong), StrokeKind::Inside);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, Color32::PLACEHOLDER);
    response
}

/// On/off switch. The knob glides when clicked.
pub fn switch(ui: &mut Ui, pal: &Palette, on: &mut bool, label: &str) -> Response {
    let (rect, mut response) = ui.allocate_exact_size(vec2(40.0, 24.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, ui.is_enabled(), *on, label));
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let t = ui.ctx().animate_bool_with_time_and_easing(response.id, *on, 0.15, easing::cubic_out);
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(255), pal.border_strong.lerp_to_gamma(pal.mint, t));
    let x = egui::lerp(rect.left() + 12.0..=rect.right() - 12.0, t);
    let knob = pos2(x, rect.center().y);
    painter.circle_filled(knob + vec2(0.0, 1.0), 9.0, Color32::from_black_alpha(30));
    painter.circle_filled(knob, 9.0, Color32::WHITE);
    focus_ring(ui, &response, rect, 255, pal);
    response
}

/// A row with a label on the left and `add` on the right.
pub fn setting_row(ui: &mut Ui, pal: &Palette, label: &str, add: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.set_min_height(32.0);
        ui.label(RichText::new(label).color(pal.text));
        ui.with_layout(egui::Layout::right_to_left(Align::Center), add);
    });
}

/// − value + in an inset pill. The middle is a drag value, so it can also be dragged or typed.
pub fn stepper(ui: &mut Ui, pal: &Palette, value: &mut usize, range: std::ops::RangeInclusive<usize>, label: &str) -> bool {
    let mut changed = false;
    Frame::new().fill(pal.inset).corner_radius(255).inner_margin(Margin::same(3)).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let (lo, hi) = (*range.start(), *range.end());
            if ui.add_enabled_ui(*value > lo, |ui| icon_button(ui, pal, Icon::Minus, &format!("Decrease {label}"), IconStyle::Ghost, 30.0)).inner.clicked() {
                *value -= 1;
                changed = true;
            }
            let drag = egui::DragValue::new(value).range(range.clone()).speed(0.2);
            changed |= ui
                .scope(|ui| {
                    ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
                    ui.style_mut().override_font_id = Some(font(13.0, mono_medium()));
                    ui.add_sized(vec2(44.0, 30.0), drag)
                })
                .inner
                .on_hover_text(format!("{label}: drag or click to type"))
                .changed();
            if ui.add_enabled_ui(*value < hi, |ui| icon_button(ui, pal, Icon::Plus, &format!("Increase {label}"), IconStyle::Ghost, 30.0)).inner.clicked() {
                *value += 1;
                changed = true;
            }
        });
    });
    changed
}

/// A popover under `anchor`, toggled by clicking it. Opens with a 150 ms fade and a 0.97 → 1 scale
/// from the trigger, so it reads as coming out of the button.
pub fn popover<R>(anchor: &Response, pal: &Palette, width: f32, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    let ctx = anchor.ctx.clone();
    let id = anchor.id.with("popover");
    let anim = id.with("open");
    ctx.animate_bool_with_time_and_easing(anim, Popup::is_id_open(&ctx, id), 0.15, easing::cubic_out);
    let origin = anchor.rect.center_bottom();
    let frame = Frame::new()
        .fill(pal.card)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CARD_RADIUS)
        .shadow(pal.popover_shadow())
        .inner_margin(Margin::same(16));
    Popup::menu(anchor)
        .id(id)
        .width(width)
        .gap(8.0)
        .frame(frame)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            let t = ui.ctx().animate_bool_with_time_and_easing(anim, true, 0.15, easing::cubic_out);
            let scale = 0.97 + 0.03 * t;
            let to_origin = TSTransform::from_translation(origin.to_vec2());
            let transform = to_origin * TSTransform::from_scaling(scale) * TSTransform::from_translation(-origin.to_vec2());
            ui.ctx().set_transform_layer(ui.layer_id(), transform);
            ui.spacing_mut().item_spacing.y = 10.0;
            add(ui)
        })
        .map(|r| r.inner)
}

/// A full-width clickable list row of fixed height; returns its rect and response, with the hover fill painted.
pub fn list_row(ui: &mut Ui, pal: &Palette, height: f32, selected: bool) -> (Rect, Response) {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    let (hover, _) = interaction(ui, &response);
    let fill = if selected { pal.inset } else { pal.inset.gamma_multiply(hover) };
    ui.painter().rect_filled(rect, 14, fill);
    focus_ring(ui, &response, rect, 14, pal);
    (rect, response)
}

/// Legend marks used above the plots.
#[derive(Clone, Copy)]
pub enum Mark {
    Line,
    Dashed,
    Band,
    Dot,
    Diamond,
    Bar,
}

pub fn legend_item(ui: &mut Ui, pal: &Palette, mark: Mark, color: Color32, label: &str) {
    let galley = text(ui, label, font(12.0, medium()), pal.text2);
    let (rect, _) = ui.allocate_exact_size(vec2(18.0 + galley.size().x, 18.0), Sense::hover());
    let c = pos2(rect.left() + 6.0, rect.center().y);
    let painter = ui.painter();
    let stroke = Stroke::new(2.0, color);
    match mark {
        Mark::Line => {
            painter.line_segment([c - vec2(6.0, 0.0), c + vec2(6.0, 0.0)], stroke);
        }
        Mark::Dashed => {
            for x in [-6.0, -1.0, 4.0] {
                painter.line_segment([c + vec2(x, 0.0), c + vec2(x + 2.5, 0.0)], Stroke::new(1.5, color));
            }
        }
        Mark::Band => {
            let band = Rect::from_center_size(c, vec2(12.0, 10.0));
            painter.rect(band, 2, color.gamma_multiply(0.22), Stroke::new(1.0, color), StrokeKind::Inside);
        }
        Mark::Dot => {
            painter.circle_filled(c, 4.0, color);
        }
        Mark::Diamond => {
            let pts = [c + vec2(-5.0, 0.0), c + vec2(0.0, -5.0), c + vec2(5.0, 0.0), c + vec2(0.0, 5.0)];
            painter.add(Shape::convex_polygon(pts.to_vec(), color, Stroke::NONE));
        }
        Mark::Bar => {
            painter.rect_filled(Rect::from_center_size(c, vec2(10.0, 10.0)), 2, color);
        }
    }
    paint_text(ui, &galley, rect.left() + 18.0, rect.center().y);
}

/// The dark callout pill used for the selected step on the plot.
pub fn callout(ui: &Ui, pal: &Palette, anchor: Pos2, label: &str, bounds: Rect) -> Rect {
    let galley = text(ui, label, font(12.0, mono_medium()), pal.on_primary);
    let size = galley.size() + vec2(20.0, 12.0);
    let mut rect = Rect::from_min_size(anchor + vec2(36.0, -52.0), size);
    if rect.right() > bounds.right() - 4.0 {
        rect = rect.translate(vec2(-(size.x + 72.0), 0.0));
    }
    if rect.top() < bounds.top() + 4.0 {
        rect = rect.translate(vec2(0.0, bounds.top() + 4.0 - rect.top()));
    }
    let painter = ui.painter();
    let joint = pos2(rect.left().max(anchor.x).min(rect.right()), rect.bottom());
    painter.line_segment([anchor, joint], Stroke::new(1.0, pal.text));
    painter.rect_filled(rect, 8, pal.primary);
    painter.galley(rect.center() - galley.size() / 2.0, galley, Color32::PLACEHOLDER);
    rect
}

/// Typographic minus for display text (inputs and CSV keep ASCII).
pub fn minus(s: &str) -> String {
    s.replace('-', "−")
}
