//! Lingerie drafted from the avatar's measurements after the drafting chapters of Pamela
//! Powell's *Lingerie Design: A Complete Course* (Laurence King, 2016), re-expressed as the
//! other blocks are: the book's constructions are followed in their principles, the geometry
//! is drafted here from the body, and nothing of the book (text, tables, figures) is copied.
//!
//! **The underwired bra** (`kind: bra`). The book sizes the band from the underbust (its inch
//! measure brought up to an even band size) and the cup from the bust less the underbust (an
//! inch a cup), takes the underwire those sizes wear, and draws the cup from the wire's
//! circle: the lower cup is the lower half of the circle, slashed from the bust line and
//! spread by the breast's width increase (a quarter of the bust less a quarter of the
//! underbust), the top cup the upper half, and the band is built round the circle, a bridge
//! at the centre front, the quarter bust along its top and the quarter underbust along its
//! bottom out to the side seam and again to the centre back, where hooks close it under a
//! top edge curving down from the strap. Here the wire's inside diameter follows the trade's
//! sizes (about 97 mm for a 30 wire and 4 mm more a size), the lower cup is two quarters whose
//! centre seams bow out by half the width increase (two convex edges sewn together stand out
//! as a dome, as the corsets' gores and the boxer briefs' pouch do), the top cup is the two
//! upper quarters joined across the apex, opened by the width increase, with a strap tab on
//! the side quarter, a neckline sloping to the bridge and an armhole scooped to the wire's
//! tail, which rises 36° above the bust line at the side, and the band has the cups' circle
//! cut out of it. The straps are strips as wide as the tabs, laid over the avatar's shoulders
//! and as long as the path over them. The strapless block rounds the top cup off without a
//! tab; the long-line block (a bustier) runs the band down to the waist and has no straps.
//!
//! **The girdle** (`kind: girdle`). The book's full girdle is drafted on the lines of the body
//! (underbust, waist, top hip, low hip, the tops of the thighs), each girth less the powernet's
//! measured stretch, with a non-stretch control panel over the tummy shaped like a diamond
//! from the bra's bridge to the crotch, side front panels out to the side seams and a back
//! panel, the hem shorter in front and curving down behind; the roll-on follows it from the
//! waist down. Here the girths are the body's own at those lines, taken in
//! [`GIRDLE_EASE`] (the stretch knit is softer than powernet), the control panel is a
//! diamond-sided front panel cut from the same knit, and the thigh line's girth is read from
//! the hip's.
use super::corset::LAYER_GAP;
use super::outerwear::{sew_flat, sew_pair};
use super::underwear::{Wrap, bowed, samples_at, wrap};
use super::{
    Body, BraStyle, Draft, GarmentSpec, GirdleStyle, Piece, Seg, curved, mirror_path, seg,
    symmetric,
};
use crate::avatar::MeshCollider;
use crate::garment::template::{PanelWrap, Placement};
use glam::{DVec2, DVec3};

/// The strap's width (and its tab's and seat's), metres.
const STRAP: f64 = 0.015;
/// How far the strap tab rises off the cup's circle, metres.
const TAB: f64 = 0.02;
/// How high above the bust line the bridge's top lies, metres.
const BRIDGE_RISE: f64 = 0.013;
/// How far above the bust line the wire's tail reaches at the side, as an angle.
const TAIL_DEGREES: f64 = 36.;
/// Where the strap tab sits on the side quarter, as an angle above the bust line.
const TAB_DEGREES: f64 = 55.;
/// How far the cups start outside the band, in layers: the top cup and the lower front cup
/// on one ring, the lower side cup, which overlaps the lower front cup across the apex when
/// flat, a ring further out, and the left cups a ring outside the right ones.
const CUP_LAYERS: f64 = 2.;
/// The cups' start keeps this far off the avatar, metres.
const START_CLEARANCE: f64 = 0.004;
/// The demi cup's neckline (and the bridge's top) above the bust line, metres: the book's
/// inch over the apex.
const DEMI_NECK: f64 = 0.025;
/// The demi cup's wire tail above the bust line, as an angle: the book's wire about 3.8 cm
/// shorter than a regular one, taken off the tail.
const DEMI_TAIL_DEGREES: f64 = 5.;
/// Where the partial band's wing leaves the lower side cup, as an angle below the bust line.
const DEMI_WING_DEGREES: f64 = 50.;
/// The partial band's side seam and the back band's bottom raised this much, metres.
const PARTIAL_RAISE: f64 = 0.01;
/// The soft bra's band extension: the side seam's top this much above the wing level.
const EXT_RISE: f64 = 0.02;
/// Pieces sewn edge to edge on one ring start this far apart, metres.
const GAP: f64 = 0.004;

/// A cubic along the arc of the circle of radius `r` about `c` from angle `a0` to `a1`
/// (radians, in a frame whose y runs down: 0 is +x, π/2 straight down, either way round),
/// as a segment named `name` starting at the arc's start. A quarter is good to a third of a
/// millimetre in a thousand.
fn arc(c: DVec2, r: f64, a0: f64, a1: f64, name: &str) -> Seg {
    let k = 4. / 3. * ((a1 - a0) / 4.).tan();
    let p = |a: f64| c + r * DVec2::new(a.cos(), a.sin());
    let t = |a: f64| DVec2::new(-a.sin(), a.cos());
    let (p0, p1) = (p(a0), p(a1));
    curved(p0, name, p0 + t(a0) * (k * r), p1 - t(a1) * (k * r))
}

/// `outline` moved by `by`.
fn shifted(outline: Vec<Seg>, by: DVec2) -> Vec<Seg> {
    outline
        .into_iter()
        .map(|s| Seg {
            at: s.at + by,
            bend: s.bend.map(|[a, b]| [a + by, b + by]),
            ..s
        })
        .collect()
}

/// A segment from `a` to `b` (the next segment's start) bowed sideways by `bow` toward +x
/// when `toward` is positive, its widest in the middle.
fn bowed_seg(a: DVec2, b: DVec2, toward: f64, bow: f64, name: &str) -> Seg {
    let [c1, c2] = bowed(a, b, toward, bow, 0.5);
    curved(a, name, c1, c2)
}

/// The underbust: the torso's girth 7.5 cm (at 1.75 m) under the bust line, where the
/// ribcage lies under the breast, as (height, girth). The avatars' torsos narrow smoothly
/// from the bust to the waist, with no crease to find.
fn underbust(body: &Body) -> (f64, f64) {
    let y = body.bust_y - 0.075 * body.scale();
    (y, body.girth_at(y))
}

/// The bra's size for a body: its band size (the underbust in inches plus four, brought up
/// to an even number), its cup (an inch of bust over the underbust a cup, from A) and its
/// wire's inside diameter, metres (the wire a size for each cup over a B: a 34B, a 32C and a
/// 36A share a wire; about 97 mm for a 30 wire and 4 mm more a size).
fn sizing(bust: f64, underbust: f64) -> (u32, usize, f64) {
    let band = ((underbust / 0.0254 + 4.).ceil() as u32).next_multiple_of(2);
    let cup = (((bust - underbust) / 0.0254).round() as i64).clamp(1, 10) as usize;
    let wire = (band as i64 + 2 * (cup as i64 - 2)).clamp(28, 56);
    (band, cup, 0.097 + 0.004 * (wire - 30) as f64)
}

const CUPS: [&str; 10] = ["A", "B", "C", "D", "DD", "E", "F", "FF", "G", "GG"];

/// The bust point's distance from the centre line along the body's contour at the bust
/// line, metres: 9 cm at 1.75 m, further on a full bust (the bodice blocks' bust point),
/// measured by rays from the front.
fn apex_along(collider: &MeshCollider, body: &Body) -> f64 {
    let s = body.scale();
    let bust = body.bust;
    let front_z = body.torso_z[0];
    let apex_x = 0.09 * s * (bust / (0.86 * s)).clamp(0.9, 1.3);
    let (mut along, mut prev) = (0., None::<DVec3>);
    let mut x = 0.;
    while x <= apex_x {
        let origin = DVec3::new(x, body.bust_y, front_z + 0.5);
        if let Some((t, _)) = collider.first_hit(origin, DVec3::NEG_Z, 1.) {
            let p = origin + DVec3::NEG_Z * t;
            if let Some(q) = prev {
                along += p.distance(q);
            }
            prev = Some(p);
        }
        x += 0.005;
    }
    if along > 0.05 { along } else { apex_x }
}

/// The band's wrap round the body (front pieces `front`, the back `back`, between the world
/// heights `lo` and `hi`), and what the cups' rings need of it: the half width and radius of
/// the front's half-cylinder and the z its axis sits at.
fn wrap_band(
    d: &mut Draft,
    body: &Body,
    vertices: Option<&[DVec3]>,
    front: &[&str],
    back: &str,
    lo: f64,
    hi: f64,
) -> Result<(f64, f64, f64), String> {
    let trunk = body.arms[0][0].x.abs().min(body.arms[1][0].x.abs());
    wrap(
        d,
        body,
        vertices,
        &Wrap {
            front,
            back: &[back],
            lo,
            hi,
            trunk,
            side: trunk,
            bulge: None,
        },
    )?;
    let w = &d
        .wraps
        .iter()
        .find(|(id, _)| id == front[0])
        .ok_or("the band was not wrapped")?
        .1;
    let b = w.radius_m.abs();
    Ok((
        w.half_width_m.unwrap_or(b),
        b,
        d.piece(front[0]).origin.z - b,
    ))
}

/// Places the cups (`id`, ring) on concentric rings outside the band's front: each on its
/// ring and further out until every point of it starts [`START_CLEARANCE`] clear of the
/// avatar; the left cups a ring outside the right ones.
fn ring_cups(
    d: &mut Draft,
    body: &Body,
    collider: &MeshCollider,
    cups: &[(&str, f64)],
    (a, b, z0): (f64, f64, f64),
) -> Result<(), String> {
    for &(id, layers) in cups {
        for side in ["right", "left"] {
            let id = format!("{id}-{side}");
            let pts = samples_at(&d.piece(&id).outline, 0.01);
            let layers = layers + f64::from(side == "left");
            let mut g = layers * LAYER_GAP;
            let wrap_of = |g: f64| PanelWrap {
                axis_x_m: 0.,
                radius_m: b + g,
                max_angle_degrees: 90.,
                half_width_m: Some(a + g),
                taper_per_m: None,
            };
            let clear = |g: f64| {
                let wr = wrap_of(g);
                pts.iter().all(|p| {
                    let q = wr.bend(DVec3::new(p.x, -p.y, 0.));
                    let world = DVec3::new(q.x, body.shoulder_y + q.y, z0 + b + g + q.z);
                    collider.signed_distance(world) >= START_CLEARANCE
                })
            };
            while !clear(g) {
                g += LAYER_GAP;
                if g > layers * LAYER_GAP + 0.1 {
                    return Err(format!(
                        "The bra's {id} could not start clear of this avatar"
                    ));
                }
            }
            let p = d
                .pieces
                .iter_mut()
                .find(|p| p.id == id)
                .expect("the compiler names its own pieces");
            p.origin.z = z0 + b + g;
            d.wraps.push((id, wrap_of(g)));
        }
    }
    Ok(())
}

/// Straps `width` wide over the avatar's shoulders at `sx` from the centre line: from the
/// seat on the back (`y_seat`, world) up over the shoulder and down to the tab on the cup
/// (`y_tab`), plus 2 cm of ease; each sewn down to its front edges (a chain, run the other
/// way) and to the back band's `strap-{side}` edge.
#[allow(clippy::too_many_arguments)]
fn straps(
    d: &mut Draft,
    body: &Body,
    collider: &MeshCollider,
    sx: f64,
    width: f64,
    y_seat: f64,
    y_tab: f64,
    front_edges: &dyn Fn(&str) -> Vec<(String, String)>,
) {
    straps_to(
        d,
        body,
        collider,
        sx,
        width,
        y_seat,
        y_tab,
        front_edges,
        "band-back",
    );
}

/// [`straps`] sewn at the back to `back_piece`'s `strap-{side}` edge.
#[allow(clippy::too_many_arguments)]
fn straps_to(
    d: &mut Draft,
    body: &Body,
    collider: &MeshCollider,
    sx: f64,
    width: f64,
    y_seat: f64,
    y_tab: f64,
    front_edges: &dyn Fn(&str) -> Vec<(String, String)>,
    back_piece: &str,
) {
    let [front_z, back_z] = body.torso_z;
    let zc = (front_z + back_z) / 2.;
    let hit = |origin: DVec3, dir: DVec3| {
        collider
            .first_hit(origin, dir, 1.)
            .map(|(t, _)| origin + dir * t)
    };
    let seat_on = hit(DVec3::new(sx, y_seat, back_z - 0.3), DVec3::Z).unwrap_or(DVec3::new(
        sx,
        y_seat,
        0.6 * back_z,
    ));
    let top_on = hit(DVec3::new(sx, body.shoulder_y + 0.3, zc), DVec3::NEG_Y)
        .unwrap_or(DVec3::new(sx, body.shoulder_y, zc));
    let tab_on = hit(DVec3::new(sx, y_tab, front_z + 0.3), DVec3::NEG_Z).unwrap_or(DVec3::new(
        sx,
        y_tab,
        0.5 * front_z,
    ));
    let length = seat_on.distance(top_on) + top_on.distance(tab_on) + 0.02;
    let o = vec![
        seg(0., 0., "long-1"),
        seg(length, 0., "back-end"),
        seg(length, width, "long-2"),
        seg(0., width, "front-end"),
    ];
    for (side, sign) in [("right", 1.), ("left", -1.)] {
        let id = format!("strap-{side}");
        d.pieces.push(Piece::new(
            &id,
            &format!("strap {side}"),
            o.clone(),
            DVec3::ZERO,
        ));
        // Turned to lie along z over the shoulder, its length running from the front to
        // the back and its width along +x, so its back end runs +x and its front end −x.
        d.sleeves.push((
            id.clone(),
            Placement {
                translation: DVec3::new(sign * sx - width / 2., top_on.y + 0.05, zc + length / 2.),
                rotation_degrees: DVec3::new(-90., 0., 90.),
            },
            None,
        ));
        d.meshing_edge.insert(id.clone(), 0.012);
        d.sew(
            &format!("strap-front-{side}"),
            vec![(id.clone(), "front-end".into())],
            front_edges(side),
            true,
            false,
        );
        d.sew(
            &format!("strap-back-{side}"),
            vec![(id.clone(), "back-end".into())],
            vec![(back_piece.to_owned(), format!("strap-{side}"))],
            false,
            false,
        );
    }
}

/// Drafts an underwired bra into `d` for a stretch knit whose ease is `e` (negative: the
/// band closes under the body).
pub(super) fn bra(
    d: &mut Draft,
    spec: &GarmentSpec,
    body: &Body,
    vertices: Option<&[DVec3]>,
    e: f64,
) -> Result<(), String> {
    let style = spec.bra.unwrap_or_default();
    match style {
        BraStyle::Triangle => return triangle_bra(d, body, vertices, e),
        BraStyle::Sports => return sports_bra(d, body, vertices, e),
        _ => {}
    }
    let frame = |y: f64| body.shoulder_y - y;
    let (ub_y, ub) = underbust(body);
    let bust = body.bust;
    if bust - ub < 0.015 {
        return Err(
            "This avatar's bust is within 1.5 cm of its underbust: a bra has no cup to draft, \
             a bralette fits it"
                .into(),
        );
    }
    let (band_size, cup, wire) = sizing(bust, ub);
    let r = wire / 2.;
    // The breast's width increase: a quarter of the bust less a quarter of the underbust.
    let w = ((bust - ub) / 4.).clamp(0.015, 0.05);
    let collider = MeshCollider::new(body.surface.clone(), 1.0)?;
    // The bust point along the body's contour; the cup's circle is centred there, so the
    // bridge is what the wire leaves of that length.
    let apex = apex_along(&collider, body);
    let bridge = (apex - r).clamp(0.012, 0.03);
    if std::env::var_os("LINGERIE_DEBUG").is_some() {
        let profile: Vec<String> = body
            .torso
            .iter()
            .filter(|(y, _)| *y > body.waist_y - 0.02 && *y < body.bust_y + 0.04)
            .map(|(y, g)| format!("{:.0}:{:.1}", (y - body.bust_y) * 100., g * 100.))
            .collect();
        eprintln!(
            "bra: bust {:.1} cm at y {:.1}, underbust {:.1} cm at y {:.1} ({:+.1}), waist \
             {:.1} at {:+.1}: band {band_size}, cup {}, wire {:.0} mm, apex {:.1} cm along, \
             bridge {:.1} cm; torso (cm from the bust line: girth cm) {}",
            bust * 100.,
            body.bust_y * 100.,
            ub * 100.,
            ub_y * 100.,
            (ub_y - body.bust_y) * 100.,
            body.waist * 100.,
            (body.waist_y - body.bust_y) * 100.,
            CUPS[cup - 1],
            wire * 1000.,
            apex * 100.,
            bridge * 100.,
            profile.join(" ")
        );
    }
    let x_c = bridge + r;
    // The band's side seam: the quarter bust along the top, the quarter underbust along the
    // bottom, both from the centre front with the bridge inside them (the book lays the
    // quarter girths out from the wire's circle and takes the knit's stretch off them; here
    // the knit's negative ease is the band's whole girth, so the band grips as the briefs'
    // waist does: a bridge on top of the quarters would give the knit back its ease).
    let (x_top, x_under) = (bust * (1. + e) / 4., ub * (1. + e) / 4.);
    if x_top < x_c + r + 0.015 {
        return Err("This avatar's wire reaches its side seams: no bra block fits it".into());
    }
    let demi = style == BraStyle::Demi;
    let soft = style == BraStyle::Soft;
    let tail = if demi {
        DEMI_TAIL_DEGREES
    } else {
        TAIL_DEGREES
    }
    .to_radians();
    // The bridge's top (and the demi cup's neckline) above the bust line.
    let rise = if demi { DEMI_NECK } else { BRIDGE_RISE };
    let phi = DEMI_WING_DEGREES.to_radians();
    let y_b = frame(body.bust_y);
    let y_wing = y_b - r * tail.sin();
    let y_under = y_b + r - 0.005;
    let long = style == BraStyle::LongLine;
    let straps = matches!(style, BraStyle::Full | BraStyle::Demi | BraStyle::Soft);
    // Long-line: the band runs down to the waist, or at least 4 cm under the wire on a
    // figure whose waist lies no lower than that.
    let hem_y = body.waist_y.min(body.bust_y - r - 0.035);
    let hem_girth = if long { body.girth_at(hem_y) } else { ub };
    let (y_hem, x_hem, hooks) = if long {
        (frame(hem_y), hem_girth * (1. + e) / 4., 0.08)
    } else {
        (
            y_under - if demi { PARTIAL_RAISE } else { 0. },
            x_under,
            0.05,
        )
    };
    let y_hook = y_hem - hooks;
    // The straps' line: from the tab's middle, no further out than six tenths of the way
    // along the shoulder.
    let c = DVec2::new(x_c, y_b);
    // The strap tab on the side quarter; on the demi cup where the lowered neckline meets
    // the circle.
    let theta = if demi {
        (rise / r).min(0.95).asin()
    } else {
        TAB_DEGREES.to_radians()
    };
    let tab_x = x_c + w / 2. + r * theta.cos() - STRAP / 2.;
    let sx = tab_x.min(0.6 * body.shoulders / 2.);
    if straps && sx + STRAP / 2. > bust * (1. + e) / 4. - 0.01 {
        return Err("This avatar's back is too narrow for the bra's strap seats".into());
    }

    let (pi, half) = (std::f64::consts::PI, std::f64::consts::FRAC_PI_2);
    // The lower cups, about the apex (y down, the bust line at y = 0, +x toward the side):
    // the quarter under the bust line to the front and the quarter to the side, each spread
    // half the width increase along the bust line, its centre seam bowed out as much.
    let lower_front = shifted(
        vec![
            bowed_seg(
                DVec2::new(w / 2., 0.),
                DVec2::new(0., r),
                1.,
                w / 2.,
                "centre",
            ),
            arc(DVec2::ZERO, r, half, pi, "wire"),
            seg(-r, 0., "cross"),
        ],
        // A gap under the top cup, which starts on the same ring.
        c + DVec2::new(0., GAP),
    );
    let mut lower_side = vec![seg(-w / 2., 0., "cross")];
    if demi {
        // The partial band's wing takes the cup's side down to `phi`; the rest of the wire's
        // edge is free (channelling only).
        lower_side.push(arc(DVec2::ZERO, r, 0., phi, "wire"));
        lower_side.push(arc(DVec2::ZERO, r, phi, half, "wire-free"));
    } else {
        lower_side.push(arc(DVec2::ZERO, r, 0., half, "wire"));
    }
    lower_side.push(bowed_seg(
        DVec2::new(0., r),
        DVec2::new(-w / 2., 0.),
        -1.,
        w / 2.,
        "centre",
    ));
    let lower_side = shifted(lower_side, c);
    // The top cup: the two upper quarters, their centres the width increase apart, joined
    // across the apex; the bridge edge rises off the bust line at the front, the wire's tail
    // at the side.
    let (cf, cs) = (DVec2::new(-w / 2., 0.), DVec2::new(w / 2., 0.));
    let f = cf + DVec2::new(-r, 0.);
    let fb = f + DVec2::new(0., -rise);
    let s_pt = cs + DVec2::new(r, 0.);
    let j = cs + r * DVec2::new(tail.cos(), -tail.sin());
    let p = cs + r * DVec2::new(theta.cos(), -theta.sin());
    let (tab_in, tab_out) = (p + DVec2::new(-STRAP, -TAB), p + DVec2::new(0., -TAB));
    let mut top = Vec::new();
    if straps {
        top.push(bowed_seg(
            fb,
            tab_in,
            -1.,
            0.1 * fb.distance(tab_in),
            "neckline",
        ));
        top.push(seg(tab_in.x, tab_in.y, "shoulder"));
        top.push(seg(tab_out.x, tab_out.y, "tab-outer"));
        top.push(bowed_seg(p, j, -1., 0.15 * r, "armhole"));
    } else {
        let t = cs + DVec2::new(0.15 * r, -0.9 * r);
        top.push(bowed_seg(fb, t, -1., 0.08 * fb.distance(t), "neckline"));
        top.push(bowed_seg(t, j, 1., 0.08 * t.distance(j), "armhole"));
    }
    top.push(arc(cs, r, -tail, 0., "wire-side"));
    top.push(seg(s_pt.x, s_pt.y, "cross-side"));
    top.push(seg(0., 0., "cross-front"));
    top.push(seg(f.x, f.y, "wire-bridge"));
    let top = shifted(top, c);

    // The band's front: the bridge between the cups' circles, the wings beside them out to
    // the side seams, the bottom dipping a centimetre under the wire. The demi cup's partial
    // band has nothing under the cups: a bridge between the cups' inner lower quarters and a
    // wing a side from the cup's side (from `phi` below the bust line up to the wire's tail)
    // to the side seam, the three joined only through the cups. The soft bra's band goes on
    // up the underarm along the cup's armhole and tab to the strap, its side seam higher.
    let y_bt = y_b - rise;
    let ext = if soft { EXT_RISE } else { 0. };
    let mut band_front_pieces: Vec<(String, String, Vec<Seg>)> = Vec::new();
    if demi {
        let bridge_bottom = DVec2::new(0., y_b + r - PARTIAL_RAISE - 0.005);
        let right = vec![
            seg(0., y_bt, "bridge-top-right"),
            seg(x_c - r, y_bt, "wire-bridge-right"),
            arc(c, r, pi, half, "wire-under-right-1"),
            // The bridge reaches 8 mm under the circle's bottom, then its bottom edge rises
            // to the centre front.
            seg(x_c, y_b + r, "under-right"),
            curved(
                DVec2::new(x_c, y_b + r + 0.008),
                "bottom-right",
                DVec2::new(0.6 * x_c, y_b + r + 0.008),
                DVec2::new(0.3 * x_c, bridge_bottom.y),
            ),
        ];
        band_front_pieces.push((
            "bridge".into(),
            "bridge".into(),
            symmetric(right, bridge_bottom),
        ));
        let start = c + r * DVec2::new(phi.cos(), phi.sin());
        let b_pt = DVec2::new(x_hem, y_hem);
        let wing = vec![
            arc(c, r, phi, 0., "wire-under-right-2"),
            arc(c, r, 0., -tail, "wire-under-right-3"),
            seg(x_c + r * tail.cos(), y_wing, "wing-top-right"),
            seg(x_top, y_wing, "side-right"),
            curved(
                b_pt,
                "bottom-right",
                DVec2::new(b_pt.x - 0.35 * (b_pt.x - start.x), y_hem + 0.004),
                DVec2::new(start.x + 0.35 * (b_pt.x - start.x), start.y + 0.012),
            ),
        ];
        let left = mirror_path(&wing, wing[0].at);
        band_front_pieces.push(("wing-right".into(), "wing right".into(), wing));
        band_front_pieces.push(("wing-left".into(), "wing left".into(), left));
    } else {
        let mut right = vec![
            seg(0., y_bt, "bridge-top-right"),
            seg(x_c - r, y_bt, "wire-bridge-right"),
            arc(c, r, pi, half, "wire-under-right-1"),
            arc(c, r, half, 0., "wire-under-right-2"),
            arc(c, r, 0., -tail, "wire-under-right-3"),
        ];
        if soft {
            // The cup's armhole and tab, carried over to the band from the band's own tail
            // point (the top cup's side quarter is half the spread further out than the
            // band's circle), so the edges are as long as the cup's.
            let j_b = DVec2::new(x_c + r * tail.cos(), y_wing);
            let off = j_b - j;
            let (p_b, tab_out_b) = (p + off, tab_out + off);
            if p_b.x > x_top - 0.01 {
                return Err(
                    "This avatar's wire reaches its side seams: the soft bra's band has no room \
                     beside the cup"
                        .into(),
                );
            }
            right.push(bowed_seg(j_b, p_b, -1., 0.15 * r, "armhole-right"));
            right.push(seg(p_b.x, p_b.y, "tab-side-right"));
            right.push(seg(tab_out_b.x, tab_out_b.y, "extension-top-right"));
            right.push(seg(x_top, y_wing - ext, "side-right"));
        } else {
            right.push(seg(x_c + r * tail.cos(), y_wing, "wing-top-right"));
            right.push(seg(x_top, y_wing, "side-right"));
        }
        let cf_bottom = if long {
            right.push(seg(x_hem, y_hem, "hem-right"));
            DVec2::new(0., y_hem)
        } else {
            right.push(curved(
                DVec2::new(x_hem, y_hem),
                "bottom-right",
                DVec2::new(x_c + 0.4 * r, y_b + r + 0.01),
                DVec2::new(x_c - 0.4 * r, y_b + r + 0.01),
            ));
            DVec2::new(0., y_b + r - 0.01)
        };
        band_front_pieces.push((
            "band-front".into(),
            "band front".into(),
            symmetric(right, cf_bottom),
        ));
    }
    let front_ids: Vec<String> = band_front_pieces.iter().map(|p| p.0.clone()).collect();
    // The band's back: the quarter bust along the top from the side seam, the quarter
    // underbust (the quarter waist, long-line) along the bottom, its top edge curving down
    // from the strap seat to the hooks at the centre back.
    let (xtb, xbb) = (bust * (1. + e) / 4., hem_girth * (1. + e) / 4.);
    let xg = if straps { sx - STRAP / 2. } else { xtb / 2. };
    let mut right = vec![curved(
        DVec2::new(0., y_hook),
        "back-top-right",
        DVec2::new(0.35 * xg, y_hook),
        DVec2::new(0.65 * xg, y_wing),
    )];
    if straps {
        right.push(seg(xg, y_wing, "strap-right"));
        right.push(seg(xg + STRAP, y_wing, "top-side-right"));
    } else {
        right.push(seg(xg, y_wing, "top-side-right"));
    }
    right.push(seg(xtb, y_wing - ext, "side-right"));
    right.push(seg(xbb, y_hem, "bottom-right"));
    let band_back = symmetric(right, DVec2::new(0., y_hem));

    let at = DVec3::new(0., body.shoulder_y, 0.);
    for (id, name, outline) in band_front_pieces {
        d.pieces.push(Piece::new(&id, &name, outline, at));
    }
    d.pieces
        .push(Piece::new("band-back", "band back", band_back, at));
    for (id, name, outline) in [
        ("top-cup", "top cup", top),
        ("lower-front-cup", "lower front cup", lower_front),
        ("lower-side-cup", "lower side cup", lower_side),
    ] {
        let left = mirror_path(&outline, outline[0].at);
        d.pieces.push(Piece::new(
            &format!("{id}-right"),
            &format!("{name} right"),
            outline,
            at,
        ));
        d.pieces.push(Piece::new(
            &format!("{id}-left"),
            &format!("{name} left"),
            left,
            at,
        ));
    }
    for side in ["right", "left"] {
        let (top, lf, ls) = (
            format!("top-cup-{side}"),
            format!("lower-front-cup-{side}"),
            format!("lower-side-cup-{side}"),
        );
        sew_pair(
            d,
            &format!("cup-centre-{side}"),
            &lf,
            &ls,
            "centre",
            "centre",
        );
        sew_pair(
            d,
            &format!("cup-front-{side}"),
            &top,
            &lf,
            "cross-front",
            "cross",
        );
        sew_pair(
            d,
            &format!("cup-side-{side}"),
            &top,
            &ls,
            "cross-side",
            "cross",
        );
        // The band piece each cup edge is sewn to: the partial band's bridge and wings, else
        // the one front.
        let bridge_piece = if demi {
            "bridge".to_owned()
        } else {
            "band-front".to_owned()
        };
        let wing_piece = if demi {
            format!("wing-{side}")
        } else {
            "band-front".to_owned()
        };
        sew_pair(
            d,
            &format!("wire-front-{side}"),
            &lf,
            &bridge_piece,
            "wire",
            &format!("wire-under-{side}-1"),
        );
        sew_pair(
            d,
            &format!("wire-side-{side}"),
            &ls,
            &wing_piece,
            "wire",
            &format!("wire-under-{side}-2"),
        );
        sew_pair(
            d,
            &format!("wire-tail-{side}"),
            &top,
            &wing_piece,
            "wire-side",
            &format!("wire-under-{side}-3"),
        );
        sew_pair(
            d,
            &format!("bridge-{side}"),
            &top,
            &bridge_piece,
            "wire-bridge",
            &format!("wire-bridge-{side}"),
        );
        if soft {
            sew_pair(
                d,
                &format!("extension-{side}"),
                &top,
                "band-front",
                "armhole",
                &format!("armhole-{side}"),
            );
            sew_pair(
                d,
                &format!("extension-tab-{side}"),
                &top,
                "band-front",
                "tab-outer",
                &format!("tab-side-{side}"),
            );
        }
        sew_pair(
            d,
            &format!("band-{side}"),
            &wing_piece,
            "band-back",
            &format!("side-{side}"),
            &format!("side-{side}"),
        );
        d.meshing_edge.insert(top.clone(), 0.012);
        d.meshing_edge.insert(lf.clone(), 0.012);
        d.meshing_edge.insert(ls.clone(), 0.012);
    }

    // The band round the body, the cups on concentric rings outside its front.
    let front_refs: Vec<&str> = front_ids.iter().map(String::as_str).collect();
    let abz = wrap_band(
        d,
        body,
        vertices,
        &front_refs,
        "band-back",
        body.shoulder_y - y_hem - 0.02,
        body.bust_y + r + 0.03,
    )?;
    // The top cups, opened by the width increase, reach past the bridge toward the centre
    // front: the left cups start a ring outside the right ones, so the two halves begin
    // apart there; the lower side cup overlaps the lower front cup across the apex when
    // flat, a ring further out.
    ring_cups(
        d,
        body,
        &collider,
        &[
            ("top-cup", CUP_LAYERS),
            ("lower-front-cup", CUP_LAYERS),
            ("lower-side-cup", CUP_LAYERS + 1.),
        ],
        abz,
    )?;

    if straps {
        // The tab's top and the seat both run +x on either side (the left pieces are the
        // right's mirror images, whose edges keep their direction along x).
        let y_seat = body.shoulder_y - y_wing;
        let y_tab = body.bust_y + r * theta.sin() + TAB;
        self::straps(d, body, &collider, sx, STRAP, y_seat, y_tab, &|side| {
            vec![(format!("top-cup-{side}"), "shoulder".into())]
        });
    }

    let what = match style {
        BraStyle::Full => "an underwired bra",
        BraStyle::Strapless => "a strapless underwired bra",
        BraStyle::LongLine => "a long-line bra (a bustier)",
        BraStyle::Demi => "a demi bra on a partial band",
        BraStyle::Soft => "a soft-cup bra (no wire)",
        BraStyle::Triangle | BraStyle::Sports => unreachable!("drafted on their own"),
    };
    let on_wire = if soft {
        format!("the wire's {:.0} mm circle, no wire", wire * 1000.)
    } else if demi {
        format!(
            "a {:.0} mm wire cut short at the side, the neckline {:.0} mm over the bust point",
            wire * 1000.,
            DEMI_NECK * 1000.
        )
    } else {
        format!("a {:.0} mm wire", wire * 1000.)
    };
    d.built.push(format!(
        "{what}, a {band_size}{} by the underbust and bust: three-piece cups (a top cup and \
         two lower cups) on {on_wire}, a {:.0} mm bridge, the band {}{}",
        CUPS[cup - 1],
        bridge * 1000.,
        if long {
            "to the waist"
        } else if demi {
            "a bridge and two wings, nothing under the cups"
        } else if soft {
            "under the cups and up the underarm to the straps"
        } else {
            "under the wire"
        },
        if straps {
            format!(", {:.1} cm straps over the shoulders", STRAP * 100.)
        } else {
            String::new()
        }
    ));
    Ok(())
}

/// The triangle cup's bottom edge sags this much under the line of its corners, metres at
/// 1.75 m (the book's inch and a third).
const TRIANGLE_SAG: f64 = 0.033;
/// The triangle bra's band, metres at 1.75 m: the narrow band an elastic is threaded through.
const TRIANGLE_BAND: f64 = 0.02;
/// The triangle bra's straps, metres: thin.
const TRIANGLE_STRAP: f64 = 0.01;

/// The length of the outline segment from `a` (with its bend) to `b`, as the template
/// measures it (flattened).
fn seg_len(a: &Seg, b: DVec2) -> Result<f64, String> {
    match a.bend {
        None => Ok(a.at.distance(b)),
        Some([c1, c2]) => Ok(crate::garment::curves::flatten(
            [a.at, c1, c2, b],
            crate::garment::curves::FLATNESS_M,
        )?
        .windows(2)
        .map(|w| w[0].distance(w[1]))
        .sum()),
    }
}

/// Drafts a triangle-cup bra into `d` (Powell's triangle cup: a cup as wide and as tall as
/// twice the bust radius with the bust point midway, its bottom edge sagging an inch and a
/// third under its corners and the underarm corner dropped, shaped by a vertical seam over
/// the bust point; the bottom gathered onto a narrow band an elastic runs through; thin
/// straps. The book draws it for A and B cups; here it is drafted for any size as a design,
/// the wire's radius standing for the bust radius). Re-expressed: each cup is two halves
/// whose centre seams bow out by half the breast's width increase, so sewn they stand out
/// as a dome, and whose bottom edges, longer than the band's straight edge they are sewn
/// to, gather onto it.
fn triangle_bra(
    d: &mut Draft,
    body: &Body,
    vertices: Option<&[DVec3]>,
    e: f64,
) -> Result<(), String> {
    let s = body.scale();
    let frame = |y: f64| body.shoulder_y - y;
    let (_, ub) = underbust(body);
    let bust = body.bust;
    if bust - ub < 0.015 {
        return Err(
            "This avatar's bust is within 1.5 cm of its underbust: a triangle bra has no cup \
             to draft, a bralette fits it"
                .into(),
        );
    }
    let (band_size, cup, wire) = sizing(bust, ub);
    let r = wire / 2.;
    let w = ((bust - ub) / 4.).clamp(0.015, 0.05);
    let collider = MeshCollider::new(body.surface.clone(), 1.0)?;
    let x_c = apex_along(&collider, body);
    let y_b = frame(body.bust_y);
    let x_under = ub * (1. + e) / 4.;
    let sag = TRIANGLE_SAG * s;
    let half_strap = TRIANGLE_STRAP / 2.;
    // The cup's corners (band frame, y down): the tab at the top over the bust point, the
    // corners of the bottom line a radius out each way, the underarm corner 2 cm lower, the
    // bottom's middle a radius under the bust point.
    let a_c = DVec2::new(x_c, y_b - r);
    let (a_in, a_out) = (
        a_c - DVec2::new(half_strap, 0.),
        a_c + DVec2::new(half_strap, 0.),
    );
    let dd = DVec2::new(x_c - r, y_b + r - sag);
    let ff = DVec2::new(x_c + r, y_b + r - sag + 0.02 * s);
    let bb = DVec2::new(x_c, y_b + r);
    let inner = vec![
        bowed_seg(a_c, bb, 1., w / 2., "centre"),
        curved(
            bb,
            "bottom",
            DVec2::new(bb.x - 0.4 * r, bb.y),
            DVec2::new(dd.x + 0.4 * r, dd.y + 0.7 * sag),
        ),
        bowed_seg(dd, a_in, -1., 0.05 * dd.distance(a_in), "neckline"),
        seg(a_in.x, a_in.y, "tab"),
    ];
    let outer = vec![
        seg(a_c.x, a_c.y, "tab"),
        bowed_seg(a_out, ff, 1., 0.05 * a_out.distance(ff), "armhole"),
        curved(
            ff,
            "bottom",
            DVec2::new(ff.x - 0.4 * r, ff.y + 0.6 * (bb.y - ff.y)),
            DVec2::new(bb.x + 0.4 * r, bb.y),
        ),
        bowed_seg(bb, a_c, -1., w / 2., "centre"),
    ];
    // The bottom edges' length: the band's seat for the cup is as long, centred on the bust
    // point, so the sagging bottom lies onto the straight band; where the band has not the
    // room (a full cup on a narrow frame) the seat is what fits between the centre front
    // and the side seam and the bottom is gathered onto it, as the book gathers it.
    let bottom = seg_len(&inner[1], dd)? + seg_len(&outer[2], bb)?;
    let seat = bottom
        .min(2. * (x_under - 0.015 - x_c))
        .min(2. * (x_c - 0.005));
    if seat < 0.6 * bottom {
        return Err(
            "This avatar's triangle cups would not fit between its centre front and \
                    side seams"
                .into(),
        );
    }
    let gathered = bottom - seat > 1e-4;
    let depth = TRIANGLE_BAND * s;
    let y_t = bb.y + GAP;
    let band_front = symmetric(
        vec![
            seg(0., y_t, "bridge-right"),
            seg(x_c - seat / 2., y_t, "cup-right"),
            seg(x_c + seat / 2., y_t, "wing-top-right"),
            seg(x_under, y_t, "side-right"),
            seg(x_under, y_t + depth, "bottom-right"),
        ],
        DVec2::new(0., y_t + depth),
    );
    let sx = x_c.min(0.6 * body.shoulders / 2.);
    if sx + half_strap > x_under - 0.01 {
        return Err("This avatar's back is too narrow for the triangle bra's strap seats".into());
    }
    let band_back = symmetric(
        vec![
            seg(0., y_t, "back-top-right"),
            seg(sx - half_strap, y_t, "strap-right"),
            seg(sx + half_strap, y_t, "top-side-right"),
            seg(x_under, y_t, "side-right"),
            seg(x_under, y_t + depth, "bottom-right"),
        ],
        DVec2::new(0., y_t + depth),
    );
    let at = DVec3::new(0., body.shoulder_y, 0.);
    d.pieces
        .push(Piece::new("band-front", "band front", band_front, at));
    d.pieces
        .push(Piece::new("band-back", "band back", band_back, at));
    for (id, name, outline) in [
        ("inner-cup", "inner cup", inner),
        ("outer-cup", "outer cup", outer),
    ] {
        let left = mirror_path(&outline, outline[0].at);
        d.pieces.push(Piece::new(
            &format!("{id}-right"),
            &format!("{name} right"),
            outline,
            at,
        ));
        d.pieces.push(Piece::new(
            &format!("{id}-left"),
            &format!("{name} left"),
            left,
            at,
        ));
    }
    let r_ = |piece: &str, edge: &str| (piece.to_owned(), edge.to_owned());
    for side in ["right", "left"] {
        let (inner, outer) = (format!("inner-cup-{side}"), format!("outer-cup-{side}"));
        sew_pair(
            d,
            &format!("cup-centre-{side}"),
            &inner,
            &outer,
            "centre",
            "centre",
        );
        // The two halves' bottoms, in the order they run along the band.
        let bottoms = if side == "right" {
            vec![r_(&outer, "bottom"), r_(&inner, "bottom")]
        } else {
            vec![r_(&inner, "bottom"), r_(&outer, "bottom")]
        };
        sew_flat(
            d,
            &format!("cup-band-{side}"),
            bottoms,
            vec![r_("band-front", &format!("cup-{side}"))],
            gathered,
        );
        sew_pair(
            d,
            &format!("band-{side}"),
            "band-front",
            "band-back",
            &format!("side-{side}"),
            &format!("side-{side}"),
        );
        d.meshing_edge.insert(inner, 0.012);
        d.meshing_edge.insert(outer, 0.012);
    }
    let abz = wrap_band(
        d,
        body,
        vertices,
        &["band-front"],
        "band-back",
        body.shoulder_y - y_t - depth - 0.02,
        body.bust_y + r + 0.03,
    )?;
    ring_cups(
        d,
        body,
        &collider,
        &[("inner-cup", CUP_LAYERS), ("outer-cup", CUP_LAYERS + 1.)],
        abz,
    )?;
    straps(
        d,
        body,
        &collider,
        sx,
        TRIANGLE_STRAP,
        body.shoulder_y - y_t,
        body.bust_y + r,
        &|side| {
            vec![
                (format!("outer-cup-{side}"), "tab".into()),
                (format!("inner-cup-{side}"), "tab".into()),
            ]
        },
    );
    d.built.push(format!(
        "a triangle-cup bra, a {band_size}{} by the underbust and bust: two-piece triangle \
         cups {:.0} cm wide and tall over the bust point{} a {:.0} mm band, {:.0} mm straps \
         over the shoulders",
        CUPS[cup - 1],
        2. * r * 100.,
        if bottom - seat > 0.001 {
            format!(
                ", their bottoms gathered {:.0} mm onto",
                (bottom - seat) * 1000.
            )
        } else {
            ", on".to_owned()
        },
        depth * 1000.,
        TRIANGLE_STRAP * 1000.
    ));
    Ok(())
}

/// A sports bra is cut this share under the body's girths (compression: the book's sports
/// bra pushes the breast to the chest wall and eliminates bounce).
const SPORTS_EASE: f64 = -0.10;
/// The sports bra's straps, metres at 1.75 m.
const SPORTS_STRAP: f64 = 0.03;

/// Drafts a sports bra into `d`: band and cups in one (the book's sports bra integrates
/// them), a front from the underbust band up to a scooped neckline, a back whose two straps
/// meet at the centre back between the shoulder blades (a racer back, so the straps cannot
/// fall off the shoulders), no closure (pulled on over the head), cut [`SPORTS_EASE`] under
/// the body so the knit presses the breast to the chest. Re-expressed from the book's
/// description of the style; the panels are drafted from the body's lines here.
fn sports_bra(
    d: &mut Draft,
    body: &Body,
    vertices: Option<&[DVec3]>,
    e: f64,
) -> Result<(), String> {
    let s = body.scale();
    let frame = |y: f64| body.shoulder_y - y;
    let (ub_y, ub) = underbust(body);
    let bust = body.bust;
    let e = e.min(SPORTS_EASE);
    let y_b = frame(body.bust_y);
    let y_ub = frame(ub_y);
    let y_bot = y_ub + 0.04 * s;
    let y_wing = y_b - 0.01 * s;
    let y_neck = y_b - 0.06 * s;
    let y_root = y_b - 0.10 * s;
    let y_racer = y_b - 0.08 * s;
    if y_root < 0.04 {
        return Err("This avatar's bust is too close to its shoulders for a sports bra".into());
    }
    let (x_top, x_under) = (bust * (1. + e) / 4., ub * (1. + e) / 4.);
    // The straps' line: four tenths of the way along the shoulder, as the bralette's.
    let shoulder = (body.shoulders + 0.03) / 2.;
    let neck = (0.08 * shoulder / 0.22).min(shoulder - 0.04);
    let x_s = neck + 0.4 * (shoulder - neck);
    let w_s = SPORTS_STRAP * s;
    if x_s + w_s / 2. > x_top - 0.02 {
        return Err("This avatar's front is too narrow for the sports bra's straps".into());
    }
    let (root_in, root_out) = (
        DVec2::new(x_s - w_s / 2., y_root),
        DVec2::new(x_s + w_s / 2., y_root),
    );
    let side_top = DVec2::new(x_top, y_wing);
    let front = symmetric(
        vec![
            curved(
                DVec2::new(0., y_neck),
                "neck-right",
                DVec2::new(0.5 * root_in.x, y_neck),
                DVec2::new(root_in.x, y_neck - 0.5 * (y_neck - y_root)),
            ),
            seg(root_in.x, root_in.y, "shoulder-right"),
            curved(
                root_out,
                "armhole-right",
                DVec2::new(root_out.x, root_out.y + 0.6 * (side_top.y - root_out.y)),
                DVec2::new(root_out.x + 0.4 * (side_top.x - root_out.x), side_top.y),
            ),
            seg(side_top.x, side_top.y, "side-right"),
            seg(x_under, y_bot, "bottom-right"),
        ],
        DVec2::new(0., y_bot),
    );
    // The racer back: the two straps' seats side by side at the centre back, the top edge
    // scooping from the seat's outer corner down to the side seam.
    let back = symmetric(
        vec![
            seg(0., y_racer, "strap-right"),
            curved(
                DVec2::new(w_s, y_racer),
                "racer-right",
                DVec2::new(w_s, y_racer + 0.7 * (y_wing - y_racer)),
                DVec2::new(w_s + 0.5 * (x_top - w_s), y_wing),
            ),
            seg(x_top, y_wing, "side-right"),
            seg(x_under, y_bot, "bottom-right"),
        ],
        DVec2::new(0., y_bot),
    );
    let at = DVec3::new(0., body.shoulder_y, 0.);
    d.pieces.push(Piece::new("front", "front", front, at));
    d.pieces.push(Piece::new("back", "back", back, at));
    for side in ["right", "left"] {
        sew_pair(
            d,
            &format!("side-{side}"),
            "front",
            "back",
            &format!("side-{side}"),
            &format!("side-{side}"),
        );
    }
    let collider = MeshCollider::new(body.surface.clone(), 1.0)?;
    wrap_band(
        d,
        body,
        vertices,
        &["front"],
        "back",
        body.shoulder_y - y_bot - 0.02,
        body.shoulder_y - y_root + 0.03,
    )?;
    // The straps over the shoulders at the front roots' line; their back ends are sewn to
    // the racer's seats at the centre back, so they slant inward across the back.
    straps_to(
        d,
        body,
        &collider,
        x_s,
        w_s,
        body.shoulder_y - y_racer,
        body.shoulder_y - y_root,
        &|side| vec![("front".to_owned(), format!("shoulder-{side}"))],
        "back",
    );
    d.built.push(format!(
        "a sports bra, band and cups in one: a front from the underbust band to a neckline \
         {:.0} cm over the bust line, a racer back, {:.0} cm straps, no closure; its panels \
         cut {:.0} % under the body for compression",
        (y_b - y_neck) * 100.,
        w_s * 100.,
        -e * 100.
    ));
    Ok(())
}

/// A girdle is cut this share under the body's girths (the book takes the powernet's measured
/// stretch off, a fifth in its example; the stretch knit here is softer).
pub(super) const GIRDLE_EASE: f64 = -0.12;

/// Drafts a girdle into `d`: a front panel (the control panel) symmetric about the centre
/// front, a side front panel each side out to the side seams, and a back panel symmetric
/// about the centre back, from the top line down to the tops of the thighs.
pub(super) fn girdle(
    d: &mut Draft,
    spec: &GarmentSpec,
    body: &Body,
    vertices: Option<&[DVec3]>,
) -> Result<(), String> {
    let style = spec.girdle.unwrap_or_default();
    let s = body.scale();
    let e = GIRDLE_EASE;
    let frame = |y: f64| body.shoulder_y - y;
    if body.waist_y < body.hip_y + 0.06 || body.crotch_y > body.hip_y - 0.04 {
        return Err(
            "This avatar's waist, hip and crotch heights leave no room for a girdle".into(),
        );
    }
    // The lines (world heights) and the quarter girth at each, with the knit's ease: the
    // top (the waist, or under the bust), the waist, the top hip halfway to the hip, the
    // low hip and the tops of the thighs just under the crotch.
    let high = style == GirdleStyle::HighWaisted;
    let thigh_y = body.crotch_y - 0.025 * s;
    let mut lines: Vec<(f64, f64)> = Vec::new();
    if high {
        let y = body.bust_y - 0.075 * s;
        lines.push((y, body.girth_at(y)));
    }
    lines.push((body.waist_y, body.waist));
    let top_hip = (body.waist_y + body.hip_y) / 2.;
    lines.push((top_hip, body.girth_at(top_hip)));
    lines.push((body.hip_y, body.hip));
    // The book's example measures the tops of the thighs together 8 % under the hip.
    lines.push((thigh_y, 0.92 * body.hip));
    let q = |g: f64| g * (1. + e) / 4.;
    // The control panel's half width at each line: narrow at the top (the bra's bridge, or
    // the waist), widest at the top hip, back in at the thighs: the book's diamond.
    let cf = |i: usize| -> f64 {
        let n = lines.len();
        match n - i {
            // the thigh line, the low hip, the top hip, the waist, the top
            1 => 0.035 * s,
            2 => 0.06 * s,
            3 => 0.07 * s,
            4 => 0.045 * s,
            _ => 0.03 * s,
        }
    };
    let n = lines.len();
    let at = |i: usize, x: f64| DVec2::new(x, frame(lines[i].0));
    // The hem: level across the front panel, down 1.5 cm at the side seams and 3 cm at the
    // centre back.
    let (hem_side, hem_cb) = (0.015 * s, 0.03 * s);
    let origin = DVec3::new(0., body.shoulder_y, 0.);

    // The front (control) panel, symmetric about the centre front.
    let mut right = vec![seg(0., frame(lines[0].0), "top-right")];
    for i in 0..n - 1 {
        right.push(Seg {
            at: at(i, cf(i)),
            name: format!("control-right-{}", i + 1),
            bend: None,
        });
    }
    right.push(Seg {
        at: at(n - 1, cf(n - 1)),
        name: "hem-right".into(),
        bend: None,
    });
    let front = symmetric(right, at(n - 1, 0.));
    d.pieces.push(Piece::new(
        "panel-front",
        "front control panel",
        front,
        origin,
    ));

    // A side front panel: from the control line out to the side seam. It starts a gap in
    // from both (the same polylines moved along x, so the seams are exactly as long): on one
    // ring, edges that touch are not a start.
    let g = DVec2::new(GAP, 0.);
    let mut side = vec![Seg {
        at: at(0, cf(0)) + g,
        name: "top".into(),
        bend: None,
    }];
    for (i, line) in lines.iter().enumerate().take(n - 1) {
        side.push(Seg {
            at: at(i, q(line.1)) - g,
            name: format!("side-{}", i + 1),
            bend: None,
        });
    }
    let hem_out = at(n - 1, q(lines[n - 1].1)) + DVec2::new(0., hem_side);
    side.push(Seg {
        at: hem_out - g,
        name: "hem".into(),
        bend: None,
    });
    for i in (1..n).rev() {
        side.push(Seg {
            at: at(i, cf(i)) + g,
            name: format!("control-{i}"),
            bend: None,
        });
    }
    let side_left = mirror_path(&side, side[0].at);
    d.pieces.push(Piece::new(
        "side-front-right",
        "side front panel right",
        side,
        origin,
    ));
    d.pieces.push(Piece::new(
        "side-front-left",
        "side front panel left",
        side_left,
        origin,
    ));

    // The back panel, symmetric about the centre back.
    let mut right = vec![seg(0., frame(lines[0].0), "top-right")];
    for (i, line) in lines.iter().enumerate().take(n - 1) {
        right.push(Seg {
            at: at(i, q(line.1)),
            name: format!("side-right-{}", i + 1),
            bend: None,
        });
    }
    right.push(Seg {
        at: hem_out,
        name: "hem-right".into(),
        bend: None,
    });
    let back = symmetric(right, at(n - 1, 0.) + DVec2::new(0., hem_cb));
    d.pieces
        .push(Piece::new("panel-back", "back panel", back, origin));

    // Seams: the control lines and the side seams, each a chain down the lines.
    let r = |piece: &str, edge: String| (piece.to_owned(), edge);
    for side in ["right", "left"] {
        let sf = format!("side-front-{side}");
        sew_flat(
            d,
            &format!("control-{side}"),
            (1..n)
                .map(|i| r("panel-front", format!("control-{side}-{i}")))
                .collect(),
            (1..n).map(|i| r(&sf, format!("control-{i}"))).collect(),
            false,
        );
        sew_flat(
            d,
            &format!("side-{side}"),
            (1..n).map(|i| r(&sf, format!("side-{i}"))).collect(),
            (1..n)
                .map(|i| r("panel-back", format!("side-{side}-{i}")))
                .collect(),
            false,
        );
    }

    let trunk = body.leg[0].x + 0.16 * s;
    wrap(
        d,
        body,
        vertices,
        &Wrap {
            front: &["panel-front", "side-front-right", "side-front-left"],
            back: &["panel-back"],
            lo: thigh_y - 0.05 * s,
            hi: lines[0].0 + 0.03 * s,
            trunk,
            side: body.leg[0].x + 0.1 * s,
            bulge: None,
        },
    )?;
    d.built.push(format!(
        "a {} girdle: a diamond front control panel, side front panels and a back panel from \
         {} down to the tops of the thighs ({:.0} cm under the crotch), cut {:.0} % under the \
         body's girths, the hem {:.0} cm lower behind",
        if high { "high-waisted" } else { "roll-on" },
        if high { "under the bust" } else { "the waist" },
        (body.crotch_y - thigh_y) * 100.,
        -e * 100.,
        hem_cb * 100.
    ));
    Ok(())
}
