//! Digital French curves: the Wichmann drafting set (the plastic/wood implements) brought to the 2D
//! board. The patternmaker picks a curve from the palette, drops it on the board, moves / rotates /
//! scales / flips it into place like the real tool, and traces a section of one of its edges to
//! draft a smooth boundary or internal curve. A "fit to French curve" action snaps an existing
//! curve to the closest template edge.
//!
//! Each template is a set of closed boundary contours in a normalized local frame — the outer
//! silhouette plus the cutouts the shape wraps around (both are traceable edges) — extracted from
//! the public-domain plate "Kurvenlineale von Gebrüder Wichmann, Berlin" (Fig. 6). The geometry is
//! stored as polylines; tracing a section flattens the chosen arc-length window and fits it to the
//! single cubic a boundary edge stores (`[p0, c1, c2, p3]`).
//!
//! Material metres; mesh-independent; no document or draped state is touched here. Clean-room:
//! the curves are traced from the historical plate, and the fitting/matching math is original,
//! grounded in K. Singh, "Interactive Curve Design using Digital French Curves" (1999). No
//! third-party code is reused.

use super::curvefit::fit_cubic;
use super::curves;
use glam::DVec2;
use std::sync::OnceLock;

/// A placed French curve's rigid-plus-uniform-scale transform: where the template's local origin
/// lands on the board, how it is turned, how big it is, and whether it is flipped for the other
/// hand (patternmakers flip the implement for a mirror-image curve).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    /// Board position (metres) that the template's local origin maps to.
    pub origin: DVec2,
    /// Rotation in radians, applied about the local origin.
    pub angle: f64,
    /// Uniform scale. The local frame is normalized to unit extent, so this is roughly the curve's
    /// board size in metres.
    pub scale: f64,
    /// Mirror across the local x-axis before rotating/scaling (use the curve the other way round).
    pub flip: bool,
}

impl Default for Placement {
    fn default() -> Self {
        Placement { origin: DVec2::ZERO, angle: 0., scale: 1., flip: false }
    }
}

impl Placement {
    /// Map a point from the template's local frame onto the board.
    pub fn apply(&self, p: DVec2) -> DVec2 {
        let p = if self.flip { DVec2::new(p.x, -p.y) } else { p };
        let (s, c) = self.angle.sin_cos();
        let r = DVec2::new(p.x * c - p.y * s, p.x * s + p.y * c);
        self.origin + r * self.scale
    }

    /// True when the transform is usable (finite, non-degenerate scale).
    pub fn is_valid(&self) -> bool {
        self.origin.is_finite()
            && self.angle.is_finite()
            && self.scale.is_finite()
            && self.scale > 1e-9
    }
}

/// A French-curve template: closed boundary contours in a normalized local frame. `contours[0]` is
/// the outer silhouette; any further contours are the cutout edges the shape wraps around. Every
/// contour is a traceable edge.
#[derive(Clone, Debug)]
pub struct FrenchCurve {
    pub name: String,
    pub contours: Vec<Vec<DVec2>>,
}

impl FrenchCurve {
    /// The outer silhouette contour.
    pub fn outer(&self) -> &[DVec2] {
        self.contours.first().map(|c| c.as_slice()).unwrap_or(&[])
    }

    /// A contour by index (0 = outer silhouette, 1.. = cutouts).
    pub fn contour(&self, i: usize) -> Option<&[DVec2]> {
        self.contours.get(i).map(|c| c.as_slice())
    }

    /// All contours transformed onto the board by `placement` — for drawing the implement.
    pub fn placed_contours(&self, placement: &Placement) -> Vec<Vec<DVec2>> {
        self.contours
            .iter()
            .map(|c| c.iter().map(|&p| placement.apply(p)).collect())
            .collect()
    }

    /// Arc length of a contour (local units).
    pub fn contour_length(&self, i: usize) -> f64 {
        self.contour(i)
            .map(|c| c.windows(2).map(|w| w[0].distance(w[1])).sum())
            .unwrap_or(0.)
    }

    /// Extract the sub-section between two arc-length fractions `[s0, s1]` (0..=1) of contour `i` as
    /// a single cubic Bézier in the local frame, refit from the flattened arc with the section's own
    /// end tangents. Returns the controls and the max fit error (local units). A boundary edge
    /// stores exactly one cubic `[p0, c1, c2, p3]`, which this produces.
    pub fn section(&self, i: usize, s0: f64, s1: f64) -> Result<([DVec2; 4], f64), String> {
        let poly = self.contour(i).ok_or("no such French-curve contour")?;
        section_of(poly, s0, s1)
    }

    /// Trace a section of contour `i` and place it on the board in one step: the returned cubic's
    /// endpoints and interior controls are in board metres, ready to become an edge's
    /// `[p0, c1, c2, p3]`.
    pub fn trace(
        &self,
        placement: &Placement,
        i: usize,
        s0: f64,
        s1: f64,
    ) -> Result<([DVec2; 4], f64), String> {
        if !placement.is_valid() {
            return Err("French-curve placement is invalid".into());
        }
        let (local, local_err) = self.section(i, s0, s1)?;
        let curve = local.map(|p| placement.apply(p));
        Ok((curve, local_err * placement.scale))
    }
}

/// Extract an arc-length window of a polyline as one cubic (shared by section tracing and fitting).
fn section_of(poly: &[DVec2], s0: f64, s1: f64) -> Result<([DVec2; 4], f64), String> {
    let (lo, hi) = (s0.min(s1).clamp(0., 1.), s0.max(s1).clamp(0., 1.));
    if hi - lo < 1e-6 {
        return Err("French-curve section is too short to trace".into());
    }
    if poly.len() < 2 {
        return Err("French-curve contour is degenerate".into());
    }
    let total: f64 = poly.windows(2).map(|w| w[0].distance(w[1])).sum();
    if total <= 1e-12 {
        return Err("French-curve contour has zero length".into());
    }
    let samples = resample_arclength(poly, lo * total, hi * total);
    if samples.len() < 2 {
        return Err("French-curve section resampled to nothing".into());
    }
    let n = samples.len();
    let start_dir = (samples[1] - samples[0]).normalize_or_zero();
    let end_dir = (samples[n - 1] - samples[n - 2]).normalize_or_zero();
    Ok(fit_cubic(&samples, start_dir, end_dir))
}

/// Resample the arc-length window `[from, to]` of a polyline to points at a fixed small step (plus
/// the exact endpoints), so a sub-section has enough support for a clean refit.
fn resample_arclength(poly: &[DVec2], from: f64, to: f64) -> Vec<DVec2> {
    let total: f64 = poly.windows(2).map(|w| w[0].distance(w[1])).sum();
    let (from, to) = (from.clamp(0., total), to.clamp(0., total));
    let span = (to - from).max(0.);
    let steps = (span / total.max(1e-12) * 256.).round().clamp(8., 256.) as usize;
    let mut out = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        out.push(point_at_arclength(poly, from + span * (i as f64 / steps as f64)));
    }
    out.dedup_by(|a, b| a.distance(*b) < 1e-12);
    out
}

/// Point at an absolute arc-length distance along a polyline.
fn point_at_arclength(poly: &[DVec2], distance: f64) -> DVec2 {
    let mut remaining = distance.max(0.);
    for w in poly.windows(2) {
        let d = w[0].distance(w[1]);
        if remaining <= d || d < 1e-15 {
            return w[0].lerp(w[1], (remaining / d.max(1e-15)).clamp(0., 1.));
        }
        remaining -= d;
    }
    poly.last().copied().unwrap_or_default()
}

// ---- template library (the Wichmann set, embedded) ----

const WICHMANN_JSON: &str = include_str!("../../assets/french_curves/wichmann.json");

#[derive(serde::Deserialize)]
struct RawSet {
    curves: Vec<RawCurve>,
}
#[derive(serde::Deserialize)]
struct RawCurve {
    name: String,
    outer: Vec<[f64; 2]>,
    #[serde(default)]
    holes: Vec<Vec<[f64; 2]>>,
}

fn load_wichmann() -> Vec<FrenchCurve> {
    let set: RawSet =
        serde_json::from_str(WICHMANN_JSON).expect("embedded wichmann.json must parse");
    let to_poly = |v: &[[f64; 2]]| v.iter().map(|p| DVec2::new(p[0], p[1])).collect::<Vec<_>>();
    set.curves
        .into_iter()
        .map(|c| {
            let mut contours = vec![to_poly(&c.outer)];
            contours.extend(c.holes.iter().map(|h| to_poly(h)));
            FrenchCurve { name: c.name, contours }
        })
        .collect()
}

/// The French-curve palette: the full Wichmann drafting set, loaded once.
pub fn library() -> &'static [FrenchCurve] {
    static LIB: OnceLock<Vec<FrenchCurve>> = OnceLock::new();
    LIB.get_or_init(load_wichmann)
}

/// Look a template up by name (case-insensitive), falling back to the first in the library.
pub fn by_name(name: &str) -> &'static FrenchCurve {
    let lib = library();
    lib.iter()
        .find(|c| c.name.eq_ignore_ascii_case(name))
        .unwrap_or_else(|| &lib[0])
}

// ---- fit an existing curve to its closest French-curve equivalent ----

/// The result of snapping a curve to its closest French-curve equivalent: which template and
/// contour section matched, the placement that lands it on the board, the replacement cubic (its
/// endpoints are exactly the target's endpoints) and the shape error (metres).
#[derive(Clone, Debug)]
pub struct FitMatch {
    pub template: String,
    pub contour: usize,
    pub placement: Placement,
    pub section: (f64, f64),
    pub cubic: [DVec2; 4],
    pub error: f64,
    pub reversed: bool,
}

/// Snap a target curve (any polyline in board metres, e.g. a boundary edge or internal line sampled
/// into points) to the closest section of any library template edge. Returns the best match, or
/// `None` if the target is degenerate. The caller decides whether `error` is small enough to apply.
pub fn fit_to_library(target: &[DVec2]) -> Option<FitMatch> {
    let target = dedup(target);
    if target.len() < 2 || target[0].distance(*target.last().unwrap()) < 1e-9 {
        return None;
    }
    let mut best: Option<FitMatch> = None;
    for fc in library() {
        for ci in 0..fc.contours.len() {
            if let Some(m) = fit_contour(&fc.name, ci, &fc.contours[ci], &target) {
                if best.as_ref().is_none_or(|b| m.error < b.error) {
                    best = Some(m);
                }
            }
        }
    }
    best
}

/// Fit the target to one template contour: a section's two endpoints mapped onto the target's two
/// endpoints fix a similarity transform; scan section windows (and the flipped template and the
/// reversed target), refine the best by coordinate descent, keep the lowest Hausdorff distance.
fn fit_contour(name: &str, ci: usize, contour: &[DVec2], target: &[DVec2]) -> Option<FitMatch> {
    let (ta, tb) = (target[0], *target.last().unwrap());
    let total: f64 = contour.windows(2).map(|w| w[0].distance(w[1])).sum();
    if total <= 1e-12 || contour.len() < 2 {
        return None;
    }

    let eval = |s0: f64, s1: f64, flip: bool, reversed: bool| -> Option<FitMatch> {
        if s0 < 0. || s1 > 1. || s1 - s0 < 1e-3 {
            return None;
        }
        let fl = |p: DVec2| if flip { DVec2::new(p.x, -p.y) } else { p };
        let a_l = fl(point_at_arclength(contour, s0 * total));
        let b_l = fl(point_at_arclength(contour, s1 * total));
        if a_l.distance(b_l) < 1e-9 {
            return None;
        }
        let (ea, eb) = if reversed { (tb, ta) } else { (ta, tb) };
        let placement = similarity(a_l, b_l, ea, eb, flip)?;
        let (local, _) = section_of(contour, s0, s1).ok()?;
        let placed_cubic = local.map(|p| placement.apply(p));
        let placed = curves::flatten(placed_cubic, 1e-4).ok()?;
        let error = hausdorff(&placed, target);
        // Return the replacement oriented from the target's start to its end, so a reversed match is
        // directly usable: reverse the control points (same curve, reversed parameter).
        let cubic = if reversed {
            [placed_cubic[3], placed_cubic[2], placed_cubic[1], placed_cubic[0]]
        } else {
            placed_cubic
        };
        Some(FitMatch {
            template: name.to_string(),
            contour: ci,
            placement,
            section: (s0, s1),
            cubic,
            error,
            reversed,
        })
    };

    // Coarse scan of section start and width. The widths run from a short sub-arc to nearly the
    // whole edge, so a small boundary can snap to a short, scaled section of a template as readily
    // as a long boundary snaps to a long one (the similarity transform supplies the scale).
    let mut best: Option<FitMatch> = None;
    let starts = 18;
    let widths = [0.08, 0.12, 0.18, 0.26, 0.37, 0.5, 0.66, 0.85];
    for flip in [false, true] {
        for reversed in [false, true] {
            for si in 0..=starts {
                let s0 = si as f64 / starts as f64;
                for &w in &widths {
                    if let Some(m) = eval(s0, s0 + w, flip, reversed) {
                        if best.as_ref().is_none_or(|b| m.error < b.error) {
                            best = Some(m);
                        }
                    }
                }
            }
        }
    }

    // Refine the window of the best candidate by coordinate descent on (s0, s1).
    if let Some(b) = best.clone() {
        let (flip, reversed) = (b.placement.flip, b.reversed);
        let (mut s0, mut s1) = b.section;
        let mut cur = b;
        let mut step = 0.05;
        for _ in 0..40 {
            let cands = [(s0 - step, s1), (s0 + step, s1), (s0, s1 - step), (s0, s1 + step)];
            let mut improved = false;
            for &(c0, c1) in &cands {
                if let Some(m) = eval(c0, c1, flip, reversed) {
                    if m.error < cur.error {
                        (s0, s1, cur, improved) = (c0, c1, m, true);
                    }
                }
            }
            if !improved {
                step *= 0.5;
                if step < 1e-4 {
                    break;
                }
            }
        }
        best = Some(cur);
    }
    best
}

/// A [`Placement`] mapping local endpoints `a_l,b_l` exactly onto board endpoints `a_t,b_t`, given
/// that the template is (not) flipped. `apply(p) = origin + R(angle)·scale·flipped(p)`, so with the
/// endpoints already flipped the scale/rotation come from the two chords and the origin closes it.
fn similarity(a_l: DVec2, b_l: DVec2, a_t: DVec2, b_t: DVec2, flip: bool) -> Option<Placement> {
    let (dl, dt) = (b_l - a_l, b_t - a_t);
    let (ll, lt) = (dl.length(), dt.length());
    if ll < 1e-12 || lt < 1e-12 {
        return None;
    }
    let scale = lt / ll;
    let angle = dt.y.atan2(dt.x) - dl.y.atan2(dl.x);
    let (s, c) = angle.sin_cos();
    let ra = DVec2::new(a_l.x * c - a_l.y * s, a_l.x * s + a_l.y * c) * scale;
    let p = Placement { origin: a_t - ra, angle, scale, flip };
    p.is_valid().then_some(p)
}

/// Symmetric discrete Hausdorff distance between two polylines (metres).
fn hausdorff(a: &[DVec2], b: &[DVec2]) -> f64 {
    directed(a, b).max(directed(b, a))
}
fn directed(from: &[DVec2], to: &[DVec2]) -> f64 {
    from.iter()
        .map(|&p| {
            to.windows(2)
                .map(|w| dist_to_segment(p, w[0], w[1]))
                .fold(f64::MAX, f64::min)
        })
        .fold(0., f64::max)
}
fn dist_to_segment(p: DVec2, a: DVec2, b: DVec2) -> f64 {
    let d = b - a;
    p.distance(a + d * ((p - a).dot(d) / d.length_squared().max(1e-30)).clamp(0., 1.))
}
fn dedup(points: &[DVec2]) -> Vec<DVec2> {
    let mut out: Vec<DVec2> = Vec::with_capacity(points.len());
    for &p in points {
        if out.last().is_none_or(|&q| q.distance(p) > 1e-12) {
            out.push(p);
        }
    }
    out
}

// ---- clothoid generator (an "ideal" fair curve, for tests and as a math reference) ----

/// Build a single-contour template from an Euler spiral with curvature `κ(s) = k0 + rate·s` over
/// arc length `[0, length]`, normalized to unit extent. The clothoid is the canonical fair curve:
/// curvature is monotone in arc length, so every traced sub-section is fair.
pub fn clothoid(name: &str, k0: f64, rate: f64, length: f64) -> FrenchCurve {
    let n = 400;
    let ds = length / n as f64;
    let mut pts = Vec::with_capacity(n + 1);
    let mut p = DVec2::ZERO;
    pts.push(p);
    let theta = |s: f64| k0 * s + 0.5 * rate * s * s;
    for i in 0..n {
        let (s0, s1) = (i as f64 * ds, (i as f64 + 1.) * ds);
        let (t0, t1) = (theta(s0), theta(s1));
        p += (DVec2::new(t0.cos(), t0.sin()) + DVec2::new(t1.cos(), t1.sin())) * 0.5 * ds;
        pts.push(p);
    }
    // Normalize to unit extent.
    let (mut mn, mut mx) = (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN));
    for q in &pts {
        mn = mn.min(*q);
        mx = mx.max(*q);
    }
    let extent = (mx - mn).max_element().max(1e-9);
    for q in &mut pts {
        *q = (*q - mn) / extent;
    }
    FrenchCurve { name: name.to_string(), contours: vec![pts] }
}

/// Discrete (Menger) curvature at interior polyline vertex `i`: the reciprocal radius of the circle
/// through its two neighbours and itself.
pub fn menger_curvature(poly: &[DVec2], i: usize) -> f64 {
    if i == 0 || i + 1 >= poly.len() {
        return 0.;
    }
    let (a, b, c) = (poly[i - 1], poly[i], poly[i + 1]);
    let area2 = ((b - a).x * (c - a).y - (b - a).y * (c - a).x).abs();
    let denom = a.distance(b) * b.distance(c) * c.distance(a);
    if denom < 1e-15 {
        0.
    } else {
        2. * area2 / denom
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wichmann_library_loads_and_is_well_formed() {
        let lib = library();
        assert!(lib.len() >= 20, "expected the full Wichmann set, got {}", lib.len());
        for fc in lib {
            assert!(!fc.name.is_empty());
            assert!(!fc.contours.is_empty(), "{} has no contours", fc.name);
            let outer = fc.outer();
            assert!(outer.len() >= 8, "{} outer too small", fc.name);
            assert!(outer.iter().all(|p| p.is_finite() && p.length() < 4.0), "{} unnormalized", fc.name);
            assert!(fc.contour_length(0) > 0.5, "{} outer length too small", fc.name);
        }
        // The set has real cutouts (most shapes wrap around a slot).
        let with_holes = lib.iter().filter(|c| c.contours.len() > 1).count();
        assert!(with_holes >= lib.len() / 2, "expected cutouts on most curves, got {with_holes}");
    }

    #[test]
    fn a_traced_section_endpoints_lie_on_the_contour() {
        // Structural guarantee for any template (even an ornate one): the section's endpoints are
        // exactly the window's arc-length points on the contour. The fit error is shape-dependent
        // (a single cubic cannot capture a window that crosses a scroll), so it is not asserted
        // here — it is bounded in the smooth-arc test below.
        let fc = &library()[0];
        let (curve, error) = fc.section(0, 0.3, 0.6).expect("section");
        assert!(curve.iter().all(|p| p.is_finite()));
        assert!(error.is_finite());
        let outer = fc.outer();
        let total: f64 = outer.windows(2).map(|w| w[0].distance(w[1])).sum();
        assert!(curve[0].distance(point_at_arclength(outer, 0.3 * total)) < 1e-3);
        assert!(curve[3].distance(point_at_arclength(outer, 0.6 * total)) < 1e-3);
    }

    #[test]
    fn a_smooth_section_fits_one_cubic_tightly() {
        // On a fair arc (the clothoid ideal) a window is well represented by a single cubic.
        let fc = clothoid("test", 0.0, 6.0, 1.3);
        let (_curve, error) = fc.section(0, 0.3, 0.7).expect("section");
        assert!(error < 0.02, "smooth section fit error {error} too large on a unit template");
    }

    #[test]
    fn placement_maps_local_to_board() {
        let p = Placement { origin: DVec2::new(0.5, 0.2), angle: std::f64::consts::FRAC_PI_2, scale: 0.3, flip: false };
        assert!(p.apply(DVec2::ZERO).distance(p.origin) < 1e-12);
        assert!(p.apply(DVec2::new(1., 0.)).distance(p.origin + DVec2::new(0., 0.3)) < 1e-9);
    }

    #[test]
    fn trace_places_a_section_on_the_board() {
        let fc = &library()[0];
        let placement = Placement { origin: DVec2::new(1.0, 1.0), angle: 0.4, scale: 0.25, flip: false };
        let (board, _err) = fc.trace(&placement, 0, 0.2, 0.5).expect("trace");
        let (local, _) = fc.section(0, 0.2, 0.5).unwrap();
        assert!(board[0].distance(placement.apply(local[0])) < 1e-9);
        assert!(board[3].distance(placement.apply(local[3])) < 1e-9);
        assert!(board.iter().all(|p| p.is_finite()));
    }

    #[test]
    fn fit_contour_recovers_a_smooth_placed_section() {
        // The matching math, on a clean input: trace a section of a smooth (clothoid) contour,
        // flatten it, and match it back against the same contour — it should recover tightly.
        let fc = clothoid("test", 0.0, 5.0, 1.2);
        let contour = fc.outer();
        let placement = Placement { origin: DVec2::new(0.3, -0.2), angle: 0.9, scale: 0.4, flip: false };
        let (cubic, _) = fc.trace(&placement, 0, 0.25, 0.6).unwrap();
        let target = curves::flatten(cubic, 1e-4).unwrap();
        let m = fit_contour("test", 0, contour, &target).expect("a match");
        let chord = target[0].distance(*target.last().unwrap());
        assert!(m.error < 0.02 * chord, "recovery error {} vs chord {chord}", m.error);
        assert!(m.cubic[0].distance(target[0]) < 1e-6);
        assert!(m.cubic[3].distance(*target.last().unwrap()) < 1e-6);
    }

    #[test]
    fn fit_to_library_snaps_with_pinned_endpoints() {
        // Against the real (ornate) library the snap is approximate, but it must always return a
        // finite match whose replacement endpoints are pinned exactly to the target's endpoints.
        let fc = &library()[2];
        let placement = Placement { origin: DVec2::new(0.3, -0.2), angle: 0.9, scale: 0.4, flip: false };
        let (cubic, _) = fc.trace(&placement, 0, 0.25, 0.6).unwrap();
        let target = curves::flatten(cubic, 1e-4).unwrap();
        let m = fit_to_library(&target).expect("a match");
        let chord = target[0].distance(*target.last().unwrap());
        assert!(m.error.is_finite() && m.error < chord, "snap error {} unreasonable", m.error);
        assert!(m.cubic[0].distance(target[0]) < 1e-6);
        assert!(m.cubic[3].distance(*target.last().unwrap()) < 1e-6);
    }

    #[test]
    fn fit_rejects_a_degenerate_target() {
        assert!(fit_to_library(&[DVec2::ZERO]).is_none());
        assert!(fit_to_library(&[DVec2::ZERO, DVec2::ZERO]).is_none());
    }

    #[test]
    fn invalid_placement_and_empty_section_are_rejected() {
        let fc = &library()[0];
        let bad = Placement { scale: 0., ..Default::default() };
        assert!(fc.trace(&bad, 0, 0.1, 0.9).is_err());
        assert!(fc.section(0, 0.5, 0.5).is_err());
        assert!(fc.section(99, 0.1, 0.9).is_err());
    }

    #[test]
    fn clothoid_curvature_rises_along_the_sweep() {
        // The ideal fair curve: curvature grows monotonically (κ(s)=rate·s). Check the discrete
        // curvature of the sampled spiral rises from the flat start to the tight end.
        let fc = clothoid("test", 0.0, 7.0, 1.35);
        let poly = fc.outer();
        let n = poly.len();
        let k = |i: usize| menger_curvature(poly, i);
        let first: f64 = (1..n / 3).map(k).sum::<f64>() / (n / 3 - 1).max(1) as f64;
        let last: f64 = (2 * n / 3..n - 1).map(k).sum::<f64>() / (n - 1 - 2 * n / 3).max(1) as f64;
        assert!(last > first * 2.0, "curvature should rise along the sweep: {first:.3} -> {last:.3}");
    }
}
