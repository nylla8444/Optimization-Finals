//! Application state, the shell (rail and header) and the problem card.

use eframe::egui::{self, Align, Color32, Frame, Id, Layout, Rect, RichText, Theme, pos2, vec2};

use crate::bisection::{self, BisectError, Goal, OptReport, RootReport, Settings, SignChange, StopRule};
use crate::expr::{self, Expr};
use crate::guide;
use crate::icons::Icon;
use crate::kit::{self, IconStyle, Kind, Tone, font, minus};
use crate::theme::{self, Palette, medium, semibold};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Root,
    Optimize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Root,
    Optimize,
    Guide,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum InputKind {
    Expression,
    Coefficients,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PlotView {
    Function,
    Convergence,
}

/// Which part of the left column is shown: both cards, only the plot, or only the table.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ResultsView {
    Docked,
    Graph,
    Iterations,
}

pub enum Report {
    Root(RootReport),
    Opt(OptReport),
}

impl Report {
    pub fn len(&self) -> usize {
        match self {
            Report::Root(r) => r.steps.len(),
            Report::Opt(r) => r.steps.len(),
        }
    }
}

pub struct Preset {
    pub expr: &'static str,
    pub a: &'static str,
    pub b: &'static str,
    pub goal: Goal,
    /// Short tag shown next to the example, e.g. "√2".
    pub note: &'static str,
}

const fn p(expr: &'static str, a: &'static str, b: &'static str, goal: Goal, note: &'static str) -> Preset {
    Preset { expr, a, b, goal, note }
}

pub const ROOT_PRESETS: &[Preset] = &[
    p("x^3 - 2x - 5", "2", "3", Goal::Minimize, ""),
    p("x^3 + 4x^2 - 10", "1", "2", Goal::Minimize, ""),
    p("x^2 - 2", "1", "2", Goal::Minimize, "√2"),
    p("cos(x) - x", "0", "1", Goal::Minimize, ""),
    p("e^x - 3x", "0", "1", Goal::Minimize, ""),
    p("x - 2^(-x)", "0", "1", Goal::Minimize, ""),
    p("ln(x) + x - 2", "1", "2", Goal::Minimize, ""),
    p("sin(x) - x/2", "1.5", "2.5", Goal::Minimize, ""),
];

const OPT_PRESETS: &[Preset] = &[
    p("x^4 - 14x^3 + 60x^2 - 70x", "0", "2", Goal::Minimize, "min"),
    p("x^2 - 4x + 3", "0", "5", Goal::Minimize, "min"),
    p("x^2 + 54/x", "1", "6", Goal::Minimize, "min"),
    p("(x - 1)^2 + e^x", "0", "1", Goal::Minimize, "min"),
    p("e^x - 5x", "0", "3", Goal::Minimize, "min"),
    p("sin(x)", "0", "3", Goal::Maximize, "max"),
    p("x*e^(-x)", "0", "3", Goal::Maximize, "max"),
    p("-x^3 + 3x + 1", "0", "2.5", Goal::Maximize, "max"),
];

/// Everything for one workspace (root finding or optimization).
pub struct Workspace {
    pub mode: Mode,
    pub input_kind: InputKind,
    pub expr_text: String,
    /// Polynomial coefficients, highest power first: a_n, ..., a_1, a_0.
    pub coeffs: Vec<String>,
    pub a_text: String,
    pub b_text: String,
    pub tol_text: String,
    pub max_iter: usize,
    pub rule: StopRule,
    pub goal: Goal,
    pub custom_derivative: bool,
    pub deriv_text: String,
    pub decimals: usize,
    pub live: bool,
    pub pending_inputs: bool,

    // Results of the last computation.
    pub func: Result<Expr, String>,
    pub deriv: Option<Result<Expr, String>>,
    pub a_val: Result<f64, String>,
    pub b_val: Result<f64, String>,
    pub tol_val: Result<f64, String>,
    pub outcome: Option<Result<Report, String>>,
    pub suggestions: Vec<(f64, f64)>,
    /// Which of the a, b and ε fields to mark as wrong.
    pub field_errors: [bool; 3],

    // Visualization state.
    pub selected: usize,
    pub playing: bool,
    pub play_timer: f32,
    pub speed: f32,
    pub plot_view: PlotView,
    pub results_view: ResultsView,
    pub show_trail: bool,
    pub show_deriv_curve: bool,
    pub show_tangent: bool,
    pub reset_plot: bool,
    pub view_x: (f64, f64),
    pub view_y: (f64, f64),
    view_key: Option<(String, f64, f64)>,
    pub scroll_to_row: Option<usize>,
    pub toast: Option<(String, f64)>,
    /// Set by "How brackets work"; the app switches to the Guide.
    pub open_guide: bool,
}

impl Workspace {
    pub fn new(mode: Mode) -> Self {
        let (expr_text, a, b, coeffs) = match mode {
            Mode::Root => ("x^3 - 2x - 5", "2", "3", vec!["1", "0", "-2", "-5"]),
            Mode::Optimize => ("x^4 - 14x^3 + 60x^2 - 70x", "0", "2", vec!["1", "-14", "60", "-70", "0"]),
        };
        let mut ws = Workspace {
            mode,
            input_kind: InputKind::Expression,
            expr_text: expr_text.into(),
            coeffs: coeffs.into_iter().map(String::from).collect(),
            a_text: a.into(),
            b_text: b.into(),
            tol_text: "0.0001".into(),
            max_iter: 100,
            rule: StopRule::FullWidth,
            goal: Goal::Minimize,
            custom_derivative: false,
            deriv_text: String::new(),
            decimals: 6,
            live: true,
            pending_inputs: false,
            func: Err(String::new()),
            deriv: None,
            a_val: Err(String::new()),
            b_val: Err(String::new()),
            tol_val: Err(String::new()),
            outcome: None,
            suggestions: Vec::new(),
            field_errors: [false; 3],
            selected: 0,
            playing: false,
            play_timer: 0.0,
            speed: 2.0,
            plot_view: PlotView::Function,
            results_view: ResultsView::Docked,
            show_trail: true,
            show_deriv_curve: false,
            show_tangent: true,
            reset_plot: true,
            view_x: (-10.0, 10.0),
            view_y: (-10.0, 10.0),
            view_key: None,
            scroll_to_row: None,
            toast: None,
            open_guide: false,
        };
        ws.recompute();
        ws
    }

    fn poly_from_coeffs(&self) -> Result<Expr, String> {
        let n = self.coeffs.len() - 1;
        let mut low_to_high = vec![0.0; n + 1];
        for (i, text) in self.coeffs.iter().enumerate() {
            let power = n - i;
            let v = expr::parse_number(text).map_err(|e| format!("a{power}: {e}"))?;
            low_to_high[power] = v;
        }
        Ok(Expr::polynomial(&low_to_high))
    }

    /// Parse every input, run the algorithm, and prepare the graph window.
    pub fn recompute(&mut self) {
        self.pending_inputs = false;
        self.func = match self.input_kind {
            InputKind::Expression => expr::parse(&self.expr_text).map_err(|e| e.to_string()),
            InputKind::Coefficients => self.poly_from_coeffs(),
        };
        self.a_val = expr::parse_number(&self.a_text);
        self.b_val = expr::parse_number(&self.b_text);
        self.tol_val = expr::parse_number(&self.tol_text);
        self.deriv = match self.mode {
            Mode::Root => None,
            Mode::Optimize => Some(if self.custom_derivative {
                if self.deriv_text.trim().is_empty() {
                    Err("Type f'(x), or turn off manual entry".to_string())
                } else {
                    expr::parse(&self.deriv_text).map_err(|e| e.to_string())
                }
            } else {
                match &self.func {
                    Ok(f) => Ok(expr::derivative(f)),
                    Err(_) => Err("Fix f(x) first".to_string()),
                }
            }),
        };
        self.suggestions.clear();
        self.playing = false;
        self.field_errors = [self.a_val.is_err(), self.b_val.is_err(), self.tol_val.is_err()];

        let inputs_ok = self.func.is_ok()
            && self.a_val.is_ok()
            && self.b_val.is_ok()
            && self.tol_val.is_ok()
            && self.deriv.as_ref().is_none_or(|d| d.is_ok());

        self.outcome = if inputs_ok {
            let f = self.func.clone().unwrap();
            let settings = Settings {
                a: *self.a_val.as_ref().unwrap(),
                b: *self.b_val.as_ref().unwrap(),
                tol: *self.tol_val.as_ref().unwrap(),
                max_iter: self.max_iter,
                rule: self.rule,
            };
            let result = match self.mode {
                Mode::Root => bisection::bisect_root(|x| f.eval(x), settings).map(Report::Root),
                Mode::Optimize => {
                    let df = self.deriv.clone().unwrap().unwrap();
                    bisection::bisect_optimize(|x| f.eval(x), |x| df.eval(x), settings, self.goal).map(Report::Opt)
                }
            };
            if let Err(err) = &result {
                match err {
                    BisectError::BadInterval | BisectError::NoSignChange { .. } | BisectError::NotBracketed { .. } => {
                        self.field_errors[0] = true;
                        self.field_errors[1] = true;
                    }
                    BisectError::BadTolerance => self.field_errors[2] = true,
                    _ => {}
                }
                self.suggestions = self.find_suggestions(err, &f, settings.a, settings.b);
            }
            Some(result.map_err(|e| e.to_string()))
        } else {
            None
        };

        let n = self.outcome.as_ref().and_then(|o| o.as_ref().ok()).map_or(0, Report::len);
        self.selected = n;
        self.scroll_to_row = None;
        self.update_view();
    }

    fn find_suggestions(&self, err: &BisectError, f: &Expr, a: f64, b: f64) -> Vec<(f64, f64)> {
        let (kind, g): (SignChange, Box<dyn Fn(f64) -> f64>) = match err {
            BisectError::NoSignChange { .. } => (SignChange::Any, Box::new(|x| f.eval(x))),
            BisectError::NotBracketed { goal, .. } => {
                let Some(Ok(df)) = self.deriv.clone() else { return Vec::new() };
                let kind = if *goal == Goal::Minimize { SignChange::NegToPos } else { SignChange::PosToNeg };
                (kind, Box::new(move |x| df.eval(x)))
            }
            _ => return Vec::new(),
        };
        let mut found = bisection::find_brackets(&g, a, b, kind, 6);
        if found.is_empty() {
            let mid = (a + b) / 2.0;
            let half = (b - a).abs().max(1.0) * 5.0;
            found = bisection::find_brackets(&g, mid - half, mid + half, kind, 6);
        }
        found
    }

    /// Choose the default graph window: the interval with a 15% margin, and a robust y-range.
    fn update_view(&mut self) {
        let (x0, x1) = match (&self.a_val, &self.b_val) {
            (Ok(a), Ok(b)) if a < b => {
                let pad = (b - a) * 0.15;
                (a - pad, b + pad)
            }
            _ => (-10.0, 10.0),
        };
        let key_text = match &self.func {
            Ok(f) => f.to_string(),
            Err(_) => String::new(),
        };
        let key = (key_text, x0, x1);
        if self.view_key.as_ref() != Some(&key) {
            self.reset_plot = true;
            self.view_key = Some(key);
        }
        self.view_x = (x0, x1);
        let Ok(f) = &self.func else {
            self.view_y = (-10.0, 10.0);
            return;
        };
        let n = 400;
        let mut ys: Vec<f64> = (0..=n)
            .map(|i| f.eval(x0 + (x1 - x0) * i as f64 / n as f64))
            .filter(|y| y.is_finite())
            .collect();
        if self.mode == Mode::Root {
            ys.push(0.0);
        }
        if ys.is_empty() {
            self.view_y = (-10.0, 10.0);
            return;
        }
        ys.sort_by(|p, q| p.partial_cmp(q).unwrap());
        let lo = ys[(ys.len() as f64 * 0.02) as usize];
        let hi = ys[((ys.len() as f64 * 0.98) as usize).min(ys.len() - 1)];
        let (lo, hi) = if hi - lo < 1e-9 { (lo - 1.0, hi + 1.0) } else { (lo, hi) };
        let pad = (hi - lo) * 0.12;
        self.view_y = (lo - pad, hi + pad);
    }

    fn apply_preset(&mut self, preset: &Preset) {
        self.input_kind = InputKind::Expression;
        self.expr_text = preset.expr.into();
        self.a_text = preset.a.into();
        self.b_text = preset.b.into();
        self.goal = preset.goal;
        self.custom_derivative = false;
    }

    fn presets(&self) -> &'static [Preset] {
        match self.mode {
            Mode::Root => ROOT_PRESETS,
            Mode::Optimize => OPT_PRESETS,
        }
    }

    pub fn reset_inputs(&mut self) {
        let fresh = Workspace::new(self.mode);
        *self = fresh;
    }

    pub fn set_interval(&mut self, a: f64, b: f64) {
        self.a_text = expr::format_number(a);
        self.b_text = expr::format_number(b);
        self.recompute();
    }

    // -----------------------------------------------------------------------
    // Problem card
    // -----------------------------------------------------------------------

    /// The input row and the endpoint check. Returns true when the method should run.
    pub fn problem_ui(&mut self, ui: &mut egui::Ui, pal: &Palette) -> bool {
        let mut changed = false;
        let mut run = false;
        let optimize = self.mode == Mode::Optimize;
        let tag = self.mode as u8;
        let inner = ui.max_rect();
        let gap = 12.0;
        let run_label = if optimize { "Find optimum" } else { "Find root" };
        let solver_w = kit::button_width(ui, "Solver", true, false);
        // Index 0: full layout (with the Enter keycap); index 1: compact.
        let actions = [true, false].map(|keycap| solver_w + 8.0 + 40.0 + 8.0 + kit::button_width(ui, run_label, false, keycap));
        let layout = |compact: bool| {
            let (ab, tol, goal) = if compact { (76.0, 96.0, 150.0) } else { (96.0, 120.0, 196.0) };
            let goal = if optimize { goal } else { 0.0 };
            let fields = if optimize { 5.0 } else { 4.0 };
            let fixed = 2.0 * ab + tol + goal + actions[compact as usize] + fields * gap;
            (ab, tol, goal, inner.width() - fixed)
        };
        let compact = layout(false).3 < 300.0;
        let (ab_w, tol_w, goal_w, fn_w) = layout(compact);
        let row = Rect::from_min_size(inner.min, vec2(inner.width(), kit::FIELD_HEIGHT));
        let mut x = row.left();
        let mut next = |w: f32| {
            let r = Rect::from_min_size(pos2(x, row.top()), vec2(w, row.height()));
            x += w + gap;
            r
        };
        let fn_rect = next(fn_w.max(160.0));
        changed |= self.function_field(ui, pal, fn_rect);
        let [bad_a, bad_b, bad_tol] = self.field_errors;
        changed |= kit::field(ui, pal, next(ab_w), Id::new(("a", tag)), "Left  a", &mut self.a_text, "2", bad_a);
        changed |= kit::field(ui, pal, next(ab_w), Id::new(("b", tag)), "Right  b", &mut self.b_text, "3", bad_b);
        changed |= kit::field(ui, pal, next(tol_w), Id::new(("tol", tag)), "Tolerance  ε", &mut self.tol_text, "0.0001", bad_tol);
        if optimize {
            let r = next(goal_w);
            kit::field_label(ui, pal, r, "Goal");
            let options: &[&str] = if compact { &["Min", "Max"] } else { &["Minimize", "Maximize"] };
            let selected = if self.goal == Goal::Minimize { 0 } else { 1 };
            let seg = Rect::from_min_max(pos2(r.left(), r.bottom() - 40.0), r.max);
            if let Some(i) = kit::inside(ui, seg, |ui| kit::segmented(ui, pal, Id::new(("goal", tag)), options, selected, 40.0)) {
                self.goal = if i == 0 { Goal::Minimize } else { Goal::Maximize };
                changed = true;
            }
        }

        let actions = Rect::from_min_max(pos2(row.right() - actions[compact as usize], row.bottom() - 40.0), row.max);
        kit::inside(ui, actions, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let solver = kit::button(ui, pal, Kind::Secondary, Some(Icon::Sliders), "Solver", false);
                if let Some(c) = kit::popover(&solver, pal, 380.0, |ui| self.solver_settings(ui, pal)) {
                    changed |= c;
                }
                if kit::icon_button(ui, pal, Icon::Reset, "Reset problem", IconStyle::Outline, 40.0).clicked() {
                    self.reset_inputs();
                }
                run |= kit::button(ui, pal, Kind::Primary, None, run_label, !compact)
                    .on_hover_text("Run bisection (Enter)")
                    .clicked();
            });
        });

        let check = Rect::from_min_max(pos2(inner.left(), row.bottom() + 12.0), inner.max);
        kit::inside(ui, check, |ui| self.endpoint_row(ui, pal));
        self.pending_inputs |= changed;
        run || (self.pending_inputs && self.live)
    }

    /// f(x) as an expression, or the polynomial's degree and coefficients, with the kind switch on the right.
    fn function_field(&mut self, ui: &mut egui::Ui, pal: &Palette, rect: Rect) -> bool {
        let tag = self.mode as u8;
        let mut changed = false;
        let polynomial = self.input_kind == InputKind::Coefficients;
        let label = if polynomial { "Polynomial: degree, then coefficients" } else { "Function" };
        kit::field_label(ui, pal, rect, label);
        let label_w = kit::text(ui, label, font(12.0, medium()), pal.text2).size().x;
        let note = match &self.func {
            Err(e) if !e.is_empty() => Some((e.clone(), pal.neg_text)),
            Ok(f) if polynomial => Some((format!("f(x) = {}", minus(&f.to_string())), pal.text3)),
            _ => None,
        };
        if let Some((note, color)) = note {
            let galley = kit::text_truncated(ui, &note, font(12.0, egui::FontFamily::Monospace), color, rect.width() - label_w - 16.0);
            ui.painter().galley(pos2(rect.right() - galley.size().x, rect.top()), galley, Color32::PLACEHOLDER);
        }

        let input = Rect::from_min_max(pos2(rect.left(), rect.bottom() - 40.0), rect.max);
        let kind_w = 116.0;
        if polynomial {
            let coeffs = Rect::from_min_max(input.min, pos2(input.right() - kind_w - 8.0, input.bottom()));
            changed |= self.coefficient_row(ui, pal, coeffs);
        } else {
            let error = self.func.is_err();
            changed |= kit::input_box(ui, pal, input, Id::new(("expr", tag)), &mut self.expr_text, "x^3 - 2x - 5", Some("f(x) ="), error, kind_w + 10.0)
                .changed();
        }

        let pill = if polynomial {
            Rect::from_min_max(pos2(input.right() - kind_w, input.top()), input.max)
        } else {
            Rect::from_min_max(pos2(input.right() - kind_w - 6.0, input.top() + 6.0), pos2(input.right() - 6.0, input.bottom() - 6.0))
        };
        let kind_label = if polynomial { "Polynomial" } else { "Expression" };
        let anchor = kit::inside(ui, pill, |ui| kit::dropdown(ui, pal, kind_label, pill.size()));
        let picked = kit::popover(&anchor, pal, 240.0, |ui| {
            let mut picked = None;
            for (kind, title, help) in [
                (InputKind::Expression, "Expression", "Type any f(x)"),
                (InputKind::Coefficients, "Polynomial", "Enter coefficients a_n … a_0"),
            ] {
                let (r, response) = kit::list_row(ui, pal, 46.0, self.input_kind == kind);
                let t = kit::text(ui, title, font(13.0, medium()), pal.text);
                ui.painter().galley(r.left_top() + vec2(12.0, 7.0), t, Color32::PLACEHOLDER);
                let h = kit::text(ui, help, font(12.0, egui::FontFamily::Proportional), pal.text2);
                ui.painter().galley(r.left_top() + vec2(12.0, 25.0), h, Color32::PLACEHOLDER);
                if response.clicked() {
                    picked = Some(kind);
                    ui.close();
                }
            }
            picked
        });
        if let Some(Some(kind)) = picked {
            if kind != self.input_kind {
                // Going back to an expression keeps the polynomial that was entered.
                if let (InputKind::Expression, Ok(f)) = (kind, &self.func) {
                    self.expr_text = f.to_string();
                }
                self.input_kind = kind;
                changed = true;
            }
        }
        changed
    }

    fn coefficient_row(&mut self, ui: &mut egui::Ui, pal: &Palette, rect: Rect) -> bool {
        let tag = self.mode as u8;
        let mut changed = false;
        let stepper = Rect::from_min_size(pos2(rect.left(), rect.center().y - 18.0), vec2(114.0, 36.0));
        let mut degree = self.coeffs.len() - 1;
        if kit::inside(ui, stepper, |ui| kit::stepper(ui, pal, &mut degree, 1..=10, "degree")) {
            let mut low: Vec<String> = self.coeffs.iter().rev().cloned().collect();
            low.resize(degree + 1, "0".into());
            self.coeffs = low.into_iter().rev().collect();
            changed = true;
        }
        let boxes = Rect::from_min_max(pos2(stepper.right() + 8.0, rect.top()), rect.max);
        let n = self.coeffs.len() - 1;
        let count = self.coeffs.len() as f32;
        let each = ((boxes.width() - 6.0 * (count - 1.0)) / count).max(72.0);
        kit::inside(ui, boxes, |ui| {
            egui::ScrollArea::horizontal().id_salt(("coeffs", tag)).auto_shrink([false, true]).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for (i, value) in self.coeffs.iter_mut().enumerate() {
                        let power = n - i;
                        let name = match power {
                            0 => "1".to_string(),
                            1 => "x".to_string(),
                            p => format!("x{}", kit::superscript(p as i64)),
                        };
                        let (r, _) = ui.allocate_exact_size(vec2(each, 40.0), egui::Sense::hover());
                        let id = Id::new(("coef", tag, power));
                        changed |= kit::input_box(ui, pal, r, id, value, "0", Some(&name), false, 0.0).changed();
                    }
                });
            });
        });
        changed
    }

    fn solver_settings(&mut self, ui: &mut egui::Ui, pal: &Palette) -> bool {
        let mut changed = false;
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            kit::heading(ui, "Solver settings", 17.0, pal.text);
            ui.label(RichText::new("Changes re-run the method while live updates are on.").size(13.0).color(pal.text2));
        });
        ui.label(RichText::new("Stopping rule").font(font(12.0, medium())).color(pal.text3));
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            for rule in StopRule::ALL {
                let selected = self.rule == rule;
                let wrap = ui.available_width() - 52.0;
                let help = ui.painter().layout(rule_help(rule, self.mode).into(), font(12.5, egui::FontFamily::Proportional), pal.text2, wrap);
                let (r, response) = kit::list_row(ui, pal, 42.0 + help.size().y, selected);
                let painter = ui.painter();
                let radio = pos2(r.left() + 21.0, r.top() + 20.0);
                if selected {
                    painter.circle_filled(radio, 9.0, pal.primary);
                    painter.circle_filled(radio, 3.0, pal.on_primary);
                } else {
                    painter.circle_stroke(radio, 8.25, egui::Stroke::new(1.5, pal.border_strong));
                }
                let formula = kit::text(ui, rule_short(rule, self.mode), font(13.0, theme::mono_medium()), pal.text);
                let fx = r.left() + 42.0;
                kit::paint_text(ui, &formula, fx, radio.y);
                let tone = if selected { Tone::Mint } else { Tone::Neutral };
                kit::paint_chip(ui, pal, tone, rule_tag(rule), false, fx + formula.size().x + 8.0, radio.y);
                ui.painter().galley(pos2(fx, r.top() + 34.0), help, Color32::PLACEHOLDER);
                if response.clicked() && !selected {
                    self.rule = rule;
                    changed = true;
                }
            }
        });
        ui.separator();
        kit::setting_row(ui, pal, "Max midpoint checks", |ui| {
            changed |= kit::stepper(ui, pal, &mut self.max_iter, 1..=10_000, "max midpoint checks");
        });
        kit::setting_row(ui, pal, "Decimal places", |ui| {
            ui.label(RichText::new(self.decimals.to_string()).font(font(13.0, theme::mono_medium())).color(pal.text));
            ui.spacing_mut().slider_width = 120.0;
            ui.add(egui::Slider::new(&mut self.decimals, 2..=15).show_value(false));
        });
        kit::setting_row(ui, pal, "Update results while typing", |ui| {
            changed |= kit::switch(ui, pal, &mut self.live, "Update results while typing").changed();
        });
        if self.mode == Mode::Optimize {
            ui.separator();
            kit::heading(ui, "Derivative", 15.0, pal.text);
            let mut manual = self.custom_derivative;
            kit::setting_row(ui, pal, "Enter f′(x) manually", |ui| {
                kit::switch(ui, pal, &mut manual, "Enter f′(x) manually");
            });
            if manual != self.custom_derivative {
                self.custom_derivative = manual;
                if manual && self.deriv_text.trim().is_empty() {
                    if let Some(Ok(d)) = &self.deriv {
                        self.deriv_text = d.to_string();
                    }
                }
                changed = true;
            }
            if self.custom_derivative {
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), egui::Sense::hover());
                let error = matches!(self.deriv, Some(Err(_)));
                changed |= kit::input_box(ui, pal, r, Id::new("deriv_text"), &mut self.deriv_text, "Derivative", Some("f′(x) ="), error, 0.0)
                    .changed();
            }
            match &self.deriv {
                Some(Ok(d)) => {
                    ui.label(RichText::new(format!("f′(x) = {}", minus(&d.to_string()))).monospace().color(pal.derivative));
                }
                Some(Err(msg)) => {
                    ui.label(RichText::new(msg).size(13.0).color(pal.neg_text));
                }
                None => {}
            }
        }
        changed
    }

    /// f(a), f(b) (or f'(a), f'(b)) and whether the interval brackets an answer.
    fn endpoint_row(&self, ui: &mut egui::Ui, pal: &Palette) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.set_height(24.0);
            ui.label(RichText::new("Endpoint check").font(font(12.0, medium())).color(pal.text3));
            ui.add_space(4.0);
            let hint = |ui: &mut egui::Ui, text: &str, color: Color32| {
                ui.label(RichText::new(text).font(font(12.0, medium())).color(color));
            };
            let (Ok(a), Ok(b)) = (&self.a_val, &self.b_val) else {
                return hint(ui, "Enter numbers for a and b", pal.text3);
            };
            if a >= b {
                return hint(ui, "a must be smaller than b", pal.neg_text);
            }
            let (g, name): (Box<dyn Fn(f64) -> f64 + '_>, &str) = match self.mode {
                Mode::Root => {
                    let Ok(f) = &self.func else { return hint(ui, "Fix f(x) to check the endpoints", pal.text3) };
                    (Box::new(|x| f.eval(x)), "f")
                }
                Mode::Optimize => {
                    let Some(Ok(d)) = &self.deriv else { return hint(ui, "Fix f(x) to check the endpoints", pal.text3) };
                    (Box::new(|x| d.eval(x)), "f′")
                }
            };
            let (ga, gb) = (g(*a), g(*b));
            if !ga.is_finite() || !gb.is_finite() {
                return hint(ui, &format!("{name} is undefined at an endpoint"), pal.neg_text);
            }
            for (side, v) in [("a", ga), ("b", gb)] {
                let (tone, word) = sign_tone(v);
                kit::chip(ui, pal, tone, &format!("{name}({side}) = {}  {word}", minus(&bisection::short(v))), true, true);
            }
            let ok = match self.mode {
                Mode::Root => (ga < 0.0 && gb > 0.0) || (ga > 0.0 && gb < 0.0) || ga == 0.0 || gb == 0.0,
                Mode::Optimize => match self.goal {
                    Goal::Minimize => ga <= 0.0 && gb >= 0.0,
                    Goal::Maximize => ga >= 0.0 && gb <= 0.0,
                },
            };
            let interval = format!("[{}, {}]", minus(&expr::format_number(*a)), minus(&expr::format_number(*b)));
            let msg = match (self.mode, ok, self.goal) {
                (Mode::Root, true, _) => format!("Opposite signs, so a root is guaranteed in {interval}"),
                (Mode::Root, false, _) => format!("Same sign, so {interval} is not guaranteed to contain a root"),
                (Mode::Optimize, true, Goal::Minimize) => format!("f′(a) < 0 < f′(b), so a minimizer is in {interval}"),
                (Mode::Optimize, true, Goal::Maximize) => format!("f′(a) > 0 > f′(b), so a maximizer is in {interval}"),
                (Mode::Optimize, false, _) => "These slopes do not bracket the optimum".to_string(),
            };
            let color = if ok { pal.mint_text } else { pal.neg_text };
            ui.add_space(2.0);
            let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), egui::Sense::hover());
            (if ok { Icon::Check } else { Icon::Cross }).paint_scaled(ui.painter(), r.center(), color, 0.85);
            ui.add(egui::Label::new(RichText::new(msg).font(font(12.0, medium())).color(color)).truncate());
        });
    }
}

pub fn sign_tone(v: f64) -> (Tone, &'static str) {
    if v < 0.0 {
        (Tone::Negative, "negative")
    } else if v > 0.0 {
        (Tone::Positive, "positive")
    } else {
        (Tone::Neutral, "zero")
    }
}

pub fn rule_short(rule: StopRule, mode: Mode) -> &'static str {
    match (rule, mode) {
        (StopRule::FullWidth, _) => "b − a < ε",
        (StopRule::HalfWidth, _) => "(b − a) / 2 < ε",
        (StopRule::Residual, Mode::Root) => "|f(c)| < ε",
        (StopRule::Residual, Mode::Optimize) => "|f′(x)| < ε",
        (StopRule::Relative, _) => "relative error < ε",
    }
}

pub fn rule_tag(rule: StopRule) -> &'static str {
    match rule {
        StopRule::FullWidth => "Class convention",
        StopRule::HalfWidth => "Error bound",
        StopRule::Residual => "Residual",
        StopRule::Relative => "Relative",
    }
}

pub fn rule_help(rule: StopRule, mode: Mode) -> &'static str {
    match (rule, mode) {
        (StopRule::FullWidth, _) => "Iteration 0 is the original interval. Stops when the full width is below ε.",
        (StopRule::HalfWidth, _) => {
            "Stops when half the width is below ε, so the midpoint is within ε of the answer."
        }
        (StopRule::Residual, Mode::Root) => "Stops when f at the midpoint is close to zero.",
        (StopRule::Residual, Mode::Optimize) => "Stops when the slope at the midpoint is close to zero.",
        (StopRule::Relative, _) => "|cₖ − cₖ₋₁| / |cₖ| < ε, comparing two midpoints, so it starts at iteration 1.",
    }
}

// ---------------------------------------------------------------------------
// The application
// ---------------------------------------------------------------------------

pub struct BisectionApp {
    page: Page,
    root: Workspace,
    opt: Workspace,
    guide_topic: usize,
    snapshot: Option<crate::snapshot::Snapshot>,
}

/// Screens captured by the snapshot tool (see `snapshot.rs`).
const SNAPSHOT_SCENES: &[&str] = &[
    "1_root_final",
    "2_root_iteration3",
    "3_optimization",
    "4_guide",
    "5_root_dark_convergence",
    "6_root_bad_interval",
    "7_polynomial_coefficients",
    "8_maximize_dark",
    "9_iteration_table",
    "10_optimization_table_dark",
];

impl BisectionApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::install_fonts(&cc.egui_ctx);
        theme::apply_style(&cc.egui_ctx);
        cc.egui_ctx.set_theme(Theme::Light);
        BisectionApp {
            page: Page::Root,
            root: Workspace::new(Mode::Root),
            opt: Workspace::new(Mode::Optimize),
            guide_topic: 0,
            snapshot: crate::snapshot::Snapshot::from_env(),
        }
    }

    fn apply_scene(&mut self, ctx: &egui::Context, scene: usize) {
        *self = BisectionApp {
            page: Page::Root,
            root: Workspace::new(Mode::Root),
            opt: Workspace::new(Mode::Optimize),
            guide_topic: 0,
            snapshot: self.snapshot.take(),
        };
        ctx.set_theme(Theme::Light);
        match scene {
            1 => self.root.selected = 4,
            2 => {
                self.page = Page::Optimize;
                self.opt.selected = 5;
                self.opt.show_deriv_curve = true;
            }
            3 => self.page = Page::Guide,
            4 => {
                ctx.set_theme(Theme::Dark);
                self.root.plot_view = PlotView::Convergence;
                self.root.selected = 4;
            }
            5 => {
                self.root.a_text = "3".into();
                self.root.b_text = "4".into();
                self.root.recompute();
            }
            6 => {
                self.root.input_kind = InputKind::Coefficients;
                self.root.coeffs = ["1", "-6", "11", "-6.1"].map(String::from).to_vec();
                self.root.a_text = "2.5".into();
                self.root.b_text = "3.5".into();
                self.root.recompute();
            }
            7 => {
                ctx.set_theme(Theme::Dark);
                self.page = Page::Optimize;
                self.opt.expr_text = "x*e^(-x)".into();
                self.opt.a_text = "0".into();
                self.opt.b_text = "3".into();
                self.opt.goal = Goal::Maximize;
                self.opt.recompute();
                self.opt.selected = 3;
            }
            8 => self.root.results_view = ResultsView::Iterations,
            9 => {
                ctx.set_theme(Theme::Dark);
                self.page = Page::Optimize;
                self.opt.results_view = ResultsView::Iterations;
                self.opt.selected = 5;
                self.opt.scroll_to_row = Some(5);
            }
            _ => {}
        }
    }

    fn drive_snapshot(&mut self, ctx: &egui::Context) {
        let Some(mut shot) = self.snapshot.take() else { return };
        if let Some(image) = crate::snapshot::take_screenshot(ctx) {
            let path = shot.dir.join(format!("{}.png", SNAPSHOT_SCENES[shot.scene]));
            if let Err(e) = crate::snapshot::save_png(&path, &image) {
                eprintln!("could not save {}: {e}", path.display());
            }
            shot.scene += 1;
            shot.frames = 0;
            shot.waiting = false;
        }
        if shot.scene >= SNAPSHOT_SCENES.len() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        if shot.frames == 0 {
            self.snapshot = Some(shot);
            self.apply_scene(ctx, self.snapshot.as_ref().unwrap().scene);
            shot = self.snapshot.take().unwrap();
        }
        shot.frames += 1;
        if shot.frames == 20 && !shot.waiting {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
            shot.waiting = true;
        }
        ctx.request_repaint();
        self.snapshot = Some(shot);
    }

    /// Left rail: logo and wordmark, the three pages, and the theme switch at the bottom.
    fn rail(&mut self, ui: &mut egui::Ui, pal: &Palette, rect: Rect) {
        let cx = rect.center().x;
        let tile = Rect::from_center_size(pos2(cx, rect.top() + 42.0), vec2(44.0, 44.0));
        ui.painter().rect_filled(tile, 14, pal.primary);
        Icon::Root.paint(ui.painter(), tile.center(), pal.on_primary);
        let word = kit::text(ui, "Zeno", font(14.0, semibold()), pal.text);
        ui.painter().galley(pos2(cx - word.size().x / 2.0, tile.bottom() + 6.0), word, Color32::PLACEHOLDER);

        let mut y = tile.bottom() + 52.0;
        for (page, label, icon) in [
            (Page::Root, "Roots", Icon::Root),
            (Page::Optimize, "Optimize", Icon::Optimum),
            (Page::Guide, "Guide", Icon::Book),
        ] {
            let item = Rect::from_min_size(pos2(cx - 36.0, y), vec2(72.0, 66.0));
            if kit::rail_item(ui, pal, item, icon, label, self.page == page).clicked() {
                self.page = page;
            }
            y += 72.0;
        }
        let dark = pal.dark;
        let (icon, label) = if dark { (Icon::Sun, "Light") } else { (Icon::Moon, "Dark") };
        let item = Rect::from_min_size(pos2(cx - 36.0, rect.bottom() - 24.0 - 66.0), vec2(72.0, 66.0));
        if kit::rail_item(ui, pal, item, icon, label, false).on_hover_text("Switch theme").clicked() {
            ui.ctx().set_theme(if dark { Theme::Light } else { Theme::Dark });
        }
    }

    fn header(&mut self, ui: &mut egui::Ui, pal: &Palette, rect: Rect) {
        let (title, subtitle) = match self.page {
            Page::Root => ("Root finding", format!("Bisection on f(x) = 0: halve [a, b] until {}", rule_short(self.root.rule, Mode::Root))),
            Page::Optimize => ("Optimization", format!("Bisection on f′(x) = 0: halve [a, b] until {}", rule_short(self.opt.rule, Mode::Optimize))),
            Page::Guide => ("Guide", "How bisection works, and how to read every part of Zeno".to_string()),
        };
        let mut job = egui::text::LayoutJob::single_section(
            title.into(),
            egui::TextFormat { font_id: font(30.0, semibold()), color: pal.text, extra_letter_spacing: -0.7, ..Default::default() },
        );
        job.halign = Align::LEFT;
        let galley = ui.painter().layout_job(job);
        ui.painter().galley(rect.left_top(), galley, Color32::PLACEHOLDER);
        let sub = kit::text(ui, subtitle, font(13.0, egui::FontFamily::Proportional), pal.text2);
        ui.painter().galley(pos2(rect.left(), rect.top() + 40.0), sub, Color32::PLACEHOLDER);

        let ws = match self.page {
            Page::Root => &mut self.root,
            Page::Optimize => &mut self.opt,
            Page::Guide => return,
        };
        let actions = Rect::from_min_max(pos2(rect.center().x, rect.top() + 4.0), pos2(rect.right(), rect.top() + 44.0));
        let mut open_guide = false;
        kit::inside(ui, actions, |ui| {
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                open_guide = kit::button(ui, pal, Kind::Secondary, Some(Icon::Book), "Guide", false).clicked();
                let examples = kit::button(ui, pal, Kind::Secondary, Some(Icon::List), "Examples", false);
                let run = kit::popover(&examples, pal, 400.0, |ui| examples_menu(ui, pal, ws));
                if run == Some(true) {
                    ws.recompute();
                }
            });
        });
        if open_guide {
            self.open_guide_for(self.page);
        }
    }

    fn open_guide_for(&mut self, page: Page) {
        self.guide_topic = if page == Page::Optimize { 1 } else { 0 };
        self.page = Page::Guide;
    }
}

/// The Examples popover. Returns true when an example was chosen.
fn examples_menu(ui: &mut egui::Ui, pal: &Palette, ws: &mut Workspace) -> bool {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        kit::heading(ui, "Examples", 15.0, pal.text);
        ui.label(RichText::new("Loads the function and interval, then runs.").size(13.0).color(pal.text2));
    });
    let mut chosen = None;
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        for preset in ws.presets() {
            let current = ws.input_kind == InputKind::Expression
                && ws.expr_text == preset.expr
                && ws.a_text == preset.a
                && ws.b_text == preset.b
                && (ws.mode == Mode::Root || ws.goal == preset.goal);
            let (r, response) = kit::list_row(ui, pal, 38.0, current);
            let y = r.center().y;
            let expr_text = kit::text(ui, minus(preset.expr), font(13.0, egui::FontFamily::Monospace), pal.text);
            kit::paint_text(ui, &expr_text, r.left() + 12.0, y);
            let check_x = r.right() - 20.0;
            if current {
                Icon::Check.paint_scaled(ui.painter(), pos2(check_x, y), pal.text, 0.85);
            }
            let interval = kit::text(ui, format!("[{}, {}]", preset.a, preset.b), font(12.0, egui::FontFamily::Monospace), pal.text2);
            let ix = check_x - 16.0 - interval.size().x;
            kit::paint_text(ui, &interval, ix, y);
            if !preset.note.is_empty() {
                let tone = if preset.note == "max" { Tone::Orange } else { Tone::Mint };
                let w = kit::chip_width(ui, preset.note, false);
                kit::paint_chip(ui, pal, tone, preset.note, false, ix - 10.0 - w, y);
            }
            if response.clicked() {
                chosen = Some(preset);
                ui.close();
            }
        }
    });
    if let Some(preset) = chosen {
        ws.apply_preset(preset);
        return true;
    }
    false
}

impl eframe::App for BisectionApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if self.snapshot.is_some() {
            let ctx = ui.ctx().clone();
            self.drive_snapshot(&ctx);
        }
        let pal = Palette::get(ui.visuals().dark_mode);
        egui::CentralPanel::default().frame(Frame::new().fill(pal.canvas)).show(ui, |ui| {
            let full = ui.max_rect();
            let rail = Rect::from_min_size(full.min, vec2(88.0, full.height()));
            self.rail(ui, &pal, rail);
            let main = Rect::from_min_max(pos2(rail.right() + 8.0, full.top() + 20.0), pos2(full.right() - 24.0, full.bottom() - 24.0));
            let header = Rect::from_min_size(main.min, vec2(main.width(), 56.0));
            let body = Rect::from_min_max(pos2(main.left(), header.bottom() + 16.0), main.max);
            self.header(ui, &pal, header);
            match self.page {
                Page::Guide => {
                    if guide::show(ui, &pal, body, &mut self.guide_topic) {
                        self.page = Page::Root;
                        self.root.apply_preset(&ROOT_PRESETS[0]);
                        self.root.recompute();
                    }
                }
                Page::Root => self.root.show(ui, &pal, body),
                Page::Optimize => self.opt.show(ui, &pal, body),
            }
            for (page, ws) in [(Page::Root, &mut self.root), (Page::Optimize, &mut self.opt)] {
                if std::mem::take(&mut ws.open_guide) {
                    self.guide_topic = if page == Page::Optimize { 1 } else { 0 };
                    self.page = Page::Guide;
                }
            }
        });
    }
}
