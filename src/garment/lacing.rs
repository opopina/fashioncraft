//! Lacing: a cord threaded through eyelets, pulled to a tension and tied, as a corset's back,
//! a bodice's front or a boot is closed.
//!
//! A [`Lacing`] is the eyelets the cord passes through, in order, each a point of a piece in
//! its material coordinates (as a tack's ends are), and the length of cord between each pair
//! of consecutive eyelets once the lace is tied. Compiled, each stretch of cord is one stitch
//! of a `lace:<id>` seam with that rest length: ½·k·max(0, |xᵢ − xᵢ₊₁| − restᵢ)², a spring
//! that pulls only once the eyelets are further apart than the cord between them, nothing
//! while it hangs slack. The solvers, the GPU, the Newton reference and the contact exclusions
//! take it through the seam path, as they take a tack; `k` is the cord's stiffness in N/m.
//!
//! What this is not: the cord does not slide through the eyelets. Every stretch keeps the
//! length it was tied with, as if each eyelet gripped the lace (a laced corset is tightened
//! stretch by stretch for the same reason: the lace's friction at the eyelets is high), so
//! the tension is not equalised along the cord. Pulling the lace tighter is shortening every
//! stretch ([`Lacing::tighten`]); tying it where it hangs is setting every stretch to its
//! present length ([`current_lengths`]). A penalty holds the eyelets near their rest
//! distance; it is not a nonintersection guarantee, and the eyelets are points of the cloth,
//! not holes in it.
use super::{
    CompiledGarment, GarmentTemplate,
    seam::{BoundaryRef, Side},
    template::TackPoint,
};
use glam::{DVec2, DVec3};
use serde::{Deserialize, Serialize};

/// Prefix of the compiled seams that are laces.
pub const LACE_PREFIX: &str = "lace:";
/// Stiffness of a new lace's cord, N/m per stretch. Twice a tack's: a lace closes a garment
/// that pulls hard against it, and two stretches meet at every eyelet but the ends.
pub const LACE_STIFFNESS: f64 = 1000.;
/// Least and most a cord may be stiffened to, N/m.
pub const STIFFNESS_RANGE: [f64; 2] = [10., 100_000.];
/// Outer diameter of a drawn eyelet, metres: a small grommet's flange.
pub const EYELET_M: f64 = 0.009;
/// Most eyelets one lace runs through.
pub const MAX_EYELETS: usize = 400;
/// Diameter of the drawn cord, metres.
const CORD_M: f64 = 0.0024;
/// The pull at which a drawn cord is at its reddest, newtons.
const CORD_RED_N: f64 = 60.;

fn default_stiffness() -> f64 {
    LACE_STIFFNESS
}
fn default_eyelet() -> f64 {
    EYELET_M
}
fn yes() -> bool {
    true
}

/// A lace through eyelets of the cloth, in order, tied with a length of cord between each
/// pair of consecutive eyelets.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lacing {
    pub id: String,
    /// The eyelets the cord passes through, in order: two or more points of pieces.
    pub eyelets: Vec<TackPoint>,
    /// The cord between each pair of consecutive eyelets, metres, one entry per stretch
    /// (one fewer than the eyelets); empty means no cord to spare anywhere: every stretch
    /// pulls its eyelets together as a tack does.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rest_m: Vec<f64>,
    /// Stiffness of the cord, N/m: how hard a stretch pulls per metre it is stretched beyond
    /// its length.
    #[serde(default = "default_stiffness")]
    pub stiffness: f64,
    /// Tied, holding the cloth; untied, the cord still runs through the eyelets in the view
    /// but holds nothing.
    #[serde(default = "yes")]
    pub tied: bool,
    /// Outer diameter of the eyelets as drawn, metres (their look only).
    #[serde(default = "default_eyelet")]
    pub eyelet_m: f64,
}

impl Lacing {
    /// A tied lace through `eyelets` with no cord to spare (every stretch pulled tight).
    pub fn new(id: &str, eyelets: Vec<TackPoint>) -> Self {
        Self {
            id: id.into(),
            eyelets,
            rest_m: vec![],
            stiffness: LACE_STIFFNESS,
            tied: true,
            eyelet_m: EYELET_M,
        }
    }
    /// How many stretches of cord the lace has: one fewer than its eyelets.
    pub fn stretches(&self) -> usize {
        self.eyelets.len().saturating_sub(1)
    }
    /// The cord between eyelets `k` and `k + 1`, metres.
    pub fn rest(&self, k: usize) -> f64 {
        self.rest_m.get(k).copied().unwrap_or(0.)
    }
    /// All the cord between the first eyelet and the last, metres.
    pub fn total_rest_m(&self) -> f64 {
        (0..self.stretches()).map(|k| self.rest(k)).sum()
    }
    /// Shorten every stretch by `by` metres (never below none): pulling the lace tighter.
    /// A negative `by` lets it out.
    pub fn tighten(&mut self, by: f64) {
        let n = self.stretches();
        self.rest_m.resize(n, 0.);
        for r in &mut self.rest_m {
            *r = (*r - by).max(0.);
        }
        if self.rest_m.iter().all(|r| *r == 0.) {
            self.rest_m.clear();
        }
    }
    /// Whether the lace is well formed over `panels`: two or more eyelets on pieces that
    /// exist, a rest length per stretch or none, a stiffness in range.
    pub fn validate(&self, has_panel: impl Fn(&str) -> bool) -> Result<(), String> {
        if self.id.trim().is_empty() {
            return Err("A lacing needs an id".into());
        }
        if self.eyelets.len() < 2 {
            return Err(format!("Lacing {} needs at least two eyelets", self.id));
        }
        if self.eyelets.len() > MAX_EYELETS {
            return Err(format!(
                "Lacing {} runs through more than {MAX_EYELETS} eyelets",
                self.id
            ));
        }
        for e in &self.eyelets {
            if !has_panel(&e.panel) || !e.uv.is_finite() {
                return Err(format!("Lacing {} refers to an unknown panel", self.id));
            }
        }
        if !self.rest_m.is_empty() && self.rest_m.len() != self.stretches() {
            return Err(format!(
                "Lacing {} has {} eyelets and {} cord lengths: one per stretch, or none",
                self.id,
                self.eyelets.len(),
                self.rest_m.len()
            ));
        }
        if self
            .rest_m
            .iter()
            .any(|r| !r.is_finite() || *r < 0. || *r > 10.)
        {
            return Err(format!(
                "Lacing {}: a stretch of cord is 0 to 10 m long",
                self.id
            ));
        }
        if !self.stiffness.is_finite()
            || !(STIFFNESS_RANGE[0]..=STIFFNESS_RANGE[1]).contains(&self.stiffness)
        {
            return Err(format!(
                "Lacing {}: the cord's stiffness is {} to {} N/m",
                self.id, STIFFNESS_RANGE[0], STIFFNESS_RANGE[1]
            ));
        }
        if !self.eyelet_m.is_finite() || !(0.002..=0.05).contains(&self.eyelet_m) {
            return Err(format!("Lacing {}: eyelets are 2 to 50 mm across", self.id));
        }
        Ok(())
    }
}

/// Where the eyelets of `lacing` are on the cloth at positions `x`: the point and the front
/// face's normal there; none when a piece of it is not in `garment`.
pub fn eyelet_points(
    lacing: &Lacing,
    garment: &CompiledGarment,
    x: &[DVec3],
) -> Option<Vec<(DVec3, DVec3)>> {
    lacing
        .eyelets
        .iter()
        .map(|e| super::trims::surface_point(garment, x, &e.panel, e.uv))
        .collect()
}

/// How long each stretch of `lacing` is now, eyelet to eyelet at positions `x`, metres:
/// what tying the lace where it hangs sets its cord lengths to.
pub fn current_lengths(
    lacing: &Lacing,
    garment: &CompiledGarment,
    x: &[DVec3],
) -> Option<Vec<f64>> {
    let points = eyelet_points(lacing, garment, x)?;
    Some(points.windows(2).map(|w| w[0].0.distance(w[1].0)).collect())
}

/// The pull of each stretch of `lacing` at positions `x`, newtons: the cord's stiffness
/// times how far the stretch is longer than its cord, nothing while it hangs slack or the
/// lace is untied.
pub fn tensions(lacing: &Lacing, garment: &CompiledGarment, x: &[DVec3]) -> Option<Vec<f64>> {
    let lengths = current_lengths(lacing, garment, x)?;
    Some(
        lengths
            .iter()
            .enumerate()
            .map(|(k, l)| {
                if lacing.tied {
                    lacing.stiffness * (l - lacing.rest(k)).max(0.)
                } else {
                    0.
                }
            })
            .collect(),
    )
}

/// The look of `lacings` on the cloth at positions `x`: an eyelet ring at each eyelet on the
/// front face and the cord as a thin tube from eyelet to eyelet, darker the harder it pulls
/// (an untied cord is pale). Laces on pieces that are not in `garment` are skipped.
pub fn lacing_triangles(
    lacings: &[Lacing],
    garment: &CompiledGarment,
    x: &[DVec3],
) -> Vec<super::trims::TrimTriangle> {
    use super::trims::{TRIM_LIFT_M, TrimTriangle};
    let mut out = vec![];
    let mut tri = |points: [DVec3; 3], color: [f32; 3]| out.push(TrimTriangle { points, color });
    const RING: [f32; 3] = [0.74, 0.64, 0.42];
    const CORD: [f32; 3] = [0.24, 0.19, 0.15];
    const CORD_LOOSE: [f32; 3] = [0.56, 0.5, 0.44];
    const CORD_RED: [f32; 3] = [0.78, 0.16, 0.1];
    for lacing in lacings {
        let Some(points) = eyelet_points(lacing, garment, x) else {
            continue;
        };
        let tensions = tensions(lacing, garment, x).unwrap_or_default();
        // The eyelet: a flat ring on the face, a flange round a hole.
        for (p, n) in &points {
            let centre = *p + *n * TRIM_LIFT_M;
            let u = n.any_orthonormal_vector();
            let v = n.cross(u);
            let (inner, outer) = (0.22 * lacing.eyelet_m, 0.5 * lacing.eyelet_m);
            let k = 16;
            for i in 0..k {
                let (a0, a1) = (
                    std::f64::consts::TAU * i as f64 / k as f64,
                    std::f64::consts::TAU * (i + 1) as f64 / k as f64,
                );
                let d0 = u * a0.cos() + v * a0.sin();
                let d1 = u * a1.cos() + v * a1.sin();
                let (i0, i1, o0, o1) = (
                    centre + d0 * inner,
                    centre + d1 * inner,
                    centre + d0 * outer,
                    centre + d1 * outer,
                );
                tri([i0, o0, o1], RING);
                tri([i0, o1, i1], RING);
            }
        }
        // The cord: a square tube from eyelet to eyelet, lifted off the face by its radius.
        let lift = TRIM_LIFT_M + 0.5 * CORD_M;
        for (k, w) in points.windows(2).enumerate() {
            let a = w[0].0 + w[0].1 * lift;
            let b = w[1].0 + w[1].1 * lift;
            let along = (b - a).normalize_or_zero();
            if along == DVec3::ZERO {
                continue;
            }
            let color = if !lacing.tied {
                CORD_LOOSE
            } else {
                let t = (tensions.get(k).copied().unwrap_or(0.) / CORD_RED_N).clamp(0., 1.) as f32;
                let t = 0.7 * t;
                [
                    CORD[0] + (CORD_RED[0] - CORD[0]) * t,
                    CORD[1] + (CORD_RED[1] - CORD[1]) * t,
                    CORD[2] + (CORD_RED[2] - CORD[2]) * t,
                ]
            };
            let n = (w[0].1 + w[1].1).normalize_or_zero();
            let side = along.cross(if n == DVec3::ZERO {
                along.any_orthonormal_vector()
            } else {
                n
            });
            let side = side.normalize_or_zero();
            let up = side.cross(along).normalize_or_zero();
            let r = 0.5 * CORD_M;
            let corners = |p: DVec3| {
                [
                    p + side * r + up * r,
                    p - side * r + up * r,
                    p - side * r - up * r,
                    p + side * r - up * r,
                ]
            };
            let (ca, cb) = (corners(a), corners(b));
            for i in 0..4 {
                let j = (i + 1) % 4;
                tri([ca[i], cb[i], cb[j]], color);
                tri([ca[i], cb[j], ca[j]], color);
            }
        }
    }
    out
}

/// How a lace runs between two rows of eyelets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LacePattern {
    /// Two strands crossing between the rows, each from one eyelet to the next but one on
    /// the other row, a bar across the first pair: a corset's or a boot's lacing.
    #[default]
    CrissCross,
    /// One strand round and round: across, then up one eyelet on the inside, across again.
    Spiral,
    /// One strand in straight bars across, running up along each row in turn between them.
    Ladder,
}

/// Two edges laced together: rows of eyelets set in from each, pitched evenly down both.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EdgeLacing {
    /// The id of the lace (a criss-cross's two strands are `<id>-1` and `<id>-2`).
    pub id: String,
    /// The two edges, each walked from its start: both the same way (the bottom to the top
    /// of the opening, say), `reversed` turning one round as a seam's would.
    pub a: BoundaryRef,
    pub b: BoundaryRef,
    #[serde(default)]
    pub pattern: LacePattern,
    /// Eyelets this far apart along each edge, metres.
    pub pitch_m: f64,
    /// Eyelets this far in from the edge, metres.
    pub inset_m: f64,
    /// The first and last eyelets this far from the ends of the laced stretch, metres.
    pub margin_m: f64,
    /// How far apart the two edges are held when the lace is tied, metres: touching at zero.
    #[serde(default)]
    pub gap_m: f64,
    #[serde(default = "default_stiffness")]
    pub stiffness: f64,
}

impl EdgeLacing {
    /// Edges `a` and `b` laced criss-cross with eyelets 2.5 cm apart, 8 mm in, 1.5 cm from
    /// the ends, the edges touching when tied.
    pub fn new(id: &str, a: BoundaryRef, b: BoundaryRef) -> Self {
        Self {
            id: id.into(),
            a,
            b,
            pattern: LacePattern::CrissCross,
            pitch_m: 0.025,
            inset_m: 0.008,
            margin_m: 0.015,
            gap_m: 0.,
            stiffness: LACE_STIFFNESS,
        }
    }
}

/// The material path of one edge stretch of `template`: a polygon's named edge (curves
/// flattened) or a rectangle's side, cut to the reference's range and walked its way.
pub fn edge_path(template: &GarmentTemplate, r: &BoundaryRef) -> Result<Vec<DVec2>, String> {
    let panel = template
        .panels
        .iter()
        .find(|p| p.id == r.panel)
        .ok_or_else(|| format!("No piece {}", r.panel))?;
    let whole = match (&panel.polygon, r.edge.as_deref()) {
        (Some(polygon), Some(edge)) => polygon
            .named_boundary(edge)
            .ok_or_else(|| format!("Piece {} has no edge {edge}", r.panel))?,
        (Some(_), None) => return Err(format!("Name the edge of {} to lace", r.panel)),
        (None, _) => {
            // A rectangle's sides as `Panel::boundary_vertices` walks them: material y runs
            // down from its top row.
            let (w, h) = (panel.pattern.width, panel.pattern.height);
            match r.side {
                Side::Top => vec![DVec2::new(0., 0.), DVec2::new(w, 0.)],
                Side::Right => vec![DVec2::new(w, 0.), DVec2::new(w, h)],
                Side::Bottom => vec![DVec2::new(w, h), DVec2::new(0., h)],
                Side::Left => vec![DVec2::new(0., h), DVec2::new(0., 0.)],
            }
        }
    };
    if !(r.range[0] >= 0. && r.range[1] <= 1. && r.range[0] < r.range[1]) {
        return Err(format!("The laced range of {} is out of order", r.panel));
    }
    let mut path = sub_path(&whole, r.range[0], r.range[1]);
    if r.reversed {
        path.reverse();
    }
    if path.len() < 2 || polyline_length(&path) < 1e-6 {
        return Err(format!("The laced edge of {} has no length", r.panel));
    }
    Ok(path)
}

/// Whether material point `p` lies inside piece `panel` of `template` (its outline, holes
/// ignored).
fn inside_piece(template: &GarmentTemplate, panel: &str, p: DVec2) -> bool {
    let Some(piece) = template.panels.iter().find(|q| q.id == panel) else {
        return false;
    };
    let Some(polygon) = &piece.polygon else {
        return p.x >= 0. && p.x <= piece.pattern.width && p.y >= 0. && p.y <= piece.pattern.height;
    };
    let mut ring: Vec<DVec2> = vec![];
    for edge in &polygon.edges {
        if let Some(points) = polygon.named_boundary(edge) {
            ring.extend(points);
        }
    }
    if ring.len() < 3 {
        return false;
    }
    // Even-odd: a ray along +x crosses the outline an odd number of times from inside.
    let mut inside = false;
    let n = ring.len();
    for i in 0..n {
        let (a, b) = (ring[i], ring[(i + 1) % n]);
        if (a.y > p.y) != (b.y > p.y) {
            let x = a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x);
            if x > p.x {
                inside = !inside;
            }
        }
    }
    inside
}

/// `count` eyelets evenly along `path` (an edge of `panel`), `margin` in from its ends and
/// `inset` in from the edge toward the piece's inside, with where each lies along the path.
fn eyelets_along(
    template: &GarmentTemplate,
    panel: &str,
    path: &[DVec2],
    count: usize,
    margin: f64,
    inset: f64,
) -> Vec<(DVec2, f64)> {
    let total = polyline_length(path);
    let span = (total - 2. * margin).max(0.);
    (0..count)
        .map(|k| {
            let at = if count > 1 {
                margin + span * k as f64 / (count - 1) as f64
            } else {
                total * 0.5
            };
            let (p, tangent) = point_and_tangent(path, at);
            let normal = DVec2::new(-tangent.y, tangent.x);
            // In toward the piece: whichever side of the edge the piece lies on.
            let probe = inset.max(1e-4);
            let sign = if inside_piece(template, panel, p + normal * probe) {
                1.
            } else {
                -1.
            };
            (p + normal * (sign * inset), at)
        })
        .collect()
}

/// Laces `spec.a` to `spec.b` of `template`: the same number of eyelets down each edge
/// (as many as the shorter takes at the pitch inside the margins, two at least), the cord
/// threaded in the pattern, each stretch of cord as long as the edges held `gap_m` apart
/// need (the eyelets' offsets along the edges and their insets across), so a tied lace rests
/// with the edges that far apart and pulls only when they open further.
pub fn lace_edges(template: &GarmentTemplate, spec: &EdgeLacing) -> Result<Vec<Lacing>, String> {
    if !(0.002..=0.5).contains(&spec.pitch_m)
        || !(0.0..=0.1).contains(&spec.inset_m)
        || !(0.0..=0.5).contains(&spec.margin_m)
        || !(0.0..=0.5).contains(&spec.gap_m)
    {
        return Err(
            "Lacing eyelets are pitched 2 mm to 50 cm apart, set 0 to 10 cm in from the \
                    edge, 0 to 50 cm from its ends, and the edges held 0 to 50 cm apart"
                .into(),
        );
    }
    if spec.id.trim().is_empty() {
        return Err("A lacing needs an id".into());
    }
    let paths = [edge_path(template, &spec.a)?, edge_path(template, &spec.b)?];
    let lengths = paths.each_ref().map(|p| polyline_length(p));
    let shortest = lengths[0].min(lengths[1]);
    let count =
        (((shortest - 2. * spec.margin_m) / spec.pitch_m).floor() as isize + 1).max(2) as usize;
    if count * 2 > MAX_EYELETS {
        return Err(format!(
            "That pitch sets more than {MAX_EYELETS} eyelets: lace a shorter stretch or pitch \
             them further apart"
        ));
    }
    let rows = [
        eyelets_along(
            template,
            &spec.a.panel,
            &paths[0],
            count,
            spec.margin_m,
            spec.inset_m,
        ),
        eyelets_along(
            template,
            &spec.b.panel,
            &paths[1],
            count,
            spec.margin_m,
            spec.inset_m,
        ),
    ];
    let panels = [spec.a.panel.as_str(), spec.b.panel.as_str()];
    // An eyelet as (row, index); the cord between two of them as the edges would hold it.
    let across = spec.gap_m + 2. * spec.inset_m;
    let point = |(row, k): (usize, usize)| TackPoint {
        panel: panels[row].into(),
        uv: rows[row][k].0,
    };
    let cord = |p: (usize, usize), q: (usize, usize)| -> f64 {
        let along = rows[p.0][p.1].1 - rows[q.0][q.1].1;
        let over = if p.0 == q.0 { 0. } else { across };
        (along * along + over * over).sqrt()
    };
    let strand = |id: String, order: Vec<(usize, usize)>| -> Lacing {
        let rest_m = order.windows(2).map(|w| cord(w[0], w[1])).collect();
        Lacing {
            id,
            eyelets: order.into_iter().map(point).collect(),
            rest_m,
            stiffness: spec.stiffness,
            tied: true,
            eyelet_m: EYELET_M,
        }
    };
    let (a, b) = (0usize, 1usize);
    Ok(match spec.pattern {
        LacePattern::CrissCross => {
            // One strand from the first eyelet of A to the second of B and on; the other
            // bars the first pair, then goes from the second of A to the third of B and on.
            let mut first = vec![(a, 0)];
            let mut second = vec![(a, 0), (b, 0)];
            for k in 1..count {
                let (row, other) = if k % 2 == 1 { (b, a) } else { (a, b) };
                first.push((row, k));
                second.push((other, k));
            }
            vec![
                strand(format!("{}-1", spec.id), first),
                strand(format!("{}-2", spec.id), second),
            ]
        }
        LacePattern::Spiral => {
            let order = (0..count).flat_map(|k| [(a, k), (b, k)]).collect();
            vec![strand(spec.id.clone(), order)]
        }
        LacePattern::Ladder => {
            // Across at each pair, up one eyelet along A and B in turn.
            let mut order = vec![];
            for k in 0..count {
                if k % 2 == 0 {
                    order.extend([(a, k), (b, k)]);
                } else {
                    order.extend([(b, k), (a, k)]);
                }
            }
            vec![strand(spec.id.clone(), order)]
        }
    })
}

pub(crate) fn polyline_length(path: &[DVec2]) -> f64 {
    path.windows(2).map(|w| w[0].distance(w[1])).sum()
}

/// The point `at` metres along `path` and the unit tangent of the segment it lies on.
fn point_and_tangent(path: &[DVec2], at: f64) -> (DVec2, DVec2) {
    let mut left = at.max(0.);
    let mut last = (path[0], DVec2::X);
    for w in path.windows(2) {
        let d = w[0].distance(w[1]);
        let tangent = if d > 0. { (w[1] - w[0]) / d } else { DVec2::X };
        if left <= d {
            return (w[0].lerp(w[1], if d > 0. { left / d } else { 0. }), tangent);
        }
        left -= d;
        last = (w[1], tangent);
    }
    last
}

/// The part of `path` between the shares `from` and `to` of its length.
fn sub_path(path: &[DVec2], from: f64, to: f64) -> Vec<DVec2> {
    let total = polyline_length(path);
    let (a, b) = (from * total, to * total);
    let mut out = vec![point_and_tangent(path, a).0];
    let mut walked = 0.;
    for w in path.windows(2) {
        walked += w[0].distance(w[1]);
        if walked > a && walked < b {
            out.push(w[1]);
        }
    }
    out.push(point_and_tangent(path, b).0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tightening_shortens_every_stretch_and_never_below_nothing() {
        let e = |x: f64| TackPoint {
            panel: "p".into(),
            uv: DVec2::new(x, 0.),
        };
        let mut lace = Lacing::new("l", vec![e(0.), e(0.1), e(0.2)]);
        assert_eq!(lace.stretches(), 2);
        assert_eq!(lace.total_rest_m(), 0.);
        let near = |a: &[f64], b: &[f64]| {
            a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-12)
        };
        lace.rest_m = vec![0.03, 0.01];
        lace.tighten(0.02);
        assert!(near(&lace.rest_m, &[0.01, 0.]), "{:?}", lace.rest_m);
        lace.tighten(0.02);
        assert!(lace.rest_m.is_empty(), "all tight is no cord to spare");
        lace.tighten(-0.05);
        assert!(near(&lace.rest_m, &[0.05, 0.05]), "{:?}", lace.rest_m);
        assert!(lace.validate(|p| p == "p").is_ok());
        assert!(lace.validate(|_| false).is_err());
        lace.rest_m.pop();
        assert!(
            lace.validate(|p| p == "p").is_err(),
            "one length per stretch"
        );
    }

    #[test]
    fn eyelets_lie_inside_the_piece_and_pitch_along_the_edge() {
        let mut t = GarmentTemplate::two_panel_demo();
        t.seams.clear();
        for p in &mut t.panels {
            p.pattern.width = 0.2;
            p.pattern.height = 0.3;
        }
        let a = BoundaryRef {
            reversed: false,
            panel: t.panels[0].id.clone(),
            side: Side::Right,
            edge: None,
            range: [0., 1.],
        };
        let b = BoundaryRef {
            reversed: true,
            panel: t.panels[1].id.clone(),
            side: Side::Left,
            edge: None,
            range: [0., 1.],
        };
        let mut spec = EdgeLacing::new("back", a, b);
        spec.pitch_m = 0.05;
        spec.margin_m = 0.025;
        spec.inset_m = 0.01;
        let laces = lace_edges(&t, &spec).unwrap();
        assert_eq!(laces.len(), 2, "a criss-cross is two strands");
        // Six eyelets a side: 2.5, 7.5 … 27.5 cm down a 30 cm edge, 1 cm inside it.
        let all: Vec<&TackPoint> = laces.iter().flat_map(|l| &l.eyelets).collect();
        for e in &all {
            let inside = if e.panel == t.panels[0].id {
                (e.uv.x - 0.19).abs() < 1e-9
            } else {
                (e.uv.x - 0.01).abs() < 1e-9
            };
            assert!(inside, "{e:?}");
            let along = (e.uv.y - 0.025) / 0.05;
            assert!((along - along.round()).abs() < 1e-9, "{e:?}");
        }
        for l in &laces {
            assert_eq!(l.rest_m.len(), l.stretches());
            assert!(l.validate(|_| true).is_ok());
        }
        // The bar across the first pair holds the edges touching: the two insets apart; a
        // crossing stretch spans one pitch along and the same across.
        let second = &laces[1];
        assert!(
            (second.rest_m[0] - 0.02).abs() < 1e-9,
            "{:?}",
            second.rest_m
        );
        assert!(
            (second.rest_m[1] - (0.05f64.powi(2) + 0.02f64.powi(2)).sqrt()).abs() < 1e-9,
            "{:?}",
            second.rest_m
        );
        // The spiral and the ladder are one strand each through every eyelet.
        for pattern in [LacePattern::Spiral, LacePattern::Ladder] {
            spec.pattern = pattern;
            let laces = lace_edges(&t, &spec).unwrap();
            assert_eq!(laces.len(), 1);
            assert_eq!(laces[0].eyelets.len(), 12);
        }
    }
}
