//! Application state, top bar and the input panel.

use eframe::egui::{self, Align, Frame, Layout, Margin, RichText, TextStyle, Theme};

use crate::bisection::{self, BisectError, Goal, OptReport, RootReport, Settings, SignChange, StopRule};
use crate::expr::{self, Expr};
use crate::guide;
use crate::icons::Icon;
use crate::theme::{self, Palette, bold_family, display_family};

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

struct Preset {
    label: &'static str,
    expr: &'static str,
    a: &'static str,
    b: &'static str,
    goal: Goal,
}

const fn p(label: &'static str, expr: &'static str, a: &'static str, b: &'static str, goal: Goal) -> Preset {
    Preset { label, expr, a, b, goal }
}

const ROOT_PRESETS: &[Preset] = &[
    p("x^3 - 2x - 5 on [2, 3]", "x^3 - 2x - 5", "2", "3", Goal::Minimize),
    p("x^3 + 4x^2 - 10 on [1, 2]", "x^3 + 4x^2 - 10", "1", "2", Goal::Minimize),
    p("x^2 - 2 on [1, 2]  (square root of 2)", "x^2 - 2", "1", "2", Goal::Minimize),
    p("cos(x) - x on [0, 1]", "cos(x) - x", "0", "1", Goal::Minimize),
    p("e^x - 3x on [0, 1]", "e^x - 3x", "0", "1", Goal::Minimize),
    p("x - 2^(-x) on [0, 1]", "x - 2^(-x)", "0", "1", Goal::Minimize),
    p("ln(x) + x - 2 on [1, 2]", "ln(x) + x - 2", "1", "2", Goal::Minimize),
    p("sin(x) - x/2 on [1.5, 2.5]", "sin(x) - x/2", "1.5", "2.5", Goal::Minimize),
];

const OPT_PRESETS: &[Preset] = &[
    p("min x^4 - 14x^3 + 60x^2 - 70x on [0, 2]", "x^4 - 14x^3 + 60x^2 - 70x", "0", "2", Goal::Minimize),
    p("min x^2 - 4x + 3 on [0, 5]", "x^2 - 4x + 3", "0", "5", Goal::Minimize),
    p("min x^2 + 54/x on [1, 6]", "x^2 + 54/x", "1", "6", Goal::Minimize),
    p("min (x - 1)^2 + e^x on [0, 1]", "(x - 1)^2 + e^x", "0", "1", Goal::Minimize),
    p("min e^x - 5x on [0, 3]", "e^x - 5x", "0", "3", Goal::Minimize),
    p("max sin(x) on [0, 3]", "sin(x)", "0", "3", Goal::Maximize),
    p("max x*e^(-x) on [0, 3]", "x*e^(-x)", "0", "3", Goal::Maximize),
    p("max -x^3 + 3x + 1 on [0, 2.5]", "-x^3 + 3x + 1", "0", "2.5", Goal::Maximize),
];

/// Everything for one tab (root finding or optimization).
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
    // Input panel
    // -----------------------------------------------------------------------

    pub fn input_bar(&mut self, ui: &mut egui::Ui, pal: &Palette) -> bool {
        let mut changed = false;
        let mut run = false;
        let optimize = self.mode == Mode::Optimize;
        let width = ui.available_width();
        let function_width = width * if optimize { 0.34 } else { 0.40 };

        ui.horizontal_top(|ui| {
            field_group(ui, function_width, |ui| {
                let label = field_label(ui, "FUNCTION  f(x)", pal);
                ui.horizontal(|ui| {
                    let kind = self.input_kind;
                    egui::ComboBox::from_id_salt("input_kind")
                        .width(100.0)
                        .selected_text(if kind == InputKind::Expression { "Expression" } else { "Polynomial" })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.input_kind, InputKind::Expression, "Expression");
                            ui.selectable_value(&mut self.input_kind, InputKind::Coefficients, "Polynomial");
                        });
                    changed |= self.input_kind != kind;
                    if self.input_kind == InputKind::Expression {
                        changed |= edit_field(ui, &mut self.expr_text, "x^3 - 2x - 5")
                            .labelled_by(label.id)
                            .on_hover_ui(|ui| { ui.label(RichText::new(&self.expr_text).monospace()); })
                            .changed();
                    } else if let Ok(f) = &self.func {
                        let expression = f.to_string();
                        ui.add(egui::Label::new(RichText::new(&expression).monospace()).truncate())
                            .on_hover_text(expression);
                    }
                });
            });
            field_group(ui, 60.0, |ui| changed |= text_field(ui, "LEFT  a", &mut self.a_text, "2"));
            field_group(ui, 60.0, |ui| changed |= text_field(ui, "RIGHT  b", &mut self.b_text, "3"));
            field_group(ui, 104.0, |ui| changed |= text_field(ui, "TOLERANCE  ε", &mut self.tol_text, "0.0001"));
            if optimize {
                field_group(ui, 90.0, |ui| {
                    field_label(ui, "GOAL", pal);
                    let goal = self.goal;
                    egui::ComboBox::from_id_salt("goal")
                        .width(90.0)
                        .selected_text(if goal == Goal::Minimize { "Minimize" } else { "Maximize" })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.goal, Goal::Minimize, "Minimize");
                            ui.selectable_value(&mut self.goal, Goal::Maximize, "Maximize");
                        });
                    changed |= self.goal != goal;
                });
            }
            let size = egui::vec2(ui.available_width(), 52.0);
            ui.allocate_ui_with_layout(size, Layout::top_down(Align::Min), |ui| {
                ui.set_max_height(52.0);
                ui.add_space(16.0);
                let controls = egui::vec2(ui.available_width(), 34.0);
                ui.allocate_ui_with_layout(controls, Layout::right_to_left(Align::Center), |ui| {
                    ui.set_max_height(34.0);
                    let (pressed, settings_changed) = self.input_actions(ui, pal);
                    run |= pressed;
                    changed |= settings_changed;
                });
            });
        });

        if self.input_kind == InputKind::Coefficients {
            ui.add_space(5.0);
            changed |= self.coefficient_editor(ui);
        }
        self.pending_inputs |= changed;
        run || (self.pending_inputs && self.live)
    }

    fn input_actions(&mut self, ui: &mut egui::Ui, pal: &Palette) -> (bool, bool) {
        let optimize = self.mode == Mode::Optimize;
        let label = if optimize { "Find optimum" } else { "Find root" };
        let mut run = ui.add(egui::Button::new(RichText::new(label).family(bold_family()).color(pal.on_accent))
            .fill(pal.accent)
            .min_size(egui::vec2(102.0, 34.0)))
            .on_hover_text("Run bisection (Enter)").clicked();
        if Icon::Reset.button(ui, "Reset problem", true).clicked() {
            self.reset_inputs();
        }
        let settings = Icon::Sliders.labeled(ui, "Solver", true).on_hover_text("Solver settings");
        let mut changed = false;
        egui::Popup::menu(&settings)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .width(300.0)
            .show(|ui| changed |= self.solver_settings(ui, pal));
        let presets = if optimize { OPT_PRESETS } else { ROOT_PRESETS };
        ui.menu_button("Examples", |ui| {
            for preset in presets {
                if ui.button(preset.label).clicked() {
                    self.apply_preset(preset);
                    run = true;
                    ui.close();
                }
            }
        });
        (run, changed)
    }

    fn coefficient_editor(&mut self, ui: &mut egui::Ui) -> bool {
        let mut changed = false;
        ui.horizontal_top(|ui| {
            let mut degree = self.coeffs.len() - 1;
            field_group(ui, 65.0, |ui| {
                let label = ui.label(RichText::new("DEGREE").small());
                if ui.add(egui::DragValue::new(&mut degree).range(1..=10)).labelled_by(label.id).changed() {
                    let mut low: Vec<String> = self.coeffs.iter().rev().cloned().collect();
                    low.resize(degree + 1, "0".into());
                    self.coeffs = low.into_iter().rev().collect();
                    changed = true;
                }
            });
            let n = self.coeffs.len() - 1;
            let gap = ui.spacing().item_spacing.x;
            let width = ((ui.available_width() - 125.0) / self.coeffs.len() as f32 - gap).clamp(52.0, 88.0);
            for (i, text) in self.coeffs.iter_mut().enumerate() {
                let name = match n - i {
                    0 => "Constant".to_string(),
                    1 => "x".to_string(),
                    p => format!("x^{p}"),
                };
                field_group(ui, width, |ui| changed |= text_field(ui, &name, text, "0"));
            }
            if let Ok(f) = &self.func {
                if ui.button("Use expression").clicked() {
                    self.expr_text = f.to_string();
                    self.input_kind = InputKind::Expression;
                    changed = true;
                }
            }
        });
        changed
    }

    fn solver_settings(&mut self, ui: &mut egui::Ui, pal: &Palette) -> bool {
        let mut changed = false;
        ui.heading("Solver settings");
        let rule_before = self.rule;
        ui.label("Stopping rule");
        egui::ComboBox::from_id_salt("rule")
            .selected_text(rule_label(self.rule, self.mode))
            .width(275.0)
            .show_ui(ui, |ui| {
                for rule in StopRule::ALL {
                    ui.selectable_value(&mut self.rule, rule, rule_label(rule, self.mode))
                        .on_hover_text(rule_help(rule, self.mode));
                }
            });
        changed |= self.rule != rule_before;
        ui.label(RichText::new(rule_help(self.rule, self.mode)).small().color(pal.muted));
        ui.horizontal(|ui| {
            let label = ui.label("Max midpoint checks");
            changed |= ui.add(egui::DragValue::new(&mut self.max_iter).range(1..=10_000))
                .labelled_by(label.id).changed();
        });
        ui.horizontal(|ui| {
            let label = ui.label("Decimal places");
            ui.spacing_mut().slider_width = 85.0;
            ui.add(egui::Slider::new(&mut self.decimals, 2..=15)).labelled_by(label.id);
        });
        changed |= ui.checkbox(&mut self.live, "Update results while typing").changed();
        if self.mode == Mode::Optimize {
            ui.separator();
            ui.label(RichText::new("Derivative").family(bold_family()));
            if ui.checkbox(&mut self.custom_derivative, "Enter f'(x) manually").changed() {
                if self.custom_derivative && self.deriv_text.trim().is_empty() {
                    if let Some(Ok(d)) = &self.deriv {
                        self.deriv_text = d.to_string();
                    }
                }
                changed = true;
            }
            if self.custom_derivative {
                changed |= text_field(ui, "f'(x)", &mut self.deriv_text, "Derivative");
            }
            match &self.deriv {
                Some(Ok(d)) => {
                    ui.label(RichText::new(format!("f'(x) = {d}")).monospace().small().color(pal.derivative));
                }
                Some(Err(msg)) => {
                    ui.label(RichText::new(msg).small().color(pal.error));
                }
                _ => {}
            }
        }
        changed
    }

    /// Show f(a), f(b) (or f'(a), f'(b)) so the user can see whether the interval brackets an answer.
    pub fn endpoint_check_ui(&self, ui: &mut egui::Ui, pal: &Palette) {
        let (Ok(a), Ok(b)) = (&self.a_val, &self.b_val) else { return };
        if a >= b {
            return;
        }
        let (g, name): (Box<dyn Fn(f64) -> f64 + '_>, &str) = match self.mode {
            Mode::Root => {
                let Ok(f) = &self.func else { return };
                (Box::new(|x| f.eval(x)), "f")
            }
            Mode::Optimize => {
                let Some(Ok(d)) = &self.deriv else { return };
                (Box::new(|x| d.eval(x)), "f'")
            }
        };
        let (ga, gb) = (g(*a), g(*b));
        ui.add_space(4.0);
        ui.separator();
        ui.label(RichText::new("Endpoint check").family(display_family()).size(19.0));
        if !ga.is_finite() || !gb.is_finite() {
            ui.label(RichText::new("One or both endpoint evaluations are undefined.").small().color(pal.error));
            return;
        }
        let color = |v: f64| {
            if v < 0.0 {
                pal.negative
            } else if v > 0.0 {
                pal.positive
            } else {
                pal.muted
            }
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("{name}(a) = {}", bisection::short(ga))).monospace().color(color(ga)));
            ui.label(RichText::new(format!("{name}(b) = {}", bisection::short(gb))).monospace().color(color(gb)));
        });
        let ok = match self.mode {
            Mode::Root => (ga < 0.0 && gb > 0.0) || (ga > 0.0 && gb < 0.0) || ga == 0.0 || gb == 0.0,
            Mode::Optimize => match self.goal {
                Goal::Minimize => ga <= 0.0 && gb >= 0.0,
                Goal::Maximize => ga >= 0.0 && gb <= 0.0,
            },
        };
        let msg = match (self.mode, ok) {
            (Mode::Root, true) => "✔ Opposite signs: a root is guaranteed in [a, b]",
            (Mode::Root, false) => "✖ Same sign: no guaranteed root in [a, b]",
            (Mode::Optimize, true) if self.goal == Goal::Minimize => "✔ f'(a) < 0 < f'(b): a minimizer is in [a, b]",
            (Mode::Optimize, true) => "✔ f'(a) > 0 > f'(b): a maximizer is in [a, b]",
            (Mode::Optimize, false) => "✖ The derivative signs do not bracket the optimum",
        };
        ui.label(RichText::new(msg).small().color(if ok { pal.ok } else { pal.error }));
    }
}

pub fn rule_label(rule: StopRule, mode: Mode) -> &'static str {
    match (rule, mode) {
        (StopRule::FullWidth, _) => "b - a < ε   (class convention)",
        (StopRule::HalfWidth, _) => "(b - a)/2 < ε   (error bound)",
        (StopRule::Residual, Mode::Root) => "|f(c)| < ε",
        (StopRule::Residual, Mode::Optimize) => "|f'(x)| < ε",
        (StopRule::Relative, _) => "relative error < ε",
    }
}

pub fn rule_help(rule: StopRule, mode: Mode) -> &'static str {
    match (rule, mode) {
        (StopRule::FullWidth, _) => {
            "Starts at iteration 0 with the original interval. Stop when the full width b - a is below ε."
        }
        (StopRule::HalfWidth, _) => {
            "Stops when half the current interval is below ε. The midpoint is then guaranteed to be \
             within ε of the answer if the interval brackets it."
        }
        (StopRule::Residual, Mode::Root) => "Stops when the function value at the midpoint is close to zero.",
        (StopRule::Residual, Mode::Optimize) => "Stops when the slope at the midpoint is close to zero.",
        (StopRule::Relative, _) => {
            "Stops when |c_k - c_(k-1)| / |c_k| < ε (relative approximate error between two \
             consecutive midpoints). Available from iteration 1."
        }
    }
}

fn field_group(ui: &mut egui::Ui, width: f32, add: impl FnOnce(&mut egui::Ui)) {
    ui.allocate_ui_with_layout(egui::vec2(width, 0.0), Layout::top_down(Align::Min), |ui| {
        ui.set_width(width);
        ui.spacing_mut().item_spacing.y = 4.0;
        add(ui);
    });
}

fn field_label(ui: &mut egui::Ui, label: &str, pal: &Palette) -> egui::Response {
    ui.label(RichText::new(label).small().color(pal.muted))
}

fn edit_field(ui: &mut egui::Ui, text: &mut String, hint: &str) -> egui::Response {
    ui.scope(|ui| {
        let pal = Palette::get(ui.visuals().dark_mode);
        ui.visuals_mut().text_edit_bg_color = Some(pal.card);
        ui.visuals_mut().widgets.inactive.bg_stroke = egui::Stroke::new(1.0, pal.card_border);
        ui.add(
            egui::TextEdit::singleline(text)
                .font(TextStyle::Monospace)
                .desired_width(f32::INFINITY)
                .margin(Margin::symmetric(8, 7))
                .hint_text(hint),
        )
    }).inner
}

fn text_field(ui: &mut egui::Ui, label: &str, text: &mut String, hint: &str) -> bool {
    let label = field_label(ui, label, &Palette::get(ui.visuals().dark_mode));
    edit_field(ui, text, hint).labelled_by(label.id).changed()
}

// ---------------------------------------------------------------------------
// The application
// ---------------------------------------------------------------------------

pub struct BisectionApp {
    page: Page,
    root: Workspace,
    opt: Workspace,
    logo: egui::TextureHandle,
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
        let icon = theme::icon();
        let image = egui::ColorImage::from_rgba_unmultiplied(
            [icon.width as usize, icon.height as usize],
            &icon.rgba,
        );
        let logo = cc.egui_ctx.load_texture("logo", image, egui::TextureOptions::LINEAR);
        BisectionApp {
            page: Page::Root,
            root: Workspace::new(Mode::Root),
            opt: Workspace::new(Mode::Optimize),
            logo,
            guide_topic: 0,
            snapshot: crate::snapshot::Snapshot::from_env(),
        }
    }

    fn apply_scene(&mut self, ctx: &egui::Context, scene: usize) {
        *self = BisectionApp {
            page: Page::Root,
            root: Workspace::new(Mode::Root),
            opt: Workspace::new(Mode::Optimize),
            logo: self.logo.clone(),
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

    fn top_bar(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        ui.horizontal(|ui| {
            ui.image((self.logo.id(), egui::vec2(30.0, 30.0)));
            ui.label(RichText::new("Bisection Studio").size(23.0).family(display_family()));
            ui.add_space(26.0);
            for (page, label, icon) in [
                (Page::Root, "Root finding", Icon::Root),
                (Page::Optimize, "Optimization", Icon::Optimum),
                (Page::Guide, "Guide", Icon::Book),
            ] {
                let selected = self.page == page;
                if theme::tab(ui, pal, label, selected, Some(icon)).clicked() {
                    self.page = page;
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let dark = ui.visuals().dark_mode;
                let (icon, label) = if dark { (Icon::Sun, "Use light theme") } else { (Icon::Moon, "Use dark theme") };
                if icon.button(ui, label, true).clicked() {
                    ui.ctx().set_theme(if dark { Theme::Light } else { Theme::Dark });
                }
            });
        });
    }

}

impl eframe::App for BisectionApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if self.snapshot.is_some() {
            let ctx = ui.ctx().clone();
            self.drive_snapshot(&ctx);
        }
        let pal = Palette::get(ui.visuals().dark_mode);
        egui::Panel::top("top_bar")
            .frame(
                Frame::new()
                    .fill(pal.card)
                    .inner_margin(Margin::symmetric(20, 7)),
            )
            .show(ui, |ui| self.top_bar(ui, &pal));
        match self.page {
            Page::Guide => {
                guide::show(ui, &pal, &mut self.guide_topic);
            }
            Page::Root => self.root.show(ui, &pal),
            Page::Optimize => self.opt.show(ui, &pal),
        }
    }
}
