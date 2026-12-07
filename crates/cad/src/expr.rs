//! `expr.js` for block parameters: a tokenizer, a recursive-descent parser (nesting capped at 100, input at 1000
//! UTF-16 units) and a tree walker. Units (mm cm m in ft ' " for lengths, deg ° rad for angles) convert after a number;
//! trigonometry is in degrees; comparisons give 1 or 0; every non-finite result is an error.
//!
//! The repository already ports this language once in `cc-part` (`expr.js` is shared by CadCraft and PartCraft), but
//! that port sits at layer L2 and depends on `cc-cad`, so the L1 drawing model cannot use it. The parametric block
//! model (`crate::blockparams`) needs to validate and evaluate formulas while a file is read, before any higher layer
//! exists, so this is the same language at L1: the same grammar, precedence, units, functions, tolerances and English
//! messages as `expr.js`, with no dependency cycle. Formulas are data: nothing is ever `eval`ed.
//!
//! Positions (`pos`) count UTF-16 units, as the JS does.

#[allow(unused_imports)]
use crate::js;

const EPS: f64 = 1e-9;
const D2R: f64 = core::f64::consts::PI / 180.0;

/// The names functions use (`FUNCTION_NAMES`, in the JS table's order).
pub const FUNCTION_NAMES: [&str; 21] = [
    "sin", "cos", "tan", "asin", "acos", "atan", "atan2", "sqrt", "pow", "exp", "ln", "log", "abs", "sign", "ceil", "floor", "int",
    "round", "min", "max", "if",
];
fn function_names() -> &'static [&'static str] {
    &FUNCTION_NAMES
}
/// `(min, max)` arguments of a function.
fn arity(name: &str) -> Option<(usize, usize)> {
    Some(match name {
        "sin" | "cos" | "tan" | "asin" | "acos" | "atan" | "sqrt" | "exp" | "ln" | "log" | "abs" | "sign" | "ceil" | "floor" | "int" => {
            (1, 1)
        }
        "atan2" | "pow" => (2, 2),
        "round" => (1, 2),
        "min" | "max" => (1, 99),
        "if" => (3, 3),
        _ => return None,
    })
}
/// Is this a name `RESERVED` holds (functions, constants, units)?
pub fn reserved(name: &str) -> bool {
    function_names().contains(&name) || matches!(name, "pi" | "mm" | "cm" | "m" | "in" | "ft" | "deg" | "rad")
}
/// `NAME_RE` = /^[A-Za-z_][A-Za-z0-9_]{0,39}$/.
pub fn name_ok(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty()
        && b.len() <= 40
        && b.first().is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_')
        && b.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'_')
}

/// `UNITS[u]`.
fn unit_factor(u: &str) -> f64 {
    match u {
        "cm" => 10.0,
        "m" => 1000.0,
        "in" | "\"" => 25.4,
        "ft" | "'" => 304.8,
        "rad" => 180.0 / core::f64::consts::PI,
        _ => 1.0,
    }
}

/// A parsed expression.
#[derive(Clone, Debug)]
pub enum Ast {
    Num { v: f64, name: Option<&'static str> },
    Var { name: String, pos: usize },
    Neg(Box<Ast>),
    Cmp { op: &'static str, a: Box<Ast>, b: Box<Ast> },
    Bin { op: &'static str, a: Box<Ast>, b: Box<Ast>, pos: Option<usize> },
    Call { name: String, args: Vec<Ast>, pos: usize },
}

/// An expression error: the message and where (UTF-16 position, when known).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExprError {
    pub message: String,
    pub pos: Option<usize>,
}
impl ExprError {
    fn at(message: String, pos: usize) -> Self {
        ExprError { message, pos: Some(pos) }
    }
    fn new(message: String) -> Self {
        ExprError { message, pos: None }
    }
}

#[derive(Clone, Debug)]
enum TokT {
    Num(f64),
    Id(String),
    Op(&'static str),
    End,
}
#[derive(Clone, Debug)]
struct Tok {
    t: TokT,
    pos: usize,
}
impl Tok {
    /// `t.t`.
    fn kind(&self) -> &str {
        match &self.t {
            TokT::Num(_) => "num",
            TokT::Id(_) => "id",
            TokT::Op(o) => o,
            TokT::End => "end",
        }
    }
    /// `t.v ?? t.t` as text.
    fn shown(&self) -> String {
        match &self.t {
            TokT::Num(v) => js::num_to_string(*v),
            TokT::Id(s) => s.clone(),
            TokT::Op(o) => (*o).to_string(),
            TokT::End => "end".into(),
        }
    }
}

fn op_of(c: u16) -> Option<&'static str> {
    Some(match c {
        0x2b => "+",
        0x2d | 0x2212 | 0x2013 => "-",
        0x2a | 0xd7 | 0xb7 => "*",
        0x2f | 0xf7 => "/",
        0x25 => "%",
        0x5e => "^",
        0x28 => "(",
        0x29 => ")",
        0x2c => ",",
        0x3c => "<",
        0x3e => ">",
        0x2264 => "<=",
        0x2265 => ">=",
        0x2260 => "!=",
        _ => return None,
    })
}

fn is_digit(u: Option<&u16>) -> bool {
    u.is_some_and(|c| (0x30..=0x39).contains(c))
}
fn is_id_start(u: Option<&u16>) -> bool {
    u.is_some_and(|c| (0x41..=0x5a).contains(c) || (0x61..=0x7a).contains(c) || *c == 0x5f)
}
fn is_id_char(u: Option<&u16>) -> bool {
    is_id_start(u) || is_digit(u)
}
fn ascii(units: &[u16]) -> String {
    String::from_utf16_lossy(units)
}

fn tokenize(src: &[u16]) -> Result<Vec<Tok>, ExprError> {
    let mut out = Vec::new();
    let mut i = 0usize;
    let n = src.len();
    while i < n {
        let c = src.get(i).copied().unwrap_or(0);
        if char::from_u32(u32::from(c)).is_some_and(js::is_ws) {
            i = i.saturating_add(1);
            continue;
        }
        // number: (\d+(\.\d*)?|\.\d+)([eE][+-]?\d+)?
        let mut j = i;
        let mut ok = false;
        if is_digit(src.get(j)) {
            while is_digit(src.get(j)) {
                j = j.saturating_add(1);
            }
            if src.get(j) == Some(&0x2e) {
                j = j.saturating_add(1);
                while is_digit(src.get(j)) {
                    j = j.saturating_add(1);
                }
            }
            ok = true;
        } else if src.get(j) == Some(&0x2e) && is_digit(src.get(j.saturating_add(1))) {
            j = j.saturating_add(1);
            while is_digit(src.get(j)) {
                j = j.saturating_add(1);
            }
            ok = true;
        }
        if ok {
            if matches!(src.get(j), Some(&0x65 | &0x45)) {
                let mut k = j.saturating_add(1);
                if matches!(src.get(k), Some(&0x2b | &0x2d)) {
                    k = k.saturating_add(1);
                }
                if is_digit(src.get(k)) {
                    while is_digit(src.get(k)) {
                        k = k.saturating_add(1);
                    }
                    j = k;
                }
            }
            let lit = ascii(src.get(i..j).unwrap_or(&[]));
            let mut v = js::str_to_number(&lit);
            let at = i;
            i = j;
            // rest = src.slice(i).replace(/^ (?=[°"'])/, '')
            let mut r = i;
            if src.get(r) == Some(&0x20) && matches!(src.get(r.saturating_add(1)), Some(&0xb0 | &0x22 | &0x27)) {
                r = r.saturating_add(1);
            }
            let unit = unit_at(src, r);
            if let Some((u, len)) = unit {
                v *= unit_factor(u);
                i = r.saturating_add(len);
            }
            out.push(Tok { t: TokT::Num(v), pos: at });
            continue;
        }
        if is_id_start(src.get(i)) {
            let mut k = i;
            while is_id_char(src.get(k)) {
                k = k.saturating_add(1);
            }
            out.push(Tok { t: TokT::Id(ascii(src.get(i..k).unwrap_or(&[]))), pos: i });
            i = k;
            continue;
        }
        let next = src.get(i.saturating_add(1)).copied();
        let two = match (c, next) {
            (0x3c, Some(0x3d)) => Some("<="),
            (0x3e, Some(0x3d)) => Some(">="),
            (0x3d, Some(0x3d)) => Some("=="),
            (0x21, Some(0x3d)) => Some("!="),
            _ => None,
        };
        if let Some(op) = two {
            out.push(Tok { t: TokT::Op(op), pos: i });
            i = i.saturating_add(2);
            continue;
        }
        if let Some(op) = op_of(c) {
            out.push(Tok { t: TokT::Op(op), pos: i });
            i = i.saturating_add(1);
            continue;
        }
        let ch = char::decode_utf16(src.get(i..).unwrap_or(&[]).iter().copied())
            .next()
            .and_then(Result::ok)
            .map_or_else(|| String::from('\u{fffd}'), String::from);
        return Err(ExprError::at(format!("\"{ch}\" is not allowed in an expression."), i));
    }
    out.push(Tok { t: TokT::End, pos: n });
    Ok(out)
}

/// UNIT_RE at `r`: (mm|cm|m|in|ft|deg|rad|°|"|')(?![A-Za-z0-9_]) → (unit, length).
fn unit_at(src: &[u16], r: usize) -> Option<(&'static str, usize)> {
    const ALTS: [(&str, &[u16]); 10] = [
        ("mm", &[0x6d, 0x6d]),
        ("cm", &[0x63, 0x6d]),
        ("m", &[0x6d]),
        ("in", &[0x69, 0x6e]),
        ("ft", &[0x66, 0x74]),
        ("deg", &[0x64, 0x65, 0x67]),
        ("rad", &[0x72, 0x61, 0x64]),
        ("°", &[0xb0]),
        ("\"", &[0x22]),
        ("'", &[0x27]),
    ];
    for (u, w) in ALTS {
        let end = r.saturating_add(w.len());
        if src.get(r..end) == Some(w) && !is_id_char(src.get(end)) {
            return Some((u, w.len()));
        }
    }
    None
}

struct Parser<'a> {
    tk: &'a [Tok],
    i: usize,
    depth: usize,
    allowed: Option<&'a [String]>,
    uses: Vec<String>,
}

impl Parser<'_> {
    fn peek(&self) -> &Tok {
        self.tk.get(self.i).or_else(|| self.tk.last()).unwrap_or(&Tok { t: TokT::End, pos: 0 })
    }
    fn next(&mut self) -> Tok {
        let t = self.peek().clone();
        self.i = self.i.saturating_add(1);
        t
    }
    fn take(&mut self, want: &str) -> Result<Tok, ExprError> {
        let p = self.peek().clone();
        if p.kind() != want {
            return Err(ExprError::at(expected(want, &p), p.pos));
        }
        self.i = self.i.saturating_add(1);
        Ok(p)
    }
    fn deeper(&mut self) -> Result<(), ExprError> {
        self.depth = self.depth.saturating_add(1);
        if self.depth > 100 {
            return Err(ExprError::at("That expression is nested too deeply.".into(), self.peek().pos));
        }
        Ok(())
    }
    fn cond(&mut self) -> Result<Ast, ExprError> {
        let a = self.sum()?;
        if let TokT::Op(op @ ("<" | "<=" | ">" | ">=" | "==" | "!=")) = self.peek().t {
            self.i = self.i.saturating_add(1);
            let b = self.sum()?;
            return Ok(Ast::Cmp { op, a: Box::new(a), b: Box::new(b) });
        }
        Ok(a)
    }
    fn sum(&mut self) -> Result<Ast, ExprError> {
        let mut n = self.term()?;
        while let TokT::Op(op @ ("+" | "-")) = self.peek().t {
            self.i = self.i.saturating_add(1);
            let b = self.term()?;
            n = Ast::Bin { op, a: Box::new(n), b: Box::new(b), pos: None };
        }
        Ok(n)
    }
    fn term(&mut self) -> Result<Ast, ExprError> {
        let mut n = self.power()?;
        while let TokT::Op(op @ ("*" | "/" | "%")) = self.peek().t {
            let pos = self.next().pos;
            let b = self.power()?;
            n = Ast::Bin { op, a: Box::new(n), b: Box::new(b), pos: Some(pos) };
        }
        Ok(n)
    }
    fn power(&mut self) -> Result<Ast, ExprError> {
        let a = self.unary()?;
        if self.peek().kind() != "^" {
            return Ok(a);
        }
        let pos = self.next().pos;
        self.deeper()?;
        let b = self.power();
        self.depth = self.depth.saturating_sub(1);
        Ok(Ast::Bin { op: "^", a: Box::new(a), b: Box::new(b?), pos: Some(pos) })
    }
    fn unary(&mut self) -> Result<Ast, ExprError> {
        self.deeper()?;
        let r = (|| match self.peek().t {
            TokT::Op("-") => {
                self.i = self.i.saturating_add(1);
                let a = self.unary_pow()?;
                Ok(Ast::Neg(Box::new(a)))
            }
            TokT::Op("+") => {
                self.i = self.i.saturating_add(1);
                self.unary_pow()
            }
            _ => self.primary(),
        })();
        self.depth = self.depth.saturating_sub(1);
        r
    }
    fn unary_pow(&mut self) -> Result<Ast, ExprError> {
        let a = self.unary()?;
        if self.peek().kind() != "^" {
            return Ok(a);
        }
        let pos = self.next().pos;
        let b = self.power()?;
        Ok(Ast::Bin { op: "^", a: Box::new(a), b: Box::new(b), pos: Some(pos) })
    }
    fn primary(&mut self) -> Result<Ast, ExprError> {
        let tk = self.peek().clone();
        match &tk.t {
            TokT::Num(v) => {
                self.i = self.i.saturating_add(1);
                Ok(Ast::Num { v: *v, name: None })
            }
            TokT::Op("(") => {
                self.i = self.i.saturating_add(1);
                let n = self.cond()?;
                self.take(")")?;
                Ok(n)
            }
            TokT::Id(v) => {
                self.i = self.i.saturating_add(1);
                if self.peek().kind() == "(" {
                    let name = v.to_lowercase();
                    let Some((mn, mx)) = arity(&name) else {
                        return Err(ExprError::at(format!("\"{v}\" is not a function. Use {}.", function_names().join(", ")), tk.pos));
                    };
                    self.i = self.i.saturating_add(1);
                    let mut args = vec![self.cond()?];
                    while self.peek().kind() == "," {
                        self.i = self.i.saturating_add(1);
                        args.push(self.cond()?);
                    }
                    self.take(")")?;
                    if args.len() < mn || args.len() > mx {
                        let msg = if mn == mx {
                            format!("{name}() takes {mn} values.")
                        } else if mx > 9 {
                            format!("{name}() takes {mn} or more values.")
                        } else {
                            format!("{name}() takes {mn} or {mx} values.")
                        };
                        return Err(ExprError::at(msg, tk.pos));
                    }
                    return Ok(Ast::Call { name, args, pos: tk.pos });
                }
                if v == "pi" {
                    return Ok(Ast::Num { v: core::f64::consts::PI, name: Some("pi") });
                }
                if let Some(allowed) = self.allowed
                    && !allowed.iter().any(|a| a == v)
                {
                    return Err(ExprError::at(format!("There is no parameter called \"{v}\"."), tk.pos));
                }
                if !self.uses.contains(v) {
                    self.uses.push(v.clone());
                }
                Ok(Ast::Var { name: v.clone(), pos: tk.pos })
            }
            TokT::Op(o @ (")" | ",")) => Err(ExprError::at(format!("A value is missing before \"{o}\"."), tk.pos)),
            TokT::End => Err(ExprError::at("The expression ends too soon.".into(), tk.pos)),
            _ => Err(ExprError::at(format!("Unexpected \"{}\".", tk.shown()), tk.pos)),
        }
    }
}

fn expected(want: &str, got: &Tok) -> String {
    if want == ")" {
        return if matches!(got.t, TokT::End) {
            "A \")\" is missing.".to_string()
        } else {
            format!("Expected \")\" before \"{}\".", got.shown())
        };
    }
    format!("Expected \"{want}\".")
}

/// A successful parse.
#[derive(Clone, Debug)]
pub struct Parsed {
    pub ast: Ast,
    pub uses: Vec<String>,
}

/// `parse(src, names)`: names = the variables it may use (None = any name, checked at evaluation).
pub fn parse(src: &str, names: Option<&[String]>) -> Result<Parsed, ExprError> {
    if js::trim(src).is_empty() {
        return Err(ExprError::at("Type a value or an expression, like 40 or width / 2.".into(), 0));
    }
    let units: Vec<u16> = src.encode_utf16().collect();
    if units.len() > 1000 {
        return Err(ExprError::at("That expression is too long (1000 characters at most).".into(), 0));
    }
    let tk = tokenize(&units)?;
    let mut p = Parser { tk: &tk, i: 0, depth: 0, allowed: names, uses: Vec::new() };
    let ast = p.cond()?;
    let pk = p.peek().clone();
    if !matches!(pk.t, TokT::End) {
        let msg = if pk.kind() == ")" {
            "There is a \")\" without its \"(\".".to_string()
        } else {
            format!("Unexpected \"{}\". Is an operator missing?", pk.shown())
        };
        return Err(ExprError::at(msg, pk.pos));
    }
    Ok(Parsed { ast, uses: p.uses })
}

/// `parse(src).ok`.
pub fn parses(src: &str) -> bool {
    parse(src, None).is_ok()
}

/// sin(180) is 1.2e-16 and sin(30) 0.49999999999999994: trig results are kept to 15 digits.
fn clean(x: f64) -> f64 {
    if x.abs() < 1e-15 { 0.0 } else { prec_num(x, 15) }
}

fn fin(x: f64, name: &str) -> Result<f64, ExprError> {
    if x.is_finite() { Ok(x) } else { Err(ExprError::new(format!("{name}() does not give a number there."))) }
}

fn call(name: &str, a: &[f64]) -> Result<f64, ExprError> {
    let x = a.first().copied().unwrap_or(f64::NAN);
    let y = a.get(1).copied().unwrap_or(f64::NAN);
    let e = |m: &str| Err(ExprError::new(m.to_string()));
    Ok(match name {
        "sin" => clean((x * D2R).sin()),
        "cos" => clean((x * D2R).cos()),
        "tan" => {
            let c = (x * D2R).cos();
            if c.abs() < 1e-12 {
                return e("tan() of 90° has no value.");
            }
            clean((x * D2R).tan())
        }
        "asin" => {
            if !(-1.0 - EPS..=1.0 + EPS).contains(&x) {
                return e("asin() takes a value from -1 to 1.");
            }
            js::max(-1.0, js::min(1.0, x)).asin() / D2R
        }
        "acos" => {
            if !(-1.0 - EPS..=1.0 + EPS).contains(&x) {
                return e("acos() takes a value from -1 to 1.");
            }
            js::max(-1.0, js::min(1.0, x)).acos() / D2R
        }
        "atan" => x.atan() / D2R,
        "atan2" => x.atan2(y) / D2R,
        "sqrt" => {
            if x < -EPS {
                return e("sqrt() of a negative number has no value.");
            }
            js::max(0.0, x).sqrt()
        }
        "pow" => fin(x.powf(y), "pow")?,
        "exp" => fin(x.exp(), "exp")?,
        "ln" => {
            if x <= 0.0 {
                return e("ln() takes a number above zero.");
            }
            x.ln()
        }
        "log" => {
            if x <= 0.0 {
                return e("log() takes a number above zero.");
            }
            x.log10()
        }
        "abs" => x.abs(),
        "sign" => js::sign(x),
        "ceil" => (x - EPS * js::max(1.0, x.abs())).ceil(),
        "floor" => (x + EPS * js::max(1.0, x.abs())).floor(),
        "int" => js::max(-0.0, (x + js::sign(x) * EPS * js::max(1.0, x.abs())).trunc()),
        "round" => {
            let d = if a.len() > 1 { y } else { 0.0 };
            if !d.is_finite() || d.fract() != 0.0 || !(0.0..=10.0).contains(&d) {
                return e("round(x, digits) needs whole digits from 0 to 10.");
            }
            let f = 10.0_f64.powf(d);
            let yy = x.abs() * f;
            let r = (yy + 0.5 + EPS * js::max(1.0, yy)).floor();
            (if x < 0.0 { -r } else { r }) / f
        }
        "min" => js::min_of(a.iter().copied()),
        "max" => js::max_of(a.iter().copied()),
        _ => return Err(ExprError::new("Bad expression.".into())),
    })
}

/// Variable values for [`evaluate`]: `Map`/object lookup (None = `undefined` or not a number).
pub trait Values {
    fn get(&self, name: &str) -> Option<f64>;
}
impl Values for [(String, f64)] {
    fn get(&self, name: &str) -> Option<f64> {
        self.iter().find(|(k, _)| k == name).map(|(_, v)| *v)
    }
}
impl Values for Vec<(String, f64)> {
    fn get(&self, name: &str) -> Option<f64> {
        Values::get(self.as_slice(), name)
    }
}
impl Values for () {
    fn get(&self, _name: &str) -> Option<f64> {
        None
    }
}
impl Values for std::collections::HashMap<String, f64> {
    fn get(&self, name: &str) -> Option<f64> {
        std::collections::HashMap::get(self, name).copied()
    }
}

fn ev(n: &Ast, values: &dyn Values) -> Result<f64, ExprError> {
    Ok(match n {
        Ast::Num { v, .. } => *v,
        Ast::Var { name, pos } => match values.get(name) {
            Some(v) if v.is_finite() => v,
            _ => return Err(ExprError::at(format!("{name} has no value."), *pos)),
        },
        Ast::Neg(a) => -ev(a, values)?,
        Ast::Cmp { op, a, b } => {
            let a = ev(a, values)?;
            let b = ev(b, values)?;
            let tol = EPS * js::max(js::max(1.0, a.abs()), b.abs());
            let r = match *op {
                "<" => a < b - tol,
                "<=" => a <= b + tol,
                ">" => a > b + tol,
                ">=" => a >= b - tol,
                "==" => (a - b).abs() <= tol,
                _ => (a - b).abs() > tol,
            };
            if r { 1.0 } else { 0.0 }
        }
        Ast::Bin { op, a, b, pos } => {
            let a = ev(a, values)?;
            let b = ev(b, values)?;
            match *op {
                "+" => a + b,
                "-" => a - b,
                "*" => a * b,
                "^" => {
                    let r = a.powf(b);
                    if !r.is_finite() {
                        return Err(ExprError { message: "That power has no value.".into(), pos: *pos });
                    }
                    r
                }
                _ => {
                    if b == 0.0 {
                        return Err(ExprError { message: "The expression divides by zero.".into(), pos: *pos });
                    }
                    if *op == "/" { a / b } else { a - b * (a / b).floor() }
                }
            }
        }
        Ast::Call { name, args, .. } => {
            if name == "if" {
                let c = ev(args.first().ok_or_else(|| ExprError::new("Bad expression.".into()))?, values)?;
                let pick = if c != 0.0 { args.get(1) } else { args.get(2) };
                return ev(pick.ok_or_else(|| ExprError::new("Bad expression.".into()))?, values);
            }
            let mut xs = Vec::with_capacity(args.len());
            for a in args {
                xs.push(ev(a, values)?);
            }
            call(name, &xs)?
        }
    })
}

/// `evaluate(ast, values)`.
pub fn evaluate(ast: &Ast, values: &dyn Values) -> Result<f64, ExprError> {
    let r = ev(ast, values)?;
    if !r.is_finite() {
        return Err(ExprError::new("The expression does not give a number.".into()));
    }
    Ok(r)
}

/// `compute(src, values)` → (value, uses).
pub fn compute(src: &str, values: &dyn Values) -> Result<(f64, Vec<String>), ExprError> {
    let p = parse(src, None)?;
    let v = evaluate(&p.ast, values)?;
    Ok((v, p.uses))
}

/// `literal(src)`: a plain number (with or without a unit), or None.
pub fn literal(src: &str) -> Option<f64> {
    let p = parse(src, Some(&[])).ok()?;
    match &p.ast {
        Ast::Neg(a) => match &**a {
            Ast::Num { v, name: None } => Some(-v),
            _ => None,
        },
        Ast::Num { v, name: None } => Some(*v),
        _ => None,
    }
}

/// `toPrecision(p)` rounded back to a number (`js::precNum`'s arithmetic, through Rust's shortest digits).
fn prec_num(x: f64, p: usize) -> f64 {
    if !x.is_finite() || x == 0.0 {
        return x;
    }
    js::str_to_number(&format!("{:.*e}", p.saturating_sub(1), x))
}

/// `formatNumber(v)`: shortest text that reads back the same to 12 significant digits.
pub fn format_number(v: f64) -> String {
    if !v.is_finite() {
        return js::num_to_string(v);
    }
    let r = prec_num(v, 12);
    if r == 0.0 && r.is_sign_negative() { "0".into() } else { js::num_to_string(r) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_units_and_precedence() {
        assert_eq!(compute("2 + 3 * 4", &()).expect("sum").0, 14.0);
        assert_eq!(compute("2 ^ 3 ^ 2", &()).expect("power is right-associative").0, 512.0);
        assert_eq!(compute("-2 ^ 2", &()).expect("unary binds looser than ^").0, -4.0);
        assert_eq!(compute("10mm", &()).expect("a unit right after the number").0, 10.0);
        assert_eq!(compute("2in", &()).expect("inches to millimetres").0, 50.8);
        assert_eq!(compute("90deg", &()).expect("degrees to degrees").0, 90.0);
        assert_eq!(compute("1rad", &()).expect("radians to degrees").0, 180.0 / core::f64::consts::PI);
        assert_eq!(compute("7 % 4", &()).expect("remainder").0, 3.0);
        assert_eq!(compute("1 < 2", &()).expect("a comparison gives 1").0, 1.0);
        assert_eq!(compute("2 <= 2", &()).expect("a comparison gives 1").0, 1.0);
    }

    #[test]
    fn functions_and_variables() {
        let values = vec![("W".to_string(), 300.0), ("N".to_string(), 3.0)];
        assert_eq!(compute("W / 2", &values).expect("variable").0, 150.0);
        assert_eq!(compute("sin(30)", &()).expect("trig in degrees").0, 0.5);
        assert_eq!(compute("atan2(1, 1)", &()).expect("atan2 in degrees").0, 45.0);
        assert_eq!(compute("max(3, 8, 2)", &()).expect("max of three").0, 8.0);
        assert_eq!(compute("if(N > 2, 10, 20)", &values).expect("if").0, 10.0);
        assert_eq!(compute("pi", &()).expect("pi").0, core::f64::consts::PI);
    }

    #[test]
    fn refusals_are_the_reference_messages() {
        let e = |s: &str| compute(s, &()).expect_err("refused").message;
        assert_eq!(e(""), "Type a value or an expression, like 40 or width / 2.");
        assert_eq!(e("1 +"), "The expression ends too soon.");
        assert_eq!(e("1 + )"), "A value is missing before \")\".");
        assert_eq!(e("(1"), "A \")\" is missing.");
        assert_eq!(e("1 + 2)"), "There is a \")\" without its \"(\".");
        assert_eq!(e("1 / 0"), "The expression divides by zero.");
        assert_eq!(e("ln(0)"), "ln() takes a number above zero.");
        assert_eq!(e("2 ^ 10000"), "That power has no value.");
        assert_eq!(
            crate::expr::parse("nope + 1", Some(&["V".to_string()])).expect_err("unknown name").message,
            "There is no parameter called \"nope\"."
        );
        assert_eq!(
            e("foo(1)"),
            "\"foo\" is not a function. Use sin, cos, tan, asin, acos, atan, atan2, sqrt, pow, exp, ln, log, abs, sign, ceil, floor, int, round, min, max, if."
        );
        assert_eq!(e("1 $ 2"), "\"$\" is not allowed in an expression.");
        assert_eq!(compute("W", &vec![("V".to_string(), 1.0)]).expect_err("a name with no value").message, "W has no value.");
    }

    #[test]
    fn names_and_units_are_reserved() {
        for n in ["sin", "pi", "mm", "deg", "1a", "a b", "constructor"] {
            assert!(!name_ok(n) || reserved(n) || n == "constructor", "{n} is not a usable variable name");
        }
        assert!(name_ok("W_1"));
        assert!(reserved("cos"));
        assert!(!reserved("Width"));
    }

    #[test]
    fn literal_and_format_number() {
        assert_eq!(literal("2.5"), Some(2.5));
        assert_eq!(literal(" 300 "), Some(300.0));
        assert_eq!(literal("300mm"), Some(300.0));
        assert_eq!(literal("-2"), Some(-2.0));
        assert_eq!(literal("2 + 3"), None);
        assert_eq!(literal("W"), None);
        assert_eq!(format_number(300.0), "300");
        assert_eq!(format_number(123.456), "123.456");
        assert_eq!(format_number(1.0 / 3.0), "0.333333333333");
        assert_eq!(format_number(-0.0), "0");
    }
}
