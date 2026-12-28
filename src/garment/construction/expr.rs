//! Expressions of a construction: `(hip + ease)/4 + 1 cm`, `dist(A, B)`, `angle(A, B) + 90deg`.
//!
//! Every value carries its dimension, so adding a girth to an angle is refused instead of
//! giving a number. A bare literal takes the unit it is added to: centimetres (or the
//! construction's unit) beside a length, degrees beside an angle. The decimal sign is a
//! point and arguments are separated by commas, whatever the window's language, so a
//! document reads the same everywhere.
use super::DraftUnit;
use glam::DVec2;
use std::collections::BTreeSet;

/// Deepest nesting of parentheses and signs.
const MAX_DEPTH: usize = 64;
/// Longest expression, in bytes.
pub const MAX_LEN: usize = 512;

/// A number with its dimension: powers of length and of angle. Lengths are metres and
/// angles radians.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quantity {
    pub value: f64,
    length: i8,
    angle: i8,
    /// Built from bare literals only: it still takes the unit of what it meets.
    bare: bool,
}

impl Quantity {
    fn new(value: f64, length: i8, angle: i8) -> Self {
        Self {
            value,
            length,
            angle,
            bare: false,
        }
    }
    pub fn length(metres: f64) -> Self {
        Self::new(metres, 1, 0)
    }
    pub fn angle(radians: f64) -> Self {
        Self::new(radians, 0, 1)
    }
    pub fn number(value: f64) -> Self {
        Self::new(value, 0, 0)
    }
    fn dimension(&self) -> (i8, i8) {
        (self.length, self.angle)
    }
    fn describe(&self) -> String {
        match self.dimension() {
            (0, 0) => "a number".into(),
            (1, 0) => "a length".into(),
            (0, 1) => "an angle".into(),
            (l, 0) => format!("a length to the power {l}"),
            (l, a) => format!("a quantity of length^{l} angle^{a}"),
        }
    }
    /// This value where `length^l angle^a` is wanted; a bare literal takes the unit.
    fn wanted(self, l: i8, a: i8, unit: DraftUnit) -> Option<f64> {
        if self.dimension() == (l, a) {
            return Some(self.value);
        }
        match (self.bare, l, a) {
            (true, 1, 0) => Some(self.value * unit.metres()),
            (true, 0, 1) => Some(self.value.to_radians()),
            _ => None,
        }
    }
    pub fn as_length(self, unit: DraftUnit) -> Result<f64, String> {
        self.wanted(1, 0, unit)
            .ok_or_else(|| format!("expected a length, found {}", self.describe()))
    }
    pub fn as_angle(self, unit: DraftUnit) -> Result<f64, String> {
        self.wanted(0, 1, unit)
            .ok_or_else(|| format!("expected an angle, found {}", self.describe()))
    }
    pub fn as_number(self) -> Result<f64, String> {
        (self.dimension() == (0, 0))
            .then_some(self.value)
            .ok_or_else(|| format!("expected a number, found {}", self.describe()))
    }
    /// Both values in one dimension, for sums and comparisons.
    fn alike(self, other: Self, unit: DraftUnit) -> Result<(Self, Self), String> {
        if self.dimension() == other.dimension() {
            return Ok((self, other));
        }
        let lift = |x: Self, to: Self| {
            x.wanted(to.length, to.angle, unit)
                .map(|v| Self::new(v, to.length, to.angle))
        };
        lift(self, other)
            .map(|a| (a, other))
            .or_else(|| lift(other, self).map(|b| (self, b)))
            .ok_or_else(|| {
                format!(
                    "{} and {} cannot be added or compared",
                    self.describe(),
                    other.describe()
                )
            })
    }
}

/// What an expression refers to.
pub trait Scope {
    fn unit(&self) -> DraftUnit;
    fn value(&mut self, name: &str) -> Result<Quantity, String>;
    fn point(&mut self, name: &str) -> Result<DVec2, String>;
    fn curve_length(&mut self, name: &str) -> Result<f64, String>;
}

#[derive(Clone, Debug, PartialEq)]
enum Token {
    Number(f64),
    Name(String),
    Sign(char),
}

/// The tokens of `text`, each with its byte range.
fn tokens(text: &str) -> Result<Vec<(Token, std::ops::Range<usize>)>, String> {
    if text.len() > MAX_LEN {
        return Err(format!(
            "the expression is longer than {MAX_LEN} characters"
        ));
    }
    let mut out = Vec::new();
    let mut chars = text.char_indices().peekable();
    while let Some(&(start, c)) = chars.peek() {
        if c.is_whitespace() {
            chars.next();
            continue;
        }
        let mut end = start;
        let mut take = |keep: &dyn Fn(char) -> bool| {
            while let Some(&(i, c)) = chars.peek() {
                if !keep(c) {
                    break;
                }
                end = i + c.len_utf8();
                chars.next();
            }
            end
        };
        let token = if c.is_ascii_digit() || c == '.' {
            let end = take(&|c| c.is_ascii_digit() || c == '.');
            let digits = &text[start..end];
            Token::Number(
                digits
                    .parse()
                    .map_err(|_| format!("{digits} is not a number"))?,
            )
        } else if c.is_alphabetic() || c == '_' {
            let end = take(&|c| c.is_alphanumeric() || c == '_');
            Token::Name(text[start..end].to_owned())
        } else if "+-*/^(),°".contains(c) {
            chars.next();
            end = start + c.len_utf8();
            Token::Sign(c)
        } else {
            return Err(format!("{c} is not understood"));
        };
        out.push((token, start..end));
    }
    Ok(out)
}

/// Whether `name` can name a variable or a step.
pub fn valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    name.len() <= 64
        && chars.next().is_some_and(|c| c.is_alphabetic() || c == '_')
        && chars.all(|c| c.is_alphanumeric() || c == '_')
}

struct Parser<'a, S> {
    tokens: Vec<(Token, std::ops::Range<usize>)>,
    at: usize,
    depth: usize,
    scope: &'a mut S,
}

impl<S: Scope> Parser<'_, S> {
    fn eat(&mut self, sign: char) -> bool {
        let hit = matches!(self.tokens.get(self.at), Some((Token::Sign(s), _)) if *s == sign);
        self.at += usize::from(hit);
        hit
    }
    fn need(&mut self, sign: char) -> Result<(), String> {
        self.eat(sign)
            .then_some(())
            .ok_or_else(|| format!("{sign} is missing"))
    }
    fn name(&mut self) -> Result<String, String> {
        match self.tokens.get(self.at) {
            Some((Token::Name(n), _)) => {
                self.at += 1;
                Ok(n.clone())
            }
            _ => Err("a name is missing".into()),
        }
    }
    fn sum(&mut self) -> Result<Quantity, String> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err("the expression is nested too deeply".into());
        }
        let mut left = self.product()?;
        loop {
            let sign = if self.eat('+') {
                1.
            } else if self.eat('-') {
                -1.
            } else {
                break;
            };
            let right = self.product()?;
            let (a, b) = left.alike(right, self.scope.unit())?;
            left = Quantity {
                value: a.value + sign * b.value,
                bare: a.bare && b.bare,
                ..a
            };
        }
        self.depth -= 1;
        Ok(left)
    }
    fn product(&mut self) -> Result<Quantity, String> {
        let mut left = self.signed()?;
        loop {
            let divide = if self.eat('*') {
                false
            } else if self.eat('/') {
                true
            } else {
                return Ok(left);
            };
            let right = self.signed()?;
            if divide && right.value == 0. {
                return Err("division by zero".into());
            }
            let (value, sign) = if divide {
                (left.value / right.value, -1)
            } else {
                (left.value * right.value, 1)
            };
            let power = |a: i8, b: i8| {
                (b.checked_mul(sign))
                    .and_then(|b| a.checked_add(b))
                    .ok_or("the dimension is out of range")
            };
            left = Quantity {
                value,
                length: power(left.length, right.length)?,
                angle: power(left.angle, right.angle)?,
                bare: left.bare && right.bare,
            };
        }
    }
    fn signed(&mut self) -> Result<Quantity, String> {
        let mut sign = 1.;
        loop {
            if self.eat('-') {
                sign = -sign;
            } else if !self.eat('+') {
                break;
            }
        }
        let mut q = self.power()?;
        q.value *= sign;
        Ok(q)
    }
    fn power(&mut self) -> Result<Quantity, String> {
        let base = self.atom()?;
        if !self.eat('^') {
            return Ok(base);
        }
        let exponent = self.atom()?.as_number()?;
        if base.dimension() == (0, 0) {
            return Ok(Quantity {
                value: base.value.powf(exponent),
                ..base
            });
        }
        if exponent.fract() != 0. || exponent.abs() > 4. {
            return Err("a length or an angle takes a whole power up to 4".into());
        }
        let n = exponent as i8;
        Ok(Quantity::new(
            base.value.powi(n.into()),
            base.length.saturating_mul(n),
            base.angle.saturating_mul(n),
        ))
    }
    fn atom(&mut self) -> Result<Quantity, String> {
        if self.eat('(') {
            let q = self.sum()?;
            self.need(')')?;
            return Ok(q);
        }
        match self.tokens.get(self.at).map(|(t, _)| t.clone()) {
            Some(Token::Number(value)) => {
                self.at += 1;
                Ok(self.with_unit(value))
            }
            Some(Token::Name(name)) => {
                self.at += 1;
                if self.eat('(') {
                    let q = self.call(&name)?;
                    self.need(')')?;
                    Ok(q)
                } else {
                    self.scope.value(&name)
                }
            }
            Some(Token::Sign(s)) => Err(format!("a value is missing before {s}")),
            None => Err("the expression ends too early".into()),
        }
    }
    fn with_unit(&mut self, value: f64) -> Quantity {
        let unit = match self.tokens.get(self.at) {
            Some((Token::Name(u), _)) => match u.as_str() {
                "mm" => Some(Quantity::length(value * 0.001)),
                "cm" => Some(Quantity::length(value * 0.01)),
                "m" => Some(Quantity::length(value)),
                "in" => Some(Quantity::length(value * 0.0254)),
                "deg" => Some(Quantity::angle(value.to_radians())),
                _ => None,
            },
            Some((Token::Sign('°'), _)) => Some(Quantity::angle(value.to_radians())),
            _ => None,
        };
        match unit {
            Some(q) => {
                self.at += 1;
                q
            }
            None => Quantity {
                bare: true,
                ..Quantity::number(value)
            },
        }
    }
    fn call(&mut self, name: &str) -> Result<Quantity, String> {
        match name {
            "dist" | "angle" => {
                let a = self.name()?;
                self.need(',')?;
                let b = self.name()?;
                let d = self.scope.point(&b)? - self.scope.point(&a)?;
                return if name == "dist" {
                    Ok(Quantity::length(d.length()))
                } else if d == DVec2::ZERO {
                    Err(format!(
                        "{a} and {b} lie on each other and have no direction"
                    ))
                } else {
                    // The board's v runs down; angles are read as drawn, anticlockwise.
                    Ok(Quantity::angle((-d.y).atan2(d.x)))
                };
            }
            "x" | "y" => {
                let p = self.name()?;
                let p = self.scope.point(&p)?;
                return Ok(Quantity::length(if name == "x" { p.x } else { p.y }));
            }
            "len" => {
                let curve = self.name()?;
                return Ok(Quantity::length(self.scope.curve_length(&curve)?));
            }
            _ => {}
        }
        let first = self.sum()?;
        let unit = self.scope.unit();
        let same = |value: f64| Quantity { value, ..first };
        Ok(match name {
            "min" | "max" => {
                let mut best = first;
                while self.eat(',') {
                    let next = self.sum()?;
                    let (a, b) = best.alike(next, unit)?;
                    best = if (a.value <= b.value) == (name == "min") {
                        a
                    } else {
                        b
                    };
                    best.bare = a.bare && b.bare;
                }
                best
            }
            "clamp" => {
                self.need(',')?;
                let low = self.sum()?;
                self.need(',')?;
                let high = self.sum()?;
                let (x, low) = first.alike(low, unit)?;
                let (x, high) = x.alike(high, unit)?;
                let (x, low) = x.alike(low, unit)?;
                if low.value > high.value {
                    return Err("clamp needs its lower limit first".into());
                }
                Quantity {
                    value: x.value.clamp(low.value, high.value),
                    ..x
                }
            }
            "abs" => same(first.value.abs()),
            "sqrt" => {
                if first.value < 0. {
                    return Err("the square root of a negative value".into());
                }
                if first.length % 2 != 0 || first.angle % 2 != 0 {
                    return Err(format!("no square root of {}", first.describe()));
                }
                Quantity {
                    value: first.value.sqrt(),
                    length: first.length / 2,
                    angle: first.angle / 2,
                    bare: first.bare,
                }
            }
            "sin" => Quantity::number(first.as_angle(unit)?.sin()),
            "cos" => Quantity::number(first.as_angle(unit)?.cos()),
            "tan" => Quantity::number(first.as_angle(unit)?.tan()),
            "asin" | "acos" => {
                let v = first.as_number()?;
                if v.abs() > 1. {
                    return Err(format!("{name} of {v:.4}, which is outside -1 to 1"));
                }
                Quantity::angle(if name == "asin" { v.asin() } else { v.acos() })
            }
            "atan" => Quantity::angle(first.as_number()?.atan()),
            _ => return Err(format!("there is no function {name}")),
        })
    }
}

/// The value of `text`, or why it has none.
pub fn evaluate(text: &str, scope: &mut impl Scope) -> Result<Quantity, String> {
    let mut parser = Parser {
        tokens: tokens(text)?,
        at: 0,
        depth: 0,
        scope,
    };
    let q = parser.sum()?;
    if let Some((_, range)) = parser.tokens.get(parser.at) {
        return Err(format!("{} is not understood here", &text[range.clone()]));
    }
    if !q.value.is_finite() {
        return Err("the value is not finite".into());
    }
    Ok(q)
}

/// Where `text` mentions a name that is not a function or a unit.
fn mentions(text: &str) -> Result<Vec<(String, std::ops::Range<usize>)>, String> {
    let tokens = tokens(text)?;
    let mut out = Vec::new();
    for (i, (token, range)) in tokens.iter().enumerate() {
        let Token::Name(name) = token else { continue };
        let call = matches!(tokens.get(i + 1), Some((Token::Sign('('), _)));
        let unit = i > 0
            && matches!(tokens[i - 1].0, Token::Number(_))
            && matches!(name.as_str(), "mm" | "cm" | "m" | "in" | "deg");
        if !call && !unit {
            out.push((name.clone(), range.clone()));
        }
    }
    Ok(out)
}

/// Every name `text` mentions that is not a function or a unit.
pub fn names(text: &str) -> Result<BTreeSet<String>, String> {
    Ok(mentions(text)?.into_iter().map(|(name, _)| name).collect())
}

/// `text` with `prefix` in front of every name it mentions.
pub fn prefixed(text: &str, prefix: &str) -> Result<String, String> {
    let mut out = text.to_owned();
    for (_, range) in mentions(text)?.iter().rev() {
        out.insert_str(range.start, prefix);
    }
    Ok(out)
}
