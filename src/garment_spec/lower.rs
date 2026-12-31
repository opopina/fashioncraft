//! GarmentSpec v3 lower body: trousers (shorts, cargo trousers) in four leg panels, and a
//! jumpsuit, which is a jacket's shell sewn to them at the waist or bib overalls.
//!
//! Each leg's front and back are drafted from the waist down (the avatar's waist, hip and
//! crotch heights, its knee and ankle joints) with a straight outseam, a straight inseam and a
//! cubic crotch curve (a J) from the hip down to the crotch fork, longer at the back. The back's
//! outseam is the front's and its inseam the front's moved over by the back's longer crotch, so
//! both seams are exactly as long front and back (`allow_ease: false`); the two fronts (and the
//! two backs) are mirror images, so the centre and crotch seams are too. The proportions
//! (front and back crotch extensions of a sixteenth and a tenth of the hip with ease) are
//! draft_garment's trousers'; the blueprint (`docs/garment-archetypes-blueprint.md`) cites
//! FreeSewing's and GarmentCode's (MIT) trouser blocks for the construction.
//!
//! The pieces start flat in front of and behind the legs (from the avatar's vertices when
//! given), each leg's crotch fork 1.5 cm off the centre line. Right and left are the
//! pattern's, as everywhere in garment_spec: `front-right` covers the wearer's left leg.
use super::fitting::{self, Applies};
use super::outerwear::{self, Options, ShellSpec, planes, sew_flat, sew_pair};
use super::{
    Body, Cuffs, Draft, FrontOpening, GarmentSpec, HemBand, Length, Piece, Pocket, Pockets, Seg,
    Sew, SleeveStyle, Straps, TrouserStyle, curved, mirror_path, seg,
};
use crate::garment::domain::InternalLine;
use glam::{DVec2, DVec3};

/// How far each leg's crotch fork starts from the centre line, metres.
const FORK_GAP: f64 = 0.015;

/// Where the hem falls below the waist for `length` (or `length_cm` from the waist).
fn hem_depth(spec: &GarmentSpec, body: &Body, crotch: f64) -> Result<f64, String> {
    let s = body.scale();
    let [_, knee, ankle] = body.leg;
    let (y_knee, y_ankle) = (body.waist_y - knee.y, body.waist_y - ankle.y);
    let most = body.waist_y - body.floor_y - 0.02;
    let y = match spec.length_cm {
        Some(cm) => (cm / 100.).clamp(crotch + 0.04 * s, most),
        None => match spec.length.unwrap_or(Length::Ankle) {
            Length::Mini => crotch + 0.09 * s,
            Length::Knee => y_knee,
            Length::Midi => (y_knee + y_ankle) / 2.,
            Length::Ankle | Length::Floor => y_ankle,
            Length::Crop | Length::Waist | Length::Hip | Length::Seat => {
                return Err(format!(
                    "A {} is mini (shorts), knee, midi or ankle length (or give length_cm \
                     from the waist)",
                    spec.kind.word()
                ));
            }
        },
    };
    Ok(y.min(most))
}

/// How the leg panels start at the waist.
struct Waist {
    /// A quarter of the waist, fixed (a jumpsuit's, sewn to its shell).
    quarter: Option<f64>,
    /// How far below the frame's origin the waist runs (a waistband's depth).
    top: f64,
    /// How much higher the back's centre is at the waist.
    raise: f64,
    /// The backs' waists take a bib's strap 10 cm from the centre.
    strap_roots: bool,
    /// The frame's origin height in the world.
    origin_y: f64,
}

/// Drafts the four leg panels into `d` with their seams; `wide` legs for cargo trousers.
fn legs(
    d: &mut Draft,
    spec: &GarmentSpec,
    body: &Body,
    vertices: Option<&[DVec3]>,
    wide: bool,
    waist: Waist,
) -> Result<(), String> {
    let Waist {
        quarter: waist4,
        top,
        raise,
        strap_roots,
        origin_y,
    } = waist;
    let s = body.scale();
    let h_ease = body.hip + 0.045 * s;
    let w4 = waist4.unwrap_or((body.waist + 0.025 * s) / 4.);
    let y_hip = body.waist_y - body.hip_y;
    let y_cr = (body.waist_y - body.crotch_y + 0.015 * s).max(y_hip + 0.04);
    if !(y_hip > top + 0.03 && body.crotch_y < body.hip_y) {
        return Err(
            "This avatar's waist, hip and crotch heights do not leave room for trousers".into(),
        );
    }
    let y_hem = hem_depth(spec, body, y_cr)?;
    if y_hem < y_cr + 0.03 {
        return Err("Trousers reach at least a few centimetres below the crotch".into());
    }
    let [_, _, ankle] = body.leg;
    let y_ankle = (body.waist_y - ankle.y).max(y_hem);
    // Where the waist is wider than the hip (a heavy or apple-shaped body), the side seam runs
    // straight down from the waist past the hip, as wide as the waist: the leg is cut round
    // the belly rather than refused. The crotch extensions stay the hip's.
    let out_x = (h_ease / 4.).max(w4);
    if w4 > h_ease / 4. {
        d.notes.push(format!(
            "The waist ({:.0} cm) is wider than the hip ({:.0} cm): the side seams run straight \
             down from the waist past the hip",
            body.waist * 100.,
            body.hip * 100.
        ));
    }
    let (cf, cb) = (h_ease / 16., h_ease / 10.);
    // The front's crease halfway between its crotch fork and its outseam; the hem as wide
    // as asked at the ankle and the legs' lines cut where the hem falls.
    let crease = (out_x - cf) / 2.;
    let hw = if wide {
        (0.13 * s).max(0.24 * body.hip)
    } else {
        (0.095 * s).max(0.16 * body.hip)
    };
    let h_out = DVec2::new(out_x, y_hip);
    let f_in = DVec2::new(-cf, y_cr);
    let full_out = DVec2::new(crease + hw / 2., y_ankle);
    let full_in = DVec2::new(crease - hw / 2., y_ankle);
    let b_out = h_out.lerp(full_out, (y_hem - y_hip) / (y_ankle - y_hip));
    let b_in = f_in.lerp(full_in, (y_hem - y_cr) / (y_ankle - y_cr));
    // Fitted to the figure (`fitting`): the centre front waist raised for the abdomen, the
    // centre back for the seat and lowered for a swayed back (the shell takes the sway when
    // the legs hang from one).
    let fit = fitting::resolve(spec, body)?;
    let sway = if waist4.is_some() { 0. } else { fit.sway_back };
    let outline = |back: bool| -> Vec<Seg> {
        let ext = if back { cb } else { cf };
        let fork = DVec2::new(-ext, y_cr);
        // The back's inseam is the front's moved over by its longer crotch.
        let b_in = if back { fork + (b_in - f_in) } else { b_in };
        let w_in = DVec2::new(0., top - if back { raise } else { 0. });
        let mut o = vec![
            seg(w_in.x, w_in.y, "waist"),
            seg(w4, top, "outseam-upper"),
            seg(h_out.x, h_out.y, "outseam-lower"),
            seg(b_out.x, b_out.y, "hem"),
            seg(b_in.x, b_in.y, "inseam"),
            curved(
                fork,
                "crotch",
                DVec2::new(-0.45 * ext, y_cr),
                DVec2::new(0., 0.65 * y_cr + 0.35 * y_hip),
            ),
            seg(0., y_hip, "centre"),
        ];
        if back && strap_roots {
            // Bib overalls: the back's waist takes a strap 10 cm from the centre.
            let sw = 0.032 * s;
            let (x0, x1) = (0.10 * s - sw / 2., 0.10 * s + sw / 2.);
            if x1 < w4 - 0.02 {
                o.splice(1..1, [seg(x0, top, "strap-root"), seg(x1, top, "waist-2")]);
            }
        }
        fitting::open_centre(
            &mut o,
            top + 1e-4,
            true,
            w4,
            if back { fit.seat - sway } else { fit.abdomen },
        );
        // Fuller thighs (The Perfect Fit, Zieman): a quarter of the amount at each seam
        // edge on the crotch line, blended from the hip to the hem and into the crotch.
        fitting::thigh(&mut o, crease, y_hip, y_cr, Some(y_hem), fit.thigh / 4.);
        o
    };
    fit.note(
        d,
        Applies {
            waist: true,
            thigh: true,
            ..Applies::default()
        },
    );
    let z = planes(
        vertices,
        origin_y - y_hem - 0.05,
        origin_y + 0.03,
        out_x + cb + 0.10,
    );
    // Clear of the toes in front where the hem comes down to the feet, as draft_garment's
    // trousers start.
    let z = if vertices.is_none() { (0.30, -0.22) } else { z };
    for (part, back, ext, zz) in [("front", false, cf, z.0), ("back", true, cb, z.1)] {
        let right = outline(back);
        let left = mirror_path(&right, right[0].at);
        let dx = FORK_GAP + ext;
        d.pieces.push(Piece::new(
            &format!("{part}-right"),
            &format!("{part} right leg"),
            right,
            DVec3::new(dx, origin_y, zz),
        ));
        d.pieces.push(Piece::new(
            &format!("{part}-left"),
            &format!("{part} left leg"),
            left,
            DVec3::new(-dx, origin_y, zz),
        ));
    }
    // The outseams and inseams edge by edge (a thigh point adds one; the back's lines are
    // the front's moved over, so the widened seams stay exactly as long).
    let seam_edges: Vec<String> = outline(false)
        .iter()
        .map(|sg| sg.name.clone())
        .filter(|n| n.starts_with("outseam") || n.starts_with("inseam"))
        .collect();
    for side in ["right", "left"] {
        let (f, b) = (format!("front-{side}"), format!("back-{side}"));
        for edge in &seam_edges {
            sew_pair(d, &format!("{edge}-{side}"), &f, &b, edge, edge);
        }
    }
    for part in ["front", "back"] {
        let (r, l) = (format!("{part}-right"), format!("{part}-left"));
        for edge in ["centre", "crotch"] {
            sew_pair(d, &format!("{edge}-{part}"), &r, &l, edge, edge);
        }
    }
    d.built.push(format!(
        "trousers in four leg panels, {:.0} cm from the waist to the hem, {:.0} cm round each \
         leg's hem",
        y_hem * 100.,
        ((b_out.x - b_in.x) * 2. + (cb - cf)) * 100.
    ));
    Ok(())
}

/// Cargo pockets over the fronts' thighs, or patch pockets on the backs' seat.
fn leg_pockets(d: &mut Draft, body: &Body, pockets: Pockets) {
    let s = body.scale();
    let y_hip = body.waist_y - body.hip_y;
    let y_cr = body.waist_y - body.crotch_y;
    let y_knee = body.waist_y - body.leg[1].y;
    let y_hem = d
        .piece("front-right")
        .outline
        .iter()
        .map(|p| p.at.y)
        .fold(0., f64::max);
    match pockets {
        Pockets::Cargo => {
            if y_hem < y_cr + 0.24 * s {
                d.notes.push(
                    "Cargo pockets sit over the thighs: these trousers are too short for them, \
                     so they were left out"
                        .into(),
                );
                return;
            }
            // 14 cm across: 16, set 3 cm in from the outseam, its inner edge lay over the
            // front of the thigh, where the leg presses on it, and the stitching there shook
            // (still moving at 14 simulated seconds); nearer the outseam it strained past 8 %.
            let size = DVec2::new(0.14, 0.19) * s;
            for (id, sign) in [("front-right", 1.), ("front-left", -1.)] {
                let p = d.piece(id);
                let y = 0.5 * (y_cr + y_knee).min(2. * y_hem - 0.1);
                // Toward the outseam, 3 cm from it where the leg is narrowest beside the
                // pocket (its bottom): measured from the hip's width instead, it came within
                // a centimetre or two of the seam down the thigh, where the leg's curve
                // strained it past a woven's limit.
                let i = p
                    .outline
                    .iter()
                    .position(|q| q.name == "outseam-lower")
                    .expect("a leg panel has an outseam");
                let (a, b) = (p.outline[i].at, p.outline[(i + 1) % p.outline.len()].at);
                let bottom = y + size.y / 2.;
                let t = ((bottom - a.y) / (b.y - a.y)).clamp(0., 1.);
                let out = a.x.abs() + (b.x.abs() - a.x.abs()) * t;
                let centre = DVec2::new(sign * (out - size.x / 2. - 0.03 * s), y);
                d.pockets.push(Pocket {
                    host: id.into(),
                    centre,
                    size,
                    name: "Cargo pocket".into(),
                    outward: 1.,
                });
            }
            d.built.push("cargo pockets over the thighs".into());
        }
        Pockets::Patch => {
            let size = DVec2::new(0.13, 0.14) * s;
            for (id, sign) in [("back-right", 1.), ("back-left", -1.)] {
                let centre = DVec2::new(sign * 0.09 * s, y_hip * 0.5 + size.y / 2.);
                d.pockets.push(Pocket {
                    host: id.into(),
                    centre,
                    size,
                    name: "Back pocket".into(),
                    outward: -1.,
                });
            }
            d.built.push("patch pockets on the seat".into());
        }
        Pockets::None | Pockets::Welt => {}
    }
}

/// Trousers, shorts, cargo trousers: four leg panels, optionally a waistband and pockets.
pub(super) fn trousers(
    d: &mut Draft,
    spec: &GarmentSpec,
    body: &Body,
    vertices: Option<&[DVec3]>,
    o: &Options,
) -> Result<(), String> {
    let s = body.scale();
    let mut unused = Vec::new();
    if spec.straps != Straps::Sleeveless {
        unused.push("straps");
    }
    if o.collar != super::Collar::None {
        unused.push("collar");
    }
    let classic = spec.trousers.unwrap_or_default() != TrouserStyle::Casual;
    if o.cuffs == Cuffs::Rib || (o.cuffs == Cuffs::TurnUp && !classic) {
        unused.push("cuffs");
    }
    if spec.front_opening.is_some() {
        unused.push("front_opening");
    }
    if spec.neckline != super::Neckline::default() || spec.neckline_depth_cm.is_some() {
        unused.push("neckline");
    }
    if spec.sleeve_style.is_some() {
        unused.push("sleeve_style");
    }
    if !unused.is_empty() {
        d.notes.push(format!(
            "Trousers have no upper body: {} left out",
            unused.join(", ")
        ));
    }
    if o.hem_band == HemBand::Rib {
        d.notes.push(
            "Trousers take hem_band waistband (a ribbed band is a jacket's): left out".into(),
        );
    }
    if classic {
        return classic_legs(d, spec, body, vertices, o);
    }
    let band = (o.hem_band == HemBand::Waistband).then_some(0.04 * s);
    legs(
        d,
        spec,
        body,
        vertices,
        o.pockets == Pockets::Cargo,
        Waist {
            quarter: None,
            top: band.unwrap_or(0.),
            raise: if band.is_some() { 0. } else { 0.025 * s },
            strap_roots: false,
            origin_y: body.waist_y,
        },
    )?;
    if let Some(depth) = band {
        // Front and back, each across both legs' waists, sewn at the sides; over a centre
        // waist raised for the figure (`fitting`).
        let fit = fitting::resolve(spec, body)?;
        for part in ["front", "back"] {
            let id = format!("waistband-{part}");
            let lifted = if part == "front" {
                fit.abdomen
            } else {
                fit.seat - fit.sway_back
            }
            .max(0.);
            let host = vec![
                (format!("{part}-left"), "waist".to_owned()),
                (format!("{part}-right"), "waist".to_owned()),
            ];
            let len = outerwear::chain_length(d, &host);
            let z = d.piece(&format!("{part}-right")).origin.z;
            // Centred on the body, its bottom a centimetre over the legs' waist (which runs
            // `depth` under the waist).
            d.pieces.push(Piece::new(
                &id,
                &format!("waistband {part}"),
                outerwear::band(
                    -len / 2.,
                    len / 2.,
                    -0.01 - lifted,
                    depth,
                    false,
                    ["end-minus", "end-plus"],
                ),
                DVec3::new(0., body.waist_y, z),
            ));
            sew_flat(
                d,
                &format!("{id}-attach"),
                host,
                vec![(id.clone(), "attach".into())],
                false,
            );
        }
        for end in ["end-plus", "end-minus"] {
            sew_pair(
                d,
                &format!("waistband-{end}"),
                "waistband-front",
                "waistband-back",
                end,
                end,
            );
        }
        d.built.push("an interfaced waistband".into());
    }
    leg_pockets(d, body, o.pockets);
    Ok(())
}

/// A body rise: how far over the crotch the classic trousers' waistband tops, as a fraction
/// of the body's scale (Aldrich's 28 cm on the 102 cm seat, Poulin's 11 to 14 in from the
/// crotch to the top edge; most trousers sit 4 cm under the natural waist).
const CLASSIC_RISE: f64 = 0.28;
/// The waistband's depth.
const CLASSIC_BAND: f64 = 0.04;
/// The hem's circumference as a share of the seat (Aldrich's 22.6 cm half width on the 102 cm
/// seat, Poulin's 20 in bottom on a 40 in seat, Jungclaus's 46 cm leg on 102).
const CLASSIC_HEM: f64 = 0.45;
/// The back dart's intake and length.
const CLASSIC_DART: (f64, f64) = (0.025, 0.12);
/// The two front pleats' depths (Jungclaus's 3 cm at the break line and a second behind it).
const CLASSIC_PLEATS: [f64; 2] = [0.03, 0.02];
/// A turn-up's depth.
const TURN_UP: f64 = 0.04;
/// The women's tailored trouser block's hem as a share of the seat (Aldrich's 22 cm bottom
/// width on a 94 cm hip: 21 and 23 cm round the front and back halves).
const BLOCK_HEM: f64 = 0.47;
/// The women's block's front dart on the crease: its intake and length.
const BLOCK_FRONT_DART: (f64, f64) = (0.02, 0.10);
/// The women's block's two back darts at the thirds of the back's waist: intake and length.
const BLOCK_BACK_DARTS: [(f64, f64); 2] = [(0.02, 0.12), (0.02, 0.10)];

/// The classic tailored trousers, re-expressed from Aldrich's classic trouser block (*Metric
/// Pattern Cutting for Menswear*), Jungclaus's pants (*Modern Men's Tailoring*) and Poulin's
/// trouser formula (*Tailoring Suits, the Professional Way*), drafted from the avatar:
///
/// - The waistband tops [`CLASSIC_RISE`] over the crotch, where the trouser waist is measured
///   on the body; the seat is the body's fullest hip; the inside leg the crotch's height.
/// - The crotch line lies a centimetre under the crotch, the knee line half the inside leg and
///   5 cm under it. The front's fork runs a sixteenth of the seat past its fork line, the
///   back's half as much again; the front is a quarter of the seat wide (half a centimetre of
///   ease), the back two centimetres wider; each hem is [`CLASSIC_HEM`] of the seat round, the
///   back's two centimetres wider than the front's each side, the knees 1.5 cm wider still;
///   the crease halves each panel at the crotch line and the hem.
/// - The waist is a quarter of the trouser waist on each panel (the band cut to it), the front's centre slanted a
///   centimetre, the back's raised 3.5 cm at the seat seam and taken in by a dart
///   ([`CLASSIC_DART`]); pleated, the fronts carry two pleats ([`CLASSIC_PLEATS`]) eased into
///   the band. Jungclaus transfers the front's seam lengths to the back: the back's hip, waist
///   and fork heights are set so every outseam and inseam measures the same on both panels.
/// - The fly is the centre seam above the fork curve, zipped, its topstitching a J on the
///   left front; side pocket mouths slant from the waist to the side seam, a jetted pocket
///   mouth crosses each back dart; the creases are drawn front and back; turn-ups
///   (`cuffs: turn_up`, [`TURN_UP`]) are the hems' last 4 cm cut as bands of their own.
/// - **The women's tailored trouser block** (`trousers: block`, `kind: fitted_trousers`) is
///   the same draft with Aldrich's women's numbers (*Metric Pattern Cutting for Women's
///   Wear*, "The Classic Tailored Trouser Block"): a dart on each front's crease
///   ([`BLOCK_FRONT_DART`]), two on each back at the thirds of its waist
///   ([`BLOCK_BACK_DARTS`]), the back's centre raised 2 cm (not 3.5), the back a centimetre
///   and a half wider than the front at the hip and a centimetre at the knee and hem (not
///   two), the knees 1.3 cm wider than the hems, the hems [`BLOCK_HEM`] of the seat round.
///   The crease halves the panel as the men's does (the book's crease, a twelfth of the hip
///   and 1.5 cm from the fork line, falls within half a centimetre of it).
fn classic_legs(
    d: &mut Draft,
    spec: &GarmentSpec,
    body: &Body,
    vertices: Option<&[DVec3]>,
    o: &Options,
) -> Result<(), String> {
    let s = body.scale();
    let pleated = spec.trousers == Some(TrouserStyle::Pleated);
    let womens = spec.trousers == Some(TrouserStyle::Block);
    let turn_ups = o.cuffs == Cuffs::TurnUp;
    if o.hem_band == HemBand::Waistband {
        d.notes
            .push("The classic trousers always have a waistband: hem_band was left out".into());
    }
    // The frame: the band's top, y down.
    let origin_y = body.crotch_y + CLASSIC_RISE * s;
    if origin_y > body.underarm_y - 0.10 * s {
        return Err("This avatar's crotch is too close to its underarms for trousers".into());
    }
    let top = CLASSIC_BAND * s;
    let waist = body.girth_at(origin_y - top / 2.);
    let seat = body.hip.max(waist);
    let y_hip = (origin_y - body.hip_y).max(top + 0.04 * s);
    let y_cr = origin_y - body.crotch_y + 0.01 * s;
    if y_hip > y_cr - 0.03 * s {
        return Err("This avatar's hip is too close to its crotch for trousers".into());
    }
    let inseam = body.crotch_y - body.floor_y;
    let y_knee = y_cr + inseam / 2. + 0.05 * s;
    // The hem: `hem_depth` measures from the body's waist.
    let depth = hem_depth(spec, body, body.waist_y - body.crotch_y + 0.015 * s)?;
    let y_hem = origin_y - (body.waist_y - depth);
    if y_hem < y_cr + 0.05 * s {
        return Err("The classic trousers reach at least 5 cm below the crotch".into());
    }
    let short = y_hem < y_knee + 0.03 * s;
    // Turn-ups: the hem's last 4 cm cut as a band of its own in the leg's surface (a band laid
    // over the leg outside it snapped into a ring round the shin at the start and held the hem
    // 8 cm up, the leg ruched above it).
    let turn_ups = turn_ups && !short;
    let y_leg = if turn_ups { y_hem - TURN_UP * s } else { y_hem };
    // Widths (half the hem and knee each side of the crease).
    let (ef, eb) = (
        seat / 16. + 0.005 * s,
        1.5 * (seat / 16. + 0.005 * s) + 0.005 * s,
    );
    let side_f = seat / 4. + 0.005 * s;
    let crease = (side_f - ef) / 2.;
    let hf = if womens { BLOCK_HEM } else { CLASSIC_HEM } * seat / 4. - 0.01 * s;
    let hb = hf + if womens { 0.01 } else { 0.02 } * s;
    let knee_extra = if womens { 0.013 } else { 0.015 } * s;
    let kf = hf + knee_extra;
    let kb = hb + knee_extra;
    // Fuller thighs (`fitting`, The Perfect Fit and Zieman): a quarter of the amount at each
    // outseam and inseam on the crotch line, blended to the hem and into the crotch seam, the
    // outseam given a point on the line to bend at (Aldrich 21: waist through the thigh point
    // to the knee). Drawn into the draft, so the back's hip point and fork are solved on the
    // widened lines and its seams stay exactly as long as the front's.
    let fit = fitting::resolve(spec, body)?;
    let q = if short { 0. } else { fit.thigh / 4. };
    if short && fit.thigh.abs() > 1e-9 {
        d.notes
            .push("The thigh alteration needs trousers below the knee: left out".into());
    }
    let t_knee = ((y_leg - y_knee) / (y_leg - y_cr)).clamp(0., 1.);
    // The front. The waist is the trouser waist exactly: the waistband is cut to it (Poulin's
    // belt), and on a rigid body it slides down until the body is as wide as it.
    let w4 = waist / 4.;
    let pleats: f64 = if pleated {
        CLASSIC_PLEATS.iter().sum::<f64>() * s
    } else {
        0.
    };
    let cf_top = DVec2::new(0.01 * s, top);
    let front_dart = womens.then_some((BLOCK_FRONT_DART.0 * s, BLOCK_FRONT_DART.1 * s));
    let fw = DVec2::new(cf_top.x + w4 + pleats + front_dart.map_or(0., |d| d.0), top);
    let fh = DVec2::new(side_f, y_hip);
    let fk_out = DVec2::new(crease + kf + q * t_knee, y_knee);
    let fk_in = DVec2::new(crease - kf - q * t_knee, y_knee);
    let fhem_out = DVec2::new(crease + hf, y_leg);
    let fhem_in = DVec2::new(crease - hf, y_leg);
    let f_tip = DVec2::new(-ef - q, y_cr);
    // The thigh point on the outseam: on the crotch line, the quarter out from the line the
    // hip-to-knee seam ran before.
    let f_thigh = (q.abs() > 1e-9).then(|| {
        let knee = DVec2::new(crease + kf, y_knee);
        fh.lerp(knee, (y_cr - fh.y) / (knee.y - fh.y)) + DVec2::new(q, 0.)
    });
    // Short trousers end above the knee: the lines are cut where the hem falls.
    let cut = |a: DVec2, b: DVec2| a.lerp(b, (y_hem - a.y) / (b.y - a.y));
    let (fk_out, fk_in, fhem_out, fhem_in) = if short {
        (
            cut(fh, fk_out),
            cut(f_tip, fk_in),
            cut(fh, fk_out),
            cut(f_tip, fk_in),
        )
    } else {
        (fk_out, fk_in, fhem_out, fhem_in)
    };
    let mut front: Vec<Seg> = {
        let mut o = vec![seg(cf_top.x, cf_top.y, "waist")];
        if let Some((dw, dl)) = front_dart {
            o.push(seg(crease - dw / 2., top, "dart-a"));
            o.push(seg(crease, top + dl, "dart-b"));
            o.push(seg(crease + dw / 2., top, "waist-2"));
        }
        o.push(seg(fw.x, fw.y, "outseam-upper"));
        o.push(seg(fh.x, fh.y, "outseam-mid"));
        if let Some(t) = f_thigh {
            o.push(seg(t.x, t.y, "outseam-thigh"));
        }
        if !short {
            o.push(seg(fk_out.x, fk_out.y, "outseam-lower"));
        }
        o.push(seg(fhem_out.x, fhem_out.y, "hem"));
        if !short {
            o.push(seg(fhem_in.x, fhem_in.y, "inseam-lower"));
        }
        o.push(seg(fk_in.x, fk_in.y, "inseam-upper"));
        o.push(curved(
            f_tip,
            "crotch",
            DVec2::new(0.45 * f_tip.x, y_cr),
            DVec2::new(0., 0.65 * y_cr + 0.35 * y_hip),
        ));
        o.push(seg(0., y_hip, "centre"));
        o
    };
    // The back: the same seam lengths, Jungclaus's transfer.
    let x_bf = 0.25 * (seat / 8. - 0.01 * s);
    let raise = if womens { 0.02 } else { 0.035 } * s;
    let cb_top = DVec2::new(x_bf + 0.02 * s, top - raise);
    let bk_out = DVec2::new(crease + kb + q * t_knee, y_knee);
    let bk_in = DVec2::new(crease - kb - q * t_knee, y_knee);
    let bhem_out = DVec2::new(crease + hb, y_leg);
    let bhem_in = DVec2::new(crease - hb, y_leg);
    // The back's hip point: the seat's width from the back fork line, at the height that
    // makes the knee-to-hip seam as long as the front's.
    let side_b = x_bf + seat / 4. + if womens { 0.015 } else { 0.02 } * s;
    let up = |from: DVec2, x: f64, len: f64| {
        let dx = x - from.x;
        DVec2::new(x, from.y - (len * len - dx * dx).max(0.).sqrt())
    };
    // With a thigh point, the back's hip height is solved so the bent hip-to-knee seam is
    // exactly as long as the front's.
    let (bh, b_thigh) = match f_thigh {
        None => (up(bk_out, side_b, fk_out.distance(fh)), None),
        Some(t) => {
            let front_out = fh.distance(t) + t.distance(fk_out);
            let knee = DVec2::new(crease + kb, y_knee);
            let chain = |y: f64| {
                let bh = DVec2::new(side_b, y);
                let t = bh.lerp(knee, (y_cr - y) / (knee.y - y)) + DVec2::new(q, 0.);
                (bh.distance(t) + t.distance(bk_out), bh, t)
            };
            let (mut lo, mut hi) = (bk_out.y - front_out, y_cr - 0.02);
            for _ in 0..60 {
                let mid = 0.5 * (lo + hi);
                if chain(mid).0 > front_out {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            let (_, bh, t) = chain(0.5 * (lo + hi));
            (bh, Some(t))
        }
    };
    // Its waist point: the quarter waist and the dart from the raised centre back, at the
    // height that makes the hip-to-waist seam as long as the front's.
    let back_darts: Vec<(f64, f64)> = if womens {
        BLOCK_BACK_DARTS
            .iter()
            .map(|(w, l)| (w * s, l * s))
            .collect()
    } else {
        vec![(CLASSIC_DART.0 * s, CLASSIC_DART.1 * s)]
    };
    let (dart_w, dart_l) = back_darts[0];
    let bw_x = cb_top.x + w4 + back_darts.iter().map(|d| d.0).sum::<f64>();
    let bw = up(bh, bw_x, fh.distance(fw));
    // The back fork tip: half as far again past the front's, at the height that makes the
    // inseam as long as the front's.
    let b_tip = {
        let dx = -eb - q - bk_in.x;
        let len = fk_in.distance(f_tip);
        DVec2::new(-eb - q, bk_in.y - (len * len - dx * dx).max(0.).sqrt())
    };
    // The darts along the waist, square to it: one midway, or two at the thirds.
    let along = (bw - cb_top).normalize();
    let down = DVec2::new(-along.y, along.x);
    let n_darts = back_darts.len();
    let dart_points: Vec<(DVec2, DVec2, DVec2)> = back_darts
        .iter()
        .enumerate()
        .map(|(k, (w, l))| {
            let m = cb_top.lerp(bw, (k + 1) as f64 / (n_darts + 1) as f64);
            (m - along * w / 2., m + down * l, m + along * w / 2.)
        })
        .collect();
    let mid = cb_top.lerp(bw, 1. / (n_darts + 1) as f64);
    let y_mid = 0.5 * (cb_top.y + y_cr);
    let (bk_out, bk_in, bhem_out, bhem_in) = if short {
        (
            cut(bh, bk_out),
            cut(b_tip, bk_in),
            cut(bh, bk_out),
            cut(b_tip, bk_in),
        )
    } else {
        (bk_out, bk_in, bhem_out, bhem_in)
    };
    let mut back: Vec<Seg> = {
        let mut o = vec![seg(cb_top.x, cb_top.y, "waist")];
        for (k, (da, apex, db)) in dart_points.iter().enumerate() {
            let tag = if k == 0 {
                String::new()
            } else {
                format!("{}-", k + 1)
            };
            o.push(seg(da.x, da.y, &format!("dart-{tag}a")));
            o.push(seg(apex.x, apex.y, &format!("dart-{tag}b")));
            o.push(seg(db.x, db.y, &format!("waist-{}", k + 2)));
        }
        o.push(seg(bw.x, bw.y, "outseam-upper"));
        o.push(seg(bh.x, bh.y, "outseam-mid"));
        if let Some(t) = b_thigh {
            o.push(seg(t.x, t.y, "outseam-thigh"));
        }
        if !short {
            o.push(seg(bk_out.x, bk_out.y, "outseam-lower"));
        }
        o.push(seg(bhem_out.x, bhem_out.y, "hem"));
        if !short {
            o.push(seg(bhem_in.x, bhem_in.y, "inseam-lower"));
        }
        o.push(seg(bk_in.x, bk_in.y, "inseam-upper"));
        o.push(curved(
            b_tip,
            "crotch",
            DVec2::new(b_tip.x + 0.45 * (x_bf - b_tip.x), b_tip.y),
            DVec2::new(x_bf, y_mid + 0.65 * (y_cr - y_mid)),
        ));
        o.push(seg(x_bf, y_mid, "centre"));
        o
    };
    // Fitted to the figure (`fitting`, Aldrich 20 and 22): the centre front waist raised for
    // the abdomen, the centre back for the seat and lowered for a swayed back, each tapering
    // to nothing at the side.
    let (front_darts, back_darts) = (fitting::darts(&front), fitting::darts(&back));
    fitting::open_centre(&mut front, top + 1e-4, true, fw.x, fit.abdomen);
    fitting::open_centre(&mut back, top + 1e-4, true, bw.x, fit.seat - fit.sway_back);
    fitting::true_darts(&mut front, &front_darts);
    fitting::true_darts(&mut back, &back_darts);
    fit.note(
        d,
        Applies {
            waist: true,
            thigh: true,
            ..Applies::default()
        },
    );
    let z = planes(
        vertices,
        origin_y - y_hem - 0.05,
        origin_y + 0.03,
        side_b + eb + 0.10,
    );
    let z = if vertices.is_none() { (0.30, -0.22) } else { z };
    for (part, outline, ext, zz) in [("front", &front, ef, z.0), ("back", &back, eb, z.1)] {
        let right = outline.clone();
        let left = mirror_path(&right, right[0].at);
        let dx = FORK_GAP + ext;
        d.pieces.push(Piece::new(
            &format!("{part}-right"),
            &format!("{part} right leg"),
            right,
            DVec3::new(dx, origin_y, zz),
        ));
        d.pieces.push(Piece::new(
            &format!("{part}-left"),
            &format!("{part} left leg"),
            left,
            DVec3::new(-dx, origin_y, zz),
        ));
    }
    // Seams: outseams and inseams as chains of their edges in the outline's order (a thigh
    // point adds one), exactly as long on both panels.
    let r = |piece: &str, edge: &str| (piece.to_owned(), edge.to_owned());
    let edges = |prefix: &str| -> Vec<String> {
        front
            .iter()
            .map(|sg| sg.name.clone())
            .filter(|n| n.starts_with(prefix))
            .collect()
    };
    let (out_edges, in_edges) = (edges("outseam"), edges("inseam"));
    for side in ["right", "left"] {
        let (f, b) = (format!("front-{side}"), format!("back-{side}"));
        // A chain runs in its piece's travel order: the left legs are the right's mirror
        // images, whose edges run the other way round.
        let chain = |piece: &str, names: &[String]| -> Vec<(String, String)> {
            let mut c: Vec<(String, String)> = names.iter().map(|n| r(piece, n)).collect();
            if side == "left" {
                c.reverse();
            }
            c
        };
        sew_flat(
            d,
            &format!("outseam-{side}"),
            chain(&f, &out_edges),
            chain(&b, &out_edges),
            false,
        );
        sew_flat(
            d,
            &format!("inseam-{side}"),
            chain(&f, &in_edges),
            chain(&b, &in_edges),
            false,
        );
    }
    for part in ["front", "back"] {
        let (rt, lt) = (format!("{part}-right"), format!("{part}-left"));
        for edge in ["centre", "crotch"] {
            sew_pair(d, &format!("{edge}-{part}"), &rt, &lt, edge, edge);
        }
    }
    // The darts: the back's, and the fronts' on the women's block.
    let mut darted: Vec<(&str, usize)> = vec![("back", n_darts)];
    if front_dart.is_some() {
        darted.push(("front", 1));
    }
    for (part, n) in darted {
        for k in 0..n {
            let tag = if k == 0 {
                String::new()
            } else {
                format!("{}-", k + 1)
            };
            let (a, b) = (format!("dart-{tag}a"), format!("dart-{tag}b"));
            let id = if k == 0 {
                format!("dart-{part}")
            } else {
                format!("dart-{}-{part}", k + 1)
            };
            let (rt, lt) = (format!("{part}-right"), format!("{part}-left"));
            d.sews.push(Sew {
                id: format!("{id}-right"),
                a: vec![r(&rt, &a)],
                b: vec![r(&rt, &b)],
                reverse_b: true,
                ease: false,
            });
            d.sews.push(Sew {
                id: format!("{id}-left"),
                a: vec![r(&lt, &b)],
                b: vec![r(&lt, &a)],
                reverse_b: true,
                ease: false,
            });
        }
    }
    // The fly: the fronts' centre seam zipped.
    d.zippers.push(r("front-right", "centre"));
    d.zippers.push(r("front-left", "centre"));
    // The waistband, front and back halves, each as long as the panels' waists it joins (the
    // trouser waist, the quarters' half centimetres and the back's dart taken out); pleated,
    // the fronts' pleats are eased onto the front half, cut to the trouser waist.
    for (part, front) in [("front", true), ("back", false)] {
        let id = format!("waistband-{part}");
        // The panels' waist segments between their darts, left to right.
        let n_waists = if front {
            1 + usize::from(front_dart.is_some())
        } else {
            n_darts + 1
        };
        let names: Vec<String> = (0..n_waists)
            .map(|k| {
                if k == 0 {
                    "waist".to_owned()
                } else {
                    format!("waist-{}", k + 1)
                }
            })
            .collect();
        let host: Vec<(String, String)> = names
            .iter()
            .rev()
            .map(|e| r(&format!("{part}-left"), e))
            .chain(names.iter().map(|e| r(&format!("{part}-right"), e)))
            .collect();
        let eased = front && pleated;
        let half = if eased {
            outerwear::chain_length(d, &host) - 2. * pleats
        } else {
            outerwear::chain_length(d, &host)
        };
        let zz = d.piece(&format!("{part}-right")).origin.z;
        // A centimetre over the panels' waists in their plane: the back's over its raised
        // centre, and either over a centre raised for the figure (`fitting`).
        let lifted = if front {
            fit.abdomen
        } else {
            raise + fit.seat - fit.sway_back
        };
        let y0 = -0.01 - lifted.max(if front { 0. } else { raise });
        d.pieces.push(Piece::new(
            &id,
            &format!("waistband {part}"),
            outerwear::band(
                -half / 2.,
                half / 2.,
                y0,
                top,
                false,
                ["end-minus", "end-plus"],
            ),
            DVec3::new(0., origin_y, zz),
        ));
        sew_flat(
            d,
            &format!("{id}-attach"),
            host,
            vec![(id.clone(), "attach".into())],
            eased,
        );
    }
    for end in ["end-plus", "end-minus"] {
        sew_pair(
            d,
            &format!("waistband-{end}"),
            "waistband-front",
            "waistband-back",
            end,
            end,
        );
    }
    // Turn-ups: a band under each panel's hem in its surface, its ends sewn front to back.
    if turn_ups {
        let depth = TURN_UP * s;
        for (part, hem_in, hem_out) in [("front", fhem_in, fhem_out), ("back", bhem_in, bhem_out)] {
            for side in ["right", "left"] {
                let host = format!("{part}-{side}");
                let id = format!("turn-up-{part}-{side}");
                let p = d.piece(&host).clone();
                let sign = if side == "right" { 1. } else { -1. };
                let (xa, xb) = if sign > 0. {
                    (hem_in.x, hem_out.x)
                } else {
                    (-hem_out.x, -hem_in.x)
                };
                let (inner, outer) = if sign > 0. {
                    ("end-in", "end-out")
                } else {
                    ("end-out", "end-in")
                };
                let mut band = Piece::new(
                    &id,
                    &format!("turn-up {part} {side}"),
                    outerwear::band(xa, xb, y_leg, depth, true, [inner, outer]),
                    p.origin,
                );
                band.layer = p.layer;
                d.pieces.push(band);
                sew_flat(
                    d,
                    &format!("{id}-attach"),
                    vec![r(&host, "hem")],
                    vec![r(&id, "attach")],
                    false,
                );
            }
        }
        for side in ["right", "left"] {
            for end in ["end-in", "end-out"] {
                sew_pair(
                    d,
                    &format!("turn-up-{end}-{side}"),
                    &format!("turn-up-front-{side}"),
                    &format!("turn-up-back-{side}"),
                    end,
                    end,
                );
            }
        }
    } else if o.cuffs == Cuffs::TurnUp {
        d.notes
            .push("Shorts take no turn-ups: cuffs was left out".into());
    }
    // Drawn lines: the creases, the fly's topstitching, the pocket mouths, all kept 5 mm off
    // the sewn edges so they meet no seam vertex.
    let top = top + 0.005;
    let y_leg = y_leg - 0.005;
    let line = |id: &str, points: Vec<DVec2>| InternalLine {
        id: id.into(),
        tangents: vec![DVec2::ZERO; points.len()],
        points,
        closed: false,
        group: None,
    };
    for side in ["right", "left"] {
        let sign = if side == "right" { 1. } else { -1. };
        let m = |p: DVec2| DVec2::new(sign * p.x, p.y);
        let f = format!("front-{side}");
        let b = format!("back-{side}");
        let crease_top = if pleated {
            top
        } else if let Some((_, dl)) = front_dart {
            top + dl
        } else {
            y_hip
        };
        d.lines.push((
            f.clone(),
            line(
                &format!("crease-front-{side}"),
                vec![
                    m(DVec2::new(crease, crease_top)),
                    m(DVec2::new(crease, y_leg)),
                ],
            ),
        ));
        d.lines.push((
            b.clone(),
            line(
                &format!("crease-back-{side}"),
                vec![m(DVec2::new(crease, y_cr)), m(DVec2::new(crease, y_leg))],
            ),
        ));
        // Slanted side pockets: 5 cm in on the waist down to the side seam 18 cm under it.
        let y_p = top + 0.18 * s;
        let t = ((y_p - fw.y) / (fh.y - fw.y)).clamp(0., 1.);
        let at_side = fw.lerp(fh, t) - DVec2::new(0.005, 0.);
        d.lines.push((
            f.clone(),
            line(
                &format!("pocket-front-{side}"),
                vec![m(DVec2::new(fw.x - 0.05 * s, top)), m(at_side)],
            ),
        ));
        // A jetted back pocket, 14 cm across, 7 cm under the waist across the sewn dart: drawn
        // up to the dart's edges on either side.
        let pc = mid + down * 0.07 * s;
        let gap = (dart_w / 2.) * (1. - 0.07 * s / dart_l).max(0.) + 0.002;
        for (k, (from, to)) in [
            (pc - along * 0.07 * s, pc - along * gap),
            (pc + along * gap, pc + along * 0.07 * s),
        ]
        .into_iter()
        .enumerate()
        {
            d.lines.push((
                b.clone(),
                line(
                    &format!("pocket-back-{side}-{}", k + 1),
                    vec![m(from), m(to)],
                ),
            ));
        }
        if pleated {
            for (k, dp) in CLASSIC_PLEATS.iter().enumerate() {
                let x = crease
                    + 0.01 * s
                    + if k == 0 {
                        0.
                    } else {
                        CLASSIC_PLEATS[0] * s + 0.02 * s
                    };
                d.lines.push((
                    f.clone(),
                    line(
                        &format!("pleat-{}-{side}", k + 1),
                        vec![m(DVec2::new(x, top)), m(DVec2::new(x + dp * s, top))],
                    ),
                ));
            }
        }
    }
    // The fly's J on the left front, 3.5 cm from the centre.
    d.lines.push((
        "front-left".into(),
        line(
            "fly",
            vec![
                DVec2::new(-0.035 * s, top),
                DVec2::new(-0.035 * s, y_hip - 0.02 * s),
                DVec2::new(-0.01 * s, y_hip + 0.02 * s),
            ],
        ),
    ));
    d.built.push(format!(
        "{} trousers in four leg panels from a {:.0} cm trouser waist ({:.0} cm over the \
         crotch) and a {:.0} cm seat: the waistband {:.0} cm deep, {:.0} cm from its top to the \
         hem, {:.0} cm round each hem, back darts {:.1} cm, a zipped fly{}{}",
        if pleated {
            "pleated"
        } else if womens {
            "women's tailored block"
        } else {
            "classic"
        },
        waist * 100.,
        (origin_y - body.crotch_y) * 100.,
        seat * 100.,
        top * 100.,
        y_hem * 100.,
        (2. * hf + 2. * hb) * 100.,
        dart_w * 100.,
        if pleated {
            ", two pleats in each front eased into the band"
        } else if womens {
            ", a dart on each front's crease and two in each back"
        } else {
            ""
        },
        if turn_ups { ", turn-ups" } else { "" }
    ));
    leg_pockets(d, body, o.pockets);
    Ok(())
}

/// A jumpsuit: with sleeves or wide straps a jacket's shell to the waist sewn to the trousers
/// there, the waist the same width on both; sleeveless, bib overalls: a bib over the front
/// trousers' waist and two straps from its corners over the shoulders to the back's waist.
pub(super) fn jumpsuit(
    d: &mut Draft,
    spec: &GarmentSpec,
    body: &Body,
    vertices: Option<&[DVec3]>,
    o: &Options,
) -> Result<(), String> {
    let s = body.scale();
    if o.hem_band != HemBand::None {
        return Err(
            "A jumpsuit has no separate waistband or hem band here: leave hem_band out".into(),
        );
    }
    let full = match spec.straps {
        Straps::Sleeveless => false,
        Straps::WideStraps | Straps::ShortSleeves | Straps::LongSleeves => true,
        other => {
            return Err(format!(
                "A jumpsuit is bib overalls (sleeveless) or has wide straps, short or long \
                 sleeves, not {}",
                super::straps_word(other)
            ));
        }
    };
    let w4 = (body.waist + 0.04 * s) / 4.;
    if !full {
        return overalls(d, spec, body, vertices, o, w4);
    }
    let sleeves = matches!(spec.straps, Straps::ShortSleeves | Straps::LongSleeves);
    let raglan = o.sleeve_style == SleeveStyle::Raglan;
    if raglan && !sleeves {
        return Err("A raglan jumpsuit has sleeves: give short_sleeves or long_sleeves".into());
    }
    let top = outerwear::shell_top(d, spec, spec.straps);
    let (b, sleeve_width) = outerwear::block(body, 0.10, sleeves);
    let e = body.shoulder_y - body.waist_y;
    if e < b.underarm + 0.05 {
        return Err("This avatar's waist is too close to its underarm for a jumpsuit".into());
    }
    // Wrapped round the torso as a jacket's shell starts (see outerwear::TorsoWrap).
    let wrap = outerwear::torso_wrap(body, vertices, body.waist_y - 0.05, body.shoulder_y + 0.05);
    let sh = ShellSpec {
        top: &top,
        e,
        hem_x: w4,
        raglan,
        z: (super::FRONT_Z, super::BACK_Z),
        wrap: Some(wrap),
        lengthen: b.shoulder_length,
        origin_y: body.shoulder_y,
        cape: false,
        fit: fitting::resolve(spec, body)?,
        scale: body.scale(),
    };
    let opening = match o.opening {
        FrontOpening::Open => {
            d.notes.push(
                "A jumpsuit's front is sewn down to the trousers: it was zipped instead of open"
                    .into(),
            );
            FrontOpening::Zip
        }
        other => other,
    };
    let rag = outerwear::shell(d, &b, &sh, opening)?;
    // The trousers a centimetre under the shell, the waist as wide as its hem.
    legs(
        d,
        spec,
        body,
        vertices,
        false,
        Waist {
            quarter: Some(w4),
            top: 0.,
            raise: 0.,
            strap_roots: false,
            origin_y: body.waist_y - 0.01,
        },
    )?;
    // Each half of the shell's hem to its leg's waist.
    sew_pair(
        d,
        "waist-front-right",
        "bodice-front-right",
        "front-right",
        "hem-right",
        "waist",
    );
    sew_pair(
        d,
        "waist-front-left",
        "bodice-front-left",
        "front-left",
        "hem-left",
        "waist",
    );
    sew_pair(
        d,
        "waist-back-right",
        "bodice-back",
        "back-right",
        "hem-right",
        "waist",
    );
    sew_pair(
        d,
        "waist-back-left",
        "bodice-back",
        "back-left",
        "hem-left",
        "waist",
    );
    d.built.push(format!(
        "upper body sewn to the trousers at the waist, {:.0} cm round, {}",
        w4 * 400.,
        if opening == FrontOpening::Zip {
            "zipped at the front (sewn shut, the zipper drawn)"
        } else {
            "closed at the front"
        }
    ));
    let o2 = Options {
        sleeve_style: o.sleeve_style,
        collar: o.collar,
        cuffs: o.cuffs,
        hem_band: HemBand::None,
        opening,
        pockets: Pockets::None,
        knit: o.knit,
    };
    outerwear::finish_upper(
        d,
        body,
        &b,
        &o2,
        rag,
        sleeves.then_some((spec.straps == Straps::LongSleeves, sleeve_width)),
        vertices,
        &top,
        None,
    )?;
    leg_pockets(d, body, o.pockets);
    Ok(())
}

/// Bib overalls: the trousers, a bib on the front's waist and two straps over the shoulders.
fn overalls(
    d: &mut Draft,
    spec: &GarmentSpec,
    body: &Body,
    vertices: Option<&[DVec3]>,
    o: &Options,
    w4: f64,
) -> Result<(), String> {
    let s = body.scale();
    if o.collar != super::Collar::None || o.cuffs != super::Cuffs::None {
        d.notes
            .push("Bib overalls have no collar or cuffs: left out".into());
    }
    legs(
        d,
        spec,
        body,
        vertices,
        o.pockets == Pockets::Cargo,
        Waist {
            quarter: Some(w4),
            top: 0.,
            raise: 0.,
            strap_roots: true,
            origin_y: body.waist_y - 0.01,
        },
    )?;
    // The bib, from the waist up to a little over the bust, narrower at the top.
    let h = (body.bust_y + 0.04 * s - body.waist_y).max(0.12 * s);
    let tw = 0.65 * w4;
    let sw = 0.032 * s;
    let bib = vec![
        seg(-tw, -h, "strap-root-left"),
        seg(-tw + sw, -h, "top"),
        seg(tw - sw, -h, "strap-root-right"),
        seg(tw, -h, "side-right"),
        seg(w4, 0., "base-right"),
        seg(0., 0., "base-left"),
        seg(-w4, 0., "side-left"),
    ];
    let zf = d.piece("front-right").origin.z;
    // Clear of the head too: the straps start standing up over the bib.
    let ls = (body.shoulder_y - body.bust_y) + (body.shoulder_y - body.waist_y) + 0.12 * s;
    let (front, _) = planes(
        vertices,
        body.waist_y - 0.02,
        body.waist_y + h + ls + 0.05,
        tw + 0.05,
    );
    let zf = zf.max(front);
    d.pieces.push(Piece::new(
        "bib",
        "bib",
        bib,
        DVec3::new(0., body.waist_y, zf),
    ));
    sew_pair(d, "bib-right", "bib", "front-right", "base-right", "waist");
    sew_pair(d, "bib-left", "bib", "front-left", "base-left", "waist");
    // Straps standing up from the bib's top corners, sewn there and to the back's waist.
    for (side, sign) in [("right", 1.), ("left", -1.)] {
        let id = format!("strap-{side}");
        let x0 = if sign > 0. { tw - sw } else { -tw };
        let y0 = -h - 0.01 - ls;
        d.pieces.push(Piece::new(
            &id,
            &format!("strap {side}"),
            outerwear::band(x0, x0 + sw, y0, ls, false, ["end-a", "end-b"])
                .into_iter()
                .map(|mut sg| {
                    sg.name = match sg.name.as_str() {
                        "attach" => "end-front".into(),
                        "free" => "end-back".into(),
                        _ => sg.name,
                    };
                    sg
                })
                .collect(),
            DVec3::new(0., body.waist_y, zf),
        ));
        sew_pair(
            d,
            &format!("strap-{side}-front"),
            &id,
            "bib",
            "end-front",
            &format!("strap-root-{side}"),
        );
        let back = format!("back-{side}");
        if d.piece(&back).has("strap-root") {
            // The strap's far end reaches round to the back: sewn as it lies.
            d.sew(
                &format!("strap-{side}-back"),
                vec![(id.clone(), "end-back".into())],
                vec![(back, "strap-root".into())],
                false,
                false,
            );
        }
    }
    d.built.push(format!(
        "bib overalls: a bib {:.0} cm high on the front's waist, straps {:.0} cm long from its \
         corners over the shoulders to the back's waist",
        h * 100.,
        ls * 100.
    ));
    if o.pockets == Pockets::Patch || o.pockets == Pockets::Cargo {
        d.pockets.push(Pocket {
            host: "bib".into(),
            centre: DVec2::new(0., -h / 2.),
            size: DVec2::new(0.13, 0.11) * s,
            name: "Bib pocket".into(),
            outward: 1.,
        });
        d.built.push("a pocket on the bib".into());
    }
    leg_pockets(d, body, o.pockets);
    Ok(())
}
