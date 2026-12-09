//! Small toolbar symbols drawn in logical points so they stay sharp at every DPI.

use eframe::egui::{self, Color32, Painter, Pos2, Rect, Shape, Stroke, vec2};

#[derive(Clone, Copy)]
pub enum Icon {
    Root,
    Optimum,
    Book,
    Moon,
    Sun,
    Sliders,
    Reset,
    Fit,
    First,
    Previous,
    Next,
    Last,
    Play,
    Pause,
    Table,
    Expand,
    Restore,
    Copy,
    Download,
    List,
    Check,
    Cross,
    Alert,
    Enter,
    Plus,
    Minus,
    ChevronDown,
}

impl Icon {
    pub fn paint(self, painter: &Painter, center: Pos2, color: Color32) {
        self.paint_scaled(painter, center, color, 1.0);
    }

    pub fn paint_scaled(self, painter: &Painter, center: Pos2, color: Color32, scale: f32) {
        let p = |x: f32, y: f32| center + vec2(x, y) * scale;
        let stroke = Stroke::new(1.5, color);
        let path = |points: &[(f32, f32)]| {
            painter.add(Shape::line(points.iter().map(|&(x, y)| p(x, y)).collect(), stroke));
        };
        let rect = |x, y, w: f32, h: f32| Rect::from_min_size(p(x, y), vec2(w, h) * scale);
        let outline = |r| { painter.rect_stroke(r, 1.0, stroke, egui::StrokeKind::Inside); };
        let dot = |x, y| { painter.circle_filled(p(x, y), 1.8 * scale, color); };
        match self {
            Self::Root => {
                path(&[(-7., 0.), (7., 0.)]);
                path(&[(-7., 5.), (-3., 4.), (0., 0.), (3., -4.), (7., -5.)]);
                dot(0., 0.);
            }
            Self::Optimum => {
                path(&[(-7., -5.), (-5., 1.), (-3., 4.), (0., 5.), (3., 4.), (5., 1.), (7., -5.)]);
                dot(0., 5.);
            }
            Self::Book => {
                path(&[(-7., 5.), (-7., -5.), (-3., -5.), (0., -3.), (3., -5.), (7., -5.), (7., 5.), (3., 5.), (0., 7.), (-3., 5.), (-7., 5.)]);
                path(&[(0., -3.), (0., 7.)]);
            }
            Self::Moon => path(&[(4., -6.), (0., -7.), (-4., -5.), (-7., -1.), (-6., 4.), (-2., 7.), (3., 6.), (6., 2.), (2., 2.), (0., 0.), (0., -3.), (4., -6.)]),
            Self::Sun => {
                painter.circle_stroke(center, 3.4 * scale, stroke);
                for i in 0..8 {
                    let angle = i as f32 * std::f32::consts::FRAC_PI_4;
                    let ray = vec2(angle.cos(), angle.sin());
                    painter.line_segment([center + ray * 5.5 * scale, center + ray * 7.5 * scale], stroke);
                }
            }
            Self::Sliders => {
                path(&[(-7., -5.), (7., -5.)]);
                path(&[(-7., 0.), (7., 0.)]);
                path(&[(-7., 5.), (7., 5.)]);
                dot(-3., -5.);
                dot(3., 0.);
                dot(-1., 5.);
            }
            Self::Reset => {
                path(&[(-6., -2.), (-4., -5.), (0., -7.), (4., -5.), (7., -1.), (6., 3.), (3., 6.), (-1., 6.), (-5., 4.)]);
                path(&[(-7., -6.), (-7., -1.), (-2., -1.)]);
            }
            Self::First | Self::Previous | Self::Next | Self::Last => {
                let sign = if matches!(self, Self::First | Self::Previous) { -1.0 } else { 1.0 };
                path(&[(-3. * sign, -5.), (3. * sign, 0.), (-3. * sign, 5.)]);
                if matches!(self, Self::First | Self::Last) {
                    path(&[(6. * sign, -6.), (6. * sign, 6.)]);
                }
            }
            Self::Play => { painter.add(Shape::convex_polygon(vec![p(-4., -6.), p(6., 0.), p(-4., 6.)], color, Stroke::NONE)); }
            Self::Pause => {
                path(&[(-2.5, -5.5), (-2.5, 5.5)]);
                path(&[(2.5, -5.5), (2.5, 5.5)]);
            }
            Self::Table => {
                outline(rect(-7., -6., 14., 12.));
                path(&[(-7., -2.), (7., -2.)]);
                path(&[(-7., 2.), (7., 2.)]);
                path(&[(-2., -2.), (-2., 6.)]);
            }
            Self::Fit | Self::Expand => {
                for (x, y) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)] {
                    path(&[(x * 6., y * 2.), (x * 6., y * 6.), (x * 2., y * 6.)]);
                }
                if matches!(self, Self::Fit) {
                    dot(0., 0.);
                }
            }
            Self::Restore => {
                outline(rect(-6., -5., 12., 10.));
                path(&[(-6., 1.), (6., 1.)]);
            }
            Self::Copy => {
                outline(rect(-2., -2., 9., 9.));
                path(&[(-4., 3.), (-7., 3.), (-7., -7.), (3., -7.), (3., -4.)]);
            }
            Self::Download => {
                path(&[(0., -7.), (0., 2.)]);
                path(&[(-3.5, -1.5), (0., 2.), (3.5, -1.5)]);
                path(&[(-7., 2.), (-7., 6.), (7., 6.), (7., 2.)]);
            }
            Self::List => {
                for y in [-5., 0., 5.] {
                    dot(-6., y);
                    path(&[(-2., y), (7., y)]);
                }
            }
            Self::Check => path(&[(-6., 0.), (-2., 4.), (6., -5.)]),
            Self::Cross => {
                path(&[(-5., -5.), (5., 5.)]);
                path(&[(5., -5.), (-5., 5.)]);
            }
            Self::Alert => {
                path(&[(0., -7.), (8., 6.), (-8., 6.), (0., -7.)]);
                path(&[(0., -2.), (0., 1.5)]);
                painter.circle_filled(p(0., 4.), 1.1 * scale, color);
            }
            Self::Enter => {
                path(&[(5., -5.), (5., 2.), (-5., 2.)]);
                path(&[(-2., -1.), (-5., 2.), (-2., 5.)]);
            }
            Self::Plus => {
                path(&[(-6., 0.), (6., 0.)]);
                path(&[(0., -6.), (0., 6.)]);
            }
            Self::Minus => path(&[(-6., 0.), (6., 0.)]),
            Self::ChevronDown => path(&[(-4., -2.), (0., 2.), (4., -2.)]),
        }
    }
}
