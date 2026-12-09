//! The workspace below the problem card: plot, iteration table, answer and step cards.

use eframe::egui::{
    self, Align, Color32, CornerRadius, FontFamily, Frame, Id, Layout, Margin, Pos2, Rect, RichText, Sense, Shape,
    Stroke, epaint::RectShape, pos2, vec2,
};
use egui_extras::{Column, TableBuilder};
use egui_plot::{AxisHints, HLine, HoverPosition, Line, LineStyle, Plot, PlotPoints, Points, Span, VLine};

use crate::app::{Mode, PlotView, Report, ResultsView, Workspace, rule_short};
use crate::bisection::{Goal, Move, OptStep, Outcome, RootStep, StopRule, predicted_iterations};
use crate::expr::{self, Expr};
use crate::icons::Icon;
use crate::kit::{self, IconStyle, Kind, Mark, Tone, font, minus};
use crate::theme::{self, MINT_GRADIENT, MINT_INK, ORANGE_GRADIENT, ORANGE_INK, Palette, medium, mono_medium, readout};

/// Height of the problem card above the workspace.
const PROBLEM_HEIGHT: f32 = 136.0;

/// Format a number with fixed decimals, or scientific notation when it is very small or large.
pub fn fmt_num(v: f64, decimals: usize) -> String {
    if !v.is_finite() {
        return format!("{v}");
    }
    if v == 0.0 {
        return format!("{:.*}", decimals, 0.0);
    }
    let a = v.abs();
    if (1e-4..1e9).contains(&a) {
        format!("{v:.decimals$}")
    } else {
        format!("{:.*e}", decimals.clamp(2, 8), v)
    }
}

/// Three significant digits for chart labels: 0.125, 6.10e-5.
fn compact(v: f64) -> String {
    if v >= 1e-3 && v < 1e4 { format!("{}", (v * 1000.0).round() / 1000.0) } else { format!("{v:.2e}") }
}

fn sign_text(pal: &Palette, v: f64) -> Color32 {
    if v < 0.0 {
        pal.neg_text
    } else if v > 0.0 {
        pal.pos_text
    } else {
        pal.text2
    }
}

/// What the side cards show, copied out of the report so the cards can borrow the workspace mutably.
struct Summary {
    title: &'static str,
    answer: f64,
    status: &'static str,
    status_tone: Tone,
    a0: f64,
    b0: f64,
    iterations: usize,
    predicted: usize,
    prediction_hint: String,
    measures: Vec<f64>,
    rows: Vec<(&'static str, String)>,
    warnings: Vec<String>,
}

impl Workspace {
    pub fn show(&mut self, ui: &mut egui::Ui, pal: &Palette, body: Rect) {
        let problem = Rect::from_min_size(body.min, vec2(body.width(), PROBLEM_HEIGHT));
        kit::card(ui, problem, pal);
        let edited = kit::inside(ui, problem.shrink2(vec2(20.0, 18.0)), |ui| self.problem_ui(ui, pal));
        if edited || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            self.recompute();
        }
        self.handle_keys_and_playback(ui);

        let work = Rect::from_min_max(pos2(body.left(), problem.bottom() + 16.0), body.max);
        let side_w = (work.width() * 0.3).clamp(320.0, 400.0);
        let left = Rect::from_min_max(work.min, pos2(work.right() - side_w - 16.0, work.bottom()));
        let side = Rect::from_min_max(pos2(work.right() - side_w, work.top()), work.max);
        match self.results_view {
            ResultsView::Docked => {
                let table_h = ((left.height() - 16.0) * 0.4).clamp(150.0, 234.0);
                let split = left.bottom() - table_h;
                self.plot_card(ui, pal, Rect::from_min_max(left.min, pos2(left.right(), split - 16.0)));
                self.table_card(ui, pal, Rect::from_min_max(pos2(left.left(), split), left.max));
            }
            ResultsView::Graph => self.plot_card(ui, pal, left),
            ResultsView::Iterations => self.table_card(ui, pal, left),
        }
        self.side_column(ui, pal, side);
    }

    fn step_count(&self) -> usize {
        match &self.outcome {
            Some(Ok(r)) => r.len(),
            _ => 0,
        }
    }

    fn select(&mut self, k: usize) {
        let n = self.step_count();
        if n == 0 {
            return;
        }
        self.selected = k.clamp(1, n);
        self.scroll_to_row = Some(self.selected);
    }

    fn toggle_play(&mut self) {
        let n = self.step_count();
        self.playing = !self.playing && n > 1;
        self.play_timer = 0.0;
        if self.playing && self.selected >= n {
            self.select(1);
        }
    }

    fn handle_keys_and_playback(&mut self, ui: &mut egui::Ui) {
        let n = self.step_count();
        if n == 0 {
            self.playing = false;
            return;
        }
        let ctx = ui.ctx().clone();
        // Keys act only when nothing is focused, so typing and focused buttons keep their keys.
        if !ctx.egui_wants_keyboard_input() && ctx.memory(|m| m.focused().is_none()) {
            let (left, right, home, end, space) = ui.input(|i| {
                (
                    i.key_pressed(egui::Key::ArrowLeft),
                    i.key_pressed(egui::Key::ArrowRight),
                    i.key_pressed(egui::Key::Home),
                    i.key_pressed(egui::Key::End),
                    i.key_pressed(egui::Key::Space),
                )
            });
            if left || right || home || end {
                self.playing = false;
            }
            if left {
                self.select(self.selected.saturating_sub(1));
            }
            if right {
                self.select(self.selected + 1);
            }
            if home {
                self.select(1);
            }
            if end {
                self.select(n);
            }
            if space {
                self.toggle_play();
            }
        }
        if self.playing {
            self.play_timer += ui.input(|i| i.stable_dt).min(0.1);
            if self.play_timer >= 1.0 / self.speed {
                self.play_timer = 0.0;
                if self.selected >= n {
                    self.playing = false;
                } else {
                    self.select(self.selected + 1);
                }
            }
            ctx.request_repaint();
        }
    }

    // -----------------------------------------------------------------------
    // Plot card
    // -----------------------------------------------------------------------

    fn plot_card(&mut self, ui: &mut egui::Ui, pal: &Palette, rect: Rect) {
        let tag = self.mode as u8;
        kit::card(ui, rect, pal);
        kit::inside(ui, rect.shrink2(vec2(20.0, 16.0)), |ui| {
            ui.horizontal(|ui| {
                ui.set_height(36.0);
                kit::heading(ui, "Plot", 17.0, pal.text);
                ui.add_space(8.0);
                let selected = if self.plot_view == PlotView::Function { 0 } else { 1 };
                if let Some(i) = kit::segmented(ui, pal, Id::new(("plot_view", tag)), &["Function", "Convergence"], selected, 34.0) {
                    self.plot_view = if i == 0 { PlotView::Function } else { PlotView::Convergence };
                    self.reset_plot = true;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let expanded = self.results_view == ResultsView::Graph;
                    let (icon, label) =
                        if expanded { (Icon::Restore, "Show the iteration table") } else { (Icon::Expand, "Hide the iteration table") };
                    if kit::icon_button(ui, pal, icon, label, IconStyle::Ghost, 34.0).clicked() {
                        self.results_view = if expanded { ResultsView::Docked } else { ResultsView::Graph };
                    }
                    if self.plot_view == PlotView::Function
                        && kit::icon_button(ui, pal, Icon::Fit, "Fit graph to interval", IconStyle::Ghost, 34.0).clicked()
                    {
                        self.reset_plot = true;
                    }
                    let settings = kit::icon_button(ui, pal, Icon::Sliders, "Plot and playback settings", IconStyle::Ghost, 34.0);
                    kit::popover(&settings, pal, 300.0, |ui| self.plot_settings(ui, pal));
                });
            });
            ui.add_space(4.0);
            match self.plot_view {
                PlotView::Function => self.function_plot(ui, pal),
                PlotView::Convergence => self.convergence_chart(ui, pal),
            }
        });
    }

    fn plot_settings(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        kit::heading(ui, "Plot settings", 15.0, pal.text);
        if self.plot_view == PlotView::Function {
            kit::setting_row(ui, pal, "Earlier midpoints", |ui| {
                kit::switch(ui, pal, &mut self.show_trail, "Earlier midpoints");
            });
            if self.mode == Mode::Optimize {
                kit::setting_row(ui, pal, "Tangent (slope f′)", |ui| {
                    kit::switch(ui, pal, &mut self.show_tangent, "Tangent");
                });
                kit::setting_row(ui, pal, "Plot f′(x)", |ui| {
                    kit::switch(ui, pal, &mut self.show_deriv_curve, "Plot f′(x)");
                });
            }
            ui.separator();
        }
        ui.label(RichText::new("Playback speed").color(pal.text));
        ui.spacing_mut().slider_width = 180.0;
        ui.add(egui::Slider::new(&mut self.speed, 0.5..=10.0).logarithmic(true).suffix(" steps/s"));
    }

    fn function_plot(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        let Ok(f) = self.func.clone() else {
            ui.centered_and_justified(|ui| {
                ui.label(RichText::new("Enter a valid function to see its graph.").color(pal.text3));
            });
            return;
        };
        let df = match &self.deriv {
            Some(Ok(d)) => Some(d.clone()),
            _ => None,
        };
        let tag = self.mode as u8;
        let report = self.outcome.as_ref().and_then(|o| o.as_ref().ok());
        let selected = self.selected;
        let mode = self.mode;
        let show_deriv = self.show_deriv_curve && mode == Mode::Optimize && df.is_some();
        let (a0, b0) = match (&self.a_val, &self.b_val) {
            (Ok(a), Ok(b)) if a < b => (Some(*a), Some(*b)),
            _ => (None, None),
        };
        // (a, b, midpoint, k, sign value at a, sign value at b, value at the midpoint)
        let step = report.and_then(|r| match r {
            Report::Root(r) => r.steps.get(selected.wrapping_sub(1)).map(|s| (s.a, s.b, s.c, s.k, s.fa, s.fb, s.fc)),
            Report::Opt(r) => r.steps.get(selected.wrapping_sub(1)).map(|s| {
                let d = |x: f64| df.as_ref().map_or(f64::NAN, |d| d.eval(x));
                (s.a, s.b, s.x, s.k, d(s.a), d(s.b), s.dx)
            }),
        });
        let show_answer = report.is_some_and(|r| selected >= r.len());
        let answer = report.map(|r| match r {
            Report::Root(r) => (r.root, r.f_root, "root"),
            Report::Opt(r) => (r.x_star, r.f_star, "x*"),
        });
        let trail: Vec<[f64; 2]> = match report {
            Some(_) if !self.show_trail || selected <= 1 => Vec::new(),
            Some(Report::Root(r)) => r.steps[..selected - 1].iter().map(|s| [s.c, s.fc]).collect(),
            Some(Report::Opt(r)) => r.steps[..selected - 1].iter().map(|s| [s.x, s.fx]).collect(),
            None => Vec::new(),
        };
        let tangent = match (report, step) {
            (Some(Report::Opt(r)), Some(_)) if self.show_tangent => r.steps.get(selected - 1).map(|s| (s.x, s.fx, s.dx)),
            _ => None,
        };
        // Play mode glides the band edges; every other change snaps (keyboard steps never animate).
        let band = step.map(|(a, b, ..)| {
            let ctx = ui.ctx();
            (
                kit::tween(ctx, Id::new(("band_a", tag)), a, 0.18, self.playing),
                kit::tween(ctx, Id::new(("band_b", tag)), b, 0.18, self.playing),
            )
        });

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            kit::legend_item(ui, pal, Mark::Line, pal.text, "f(x)");
            if show_deriv {
                kit::legend_item(ui, pal, Mark::Dashed, pal.derivative, "f′(x)");
            }
            if step.is_some() {
                kit::legend_item(ui, pal, Mark::Band, pal.mint, "Current interval [a, b]");
                kit::legend_item(ui, pal, Mark::Dot, pal.orange, "Midpoint");
                let signs = if mode == Mode::Root { ["f < 0", "f > 0"] } else { ["f′ < 0", "f′ > 0"] };
                kit::legend_item(ui, pal, Mark::Dot, pal.neg, signs[0]);
                kit::legend_item(ui, pal, Mark::Dot, pal.pos, signs[1]);
            }
            if a0.is_some() {
                kit::legend_item(ui, pal, Mark::Dashed, pal.text3, "Initial a₀, b₀");
            }
            if show_answer {
                kit::legend_item(ui, pal, Mark::Diamond, pal.mint, "Answer");
            }
        });
        ui.add_space(2.0);

        let decimals = self.decimals.min(8);
        let axis = |hints: AxisHints<'static>| hints.tick_label_font(font(11.0, FontFamily::Monospace)).tick_label_color(pal.text3);
        let mut plot = Plot::new(("function_plot", tag))
            .width(ui.available_width())
            .height(ui.available_height())
            .show_background(false)
            .grid_color(pal.axis)
            .cursor_color(pal.text3)
            .custom_x_axes(vec![axis(AxisHints::new_x())])
            .custom_y_axes(vec![axis(AxisHints::new_y())])
            .default_x_bounds(self.view_x.0, self.view_x.1)
            .default_y_bounds(self.view_y.0, self.view_y.1)
            .label_formatter(move |pos: &HoverPosition<'_>| {
                let (name, p) = match pos {
                    HoverPosition::NearDataPoint { plot_name, position, .. } => (*plot_name, *position),
                    HoverPosition::Elsewhere { position } => ("", *position),
                };
                let head = if name.is_empty() { String::new() } else { format!("{name}\n") };
                Some(format!("{head}x = {}\ny = {}", fmt_num(p.x, decimals), fmt_num(p.y, decimals)))
            });
        if self.reset_plot {
            plot = plot.reset();
            self.reset_plot = false;
        }
        let pal = *pal;
        let curve_f = f.clone();
        let response = plot.show(ui, |pui| {
            let bounds = pui.plot_bounds();
            let (x_lo, x_hi) = (bounds.min()[0], bounds.max()[0]);
            let (y_lo, y_hi) = (bounds.min()[1], bounds.max()[1]);
            let width = (x_hi - x_lo).max(1e-12);
            let height = (y_hi - y_lo).max(1e-12);
            if mode == Mode::Root || show_deriv {
                pui.hline(HLine::new("", 0.0).color(pal.axis).width(1.5));
            }
            if let (Some(a), Some(b)) = (a0, b0) {
                for x in [a, b] {
                    pui.vline(VLine::new("initial a₀, b₀", x).color(pal.text3).style(LineStyle::dashed_dense()).width(1.0));
                }
            }
            if let Some((a, b)) = band {
                pui.span(Span::new("", a..=b).fill(pal.mint.gamma_multiply(0.16)).border(Stroke::new(1.5, pal.mint)));
            }
            for seg in curve_segments(&curve_f, x_lo, x_hi, y_lo, y_hi, 1200) {
                pui.line(Line::new("f(x)", PlotPoints::new(seg)).color(pal.text).width(2.25));
            }
            if let (true, Some(df)) = (show_deriv, &df) {
                for seg in curve_segments(df, x_lo, x_hi, y_lo, y_hi, 1200) {
                    pui.line(Line::new("f′(x)", PlotPoints::new(seg)).color(pal.derivative).style(LineStyle::dashed_loose()).width(2.0));
                }
            }
            if !trail.is_empty() {
                pui.points(Points::new("earlier midpoints", trail.clone()).color(pal.text3).radius(3.0).filled(true));
            }
            if let Some((_, _, mid, ..)) = step {
                pui.vline(VLine::new("midpoint", mid).color(pal.orange).style(LineStyle::dashed_dense()).width(1.25));
            }
            if let Some((x, y, slope)) = tangent {
                let mut half = width * 0.08;
                if slope != 0.0 {
                    half = half.min(height * 0.18 / slope.abs());
                }
                let pts = vec![[x - half, y - slope * half], [x + half, y + slope * half]];
                pui.line(Line::new("tangent at x", PlotPoints::new(pts)).color(pal.orange).width(2.0).style(LineStyle::dashed_dense()));
            }
        });

        // Markers and labels are painted over the plot so they get rings and callouts.
        let transform = response.transform;
        let frame = *transform.frame();
        let painter = ui.painter_at(frame);
        let to_screen = |x: f64, y: f64| transform.position_from_point(&egui_plot::PlotPoint::new(x, y));
        let ring_dot = |p: Pos2, r: f32, color: Color32| {
            painter.circle_filled(p, r + 2.0, pal.card);
            painter.circle_filled(p, r, color);
        };
        if let (Some(a), Some(b)) = (a0, b0) {
            for (x, name) in [(a, "a₀"), (b, "b₀")] {
                let px = to_screen(x, 0.0).x;
                if frame.x_range().contains(px) {
                    let label = kit::text(ui, format!("{name} = {}", minus(&expr::format_number(x))), font(12.0, medium()), pal.text3);
                    painter.galley(pos2(px + 6.0, frame.top() + 4.0), label, Color32::PLACEHOLDER);
                }
            }
        }
        if let (Some((_, _, mid, k, sa, sb, mid_val)), Some((band_a, band_b))) = (step, band) {
            let wide = (to_screen(band_b, 0.0).x - to_screen(band_a, 0.0).x) > 28.0;
            for (x, s, name) in [(band_a, sa, "a"), (band_b, sb, "b")] {
                let y = f.eval(x);
                if !y.is_finite() || s.is_nan() {
                    continue;
                }
                let p = to_screen(x, y);
                let (dot, ink) = if s < 0.0 { (pal.neg, pal.neg_text) } else { (pal.pos, pal.pos_text) };
                ring_dot(p, 5.0, dot);
                if wide && !show_answer {
                    let g = kit::text(ui, name, font(13.0, medium()), ink);
                    let at = if name == "a" { p + vec2(-14.0, 4.0) } else { p + vec2(6.0, -20.0) };
                    painter.galley(at, g, Color32::PLACEHOLDER);
                }
            }
            if !show_answer {
                let mid_draw = (band_a + band_b) / 2.0;
                let mid_y = f.eval(mid_draw);
                if mid_y.is_finite() {
                    let p = to_screen(mid_draw, mid_y);
                    ring_dot(p, 6.0, pal.orange);
                    let (c, v) = if mode == Mode::Root { ("c", "f(c)") } else { ("x", "f′(x)") };
                    let label = format!("{c}{} = {}   {v} = {}", kit::subscript(k), minus(&fmt_num(mid, decimals.min(6))), minus(&fmt_num(mid_val, decimals.min(6))));
                    if frame.contains(p) {
                        kit::callout(ui, &pal, p, &label, frame);
                    }
                }
            }
        }
        if let (true, Some((x, y, name))) = (show_answer, answer) {
            let p = to_screen(x, y);
            if frame.contains(p) {
                painter.circle_filled(p, 9.0, pal.card);
                let d = 7.0;
                painter.add(Shape::convex_polygon(
                    vec![p + vec2(-d, 0.0), p + vec2(0.0, -d), p + vec2(d, 0.0), p + vec2(0.0, d)],
                    pal.mint,
                    Stroke::NONE,
                ));
                kit::callout(ui, &pal, p, &format!("{name} ≈ {}", minus(&fmt_num(x, decimals))), frame);
            }
        }
    }

    fn convergence_chart(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        let Some(Ok(report)) = &self.outcome else {
            ui.centered_and_justified(|ui| {
                ui.label(RichText::new("Run the method to see how the interval shrinks.").color(pal.text3));
            });
            return;
        };
        if report.len() == 0 {
            ui.centered_and_justified(|ui| {
                ui.label(RichText::new("No iterations were needed.").color(pal.text3));
            });
            return;
        }
        let (rule, tol, values): (StopRule, f64, Vec<(usize, f64)>) = match report {
            Report::Root(r) => (r.settings.rule, r.settings.tol, r.steps.iter().filter_map(|s| s.error.map(|e| (s.k, e))).collect()),
            Report::Opt(r) => (r.settings.rule, r.settings.tol, r.steps.iter().filter_map(|s| s.error.map(|e| (s.k, e))).collect()),
        };
        let name = measure_name(rule, self.mode);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            kit::legend_item(ui, pal, Mark::Bar, pal.border_strong, &format!("{name} at iteration k"));
            kit::legend_item(ui, pal, Mark::Dashed, pal.orange, "Tolerance ε");
            kit::legend_item(ui, pal, Mark::Bar, pal.text, "Selected iteration");
            kit::legend_item(ui, pal, Mark::Bar, pal.mint, "First below ε: stop");
            ui.label(RichText::new("log scale").size(12.0).color(pal.text3));
        });
        ui.add_space(4.0);
        let (rect, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
        let selected_k = self.selected.checked_sub(1);
        let id = Id::new(("convergence", self.mode as u8));
        if let Some(k) = width_bars(ui, pal, rect, &values, tol, selected_k, Some((id, name))) {
            self.playing = false;
            self.select(k + 1);
        }
    }

    // -----------------------------------------------------------------------
    // Iteration table
    // -----------------------------------------------------------------------

    fn table_card(&mut self, ui: &mut egui::Ui, pal: &Palette, rect: Rect) {
        kit::card(ui, rect, pal);
        let now = ui.input(|i| i.time);
        kit::inside(ui, rect.shrink2(vec2(20.0, 12.0)), |ui| {
            let mut copy_clicked = false;
            let mut save_clicked = false;
            ui.horizontal(|ui| {
                ui.set_height(40.0);
                kit::heading(ui, "Iterations", 17.0, pal.text);
                let rows = self.step_count();
                kit::chip(ui, pal, Tone::Neutral, &format!("{rows} rows"), false, false);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let expanded = self.results_view == ResultsView::Iterations;
                    let (icon, label) =
                        if expanded { (Icon::Restore, "Return the table to the workspace") } else { (Icon::Expand, "Expand the iteration table") };
                    if kit::icon_button(ui, pal, icon, label, IconStyle::Ghost, 34.0).clicked() {
                        self.playing = false;
                        self.results_view = if expanded { ResultsView::Docked } else { ResultsView::Iterations };
                    }
                    ui.add_enabled_ui(rows > 0, |ui| {
                        save_clicked = kit::button(ui, pal, Kind::Ghost, Some(Icon::Download), "Save CSV", false).clicked();
                        copy_clicked = kit::button(ui, pal, Kind::Ghost, Some(Icon::Copy), "Copy for Excel", false).clicked();
                    });
                    if let Some((msg, t)) = &self.toast {
                        if now - t < 4.0 {
                            ui.add(egui::Label::new(RichText::new(msg).font(font(12.0, medium())).color(pal.mint_text)).truncate())
                                .on_hover_text(msg);
                        }
                    }
                });
            });
            if copy_clicked {
                if let Some(tsv) = self.table_text('\t') {
                    let rows = self.step_count();
                    ui.ctx().copy_text(tsv);
                    self.toast = Some((format!("Copied {rows} rows"), now));
                }
            }
            if save_clicked {
                if let Some(csv) = self.table_text(',') {
                    let name = match self.mode {
                        Mode::Root => "bisection_root_iterations.csv",
                        Mode::Optimize => "bisection_optimization_iterations.csv",
                    };
                    if let Some(path) = rfd::FileDialog::new().set_file_name(name).add_filter("CSV", &["csv"]).save_file() {
                        let msg = match std::fs::write(&path, csv) {
                            Ok(()) => format!("Saved {}", path.display()),
                            Err(e) => format!("Could not save: {e}"),
                        };
                        self.toast = Some((msg, now));
                    }
                }
            }

            let empty = |ui: &mut egui::Ui, msg: &str| {
                ui.add_space(24.0);
                ui.vertical_centered(|ui| ui.label(RichText::new(msg).size(13.0).color(pal.text3)));
            };
            match &self.outcome {
                Some(Ok(report)) if report.len() == 0 => {
                    let msg = match report {
                        Report::Root(r) => format!("No iterations needed: f({}) = 0 at an endpoint.", fmt_num(r.root, self.decimals)),
                        Report::Opt(r) => format!("No iterations needed: f′({}) = 0 at an endpoint.", fmt_num(r.x_star, self.decimals)),
                    };
                    empty(ui, &minus(&msg));
                }
                Some(Ok(_)) => {
                    egui::ScrollArea::horizontal()
                        .id_salt(("table_columns", self.mode as u8))
                        .auto_shrink([false, true])
                        .show(ui, |ui| self.table_rows(ui, pal));
                }
                _ => {
                    let what = if self.mode == Mode::Root { "[a, b] brackets a root" } else { "f′ brackets the optimum" };
                    empty(ui, &format!("Iterations appear here once {what}."));
                }
            }
        });
    }

    fn table_rows(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        let Some(Ok(report)) = &self.outcome else { return };
        let d = self.decimals;
        let headers = table_headers(report, self.mode);
        let n = report.len();
        let selected = self.selected;
        let mut clicked: Option<usize> = None;
        ui.spacing_mut().item_spacing.x = 8.0;
        let numeric_columns = headers.len() - 3;
        let gap = ui.spacing().item_spacing.x * (headers.len() - 1) as f32;
        let (iteration_width, action_width, final_width) = (30.0, 64.0, 104.0);
        let fixed_width = iteration_width + action_width + final_width + gap;
        let min_width = fixed_width + 80.0 * numeric_columns as f32;
        let width = ui.available_width().max(min_width);
        let numeric_width = (width - fixed_width) / (numeric_columns + 1) as f32;
        ui.set_width(width);
        // The default scroll clip margin lets a partially visible row intrude into the header.
        ui.visuals_mut().clip_rect_margin = 0.0;
        ui.visuals_mut().selection.bg_fill = pal.mint_soft;
        ui.spacing_mut().scroll.fade.strength = 0.0;
        let mut table = TableBuilder::new(ui)
            .id_salt(("iter_table", self.mode as u8))
            .striped(false)
            .resizable(true)
            .sense(Sense::click())
            .cell_layout(Layout::left_to_right(Align::Center))
            .column(Column::exact(iteration_width))
            .columns(Column::initial(numeric_width).at_least(76.0).clip(true), numeric_columns)
            .column(Column::initial(action_width).at_least(action_width))
            .column(Column::remainder().at_least(final_width))
            .min_scrolled_height(32.0)
            .auto_shrink([false, false]);
        if let Some(row) = self.scroll_to_row.take() {
            table = table.scroll_to_row(row.saturating_sub(1), Some(Align::Center));
        }
        let tol = match report {
            Report::Root(r) => r.settings.tol,
            Report::Opt(r) => r.settings.tol,
        };
        let cell = |ui: &mut egui::Ui, text: String, color: Color32| {
            ui.label(RichText::new(text).font(font(13.0, FontFamily::Monospace)).color(color));
        };
        let num = |ui: &mut egui::Ui, v: f64, color: Color32| cell(ui, minus(&fmt_num(v, d)), color);
        let action = |ui: &mut egui::Ui, text: &str, tip: &str| {
            kit::chip(ui, pal, Tone::Neutral, text, false, true).on_hover_text(tip);
        };
        let error = |ui: &mut egui::Ui, e: Option<f64>| match e {
            None => cell(ui, "–".into(), pal.text3),
            Some(e) if e < tol => {
                ui.label(RichText::new(minus(&fmt_num(e, d))).font(font(13.0, mono_medium())).color(pal.mint_text))
                    .on_hover_text("Below the tolerance: stop here");
            }
            Some(e) => cell(ui, minus(&fmt_num(e, d)), pal.text),
        };
        table
            .header(28.0, |mut header| {
                for (title, tip) in &headers {
                    header.col(|ui| {
                        ui.label(RichText::new(*title).font(font(12.0, medium())).color(pal.text3)).on_hover_text(*tip);
                    });
                }
            })
            .body(|body| {
                body.rows(32.0, n, |mut row| {
                    let i = row.index();
                    row.set_selected(i + 1 == selected);
                    match report {
                        Report::Root(r) => {
                            let s = r.steps[i];
                            row.col(|ui| cell(ui, s.k.to_string(), pal.text2));
                            row.col(|ui| num(ui, s.a, pal.text));
                            row.col(|ui| num(ui, s.b, pal.text));
                            row.col(|ui| num(ui, s.c, pal.orange_text));
                            row.col(|ui| num(ui, s.fa, sign_text(pal, s.fa)));
                            row.col(|ui| num(ui, s.fb, sign_text(pal, s.fb)));
                            row.col(|ui| num(ui, s.fc, sign_text(pal, s.fc)));
                            row.col(|ui| match s.action {
                                Move::ReplaceB => action(ui, "b = c", "f(a) and f(c) have opposite signs: keep [a, c]"),
                                Move::ReplaceA => action(ui, "a = c", "f(a) and f(c) have the same sign: keep [c, b]"),
                                Move::Exact => action(ui, "stop", "f(c) = 0"),
                            });
                            row.col(|ui| error(ui, s.error));
                        }
                        Report::Opt(r) => {
                            let s = r.steps[i];
                            row.col(|ui| cell(ui, s.k.to_string(), pal.text2));
                            row.col(|ui| num(ui, s.a, pal.text));
                            row.col(|ui| num(ui, s.b, pal.text));
                            row.col(|ui| num(ui, s.x, pal.orange_text));
                            row.col(|ui| num(ui, s.fx, pal.text));
                            row.col(|ui| num(ui, s.dx, sign_text(pal, s.dx)));
                            row.col(|ui| match s.action {
                                Move::ReplaceB => action(ui, "b = x", "The optimum is to the left of x: keep [a, x]"),
                                Move::ReplaceA => action(ui, "a = x", "The optimum is to the right of x: keep [x, b]"),
                                Move::Exact => action(ui, "stop", "f′(x) = 0"),
                            });
                            row.col(|ui| error(ui, s.error));
                        }
                    }
                    if row.response().clicked() {
                        clicked = Some(i + 1);
                    }
                });
            });
        if let Some(k) = clicked {
            self.playing = false;
            self.selected = k;
        }
    }

    /// The whole table as text (tab-separated for the clipboard, comma-separated for CSV).
    fn table_text(&self, sep: char) -> Option<String> {
        let Some(Ok(report)) = &self.outcome else { return None };
        let headers = table_headers(report, self.mode);
        let mut out = headers.iter().map(|(h, _)| h.replace('−', "-").replace('′', "'")).collect::<Vec<_>>().join(&sep.to_string());
        out.push('\n');
        let opt = |e: Option<f64>| e.map_or(String::new(), |v| format!("{v}"));
        let join = |cells: Vec<String>| cells.join(&sep.to_string());
        match report {
            Report::Root(r) => {
                for s in &r.steps {
                    let act = match s.action {
                        Move::ReplaceB => "b = c",
                        Move::ReplaceA => "a = c",
                        Move::Exact => "stop",
                    };
                    out += &join(vec![
                        s.k.to_string(),
                        format!("{}", s.a),
                        format!("{}", s.b),
                        format!("{}", s.c),
                        format!("{}", s.fa),
                        format!("{}", s.fb),
                        format!("{}", s.fc),
                        act.to_string(),
                        opt(s.error),
                    ]);
                    out.push('\n');
                }
            }
            Report::Opt(r) => {
                for s in &r.steps {
                    let act = match s.action {
                        Move::ReplaceB => "b = x",
                        Move::ReplaceA => "a = x",
                        Move::Exact => "stop",
                    };
                    out += &join(vec![
                        s.k.to_string(),
                        format!("{}", s.a),
                        format!("{}", s.b),
                        format!("{}", s.x),
                        format!("{}", s.fx),
                        format!("{}", s.dx),
                        act.to_string(),
                        opt(s.error),
                    ]);
                    out.push('\n');
                }
            }
        }
        Some(out)
    }

    // -----------------------------------------------------------------------
    // Side column: answer, iterations and check, the selected step
    // -----------------------------------------------------------------------

    fn summary(&self, report: &Report) -> Summary {
        let d = self.decimals;
        let (settings, outcome, n, last_error) = match report {
            Report::Root(r) => (r.settings, r.outcome, r.steps.len(), r.steps.last().and_then(|s| s.error)),
            Report::Opt(r) => (r.settings, r.outcome, r.steps.len(), r.steps.last().and_then(|s| s.error)),
        };
        let width = settings.b - settings.a;
        let (measure, formula) = match settings.rule {
            StopRule::FullWidth => (width, Some("log₂((b − a) / ε)")),
            StopRule::HalfWidth => (width / 2.0, Some("log₂((b − a) / 2ε)")),
            _ => (width, None),
        };
        let predicted = predicted_iterations(measure, settings.tol);
        let prediction_hint = match formula {
            Some(formula) => format!("k > {formula} = {:.2}", measure.log2() - settings.tol.log2()),
            None => "Predicted from the interval width; this stopping rule can stop earlier or later.".into(),
        };
        let (status, status_tone) = match outcome {
            Outcome::Converged => ("Converged", Tone::Dark),
            Outcome::ExactHit => ("Exact answer", Tone::Dark),
            Outcome::EndpointA => ("Answer at a", Tone::Dark),
            Outcome::EndpointB => ("Answer at b", Tone::Dark),
            Outcome::MaxIterations => ("Iteration limit", Tone::Orange),
            Outcome::PrecisionLimit => ("Precision limit", Tone::Orange),
        };
        let final_label = match settings.rule {
            StopRule::FullWidth => "Final width",
            StopRule::HalfWidth => "Final error bound",
            StopRule::Residual => "Final residual",
            StopRule::Relative => "Final rel. error",
        };
        let final_value = last_error.map_or("–".to_owned(), |e| minus(&fmt_num(e, d.min(4))));
        let rule = rule_short(settings.rule, self.mode).to_string();
        let (title, answer, mut rows, warnings) = match report {
            Report::Root(r) => ("Approximate root  c", r.root, vec![("f(c)", minus(&fmt_num(r.f_root, d)))], r.warnings.clone()),
            Report::Opt(r) => (
                if r.goal == Goal::Minimize { "Minimizer  x*" } else { "Maximizer  x*" },
                r.x_star,
                vec![("f(x*)", minus(&fmt_num(r.f_star, d))), ("f′(x*)", minus(&fmt_num(r.d_star, d)))],
                r.warnings.clone(),
            ),
        };
        rows.push((final_label, final_value));
        rows.push(("Rule", rule));
        let measures = match report {
            Report::Root(r) => r.steps.iter().map(|s| s.b - s.a).collect(),
            Report::Opt(r) => r.steps.iter().map(|s| s.b - s.a).collect(),
        };
        Summary {
            title,
            answer,
            status,
            status_tone,
            a0: settings.a,
            b0: settings.b,
            iterations: n.saturating_sub(1),
            predicted,
            prediction_hint,
            measures,
            rows,
            warnings,
        }
    }

    fn side_column(&mut self, ui: &mut egui::Ui, pal: &Palette, rect: Rect) {
        // The scroll area reaches into the page margin so card shadows are not clipped.
        let area = Rect::from_min_max(pos2(rect.left() - 24.0, rect.top()), pos2(rect.right() + 24.0, rect.bottom() + 24.0));
        kit::inside(ui, area, |ui| {
            egui::ScrollArea::vertical().id_salt(("side", self.mode as u8)).auto_shrink([false; 2]).show(ui, |ui| {
                Frame::new().inner_margin(Margin { left: 24, right: 24, top: 0, bottom: 24 }).show(ui, |ui| {
                    ui.set_width(rect.width());
                    ui.spacing_mut().item_spacing.y = 16.0;
                    let top = ui.cursor().top();
                    let rest = |ui: &egui::Ui| rect.height() - (ui.cursor().top() - top);
                    if self.pending_inputs {
                        let run = if self.mode == Mode::Root { "Find root" } else { "Find optimum" };
                        notice(ui, pal, "Inputs changed", &format!("Press {run} or Enter to update the result."));
                    }
                    let summary = match &self.outcome {
                        Some(Ok(report)) => Ok(self.summary(report)),
                        Some(Err(msg)) => Err(Some(msg.clone())),
                        None => Err(None),
                    };
                    match summary {
                        Ok(s) => {
                            answer_card(ui, pal, &s);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 16.0;
                                let half = (rect.width() - 16.0) / 2.0;
                                iterations_card(ui, pal, &s, half);
                                check_card(ui, pal, &s, half);
                            });
                            for w in &s.warnings {
                                notice(ui, pal, "Solver note", w);
                            }
                            let min_h = rest(ui);
                            self.step_card(ui, pal, min_h);
                        }
                        Err(Some(msg)) => {
                            self.error_card(ui, pal, &msg);
                            let min_h = rest(ui);
                            self.empty_card(ui, pal, min_h);
                        }
                        Err(None) => {
                            self.problems_card(ui, pal);
                            let min_h = rest(ui);
                            self.empty_card(ui, pal, min_h);
                        }
                    }
                });
            });
        });
    }

    fn step_card(&mut self, ui: &mut egui::Ui, pal: &Palette, min_height: f32) {
        kit::flow_card(ui, pal, pal.card, min_height, |ui| {
            ui.spacing_mut().item_spacing.y = 12.0;
            let n = self.step_count();
            if n == 0 {
                kit::heading(ui, "No iterations needed", 17.0, pal.text);
                ui.label(RichText::new("The answer is at an endpoint, so there is nothing to step through.").color(pal.text2));
                return;
            }
            let last = n - 1;
            let k = self.selected.saturating_sub(1);
            let action = match &self.outcome {
                Some(Ok(Report::Root(r))) => r.steps.get(k).map(|s| s.action),
                Some(Ok(Report::Opt(r))) => r.steps.get(k).map(|s| s.action),
                _ => None,
            };
            let var = if self.mode == Mode::Root { "c" } else { "x" };
            ui.horizontal(|ui| {
                kit::heading(ui, &format!("Iteration {k}"), 17.0, pal.text);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let label = match action {
                        Some(Move::ReplaceA) => format!("a = {var}"),
                        Some(Move::ReplaceB) => format!("b = {var}"),
                        _ => "stop".into(),
                    };
                    kit::chip(ui, pal, Tone::Neutral, &label, false, true);
                });
            });
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.add_enabled_ui(n > 1, |ui| {
                    let (icon, label) = if self.playing { (Icon::Pause, "Pause (Space)") } else { (Icon::Play, "Play iterations (Space)") };
                    if kit::icon_button(ui, pal, icon, label, IconStyle::Filled, 40.0).clicked() {
                        self.toggle_play();
                    }
                    ui.add_space(4.0);
                    for (icon, target, tip) in [
                        (Icon::First, 1, "First iteration (Home)"),
                        (Icon::Previous, self.selected.saturating_sub(1), "Previous iteration (Left arrow)"),
                        (Icon::Next, self.selected + 1, "Next iteration (Right arrow)"),
                        (Icon::Last, n, "Last iteration (End)"),
                    ] {
                        if kit::icon_button(ui, pal, icon, tip, IconStyle::Ghost, 34.0).clicked() {
                            self.playing = false;
                            self.select(target);
                        }
                    }
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(format!("{k} / {last}")).font(font(13.0, mono_medium())).color(pal.text2));
                });
            });
            if let Some(i) = scrubber(ui, pal, Id::new(("scrubber", self.mode as u8)), k, last) {
                self.playing = false;
                self.select(i + 1);
            }
            if let Some(text) = self.explain_selected() {
                ui.add(egui::Label::new(RichText::new(minus(&text)).size(13.5).color(pal.text2)).wrap());
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                kit::keycap(ui, pal, "←");
                kit::keycap(ui, pal, "→");
                ui.label(RichText::new("step").size(12.0).color(pal.text3));
                ui.add_space(8.0);
                kit::keycap(ui, pal, "Space");
                ui.label(RichText::new("play").size(12.0).color(pal.text3));
            });
        });
    }

    fn error_card(&mut self, ui: &mut egui::Ui, pal: &Palette, msg: &str) {
        let mut chosen = None;
        kit::flow_card(ui, pal, pal.neg_soft, 0.0, |ui| {
            ui.spacing_mut().item_spacing.y = 12.0;
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
                Icon::Alert.paint(ui.painter(), r.center(), pal.neg_text);
                kit::heading(ui, "Can't start bisection", 17.0, pal.neg_text);
            });
            ui.add(egui::Label::new(RichText::new(minus(msg)).color(pal.text)).wrap());
            if !self.suggestions.is_empty() {
                let label = if self.suggestions.len() == 1 { "Suggested interval" } else { "Suggested intervals" };
                ui.label(RichText::new(label).font(font(12.0, medium())).color(pal.neg_text));
                ui.horizontal_wrapped(|ui| {
                    for (i, &(l, r)) in self.suggestions.iter().enumerate() {
                        let kind = if i == 0 { Kind::Primary } else { Kind::Secondary };
                        let text = format!("Use [{}, {}]", minus(&expr::format_number(l)), minus(&expr::format_number(r)));
                        if kit::button(ui, pal, kind, None, &text, false).clicked() {
                            chosen = Some((l, r));
                        }
                    }
                });
            }
            if kit::button(ui, pal, Kind::Ghost, Some(Icon::Book), "How brackets work", false).clicked() {
                self.open_guide = true;
            }
        });
        if let Some((l, r)) = chosen {
            self.set_interval(l, r);
        }
    }

    fn problems_card(&self, ui: &mut egui::Ui, pal: &Palette) {
        let mut problems = Vec::new();
        if let Err(e) = &self.func {
            problems.push(format!("f(x): {e}"));
        }
        if let (Some(Err(e)), true) = (&self.deriv, self.func.is_ok()) {
            problems.push(format!("f′(x): {e}"));
        }
        for (name, value) in [("a", &self.a_val), ("b", &self.b_val), ("Tolerance", &self.tol_val)] {
            if let Err(e) = value {
                problems.push(format!("{name}: {e}"));
            }
        }
        kit::flow_card(ui, pal, pal.orange_soft, 0.0, |ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
                Icon::Alert.paint(ui.painter(), r.center(), pal.orange_text);
                kit::heading(ui, "Check your inputs", 17.0, pal.orange_text);
            });
            for p in problems {
                ui.add(egui::Label::new(RichText::new(p).color(pal.text)).wrap());
            }
        });
    }

    fn empty_card(&self, ui: &mut egui::Ui, pal: &Palette, min_height: f32) {
        kit::flow_card(ui, pal, pal.card, min_height.max(160.0), |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(((min_height - 40.0) / 2.0 - 60.0).max(8.0));
                let (r, _) = ui.allocate_exact_size(vec2(48.0, 48.0), Sense::hover());
                ui.painter().circle_filled(r.center(), 24.0, pal.inset);
                Icon::Table.paint(ui.painter(), r.center(), pal.text2);
                kit::heading(ui, "No iterations yet", 15.0, pal.text);
                let text = if self.mode == Mode::Root {
                    "Bisection runs as soon as f(a) and f(b) have opposite signs."
                } else {
                    "Bisection runs as soon as f′(a) and f′(b) bracket the optimum."
                };
                ui.label(RichText::new(text).size(13.0).color(pal.text2));
            });
        });
    }

    /// A sentence describing what happens in the selected iteration.
    fn explain_selected(&self) -> Option<String> {
        let Some(Ok(report)) = &self.outcome else { return None };
        let d = self.decimals.min(8);
        let k = self.selected;
        let tol = match report {
            Report::Root(r) => r.settings.tol,
            Report::Opt(r) => r.settings.tol,
        };
        let stop_text = |error: Option<f64>, last: bool| -> String {
            match error {
                None => " Relative error needs two midpoints, so the method continues.".to_string(),
                Some(e) if e < tol => format!(" The stopping measure {} is below ε, so the search stops.", fmt_num(e, d)),
                Some(e) if last => format!(" The stopping measure {} did not reach ε.", fmt_num(e, d)),
                Some(e) => format!(" The stopping measure {} is still ≥ ε, so the search continues.", fmt_num(e, d)),
            }
        };
        match report {
            Report::Root(r) => {
                let s: &RootStep = r.steps.get(k.checked_sub(1)?)?;
                let last = k == r.steps.len();
                let head = format!("a = {} and b = {}, so c = (a + b) / 2 = {}. ", fmt_num(s.a, d), fmt_num(s.b, d), fmt_num(s.c, d));
                let sign = |v: f64| if v < 0.0 { "negative" } else { "positive" };
                let body = match s.action {
                    Move::Exact => "f(c) = 0 exactly, so c is the root.".to_string(),
                    Move::ReplaceB => format!(
                        "f(a) = {} is {} and f(c) = {} is {}, so the root lies in [a, c] and b becomes c.",
                        fmt_num(s.fa, d),
                        sign(s.fa),
                        fmt_num(s.fc, d),
                        sign(s.fc)
                    ),
                    Move::ReplaceA => format!(
                        "f(c) = {} has the same sign as f(a), so the root lies in [c, b] and a becomes c.",
                        fmt_num(s.fc, d)
                    ),
                };
                let tail = if s.action == Move::Exact { String::new() } else { stop_text(s.error, last) };
                Some(head + &body + &tail)
            }
            Report::Opt(r) => {
                let s: &OptStep = r.steps.get(k.checked_sub(1)?)?;
                let last = k == r.steps.len();
                let head = format!("a = {} and b = {}, so x = (a + b) / 2 = {}. ", fmt_num(s.a, d), fmt_num(s.b, d), fmt_num(s.x, d));
                let optimum = if r.goal == Goal::Minimize { "minimizer" } else { "maximizer" };
                let body = match s.action {
                    Move::Exact => format!("f′(x) = 0 exactly, so x is the {optimum}."),
                    _ => {
                        let trend = if s.dx > 0.0 { "increasing" } else { "decreasing" };
                        let side = if s.action == Move::ReplaceB { "left, so b becomes x" } else { "right, so a becomes x" };
                        format!(
                            "f′(x) = {} {} 0, so f is {trend} at x and the {optimum} lies to the {side}.",
                            fmt_num(s.dx, d),
                            if s.dx > 0.0 { ">" } else { "<" }
                        )
                    }
                };
                let tail = if s.action == Move::Exact { String::new() } else { stop_text(s.error, last) };
                Some(head + &body + &tail)
            }
        }
    }
}

fn notice(ui: &mut egui::Ui, pal: &Palette, title: &str, body: &str) {
    kit::flow_card(ui, pal, pal.orange_soft, 0.0, |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.label(RichText::new(title).font(font(14.0, medium())).color(pal.orange_text));
        ui.add(egui::Label::new(RichText::new(minus(body)).size(13.0).color(pal.text)).wrap());
    });
}

/// Paint a readout card: shadow, then the diagonal gradient.
fn gradient_card(ui: &egui::Ui, pal: &Palette, rect: Rect, name: &'static str, colors: (Color32, Color32)) {
    let texture = theme::gradient(ui.ctx(), name, colors);
    ui.painter().add(pal.card_shadow().as_shape(rect, CornerRadius::same(kit::CARD_RADIUS)));
    ui.painter().add(RectShape::filled(rect, kit::CARD_RADIUS, Color32::WHITE).with_texture(texture, theme::GRADIENT_UV));
}

/// Doto text shrunk to fit `max_width`.
fn readout_text(ui: &egui::Ui, s: &str, size: f32, max_width: f32, color: Color32) -> std::sync::Arc<egui::Galley> {
    let galley = kit::text(ui, s, font(size, readout()), color);
    if galley.size().x <= max_width {
        return galley;
    }
    kit::text(ui, s, font((size * max_width / galley.size().x).floor().max(14.0), readout()), color)
}

fn answer_card(ui: &mut egui::Ui, pal: &Palette, s: &Summary) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 186.0), Sense::hover());
    gradient_card(ui, pal, rect, "mint", MINT_GRADIENT);
    let inner = rect.shrink(20.0);
    let painter = ui.painter();
    let title = kit::text(ui, s.title, font(13.0, medium()), MINT_INK);
    painter.galley(inner.left_top(), title, Color32::PLACEHOLDER);
    let chip_w = kit::chip_width(ui, s.status, true);
    kit::paint_chip(ui, pal, s.status_tone, s.status, true, inner.right() - chip_w, inner.top() + 8.0);
    // Keep ASCII '-' here: Doto has no typographic minus.
    let value = readout_text(ui, &fmt_num(s.answer, 6), 64.0, inner.width(), MINT_INK);
    painter.galley(pos2(inner.left(), inner.top() + 26.0), value, Color32::PLACEHOLDER);

    // Ruler from a0 to b0 with the answer marked.
    let base = inner.bottom() - 22.0;
    let ticks = (inner.width() / 8.0) as usize;
    for i in 0..=ticks {
        let x = inner.left() + inner.width() * i as f32 / ticks as f32;
        let h = if i % 5 == 0 { 10.0 } else { 6.0 };
        painter.line_segment([pos2(x, base - h), pos2(x, base)], Stroke::new(1.0, MINT_INK.gamma_multiply(0.45)));
    }
    let t = ((s.answer - s.a0) / (s.b0 - s.a0)).clamp(0.0, 1.0) as f32;
    let mx = inner.left() + inner.width() * t;
    painter.line_segment([pos2(mx, base - 18.0), pos2(mx, base + 2.0)], Stroke::new(2.5, MINT_INK));
    let label = |text: String| kit::text(ui, text, font(12.0, mono_medium()), MINT_INK.gamma_multiply(0.8));
    let a = label(format!("a₀ = {}", minus(&expr::format_number(s.a0))));
    let b = label(format!("b₀ = {}", minus(&expr::format_number(s.b0))));
    painter.galley(pos2(inner.left(), base + 6.0), a, Color32::PLACEHOLDER);
    painter.galley(pos2(inner.right() - b.size().x, base + 6.0), b, Color32::PLACEHOLDER);
}

const PAIR_HEIGHT: f32 = 150.0;

fn iterations_card(ui: &mut egui::Ui, pal: &Palette, s: &Summary, width: f32) {
    let (rect, response) = ui.allocate_exact_size(vec2(width, PAIR_HEIGHT), Sense::hover());
    gradient_card(ui, pal, rect, "orange", ORANGE_GRADIENT);
    let inner = rect.shrink(18.0);
    let painter = ui.painter();
    painter.galley(inner.left_top(), kit::text(ui, "Iterations", font(13.0, medium()), ORANGE_INK), Color32::PLACEHOLDER);
    let count = readout_text(ui, &s.iterations.to_string(), 48.0, inner.width() * 0.55, ORANGE_INK);
    let count_pos = pos2(inner.left(), inner.top() + 22.0);
    let count_size = count.size();
    painter.galley(count_pos, count, Color32::PLACEHOLDER);
    let predicted = kit::text(ui, format!("predicted {}", s.predicted), font(12.0, medium()), ORANGE_INK.gamma_multiply(0.8));
    painter.galley(pos2(count_pos.x + count_size.x + 10.0, count_pos.y + count_size.y - 22.0), predicted, Color32::PLACEHOLDER);

    // How the interval shrank: one bar per iteration (log scale), the last as a dot.
    let logs: Vec<f64> = s.measures.iter().filter(|v| **v > 0.0).map(|v| v.log10()).collect();
    if logs.len() > 1 {
        let shown = logs.len().min(24);
        let pick = |i: usize| logs[i * (logs.len() - 1) / (shown - 1).max(1)];
        let (hi, lo) = (logs[0], logs[logs.len() - 1]);
        let base = inner.bottom();
        let step = (inner.width() / shown as f32).min(8.0);
        for i in 0..shown {
            let x = inner.left() + i as f32 * step + 2.0;
            let t = if hi > lo { ((pick(i) - lo) / (hi - lo)) as f32 } else { 1.0 };
            if i + 1 == shown {
                painter.circle_filled(pos2(x + 1.5, base - 3.0), 3.0, ORANGE_INK);
            } else {
                let h = 6.0 + 22.0 * t;
                painter.rect_filled(Rect::from_min_max(pos2(x, base - h), pos2(x + 3.5, base)), 2, ORANGE_INK.gamma_multiply(0.55));
            }
        }
    }
    response.on_hover_text(&s.prediction_hint);
}

fn check_card(ui: &mut egui::Ui, pal: &Palette, s: &Summary, width: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, PAIR_HEIGHT), Sense::hover());
    kit::card(ui, rect, pal);
    let inner = rect.shrink(18.0);
    let painter = ui.painter();
    painter.galley(inner.left_top(), kit::text(ui, "Check", font(15.0, theme::semibold()), pal.text), Color32::PLACEHOLDER);
    let row_h = ((inner.height() - 26.0) / s.rows.len() as f32).min(26.0);
    for (i, (label, value)) in s.rows.iter().enumerate() {
        let y = inner.top() + 26.0 + row_h * (i as f32 + 0.5);
        let l = kit::text(ui, *label, font(12.5, FontFamily::Proportional), pal.text2);
        kit::paint_text(ui, &l, inner.left(), y);
        let v = kit::text_truncated(ui, value, font(13.0, mono_medium()), pal.text, inner.width() - l.size().x - 10.0);
        kit::paint_text(ui, &v, inner.right() - v.size().x, y);
    }
}

/// Iteration scrubber: drag or click to pick an iteration. The thumb follows the pointer 1:1 while dragging.
fn scrubber(ui: &mut egui::Ui, pal: &Palette, id: Id, k: usize, last: usize) -> Option<usize> {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::click_and_drag());
    let response = response.on_hover_text("Scrub through the iterations");
    let response_id = response.id;
    let _ = id;
    response.widget_info(|| egui::WidgetInfo::slider(ui.is_enabled(), k as f64, "Iteration"));
    let track = Rect::from_min_max(pos2(rect.left() + 9.0, rect.center().y - 2.0), pos2(rect.right() - 9.0, rect.center().y + 2.0));
    let x_of = |i: usize| track.left() + track.width() * i as f32 / last.max(1) as f32;
    let pointer = response.interact_pointer_pos();
    let picked = pointer.map(|p| (((p.x - track.left()) / track.width()) * last as f32).round().clamp(0.0, last as f32) as usize);
    let thumb_x = match (response.dragged(), pointer) {
        (true, Some(p)) => p.x.clamp(track.left(), track.right()),
        _ => x_of(k),
    };
    let painter = ui.painter();
    painter.rect_filled(track, 2, pal.border);
    painter.rect_filled(Rect::from_min_max(track.min, pos2(thumb_x, track.bottom())), 2, pal.mint);
    if last <= 40 {
        for i in 0..=last {
            let x = x_of(i);
            if x > thumb_x + 6.0 {
                painter.circle_filled(pos2(x, track.center().y), 1.5, pal.border_strong);
            }
        }
    }
    let thumb = pos2(thumb_x, track.center().y);
    painter.circle_filled(thumb + vec2(0.0, 1.0), 9.5, Color32::from_black_alpha(25));
    painter.circle_filled(thumb, 9.0, pal.card);
    painter.circle_stroke(thumb, 8.0, Stroke::new(2.0, pal.mint));
    let _ = response_id;
    picked.filter(|&i| i != k)
}

/// Log-scale bars of the stopping measure per iteration, with the tolerance line.
/// With `interaction`, hovering shows values and clicking a bar returns its iteration k.
pub fn width_bars(
    ui: &mut egui::Ui,
    pal: &Palette,
    rect: Rect,
    values: &[(usize, f64)],
    tol: f64,
    selected: Option<usize>,
    interaction: Option<(Id, &str)>,
) -> Option<usize> {
    let logs: Vec<(usize, f64)> = values.iter().filter(|(_, v)| *v > 0.0 && v.is_finite()).map(|&(k, v)| (k, v.log10())).collect();
    let (Some(first), Some(last)) = (logs.first(), logs.last()) else { return None };
    let tol_log = tol.log10();
    let hi = logs.iter().map(|p| p.1).fold(tol_log, f64::max).ceil();
    let lo = logs.iter().map(|p| p.1).fold(tol_log, f64::min) - 0.35;
    let (left, top, bottom) = (rect.left() + 44.0, rect.top() + 8.0, rect.bottom() - 22.0);
    let y = |l: f64| bottom - ((l - lo) / (hi - lo)) as f32 * (bottom - top);
    let painter = ui.painter_at(rect);

    let span = (hi - lo.ceil()).max(1.0);
    let step = (span / 6.0).ceil().max(1.0) as i64;
    let mut p = hi as i64;
    while p as f64 >= lo {
        let py = y(p as f64);
        painter.line_segment([pos2(left, py), pos2(rect.right(), py)], Stroke::new(1.0, pal.grid));
        let label = if p == 0 { "1".to_string() } else if p == 1 { "10".to_string() } else { format!("10{}", kit::superscript(p)) };
        let g = kit::text(ui, label, font(11.0, FontFamily::Monospace), pal.text3);
        painter.galley(pos2(left - 8.0 - g.size().x, py - g.size().y / 2.0), g, Color32::PLACEHOLDER);
        p -= step;
    }

    let (k_first, k_last) = (first.0, last.0);
    let slots = (k_last - k_first + 1) as f32;
    let slot = (rect.right() - left - 8.0) / slots;
    let bar_w = (slot * 0.62).clamp(1.0, 34.0);
    let stop = values.iter().find(|(_, v)| *v < tol).map(|p| p.0);
    let slot_x = |k: usize| left + 8.0 + (k - k_first) as f32 * slot;
    let plot_area = Rect::from_min_max(pos2(left, rect.top()), rect.max);
    let response = interaction.map(|(id, _)| ui.interact(plot_area, id, Sense::click()));
    let hovered = response.as_ref().and_then(|r| r.hover_pos()).map(|p| {
        let i = ((p.x - left - 8.0) / slot).floor().clamp(0.0, slots - 1.0) as usize;
        k_first + i
    });
    let label_every = (24.0 / slot).ceil().max(1.0) as usize;
    for &(k, l) in &logs {
        let x0 = slot_x(k) + (slot - bar_w) / 2.0;
        let bar = Rect::from_min_max(pos2(x0, y(l)), pos2(x0 + bar_w, bottom));
        let color = if Some(k) == selected {
            pal.text
        } else if Some(k) == stop {
            pal.mint
        } else if Some(k) == hovered {
            pal.text3
        } else {
            pal.border_strong
        };
        let r = (bar_w / 2.0).min(6.0) as u8;
        painter.rect_filled(bar, CornerRadius { nw: r, ne: r, sw: 2, se: 2 }, color);
        if (k - k_first) % label_every == 0 || Some(k) == selected || Some(k) == stop {
            let ink = if Some(k) == selected { pal.text } else if Some(k) == stop { pal.mint_text } else { pal.text3 };
            let g = kit::text(ui, k.to_string(), font(11.0, FontFamily::Monospace), ink);
            painter.galley(pos2(x0 + bar_w / 2.0 - g.size().x / 2.0, bottom + 6.0), g, Color32::PLACEHOLDER);
        }
    }

    let ty = y(tol_log);
    painter.extend(Shape::dashed_line(&[pos2(left, ty), pos2(rect.right(), ty)], Stroke::new(1.5, pal.orange), 6.0, 4.0));
    let eps = kit::text(ui, format!("ε = {}", minus(&expr::format_number(tol))), font(12.0, medium()), pal.orange_text);
    painter.galley(pos2(left + 6.0, ty - eps.size().y - 3.0), eps, Color32::PLACEHOLDER);

    // Value pills over the selected bar and the stopping bar.
    let pill = |k: usize, text: String, fill: Color32, ink: Color32| {
        let Some(&(_, l)) = logs.iter().find(|p| p.0 == k) else { return };
        let g = kit::text(ui, text, font(11.0, mono_medium()), ink);
        let size = g.size() + vec2(14.0, 8.0);
        let cx = slot_x(k) + slot / 2.0;
        let x = (cx - size.x / 2.0).clamp(left, rect.right() - size.x);
        let r = Rect::from_min_size(pos2(x, (y(l) - size.y - 6.0).max(rect.top())), size);
        painter.rect_filled(r, 6, fill);
        painter.galley(r.center() - g.size() / 2.0, g, Color32::PLACEHOLDER);
    };
    let value_of = |k: usize| values.iter().find(|p| p.0 == k).map(|p| p.1);
    if let (Some(k), true) = (stop, stop != selected) {
        if let Some(v) = value_of(k) {
            pill(k, format!("{} < ε", minus(&compact(v))), pal.mint_soft, pal.mint_text);
        }
    }
    if let Some(k) = selected {
        if let Some(v) = value_of(k) {
            let suffix = if Some(k) == stop { " < ε" } else { "" };
            pill(k, format!("{}{suffix}", minus(&compact(v))), pal.primary, pal.on_primary);
        }
    }

    let (response, (_, name)) = (response?, interaction?);
    let clicked = response.clicked().then_some(hovered).flatten();
    if let Some(k) = hovered {
        if let Some(v) = value_of(k) {
            response.on_hover_text_at_pointer(format!("k = {k}\n{name} = {}", minus(&fmt_num(v, 6))));
        }
    }
    clicked.filter(|k| value_of(*k).is_some())
}

fn measure_name(rule: StopRule, mode: Mode) -> &'static str {
    match (rule, mode) {
        (StopRule::FullWidth, _) => "Width b − a",
        (StopRule::HalfWidth, _) => "Error bound (b − a) / 2",
        (StopRule::Residual, Mode::Root) => "|f(c)|",
        (StopRule::Residual, Mode::Optimize) => "|f′(x)|",
        (StopRule::Relative, _) => "Relative error",
    }
}

fn table_headers(report: &Report, mode: Mode) -> Vec<(&'static str, &'static str)> {
    let rule = match report {
        Report::Root(r) => r.settings.rule,
        Report::Opt(r) => r.settings.rule,
    };
    let err = match (rule, mode) {
        (StopRule::FullWidth, _) => ("Width b − a", "Full width of the current interval"),
        (StopRule::HalfWidth, _) => ("Error (b − a)/2", "Half the interval: the most the midpoint can be off by"),
        (StopRule::Residual, Mode::Root) => ("Error |f(c)|", "Absolute function value at the midpoint"),
        (StopRule::Residual, Mode::Optimize) => ("Error |f′(x)|", "Absolute slope at the midpoint"),
        (StopRule::Relative, _) => ("Rel. error", "|c_k − c_(k−1)| / |c_k|"),
    };
    match report {
        Report::Root(_) => vec![
            ("k", "Iteration number"),
            ("a", "Left endpoint of the interval"),
            ("b", "Right endpoint of the interval"),
            ("c = (a + b)/2", "Midpoint"),
            ("f(a)", "Function value at a (rose = negative, blue = positive)"),
            ("f(b)", "Function value at b"),
            ("f(c)", "Function value at the midpoint"),
            ("Update", "Which endpoint is replaced by the midpoint"),
            err,
        ],
        Report::Opt(_) => vec![
            ("k", "Iteration number"),
            ("a", "Left endpoint of the interval"),
            ("b", "Right endpoint of the interval"),
            ("x = (a + b)/2", "Midpoint"),
            ("f(x)", "Function value at the midpoint"),
            ("f′(x)", "Derivative at the midpoint (rose = negative, blue = positive)"),
            ("Update", "Which endpoint is replaced by the midpoint"),
            err,
        ],
    }
}

/// Sample `g` across the visible x-range, splitting the curve at undefined points and at
/// jumps across the window (vertical asymptotes) so no false vertical lines are drawn.
fn curve_segments(g: &Expr, x0: f64, x1: f64, y0: f64, y1: f64, n: usize) -> Vec<Vec<[f64; 2]>> {
    let h = (y1 - y0).abs().max(1e-12);
    let (lo, hi) = (y0 - 2.0 * h, y1 + 2.0 * h);
    let (clamp_lo, clamp_hi) = (y0 - 50.0 * h, y1 + 50.0 * h);
    let mut segments = Vec::new();
    let mut current: Vec<[f64; 2]> = Vec::new();
    let mut prev: Option<f64> = None;
    for i in 0..=n {
        let x = x0 + (x1 - x0) * i as f64 / n as f64;
        let y = g.eval(x);
        if !y.is_finite() {
            if current.len() > 1 {
                segments.push(std::mem::take(&mut current));
            }
            current.clear();
            prev = None;
            continue;
        }
        if let Some(py) = prev {
            if (py > hi && y < lo) || (py < lo && y > hi) {
                if current.len() > 1 {
                    segments.push(std::mem::take(&mut current));
                }
                current.clear();
            }
        }
        current.push([x, y.clamp(clamp_lo, clamp_hi)]);
        prev = Some(y);
    }
    if current.len() > 1 {
        segments.push(current);
    }
    segments
}

#[cfg(test)]
mod tests {
    use super::compact;
    use crate::kit::{subscript, superscript};

    #[test]
    fn chart_labels() {
        assert_eq!(compact(0.125), "0.125");
        assert_eq!(compact(6.1035e-5), "6.10e-5");
        assert_eq!(superscript(-4), "⁻⁴");
        assert_eq!(subscript(13), "₁₃");
    }
}
