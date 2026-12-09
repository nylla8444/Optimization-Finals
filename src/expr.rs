//! A small math-expression engine for functions of one variable `x`.
//!
//! * Tokenizer + recursive-descent parser (supports implicit multiplication such as `2x^2`
//!   or `3(x + 1)`, unicode operators, and superscripts `x²`, `x³`).
//! * Evaluation of the resulting syntax tree.
//! * Symbolic differentiation with light algebraic simplification, used by the
//!   bisection method for optimization (which needs the sign of `f'(x)`).
//! * Pretty printing back to readable text.

use std::fmt;

/// Built-in functions that the user can call, e.g. `sin(x)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Func {
    Sin,
    Cos,
    Tan,
    Sec,
    Csc,
    Cot,
    Asin,
    Acos,
    Atan,
    Sinh,
    Cosh,
    Tanh,
    Exp,
    Ln,
    Log10,
    Log2,
    Sqrt,
    Cbrt,
    Abs,
    Sign,
}

impl Func {
    fn from_name(name: &str) -> Option<Func> {
        use Func::*;
        Some(match name {
            "sin" => Sin,
            "cos" => Cos,
            "tan" => Tan,
            "sec" => Sec,
            "csc" => Csc,
            "cot" => Cot,
            "asin" | "arcsin" => Asin,
            "acos" | "arccos" => Acos,
            "atan" | "arctan" => Atan,
            "sinh" => Sinh,
            "cosh" => Cosh,
            "tanh" => Tanh,
            "exp" => Exp,
            "ln" => Ln,
            "log" | "log10" => Log10,
            "log2" => Log2,
            "sqrt" => Sqrt,
            "cbrt" => Cbrt,
            "abs" => Abs,
            "sign" | "sgn" => Sign,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        use Func::*;
        match self {
            Sin => "sin",
            Cos => "cos",
            Tan => "tan",
            Sec => "sec",
            Csc => "csc",
            Cot => "cot",
            Asin => "asin",
            Acos => "acos",
            Atan => "atan",
            Sinh => "sinh",
            Cosh => "cosh",
            Tanh => "tanh",
            Exp => "exp",
            Ln => "ln",
            Log10 => "log",
            Log2 => "log2",
            Sqrt => "sqrt",
            Cbrt => "cbrt",
            Abs => "abs",
            Sign => "sign",
        }
    }

    pub fn apply(self, v: f64) -> f64 {
        use Func::*;
        match self {
            Sin => v.sin(),
            Cos => v.cos(),
            Tan => v.tan(),
            Sec => 1.0 / v.cos(),
            Csc => 1.0 / v.sin(),
            Cot => v.cos() / v.sin(),
            Asin => v.asin(),
            Acos => v.acos(),
            Atan => v.atan(),
            Sinh => v.sinh(),
            Cosh => v.cosh(),
            Tanh => v.tanh(),
            Exp => v.exp(),
            Ln => v.ln(),
            Log10 => v.log10(),
            Log2 => v.log2(),
            Sqrt => v.sqrt(),
            Cbrt => v.cbrt(),
            Abs => v.abs(),
            Sign => {
                if v > 0.0 {
                    1.0
                } else if v < 0.0 {
                    -1.0
                } else if v == 0.0 {
                    0.0
                } else {
                    f64::NAN
                }
            }
        }
    }
}

/// Named mathematical constants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Constant {
    Pi,
    E,
}

impl Constant {
    pub fn value(self) -> f64 {
        match self {
            Constant::Pi => std::f64::consts::PI,
            Constant::E => std::f64::consts::E,
        }
    }
}

/// Syntax tree of an expression in `x`.
#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Num(f64),
    Const(Constant),
    X,
    Neg(Box<Expr>),
    Add(Box<Expr>, Box<Expr>),
    Sub(Box<Expr>, Box<Expr>),
    Mul(Box<Expr>, Box<Expr>),
    Div(Box<Expr>, Box<Expr>),
    Pow(Box<Expr>, Box<Expr>),
    Call(Func, Box<Expr>),
}

/// A parse error with the (character) position where it happened.
#[derive(Debug, Clone, PartialEq)]
pub struct ParseError {
    pub message: String,
    pub position: usize,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (at character {})", self.message, self.position + 1)
    }
}

impl std::error::Error for ParseError {}

// ---------------------------------------------------------------------------
// Tokenizer
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(f64),
    Ident(String),
    Plus,
    Minus,
    Star,
    Slash,
    Caret,
    LParen,
    RParen,
    End,
}

impl Tok {
    fn describe(&self) -> String {
        match self {
            Tok::Num(v) => format!("number {v}"),
            Tok::Ident(s) => format!("'{s}'"),
            Tok::Plus => "'+'".into(),
            Tok::Minus => "'-'".into(),
            Tok::Star => "'*'".into(),
            Tok::Slash => "'/'".into(),
            Tok::Caret => "'^'".into(),
            Tok::LParen => "'('".into(),
            Tok::RParen => "')'".into(),
            Tok::End => "end of input".into(),
        }
    }
}

/// Names that may appear glued together, e.g. `xe^x` or `2pix`. Longest match wins.
const KNOWN_NAMES: &[&str] = &[
    "arcsin", "arccos", "arctan", "log10", "log2", "asin", "acos", "atan", "sinh", "cosh", "tanh",
    "sqrt", "cbrt", "sign", "sin", "cos", "tan", "sec", "csc", "cot", "exp", "log", "abs", "sgn",
    "ln", "pi", "π", "e", "x",
];

fn split_identifier(word: &str, start: usize) -> Result<Vec<(Tok, usize)>, ParseError> {
    let chars: Vec<char> = word.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let rest: String = chars[i..].iter().collect();
        let found = KNOWN_NAMES
            .iter()
            .filter(|name| rest.starts_with(**name))
            .max_by_key(|name| name.chars().count());
        match found {
            Some(name) => {
                out.push((Tok::Ident((*name).to_string()), start + i));
                i += name.chars().count();
            }
            None => {
                let message = if chars.len() == 1 {
                    format!("Unknown variable '{word}'. Use x as the variable")
                } else {
                    format!("Unknown name '{word}'")
                };
                return Err(ParseError { message, position: start });
            }
        }
    }
    Ok(out)
}

fn tokenize(input: &str) -> Result<Vec<(Tok, usize)>, ParseError> {
    let chars: Vec<char> = input.chars().collect();
    let mut toks = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        let start = i;
        if c.is_ascii_digit() || (c == '.' && chars.get(i + 1).is_some_and(|d| d.is_ascii_digit())) {
            let mut s = String::new();
            let mut seen_dot = false;
            while i < chars.len() && (chars[i].is_ascii_digit() || (chars[i] == '.' && !seen_dot)) {
                if chars[i] == '.' {
                    seen_dot = true;
                }
                s.push(chars[i]);
                i += 1;
            }
            // Scientific notation: 1e-6, 2.5E3. Only when digits follow, so `2e^x` stays 2·e^x.
            if i < chars.len() && (chars[i] == 'e' || chars[i] == 'E') {
                let mut j = i + 1;
                if j < chars.len() && (chars[j] == '+' || chars[j] == '-') {
                    j += 1;
                }
                if j < chars.len() && chars[j].is_ascii_digit() {
                    s.push('e');
                    s.extend(&chars[i + 1..j]);
                    i = j;
                    while i < chars.len() && chars[i].is_ascii_digit() {
                        s.push(chars[i]);
                        i += 1;
                    }
                }
            }
            let v: f64 = s.parse().map_err(|_| ParseError {
                message: format!("Invalid number '{s}'"),
                position: start,
            })?;
            toks.push((Tok::Num(v), start));
            continue;
        }
        if c.is_alphabetic() {
            let mut word = String::new();
            while i < chars.len() && chars[i].is_alphabetic() {
                word.extend(chars[i].to_lowercase());
                i += 1;
            }
            // log10 / log2 carry digits in their name.
            if word.ends_with("log") {
                for suffix in ["10", "2"] {
                    let n = suffix.len();
                    if i + n <= chars.len() && chars[i..i + n].iter().collect::<String>() == suffix {
                        word.push_str(suffix);
                        i += n;
                        break;
                    }
                }
            }
            toks.extend(split_identifier(&word, start)?);
            continue;
        }
        let tok = match c {
            '+' => Tok::Plus,
            '-' | '\u{2212}' | '\u{2013}' => Tok::Minus,
            '*' if chars.get(i + 1) == Some(&'*') => {
                i += 1;
                Tok::Caret
            }
            '*' | '\u{00D7}' | '\u{00B7}' | '\u{22C5}' => Tok::Star,
            '/' | '\u{00F7}' => Tok::Slash,
            '^' => Tok::Caret,
            '(' | '[' | '{' => Tok::LParen,
            ')' | ']' | '}' => Tok::RParen,
            '\u{00B2}' | '\u{00B3}' => {
                toks.push((Tok::Caret, start));
                toks.push((Tok::Num(if c == '\u{00B2}' { 2.0 } else { 3.0 }), start));
                i += 1;
                continue;
            }
            ',' => {
                return Err(ParseError {
                    message: "Commas are not allowed. Use '.' for decimals, e.g. 2.5".into(),
                    position: start,
                });
            }
            '=' => {
                return Err(ParseError {
                    message: "Type only the right-hand side, e.g. x^2 - 2 (no '=')".into(),
                    position: start,
                });
            }
            other => {
                return Err(ParseError {
                    message: format!("Unexpected character '{other}'"),
                    position: start,
                });
            }
        };
        toks.push((tok, start));
        i += 1;
    }
    toks.push((Tok::End, chars.len()));
    Ok(toks)
}

// ---------------------------------------------------------------------------
// Parser
// ---------------------------------------------------------------------------

struct Parser {
    toks: Vec<(Tok, usize)>,
    i: usize,
}

impl Parser {
    fn peek(&self) -> &Tok {
        &self.toks[self.i].0
    }

    fn pos(&self) -> usize {
        self.toks[self.i].1
    }

    fn next(&mut self) -> Tok {
        let t = self.toks[self.i].0.clone();
        if self.i + 1 < self.toks.len() {
            self.i += 1;
        }
        t
    }

    fn error<T>(&self, message: impl Into<String>) -> Result<T, ParseError> {
        Err(ParseError { message: message.into(), position: self.pos() })
    }

    /// expr := term (('+' | '-') term)*
    fn expr(&mut self) -> Result<Expr, ParseError> {
        let mut lhs = self.term()?;
        loop {
            match self.peek() {
                Tok::Plus => {
                    self.next();
                    let rhs = self.term()?;
                    lhs = Expr::Add(Box::new(lhs), Box::new(rhs));
                }
                Tok::Minus => {
                    self.next();
                    let rhs = self.term()?;
                    lhs = Expr::Sub(Box::new(lhs), Box::new(rhs));
                }
                _ => return Ok(lhs),
            }
        }
    }

    /// term := unary (('*' | '/') unary | <implicit> power)*
    fn term(&mut self) -> Result<Expr, ParseError> {
        let mut lhs = self.unary()?;
        loop {
            match self.peek() {
                Tok::Star => {
                    self.next();
                    let rhs = self.unary()?;
                    lhs = Expr::Mul(Box::new(lhs), Box::new(rhs));
                }
                Tok::Slash => {
                    self.next();
                    let rhs = self.unary()?;
                    lhs = Expr::Div(Box::new(lhs), Box::new(rhs));
                }
                // Implicit multiplication: 2x, x(x+1), (x-1)(x+1), 3sin(x) ...
                Tok::Num(_) | Tok::Ident(_) | Tok::LParen => {
                    let rhs = self.power()?;
                    lhs = Expr::Mul(Box::new(lhs), Box::new(rhs));
                }
                _ => return Ok(lhs),
            }
        }
    }

    /// unary := ('-' | '+') unary | power
    fn unary(&mut self) -> Result<Expr, ParseError> {
        match self.peek() {
            Tok::Minus => {
                self.next();
                Ok(Expr::Neg(Box::new(self.unary()?)))
            }
            Tok::Plus => {
                self.next();
                self.unary()
            }
            _ => self.power(),
        }
    }

    /// power := primary ('^' unary)?      (right associative: 2^3^2 = 2^(3^2))
    fn power(&mut self) -> Result<Expr, ParseError> {
        let base = self.primary()?;
        if *self.peek() == Tok::Caret {
            self.next();
            let exponent = self.unary()?;
            return Ok(Expr::Pow(Box::new(base), Box::new(exponent)));
        }
        Ok(base)
    }

    fn primary(&mut self) -> Result<Expr, ParseError> {
        let pos = self.pos();
        match self.next() {
            Tok::Num(v) => Ok(Expr::Num(v)),
            Tok::Ident(name) => match name.as_str() {
                "x" => Ok(Expr::X),
                "pi" | "π" => Ok(Expr::Const(Constant::Pi)),
                "e" => Ok(Expr::Const(Constant::E)),
                _ => {
                    let func = Func::from_name(&name).expect("tokenizer only emits known names");
                    if *self.peek() != Tok::LParen {
                        return self.error(format!(
                            "'{name}' needs parentheses around its input, e.g. {name}(x)"
                        ));
                    }
                    self.next();
                    let arg = self.expr()?;
                    if *self.peek() != Tok::RParen {
                        return self.error(format!("Missing ')' to close {name}("));
                    }
                    self.next();
                    Ok(Expr::Call(func, Box::new(arg)))
                }
            },
            Tok::LParen => {
                let inner = self.expr()?;
                if *self.peek() != Tok::RParen {
                    return self.error("Missing ')'");
                }
                self.next();
                Ok(inner)
            }
            Tok::End => Err(ParseError {
                message: "The expression ends too early".into(),
                position: pos,
            }),
            other => Err(ParseError {
                message: format!("Unexpected {}", other.describe()),
                position: pos,
            }),
        }
    }
}

/// Parse a function of `x`, e.g. `"x^3 - 2x - 5"` or `"e^x - 3x"`.
pub fn parse(input: &str) -> Result<Expr, ParseError> {
    if input.trim().is_empty() {
        return Err(ParseError { message: "Type a function of x".into(), position: 0 });
    }
    let toks = tokenize(input)?;
    let mut p = Parser { toks, i: 0 };
    let e = p.expr()?;
    if *p.peek() != Tok::End {
        let what = p.peek().describe();
        return p.error(format!("Unexpected {what}"));
    }
    Ok(e)
}

/// Parse and evaluate a constant expression such as `"0.0001"`, `"1e-6"`, `"pi/2"` or `"-sqrt(2)"`.
pub fn parse_number(input: &str) -> Result<f64, String> {
    let e = parse(input).map_err(|e| {
        if input.trim().is_empty() { "Enter a number".to_string() } else { e.to_string() }
    })?;
    if e.contains_x() {
        return Err("Must be a number (x is not allowed here)".into());
    }
    let v = e.eval(0.0);
    if v.is_finite() { Ok(v) } else { Err("Not a finite number".into()) }
}

// ---------------------------------------------------------------------------
// Evaluation
// ---------------------------------------------------------------------------

impl Expr {
    pub fn eval(&self, x: f64) -> f64 {
        match self {
            Expr::Num(v) => *v,
            Expr::Const(c) => c.value(),
            Expr::X => x,
            Expr::Neg(a) => -a.eval(x),
            Expr::Add(a, b) => a.eval(x) + b.eval(x),
            Expr::Sub(a, b) => a.eval(x) - b.eval(x),
            Expr::Mul(a, b) => a.eval(x) * b.eval(x),
            Expr::Div(a, b) => a.eval(x) / b.eval(x),
            Expr::Pow(a, b) => pow_f64(a.eval(x), b.eval(x)),
            Expr::Call(f, a) => f.apply(a.eval(x)),
        }
    }

    pub fn contains_x(&self) -> bool {
        match self {
            Expr::Num(_) | Expr::Const(_) => false,
            Expr::X => true,
            Expr::Neg(a) | Expr::Call(_, a) => a.contains_x(),
            Expr::Add(a, b) | Expr::Sub(a, b) | Expr::Mul(a, b) | Expr::Div(a, b) | Expr::Pow(a, b) => {
                a.contains_x() || b.contains_x()
            }
        }
    }

    /// Build `a_n x^n + ... + a_1 x + a_0` from coefficients given as `[a_0, a_1, ..., a_n]`.
    pub fn polynomial(coeffs_low_to_high: &[f64]) -> Expr {
        let mut acc: Option<Expr> = None;
        for (power, &c) in coeffs_low_to_high.iter().enumerate().rev() {
            if c == 0.0 {
                continue;
            }
            let monomial = |c: f64| -> Expr {
                let xp = match power {
                    0 => return Expr::Num(c),
                    1 => Expr::X,
                    p => Expr::Pow(Box::new(Expr::X), Box::new(Expr::Num(p as f64))),
                };
                if c == 1.0 { xp } else { Expr::Mul(Box::new(Expr::Num(c)), Box::new(xp)) }
            };
            acc = Some(match acc {
                None => {
                    if c < 0.0 { Expr::Neg(Box::new(monomial(-c))) } else { monomial(c) }
                }
                Some(prev) => {
                    if c < 0.0 {
                        Expr::Sub(Box::new(prev), Box::new(monomial(-c)))
                    } else {
                        Expr::Add(Box::new(prev), Box::new(monomial(c)))
                    }
                }
            });
        }
        acc.unwrap_or(Expr::Num(0.0))
    }
}

/// `a^b` that also handles odd roots of negative numbers, e.g. (-8)^(1/3) = -2.
fn pow_f64(a: f64, b: f64) -> f64 {
    let r = a.powf(b);
    if r.is_nan() && a < 0.0 && b.is_finite() && b != 0.0 {
        // b = p/q with odd q?  Check q = 1/b for small odd integers.
        let inv = 1.0 / b;
        let q = inv.round();
        if (inv - q).abs() < 1e-12 && (q as i64) % 2 != 0 {
            return -(-a).powf(b);
        }
    }
    r
}

// ---------------------------------------------------------------------------
// Smart constructors (simplify while building)
// ---------------------------------------------------------------------------

fn is_num(e: &Expr, v: f64) -> bool {
    matches!(e, Expr::Num(n) if *n == v)
}

/// Fold a numeric result only if it prints compactly (keeps 1/3 as a fraction).
fn nice(v: f64) -> Option<f64> {
    if !v.is_finite() {
        return None;
    }
    if v.fract() == 0.0 || format!("{v}").len() <= 8 { Some(v) } else { None }
}

pub fn neg(a: Expr) -> Expr {
    match a {
        Expr::Num(v) => Expr::Num(-v),
        Expr::Neg(inner) => *inner,
        Expr::Sub(x, y) => sub(*y, *x),
        Expr::Mul(c, r) if matches!(*c, Expr::Num(_)) => {
            let Expr::Num(v) = *c else { unreachable!() };
            mul(Expr::Num(-v), *r)
        }
        other => Expr::Neg(Box::new(other)),
    }
}

pub fn add(a: Expr, b: Expr) -> Expr {
    match (a, b) {
        (Expr::Num(x), Expr::Num(y)) => Expr::Num(x + y),
        (a, b) if is_num(&a, 0.0) => b,
        (a, b) if is_num(&b, 0.0) => a,
        (a, Expr::Neg(y)) => sub(a, *y),
        (a, Expr::Num(y)) if y < 0.0 => sub(a, Expr::Num(-y)),
        (a, Expr::Mul(c, r)) if matches!(*c, Expr::Num(v) if v < 0.0) => {
            let Expr::Num(v) = *c else { unreachable!() };
            sub(a, mul(Expr::Num(-v), *r))
        }
        (Expr::Neg(x), b) => sub(b, *x),
        (a, b) => Expr::Add(Box::new(a), Box::new(b)),
    }
}

pub fn sub(a: Expr, b: Expr) -> Expr {
    match (a, b) {
        (Expr::Num(x), Expr::Num(y)) => Expr::Num(x - y),
        (a, b) if is_num(&b, 0.0) => a,
        (a, b) if is_num(&a, 0.0) => neg(b),
        (a, Expr::Neg(y)) => add(a, *y),
        (a, Expr::Num(y)) if y < 0.0 => add(a, Expr::Num(-y)),
        (a, Expr::Mul(c, r)) if matches!(*c, Expr::Num(v) if v < 0.0) => {
            let Expr::Num(v) = *c else { unreachable!() };
            add(a, mul(Expr::Num(-v), *r))
        }
        (a, b) if a == b => Expr::Num(0.0),
        (a, b) => Expr::Sub(Box::new(a), Box::new(b)),
    }
}

pub fn mul(a: Expr, b: Expr) -> Expr {
    match (a, b) {
        (Expr::Num(x), Expr::Num(y)) => Expr::Num(x * y),
        (a, b) if is_num(&a, 0.0) || is_num(&b, 0.0) => Expr::Num(0.0),
        (a, b) if is_num(&a, 1.0) => b,
        (a, b) if is_num(&b, 1.0) => a,
        (a, b) if is_num(&a, -1.0) => neg(b),
        (a, b) if is_num(&b, -1.0) => neg(a),
        (a, Expr::Num(y)) => mul(Expr::Num(y), a),
        (Expr::Neg(x), b) => neg(mul(*x, b)),
        (a, Expr::Neg(y)) => neg(mul(a, *y)),
        (Expr::Num(x), Expr::Mul(c, r)) if matches!(*c, Expr::Num(_)) => {
            let Expr::Num(y) = *c else { unreachable!() };
            mul(Expr::Num(x * y), *r)
        }
        (a, b) if a == b => pow(a, Expr::Num(2.0)),
        (a, b) => Expr::Mul(Box::new(a), Box::new(b)),
    }
}

pub fn div(a: Expr, b: Expr) -> Expr {
    match (a, b) {
        (Expr::Num(x), Expr::Num(y)) if y != 0.0 && nice(x / y).is_some() => Expr::Num(x / y),
        (a, _) if is_num(&a, 0.0) => Expr::Num(0.0),
        (a, b) if is_num(&b, 1.0) => a,
        (a, b) if is_num(&b, -1.0) => neg(a),
        (Expr::Neg(x), b) => neg(div(*x, b)),
        (a, Expr::Neg(y)) => neg(div(a, *y)),
        (a, b) if a == b => Expr::Num(1.0),
        (a, b) => Expr::Div(Box::new(a), Box::new(b)),
    }
}

pub fn pow(a: Expr, b: Expr) -> Expr {
    match (a, b) {
        (_, b) if is_num(&b, 0.0) => Expr::Num(1.0),
        (a, b) if is_num(&b, 1.0) => a,
        (a, _) if is_num(&a, 1.0) => Expr::Num(1.0),
        (Expr::Num(x), Expr::Num(y)) if nice(pow_f64(x, y)).is_some() => Expr::Num(pow_f64(x, y)),
        (Expr::Pow(base, e1), Expr::Num(e2))
            if matches!(*e1, Expr::Num(v) if v.fract() == 0.0) && e2.fract() == 0.0 =>
        {
            let Expr::Num(e1) = *e1 else { unreachable!() };
            pow(*base, Expr::Num(e1 * e2))
        }
        (a, b) => Expr::Pow(Box::new(a), Box::new(b)),
    }
}

pub fn call(f: Func, a: Expr) -> Expr {
    if f == Func::Ln && a == Expr::Const(Constant::E) {
        return Expr::Num(1.0);
    }
    if let Expr::Num(v) = a {
        let r = f.apply(v);
        if r.is_finite() && r.fract() == 0.0 {
            return Expr::Num(r);
        }
    }
    Expr::Call(f, Box::new(a))
}

/// Re-build an expression bottom-up with the smart constructors.
pub fn simplify(e: &Expr) -> Expr {
    match e {
        Expr::Num(_) | Expr::Const(_) | Expr::X => e.clone(),
        Expr::Neg(a) => neg(simplify(a)),
        Expr::Add(a, b) => add(simplify(a), simplify(b)),
        Expr::Sub(a, b) => sub(simplify(a), simplify(b)),
        Expr::Mul(a, b) => mul(simplify(a), simplify(b)),
        Expr::Div(a, b) => div(simplify(a), simplify(b)),
        Expr::Pow(a, b) => pow(simplify(a), simplify(b)),
        Expr::Call(f, a) => call(*f, simplify(a)),
    }
}

// ---------------------------------------------------------------------------
// Symbolic derivative
// ---------------------------------------------------------------------------

fn n(v: f64) -> Expr {
    Expr::Num(v)
}

/// Multiply by the inner derivative, keeping a constant factor in front (2cos(2x), not cos(2x)*2).
fn chain(inner_derivative: Expr, outer: Expr) -> Expr {
    mul(inner_derivative, outer)
}

/// d/dx of an expression, simplified.
pub fn derivative(e: &Expr) -> Expr {
    use Func::*;
    match e {
        Expr::Num(_) | Expr::Const(_) => n(0.0),
        Expr::X => n(1.0),
        Expr::Neg(a) => neg(derivative(a)),
        Expr::Add(a, b) => add(derivative(a), derivative(b)),
        Expr::Sub(a, b) => sub(derivative(a), derivative(b)),
        Expr::Mul(a, b) => {
            let (a, b) = (simplify(a), simplify(b));
            if !a.contains_x() {
                mul(a, derivative(&b))
            } else if !b.contains_x() {
                mul(b, derivative(&a))
            } else {
                add(mul(derivative(&a), b.clone()), mul(a.clone(), derivative(&b)))
            }
        }
        Expr::Div(a, b) => {
            let (a, b) = (simplify(a), simplify(b));
            if !b.contains_x() {
                div(derivative(&a), b)
            } else if !a.contains_x() {
                neg(div(mul(a, derivative(&b)), pow(b, n(2.0))))
            } else {
                div(
                    sub(mul(derivative(&a), b.clone()), mul(a.clone(), derivative(&b))),
                    pow(b, n(2.0)),
                )
            }
        }
        Expr::Pow(u, v) => {
            let (u, v) = (simplify(u), simplify(v));
            match (u.contains_x(), v.contains_x()) {
                (false, false) => n(0.0),
                // Power rule: d(u^c) = c u^(c-1) u'
                (true, false) => {
                    let du = derivative(&u);
                    let lowered = pow(u, sub(v.clone(), n(1.0)));
                    if matches!(du, Expr::Num(_)) {
                        mul(mul(v, du), lowered)
                    } else {
                        mul(du, mul(v, lowered))
                    }
                }
                // Exponential rule: d(c^v) = c^v ln(c) v'
                (false, true) => {
                    let dv = derivative(&v);
                    let ln_c = call(Ln, u.clone());
                    chain(dv, mul(ln_c, pow(u, v)))
                }
                // General: d(u^v) = u^v (v' ln u + v u'/u)
                (true, true) => {
                    let du = derivative(&u);
                    let dv = derivative(&v);
                    mul(
                        pow(u.clone(), v.clone()),
                        add(mul(dv, call(Ln, u.clone())), div(mul(v, du), u)),
                    )
                }
            }
        }
        Expr::Call(f, u) => {
            let u = simplify(u);
            let du = derivative(&u);
            if is_num(&du, 0.0) {
                return n(0.0);
            }
            let c = |g: Func| call(g, u.clone());
            match f {
                Sin => chain(du, c(Cos)),
                Cos => neg(chain(du, c(Sin))),
                Tan => chain(du, pow(c(Sec), n(2.0))),
                Sec => chain(du, mul(c(Sec), c(Tan))),
                Csc => neg(chain(du, mul(c(Csc), c(Cot)))),
                Cot => neg(chain(du, pow(c(Csc), n(2.0)))),
                Asin => div(du, call(Sqrt, sub(n(1.0), pow(u.clone(), n(2.0))))),
                Acos => neg(div(du, call(Sqrt, sub(n(1.0), pow(u.clone(), n(2.0)))))),
                Atan => div(du, add(n(1.0), pow(u.clone(), n(2.0)))),
                Sinh => chain(du, c(Cosh)),
                Cosh => chain(du, c(Sinh)),
                Tanh => chain(du, sub(n(1.0), pow(c(Tanh), n(2.0)))),
                Exp => chain(du, c(Exp)),
                Ln => div(du, u),
                Log10 => div(du, mul(u, call(Ln, n(10.0)))),
                Log2 => div(du, mul(u, call(Ln, n(2.0)))),
                Sqrt => div(du, mul(n(2.0), c(Sqrt))),
                Cbrt => div(du, mul(n(3.0), pow(c(Cbrt), n(2.0)))),
                Abs => chain(du, c(Sign)),
                Sign => n(0.0),
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Pretty printing
// ---------------------------------------------------------------------------

const P_ADD: u8 = 1;
const P_MUL: u8 = 2;
const P_NEG: u8 = 3;
const P_POW: u8 = 4;
const P_ATOM: u8 = 5;

fn precedence(e: &Expr) -> u8 {
    match e {
        Expr::Num(v) if *v < 0.0 => P_NEG,
        Expr::Num(_) | Expr::Const(_) | Expr::X | Expr::Call(..) => P_ATOM,
        Expr::Neg(_) => P_NEG,
        Expr::Add(..) | Expr::Sub(..) => P_ADD,
        Expr::Mul(..) | Expr::Div(..) => P_MUL,
        Expr::Pow(..) => P_POW,
    }
}

pub fn format_number(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{v:.0}")
    } else if v != 0.0 && (v.abs() < 1e-4 || v.abs() >= 1e15) {
        format!("{v:e}")
    } else {
        format!("{v}")
    }
}

fn wrap(e: &Expr, cond: bool) -> String {
    if cond { format!("({e})") } else { e.to_string() }
}

/// Does the printed form start with a minus sign?
fn starts_negative(e: &Expr) -> bool {
    match e {
        Expr::Num(v) => *v < 0.0,
        Expr::Neg(_) => true,
        Expr::Mul(a, _) | Expr::Div(a, _) | Expr::Add(a, _) | Expr::Sub(a, _) => starts_negative(a),
        _ => false,
    }
}

/// Can `coefficient * e` be written by juxtaposition, like `3x`, `2sin(x)` or `5(x + 1)`?
fn juxtaposable(e: &Expr) -> bool {
    match e {
        Expr::X | Expr::Const(_) | Expr::Call(..) => true,
        Expr::Pow(base, _) => matches!(**base, Expr::X | Expr::Const(_) | Expr::Call(..)),
        Expr::Mul(a, _) => juxtaposable(a),
        _ => false,
    }
}

impl fmt::Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Expr::Num(v) => write!(f, "{}", format_number(*v)),
            Expr::Const(Constant::Pi) => write!(f, "pi"),
            Expr::Const(Constant::E) => write!(f, "e"),
            Expr::X => write!(f, "x"),
            Expr::Neg(a) => write!(f, "-{}", wrap(a, precedence(a) <= P_ADD || starts_negative(a))),
            Expr::Add(a, b) => match &**b {
                Expr::Neg(inner) => {
                    write!(f, "{a} - {}", wrap(inner, precedence(inner) <= P_ADD || starts_negative(inner)))
                }
                Expr::Num(v) if *v < 0.0 => write!(f, "{a} - {}", format_number(-v)),
                _ => write!(f, "{a} + {}", wrap(b, starts_negative(b))),
            },
            Expr::Sub(a, b) => match &**b {
                Expr::Neg(inner) => write!(f, "{a} + {}", wrap(inner, starts_negative(inner))),
                Expr::Num(v) if *v < 0.0 => write!(f, "{a} + {}", format_number(-v)),
                _ => write!(f, "{a} - {}", wrap(b, precedence(b) <= P_ADD || starts_negative(b))),
            },
            Expr::Mul(a, b) => {
                let left = wrap(a, precedence(a) < P_MUL);
                if matches!(**a, Expr::Num(_)) && juxtaposable(b) {
                    write!(f, "{left}{b}")
                } else if matches!(**a, Expr::Num(_)) && precedence(b) == P_ADD {
                    write!(f, "{left}({b})")
                } else {
                    let right = wrap(b, precedence(b) < P_MUL || starts_negative(b));
                    write!(f, "{left}*{right}")
                }
            }
            Expr::Div(a, b) => {
                let left = wrap(a, precedence(a) < P_MUL);
                let right = wrap(b, precedence(b) <= P_NEG);
                write!(f, "{left}/{right}")
            }
            Expr::Pow(a, b) => {
                let left = wrap(a, precedence(a) < P_ATOM);
                let right = wrap(b, precedence(b) < P_ATOM);
                write!(f, "{left}^{right}")
            }
            Expr::Call(func, a) => write!(f, "{}({a})", func.name()),
        }
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(s: &str, x: f64) -> f64 {
        parse(s).unwrap_or_else(|e| panic!("{s}: {e}")).eval(x)
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() <= 1e-9 * (1.0 + a.abs().max(b.abs()))
    }

    #[test]
    fn precedence_and_implicit_multiplication() {
        assert!(close(ev("x^3 - 2x - 5", 2.0), -1.0));
        assert!(close(ev("2x^2", 3.0), 18.0));
        assert!(close(ev("-x^2", 3.0), -9.0));
        assert!(close(ev("2^-1", 0.0), 0.5));
        assert!(close(ev("2^3^2", 0.0), 512.0));
        assert!(close(ev("x(x+1)", 2.0), 6.0));
        assert!(close(ev("(x-1)(x+1)", 3.0), 8.0));
        assert!(close(ev("3sin(x)", std::f64::consts::FRAC_PI_2), 3.0));
        assert!(close(ev("1/2x", 4.0), 2.0)); // left to right: (1/2)*x
        assert!(close(ev("x²+x³", 2.0), 12.0));
        assert!(close(ev("2 × x − 1", 3.0), 5.0));
        assert!(close(ev("x**2", 5.0), 25.0));
    }

    #[test]
    fn constants_functions_and_scientific_notation() {
        assert!(close(ev("e^x", 1.0), std::f64::consts::E));
        assert!(close(ev("2e^x", 0.0), 2.0)); // 2*e^x, not scientific notation
        assert!(close(ev("3e-2", 0.0), 0.03));
        assert!(close(ev("1E3 + x", 1.0), 1001.0));
        assert!(close(ev("xe^x", 1.0), std::f64::consts::E));
        assert!(close(ev("2pi", 0.0), 2.0 * std::f64::consts::PI));
        assert!(close(ev("sqrt(16) + ln(e) + log(100) + log2(8)", 0.0), 4.0 + 1.0 + 2.0 + 3.0));
        assert!(close(ev("abs(-3) + cbrt(-8)", 0.0), 1.0));
        assert!(close(ev("SIN(X)", 0.5), 0.5f64.sin()));
        assert!(close(ev("(-8)^(1/3)", 0.0), -2.0));
        assert!(close(ev("arctan(1)", 0.0), std::f64::consts::FRAC_PI_4));
    }

    #[test]
    fn parse_errors_are_reported() {
        assert!(parse("").is_err());
        assert!(parse("2+").is_err());
        assert!(parse("(x").is_err());
        assert!(parse("sin x").is_err());
        assert!(parse("foo(x)").is_err());
        assert!(parse("y + 1").is_err());
        assert!(parse("x = 2").is_err());
        assert!(parse("2,5x").is_err());
        assert!(parse("x)").is_err());
    }

    #[test]
    fn parse_number_accepts_constant_expressions() {
        assert_eq!(parse_number("0.0001").unwrap(), 0.0001);
        assert_eq!(parse_number("1e-6").unwrap(), 1e-6);
        assert!(close(parse_number("10^-4").unwrap(), 1e-4));
        assert!(close(parse_number("pi/2").unwrap(), std::f64::consts::FRAC_PI_2));
        assert!(parse_number("2x").is_err());
        assert!(parse_number("1/0").is_err());
    }

    #[test]
    fn polynomial_builder() {
        // x^3 - 2x - 5
        let p = Expr::polynomial(&[-5.0, -2.0, 0.0, 1.0]);
        assert_eq!(p.to_string(), "x^3 - 2x - 5");
        assert!(close(p.eval(2.0), -1.0));
        let q = Expr::polynomial(&[0.0, 0.0, -3.5]);
        assert_eq!(q.to_string(), "-3.5x^2");
        assert_eq!(Expr::polynomial(&[0.0, 0.0]).to_string(), "0");
        // Round trip: the printed polynomial parses back to the same function.
        let r = parse(&p.to_string()).unwrap();
        assert!(close(r.eval(1.7), p.eval(1.7)));
    }

    #[test]
    fn derivative_of_polynomial_is_readable() {
        let d = derivative(&parse("x^3 - 2x - 5").unwrap());
        assert_eq!(d.to_string(), "3x^2 - 2");
        let d = derivative(&parse("x^4 - 14x^3 + 60x^2 - 70x").unwrap());
        assert_eq!(d.to_string(), "4x^3 - 42x^2 + 120x - 70");
        let d = derivative(&parse("e^x").unwrap());
        assert_eq!(d.to_string(), "e^x");
        let d = derivative(&parse("sin(2x)").unwrap());
        assert_eq!(d.to_string(), "2cos(2x)");
    }

    /// Compare symbolic derivatives with a central finite difference.
    #[test]
    fn derivative_matches_finite_differences() {
        let cases = [
            "x^3 - 2x - 5",
            "sin(x)*cos(x)",
            "e^(x^2)/(1+x^2)",
            "ln(x^2 + 1)",
            "x^x",
            "2^x",
            "sqrt(x^2 + 3)",
            "tan(x/3)",
            "atan(x) + asin(x/3) + acos(x/4)",
            "sinh(x) + cosh(x) + tanh(x)",
            "log(x^2+2) + log2(x^2+1)",
            "1/x + 3/(x^2+1)",
            "cbrt(x+5)",
            "abs(x - 0.3)",
            "sec(x) + csc(x) + cot(x)",
            "-x*e^(-x)",
            "exp(-x^2)",
            "x^4 - 14x^3 + 60x^2 - 70x",
            "(x-1)^2 + e^x",
            "x^2 + 54/x",
        ];
        for s in cases {
            let f = parse(s).unwrap();
            let d = derivative(&f);
            for &x in &[0.4, 0.9, 1.3, 2.1] {
                let h = 1e-6;
                let numeric = (f.eval(x + h) - f.eval(x - h)) / (2.0 * h);
                let symbolic = d.eval(x);
                assert!(
                    (numeric - symbolic).abs() <= 1e-5 * (1.0 + numeric.abs()),
                    "{s}: f'({x}) symbolic {symbolic} ({d}) vs numeric {numeric}"
                );
            }
            // The printed derivative must parse back to the same function.
            let reparsed = parse(&d.to_string()).unwrap_or_else(|e| panic!("{s}: '{d}' {e}"));
            for &x in &[0.4, 1.3] {
                assert!(close(reparsed.eval(x), d.eval(x)), "{s}: reprint of '{d}' differs");
            }
        }
    }

    #[test]
    fn printing_round_trips() {
        for s in [
            "x^3 - 2x - 5",
            "-(x+1)^2",
            "x - (x - 1)",
            "2/(3x)",
            "(x^2)^3",
            "e^(-x)",
            "x*e^x",
            "-x^2 + 3",
            "sin(x)^2",
            "2^-x",
            "x/(-2)",
        ] {
            let e = parse(s).unwrap();
            let printed = e.to_string();
            let back = parse(&printed).unwrap_or_else(|err| panic!("{s} -> {printed}: {err}"));
            for &x in &[0.3, 1.7, 2.5] {
                assert!(close(back.eval(x), e.eval(x)), "{s} printed as {printed}");
            }
        }
    }
}
