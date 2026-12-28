//! Size charts: a named run of sizes, each with the body it stands for, and the match of a
//! drafted garment to the size it is closest to.
//!
//! The charts shipped here are FashionCraft's own: a medium figure stepped by the intervals
//! the public sizing standard uses (EN 13402-3 designates bust, hip and height, with 4 cm
//! steps between adjacent bust and chest sizes and 6 cm at the large end; the trade also
//! grades in 5 cm, the old 2 in, and in 6–8 cm for S/M/L runs). The labels are the common
//! ready-to-wear ones and vary by retailer, which each chart's note says. No published
//! manufacturer's or author's table is reproduced; a drafter edits any chart's bodies in
//! the grading window once the sizes are made.
//!
//! Matching: a size is chosen by one key measurement, as the fitting manuals do (bust for
//! bodices, dresses and jackets; hip for skirts and trousers; the waist when the drafter says
//! so), the nearest size on that key, the smaller one when two are equally near. The other
//! girths are reported as residuals, never used to pick.
//!
//! A garment measured on the board (the ease table's girths) is turned into the body it was
//! drafted for by taking a typical wearing ease away per level; the typical ease by garment
//! kind is a guide drawn from the ranges fitting manuals give for woven garments, and the
//! result is only as good as that assumption, which the window shows beside the answer.
use super::body::{Body, Level};
use serde::{Deserialize, Serialize};

/// One size of a chart.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChartSize {
    pub name: String,
    pub body: Body,
}

/// A run of sizes, smallest first.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SizeChart {
    pub id: String,
    pub name: String,
    /// Where the chart comes from and what its labels mean, one or two sentences.
    pub note: String,
    pub sizes: Vec<ChartSize>,
}

impl SizeChart {
    /// Structural checks: names, bodies in range, girths never shrinking up the run.
    pub fn validate(&self) -> Result<(), String> {
        if self.sizes.is_empty() || self.sizes.len() > super::MAX_SIZES {
            return Err(format!("A size chart has 1 to {} sizes", super::MAX_SIZES));
        }
        let mut names = std::collections::BTreeSet::new();
        for size in &self.sizes {
            if !super::name_ok(&size.name) || !names.insert(size.name.trim().to_lowercase()) {
                return Err("Chart sizes need unique names of 1 to 40 characters".into());
            }
            size.body.validate()?;
        }
        for pair in self.sizes.windows(2) {
            let (a, b) = (&pair[0].body, &pair[1].body);
            if b.bust_m < a.bust_m || b.hip_m < a.hip_m {
                return Err(format!(
                    "Chart sizes run smallest first: {} is smaller than {}",
                    pair[1].name, pair[0].name
                ));
            }
        }
        Ok(())
    }
    pub fn size(&self, name: &str) -> Option<&ChartSize> {
        self.sizes
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case(name.trim()))
    }
    /// The chart's size names, smallest first.
    pub fn names(&self) -> Vec<&str> {
        self.sizes.iter().map(|s| s.name.as_str()).collect()
    }
}

/// The measurement a size is picked by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SizeKey {
    Bust,
    Waist,
    Hip,
}

impl SizeKey {
    pub const ALL: [Self; 3] = [Self::Bust, Self::Waist, Self::Hip];
    pub fn level(self) -> Level {
        match self {
            Self::Bust => Level::Bust,
            Self::Waist => Level::Waist,
            Self::Hip => Level::Hip,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Bust => "Bust or chest",
            Self::Waist => "Waist",
            Self::Hip => "Hip",
        }
    }
}

/// The closest size of a chart to a body, with how far the chart's girths are from it.
#[derive(Clone, Debug, PartialEq)]
pub struct Match {
    /// Index into the chart's sizes.
    pub index: usize,
    pub name: String,
    pub key: SizeKey,
    /// Chart minus body at the bust, waist and hip, metres: positive when the chart's size
    /// is fuller than the body matched.
    pub residual_m: [f64; 3],
}

impl Match {
    /// The largest residual over the three girths, metres.
    pub fn worst_m(&self) -> f64 {
        self.residual_m.iter().fold(0., |m, r| f64::max(m, r.abs()))
    }
}

/// The size of `chart` nearest `body` on `key`; the smaller of two equally near.
pub fn match_size(chart: &SizeChart, body: &Body, key: SizeKey) -> Option<Match> {
    let target = body.girth(key.level());
    let mut best: Option<(usize, f64)> = None;
    for (i, size) in chart.sizes.iter().enumerate() {
        let d = (size.body.girth(key.level()) - target).abs();
        if best.is_none_or(|(_, b)| d < b - 1e-12) {
            best = Some((i, d));
        }
    }
    let (index, _) = best?;
    let chosen = &chart.sizes[index].body;
    Some(Match {
        index,
        name: chart.sizes[index].name.clone(),
        key,
        residual_m: [
            chosen.bust_m - body.bust_m,
            chosen.waist_m - body.waist_m,
            chosen.hip_m - body.hip_m,
        ],
    })
}

/// A kind of garment, for the wearing ease a drafted pattern is assumed to carry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GarmentKind {
    /// Fitted blouse, bodice or dress, woven.
    Bodice,
    /// A jersey tee or a loose shirt.
    Shirt,
    Jacket,
    Coat,
    Skirt,
    Trousers,
}

impl GarmentKind {
    pub const ALL: [Self; 6] = [
        Self::Bodice,
        Self::Shirt,
        Self::Jacket,
        Self::Coat,
        Self::Skirt,
        Self::Trousers,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Bodice => "Blouse, bodice or dress",
            Self::Shirt => "Shirt or tee",
            Self::Jacket => "Jacket",
            Self::Coat => "Coat",
            Self::Skirt => "Skirt",
            Self::Trousers => "Trousers",
        }
    }
    /// The measurement the kind is sized by.
    pub fn key(self) -> SizeKey {
        match self {
            Self::Skirt | Self::Trousers => SizeKey::Hip,
            _ => SizeKey::Bust,
        }
    }
    /// Typical wearing ease at the bust, waist and hip, metres: the middle of the ranges
    /// fitting manuals give for woven garments of the kind (a fitted bodice carries about
    /// 7 cm at the bust, a jacket 10, a coat 15, a skirt 5 at the hip and 2 at the waist).
    /// A guide for taking the body out of a measured garment, not a rule.
    pub fn typical_ease_m(self) -> [f64; 3] {
        match self {
            Self::Bodice => [0.07, 0.03, 0.05],
            Self::Shirt => [0.12, 0.10, 0.08],
            Self::Jacket => [0.10, 0.06, 0.07],
            Self::Coat => [0.15, 0.10, 0.10],
            Self::Skirt => [0., 0.02, 0.05],
            Self::Trousers => [0., 0.02, 0.05],
        }
    }
}

/// The body a garment measured at `girths` (bust, waist, hip, metres; `None` where the
/// pattern was not measured) was drafted for, assuming the kind's typical ease, on top of
/// `fallback` for everything else (height, arm, inside leg and any unmeasured girth).
pub fn implied_body(girths: [Option<f64>; 3], kind: GarmentKind, fallback: &Body) -> Body {
    let ease = kind.typical_ease_m();
    let take = |k: usize, current: f64| girths[k].map_or(current, |g| g - ease[k]);
    Body {
        bust_m: take(0, fallback.bust_m),
        waist_m: take(1, fallback.waist_m),
        hip_m: take(2, fallback.hip_m),
        ..*fallback
    }
}

#[allow(clippy::too_many_arguments)]
fn size(
    name: &str,
    height: f64,
    bust: f64,
    waist: f64,
    hip: f64,
    arm: f64,
    inseam: f64,
) -> ChartSize {
    ChartSize {
        name: name.into(),
        body: Body {
            height_m: height,
            bust_m: bust,
            waist_m: waist,
            hip_m: hip,
            arm_m: arm,
            inseam_m: inseam,
        },
    }
}

/// A run of sizes from a medium figure by equal steps: `labels` smallest first, `medium` the
/// index of the figure given, girth steps in metres, one height class.
fn run(
    labels: &[&str],
    medium: usize,
    figure: [f64; 6],
    bust_step: f64,
    waist_step: f64,
    hip_step: f64,
) -> Vec<ChartSize> {
    labels
        .iter()
        .enumerate()
        .map(|(i, label)| {
            let n = i as f64 - medium as f64;
            size(
                label,
                figure[0],
                figure[1] + bust_step * n,
                figure[2] + waist_step * n,
                figure[3] + hip_step * n,
                figure[4],
                figure[5],
            )
        })
        .collect()
}

/// The charts FashionCraft ships. Each note says what its labels are.
pub fn presets() -> Vec<SizeChart> {
    let women = [1.68, 0.88, 0.70, 0.94, 0.60, 0.78];
    let men = [1.78, 0.96, 0.84, 0.98, 0.64, 0.82];
    vec![
        SizeChart {
            id: "women-4cm".into(),
            name: "Women, 4 cm steps".into(),
            note: "FashionCraft's own run: a medium figure (bust 88, waist 70, hip 94, height 168 cm) stepped by 4 cm at every girth, the interval the sizing standard uses between adjacent bust sizes; one height class. Labels are the usual ready-to-wear ones and vary by retailer.".into(),
            sizes: run(&["XXS", "XS", "S", "M", "L", "XL", "XXL", "3XL"], 3, women, 0.04, 0.04, 0.04),
        },
        SizeChart {
            id: "women-5cm".into(),
            name: "Women, 5 cm steps".into(),
            note: "The same medium figure stepped by 5 cm, the trade's old 2 in grade, at every girth; one height class. Labels vary by retailer.".into(),
            sizes: run(&["XS", "S", "M", "L", "XL", "XXL"], 2, women, 0.05, 0.05, 0.05),
        },
        SizeChart {
            id: "women-6cm".into(),
            name: "Women, 6 cm steps (flat cutting)".into(),
            note: "The same medium figure stepped by 6 cm, the wider interval used for loose, flat-cut garments; one height class. Labels vary by retailer.".into(),
            sizes: run(&["XS", "S", "M", "L", "XL"], 2, women, 0.06, 0.06, 0.06),
        },
        SizeChart {
            id: "men-4cm".into(),
            name: "Men, 4 cm steps".into(),
            note: "FashionCraft's own run: a medium figure (chest 96, waist 84, hip 98, height 178 cm) stepped by 4 cm at chest, waist and hip, the standard's chest interval, with a 12 cm drop from chest to waist throughout; one height class. Chest in centimetres is the designation the standard uses; the letters are the usual ready-to-wear ones and vary by retailer.".into(),
            sizes: run(&["XS", "S", "M", "L", "XL", "XXL", "3XL"], 2, men, 0.04, 0.04, 0.04),
        },
        SizeChart {
            id: "men-5cm".into(),
            name: "Men, 5 cm steps".into(),
            note: "The same medium man stepped by 5 cm, the trade's 2 in chest grade, at every girth; one height class. Labels vary by retailer.".into(),
            sizes: run(&["S", "M", "L", "XL", "XXL"], 1, men, 0.05, 0.05, 0.05),
        },
    ]
}

/// A shipped chart by id.
pub fn preset(id: &str) -> Option<SizeChart> {
    presets().into_iter().find(|c| c.id == id)
}
