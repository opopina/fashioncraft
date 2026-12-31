//! Underwear and swimwear: boxer briefs, briefs (panties, a bikini bottom), a bralette (a bikini
//! top) and a bikini, the bralette and the briefs drafted as one set. Each is cut from a stretch
//! knit smaller than the body (negative ease, as a bodysuit), with no darts.
//!
//! - **Briefs** (adapted from FreeSewing `uma` and `umbra`, MIT): a front and a back from a low
//!   waist line to the crotch, sewn at short side seams, their leg openings curved from the side
//!   seam down to a crotch gusset sewn across between them. `leg_cut` sets how high the openings
//!   rise at the side, as a bodysuit's. A `contoured` or `full` pouch (umbra's `bulge`) splits
//!   the front into a pouch and two side fronts, as boxer briefs' below.
//! - **Boxer briefs** (adapted from FreeSewing `bruce`, MIT): a back cut in one with the backs of
//!   both legs; two side fronts with the fronts of the legs; a crotch gusset whose sides are
//!   sewn to the side fronts' inner edges (bruce's "inset" seam, which runs on down the gusset)
//!   and whose back is sewn to the back; and a waistband. With `pouch: flat` the two side fronts
//!   meet down a straight centre-front seam. With `contoured` or `full` a pouch (bruce's front)
//!   is set between them: its sides bow outward and the side fronts' edges bow inward by the
//!   same amount, so the two convex edges sewn together stand out in a dome over the groin (the
//!   way a cup is made from gores), exactly as long as each other.
//! - **Bralette** (adapted from FreeSewing `bee`, MIT, a bikini top): two cups on an underbust
//!   band, each cup's base sagging below the straight band edge it is sewn to (a dome again), a
//!   narrow strap cut on at its apex and sewn at the shoulder to a back strap, which is sewn to
//!   the back band (bee ties its cups with cords instead; the band and straps here are sewn).
//!
//! No code was copied from FreeSewing: the constructions above follow its MIT designs' part
//! structure and proportions (a gusset about 6.5 cm wide, the pouch and inset seams, a band and
//! straps), re-expressed for the avatar's measurements. See `THIRD_PARTY_NOTICES.md`.
//!
//! Every piece starts bent half round the body on an elliptical cylinder about the centre line
//! (as a jacket's shell does): the briefs' front and back about the pelvis, the bralette's about
//! the ribcage, each wrap deepened until it clears the avatar by 2 cm and, in front of the
//! groin, an anterior bulge of [`GROIN_BULGE`] too. Right and left are the pattern's, as
//! everywhere in garment_spec: `front-right` covers the wearer's left.
use super::outerwear::{band, chain_length, sew_flat, sew_pair};
use super::{
    Body, BriefStyle, Draft, GarmentSpec, LegCut, Piece, Pouch, Seg, UnderwearStyle, curved,
    mirror_path, seg, style, symmetric,
};
use crate::garment::template::PanelWrap;
use glam::{DVec2, DVec3};

/// How far apart neighbouring pieces start in the same wrap, metres.
const GAP: f64 = 0.004;
/// How far from the avatar a wrapped piece starts, metres.
const CLEARANCE: f64 = 0.02;
/// How far beside the body's sides the wraps' sides are, metres.
const SIDE_CLEARANCE: f64 = 0.025;
/// How much longer than a piece's half width the quarter of its wrap is.
const WRAP_SPARE: f64 = 0.02;
/// How far above its waist line underwear starts, on a 1.75 m body. Nothing hangs it from the
/// shoulders: its seams close within a tenth of a simulated second, as it falls. Started at its
/// waist line, the briefs' waist landed 5–6 cm lower on the hip; started 8 cm higher, 4.6 cm
/// lower, above the hip's widest girth, and boxer briefs' waistband within 3 cm of its line.
/// 15 cm made boxer briefs fall faster and further, over the hip.
const START_LIFT: f64 = 0.08;
/// The anterior groin bulge a front piece starts clear of, metres: a male body's, which the
/// mannequin and the avatars made from it do not model.
pub(super) const GROIN_BULGE: f64 = 0.025;

/// The ease of each girth by fabric: a stretch knit is cut 6 % under the body (as a
/// bodysuit), a jersey to it, a woven 4 % over it.
fn ease(fabric: &str) -> f64 {
    match fabric {
        "stretch" => super::bodysuit::STRETCH_EASE,
        "jersey" => 0.,
        _ => 0.04,
    }
}

/// Drafts the underwear `style` into `d`.
pub(super) fn draft(
    d: &mut Draft,
    spec: &GarmentSpec,
    body: &Body,
    vertices: Option<&[DVec3]>,
    fabric: &str,
) -> Result<(), String> {
    if !spec.style_cuts.is_empty() {
        return Err(
            "style_cuts are drawn on dresses, tops, skirts and bodysuits: leave them out of \
             underwear"
                .into(),
        );
    }
    let style = spec.underwear.unwrap_or_default();
    let pouch = spec.pouch.unwrap_or(match style {
        UnderwearStyle::BoxerBriefs => Pouch::Contoured,
        _ => Pouch::Flat,
    });
    let e = ease(fabric);
    match style {
        UnderwearStyle::BoxerBriefs => {
            if spec.leg_cut.is_some() {
                d.notes.push(
                    "leg_cut is for briefs and bodysuits: boxer briefs have legs, left out".into(),
                );
            }
            bottom(
                d,
                body,
                vertices,
                e,
                true,
                pouch,
                LegCut::Classic,
                BriefStyle::Hipster,
                None,
            )?;
        }
        UnderwearStyle::Briefs => {
            let brief = spec.brief.unwrap_or_default();
            let legs = matches!(brief, BriefStyle::BoyShorts | BriefStyle::FrenchKnickers);
            bottom(
                d,
                body,
                vertices,
                e,
                legs,
                pouch,
                spec.leg_cut.unwrap_or(match brief {
                    BriefStyle::Classic => LegCut::Low,
                    BriefStyle::Bikini => LegCut::High,
                    _ => LegCut::Classic,
                }),
                brief,
                None,
            )?;
        }
        UnderwearStyle::Bralette => {
            if spec.pouch.is_some() || spec.leg_cut.is_some() {
                d.notes.push(
                    "A bralette has no pouch or leg openings: pouch and leg_cut left out".into(),
                );
            }
            bralette(d, body, vertices, e)?;
        }
        UnderwearStyle::Girdle => {
            if spec.pouch.is_some() || spec.leg_cut.is_some() {
                d.notes.push(
                    "A girdle has no pouch or leg openings: pouch and leg_cut left out".into(),
                );
            }
            super::lingerie::girdle(d, spec, body, vertices)?;
        }
        UnderwearStyle::Bra => {
            if spec.pouch.is_some() || spec.leg_cut.is_some() {
                d.notes
                    .push("A bra has no pouch or leg openings: pouch and leg_cut left out".into());
            }
            super::lingerie::bra(d, spec, body, vertices, e)?;
        }
        UnderwearStyle::Bikini => {
            bralette(d, body, vertices, e)?;
            bottom(
                d,
                body,
                vertices,
                e,
                false,
                pouch,
                spec.leg_cut.unwrap_or_default(),
                spec.brief.unwrap_or_default(),
                None,
            )?;
        }
    }
    d.built.push(match fabric {
        "stretch" => format!(
            "cut {:.0} % under the body's girths, no darts: the stretch knit shapes it",
            -e * 100.
        ),
        "jersey" => "cut to the body's girths, no darts: the knit shapes it".into(),
        _ => "cut 4 % over the body's girths from a woven".into(),
    });
    Ok(())
}

/// A quarter of the ellipse of half width `a` and depth `b`, by its arc length.
fn quarter(a: f64, b: f64) -> f64 {
    let n = 256;
    let h = std::f64::consts::FRAC_PI_2 / f64::from(n);
    (0..n)
        .map(|i| {
            let t = (f64::from(i) + 0.5) * h;
            (a * a * t.cos().powi(2) + b * b * t.sin().powi(2)).sqrt() * h
        })
        .sum()
}

/// Whether `p` lies inside the closed polygon `ring`.
fn inside(ring: &[DVec2], p: DVec2) -> bool {
    let n = ring.len();
    (0..n)
        .filter(|&i| {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x)
        })
        .count()
        % 2
        == 1
}

/// The outline of a piece and a 2 cm grid over its inside, in its frame.
pub(super) fn samples(outline: &[Seg]) -> Vec<DVec2> {
    samples_at(outline, 0.02)
}

/// The outline of a piece and a grid of `step` over its inside, in its frame.
pub(super) fn samples_at(outline: &[Seg], step: f64) -> Vec<DVec2> {
    let ring = style::ring(outline);
    let (lo, hi) = ring.iter().fold(
        (DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY)),
        |(l, h), p| (l.min(*p), h.max(*p)),
    );
    let (nx, ny) = (
        ((hi.x - lo.x) / step).ceil() as usize,
        ((hi.y - lo.y) / step).ceil() as usize,
    );
    let mut out = ring.clone();
    for i in 0..=nx {
        for j in 0..=ny {
            let p = lo + DVec2::new(i as f64 * step, j as f64 * step);
            if inside(&ring, p) {
                out.push(p);
            }
        }
    }
    out
}

/// Pieces that start wrapped together half round the body, front and back, between heights
/// `lo` and `hi` (world). `side` is how far the body reaches to either side there (arms left
/// out) when the avatar's vertices are unknown or as the limit of what counts as its trunk.
pub(super) struct Wrap<'a> {
    pub(super) front: &'a [&'a str],
    pub(super) back: &'a [&'a str],
    pub(super) lo: f64,
    pub(super) hi: f64,
    /// Only vertices within this distance of the centre line count as the body's trunk (the
    /// hands and arms beyond it are left out of the wrap's width).
    pub(super) trunk: f64,
    /// The trunk's half width without vertices.
    pub(super) side: f64,
    /// Heights (world) between which the front starts clear of a groin bulge too.
    pub(super) bulge: Option<[f64; 2]>,
}

/// Bends each piece of `w` round the body: front and back on half an elliptical cylinder each
/// about the centre line, meeting at the sides; each half deepened until a quarter of it is
/// longer than its pieces' half widths and every point of them starts [`CLEARANCE`] clear of
/// the avatar's vertices (and of a groin bulge in front).
pub(super) fn wrap(
    d: &mut Draft,
    body: &Body,
    vertices: Option<&[DVec3]>,
    w: &Wrap,
) -> Result<(), String> {
    let v = vertices.unwrap_or_default();
    let trunk: Vec<DVec3> = v
        .iter()
        .filter(|p| p.y >= w.lo && p.y <= w.hi && p.x.abs() < w.trunk)
        .copied()
        .collect();
    let half = trunk
        .iter()
        .map(|p| p.x.abs())
        .fold(f64::NEG_INFINITY, f64::max);
    let a = if half.is_finite() { half } else { w.side } + SIDE_CLEARANCE;
    let [f, k] = body.z_extent(w.lo, w.hi).unwrap_or(body.torso_z);
    let [f, k] = trunk
        .iter()
        .fold([f, k], |[f, k], p| [f.max(p.z), k.min(p.z)]);
    let zc = (f + k) / 2.;
    // The avatar near the pieces, the bulge added in front of the groin.
    let near: Vec<DVec3> = v
        .iter()
        .filter(|p| p.y > w.lo - 0.08 && p.y < w.hi + 0.08 && p.x.abs() < a + 0.1)
        .map(|p| match w.bulge {
            Some([lo, hi]) if p.y > lo && p.y < hi && p.x.abs() < 0.1 && p.z > zc => {
                *p + DVec3::Z * GROIN_BULGE
            }
            _ => *p,
        })
        .collect();
    let bulge = if w.bulge.is_some() { GROIN_BULGE } else { 0. };
    for (front, ids) in [(true, w.front), (false, w.back)] {
        if ids.is_empty() {
            continue;
        }
        let sign = if front { 1. } else { -1. };
        let wrap_of = |b: f64| PanelWrap {
            axis_x_m: 0.,
            radius_m: sign * b,
            max_angle_degrees: 90.,
            half_width_m: Some(a),
            taper_per_m: None,
        };
        let pieces: Vec<(DVec3, Vec<DVec2>)> = ids
            .iter()
            .map(|id| {
                let p = d.piece(id);
                (p.origin, samples(&p.outline))
            })
            .collect();
        let widest = pieces
            .iter()
            .flat_map(|(o, pts)| pts.iter().map(move |p| (p.x + o.x).abs()))
            .fold(0., f64::max);
        let clear = |b: f64| {
            let wr = wrap_of(b);
            let z = zc + sign * b;
            pieces.iter().all(|(o, pts)| {
                pts.iter().all(|p| {
                    let q = wr.bend(DVec3::new(p.x + o.x, -p.y, 0.));
                    let world = DVec3::new(q.x, o.y + q.y, z + q.z);
                    near.iter()
                        .all(|n| n.distance_squared(world) >= CLEARANCE * CLEARANCE)
                })
            })
        };
        let mut b = if front {
            f + bulge - zc + CLEARANCE
        } else {
            zc - k + CLEARANCE
        }
        .max(0.02);
        while quarter(a, b) < widest + WRAP_SPARE || !clear(b) {
            b += 0.005;
            if b > 1. {
                return Err(
                    "The underwear's pieces could not be started clear of this avatar".into(),
                );
            }
        }
        for id in ids {
            let p = d
                .pieces
                .iter_mut()
                .find(|p| p.id == *id)
                .expect("the compiler names its own pieces");
            p.origin.z = zc + sign * b;
            d.wraps.push((
                (*id).to_owned(),
                PanelWrap {
                    axis_x_m: -p.origin.x,
                    ..wrap_of(b)
                },
            ));
        }
    }
    Ok(())
}

/// The control points of a cubic from `a` to `b` bowed sideways by `bow` at its widest, toward
/// +x when `toward` is positive, its widest point about `at` of the way along.
pub(super) fn bowed(a: DVec2, b: DVec2, toward: f64, bow: f64, at: f64) -> [DVec2; 2] {
    let ch = b - a;
    let mut n = DVec2::new(-ch.y, ch.x).normalize_or_zero();
    if n.x * toward < 0. {
        n = -n;
    }
    // A cubic whose control points stand off by h bows by about 0.75 h.
    let h = bow / 0.75;
    let (t1, t2) = ((at - 0.2).clamp(0.1, 0.6), (at + 0.25).clamp(0.4, 0.95));
    [a + ch * t1 + n * h, a + ch * t2 + n * h]
}

/// `p` mirrored across the line through `a` and `b`.
fn reflect(p: DVec2, a: DVec2, b: DVec2) -> DVec2 {
    let d = (b - a).normalize();
    let q = p - a;
    a + d * (2. * q.dot(d)) - q
}

/// The pouch's right side, from its waist corner `p0` down to the gusset corner `t`, bowed out
/// by `bow`; and the side front's edge along it, from `t` up to `p0`, its mirror image across
/// the chord (so exactly as long), bowed the other way.
fn pouch_curves(p0: DVec2, t: DVec2, bow: f64) -> ([DVec2; 2], [DVec2; 2]) {
    // Widest about 70 % of the way down, over the groin.
    let [c1, c2] = bowed(p0, t, 1., bow, 0.7);
    ([c1, c2], [reflect(c2, p0, t), reflect(c1, p0, t)])
}

/// The heights (world) and widths of a briefs' or boxer briefs' block.
struct Lower {
    /// Where the waist line runs (world y).
    y_w: f64,
    /// A quarter of the girth at the waist line, and at the hip, with ease.
    wq: f64,
    hq: f64,
    /// The back's waist quarter, the same unless the bottom is hung from a hem split unevenly.
    wqb: f64,
    /// The hip, the front's crotch edge and the back's (pattern y, down from the waist line).
    y_hip: f64,
    y_c: f64,
    y_cb: f64,
    /// How much higher the back's centre is at the waist.
    raise: f64,
    /// The gusset: its width at the front and the back, and its length.
    wg: f64,
    wgb: f64,
    lg: f64,
}

impl Lower {
    /// `rise` is how far up from the hip toward the waist the waist line runs.
    fn of(body: &Body, rise: f64, e: f64) -> Result<Self, String> {
        let s = body.scale();
        if body.waist_y < body.hip_y + 0.04
            || body.crotch_y > body.hip_y - 0.04
            || body.crotch_y < body.leg[1].y
        {
            return Err(
                "This avatar's waist, hip and crotch heights do not leave room for underwear"
                    .into(),
            );
        }
        let y_w = body.hip_y + rise * (body.waist_y - body.hip_y);
        // The torso's own girth there: the mannequin's stays near its hip's well above the hip
        // line, and one interpolated between the hip's and the waist's girths was 2–4 % short.
        let girth = body.girth_at(y_w);
        // Below where the legs part, the cloth reaches under the body to the gusset and on to
        // the back: 17.5 cm in all, 2.5 cm of it the front's, 10 cm the gusset's, 5 cm the
        // back's (a bodysuit's crotch, held up by its shoulders, takes 7.5 cm front and back).
        Ok(Self {
            y_w,
            wq: girth * (1. + e) / 4.,
            hq: body.hip * (1. + e) / 4.,
            wqb: girth * (1. + e) / 4.,
            y_hip: y_w - body.hip_y,
            y_c: y_w - body.crotch_y + 0.025 * s,
            y_cb: y_w - body.crotch_y + 0.05 * s,
            raise: 0.03 * s,
            // uma's gusset, a little wider at the back.
            wg: 0.065 * s,
            wgb: 0.075 * s,
            lg: 0.10 * s,
        })
    }
}

/// The pouch's half width at the waist and how far its sides bow, metres; none for a flat
/// front.
fn pouch_shape(pouch: Pouch, s: f64) -> Option<(f64, f64)> {
    match pouch {
        Pouch::Flat => None,
        Pouch::Contoured => Some((0.055 * s, 0.018 * s)),
        Pouch::Full => Some((0.06 * s, 0.03 * s)),
    }
}

/// A bottom hung from a bodice at the hip line (a teddy's cami-knickers): its waist line is
/// the body's hip line, a quarter of it as long as the bodice's hem there, with no waistband
/// and no lift.
pub(super) struct Hung {
    pub(super) waist_quarter: f64,
    /// The back's quarter when it differs from the front's (a corset's hem split between its
    /// front and back gores); the back's side seam is then kept as long as the front's.
    pub(super) back_quarter: Option<f64>,
}

/// Briefs (`boxer` false) or boxer briefs (and, with `boxer`, a woman's boy shorts or French
/// knickers): the pieces, their seams and their wrap. `brief` picks the brief family's rise,
/// legs and back (see [`BriefStyle`]); boxer briefs pass its default. `hung` hangs the bottom
/// from a bodice instead (see [`Hung`]).
#[allow(clippy::too_many_arguments)]
pub(super) fn bottom(
    d: &mut Draft,
    body: &Body,
    vertices: Option<&[DVec3]>,
    e: f64,
    boxer: bool,
    pouch: Pouch,
    leg_cut: LegCut,
    brief: BriefStyle,
    hung: Option<Hung>,
) -> Result<(), String> {
    let s = body.scale();
    // The waist line: low rise, as bruce's (its waist a little over the hip line) and uma's,
    // or where the brief family puts it (the natural waist, 10 cm under it for the bikini
    // brief, 4 cm under it for the thong and tanga, low on the hip for boy shorts).
    let span = body.waist_y - body.hip_y;
    let rise = match brief {
        BriefStyle::Hipster => {
            if boxer {
                0.35
            } else {
                0.45
            }
        }
        BriefStyle::Classic | BriefStyle::FrenchKnickers => 1.,
        BriefStyle::Bikini => (1. - 0.10 * s / span).max(0.3),
        BriefStyle::Thong | BriefStyle::Tanga => (1. - 0.04 * s / span).max(0.4),
        BriefStyle::BoyShorts => 0.6,
    };
    let mut l = Lower::of(body, if hung.is_some() { 0. } else { rise }, e)?;
    if let Some(h) = &hung {
        // The join at the hip line: the waist as long as the bodice's hem, straight across
        // the back, the hip line 2 cm under it so the side seam has a length.
        l.wq = h.waist_quarter;
        l.wqb = h.back_quarter.unwrap_or(h.waist_quarter);
        l.raise = 0.;
        l.y_hip = 0.02 * s;
    }
    // The thong's and tanga's side seams are 2.5 cm long; their backs narrow to a strip.
    let strip = matches!(brief, BriefStyle::Thong | BriefStyle::Tanga);
    // Every piece starts START_LIFT higher than it is drafted to be worn (a hung bottom starts
    // 3 cm under its hem: its ring crosses the bodice's plane toward the
    // sides, and edges that meet there are not a start).
    let top = l.y_w
        + if hung.is_some() {
            -0.03
        } else {
            START_LIFT * s
        };
    let origin = |x: f64| DVec3::new(x, top, 0.);
    let t = DVec2::new(l.wg / 2., l.y_c);
    let shape = pouch_shape(pouch, s);
    // The pouch, from its waist corner down to the gusset; the side fronts' edges along it bow
    // the other way, and start beside it far enough not to overlap it.
    let (p0, shift) = match shape {
        Some((top, bow)) => {
            let p0 = DVec2::new(top, 0.);
            let ch = (t - p0).normalize();
            (p0, (2. * bow + GAP) / ch.y.abs().max(0.3))
        }
        // The flat front's halves start apart, so their centre edges do not touch.
        None => (DVec2::ZERO, GAP),
    };
    let mut front_ids: Vec<&str> = vec!["gusset"];
    let mut back_ids: Vec<&str> = vec!["back"];
    // The side's height and the leg openings (briefs) or the legs (boxer briefs).
    let y_hem;
    if boxer {
        // Legs 9 cm below the crotch, their hems as wide as the thigh there with ease (the
        // mannequin's thigh is 52 cm round 6 cm under the crotch, 0.55 of the hip).
        let y_hem_world = body.crotch_y
            - match brief {
                BriefStyle::BoyShorts => 0.033,
                BriefStyle::FrenchKnickers => 0.05,
                _ => 0.09,
            } * s;
        y_hem = l.y_w - y_hem_world;
        // French knickers are slashed and spread from the leg openings: a third wider.
        let leg = 0.56 * body.hip * (1. + e) / 2.
            * if brief == BriefStyle::FrenchKnickers {
                1.35
            } else {
                1.
            };
        // The front's inner edge runs down the gusset's side and on down the inner thigh as far
        // as the back's does from its crotch.
        let tp = DVec2::new(l.wgb / 2., l.y_c + l.lg);
        let b = DVec2::new(l.wgb / 2., l.y_cb);
        let down = DVec2::new(0.01 * s, (body.crotch_y - y_hem_world).max(0.04 * s));
        let (i_f, i_b) = (tp + down, b + down);
        let out_x = |inner: DVec2| {
            let dy = inner.y - y_hem;
            inner.x + (leg * leg - dy * dy).max((0.6 * leg).powi(2)).sqrt()
        };
        let x_o = out_x(i_f).max(out_x(i_b)).max(l.hq);
        let o = DVec2::new(x_o, y_hem);
        let mut right = vec![
            seg(if shape.is_some() { p0.x } else { 0. }, 0., "waist"),
            seg(l.wq, 0., "side"),
            seg(l.hq, l.y_hip, "outseam"),
            seg(o.x, o.y, "hem"),
            seg(i_f.x, i_f.y, "inseam"),
            seg(tp.x, tp.y, "gusset-side"),
        ];
        match shape {
            None => {
                right.push(seg(t.x, t.y, "gusset-front"));
                right.push(seg(0., t.y, "centre"));
            }
            Some((_, bow)) => {
                // The side front's edge bows the other way from the pouch's, into the pouch.
                let (_, [c1, c2]) = pouch_curves(p0, t, bow);
                right.push(curved(t, "pouch", c1, c2));
            }
        }
        let left = mirror_path(&right, right[0].at);
        d.pieces.push(Piece::new(
            "front-right",
            "front right (side front and leg)",
            right,
            origin(shift),
        ));
        d.pieces.push(Piece::new(
            "front-left",
            "front left (side front and leg)",
            left,
            origin(-shift),
        ));
        let back = vec![
            seg(0., -l.raise, "waist-right"),
            seg(l.wq, 0., "side-right"),
            seg(l.hq, l.y_hip, "outseam-right"),
            seg(o.x, o.y, "hem-right"),
            seg(i_b.x, i_b.y, "inseam-right"),
        ];
        let mut outline = back.clone();
        outline.push(seg(b.x, b.y, "crotch"));
        outline.extend(mirror_path(&back, b));
        d.pieces.push(Piece::new(
            "back",
            "back and backs of the legs",
            outline,
            origin(0.),
        ));
        front_ids.extend(["front-right", "front-left"]);
    } else {
        let leg_top = match leg_cut {
            LegCut::Classic => body.hip_y,
            LegCut::High => body.hip_y + 0.5 * (l.y_w - body.hip_y),
            LegCut::Low => body.hip_y - 0.35 * (body.hip_y - body.crotch_y),
        };
        let y_lt = if strip {
            0.025 * s
        } else {
            (l.y_w - leg_top).max(0.035 * s)
        };
        y_hem = l.y_c;
        let side_x = if y_lt >= l.y_hip {
            l.hq
        } else {
            l.wq + (l.hq - l.wq) * y_lt / l.y_hip
        };
        let outer = DVec2::new(side_x, y_lt);
        // The back's side point: the same, or, with a back quarter of its own, as far along
        // its side seam as the front's is along the front's.
        let outer_b = if l.wqb == l.wq {
            outer
        } else {
            let len = DVec2::new(outer.x - l.wq, y_lt).length();
            DVec2::new(l.wqb + (len * len - y_lt * y_lt).max(0.).sqrt(), y_lt)
        };
        // The leg openings, as a bodysuit's: scooped in on the front along the crease of the
        // leg, fuller on the back over the seat, both arriving steeply at the gusset.
        let leg_curve = |end: DVec2, front: bool| {
            let outer = if front { outer } else { outer_b };
            let (dx, h) = (outer.x - end.x, end.y - outer.y);
            if front {
                [
                    DVec2::new(outer.x - 0.45 * dx, outer.y + 0.25 * h),
                    DVec2::new(end.x + 0.12 * dx, end.y - 0.45 * h),
                ]
            } else {
                [
                    DVec2::new(outer.x - 0.15 * dx, outer.y + 0.45 * h),
                    DVec2::new(end.x + 0.30 * dx, end.y - 0.15 * h),
                ]
            }
        };
        let [c1, c2] = leg_curve(t, true);
        match shape {
            None => {
                let right = vec![
                    seg(0., 0., "waist-right"),
                    seg(l.wq, 0., "side-right"),
                    curved(outer, "leg-right", c1, c2),
                ];
                let mut outline = right.clone();
                outline.push(seg(t.x, t.y, "crotch"));
                outline.extend(mirror_path(&right, t));
                d.pieces
                    .push(Piece::new("front", "front", outline, origin(0.)));
                front_ids.push("front");
            }
            Some((_, bow)) => {
                let (_, [p1, p2]) = pouch_curves(p0, t, bow);
                let right = vec![
                    seg(p0.x, 0., "waist"),
                    seg(l.wq, 0., "side"),
                    curved(outer, "leg", c1, c2),
                    curved(t, "pouch", p1, p2),
                ];
                let left = mirror_path(&right, right[0].at);
                d.pieces.push(Piece::new(
                    "front-right",
                    "front right (side front)",
                    right,
                    origin(shift),
                ));
                d.pieces.push(Piece::new(
                    "front-left",
                    "front left (side front)",
                    left,
                    origin(-shift),
                ));
                front_ids.extend(["front-right", "front-left"]);
            }
        }
        let b = DVec2::new(l.wgb / 2., l.y_cb);
        let [c1, c2] = leg_curve(b, false);
        let mut back = vec![
            seg(0., -l.raise, "waist-right"),
            seg(l.wqb, 0., "side-right"),
        ];
        let outer = outer_b;
        match brief {
            // A V-shaped strip: from the side seam's end the edge runs in almost along the
            // waist, then turns down to the crotch, hollowing the back to a narrowing V.
            BriefStyle::Thong => {
                let (dx, dy) = (outer.x - b.x, b.y - outer.y);
                back.push(curved(
                    outer,
                    "leg-right",
                    DVec2::new(outer.x - 0.75 * dx, outer.y + 0.03 * dy),
                    DVec2::new(b.x + 0.05 * dx, b.y - 0.45 * dy),
                ));
            }
            // A T: the waist's band as deep as the side seam, and a strip of the crotch's
            // width down from it.
            BriefStyle::Tanga => {
                back.push(seg(outer.x, outer.y, "leg-right"));
                back.push(seg(b.x, outer.y, "strip-right"));
            }
            _ => back.push(curved(outer, "leg-right", c1, c2)),
        }
        let mut outline = back.clone();
        outline.push(seg(b.x, b.y, "crotch"));
        outline.extend(mirror_path(&back, b));
        d.pieces
            .push(Piece::new("back", "back", outline, origin(0.)));
    }
    if let Some((_, bow)) = shape {
        // The pouch's sides bow out (on its right half toward +x) as far as the side fronts'
        // bow in.
        let ([c1, c2], _) = pouch_curves(p0, t, bow);
        let right = vec![
            seg(0., 0., "waist-right"),
            curved(p0, "pouch-right", c1, c2),
        ];
        let mut outline = right.clone();
        outline.push(seg(t.x, t.y, "crotch"));
        outline.extend(mirror_path(&right, t));
        d.pieces
            .push(Piece::new("pouch", "pouch", outline, origin(0.)));
        front_ids.push("pouch");
    }
    // The gusset, under the front's crotch edge, its sides free (briefs: part of the leg
    // openings) or sewn to the side fronts' inner edges (boxer briefs).
    let sides = if boxer {
        ["side-right", "side-left"]
    } else {
        ["leg-right", "leg-left"]
    };
    d.pieces.push(Piece::new(
        "gusset",
        "crotch gusset",
        vec![
            seg(-l.wg / 2., 0., "front"),
            seg(l.wg / 2., 0., sides[0]),
            seg(l.wgb / 2., l.lg, "back"),
            seg(-l.wgb / 2., l.lg, sides[1]),
        ],
        DVec3::new(0., top - l.y_c - GAP, 0.),
    ));

    // Seams.
    let side_fronts = d.pieces.iter().any(|p| p.id == "front-right");
    for side in ["right", "left"] {
        let f = format!("front-{side}");
        let (edge, back_edge) = if side_fronts {
            ("side".to_owned(), format!("side-{side}"))
        } else {
            (format!("side-{side}"), format!("side-{side}"))
        };
        let host = if side_fronts { f.as_str() } else { "front" };
        sew_pair(d, &format!("side-{side}"), host, "back", &edge, &back_edge);
        if boxer {
            sew_pair(
                d,
                &format!("outseam-{side}"),
                &f,
                "back",
                "outseam",
                &format!("outseam-{side}"),
            );
            sew_pair(
                d,
                &format!("inseam-{side}"),
                &f,
                "back",
                "inseam",
                &format!("inseam-{side}"),
            );
            sew_pair(
                d,
                &format!("gusset-{side}"),
                &f,
                "gusset",
                "gusset-side",
                &format!("side-{side}"),
            );
        }
        if shape.is_some() {
            sew_pair(
                d,
                &format!("pouch-{side}"),
                &f,
                "pouch",
                "pouch",
                &format!("pouch-{side}"),
            );
        }
    }
    let r = |p: &str, e: &str| (p.to_owned(), e.to_owned());
    let front_crotch = if shape.is_some() {
        vec![r("pouch", "crotch")]
    } else if boxer {
        vec![
            r("front-right", "gusset-front"),
            r("front-left", "gusset-front"),
        ]
    } else {
        vec![r("front", "crotch")]
    };
    sew_flat(
        d,
        "gusset-front",
        front_crotch,
        vec![r("gusset", "front")],
        false,
    );
    // Sewn as stiffly as a bodysuit's crotch: it holds the briefs down.
    sew_pair(d, "crotch", "gusset", "back", "back", "crotch");
    if boxer && shape.is_none() {
        sew_pair(
            d,
            "centre-front",
            "front-right",
            "front-left",
            "centre",
            "centre",
        );
    }
    let waistband = boxer && hung.is_none();
    if waistband {
        // A waistband front and back, as long as the waist it is sewn to, interfaced as a
        // trousers' is: waistband elastic is much stiffer than the knit. Cut from the knit
        // alone, the closed waist slid steadily down (17 cm/s) over the hip to the crotch, its
        // hoop tension too small for friction to hold the garment; stiff, it stops where the
        // body's girth is its length.
        let depth = 0.035 * s;
        let front_waist: Vec<(String, String)> = if shape.is_some() {
            vec![
                r("front-left", "waist"),
                r("pouch", "waist-left"),
                r("pouch", "waist-right"),
                r("front-right", "waist"),
            ]
        } else {
            vec![r("front-left", "waist"), r("front-right", "waist")]
        };
        let back_waist = vec![r("back", "waist-left"), r("back", "waist-right")];
        for (part, host, top) in [
            ("front", front_waist, -(depth + GAP)),
            ("back", back_waist, -(l.raise + depth + GAP)),
        ] {
            let id = format!("waistband-{part}");
            let len = chain_length(d, &host);
            d.pieces.push(Piece::new(
                &id,
                &format!("waistband {part}"),
                band(
                    -len / 2.,
                    len / 2.,
                    top,
                    depth,
                    false,
                    ["end-minus", "end-plus"],
                ),
                origin(0.),
            ));
            sew_flat(
                d,
                &format!("{id}-attach"),
                host,
                vec![(id.clone(), "attach".into())],
                false,
            );
            if part == "front" {
                front_ids.push("waistband-front");
            } else {
                back_ids.push("waistband-back");
            }
        }
        for end in ["end-plus", "end-minus"] {
            sew_pair(
                d,
                &format!("elastic-{end}"),
                "waistband-front",
                "waistband-back",
                end,
                end,
            );
        }
    }
    let lowest = d
        .pieces
        .iter()
        .filter(|p| front_ids.contains(&p.id.as_str()) || back_ids.contains(&p.id.as_str()))
        .flat_map(|p| p.outline.iter().map(move |q| p.origin.y - q.at.y))
        .fold(f64::INFINITY, f64::min);
    wrap(
        d,
        body,
        vertices,
        &Wrap {
            front: &front_ids,
            back: &back_ids,
            lo: lowest.min(body.crotch_y - 0.1 * s),
            hi: top + 0.06 * s,
            trunk: body.leg[0].x + 0.16 * s,
            side: body.leg[0].x + 0.1 * s,
            bulge: Some([body.crotch_y - 0.03 * s, body.crotch_y + 0.16 * s]),
        },
    )?;
    let what = match (boxer, shape) {
        (true, None) if brief == BriefStyle::BoyShorts => "boy shorts: a flat centre-front seam",
        (true, None) if brief == BriefStyle::FrenchKnickers => {
            "French knickers: a flat centre-front seam, the legs flared"
        }
        (true, None) => "boxer briefs: a flat centre-front seam",
        (true, Some(_)) if pouch == Pouch::Full => "boxer briefs: a full pouch set in",
        (true, Some(_)) => "boxer briefs: a contoured pouch set in",
        (false, None) => "briefs: a plain front",
        (false, Some(_)) if pouch == Pouch::Full => "briefs: a full pouch set in",
        (false, Some(_)) => "briefs: a contoured pouch set in",
    };
    d.built.push(format!(
        "{what}, a {:.1} cm crotch gusset, {}",
        l.wg * 100.,
        if waistband {
            format!(
                "legs {:.0} cm below the crotch and an elastic waistband {:.0} cm round",
                (y_hem - (l.y_w - body.crotch_y)) * 100.,
                l.wq * 400.
            )
        } else if boxer {
            format!(
                "legs {:.0} cm below the crotch, hung from the hip line",
                (y_hem - (l.y_w - body.crotch_y)) * 100.
            )
        } else {
            format!(
                "{}{} leg openings",
                match brief {
                    BriefStyle::Hipster => "low-rise, ",
                    BriefStyle::Classic => "at the waist, ",
                    BriefStyle::Bikini => "bikini, ",
                    BriefStyle::Thong => "a thong: a V strip behind, ",
                    BriefStyle::Tanga => "a tanga: a T strip behind, ",
                    _ => "",
                },
                match leg_cut {
                    LegCut::Low => "low",
                    LegCut::Classic => "classic",
                    LegCut::High => "high-cut",
                }
            )
        }
    ));
    Ok(())
}

/// The bralette: two cups on an underbust band, straps cut on at the cups' apexes and sewn at
/// the shoulders to back straps, which are sewn to the back band.
fn bralette(d: &mut Draft, body: &Body, vertices: Option<&[DVec3]>, e: f64) -> Result<(), String> {
    let s = body.scale();
    let frame = |y: f64| body.shoulder_y - y;
    let shoulder = (body.shoulders + 0.03) / 2.;
    let neck = (0.08 * shoulder / 0.22).min(shoulder - 0.04);
    let x_s = neck + 0.4 * (shoulder - neck);
    let w_s = 0.022 * s;
    let under_bust = body.bust_y - 0.075 * s;
    let y_ub = frame(under_bust);
    // The apex 9 cm over the bust point: the check wants the cloth 5 cm over it beside it.
    let y_apex = frame(body.bust_y + 0.09 * s);
    if y_apex < 0.04 || y_ub < y_apex + 0.08 {
        return Err("This avatar's bust is too close to its shoulders for a bralette".into());
    }
    let q = body.girth_at(under_bust) * (1. + e) / 4.;
    if q < x_s + w_s {
        return Err("This avatar's underbust is too narrow for a bralette's straps".into());
    }
    let depth = 0.035 * s;
    // Each cup's base sags under the straight band edge it is sewn to: two convex edges sewn
    // together stand out as a dome. Its chord is as much narrower than the band's half as it
    // takes for the sagging curve to be as long; the band's half is then made exactly as long
    // as the curve, measured as the template measures it (flattened).
    let sag = 0.02 * s;
    let h = sag / 0.75;
    let base = |chord: f64| {
        let (a, b) = (DVec2::new(chord / 2., 0.), DVec2::new(-chord / 2., 0.));
        [
            a,
            a + DVec2::new(-chord / 3., h),
            b + DVec2::new(chord / 3., h),
            b,
        ]
    };
    let length = |p: [DVec2; 4]| -> Result<f64, String> {
        Ok(
            crate::garment::curves::flatten(p, crate::garment::curves::FLATNESS_M)?
                .windows(2)
                .map(|w| w[0].distance(w[1]))
                .sum(),
        )
    };
    let (mut lo, mut hi) = (0.5 * q, q);
    for _ in 0..50 {
        let mid = (lo + hi) / 2.;
        if length(base(mid))? > q {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    let chord = (lo + hi) / 2.;
    let xc = q / 2.;
    let (bl, br) = (
        DVec2::new(xc - chord / 2., y_ub),
        DVec2::new(xc + chord / 2., y_ub),
    );
    let [_, c1, c2, _] = base(chord);
    let (c1, c2) = (c1 + DVec2::new(xc, y_ub), c2 + DVec2::new(xc, y_ub));
    let q = length([br, c1, c2, bl])?;
    let (ai, ao) = (
        DVec2::new(x_s - w_s / 2., y_apex),
        DVec2::new(x_s + w_s / 2., y_apex),
    );
    if !(bl.x < ai.x && ao.x < br.x) {
        return Err("This avatar's straps would fall outside its cups".into());
    }
    let (dx, dy) = (br.x - ao.x, br.y - ao.y);
    let (nx, ny) = (ai.x - bl.x, bl.y - ai.y);
    let cup = vec![
        seg(ai.x, 0., "shoulder"),
        seg(ao.x, 0., "strap-outer"),
        // The armhole scooped toward the strap.
        curved(
            ao,
            "armhole",
            DVec2::new(ao.x + 0.15 * dx, ao.y + 0.55 * dy),
            DVec2::new(br.x - 0.05 * dx, br.y - 0.35 * dy),
        ),
        curved(br, "base", c1, c2),
        // The neckline rises steeply from the band, then runs across to the strap: the cup
        // covers the bust toward the middle (curved in from the base to the strap, it reached
        // only 1 cm over the bust point 3 cm toward the middle).
        curved(
            bl,
            "neckline",
            DVec2::new(bl.x + 0.15 * nx, ai.y + 0.25 * ny),
            DVec2::new(ai.x - 0.55 * nx, ai.y),
        ),
        seg(ai.x, ai.y, "strap-inner"),
    ];
    let y_bt = y_ub + sag + GAP;
    let y_bb = y_bt + depth;
    let at = |x: f64| DVec3::new(x, body.shoulder_y, 0.);
    let cup_left = mirror_path(&cup, cup[0].at);
    d.pieces
        .push(Piece::new("cup-right", "cup right", cup, at(0.)));
    d.pieces
        .push(Piece::new("cup-left", "cup left", cup_left, at(0.)));
    d.pieces.push(Piece::new(
        "band-front",
        "underbust band front",
        symmetric(
            vec![
                seg(0., y_bt, "cup-right"),
                seg(q, y_bt, "side-right"),
                seg(q, y_bb, "bottom-right"),
            ],
            DVec2::new(0., y_bb),
        ),
        at(0.),
    ));
    d.pieces.push(Piece::new(
        "band-back",
        "underbust band back",
        symmetric(
            vec![
                seg(0., y_bt, "top-right"),
                seg(ai.x, y_bt, "strap-right"),
                seg(ao.x, y_bt, "top-side-right"),
                seg(q, y_bt, "side-right"),
                seg(q, y_bb, "bottom-right"),
            ],
            DVec2::new(0., y_bb),
        ),
        at(0.),
    ));
    // The back straps 2 cm longer than the shoulder line's drop to the band: over the shoulder
    // a strap loses length going round it.
    let extra = 0.02 * s;
    let strap = vec![
        seg(ai.x, -extra, "shoulder"),
        seg(ao.x, -extra, "outer"),
        seg(ao.x, y_bt - GAP, "base"),
        seg(ai.x, y_bt - GAP, "inner"),
    ];
    let strap_left = mirror_path(&strap, strap[0].at);
    d.pieces
        .push(Piece::new("strap-right", "strap right", strap, at(0.)));
    d.pieces
        .push(Piece::new("strap-left", "strap left", strap_left, at(0.)));
    for side in ["right", "left"] {
        let (c, st) = (format!("cup-{side}"), format!("strap-{side}"));
        sew_pair(d, &c, &c, "band-front", "base", &format!("cup-{side}"));
        sew_pair(
            d,
            &format!("band-{side}"),
            "band-front",
            "band-back",
            &format!("side-{side}"),
            &format!("side-{side}"),
        );
        sew_pair(
            d,
            &format!("shoulder-{side}"),
            &c,
            &st,
            "shoulder",
            "shoulder",
        );
        sew_pair(
            d,
            &format!("strap-{side}-back"),
            &st,
            "band-back",
            "base",
            &format!("strap-{side}"),
        );
    }
    wrap(
        d,
        body,
        vertices,
        &Wrap {
            front: &["cup-right", "cup-left", "band-front"],
            back: &["band-back", "strap-right", "strap-left"],
            lo: body.shoulder_y - y_bb - 0.02,
            hi: body.shoulder_y + 0.03,
            trunk: body.arms[0][0].x.abs().min(body.arms[1][0].x.abs()),
            side: body.arms[0][0].x.abs().min(body.arms[1][0].x.abs()),
            bulge: None,
        },
    )?;
    d.built.push(format!(
        "a bralette: two cups on a {:.0} cm underbust band, {:.1} cm straps sewn at the \
         shoulders to the back band",
        q * 400.,
        w_s * 100.
    ));
    Ok(())
}
