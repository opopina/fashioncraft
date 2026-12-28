//! The body each size is graded for: height, the three torso girths, arm and inside leg,
//! kept per size in a size group. A grading without bodies behaves as before; bodies are
//! draft data that the ease table reads and that later rule generation will read.
//!
//! The six fields are the ones the mannequin can measure (`avatar_shape::measure`) and the
//! ones every size chart carries. Bodies for the sizes other than the base are typed, filled
//! from the base by equal steps, or interpolated when a size is inserted between two others.
use serde::{Deserialize, Serialize};

/// A body's measurements, metres.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Body {
    pub height_m: f64,
    pub bust_m: f64,
    pub waist_m: f64,
    pub hip_m: f64,
    /// Shoulder to wrist along the arm.
    pub arm_m: f64,
    /// Floor to crotch.
    pub inseam_m: f64,
}

/// The torso levels the ease table reads, in the order the board draws them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Bust,
    Waist,
    Hip,
}

impl Level {
    pub const ALL: [Self; 3] = [Self::Bust, Self::Waist, Self::Hip];
    /// English label, the source text for the interface.
    pub fn label(self) -> &'static str {
        match self {
            Self::Bust => "Bust",
            Self::Waist => "Waist",
            Self::Hip => "Hip",
        }
    }
}

impl Body {
    pub const ZERO: Self = Self {
        height_m: 0.,
        bust_m: 0.,
        waist_m: 0.,
        hip_m: 0.,
        arm_m: 0.,
        inseam_m: 0.,
    };
    /// The girth at `level`.
    pub fn girth(&self, level: Level) -> f64 {
        match level {
            Level::Bust => self.bust_m,
            Level::Waist => self.waist_m,
            Level::Hip => self.hip_m,
        }
    }
    pub fn fields(&self) -> [f64; 6] {
        [
            self.height_m,
            self.bust_m,
            self.waist_m,
            self.hip_m,
            self.arm_m,
            self.inseam_m,
        ]
    }
    pub fn from_fields(f: [f64; 6]) -> Self {
        Self {
            height_m: f[0],
            bust_m: f[1],
            waist_m: f[2],
            hip_m: f[3],
            arm_m: f[4],
            inseam_m: f[5],
        }
    }
    /// English names of the fields, in `fields` order.
    pub const FIELD_LABELS: [&'static str; 6] =
        ["Height", "Bust", "Waist", "Hip", "Arm", "Inside leg"];

    /// A body a size can be graded for: finite, and within the range of a human figure from
    /// a baby to a very large adult. Wider than the mannequin's own limits, as a typed chart
    /// may cover children.
    pub fn validate(&self) -> Result<(), String> {
        let ok = |v: f64, lo: f64, hi: f64| v.is_finite() && (lo..=hi).contains(&v);
        if !ok(self.height_m, 0.3, 2.6)
            || !ok(self.bust_m, 0.2, 2.6)
            || !ok(self.waist_m, 0.2, 2.6)
            || !ok(self.hip_m, 0.2, 2.6)
            || !ok(self.arm_m, 0.05, 1.3)
            || !ok(self.inseam_m, 0.05, 1.6)
        {
            return Err(
                "A size's body needs a height of 30–260 cm, girths of 20–260 cm, an arm of 5–130 cm and an inside leg of 5–160 cm"
                    .into(),
            );
        }
        Ok(())
    }
}

impl std::ops::Add for Body {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        let (a, b) = (self.fields(), o.fields());
        Self::from_fields(std::array::from_fn(|i| a[i] + b[i]))
    }
}
impl std::ops::Sub for Body {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        let (a, b) = (self.fields(), o.fields());
        Self::from_fields(std::array::from_fn(|i| a[i] - b[i]))
    }
}
impl std::ops::Mul<f64> for Body {
    type Output = Self;
    fn mul(self, k: f64) -> Self {
        Self::from_fields(self.fields().map(|v| v * k))
    }
}
