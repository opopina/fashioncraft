//! Grade rules written from the bodies: how a size's growth over the base body is spread
//! over the points of each piece.
//!
//! The model is the one the grading chapters of the pattern-cutting manuals describe point by
//! point (Aldrich's *Metric Pattern Cutting*, Armstrong's *Patternmaking for Fashion Design*;
//! see `docs/grading.md`), written as two rules that reproduce their tables within rounding:
//!
//! - **Across.** The garment's girth at a body level grows by the body's increment at that
//!   level, kept so the ease never drifts. Every piece of a family (the tops, the skirts, the
//!   trousers) carries a **share** of it, counted over all its copies; the piece's drawn width
//!   grows by that share divided by how many times it is cut. Within the piece the growth is
//!   spread **linearly from an anchor line** (the fold or centre edge, or the middle of the
//!   piece): a point moves across by its distance from the anchor as a fraction of the piece's
//!   width at its level, so the side seam takes the whole width's growth, a mid-armhole point
//!   half of it, a neck point its small part, and no point moves more than the outline does at
//!   its level (a flared hem grows like the hip). Between levels the increment interpolates;
//!   above the top level and below the bottom one it holds, and a corner out there at the end
//!   of a straight edge that runs through the level (an underarm above the bust line, a hem
//!   corner below the hip line) is graded as the edge's crossing, so the outline grows at the
//!   level exactly what the level asks.
//! - **Along.** Lengths scale with the body's height about an anchor level (the bust line of
//!   a top, the hip line of a skirt or trousers), plus the small girth-linked depths the
//!   manuals add within one height class: the armscye depth with the bust, the waist-to-hip
//!   depth with the hip. Sleeves follow the arm, trouser legs the inside leg.
//!
//! The engine writes ordinary point rules: the result is a grading like any typed by hand,
//! and the drafter edits it as one. It never reads a drape.
use super::{Grading, Rule, SizeGroup, Target, body::Level, chart::GarmentKind, ease};
use crate::garment::{GarmentTemplate, polygon::PolygonPattern, template::Panel};
use glam::DVec2;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Armscye depth growth as a share of the bust increment (the manuals add about 5 mm of
/// depth per 5 cm of bust within one height class).
pub const SCYE_PER_BUST: f64 = 0.10;
/// Waist-to-hip depth growth as a share of the hip increment (about 3 mm per 5 cm).
pub const WAIST_HIP_PER_HIP: f64 = 0.06;
/// Sleeve width growth at the top arm as a share of the bust increment (about 1.6 cm per
/// 5 cm of bust), and at the wrist (about 0.5 cm per 5 cm).
pub const SLEEVE_TOP_PER_BUST: f64 = 0.32;
pub const SLEEVE_WRIST_PER_BUST: f64 = 0.10;

/// What a piece is, for the growth it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PieceKind {
    BodiceBack,
    BodiceFront,
    /// The side body of a tailored jacket, between the back and the forepart.
    SideBody,
    Sleeve,
    SkirtBack,
    SkirtFront,
    TrouserBack,
    TrouserFront,
    /// Not graded by the engine: collars, cuffs, pockets, bands.
    Other,
}

/// Pieces whose shares of a level's growth are split among them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Family {
    Tops,
    Skirts,
    Trousers,
}

impl PieceKind {
    pub const ALL: [Self; 9] = [
        Self::BodiceBack,
        Self::BodiceFront,
        Self::SideBody,
        Self::Sleeve,
        Self::SkirtBack,
        Self::SkirtFront,
        Self::TrouserBack,
        Self::TrouserFront,
        Self::Other,
    ];
    /// English label, the source text for the interface.
    pub fn label(self) -> &'static str {
        match self {
            Self::BodiceBack => "Bodice back",
            Self::BodiceFront => "Bodice front",
            Self::SideBody => "Side body",
            Self::Sleeve => "Sleeve",
            Self::SkirtBack => "Skirt back",
            Self::SkirtFront => "Skirt front",
            Self::TrouserBack => "Trouser back",
            Self::TrouserFront => "Trouser front",
            Self::Other => "Other (not graded)",
        }
    }
    pub fn family(self) -> Option<Family> {
        match self {
            Self::BodiceBack | Self::BodiceFront | Self::SideBody => Some(Family::Tops),
            Self::SkirtBack | Self::SkirtFront => Some(Family::Skirts),
            Self::TrouserBack | Self::TrouserFront => Some(Family::Trousers),
            Self::Sleeve | Self::Other => None,
        }
    }
    /// The body levels the piece's width follows.
    pub fn levels(self) -> &'static [Level] {
        match self.family() {
            Some(Family::Tops) => &[Level::Bust, Level::Waist, Level::Hip],
            Some(Family::Skirts | Family::Trousers) => &[Level::Waist, Level::Hip],
            None => &[],
        }
    }
    /// The level the piece's length grows away from.
    pub fn along_anchor(self) -> Option<Level> {
        match self.family() {
            Some(Family::Tops) => Some(Level::Bust),
            Some(Family::Skirts | Family::Trousers) => Some(Level::Hip),
            None => None,
        }
    }
}

/// The line a piece's width grows away from.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Anchor {
    /// The middle of the piece at each level: both sides grow alike.
    #[default]
    Centre,
    /// A boundary of the piece that stays put: the fold, or a centre seam.
    Edge(String),
}

/// How one piece is graded by the engine: draft data, kept with the grading.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GradeFrame {
    pub kind: PieceKind,
    #[serde(default)]
    pub anchor: Anchor,
    /// The piece's share of its family's girth growth, in place of the distribution's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub share: Option<f64>,
}

impl GradeFrame {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(s) = self.share
            && !(s.is_finite() && (0. ..=1.).contains(&s))
        {
            return Err("A piece's share of the growth is between 0 and 1".into());
        }
        if let Anchor::Edge(e) = &self.anchor
            && e.trim().is_empty()
        {
            return Err("An anchor edge needs a name".into());
        }
        Ok(())
    }
}

/// How a family's girth growth is split among its pieces: the shares, by kind, that the
/// pieces present are normalised from.
#[derive(Clone, Debug, PartialEq)]
pub struct Distribution {
    pub id: String,
    pub name: String,
    pub note: String,
    pub shares: BTreeMap<PieceKind, f64>,
}

impl Distribution {
    /// The share of `kind` before normalising; kinds not listed take an even share.
    pub fn share(&self, kind: PieceKind) -> f64 {
        self.shares.get(&kind).copied().unwrap_or(0.5)
    }
}

fn distribution(id: &str, name: &str, note: &str, shares: &[(PieceKind, f64)]) -> Distribution {
    Distribution {
        id: id.into(),
        name: name.into(),
        note: note.into(),
        shares: shares.iter().copied().collect(),
    }
}

/// The shipped distributions.
pub fn distributions() -> Vec<Distribution> {
    use PieceKind::*;
    vec![
        distribution(
            "even",
            "Even: front and back alike",
            "Flat cutting: every piece of a front/back pair takes half the growth at every level.",
            &[],
        ),
        distribution(
            "form",
            "Form bodice: 2/5 back, 3/5 front",
            "Darted form blocks: the front side seam takes more of the bust growth than the back's; skirts and trousers stay even.",
            &[(BodiceBack, 0.4), (BodiceFront, 0.6)],
        ),
        distribution(
            "tailored",
            "Tailored jacket: back, side body, forepart",
            "Three-piece jackets: the back takes a quarter of the growth, the side body a third and the forepart the rest.",
            &[(BodiceBack, 0.25), (SideBody, 0.35), (BodiceFront, 0.40)],
        ),
    ]
}

pub fn distribution_by_id(id: &str) -> Option<Distribution> {
    distributions().into_iter().find(|d| d.id == id)
}

/// A guess at a piece's kind from its name and the kind of garment.
pub fn guess_kind(panel: &Panel, garment: Option<GarmentKind>) -> PieceKind {
    let text = format!("{} {}", panel.id, panel.name).to_lowercase();
    let has = |w: &str| text.contains(w);
    if has("sleeve") {
        return PieceKind::Sleeve;
    }
    if [
        "collar", "cuff", "pocket", "band", "facing", "belt", "yoke", "placket", "flap",
    ]
    .iter()
    .any(|w| has(w))
    {
        return PieceKind::Other;
    }
    let (back, front, side) = match garment {
        Some(GarmentKind::Skirt) => (PieceKind::SkirtBack, PieceKind::SkirtFront, None),
        Some(GarmentKind::Trousers) => (PieceKind::TrouserBack, PieceKind::TrouserFront, None),
        _ => (
            PieceKind::BodiceBack,
            PieceKind::BodiceFront,
            Some(PieceKind::SideBody),
        ),
    };
    if let Some(side) = side
        && has("side")
        && !has("front")
        && !has("back")
    {
        return side;
    }
    if has("back") {
        back
    } else if has("front") {
        front
    } else {
        PieceKind::Other
    }
}

/// A guess at a piece's frame: its kind from its name, the fold edge as the anchor when it
/// has one, else the centre.
pub fn guess_frame(panel: &Panel, garment: Option<GarmentKind>) -> GradeFrame {
    let fold = panel.cutting.fold_edge.as_ref().filter(|edge| {
        panel
            .polygon
            .as_ref()
            .is_some_and(|p| p.edges.contains(edge))
    });
    GradeFrame {
        kind: guess_kind(panel, garment),
        anchor: fold.map_or(Anchor::Centre, |e| Anchor::Edge(e.clone())),
        share: None,
    }
}

/// The frames the engine will use: the grading's where set, else a guess per piece.
pub fn effective_frames(
    template: &GarmentTemplate,
    garment: Option<GarmentKind>,
) -> BTreeMap<String, GradeFrame> {
    let stored = template.grading.as_ref().map(|g| &g.frames);
    template
        .panels
        .iter()
        .filter(|p| p.polygon.is_some())
        .map(|p| {
            let frame = stored
                .and_then(|f| f.get(&p.id))
                .cloned()
                .unwrap_or_else(|| guess_frame(p, garment));
            (p.id.clone(), frame)
        })
        .collect()
}

/// One piece the engine graded.
#[derive(Clone, Debug, PartialEq)]
pub struct PieceReport {
    pub panel: String,
    pub kind: PieceKind,
    /// The normalised share of its family's growth the piece's copies carry; 0 for sleeves.
    pub share: f64,
}

/// The rules the engine wrote, with what it left out.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Written {
    /// Rules by panel id and point (the boundary that starts at it), every point listed.
    pub rules: BTreeMap<String, BTreeMap<String, Rule>>,
    pub pieces: Vec<PieceReport>,
    /// Pieces that got no rules, with the reason.
    pub skipped: Vec<(String, String)>,
    /// Sizes of the group without a body: nothing grows in them.
    pub unbodied: Vec<String>,
}

impl Written {
    /// The point rules of every size, as a count.
    pub fn rule_count(&self) -> usize {
        self.rules
            .values()
            .map(|r| r.values().filter(|rule| !rule.is_zero()).count())
            .sum()
    }
}

/// Linear interpolation of `(y, value)` samples sorted by `y`, held at the ends.
fn lerp_at(samples: &[(f64, f64)], y: f64) -> f64 {
    match samples {
        [] => 0.,
        [(_, v)] => *v,
        _ => {
            if y <= samples[0].0 {
                return samples[0].1;
            }
            if y >= samples[samples.len() - 1].0 {
                return samples[samples.len() - 1].1;
            }
            for pair in samples.windows(2) {
                let ((y0, v0), (y1, v1)) = (pair[0], pair[1]);
                if y <= y1 {
                    let t = if y1 > y0 { (y - y0) / (y1 - y0) } else { 0. };
                    return v0 + (v1 - v0) * t;
                }
            }
            samples[samples.len() - 1].1
        }
    }
}

/// Board x where the boundary `name` of `poly` crosses the board line `v`, else the
/// boundary's mean x (a fold the line runs along, or misses).
fn edge_board_x(poly: &PolygonPattern, at: ease::Placement2d, name: &str, v: f64) -> Option<f64> {
    let pts = poly.named_boundary(name)?;
    let board: Vec<DVec2> = pts
        .iter()
        .map(|p| at.origin + ease::rotate(*p, at.angle_degrees))
        .collect();
    for pair in board.windows(2) {
        let (da, db) = (pair[0].y - v, pair[1].y - v);
        if (da < 0.) != (db < 0.) && da != db {
            let t = da / (da - db);
            return Some(pair[0].x + (pair[1].x - pair[0].x) * t);
        }
    }
    (!board.is_empty()).then(|| board.iter().map(|p| p.x).sum::<f64>() / board.len() as f64)
}

/// The piece's extent along the board line `v`: leftmost and rightmost crossing, board x,
/// and the anchor's x there.
fn extent_at(
    poly: &PolygonPattern,
    at: ease::Placement2d,
    anchor: &Anchor,
    v: f64,
) -> Option<(f64, f64, f64)> {
    let spans = ease::spans_at_level(poly, at, v)?;
    let [a, b] = ease::pick_span(&spans, at)?;
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for p in [a, b] {
        let x = (at.origin + ease::rotate(p, at.angle_degrees)).x;
        lo = lo.min(x);
        hi = hi.max(x);
    }
    let x0 = match anchor {
        Anchor::Centre => (lo + hi) * 0.5,
        Anchor::Edge(name) => edge_board_x(poly, at, name, v).unwrap_or((lo + hi) * 0.5),
    };
    Some((lo, hi, x0))
}

/// Write the rules of every piece of `group` for every size with a body, from the growth of
/// that size's body over the base's. `levels` gives the board line of each body level;
/// `frames` says what each piece is (missing pieces are guessed); `placements` are the
/// pieces' board placements, indexed like `template.panels`.
pub fn distribute(
    template: &GarmentTemplate,
    placements: &[ease::Placement2d],
    group: &SizeGroup,
    frames: &BTreeMap<String, GradeFrame>,
    distribution: &Distribution,
    levels: &[(Level, f64)],
) -> Result<Written, String> {
    let base = group
        .bodies
        .get(&group.base)
        .copied()
        .ok_or_else(|| "The base size needs a body to grade from".to_string())?;
    let mut out = Written::default();
    let growth: Vec<(String, super::body::Body)> = group
        .sizes
        .iter()
        .filter(|s| !group.is_base(&s.id))
        .filter_map(|s| match group.bodies.get(&s.id) {
            Some(body) => Some((s.id.clone(), *body - base)),
            None => {
                out.unbodied.push(s.id.clone());
                None
            }
        })
        .collect();
    let grading = template.grading.as_ref();
    // The group's pieces with their frames.
    let pieces: Vec<(usize, GradeFrame)> = template
        .panels
        .iter()
        .enumerate()
        .filter(|(_, p)| {
            p.polygon.is_some()
                && grading
                    .and_then(|g| g.group_of(&p.id))
                    .is_some_and(|g| g.id == group.id)
        })
        .map(|(i, p)| {
            let frame = frames
                .get(&p.id)
                .cloned()
                .unwrap_or_else(|| guess_frame(p, None));
            (i, frame)
        })
        .collect();
    // Shares normalised within each family over the pieces present.
    let mut family_sum: BTreeMap<Family, f64> = BTreeMap::new();
    for (_, frame) in &pieces {
        if let Some(family) = frame.kind.family() {
            let share = frame.share.unwrap_or(distribution.share(frame.kind));
            *family_sum.entry(family).or_default() += share;
        }
    }
    let level_v = |level: Level| levels.iter().find(|(l, _)| *l == level).map(|(_, v)| *v);
    for (i, frame) in &pieces {
        let panel = &template.panels[*i];
        let poly = panel.polygon.as_ref().expect("filtered");
        let Some(at) = placements.get(*i).copied() else {
            out.skipped
                .push((panel.id.clone(), "No board placement".into()));
            continue;
        };
        if frame.kind == PieceKind::Other {
            out.skipped
                .push((panel.id.clone(), "Not graded: give the piece a kind".into()));
            continue;
        }
        let share = match frame.kind.family() {
            Some(family) => {
                let sum = family_sum.get(&family).copied().unwrap_or(0.);
                if sum > 0. {
                    frame.share.unwrap_or(distribution.share(frame.kind)) / sum
                } else {
                    0.
                }
            }
            None => 0.,
        };
        let board: Vec<DVec2> = poly
            .points
            .iter()
            .map(|p| at.origin + ease::rotate(*p, at.angle_degrees))
            .collect();
        let y_top = board.iter().map(|p| p.y).fold(f64::INFINITY, f64::min);
        let y_bot = board.iter().map(|p| p.y).fold(f64::NEG_INFINITY, f64::max);
        let x_lo = board.iter().map(|p| p.x).fold(f64::INFINITY, f64::min);
        let x_hi = board.iter().map(|p| p.x).fold(f64::NEG_INFINITY, f64::max);
        // The body levels that cross the piece, in board order; the bust line read under
        // the underarm of a piece with its sleeves cut on.
        let mut crossed: Vec<(Level, f64)> = frame
            .kind
            .levels()
            .iter()
            .filter_map(|l| level_v(*l).map(|v| (*l, v)))
            .map(|(l, v)| match l {
                Level::Bust => (l, ease::underarm_line(poly, at, v, level_v(Level::Waist))),
                _ => (l, v),
            })
            .filter(|(_, v)| extent_at(poly, at, &frame.anchor, *v).is_some())
            .collect();
        crossed.sort_by(|a, b| a.1.total_cmp(&b.1));
        if frame.kind.family().is_some() && crossed.is_empty() {
            out.skipped.push((
                panel.id.clone(),
                "No body level crosses the piece on the board: lay it beside the silhouette".into(),
            ));
            continue;
        }
        let along_anchor_y = match frame.kind.along_anchor() {
            Some(level) => crossed
                .iter()
                .min_by_key(|(l, _)| (*l as i64 - level as i64).abs())
                .map(|(_, v)| *v)
                .unwrap_or(y_top),
            None => y_top,
        };
        let at_level = |level: Level| crossed.iter().find(|(l, _)| *l == level).map(|(_, v)| *v);
        let multiplicity = f64::from(ease::multiplicity(panel).max(1));
        let mut rules: BTreeMap<String, Rule> = BTreeMap::new();
        for (k, b) in board.iter().enumerate() {
            let mut rule = Rule::default();
            for (size, d) in &growth {
                // Across.
                let dx = if frame.kind == PieceKind::Sleeve {
                    let w = x_hi - x_lo;
                    if w > 1e-9 {
                        let t = if y_bot > y_top {
                            ((b.y - y_top) / (y_bot - y_top)).clamp(0., 1.)
                        } else {
                            0.
                        };
                        let per_bust =
                            SLEEVE_TOP_PER_BUST + (SLEEVE_WRIST_PER_BUST - SLEEVE_TOP_PER_BUST) * t;
                        let f = ((b.x - (x_lo + x_hi) * 0.5) / w).clamp(-0.5, 0.5);
                        f * per_bust * d.bust_m
                    } else {
                        0.
                    }
                } else if crossed.is_empty() {
                    0.
                } else {
                    let (y_first, y_last) = (crossed[0].1, crossed[crossed.len() - 1].1);
                    let y_ref = b.y.clamp(y_first, y_last);
                    let increments: Vec<(f64, f64)> =
                        crossed.iter().map(|(l, v)| (*v, d.girth(*l))).collect();
                    let dg = lerp_at(&increments, y_ref);
                    // A corner outside the levels at the end of a straight edge that runs
                    // through the nearest level is graded as that crossing, so the outline
                    // grows at the level exactly what the level asks.
                    let mut x = b.x;
                    if b.y < y_first || b.y > y_last {
                        let n = board.len();
                        for e in [k, (k + n - 1) % n] {
                            if poly.curves.contains_key(&poly.edges[e]) {
                                continue;
                            }
                            let (a, c) = (board[e], board[(e + 1) % n]);
                            let (da, dc) = (a.y - y_ref, c.y - y_ref);
                            if da != 0. && dc != 0. && (da < 0.) != (dc < 0.) {
                                x = a.x + (c.x - a.x) * da / (da - dc);
                                break;
                            }
                        }
                    }
                    match extent_at(poly, at, &frame.anchor, y_ref) {
                        Some((lo, hi, x0)) if hi - lo > 1e-9 => {
                            let w = hi - lo;
                            let f = ((x - x0) / w).clamp((lo - x0) / w, (hi - x0) / w);
                            f * share * dg / multiplicity
                        }
                        _ => 0.,
                    }
                };
                // Along.
                let dy = match frame.kind.family() {
                    None => {
                        // A sleeve: the arm, from the crown down.
                        if y_bot > y_top {
                            (b.y - y_top) / (y_bot - y_top) * d.arm_m
                        } else {
                            0.
                        }
                    }
                    Some(family) => {
                        let height = if base.height_m > 0. {
                            (b.y - along_anchor_y) * d.height_m / base.height_m
                        } else {
                            0.
                        };
                        let waist_hip = match (at_level(Level::Waist), at_level(Level::Hip)) {
                            (Some(yw), Some(yh)) if yh > yw => Some((yw, yh)),
                            _ => None,
                        };
                        match family {
                            Family::Tops => {
                                let mut g = 0.;
                                if let Some(yb) = at_level(Level::Bust)
                                    && b.y < yb
                                    && yb > y_top
                                {
                                    g -= (yb - b.y) / (yb - y_top) * SCYE_PER_BUST * d.bust_m;
                                }
                                if let Some((yw, yh)) = waist_hip
                                    && b.y > yw
                                {
                                    g += (b.y - yw) / (yh - yw) * WAIST_HIP_PER_HIP * d.hip_m;
                                }
                                height + g
                            }
                            Family::Skirts => {
                                let g = waist_hip.map_or(0., |(yw, yh)| {
                                    (b.y - yh) / (yh - yw) * WAIST_HIP_PER_HIP * d.hip_m
                                });
                                height + g
                            }
                            Family::Trousers => {
                                if b.y > along_anchor_y && y_bot > along_anchor_y {
                                    // The leg follows the inside leg.
                                    (b.y - along_anchor_y) / (y_bot - along_anchor_y) * d.inseam_m
                                } else {
                                    let g = waist_hip.map_or(0., |(yw, yh)| {
                                        (b.y - yh) / (yh - yw) * WAIST_HIP_PER_HIP * d.hip_m
                                    });
                                    height + g
                                }
                            }
                        }
                    }
                };
                let delta = ease::rotate(DVec2::new(dx, dy), -at.angle_degrees);
                if delta != DVec2::ZERO && delta.is_finite() {
                    rule.deltas.insert(size.clone(), delta);
                }
            }
            rules.insert(poly.edges[k].clone(), rule);
        }
        out.pieces.push(PieceReport {
            panel: panel.id.clone(),
            kind: frame.kind,
            share,
        });
        out.rules.insert(panel.id.clone(), rules);
    }
    Ok(out)
}

impl Grading {
    /// Set, or with `None` clear, the engine's frame of a piece.
    pub fn set_frame(&mut self, panel: &str, frame: Option<GradeFrame>) -> Result<(), String> {
        match frame {
            Some(f) => {
                f.validate()?;
                self.frames.insert(panel.to_string(), f);
            }
            None => {
                self.frames.remove(panel);
            }
        }
        Ok(())
    }
    /// Write the engine's rules: every listed point becomes a grade point with its rule.
    pub fn write_rules(&mut self, written: &Written) -> Result<(), String> {
        for (panel, rules) in &written.rules {
            for (edge, rule) in rules {
                self.set_rule(
                    &Target::Point {
                        panel: panel.clone(),
                        edge: edge.clone(),
                    },
                    rule.clone(),
                )?;
            }
        }
        Ok(())
    }
}

/// The garment refitted from the body it was drafted for, `base`, to `target`: a one-size
/// grade written by the engine and baked into the pieces, which keep their names, curves,
/// notches, holes, lines and seams. A grading the garment already has keeps its rules, and
/// its base body becomes `target` where it had one. `levels`, `frames`, `distribution` and
/// `placements` are as for [`distribute`]. Returns the template and what the engine wrote.
pub fn refit(
    template: &GarmentTemplate,
    placements: &[ease::Placement2d],
    levels: &[(Level, f64)],
    frames: &BTreeMap<String, GradeFrame>,
    distribution: &Distribution,
    base: super::body::Body,
    target: super::body::Body,
) -> Result<(GarmentTemplate, Written), String> {
    base.validate()?;
    target.validate()?;
    if !template.panels.iter().any(|p| p.polygon.is_some()) {
        return Err("No pieces with an outline to refit".into());
    }
    let mut t = template.clone();
    let original = t.grading.take();
    let mut g = Grading::new("Fit", &["Base", "Fit"], 0)?;
    let group_id = g.groups[0].id.clone();
    let fit_id = g.groups[0].sizes[1].id.clone();
    g.set_body(&group_id, &g.groups[0].base.clone(), base)?;
    g.set_body(&group_id, &fit_id, target)?;
    t.grading = Some(g);
    let group = t.grading.as_ref().expect("set").groups[0].clone();
    let written = distribute(&t, placements, &group, frames, distribution, levels)?;
    t.grading.as_mut().expect("set").write_rules(&written)?;
    let mut out = super::apply::template_in_size(&t, &group_id, &fit_id)?;
    // Baking moves a piece's material origin so its coordinates start at zero; the 3D
    // placement is moved back by `template_in_size`, and the board layout is here, so the
    // piece stays where the drafter laid it beside the silhouette.
    for (i, (before, after)) in template.panels.iter().zip(&mut out.panels).enumerate() {
        let (Some(a), Some(b)) = (&before.polygon, &after.polygon) else {
            continue;
        };
        let Some((p, q)) = a.points.first().zip(b.points.first()) else {
            continue;
        };
        let moved = written
            .rules
            .get(&before.id)
            .and_then(|r| r.get(&a.edges[0]))
            .and_then(|rule| rule.deltas.get(&fit_id))
            .copied()
            .unwrap_or(DVec2::ZERO);
        let shift = *q - *p - moved;
        if shift.length() > 1e-12 {
            let at = placements.get(i).copied().unwrap_or(ease::Placement2d {
                origin: crate::authoring::layout(template, i),
                angle_degrees: before.layout_rotation_degrees,
            });
            after.layout_2d = Some(at.origin - ease::rotate(shift, at.angle_degrees));
        }
    }
    if let Some(mut og) = original {
        for group in &mut og.groups {
            if group.bodies.contains_key(&group.base) {
                group.bodies.insert(group.base.clone(), target);
            }
        }
        og.validate()?;
        out.grading = Some(og);
    }
    Ok((out, written))
}
