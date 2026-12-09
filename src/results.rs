//! The plot, solution panel, iteration controls and table.

use eframe::egui::{self, Align, Align2, Color32, Frame, Layout, Margin, RichText, Stroke};
use egui_extras::{Column, TableBuilder};
use egui_plot::{
    Axis, AxisHints, HLine, HoverPosition, Line, LineStyle, MarkerShape, Plot, PlotPoint,
    PlotPoints, Points, Span, Text, VLine,
};

use crate::app::{Mode, PlotView, Report, ResultsView, Workspace, rule_label};
use crate::bisection::{Goal, Move, OptStep, Outcome, RootStep, StopRule, predicted_iterations};
use crate::expr::Expr;
use crate::icons::Icon;
use crate::theme::{self, Palette, bold_family, display_family};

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

fn sign_color(pal: &Palette, v: f64) -> Color32 {
    if v < 0.0 {
        pal.negative
    } else if v > 0.0 {
        pal.positive
    } else {
        pal.muted
    }
}

impl Workspace {
    pub fn show(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        let tag = self.mode as u8;
        let edited = egui::Panel::top(egui::Id::new(("problem", tag)))
            .resizable(false)
            .frame(Frame::new().fill(pal.inset).inner_margin(Margin::symmetric(20, 10)))
            .show(ui, |ui| self.input_bar(ui, pal))
            .inner;
        if edited || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            self.recompute();
        }
        self.handle_keys_and_playback(ui);

        if self.results_view == ResultsView::Iterations {
            egui::CentralPanel::default()
                .frame(Frame::new().fill(pal.card).inner_margin(Margin::symmetric(20, 8)))
                .show(ui, |ui| self.table_ui(ui, pal));
            return;
        }
        egui::Panel::right(egui::Id::new(("solution", tag)))
            .exact_size(if ui.available_width() >= 1280.0 { 322.0 } else { 274.0 })
            .resizable(false)
            .show_separator_line(true)
            .frame(Frame::new().fill(pal.canvas).inner_margin(Margin::symmetric(20, 15)))
            .show(ui, |ui| {
                ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
                egui::ScrollArea::vertical()
                    .id_salt("solution_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.summary_ui(ui, pal));
            });

        if self.results_view == ResultsView::Docked {
            let height = (ui.available_height() * 0.28).clamp(148.0, 255.0);
            egui::Panel::bottom(egui::Id::new(("iterations", tag)))
                .exact_size(height)
                .resizable(false)
                .show_separator_line(true)
                .frame(Frame::new().fill(pal.inset).inner_margin(Margin::symmetric(20, 5)))
                .show(ui, |ui| self.table_ui(ui, pal));
        }
        egui::CentralPanel::default()
            .frame(Frame::new().fill(pal.card).inner_margin(Margin::symmetric(20, 8)))
            .show(ui, |ui| self.graph_panel(ui, pal));
    }

    fn graph_panel(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        let tag = self.mode as u8;
        ui.horizontal(|ui| {
            ui.label(RichText::new("Plot").family(display_family()).size(24.0));
            ui.add_space(12.0);
            let before = self.plot_view;
            for (view, label) in [(PlotView::Function, "Function"), (PlotView::Convergence, "Convergence")] {
                if theme::tab(ui, pal, label, self.plot_view == view, None).clicked() {
                    self.plot_view = view;
                }
            }
            self.reset_plot |= self.plot_view != before;
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let show_table = self.results_view == ResultsView::Graph;
                let label = if show_table { "Show iteration table" } else { "Hide iteration table" };
                if Icon::Table.button(ui, label, true).clicked() {
                    self.results_view = if show_table { ResultsView::Docked } else { ResultsView::Graph };
                    ui.ctx().request_repaint();
                }
                if Icon::Fit.button(ui, "Fit graph to interval", true).clicked() {
                    self.reset_plot = true;
                }
                let settings = Icon::Sliders.button(ui, "Plot and playback settings", true);
                egui::Popup::menu(&settings)
                    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                    .show(|ui| self.plot_settings(ui));
            });
        });
        ui.separator();
        if self.step_count() > 0 {
            egui::Panel::bottom(egui::Id::new(("iteration_controls", tag)))
                .resizable(false)
                .show_separator_line(false)
                .frame(Frame::new().inner_margin(Margin { top: 4, ..Margin::ZERO }))
                .show(ui, |ui| self.stepper_ui(ui, pal));
        }
        egui::CentralPanel::no_frame().show(ui, |ui| self.plot_ui(ui, pal));
    }

    fn plot_settings(&mut self, ui: &mut egui::Ui) {
        if self.plot_view == PlotView::Function {
            ui.checkbox(&mut self.show_trail, "Earlier midpoints");
            if self.mode == Mode::Optimize {
                ui.checkbox(&mut self.show_tangent, "Tangent (slope f')");
                ui.checkbox(&mut self.show_deriv_curve, "Plot f'(x)");
            }
            ui.separator();
        }
        ui.label("Playback speed");
        ui.add(egui::Slider::new(&mut self.speed, 0.5..=10.0).logarithmic(true).suffix(" steps/s"));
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

    fn handle_keys_and_playback(&mut self, ui: &mut egui::Ui) {
        let n = self.step_count();
        if n == 0 {
            self.playing = false;
            return;
        }
        if !ui.ctx().egui_wants_keyboard_input() {
            let (left, right, home, end) = ui.input(|i| {
                (
                    i.key_pressed(egui::Key::ArrowLeft),
                    i.key_pressed(egui::Key::ArrowRight),
                    i.key_pressed(egui::Key::Home),
                    i.key_pressed(egui::Key::End),
                )
            });
            if left {
                self.playing = false;
                self.select(self.selected.saturating_sub(1));
            }
            if right {
                self.playing = false;
                self.select(self.selected + 1);
            }
            if home {
                self.select(1);
            }
            if end {
                self.select(n);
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
            ui.ctx().request_repaint();
        }
    }

    // -----------------------------------------------------------------------
    // Summary
    // -----------------------------------------------------------------------

    fn summary_ui(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        ui.label(RichText::new("Solution").family(display_family()).size(24.0));
        if self.pending_inputs {
            banner(ui, pal.warn_bg, pal.warn, "Inputs changed", "Run the solver to update the result.");
        }
        let mut chosen_bracket = None;
        match &self.outcome {
            None => {
                let mut problems = Vec::new();
                if let Err(e) = &self.func {
                    problems.push(format!("f(x): {e}"));
                }
                if let Some(Err(e)) = &self.deriv {
                    if self.func.is_ok() {
                        problems.push(format!("f'(x): {e}"));
                    }
                }
                for (name, value) in [("a", &self.a_val), ("b", &self.b_val), ("Tolerance", &self.tol_val)] {
                    if let Err(e) = value {
                        problems.push(format!("{name}: {e}"));
                    }
                }
                banner(ui, pal.warn_bg, pal.warn, "Check your inputs", &problems.join("\n"));
            }
            Some(Err(msg)) => {
                banner(ui, pal.error_bg, pal.error, "Cannot start bisection", msg);
                if !self.suggestions.is_empty() {
                    ui.label(RichText::new("Suggested intervals").family(bold_family()));
                    ui.horizontal_wrapped(|ui| {
                        for &(l, r) in &self.suggestions {
                            let label = format!("Use [{}, {}]", crate::expr::format_number(l), crate::expr::format_number(r));
                            if ui.add(egui::Button::new(RichText::new(label).monospace().color(pal.accent))
                                .fill(pal.accent_soft)).clicked()
                            {
                                chosen_bracket = Some((l, r));
                            }
                        }
                    });
                }
            }
            Some(Ok(report)) => {
                self.solution_readout(ui, pal, report);
                let warnings = match report {
                    Report::Root(r) => &r.warnings,
                    Report::Opt(r) => &r.warnings,
                };
                for warning in warnings {
                    banner(ui, pal.warn_bg, pal.warn, "Solver note", warning);
                }
                if let Some(text) = self.explain_selected() {
                    ui.add_space(5.0);
                    ui.separator();
                    let k = self.selected.saturating_sub(1);
                    ui.label(RichText::new(format!("Iteration {k}")).family(display_family()).size(20.0));
                    ui.add(egui::Label::new(RichText::new(text).size(14.0)).wrap());
                }
            }
        }
        if let Some((l, r)) = chosen_bracket {
            self.set_interval(l, r);
            ui.ctx().request_repaint();
        }
        self.endpoint_check_ui(ui, pal);
    }

    fn solution_readout(&self, ui: &mut egui::Ui, pal: &Palette, report: &Report) {
        let d = self.decimals;
        let (settings, outcome, n, error) = match report {
            Report::Root(r) => (r.settings, r.outcome, r.steps.len(), r.steps.last().and_then(|s| s.error)),
            Report::Opt(r) => (r.settings, r.outcome, r.steps.len(), r.steps.last().and_then(|s| s.error)),
        };
        let width = settings.b - settings.a;
        let (measure, formula) = match settings.rule {
            StopRule::FullWidth => (width, Some("log2((b-a)/ε)")),
            StopRule::HalfWidth => (width / 2.0, Some("log2((b-a)/(2ε))")),
            _ => (width, None),
        };
        let predicted = predicted_iterations(measure, settings.tol);
        let (status, status_color) = match outcome {
            Outcome::Converged => ("Converged", pal.ok),
            Outcome::ExactHit => ("Exact answer", pal.ok),
            Outcome::EndpointA => ("Answer at left endpoint", pal.ok),
            Outcome::EndpointB => ("Answer at right endpoint", pal.ok),
            Outcome::MaxIterations => ("Iteration limit reached", pal.warn),
            Outcome::PrecisionLimit => ("Machine precision reached", pal.warn),
        };
        let (title, answer, evaluation, value, slope) = match report {
            Report::Root(r) => ("Approximate root  c", r.root, "f(c)", r.f_root, None),
            Report::Opt(r) => match r.goal {
                Goal::Minimize => ("Minimizer  x*", r.x_star, "Minimum f(x*)", r.f_star, Some(r.d_star)),
                Goal::Maximize => ("Maximizer  x*", r.x_star, "Maximum f(x*)", r.f_star, Some(r.d_star)),
            },
        };
        ui.add_space(5.0);
        ui.label(RichText::new(title).color(pal.muted));
        let value_text = fmt_num(answer, d);
        let answer_size = (ui.available_width() / (value_text.len() as f32 * 0.62)).clamp(16.0, 38.0);
        ui.label(RichText::new(value_text).monospace().size(answer_size).color(pal.accent));
        ui.label(RichText::new(status).small().color(status_color));
        ui.add_space(4.0);
        ui.separator();
        result_line(ui, pal, evaluation, &fmt_num(value, d));
        if let Some(slope) = slope {
            result_line(ui, pal, "f'(x*)", &fmt_num(slope, d));
        }
        result_line(ui, pal, "Iterations", &n.saturating_sub(1).to_string());
        if let Some(formula) = formula {
            result_line(ui, pal, "Predicted", &predicted.to_string())
                .on_hover_text(format!("k > {formula} = {:.2}", measure.log2() - settings.tol.log2()));
        } else {
            result_line(ui, pal, "Width-based prediction", &predicted.to_string());
        }
        let final_measure = error.map_or("–".to_owned(), |e| fmt_num(e, d.min(8)));
        let rule = rule_label(settings.rule, self.mode);
        result_line(ui, pal, "Final measure", &final_measure)
            .on_hover_text(format!("{rule}\nTolerance ε = {}", fmt_num(settings.tol, d.min(8))));
    }

    fn stepper_ui(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        let n = self.step_count();
        let last = n.saturating_sub(1);
        let before = (self.selected, self.playing);
        ui.separator();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let enabled = n > 1;
            let mut k = self.selected.saturating_sub(1);
            let (symbol, label) = if self.playing { (Icon::Pause, "Pause playback") } else { (Icon::Play, "Play iterations") };
            if symbol.button(ui, label, enabled).clicked() {
                self.playing = !self.playing;
                self.play_timer = 0.0;
                if self.playing && self.selected >= n {
                    self.select(1);
                }
            }
            for (icon, target, tip) in [
                (Icon::First, 1, "First iteration (Home)"),
                (Icon::Previous, self.selected.saturating_sub(1), "Previous iteration (Left arrow)"),
                (Icon::Next, self.selected + 1, "Next iteration (Right arrow)"),
                (Icon::Last, n, "Last iteration (End)"),
            ] {
                if icon.button(ui, tip, enabled).clicked() {
                    self.playing = false;
                    self.select(target);
                }
            }
            ui.add_space(12.0);
            let status = ui.label(RichText::new(format!("Iteration {k} / {last}")).monospace().color(pal.muted));
            ui.add_space(10.0);
            ui.spacing_mut().slider_width = ui.available_width().clamp(80.0, 280.0);
            if ui.add_enabled(enabled, egui::Slider::new(&mut k, 0..=last).integer().show_value(false))
                .labelled_by(status.id)
                .on_hover_text("Scrub through iterations")
                .changed()
            {
                self.playing = false;
                self.select(k + 1);
            }
        });
        if (self.selected, self.playing) != before {
            ui.ctx().request_repaint();
        }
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
                Some(e) if e < tol => format!(" Stopping measure {} < ε: stop.", fmt_num(e, d)),
                Some(e) if last => format!(" Stopping measure {} (ε not reached).", fmt_num(e, d)),
                Some(e) => format!(" Stopping measure {} >= ε: continue.", fmt_num(e, d)),
            }
        };
        match report {
            Report::Root(r) => {
                let s: &RootStep = r.steps.get(k.checked_sub(1)?)?;
                let last = k == r.steps.len();
                let head = format!(
                    "a = {}, b = {}, so c = (a + b)/2 = {}. ",
                    fmt_num(s.a, d),
                    fmt_num(s.b, d),
                    fmt_num(s.c, d)
                );
                let sign = |v: f64| if v < 0.0 { "negative" } else { "positive" };
                let body = match s.action {
                    Move::Exact => "f(c) = 0 exactly, so c is the root.".to_string(),
                    Move::ReplaceB => format!(
                        "f(a) = {} is {} and f(c) = {} is {}: the sign changes in [a, c], so b becomes c.",
                        fmt_num(s.fa, d),
                        sign(s.fa),
                        fmt_num(s.fc, d),
                        sign(s.fc)
                    ),
                    Move::ReplaceA => format!(
                        "f(a) = {} and f(c) = {} are both {}: the sign changes in [c, b], so a becomes c.",
                        fmt_num(s.fa, d),
                        fmt_num(s.fc, d),
                        sign(s.fc)
                    ),
                };
                let tail = if s.action == Move::Exact { String::new() } else { stop_text(s.error, last) };
                Some(head + &body + &tail)
            }
            Report::Opt(r) => {
                let s: &OptStep = r.steps.get(k.checked_sub(1)?)?;
                let last = k == r.steps.len();
                let head = format!(
                    "a = {}, b = {}, so x = (a + b)/2 = {}. ",
                    fmt_num(s.a, d),
                    fmt_num(s.b, d),
                    fmt_num(s.x, d)
                );
                let optimum = if r.goal == Goal::Minimize { "minimizer" } else { "maximizer" };
                let body = match s.action {
                    Move::Exact => format!("f'(x) = 0 exactly, so x is the {optimum}."),
                    _ => {
                        let trend = if s.dx > 0.0 { "increasing" } else { "decreasing" };
                        let side = if s.action == Move::ReplaceB { "left: b becomes x" } else { "right: a becomes x" };
                        format!(
                            "f'(x) = {} {} 0, so f is {trend} at x and the {optimum} lies to the {side}.",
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

    // -----------------------------------------------------------------------
    // Graph
    // -----------------------------------------------------------------------

    fn plot_ui(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        match self.plot_view {
            PlotView::Function => self.function_plot(ui, pal),
            PlotView::Convergence => self.convergence_plot(ui, pal),
        }
    }

    fn function_plot(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        let Ok(f) = self.func.clone() else {
            ui.centered_and_justified(|ui| {
                ui.label(RichText::new("Enter a valid function to see its graph.").color(pal.muted));
            });
            return;
        };
        let df = match &self.deriv {
            Some(Ok(d)) => Some(d.clone()),
            _ => None,
        };
        let report = self.outcome.as_ref().and_then(|o| o.as_ref().ok());
        let selected = self.selected;
        let mode = self.mode;
        let show_trail = self.show_trail;
        let show_tangent = self.show_tangent;
        let show_deriv = self.show_deriv_curve && mode == Mode::Optimize && df.is_some();
        let (a0, b0) = match (&self.a_val, &self.b_val) {
            (Ok(a), Ok(b)) if a < b => (Some(*a), Some(*b)),
            _ => (None, None),
        };
        let step = report.and_then(|r| match r {
            Report::Root(r) => r.steps.get(selected.wrapping_sub(1)).map(|s| (s.a, s.b, s.c)),
            Report::Opt(r) => r.steps.get(selected.wrapping_sub(1)).map(|s| (s.a, s.b, s.x)),
        });
        let show_answer = report.is_some_and(|r| selected >= r.len());

        // Keep the key outside the axes so it cannot cover the function or the selected step.
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            plot_key(ui, pal.curve, KeyMark::Line, "f(x)");
            if show_deriv {
                plot_key(ui, pal.derivative, KeyMark::Dash, "f'(x)");
            }
            if a0.is_some() {
                plot_key(ui, pal.muted, KeyMark::Dash, "Initial endpoints");
            }
            if step.is_some() {
                plot_key(ui, pal.bracket_edge, KeyMark::Band, "Current interval");
                plot_key(ui, pal.midpoint, KeyMark::Dot, "Midpoint");
                let sign_label = if mode == Mode::Root { ["f < 0", "f > 0"] } else { ["f' < 0", "f' > 0"] };
                plot_key(ui, pal.negative, KeyMark::Dot, sign_label[0]);
                plot_key(ui, pal.positive, KeyMark::Dot, sign_label[1]);
            }
            if show_answer {
                plot_key(ui, pal.answer, KeyMark::Diamond, "Answer");
            }
        });

        ui.add_space(3.0);
        let decimals = self.decimals.min(8);
        let mut plot = Plot::new(("function_plot", self.mode as u8))
            .grid_color(pal.muted.gamma_multiply(0.56))
            .grid_spacing(egui::Rangef::new(13.0, 200.0))
            .x_axis_label("x")
            .custom_y_axes(vec![AxisHints::new(Axis::Y)
                .label(if show_deriv { "f(x), f'(x)" } else { "f(x)" })
                .label_spacing(egui::Rangef::new(14.0, 19.0))
                .tick_label_font(egui::FontId::proportional(12.0))])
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

        plot.show(ui, |pui| {
            let bounds = pui.plot_bounds();
            let (x_lo, x_hi) = (bounds.min()[0], bounds.max()[0]);
            let (y_lo, y_hi) = (bounds.min()[1], bounds.max()[1]);
            let width = (x_hi - x_lo).max(1e-12);
            let height = (y_hi - y_lo).max(1e-12);

            // Reference lines.
            if mode == Mode::Root || show_deriv {
                pui.hline(HLine::new("", 0.0).color(pal.muted.gamma_multiply(0.6)).width(1.2));
            }
            if let (Some(a), Some(b)) = (a0, b0) {
                for x in [a, b] {
                    pui.vline(
                        VLine::new("initial a, b", x)
                            .color(pal.muted)
                            .style(LineStyle::dashed_dense())
                            .width(1.2),
                    );
                }
            }

            // Current bracket (drawn first so it stays behind the curve).
            if let Some((a, b, _)) = step {
                pui.span(
                    Span::new("", a..=b)
                        .fill(pal.bracket_fill)
                        .border(Stroke::new(1.5, pal.bracket_edge)),
                );
            }

            // f(x), and f'(x) on request.
            for seg in curve_segments(&f, x_lo, x_hi, y_lo, y_hi, 1200) {
                pui.line(Line::new("f(x)", PlotPoints::new(seg)).color(pal.curve).width(2.6));
            }
            if mode == Mode::Optimize && show_deriv {
                if let Some(df) = &df {
                    for seg in curve_segments(df, x_lo, x_hi, y_lo, y_hi, 1200) {
                        pui.line(
                            Line::new("f'(x)", PlotPoints::new(seg))
                                .color(pal.derivative)
                                .style(LineStyle::dashed_loose())
                                .width(2.0),
                        );
                    }
                }
            }

            let Some(report) = report else { return };
            // Midpoints of earlier iterations.
            if show_trail && selected > 1 {
                let pts: Vec<[f64; 2]> = match report {
                    Report::Root(r) => r.steps[..selected - 1].iter().map(|s| [s.c, s.fc]).collect(),
                    Report::Opt(r) => r.steps[..selected - 1].iter().map(|s| [s.x, s.fx]).collect(),
                };
                pui.points(
                    Points::new("earlier midpoints", pts)
                        .color(pal.midpoint.gamma_multiply(0.45))
                        .radius(3.5)
                        .filled(true),
                );
            }

            // Endpoints of the current interval, colored by sign.
            if let Some((a, b, mid)) = step {
                let show_step_labels = !show_answer && b - a > width * 0.04;
                let (va, vb, sign_name) = match report {
                    Report::Root(r) => {
                        let s = r.steps[selected - 1];
                        ((s.fa, s.fa), (s.fb, s.fb), ["f < 0", "f > 0"])
                    }
                    Report::Opt(_) => {
                        let d = df.as_ref();
                        let slope = |x: f64| d.map_or(f64::NAN, |d| d.eval(x));
                        ((f.eval(a), slope(a)), (f.eval(b), slope(b)), ["f' < 0", "f' > 0"])
                    }
                };
                for (x, (y, s)) in [(a, va), (b, vb)] {
                    if s.is_nan() {
                        continue;
                    }
                    let (name, color) = if s < 0.0 { (sign_name[0], pal.negative) } else { (sign_name[1], pal.positive) };
                    pui.points(Points::new(name, vec![[x, y]]).color(color).radius(6.0).filled(true));
                }
                if show_step_labels {
                    for (x, y, text) in [(a, va.0, "a"), (b, vb.0, "b")] {
                        pui.text(
                            Text::new("", PlotPoint::new(x, y), RichText::new(text).size(15.0).strong())
                                .color(pal.bracket_edge)
                                .anchor(Align2::RIGHT_BOTTOM),
                        );
                    }
                }

                // Midpoint.
                let (mid_name, mid_y, mid_label) = match report {
                    Report::Root(r) => ("midpoint c", r.steps[selected - 1].fc, "c"),
                    Report::Opt(r) => ("midpoint x", r.steps[selected - 1].fx, "x"),
                };
                pui.vline(
                    VLine::new(mid_name, mid)
                        .color(pal.midpoint)
                        .style(LineStyle::dotted_dense())
                        .width(1.5),
                );
                pui.points(
                    Points::new(mid_name, vec![[mid, mid_y]])
                        .color(pal.midpoint)
                        .radius(7.0)
                        .filled(true),
                );
                if show_step_labels {
                    pui.text(
                        Text::new("", PlotPoint::new(mid, mid_y), RichText::new(mid_label).size(15.0).strong())
                            .color(pal.midpoint)
                            .anchor(Align2::LEFT_TOP),
                    );
                }

                // Tangent line showing the sign of f'(x).
                if let Report::Opt(r) = report {
                    if show_tangent {
                        let s = r.steps[selected - 1];
                        let slope = s.dx;
                        let mut half = width * 0.08;
                        if slope != 0.0 {
                            half = half.min(height * 0.18 / slope.abs());
                        }
                        let pts = vec![[s.x - half, s.fx - slope * half], [s.x + half, s.fx + slope * half]];
                        pui.line(
                            Line::new("tangent at x", PlotPoints::new(pts))
                                .color(pal.midpoint)
                                .width(2.2)
                                .style(LineStyle::dashed_dense()),
                        );
                    }
                }
            }

            // The answer, once the last iteration is shown (or when no iterations were needed).
            if show_answer {
                let (x, y, label, name) = match report {
                    Report::Root(r) => (r.root, r.f_root, "root", "approximate root"),
                    Report::Opt(r) => (
                        r.x_star,
                        r.f_star,
                        "x*",
                        if r.goal == Goal::Minimize { "approximate minimizer" } else { "approximate maximizer" },
                    ),
                };
                pui.points(
                    Points::new(name, vec![[x, y]])
                        .shape(MarkerShape::Diamond)
                        .color(pal.answer)
                        .radius(9.0)
                        .filled(true),
                );
                let (label_y, vertical_anchor) = if y < y_hi - 0.25 * height {
                    (y + 0.10 * height, Align::Max)
                } else {
                    (y - 0.10 * height, Align::Min)
                };
                let horizontal_anchor = if x < x_hi - 0.3 * width { Align::Min } else { Align::Max };
                pui.text(
                    Text::new(
                        "",
                        PlotPoint::new(x, label_y),
                        RichText::new(format!("{label} ≈ {}", fmt_num(x, decimals)))
                            .size(15.0)
                            .color(pal.ink)
                            .family(bold_family()),
                    )
                    .anchor(Align2([horizontal_anchor, vertical_anchor])),
                );
            }
        });
    }

    fn convergence_plot(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        let Some(Ok(report)) = &self.outcome else {
            ui.centered_and_justified(|ui| {
                ui.label(RichText::new("Run the method to see how the error shrinks.").color(pal.muted));
            });
            return;
        };
        if report.len() == 0 {
            ui.centered_and_justified(|ui| {
                ui.label(RichText::new("No iterations were needed.").color(pal.muted));
            });
            return;
        }
        let log = |v: f64| if v > 0.0 && v.is_finite() { Some(v.log10()) } else { None };
        let rule = match report {
            Report::Root(r) => r.settings.rule,
            Report::Opt(r) => r.settings.rule,
        };
        let width_name = if rule == StopRule::FullWidth {
            "b - a  interval width"
        } else {
            "(b - a)/2  error bound"
        };
        let width_log = |width, half| {
            log(if rule == StopRule::FullWidth { width } else { half })
        };
        let (width, resid, rel, tol, resid_name): (Vec<[f64; 2]>, Vec<[f64; 2]>, Vec<[f64; 2]>, f64, &str) = match report {
            Report::Root(r) => (
                r.steps.iter().filter_map(|s| width_log(s.b - s.a, s.half_width).map(|y| [s.k as f64, y])).collect(),
                r.steps.iter().filter_map(|s| log(s.fc.abs()).map(|y| [s.k as f64, y])).collect(),
                relative_errors(r.steps.iter().map(|s| (s.k, s.c))),
                r.settings.tol,
                "|f(c)|",
            ),
            Report::Opt(r) => (
                r.steps.iter().filter_map(|s| width_log(s.b - s.a, s.half_width).map(|y| [s.k as f64, y])).collect(),
                r.steps.iter().filter_map(|s| log(s.dx.abs()).map(|y| [s.k as f64, y])).collect(),
                relative_errors(r.steps.iter().map(|s| (s.k, s.x))),
                r.settings.tol,
                "|f'(x)|",
            ),
        };
        let selected = self.selected.saturating_sub(1) as f64;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            plot_key(ui, pal.curve, KeyMark::Line, width_name);
            plot_key(ui, pal.midpoint, KeyMark::Line, resid_name);
            plot_key(ui, pal.answer, KeyMark::Dash, "Tolerance ε");
            if rule == StopRule::Relative {
                plot_key(ui, pal.derivative, KeyMark::Line, "Relative error");
            }
        });
        let pal = *pal;
        let mut plot = Plot::new(("convergence_plot", self.mode as u8))
            .grid_color(pal.muted.gamma_multiply(0.56))
            .x_axis_label("iteration k")
            .y_axis_label("value (log scale)")
            .y_axis_formatter(|mark, _| {
                if (mark.value - mark.value.round()).abs() < 1e-9 {
                    format!("1e{}", mark.value.round() as i64)
                } else {
                    String::new()
                }
            })
            .x_axis_formatter(|mark, _| {
                if (mark.value - mark.value.round()).abs() < 1e-9 && mark.value >= 0.0 {
                    format!("{}", mark.value.round() as i64)
                } else {
                    String::new()
                }
            })
            .label_formatter(|pos: &HoverPosition<'_>| match pos {
                HoverPosition::NearDataPoint { plot_name, position, .. } => Some(format!(
                    "{plot_name}\nk = {}\nvalue = {:.3e}",
                    position.x.round(),
                    10f64.powf(position.y)
                )),
                HoverPosition::Elsewhere { .. } => None,
            });
        if self.reset_plot {
            plot = plot.reset();
            self.reset_plot = false;
        }
        plot.show(ui, |pui| {
            pui.hline(
                HLine::new("tolerance ε", tol.log10())
                    .color(pal.answer)
                    .style(LineStyle::dashed_loose())
                    .width(1.6),
            );
            pui.vline(VLine::new("", selected).color(pal.muted.gamma_multiply(0.5)).width(1.0));
            pui.line(Line::new(width_name, PlotPoints::new(width.clone())).color(pal.curve).width(2.2));
            pui.points(Points::new(width_name, width).color(pal.curve).radius(3.5).filled(true));
            pui.line(Line::new(resid_name, PlotPoints::new(resid.clone())).color(pal.midpoint).width(1.8));
            pui.points(Points::new(resid_name, resid).color(pal.midpoint).radius(3.0).filled(true));
            if rule == StopRule::Relative {
                pui.line(Line::new("relative error", PlotPoints::new(rel.clone())).color(pal.derivative).width(1.8));
                pui.points(Points::new("relative error", rel).color(pal.derivative).radius(3.0).filled(true));
            }
        });
    }

    // -----------------------------------------------------------------------
    // Table
    // -----------------------------------------------------------------------

    fn table_ui(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        let now = ui.input(|i| i.time);
        let mut copy_clicked = false;
        let mut save_clicked = false;
        ui.horizontal(|ui| {
            ui.label(RichText::new("Iteration table").family(display_family()).size(21.0));
            if self.step_count() > 0 {
                ui.label(RichText::new(format!("{} rows", self.step_count())).small().color(pal.muted));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let expanded = self.results_view == ResultsView::Iterations;
                let (icon, label) = if expanded { (Icon::Restore, "Return table to workspace") } else { (Icon::Expand, "Expand iteration table") };
                if icon.button(ui, label, true).clicked() {
                    self.playing = false;
                    self.results_view = if expanded { ResultsView::Docked } else { ResultsView::Iterations };
                    ui.ctx().request_repaint();
                }
                let has_rows = self.step_count() > 0;
                save_clicked = Icon::Download.labeled(ui, "Save CSV", has_rows).clicked();
                copy_clicked = Icon::Copy.labeled(ui, "Copy for Excel", has_rows).clicked();
                if let Some((msg, t)) = &self.toast {
                    if now - t < 4.0 {
                        ui.add(egui::Label::new(RichText::new(msg).color(pal.ok)).truncate())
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
        ui.separator();

        let Some(Ok(report)) = &self.outcome else {
            ui.label(RichText::new("The iterations will appear here.").color(pal.muted));
            return;
        };
        if report.len() == 0 {
            let msg = match report {
                Report::Root(r) => format!(
                    "No iterations needed: f({}) = 0 at an endpoint.",
                    fmt_num(r.root, self.decimals)
                ),
                Report::Opt(r) => format!(
                    "No iterations needed: f'({}) = 0 at an endpoint.",
                    fmt_num(r.x_star, self.decimals)
                ),
            };
            ui.label(RichText::new(msg).color(pal.muted));
            return;
        }

        egui::ScrollArea::horizontal()
            .id_salt(("table_columns", self.mode as u8))
            .auto_shrink([false, true])
            .show(ui, |ui| self.table_rows(ui, pal));
    }

    fn table_rows(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        let Some(Ok(report)) = &self.outcome else { return };
        let d = self.decimals;
        let headers = table_headers(report, self.mode);
        let n = report.len();
        let selected = self.selected;
        let mut clicked: Option<usize> = None;
        ui.spacing_mut().item_spacing.x = 6.0;
        let numeric_columns = headers.len() - 3;
        let gap = ui.spacing().item_spacing.x * (headers.len() - 1) as f32;
        let iteration_width = 34.0;
        let action_width = 58.0;
        let final_width = 104.0;
        let fixed_width = iteration_width + action_width + final_width + gap;
        let min_width = fixed_width + 73.0 * numeric_columns as f32;
        let width = ui.available_width().max(min_width);
        let numeric_width = (width - fixed_width) / (numeric_columns + 1) as f32;
        ui.set_width(width);
        // The default scroll clip margin lets a partially visible row intrude into the header.
        ui.visuals_mut().clip_rect_margin = 0.0;
        ui.visuals_mut().faint_bg_color = pal.canvas;
        ui.spacing_mut().scroll.fade.strength = 0.0;
        let mut table = TableBuilder::new(ui)
            .id_salt(("iter_table", self.mode as u8))
            .striped(true)
            .resizable(true)
            .sense(egui::Sense::click())
            .cell_layout(Layout::left_to_right(Align::Center))
            .column(Column::exact(iteration_width))
            .columns(Column::initial(numeric_width).at_least(70.0).clip(true), numeric_columns)
            .column(Column::initial(action_width).at_least(action_width))
            .column(Column::remainder().at_least(final_width))
            .min_scrolled_height(34.0)
            .auto_shrink([false, false]);
        if let Some(row) = self.scroll_to_row.take() {
            table = table.scroll_to_row(row.saturating_sub(1), Some(Align::Center));
        }
        let tol = match report {
            Report::Root(r) => r.settings.tol,
            Report::Opt(r) => r.settings.tol,
        };
        table
            .header(24.0, |mut header| {
                for (title, tip) in &headers {
                    header.col(|ui| {
                        ui.label(RichText::new(*title).small().family(bold_family())).on_hover_text(*tip);
                    });
                }
            })
            .body(|body| {
                body.rows(24.0, n, |mut row| {
                    let i = row.index();
                    row.set_selected(i + 1 == selected);
                    let num = |ui: &mut egui::Ui, v: f64, color: Option<Color32>| {
                        let mut t = RichText::new(fmt_num(v, d)).monospace();
                        if let Some(c) = color {
                            t = t.color(c);
                        }
                        ui.label(t);
                    };
                    match report {
                        Report::Root(r) => {
                            let s = r.steps[i];
                            row.col(|ui| {
                                ui.label(RichText::new(s.k.to_string()).monospace().strong());
                            });
                            row.col(|ui| num(ui, s.a, None));
                            row.col(|ui| num(ui, s.b, None));
                            row.col(|ui| num(ui, s.c, Some(pal.midpoint)));
                            row.col(|ui| num(ui, s.fa, Some(sign_color(pal, s.fa))));
                            row.col(|ui| num(ui, s.fb, Some(sign_color(pal, s.fb))));
                            row.col(|ui| num(ui, s.fc, Some(sign_color(pal, s.fc))));
                            row.col(|ui| {
                                let (t, tip) = match s.action {
                                    Move::ReplaceB => ("b = c", "f(a) and f(c) have opposite signs: keep [a, c]"),
                                    Move::ReplaceA => ("a = c", "f(a) and f(c) have the same sign: keep [c, b]"),
                                    Move::Exact => ("stop", "f(c) = 0"),
                                };
                                ui.label(RichText::new(t).monospace()).on_hover_text(tip);
                            });
                            row.col(|ui| error_cell(ui, pal, s.error, tol, d));
                        }
                        Report::Opt(r) => {
                            let s = r.steps[i];
                            row.col(|ui| {
                                ui.label(RichText::new(s.k.to_string()).monospace().strong());
                            });
                            row.col(|ui| num(ui, s.a, None));
                            row.col(|ui| num(ui, s.b, None));
                            row.col(|ui| num(ui, s.x, Some(pal.midpoint)));
                            row.col(|ui| num(ui, s.fx, None));
                            row.col(|ui| num(ui, s.dx, Some(sign_color(pal, s.dx))));
                            row.col(|ui| {
                                let (t, tip) = match s.action {
                                    Move::ReplaceB => ("b = x", "the optimum is to the left of x: keep [a, x]"),
                                    Move::ReplaceA => ("a = x", "the optimum is to the right of x: keep [x, b]"),
                                    Move::Exact => ("stop", "f'(x) = 0"),
                                };
                                ui.label(RichText::new(t).monospace()).on_hover_text(tip);
                            });
                            row.col(|ui| error_cell(ui, pal, s.error, tol, d));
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
            ui.ctx().request_repaint();
        }
    }

    /// The whole table as text (tab-separated for the clipboard, comma-separated for CSV).
    fn table_text(&self, sep: char) -> Option<String> {
        let Some(Ok(report)) = &self.outcome else { return None };
        let headers = table_headers(report, self.mode);
        let mut out = headers.iter().map(|(h, _)| h.to_string()).collect::<Vec<_>>().join(&sep.to_string());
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
}

fn table_headers(report: &Report, mode: Mode) -> Vec<(&'static str, &'static str)> {
    let rule = match report {
        Report::Root(r) => r.settings.rule,
        Report::Opt(r) => r.settings.rule,
    };
    let err = match (rule, mode) {
        (StopRule::FullWidth, _) => ("width (b-a)", "Full width of the current interval"),
        (StopRule::HalfWidth, _) => ("error (b-a)/2", "Half the interval: the most the midpoint can be off by"),
        (StopRule::Residual, Mode::Root) => ("error |f(c)|", "Absolute function value at the midpoint"),
        (StopRule::Residual, Mode::Optimize) => ("error |f'(x)|", "Absolute slope at the midpoint"),
        (StopRule::Relative, _) => ("rel. error", "|c_k - c_(k-1)| / |c_k|"),
    };
    match report {
        Report::Root(_) => vec![
            ("k", "Iteration number"),
            ("a", "Left endpoint of the interval"),
            ("b", "Right endpoint of the interval"),
            ("c = (a+b)/2", "Midpoint"),
            ("f(a)", "Function value at a (red = negative, green = positive)"),
            ("f(b)", "Function value at b"),
            ("f(c)", "Function value at the midpoint"),
            ("update", "Which endpoint is replaced by the midpoint"),
            err,
        ],
        Report::Opt(_) => vec![
            ("k", "Iteration number"),
            ("a", "Left endpoint of the interval"),
            ("b", "Right endpoint of the interval"),
            ("x = (a+b)/2", "Midpoint"),
            ("f(x)", "Function value at the midpoint"),
            ("f'(x)", "Derivative at the midpoint (red = negative, green = positive)"),
            ("update", "Which endpoint is replaced by the midpoint"),
            err,
        ],
    }
}

fn error_cell(ui: &mut egui::Ui, pal: &Palette, error: Option<f64>, tol: f64, d: usize) {
    match error {
        None => {
            ui.label(RichText::new("-").monospace().color(pal.muted));
        }
        Some(e) => {
            let met = e < tol;
            let t = RichText::new(fmt_num(e, d)).monospace();
            let t = if met { t.color(pal.ok).strong() } else { t };
            let r = ui.label(t);
            if met {
                r.on_hover_text("below the tolerance: stop here");
            }
        }
    }
}

fn relative_errors(mids: impl Iterator<Item = (usize, f64)>) -> Vec<[f64; 2]> {
    let mut out = Vec::new();
    let mut prev: Option<f64> = None;
    for (k, c) in mids {
        if let Some(p) = prev {
            if c != 0.0 {
                let e = ((c - p) / c).abs();
                if e > 0.0 {
                    out.push([k as f64, e.log10()]);
                }
            }
        }
        prev = Some(c);
    }
    out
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

enum KeyMark {
    Line,
    Dash,
    Band,
    Dot,
    Diamond,
}

fn plot_key(ui: &mut egui::Ui, color: Color32, mark: KeyMark, text: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        let (rect, _) = ui.allocate_exact_size(egui::vec2(14.0, 13.0), egui::Sense::hover());
        let center = rect.center();
        let painter = ui.painter();
        let stroke = Stroke::new(1.6, color);
        let pt = |x, y| center + egui::vec2(x, y);
        match mark {
            KeyMark::Line => { painter.line_segment([pt(-6.0, 0.0), pt(6.0, 0.0)], stroke); }
            KeyMark::Dash => {
                for x in [-6.0, -1.0, 4.0] {
                    painter.line_segment([pt(x, 0.0), pt(x + 2.0, 0.0)], stroke);
                }
            }
            KeyMark::Band => {
                let band = egui::Rect::from_center_size(center, egui::vec2(12.0, 8.0));
                painter.rect_filled(band, 0.0, color.gamma_multiply(0.22));
                painter.line_segment([band.left_top(), band.left_bottom()], stroke);
                painter.line_segment([band.right_top(), band.right_bottom()], stroke);
            }
            KeyMark::Dot => { painter.circle_filled(center, 3.0, color); }
            KeyMark::Diamond => {
                painter.add(egui::Shape::convex_polygon(vec![pt(-4.0, 0.0), pt(0.0, -4.0), pt(4.0, 0.0), pt(0.0, 4.0)], color, Stroke::NONE));
            }
        }
        ui.label(RichText::new(text).small());
    });
}

fn result_line(ui: &mut egui::Ui, pal: &Palette, title: &str, value: &str) -> egui::Response {
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).small().color(pal.muted));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add(egui::Label::new(RichText::new(value).monospace()).truncate()).on_hover_text(value)
        }).inner
    }).inner
}

fn banner(ui: &mut egui::Ui, bg: Color32, fg: Color32, title: &str, body: &str) {
    Frame::new()
        .fill(bg)
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(title).family(bold_family()).color(fg));
            if !body.is_empty() {
                ui.label(RichText::new(body).color(fg));
            }
        });
    ui.add_space(4.0);
}
