//! Fonts, color tokens (see DESIGN.md), the egui style and the window icon.

use std::sync::Arc;

use eframe::egui::{
    self, Color32, ColorImage, CornerRadius, FontData, FontDefinitions, FontFamily, Shadow, Stroke, TextureId,
    TextureOptions, Theme,
};

pub fn medium() -> FontFamily {
    FontFamily::Name("medium".into())
}

pub fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}

pub fn mono_medium() -> FontFamily {
    FontFamily::Name("mono-medium".into())
}

/// Doto, the dot-matrix face used only for the big readouts.
pub fn readout() -> FontFamily {
    FontFamily::Name("readout".into())
}

/// Bundled Geist, Geist Mono and Doto (all SIL OFL, see assets/fonts), with Windows and egui fallbacks.
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let egui_proportional = fonts.families[&FontFamily::Proportional].clone();
    let egui_mono = fonts.families[&FontFamily::Monospace].clone();
    let bundled: [(&str, &'static [u8]); 6] = [
        ("geist", include_bytes!("../assets/fonts/Geist-Regular.ttf")),
        ("geist-medium", include_bytes!("../assets/fonts/Geist-Medium.ttf")),
        ("geist-semibold", include_bytes!("../assets/fonts/Geist-SemiBold.ttf")),
        ("geist-mono", include_bytes!("../assets/fonts/GeistMono-Regular.ttf")),
        ("geist-mono-medium", include_bytes!("../assets/fonts/GeistMono-Medium.ttf")),
        ("doto", include_bytes!("../assets/fonts/Doto-ExtraBold.ttf")),
    ];
    for (key, bytes) in bundled {
        fonts.font_data.insert(key.into(), Arc::new(FontData::from_static(bytes)));
    }

    // Geist has no Greek letters (ε), so Segoe UI fills the gaps when it is installed.
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".to_string());
    let font_dir = std::path::Path::new(&windir).join("Fonts");
    // epaint puts a fallback glyph on its own font's baseline; Segoe UI's taller ascent (1.079 em vs
    // Geist's 1.005) drops it 0.06 em, so lift it back.
    let tweak = egui::FontTweak { y_offset_factor: -0.06, ..Default::default() };
    let mut load = |key: &str, file: &str| -> Option<String> {
        let bytes = std::fs::read(font_dir.join(file)).ok()?;
        fonts.font_data.insert(key.into(), Arc::new(FontData::from_owned(bytes).tweak(tweak.clone())));
        Some(key.into())
    };
    let ui_fallback: Vec<String> = [load("segoe", "segoeui.ttf"), load("segoe-symbol", "seguisym.ttf")]
        .into_iter()
        .flatten()
        .collect();

    let stack = |first: &str, fallback: &[String], tail: &[String]| -> Vec<String> {
        std::iter::once(first.to_string()).chain(fallback.iter().cloned()).chain(tail.iter().cloned()).collect()
    };
    let families = [
        (FontFamily::Proportional, stack("geist", &ui_fallback, &egui_proportional)),
        (medium(), stack("geist-medium", &ui_fallback, &egui_proportional)),
        (semibold(), stack("geist-semibold", &ui_fallback, &egui_proportional)),
        (FontFamily::Monospace, stack("geist-mono", &ui_fallback, &egui_mono)),
        (mono_medium(), stack("geist-mono-medium", &ui_fallback, &egui_mono)),
        (readout(), stack("doto", &["geist-mono-medium".to_string()], &egui_mono)),
    ];
    for (family, fonts_for_family) in families {
        fonts.families.insert(family, fonts_for_family);
    }
    ctx.set_fonts(fonts);
}

/// Color tokens. Names follow the Figma variables (collection "Color", Light and Dark modes).
#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub canvas: Color32,
    pub card: Color32,
    pub inset: Color32,
    pub hover: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub text: Color32,
    pub text2: Color32,
    pub text3: Color32,
    pub primary: Color32,
    pub on_primary: Color32,
    pub mint: Color32,
    pub mint_soft: Color32,
    pub mint_text: Color32,
    pub orange: Color32,
    pub orange_soft: Color32,
    pub orange_text: Color32,
    pub neg: Color32,
    pub neg_soft: Color32,
    pub neg_text: Color32,
    pub pos: Color32,
    pub pos_soft: Color32,
    pub pos_text: Color32,
    pub derivative: Color32,
    pub grid: Color32,
    pub axis: Color32,
}

const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

/// The two readout cards keep these colors in both themes, with dark ink for contrast.
pub const MINT_GRADIENT: (Color32, Color32) = (hex(0x8AF2CF), hex(0x2DC796));
pub const MINT_INK: Color32 = hex(0x04261B);
pub const ORANGE_GRADIENT: (Color32, Color32) = (hex(0xFFC9A3), hex(0xFF8A4C));
pub const ORANGE_INK: Color32 = hex(0x3A1404);

impl Palette {
    pub fn get(dark: bool) -> Palette {
        let pick = |light: u32, dark_value: u32| hex(if dark { dark_value } else { light });
        Palette {
            dark,
            canvas: pick(0xECEDEF, 0x0E0F11),
            card: pick(0xFFFFFF, 0x17181B),
            inset: pick(0xF4F5F6, 0x1F2024),
            hover: pick(0xE9EAED, 0x26282C),
            border: pick(0xE3E4E8, 0x2A2C31),
            border_strong: pick(0xCDD0D5, 0x3A3D43),
            text: pick(0x111214, 0xF3F4F6),
            text2: pick(0x5E626B, 0xA6AAB2),
            text3: pick(0x686C74, 0x878B93),
            primary: pick(0x111214, 0xF3F4F6),
            on_primary: pick(0xFFFFFF, 0x111214),
            mint: pick(0x16B486, 0x3DDBA8),
            mint_soft: pick(0xDDF6EC, 0x123A2D),
            mint_text: pick(0x0B7A5A, 0x6BE8BF),
            orange: pick(0xFF6B2C, 0xFF8A52),
            orange_soft: pick(0xFFE9DE, 0x3B2317),
            orange_text: pick(0xB5440F, 0xFFAD85),
            neg: pick(0xE5484D, 0xFF6B70),
            neg_soft: pick(0xFDE8E9, 0x3B1B1D),
            neg_text: pick(0xB42328, 0xFF8F93),
            pos: pick(0x2F6FEB, 0x6E9BFF),
            pos_soft: pick(0xE4ECFF, 0x18243F),
            pos_text: pick(0x1F56C7, 0x9AB8FF),
            derivative: pick(0x7C5CFF, 0xA88FFF),
            grid: pick(0xEEEFF1, 0x232529),
            axis: pick(0xBFC2C8, 0x43464D),
        }
    }

    /// Soft card elevation. Dark mode relies on surface steps and hairlines instead.
    pub fn card_shadow(&self) -> Shadow {
        let alpha = if self.dark { 0 } else { 13 };
        Shadow { offset: [0, 6], blur: 20, spread: 0, color: Color32::from_black_alpha(alpha) }
    }

    pub fn popover_shadow(&self) -> Shadow {
        let alpha = if self.dark { 110 } else { 34 };
        Shadow { offset: [0, 16], blur: 40, spread: 0, color: Color32::from_black_alpha(alpha) }
    }
}

pub fn apply_style(ctx: &egui::Context) {
    for theme in [Theme::Light, Theme::Dark] {
        let pal = Palette::get(theme == Theme::Dark);
        ctx.style_mut_of(theme, |style| {
            use egui::{FontId, TextStyle};
            style.text_styles.insert(TextStyle::Heading, FontId::new(17.0, semibold()));
            style.text_styles.insert(TextStyle::Body, FontId::new(14.0, FontFamily::Proportional));
            style.text_styles.insert(TextStyle::Button, FontId::new(14.0, medium()));
            style.text_styles.insert(TextStyle::Small, FontId::new(12.0, FontFamily::Proportional));
            style.text_styles.insert(TextStyle::Monospace, FontId::new(13.0, FontFamily::Monospace));
            style.spacing.item_spacing = egui::vec2(8.0, 8.0);
            style.spacing.button_padding = egui::vec2(12.0, 6.0);
            style.spacing.interact_size.y = 32.0;
            style.spacing.slider_rail_height = 4.0;
            style.animation_time = 0.15;

            let v = &mut style.visuals;
            v.panel_fill = pal.canvas;
            v.window_fill = pal.card;
            v.window_stroke = Stroke::new(1.0, pal.border);
            v.window_corner_radius = CornerRadius::same(16);
            v.menu_corner_radius = CornerRadius::same(16);
            v.window_shadow = pal.popover_shadow();
            v.popup_shadow = pal.popover_shadow();
            v.extreme_bg_color = pal.inset;
            v.text_edit_bg_color = Some(pal.inset);
            v.faint_bg_color = pal.inset;
            v.code_bg_color = pal.inset;
            v.weak_text_color = Some(pal.text3);
            v.hyperlink_color = pal.mint_text;
            v.selection.bg_fill = pal.mint_soft;
            v.selection.stroke = Stroke::new(1.0, pal.mint_text);
            v.text_cursor.stroke = Stroke::new(1.5, pal.text);
            v.slider_trailing_fill = true;
            v.widgets.noninteractive.fg_stroke.color = pal.text;
            v.widgets.noninteractive.bg_stroke.color = pal.border;
            v.widgets.inactive.bg_fill = pal.inset;
            v.widgets.inactive.weak_bg_fill = pal.inset;
            v.widgets.inactive.bg_stroke = Stroke::NONE;
            v.widgets.inactive.fg_stroke.color = pal.text;
            for widget in [&mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
                widget.bg_fill = pal.hover;
                widget.weak_bg_fill = pal.hover;
                widget.bg_stroke = Stroke::new(1.0, pal.border_strong);
                widget.fg_stroke.color = pal.text;
                widget.expansion = 0.0;
            }
            let r = CornerRadius::same(10);
            for widget in [
                &mut v.widgets.noninteractive,
                &mut v.widgets.inactive,
                &mut v.widgets.hovered,
                &mut v.widgets.active,
                &mut v.widgets.open,
            ] {
                widget.corner_radius = r;
            }
        });
    }
}

/// A 2x2 texture that, stretched over a rect with `GRADIENT_UV`, gives a smooth diagonal gradient.
pub fn gradient(ctx: &egui::Context, name: &'static str, (from, to): (Color32, Color32)) -> TextureId {
    let id = egui::Id::new(("gradient", name));
    if let Some(handle) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return handle.id();
    }
    let mid = from.lerp_to_gamma(to, 0.5);
    let image = ColorImage::new([2, 2], vec![from, mid, mid, to]);
    let handle = ctx.load_texture(name, image, TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, handle.clone()));
    handle.id()
}

/// Texel centers of the 2x2 gradient texture, so the corners get exactly the end colors.
pub const GRADIENT_UV: egui::Rect = egui::Rect { min: egui::pos2(0.25, 0.25), max: egui::pos2(0.75, 0.75) };

/// A 64x64 window icon drawn in code: a curve crossing the x-axis inside a bracket, on the black logo tile.
pub fn icon() -> egui::IconData {
    let size = 64usize;
    let mut rgba = vec![0u8; size * size * 4];
    let curve = |x: f32| -> f32 {
        // y in pixel coordinates (0 at top)
        let t = (x - 32.0) / 22.0;
        32.0 - 16.0 * (t * t * t + 0.6 * t)
    };
    let mint = [45.0, 199.0, 150.0];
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
            let mut c = [17.0f32, 18.0, 20.0];
            let mut blend = |col: [f32; 3], a: f32| {
                for i in 0..3 {
                    c[i] = c[i] * (1.0 - a) + col[i] * a;
                }
            };
            // Bracket band [a, b].
            if (18.0..=46.0).contains(&x) {
                blend(mint, 0.18);
            }
            for edge in [18.0f32, 46.0] {
                let d = (x - edge).abs();
                if d < 1.2 && (12.0..=52.0).contains(&y) {
                    blend(mint, (1.2 - d).clamp(0.0, 1.0));
                }
            }
            // x-axis.
            let d_axis = (y - 32.0).abs();
            if d_axis < 1.0 {
                blend([255.0, 255.0, 255.0], 0.35 * (1.0 - d_axis));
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
                blend(mint, (5.5 - d_root).clamp(0.0, 1.0));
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
