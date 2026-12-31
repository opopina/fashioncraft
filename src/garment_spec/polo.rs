//! Polos and shirts: a top's block (bodice front and back, set-in sleeves) finished at the
//! centre front, the neckline and the sleeves' hems by operators of their own.
//!
//! - **Front openings.** A placket is a slit cut down the centre front from the neckline,
//!   `width` wide and `depth` deep. An over placket (`placket-over`, a layer out) is sewn to the
//!   slit's right edge (the wearer's left) and an under placket (`placket-under`) to its left
//!   edge; both are as wide as the slit, so they overlap all along it, the over one in front.
//!   The under placket's foot is sewn to the slit's foot and the over one's corners are tacked
//!   to it there (a box tack). A buttoned front (`single_breasted`) is the same slit run down to
//!   the hem: the front comes apart into two halves, each with its placket. Buttons are sewn on
//!   the under placket and buttonholes cut in the over one at the same points, each pair
//!   fastened by a tack, as the fasten command fastens them.
//! - **Collars.** A polo's ribbed collar (`polo_rib`) is one piece as long as the neckline
//!   from placket to placket, its stand next to the neckline and its fall above it, with an
//!   internal roll line between them carrying a fold ([`LineFold`]) that turns the fall down
//!   over the outside of the stand. A shirt's collar (`shirt_collar`) is a stand sewn to the
//!   neckline and a fall sewn to the stand's top along the roll seam, which carries the same
//!   fold ([`SeamFold`]). Both start as an upright ring round the neck, clear of it, the fold
//!   left to the simulation: the start is unfolded, the crease's rest angle turns it.
//! - **Tipping.** Contrast stripes along the collar's and cuffs' outer edges are strips of
//!   their own, cut from the garment's fabric in their own colour and sewn between the parts of
//!   the rib on either side of them, each a few millimetres apart from its neighbours at the
//!   start.
//!
//! The proportions are textbook polo and shirt making (a 2–2.5 cm stand under a 4.5–6 cm fall,
//! a 13 cm placket 3 cm wide with two buttons); nothing was taken from any program's code or
//! data.
use super::outerwear::{BAND_GAP, chain_length, cuff_on};
use super::{
    Block, Body, Collar, Cuffs, Draft, DraftTrim, FrontOpening, GarmentSpec, LAYER_GAP, Piece,
    PlacketSpec, Seg, Straps, TippingStripe, add_sleeves, seg,
};
use crate::garment::{
    domain::InternalLine,
    template::{LineFold, PanelWrap, Placement, SeamFold},
    trims::TrimKind,
};
use glam::{DVec2, DVec3};

/// A polo collar's stand and fall, metres (on a 1.75 m body).
const POLO_STAND: f64 = 0.022;
const POLO_FALL: f64 = 0.050;
/// A shirt collar's stand and fall, metres.
const SHIRT_STAND: f64 = 0.030;
const SHIRT_FALL: f64 = 0.045;
/// The roll's fold: the fall turned down over the outside of the stand, 30° from flat
/// against it, resting over the shoulders. Above 180° a crease folds away from the side the
/// faces' normal points to, which on a collar wrapped round the neck is its inside.
pub(super) const ROLL_FOLD_ANGLE: f64 = 330.;
const POLO_ROLL_STRENGTH: f64 = 5.;
const SHIRT_ROLL_STRENGTH: f64 = 12.;
/// How far a collar starts from the avatar, metres.
const COLLAR_CLEARANCE: f64 = 0.012;
/// How far apart a band's tipping strips start, metres.
const TIP_GAP: f64 = 0.003;
/// The narrowest strip a band's tipping is cut into, mm: a stripe, or the rib between it and
/// the edge or the next stripe. Strips 4 mm wide sewn side by side shook (up to 1.8 m/s after
/// 2 s on the CPU) and dragged a polo's sleeves up to the shoulders; 8 mm ones settled.
pub(super) const MIN_STRIP_MM: f64 = 8.;
/// How much longer a polo collar's free edge is than its neckline edge: the fall turned down
/// over the stand lies round the neck's base, wider than the neckline (cut straight, the
/// collar was stretched 12.5 % across half of it).
const POLO_FLARE: f64 = 0.10;
/// A rib cuff's rest fit factor round the forearm (`round / CUFF_SNUG`): OGC's 3 mm contact
/// barrier adds ~1.9 cm round the forearm, so leaving ~3 % ease keeps cuff strain under 10 %.
const CUFF_SNUG: f64 = 0.97;
/// Buttons and buttonholes, metres.
const BUTTON: f64 = 0.011;
const BUTTONHOLE_WIDTH: f64 = 0.003;

/// What a polo's front opening cut: whether it runs to the hem, and half its width.
pub(super) struct Opening {
    pub full: bool,
    pub half: f64,
}

/// A polo: the front opened, the sleeves with their cuffs, the collar, the tipping. The
/// bodice is drafted already.
#[allow(clippy::too_many_arguments)]
pub(super) fn finish_polo(
    d: &mut Draft,
    spec: &GarmentSpec,
    body: &Body,
    b: &Block,
    sleeve_width: f64,
    vertices: Option<&[DVec3]>,
    knit: bool,
) -> Result<(), String> {
    let s = body.scale();
    check_stripes(&spec.tipping_stripes)?;
    let opening_kind = spec.front_opening.unwrap_or(FrontOpening::Placket);
    let opening = match opening_kind {
        FrontOpening::Closed => None,
        FrontOpening::Placket | FrontOpening::SingleBreasted => Some(open_front(
            d,
            opening_kind == FrontOpening::SingleBreasted,
            spec.placket.unwrap_or_default(),
            s,
        )?),
        _ => {
            return Err(
                "A polo's front is placket (a buttoned slit), single_breasted (buttoned to the \
                 hem) or closed"
                    .into(),
            );
        }
    };
    if opening.is_none() && spec.placket.is_some() {
        d.notes
            .push("A closed front has no placket: placket was left out".into());
    }
    let stripes = &spec.tipping_stripes;
    let tip_drop = stripes.len() as f64 * 2. * TIP_GAP;
    let cuffs = spec.cuffs.unwrap_or_default();
    let sleeves = matches!(spec.straps, Straps::ShortSleeves | Straps::LongSleeves);
    let long = spec.straps == Straps::LongSleeves;
    // The classic shirt (a shirt collar over a front buttoned to the hem): a back yoke.
    let shirt = super::is_shirt(spec);
    if shirt {
        yoke(d, s)?;
        d.built
            .push(format!("a back yoke {:.0} cm deep", YOKE_DEPTH * s * 100.));
    }
    let shirt_cuff = cuffs == Cuffs::ShirtCuff;
    if shirt_cuff && !long {
        d.notes
            .push("Shirt cuffs end long sleeves: cuffs was left out".into());
    }
    let shirt_cuff = shirt_cuff && long;
    // A shirt cuff goes round the wrist with 6 cm of ease (Aldrich's 24 cm cuff, Jungclaus's
    // 26), and must pass the forearm the sleeve rides up on; the sleeve's hem is 4 cm wider
    // and pleated into it.
    let cuff_round = (body.wrist_girth + 0.06 * s).max(body.forearm_girth + 0.005);
    if sleeves {
        let rib = (cuffs == Cuffs::Rib).then_some(if long { 0.055 * s } else { 0.03 * s });
        // What the cuff must pass round without stretching past CUFF_SNUG: on a long sleeve
        // the forearm at its fullest, since a sleeve hung from an abducted arm's armhole rides
        // up the forearm as it settles (on a 180 cm muscular man a cuff sized for the wrist
        // ended 9 cm up the forearm, stretched 31 %); under a short sleeve's band the upper arm.
        let round = if long {
            body.forearm_girth
        } else {
            body.upper_arm_girth
        };
        let least = if rib.is_some() && long {
            round / CUFF_SNUG
        } else if shirt_cuff {
            cuff_round + 0.04 * s
        } else {
            0.
        };
        let (length, hem, depth) = add_sleeves(
            d,
            spec,
            body,
            b,
            sleeve_width,
            vertices,
            if shirt_cuff {
                SHIRT_CUFF * s
            } else {
                rib.unwrap_or(0.)
            },
            least,
            BAND_GAP + tip_drop,
        )?;
        if shirt_cuff {
            let ratio = (cuff_round / hem).min(1.);
            let x = sleeve_width / 2.;
            for side in ["right", "left"] {
                let sleeve = format!("sleeve-{side}");
                cuff_on(
                    d,
                    &sleeve,
                    (
                        DVec2::new(x + hem / 2., length),
                        DVec2::new(x - hem / 2., length),
                    ),
                    depth,
                    ratio,
                );
                // The sleeve's vent, 13 cm up from the hem 6 cm from the underarm seam, and two
                // pleats beside it (drawn, kept 5 mm off the hem's seam so they meet no seam
                // vertex); a button on the cuff's end.
                let sign = if side == "right" { 1. } else { -1. };
                let xv = x + sign * (hem / 2. - 0.06 * s);
                let length = length - 0.005;
                let line = |id: String, points: Vec<DVec2>| InternalLine {
                    id,
                    tangents: vec![DVec2::ZERO; points.len()],
                    points,
                    closed: false,
                    group: None,
                };
                d.lines.push((
                    sleeve.clone(),
                    line(
                        format!("vent-{side}"),
                        vec![DVec2::new(xv, length), DVec2::new(xv, length - 0.13 * s)],
                    ),
                ));
                for k in 1..=2 {
                    let xp = xv - sign * (0.02 * s * f64::from(k) + 0.01 * s * f64::from(k - 1));
                    d.lines.push((
                        sleeve.clone(),
                        line(
                            format!("pleat-{k}-{side}"),
                            vec![
                                DVec2::new(xp, length),
                                DVec2::new(xp - sign * 0.01 * s, length - 0.02 * s),
                            ],
                        ),
                    ));
                }
                let len = ratio * hem;
                d.trims.push(DraftTrim {
                    id: format!("cuff-button-{side}"),
                    piece: format!("cuff-{side}"),
                    kind: TrimKind::Button {
                        center_m: DVec2::new(
                            x + len / 2. - 0.015 * s,
                            length + BAND_GAP + depth / 2.,
                        ),
                        diameter_m: 0.011,
                    },
                });
            }
            d.built.push(format!(
                "shirt cuffs {:.0} cm round and {:.0} cm deep, the sleeves pleated into them",
                cuff_round * 100.,
                depth * 100.
            ));
        } else if rib.is_some() {
            // A rib gathers a knit sleeve in by a tenth, but never tighter than `round`
            // allows.
            let ratio: f64 = if knit { 0.90 } else { 1. };
            let ratio = ratio.max(round / CUFF_SNUG / hem).min(1.);
            for side in ["right", "left"] {
                let x = sleeve_width / 2.;
                cuff_on(
                    d,
                    &format!("sleeve-{side}"),
                    (
                        DVec2::new(x + hem / 2., length),
                        DVec2::new(x - hem / 2., length),
                    ),
                    depth,
                    ratio,
                );
                tip_band(d, &format!("cuff-{side}"), false, stripes, true, false)?;
            }
            d.built.push(format!(
                "ribbed {} {:.0} cm round",
                if long { "cuffs" } else { "arm bands" },
                ratio * hem * 100.
            ));
        } else if !stripes.is_empty() {
            d.notes
                .push("Tipping is knitted into ribbed cuffs: the sleeves' hems have none".into());
        }
        d.built.push(format!(
            "set-in sleeves {}",
            match (long, rib.is_some() || shirt_cuff) {
                (true, true) => "to the wrist (with their cuffs, the arm's length less 2 cm)",
                (true, false) => "to the wrist (the arm's length less 2 cm)",
                (false, _) => "short",
            }
        ));
    } else if cuffs != Cuffs::None {
        d.notes
            .push("There are no sleeves, so no cuffs: cuffs was left out".into());
    }
    let collar_kind = spec.collar.unwrap_or(Collar::PoloRib);
    match collar_kind {
        Collar::None => {}
        Collar::PoloRib | Collar::ShirtCollar => {
            let chain = neck_chain(d, opening.is_some());
            let tipping = if collar_kind == Collar::PoloRib {
                stripes.as_slice()
            } else {
                if !stripes.is_empty() {
                    d.notes.push(
                        "Tipping is knitted into a ribbed collar: the shirt collar has none".into(),
                    );
                }
                &[]
            };
            collar(d, body, collar_kind, chain, vertices, tipping)?;
        }
        _ => {
            return Err("A polo's collar is polo_rib, shirt_collar or none".into());
        }
    }
    // The seams that hold the folded collar on: sewn stiffest.
    let held: Vec<String> = d
        .sews
        .iter()
        .map(|w| w.id.clone())
        .filter(|id| {
            id.starts_with("shoulder")
                || id.starts_with("collar")
                || id.starts_with("placket")
                || id == "yoke"
        })
        .collect();
    d.held.extend(held);
    if !stripes.is_empty() {
        d.built.push(format!(
            "{} tipping stripe{} along the collar{}",
            stripes.len(),
            if stripes.len() == 1 { "" } else { "s" },
            if sleeves && cuffs == Cuffs::Rib {
                " and cuffs"
            } else {
                ""
            }
        ));
    }
    if let Some(o) = &opening {
        d.built.push(format!(
            "{} {:.1} cm wide",
            if o.full {
                "buttoned all down the front"
            } else {
                "a buttoned placket"
            },
            o.half * 200.
        ));
    }
    Ok(())
}

/// The stripes must be 1 to 3, [`MIN_STRIP_MM`] to 15 mm wide, at the edge or at least
/// [`MIN_STRIP_MM`] in from it and from each other, and end within 35 mm of it.
pub(super) fn check_stripes(stripes: &[TippingStripe]) -> Result<(), String> {
    if stripes.len() > 3 {
        return Err("tipping_stripes are 1 to 3 stripes".into());
    }
    let mut sorted: Vec<&TippingStripe> = stripes.iter().collect();
    sorted.sort_by(|a, b| a.offset_mm.total_cmp(&b.offset_mm));
    let mut end = 0.;
    for (k, t) in sorted.iter().enumerate() {
        if !(MIN_STRIP_MM..=15.).contains(&t.width_mm) {
            return Err(format!(
                "A tipping stripe is {MIN_STRIP_MM:.0} to 15 mm wide (narrower strips sewn side \
                 by side are not stable in the simulation yet)"
            ));
        }
        if !(0.0..=30.).contains(&t.offset_mm) {
            return Err("A tipping stripe is 0 to 30 mm in from the edge".into());
        }
        let gap = t.offset_mm - end;
        if (k > 0 || gap > 0.) && gap < MIN_STRIP_MM {
            return Err(format!(
                "Tipping stripes are at the edge or at least {MIN_STRIP_MM:.0} mm in from it and \
                 {MIN_STRIP_MM:.0} mm apart: give them other offsets"
            ));
        }
        end = t.offset_mm + t.width_mm;
    }
    if end > 35. {
        return Err("Tipping stripes end within 35 mm of the edge".into());
    }
    Ok(())
}

pub(super) type CutPoint = (DVec2, Option<[DVec2; 2]>, Option<[DVec2; 2]>);

/// Where along `[a, b]` its y is `y`, as [`cut_at_x`] for x.
fn cut_at_y(a: DVec2, bend: Option<[DVec2; 2]>, b: DVec2, y: f64) -> Option<CutPoint> {
    let flip = |p: DVec2| DVec2::new(p.y, p.x);
    let (q, head, tail) = cut_at_x(
        flip(a),
        bend.map(|[c1, c2]| [flip(c1), flip(c2)]),
        flip(b),
        y,
    )?;
    Some((
        flip(q),
        head.map(|[c1, c2]| [flip(c1), flip(c2)]),
        tail.map(|[c1, c2]| [flip(c1), flip(c2)]),
    ))
}

/// How deep a shirt's back yoke is at the centre back (Aldrich: a fifth of the scye depth and
/// 2 cm; Jungclaus: 6 cm), and the depth of its cuffs (Jungclaus's 6 cm; Aldrich's 7).
const YOKE_DEPTH: f64 = 0.07;
const SHIRT_CUFF: f64 = 0.06;

/// Cuts `bodice-back` across, [`YOKE_DEPTH`] under its neck point, into a yoke
/// (`bodice-back-yoke`: the neck, the shoulders and the tops of the armholes) and the back,
/// sewn at `yoke-seam`; the shoulder seams move to the yoke, and the sleeves are sewn to the
/// two parts of each armhole in a chain. The yoke starts a centimetre over its place so the
/// pieces do not touch.
fn yoke(d: &mut Draft, s: f64) -> Result<(), String> {
    let index = d
        .pieces
        .iter()
        .position(|p| p.id == "bodice-back")
        .ok_or("A yoke is cut from a whole back")?;
    let back = d.pieces[index].clone();
    let o = &back.outline;
    let n = o.len();
    let neck_y = o
        .iter()
        .find(|sg| sg.name == "shoulder-right")
        .map(|sg| sg.at.y)
        .ok_or("The back has no shoulder to cut a yoke under")?;
    let y = neck_y + YOKE_DEPTH * s;
    let (mut upper, mut lower): (Vec<Seg>, Vec<Seg>) = (Vec::new(), Vec::new());
    let mut crossings = 0;
    for i in 0..n {
        let sg = &o[i];
        let next = o[(i + 1) % n].at;
        let above = sg.at.y < y;
        if (sg.at.y - y) * (next.y - y) < 0. {
            let (q, head, tail) =
                cut_at_y(sg.at, sg.bend, next, y).ok_or("The yoke line misses the armhole")?;
            crossings += 1;
            let first = Seg {
                at: sg.at,
                name: sg.name.clone(),
                bend: head,
            };
            let second = Seg {
                at: q,
                name: sg.name.clone(),
                bend: tail,
            };
            let (stays, goes) = if above {
                (&mut upper, &mut lower)
            } else {
                (&mut lower, &mut upper)
            };
            stays.push(first);
            stays.push(seg(q.x, q.y, "yoke-seam"));
            goes.push(second);
        } else if above {
            upper.push(sg.clone());
        } else {
            lower.push(sg.clone());
        }
    }
    if crossings != 2 {
        return Err("The yoke line must cross the back's armholes once each".into());
    }
    let yoke_id = "bodice-back-yoke";
    let mut yoke = Piece {
        id: yoke_id.into(),
        name: "back yoke".into(),
        outline: upper,
        ..back.clone()
    };
    yoke.origin.y += 0.01;
    d.pieces[index].outline = lower;
    let has = |piece: &Piece, edge: &str| piece.outline.iter().any(|sg| sg.name == edge);
    for sew in &mut d.sews {
        for (piece, edge) in sew.a.iter_mut().chain(sew.b.iter_mut()) {
            if *piece == back.id && has(&yoke, edge) && !has(&d.pieces[index], edge) {
                *piece = yoke_id.into();
            }
        }
    }
    d.pieces.push(yoke);
    d.sew(
        "yoke",
        vec![(yoke_id.to_owned(), "yoke-seam".into())],
        vec![(back.id.clone(), "yoke-seam".into())],
        true,
        false,
    );
    Ok(())
}

/// Where along `[a, b]` (the segment from `a` with `bend`'s control points to `b`) its x is
/// `x`: the point, and the control points of the parts before and after it.
pub(super) fn cut_at_x(a: DVec2, bend: Option<[DVec2; 2]>, b: DVec2, x: f64) -> Option<CutPoint> {
    if (a.x - x) * (b.x - x) > 0. {
        return None;
    }
    match bend {
        None => {
            let t = if (b.x - a.x).abs() < 1e-12 {
                0.5
            } else {
                (x - a.x) / (b.x - a.x)
            };
            Some((a.lerp(b, t), None, None))
        }
        Some([p1, p2]) => {
            let at = |u: f64| super::style::cubic(a, p1, p2, b, u);
            let (mut lo, mut hi) = (0., 1.);
            let rising = b.x > a.x;
            for _ in 0..60 {
                let mid = (lo + hi) / 2.;
                if (at(mid).x < x) == rising {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            let u = (lo + hi) / 2.;
            let (p01, p12, p23) = (a.lerp(p1, u), p1.lerp(p2, u), p2.lerp(b, u));
            let (p012, p123) = (p01.lerp(p12, u), p12.lerp(p23, u));
            let q = p012.lerp(p123, u);
            Some((q, Some([p01, p012]), Some([p123, p23])))
        }
    }
}

/// Opens the centre front of `bodice-front` (a symmetric outline that starts at the centre of
/// its neckline and has a point at the centre of its hem): a slit `width` wide from the
/// neckline, `depth` deep, with an over and an under placket sewn to its edges, buttons and
/// buttonholes; or, `full`, a buttoned front from the neckline to the hem, the front cut into
/// two halves.
fn open_front(d: &mut Draft, full: bool, p: PlacketSpec, s: f64) -> Result<Opening, String> {
    let width = p
        .width_cm
        .map_or(if full { 0.035 } else { 0.03 }, |cm| cm / 100.);
    if !(0.02..=0.06).contains(&width) {
        return Err("A placket is 2 to 6 cm wide".into());
    }
    let half = width / 2.;
    let index = d
        .pieces
        .iter()
        .position(|p| p.id == "bodice-front")
        .ok_or("A placket opens a single front: this bodice has crossed fronts")?;
    let front = d.pieces[index].clone();
    let o = &front.outline;
    let n = o.len();
    if !o[0].name.starts_with("neck") || o[0].at.x.abs() > 1e-9 {
        return Err("A placket opens a neckline that dips at the centre front".into());
    }
    let (q, _, tail) = cut_at_x(o[0].at, o[0].bend, o[1].at, half)
        .ok_or("The neckline is narrower than the placket")?;
    let (q2, head, _) = cut_at_x(o[n - 1].at, o[n - 1].bend, o[0].at, -half)
        .ok_or("The neckline is narrower than the placket")?;
    let hem = o.iter().map(|sg| sg.at.y).fold(f64::NEG_INFINITY, f64::max);
    let mut first = o[0].clone();
    first.at = q;
    first.bend = tail;
    let mut last = o[n - 1].clone();
    last.bend = head;
    let top = q.y;
    let mut pieces: Vec<Piece> = Vec::new();
    let foot;
    if full {
        // The hem's centre point splits the outline into its halves.
        let h = o
            .iter()
            .position(|sg| sg.at.x.abs() < 1e-9 && (sg.at.y - hem).abs() < 1e-9)
            .ok_or("A buttoned front needs a straight hem across the centre")?;
        if o[h].bend.is_some() || o[h - 1].bend.is_some() {
            return Err("A buttoned front needs a straight hem across the centre".into());
        }
        let mut right: Vec<Seg> = vec![first];
        right.extend(o[1..h].iter().cloned());
        right.push(seg(half, hem, "front-edge-right"));
        let mut left: Vec<Seg> = o[h..n - 1].to_vec();
        left[0].at = DVec2::new(-half, hem);
        left.push(last);
        left.push(seg(q2.x, q2.y, "front-edge-left"));
        for (id, outline) in [("bodice-front-right", right), ("bodice-front-left", left)] {
            pieces.push(Piece {
                id: id.into(),
                name: id.replace('-', " "),
                outline,
                ..front.clone()
            });
        }
        foot = hem;
    } else {
        let depth = p.depth_cm.map_or(0.13 * s, |cm| cm / 100.);
        let most = hem - top - 0.08;
        if !(0.06..=most).contains(&depth) {
            return Err(format!(
                "A placket here is 6 to {:.0} cm deep",
                most.max(0.06) * 100.
            ));
        }
        foot = top + depth;
        let mut outline = vec![first];
        outline.extend(o[1..n - 1].iter().cloned());
        outline.push(last);
        outline.push(seg(q2.x, q2.y, "slit-left"));
        outline.push(seg(-half, foot, "slit-base"));
        outline.push(seg(half, foot, "slit-right"));
        pieces.push(Piece {
            outline,
            ..front.clone()
        });
    }
    d.pieces.splice(index..=index, pieces.clone());
    // What was sewn to the front is sewn to the half that has the segment.
    let owner = |edge: &str| -> String {
        pieces
            .iter()
            .find(|p| p.has(edge))
            .map_or_else(|| front.id.clone(), |p| p.id.clone())
    };
    for sew in &mut d.sews {
        for (piece, edge) in sew.a.iter_mut().chain(sew.b.iter_mut()) {
            if *piece == front.id {
                *piece = owner(edge);
            }
        }
    }
    let (right_id, left_id) = if full {
        ("bodice-front-right", "bodice-front-left")
    } else {
        ("bodice-front", "bodice-front")
    };
    let (right_edge, left_edge) = if full {
        ("front-edge-right", "front-edge-left")
    } else {
        ("slit-right", "slit-left")
    };
    // The plackets, in the front's frame: as wide as the slit, from the neckline to its foot.
    // Each top is two segments meeting at the centre, where a collar's ends meet.
    let rect = |attach_right: bool| -> Vec<Seg> {
        let (r, l) = if attach_right {
            ("attach", "edge")
        } else {
            ("edge", "attach")
        };
        vec![
            seg(-half, top, "top-left"),
            seg(0., top, "top-right"),
            seg(half, top, r),
            seg(half, foot, "bottom"),
            seg(-half, foot, l),
        ]
    };
    let origin = front.origin;
    let mut over = Piece::new(
        "placket-over",
        "placket over",
        rect(true),
        origin + DVec3::Z * LAYER_GAP,
    );
    over.layer = 1;
    over.grain = front.grain;
    let mut under = Piece::new(
        "placket-under",
        "placket under",
        rect(false),
        origin - DVec3::Z * (LAYER_GAP / 2.),
    );
    under.grain = front.grain;
    d.pieces.push(over);
    d.pieces.push(under);
    let r = |p: &str, e: &str| vec![(p.to_owned(), e.to_owned())];
    // The slit's edges run up (its right) and down (its left); the plackets' the other way.
    d.sew(
        "placket-over-attach",
        r(right_id, right_edge),
        r("placket-over", "attach"),
        true,
        false,
    );
    d.sew(
        "placket-under-attach",
        r(left_id, left_edge),
        r("placket-under", "attach"),
        true,
        false,
    );
    if !full {
        d.sew(
            "placket-base",
            r(right_id, "slit-base"),
            r("placket-under", "bottom"),
            true,
            false,
        );
        // The box tack: the over placket's foot held on the under one's.
        for (k, x) in [-1., 1.].into_iter().enumerate() {
            let p = DVec2::new(x * (half - 0.003), foot - 0.003);
            d.named_tacks.push((
                format!("placket-box-{}", k + 1),
                ("placket-over".into(), p),
                ("placket-under".into(), p),
            ));
        }
    }
    // Buttons on the under placket, buttonholes in the over one at the same points, fastened.
    let length = foot - top;
    let count = p.buttons.unwrap_or(if full {
        ((length - 0.06) / 0.09).round().clamp(3., 10.) as u32
    } else {
        2
    });
    if !(1..=10).contains(&count) {
        return Err("A placket has 1 to 10 buttons".into());
    }
    let (first_y, last_y) = (top + 0.015, foot - if full { 0.09 } else { 0.025 });
    if last_y < first_y {
        return Err("The placket is too short for its buttons".into());
    }
    for k in 0..count {
        let y = if count == 1 {
            (first_y + last_y) / 2.
        } else {
            first_y + (last_y - first_y) * f64::from(k) / f64::from(count - 1)
        };
        let centre = DVec2::new(0., y);
        let (button, hole) = (
            format!("placket-button-{}", k + 1),
            format!("placket-buttonhole-{}", k + 1),
        );
        d.trims.push(DraftTrim {
            id: button.clone(),
            piece: "placket-under".into(),
            kind: TrimKind::Button {
                center_m: centre,
                diameter_m: BUTTON,
            },
        });
        d.trims.push(DraftTrim {
            id: hole.clone(),
            piece: "placket-over".into(),
            kind: TrimKind::Buttonhole {
                start_m: centre - DVec2::new(0., BUTTON / 2. + 0.0015),
                end_m: centre + DVec2::new(0., BUTTON / 2. + 0.0015),
                width_m: BUTTONHOLE_WIDTH,
            },
        });
        d.named_tacks.push((
            format!("{}{button}:{hole}", crate::garment::template::FASTEN_PREFIX),
            ("placket-under".into(), centre),
            ("placket-over".into(), centre),
        ));
    }
    Ok(Opening { full, half })
}

/// The neckline from the wearer's right end round the back to the left (the pattern's left,
/// −x, first), as one sewing chain whose segments run that way: from the centre of the under
/// placket's top (with `plackets`) or the front's centre, out along the front's left
/// neckline, across the back's, and in along the front's right one to the centre of the over
/// placket's top.
pub(super) fn neck_chain(d: &mut Draft, plackets: bool) -> Vec<(String, String)> {
    let fronts: Vec<String> = d
        .pieces
        .iter()
        .filter(|p| p.id.starts_with("bodice-front"))
        .map(|p| p.id.clone())
        .collect();
    let necks = |d: &Draft, piece: &str, half: &str| -> Vec<(String, String)> {
        d.piece(piece)
            .outline
            .iter()
            .filter(|s| s.name.starts_with("neck") && s.name.ends_with(half))
            .map(|s| (piece.to_owned(), s.name.clone()))
            .collect()
    };
    let mut chain: Vec<(String, String)> = Vec::new();
    let mut reversed = Vec::new();
    if plackets {
        reversed.push(("placket-under".to_owned(), "top-left".to_owned()));
    }
    for f in &fronts {
        reversed.extend(necks(d, f, "-left").into_iter().rev());
    }
    chain.extend(reversed.iter().cloned());
    for e in reversed {
        d.reversed.insert(e);
    }
    let back = d
        .pieces
        .iter()
        .find(|p| {
            p.id.starts_with("bodice-back") && p.outline.iter().any(|s| s.name == "neck-left")
        })
        .map(|p| p.id.clone())
        .unwrap_or_else(|| "bodice-back".to_owned());
    chain.extend(necks(d, &back, "-left"));
    chain.extend(necks(d, &back, "-right"));
    let mut right: Vec<(String, String)> = Vec::new();
    for f in &fronts {
        right.extend(necks(d, f, "-right").into_iter().rev());
    }
    if plackets {
        right.push(("placket-over".to_owned(), "top-right".to_owned()));
    }
    for e in &right {
        d.reversed.insert(e.clone());
    }
    chain.extend(right);
    chain
}

/// A collar sewn along `chain` (see [`neck_chain`]), started as an upright ring round the neck.
pub(super) fn collar(
    d: &mut Draft,
    body: &Body,
    kind: Collar,
    chain: Vec<(String, String)>,
    vertices: Option<&[DVec3]>,
    stripes: &[TippingStripe],
) -> Result<(), String> {
    let s = body.scale();
    let length = chain_length(d, &chain);
    if length < 0.2 {
        return Err("The neckline is too short for a collar".into());
    }
    let (stand, fall) = if kind == Collar::PoloRib {
        (POLO_STAND * s, POLO_FALL * s)
    } else {
        (SHIRT_STAND * s, SHIRT_FALL * s)
    };
    let two_piece = kind == Collar::ShirtCollar;
    // Everything the ring holds, bottom to top, with the gaps it starts with.
    let gaps = if two_piece {
        BAND_GAP / 2.
    } else {
        stripes.len() as f64 * 2. * TIP_GAP
    };
    let height = stand + fall + gaps;
    // A polo collar's top is `flare` longer each side than its bottom.
    let flare = if two_piece {
        0.
    } else {
        POLO_FLARE * length / 2.
    };
    let chain_top = chain
        .iter()
        .filter_map(|(piece, edge)| {
            let p = d.piece(piece);
            let i = p.outline.iter().position(|s| &s.name == edge)?;
            let next = (i + 1) % p.outline.len();
            Some((p.origin.y - p.outline[i].at.y).max(p.origin.y - p.outline[next].at.y))
        })
        .fold(body.shoulder_y, f64::max);
    let (placement, wrap, top_y) =
        neck_ring(body, vertices, length + 2. * flare, height, chain_top);
    let at_top = |top: f64| Placement {
        translation: DVec3::new(placement.translation.x, top, placement.translation.z),
        ..placement.clone()
    };
    // In its frame: x along the neckline from the pattern's left (−x) end, y down from its top.
    let rect = |depth: f64, top: &str, bottom: &str| -> Vec<Seg> {
        vec![
            seg(0., 0., top),
            seg(length + 2. * flare, 0., "end-b"),
            seg(length + flare, depth, bottom),
            seg(flare, depth, "end-a"),
        ]
    };
    let attach_side = |d: &mut Draft, id: &str| {
        // Its bottom runs from x = length to x = 0, and the frame is turned to face out at the
        // back, so x = length lies at the pattern's left (−x) end: the way the chain runs. The
        // neckline's curves are measured more finely once the pattern is a template: the
        // collar is as long as they are, eased by a fraction of a millimetre at most.
        d.sew(
            &format!("{id}-attach"),
            chain.clone(),
            vec![(id.to_owned(), "attach".to_owned())],
            false,
            true,
        );
    };
    if two_piece {
        let stand_top = top_y - fall - BAND_GAP / 2.;
        d.pieces.push(Piece::new(
            "collar-stand",
            "collar stand",
            rect(stand, "top", "attach"),
            DVec3::ZERO,
        ));
        d.sleeves
            .push(("collar-stand".into(), at_top(stand_top), Some(wrap)));
        d.pieces.push(Piece::new(
            "collar-fall",
            "collar fall",
            rect(fall, "free", "roll"),
            DVec3::ZERO,
        ));
        d.sleeves
            .push(("collar-fall".into(), at_top(top_y), Some(wrap)));
        attach_side(d, "collar-stand");
        // The roll seam: the stand's top (−x end to +x end) to the fall's bottom (the other
        // way round).
        d.sew(
            "collar-roll",
            vec![("collar-stand".into(), "top".into())],
            vec![("collar-fall".into(), "roll".into())],
            true,
            false,
        );
        d.seam_folds.push((
            "collar-roll".into(),
            SeamFold {
                angle: ROLL_FOLD_ANGLE,
                strength: SHIRT_ROLL_STRENGTH,
            },
        ));
        d.built.push(format!(
            "a shirt collar, a {:.1} cm stand and a {:.1} cm fall folded down at the roll seam",
            stand * 100.,
            fall * 100.
        ));
    } else {
        d.pieces.push(Piece::new(
            "collar",
            "polo collar",
            rect(stand + fall, "free", "attach"),
            DVec3::ZERO,
        ));
        d.sleeves.push(("collar".into(), at_top(top_y), Some(wrap)));
        attach_side(d, "collar");
        // The roll line between the stand and the fall, 2 mm in from the ends.
        let y = fall;
        let inset = flare * y / (stand + fall) + 0.002;
        d.lines.push((
            "collar".into(),
            InternalLine {
                id: "roll-line".into(),
                points: vec![
                    DVec2::new(inset, y),
                    DVec2::new(length + 2. * flare - inset, y),
                ],
                tangents: vec![DVec2::ZERO; 2],
                closed: false,
                group: None,
            },
        ));
        d.line_folds.push(LineFold {
            panel: "collar".into(),
            line: "roll-line".into(),
            angle: ROLL_FOLD_ANGLE,
            strength: POLO_ROLL_STRENGTH,
        });
        tip_band(d, "collar", true, stripes, false, true)?;
        d.built.push(format!(
            "a ribbed polo collar {:.0} cm long, a {:.1} cm stand and a {:.1} cm fall folded \
             down at its roll line",
            length * 100.,
            stand * 100.,
            fall * 100.
        ));
    }
    Ok(())
}

/// A ring round the neck for a collar `length` long and `height` tall (its pieces and gaps):
/// its placement (for its top at the returned height), its wrap, and the height of its top.
/// The collar's frame faces out at the back, its middle at the centre back, and the wrap (an
/// ellipse, `PanelWrap::half_width_m`) brings both ends round to the front, where they stop
/// apart. The ring starts above `chain_top` (the highest point of the neckline chain it sews
/// to), the least lifted above it, then the narrowest, then the least moved forward or back
/// that keeps every point of it [`COLLAR_CLEARANCE`] from the avatar's vertices.
fn neck_ring(
    body: &Body,
    vertices: Option<&[DVec3]>,
    length: f64,
    height: f64,
    chain_top: f64,
) -> (Placement, PanelWrap, f64) {
    let s = body.scale();
    let rotation_degrees = DVec3::new(0., 180., 0.);
    let make = |a: f64, b: f64, zc: f64, top: f64| {
        (
            Placement {
                translation: DVec3::new(length / 2., top, zc - b),
                rotation_degrees,
            },
            PanelWrap {
                axis_x_m: length / 2.,
                radius_m: b,
                max_angle_degrees: 180.,
                half_width_m: Some(a),
                taper_per_m: None,
            },
            top,
        )
    };
    // The neck: its half width and its reach in front and behind, over the shoulders.
    let base = body.shoulder_y;
    let neck: Vec<DVec3> = vertices
        .unwrap_or_default()
        .iter()
        .filter(|v| v.y > base && v.y < base + 0.12 * s && v.x.abs() < 0.09 * s)
        .copied()
        .collect();
    let (ax, front, back) = if neck.is_empty() {
        let zc = (body.torso_z[0] + body.torso_z[1]) / 2.;
        let zc = if zc.is_finite() { zc } else { 0. };
        (0.06 * s, zc + 0.06 * s, zc - 0.06 * s)
    } else {
        neck.iter()
            .fold((0f64, f64::NEG_INFINITY, f64::INFINITY), |(x, f, k), v| {
                (x.max(v.x.abs()), f.max(v.z), k.min(v.z))
            })
    };
    // An ellipse's perimeter (Ramanujan's second approximation).
    let perimeter = |a: f64, b: f64| {
        let h = ((a - b) / (a + b)).powi(2);
        std::f64::consts::PI * (a + b) * (1. + 3. * h / (10. + (4. - 3. * h).sqrt()))
    };
    let near: Vec<DVec3> = vertices
        .unwrap_or_default()
        .iter()
        .filter(|v| v.y > base - 0.06 && v.y < chain_top + height + 0.15 && v.x.abs() < 0.35)
        .copied()
        .collect();
    let samples: Vec<DVec2> = {
        let (nx, ny) = (
            (length / 0.015).ceil() as usize,
            (height / 0.012).ceil().max(1.) as usize,
        );
        (0..=nx)
            .flat_map(|i| {
                (0..=ny).map(move |j| {
                    DVec2::new(length * i as f64 / nx as f64, height * j as f64 / ny as f64)
                })
            })
            .collect()
    };
    let clear = |(placement, wrap, _): &(Placement, PanelWrap, f64)| {
        let least = COLLAR_CLEARANCE * COLLAR_CLEARANCE;
        samples.iter().all(|p| {
            let w = placement.transform(wrap.bend(DVec3::new(p.x, -p.y, 0.)));
            near.iter().all(|v| v.distance_squared(w) >= least)
        })
    };
    let a0 = ax + COLLAR_CLEARANCE + 0.005;
    let b0 = (front - back) / 2. + COLLAR_CLEARANCE + 0.005;
    let zc0 = (front + back) / 2.;
    let mut last = None;
    for lift in [0.008, 0.018, 0.03, 0.045, 0.06] {
        for grow in 0..20 {
            let g = 0.006 * f64::from(grow);
            let (mut a, mut b) = (a0 + g, b0 + g);
            // The ends stop apart at the front: the ring is a little longer round than the
            // collar.
            while perimeter(a, b) < length + 0.015 {
                a += 0.002;
                b += 0.002;
            }
            for forward in [0, 1, -1, 2, -2, 3, 4] {
                let zc = zc0 + 0.008 * f64::from(forward);
                let candidate = make(a, b, zc, chain_top + lift + height);
                if neck.is_empty() || clear(&candidate) {
                    return candidate;
                }
                last = Some(candidate);
            }
        }
    }
    last.unwrap_or_else(|| make(a0, b0, zc0, chain_top + 0.06 + height))
}

/// Cuts tipping stripes out of a band (a collar's fall or a cuff): the band `piece` keeps the
/// part away from its outer edge (`free`, its top when `free_top`), and from that edge in, each
/// stripe and the rib before it become strips of their own, sewn to each other in order and
/// started [`TIP_GAP`] apart in the band's own placement. A cuff's strips are each closed
/// into a ring (`closing`); `fold_inside` says the band carries a roll line the strips must
/// stay clear of (a polo collar).
fn tip_band(
    d: &mut Draft,
    piece: &str,
    free_top: bool,
    stripes: &[TippingStripe],
    closing: bool,
    fold_inside: bool,
) -> Result<(), String> {
    if stripes.is_empty() {
        return Ok(());
    }
    let host = d.piece(piece).clone();
    let (lo, hi) = host.outline.iter().fold(
        (DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY)),
        |(l, h), s| (l.min(s.at), h.max(s.at)),
    );
    let depth = hi.y - lo.y;
    // The band's ends, straight from its top corners to its bottom ones (a flared collar's
    // slant): its left and right x at a height.
    let corner = |y: f64, left: bool| {
        host.outline
            .iter()
            .filter(|s| (s.at.y - y).abs() < 1e-9)
            .map(|s| s.at.x)
            .fold(
                if left {
                    f64::INFINITY
                } else {
                    f64::NEG_INFINITY
                },
                |a, x| {
                    if left { a.min(x) } else { a.max(x) }
                },
            )
    };
    let (tl, tr, bl, br) = (
        corner(lo.y, true),
        corner(lo.y, false),
        corner(hi.y, true),
        corner(hi.y, false),
    );
    let x_at = |y: f64| {
        let t = ((y - lo.y) / depth).clamp(0., 1.);
        (tl + (bl - tl) * t, tr + (br - tr) * t)
    };
    let mut sorted: Vec<TippingStripe> = stripes.to_vec();
    sorted.sort_by(|a, b| a.offset_mm.total_cmp(&b.offset_mm));
    // Strips from the outer edge in: (from, to, stripe index or none), metres.
    let mut strips: Vec<(f64, f64, Option<usize>)> = Vec::new();
    let mut at = 0.;
    for (k, t) in sorted.iter().enumerate() {
        let (from, to) = (t.offset_mm / 1000., (t.offset_mm + t.width_mm) / 1000.);
        if from > at + 1e-9 {
            strips.push((at, from, None));
        }
        strips.push((from, to, Some(k)));
        at = to;
    }
    let keep = if fold_inside {
        // The roll line, at the fall's depth from the top, stays inside the band by 5 mm.
        let fold = d
            .lines
            .iter()
            .find(|(p, _)| p == piece)
            .map_or(depth / 2., |(_, l)| l.points[0].y - lo.y);
        fold - 0.005
    } else {
        depth - 0.015
    };
    if at > keep {
        d.notes.push(format!(
            "The tipping stripes reach {:.0} mm in: the {} takes them within {:.0} mm of its \
             edge, so it has none",
            at * 1000.,
            host.name,
            keep.max(0.) * 1000.
        ));
        return Ok(());
    }
    let n = strips.len();
    let spread = n as f64 * TIP_GAP;
    // The band keeps the part beyond the strips (its edge moved in along its ends). Under a top
    // edge it then moves down by the strips' gaps (its internal lines with it), so they start
    // apart within the band's frame.
    let edge_y = if free_top { lo.y } else { hi.y };
    let new_y = if free_top { lo.y + at } else { hi.y - at };
    let (nl, nr) = x_at(new_y);
    let mut band_outline = host.outline.clone();
    for sg in &mut band_outline {
        if (sg.at.y - edge_y).abs() < 1e-9 {
            let left = (sg.at.x - if free_top { tl } else { bl }).abs() < 1e-9;
            sg.at = DVec2::new(if left { nl } else { nr }, new_y);
        }
        if free_top {
            sg.at.y += spread;
        }
    }
    if free_top {
        for (_, line) in d.lines.iter_mut().filter(|(p, _)| p == piece) {
            for q in &mut line.points {
                q.y += spread;
            }
        }
    }
    let placement = d
        .sleeves
        .iter()
        .find(|(id, ..)| id == piece)
        .map(|(_, p, w)| (p.clone(), *w));
    d.pieces
        .iter_mut()
        .find(|p| p.id == piece)
        .expect("the band is drafted")
        .outline = band_outline;
    // Strip i (0 at the outer edge), started its gaps apart from its neighbours.
    let mut previous = piece.to_owned();
    for (i, (from, to, stripe)) in strips.iter().enumerate().rev() {
        // Its top and bottom at rest in the band's frame, and where it starts.
        let (r0, r1) = if free_top {
            (lo.y + from, lo.y + to)
        } else {
            (hi.y - to, hi.y - from)
        };
        let shift = if free_top {
            i as f64 * TIP_GAP
        } else {
            (n - i) as f64 * TIP_GAP
        };
        let ((l0, x0), (l1, x1)) = (x_at(r0), x_at(r1));
        let (top, bottom) = if free_top {
            ("free", "attach")
        } else {
            ("attach", "free")
        };
        let id = format!("{piece}-tip-{}", i + 1);
        // The edge toward the band is "attach", the one toward the outer edge "free".
        let outline = vec![
            seg(l0, r0 + shift, top),
            seg(x0, r0 + shift, "end-b"),
            seg(x1, r1 + shift, bottom),
            seg(l1, r1 + shift, "end-a"),
        ];
        let mut strip = Piece::new(
            &id,
            &format!(
                "{} {}",
                host.name,
                if stripe.is_some() { "tipping" } else { "rib" }
            ),
            outline,
            host.origin,
        );
        strip.grain = host.grain;
        strip.layer = host.layer;
        if let Some(k) = stripe {
            let fabric = format!("tipping-{}", k + 1);
            if !d.tipping.iter().any(|(f, _)| *f == fabric) {
                d.tipping.push((fabric.clone(), sorted[*k].color_rgb));
            }
            strip.fabric = fabric;
        }
        d.meshing_edge
            .insert(id.clone(), ((to - from) * 1.2).clamp(0.004, 0.012));
        d.pieces.push(strip);
        if let Some((p, w)) = &placement {
            d.sleeves.push((id.clone(), p.clone(), *w));
        }
        // The previous piece's outer edge to this strip's inner one: they run opposite ways.
        d.sew(
            &format!("{id}-seam"),
            vec![(previous.clone(), "free".into())],
            vec![(id.clone(), "attach".into())],
            true,
            false,
        );
        if closing {
            d.sew(
                &format!("{id}-closing"),
                vec![(id.clone(), "end-b".into())],
                vec![(id.clone(), "end-a".into())],
                true,
                false,
            );
        }
        previous = id;
    }
    Ok(())
}
