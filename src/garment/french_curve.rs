//! Digital French curves: the Wichmann drafting set (the plastic/wood implements) brought to the 2D
//! board. The patternmaker picks a curve from the palette, drops it on the board, moves / rotates /
//! scales / flips it into place like the real tool, and traces a section of one of its edges to
//! draft a smooth boundary or internal curve. A "fit to French curve" action snaps an existing
//! curve to the closest template edge.
//!
//! Each template is a set of closed boundary contours in a normalized local frame — the outer
//! silhouette plus the cutouts the shape wraps around (both are traceable edges) — extracted from
//! the public-domain plate "Kurvenlineale von Gebrüder Wichmann, Berlin" (Fig. 6). Each contour is
//! decomposed **once** (`segment_into_cubics`) into the canonical cubic Bézier arcs the implement is
//! built from: a growing best-fit cubic tracks one arc with a low, steady error until the window
//! crosses a trade-off joint, where the fit diverges sharply — that divergence marks the joint, with
//! no reliance on raster-noisy per-vertex angles. Tracing a section is then a clean de Casteljau
//! slice of those fair arcs, smooth within each and sharp only at a real corner.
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
        Placement {
            origin: DVec2::ZERO,
            angle: 0.,
            scale: 1.,
            flip: false,
        }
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

/// A French-curve template in a normalized local frame. Each contour (`[0]` = outer silhouette,
/// `1..` = cutout edges) is defined canonically as a loop of **cubic Bézier arcs** — the implement
/// is manufactured from distinct arcs joined at trade-off points, and `arcs` recovers exactly that
/// decomposition (see [`segment_into_cubics`]), so tracing a section is a clean slice of fair cubics
/// rather than a re-fit of a noisy raster. `contours` holds the same geometry flattened to polylines
/// for drawing, measuring and the single-cubic fit.
#[derive(Clone, Debug)]
pub struct FrenchCurve {
    pub name: String,
    pub arcs: Vec<Vec<[DVec2; 4]>>,
    pub contours: Vec<Vec<DVec2>>,
}

impl FrenchCurve {
    /// Build a template from boundary polylines, segmenting each into its canonical cubic arcs and
    /// flattening those back for the polyline view. `closed` is true for the implement's silhouette
    /// and cutout loops, false for an open test sweep.
    pub fn from_contours(
        name: impl Into<String>,
        polylines: Vec<Vec<DVec2>>,
        closed: bool,
    ) -> FrenchCurve {
        let arcs: Vec<Vec<[DVec2; 4]>> = polylines
            .iter()
            .map(|c| segment_into_cubics(c, closed))
            .collect();
        let contours = arcs.iter().map(|a| flatten_arcs(a)).collect();
        FrenchCurve {
            name: name.into(),
            arcs,
            contours,
        }
    }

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

    /// The canonical cubic arcs of contour `i` covering the section `[s0, s1]` (arc-length fractions
    /// of the whole contour), placed on the board (metres). Interior joints are real trade-off
    /// points; the first and last arcs are de Casteljau slices of the arc the section ends inside.
    pub fn trace_arcs(&self, placement: &Placement, i: usize, s0: f64, s1: f64) -> Vec<[DVec2; 4]> {
        let Some(arcs) = self.arcs.get(i) else {
            return vec![];
        };
        if arcs.is_empty() || !placement.is_valid() {
            return vec![];
        }
        let lens: Vec<f64> = arcs.iter().map(cubic_len).collect();
        let total: f64 = lens.iter().sum();
        if total <= 1e-12 {
            return vec![];
        }
        let (lo, hi) = (s0.min(s1).clamp(0., 1.), s0.max(s1).clamp(0., 1.));
        let (d0, d1) = (lo * total, hi * total);
        let mut out = vec![];
        let mut cs = 0.;
        for (arc, &len) in arcs.iter().zip(&lens) {
            let ce = cs + len;
            if len > 1e-12 && ce > d0 && cs < d1 {
                let f0 = ((d0 - cs) / len).clamp(0., 1.);
                let f1 = ((d1 - cs) / len).clamp(0., 1.);
                let t0 = cubic_t_at_fraction(arc, f0);
                let t1 = cubic_t_at_fraction(arc, f1);
                if t1 > t0 + 1e-9 {
                    out.push(cubic_subsegment(arc, t0, t1));
                }
            }
            cs = ce;
        }
        for c in &mut out {
            *c = c.map(|p| placement.apply(p));
        }
        out
    }

    /// Trace a section as a **faithful polyline** (its canonical cubics flattened), placed on the
    /// board (metres): the smooth stencil edge the patternmaker runs a pencil along. Empty if the
    /// section is degenerate.
    pub fn trace_polyline(&self, placement: &Placement, i: usize, s0: f64, s1: f64) -> Vec<DVec2> {
        flatten_arcs(&self.trace_arcs(placement, i, s0, s1))
    }

    /// Trace a section as a **piecewise cubic**, placed on the board (metres): the implement's own
    /// fair arcs over `[s0, s1]`, with a sharp break only at a genuine trade-off joint. Returns the
    /// anchors and symmetric pen tangents of an internal line (a corner anchor gets a zero tangent,
    /// so it stays sharp instead of being rounded over). `None` if the section is degenerate.
    pub fn trace_spline(
        &self,
        placement: &Placement,
        i: usize,
        s0: f64,
        s1: f64,
    ) -> Option<(Vec<DVec2>, Vec<DVec2>)> {
        let arcs = self.trace_arcs(placement, i, s0, s1);
        if arcs.is_empty() {
            return None;
        }
        Some(arcs_to_spline(&arcs))
    }
}

/// Two canonical arcs meeting with their tangents diverging by more than this are a sharp corner (a
/// real trade-off), pinned with a zero tangent so it stays sharp; below it the joint is smooth.
const TRACE_SWAP_DEGREES: f64 = 18.;

/// The fit-error floor that counts as raster noise during segmentation (normalized local units). A
/// single best-fit cubic tracks one of the implement's arcs below this; it is only exceeded when the
/// growing window crosses a trade-off joint into the next arc.
const SEGMENT_NOISE_TOL: f64 = 0.0065;

/// Decompose a closed outline polyline into its canonical cubic arcs by the growth heuristic:
/// starting at the outline's sharpest vertex (so no joint straddles the seam), extend the window one
/// arc at a time; the best-fit cubic holds the edge with a low, steady error until the window passes
/// a trade-off point, where the error climbs sharply. Cut at the longest window still within the
/// noise floor (and always at a sharp vertex), emit that arc, and start the next there. Run once per
/// template; the resulting arcs define the curve.
fn segment_into_cubics(poly: &[DVec2], closed: bool) -> Vec<[DVec2; 4]> {
    let pts = dedup(poly);
    let n = pts.len();
    if n < 2 {
        return vec![];
    }
    if n < 4 {
        let (p0, p3) = (pts[0], pts[n - 1]);
        return vec![[p0, p0.lerp(p3, 1. / 3.), p0.lerp(p3, 2. / 3.), p3]];
    }
    // A closed loop is rotated to begin at its sharpest vertex and walked once around and back to
    // it, so no joint straddles the seam; an open sweep is walked start to end as given.
    let seq: Vec<DVec2> = if closed {
        let turn = |k: usize| {
            let (p, q, r) = (pts[(k + n - 1) % n], pts[k], pts[(k + 1) % n]);
            let a = (q - p).normalize_or_zero();
            let b = (r - q).normalize_or_zero();
            if a == DVec2::ZERO || b == DVec2::ZERO {
                0.
            } else {
                a.angle_to(b).abs()
            }
        };
        let start = (0..n)
            .max_by(|&i, &j| turn(i).total_cmp(&turn(j)))
            .unwrap_or(0);
        (0..=n).map(|o| pts[(start + o) % n]).collect()
    } else {
        pts
    };
    let m = seq.len();
    // No forced per-vertex corner cuts: raster jitter throws up many 25°+ vertices that are not
    // real joints, and a cubic fits straight through them within the noise floor. Only a genuine
    // trade-off makes the growing fit diverge, which the search below finds on its own.

    // True geometric error (flatten the fitted cubic, compare to the samples both ways), not the
    // fitter's sample-distance: a least-squares cubic can pass near every sample yet balloon between
    // them, and that overshoot must break the window, not be accepted as a good fit.
    let err_of = |a: usize, e: usize| -> f64 {
        let sub = &seq[a..=e];
        let (c, _) = fit_cubic(
            sub,
            sub[1] - sub[0],
            sub[sub.len() - 1] - sub[sub.len() - 2],
        );
        curve_deviation(&c, sub)
    };
    let fit_of = |a: usize, e: usize| -> [DVec2; 4] {
        let sub = &seq[a..=e];
        fit_cubic(
            sub,
            sub[1] - sub[0],
            sub[sub.len() - 1] - sub[sub.len() - 2],
        )
        .0
    };

    let mut cubics = vec![];
    let mut a = 0usize;
    while a + 1 < m {
        let cap = m - 1;
        // Exponential search for the first window that breaks the noise floor, then bisect the cut.
        let mut good = (a + 1).min(cap);
        let mut step = 1usize;
        let mut bad = None;
        let mut e = good;
        while e < cap {
            let nxt = (e + step).min(cap);
            if err_of(a, nxt) <= SEGMENT_NOISE_TOL {
                good = nxt;
                e = nxt;
                step *= 2;
            } else {
                bad = Some(nxt);
                break;
            }
        }
        if let Some(mut hi) = bad {
            let mut lo = good;
            while hi - lo > 1 {
                let mid = (lo + hi) / 2;
                if err_of(a, mid) <= SEGMENT_NOISE_TOL {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            good = lo;
        }
        let cut = good.max(a + 1).min(cap);
        cubics.push(fit_of(a, cut));
        a = cut;
    }
    cubics
}

/// Flatten a sequence of (endpoint-sharing) cubic arcs into one polyline.
fn flatten_arcs(arcs: &[[DVec2; 4]]) -> Vec<DVec2> {
    let mut out = vec![];
    for (j, c) in arcs.iter().enumerate() {
        let f = curves::flatten(*c, curves::FLATNESS_M).unwrap_or_else(|_| c.to_vec());
        if j == 0 {
            out.extend(f);
        } else {
            out.extend_from_slice(&f[1..]);
        }
    }
    out
}

/// Distance from a point to the nearest segment of a polyline.
fn point_to_poly(p: DVec2, poly: &[DVec2]) -> f64 {
    poly.windows(2)
        .map(|w| {
            let ab = w[1] - w[0];
            let t = if ab.length_squared() < 1e-18 {
                0.
            } else {
                ((p - w[0]).dot(ab) / ab.length_squared()).clamp(0., 1.)
            };
            p.distance(w[0] + ab * t)
        })
        .fold(f64::INFINITY, f64::min)
}

/// Symmetric max distance between a cubic (flattened) and a sample polyline — the geometric error,
/// which unlike the fitter's sample distance also catches a curve that balloons between samples.
fn curve_deviation(c: &[DVec2; 4], samples: &[DVec2]) -> f64 {
    if samples.len() < 2 {
        return 0.;
    }
    let flat = curves::flatten(*c, curves::FLATNESS_M).unwrap_or_else(|_| c.to_vec());
    let d1 = flat
        .iter()
        .map(|&p| point_to_poly(p, samples))
        .fold(0., f64::max);
    let d2 = samples
        .iter()
        .map(|&p| point_to_poly(p, &flat))
        .fold(0., f64::max);
    d1.max(d2)
}

/// Arc length of a cubic (metres), via flattening.
fn cubic_len(c: &[DVec2; 4]) -> f64 {
    curves::flatten(*c, curves::FLATNESS_M)
        .map(|f| f.windows(2).map(|w| w[0].distance(w[1])).sum())
        .unwrap_or_else(|_| c[0].distance(c[3]))
}

/// de Casteljau split of a cubic at parameter `t` into its left and right halves.
fn cubic_split(c: &[DVec2; 4], t: f64) -> ([DVec2; 4], [DVec2; 4]) {
    let ab = c[0].lerp(c[1], t);
    let bc = c[1].lerp(c[2], t);
    let cd = c[2].lerp(c[3], t);
    let abc = ab.lerp(bc, t);
    let bcd = bc.lerp(cd, t);
    let p = abc.lerp(bcd, t);
    ([c[0], ab, abc, p], [p, bcd, cd, c[3]])
}

/// The sub-arc of a cubic between parameters `t0 <= t1`.
fn cubic_subsegment(c: &[DVec2; 4], t0: f64, t1: f64) -> [DVec2; 4] {
    let (t0, t1) = (t0.clamp(0., 1.), t1.clamp(0., 1.));
    let (_, right) = cubic_split(c, t0);
    let t1r = if 1. - t0 > 1e-12 {
        ((t1 - t0) / (1. - t0)).clamp(0., 1.)
    } else {
        0.
    };
    cubic_split(&right, t1r).0
}

/// The parameter `t` at arc-length fraction `f` of a cubic (its length is not linear in `t`).
fn cubic_t_at_fraction(c: &[DVec2; 4], f: f64) -> f64 {
    if f <= 0. {
        return 0.;
    }
    if f >= 1. {
        return 1.;
    }
    const N: usize = 64;
    let mut acc = vec![0.0f64];
    let mut prev = c[0];
    for i in 1..=N {
        let p = curves::cubic(*c, i as f64 / N as f64);
        acc.push(acc[i - 1] + prev.distance(p));
        prev = p;
    }
    let target = f * acc[N];
    for i in 1..=N {
        if acc[i] >= target {
            let seg = acc[i] - acc[i - 1];
            let frac = if seg > 1e-12 {
                (target - acc[i - 1]) / seg
            } else {
                0.
            };
            return ((i - 1) as f64 + frac) / N as f64;
        }
    }
    1.
}

/// Split a cubic into equal-parameter pieces each at most `max_len` long (arc length).
fn subdivide_cubic(c: &[DVec2; 4], max_len: f64) -> Vec<[DVec2; 4]> {
    let n = (cubic_len(c) / max_len.max(1e-9)).ceil().max(1.) as usize;
    if n <= 1 {
        return vec![*c];
    }
    (0..n)
        .map(|i| cubic_subsegment(c, i as f64 / n as f64, (i + 1) as f64 / n as f64))
        .collect()
}

/// Convert a sequence of endpoint-sharing cubic arcs into internal-line anchors + symmetric
/// tangents. Each arc is first subdivided into short pieces, so the symmetric model (one tangent per
/// anchor) reproduces the cubics closely and the flanks of a sharp joint are short enough that
/// pinning that joint with a zero tangent keeps it sharp without bowing the arcs on either side. A
/// smooth joint averages its two handles; a sharp joint (a real trade-off corner) gets a zero.
fn arcs_to_spline(arcs: &[[DVec2; 4]]) -> (Vec<DVec2>, Vec<DVec2>) {
    let k = arcs.len();
    if k == 0 {
        return (vec![], vec![]);
    }
    if k == 1 {
        let c = arcs[0];
        return (vec![c[0], c[3]], vec![c[1] - c[0], c[3] - c[2]]);
    }
    let total: f64 = arcs.iter().map(cubic_len).sum::<f64>().max(1e-9);
    let max_piece = total / 18.;
    // A real trade-off corner is a tangent *discontinuity* — the two arcs' end/start handle
    // directions diverge. (A tightly but smoothly curved joint leaves them aligned, however much the
    // curve turns across a span, so this does not mistake high curvature for a corner.)
    let sharp_orig: Vec<bool> = (0..k.saturating_sub(1))
        .map(|j| {
            let inh = (arcs[j][3] - arcs[j][2]).normalize_or_zero();
            let outh = (arcs[j + 1][1] - arcs[j + 1][0]).normalize_or_zero();
            inh != DVec2::ZERO
                && outh != DVec2::ZERO
                && inh.angle_to(outh).abs().to_degrees() > TRACE_SWAP_DEGREES
        })
        .collect();
    // Subdivide each arc into short pieces; the joint after an arc's last piece carries that arc's
    // sharp flag, and subdivision joints are always smooth.
    let mut segs: Vec<[DVec2; 4]> = vec![];
    let mut sharp: Vec<bool> = vec![];
    for (j, arc) in arcs.iter().enumerate() {
        let pieces = subdivide_cubic(arc, max_piece);
        let p = pieces.len();
        for (pi, piece) in pieces.into_iter().enumerate() {
            segs.push(piece);
            sharp.push(j + 1 < k && pi + 1 == p && sharp_orig[j]);
        }
    }
    let ns = segs.len();

    let mut points = vec![segs[0][0]];
    for s in &segs {
        points.push(s[3]);
    }
    let _ = ns;
    let m = points.len();
    // Catmull-Rom tangents through the (dense, on-the-cubics) anchors: faithful and never collapsing
    // to zero on a real curve the way a fitted handle can when the fit clamps it flat. A sharp corner
    // alone is pinned to a zero tangent so it stays sharp.
    let mut tangents = vec![DVec2::ZERO; m];
    tangents[0] = (points[1] - points[0]) / 3.;
    tangents[m - 1] = (points[m - 1] - points[m - 2]) / 3.;
    for i in 1..m - 1 {
        tangents[i] = if sharp[i - 1] {
            DVec2::ZERO
        } else {
            (points[i + 1] - points[i - 1]) / 6.
        };
    }
    (points, tangents)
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
        out.push(point_at_arclength(
            poly,
            from + span * (i as f64 / steps as f64),
        ));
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

/// The canonical cubic arcs, baked once from `wichmann.json` by `generate_cubics_json` (run via the
/// `regenerate_wichmann_cubics_asset` test). The runtime load parses these directly and does no
/// segmentation; regenerate the asset if the plate tracing or the segmentation changes.
const WICHMANN_CUBICS_JSON: &str = include_str!("../../assets/french_curves/wichmann-cubics.json");

#[derive(serde::Deserialize)]
struct RawCubicSet {
    curves: Vec<RawCubicCurve>,
}
#[derive(serde::Deserialize)]
struct RawCubicCurve {
    name: String,
    contours: Vec<Vec<[[f64; 2]; 4]>>,
}

// The polyline source + its parse are only needed to regenerate the baked cubics.
#[cfg(test)]
const WICHMANN_JSON: &str = include_str!("../../assets/french_curves/wichmann.json");
#[cfg(test)]
#[derive(serde::Deserialize)]
struct RawSet {
    curves: Vec<RawCurve>,
}
#[cfg(test)]
#[derive(serde::Deserialize)]
struct RawCurve {
    name: String,
    outer: Vec<[f64; 2]>,
    #[serde(default)]
    holes: Vec<Vec<[f64; 2]>>,
}

fn load_wichmann() -> Vec<FrenchCurve> {
    let set: RawCubicSet = serde_json::from_str(WICHMANN_CUBICS_JSON)
        .expect("embedded wichmann-cubics.json must parse");
    let to_arc = |c: &[[f64; 2]; 4]| c.map(|p| DVec2::new(p[0], p[1]));
    set.curves
        .into_iter()
        .map(|c| {
            let arcs: Vec<Vec<[DVec2; 4]>> = c
                .contours
                .iter()
                .map(|ctr| ctr.iter().map(to_arc).collect())
                .collect();
            let contours = arcs.iter().map(|a| flatten_arcs(a)).collect();
            FrenchCurve {
                name: c.name,
                arcs,
                contours,
            }
        })
        .collect()
}

/// Serialize the Wichmann set as canonical cubic arcs (baked once into `wichmann-cubics.json` so the
/// runtime load does no segmentation). Reads the polyline `wichmann.json` and segments each contour.
#[cfg(test)]
fn generate_cubics_json() -> String {
    #[derive(serde::Serialize)]
    struct CubicSet {
        curves: Vec<CubicCurve>,
    }
    #[derive(serde::Serialize)]
    struct CubicCurve {
        name: String,
        contours: Vec<Vec<[[f64; 2]; 4]>>,
    }
    let set: RawSet =
        serde_json::from_str(WICHMANN_JSON).expect("embedded wichmann.json must parse");
    let to_poly = |v: &[[f64; 2]]| v.iter().map(|p| DVec2::new(p[0], p[1])).collect::<Vec<_>>();
    let curves = set
        .curves
        .into_iter()
        .map(|c| {
            let mut polys = vec![to_poly(&c.outer)];
            polys.extend(c.holes.iter().map(|h| to_poly(h)));
            let contours = polys
                .iter()
                .map(|p| {
                    segment_into_cubics(p, true)
                        .iter()
                        .map(|cu| cu.map(|q| [q.x, q.y]))
                        .collect()
                })
                .collect();
            CubicCurve {
                name: c.name,
                contours,
            }
        })
        .collect();
    serde_json::to_string_pretty(&CubicSet { curves }).expect("serialize cubics")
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
            if let Some(m) = fit_contour(&fc.name, ci, &fc.contours[ci], &target)
                && best.as_ref().is_none_or(|b| m.error < b.error)
            {
                best = Some(m);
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
            [
                placed_cubic[3],
                placed_cubic[2],
                placed_cubic[1],
                placed_cubic[0],
            ]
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
                    if let Some(m) = eval(s0, s0 + w, flip, reversed)
                        && best.as_ref().is_none_or(|b| m.error < b.error)
                    {
                        best = Some(m);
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
            let cands = [
                (s0 - step, s1),
                (s0 + step, s1),
                (s0, s1 - step),
                (s0, s1 + step),
            ];
            let mut improved = false;
            for &(c0, c1) in &cands {
                if let Some(m) = eval(c0, c1, flip, reversed)
                    && m.error < cur.error
                {
                    (s0, s1, cur, improved) = (c0, c1, m, true);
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
    let p = Placement {
        origin: a_t - ra,
        angle,
        scale,
        flip,
    };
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
    FrenchCurve::from_contours(name, vec![pts], false)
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
        assert!(
            lib.len() >= 20,
            "expected the full Wichmann set, got {}",
            lib.len()
        );
        for fc in lib {
            assert!(!fc.name.is_empty());
            assert!(!fc.contours.is_empty(), "{} has no contours", fc.name);
            let outer = fc.outer();
            assert!(outer.len() >= 8, "{} outer too small", fc.name);
            assert!(
                outer.iter().all(|p| p.is_finite() && p.length() < 4.0),
                "{} unnormalized",
                fc.name
            );
            assert!(
                fc.contour_length(0) > 0.5,
                "{} outer length too small",
                fc.name
            );
        }
        // The set has real cutouts (most shapes wrap around a slot).
        let with_holes = lib.iter().filter(|c| c.contours.len() > 1).count();
        assert!(
            with_holes >= lib.len() / 2,
            "expected cutouts on most curves, got {with_holes}"
        );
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
        assert!(
            error < 0.02,
            "smooth section fit error {error} too large on a unit template"
        );
    }

    #[test]
    fn placement_maps_local_to_board() {
        let p = Placement {
            origin: DVec2::new(0.5, 0.2),
            angle: std::f64::consts::FRAC_PI_2,
            scale: 0.3,
            flip: false,
        };
        assert!(p.apply(DVec2::ZERO).distance(p.origin) < 1e-12);
        assert!(
            p.apply(DVec2::new(1., 0.))
                .distance(p.origin + DVec2::new(0., 0.3))
                < 1e-9
        );
    }

    #[test]
    fn trace_places_a_section_on_the_board() {
        let fc = &library()[0];
        let placement = Placement {
            origin: DVec2::new(1.0, 1.0),
            angle: 0.4,
            scale: 0.25,
            flip: false,
        };
        let (board, _err) = fc.trace(&placement, 0, 0.2, 0.5).expect("trace");
        let (local, _) = fc.section(0, 0.2, 0.5).unwrap();
        assert!(board[0].distance(placement.apply(local[0])) < 1e-9);
        assert!(board[3].distance(placement.apply(local[3])) < 1e-9);
        assert!(board.iter().all(|p| p.is_finite()));
    }

    #[test]
    fn trace_spline_keeps_a_corner_sharp_and_follows_the_shape() {
        // An L-shaped outline with a right-angle corner at (1, 0): a trace across it must break
        // there (a zero tangent = a sharp anchor), while every anchor stays on the outline.
        let fc = FrenchCurve::from_contours(
            "ell",
            vec![vec![
                DVec2::new(0., 0.),
                DVec2::new(0.5, 0.),
                DVec2::new(1., 0.),
                DVec2::new(1., 0.5),
                DVec2::new(1., 1.),
            ]],
            false,
        );
        let placement = Placement {
            origin: DVec2::ZERO,
            angle: 0.,
            scale: 1.,
            flip: false,
        };
        let (points, tangents) = fc.trace_spline(&placement, 0, 0.1, 0.9).expect("spline");
        assert!(points.len() >= 3);
        assert!(points[0].distance(DVec2::new(0.2, 0.)) < 1e-6);
        assert!(points.last().unwrap().distance(DVec2::new(1., 0.8)) < 1e-6);
        let corner = points
            .iter()
            .zip(&tangents)
            .find(|(p, _)| p.distance(DVec2::new(1., 0.)) < 0.03);
        assert_eq!(corner.expect("an anchor at the corner").1, &DVec2::ZERO);
        for p in &points {
            let on_bottom = p.y.abs() < 1e-6 && (0.0..=1.0).contains(&p.x);
            let on_right = (p.x - 1.).abs() < 1e-6 && (0.0..=1.0).contains(&p.y);
            assert!(on_bottom || on_right, "anchor {p:?} left the outline");
        }
    }

    #[test]
    fn trace_spline_of_a_smooth_arc_has_no_interior_corners() {
        // A fair (clothoid) section traces to a smooth piecewise cubic — no interior anchor is
        // pinned sharp, so the curve stays curved rather than faceted.
        let fc = clothoid("smooth", 0.0, 4.0, 1.2);
        let placement = Placement {
            origin: DVec2::new(0.3, -0.2),
            angle: 0.9,
            scale: 0.4,
            flip: false,
        };
        let (points, tangents) = fc.trace_spline(&placement, 0, 0.2, 0.75).expect("spline");
        assert!(points.len() >= 2);
        for t in &tangents[1..tangents.len() - 1] {
            assert_ne!(
                *t,
                DVec2::ZERO,
                "a smooth arc should not gain a sharp interior anchor"
            );
        }
    }

    #[test]
    fn segmentation_cuts_at_smooth_curvature_swaps() {
        // The user's heuristic, as a regression. A smooth wave (a sine) turns no sharp angle anywhere
        // — a per-vertex corner detector sees nothing — yet its curvature swaps sign at every
        // inflection, and a single cubic (one inflection at most) cannot hold more than a stretch of
        // it. So a growing best-fit cubic tracks a stretch with a low, steady error, then diverges
        // sharply once the window crosses the next swap; the segmenter keys on exactly that and cuts
        // the curve into several fair arcs with no false corners.
        use std::f64::consts::PI;
        let poly: Vec<DVec2> = (0..=160)
            .map(|i| {
                let t = i as f64 / 160. * 3.0 * PI;
                DVec2::new(t * 0.15, t.sin() * 0.3)
            })
            .collect();
        let total: f64 = poly.windows(2).map(|w| w[0].distance(w[1])).sum();
        let err_to = |frac: f64| {
            let d = frac * total;
            let mut acc = 0.;
            let mut end = 1;
            while end + 1 < poly.len() && acc + poly[end].distance(poly[end - 1]) < d {
                acc += poly[end].distance(poly[end - 1]);
                end += 1;
            }
            let s = &poly[..=end];
            curve_deviation(
                &fit_cubic(s, s[1] - s[0], s[s.len() - 1] - s[s.len() - 2]).0,
                s,
            )
        };
        assert!(
            err_to(0.12) < SEGMENT_NOISE_TOL,
            "a short gentle stretch fits one cubic cleanly"
        );
        assert!(
            err_to(1.0) > 4. * SEGMENT_NOISE_TOL,
            "a multi-inflection span cannot be held by one cubic"
        );

        // The segmenter cuts the wave into several fair arcs — and invents no sharp corners on it.
        let arcs = segment_into_cubics(&poly, false);
        assert!(
            arcs.len() >= 2,
            "a wavy smooth curve segments into several arcs, got {}",
            arcs.len()
        );
        let fc = FrenchCurve::from_contours("wave", vec![poly], false);
        let (_, tans) = fc
            .trace_spline(&Placement::default(), 0, 0.15, 0.85)
            .expect("spline");
        for t in &tans[1..tans.len() - 1] {
            assert_ne!(*t, DVec2::ZERO, "a smooth wave should gain no sharp corner");
        }
    }

    #[test]
    fn regenerate_wichmann_cubics_asset() {
        // Bake the canonical arcs once:
        //   FASHIONCRAFT_GEN_CUBICS=1 cargo test regenerate_wichmann_cubics_asset
        // A no-op otherwise, so it never fights the committed asset in CI.
        if std::env::var_os("FASHIONCRAFT_GEN_CUBICS").is_none() {
            return;
        }
        std::fs::write(
            "assets/french_curves/wichmann-cubics.json",
            super::generate_cubics_json(),
        )
        .expect("write cubics asset");
    }

    /// Max distance from a point to a polyline (point-to-nearest-segment).
    fn point_to_polyline(p: DVec2, poly: &[DVec2]) -> f64 {
        poly.windows(2)
            .map(|w| {
                let (a, b) = (w[0], w[1]);
                let ab = b - a;
                let t = if ab.length_squared() < 1e-18 {
                    0.
                } else {
                    ((p - a).dot(ab) / ab.length_squared()).clamp(0., 1.)
                };
                p.distance(a + ab * t)
            })
            .fold(f64::INFINITY, f64::min)
    }

    /// Flatten an internal-line (anchors + symmetric tangents) into a polyline.
    fn flatten_spline(points: &[DVec2], tangents: &[DVec2]) -> Vec<DVec2> {
        let mut out = vec![points[0]];
        for k in 0..points.len().saturating_sub(1) {
            let seg = [
                points[k],
                points[k] + tangents[k],
                points[k + 1] - tangents[k + 1],
                points[k + 1],
            ];
            if let Ok(s) = curves::flatten(seg, 1e-4) {
                out.extend_from_slice(&s[1..]);
            }
        }
        out
    }

    #[test]
    fn trace_is_faithful_and_economical_over_the_whole_set() {
        // Regression for the fit-cliff heuristic over every real template: a traced section is a
        // piecewise cubic that (1) stays faithful to the stencil edge — the smooth curve follows it
        // rather than cutting across — and (2) is economical, breaking only at genuine curve swaps
        // rather than exploding into noise. Both would fail if the fit either over-smoothed (one
        // stiff cubic) or over-split (a break per raster wobble).
        let placement = Placement {
            origin: DVec2::ZERO,
            angle: 0.,
            scale: 1.,
            flip: false,
        };
        for fc in library() {
            let Some((pts, tans)) = fc.trace_spline(&placement, 0, 0.05, 0.95) else {
                continue;
            };
            assert!(
                (2..=64).contains(&pts.len()),
                "{}: {} anchors — the fit over-split on noise",
                fc.name,
                pts.len()
            );
            let stencil = fc.trace_polyline(&placement, 0, 0.05, 0.95);
            let lo = stencil.iter().copied().reduce(|a, b| a.min(b)).unwrap();
            let hi = stencil.iter().copied().reduce(|a, b| a.max(b)).unwrap();
            let diag = lo.distance(hi).max(1e-9);
            let flat = flatten_spline(&pts, &tans);
            let dev = flat
                .iter()
                .map(|&p| point_to_polyline(p, &stencil))
                .fold(0., f64::max);
            assert!(
                dev < 0.04 * diag,
                "{}: trace deviates {dev:.4} from the stencil ({:.1}% of {diag:.3})",
                fc.name,
                dev / diag * 100.
            );
        }
    }

    #[test]
    fn fit_contour_recovers_a_smooth_placed_section() {
        // The matching math, on a clean input: trace a section of a smooth (clothoid) contour,
        // flatten it, and match it back against the same contour — it should recover tightly.
        let fc = clothoid("test", 0.0, 5.0, 1.2);
        let contour = fc.outer();
        let placement = Placement {
            origin: DVec2::new(0.3, -0.2),
            angle: 0.9,
            scale: 0.4,
            flip: false,
        };
        let (cubic, _) = fc.trace(&placement, 0, 0.25, 0.6).unwrap();
        let target = curves::flatten(cubic, 1e-4).unwrap();
        let m = fit_contour("test", 0, contour, &target).expect("a match");
        let chord = target[0].distance(*target.last().unwrap());
        assert!(
            m.error < 0.02 * chord,
            "recovery error {} vs chord {chord}",
            m.error
        );
        assert!(m.cubic[0].distance(target[0]) < 1e-6);
        assert!(m.cubic[3].distance(*target.last().unwrap()) < 1e-6);
    }

    #[test]
    fn fit_to_library_snaps_with_pinned_endpoints() {
        // Against the real (ornate) library the snap is approximate, but it must always return a
        // finite match whose replacement endpoints are pinned exactly to the target's endpoints.
        let fc = &library()[2];
        let placement = Placement {
            origin: DVec2::new(0.3, -0.2),
            angle: 0.9,
            scale: 0.4,
            flip: false,
        };
        let (cubic, _) = fc.trace(&placement, 0, 0.25, 0.6).unwrap();
        let target = curves::flatten(cubic, 1e-4).unwrap();
        let m = fit_to_library(&target).expect("a match");
        // Against the ornate set the snap is approximate (a single cubic cannot capture a window
        // that crosses a scroll), so only the structural guarantees are asserted: a finite match
        // whose replacement endpoints are pinned exactly to the target's. The tight-fit quality is
        // covered by `fit_contour_recovers_a_smooth_placed_section`.
        assert!(m.error.is_finite(), "snap error {} not finite", m.error);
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
        let bad = Placement {
            scale: 0.,
            ..Default::default()
        };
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
        assert!(
            last > first * 2.0,
            "curvature should rise along the sweep: {first:.3} -> {last:.3}"
        );
    }
}
