//! Construction: named variables and drafting steps the outline follows.
//!
//! The document's panels stay the garment: they are what is edited, sewn, graded and
//! simulated. A [`Construction`] adds variables (measurements, ease, design values), steps
//! that construct points and curves from them, and bindings that say which contour point
//! follows which step. When a variable changes, every bound point moves by the difference
//! between the new and the old construction ([`apply::rebuild`]), so what was edited by hand
//! since (a point pulled, a boundary split, a notch, a seam) stays, on top of the new draft.
//!
//! A contour point is named by the boundary that starts at it, as in [`super::grading`].
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub mod apply;
pub mod blocks;
pub mod eval;
pub mod expr;
#[cfg(test)]
mod tests;

/// Most variables, and most steps, one construction may hold.
pub const MAX_ENTRIES: usize = 2000;

/// The unit a bare number beside a length is read in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DraftUnit {
    Millimetre,
    #[default]
    Centimetre,
    Inch,
}

impl DraftUnit {
    pub fn metres(self) -> f64 {
        match self {
            Self::Millimetre => 0.001,
            Self::Centimetre => 0.01,
            Self::Inch => 0.0254,
        }
    }
    pub fn symbol(self) -> &'static str {
        match self {
            Self::Millimetre => "mm",
            Self::Centimetre => "cm",
            Self::Inch => "in",
        }
    }
}

/// What a variable holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VariableKind {
    #[default]
    Length,
    Angle,
    Number,
}

/// What a variable is for; it only groups the list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VariableRole {
    /// Taken from the body.
    Measurement,
    /// Added to a measurement.
    Ease,
    /// Chosen for the style.
    #[default]
    Design,
    /// Computed from others.
    Derived,
}

/// A named value.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Variable {
    pub name: String,
    /// An expression: `74 cm`, `(hip + ease)/4`.
    pub value: String,
    #[serde(default)]
    pub kind: VariableKind,
    #[serde(default)]
    pub role: VariableRole,
    /// Smallest value allowed, as an expression.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<String>,
    /// Largest value allowed, as an expression.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

/// One drafting step. Coordinates run right and down, as on the board; angles are read as
/// drawn, anticlockwise from the right.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum StepOp {
    /// A point at coordinates.
    Point { x: String, y: String },
    /// A point moved right and down from another.
    Offset {
        from: String,
        dx: String,
        dy: String,
    },
    /// A point at an angle and a distance from another.
    Polar {
        from: String,
        angle: String,
        distance: String,
    },
    /// A point on the line from one point towards another, at a distance from the first.
    Along {
        from: String,
        to: String,
        distance: String,
    },
    /// The foot of the perpendicular from a point onto the line through `a` and `b`.
    Foot { from: String, a: String, b: String },
    /// Where the line through `a` and `b` crosses the line through `c` and `d`.
    Cross {
        a: String,
        b: String,
        c: String,
        d: String,
    },
    /// A point mirrored in the line through `a` and `b`.
    Mirror { from: String, a: String, b: String },
    /// A cubic curve between two points; `c1` and `c2` are the points its handles end at.
    Curve {
        from: String,
        c1: String,
        c2: String,
        to: String,
    },
    /// The length between `low` and `high` for which `value`, which uses this step's own
    /// name, equals `goal`: a sleeve cap raised until it is as long as the armhole.
    Solve {
        value: String,
        goal: String,
        low: String,
        high: String,
    },
}

/// A step with the name other steps use for it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConstructionStep {
    pub id: String,
    pub op: StepOp,
}

/// Which contour points and curves of a panel follow the construction.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PanelBinding {
    pub panel: String,
    /// Point step by the boundary that starts at the contour point. Points not listed move
    /// between the bound points before and after them, as proportional grade points do.
    pub points: BTreeMap<String, String>,
    /// Curve step by boundary, drawn in the boundary's direction.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub curves: BTreeMap<String, String>,
    /// The panel is the construction's mirror image, left to right.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub flip_x: bool,
}

/// Variables, steps and what follows them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Construction {
    #[serde(default)]
    pub unit: DraftUnit,
    pub variables: Vec<Variable>,
    pub steps: Vec<ConstructionStep>,
    pub bindings: Vec<PanelBinding>,
    /// Variables that differ in a size, by size id of the garment's grading. The bound
    /// points' grade rules are written from them.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub sizes: BTreeMap<String, BTreeMap<String, String>>,
}

impl Construction {
    /// The construction with some variables given new expressions.
    pub fn with_values(&self, values: &BTreeMap<String, String>) -> Result<Self, String> {
        let mut out = self.clone();
        for (name, value) in values {
            let variable = out
                .variables
                .iter_mut()
                .find(|v| &v.name == name)
                .ok_or_else(|| format!("There is no variable {name}"))?;
            variable.value.clone_from(value);
        }
        Ok(out)
    }
    /// The construction with `prefix` in front of every variable and step.
    fn prefixed(&self, prefix: &str) -> Result<Self, String> {
        let mut out = self.clone();
        let text = |t: &mut String| -> Result<(), String> {
            *t = expr::prefixed(t, prefix)?;
            Ok(())
        };
        let name = |n: &mut String| n.insert_str(0, prefix);
        for v in &mut out.variables {
            name(&mut v.name);
            for t in std::iter::once(&mut v.value)
                .chain(&mut v.min)
                .chain(&mut v.max)
            {
                text(t)?;
            }
        }
        for step in &mut out.steps {
            name(&mut step.id);
            let (points, texts): (Vec<&mut String>, Vec<&mut String>) = match &mut step.op {
                StepOp::Point { x, y } => (vec![], vec![x, y]),
                StepOp::Offset { from, dx, dy } => (vec![from], vec![dx, dy]),
                StepOp::Polar {
                    from,
                    angle,
                    distance,
                } => (vec![from], vec![angle, distance]),
                StepOp::Along { from, to, distance } => (vec![from, to], vec![distance]),
                StepOp::Foot { from, a, b } | StepOp::Mirror { from, a, b } => {
                    (vec![from, a, b], vec![])
                }
                StepOp::Cross { a, b, c, d } => (vec![a, b, c, d], vec![]),
                StepOp::Curve { from, c1, c2, to } => (vec![from, c1, c2, to], vec![]),
                StepOp::Solve {
                    value,
                    goal,
                    low,
                    high,
                } => (vec![], vec![value, goal, low, high]),
            };
            points.into_iter().for_each(name);
            texts.into_iter().try_for_each(text)?;
        }
        for binding in &mut out.bindings {
            (binding.points.values_mut())
                .chain(binding.curves.values_mut())
                .for_each(name);
        }
        for values in out.sizes.values_mut() {
            *values = std::mem::take(values)
                .into_iter()
                .map(|(n, v)| Ok((format!("{prefix}{n}"), expr::prefixed(&v, prefix)?)))
                .collect::<Result<_, String>>()?;
        }
        Ok(out)
    }
    /// This construction and the one of a garment added to it. Its names get `word` in front
    /// (`skirt_waist`) when one of them is taken here.
    pub fn joined(&self, added: &Self, word: &str) -> Result<Self, String> {
        if self.unit != added.unit {
            return Err("The two constructions are in different units".into());
        }
        let names = |c: &Self| -> std::collections::BTreeSet<String> {
            (c.variables.iter().map(|v| v.name.clone()))
                .chain(c.steps.iter().map(|s| s.id.clone()))
                .collect()
        };
        let taken = names(self);
        let word: String = (word.chars())
            .map(|c| if c.is_alphanumeric() { c } else { '_' })
            .collect();
        let mut added = added.clone();
        let mut n = 1;
        let original = added.clone();
        while !taken.is_disjoint(&names(&added)) {
            let count = if n == 1 { String::new() } else { n.to_string() };
            added = original.prefixed(&format!("{word}{count}_"))?;
            n += 1;
        }
        let mut out = self.clone();
        out.variables.extend(added.variables);
        out.steps.extend(added.steps);
        out.bindings.extend(added.bindings);
        for (size, values) in added.sizes {
            out.sizes.entry(size).or_default().extend(values);
        }
        out.validate()?;
        Ok(out)
    }
    /// Checks names, counts and every value, in the base size and in each other size.
    pub fn validate(&self) -> Result<(), String> {
        if self.variables.len() > MAX_ENTRIES || self.steps.len() > MAX_ENTRIES {
            return Err(format!(
                "A construction holds at most {MAX_ENTRIES} variables and {MAX_ENTRIES} steps"
            ));
        }
        let mut names = std::collections::BTreeSet::new();
        for name in (self.variables.iter().map(|v| &v.name)).chain(self.steps.iter().map(|s| &s.id))
        {
            if !expr::valid_name(name) {
                return Err(format!(
                    "{name:?} is not a name: use letters, digits and _, starting with a letter"
                ));
            }
            if !names.insert(name) {
                return Err(format!("{name} is used twice"));
            }
        }
        self.solve()?;
        for size in self.sizes.keys() {
            self.solve_size(size)?;
        }
        Ok(())
    }
}
