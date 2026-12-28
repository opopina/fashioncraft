//! Ease per body level and size: the garment's girth at the bust, waist and hip lines,
//! measured on the 2D pattern, against the body each size is graded for.
//!
//! A level is a horizontal line on the 2D board (the board draws the mannequin's bust, waist
//! and hip levels across it, lined up with its silhouette). Where that line crosses a piece in
//! the base size, the piece's width is the material distance between the crossings of its
//! outline at the piece's middle (a cut-on sleeve the line also cuts is left out); the same
//! crossing points are mapped through the size's grading field, so a
//! graded size is measured along the same line of the pattern, wherever the grade moved it.
//! The garment's girth at the level is the sum of the pieces' widths, each counted as many
//! times as it is cut and twice when it is cut on the fold. Ease is the garment's girth less
//! the body's girth at that level, from the size's [`Body`].
//!
//! Limits: dart intake inside the outline is not subtracted (the waist of a darted bodice
//! reads wider than it is sewn), and a piece the line does not cross contributes nothing,
//! which the result lists so the drafter can lay the piece beside the silhouette.
use super::{
    SizeGroup, apply,
    body::{Body, Level},
};
use crate::garment::GarmentTemplate;
use glam::DVec2;
use std::collections::BTreeMap;

/// Where a piece sits on the 2D board: its material origin and its rotation, degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement2d {
    pub origin: DVec2,
    pub angle_degrees: f64,
}

/// One piece's width along a level in one size.
#[derive(Clone, Debug, PartialEq)]
pub struct PieceWidth {
    pub panel: String,
    /// Material width across the piece along the level, metres: the span at the piece's
    /// middle (a cut-on sleeve the line also runs through is not counted).
    pub width_m: f64,
    /// How many times the width counts in the garment: cut as drawn plus mirrored, doubled
    /// on the fold.
    pub multiplicity: u32,
}

/// The garment and the body at one level in one size.
#[derive(Clone, Debug, PartialEq)]
pub struct LevelEase {
    pub level: Level,
    /// The garment's girth at the level, metres.
    pub garment_m: f64,
    /// The body's girth, when the size has a body.
    pub body_m: Option<f64>,
    pub pieces: Vec<PieceWidth>,
    /// Pieces of the group the level does not cross on the board.
    pub missed: Vec<String>,
}

impl LevelEase {
    /// Garment less body, when the size has a body.
    pub fn ease_m(&self) -> Option<f64> {
        self.body_m.map(|b| self.garment_m - b)
    }
}

/// Ease at every level for every size of a group, by size id.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EaseTable {
    pub sizes: BTreeMap<String, Vec<LevelEase>>,
}

impl EaseTable {
    pub fn at(&self, size: &str, level: Level) -> Option<&LevelEase> {
        self.sizes.get(size)?.iter().find(|e| e.level == level)
    }
    /// How far a size's ease at a level has drifted from the base's, metres.
    pub fn drift_m(&self, group: &SizeGroup, size: &str, level: Level) -> Option<f64> {
        let base = self.at(&group.base, level)?.ease_m()?;
        Some(self.at(size, level)?.ease_m()? - base)
    }
}

pub(super) fn rotate(p: DVec2, degrees: f64) -> DVec2 {
    let (s, c) = degrees.to_radians().sin_cos();
    DVec2::new(c * p.x - s * p.y, s * p.x + c * p.y)
}

/// Material points where the horizontal board line `v` crosses the outline of `poly` placed
/// at `at`, paired into the spans inside the piece, in board order. `None` when the outline
/// cannot be sampled.
pub(super) fn spans_at_level(
    poly: &crate::garment::polygon::PolygonPattern,
    at: Placement2d,
    v: f64,
) -> Option<Vec<[DVec2; 2]>> {
    let mut crossings: Vec<(f64, DVec2)> = vec![];
    for name in &poly.edges {
        let pts = poly.named_boundary(name)?;
        for pair in pts.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let (pa, pb) = (
                at.origin + rotate(a, at.angle_degrees),
                at.origin + rotate(b, at.angle_degrees),
            );
            // Half-open on the upper end so a vertex on the line counts once.
            let (da, db) = (pa.y - v, pb.y - v);
            if (da < 0.) == (db < 0.) || da == db {
                continue;
            }
            let t = da / (da - db);
            crossings.push((pa.x + (pb.x - pa.x) * t, a + (b - a) * t));
        }
    }
    crossings.sort_by(|a, b| a.0.total_cmp(&b.0));
    if crossings.len() % 2 == 1 {
        crossings.pop();
    }
    Some(
        crossings
            .chunks(2)
            .map(|pair| [pair[0].1, pair[1].1])
            .collect(),
    )
}

/// Of the spans a level line cuts through a piece, the one the piece's body is: the span
/// holding the middle of the piece's extent along the line, else the widest. A cut-on sleeve
/// the line also runs through is left out, as a drafter leaves it out with the tape.
pub(super) fn pick_span(spans: &[[DVec2; 2]], at: Placement2d) -> Option<[DVec2; 2]> {
    let x = |p: DVec2| (at.origin + rotate(p, at.angle_degrees)).x;
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for [a, b] in spans {
        lo = lo.min(x(*a)).min(x(*b));
        hi = hi.max(x(*a)).max(x(*b));
    }
    let middle = (lo + hi) * 0.5;
    spans
        .iter()
        .find(|[a, b]| {
            let (p, q) = (x(*a).min(x(*b)), x(*a).max(x(*b)));
            p <= middle && middle <= q
        })
        .or_else(|| {
            spans
                .iter()
                .max_by(|a, b| a[0].distance(a[1]).total_cmp(&b[0].distance(b[1])))
        })
        .copied()
}

/// Steps taken between a level and the next when looking for the underarm.
const UNDERARM_STEPS: usize = 48;

/// Where a piece's bust is read: the level line `v`, unless the piece has sleeves cut on and
/// the line runs through them above the underarm, in which case the first line below it, down
/// to `below` (the waist line), where the sleeves part from the body, just under the underarm,
/// as a drafter measures a kimono block. A piece the line cuts in one or two spans all the
/// way down is read at `v`.
pub fn underarm_line(
    poly: &crate::garment::polygon::PolygonPattern,
    at: Placement2d,
    v: f64,
    below: Option<f64>,
) -> f64 {
    let Some(below) = below.filter(|b| *b > v) else {
        return v;
    };
    let spans_at = |y: f64| spans_at_level(poly, at, y).map_or(0, |s| s.len());
    if spans_at(v) >= 3 {
        return v;
    }
    for k in 1..=UNDERARM_STEPS {
        let y = v + (below - v) * k as f64 / UNDERARM_STEPS as f64;
        if spans_at(y) >= 3 {
            return y;
        }
    }
    v
}

/// How many times a piece's width counts in the garment.
pub fn multiplicity(panel: &crate::garment::template::Panel) -> u32 {
    let cut = panel.cutting.right + panel.cutting.left;
    let on_fold = panel.cutting.fold_edge.as_ref().is_some_and(|edge| {
        panel
            .polygon
            .as_ref()
            .is_some_and(|p| p.edges.contains(edge))
    });
    cut * if on_fold { 2 } else { 1 }
}

/// The garment's girth at the board line `v`: the pieces crossed by the line (those of
/// `group` when one is given, else every piece), each width counted by its multiplicity,
/// and the pieces missed. With `size`, a size of the group other than the base, the pieces
/// are measured in that size along the same line of the pattern. `placements` gives each
/// panel's board placement, indexed like `template.panels`. With `below`, the next level's
/// line, a piece whose sleeves are cut on is read under its underarm ([`underarm_line`]).
pub fn girth_at(
    template: &GarmentTemplate,
    placements: &[Placement2d],
    group: Option<&SizeGroup>,
    size: Option<&str>,
    v: f64,
    below: Option<f64>,
) -> Result<(Vec<PieceWidth>, Vec<String>), String> {
    let grading = template.grading.as_ref();
    let mut pieces = vec![];
    let mut missed = vec![];
    for (i, panel) in template.panels.iter().enumerate() {
        let in_group = group.is_none_or(|group| {
            grading
                .and_then(|g| g.group_of(&panel.id))
                .is_some_and(|g| g.id == group.id)
        });
        let (Some(poly), Some(at), true) = (&panel.polygon, placements.get(i), in_group) else {
            continue;
        };
        let v = underarm_line(poly, *at, v, below);
        let Some(spans) = spans_at_level(poly, *at, v) else {
            missed.push(panel.id.clone());
            continue;
        };
        if spans.is_empty() {
            missed.push(panel.id.clone());
            continue;
        }
        let Some([a, b]) = pick_span(&spans, *at) else {
            missed.push(panel.id.clone());
            continue;
        };
        let graded_size = size.filter(|s| group.is_some_and(|g| !g.is_base(s)));
        let width = match graded_size {
            None => a.distance(b),
            Some(size) => {
                let graded = apply::panel_in_size(template, &panel.id, size)?
                    .ok_or_else(|| format!("No polygon on {}", panel.id))?;
                graded.field.map(a).distance(graded.field.map(b))
            }
        };
        pieces.push(PieceWidth {
            panel: panel.id.clone(),
            width_m: width,
            multiplicity: multiplicity(panel),
        });
    }
    Ok((pieces, missed))
}

/// The ease table of `group` at `levels` (board `v` of each level) for every size, hidden
/// ones included.
pub fn table(
    template: &GarmentTemplate,
    placements: &[Placement2d],
    group: &SizeGroup,
    levels: &[(Level, f64)],
) -> Result<EaseTable, String> {
    let mut out = EaseTable::default();
    for size in &group.sizes {
        let body: Option<&Body> = group.bodies.get(&size.id);
        let mut rows = Vec::with_capacity(levels.len());
        for (k, (level, v)) in levels.iter().enumerate() {
            let below = (*level == Level::Bust)
                .then(|| levels.get(k + 1).map(|(_, b)| *b))
                .flatten();
            let (pieces, missed) =
                girth_at(template, placements, Some(group), Some(&size.id), *v, below)?;
            let garment_m = pieces
                .iter()
                .map(|p| p.width_m * f64::from(p.multiplicity))
                .sum();
            rows.push(LevelEase {
                level: *level,
                garment_m,
                body_m: body.map(|b| b.girth(*level)),
                pieces,
                missed,
            });
        }
        out.sizes.insert(size.id.clone(), rows);
    }
    Ok(out)
}

/// The garment as drawn, measured at `levels`, with no body: every piece when `group` is
/// `None`, else the group's pieces. What the size matcher reads.
pub fn base_girths(
    template: &GarmentTemplate,
    placements: &[Placement2d],
    group: Option<&SizeGroup>,
    levels: &[(Level, f64)],
) -> Result<Vec<LevelEase>, String> {
    levels
        .iter()
        .enumerate()
        .map(|(k, (level, v))| {
            let below = (*level == Level::Bust)
                .then(|| levels.get(k + 1).map(|(_, b)| *b))
                .flatten();
            let (pieces, missed) = girth_at(template, placements, group, None, *v, below)?;
            Ok(LevelEase {
                level: *level,
                garment_m: pieces
                    .iter()
                    .map(|p| p.width_m * f64::from(p.multiplicity))
                    .sum(),
                body_m: None,
                pieces,
                missed,
            })
        })
        .collect()
}

/// How far a piece's grain may lean from the body's vertical for its 3D placement to say
/// where its levels run (cosine of about 18°).
const UPRIGHT_COS: f64 = 0.95;

/// Where each piece hangs on the body, as a placement in the board's silhouette frame (the
/// top of the body's head at `v = 0`, `v` growing downward by the metre): a piece whose 3D placement keeps its material `v` axis
/// pointing down the body is read at the height that placement puts it, so the body's level
/// lines cross it where they cross the body, wherever it lies on the board. A piece turned
/// over or laid flat in 3D keeps its board placement from `fallback`. `head_top` is the
/// highest point of the avatar, metres, the world height the board's `v = 0` stands for.
pub fn placements_on_body(
    template: &GarmentTemplate,
    head_top: f64,
    fallback: &[Placement2d],
) -> Vec<Placement2d> {
    template
        .panels
        .iter()
        .enumerate()
        .map(|(i, panel)| {
            let board = fallback.get(i).copied().unwrap_or(Placement2d {
                origin: DVec2::ZERO,
                angle_degrees: 0.,
            });
            let down = panel.placement.rotation() * glam::DVec3::new(0., -1., 0.);
            if -down.y >= UPRIGHT_COS && head_top.is_finite() {
                Placement2d {
                    origin: DVec2::new(board.origin.x, head_top - panel.placement.translation.y),
                    angle_degrees: 0.,
                }
            } else {
                board
            }
        })
        .collect()
}
