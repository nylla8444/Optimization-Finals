//! The two bisection algorithms.
//!
//! **Root finding.** If `f` is continuous on `[a, b]` and `f(a)` and `f(b)` have opposite signs,
//! the Intermediate Value Theorem guarantees a root in between. Each iteration takes the midpoint
//! `c = (a + b) / 2` and keeps the half `[a, c]` or `[c, b]` where the sign change remains.
//!
//! **Optimization.** If `f` is unimodal and differentiable on `[a, b]` with `f'(a) < 0 < f'(b)`,
//! the minimizer is where `f'` changes sign. Each iteration takes the midpoint `x = (a + b) / 2`:
//! `f'(x) > 0` means `f` is increasing there, so the minimizer is to the left (`b = x`);
//! `f'(x) < 0` means it is to the right (`a = x`). (Maximizing `f` is minimizing `-f`.)
//!
//! At iteration `k`, the interval has been halved `k` times, so the midpoint is within
//! `(b0 - a0) / 2^(k+1)` of the answer.

use std::fmt;

/// Stopping criterion compared against the tolerance `eps`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopRule {
    /// `b_k - a_k < eps`: the full width of the current interval.
    FullWidth,
    /// `(b_k - a_k) / 2 < eps`: the guaranteed error bound of the midpoint
    /// (also the length of the next interval).
    HalfWidth,
    /// `|f(c_k)| < eps` for roots, `|f'(x_k)| < eps` for optimization.
    Residual,
    /// `|c_k - c_(k-1)| / |c_k| < eps`: relative approximate error (from iteration 1 on).
    Relative,
}

impl StopRule {
    pub const ALL: [StopRule; 4] = [
        StopRule::FullWidth,
        StopRule::HalfWidth,
        StopRule::Residual,
        StopRule::Relative,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Goal {
    Minimize,
    Maximize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    pub a: f64,
    pub b: f64,
    pub tol: f64,
    pub max_iter: usize,
    pub rule: StopRule,
}

/// What happened to the interval at the end of an iteration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Move {
    /// Keep the left half: `b = midpoint`.
    ReplaceB,
    /// Keep the right half: `a = midpoint`.
    ReplaceA,
    /// The midpoint is exact (`f(c) = 0` or `f'(x) = 0`); stop.
    Exact,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The stopping criterion was met.
    Converged,
    /// A midpoint hit the answer exactly.
    ExactHit,
    /// The left endpoint already is the answer (no iterations needed).
    EndpointA,
    /// The right endpoint already is the answer (no iterations needed).
    EndpointB,
    /// Stopped by the iteration limit before the tolerance was met.
    MaxIterations,
    /// The interval cannot be split further in double precision.
    PrecisionLimit,
}

/// One row of the root-finding table.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RootStep {
    pub k: usize,
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub fa: f64,
    pub fb: f64,
    pub fc: f64,
    pub action: Move,
    /// Value of the chosen stopping measure (None for the relative error at k = 0).
    pub error: Option<f64>,
    /// (b - a) / 2, always recorded for the convergence chart.
    pub half_width: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RootReport {
    pub settings: Settings,
    pub steps: Vec<RootStep>,
    pub root: f64,
    pub f_root: f64,
    pub outcome: Outcome,
    pub warnings: Vec<String>,
}

/// One row of the optimization table.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OptStep {
    pub k: usize,
    pub a: f64,
    pub b: f64,
    pub x: f64,
    pub fx: f64,
    /// f'(x_k)
    pub dx: f64,
    pub action: Move,
    pub error: Option<f64>,
    pub half_width: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OptReport {
    pub settings: Settings,
    pub goal: Goal,
    pub steps: Vec<OptStep>,
    pub x_star: f64,
    pub f_star: f64,
    pub d_star: f64,
    pub outcome: Outcome,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum BisectError {
    BadInterval,
    BadTolerance,
    BadMaxIter,
    /// The function (or derivative) is not finite at `x`.
    Undefined { what: &'static str, x: f64 },
    /// `f(a)` and `f(b)` have the same sign.
    NoSignChange { fa: f64, fb: f64 },
    /// `f'(a)` and `f'(b)` do not bracket a minimizer (or maximizer).
    NotBracketed { goal: Goal, da: f64, db: f64 },
}

impl fmt::Display for BisectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BisectError::BadInterval => {
                write!(f, "The left endpoint a must be smaller than the right endpoint b.")
            }
            BisectError::BadTolerance => {
                write!(f, "The tolerance must be a positive number, e.g. 0.0001.")
            }
            BisectError::BadMaxIter => write!(f, "The maximum number of iterations must be at least 1."),
            BisectError::Undefined { what, x } => write!(
                f,
                "{what} is undefined at x = {} (division by zero or outside the domain). \
                 Bisection needs a function that is continuous on the whole interval [a, b].",
                short(*x)
            ),
            BisectError::NoSignChange { fa, fb } => write!(
                f,
                "f(a) = {} and f(b) = {} have the same sign, so [a, b] is not guaranteed to \
                 contain a root. Choose an interval where the graph crosses the x-axis.",
                short(*fa),
                short(*fb)
            ),
            BisectError::NotBracketed { goal, da, db } => {
                let (da_s, db_s) = (short(*da), short(*db));
                let (g_a, g_b) = match goal {
                    Goal::Minimize => (*da, *db),
                    Goal::Maximize => (-*da, -*db),
                };
                let what = match goal {
                    Goal::Minimize => "minimizer",
                    Goal::Maximize => "maximizer",
                };
                if g_a > 0.0 && g_b > 0.0 {
                    let trend = if *goal == Goal::Minimize { "increasing" } else { "decreasing" };
                    write!(
                        f,
                        "f'(a) = {da_s} and f'(b) = {db_s}: f is {trend} across [a, b], so the \
                         {what} is not inside the interval (it lies at or beyond a). \
                         Move a to the left."
                    )
                } else if g_a < 0.0 && g_b < 0.0 {
                    let trend = if *goal == Goal::Minimize { "decreasing" } else { "increasing" };
                    write!(
                        f,
                        "f'(a) = {da_s} and f'(b) = {db_s}: f is {trend} across [a, b], so the \
                         {what} is not inside the interval (it lies at or beyond b). \
                         Move b to the right."
                    )
                } else {
                    let other = match goal {
                        Goal::Minimize => "maximizer, not a minimizer. Switch the goal to Maximize",
                        Goal::Maximize => "minimizer, not a maximizer. Switch the goal to Minimize",
                    };
                    write!(
                        f,
                        "f'(a) = {da_s} and f'(b) = {db_s}: this interval brackets a {other} \
                         or choose another interval."
                    )
                }
            }
        }
    }
}

impl std::error::Error for BisectError {}

/// Compact number for messages.
pub fn short(v: f64) -> String {
    if v == 0.0 {
        "0".into()
    } else if v.abs() >= 1e-4 && v.abs() < 1e7 {
        let s = format!("{v:.6}");
        let s = s.trim_end_matches('0').trim_end_matches('.');
        s.to_string()
    } else {
        format!("{v:.4e}")
    }
}

fn validate(s: &Settings) -> Result<(), BisectError> {
    if !(s.a.is_finite() && s.b.is_finite()) || s.a >= s.b {
        return Err(BisectError::BadInterval);
    }
    if !(s.tol.is_finite() && s.tol > 0.0) {
        return Err(BisectError::BadTolerance);
    }
    if s.max_iter == 0 {
        return Err(BisectError::BadMaxIter);
    }
    Ok(())
}

/// Smallest `k >= 0` with `initial_measure / 2^k < tol`.
pub fn predicted_iterations(initial_measure: f64, tol: f64) -> usize {
    if !(initial_measure.is_finite() && initial_measure > 0.0 && tol > 0.0) {
        return 0;
    }
    let mut k = 0;
    let mut measure = initial_measure;
    while measure >= tol {
        measure /= 2.0;
        k += 1;
    }
    k
}

fn stop_measure(rule: StopRule, width: f64, residual: f64, mid: f64, prev: Option<f64>) -> Option<f64> {
    match rule {
        StopRule::FullWidth => Some(width),
        StopRule::HalfWidth => Some(width / 2.0),
        StopRule::Residual => Some(residual.abs()),
        StopRule::Relative => prev.map(|p| {
            if mid != 0.0 { ((mid - p) / mid).abs() } else { f64::INFINITY }
        }),
    }
}

fn opposite_signs(u: f64, v: f64) -> bool {
    // Compare signs instead of multiplying, so tiny values cannot underflow to 0.
    (u < 0.0 && v > 0.0) || (u > 0.0 && v < 0.0)
}

/// Bisection method for root finding.
pub fn bisect_root(f: impl Fn(f64) -> f64, s: Settings) -> Result<RootReport, BisectError> {
    validate(&s)?;
    let (mut a, mut b) = (s.a, s.b);
    let mut fa = f(a);
    let mut fb = f(b);
    if !fa.is_finite() {
        return Err(BisectError::Undefined { what: "f(a)", x: a });
    }
    if !fb.is_finite() {
        return Err(BisectError::Undefined { what: "f(b)", x: b });
    }
    let endpoint = |root: f64, f_root: f64, outcome| RootReport {
        settings: s,
        steps: Vec::new(),
        root,
        f_root,
        outcome,
        warnings: Vec::new(),
    };
    if fa == 0.0 {
        return Ok(endpoint(a, fa, Outcome::EndpointA));
    }
    if fb == 0.0 {
        return Ok(endpoint(b, fb, Outcome::EndpointB));
    }
    if !opposite_signs(fa, fb) {
        return Err(BisectError::NoSignChange { fa, fb });
    }
    let (fa0, fb0) = (fa, fb);

    let mut steps: Vec<RootStep> = Vec::new();
    let mut outcome = Outcome::MaxIterations;
    let mut prev_mid: Option<f64> = None;
    for k in 0..s.max_iter {
        let width = b - a;
        let half = width / 2.0;
        let c = a + half; // same as (a + b) / 2 but cannot overflow
        if !(c > a && c < b) {
            outcome = Outcome::PrecisionLimit;
            break;
        }
        let fc = f(c);
        if !fc.is_finite() {
            return Err(BisectError::Undefined { what: "f(c)", x: c });
        }
        let error = stop_measure(s.rule, width, fc, c, prev_mid);
        let action = if fc == 0.0 {
            Move::Exact
        } else if opposite_signs(fa, fc) {
            Move::ReplaceB
        } else {
            Move::ReplaceA
        };
        steps.push(RootStep { k, a, b, c, fa, fb, fc, action, error, half_width: half });
        match action {
            Move::Exact => {
                outcome = Outcome::ExactHit;
                break;
            }
            Move::ReplaceB => {
                b = c;
                fb = fc;
            }
            Move::ReplaceA => {
                a = c;
                fa = fc;
            }
        }
        if error.is_some_and(|e| e < s.tol) {
            outcome = Outcome::Converged;
            break;
        }
        prev_mid = Some(c);
    }

    let (root, f_root) = match steps.last() {
        Some(last) => (last.c, last.fc),
        None => {
            let c = a + (b - a) / 2.0;
            (c, f(c))
        }
    };
    let mut warnings = Vec::new();
    if f_root.abs() > fa0.abs().max(fb0.abs()) {
        warnings.push(format!(
            "|f(c)| = {} grew instead of shrinking. The sign change may come from a \
             discontinuity (for example a vertical asymptote), not from a root.",
            short(f_root.abs())
        ));
    }
    if outcome == Outcome::MaxIterations {
        warnings.push(
            "The iteration limit was reached before the tolerance was met. \
             Increase Max midpoint checks or loosen the tolerance."
                .into(),
        );
    }
    if outcome == Outcome::PrecisionLimit {
        warnings.push(
            "The interval cannot be halved any further in double precision. \
             The tolerance is smaller than the computer can resolve here."
                .into(),
        );
    }
    Ok(RootReport { settings: s, steps, root, f_root, outcome, warnings })
}

/// Bisection method for optimization (uses the sign of the derivative).
pub fn bisect_optimize(
    f: impl Fn(f64) -> f64,
    df: impl Fn(f64) -> f64,
    s: Settings,
    goal: Goal,
) -> Result<OptReport, BisectError> {
    validate(&s)?;
    let sign = match goal {
        Goal::Minimize => 1.0,
        Goal::Maximize => -1.0,
    };
    let (mut a, mut b) = (s.a, s.b);
    let da = df(a);
    let db = df(b);
    if !da.is_finite() {
        return Err(BisectError::Undefined { what: "f'(a)", x: a });
    }
    if !db.is_finite() {
        return Err(BisectError::Undefined { what: "f'(b)", x: b });
    }
    let endpoint = |x: f64, d: f64, outcome| OptReport {
        settings: s,
        goal,
        steps: Vec::new(),
        x_star: x,
        f_star: f(x),
        d_star: d,
        outcome,
        warnings: Vec::new(),
    };
    let (ga, gb) = (sign * da, sign * db);
    if ga == 0.0 {
        return Ok(endpoint(a, da, Outcome::EndpointA));
    }
    if gb == 0.0 {
        return Ok(endpoint(b, db, Outcome::EndpointB));
    }
    if !(ga < 0.0 && gb > 0.0) {
        return Err(BisectError::NotBracketed { goal, da, db });
    }

    let mut steps: Vec<OptStep> = Vec::new();
    let mut outcome = Outcome::MaxIterations;
    let mut prev_mid: Option<f64> = None;
    for k in 0..s.max_iter {
        let width = b - a;
        let half = width / 2.0;
        let x = a + half;
        if !(x > a && x < b) {
            outcome = Outcome::PrecisionLimit;
            break;
        }
        let fx = f(x);
        let dx = df(x);
        if !fx.is_finite() {
            return Err(BisectError::Undefined { what: "f(x)", x });
        }
        if !dx.is_finite() {
            return Err(BisectError::Undefined { what: "f'(x)", x });
        }
        let gx = sign * dx;
        let error = stop_measure(s.rule, width, dx, x, prev_mid);
        let action = if gx == 0.0 {
            Move::Exact
        } else if gx > 0.0 {
            Move::ReplaceB
        } else {
            Move::ReplaceA
        };
        steps.push(OptStep { k, a, b, x, fx, dx, action, error, half_width: half });
        match action {
            Move::Exact => {
                outcome = Outcome::ExactHit;
                break;
            }
            Move::ReplaceB => b = x,
            Move::ReplaceA => a = x,
        }
        if error.is_some_and(|e| e < s.tol) {
            outcome = Outcome::Converged;
            break;
        }
        prev_mid = Some(x);
    }

    let (x_star, f_star, d_star) = match steps.last() {
        Some(last) => (last.x, last.fx, last.dx),
        None => {
            let x = a + (b - a) / 2.0;
            (x, f(x), df(x))
        }
    };
    let mut warnings = Vec::new();
    if outcome == Outcome::MaxIterations {
        warnings.push(
            "The iteration limit was reached before the tolerance was met. \
             Increase Max midpoint checks or loosen the tolerance."
                .into(),
        );
    }
    if outcome == Outcome::PrecisionLimit {
        warnings.push(
            "The interval cannot be halved any further in double precision. \
             The tolerance is smaller than the computer can resolve here."
                .into(),
        );
    }
    Ok(OptReport { settings: s, goal, steps, x_star, f_star, d_star, outcome, warnings })
}

/// A "nice" grid step (1, 2 or 5 times a power of ten) close to `raw`.
fn nice_step(raw: f64) -> f64 {
    let p = 10f64.powf(raw.log10().floor());
    let m = raw / p;
    let k = if m < 1.5 {
        1.0
    } else if m < 3.5 {
        2.0
    } else if m < 7.5 {
        5.0
    } else {
        10.0
    };
    k * p
}

/// Refine a sign change with a few bisection steps. Near a root |g| shrinks toward 0;
/// near a vertical asymptote (e.g. tan x at pi/2) it blows up instead.
fn looks_like_root(g: &impl Fn(f64) -> f64, mut l: f64, mut r: f64, mut gl: f64) -> bool {
    let scale = gl.abs().max(g(r).abs());
    for _ in 0..60 {
        let m = l + (r - l) / 2.0;
        if !(m > l && m < r) {
            break;
        }
        let gm = g(m);
        if !gm.is_finite() {
            return false;
        }
        if gm == 0.0 {
            return true;
        }
        if opposite_signs(gl, gm) {
            r = m;
        } else {
            l = m;
            gl = gm;
        }
    }
    let m = l + (r - l) / 2.0;
    let gm = g(m);
    gm.is_finite() && gm.abs() <= scale
}

/// Which direction of sign change to look for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignChange {
    /// Any sign change (roots of f).
    Any,
    /// From negative to positive (minimizers, scanning f').
    NegToPos,
    /// From positive to negative (maximizers, scanning f').
    PosToNeg,
}

/// Scan `[lo, hi]` on a grid with round endpoints and return small intervals where `g` changes
/// sign. Sign changes that look like vertical asymptotes (|g| larger in the middle) are skipped.
pub fn find_brackets(g: impl Fn(f64) -> f64, lo: f64, hi: f64, kind: SignChange, max: usize) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    if !(lo.is_finite() && hi.is_finite() && lo < hi) {
        return out;
    }
    let step = nice_step((hi - lo) / 120.0);
    let start = (lo / step).floor() as i64;
    let end = (hi / step).ceil() as i64;
    let mut prev: Option<(f64, f64)> = None;
    for i in start..=end {
        let x = i as f64 * step;
        // Clean up values such as 0.30000000000000004.
        let x = (x / step).round() * step;
        let gx = g(x);
        if !gx.is_finite() {
            prev = None;
            continue;
        }
        if gx == 0.0 {
            // A grid point is exactly a root: bracket it with its neighbours.
            let (l, r) = (x - step, x + step);
            let (gl, gr) = (g(l), g(r));
            let ok = match kind {
                SignChange::Any => opposite_signs(gl, gr),
                SignChange::NegToPos => gl < 0.0 && gr > 0.0,
                SignChange::PosToNeg => gl > 0.0 && gr < 0.0,
            };
            if ok {
                out.push((l, r));
                if out.len() >= max {
                    break;
                }
            }
            prev = None;
            continue;
        }
        if let Some((px, pg)) = prev {
            let changes = match kind {
                SignChange::Any => opposite_signs(pg, gx),
                SignChange::NegToPos => pg < 0.0 && gx > 0.0,
                SignChange::PosToNeg => pg > 0.0 && gx < 0.0,
            };
            if changes {
                if looks_like_root(&g, px, x, pg) {
                    out.push((px, x));
                    if out.len() >= max {
                        break;
                    }
                }
            }
        }
        prev = Some((x, gx));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expr;

    fn settings(a: f64, b: f64, tol: f64) -> Settings {
        Settings { a, b, tol, max_iter: 200, rule: StopRule::HalfWidth }
    }

    #[test]
    fn classic_cubic_root() {
        // x^3 - 2x - 5 has its real root at 2.0945514815423265...
        let f = expr::parse("x^3 - 2x - 5").unwrap();
        let r = bisect_root(|x| f.eval(x), settings(2.0, 3.0, 1e-6)).unwrap();
        assert_eq!(r.outcome, Outcome::Converged);
        assert!((r.root - 2.0945514815423265).abs() < 1e-6);
        // Half-width rule: (b - a) / 2^n < tol  =>  n = 20 for width 1, tol 1e-6.
        assert_eq!(r.steps.last().unwrap().k, predicted_iterations(0.5, 1e-6));
        assert_eq!(r.steps.len(), 20);
    }

    #[test]
    fn burden_faires_example() {
        // x^3 + 4x^2 - 10 on [1, 2], root p = 1.365230013...
        let f = expr::parse("x^3 + 4x^2 - 10").unwrap();
        let r = bisect_root(|x| f.eval(x), settings(1.0, 2.0, 1e-4)).unwrap();
        assert!((r.root - 1.365230013414097).abs() < 1e-4);
        let first = r.steps[0];
        assert_eq!((first.a, first.b, first.c), (1.0, 2.0, 1.5));
        assert!(first.fc > 0.0 && first.action == Move::ReplaceB);
        // Every row's interval must still bracket the root.
        for s in &r.steps {
            assert!(s.a <= 1.365230013414097 && 1.365230013414097 <= s.b);
        }
    }

    #[test]
    fn halving_is_exact_and_error_bound_holds() {
        let f = |x: f64| x.cos() - x;
        let root = 0.7390851332151607;
        let r = bisect_root(f, settings(0.0, 1.0, 1e-8)).unwrap();
        for w in r.steps.windows(2) {
            let (p, q) = (w[0], w[1]);
            assert!(((q.b - q.a) - (p.b - p.a) / 2.0).abs() < 1e-15);
        }
        for s in &r.steps {
            assert!((s.c - root).abs() <= s.half_width + 1e-15);
        }
    }

    #[test]
    fn residual_and_relative_rules() {
        let f = |x: f64| x * x - 2.0;
        let mut s = settings(1.0, 2.0, 1e-6);
        s.rule = StopRule::Residual;
        let r = bisect_root(f, s).unwrap();
        assert!(r.f_root.abs() < 1e-6);
        assert!(r.steps[..r.steps.len() - 1].iter().all(|st| st.fc.abs() >= 1e-6));

        s.rule = StopRule::Relative;
        let r = bisect_root(f, s).unwrap();
        assert!(r.steps[0].error.is_none());
        let last = r.steps.last().unwrap();
        assert!(last.error.unwrap() < 1e-6);
        assert!((r.root - 2f64.sqrt()).abs() < 1e-5);
    }

    #[test]
    fn root_errors_and_special_cases() {
        let f = |x: f64| x * x + 1.0;
        assert!(matches!(bisect_root(f, settings(-1.0, 1.0, 1e-3)), Err(BisectError::NoSignChange { .. })));
        assert_eq!(bisect_root(f, settings(1.0, 1.0, 1e-3)), Err(BisectError::BadInterval));
        assert_eq!(bisect_root(f, settings(0.0, 1.0, 0.0)), Err(BisectError::BadTolerance));
        // Root at an endpoint.
        let r = bisect_root(|x| x - 1.0, settings(1.0, 3.0, 1e-3)).unwrap();
        assert_eq!((r.outcome, r.root, r.steps.len()), (Outcome::EndpointA, 1.0, 0));
        // Midpoint hits the root exactly.
        let r = bisect_root(|x| x - 2.0, settings(1.0, 3.0, 1e-3)).unwrap();
        assert_eq!((r.outcome, r.root, r.steps.len()), (Outcome::ExactHit, 2.0, 1));
        // Undefined in the middle (1/x on [-1, 1]).
        assert!(matches!(bisect_root(|x| 1.0 / x, settings(-1.0, 1.0, 1e-3)), Err(BisectError::Undefined { .. })));
        // Asymptote of tan(x) at pi/2 is flagged with a warning.
        let r = bisect_root(|x: f64| x.tan(), settings(1.0, 2.0, 1e-6)).unwrap();
        assert!(!r.warnings.is_empty());
        // Iteration limit.
        let mut s = settings(2.0, 3.0, 1e-12);
        s.max_iter = 5;
        let r = bisect_root(|x| x * x * x - 2.0 * x - 5.0, s).unwrap();
        assert_eq!((r.outcome, r.steps.len()), (Outcome::MaxIterations, 5));
        // Tolerance below double precision.
        let r = bisect_root(|x| x * x - 2.0, settings(1.0, 2.0, 1e-30)).unwrap();
        assert_eq!(r.outcome, Outcome::PrecisionLimit);
    }

    /// Brute-force minimizer by dense sampling, as an independent check.
    fn grid_argmin(f: impl Fn(f64) -> f64, a: f64, b: f64) -> f64 {
        let n = 1_000_000;
        (0..=n)
            .map(|i| a + (b - a) * i as f64 / n as f64)
            .min_by(|x, y| f(*x).partial_cmp(&f(*y)).unwrap())
            .unwrap()
    }

    #[test]
    fn optimization_matches_brute_force() {
        for (src, a, b) in [
            ("x^4 - 14x^3 + 60x^2 - 70x", 0.0, 2.0),
            ("x^2 - 4x + 3", 0.0, 5.0),
            ("(x-1)^2 + e^x", 0.0, 1.0),
            ("x^2 + 54/x", 1.0, 6.0),
            ("e^x - 5x", 0.0, 3.0),
        ] {
            let f = expr::parse(src).unwrap();
            let df = expr::derivative(&f);
            let r = bisect_optimize(|x| f.eval(x), |x| df.eval(x), settings(a, b, 1e-6), Goal::Minimize).unwrap();
            let brute = grid_argmin(|x| f.eval(x), a, b);
            assert!((r.x_star - brute).abs() < 1e-5, "{src}: {} vs {brute}", r.x_star);
            assert_eq!(r.steps.last().unwrap().k, predicted_iterations((b - a) / 2.0, 1e-6), "{src}");
        }
    }

    #[test]
    fn maximization_and_known_values() {
        let f = expr::parse("sin(x)").unwrap();
        let df = expr::derivative(&f);
        let r = bisect_optimize(|x| f.eval(x), |x| df.eval(x), settings(0.0, 3.0, 1e-8), Goal::Maximize).unwrap();
        assert!((r.x_star - std::f64::consts::FRAC_PI_2).abs() < 1e-8);

        let f = expr::parse("x^2 + 54/x").unwrap();
        let df = expr::derivative(&f);
        let r = bisect_optimize(|x| f.eval(x), |x| df.eval(x), settings(1.0, 6.0, 1e-7), Goal::Minimize).unwrap();
        assert!((r.x_star - 3.0).abs() < 1e-7);
        // Every step moved toward the minimizer according to the derivative sign.
        for s in &r.steps {
            assert_eq!(s.action == Move::ReplaceB, s.dx > 0.0);
        }
    }

    #[test]
    fn optimization_bracket_errors() {
        let f = |x: f64| x * x;
        let df = |x: f64| 2.0 * x;
        // Increasing on [1, 3]: minimum not inside.
        assert!(matches!(
            bisect_optimize(f, df, settings(1.0, 3.0, 1e-3), Goal::Minimize),
            Err(BisectError::NotBracketed { .. })
        ));
        // [-1, 1] brackets a minimizer, so maximizing must be refused.
        assert!(matches!(
            bisect_optimize(f, df, settings(-1.0, 1.0, 1e-3), Goal::Maximize),
            Err(BisectError::NotBracketed { .. })
        ));
        // Minimizer exactly at the midpoint.
        let r = bisect_optimize(f, df, settings(-1.0, 1.0, 1e-3), Goal::Minimize).unwrap();
        assert_eq!((r.outcome, r.x_star), (Outcome::ExactHit, 0.0));
        // Stationary point at an endpoint.
        let r = bisect_optimize(f, df, settings(0.0, 1.0, 1e-3), Goal::Minimize).unwrap();
        assert_eq!(r.outcome, Outcome::EndpointA);
    }

    #[test]
    fn predicted_iteration_formula() {
        // n > log2(width / tol)
        assert_eq!(predicted_iterations(1.0, 1e-4), 14); // log2(10^4) = 13.29
        assert_eq!(predicted_iterations(2.0, 1e-3), 11); // log2(2000) = 10.97
        assert_eq!(predicted_iterations(1.0, 0.25), 3); // 1/2^2 = 0.25 is not < 0.25
        assert_eq!(predicted_iterations(1.0, 1.5), 0);
    }

    #[test]
    fn full_width_matches_the_class_workbook() {
        let full_width = |a, b, tol| Settings { rule: StopRule::FullWidth, ..settings(a, b, tol) };

        // Bisection Example 1, row 9.
        let f = expr::parse("x^3 - x^2 - 1").unwrap();
        let root = bisect_root(|x| f.eval(x), full_width(1.0, 2.0, 0.1)).unwrap();
        assert_eq!(root.outcome, Outcome::Converged);
        assert_eq!((root.steps[0].k, root.steps[0].error), (0, Some(1.0)));
        assert_eq!(root.steps[3].error, Some(0.125));
        let last = root.steps.last().unwrap();
        assert_eq!((last.k, last.c, last.error), (4, 1.46875, Some(0.0625)));

        // Bisection (Min) Example 5, row 17.
        let f = expr::parse("x^4 - 14x^3 + 60x^2 - 70x").unwrap();
        let df = expr::derivative(&f);
        let optimum = bisect_optimize(
            |x| f.eval(x), |x| df.eval(x), full_width(0.0, 2.0, 0.001), Goal::Minimize,
        ).unwrap();
        assert_eq!(optimum.outcome, Outcome::Converged);
        assert_eq!((optimum.steps[0].k, optimum.steps[0].error), (0, Some(2.0)));
        let last = optimum.steps.last().unwrap();
        assert_eq!((last.k, last.x, last.error), (11, 0.78076171875, Some(0.0009765625)));

        let strict = bisect_root(|x| x - 0.3, full_width(0.0, 1.0, 0.25)).unwrap();
        assert_eq!(strict.steps[2].error, Some(0.25));
        assert_eq!(strict.steps.last().unwrap().k, 3);
    }

    #[test]
    fn bracket_finder() {
        let f = |x: f64| (x - 1.0) * (x + 2.0) * (x - 3.5);
        let found = find_brackets(f, -5.0, 5.0, SignChange::Any, 10);
        assert_eq!(found.len(), 3);
        for root in [-2.0, 1.0, 3.5] {
            assert!(found.iter().any(|(l, r)| *l <= root && root <= *r), "{root} not bracketed: {found:?}");
        }
        // tan(x) on [1, 2] has an asymptote, not a root.
        assert!(find_brackets(|x: f64| x.tan(), 1.0, 2.0, SignChange::Any, 10).is_empty());
        // Minimizers of x^2 - 4x: f' = 2x - 4 changes from - to + at 2.
        let mins = find_brackets(|x| 2.0 * x - 4.0, 0.0, 5.0, SignChange::NegToPos, 10);
        assert_eq!(mins.len(), 1);
        assert!(find_brackets(|x| 2.0 * x - 4.0, 0.0, 5.0, SignChange::PosToNeg, 10).is_empty());
    }
}
