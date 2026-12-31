//! Style lines and colour blocking: a drafted front or back cut in two along a line between a
//! point on one of its edges and a point on another, and the two parts sewn back together
//! along it.
//!
//! The cut is made on the pattern itself, before it becomes a template: the outline is split
//! at the line's two ends (a curved edge by de Casteljau, so the parts keep its exact shape),
//! each part takes the outline on its side plus the line, and every seam that sewed an edge
//! now cut in two sews both parts in its place, one after the other along the edge (an M:N
//! seam), so the garment stays sewn exactly as before. The smaller part is the cut-off panel:
//! it starts half a centimetre away across the line, as a slit's two sides do, and the new
//! seam pulls it back. Given a colour or a fabric other than the garment's, it is cut from a
//! contrast fabric of its own.
//!
//! Symmetric cuts are mirrored geometrically: the line's two ends are reflected about the
//! centre line and found again on the mirrored edges, so a cut made on the pattern's right
//! half has its exact image on the left.
use super::{CutTarget, Draft, GarmentSpec, Kind, Piece, Seg, StyleCut, flip, swap_sides};
use crate::fabrics::FabricPreset;
use glam::{DVec2, DVec3};
use std::collections::BTreeMap;

/// Most style cuts in one spec.
pub(super) const MAX_CUTS: usize = 8;
/// A cut's end this close to a corner starts at the corner, metres.
const SNAP: f64 = 0.005;
/// How far a cut-off panel starts from the piece it is cut from, metres.
const GAP: f64 = 0.005;
/// The smallest part a cut may leave, square metres (a square of about 4 cm).
const MIN_AREA: f64 = 0.0015;
/// Points a curved segment is sampled at.
const SAMPLES: usize = 48;
/// Edge families measured from the centre outward rather than from the top down.
const LEVEL: [&str; 5] = ["shoulder", "neck", "hem", "waist", "crotch"];
/// Edge families measured from the top down.
const UPRIGHT: [&str; 5] = ["side", "armhole", "underarm", "hip", "leg"];
/// How close a cut's line may come to the piece's other edges along all but a tenth at each
/// end, metres: a
/// panel narrower than this between them meshes as slivers and tears apart as it drapes (a
/// shoulder-to-side line bowed 2 cm toward the panel left it 2 mm wide near its point, strained
/// past 1000 % with its seams 8 mm open; straight, the same panel drapes with its seams closed).
const MIN_CLEARANCE: f64 = 0.008;
/// A cut's line can bow at most this much, cm.
const MAX_CURVE_CM: f64 = 20.;
/// The narrowest angle a cut's line may meet an edge at, degrees: a panel narrowing to a
/// sharper point is meshed into sliver triangles there, whose strain spikes as it drapes (a
/// shoulder-to-side line meeting the side seam at about 19° peaked at 83 % strain in the
/// panel's point on the CPU).
const MIN_EDGE_ANGLE_DEGREES: f64 = 15.;

/// A contrast fabric a style cut asked for.
pub(super) struct Contrast {
    pub id: String,
    pub preset: &'static FabricPreset,
    pub color_rgb: Option<[u8; 3]>,
}

/// Applies `spec`'s style cuts to the drafted pieces in order. Returns the contrast fabrics
/// the cut-off panels are cut from (their pieces already name them).
pub(super) fn apply(
    d: &mut Draft,
    spec: &GarmentSpec,
    base: &'static FabricPreset,
) -> Result<Vec<Contrast>, String> {
    if spec.style_cuts.len() > MAX_CUTS {
        return Err(format!(
            "At most {MAX_CUTS} style cuts, {} given",
            spec.style_cuts.len()
        ));
    }
    let mut contrasts: Vec<Contrast> = Vec::new();
    for (k, cut) in spec.style_cuts.iter().enumerate() {
        let at = format!("style_cuts[{k}]");
        let (from, to) = checked(cut, &at)?;
        let preset = match cut.fabric.as_deref() {
            Some(f) => super::preset_named(f).map_err(|e| format!("{at}: {e}"))?,
            None => base,
        };
        let own = cut.color_rgb.is_some_and(|c| Some(c) != spec.color_rgb) || preset.id != base.id;
        let fabric = if own {
            let id = format!("contrast-{}", contrasts.len() + 1);
            contrasts.push(Contrast {
                id: id.clone(),
                preset,
                color_rgb: cut.color_rgb,
            });
            id
        } else {
            String::new()
        };
        let sides: &[&str] = match cut.on {
            CutTarget::Front => &["front"],
            CutTarget::Back => &["back"],
            CutTarget::Both => &["front", "back"],
        };
        let mut panels = Vec::new();
        for side in sides {
            let job = Job {
                n: k + 1,
                at: &at,
                side,
                from: &from,
                to: &to,
                curve: cut.curve_cm.unwrap_or(0.) / 100.,
                fabric: &fabric,
            };
            panels.extend(cut_side(d, spec, cut, &job)?);
        }
        d.built.push(format!(
            "style line {} from the {from} to the {to}{}: {}{}",
            k + 1,
            if cut.symmetric.unwrap_or(true) {
                ", mirrored"
            } else {
                ""
            },
            panels.join(", "),
            if own {
                format!(
                    " in {}{}",
                    preset.name,
                    cut.color_rgb
                        .map_or(String::new(), |[r, g, b]| format!(", rgb({r}, {g}, {b})"))
                )
            } else {
                String::new()
            }
        ));
    }
    Ok(contrasts)
}

/// One cut on one side of the garment.
struct Job<'a> {
    n: usize,
    at: &'a str,
    side: &'a str,
    from: &'a str,
    to: &'a str,
    /// Bow at the middle, metres.
    curve: f64,
    fabric: &'a str,
}

/// The cut's edge names, normalised, once its numbers are checked.
fn checked(cut: &StyleCut, at: &str) -> Result<(String, String), String> {
    let norm = |s: &str| s.trim().to_lowercase().replace(['_', ' '], "-");
    let (from, to) = (norm(&cut.from_edge), norm(&cut.to_edge));
    if from.is_empty() || to.is_empty() {
        return Err(format!(
            "{at} needs from_edge and to_edge, e.g. {{\"from_edge\": \"shoulder\", \"from_t\": \
             0.5, \"to_edge\": \"side\", \"to_t\": 0.7}}"
        ));
    }
    if from == to {
        return Err(format!(
            "{at}: from_edge and to_edge are both '{from}': a cut runs between two different \
             edges"
        ));
    }
    for (name, t) in [("from_t", cut.from_t), ("to_t", cut.to_t)] {
        if !(0.0..=1.0).contains(&t) {
            return Err(format!(
                "{at}: {name} is {t}, but it runs from 0 (the edge's upper or centre end) to 1"
            ));
        }
    }
    if let Some(c) = cut.curve_cm
        && !(c.is_finite() && c.abs() <= MAX_CURVE_CM)
    {
        return Err(format!(
            "{at}: curve_cm is -{MAX_CURVE_CM} to {MAX_CURVE_CM}"
        ));
    }
    Ok((from, to))
}

/// The pieces a cut on `side` may be made on, first to last: the bodice's (and a dress's
/// skirt's), or a skirt's, with the panels earlier cuts made from them.
fn bases(spec: &GarmentSpec, side: &str) -> Vec<String> {
    match spec.kind {
        Kind::Skirt => vec![format!("skirt-{side}")],
        Kind::Dress => vec![format!("bodice-{side}"), format!("skirt-{side}")],
        Kind::Top | Kind::Bodysuit => vec![format!("bodice-{side}")],
        // Refused before drafting (outerwear::draft, underwear::draft, compile for polos):
        // not cut here yet.
        Kind::Jacket
        | Kind::Trousers
        | Kind::Jumpsuit
        | Kind::Cape
        | Kind::Underwear
        | Kind::Polo
        | Kind::Corset
        | Kind::Waistcoat => vec![],
    }
}

fn of_base(piece: &Piece, base: &str) -> bool {
    piece.id == base || piece.id.starts_with(&format!("{base}-style-"))
}

/// Cuts the piece of `job.side` that has both edges, and its mirror image when the cut is
/// symmetric. Returns the cut-off panels' ids.
fn cut_side(
    d: &mut Draft,
    spec: &GarmentSpec,
    cut: &StyleCut,
    job: &Job,
) -> Result<Vec<String>, String> {
    let bases = bases(spec, job.side);
    let found = bases.iter().find_map(|base| {
        d.pieces.iter().enumerate().find_map(|(i, p)| {
            if !of_base(p, base) {
                return None;
            }
            let (from, to) = (edge_chain(p, job.from), edge_chain(p, job.to));
            (!from.is_empty() && !to.is_empty()).then(|| (i, base.clone(), from, to))
        })
    });
    let Some((i, base, from, to)) = found else {
        let mut names = Vec::new();
        for p in d
            .pieces
            .iter()
            .filter(|p| bases.iter().any(|b| of_base(p, b)))
        {
            for s in &p.outline {
                let f = family(&s.name);
                if !f.contains("dart") && !names.contains(&f) {
                    names.push(f);
                }
            }
        }
        return Err(if names.is_empty() {
            format!(
                "{}: this garment has no single {} piece to cut (crossed fronts or a slit cut \
                 it already)",
                job.at, job.side
            )
        } else {
            format!(
                "{}: no {} piece has both a '{}' and a '{}' edge. Its edges: {}",
                job.at,
                job.side,
                job.from,
                job.to,
                names.join(", ")
            )
        });
    };
    if from.iter().any(|s| to.contains(s)) {
        return Err(format!(
            "{}: '{}' and '{}' are the same edge of the {}",
            job.at, job.from, job.to, job.side
        ));
    }
    let piece = &d.pieces[i];
    let p = locate(piece, &from, cut.from_t, job.from);
    let q = locate(piece, &to, cut.to_t, job.to);
    let (p_name, q_name) = (
        piece.outline[p.seg].name.clone(),
        piece.outline[q.seg].name.clone(),
    );
    let (pp, qp) = (point_on(&piece.outline, p), point_on(&piece.outline, q));
    let half = half_of(&p_name).or_else(|| half_of(&q_name));
    let mut made = vec![split(d, i, &base, p, q, half.map(str::to_owned), job)?];
    if cut.symmetric.unwrap_or(true) {
        let (mp, mq) = (flip(pp), flip(qp));
        let close = |a: DVec2, b: DVec2| a.distance(b) < 1e-4;
        let own_image = (close(mp, pp) && close(mq, qp)) || (close(mp, qp) && close(mq, pp));
        if !own_image {
            let (mp_name, mq_name) = (swap_sides(&p_name), swap_sides(&q_name));
            let best = d
                .pieces
                .iter()
                .enumerate()
                .filter(|(_, piece)| of_base(piece, &base))
                .filter_map(|(j, piece)| {
                    let a = nearest(piece, &mp_name, mp)?;
                    let b = nearest(piece, &mq_name, mq)?;
                    Some((j, a.0, b.0, a.1 + b.1))
                })
                .min_by(|x, y| x.3.total_cmp(&y.3));
            let Some((j, a, b, miss)) = best.filter(|b| b.3 < 0.01) else {
                return Err(format!(
                    "{}: the {} is not symmetric where the cut ends, so it cannot be mirrored: \
                     give symmetric false",
                    job.at, job.side
                ));
            };
            debug_assert!(miss < 0.01);
            let mirrored = match half {
                Some(h) => swap_sides(h),
                None => "mirrored".into(),
            };
            made.push(split(d, j, &base, a, b, Some(mirrored), job)?);
        }
    }
    Ok(made)
}

/// A point on an outline: segment `seg` at its own parameter `u` (Bézier for a curve).
#[derive(Clone, Copy, Debug, PartialEq)]
struct OnOutline {
    seg: usize,
    u: f64,
}

fn end_of(outline: &[Seg], i: usize) -> DVec2 {
    outline[(i + 1) % outline.len()].at
}

pub(super) fn cubic(p0: DVec2, p1: DVec2, p2: DVec2, p3: DVec2, t: f64) -> DVec2 {
    let m = 1. - t;
    p0 * (m * m * m) + p1 * (3. * m * m * t) + p2 * (3. * m * t * t) + p3 * (t * t * t)
}

fn point_on(outline: &[Seg], at: OnOutline) -> DVec2 {
    let s = &outline[at.seg];
    let b = end_of(outline, at.seg);
    match s.bend {
        None => s.at.lerp(b, at.u),
        Some([c1, c2]) => cubic(s.at, c1, c2, b, at.u),
    }
}

/// Segment `i` as (parameter, point) samples from its start to its end.
fn samples(outline: &[Seg], i: usize) -> Vec<(f64, DVec2)> {
    let n = if outline[i].bend.is_some() {
        SAMPLES
    } else {
        1
    };
    (0..=n)
        .map(|k| {
            let u = k as f64 / n as f64;
            (u, point_on(outline, OnOutline { seg: i, u }))
        })
        .collect()
}

pub(super) fn seg_length(outline: &[Seg], i: usize) -> f64 {
    samples(outline, i)
        .windows(2)
        .map(|w| w[0].1.distance(w[1].1))
        .sum()
}

/// The parameter `len` metres along segment `i` from its start.
fn u_at_length(outline: &[Seg], i: usize, len: f64) -> f64 {
    let pts = samples(outline, i);
    let mut walked = 0.;
    for w in pts.windows(2) {
        let step = w[0].1.distance(w[1].1);
        if walked + step >= len && step > 0. {
            return w[0].0 + (w[1].0 - w[0].0) * ((len - walked) / step).clamp(0., 1.);
        }
        walked += step;
    }
    1.
}

/// Whether a segment's name has a half ("right" or "left") and which.
fn half_of(name: &str) -> Option<&'static str> {
    let tokens: Vec<&str> = name.split('-').collect();
    if tokens.contains(&"right") {
        Some("right")
    } else if tokens.contains(&"left") {
        Some("left")
    } else {
        None
    }
}

/// A segment's family: its name without its half and any trailing number ("side-right-2" is
/// "side", "style-1-left" "style-1").
fn family(name: &str) -> String {
    let cut = ["-right", "-left"]
        .iter()
        .filter_map(|h| name.find(h))
        .min()
        .unwrap_or(name.len());
    name[..cut].to_owned()
}

/// The segments of `piece` that `name` stands for, in outline order: the one so named, or
/// the right half's segments of that family (`armhole` is the strap's underarm on a strappy
/// bodice).
fn edge_chain(piece: &Piece, name: &str) -> Vec<usize> {
    let exact: Vec<usize> = (0..piece.outline.len())
        .filter(|&i| piece.outline[i].name == name)
        .collect();
    if !exact.is_empty() {
        return exact;
    }
    let of = |fam: &str| -> Vec<usize> {
        (0..piece.outline.len())
            .filter(|&i| {
                let s = &piece.outline[i].name;
                (s == fam || s.starts_with(&format!("{fam}-"))) && half_of(s) == Some("right")
            })
            .collect()
    };
    let chain = of(name);
    if chain.is_empty() && name == "armhole" {
        of("underarm")
    } else {
        chain
    }
}

/// The point `t` along the edge `chain` (named `name` in the cut): from its upper end, or from
/// the centre outward along a level edge.
fn locate(piece: &Piece, chain: &[usize], t: f64, name: &str) -> OnOutline {
    let outline = &piece.outline;
    let lengths: Vec<f64> = chain.iter().map(|&i| seg_length(outline, i)).collect();
    let total: f64 = lengths.iter().sum();
    let start = outline[chain[0]].at;
    let end = end_of(outline, chain[chain.len() - 1]);
    let fam = family(name);
    let is = |list: &[&str]| {
        list.iter()
            .any(|f| fam == *f || fam.starts_with(&format!("{f}-")))
    };
    // Any other edge (an earlier cut's line) is level when it runs more across than down.
    let level = if is(&LEVEL) {
        true
    } else if is(&UPRIGHT) {
        false
    } else {
        let d = end - start;
        d.x.abs() > d.y.abs()
    };
    // Which end t = 0 is: the centre's (ties: the pattern's right) on a level edge, the upper
    // one (ties: the right) otherwise.
    let key = |p: DVec2| {
        if level {
            (p.x.abs(), -p.x)
        } else {
            (p.y, -p.x)
        }
    };
    let reversed = key(end) < key(start);
    let mut want = if reversed { 1. - t } else { t } * total;
    for (k, &i) in chain.iter().enumerate() {
        if want <= lengths[k] || k + 1 == chain.len() {
            return OnOutline {
                seg: i,
                u: u_at_length(outline, i, want.min(lengths[k])),
            };
        }
        want -= lengths[k];
    }
    unreachable!("a chain has segments")
}

/// The point of segment(s) named `name` nearest `target`, and how far it is.
fn nearest(piece: &Piece, name: &str, target: DVec2) -> Option<(OnOutline, f64)> {
    let outline = &piece.outline;
    let mut best: Option<(OnOutline, f64)> = None;
    for i in (0..outline.len()).filter(|&i| outline[i].name == name) {
        let n: usize = 400;
        let dist = |u: f64| point_on(outline, OnOutline { seg: i, u }).distance(target);
        let k = (0..=n)
            .min_by(|&a, &b| dist(a as f64 / n as f64).total_cmp(&dist(b as f64 / n as f64)))
            .unwrap_or(0);
        // Refine between the neighbouring samples.
        let (mut lo, mut hi) = (
            (k.saturating_sub(1)) as f64 / n as f64,
            ((k + 1).min(n)) as f64 / n as f64,
        );
        for _ in 0..40 {
            let (a, b) = (lo + (hi - lo) / 3., hi - (hi - lo) / 3.);
            if dist(a) < dist(b) {
                hi = b;
            } else {
                lo = a;
            }
        }
        let u = (lo + hi) / 2.;
        let e = dist(u);
        if best.is_none_or(|b| e < b.1) {
            best = Some((OnOutline { seg: i, u }, e));
        }
    }
    best
}

/// Puts a corner at `at`: splits its segment there (a curve by de Casteljau, both parts named
/// as it was), or takes the corner within [`SNAP`] of it. The corner's index, and where a
/// segment was inserted, if one was.
fn insert_vertex(outline: &mut Vec<Seg>, at: OnOutline) -> (usize, Option<usize>) {
    let len = seg_length(outline, at.seg);
    let before: f64 = {
        let pts = samples(outline, at.seg);
        let mut walked = 0.;
        for w in pts.windows(2) {
            if w[1].0 <= at.u {
                walked += w[0].1.distance(w[1].1);
            } else {
                walked += w[0].1.distance(point_on(outline, at));
                break;
            }
        }
        walked
    };
    if before < SNAP {
        return (at.seg, None);
    }
    if len - before < SNAP {
        return ((at.seg + 1) % outline.len(), None);
    }
    let p0 = outline[at.seg].at;
    let p3 = end_of(outline, at.seg);
    let p = point_on(outline, at);
    let name = outline[at.seg].name.clone();
    let second_bend = outline[at.seg].bend.map(|[p1, p2]| {
        let u = at.u;
        let (p01, p12, p23) = (p0.lerp(p1, u), p1.lerp(p2, u), p2.lerp(p3, u));
        let (p012, p123) = (p01.lerp(p12, u), p12.lerp(p23, u));
        outline[at.seg].bend = Some([p01, p012]);
        [p123, p23]
    });
    outline.insert(
        at.seg + 1,
        Seg {
            at: p,
            name,
            bend: second_bend,
        },
    );
    (at.seg + 1, Some(at.seg + 1))
}

/// The outline as a closed ring of points (curves sampled).
pub(super) fn ring(outline: &[Seg]) -> Vec<DVec2> {
    (0..outline.len())
        .flat_map(|i| {
            let mut pts: Vec<DVec2> = samples(outline, i).into_iter().map(|(_, p)| p).collect();
            pts.pop();
            pts
        })
        .collect()
}

pub(super) fn signed_area(ring: &[DVec2]) -> f64 {
    let n = ring.len();
    (0..n)
        .map(|k| ring[k].perp_dot(ring[(k + 1) % n]))
        .sum::<f64>()
        / 2.
}

fn centroid(ring: &[DVec2]) -> DVec2 {
    let n = ring.len();
    let a = signed_area(ring);
    if a.abs() < 1e-12 {
        return ring.iter().copied().sum::<DVec2>() / n.max(1) as f64;
    }
    (0..n)
        .map(|k| {
            let (p, q) = (ring[k], ring[(k + 1) % n]);
            (p + q) * p.perp_dot(q)
        })
        .sum::<DVec2>()
        / (6. * a)
}

fn inside(ring: &[DVec2], p: DVec2) -> bool {
    let n = ring.len();
    let mut odd = false;
    for k in 0..n {
        let (a, b) = (ring[k], ring[(k + 1) % n]);
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
            odd = !odd;
        }
    }
    odd
}

/// Distance from `x` to the segment from `a` to `b`.
fn to_segment(x: DVec2, a: DVec2, b: DVec2) -> f64 {
    let d = b - a;
    let t = if d.length_squared() > 0. {
        ((x - a).dot(d) / d.length_squared()).clamp(0., 1.)
    } else {
        0.
    };
    x.distance(a + d * t)
}

/// Whether two segments cross at a point inside both (touching ends do not count).
fn crosses(a1: DVec2, a2: DVec2, b1: DVec2, b2: DVec2) -> bool {
    let o = |p: DVec2, q: DVec2, r: DVec2| (q - p).perp_dot(r - p);
    let (d1, d2) = (o(b1, b2, a1), o(b1, b2, a2));
    let (d3, d4) = (o(a1, a2, b1), o(a1, a2, b2));
    let eps = 1e-12;
    ((d1 > eps && d2 < -eps) || (d1 < -eps && d2 > eps))
        && ((d3 > eps && d4 < -eps) || (d3 < -eps && d4 > eps))
}

/// Cuts piece `i` from `p` to `q` and sews the parts together: the larger keeps the piece's
/// id, the smaller becomes `{base}-style-{n}[-half]`. Seams on the edges cut in two sew both
/// parts. The cut-off panel's id.
fn split(
    d: &mut Draft,
    i: usize,
    base: &str,
    p: OnOutline,
    q: OnOutline,
    half: Option<String>,
    job: &Job,
) -> Result<String, String> {
    let host = d.pieces[i].clone();
    let crossing = || {
        format!(
            "{}: the line from the {} to the {} crosses the {}'s outline (a dart, or the edges \
             curve past it): choose other points or a smaller curve_cm",
            job.at, job.from, job.to, job.side
        )
    };
    if p.seg == q.seg {
        return Err(format!(
            "{}: the line starts and ends on the same edge of the {}",
            job.at, job.side
        ));
    }
    // The later point first, so the earlier's index holds.
    let p_first = (p.seg, p.u) < (q.seg, q.u);
    let (early, late) = if p_first { (p, q) } else { (q, p) };
    let mut outline = host.outline.clone();
    let (mut vl, _) = insert_vertex(&mut outline, late);
    let (ve, inserted) = insert_vertex(&mut outline, early);
    if inserted.is_some_and(|k| k <= vl) {
        vl += 1;
    }
    let (pv, qv) = if p_first { (ve, vl) } else { (vl, ve) };
    if pv == qv {
        return Err(format!(
            "{}: the line's two ends meet at one corner of the {}",
            job.at, job.side
        ));
    }
    let m = outline.len();
    let (pa, qa) = (outline[pv].at, outline[qv].at);
    // The line, P to Q, bowed away from the piece's middle by `curve`.
    let host_ring = ring(&host.outline);
    let middle = centroid(&host_ring);
    let dir = qa - pa;
    let bend = (job.curve != 0.).then(|| {
        let mut n = dir.perp().normalize_or_zero();
        if n.dot((pa + qa) / 2. - middle) < 0. {
            n = -n;
        }
        let h = job.curve / 0.75;
        [pa + dir / 3. + n * h, pa + dir * (2. / 3.) + n * h]
    });
    let line: Vec<DVec2> = match bend {
        None => vec![pa, qa],
        Some([c1, c2]) => (0..=SAMPLES)
            .map(|k| cubic(pa, c1, c2, qa, k as f64 / SAMPLES as f64))
            .collect(),
    };
    // The line stays inside the piece and crosses none of its edges.
    let edges = ring(&outline);
    for w in line.windows(2) {
        for k in 0..edges.len() {
            if crosses(w[0], w[1], edges[k], edges[(k + 1) % edges.len()]) {
                return Err(crossing());
            }
        }
    }
    // Along its middle, the line keeps clear of the piece's other edges.
    let fine: Vec<DVec2> = (0..=40)
        .map(|k| {
            let s = 0.1 + 0.8 * f64::from(k) / 40.;
            match bend {
                None => pa.lerp(qa, s),
                Some([c1, c2]) => cubic(pa, c1, c2, qa, s),
            }
        })
        .collect();
    let clearance = fine
        .iter()
        .map(|&x| {
            (0..edges.len())
                .map(|k| to_segment(x, edges[k], edges[(k + 1) % edges.len()]))
                .fold(f64::INFINITY, f64::min)
        })
        .fold(f64::INFINITY, f64::min);
    if clearance < MIN_CLEARANCE {
        return Err(format!(
            "{}: the line from the {} to the {} runs {:.1} cm from another edge of the {}: \
             the panel between would be a sliver. Give a smaller curve_cm (or none), or move \
             its ends",
            job.at,
            job.from,
            job.to,
            clearance * 100.,
            job.side
        ));
    }
    // Where it meets the outline, the line keeps an angle to the edges there.
    let tangent = |from: DVec2, toward: DVec2| (toward - from).normalize_or_zero();
    let ends = [
        (
            pv,
            pa,
            match bend {
                None => tangent(pa, qa),
                Some([c1, _]) => tangent(pa, c1),
            },
        ),
        (
            qv,
            qa,
            match bend {
                None => tangent(qa, pa),
                Some([_, c2]) => tangent(qa, c2),
            },
        ),
    ];
    for (v, at, along) in ends {
        let after = point_on(&outline, OnOutline { seg: v, u: 0.02 });
        let prev = (v + m - 1) % m;
        let before = point_on(&outline, OnOutline { seg: prev, u: 0.98 });
        let narrowest = [tangent(at, after), tangent(at, before)]
            .iter()
            .map(|e| e.dot(along).clamp(-1., 1.).acos().to_degrees())
            .fold(f64::INFINITY, f64::min);
        if narrowest < MIN_EDGE_ANGLE_DEGREES {
            return Err(format!(
                "{}: the line from the {} to the {} meets the {}'s outline at {:.0}°, under \
                 {MIN_EDGE_ANGLE_DEGREES:.0}°: the panel would end in a sliver. Move its ends \
                 (a t nearer the corner it runs toward), or bow it with a negative curve_cm",
                job.at, job.from, job.to, job.side, narrowest
            ));
        }
    }
    let mid = if line.len() == 2 {
        (pa + qa) / 2.
    } else {
        line[line.len() / 2]
    };
    if !inside(&host_ring, mid) {
        return Err(crossing());
    }
    let suffix = half.map_or(String::new(), |h| format!("-{h}"));
    let chord = format!("style-{}{suffix}", job.n);
    // Part A runs from P round to Q and back along the line; part B from Q round to P.
    let walk = |from: usize, to: usize| -> Vec<usize> {
        let mut out = Vec::new();
        let mut k = from;
        while k != to {
            out.push(k);
            k = (k + 1) % m;
        }
        out
    };
    let (in_a, in_b) = (walk(pv, qv), walk(qv, pv));
    let mut a: Vec<Seg> = in_a.iter().map(|&k| outline[k].clone()).collect();
    a.push(Seg {
        at: qa,
        name: chord.clone(),
        bend: bend.map(|[c1, c2]| [c2, c1]),
    });
    let mut b: Vec<Seg> = in_b.iter().map(|&k| outline[k].clone()).collect();
    b.push(Seg {
        at: pa,
        name: chord.clone(),
        bend,
    });
    let (ring_a, ring_b) = (ring(&a), ring(&b));
    let (area_a, area_b, area) = (
        signed_area(&ring_a),
        signed_area(&ring_b),
        signed_area(&host_ring),
    );
    if area_a * area <= 0. || area_b * area <= 0. {
        return Err(crossing());
    }
    if area_a.abs().min(area_b.abs()) < MIN_AREA {
        return Err(format!(
            "{}: the line from the {} to the {} cuts off less than {:.0} cm² of the {}: move \
             its ends further apart",
            job.at,
            job.from,
            job.to,
            MIN_AREA * 1e4,
            job.side
        ));
    }
    let a_is_host = area_a.abs() >= area_b.abs();
    let id = format!("{base}-style-{}{suffix}", job.n);
    if d.pieces.iter().any(|p| p.id == id) {
        return Err(format!(
            "{}: the {} already has a panel {id}",
            job.at, job.side
        ));
    }
    let (kept, cutoff, cutoff_ring) = if a_is_host {
        (a, b, ring_b)
    } else {
        (b, a, ring_a)
    };
    // Half a centimetre across the line, away from the piece it was cut from.
    let mut n = dir.perp().normalize_or_zero();
    if n.dot(centroid(&cutoff_ring) - (pa + qa) / 2.) < 0. {
        n = -n;
    }
    let panel = Piece {
        id: id.clone(),
        name: format!(
            "{} style panel {}{}",
            host.name,
            job.n,
            suffix.replace('-', " ")
        ),
        outline: cutoff,
        origin: host.origin + DVec3::new(n.x * GAP, -n.y * GAP, 0.),
        grain: host.grain,
        layer: host.layer,
        fabric: if job.fabric.is_empty() {
            host.fabric.clone()
        } else {
            job.fabric.to_owned()
        },
    };
    // Each edge of the piece now in one part or (cut) in both, in order along it.
    let names = [
        if a_is_host {
            host.id.clone()
        } else {
            id.clone()
        },
        if a_is_host {
            id.clone()
        } else {
            host.id.clone()
        },
    ];
    let mut parts: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (k, segment) in outline.iter().enumerate() {
        let part = usize::from(!in_a.contains(&k));
        parts.entry(segment.name.clone()).or_default().push(part);
    }
    for sew in &mut d.sews {
        for side in [&mut sew.a, &mut sew.b] {
            *side = side
                .iter()
                .flat_map(|(piece, edge)| match parts.get(edge) {
                    Some(ps) if *piece == host.id => ps
                        .iter()
                        .map(|&k| (names[k].clone(), edge.clone()))
                        .collect::<Vec<_>>(),
                    _ => vec![(piece.clone(), edge.clone())],
                })
                .collect();
        }
    }
    for (one, other) in &mut d.tacks {
        for (piece, point) in [one, other] {
            if *piece == host.id && inside(&cutoff_ring, *point) {
                *piece = id.clone();
            }
        }
    }
    d.pieces[i].outline = kept;
    // After the piece and the panels already cut from it.
    let mut at = i + 1;
    while at < d.pieces.len() && of_base(&d.pieces[at], base) {
        at += 1;
    }
    d.pieces.insert(at, panel);
    d.sew(
        &id,
        vec![(host.id.clone(), chord.clone())],
        vec![(id.clone(), chord)],
        true,
        false,
    );
    Ok(id)
}
