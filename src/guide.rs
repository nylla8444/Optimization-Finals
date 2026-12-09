//! The Guide page: how the methods work and how to use the app.

use eframe::egui::{self, Color32, Frame, Margin, Rect, RichText, Sense, pos2, vec2};

use crate::kit::{self, Kind, Mark, font};
use crate::results::width_bars;
use crate::theme::{Palette, medium};

fn para(ui: &mut egui::Ui, pal: &Palette, text: &str) {
    ui.add(egui::Label::new(RichText::new(text).size(15.0).color(pal.text)).wrap());
}

/// A numbered step with the number in a small round badge.
fn step(ui: &mut egui::Ui, pal: &Palette, n: usize, text: &str) {
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        let (r, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
        ui.painter().circle_filled(r.center(), 12.0, pal.inset);
        let g = kit::text(ui, n.to_string(), font(12.0, crate::theme::mono_medium()), pal.text);
        ui.painter().galley(r.center() - g.size() / 2.0, g, Color32::PLACEHOLDER);
        ui.add(egui::Label::new(RichText::new(text).size(15.0).color(pal.text)).wrap());
    });
}

fn rule(ui: &mut egui::Ui, pal: &Palette, name: &str, description: &str) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.label(RichText::new(name).font(font(14.0, crate::theme::mono_medium())).color(pal.text));
        ui.add(egui::Label::new(RichText::new(description).size(14.0).color(pal.text2)).wrap());
    });
}

fn formula(ui: &mut egui::Ui, pal: &Palette, text: &str) {
    Frame::new().fill(pal.inset).corner_radius(14).inner_margin(Margin::symmetric(16, 12)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(text).monospace().size(14.0).color(pal.text));
    });
}

const TOPICS: [(&str, &str); 6] = [
    ("Finding a root", "Bisection for root finding"),
    ("Finding an optimum", "Bisection for optimization"),
    ("Stopping rules", "Stopping rules"),
    ("Using the app", "How to use Zeno"),
    ("Function syntax", "Writing functions"),
    ("Reading the graph", "Reading the graph"),
];

/// Draws the Guide in `body`. Returns true when "Try it" was pressed.
pub fn show(ui: &mut egui::Ui, pal: &Palette, body: Rect, topic: &mut usize) -> bool {
    let list = Rect::from_min_size(body.min, vec2(260.0, 24.0 + 20.0 + TOPICS.len() as f32 * 44.0 + 20.0));
    kit::card(ui, list, pal);
    let mut changed_topic = false;
    kit::inside(ui, list.shrink2(vec2(12.0, 16.0)), |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            ui.label(RichText::new("Topics").font(font(12.0, medium())).color(pal.text3));
        });
        for (i, (label, _)) in TOPICS.iter().enumerate() {
            let selected = *topic == i;
            let (r, response) = kit::list_row(ui, pal, 40.0, selected);
            let color = if selected { pal.text } else { pal.text2 };
            let g = kit::text(ui, *label, font(14.0, medium()), color);
            kit::paint_text(ui, &g, r.left() + 12.0, r.center().y);
            if response.clicked() && !selected {
                *topic = i;
                changed_topic = true;
            }
        }
    });

    let article = Rect::from_min_max(pos2(list.right() + 16.0, body.top()), body.max);
    kit::card(ui, article, pal);
    let mut try_it = false;
    kit::inside(ui, article.shrink2(vec2(8.0, 8.0)), |ui| {
        let scroll = egui::ScrollArea::vertical().id_salt("guide_reading").auto_shrink([false, false]);
        let scroll = if changed_topic { scroll.vertical_scroll_offset(0.0) } else { scroll };
        scroll.show(ui, |ui| {
            Frame::new().inner_margin(Margin::symmetric(32, 24)).show(ui, |ui| {
                ui.set_max_width(720.0);
                ui.spacing_mut().item_spacing.y = 14.0;
                kit::heading(ui, TOPICS[*topic].1, 24.0, pal.text);
                try_it = topic_content(ui, pal, *topic);
            });
        });
    });
    try_it
}

fn topic_content(ui: &mut egui::Ui, pal: &Palette, topic: usize) -> bool {
    let mut try_it = false;
    match topic {
        0 => {
            para(
                ui,
                pal,
                "Goal: find x with f(x) = 0. If f is continuous on [a, b] and f(a) and f(b) have opposite signs, \
                 the Intermediate Value Theorem guarantees at least one root in between. Bisection keeps halving \
                 the interval and always keeps the half where the sign change is.",
            );
            step(ui, pal, 1, "Check that f(a) and f(b) have opposite signs.");
            step(ui, pal, 2, "Compute the midpoint c = (a + b) / 2 and f(c).");
            step(
                ui,
                pal,
                3,
                "If f(c) = 0, c is the root. If f(a) and f(c) have opposite signs, the root is in [a, c], so set \
                 b = c. Otherwise it is in [c, b], so set a = c.",
            );
            step(ui, pal, 4, "Repeat until the stopping rule is met. The last midpoint is the answer.");
            para(ui, pal, "Iteration 0 uses the original bracket [a₀, b₀]. After k halvings,");
            formula(ui, pal, "width = (b₀ − a₀) / 2ᵏ        |cₖ − root| ≤ width / 2");
            para(ui, pal, "With the class rule, stop at the first k for which the width is below ε:");
            formula(ui, pal, "(b₀ − a₀) / 2ᵏ < ε    ⇔    k > log₂((b₀ − a₀) / ε)");
            ui.label(RichText::new("Width after each halving, for [2, 3] and ε = 0.0001").font(font(13.0, medium())).color(pal.text2));
            let values: Vec<(usize, f64)> = (0..=14).map(|k| (k, 0.5f64.powi(k as i32))).collect();
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 190.0), Sense::hover());
            width_bars(ui, pal, r, &values, 1e-4, None, None);
            Frame::new().fill(pal.mint_soft).corner_radius(16).inner_margin(Margin::same(16)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(
                                "Example: x³ − 2x − 5 on [2, 3] with ε = 0.0001 gives log₂(10000) = 13.29, so the final row is iteration 14.",
                            )
                            .size(14.0)
                            .color(pal.mint_text),
                        )
                        .wrap(),
                    );
                });
                ui.add_space(6.0);
                try_it = kit::button(ui, pal, Kind::Primary, None, "Try it", false).clicked();
            });
        }
        1 => {
            para(
                ui,
                pal,
                "Goal: find the minimizer x* of a unimodal, differentiable function on [a, b]. At the minimizer \
                 the derivative changes sign from negative to positive, so the method bisects on the sign of \
                 f′(x) instead of the sign of f(x).",
            );
            step(ui, pal, 1, "Check that f′(a) < 0 and f′(b) > 0 (f goes down, then up).");
            step(ui, pal, 2, "Compute the midpoint x = (a + b) / 2 and f′(x).");
            step(
                ui,
                pal,
                3,
                "If f′(x) = 0, x is the minimizer. If f′(x) > 0, f is increasing at x, so the minimizer is to the \
                 left: set b = x. If f′(x) < 0, it is to the right: set a = x.",
            );
            step(ui, pal, 4, "Repeat until the stopping rule is met.");
            para(
                ui,
                pal,
                "To maximize f, Zeno minimizes −f: it needs f′(a) > 0 > f′(b) and moves toward the side where f \
                 increases. The interval halves every time, so the same iteration formula applies with the \
                 full-width rule.",
            );
            para(
                ui,
                pal,
                "The derivative is computed exactly (symbolic differentiation) and shown in Solver settings, where \
                 you can also enter f′(x) yourself.",
            );
        }
        2 => {
            rule(ui, pal, "b − a < ε", "Full interval width. This is the default and matches the class workbook.");
            rule(ui, pal, "(b − a) / 2 < ε", "Error bound. With a valid bracket, the midpoint is within ε of the root or optimizer.");
            rule(ui, pal, "|f(c)| < ε", "Residual. Stops when the function value (or the slope, for optimization) is close to zero.");
            rule(ui, pal, "relative error < ε", "|cₖ − cₖ₋₁| / |cₖ|. Compares two consecutive midpoints, so it starts at iteration 1.");
            para(
                ui,
                pal,
                "The method also stops at the maximum number of midpoint checks, or when the interval cannot be \
                 halved any further in double-precision arithmetic.",
            );
        }
        3 => {
            step(ui, pal, 1, "Choose Roots or Optimize in the left rail.");
            step(ui, pal, 2, "Type f(x), or switch the function field to Polynomial and enter the coefficients. Examples loads a ready-made problem.");
            step(
                ui,
                pal,
                3,
                "Enter the interval [a, b]. The endpoint check under the inputs shows f(a) and f(b) (or f′(a) and \
                 f′(b)) and says whether the interval works. If it does not, Zeno suggests intervals that do.",
            );
            step(ui, pal, 4, "Set the tolerance ε. Solver settings holds the stopping rule and the maximum number of midpoint checks.");
            step(
                ui,
                pal,
                5,
                "Results update as you type. The mint card shows the answer, the orange card the number of \
                 iterations, and the table lists every row.",
            );
            step(
                ui,
                pal,
                6,
                "Use Play, the scrubber, the arrow keys or Space to watch the interval shrink. Click a table row or \
                 a convergence bar to jump to that iteration.",
            );
            step(ui, pal, 7, "Copy for Excel puts the table on the clipboard. Save CSV writes a file.");
        }
        4 => {
            egui::Grid::new("syntax_grid").num_columns(2).spacing([24.0, 10.0]).show(ui, |ui| {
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
                    ui.label(RichText::new(syntax).monospace().color(pal.text));
                    ui.label(RichText::new(meaning).color(pal.text2));
                    ui.end_row();
                }
            });
            para(
                ui,
                pal,
                "Functions need parentheses: write sin(x), not sin x. Operators of the same level are read left to \
                 right, so 1/2x means (1/2)x; write 1/(2x) for the other meaning. In Polynomial mode the label \
                 shows how your input was understood.",
            );
        }
        5 => {
            let legend = [
                (Mark::Line, pal.text, "Black curve: f(x)"),
                (Mark::Band, pal.mint, "Mint band: the current interval [a, b]"),
                (Mark::Dot, pal.orange, "Orange point, dashed line and dark label: the midpoint of this iteration"),
                (Mark::Dot, pal.neg, "Rose point: endpoint where f (or f′) is negative"),
                (Mark::Dot, pal.pos, "Blue point: endpoint where f (or f′) is positive"),
                (Mark::Diamond, pal.mint, "Mint diamond: the final approximate root or optimizer"),
                (Mark::Dashed, pal.derivative, "Violet dashed curve (optional): f′(x)"),
                (Mark::Dashed, pal.text3, "Grey dashed lines: the starting endpoints a₀ and b₀"),
            ];
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 10.0;
                for (mark, color, text) in legend {
                    kit::legend_item(ui, pal, mark, color, text);
                }
            });
            para(
                ui,
                pal,
                "The Convergence view shows the stopping measure for every iteration on a log scale, with the \
                 tolerance ε as a dashed line. Bisection halves the interval every step, so the bars fall by the \
                 same amount each time (linear convergence). The mint bar is the first one below ε, where the \
                 method stops.",
            );
        }
        _ => unreachable!("all guide topics are listed"),
    }
    try_it
}
