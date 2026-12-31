//! Gusseted corsets of the early and mid nineteenth century (the 1820 white cotton corset and
//! the 1875 corded and quilted corset of Volume 1): a back and a front panel a side, shaped
//! not by seams but by gussets set into slits, wedges of cloth that open the bust over the
//! breasts and the hem over the hips. The method is Mandy Barrington's, re-expressed as in
//! `corset.rs`: the panels' and gussets' widths are held as shares of the reduced girths (the
//! 1875's bust gussets are calculated, as the book does, from the front's waist and what the
//! half bust leaves), and the geometry is drafted here from the avatar.
//!
//! A gusset and its slit. The panel is cut with a narrow slit (1 cm wide at its base, a little
//! wider at the measurement row, running on to the edge), and the gusset is a wedge as wide at
//! the row as its table says, its sides exactly as long as the slit's. Sewn, the slit opens to
//! take the gusset, and the cloth rounds out: the slit's width is what the flat pattern keeps
//! of the panel's own cloth, the gusset's what it gains. The bust gussets rise from the
//! under-bust line to the top edge; the back hip gusset drops from the waist to the hem in a
//! parallel-sided slit; the 1875's front hip gusset is a wedge between the back and the
//! front from the waist down. The back is laced and the front has a busk, as the gored
//! corsets. Straps are not built.
use super::corset::{
    CHANNEL, EDGE_BOW, EYELET_CHANNEL, SIDE_TOP_OVER_BUST, arm_free_height, chain_in_order,
    internal_line, lace_centre_back, wrap,
};
use super::outerwear::sew_flat;
use super::{Body, CorsetStyle, Draft, GarmentSpec, Piece, curved, mirror_path, seg};
use glam::{DVec2, DVec3};

/// A corner's height: so many centimetres (on a 1.75 m body) beyond a base line, up for a
/// top corner and down for a bottom one.
#[derive(Clone, Copy)]
enum H {
    /// The measurement row (the bust row for a top, the lower mid-hip row for a bottom).
    Row(f64),
    /// A top: so far from the bust up toward the underarm, as a share.
    Underarm(f64, f64),
    /// A bottom: so far from the hip row down toward the hip line, as a share.
    Toward(f64, f64),
    /// A bottom: so far down from the waist, as a share of the waist-to-hip drop.
    WaistToHip(f64, f64),
}

/// A gusseted block.
struct GussetStyle {
    name: &'static str,
    /// Shares of the half bust girth (with the gussets' allowance): the back, the two bust
    /// gussets (back to front) and the front. Zero where the block calculates them.
    bust: [f64; 4],
    /// Shares of the half waist: the back and the front.
    waist: [f64; 2],
    /// Shares of the half hip girth (with the gussets' allowance): the back, its hip gusset,
    /// the front hip gusset at the side (none for the 1820) and the front.
    hip: [f64; 4],
    /// Taken off the bust, waist and hip girths, on a 1.75 m body.
    reduction: [f64; 3],
    /// What the gussets' channels add to the half girths at the bust and the hip, cm.
    allowance: [f64; 2],
    /// The 1875 calculates its front's bust width as its waist width less a fifth, and each
    /// bust gusset as half of what the half bust leaves after the back and the front.
    bust_from_waist: bool,
    /// Where the under-bust line lies, as a share of the way up from the waist to the bust.
    underbust: f64,
    /// Tops: the back's `[centre back, side]`, the front's `[side, centre front]`.
    top: [[H; 2]; 2],
    bottom: [[H; 2]; 2],
    /// The back's hip slit: where along the back's waist it lies (a share from the centre
    /// back) and how wide it is, cm.
    hip_slit: (f64, f64),
    /// The front's bust slits: where along the front's bust width each lies (a share from the
    /// centre front) and how wide each is at the bust row, cm; both 1 cm at the base.
    bust_slits: [(f64, f64); 2],
    description: &'static str,
    not_built: &'static str,
}

const CORSET_1820: GussetStyle = GussetStyle {
    name: "1820 white cotton corset",
    bust: [0.281, 0.107, 0.128, 0.484],
    waist: [0.6, 0.4],
    hip: [0.548, 0.389, 0., 0.063],
    reduction: [0.01, 0.02, 0.],
    allowance: [3.5, 2.5],
    bust_from_waist: false,
    underbust: 0.5,
    top: [
        [H::Underarm(1., 1.5), H::Underarm(1., 1.5)],
        [H::Underarm(1., 1.5), H::Underarm(1., 3.)],
    ],
    bottom: [
        [H::Toward(0.5, 0.), H::Toward(1., -1.)],
        [H::Toward(1., -1.), H::Toward(1., -1.2)],
    ],
    hip_slit: (0.55, 2.5),
    bust_slits: [(0.35, 1.6), (0.7, 1.6)],
    description: "a back and a front panel a side with two bust gussets and a hip gusset set \
                  into slits, corded and quilted rather than boned, a wide wooden busk at the \
                  front and laced at the back",
    not_built: "its straps, sewn to the back and fastened at the front",
};

const CORSET_1875: GussetStyle = GussetStyle {
    name: "1875 corded and quilted corset",
    bust: [0.313, 0., 0., 0.],
    waist: [0.386, 0.614],
    hip: [0.314, 0.163, 0.402, 0.123],
    reduction: [0.02, 0.05, 0.02],
    allowance: [0., 2.],
    bust_from_waist: true,
    underbust: 0.333,
    top: [[H::Underarm(1., 1.), H::Row(0.5)], [H::Row(1.), H::Row(2.)]],
    bottom: [
        [H::Row(1.), H::WaistToHip(0.625, 0.)],
        [H::Toward(0.5, 0.), H::Toward(1., 0.)],
    ],
    hip_slit: (0.5, 2.),
    bust_slits: [(0.25, 1.4), (0.45, 1.4)],
    description: "a back and a front panel a side shaped by quilted bust gussets, a back hip \
                  gusset and a front hip gusset at the side, corded and boned, a busk at the \
                  front and laced at the back",
    not_built: "its cording and quilting (the gores are stiffened as interfaced cloth)",
};

fn style_of(style: CorsetStyle) -> &'static GussetStyle {
    match style {
        CorsetStyle::Corset1820 => &CORSET_1820,
        CorsetStyle::Corset1875 => &CORSET_1875,
        _ => unreachable!("a gored block is drafted by corset"),
    }
}

pub(super) fn name_of(style: CorsetStyle) -> &'static str {
    style_of(style).name
}

/// A corner of a slit: the slit is a narrow V with its base at `base` (width `base_w`) and
/// its sides through the points `base ± row_w/2` at the row `depth` away, running on to
/// `length` from the base along each side.
fn slit_sides(
    base: DVec2,
    base_w: f64,
    row_w: f64,
    depth: f64,
    length: f64,
    up: f64,
) -> [[DVec2; 2]; 2] {
    // Left side and right side, each [base corner, far corner]; `up` is −1 for a slit that
    // runs up the frame (y down) and +1 for one that runs down.
    let mut out = [[DVec2::ZERO; 2]; 2];
    for (i, sign) in [(0usize, -1.), (1usize, 1.)] {
        let b = base + DVec2::new(sign * base_w / 2., 0.);
        let r = base + DVec2::new(sign * row_w / 2., up * depth);
        let dir = (r - b).normalize_or_zero();
        out[i] = [b, b + dir * length];
    }
    out
}

/// Drafts the gusseted corset `spec` asks for into `d`.
pub(super) fn draft(
    d: &mut Draft,
    spec: &GarmentSpec,
    body: &Body,
    vertices: Option<&[DVec3]>,
) -> Result<(), String> {
    let st = style_of(spec.corset.unwrap_or_default());
    let s = body.scale();
    let cm = |v: f64| v / 100. * s;
    let reduction = spec
        .waist_reduction_cm
        .map(|v| v / 100.)
        .unwrap_or(st.reduction[1] * s);
    if body.waist - reduction < 0.35 {
        return Err(format!(
            "A waist reduced by {:.1} cm is too small for this avatar",
            reduction * 100.
        ));
    }
    // The block's bust and hip reductions in the same proportion as the waist reduction
    // asked for: a corset cut to the body's own waist (waist_reduction_cm 0) is cut to its
    // bust and hip too, so it closes on the avatar as it is rather than, tight over the
    // bust, sliding down to where it fits.
    let share = if st.reduction[1] > 0. {
        reduction / (st.reduction[1] * s)
    } else {
        1.
    };
    let bust_reduction = st.reduction[0] * s * share;
    let hip_reduction = st.reduction[2] * s * share;
    let drop = body.waist_y - body.hip_y;
    if drop < 0.08 {
        return Err("This avatar's hip is too close to its waist for a corset".into());
    }
    // The rows: the bust, the waist and the lower mid-hip, and the under-bust line the bust
    // gussets rise from.
    let bust_y = body.bust_y;
    let waist_y = body.waist_y;
    let hip_row_y = waist_y - 0.75 * drop;
    let underbust_y = waist_y + st.underbust * (bust_y - waist_y);
    let half_bust = (body.bust - bust_reduction) / 2. + cm(st.allowance[0]);
    let half_waist = (body.waist - reduction) / 2.;
    let half_hip = (body.hip - hip_reduction) / 2. + cm(st.allowance[1]);
    // Widths. The back and the front at the three rows; the gussets at theirs.
    let waist_w = [st.waist[0] * half_waist, st.waist[1] * half_waist];
    let (bust_w, gusset_w) = if st.bust_from_waist {
        let back = st.bust[0] * half_bust;
        let front = waist_w[1] * 0.8;
        let each = ((half_bust - back - front) / 2.).max(cm(2.));
        ([back, front], [each, each])
    } else {
        (
            [st.bust[0] * half_bust, st.bust[3] * half_bust],
            [st.bust[1] * half_bust, st.bust[2] * half_bust],
        )
    };
    let hip_w = [st.hip[0] * half_hip, st.hip[3] * half_hip];
    let hip_gusset_w = st.hip[1] * half_hip;
    let side_gusset_w = st.hip[2] * half_hip;
    let frame = half_bust
        .max(half_hip)
        .max(waist_w[0] + waist_w[1] + cm(4.));
    // Heights, world, then the frame's y (down from its top).
    let height = |h: H, top: bool| -> f64 {
        match h {
            H::Row(c) => {
                if top {
                    bust_y + cm(c)
                } else {
                    hip_row_y - cm(c)
                }
            }
            H::Underarm(f, c) => bust_y + f * (body.underarm_y - bust_y) + cm(c),
            H::Toward(f, c) => hip_row_y - f * (hip_row_y - body.hip_y) - cm(c),
            H::WaistToHip(f, c) => waist_y - f * drop - cm(c),
        }
    };
    let side_cap = arm_free_height(body).min(bust_y + SIDE_TOP_OVER_BUST * s);
    let highest = [st.top[0][0], st.top[0][1], st.top[1][0], st.top[1][1]]
        .iter()
        .map(|h| height(*h, true))
        .fold(bust_y, f64::max);
    let top_y = highest + 0.002;
    let p = |world: f64| top_y - world;
    // The back and the front panels' corners in the frame, x from the centre back; the front
    // lies against x = frame.
    let back_top_cb = p(height(st.top[0][0], true));
    let back_top_side = p(height(st.top[0][1], true).min(side_cap));
    let front_top_side = p(height(st.top[1][0], true).min(side_cap));
    let front_top_cf = p(height(st.top[1][1], true));
    let back_bot_cb = p(height(st.bottom[0][0], false));
    let back_bot_side = p(height(st.bottom[0][1], false));
    let front_bot_side = p(height(st.bottom[1][0], false));
    let front_bot_cf = p(height(st.bottom[1][1], false));
    let (yb, yw, yh) = (p(bust_y), p(waist_y), p(hip_row_y));
    // The side edges: each a line through the row corners, the top and bottom corners on it
    // at their heights; the two sides equalised above and below the waist by moving the
    // shorter's end corner along its line (the books transfer the measurement).
    let on_line = |a: DVec2, b: DVec2, y: f64| -> DVec2 {
        let dir = b - a;
        if dir.y.abs() < 1e-9 {
            DVec2::new(a.x, y)
        } else {
            a + dir * ((y - a.y) / dir.y)
        }
    };
    let back = |x_b: f64, x_w: f64, x_h: f64| -> [DVec2; 3] {
        [
            DVec2::new(x_b, yb),
            DVec2::new(x_w, yw),
            DVec2::new(x_h, yh),
        ]
    };
    let [bb, bw, bh] = back(bust_w[0], waist_w[0], hip_w[0]);
    // The books lay the front's hip width on the hip line itself (the back's on the lower
    // mid-hip row): the front narrows to a few centimetres there, and measured on the row
    // its side would run on to nothing at the hem.
    let [fb, fw, mut fh] = back(frame - bust_w[1], frame - waist_w[1], frame - hip_w[1]);
    fh.y = p(body.hip_y);
    let mut bt = on_line(bw, bb, back_top_side);
    let mut ft = on_line(fw, fb, front_top_side);
    // The upper bust: the top edge runs under the arms above the bust line, and a figure
    // whose chest there is larger than its bust (a small bust on a broad ribcage; the
    // mannequin's is 3 cm larger) would have the top cut to the bust tight there, pulling
    // the side seam's top open and pushing the corset down. The side tops move apart to cut
    // the top to the girth at their height, when that is larger, by the reduction's share.
    let top_girth = body.girth_at(side_cap) - bust_reduction;
    let upper_bust = (top_girth - 2. * half_bust).max(0.) / 4.;
    if std::env::var_os("CORSET_DEBUG").is_some() {
        eprintln!(
            "{}: top girth {:.1} cm at {:.3} m against a cut bust of {:.1}: side tops out by {:.1} cm",
            st.name,
            top_girth * 100.,
            side_cap,
            2. * half_bust * 100.,
            upper_bust * 100.
        );
    }
    bt.x += upper_bust;
    ft.x -= upper_bust;
    let mut be = on_line(bw, bh, back_bot_side);
    let mut fe = on_line(fw, fh, front_bot_side);
    // Above the waist: the same length both sides; the shorter grows at its top corner (never
    // over the cap at the side).
    let above = |t: DVec2, b: DVec2, w: DVec2| t.distance(b) + b.distance(w);
    let (la, lb) = (above(bt, bb, bw), above(ft, fb, fw));
    let cap_y = p(side_cap);
    // The shorter grows at its top as far as the cap lets it; what it cannot, the longer
    // comes down to meet.
    let grow_top = |t: &mut DVec2, b: DVec2, w: DVec2, by: f64| -> f64 {
        let dir = (b - w).normalize_or_zero();
        let room = ((t.y - cap_y) / -dir.y.min(-1e-9)).max(0.);
        let up = by.min(room);
        *t += dir * up;
        by - up
    };
    let lower_top = |t: &mut DVec2, b: DVec2, w: DVec2, by: f64| {
        let dir = (b - w).normalize_or_zero();
        *t -= dir * by;
    };
    if la < lb {
        let left = grow_top(&mut bt, bb, bw, lb - la);
        lower_top(&mut ft, fb, fw, left);
    } else {
        let left = grow_top(&mut ft, fb, fw, la - lb);
        lower_top(&mut bt, bb, bw, left);
    }

    // Below the waist: equal too (the 1875's front hip gusset takes its sides from them, so
    // they need not match each other, but the hem then lies level across the side).
    // Below the waist each side runs through its hip corner only when its bottom lies below
    // it (the 1875's back ends above the hip row).
    let below = |w: DVec2, h: DVec2, e: DVec2| {
        if e.y > h.y + 1e-6 {
            w.distance(h) + h.distance(e)
        } else {
            w.distance(e)
        }
    };
    let (lc, ld) = (below(bw, bh, be), below(fw, fh, fe));
    if side_gusset_w <= 0. {
        if lc < ld {
            be += (bh - bw).normalize_or_zero() * (ld - lc);
        } else {
            fe += (fh - fw).normalize_or_zero() * (lc - ld);
        }
    }
    let origin = DVec3::new(0., top_y, 0.);
    let bow = |from: DVec2, to: DVec2, sign: f64| -> [DVec2; 2] {
        let ch = to - from;
        let off = DVec2::new(0., sign * EDGE_BOW / 0.75 * s);
        [from + ch / 3. + off, from + ch * 2. / 3. + off]
    };
    // The back panel: its hip slit runs straight down from the waist to the hem.
    let slit_x = st.hip_slit.0 * bw.x;
    let slit_w = cm(st.hip_slit.1);
    let hem_y = |x: f64| -> f64 {
        let a = DVec2::new(0., back_bot_cb);
        a.y + (be.y - a.y) * (x / be.x.max(1e-9))
    };
    let (sl, sr) = (slit_x - slit_w / 2., slit_x + slit_w / 2.);
    let [ct, cb] = bow(DVec2::new(0., back_top_cb), bt, -1.);
    // A side bottom above the hip row (the 1875's back) leaves the hip corner out, and a
    // side top within 5 mm of the bust corner (the tops capped under the arm on a small
    // figure) leaves that out: the mesher takes no sliver edge.
    let mut back_outline = vec![
        curved(DVec2::new(0., back_top_cb), "top", ct, cb),
        seg(bt.x, bt.y, "side-top"),
    ];
    if bt.y < bb.y - 0.005 {
        back_outline.push(seg(bb.x, bb.y, "side-bust"));
    }
    back_outline.push(seg(bw.x, bw.y, "side-waist"));
    if be.y > bh.y + 1e-6 {
        back_outline.push(seg(bh.x, bh.y, "side-hip"));
    }
    back_outline.extend([
        seg(be.x, be.y, "hem-front"),
        seg(sr, hem_y(sr), "slit-right"),
        seg(sr, yw, "slit-top"),
        seg(sl, yw, "slit-left"),
        seg(sl, hem_y(sl), "hem-back"),
        seg(0., back_bot_cb, "centre-back"),
    ]);
    // The hip gusset: as wide as the slit at the waist, its table width at the hip row, its
    // sides as long as the slit's.
    let slit_len = [hem_y(sl) - yw, hem_y(sr) - yw];
    let gusset_depth = yh - yw;
    let hip_sides = slit_sides(DVec2::ZERO, slit_w, hip_gusset_w, gusset_depth, 1., 1.);
    let hip_gusset = {
        let l = DVec2::ZERO + (hip_sides[0][1] - hip_sides[0][0]) * slit_len[0] + hip_sides[0][0];
        let r = DVec2::ZERO + (hip_sides[1][1] - hip_sides[1][0]) * slit_len[1] + hip_sides[1][0];
        vec![
            seg(hip_sides[0][0].x, 0., "top"),
            seg(hip_sides[1][0].x, 0., "right"),
            seg(r.x, r.y, "bottom"),
            seg(l.x, l.y, "left"),
        ]
    };
    // The front panel, clockwise from its side top: the top edge toward the centre front,
    // interrupted by the two bust slits rising from the under-bust line (each walked down
    // its side nearer the side seam, across its 1 cm base and up its other side), down the
    // centre front, along the hem and up the side seam. A segment is named for the corner it
    // starts at.
    let yu = p(underbust_y);
    let top_at = |x: f64| -> f64 { ft.y + (front_top_cf - ft.y) * ((x - ft.x) / (frame - ft.x)) };
    let mut front_outline: Vec<super::Seg> = vec![];
    let mut bust_gussets = vec![];
    let mut cursor = (ft, "top-side".to_string());
    // The slit nearer the side seam first (the larger share from the centre front): the
    // book's gusset A lies nearer the centre front.
    let mut slits = [(st.bust_slits[0], "a"), (st.bust_slits[1], "b")];
    slits.sort_by(|x, y| y.0.0.partial_cmp(&x.0.0).unwrap());
    for ((share, row_w), name) in slits {
        let x = frame - share * bust_w[1];
        let base = DVec2::new(x, yu);
        let depth = yu - yb;
        let top_edge_y = top_at(x);
        let sides = slit_sides(base, cm(1.), cm(row_w), depth, 1., -1.);
        // Each side runs from its base corner up to the top edge.
        let far = |i: usize| {
            let dir = sides[i][1] - sides[i][0];
            let t = (top_edge_y - sides[i][0].y) / dir.y.min(-1e-9);
            (sides[i][0] + dir * t, t)
        };
        let (left_far, left_len) = far(0);
        let (right_far, right_len) = far(1);
        front_outline.push(seg(cursor.0.x, cursor.0.y, &cursor.1));
        front_outline.push(seg(left_far.x, left_far.y, &format!("slit-{name}-left")));
        front_outline.push(seg(
            sides[0][0].x,
            sides[0][0].y,
            &format!("slit-{name}-base"),
        ));
        front_outline.push(seg(
            sides[1][0].x,
            sides[1][0].y,
            &format!("slit-{name}-right"),
        ));
        cursor = (right_far, format!("top-{name}"));
        // The gusset: 1 cm at its base, its table width at the bust row, its sides as long as
        // the slit's, its top edge joining them.
        let gw = gusset_w[if name == "a" { 0 } else { 1 }];
        let gsides = slit_sides(DVec2::ZERO, cm(1.), gw, depth, 1., -1.);
        let gl = gsides[0][0] + (gsides[0][1] - gsides[0][0]) * left_len;
        let gr = gsides[1][0] + (gsides[1][1] - gsides[1][0]) * right_len;
        bust_gussets.push((
            name,
            x,
            vec![
                seg(gl.x, gl.y, "top"),
                seg(gr.x, gr.y, "right"),
                seg(gsides[1][0].x, gsides[1][0].y, "base"),
                seg(gsides[0][0].x, gsides[0][0].y, "left"),
            ],
        ));
    }
    let cf_top = DVec2::new(frame, front_top_cf);
    let cf_bot = DVec2::new(frame, front_bot_cf);
    let [c1, c2] = bow(cursor.0, cf_top, -1.);
    front_outline.push(curved(cursor.0, &cursor.1, c1, c2));
    let [c3, c4] = bow(cf_bot, fe, 1.);
    front_outline.extend([
        seg(cf_top.x, cf_top.y, "centre-front"),
        curved(cf_bot, "hem", c3, c4),
    ]);
    if fe.y > fh.y + 1e-6 {
        front_outline.push(seg(fe.x, fe.y, "side-hip"));
        front_outline.push(seg(fh.x, fh.y, "side-waist"));
    } else {
        front_outline.push(seg(fe.x, fe.y, "side-waist"));
    }
    front_outline.push(seg(fw.x, fw.y, "side-bust"));
    if ft.y < fb.y - 0.005 {
        front_outline.push(seg(fb.x, fb.y, "side-top"));
    }
    // The side seam's two edges exactly as long as each other, measured on the outlines as
    // built (the front's runs straight from its waist corner to its top corner when its
    // bust corner lies on that line, and the upper bust above moved the top corner off it):
    // the longer side's top corner comes down its own edge by the difference.
    {
        let chain_len = |outline: &[super::Seg], names: &[&str]| -> f64 {
            let n = outline.len();
            (0..n)
                .filter(|i| names.contains(&outline[*i].name.as_str()))
                .map(|i| outline[i].at.distance(outline[(i + 1) % n].at))
                .sum()
        };
        let lb = chain_len(&back_outline, &["side-top", "side-bust"]);
        let lf = chain_len(&front_outline, &["side-bust", "side-top"]);
        let n = front_outline.len();
        if lb > lf {
            // The back's top corner starts its "side-top" segment; it moves toward that
            // segment's end.
            if let Some(i) = back_outline.iter().position(|sg| sg.name == "side-top") {
                let next = back_outline[(i + 1) % back_outline.len()].at;
                let at = back_outline[i].at;
                let len = at.distance(next);
                if len > lb - lf {
                    back_outline[i].at = next + (at - next) * ((len - (lb - lf)) / len);
                }
            }
        } else if lf > lb {
            // The front's top corner ends its last side segment (the outline's first point);
            // it moves toward that segment's start.
            let prev = front_outline[n - 1].at;
            let at = front_outline[0].at;
            let len = at.distance(prev);
            if len > lf - lb {
                front_outline[0].at = prev + (at - prev) * ((len - (lf - lb)) / len);
            }
        }
    }
    // The 1875's front hip gusset: a wedge from the side waist down, its sides as long as the
    // back's and the front's below the waist, its table width at the hip row.
    let side_gusset = (side_gusset_w > 0.).then(|| {
        let sides = slit_sides(DVec2::ZERO, 0., side_gusset_w, gusset_depth, 1., 1.);
        let l = sides[0][0] + (sides[0][1] - sides[0][0]) * lc;
        let r = sides[1][0] + (sides[1][1] - sides[1][0]) * ld;
        vec![
            seg(0., 0., "right"),
            seg(r.x, r.y, "bottom"),
            seg(l.x, l.y, "left"),
        ]
    });
    // Pieces. The books' numbering: 1 the back, 2 the hip gusset, 3 the back bust gusset, 4
    // the front, 5 the front bust gusset, 6 the front hip gusset.
    // Every piece in the frame's coordinates (x from the centre back, y down from the top),
    // the gussets over their slits: the start bends each piece round the body by its frame x.
    let shift = |outline: Vec<super::Seg>, by: DVec2| -> Vec<super::Seg> {
        outline
            .into_iter()
            .map(|sg| super::Seg {
                at: sg.at + by,
                bend: sg.bend.map(|[a, b]| [a + by, b + by]),
                ..sg
            })
            .collect()
    };
    // The gussets lie in the flat between the back and the front, where the books' widths
    // leave them exactly their room (the half girth with the gussets' allowance is the frame),
    // so every piece starts on the base ring; a gusset that would not fit between the panels
    // starts over its slit on the outer ring instead (two rings touch at the sides, where a
    // gusset over a slit near the side would meet its panel).
    let x_extent = |outline: &[super::Seg], y0: f64, y1: f64| -> [f64; 2] {
        let mut e = [f64::INFINITY, f64::NEG_INFINITY];
        let n = outline.len();
        for i in 0..n {
            let (a, b) = (outline[i].at, outline[(i + 1) % n].at);
            for t in [0., 0.25, 0.5, 0.75, 1.] {
                let q = a.lerp(b, t);
                if q.y >= y0 - 1e-9 && q.y <= y1 + 1e-9 {
                    e = [e[0].min(q.x), e[1].max(q.x)];
                }
            }
            // The segment's crossing of the range's ends.
            for y in [y0, y1] {
                if (a.y - y) * (b.y - y) < 0. {
                    let q = a.lerp(b, (y - a.y) / (b.y - a.y));
                    e = [e[0].min(q.x), e[1].max(q.x)];
                }
            }
        }
        e
    };
    let y_range = |outline: &[super::Seg]| -> [f64; 2] {
        outline
            .iter()
            .fold([f64::INFINITY, f64::NEG_INFINITY], |r, sg| {
                [r[0].min(sg.at.y), r[1].max(sg.at.y)]
            })
    };
    let mut rings = vec![0usize; 6];
    // Which gussets were mirrored when placed (behind the back): their left and right sides
    // swap names.
    let mut flipped = vec![false; 6];
    // Which lie in the gap between the panels' side edges.
    let mut in_gap = vec![false; 6];
    let mut pieces: Vec<(usize, &str, Vec<super::Seg>, DVec3)> = vec![
        (1, "back", back_outline.clone(), origin),
        (4, "front", front_outline.clone(), origin),
    ];
    let gap = cm(0.5);
    let place = |k: usize,
                 name: &'static str,
                 outline: Vec<super::Seg>,
                 slit: DVec2,
                 prefer_gap: bool,
                 pieces: &mut Vec<(usize, &str, Vec<super::Seg>, DVec3)>,
                 rings: &mut Vec<usize>,
                 flipped: &mut Vec<bool>,
                 in_gap: &mut Vec<bool>| {
        let [y0, y1] = y_range(&outline);
        let down = (cap_y - y0).max(0.);
        // Over its slit on an outer ring (the hip gusset over the back's, the bust gussets
        // over the front's), where sewing has least to draw it; the start's clearance of the
        // avatar is checked exactly, arms included, so a gusset whose ring would touch its
        // panel's at the body's side fails the start rather than the drape. A wedge between
        // the panels (the 1875's front hip gusset) goes in the gap between them.
        if !prefer_gap {
            // The first outer ring on which nothing this overlaps in the flat already lies
            // (two bust gussets over neighbouring slits on a small front overlap each other).
            // Within its own half of the frame: past the centre back or the centre front
            // the other half's pieces lie on the same rings (a wide hip gusset over a slit
            // near the centre back runs a little past it), so a piece that would cross a
            // centre line starts a gap short of it instead, and sewing draws it over.
            let [py0, py1] = y_range(&outline);
            let own_now = x_extent(&outline, py0, py1);
            let at_x = (slit.x + own_now[0])
                .max(gap)
                .min(frame - gap - (own_now[1] - own_now[0]))
                - own_now[0];
            let placed_outline = shift(outline, DVec2::new(at_x, down));
            let [py0, py1] = y_range(&placed_outline);
            let mine = x_extent(&placed_outline, py0, py1);
            let mut ring = 1;
            loop {
                let clear = pieces.iter().all(|(pk, _, other, _)| {
                    if rings[*pk - 1] != ring {
                        return true;
                    }
                    let [oy0, oy1] = y_range(other);
                    if oy1 <= py0 || oy0 >= py1 {
                        return true;
                    }
                    let theirs = x_extent(other, py0.max(oy0), py1.min(oy1));
                    theirs[1] + gap <= mine[0] || theirs[0] >= mine[1] + gap
                });
                if clear || ring >= 2 {
                    break;
                }
                ring += 1;
            }
            pieces.push((k, name, placed_outline, origin));
            rings[k - 1] = ring;
            return;
        }
        // The room: past the back and every gusset placed before on the base ring, short of
        // the front, band by band down the piece's height (a wedge is narrow where the
        // panels' side edges lie close, at the waist, and wide at the hem where they lie far
        // apart), the piece as far left as every band allows and no further right than any.
        // A gusset starts no higher than the panels' side tops (the arm hangs beside the top
        // corners at the sides, where the gap between the panels lies): sewing draws it to
        // its slit from wherever it starts.
        let band = cm(2.);
        let bands = ((y1 - y0) / band).ceil().max(1.) as usize;
        let mut at_x = f64::NEG_INFINITY;
        let mut at_most = f64::INFINITY;
        let mut fits = true;
        let mut rooms = vec![];
        for i in 0..bands {
            let (b0, b1) = (y0 + band * i as f64, (y0 + band * (i + 1) as f64).min(y1));
            let (b0, b1) = (b0 + down, b1 + down);
            let mut left = x_extent(&back_outline, b0, b1)[1];
            for (pk, _, placed, _) in pieces.iter() {
                if !in_gap[*pk - 1] {
                    continue;
                }
                let [py0, py1] = y_range(placed);
                if py1 > b0 && py0 < b1 {
                    left = left.max(x_extent(placed, b0, b1)[1]);
                }
            }
            let right = x_extent(&front_outline, b0, b1)[0];
            let mine = x_extent(&outline, b0 - down, b1 - down);
            if !mine[0].is_finite() {
                continue;
            }
            at_x = at_x.max(left + gap - mine[0]);
            at_most = at_most.min(right - gap - mine[1]);
            rooms.push((mine, right));
        }
        if at_x > at_most {
            fits = false;
        }
        // A gusset whose slit is in the front (a bust gusset) starts as near the front as
        // the room allows; one of the back's, as near the back.
        if fits && at_x.is_finite() {
            // One ring out: the panels' side seam closes under it, where on the base ring
            // it would lie in the seam's way, between the two edges drawing together.
            pieces.push((k, name, shift(outline, DVec2::new(at_x, down)), origin));
            rings[k - 1] = 1;
            in_gap[k - 1] = true;
        } else {
            // Behind the centre back, three rings out, mirrored: over a slit near the side an
            // outer ring touches its panel (it is a gap deeper, not wider, where the arms
            // hang), and past the centre front a piece overrunning the ring's half runs on
            // flat and cuts through the other half's outer ring; behind the back the arc runs
            // on round, the other half's pieces there lie a ring in, and no arm hangs. Bent
            // round the other side of the body a piece faces the other way, so it goes
            // mirrored, to face its slit.
            let mirrored = mirror_path(&outline, outline[0].at);
            let own = x_extent(&mirrored, y0, y1);
            // Three rings out: the left half's pieces lie a ring further out than the right's
            // (so its outer-ring gussets lie two out, behind the back where this goes).
            pieces.push((
                k,
                name,
                shift(mirrored, DVec2::new(-gap - own[1], down)),
                origin,
            ));
            rings[k - 1] = 3;
            flipped[k - 1] = true;
        }
    };
    // The hip gusset's outline is about x = 0 at the waist's height already (its frame y is
    // the waist's); shift its y first.
    if let Some(outline) = side_gusset {
        place(
            6,
            "front hip gusset",
            shift(outline, DVec2::new(0., yw)),
            DVec2::new(bw.x, yw),
            true,
            &mut pieces,
            &mut rings,
            &mut flipped,
            &mut in_gap,
        );
    }
    place(
        2,
        "hip gusset",
        shift(hip_gusset, DVec2::new(0., yw)),
        DVec2::new(slit_x, yw),
        false,
        &mut pieces,
        &mut rings,
        &mut flipped,
        &mut in_gap,
    );
    for (name, x, outline) in bust_gussets {
        let k = if name == "a" { 3 } else { 5 };
        place(
            k,
            if name == "a" {
                "bust gusset A"
            } else {
                "bust gusset B"
            },
            shift(outline, DVec2::new(0., yu)),
            DVec2::new(x, yu),
            false,
            &mut pieces,
            &mut rings,
            &mut flipped,
            &mut in_gap,
        );
    }
    for (k, name, outline, o) in &pieces {
        let id = format!("panel-{k}-right");
        let left = format!("panel-{k}-left");
        // Every piece is mirrored about the centre back, so the left half lies to −x; a
        // closed outline's last segment ends at its first point.
        let mirrored = mirror_path(outline, outline[0].at);
        let (right_origin, left_origin) = (*o, *o);
        d.pieces.push(Piece::new(
            &id,
            &format!("{name} right"),
            outline.clone(),
            right_origin,
        ));
        d.pieces.push(Piece::new(
            &left,
            &format!("{name} left"),
            mirrored,
            left_origin,
        ));
        d.meshing_edge.insert(id, 0.015);
        d.meshing_edge.insert(left, 0.015);
    }
    // Sewing.
    for side in ["right", "left"] {
        let r = |k: usize, e: &str| (format!("panel-{k}-{side}"), e.to_string());
        let ch = |d: &Draft, k: usize, names: &[&str]| {
            chain_in_order(d, &format!("panel-{k}-{side}"), names)
        };
        // A gusset's left and right sides as the piece names them: swapped where the gusset
        // was mirrored when placed (the panels' slit sides and the gusset's swap together on
        // the left half, so that cancels).
        let gusset_side = |k: usize, base: &'static str| -> &'static str {
            if flipped[k - 1] {
                if base == "left" { "right" } else { "left" }
            } else {
                base
            }
        };
        // The side seam above the waist.
        let (a, b) = (
            ch(d, 1, &["side-top", "side-bust"]),
            ch(d, 4, &["side-bust", "side-top"]),
        );
        sew_flat(d, &format!("side-{side}"), a, b, false);
        if side_gusset_w > 0. {
            // Mirroring swaps a gusset's left and right sides, not a panel's named edges: the
            // left half's wedge swaps, and a wedge mirrored when placed swaps again.
            let (gl, gr) = if (side == "left") != flipped[5] {
                ("right", "left")
            } else {
                ("left", "right")
            };
            let a = ch(d, 1, &["side-waist", "side-hip"]);
            sew_flat(
                d,
                &format!("hip-gusset-front-back-{side}"),
                a,
                vec![r(6, gl)],
                false,
            );
            let b = ch(d, 4, &["side-hip", "side-waist"]);
            sew_flat(
                d,
                &format!("hip-gusset-front-front-{side}"),
                vec![r(6, gr)],
                b,
                false,
            );
        } else {
            let (a, b) = (
                ch(d, 1, &["side-waist", "side-hip"]),
                ch(d, 4, &["side-hip", "side-waist"]),
            );
            sew_flat(d, &format!("side-below-{side}"), a, b, false);
        }
        // The hip gusset into its slit.
        sew_flat(
            d,
            &format!("hip-slit-top-{side}"),
            vec![r(1, "slit-top")],
            vec![r(2, "top")],
            false,
        );
        sew_flat(
            d,
            &format!("hip-slit-left-{side}"),
            vec![r(1, "slit-left")],
            vec![r(2, gusset_side(2, "left"))],
            false,
        );
        sew_flat(
            d,
            &format!("hip-slit-right-{side}"),
            vec![r(1, "slit-right")],
            vec![r(2, gusset_side(2, "right"))],
            false,
        );
        // The bust gussets into theirs.
        for (name, k) in [("a", 3usize), ("b", 5usize)] {
            sew_flat(
                d,
                &format!("bust-{name}-left-{side}"),
                vec![r(4, &format!("slit-{name}-left"))],
                vec![r(k, gusset_side(k, "left"))],
                false,
            );
            sew_flat(
                d,
                &format!("bust-{name}-right-{side}"),
                vec![r(4, &format!("slit-{name}-right"))],
                vec![r(k, gusset_side(k, "right"))],
                false,
            );
            sew_flat(
                d,
                &format!("bust-{name}-base-{side}"),
                vec![r(4, &format!("slit-{name}-base"))],
                vec![r(k, "base")],
                false,
            );
        }
    }
    sew_flat(
        d,
        "busk",
        vec![("panel-4-right".into(), "centre-front".into())],
        vec![("panel-4-left".into(), "centre-front".into())],
        false,
    );
    // Lines: the waist across both panels, the eyelet channels beside the centre back and the
    // busk channel beside the centre front.
    for (k, from, to) in [
        (1usize, DVec2::new(0., yw), bw),
        (4, fw, DVec2::new(frame, yw)),
    ] {
        d.lines.push((
            format!("panel-{k}-right"),
            internal_line("waist", vec![from, to]),
        ));
        d.lines.push((
            format!("panel-{k}-left"),
            internal_line(
                "waist",
                vec![DVec2::new(-from.x, from.y), DVec2::new(-to.x, to.y)],
            ),
        ));
    }
    let inset = CHANNEL + EDGE_BOW * s;
    for (piece, sign) in [("panel-1-right", 1.), ("panel-1-left", -1.)] {
        d.lines.push((
            piece.into(),
            internal_line(
                "eyelet",
                vec![
                    DVec2::new(0., back_top_cb + inset),
                    DVec2::new(0., back_bot_cb - inset),
                    DVec2::new(sign * EYELET_CHANNEL * s, back_bot_cb - inset),
                    DVec2::new(sign * EYELET_CHANNEL * s, back_top_cb + inset),
                ],
            ),
        ));
    }
    for (piece, sign) in [("panel-4-right", 1.), ("panel-4-left", -1.)] {
        let x = sign * (frame - CHANNEL);
        d.lines.push((
            piece.into(),
            internal_line(
                "busk",
                vec![
                    DVec2::new(x, front_top_cf + inset),
                    DVec2::new(x, front_bot_cf - inset),
                ],
            ),
        ));
    }
    if std::env::var_os("CORSET_DEBUG").is_some() {
        eprintln!("{}: rings {rings:?}", st.name);
        for (k, name, outline, _) in &pieces {
            let pts: Vec<String> = outline
                .iter()
                .map(|sg| format!("{} ({:.1},{:.1})", sg.name, sg.at.x * 100., sg.at.y * 100.))
                .collect();
            eprintln!("piece {k} {name}: {}", pts.join(" "));
        }
    }
    let count = lace_centre_back(d, "panel-1", back_top_cb, back_bot_cb, s);
    let lowest = top_y
        - [be.y, fe.y, back_bot_cb, front_bot_cf]
            .into_iter()
            .fold(0., f64::max);
    wrap(d, body, vertices, top_y, lowest, &rings)?;
    d.built.push(format!(
        "{}: {}, cut {:.0} cm under the waist, {:.0} cm under the bust and {:.0} cm under the \
         hip, its bust gussets {:.1} and {:.1} cm wide and its hip gusset {:.1} cm, sewn round \
         the torso and strengthened like interfaced cloth; the centre back laced shut spirally \
         through {} pairs of eyelets (untie the lace to open it)",
        st.name,
        st.description,
        reduction * 100.,
        bust_reduction * 100.,
        hip_reduction * 100.,
        gusset_w[0] * 100.,
        gusset_w[1] * 100.,
        hip_gusset_w * 100.,
        count,
    ));
    d.notes.push(format!("Not built: {}", st.not_built));
    if reduction > 0. {
        d.notes.push(format!(
            "The avatar does not compress: to see the fit, reshape it to a {:.0} cm waist and \
             {:.0} cm bust (the corset's girths there), or set waist_reduction_cm to 0",
            (body.waist - reduction) * 100.,
            (body.bust - bust_reduction) * 100.
        ));
    }
    Ok(())
}
