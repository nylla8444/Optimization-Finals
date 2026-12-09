//! Fonts, colors and the window icon.

use std::sync::Arc;

use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Stroke, Theme};

use crate::icons::Icon;

/// Family name for the semibold/bold font used for headings and big numbers.
pub const BOLD: &str = "bold";

pub fn bold_family() -> FontFamily {
    FontFamily::Name(BOLD.into())
}

pub fn display_family() -> FontFamily {
    FontFamily::Name("display".into())
}

/// Load the Windows UI, display and numeric fonts, with egui fallbacks.
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".to_string());
    let font_dir = std::path::Path::new(&windir).join("Fonts");
    let mut load = |key: &str, file: &str| -> bool {
        match std::fs::read(font_dir.join(file)) {
            Ok(bytes) => {
                fonts.font_data.insert(key.to_string(), Arc::new(FontData::from_owned(bytes)));
                true
            }
            Err(_) => false,
        }
    };
    let has_regular = load("bahnschrift", "bahnschrift.ttf") || load("bahnschrift", "segoeui.ttf");
    let has_bold = load("ui-bold", "seguisb.ttf") || load("ui-bold", "segoeuib.ttf");
    let has_display = load("georgia", "georgia.ttf");
    let has_mono = load("numeric", "CascadiaMono.ttf") || load("numeric", "consola.ttf");

    let proportional = fonts.families.entry(FontFamily::Proportional).or_default();
    if has_regular {
        proportional.insert(0, "bahnschrift".into());
    }
    let fallback = proportional.clone();
    for (family, font, loaded) in [
        (bold_family(), "ui-bold", has_bold),
        (display_family(), "georgia", has_display),
    ] {
        let mut stack = fallback.clone();
        if loaded {
            stack.insert(0, font.into());
        }
        fonts.families.insert(family, stack);
    }
    if has_mono {
        fonts.families.entry(FontFamily::Monospace).or_default().insert(0, "numeric".into());
    }
    ctx.set_fonts(fonts);
}

/// App colors that adapt to light and dark mode.
#[derive(Clone, Copy)]
pub struct Palette {
    pub accent: Color32,
    pub accent_soft: Color32,
    pub on_accent: Color32,
    pub canvas: Color32,
    pub inset: Color32,
    pub ink: Color32,
    pub curve: Color32,
    pub derivative: Color32,
    pub midpoint: Color32,
    pub answer: Color32,
    pub positive: Color32,
    pub negative: Color32,
    pub bracket_fill: Color32,
    pub bracket_edge: Color32,
    pub muted: Color32,
    pub card: Color32,
    pub card_border: Color32,
    pub ok: Color32,
    pub warn: Color32,
    pub error: Color32,
    pub error_bg: Color32,
    pub warn_bg: Color32,
}

impl Palette {
    pub fn get(dark: bool) -> Palette {
        if dark {
            Palette {
                accent: Color32::from_rgb(252, 163, 133),
                accent_soft: Color32::from_rgb(64, 44, 39),
                on_accent: Color32::from_rgb(43, 23, 16),
                canvas: Color32::from_rgb(27, 28, 30),
                inset: Color32::from_rgb(39, 40, 43),
                ink: Color32::from_rgb(242, 237, 226),
                curve: Color32::from_rgb(152, 180, 250),
                derivative: Color32::from_rgb(192, 132, 252),
                midpoint: Color32::from_rgb(251, 146, 60),
                answer: Color32::from_rgb(255, 144, 109),
                positive: Color32::from_rgb(74, 222, 128),
                negative: Color32::from_rgb(248, 113, 113),
                bracket_fill: Color32::from_rgba_unmultiplied(251, 191, 36, 34),
                bracket_edge: Color32::from_rgb(251, 191, 36),
                muted: Color32::from_rgb(180, 177, 169),
                card: Color32::from_rgb(32, 33, 35),
                card_border: Color32::from_rgb(68, 67, 66),
                ok: Color32::from_rgb(74, 222, 128),
                warn: Color32::from_rgb(251, 191, 36),
                error: Color32::from_rgb(248, 113, 113),
                error_bg: Color32::from_rgb(60, 24, 28),
                warn_bg: Color32::from_rgb(56, 44, 16),
            }
        } else {
            Palette {
                accent: Color32::from_rgb(165, 53, 29),
                accent_soft: Color32::from_rgb(244, 229, 217),
                on_accent: Color32::WHITE,
                canvas: Color32::from_rgb(239, 235, 226),
                inset: Color32::from_rgb(244, 241, 233),
                ink: Color32::from_rgb(32, 32, 32),
                curve: Color32::from_rgb(41, 61, 132),
                derivative: Color32::from_rgb(126, 62, 151),
                midpoint: Color32::from_rgb(172, 76, 15),
                answer: Color32::from_rgb(178, 52, 26),
                positive: Color32::from_rgb(19, 115, 65),
                negative: Color32::from_rgb(174, 33, 48),
                bracket_fill: Color32::from_rgba_unmultiplied(245, 158, 11, 40),
                bracket_edge: Color32::from_rgb(217, 119, 6),
                muted: Color32::from_rgb(94, 87, 75),
                card: Color32::from_rgb(252, 250, 245),
                card_border: Color32::from_rgb(215, 209, 197),
                ok: Color32::from_rgb(30, 103, 66),
                warn: Color32::from_rgb(180, 83, 9),
                error: Color32::from_rgb(185, 28, 28),
                error_bg: Color32::from_rgb(254, 226, 226),
                warn_bg: Color32::from_rgb(254, 243, 199),
            }
        }
    }
}

pub fn apply_style(ctx: &egui::Context) {
    for theme in [Theme::Light, Theme::Dark] {
        let dark = theme == Theme::Dark;
        let pal = Palette::get(dark);
        ctx.style_mut_of(theme, |style| {
            use egui::{FontId, TextStyle};
            style.text_styles.insert(TextStyle::Heading, FontId::new(24.0, display_family()));
            style.text_styles.insert(TextStyle::Body, FontId::new(15.0, FontFamily::Proportional));
            style.text_styles.insert(TextStyle::Button, FontId::new(14.5, FontFamily::Proportional));
            style.text_styles.insert(TextStyle::Small, FontId::new(13.0, FontFamily::Proportional));
            style.text_styles.insert(TextStyle::Monospace, FontId::new(14.0, FontFamily::Monospace));
            style.spacing.item_spacing = egui::vec2(9.0, 6.0);
            style.spacing.button_padding = egui::vec2(11.0, 5.0);
            style.spacing.interact_size.y = 30.0;

            let v = &mut style.visuals;
            v.panel_fill = pal.canvas;
            v.window_fill = pal.card;
            v.extreme_bg_color = pal.card;
            v.text_edit_bg_color = Some(pal.inset);
            v.faint_bg_color = pal.inset;
            v.selection.bg_fill = pal.accent_soft;
            v.selection.stroke = Stroke::new(1.0, pal.accent);
            v.hyperlink_color = pal.accent;
            v.widgets.noninteractive.fg_stroke.color = pal.ink;
            v.widgets.noninteractive.bg_stroke.color = pal.card_border;
            v.widgets.inactive.bg_fill = pal.inset;
            v.widgets.inactive.weak_bg_fill = pal.inset;
            v.widgets.inactive.bg_stroke.color = pal.card_border;
            v.widgets.inactive.fg_stroke.color = pal.ink;
            for widget in [&mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
                widget.bg_fill = pal.accent_soft;
                widget.weak_bg_fill = pal.accent_soft;
                widget.bg_stroke.color = pal.accent;
                widget.fg_stroke.color = pal.ink;
            }
            let r = CornerRadius::same(2);
            v.widgets.noninteractive.corner_radius = r;
            v.widgets.inactive.corner_radius = r;
            v.widgets.hovered.corner_radius = r;
            v.widgets.active.corner_radius = r;
            v.widgets.open.corner_radius = r;
        });
    }
}

pub fn tab(ui: &mut egui::Ui, pal: &Palette, label: &str, selected: bool, icon: Option<Icon>) -> egui::Response {
    let color = if selected { pal.accent } else { pal.muted };
    let text = egui::RichText::new(label).color(color);
    let icon_id = egui::Id::new("tab_icon");
    let button = if icon.is_some() {
        egui::Button::new((egui::Atom::custom(icon_id, egui::vec2(18.0, 17.0)), text))
    } else {
        egui::Button::new(text)
    };
    let atoms = button
        .selected(selected)
        .frame(false)
        .min_size(egui::vec2(0.0, 34.0))
        .atom_ui(ui);
    if let (Some(icon), Some(rect)) = (icon, atoms.rect(icon_id)) {
        icon.paint(ui.painter(), rect.center(), color);
    }
    let response = atoms.response;
    if selected || response.hovered() || response.has_focus() {
        let stroke = Stroke::new(2.0, if selected { pal.accent } else { pal.card_border });
        ui.painter().hline(response.rect.x_range(), response.rect.bottom() - 1.0, stroke);
    }
    response
}

/// A 64x64 window icon drawn in code: a curve crossing the x-axis inside a bracket.
pub fn icon() -> egui::IconData {
    let size = 64usize;
    let mut rgba = vec![0u8; size * size * 4];
    let curve = |x: f32| -> f32 {
        // y in pixel coordinates (0 at top)
        let t = (x - 32.0) / 22.0;
        32.0 - 16.0 * (t * t * t + 0.6 * t)
    };
    for py in 0..size {
        for px in 0..size {
            let (x, y) = (px as f32 + 0.5, py as f32 + 0.5);
            // Rounded square mask.
            let (dx, dy) = ((x - 32.0).abs() - 22.0, (y - 32.0).abs() - 22.0);
            let outside = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt() + dx.max(dy).min(0.0) - 9.0;
            let alpha = (0.5 - outside).clamp(0.0, 1.0);
            if alpha <= 0.0 {
                continue;
            }
            let g = y / 64.0;
            let mut c = [
                166.0 - 22.0 * g,
                54.0 - 12.0 * g,
                29.0 - 6.0 * g,
            ];
            let mut blend = |col: [f32; 3], a: f32| {
                for i in 0..3 {
                    c[i] = c[i] * (1.0 - a) + col[i] * a;
                }
            };
            // Bracket band [a, b].
            if (18.0..=46.0).contains(&x) {
                blend([251.0, 191.0, 36.0], 0.22);
            }
            for edge in [18.0f32, 46.0] {
                let d = (x - edge).abs();
                if d < 1.2 && (12.0..=52.0).contains(&y) {
                    blend([251.0, 191.0, 36.0], (1.2 - d).clamp(0.0, 1.0));
                }
            }
            // x-axis.
            let d_axis = (y - 32.0).abs();
            if d_axis < 1.0 {
                blend([255.0, 255.0, 255.0], 0.45 * (1.0 - d_axis));
            }
            // Curve (distance measured vertically, scaled by slope).
            let h = 0.01;
            let slope = (curve(x + h) - curve(x - h)) / (2.0 * h);
            let d_curve = (y - curve(x)).abs() / (1.0 + slope * slope).sqrt();
            if d_curve < 2.4 {
                blend([255.0, 255.0, 255.0], (2.4 - d_curve).clamp(0.0, 1.0));
            }
            // Root marker.
            let d_root = ((x - 32.0).powi(2) + (y - 32.0).powi(2)).sqrt();
            if d_root < 5.5 {
                blend([255.0, 217.0, 170.0], (5.5 - d_root).clamp(0.0, 1.0));
            }
            let i = (py * size + px) * 4;
            rgba[i] = c[0] as u8;
            rgba[i + 1] = c[1] as u8;
            rgba[i + 2] = c[2] as u8;
            rgba[i + 3] = (alpha * 255.0) as u8;
        }
    }
    egui::IconData { rgba, width: size as u32, height: size as u32 }
}
