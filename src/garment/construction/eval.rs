//! Values of a construction, each worked out when first asked for. The order steps are
//! listed in does not matter; one that needs itself is reported with the way round.
use super::{Construction, DraftUnit, StepOp, Variable, VariableKind, expr};
use crate::garment::{curves, markings::polyline_length};
use expr::{Quantity, Scope};
use glam::DVec2;
use std::collections::BTreeMap;

/// Longest chain of steps that need each other.
const MAX_CHAIN: usize = 150;
/// Halvings of a solve's interval: a metre to well below a nanometre.
const HALVINGS: usize = 60;
/// Two directions closer than this (sine) count as parallel.
const PARALLEL: f64 = 1e-9;

/// The result of a step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Point(DVec2),
    Curve([DVec2; 4]),
    Value(Quantity),
}

/// Every variable and step worked out.
#[derive(Clone, Debug, Default)]
pub struct Solved {
    values: BTreeMap<String, Shape>,
}

impl Solved {
    pub fn get(&self, name: &str) -> Option<&Shape> {
        self.values.get(name)
    }
    pub fn point(&self, name: &str) -> Result<DVec2, String> {
        match self.get(name) {
            Some(Shape::Point(p)) => Ok(*p),
            Some(_) => Err(format!("{name} is not a point")),
            None => Err(format!("There is no step {name}")),
        }
    }
    pub fn curve(&self, name: &str) -> Result<[DVec2; 4], String> {
        match self.get(name) {
            Some(Shape::Curve(c)) => Ok(*c),
            Some(_) => Err(format!("{name} is not a curve")),
            None => Err(format!("There is no step {name}")),
        }
    }
    /// A variable's value: metres, radians or a number.
    pub fn number(&self, name: &str) -> Option<f64> {
        match self.get(name)? {
            Shape::Value(q) => Some(q.value),
            _ => None,
        }
    }
}

struct Evaluator<'a> {
    construction: &'a Construction,
    variables: BTreeMap<&'a str, usize>,
    steps: BTreeMap<&'a str, usize>,
    /// Expressions that replace a variable's own, for one size.
    size: Option<&'a BTreeMap<String, String>>,
    memo: BTreeMap<String, Shape>,
    chain: Vec<String>,
    /// Solves under way, with the value being tried.
    trial: BTreeMap<String, f64>,
}

impl Evaluator<'_> {
    fn shape(&mut self, name: &str) -> Result<Shape, String> {
        if let Some(x) = self.trial.get(name) {
            return Ok(Shape::Value(Quantity::length(*x)));
        }
        if let Some(shape) = self.memo.get(name) {
            return Ok(*shape);
        }
        if let Some(start) = self.chain.iter().position(|n| n == name) {
            let mut ring = self.chain[start..].to_vec();
            ring.push(name.to_owned());
            return Err(format!("{} go round in a circle", ring.join(" → ")));
        }
        if self.chain.len() >= MAX_CHAIN {
            return Err(format!("More than {MAX_CHAIN} steps depend on each other"));
        }
        self.chain.push(name.to_owned());
        let depth = self.chain.len();
        let result = self.work_out(name);
        self.chain.truncate(depth - 1);
        let shape = result?;
        self.memo.insert(name.to_owned(), shape);
        Ok(shape)
    }
    fn work_out(&mut self, name: &str) -> Result<Shape, String> {
        let construction = self.construction;
        if let Some(i) = self.variables.get(name) {
            let v = &construction.variables[*i];
            let own = self.size.and_then(|s| s.get(name)).unwrap_or(&v.value);
            let value = self.quantity(name, own, v.kind)?;
            return Ok(Shape::Value(match v.kind {
                VariableKind::Length => Quantity::length(value),
                VariableKind::Angle => Quantity::angle(value),
                VariableKind::Number => Quantity::number(value),
            }));
        }
        let Some(i) = self.steps.get(name) else {
            return Err(format!("There is no variable or step {name}"));
        };
        let length = |e: &mut Self, text: &str| e.quantity(name, text, VariableKind::Length);
        let point = match &construction.steps[*i].op {
            StepOp::Point { x, y } => DVec2::new(length(self, x)?, length(self, y)?),
            StepOp::Offset { from, dx, dy } => {
                self.point(from)? + DVec2::new(length(self, dx)?, length(self, dy)?)
            }
            StepOp::Polar {
                from,
                angle,
                distance,
            } => {
                let angle = self.quantity(name, angle, VariableKind::Angle)?;
                self.point(from)? + DVec2::new(angle.cos(), -angle.sin()) * length(self, distance)?
            }
            StepOp::Along { from, to, distance } => {
                let (origin, direction) = self.line(name, from, to)?;
                origin + direction * length(self, distance)?
            }
            StepOp::Foot { from, a, b } => {
                let (origin, direction) = self.line(name, a, b)?;
                origin + direction * (self.point(from)? - origin).dot(direction)
            }
            StepOp::Cross { a, b, c, d } => {
                let (p, u) = self.line(name, a, b)?;
                let (q, v) = self.line(name, c, d)?;
                let sine = u.perp_dot(v);
                if sine.abs() < PARALLEL {
                    return Err(format!("{name}: {a}-{b} and {c}-{d} are parallel"));
                }
                p + u * ((q - p).perp_dot(v) / sine)
            }
            StepOp::Mirror { from, a, b } => {
                let (origin, direction) = self.line(name, a, b)?;
                let p = self.point(from)?;
                (origin + direction * (p - origin).dot(direction)) * 2. - p
            }
            StepOp::Curve { from, c1, c2, to } => {
                return Ok(Shape::Curve([
                    self.point(from)?,
                    self.point(c1)?,
                    self.point(c2)?,
                    self.point(to)?,
                ]));
            }
            StepOp::Solve {
                value,
                goal,
                low,
                high,
            } => {
                let (low, high) = (length(self, low)?, length(self, high)?);
                let x = self.solve(name, value, goal, low, high)?;
                return Ok(Shape::Value(Quantity::length(x)));
            }
        };
        if !point.is_finite() {
            return Err(format!("{name} has no finite position"));
        }
        Ok(Shape::Point(point))
    }
    /// Whether a variable keeps its limits. Checked once all of them have their values: a limit
    /// is not something its variable is worked out from, so `waist` can be at most `hip` while
    /// `hip` is a multiple of `waist`.
    fn check_limits(&mut self, v: &Variable) -> Result<(), String> {
        let name = &v.name;
        let Quantity { value, .. } = self.value(name)?;
        let unit = self.construction.unit;
        let shown = |x: f64| match v.kind {
            VariableKind::Length => format!("{:.2} {}", x / unit.metres(), unit.symbol()),
            VariableKind::Angle => format!("{:.2}°", x.to_degrees()),
            VariableKind::Number => format!("{x:.4}"),
        };
        if let Some(min) = &v.min {
            let min = self.quantity(name, min, v.kind)?;
            if value < min {
                return Err(format!(
                    "{name} is {}, below its minimum of {}",
                    shown(value),
                    shown(min)
                ));
            }
        }
        if let Some(max) = &v.max {
            let max = self.quantity(name, max, v.kind)?;
            if value > max {
                return Err(format!(
                    "{name} is {}, above its maximum of {}",
                    shown(value),
                    shown(max)
                ));
            }
        }
        Ok(())
    }
    fn quantity(&mut self, of: &str, text: &str, kind: VariableKind) -> Result<f64, String> {
        let unit = self.construction.unit;
        let q = expr::evaluate(text, self);
        q.and_then(|q| match kind {
            VariableKind::Length => q.as_length(unit),
            VariableKind::Angle => q.as_angle(unit),
            VariableKind::Number => q.as_number(),
        })
        // A step further down already said where it went wrong.
        .map_err(|e| {
            if e.contains(": ") || e.contains('→') {
                e
            } else {
                format!("{of}: {e} (in {text:?})")
            }
        })
    }
    fn line(&mut self, of: &str, a: &str, b: &str) -> Result<(DVec2, DVec2), String> {
        let (p, q) = (self.point(a)?, self.point(b)?);
        (q - p)
            .try_normalize()
            .map(|d| (p, d))
            .ok_or_else(|| format!("{of}: {a} and {b} lie on each other"))
    }
    /// `value - goal` with the solve `name` at `x`. What was worked out before the solve is
    /// kept; what is worked out during a trial is not.
    fn residual(&mut self, name: &str, value: &str, goal: &str, x: f64) -> Result<f64, String> {
        let kept = self.memo.clone();
        // What asked for the solve may be what the trial draws (the cap's own handles), and
        // with this step's value given that is no circle.
        let chain = std::mem::take(&mut self.chain);
        self.trial.insert(name.to_owned(), x);
        let difference = self
            .quantity(name, value, VariableKind::Length)
            .and_then(|v| Ok(v - self.quantity(name, goal, VariableKind::Length)?));
        self.trial.remove(name);
        self.memo = kept;
        self.chain = chain;
        difference
    }
    fn solve(
        &mut self,
        name: &str,
        value: &str,
        goal: &str,
        mut low: f64,
        mut high: f64,
    ) -> Result<f64, String> {
        if self.trial.len() >= 2 {
            return Err(format!("{name}: solves are nested too deeply"));
        }
        if low >= high {
            return Err(format!("{name}: the lower end must be below the upper end"));
        }
        let at_low = self.residual(name, value, goal, low)?;
        let at_high = self.residual(name, value, goal, high)?;
        if at_low == 0. {
            return Ok(low);
        }
        if at_high == 0. {
            return Ok(high);
        }
        if at_low.signum() == at_high.signum() {
            let unit = self.construction.unit;
            return Err(format!(
                "{name}: the goal is not reached between the two ends (off by {:.2} {u} and {:.2} {u})",
                at_low / unit.metres(),
                at_high / unit.metres(),
                u = unit.symbol()
            ));
        }
        for _ in 0..HALVINGS {
            let middle = 0.5 * (low + high);
            if self.residual(name, value, goal, middle)?.signum() == at_low.signum() {
                low = middle;
            } else {
                high = middle;
            }
        }
        Ok(0.5 * (low + high))
    }
}

impl Scope for Evaluator<'_> {
    fn unit(&self) -> DraftUnit {
        self.construction.unit
    }
    fn value(&mut self, name: &str) -> Result<Quantity, String> {
        match self.shape(name)? {
            Shape::Value(q) => Ok(q),
            _ => Err(format!(
                "{name} is not a value; use dist, angle, x, y or len"
            )),
        }
    }
    fn point(&mut self, name: &str) -> Result<DVec2, String> {
        match self.shape(name)? {
            Shape::Point(p) => Ok(p),
            _ => Err(format!("{name} is not a point")),
        }
    }
    fn curve_length(&mut self, name: &str) -> Result<f64, String> {
        match self.shape(name)? {
            // The length seams are compared with: the curve as it is flattened for sewing.
            Shape::Curve(c) => Ok(polyline_length(&curves::flatten(c, curves::FLATNESS_M)?)),
            _ => Err(format!("{name} is not a curve")),
        }
    }
}

impl Construction {
    /// Everything worked out with the variables' own values.
    pub fn solve(&self) -> Result<Solved, String> {
        self.solve_with(None)
    }
    /// Everything worked out in one size.
    pub fn solve_size(&self, size: &str) -> Result<Solved, String> {
        let values = self.sizes.get(size);
        if let Some(name) = values
            .into_iter()
            .flat_map(BTreeMap::keys)
            .find(|n| !self.variables.iter().any(|v| &v.name == *n))
        {
            return Err(format!("There is no variable {name}"));
        }
        self.solve_with(values)
    }
    fn solve_with(&self, size: Option<&BTreeMap<String, String>>) -> Result<Solved, String> {
        let mut evaluator = Evaluator {
            construction: self,
            variables: (self.variables.iter().enumerate())
                .map(|(i, v)| (v.name.as_str(), i))
                .collect(),
            steps: (self.steps.iter().enumerate())
                .map(|(i, s)| (s.id.as_str(), i))
                .collect(),
            size,
            memo: BTreeMap::new(),
            chain: Vec::new(),
            trial: BTreeMap::new(),
        };
        for v in &self.variables {
            evaluator.shape(&v.name)?;
        }
        for v in &self.variables {
            evaluator.check_limits(v)?;
        }
        for step in &self.steps {
            evaluator.shape(&step.id)?;
        }
        Ok(Solved {
            values: evaluator.memo,
        })
    }
}
