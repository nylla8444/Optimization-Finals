//! The "Guide" tab: how the methods work and how to use the app.

use eframe::egui::{self, Frame, Margin, RichText, Stroke};

use crate::theme::{Palette, bold_family, display_family};

fn para(ui: &mut egui::Ui, text: &str) {
    ui.add(egui::Label::new(RichText::new(text).size(16.0)).wrap());
}

fn step(ui: &mut egui::Ui, pal: &Palette, n: &str, text: &str) {
    ui.horizontal_top(|ui| {
        ui.label(RichText::new(n).family(bold_family()).color(pal.accent));
        para(ui, text);
    });
}

fn rule(ui: &mut egui::Ui, pal: &Palette, name: &str, description: &str) {
    ui.label(RichText::new(name).family(bold_family()).color(pal.accent));
    para(ui, description);
}

fn formula(ui: &mut egui::Ui, pal: &Palette, text: &str) {
    Frame::new()
        .fill(pal.accent_soft)
        .inner_margin(Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.label(RichText::new(text).monospace().size(14.5));
        });
}

const TOPICS: [(&str, &str); 6] = [
    ("Finding a root", "Bisection for root finding"),
    ("Finding an optimum", "Bisection for optimization"),
    ("Stopping rules", "Stopping rules"),
    ("Using the app", "How to use the app"),
    ("Function syntax", "Writing functions"),
    ("Reading the graph", "Reading the graph"),
];

pub fn show(ui: &mut egui::Ui, pal: &Palette, topic: &mut usize) {
    let mut changed_topic = false;
    egui::Panel::left("guide_topics")
        .exact_size(254.0)
        .resizable(false)
        .show_separator_line(true)
        .frame(Frame::new().fill(pal.canvas).inner_margin(Margin::symmetric(20, 24)))
        .show(ui, |ui| {
            ui.heading("Guide");
            ui.add_space(13.0);
            for (i, (label, _)) in TOPICS.iter().enumerate() {
                let selected = *topic == i;
                let text = RichText::new(*label).size(15.0).color(if selected { pal.accent } else { pal.ink });
                let button = egui::Button::new("").left_text(text)
                    .selected(selected)
                    .min_size(egui::vec2(ui.available_width(), 36.0));
                let response = ui.add(if selected { button.fill(pal.accent_soft) } else { button.frame(false) });
                if selected {
                    ui.painter().vline(response.rect.left() + 1.0, response.rect.y_range(), Stroke::new(2.0, pal.accent));
                }
                if response.clicked() {
                    changed_topic = !selected;
                    *topic = i;
                }
            }
        });

    egui::CentralPanel::default()
        .frame(Frame::new().fill(pal.card).inner_margin(Margin::symmetric(28, 24)))
        .show(ui, |ui| {
            let scroll = egui::ScrollArea::vertical().id_salt("guide_reading").auto_shrink([false, false]);
            let scroll = if changed_topic { scroll.vertical_scroll_offset(0.0) } else { scroll };
            scroll.show(ui, |ui| {
                let width = ui.available_width().min(800.0);
                ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
                    Frame::new()
                        .fill(pal.card)
                        .inner_margin(Margin::symmetric(32, 16))
                        .show(ui, |ui| {
                            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                                ui.set_width((width - 64.0).max(0.0));
                                ui.spacing_mut().item_spacing.y = 11.0;
                                ui.label(RichText::new(TOPICS[*topic].1).size(34.0).family(display_family()));
                                ui.separator();
                                topic_content(ui, pal, *topic);
                            });
                        });
                });
            });
        });
}

fn topic_content(ui: &mut egui::Ui, pal: &Palette, topic: usize) {
    match topic {
        0 => {
        para(
            ui,
            "Goal: find x with f(x) = 0. If f is continuous on [a, b] and f(a) and f(b) have \
             opposite signs, the Intermediate Value Theorem guarantees at least one root in \
             between. Bisection keeps halving the interval and always keeps the half where \
             the sign change is.",
        );
        ui.add_space(4.0);
        step(ui, pal, "Step 1.", "Check that f(a) and f(b) have opposite signs.");
        step(ui, pal, "Step 2.", "Compute the midpoint c = (a + b)/2 and f(c).");
        step(
            ui,
            pal,
            "Step 3.",
            "If f(c) = 0, c is the root. If f(a) and f(c) have opposite signs, the root is in \
             [a, c], so set b = c. Otherwise it is in [c, b], so set a = c.",
        );
        step(ui, pal, "Step 4.", "Repeat until the stopping rule is met. The last midpoint is the answer.");
        ui.add_space(4.0);
        para(ui, "Iteration 0 uses the original bracket [a0, b0]. After k halvings,");
        formula(ui, pal, "width = (b0 - a0) / 2^k     |c_k - root| <= width / 2");
        para(ui, "With the class rule, stop at the first nonnegative k for which the width is below ε.");
        formula(ui, pal, "(b0 - a0) / 2^k < ε    <=>    k > log2((b0 - a0) / ε)");
        para(
            ui,
            "Example: [2, 3] with ε = 0.0001 gives log2(10000) = 13.29. The final row is iteration 14.",
        );
        }
        1 => {
        para(
            ui,
            "Goal: find the minimizer x* of a unimodal, differentiable function on [a, b]. At \
             the minimizer the derivative changes sign from negative to positive, so the \
             method bisects on the sign of f'(x) instead of the sign of f(x).",
        );
        ui.add_space(4.0);
        step(ui, pal, "Step 1.", "Check that f'(a) < 0 and f'(b) > 0 (f goes down, then up).");
        step(ui, pal, "Step 2.", "Compute the midpoint x = (a + b)/2 and f'(x).");
        step(
            ui,
            pal,
            "Step 3.",
            "If f'(x) = 0, x is the minimizer. If f'(x) > 0, f is increasing at x, so the \
             minimizer is to the left: set b = x. If f'(x) < 0, it is to the right: set a = x.",
        );
        step(ui, pal, "Step 4.", "Repeat until the stopping rule is met.");
        ui.add_space(4.0);
        para(
            ui,
            "To maximize f, the app minimizes -f: it needs f'(a) > 0 > f'(b) and moves toward \
             the side where f increases. The interval halves every time, so the same iteration \
             formula applies when using the full-width rule.",
        );
        para(
            ui,
            "The derivative is computed automatically and exactly (symbolic differentiation), \
             and shown in Solver settings, where you can also enter f'(x) manually.",
        );
        }
        2 => {
        rule(ui, pal, "b - a < ε", "Full interval width. This is the default and matches the class workbook.");
        rule(
            ui,
            pal,
            "(b - a)/2 < ε",
            "Error bound. With a valid bracket, the midpoint is within ε of the root or \
             optimizer.",
        );
        rule(
            ui,
            pal,
            "|f(c)| < ε",
            "Residual. Stops when the function value (or the slope, for optimization) is \
             close to zero.",
        );
        rule(
            ui,
            pal,
            "relative error < ε",
            "|c_k - c_(k-1)| / |c_k|. Compares two consecutive midpoints, so it starts at \
             iteration 1.",
        );
        para(
            ui,
            "The method also stops at the maximum number of midpoint checks, or when the interval \
             cannot be halved any further in double-precision arithmetic.",
        );
        }
        3 => {
        step(ui, pal, "1.", "Choose the Root Finding or Optimization tab at the top.");
        step(
            ui,
            pal,
            "2.",
            "Type f(x), or switch to Polynomial and enter a_n ... a_0. You can \
             also load a ready-made example.",
        );
        step(
            ui,
            pal,
            "3.",
            "Enter the interval [a, b]. The panel shows f(a), f(b) (or f'(a), f'(b)) and tells \
             you whether the interval is valid. If it is not, the app suggests intervals that \
             work; click one to use it.",
        );
        step(ui, pal, "4.", "Set the tolerance ε. Choose a stopping rule and maximum midpoint checks under Solver settings.");
        step(
            ui,
            pal,
            "5.",
            "Results update as you type (or press Find root / Find optimum). Read the answer \
             and number of iterations in Solution. The table below the plot lists each row.",
        );
        step(
            ui,
            pal,
            "6.",
            "Use the iteration slider, the arrow keys or Play to watch the interval shrink \
             on the graph. Select any table row to update the highlight and explanation.",
        );
        step(
            ui,
            pal,
            "7.",
            "Copy for Excel puts the table on the clipboard; Save CSV writes a file.",
        );
        }
        4 => {
        egui::Grid::new("syntax_grid").num_columns(2).spacing([24.0, 6.0]).striped(true).show(
            ui,
            |ui| {
                let rows = [
                    ("+  -  *  /  ^", "add, subtract, multiply, divide, power (** also works)"),
                    ("2x^2 - 3x + 1", "implicit multiplication: 2x, 3(x + 1), x(x - 1), 2sin(x)"),
                    ("x^-1, 2^(-x)", "negative exponents"),
                    ("sin cos tan sec csc cot", "trigonometric functions (radians)"),
                    ("asin acos atan", "inverse trigonometric (also arcsin, arccos, arctan)"),
                    ("sinh cosh tanh", "hyperbolic functions"),
                    ("exp(x), e^x", "exponential"),
                    ("ln(x), log(x), log2(x)", "natural log, base-10 log, base-2 log"),
                    ("sqrt(x), cbrt(x), abs(x)", "square root, cube root, absolute value"),
                    ("pi, e", "constants"),
                    ("1e-6", "scientific notation (useful for the tolerance)"),
                ];
                for (syntax, meaning) in rows {
                    ui.label(RichText::new(syntax).monospace());
                    ui.label(meaning);
                    ui.end_row();
                }
            },
        );
        ui.add_space(4.0);
        para(
            ui,
            "Functions need parentheses: write sin(x), not sin x. Operators of the same level \
             are read left to right, so 1/2x means (1/2)x; write 1/(2x) for the other meaning. \
             The panel always shows how your input was understood.",
        );
        }
        5 => {
        let legend = [
            (pal.curve, "Blue curve: f(x)"),
            (pal.bracket_edge, "Shaded band: the current interval [a, b]"),
            (pal.midpoint, "Orange point and dotted line: the midpoint of this iteration"),
            (pal.negative, "Red point: endpoint where f (or f') is negative"),
            (pal.positive, "Green point: endpoint where f (or f') is positive"),
            (pal.answer, "Rust-colored diamond: the final approximate root or optimizer"),
            (pal.derivative, "Purple dashed curve (optional): f'(x)"),
        ];
        for (color, text) in legend {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
                ui.painter().circle_filled(rect.center(), 6.0, color);
                ui.label(text);
            });
        }
        para(
            ui,
            "The Convergence view plots the error on a log scale. Bisection's error \
             bound halves every step, so it falls on a straight line (linear convergence).",
        );
        }
        _ => unreachable!("all guide topics are listed"),
    }
}
