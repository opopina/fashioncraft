//! Conformal boundary meshing across polygon seams in 2D material space.
//!
//! Aligns matching outer-contour seam samples during base Delaunay triangulation (`BaseTriangulation`)
//! using rest-arclength correspondence and optional Steiner-point synchronization, strictly ignoring
//! simulation-only states (`seam_tears`, `seam_zippers`, `inactive_seams`, `seam_strengths`,
//! `deactivated_panels`) and post-CDT local `RefineZone` edits so mesh topology stays invariant
//! across non-geometric edits and preserves independent 2D rest shapes (`Triangle.rest`).
use super::{
    GarmentTemplate,
    meshing::{BaseTriangulation, MeshingSettings},
    polygon::{MeshedPolygon, PolygonPattern, PreparedPolygon},
    seam::BoundaryRef,
};
use crate::model::Material;
use glam::DVec2;
use std::collections::{BTreeMap, BTreeSet};

/// Minimum separation in a panel's meshing metric before skipping extra cross-seam stations on an
/// edge, avoiding degenerate micro-segments while still preserving curved boundary quality.
const MIN_METRIC_GAP: f64 = 0.15;

/// Parametric merge tolerance for conformal boundary stations.
const STATION_EPS: f64 = 1e-7;

/// Tolerance for matching actual CDT boundary stations against partner stations.
const STEINER_MATCH_EPS: f64 = 1e-5;

/// Maximum Steiner-point synchronization passes after initial planning.
const MAX_STEINER_SYNC_PASSES: usize = 3;

/// Maximum ratio between the metric counts of two paired seam sides eligible for conformal
/// 2D meshing. Extreme multi-scale joints (such as an 8 mm trim strip sewn to a coarse bodice)
/// stay on runtime splitting rather than over-refining the coarse panel.
const MAX_METRIC_RATIO: f64 = 1.8;

#[derive(Clone)]
struct EdgePolylineMetrics {
    points: Vec<DVec2>,
    cum_len: Vec<f64>,
    total_len: f64,
}

impl EdgePolylineMetrics {
    fn from_points(points: &[DVec2]) -> Option<Self> {
        if points.len() < 2 {
            return None;
        }
        let mut cum_len = Vec::with_capacity(points.len());
        cum_len.push(0.0);
        for w in points.windows(2) {
            let d = w[0].distance(w[1]);
            if !d.is_finite() || d <= 1e-12 {
                return None;
            }
            cum_len.push(*cum_len.last().unwrap() + d);
        }
        let total_len = *cum_len.last().unwrap();
        (total_len.is_finite() && total_len > 1e-12).then_some(Self {
            points: points.to_vec(),
            cum_len,
            total_len,
        })
    }

    fn point_at_fraction(&self, s: f64) -> DVec2 {
        let target = s.clamp(0.0, 1.0) * self.total_len;
        let idx = self
            .cum_len
            .partition_point(|d| *d <= target)
            .saturating_sub(1)
            .min(self.points.len() - 2);
        let span = self.cum_len[idx + 1] - self.cum_len[idx];
        let t = if span > 1e-15 {
            ((target - self.cum_len[idx]) / span).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.points[idx].lerp(self.points[idx + 1], t)
    }

    /// Metric length along this polyline between normalized arclength parameters `s0` and `s1`.
    fn metric_span(&self, s0: f64, s1: f64, settings: &MeshingSettings) -> f64 {
        let lo = s0.min(s1).clamp(0.0, 1.0);
        let hi = s0.max(s1).clamp(0.0, 1.0);
        if hi - lo <= 1e-12 {
            return 0.0;
        }
        let d_lo = lo * self.total_len;
        let d_hi = hi * self.total_len;
        let mut prev_m = settings.to_metric(self.point_at_fraction(lo));
        let mut sum = 0.0;
        for (i, &d) in self.cum_len.iter().enumerate() {
            if d > d_lo + 1e-12 && d < d_hi - 1e-12 {
                let m = settings.to_metric(self.points[i]);
                sum += prev_m.distance(m);
                prev_m = m;
            }
        }
        let end_m = settings.to_metric(self.point_at_fraction(hi));
        sum + prev_m.distance(end_m)
    }

    fn interior_fractions(&self) -> Vec<f64> {
        self.cum_len[1..self.cum_len.len().saturating_sub(1)]
            .iter()
            .map(|&d| d / self.total_len)
            .collect()
    }
}

#[derive(Clone)]
struct ChainSeg {
    panel_idx: usize,
    edge: String,
    range: [f64; 2],
    reversed: bool,
    seg_length: f64,
    u_start: f64,
    u_end: f64,
}

impl ChainSeg {
    fn to_edge_s(&self, u: f64) -> f64 {
        let span_u = (self.u_end - self.u_start).max(1e-15);
        let local = ((u - self.u_start) / span_u).clamp(0.0, 1.0);
        let span_r = self.range[1] - self.range[0];
        if self.reversed {
            self.range[1] - local * span_r
        } else {
            self.range[0] + local * span_r
        }
    }

    fn to_chain_u(&self, edge_s: f64) -> Option<f64> {
        if edge_s < self.range[0] - STATION_EPS || edge_s > self.range[1] + STATION_EPS {
            return None;
        }
        let span_r = (self.range[1] - self.range[0]).max(1e-15);
        let local = if self.reversed {
            (self.range[1] - edge_s) / span_r
        } else {
            (edge_s - self.range[0]) / span_r
        };
        Some(self.u_start + local.clamp(0.0, 1.0) * (self.u_end - self.u_start))
    }
}

#[derive(Clone)]
struct ChainSide {
    segs: Vec<ChainSeg>,
    total_length: f64,
}

impl ChainSide {
    fn build(
        refs: Vec<&BoundaryRef>,
        reverse_chain: bool,
        panel_index: &BTreeMap<&str, usize>,
        prepared: &[Option<PreparedPolygon>],
        poly_metrics: &[Option<BTreeMap<String, EdgePolylineMetrics>>],
    ) -> Option<Self> {
        if refs.is_empty() || refs.len() > 128 {
            return None;
        }
        let mut segs = Vec::with_capacity(refs.len());
        for r in refs {
            if !r.range.iter().all(|v| v.is_finite())
                || r.range[0] < 0.0
                || r.range[1] > 1.0
                || r.range[1] - r.range[0] < 1e-9
            {
                return None;
            }
            let &panel_idx = panel_index.get(r.panel.as_str())?;
            let _prep = prepared[panel_idx].as_ref()?;
            let edge = r.edge.as_ref()?;
            let metric = poly_metrics[panel_idx].as_ref()?.get(edge)?;
            let seg_length = metric.total_len * (r.range[1] - r.range[0]);
            if !seg_length.is_finite() || seg_length <= 1e-12 {
                return None;
            }
            segs.push(ChainSeg {
                panel_idx,
                edge: edge.clone(),
                range: r.range,
                reversed: r.reversed,
                seg_length,
                u_start: 0.0,
                u_end: 1.0,
            });
        }
        if reverse_chain {
            segs.reverse();
            for s in &mut segs {
                s.reversed = !s.reversed;
            }
        }
        let total_length: f64 = segs.iter().map(|s| s.seg_length).sum();
        if !total_length.is_finite() || total_length <= 1e-12 {
            return None;
        }
        let mut acc = 0.0;
        for s in &mut segs {
            s.u_start = acc / total_length;
            acc += s.seg_length;
            s.u_end = (acc / total_length).min(1.0);
        }
        if let Some(last) = segs.last_mut() {
            last.u_end = 1.0;
        }
        Some(Self { segs, total_length })
    }

    fn metric_length_subinterval(
        &self,
        u0: f64,
        u1: f64,
        prepared: &[Option<PreparedPolygon>],
        poly_metrics: &[Option<BTreeMap<String, EdgePolylineMetrics>>],
    ) -> f64 {
        let lo = u0.min(u1).clamp(0.0, 1.0);
        let hi = u0.max(u1).clamp(0.0, 1.0);
        let mut total = 0.0;
        for seg in &self.segs {
            let a = lo.max(seg.u_start);
            let b = hi.min(seg.u_end);
            if b <= a + 1e-12 {
                continue;
            }
            let s0 = seg.to_edge_s(a);
            let s1 = seg.to_edge_s(b);
            let settings = &prepared[seg.panel_idx].as_ref().unwrap().settings;
            let metric = &poly_metrics[seg.panel_idx].as_ref().unwrap()[&seg.edge];
            total += metric.metric_span(s0, s1, settings);
        }
        total
    }

    fn effective_segment_count(
        &self,
        prepared: &[Option<PreparedPolygon>],
        poly_metrics: &[Option<BTreeMap<String, EdgePolylineMetrics>>],
    ) -> f64 {
        let mut total = 0.0;
        for seg in &self.segs {
            let settings = &prepared[seg.panel_idx].as_ref().unwrap().settings;
            let metric = &poly_metrics[seg.panel_idx].as_ref().unwrap()[&seg.edge];
            let metric_len = metric.metric_span(seg.range[0], seg.range[1], settings);
            let poly_segs = metric
                .interior_fractions()
                .into_iter()
                .filter(|&s| s > seg.range[0] + STATION_EPS && s < seg.range[1] - STATION_EPS)
                .count() as f64
                + 1.0;
            total += metric_len.max(poly_segs);
        }
        total
    }

    fn push_station(
        &self,
        u: f64,
        stations: &mut [BTreeMap<String, Vec<f64>>],
        prepared: &[Option<PreparedPolygon>],
        poly_metrics: &[Option<BTreeMap<String, EdgePolylineMetrics>>],
        covered_curved_ranges: &[BTreeMap<String, Vec<[f64; 2]>>],
    ) -> bool {
        let u = u.clamp(0.0, 1.0);
        let mut changed = false;
        for seg in &self.segs {
            if u < seg.u_start - 1e-12 || u > seg.u_end + 1e-12 {
                continue;
            }
            let edge_s = seg.to_edge_s(u);
            if try_insert_edge_station(
                seg.panel_idx,
                &seg.edge,
                edge_s,
                stations,
                prepared,
                poly_metrics,
                covered_curved_ranges,
            ) {
                changed = true;
            }
        }
        changed
    }

    fn actual_chain_params(
        &self,
        bases: &[Option<BaseTriangulation>],
        base_bounds: &[Option<BTreeMap<String, Vec<usize>>>],
        prepared: &[Option<PreparedPolygon>],
    ) -> Result<Vec<f64>, String> {
        let mut out = Vec::new();
        for seg in &self.segs {
            let prep = prepared[seg.panel_idx].as_ref().unwrap();
            let base = bases[seg.panel_idx].as_ref().unwrap();
            let bounds = base_bounds[seg.panel_idx].as_ref().unwrap();
            let chain = prep.edge_chain_from_base(&seg.edge, bounds)?;
            if chain.len() < 2 {
                continue;
            }
            let mut cum = Vec::with_capacity(chain.len());
            cum.push(0.0);
            for w in chain.windows(2) {
                cum.push(*cum.last().unwrap() + base.uv[w[0]].distance(base.uv[w[1]]));
            }
            let total = *cum.last().unwrap();
            if total <= 1e-12 {
                continue;
            }
            // Match cumulative length along the refined contour edge against the source polyline's
            // exact arclength so conformal stations stay aligned on curved edges too.
            for &d in &cum {
                let edge_s = d / total;
                if let Some(u) = seg.to_chain_u(edge_s) {
                    out.push(u);
                }
            }
        }
        out.sort_by(f64::total_cmp);
        out.dedup_by(|a, b| (*a - *b).abs() <= STATION_EPS);
        Ok(out)
    }
}

fn try_insert_edge_station(
    panel_idx: usize,
    edge: &str,
    edge_s: f64,
    stations: &mut [BTreeMap<String, Vec<f64>>],
    prepared: &[Option<PreparedPolygon>],
    poly_metrics: &[Option<BTreeMap<String, EdgePolylineMetrics>>],
    covered_curved_ranges: &[BTreeMap<String, Vec<[f64; 2]>>],
) -> bool {
    if !edge_s.is_finite() || edge_s <= STATION_EPS || edge_s >= 1.0 - STATION_EPS {
        return false;
    }
    let settings = &prepared[panel_idx].as_ref().unwrap().settings;
    let metric = &poly_metrics[panel_idx].as_ref().unwrap()[edge];
    let list = stations[panel_idx].entry(edge.to_string()).or_default();
    if list.iter().any(|&s| (s - edge_s).abs() <= STATION_EPS) {
        return false;
    }
    // Check metric separation from preserved boundary anchors and already-planned stations so we
    // never introduce micro-segments. When a curved edge inside active conformal ranges will be
    // resampled cleanly at planned stations, replace interior `flatten` knots inside those ranges
    // instead of keeping duplicate offset anchors.
    let covered = covered_curved_ranges[panel_idx]
        .get(edge)
        .filter(|r| !r.is_empty());
    let mut anchors: Vec<f64> = if let Some(ranges) = covered {
        let mut a = vec![0.0, 1.0];
        for r in ranges {
            a.push(r[0]);
            a.push(r[1]);
        }
        for s in metric.interior_fractions() {
            if ranges
                .iter()
                .all(|r| s <= r[0] - STATION_EPS || s >= r[1] + STATION_EPS)
            {
                a.push(s);
            }
        }
        a
    } else {
        metric
            .cum_len
            .iter()
            .map(|&d| d / metric.total_len)
            .collect()
    };
    anchors.extend(list.iter().copied());
    let anchor_too_close = anchors.into_iter().any(|existing| {
        (existing - edge_s).abs() > STATION_EPS
            && metric.metric_span(existing, edge_s, settings) < MIN_METRIC_GAP
    });
    if anchor_too_close {
        return false;
    }
    list.push(edge_s);
    list.sort_by(f64::total_cmp);
    true
}

struct ConformalSeam {
    a: ChainSide,
    b: ChainSide,
    knots: Vec<[f64; 2]>,
    allow_ease: bool,
    active: bool,
}

fn interpolate_knots(knots: &[[f64; 2]], u: f64, from: usize) -> f64 {
    let i = knots
        .partition_point(|k| k[from] <= u)
        .saturating_sub(1)
        .min(knots.len() - 2);
    let span = (knots[i + 1][from] - knots[i][from]).max(1e-15);
    let t = ((u - knots[i][from]) / span).clamp(0.0, 1.0);
    knots[i][1 - from] * (1.0 - t) + knots[i + 1][1 - from] * t
}

fn build_conformal_seams(
    template: &GarmentTemplate,
    panel_index: &BTreeMap<&str, usize>,
    prepared: &[Option<PreparedPolygon>],
    poly_metrics: &[Option<BTreeMap<String, EdgePolylineMetrics>>],
) -> Vec<ConformalSeam> {
    let solid_panels: BTreeSet<&str> = template
        .solidified_panels
        .iter()
        .map(|s| s.panel.as_str())
        .collect();
    let mut out = Vec::new();
    for (i, spec) in template.seams.iter().enumerate() {
        if !spec.stiffness.is_finite()
            || spec.stiffness <= 0.0
            || spec.a_tail.len() >= 128
            || spec.b_tail.len() >= 128
        {
            continue;
        }
        // Reject seams with overlapping ownership so template.compile reports exact errors.
        let refs: Vec<_> = spec.references().collect();
        let prev_refs: Vec<_> = template.seams[..i]
            .iter()
            .flat_map(|s| s.references())
            .collect();
        let overlaps = refs.iter().enumerate().any(|(j, r)| {
            prev_refs
                .iter()
                .copied()
                .chain(refs[..j].iter().copied())
                .any(|other| {
                    r.panel == other.panel
                        && (if r.edge.is_some() || other.edge.is_some() {
                            r.edge == other.edge
                        } else {
                            r.side == other.side
                        })
                        && r.range[0].max(other.range[0]) < r.range[1].min(other.range[1]) - 1e-12
                })
        });
        if overlaps {
            continue;
        }

        let Some(a) = ChainSide::build(
            spec.side(false).collect(),
            false,
            panel_index,
            prepared,
            poly_metrics,
        ) else {
            continue;
        };
        let Some(b) = ChainSide::build(
            spec.side(true).collect(),
            spec.reverse_b,
            panel_index,
            prepared,
            poly_metrics,
        ) else {
            continue;
        };
        if !spec.allow_ease
            && (a.total_length - b.total_length).abs() > 1e-8 * a.total_length.max(b.total_length)
        {
            continue;
        }
        let mut knots = vec![[0.0, 0.0]];
        let mut valid_knots = true;
        for &knot in &spec.notches {
            if (0..2).any(|k| {
                !knot[k].is_finite()
                    || knot[k] <= knots.last().unwrap()[k] + 1e-9
                    || knot[k] >= 1.0 - 1e-9
            }) {
                valid_knots = false;
                break;
            }
            knots.push(knot);
        }
        if !valid_knots {
            continue;
        }
        knots.push([1.0, 1.0]);
        if !spec.allow_ease
            && knots.windows(2).any(|k| {
                let la = a.total_length * (k[1][0] - k[0][0]);
                let lb = b.total_length * (k[1][1] - k[0][1]);
                (la - lb).abs() > 1e-8 * la.max(lb)
            })
        {
            continue;
        }
        let mut layers = a.segs.iter().chain(&b.segs).map(|seg| {
            let panel_id = template.panels[seg.panel_idx].id.as_str();
            (
                solid_panels.contains(panel_id),
                template.panel_layers.get(panel_id).copied().unwrap_or(0),
            )
        });
        let Some((first_solid, first_layer)) = layers.next() else {
            continue;
        };
        if first_solid || layers.any(|(solid, layer)| solid || layer != first_layer) {
            continue;
        }
        let metric_a = a.metric_length_subinterval(0.0, 1.0, prepared, poly_metrics);
        let metric_b = b.metric_length_subinterval(0.0, 1.0, prepared, poly_metrics);
        if metric_a.max(metric_b) > MAX_METRIC_RATIO * metric_a.min(metric_b).max(1e-12) {
            continue;
        }
        let eff_a = a.effective_segment_count(prepared, poly_metrics);
        let eff_b = b.effective_segment_count(prepared, poly_metrics);
        if eff_a.max(eff_b) > MAX_METRIC_RATIO * eff_a.min(eff_b).max(1e-12) {
            continue;
        }
        out.push(ConformalSeam {
            a,
            b,
            knots,
            allow_ease: spec.allow_ease,
            active: true,
        });
    }
    out
}

fn build_panel_base(
    poly: &PolygonPattern,
    orig_prep: &PreparedPolygon,
    orig_metrics: &BTreeMap<String, EdgePolylineMetrics>,
    covered_curved: &BTreeMap<String, Vec<[f64; 2]>>,
    panel_stations: &BTreeMap<String, Vec<f64>>,
) -> Result<(PreparedPolygon, BaseTriangulation), String> {
    let mut overrides = BTreeMap::new();
    for (edge, ranges) in covered_curved {
        if ranges.is_empty() {
            continue;
        }
        let Some(pm) = orig_metrics.get(edge) else {
            continue;
        };
        let mut s_list = vec![0.0_f64, 1.0];
        for r in ranges {
            s_list.push(r[0]);
            s_list.push(r[1]);
        }
        for s in pm.interior_fractions() {
            if ranges
                .iter()
                .all(|r| s <= r[0] - STATION_EPS || s >= r[1] + STATION_EPS)
            {
                s_list.push(s);
            }
        }
        if let Some(st) = panel_stations.get(edge) {
            s_list.extend(st.iter().copied());
        }
        s_list.retain(|s| s.is_finite() && *s >= 0.0 && *s <= 1.0);
        s_list.sort_by(f64::total_cmp);
        s_list.dedup_by(|a, b| (*a - *b).abs() <= STATION_EPS);
        if s_list.len() < 2 {
            continue;
        }
        let last_idx = s_list.len() - 1;
        let pts: Vec<DVec2> = s_list
            .iter()
            .enumerate()
            .map(|(i, &s)| {
                if i == 0 {
                    pm.points[0]
                } else if i == last_idx {
                    *pm.points.last().unwrap()
                } else {
                    pm.point_at_fraction(s)
                }
            })
            .collect();
        overrides.insert(edge.clone(), pts);
    }

    if overrides.is_empty() {
        let base = orig_prep.triangulate_base(poly, panel_stations)?;
        Ok((orig_prep.clone(), base))
    } else {
        let resampled = orig_prep.with_edge_polylines(poly, &overrides)?;
        let remaining_stations: BTreeMap<String, Vec<f64>> = panel_stations
            .iter()
            .filter(|(k, _)| !overrides.contains_key(*k))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let base = resampled.triangulate_base(poly, &remaining_stations)?;
        Ok((resampled, base))
    }
}

/// Build conformal meshes for every polygon panel in `template` while preserving independent 2D
/// rest coordinates and exact error reporting for invalid polygons or meshing budgets.
pub(crate) fn build_conformal_polygons(
    template: &GarmentTemplate,
    materials: &[Material],
) -> Result<Vec<Option<MeshedPolygon>>, String> {
    let n_panels = template.panels.len();
    let mut prepared: Vec<Option<PreparedPolygon>> = Vec::with_capacity(n_panels);
    let mut poly_metrics: Vec<Option<BTreeMap<String, EdgePolylineMetrics>>> =
        Vec::with_capacity(n_panels);
    let mut panel_index = BTreeMap::new();

    for (idx, (panel, material)) in template.panels.iter().zip(materials).enumerate() {
        panel_index.insert(panel.id.as_str(), idx);
        let Some(poly) = &panel.polygon else {
            prepared.push(None);
            poly_metrics.push(None);
            continue;
        };
        material.validate()?;
        let prep = poly.prepare()?;
        let mut metrics_map = BTreeMap::new();
        for (edge_name, pts) in &prep.edge_polylines {
            if let Some(pm) = EdgePolylineMetrics::from_points(pts) {
                metrics_map.insert(edge_name.clone(), pm);
            }
        }
        prepared.push(Some(prep));
        poly_metrics.push(Some(metrics_map));
    }

    let mut seams = build_conformal_seams(template, &panel_index, &prepared, &poly_metrics);
    let mut covered_curved_ranges: Vec<BTreeMap<String, Vec<[f64; 2]>>> =
        vec![BTreeMap::new(); n_panels];
    for seam in &seams {
        if !seam.allow_ease {
            continue;
        }
        for seg in seam.a.segs.iter().chain(&seam.b.segs) {
            if template.panels[seg.panel_idx]
                .polygon
                .as_ref()
                .unwrap()
                .curves
                .contains_key(&seg.edge)
            {
                covered_curved_ranges[seg.panel_idx]
                    .entry(seg.edge.clone())
                    .or_default()
                    .push(seg.range);
            }
        }
    }
    let mut stations: Vec<BTreeMap<String, Vec<f64>>> = vec![BTreeMap::new(); n_panels];

    // Pass 0: plan synchronized stations across every conformal seam sub-interval using the denser
    // metric count of both paired boundaries.
    for seam in &seams {
        let mut breaks = vec![0.0_f64, 1.0];
        let mut mandatory = vec![0.0_f64, 1.0];
        for seg in &seam.a.segs {
            breaks.push(seg.u_start);
            breaks.push(seg.u_end);
            mandatory.push(seg.u_start);
            mandatory.push(seg.u_end);
            if let Some(u) = seg.to_chain_u(seg.range[0]) {
                breaks.push(u);
            }
            if let Some(u) = seg.to_chain_u(seg.range[1]) {
                breaks.push(u);
            }
            for s in poly_metrics[seg.panel_idx].as_ref().unwrap()[&seg.edge].interior_fractions() {
                if let Some(u) = seg.to_chain_u(s) {
                    breaks.push(u);
                }
            }
        }
        for seg in &seam.b.segs {
            for edge_s in [seg.range[0], seg.range[1]].into_iter().chain(
                poly_metrics[seg.panel_idx].as_ref().unwrap()[&seg.edge].interior_fractions(),
            ) {
                if let Some(ub) = seg.to_chain_u(edge_s) {
                    breaks.push(interpolate_knots(&seam.knots, ub, 1));
                }
            }
            let u0 = interpolate_knots(&seam.knots, seg.u_start, 1);
            let u1 = interpolate_knots(&seam.knots, seg.u_end, 1);
            breaks.push(u0);
            breaks.push(u1);
            mandatory.push(u0);
            mandatory.push(u1);
        }
        for k in &seam.knots {
            breaks.push(k[0]);
            mandatory.push(k[0]);
        }
        breaks.retain(|u| u.is_finite() && *u >= 0.0 && *u <= 1.0);
        breaks.sort_by(f64::total_cmp);
        mandatory.retain(|u| u.is_finite() && *u >= 0.0 && *u <= 1.0);
        mandatory.sort_by(f64::total_cmp);
        mandatory.dedup_by(|a, b| (*a - *b).abs() <= STATION_EPS);

        let pair_metrics = |u0: f64, u1: f64| {
            let ma = seam
                .a
                .metric_length_subinterval(u0, u1, &prepared, &poly_metrics);
            let mb = seam.b.metric_length_subinterval(
                interpolate_knots(&seam.knots, u0, 0),
                interpolate_knots(&seam.knots, u1, 0),
                &prepared,
                &poly_metrics,
            );
            (ma, mb)
        };
        let min_metric = |u0: f64, u1: f64| {
            let (ma, mb) = pair_metrics(u0, u1);
            ma.min(mb)
        };
        let max_metric = |u0: f64, u1: f64| {
            let (ma, mb) = pair_metrics(u0, u1);
            ma.max(mb)
        };

        // Collapse micro-intervals whose metric span on either side is below MIN_METRIC_GAP so
        // every admitted break clears try_insert_edge_station on both panels.
        let mut clean_breaks = vec![0.0_f64];
        for u in breaks {
            let prev = *clean_breaks.last().unwrap();
            if u >= 1.0 - STATION_EPS || u - prev <= STATION_EPS {
                continue;
            }
            if mandatory.iter().any(|&m| (m - u).abs() <= STATION_EPS) {
                clean_breaks.push(u);
                continue;
            }
            let next_mandatory = mandatory
                .iter()
                .copied()
                .find(|&m| m > u + STATION_EPS)
                .unwrap_or(1.0);
            if min_metric(prev, u) >= MIN_METRIC_GAP
                && min_metric(u, next_mandatory) >= MIN_METRIC_GAP
            {
                clean_breaks.push(u);
            }
        }
        clean_breaks.push(1.0);

        for w in clean_breaks.windows(2) {
            let (u0, u1) = (w[0], w[1]);
            let t0 = interpolate_knots(&seam.knots, u0, 0);
            let t1 = interpolate_knots(&seam.knots, u1, 0);
            let count = max_metric(u0, u1).ceil().max(1.0) as usize;
            for k in 0..=count {
                let frac = k as f64 / count as f64;
                let ua = u0 + (u1 - u0) * frac;
                let ub = t0 + (t1 - t0) * frac;
                seam.a.push_station(
                    ua,
                    &mut stations,
                    &prepared,
                    &poly_metrics,
                    &covered_curved_ranges,
                );
                seam.b.push_station(
                    ub,
                    &mut stations,
                    &prepared,
                    &poly_metrics,
                    &covered_curved_ranges,
                );
            }
        }
    }

    // Build initial base triangulations with transactional unsynced fallback on budget failure.
    let mut active_prepared: Vec<Option<PreparedPolygon>> = Vec::with_capacity(n_panels);
    let mut bases: Vec<Option<BaseTriangulation>> = Vec::with_capacity(n_panels);
    let mut disabled_panels = BTreeSet::new();
    for idx in 0..n_panels {
        let Some(prep) = &prepared[idx] else {
            active_prepared.push(None);
            bases.push(None);
            continue;
        };
        let poly = template.panels[idx].polygon.as_ref().unwrap();
        let metrics = poly_metrics[idx].as_ref().unwrap();
        match build_panel_base(
            poly,
            prep,
            metrics,
            &covered_curved_ranges[idx],
            &stations[idx],
        ) {
            Ok((active_prep, base)) => {
                active_prepared.push(Some(active_prep));
                bases.push(Some(base));
            }
            Err(sync_err) => {
                if stations[idx].is_empty() && covered_curved_ranges[idx].is_empty() {
                    return Err(sync_err);
                }
                let unsynced = prep.triangulate_base(poly, &BTreeMap::new())?;
                active_prepared.push(Some(prep.clone()));
                bases.push(Some(unsynced));
                disabled_panels.insert(idx);
            }
        }
    }
    if !disabled_panels.is_empty() {
        for seam in &mut seams {
            if seam
                .a
                .segs
                .iter()
                .chain(&seam.b.segs)
                .any(|s| disabled_panels.contains(&s.panel_idx))
            {
                seam.active = false;
            }
        }
    }

    // Post-CDT Steiner synchronization passes so interior Ruppert refinements that land on a
    // seam edge propagate back to the partner boundary cleanly.
    for _pass in 0..MAX_STEINER_SYNC_PASSES {
        let mut base_bounds: Vec<Option<BTreeMap<String, Vec<usize>>>> =
            Vec::with_capacity(n_panels);
        for base in &bases {
            base_bounds.push(match base {
                Some(b) => Some(b.recover_contour_boundaries()?),
                None => None,
            });
        }

        let mut dirty_panels = BTreeSet::new();
        for seam in &mut seams {
            if !seam.active {
                continue;
            }
            let Ok(actual_a) = seam
                .a
                .actual_chain_params(&bases, &base_bounds, &active_prepared)
            else {
                seam.active = false;
                continue;
            };
            let Ok(actual_b) = seam
                .b
                .actual_chain_params(&bases, &base_bounds, &active_prepared)
            else {
                seam.active = false;
                continue;
            };

            for &ua in &actual_a {
                let ub = interpolate_knots(&seam.knots, ua, 0);
                let matched = actual_b
                    .iter()
                    .any(|&v| (v - ub).abs() <= STEINER_MATCH_EPS);
                if !matched
                    && seam.b.push_station(
                        ub,
                        &mut stations,
                        &prepared,
                        &poly_metrics,
                        &covered_curved_ranges,
                    )
                {
                    for seg in &seam.b.segs {
                        if ub >= seg.u_start - 1e-12 && ub <= seg.u_end + 1e-12 {
                            dirty_panels.insert(seg.panel_idx);
                        }
                    }
                }
            }
            for &ub in &actual_b {
                let ua = interpolate_knots(&seam.knots, ub, 1);
                let matched = actual_a
                    .iter()
                    .any(|&v| (v - ua).abs() <= STEINER_MATCH_EPS);
                if !matched
                    && seam.a.push_station(
                        ua,
                        &mut stations,
                        &prepared,
                        &poly_metrics,
                        &covered_curved_ranges,
                    )
                {
                    for seg in &seam.a.segs {
                        if ua >= seg.u_start - 1e-12 && ua <= seg.u_end + 1e-12 {
                            dirty_panels.insert(seg.panel_idx);
                        }
                    }
                }
            }
        }

        if dirty_panels.is_empty() {
            break;
        }
        let mut failed_panels = BTreeSet::new();
        for idx in dirty_panels {
            let prep = prepared[idx].as_ref().unwrap();
            let metrics = poly_metrics[idx].as_ref().unwrap();
            let poly = template.panels[idx].polygon.as_ref().unwrap();
            if let Ok((new_prep, rebuilt)) = build_panel_base(
                poly,
                prep,
                metrics,
                &covered_curved_ranges[idx],
                &stations[idx],
            ) {
                active_prepared[idx] = Some(new_prep);
                bases[idx] = Some(rebuilt);
            } else {
                failed_panels.insert(idx);
            }
        }
        if !failed_panels.is_empty() {
            for seam in &mut seams {
                if seam
                    .a
                    .segs
                    .iter()
                    .chain(&seam.b.segs)
                    .any(|s| failed_panels.contains(&s.panel_idx))
                {
                    seam.active = false;
                }
            }
        }
    }

    let mut result = Vec::with_capacity(n_panels);
    for (idx, base_opt) in bases.into_iter().enumerate() {
        let Some(base) = base_opt else {
            result.push(None);
            continue;
        };
        let prep = active_prepared[idx].as_ref().unwrap();
        let poly = template.panels[idx].polygon.as_ref().unwrap();
        result.push(Some(prep.finish(poly, base, &materials[idx])?));
    }
    Ok(result)
}
