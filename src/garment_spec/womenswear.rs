//! Womenswear blocks drafted from the avatar's measurements after the women's pattern-cutting
//! books, re-expressed as the other blocks are: the books' constructions are followed in their
//! principles, the geometry is drafted here from the body, and nothing of any book (text,
//! tables, figures) is copied. Provenance per block in `docs/garment-spec.md`.
//!
//! **The basic bodice** (`kind: bodice`, or `bodice: block` on a top or a dress): the
//! close-fitting bodice block. Aldrich's frame (*Metric Pattern Cutting for Women's Wear*,
//! "The Close Fitting Bodice Block"): a rectangle half the bust and the ease wide, the scye
//! depth, the waist and the hip squared across from the centre back, the back shoulder a
//! centimetre longer than the front with a dart to match, a bust dart from the front neck
//! point to the bust point as wide as the figure's bust asks, the armhole round the back
//! width's and the chest's verticals with a stated clearance at each corner, the side seam
//! halfway between them, and the waist taken in at the side seams and in a dart on each
//! piece. Bray's bodice block (*Dress Pattern Designing*, "The Bodice Block") agrees in its
//! proportions and trues the darts' legs equal; Armstrong's basic pattern (*Patternmaking for
//! Fashion Design*) ends the waist dart short of the bust point. Here every length is the
//! avatar's own: the bust, the waist, the neck, the shoulder seam, the back width (the
//! shoulder joints sit inside the deltoids, where the sleeve seams run), the scye depth from
//! the book's size rule checked against the armpit, and the bust dart from the bust's
//! projection over the ribcage.
//!
//! **The one-piece sleeve** (`straps: long_sleeves` or `short_sleeves` on the block): Aldrich's
//! one-piece sleeve block, drafted over the bodice's armhole: the head's height a third of
//! the armhole less 5 mm; the back balance point halfway up it on the back armhole, the
//! front's a quarter of the way up on the front's; the head's chords from the balance points
//! to the crown a centimetre longer than the armhole above them, and down to the underarm
//! corners 3 mm shorter than the armhole below them; the head drawn 1 cm out of the back's
//! upper chord and 2 cm out of the front's, and 0.75 and 1 cm into the lower ones; the
//! underarm seams straight to the wrist, the wrist a centimetre lower at the back and higher
//! at the front, narrowed 4 cm. Set in with the ease the chords carry; placed and sewn as the
//! engine's set-in sleeves are, the fuller half at the back.
//!
//! **The tailored skirt block** (`kind: fitted_skirt`, or `skirt: block` on a skirt):
//! Aldrich's tailored skirt block: the hip and 3 cm of ease, the side seam 1.5 cm forward of
//! the half, the waist a centimetre eased onto a straight band, its reduction from the hip
//! shared between the side seams (curving out half a centimetre to the hip bone, the side
//! waist points raised 1.25 cm) and darts, two on the back at the thirds of its waist, 14
//! and 12.5 cm long, one on the front a third of the way in from the side, 10 cm long, in
//! the book's proportions and no dart wider than 3.5 cm; straight from the hip to the hem.
//! Its silhouette is the book's adaptation: `a_line` closes half of each dart into flare at
//! the hem and adds 2.5 cm at the side, `fit_and_flare` closes them all.
//!
//! **The strapless foundation** (`kind: strapless_foundation`, or `straps: strapless` on the
//! block): the bodice block cut in princess panels and contoured closer than the body above,
//! between and under the busts, as Armstrong's strapless princess foundation and Aldrich's
//! strapless lingerie block have it: the bust's ease cut from ten centimetres to four at the
//! side seams and the top edge a centimetre closer again at each, the waist darts closed
//! into the panel seams with half a centimetre more on each leg under the bust, the bust
//! dart absorbed into the front panel seam as two convex edges that stand out in a dome, the
//! top edge from six centimetres over the bust point at the centre front over the bust to
//! the underarm at the side and sloping down the back to fifteen centimetres over the
//! waist at the centre back, where it is zipped; every panel interfaced, as the corsets'
//! gores are boned.
//!
//! **The princess-line dress** (`kind: princess_dress`, or `bodice: princess` on a dress):
//! the block cut in princess panels from the shoulder to the hem with no waist seam, as
//! Aldrich's princess line, Bray's princess dress on the panel bodice and Armstrong's
//! princess-line dress have it: the front seam from the middle of the shoulder through the
//! bust point, the bust dart opened into it and the two edges drawn convex over the bust;
//! the back seam from the shoulder dart to the waist dart; the waist darts closed into the
//! seams and closing again at the hip; the hem flared 3.5 cm at each edge of the panel
//! seams, 5 at the side seams and 2 at the zipped centre back; the block's neckline, and
//! its sleeve when asked.
//!
//! **The empire-line dress** (`kind: empire_dress`, or `bodice: empire` on a dress): the
//! block's upper part cut off under the bust on Armstrong's empire line (a line squared
//! from the centre front tangent to the bust's circle, dipping 2 cm at the centre front and
//! at the side and 3 at the centre back) and fitted there to the body's under-bust girth
//! with a dart under each bust and each shoulder blade and the side seams taken in, and a
//! skirt hung from that seam flaring to the hem as Aldrich's high-waisted camisole dress
//! does (7 cm at each dart's line, 6 at the side seams, 4 at the centre back), widened to
//! clear the hip; the block's neckline and sleeve, zipped at the centre back.
//!
//! **The evening gown** (`kind: evening_gown`, or `bodice: gown` on a dress): the
//! eveningwear book's full skirt on a bodice, a strapless, panel-line bodice with a lowered,
//! shaped waistline and a fully gathered skirt cut to any length: here the strapless
//! foundation's seven panels run on below the waist to a line 6 cm under it at the centre
//! front, 4.5 at the front panel seams, 3.5 at the sides and 3 behind, let out there to
//! the body's girth and 2 cm of ease; and a skirt in seven matching panels, each top 1.6
//! times the bodice edge it is gathered onto, each seam edge flaring 8 cm to the hem (the
//! book's amount for doubling a princess hem), to the floor; zipped at the centre back
//! through both.
//!
//! **The bias-cut slip dress** (`kind: bias_dress`, or `bodice: slip` on a dress):
//! Armstrong's slip dress with a slinky skirt (*Patternmaking for Fashion Design*,
//! "Patternmaking for bias-cut dresses"): a bra-top whose darts all close under the bust,
//! with spaghetti straps, over a skirt cut on the true bias and hung from the under-bust
//! seam, drafted to the hip and flaring below it by her rule (the darts' intake and an inch,
//! quartered at the hip and doubled at the hem). Here the bra-top is the block's frame over
//! the bust with its side region turned about the bust point so the bust dart closes under
//! the bust, the under-bust fitted to the body's girth as the empire line is, and the skirt
//! panels carry a 45° grain, the engine's orthotropic cloth stretching on the bias as the
//! book has it stretch overnight; nothing is trimmed for the stretch.
//!
//! **The tailored jacket** (`kind: tailored_jacket`, or `bodice: block` on a jacket) lives
//! in `outerwear.rs` (`womens_cut`, `shape_waist`): the suit jacket's machinery on Aldrich's
//! tailored jacket block, the shoulder at the measured point with no extension or pad, the
//! side seams shaped at the waist, a slim lapel, hip length.
use super::fitting::{self, Applies, Fitted};
use super::{
    BACK_Z, Block, Body, Draft, FRONT_Z, GarmentSpec, LAYER_GAP, Neckline, Piece,
    SLEEVE_CLOTH_STEP, Seg, Sew, Silhouette, Straps, UNDERARM_ABOVE_WAIST, WRIST_GAP, bodice_z,
    chain, curved, outerwear, seg, symmetric,
};
use crate::garment::presets;
use glam::{DVec2, DVec3};

/// Ease round the bust, metres (Aldrich's close fitting block: 5 cm on the half block).
const BUST_EASE: f64 = 0.10;
/// Ease round the waist, metres (half waist and 3 cm).
const WAIST_EASE: f64 = 0.06;
/// How the waist's reduction is shared: back dart, each side seam, front dart (Aldrich's
/// classic shaping 3.5, 1.5 and 2.5, 4.5, the side seams equalised so both pieces' side
/// seams are exactly as long).
const WAIST_SHARES: [f64; 3] = [3.5 / 12., 2. / 12., 4.5 / 12.];
/// The back neck rises this much from the nape to the side neck point, metres.
const BACK_NECK_RISE: f64 = 0.015;
/// The back shoulder dart: its width along the shoulder and its length, metres.
const BACK_SHOULDER_DART: (f64, f64) = (0.01, 0.05);
/// The armhole clears the corner of its vertical and the scye line by this much, back and
/// front, metres (Aldrich's sizes 8 to 14).
const ARMHOLE_CLEARANCE: [f64; 2] = [0.025, 0.02];
/// The bust point sits this far under the scye line on the front dart's axis, metres.
const BUST_POINT_DROP: f64 = 0.025;
/// A waist dart ends this far from the bust point (Armstrong, Aldrich's working pattern).
const DART_SHORT_OF_BUST: f64 = 0.02;
/// The bust dart, turned to the underarm, leaves the side seam this far under the scye line
/// (Bray's underarm dart; Aldrich's toile moves the block's dart there), metres.
const SIDE_DART_DOWN: f64 = 0.06;

/// The measurements the block is drafted from, metres.
struct Measures {
    bust: f64,
    waist: f64,
    /// The shoulder seam's length, the neck point to the shoulder tip.
    shoulder: f64,
    back_width: f64,
    chest: f64,
    /// The bust dart's width along the front's top line.
    dart: f64,
    /// The nape to the scye line.
    scye_depth: f64,
    /// The nape to the waist, along the back.
    nape_to_waist: f64,
    /// The front neck point to the waist over the bust, along the front.
    front_to_waist: f64,
}

/// The length of the body's surface from `top` down to `bottom` (metres above the floor's
/// origin) along its front (the farthest-forward reach at each height: over the bust) or
/// its back (the farthest-back: over the shoulder blades), from the body's profile, which is
/// taken every 5 cm with the arms left out; None without enough of the profile. The avatar's
/// vertices alone are too sparse down the back for a finer line.
fn surface_length(body: &Body, top: f64, bottom: f64, front: bool) -> Option<f64> {
    let points: Vec<DVec2> = body
        .profile
        .iter()
        .map(|[y, f, k]| DVec2::new(*y + 0.025, if front { *f } else { *k }))
        .filter(|p| p.x >= bottom - 0.03 && p.x <= top + 0.03 && p.y.is_finite())
        .collect();
    (points.len() >= 3).then(|| {
        points.windows(2).map(|w| w[0].distance(w[1])).sum::<f64>()
            + (points[0].x - bottom).abs()
            + (points[points.len() - 1].x - top).abs()
    })
}

/// What the nape to the waist is at the least, before the surface is measured: the drop.
fn nape_to_waist_guess(body: &Body, b: &Block) -> f64 {
    body.shoulder_y - BACK_NECK_RISE - body.waist_y + b.shoulder_length
}

/// The figure's measurements for the block. The scye depth follows the book's rule by size
/// (21 cm at a 88 cm bust, half a centimetre a size, scaled by height) and is kept at least a
/// centimetre under the armpit and above the waist.
fn measures(body: &Body, b: &Block) -> Result<Measures, String> {
    let s = body.scale();
    let bust = body.bust;
    let by_rule = 0.21 * (body.height / 1.65).clamp(0.7, 1.3) + 0.125 * (bust - 0.88);
    let armpit = body.shoulder_y - body.underarm_y - BACK_NECK_RISE;
    let deepest = nape_to_waist_guess(body, b) - UNDERARM_ABOVE_WAIST - 0.005;
    let scye_depth = by_rule.max(armpit + 0.01);
    if scye_depth > deepest {
        return Err("This avatar's waist is too close to its armpits for a bodice block".into());
    }
    let back_width = (body.shoulders - 0.02 * s).max(0.3 * bust);
    // The lengths to the waist are taken along the body, as a tape takes them: down the
    // centre back from the nape, and down the front over the bust from the neck point.
    // Drafted to the vertical drop alone, the block's waist rested 8 cm above the body's.
    let nape_y = body.shoulder_y - BACK_NECK_RISE;
    // Hung from the shoulders, a bodice sits above the shoulder line and loses length going
    // round the body (the engine's `shoulder_length`, 6 cm, measured): drafted to the back's
    // length alone the block's waist rode 7 cm up the body.
    let hang = nape_y - body.waist_y + b.shoulder_length;
    let nape_to_waist =
        surface_length(body, nape_y, body.waist_y, false).map_or(hang, |l| l.max(hang));
    let front_to_waist = surface_length(body, body.shoulder_y, body.waist_y, true)
        .map_or(nape_to_waist, |l| l.max(nape_to_waist));
    Ok(Measures {
        bust,
        waist: body.waist,
        shoulder: (b.shoulder - b.neck).max(0.08 * s),
        back_width,
        chest: back_width - 0.02 * s,
        dart: (0.01 + 1.2 * body.bust_projection).clamp(0.02, 0.10),
        scye_depth,
        nape_to_waist,
        front_to_waist,
    })
}

/// A cubic from `tip` (the shoulder tip) to `under` (the top of the side seam, on the scye
/// line) that runs down beside the vertical at `x_pitch`, rounds the corner where that
/// vertical meets the scye line keeping `clearance` from it, and arrives along the line.
fn armhole(tip: DVec2, under: DVec2, x_pitch: f64, clearance: f64, name: &str) -> Seg {
    let c1 = DVec2::new(
        x_pitch + 0.2 * (tip.x - x_pitch),
        tip.y + 0.5 * (under.y - tip.y),
    );
    let corner = DVec2::new(x_pitch, under.y);
    let clears = |c2: DVec2| {
        (0..=64)
            .map(|i| f64::from(i) / 64.)
            .map(|t| {
                let u = 1. - t;
                u * u * u * tip + 3. * u * u * t * c1 + 3. * u * t * t * c2 + t * t * t * under
            })
            .all(|p| p.distance(corner) >= clearance)
    };
    let reach = (under.x - x_pitch).max(0.);
    let mut c2 = DVec2::new(x_pitch, under.y);
    for i in 0..=30 {
        let candidate = DVec2::new(x_pitch + reach * f64::from(i) / 30., under.y);
        c2 = candidate;
        if clears(candidate) {
            break;
        }
    }
    curved(tip, name, c1, c2)
}

/// The block's frame: the measurements and the lines every piece cut from the block shares
/// (metres, in the pieces' frame: x from the centre, y down from the shoulder line).
struct Frame {
    m: Measures,
    /// The waist line.
    y_w: f64,
    /// The scye line.
    y_s: f64,
    /// Half the bust and its ease: the back's and the front's widths together.
    half: f64,
    w_back: f64,
    w_front: f64,
    /// The back width's and the chest's verticals.
    x_back_scye: f64,
    x_front_scye: f64,
    /// The waist darts' axes: the back's and the front's (the bust point's line).
    x_back_dart: f64,
    x_front_dart: f64,
    bust_point: DVec2,
    back_apex_y: f64,
    /// The waist's reduction, shared: the back dart, each side seam, the front dart.
    back_dart: f64,
    side_in: f64,
    front_dart: f64,
    hip_half: f64,
    /// The back neck's width on the shoulder line: the front's is 5 mm less and the front
    /// neck as deep as this.
    neck_width: f64,
    /// The figure's alterations, resolved for this garment (`fitting`).
    fit: Fitted,
}

/// The neck's girth at its base, metres: the horizontal section of the neck 2 cm under the
/// shoulder line (the mannequin's neck meets its shoulders there: 37 cm, against 34 at the
/// line and 33 a centimetre over it, and 43 a centimetre lower, where the section takes in
/// the tops of the shoulders; above the line the sections reach the jaw, so the engine's
/// `neck_girth`, 3 cm above it, reads 47). Sampled a centimetre down when the first section
/// is missing; between 30 and 45 cm on a 1.75 m body.
pub(super) fn neck_base(body: &Body) -> f64 {
    let s = body.scale();
    let at = |y: f64| {
        crate::avatar_landmarks::sections(&body.surface, DVec3::new(0., y, 0.), DVec3::Y)
            .into_iter()
            .filter(|c| c.centre.x.abs() < 0.05 && c.length < 0.6)
            .map(|c| c.length)
            .fold(0., f64::max)
    };
    let girth = [0.02, 0.01]
        .into_iter()
        .map(|d| at(body.shoulder_y - d * s))
        .find(|g| *g > 0.2)
        .unwrap_or(0.37 * s);
    girth.clamp(0.30 * s, 0.45 * s)
}

/// The length of a cubic (or straight) segment to `end`.
fn seg_len(a: &Seg, end: DVec2) -> f64 {
    let n = 64;
    (0..n)
        .map(|i| {
            let (t0, t1) = (f64::from(i) / n as f64, f64::from(i + 1) / n as f64);
            cubic(a, end, t0).distance(cubic(a, end, t1))
        })
        .sum()
}

/// The block's neckline round, back and front, for a back neck `nw` wide (the front's 5 mm
/// narrower and as deep as the back is wide), metres.
fn neckline_round(nw: f64) -> f64 {
    let back = curved(
        DVec2::new(0., BACK_NECK_RISE),
        "neck",
        DVec2::new(0.5 * nw, BACK_NECK_RISE),
        DVec2::new(0.85 * nw, 0.4 * BACK_NECK_RISE),
    );
    let front = curved(
        DVec2::new(0., nw),
        "neck",
        DVec2::new(0.55 * (nw - 0.005), nw),
        DVec2::new(nw - 0.005, 0.45 * nw),
    );
    2. * (seg_len(&back, DVec2::new(nw, 0.)) + seg_len(&front, DVec2::new(nw - 0.005, 0.)))
}

fn frame(body: &Body, b: &Block, fit: Fitted) -> Result<Frame, String> {
    let m = measures(body, b)?;
    let y_w = BACK_NECK_RISE + m.nape_to_waist;
    let y_s = BACK_NECK_RISE + m.scye_depth + 0.005;
    let half = m.bust / 2. + BUST_EASE / 2.;
    let x_back_scye = m.back_width / 2. + 0.005;
    let x_front_scye = m.chest / 2. + m.dart / 2.;
    let between = half - x_back_scye - x_front_scye;
    if between < 0.02 {
        return Err(
            "This avatar's shoulders are too broad for its bust to draft a bodice block".into(),
        );
    }
    let w_back = x_back_scye + between / 2.;
    let w_front = half - w_back;
    let reduction = (half - (m.waist / 2. + WAIST_EASE / 2.)).max(0.);
    let [back_dart, side_in, front_dart] = WAIST_SHARES.map(|k| k * reduction);
    let x_front_dart = x_front_scye / 2.;
    // The neck: the book's fifth of the neck size less 2 mm is the engine's neck point on the
    // shoulder line. The neckline it draws (38 cm round on the mannequin) measures more than
    // the neck's base (37, `neck_base`); widened to the base and a centimetre it moved the
    // shoulder seams out past the arms' roots, and the arms came out through the shoulder
    // seams of the sleeveless bodice while the princess dress's back neck splayed at its zip.
    let neck_width = b.neck;
    Ok(Frame {
        y_w,
        y_s,
        half,
        w_back,
        w_front,
        x_back_scye,
        x_front_scye,
        x_back_dart: x_back_scye / 2.,
        x_front_dart,
        bust_point: DVec2::new(x_front_dart, y_s + BUST_POINT_DROP - fit.bust_height),
        back_apex_y: y_s + 0.35 * (y_w - y_s),
        back_dart,
        side_in,
        front_dart,
        hip_half: (body.hip + 0.05) / 4.,
        neck_width,
        fit,
        m,
    })
}

/// The block's pieces above the waist: the back's right half from the neck round to the top
/// of its side seam, bent where the front's bust dart leaves it, and the front's from the
/// neck round the armhole and down its side to the dart, with the dart's legs.
struct Tops {
    back: Vec<Seg>,
    front: Vec<Seg>,
    back_scye: (Seg, DVec2),
    front_scye: (Seg, DVec2),
    /// Where the back's side seam bends and goes on down.
    back_bend: DVec2,
    /// Where the front's side seam goes on down from the bust dart.
    side_dart: DVec2,
}

fn tops(f: &Frame, body: &Body) -> Tops {
    let Frame {
        y_s,
        w_back,
        w_front,
        x_front_scye,
        x_back_scye,
        bust_point,
        ..
    } = *f;
    let m = &f.m;
    // The neck: the frame's width, the front's 5 mm narrower and as deep as the back is wide.
    let nw_back = f.neck_width;
    let nw_front = f.neck_width - 0.005;
    let neck_depth = f.neck_width;
    // The back.
    let y10 = BACK_NECK_RISE + m.scye_depth / 5. - 0.007;
    let back_shoulder = m.shoulder + BACK_SHOULDER_DART.0;
    let p9 = DVec2::new(nw_back, 0.);
    let p11 = DVec2::new(
        nw_back + (back_shoulder * back_shoulder - y10 * y10).max(0.).sqrt(),
        y10,
    );
    let along = (p11 - p9).normalize();
    let down = DVec2::new(-along.y, along.x);
    let p12 = (p9 + p11) / 2.;
    let dart_a = p12 - along * (BACK_SHOULDER_DART.0 / 2.);
    let dart_b = p12 + along * (BACK_SHOULDER_DART.0 / 2.);
    let p13 = p12 + down * BACK_SHOULDER_DART.1;
    let mut back = vec![
        curved(
            DVec2::new(0., BACK_NECK_RISE),
            "neck-right",
            DVec2::new(0.5 * nw_back, BACK_NECK_RISE),
            DVec2::new(0.85 * nw_back, 0.4 * BACK_NECK_RISE),
        ),
        Seg {
            at: p9,
            name: "shoulder-right".into(),
            bend: None,
        },
        Seg {
            at: dart_a,
            name: "shoulder-dart-right-a".into(),
            bend: None,
        },
        Seg {
            at: p13,
            name: "shoulder-dart-right-b".into(),
            bend: None,
        },
        Seg {
            at: dart_b,
            name: "shoulder-right-2".into(),
            bend: None,
        },
        armhole(
            p11,
            DVec2::new(w_back, y_s),
            x_back_scye,
            ARMHOLE_CLEARANCE[0],
            "armhole-right",
        ),
    ];
    // The back's side seam is bent where the front's bust dart leaves it, so the two are
    // exactly as long.
    back.push(Seg {
        at: DVec2::new(w_back, y_s),
        name: "side-right".into(),
        bend: None,
    });
    alter_back(&mut back, f, p9.x, x_back_scye, body);
    let back_scye = scye_of(&back);
    // The front: its top line as much above the back's as the front is longer to the waist
    // over the bust (Aldrich's "front shoulder to waist" setting the centre front's top).
    let y_top = -(m.front_to_waist - m.nape_to_waist).clamp(0., 0.06);
    // The front shoulder must still reach its tip, 1.5 cm under the back's level.
    let y_top = y_top.max(y10 + 0.015 - 0.9 * m.shoulder);
    let p20 = DVec2::new(nw_front, y_top);
    let dart_point = bust_point - DVec2::new(0., DART_SHORT_OF_BUST);
    let leg = p20.distance(dart_point);
    let p27 = DVec2::new(
        dart_point.x
            + (leg * leg - (dart_point.y - y_top) * (dart_point.y - y_top))
                .max(0.)
                .sqrt(),
        y_top,
    );
    let y30 = y10 + 0.015;
    let p30 = DVec2::new(
        p27.x
            + (m.shoulder * m.shoulder - (y30 - y_top) * (y30 - y_top))
                .max(0.)
                .sqrt(),
        y30,
    );
    // The block's bust dart runs from the neck point to the bust point (Aldrich); drafted so
    // and draped, its 24 cm mouth at the neck crumpled the neckline, so it is turned to the
    // underarm about its point, as Aldrich's toile and Bray's underarm dart have it: the
    // shoulder, the armhole and the side seam above the dart turn about the point until the
    // dart's far leg lies on its near one, and the wedge opens at the side seam instead.
    let turn = {
        let (a, c) = (p20 - dart_point, p27 - dart_point);
        glam::DMat2::from_angle(a.y.atan2(a.x) - c.y.atan2(c.x))
    };
    let turned = |p: DVec2| dart_point + turn * (p - dart_point);
    let side_top = DVec2::new(w_front, y_s);
    let side_dart = DVec2::new(w_front, y_s + SIDE_DART_DOWN * body.scale());
    // The shoulder, the armhole and the side's top, altered for the figure before the dart
    // is turned.
    let mut pre = vec![
        Seg {
            at: p20,
            name: "shoulder-right".into(),
            bend: None,
        },
        armhole(
            p30,
            side_top,
            x_front_scye,
            ARMHOLE_CLEARANCE[1],
            "armhole-right",
        ),
        seg(side_top.x, side_top.y, "side-right"),
        seg(side_dart.x, side_dart.y, "bust-dart-right-a"),
    ];
    alter_front(&mut pre, f, p20.x, p30, side_top);
    // A fuller bust (`fitting`, Vogue's large-cup slash down the front through the bust
    // point): the side moved out by half the amount from the armhole down, the armhole's
    // lower half going with it, so the sleeve is drafted to the armhole as altered.
    fitting::spread_from(
        &mut pre,
        2,
        DVec2::new(f.fit.bust_fullness / 2., 0.),
        |_| true,
    );
    let side_dart = pre[3].at;
    let (front_armhole, side_top) = (pre[1].clone(), pre[2].at);
    let front_scye = (front_armhole.clone(), side_top);
    let front_armhole = Seg {
        at: turned(front_armhole.at),
        name: front_armhole.name,
        bend: front_armhole.bend.map(|[c1, c2]| [turned(c1), turned(c2)]),
    };
    let front = vec![
        curved(
            DVec2::new(0., y_top + neck_depth),
            "neck-right",
            DVec2::new(0.55 * nw_front, y_top + neck_depth),
            DVec2::new(nw_front, y_top + 0.45 * neck_depth),
        ),
        Seg {
            at: p20,
            name: "shoulder-right".into(),
            bend: None,
        },
        front_armhole,
        Seg {
            at: turned(side_top),
            name: "side-right".into(),
            bend: None,
        },
        Seg {
            at: turned(side_dart),
            name: "bust-dart-right-a".into(),
            bend: None,
        },
        Seg {
            at: dart_point,
            name: "bust-dart-right-b".into(),
            bend: None,
        },
    ];
    // The shoulders as sewn: the back's trued to the front's through its dart.
    let front_len = p20.distance(front[2].at);
    true_shoulder(&mut back, front_len);
    Tops {
        back_bend: DVec2::new(w_back, y_s + SIDE_DART_DOWN * body.scale()),
        back,
        front,
        back_scye,
        front_scye,
        side_dart,
    }
}

/// The armhole segment and where it ends (the top of the side seam).
fn scye_of(outline: &[Seg]) -> (Seg, DVec2) {
    let i = outline
        .iter()
        .position(|sg| sg.name == "armhole-right")
        .expect("the block has an armhole");
    (outline[i].clone(), outline[(i + 1) % outline.len()].at)
}

fn at_named(outline: &[Seg], name: &str) -> DVec2 {
    outline
        .iter()
        .find(|sg| sg.name == name)
        .map_or(DVec2::ZERO, |sg| sg.at)
}

/// The back's shoulder as sewn: the shoulder line less its dart.
fn sewn_shoulder(back: &[Seg]) -> f64 {
    at_named(back, "shoulder-right").distance(at_named(back, "shoulder-dart-right-a"))
        + at_named(back, "shoulder-right-2").distance(at_named(back, "armhole-right"))
}

/// The back altered for the figure (`fitting`): the shoulder tip raised or lowered with the
/// armhole and underarm, the seam moved back for forward shoulders, the underarm lowered
/// for a widened sleeve, and the high back line opened for a rounded back (Aldrich's dowager
/// hump); the shoulder is trued to the front's after (`true_shoulder`).
fn alter_back(back: &mut [Seg], f: &Frame, neck_x: f64, x_scye: f64, body: &Body) {
    let fit = &f.fit;
    let (tip, under) = (
        at_named(back, "armhole-right"),
        at_named(back, "side-right"),
    );
    fitting::shoulder(back, neck_x, tip, under.y, -fit.shoulder_slope, true);
    let (tip, under) = (
        at_named(back, "armhole-right"),
        at_named(back, "side-right"),
    );
    fitting::shoulder(back, neck_x, tip, under.y, -fit.forward_shoulders, false);
    fitting::lower_underarm(back, under, fitting::UNDERARM_PER_SLEEVE * fit.upper_arm);
    if fit.round_back.abs() > 1e-9 {
        fitting::open_centre(
            back,
            fitting::HIGH_BACK * body.scale(),
            true,
            x_scye,
            fit.round_back,
        );
    }
}

/// Trues the back's shoulder to the front's as sewn, `front_len`: the shoulder dart takes
/// the difference, half at each leg (Aldrich's dowager hump widens it; Vogue reshapes the
/// dart after any shoulder change).
fn true_shoulder(back: &mut [Seg], front_len: f64) {
    let extra = sewn_shoulder(back) - front_len;
    let (p9, p11) = (
        at_named(back, "shoulder-right"),
        at_named(back, "armhole-right"),
    );
    if extra.abs() > 1e-9 {
        for (name, toward) in [("shoulder-dart-right-a", p9), ("shoulder-right-2", p11)] {
            if let Some(sg) = back.iter_mut().find(|sg| sg.name == name) {
                let dir = (toward - sg.at).normalize_or_zero();
                sg.at += dir * (extra / 2.);
            }
        }
    }
    // The dart's point back on its mouth's perpendicular bisector, at the dart's length, so
    // its legs stay equal whatever moved its mouth.
    let (a, b) = (
        at_named(back, "shoulder-dart-right-a"),
        at_named(back, "shoulder-right-2"),
    );
    let along = (b - a).normalize_or(DVec2::X);
    let down = DVec2::new(-along.y, along.x);
    if let Some(apex) = back
        .iter_mut()
        .find(|sg| sg.name == "shoulder-dart-right-b")
    {
        apex.at = (a + b) / 2. + down * BACK_SHOULDER_DART.1;
    }
}

/// The front's shoulder, armhole and side top altered for the figure, as the back's: the
/// seam brought forward lowers the front's shoulder line.
fn alter_front(pre: &mut [Seg], f: &Frame, neck_x: f64, tip: DVec2, under: DVec2) {
    let fit = &f.fit;
    fitting::shoulder(pre, neck_x, tip, under.y, -fit.shoulder_slope, true);
    let (tip, under) = (pre[1].at, pre[2].at);
    fitting::shoulder(pre, neck_x, tip, under.y, fit.forward_shoulders, false);
    fitting::lower_underarm(pre, under, fitting::UNDERARM_PER_SLEEVE * fit.upper_arm);
}

/// The close-fitting bodice block's front and back, sewn at the shoulders, the sides and
/// their darts, in place of the engine's top block (`bodice_pieces`).
pub(super) fn bodice(
    d: &mut Draft,
    spec: &GarmentSpec,
    body: &Body,
    b: &Block,
    hem_y: Option<f64>,
    vertices: Option<&[DVec3]>,
) -> Result<(), String> {
    if spec.straps == Straps::Strapless {
        return strapless(d, spec, body, b);
    }
    if !matches!(
        spec.straps,
        Straps::Sleeveless | Straps::LongSleeves | Straps::ShortSleeves
    ) {
        return Err("The bodice block is sleeveless, sleeved or strapless (straps: sleeveless, short_sleeves, long_sleeves or strapless)".into());
    }
    if spec.neckline != Neckline::Round || spec.neckline_depth_cm.is_some() {
        return Err("The bodice block keeps its own neckline: leave neckline out".into());
    }
    let sleeved = matches!(spec.straps, Straps::LongSleeves | Straps::ShortSleeves);
    let fit = fitting::resolve(spec, body)?.sleeved(sleeved);
    fit.note(
        d,
        Applies {
            shoulders: true,
            back: true,
            bust: true,
            sleeve: sleeved,
            fullness: true,
            ..Applies::default()
        },
    );
    let f = frame(body, b, fit)?;
    let Frame {
        y_w,
        y_s,
        half,
        w_back,
        w_front,
        x_back_dart,
        x_front_dart,
        bust_point,
        back_apex_y,
        back_dart,
        side_in,
        front_dart,
        hip_half,
        ..
    } = f;
    let m = &f.m;
    // The hem: the waist, or a top's hem below it (no waist darts then, the sides shaped).
    let to_waist = hem_y.is_none_or(|h| h <= y_w + 0.03);
    let hem = if to_waist { y_w } else { hem_y.unwrap_or(y_w) };
    let Tops {
        mut back,
        mut front,
        back_scye,
        front_scye,
        back_bend,
        side_dart,
    } = tops(&f, body);
    lower_from(
        &mut back,
        back_bend,
        "side-right-2",
        w_back,
        y_w,
        side_in,
        hip_half + (w_back - half / 2.),
        hem,
        to_waist.then_some((x_back_dart, back_apex_y, back_dart)),
    );
    lower_from(
        &mut front,
        side_dart,
        "side-right-2",
        w_front,
        y_w,
        side_in,
        hip_half + (w_front - half / 2.),
        hem,
        to_waist.then_some((x_front_dart, bust_point.y + DART_SHORT_OF_BUST, front_dart)),
    );
    // A fuller bust, the rest of the slash (Vogue, Aldrich 18, Zieman's deeper dart): below
    // the bust dart the front drops by half the amount, the dart deepened by it and the
    // centre front lengthened with it (the back is not touched: the front's hem hangs that
    // much lower at the side), and the part beyond the bust point keeps the width the side
    // took above; both darts, deepened, are redrawn to their length on their bisectors (Vogue
    // re-draws them deeper and changes their length).
    let front_hem = hem + fit.bust_fullness / 2.;
    if fit.bust_fullness.abs() > 1e-9 {
        let after = front
            .iter()
            .position(|s| s.name == "bust-dart-right-b")
            .map_or(front.len(), |i| i + 1);
        let waist_darts = fitting::darts(&front);
        let half = fit.bust_fullness / 2.;
        fitting::spread_from(&mut front, after, DVec2::new(0., half), |_| true);
        // The side below the dart already took the width with the dart's legs above.
        fitting::spread_from(&mut front, after + 1, DVec2::new(half, 0.), |p| {
            p.x > bust_point.x + 1e-6
        });
        fitting::true_darts(&mut front, &waist_darts);
    }
    let back_darted = back.iter().any(|s| s.name == "dart-right-a");
    let front_darted = front.iter().any(|s| s.name == "dart-right-a");
    let (front_z, back_z) = bodice_z(body, spec);
    let origin = |z: f64| glam::DVec3::new(0., body.shoulder_y, z);
    let centre_end = DVec2::new(0., hem);
    d.pieces.push(Piece::new(
        "bodice-front",
        "bodice front",
        symmetric(front, DVec2::new(0., front_hem)),
        origin(front_z),
    ));
    d.pieces.push(Piece::new(
        "bodice-back",
        "bodice back",
        symmetric(back, centre_end),
        origin(back_z),
    ));
    let r = |p: &str, e: &str| (p.to_owned(), e.to_owned());
    // Shoulders: the front's seam against the back's, in two lengths round its dart.
    d.sew(
        "shoulder-right",
        vec![r("bodice-front", "shoulder-right")],
        vec![
            r("bodice-back", "shoulder-right"),
            r("bodice-back", "shoulder-right-2"),
        ],
        false,
        false,
    );
    d.sew(
        "shoulder-left",
        vec![r("bodice-front", "shoulder-left")],
        vec![
            r("bodice-back", "shoulder-left-2"),
            r("bodice-back", "shoulder-left"),
        ],
        false,
        false,
    );
    // Sides: each in two lengths, the front's round its bust dart and the back's bent to
    // match.
    for edge in ["side-right", "side-left"] {
        let second = format!("{edge}-2");
        let chain = |piece: &str| {
            if edge == "side-right" {
                vec![r(piece, edge), r(piece, &second)]
            } else {
                vec![r(piece, &second), r(piece, edge)]
            }
        };
        d.sew(
            edge,
            chain("bodice-front"),
            chain("bodice-back"),
            false,
            false,
        );
        if !to_waist {
            let more = edge.replace("side", "hip");
            d.sew_same(&more, "bodice-front", "bodice-back", &more, false);
        }
    }
    // Darts: each leg against its other, run the other way.
    let mut dart = |id: &str, piece: &str, a: &str, b: &str| {
        d.sews.push(Sew {
            id: id.into(),
            a: vec![r(piece, a)],
            b: vec![r(piece, b)],
            reverse_b: true,
            ease: false,
        });
    };
    dart(
        "shoulder-dart-right",
        "bodice-back",
        "shoulder-dart-right-a",
        "shoulder-dart-right-b",
    );
    dart(
        "shoulder-dart-left",
        "bodice-back",
        "shoulder-dart-left-b",
        "shoulder-dart-left-a",
    );
    dart(
        "bust-dart-right",
        "bodice-front",
        "bust-dart-right-a",
        "bust-dart-right-b",
    );
    dart(
        "bust-dart-left",
        "bodice-front",
        "bust-dart-left-b",
        "bust-dart-left-a",
    );
    for (piece, darted) in [("bodice-front", front_darted), ("bodice-back", back_darted)] {
        if !darted {
            continue;
        }
        let side = &piece["bodice-".len()..];
        dart(
            &format!("dart-{side}-right"),
            piece,
            "dart-right-a",
            "dart-right-b",
        );
        dart(
            &format!("dart-{side}-left"),
            piece,
            "dart-left-b",
            "dart-left-a",
        );
    }
    d.built.push("round neckline".into());
    if spec.straps == Straps::Sleeveless {
        d.built.push("sleeveless".into());
    } else {
        let hosts = |side: &str, front: bool| {
            (
                if front { "bodice-front" } else { "bodice-back" }.to_owned(),
                format!("armhole-{side}"),
            )
        };
        sleeves(
            d,
            spec,
            body,
            vertices,
            &front_scye,
            &back_scye,
            y_s,
            &hosts,
            f.fit.upper_arm,
        )?;
    }
    d.built.push(format!(
        "close-fitting bodice block: a bust dart {:.0} mm wide, turned to the underarm, a \
         back shoulder dart, waist darts {:.0} and {:.0} mm",
        m.dart * 1000.,
        front_dart * 1000.,
        back_dart * 1000.
    ));
    d.notes.push(format!(
        "Bodice block: bust {:.0} cm and {:.0} of ease, waist {:.0} and {:.0}, back width \
         {:.1}, chest {:.1}, shoulder {:.1}, neck base {:.1} (the neckline {:.1} round), scye \
         depth {:.1}, bust dart {:.1}, nape to waist {:.1}, front to waist {:.1}",
        m.bust * 100.,
        BUST_EASE * 100.,
        m.waist * 100.,
        WAIST_EASE * 100.,
        m.back_width * 100.,
        m.chest * 100.,
        m.shoulder * 100.,
        neck_base(body) * 100.,
        neckline_round(f.neck_width) * 100.,
        m.scye_depth * 100.,
        m.dart * 100.,
        m.nape_to_waist * 100.,
        m.front_to_waist * 100.
    ));
    Ok(())
}

/// From `from` on the side seam, as the segment `name`, down to the waist at `w` taken in
/// `side_in`, then (to the waist) across it with a dart on `axis` to `apex_y`, `width` wide,
/// or (below it) out to the hip's `hip_half` and down to `hem`, then to the centre.
#[allow(clippy::too_many_arguments)]
fn lower_from(
    right: &mut Vec<Seg>,
    from: DVec2,
    name: &str,
    w: f64,
    y_w: f64,
    side_in: f64,
    hip_half: f64,
    hem: f64,
    dart: Option<(f64, f64, f64)>,
) {
    let waist = DVec2::new(w - side_in, y_w);
    right.push(Seg {
        at: from,
        name: name.into(),
        bend: None,
    });
    match dart {
        Some((axis, apex_y, width)) if width > 0.004 => {
            right.push(Seg {
                at: waist,
                name: "waist-right".into(),
                bend: None,
            });
            right.push(seg(axis + width / 2., y_w, "dart-right-a"));
            right.push(seg(axis, apex_y, "dart-right-b"));
            right.push(seg(axis - width / 2., y_w, "waist-centre-right"));
        }
        Some(_) => {
            right.push(Seg {
                at: waist,
                name: "waist-right".into(),
                bend: None,
            });
        }
        None => {
            right.push(Seg {
                at: waist,
                name: "hip-right".into(),
                bend: None,
            });
            right.push(seg(hip_half.max(waist.x), hem, "hem-right"));
        }
    }
}

/// The head's chords are drawn this far out of (positive) or into their line, metres, back
/// lower, back upper, front upper, front lower (Aldrich's 0.75 in, 1 out, 2 out, 1 in).
const HEAD_BOWS: [f64; 4] = [-0.0075, 0.01, 0.02, -0.01];
/// The wrist is narrowed this much in all, metres, half at each underarm seam.
const WRIST_NARROWING: f64 = 0.04;

/// A point `t` along a cubic segment from `a` (with its bend) to `b`.
fn cubic(a: &Seg, b: DVec2, t: f64) -> DVec2 {
    match a.bend {
        Some([c1, c2]) => {
            let u = 1. - t;
            u * u * u * a.at + 3. * u * u * t * c1 + 3. * u * t * t * c2 + t * t * t * b
        }
        None => a.at.lerp(b, t),
    }
}

/// The length of the armhole `arm` (ending at `end`) from its start down to the height `y`
/// (metres, in the piece's frame), and from there to its end.
fn armhole_lengths(arm: &Seg, end: DVec2, y: f64) -> (f64, f64) {
    let n = 200;
    let pts: Vec<DVec2> = (0..=n)
        .map(|i| cubic(arm, end, f64::from(i) / n as f64))
        .collect();
    let (mut above, mut below, mut reached) = (0., 0., false);
    for w in pts.windows(2) {
        let d = w[0].distance(w[1]);
        if !reached && w[1].y >= y {
            reached = true;
        }
        if reached {
            below += d;
        } else {
            above += d;
        }
    }
    (above, below)
}

/// A straight chord from `from` to `to` bowed `bow` out of its line (outward is up, away
/// from the sleeve), as a cubic whose middle sits that far off the chord.
fn bowed(from: DVec2, to: DVec2, bow: f64, name: &str) -> Seg {
    let d = to - from;
    let out = DVec2::new(d.y, -d.x).normalize_or_zero() * if d.x < 0. { -1. } else { 1. };
    let shift = out * (bow / 0.75);
    curved(
        from,
        name,
        from + d / 3. + shift,
        from + d * 2. / 3. + shift,
    )
}

/// The outline run the other way round, each edge keeping its name.
fn reversed(outline: &[Seg], width: f64) -> Vec<Seg> {
    let n = outline.len();
    let m = |p: DVec2| DVec2::new(width - p.x, p.y);
    (0..n)
        .map(|i| {
            // Edge i runs from outline[i] to outline[i + 1]; mirrored it runs the other way.
            let next = outline[(i + 1) % n].at;
            Seg {
                at: m(next),
                name: outline[i].name.clone(),
                bend: outline[i].bend.map(|[c1, c2]| [m(c2), m(c1)]),
            }
        })
        .rev()
        .collect()
}

/// Aldrich's one-piece sleeve on the block's armholes (`front` and `back`: each armhole's
/// segment with its end at the underarm, in its piece's frame, the scye line at `y_s`),
/// both sleeves placed round the arms and sewn in, the fuller half of the head at the back.
#[allow(clippy::too_many_arguments)]
fn sleeves(
    d: &mut Draft,
    spec: &GarmentSpec,
    body: &Body,
    vertices: Option<&[DVec3]>,
    front: &(Seg, DVec2),
    back: &(Seg, DVec2),
    y_s: f64,
    hosts: &dyn Fn(&str, bool) -> (String, String),
    open: f64,
) -> Result<(), String> {
    let long = spec.straps == Straps::LongSleeves;
    let (front_len, back_len) = (
        armhole_lengths(&front.0, front.1, y_s).0 + armhole_lengths(&front.0, front.1, y_s).1,
        armhole_lengths(&back.0, back.1, y_s).0 + armhole_lengths(&back.0, back.1, y_s).1,
    );
    let armscye = front_len + back_len;
    let h = (armscye / 3. - 0.005).max(0.08);
    // The balance points: the back's halfway up the head on the back armhole, the front's a
    // quarter of the way up on the front's.
    let (back_upper, back_lower) = armhole_lengths(&back.0, back.1, y_s - h / 2.);
    let (front_upper, front_lower) = armhole_lengths(&front.0, front.1, y_s - h / 4.);
    let reach = |chord: f64, rise: f64| (chord * chord - rise * rise).max(0.).sqrt();
    let x5 = reach(front_upper + 0.01, 0.75 * h);
    let x9 = reach(back_upper + 0.01, 0.5 * h);
    let x11 = x5 + reach(front_lower - 0.003, 0.25 * h);
    let x12 = x9 + reach(back_lower - 0.003, 0.5 * h);
    // Opened up the centre line for a fuller upper arm (`fitting`, Aldrich's large arm): the
    // front half moves over, the head drawn across the gap.
    let width = x11 + x12 + open;
    if !(0.15..=0.8).contains(&width) {
        return Err(format!(
            "The sleeve head came out {:.0} cm wide on this armhole",
            width * 100.
        ));
    }
    // In the sleeve's frame: x across from the back corner, y down from the crown.
    let crown = DVec2::new(x12, 0.);
    let p9 = DVec2::new(x12 - x9, h / 2.);
    let p5 = DVec2::new(x12 + x5 + open, 0.75 * h);
    let p12 = DVec2::new(0., h);
    let p11 = DVec2::new(width, h);
    let cap_rise = if long { body.sleeve_cap_rise() } else { 0. };
    let length = if long {
        (body.arm_length(0).min(body.arm_length(1)) + cap_rise - WRIST_GAP).max(h + 0.05)
    } else {
        (0.2 * body.scale()).max(h + 0.05)
    };
    let narrowing = if long { WRIST_NARROWING } else { 0. };
    let hem_width = (width - narrowing).max(if long { body.wrist_hem() } else { 0. });
    let inset = (width - hem_width) / 2.;
    let wrist_back = DVec2::new(inset, length);
    let wrist_front = DVec2::new(width - inset, length);
    let wrist_mid = DVec2::new(width / 2., length);
    let outline = vec![
        bowed(p12, p9, HEAD_BOWS[0], "cap-back-2"),
        bowed(p9, crown, HEAD_BOWS[1], "cap-back"),
        bowed(crown, p5, HEAD_BOWS[2], "cap-front"),
        bowed(p5, p11, HEAD_BOWS[3], "cap-front-2"),
        Seg {
            at: p11,
            name: "underarm-front".into(),
            bend: None,
        },
        // The wrist: a centimetre higher at the front, lower at the back.
        curved(
            wrist_front,
            "hem-front",
            wrist_front.lerp(wrist_mid, 0.5) - DVec2::new(0., 0.01 / 0.75),
            wrist_mid,
        ),
        curved(
            wrist_mid,
            "hem-back",
            wrist_mid.lerp(wrist_back, 0.5) + DVec2::new(0., 0.01 / 0.75),
            wrist_back,
        ),
        Seg {
            at: wrist_back,
            name: "underarm-back".into(),
            bend: None,
        },
    ];
    let taper = long.then_some((hem_width, body.wrist_girth / std::f64::consts::TAU + 0.022));
    let cloth: Vec<DVec3> = d
        .pieces
        .iter()
        .filter(|p| !p.id.starts_with("sleeve-"))
        .flat_map(|p| outerwear::world_points(d, &p.id, SLEEVE_CLOTH_STEP))
        .collect();
    let axis = |k: usize| {
        if long {
            [body.arms[k][0], body.wrists[k]]
        } else {
            body.arms[k]
        }
    };
    let r = |p: &str, e: &str| (p.to_owned(), e.to_owned());
    for (k, side) in ["right", "left"].into_iter().enumerate() {
        let id = format!("sleeve-{side}");
        // Placed round the arm; if the fuller half would face forward, the outline is run
        // the other way round and placed again.
        let mut placed = None;
        let mut mirrored = false;
        for try_mirrored in [false, true] {
            let candidate = if try_mirrored {
                reversed(&outline, width)
            } else {
                outline.clone()
            };
            let points: Vec<DVec2> = candidate.iter().map(|s| s.at).collect();
            let (placement, wrap) = presets::sleeve_on_arm_fitted_clear(
                axis(k),
                k == 0,
                &points,
                None,
                taper,
                cap_rise,
                vertices,
                &cloth,
            )?;
            let world = |u: f64, v: f64| placement.transform(wrap.bend(DVec3::new(u, -v, 0.)));
            let front_x = if try_mirrored {
                width * 0.25
            } else {
                width * 0.75
            };
            let front_forward = world(front_x, h / 2.).z > world(width - front_x, h / 2.).z;
            placed = Some((candidate, placement, wrap));
            mirrored = try_mirrored;
            if front_forward {
                break;
            }
        }
        let Some((outline, placement, wrap)) = placed else {
            unreachable!()
        };
        if std::env::var_os("WOMENSWEAR_DEBUG").is_some() {
            let world = |u: f64, v: f64| placement.transform(wrap.bend(DVec3::new(u, -v, 0.)));
            eprintln!(
                "  {id}: mirrored {mirrored}; x 0.25 at z {:.3}, x 0.75 at z {:.3}; crown at {:?}",
                world(width * 0.25, h / 2.).z,
                world(width * 0.75, h / 2.).z,
                world(if mirrored { width - x12 } else { x12 }, 0.)
            );
        }
        // The front armhole runs from the shoulder tip down on the right, up on the left; the
        // sleeve's front chain runs from the crown down unless the outline was reversed.
        let front_chain = if mirrored {
            vec![r(&id, "cap-front-2"), r(&id, "cap-front")]
        } else {
            vec![r(&id, "cap-front"), r(&id, "cap-front-2")]
        };
        let back_chain = if mirrored {
            vec![r(&id, "cap-back"), r(&id, "cap-back-2")]
        } else {
            vec![r(&id, "cap-back-2"), r(&id, "cap-back")]
        };
        d.sew(
            &format!("{id}-front"),
            vec![hosts(side, true)],
            front_chain,
            (side == "right") == mirrored,
            true,
        );
        d.sew(
            &format!("{id}-back"),
            vec![hosts(side, false)],
            back_chain,
            (side == "right") != mirrored,
            true,
        );
        d.sew(
            &format!("{id}-underarm"),
            vec![r(&id, "underarm-front")],
            vec![r(&id, "underarm-back")],
            true,
            false,
        );
        d.pieces.push(Piece::new(
            &id,
            &format!("sleeve {side}"),
            outline,
            DVec3::ZERO,
        ));
        d.sleeves.push((id, placement, Some(wrap)));
    }
    d.built.push(format!(
        "one-piece {} sleeves, the head {:.0} cm high on a {:.0} cm armhole, {:.0} cm wide",
        if long { "long" } else { "short" },
        h * 100.,
        armscye * 100.,
        width * 100.
    ));
    Ok(())
}

/// The skirt's hip ease, metres, the whole way round (Aldrich's tailored skirt).
const SKIRT_HIP_EASE: f64 = 0.03;
/// The skirt's waist ease, metres, eased onto its band.
const SKIRT_WAIST_EASE: f64 = 0.01;
/// The side seam sits this far forward of the hip's half, metres.
const SIDE_FORWARD: f64 = 0.015;
/// How the waist's reduction from the hip is shared: the back's side seam, the front's, the
/// two back darts together and the front dart (the book's 3.25, 3.75, 4 and 2 of 13).
const SKIRT_SHARES: [f64; 4] = [3.25 / 13., 3.75 / 13., 4. / 13., 2. / 13.];
/// A skirt dart is at most this wide, metres; the rest goes to the side seam.
const SKIRT_DART_MAX: f64 = 0.035;
/// The side waist points rise this much above the waist line, metres (on a 1.75 m body).
const SIDE_WAIST_RISE: f64 = 0.0125;
/// The side seam bows out this much between the waist and the hip, metres.
const HIP_BOW: f64 = 0.005;
/// The darts' lengths, metres on a 1.75 m body: the back's nearer the centre, the back's
/// nearer the side, the front's.
const SKIRT_DART_LENGTHS: [f64; 3] = [0.14, 0.125, 0.10];
/// The waistband's depth, metres on a 1.75 m body.
const BAND_DEPTH: f64 = 0.04;
/// An A-line adds this much at each side seam's hem, metres on a 1.75 m body.
const SIDE_FLARE: f64 = 0.025;

/// A dart on a skirt's waist: where its centre is along the waist, its width and its length.
#[derive(Clone, Copy)]
struct SkirtDart {
    x: f64,
    width: f64,
    length: f64,
}

/// The right half of a skirt piece from the waist's centre to the side, down to the hem and
/// back to the centre: the waist slanting up to the side point `side_w` with `darts` in it,
/// the side bowing out to the hip point `hip` at `hip_depth`, then to the hem corner at
/// `hem_x` and `length`.
fn skirt_half(
    side_w: f64,
    rise: f64,
    darts: &[SkirtDart],
    hip: f64,
    hip_depth: f64,
    hem_x: f64,
    length: f64,
) -> Vec<Seg> {
    let waist_y = |x: f64| -rise * x / side_w;
    let mut right = vec![seg(0., 0., "waist-right")];
    for (i, dart) in darts.iter().enumerate() {
        let n = i + 1;
        // The dart's point on its mouth's perpendicular bisector, so its legs are equal
        // though the waist slants.
        let (a, b) = (
            DVec2::new(dart.x - dart.width / 2., waist_y(dart.x - dart.width / 2.)),
            DVec2::new(dart.x + dart.width / 2., waist_y(dart.x + dart.width / 2.)),
        );
        let along = (b - a).normalize_or(DVec2::X);
        let apex = (a + b) / 2. + DVec2::new(-along.y, along.x) * dart.length;
        right.push(seg(a.x, a.y, &format!("dart-{n}-right-a")));
        right.push(seg(apex.x, apex.y, &format!("dart-{n}-right-b")));
        right.push(seg(b.x, b.y, &format!("waist-right-{}", n + 1)));
    }
    let side_top = DVec2::new(side_w, -rise);
    let hip_point = DVec2::new(hip, hip_depth);
    let out = DVec2::new(HIP_BOW / 0.75, 0.);
    right.push(curved(
        side_top,
        "hip-right",
        side_top.lerp(hip_point, 1. / 3.) + out,
        side_top.lerp(hip_point, 2. / 3.) + out,
    ));
    right.push(seg(hip, hip_depth, "side-right"));
    right.push(seg(hem_x, length, "hem-right"));
    right
}

/// The tailored skirt block: `skirt-front` and `skirt-back` with their darts, sewn at the
/// sides and eased onto a straight waistband, placed as the engine's skirt is; the hem at
/// `hem` (metres above the floor's origin).
pub(super) fn skirt(
    d: &mut Draft,
    spec: &GarmentSpec,
    body: &Body,
    hem: f64,
) -> Result<(), String> {
    let s = body.scale();
    let hip_depth = (body.waist_y - body.hip_y).max(0.10 * s);
    let length = body.waist_y - hem;
    if length < hip_depth + 0.05 {
        return Err(format!(
            "The skirt must reach below the hip: at least {:.0} cm from the waist",
            (hip_depth + 0.05) * 100.
        ));
    }
    if hem < body.floor_y + 0.005 {
        return Err("The skirt would reach below the floor".into());
    }
    if spec.silhouette == Silhouette::Shift {
        return Err("The skirt block is fitted, a_line or fit_and_flare".into());
    }
    let band = BAND_DEPTH * s;
    // The band takes the top of the length.
    let length = length - band;
    let rise = SIDE_WAIST_RISE * s;
    // The hip with its ease, the side seam forward; the waist's reduction shared out.
    let half_hip = body.hip / 2. + SKIRT_HIP_EASE / 2.;
    let back_hip = body.hip / 4. + SIDE_FORWARD;
    let front_hip = half_hip - back_hip;
    let reduction = (half_hip - (body.waist / 2. + SKIRT_WAIST_EASE / 2.)).max(0.);
    let [mut back_side, mut front_side, back_darts, front_dart] =
        SKIRT_SHARES.map(|k| k * reduction);
    let mut back_dart = back_darts / 2.;
    if back_dart > SKIRT_DART_MAX {
        back_side += 2. * (back_dart - SKIRT_DART_MAX);
        back_dart = SKIRT_DART_MAX;
    }
    let mut front_dart = front_dart;
    if front_dart > SKIRT_DART_MAX {
        front_side += front_dart - SKIRT_DART_MAX;
        front_dart = SKIRT_DART_MAX;
    }
    // The side seams take in the same, so the two pieces' side seams are exactly as long
    // (the book's 3.25 and 3.75 differ by a millimetre in length and are trued by hand).
    let side = (back_side + front_side) / 2.;
    let (back_side, front_side) = (side, side);
    // The silhouette: the darts kept, half closed into flare, or all of it.
    let (kept, flare_words) = match spec.silhouette {
        Silhouette::Fitted => (1., "straight from the hip"),
        Silhouette::ALine => (0.5, "half of each dart closed into flare, an A-line"),
        _ => (0., "the darts closed into flare"),
    };
    let flare_of =
        |width: f64, dart_len: f64| (1. - kept) * width * (length - dart_len) / dart_len.max(0.03);
    let side_flare = if kept < 1. { SIDE_FLARE * s } else { 0. };
    let back_side_w = back_hip - back_side;
    let front_side_w = front_hip - front_side;
    let dart_lengths = SKIRT_DART_LENGTHS.map(|l| l * s);
    let mut back_darts_list = vec![
        SkirtDart {
            x: back_side_w / 3.,
            width: back_dart * kept,
            length: dart_lengths[0],
        },
        SkirtDart {
            x: 2. * back_side_w / 3.,
            width: back_dart * kept,
            length: dart_lengths[1],
        },
    ];
    let mut front_darts_list = vec![SkirtDart {
        x: 2. * front_side_w / 3.,
        width: front_dart * kept,
        length: dart_lengths[2],
    }];
    back_darts_list.retain(|dt| dt.width > 0.004);
    front_darts_list.retain(|dt| dt.width > 0.004);
    // The flare the closed darts open at the hem, the same at both side seams so the two
    // pieces' side seams are exactly as long (the book opens it at the darts' lines).
    let flare = side_flare
        + (2. * flare_of(back_dart, dart_lengths[0]) + flare_of(front_dart, dart_lengths[2])) / 2.;
    let (mut back_hem, mut front_hem) = (back_hip + flare, front_hip + flare);
    // Wide enough to pass round the legs as the avatar stands, both pieces alike.
    let legs = body.legs_quarter(hem);
    let short = legs - back_hem.min(front_hem);
    if short > 0. {
        d.notes.push(format!(
            "The hem was widened to {:.0} cm round to clear the avatar's stance",
            (back_hem + front_hem + 2. * short) * 200.
        ));
        back_hem += short;
        front_hem += short;
    }
    let mut back = skirt_half(
        back_side_w,
        rise,
        &back_darts_list,
        back_hip,
        hip_depth,
        back_hem,
        length,
    );
    let mut front = skirt_half(
        front_side_w,
        rise,
        &front_darts_list,
        front_hip,
        hip_depth,
        front_hem,
        length,
    );
    // Fitted to the figure (`fitting`, Aldrich 20 and 22): length at the centre front waist
    // for the abdomen, at the centre back for the seat, the back waist lowered for a swayed
    // back, each tapering to nothing at the side.
    let fit = fitting::resolve(spec, body)?;
    let (front_darts, back_darts) = (fitting::darts(&front), fitting::darts(&back));
    fitting::open_centre(&mut front, 1e-4, true, front_side_w, fit.abdomen);
    fitting::open_centre(&mut back, 1e-4, true, back_side_w, fit.seat - fit.sway_back);
    fitting::true_darts(&mut front, &front_darts);
    fitting::true_darts(&mut back, &back_darts);
    // Fuller thighs (Aldrich 21): the side seams out from the hip point to the full amount
    // at the thigh line and so to the hem, a quarter at each of the four edges.
    let y_thigh = body.waist_y - body.crotch_y + 0.03 * s;
    for half in [&mut front, &mut back] {
        fitting::thigh(half, 0., hip_depth, y_thigh, None, fit.thigh / 4.);
    }
    fit.note(
        d,
        Applies {
            waist: true,
            thigh: true,
            ..Applies::default()
        },
    );
    // Placed as the engine's banded skirt: the band at the waist, the skirt a centimetre
    // under it, front and back flat before and behind the body.
    let top_y = body.waist_y - band - 0.01;
    let origin = |z: f64| DVec3::new(0., top_y, z);
    let centre_end = DVec2::new(0., length);
    d.pieces.push(Piece::new(
        "skirt-front",
        "skirt front",
        symmetric(front, centre_end),
        origin(FRONT_Z),
    ));
    d.pieces.push(Piece::new(
        "skirt-back",
        "skirt back",
        symmetric(back, centre_end),
        origin(BACK_Z),
    ));
    let r = |p: &str, e: &str| (p.to_owned(), e.to_owned());
    // The side seams, edge by edge (a thigh point adds `side-right-thigh`).
    let side_edges: Vec<String> = d
        .piece("skirt-front")
        .outline
        .iter()
        .map(|sg| sg.name.clone())
        .filter(|n| n.starts_with("hip-") || n.starts_with("side-"))
        .collect();
    for edge in &side_edges {
        d.sew(
            &format!("skirt-{edge}"),
            vec![r("skirt-front", edge)],
            vec![r("skirt-back", edge)],
            false,
            false,
        );
    }
    for (piece, darts) in [
        ("skirt-front", front_darts_list.len()),
        ("skirt-back", back_darts_list.len()),
    ] {
        let side = &piece["skirt-".len()..];
        for n in 1..=darts {
            d.sews.push(Sew {
                id: format!("{side}-dart-{n}-right"),
                a: vec![r(piece, &format!("dart-{n}-right-a"))],
                b: vec![r(piece, &format!("dart-{n}-right-b"))],
                reverse_b: true,
                ease: false,
            });
            d.sews.push(Sew {
                id: format!("{side}-dart-{n}-left"),
                a: vec![r(piece, &format!("dart-{n}-left-b"))],
                b: vec![r(piece, &format!("dart-{n}-left-a"))],
                reverse_b: true,
                ease: false,
            });
        }
    }
    // The band: the waist and its ease, the skirt's waist eased onto it.
    let quarter = (body.waist + SKIRT_WAIST_EASE) / 4.;
    let rect = symmetric(
        vec![
            seg(0., 0., "top-right"),
            seg(quarter, 0., "side-right"),
            seg(quarter, band, "bottom-right"),
        ],
        DVec2::new(0., band),
    );
    for (side, z) in [("front", FRONT_Z), ("back", BACK_Z)] {
        let piece = Piece::new(
            &format!("waistband-{side}"),
            &format!("waistband {side}"),
            rect.clone(),
            DVec3::new(0., body.waist_y, z),
        );
        let skirt_id = format!("skirt-{side}");
        let skirts: Vec<&Piece> = d.pieces.iter().filter(|p| p.id == skirt_id).collect();
        let a = chain(&[&piece], "bottom", false);
        let b = chain(&skirts, "waist", true);
        d.sews.push(Sew {
            id: format!("waistband-{side}"),
            a,
            b,
            reverse_b: true,
            ease: true,
        });
        d.pieces.push(piece);
    }
    for edge in ["side-right", "side-left"] {
        d.sew_same(
            &format!("waistband-{edge}"),
            "waistband-front",
            "waistband-back",
            edge,
            false,
        );
    }
    d.built.push(format!(
        "tailored skirt block: back darts {:.0} mm, a front dart {:.0} mm, {flare_words}, on a \
         {:.0} mm waistband",
        back_dart * kept * 1000.,
        front_dart * kept * 1000.,
        band * 1000.
    ));
    d.notes.push(format!(
        "Skirt block: hip {:.0} cm and {:.0} of ease, waist {:.0} and {:.0}, hip depth {:.1}, \
         length {:.1}, the side seams take in {:.1} (back) and {:.1} (front)",
        body.hip * 100.,
        SKIRT_HIP_EASE * 100.,
        body.waist * 100.,
        SKIRT_WAIST_EASE * 100.,
        hip_depth * 100.,
        length * 100.,
        back_side * 100.,
        front_side * 100.
    ));
    Ok(())
}

/// The strapless foundation's top edge over the bust point at the centre front and at the
/// panel seam, metres on a 1.75 m body (Armstrong's 3 in. bust circle).
const STRAPLESS_TOP: (f64, f64) = (0.06, 0.07);
/// Its centre back's height over the waist, metres on a 1.75 m body (Armstrong's 6 in.).
const STRAPLESS_BACK: f64 = 0.15;
/// The bust ease cut from the block at each side seam, metres (Aldrich's lingerie block).
const STRAPLESS_BUST_IN: f64 = 0.015;
/// The top edge in at each side seam, metres (Aldrich's strapless bodice).
const STRAPLESS_TOP_IN: f64 = 0.01;
/// The foundation's waist ease, metres round: none. Armstrong's waist stay is cut an inch
/// short of the pattern's waist and holds the foundation up; the engine has no stay, and a
/// rigid body holds a cut-alone foundation where its girth is the garment's. With 4 cm of
/// ease the foundation slid 5 cm down the mannequin to where its hips were as wide; cut an
/// inch under the waist, the woven panels could not shrink to it and the seams gaped 13 mm
/// at the waist instead, and it slid as far.
const STRAPLESS_WAIST_EASE: f64 = 0.;
/// Under the bust each panel seam leg takes in this much more, metres (Armstrong's 3/16 in.
/// semi-fit contour).
const UNDER_BUST_IN: f64 = 0.005;
/// The foundation starts this much higher than it is drafted, metres on a 1.75 m body: its
/// panels are dragged down the belly and hips as the seams draw them round the body, and
/// cut to the body's waist it settled 4 cm under it (the lingerie bra starts 8 cm high for
/// the same reason).
const STRAPLESS_LIFT: f64 = 0.04;
/// Neighbouring panels start this far apart in their plane, metres, and the front seam's
/// dome's two bulges on top: touching, the contact model refuses the start.
const PANEL_GAP: f64 = 0.015;

/// A chord from `from` to `to` bulged `amount` square to itself, to the side `dir` leans
/// to, as a cubic whose middle sits that far off the chord: the two edges of a seam bulged
/// with opposite sides are mirror images, exactly as long.
fn bulge(from: DVec2, to: DVec2, dir: DVec2, amount: f64, name: &str) -> Seg {
    let chord = (to - from).normalize_or(DVec2::Y);
    let normal = DVec2::new(-chord.y, chord.x);
    let normal = if normal.dot(dir) < 0. {
        -normal
    } else {
        normal
    };
    let shift = normal * (amount / 0.75);
    curved(
        from,
        name,
        from.lerp(to, 1. / 3.) + shift,
        from.lerp(to, 2. / 3.) + shift,
    )
}

/// A closed outline's mirror image across x = 0: the same edges the other way round, each
/// keeping its name.
fn mirror_closed(outline: &[Seg]) -> Vec<Seg> {
    let n = outline.len();
    let m = |p: DVec2| DVec2::new(-p.x, p.y);
    (0..n)
        .map(|i| Seg {
            at: m(outline[(i + 1) % n].at),
            name: outline[i].name.clone(),
            bend: outline[i].bend.map(|[c1, c2]| [m(c2), m(c1)]),
        })
        .rev()
        .collect()
}

/// The lowered, shaped waistline of the evening gown, metres below the waist on a 1.75 m
/// body: at the centre front, the front panel seams, the side seams, the back panel seams
/// and the centre back (a point at the front, nearly level behind).
const GOWN_DROPS: [f64; 5] = [0.06, 0.045, 0.035, 0.03, 0.03];
/// The gown's ease at the lowered line, metres: the foundation's waist has none.
const GOWN_LOW_EASE: f64 = 0.02;
/// The skirt's fullness: each skirt panel's top is this much longer than the bodice edge it
/// is gathered onto (the engine's fullness for a skirt gathered onto a bodice).
const GOWN_FULLNESS: f64 = 1.6;
/// The flare at each edge of every skirt seam at the hem, metres on a 1.75 m body (the
/// eveningwear book's 8 cm each side of the side and panel seams that double a hem).
const GOWN_FLARE: f64 = 0.08;
/// How much higher than the foundation the gown starts, metres on a 1.75 m body. Its skirt
/// drags it down the body until the hips hold it: started 2 cm higher than the foundation
/// it rests 3.4 cm low, started 4 cm higher it rests 3.6 cm low with its top edge a
/// centimetre lower, so the start is not what sets where it rests.
const GOWN_LIFT: f64 = 0.02;

/// The strapless bodice's panels on the block's frame, to the waist or, lowered, on to the
/// gown's shaped waistline; each in its own frame.
struct StraplessCut {
    front: Vec<Seg>,
    side_front: Vec<Seg>,
    side_back: Vec<Seg>,
    back: Vec<Seg>,
    /// Where the side front's and the side back's frames sit from the centre.
    x_side_front: f64,
    x_side_back: f64,
    /// Whether the panels run on below the waist, with a second edge on every seam.
    lowered: bool,
    /// Each panel's lower edge, from its outer end to its inner, as its `waist` edge runs:
    /// the front's right half, the side front, the side back, the back.
    lower: [(DVec2, DVec2); 4],
    front_w: f64,
    back_w: f64,
    side_in: f64,
    dome: f64,
    delta: f64,
}

/// The strapless panels: closer than the block, contoured as Armstrong's and Aldrich's are.
/// `drops` lowers the waistline to the gown's, the width the body asks for at the lowered
/// line shared equally among the six seam edges of the half (the zipped centre back stays
/// straight).
fn strapless_cut(f: &Frame, body: &Body, drops: Option<[f64; 5]>) -> Result<StraplessCut, String> {
    let s = body.scale();
    let (y_w, y_s, bp) = (f.y_w, f.y_s, f.bust_point);
    // Closer than the block: the bust's ease cut at the side seams, the waist's shared out.
    let w_front = f.w_front - STRAPLESS_BUST_IN;
    let w_back = f.w_back - STRAPLESS_BUST_IN;
    let waist_half = f.m.waist / 2. + STRAPLESS_WAIST_EASE / 2.;
    let reduction = (w_front + w_back - waist_half).max(0.);
    let [back_w, side_in, front_w] = WAIST_SHARES.map(|k| k * reduction);
    let x_p = f.x_front_dart;
    let x_b = f.x_back_dart;
    if x_p + 0.02 > w_front || x_b + 0.02 > w_back {
        return Err("This avatar's bust is too narrow for the foundation's panels".into());
    }
    // The top edge: over the bust at the front, the underarm at the side, down the back.
    let top_cf = bp.y - STRAPLESS_TOP.0 * s;
    let top_p = bp.y - STRAPLESS_TOP.1 * s;
    let y_cb = y_w - STRAPLESS_BACK * s;
    let top_bp = y_cb + (y_s - y_cb) * (x_b / w_back);
    let dome = f.m.dart / 3.;
    let under = UNDER_BUST_IN;
    // The waist points, in each panel's own frame.
    let fp = DVec2::new(x_p - front_w / 2. - under, y_w);
    let sf_s = DVec2::new(w_front - side_in - x_p, y_w);
    let sf_p = DVec2::new(front_w / 2. + under, y_w);
    let sb_s = DVec2::new(w_back - side_in - x_b, y_w);
    let sb_p = DVec2::new(back_w / 2. + under, y_w);
    let bk_p = DVec2::new(x_b - back_w / 2. - under, y_w);
    let low = drops.map(|d| {
        let d = d.map(|k| k * s);
        let mean = d.iter().sum::<f64>() / 5.;
        let girth = body.girth_at(body.shoulder_y - (y_w + mean)) + GOWN_LOW_EASE;
        (d, ((girth / 2. - waist_half) / 6.).max(0.))
    });
    let delta = low.map_or(0., |(_, delta)| delta);
    let at = |p: DVec2, name: &str| Seg {
        at: p,
        name: name.into(),
        bend: None,
    };
    // The front, on the fold.
    let mut front_right = vec![
        curved(
            DVec2::new(0., top_cf),
            "top-right",
            DVec2::new(0.4 * x_p, top_cf),
            DVec2::new(0.7 * x_p, top_p),
        ),
        bulge(DVec2::new(x_p, top_p), bp, DVec2::X, dome, "princess-right"),
        at(bp, "princess-right-2"),
    ];
    let mut side_front = vec![
        at(DVec2::new(0., top_p), "top"),
        at(DVec2::new(w_front - STRAPLESS_TOP_IN - x_p, y_s), "side"),
    ];
    let mut side_back = vec![
        at(DVec2::new(0., top_bp), "top"),
        at(DVec2::new(w_back - STRAPLESS_TOP_IN - x_b, y_s), "side"),
    ];
    let mut back = vec![
        at(DVec2::new(0., y_cb), "top"),
        at(DVec2::new(x_b, top_bp), "princess"),
    ];
    let (front_end, lower) = match low {
        Some(([cf, fs, side, bs, cb], delta)) => {
            // The front widens away from its fold, the others away from their panel seams.
            let fp_low = DVec2::new(fp.x + delta, y_w + fs);
            let f_end = DVec2::new(0., y_w + cf);
            front_right.push(at(fp, "princess-right-3"));
            front_right.push(at(fp_low, "waist-right"));
            let sf_s_low = DVec2::new(sf_s.x + delta, y_w + side);
            let sf_p_low = DVec2::new(sf_p.x - delta, y_w + fs);
            side_front.push(at(sf_s, "side-2"));
            side_front.push(at(sf_s_low, "waist"));
            side_front.push(at(sf_p_low, "princess-3"));
            side_front.push(at(sf_p, "princess-2"));
            let sb_s_low = DVec2::new(sb_s.x + delta, y_w + side);
            let sb_p_low = DVec2::new(sb_p.x - delta, y_w + bs);
            side_back.push(at(sb_s, "side-2"));
            side_back.push(at(sb_s_low, "waist"));
            side_back.push(at(sb_p_low, "princess-3"));
            side_back.push(at(sb_p, "princess"));
            let bk_p_low = DVec2::new(bk_p.x + delta, y_w + bs);
            let b_end = DVec2::new(0., y_w + cb);
            back.push(at(bk_p, "princess-2"));
            back.push(at(bk_p_low, "waist"));
            back.push(at(b_end, "centre"));
            (
                f_end,
                [
                    (fp_low, f_end),
                    (sf_s_low, sf_p_low),
                    (sb_s_low, sb_p_low),
                    (bk_p_low, b_end),
                ],
            )
        }
        None => {
            let f_end = DVec2::new(0., y_w);
            front_right.push(at(fp, "waist-right"));
            side_front.push(at(sf_s, "waist"));
            side_front.push(at(sf_p, "princess-2"));
            side_back.push(at(sb_s, "waist"));
            side_back.push(at(sb_p, "princess"));
            back.push(at(bk_p, "waist"));
            back.push(at(f_end, "centre"));
            (
                f_end,
                [(fp, f_end), (sf_s, sf_p), (sb_s, sb_p), (bk_p, f_end)],
            )
        }
    };
    side_front.push(bulge(
        DVec2::new(0., bp.y),
        DVec2::new(0., top_p),
        -DVec2::X,
        dome,
        "princess",
    ));
    Ok(StraplessCut {
        front: symmetric(front_right, front_end),
        side_front,
        side_back,
        back,
        x_side_front: x_p + PANEL_GAP + 2. * dome,
        x_side_back: x_b + 2. * PANEL_GAP,
        lowered: low.is_some(),
        lower,
        front_w,
        back_w,
        side_in,
        dome,
        delta,
    })
}

/// Places the strapless panels: the front on the fold, the side fronts and side backs a
/// panel gap out, the backs at the centre; the right ones as cut, the left their mirror
/// images.
fn place_strapless(d: &mut Draft, spec: &GarmentSpec, body: &Body, cut: &StraplessCut, lift: f64) {
    let (front_z, back_z) = bodice_z(body, spec);
    let origin = |x: f64, z: f64| DVec3::new(x, body.shoulder_y + lift, z);
    d.pieces.push(Piece::new(
        "front",
        "front panel",
        cut.front.clone(),
        origin(0., front_z),
    ));
    for (side, sign) in [("right", 1.), ("left", -1.)] {
        let m = |o: &[Seg]| {
            if sign > 0. {
                o.to_vec()
            } else {
                mirror_closed(o)
            }
        };
        d.pieces.push(Piece::new(
            &format!("side-front-{side}"),
            &format!("side front {side}"),
            m(&cut.side_front),
            origin(sign * cut.x_side_front, front_z),
        ));
        d.pieces.push(Piece::new(
            &format!("side-back-{side}"),
            &format!("side back {side}"),
            m(&cut.side_back),
            origin(sign * cut.x_side_back, back_z),
        ));
        d.pieces.push(Piece::new(
            &format!("back-{side}"),
            &format!("back {side}"),
            m(&cut.back),
            origin(sign * PANEL_GAP / 2., back_z),
        ));
    }
}

/// Sews the strapless panels: the panel seams, the side seams and the zipped centre back;
/// each seam one edge more when the panels run on below the waist.
fn sew_strapless(d: &mut Draft, lowered: bool) {
    let r = |p: &str, e: &str| (p.to_owned(), e.to_owned());
    let fwd = |v: Vec<(String, String)>, forward: bool| -> Vec<(String, String)> {
        if forward {
            v
        } else {
            v.into_iter().rev().collect()
        }
    };
    for side in ["right", "left"] {
        let right = side == "right";
        let (sf, sb, bk) = (
            format!("side-front-{side}"),
            format!("side-back-{side}"),
            format!("back-{side}"),
        );
        // The front panel seam: the front's lengths against the side front's, run the other
        // way.
        let mut a = vec![
            r("front", &format!("princess-{side}")),
            r("front", &format!("princess-{side}-2")),
        ];
        let mut b = vec![r(&sf, "princess-2"), r(&sf, "princess")];
        if lowered {
            a.push(r("front", &format!("princess-{side}-3")));
            b.insert(0, r(&sf, "princess-3"));
        }
        d.sew(
            &format!("princess-front-{side}"),
            fwd(a, right),
            fwd(b, right),
            true,
            false,
        );
        let mut a = vec![r(&sf, "side")];
        let mut b = vec![r(&sb, "side")];
        if lowered {
            a.push(r(&sf, "side-2"));
            b.push(r(&sb, "side-2"));
        }
        d.sew(
            &format!("side-{side}"),
            fwd(a, right),
            fwd(b, right),
            false,
            false,
        );
        let mut a = vec![r(&sb, "princess")];
        let mut b = vec![r(&bk, "princess")];
        if lowered {
            a.insert(0, r(&sb, "princess-3"));
            b.push(r(&bk, "princess-2"));
        }
        d.sew(
            &format!("princess-back-{side}"),
            fwd(a, right),
            fwd(b, right),
            true,
            false,
        );
        d.zippers.push(r(&bk, "centre"));
    }
    d.sew(
        "centre-back",
        vec![r("back-right", "centre")],
        vec![r("back-left", "centre")],
        true,
        false,
    );
}

/// The strapless foundation on the block's frame: a front on the fold, side fronts, side
/// backs and backs zipped at the centre, to the waist.
fn strapless(d: &mut Draft, spec: &GarmentSpec, body: &Body, b: &Block) -> Result<(), String> {
    if spec.neckline != Neckline::Round || spec.neckline_depth_cm.is_some() {
        return Err("The strapless foundation keeps its own top edge: leave neckline out".into());
    }
    let fit = fitting::resolve(spec, body)?.with_fullness(false);
    fit.note(
        d,
        Applies {
            bust: true,
            ..Applies::default()
        },
    );
    let f = frame(body, b, fit)?;
    let s = body.scale();
    let cut = strapless_cut(&f, body, None)?;
    place_strapless(d, spec, body, &cut, STRAPLESS_LIFT * s);
    sew_strapless(d, cut.lowered);
    d.built.push("strapless".into());
    d.built.push(format!(
        "strapless foundation on the bodice block: seven interfaced panels, the bust's ease \
         {:.0} cm, the waist cut to the body's, the top edge {:.0} cm over the bust point, \
         {:.0} cm over the waist at the zipped centre back",
        (BUST_EASE - 4. * STRAPLESS_BUST_IN) * 100.,
        STRAPLESS_TOP.0 * s * 100.,
        STRAPLESS_BACK * s * 100.
    ));
    d.notes.push(format!(
        "Strapless foundation: panel seams take in {:.1} (front) and {:.1} cm (back) at the \
         waist and the side seams {:.1}, the front seam's dome {:.1} cm",
        (cut.front_w + 2. * UNDER_BUST_IN) * 100.,
        (cut.back_w + 2. * UNDER_BUST_IN) * 100.,
        cut.side_in * 100.,
        cut.dome * 100.
    ));
    Ok(())
}

/// The evening gown on the block's frame: the strapless foundation's seven panels run on
/// below the waist to a lowered, shaped waistline, and a full skirt in seven matching
/// panels gathered onto it, flaring at every seam to `hem` (metres above the floor's
/// origin), zipped at the centre back through both.
pub(super) fn gown(
    d: &mut Draft,
    spec: &GarmentSpec,
    body: &Body,
    b: &Block,
    hem: f64,
) -> Result<(), String> {
    if spec.straps != Straps::Strapless {
        return Err("The evening gown is strapless (straps: strapless)".into());
    }
    if spec.neckline != Neckline::Round || spec.neckline_depth_cm.is_some() {
        return Err("The evening gown keeps the foundation's top edge: leave neckline out".into());
    }
    let fit = fitting::resolve(spec, body)?.with_fullness(false);
    fit.note(
        d,
        Applies {
            bust: true,
            ..Applies::default()
        },
    );
    let f = frame(body, b, fit)?;
    let s = body.scale();
    let y_w = f.y_w;
    let y_hem = y_w + (body.waist_y - hem);
    let deepest = GOWN_DROPS.iter().cloned().fold(0., f64::max) * s;
    if y_hem < y_w + deepest + 0.20 {
        return Err("The evening gown's skirt is at least 20 cm long".into());
    }
    if hem < body.floor_y + 0.005 {
        return Err("The gown would reach below the floor".into());
    }
    let lift = (STRAPLESS_LIFT + GOWN_LIFT) * s;
    let cut = strapless_cut(&f, body, Some(GOWN_DROPS))?;
    place_strapless(d, spec, body, &cut, lift);
    sew_strapless(d, cut.lowered);
    // The skirt panels: each top the bodice edge under it, this much longer, gathered onto
    // it; each edge flaring to the hem. Panels that lie side by side in one plane are
    // wider than the body under them and would overlap (the two side fronts and the two
    // side backs meet at the centre on a wide waist), so every skirt panel but the front
    // takes a layer of its own.
    let g = GOWN_FULLNESS;
    let flare = GOWN_FLARE * s;
    let at = |p: DVec2, name: &str| Seg {
        at: p,
        name: name.into(),
        bend: None,
    };
    let [
        (fp_low, f_end),
        (sf_s_low, sf_p_low),
        (sb_s_low, sb_p_low),
        (bk_p_low, b_end),
    ] = cut.lower;
    // The skirt front on the fold: its top the front's lower edge stretched from the centre.
    let b_front = DVec2::new(g * fp_low.x, fp_low.y);
    let skirt_front = symmetric(
        vec![
            at(f_end, "top-right"),
            at(b_front, "princess-right"),
            at(DVec2::new(b_front.x + flare, y_hem), "hem-right"),
        ],
        DVec2::new(0., y_hem),
    );
    // A side panel: the bodice's lower edge stretched about its middle, outer end `o`,
    // inner end `i` (the panel seam toward the centre).
    let side_panel = |o: DVec2, i: DVec2| -> Vec<Seg> {
        // Stretched across only: the line's slope from seam to seam stays, so the skirt's
        // seams are as long as their partners'.
        let c = (o.x + i.x) / 2.;
        let (o2, i2) = (
            DVec2::new(c + (o.x - c) * g, o.y),
            DVec2::new(c + (i.x - c) * g, i.y),
        );
        vec![
            at(i2, "top"),
            at(o2, "side"),
            at(DVec2::new(o2.x + flare, y_hem), "hem"),
            at(DVec2::new(i2.x - flare, y_hem), "princess"),
        ]
    };
    let skirt_side_front = side_panel(sf_s_low, sf_p_low);
    let skirt_side_back = side_panel(sb_s_low, sb_p_low);
    // The skirt back: its top stretched from the centre, which stays straight for the zip
    // until the flare below the line.
    let p_back = DVec2::new(g * bk_p_low.x, bk_p_low.y);
    let skirt_back = vec![
        at(b_end, "top"),
        at(p_back, "princess"),
        at(DVec2::new(p_back.x + flare, y_hem), "hem"),
        at(DVec2::new(-flare, y_hem), "centre"),
    ];
    let (front_z, back_z) = bodice_z(body, spec);
    let origin = |x: f64, z: f64| DVec3::new(x, body.shoulder_y + lift, z);
    d.pieces.push(Piece::new(
        "skirt-front",
        "skirt front",
        skirt_front,
        origin(0., front_z + LAYER_GAP),
    ));
    for (k, (side, sign)) in [("right", 1.), ("left", -1.)].into_iter().enumerate() {
        let m = |o: &[Seg]| {
            if sign > 0. {
                o.to_vec()
            } else {
                mirror_closed(o)
            }
        };
        d.pieces.push(Piece::new(
            &format!("skirt-side-front-{side}"),
            &format!("skirt side front {side}"),
            m(&skirt_side_front),
            origin(
                sign * cut.x_side_front,
                front_z + (k + 2) as f64 * LAYER_GAP,
            ),
        ));
        d.pieces.push(Piece::new(
            &format!("skirt-back-{side}"),
            &format!("skirt back {side}"),
            m(&skirt_back),
            origin(sign * PANEL_GAP / 2., back_z - (k + 1) as f64 * LAYER_GAP),
        ));
        d.pieces.push(Piece::new(
            &format!("skirt-side-back-{side}"),
            &format!("skirt side back {side}"),
            m(&skirt_side_back),
            origin(sign * cut.x_side_back, back_z - (k + 3) as f64 * LAYER_GAP),
        ));
    }
    let r = |p: &str, e: &str| (p.to_owned(), e.to_owned());
    for side in ["right", "left"] {
        let (sf, sb, bk) = (
            format!("side-front-{side}"),
            format!("side-back-{side}"),
            format!("back-{side}"),
        );
        let (ksf, ksb, kbk) = (
            format!("skirt-side-front-{side}"),
            format!("skirt-side-back-{side}"),
            format!("skirt-back-{side}"),
        );
        // The gathers: every bodice edge runs outer to inner, every skirt top inner to outer.
        d.sew(
            &format!("gown-front-{side}"),
            vec![r("front", &format!("waist-{side}"))],
            vec![r("skirt-front", &format!("top-{side}"))],
            true,
            true,
        );
        d.sew(
            &format!("gown-side-front-{side}"),
            vec![r(&sf, "waist")],
            vec![r(&ksf, "top")],
            true,
            true,
        );
        d.sew(
            &format!("gown-side-back-{side}"),
            vec![r(&sb, "waist")],
            vec![r(&ksb, "top")],
            true,
            true,
        );
        d.sew(
            &format!("gown-back-{side}"),
            vec![r(&bk, "waist")],
            vec![r(&kbk, "top")],
            true,
            true,
        );
        // The skirt's seams continue the bodice's.
        d.sew(
            &format!("skirt-princess-front-{side}"),
            vec![r("skirt-front", &format!("princess-{side}"))],
            vec![r(&ksf, "princess")],
            true,
            false,
        );
        d.sew(
            &format!("skirt-side-{side}"),
            vec![r(&ksf, "side")],
            vec![r(&ksb, "side")],
            false,
            false,
        );
        d.sew(
            &format!("skirt-princess-back-{side}"),
            vec![r(&ksb, "princess")],
            vec![r(&kbk, "princess")],
            true,
            false,
        );
        d.zippers.push(r(&kbk, "centre"));
    }
    d.sew(
        "skirt-centre-back",
        vec![r("skirt-back-right", "centre")],
        vec![r("skirt-back-left", "centre")],
        true,
        false,
    );
    let top_round = 2.
        * (sf_s_low.distance(sf_p_low) + sb_s_low.distance(sb_p_low) + bk_p_low.distance(b_end))
        + 2. * fp_low.distance(f_end);
    let hem_round = g * top_round + 14. * flare;
    d.built.push("strapless".into());
    d.built.push(format!(
        "evening gown on the bodice block: the strapless foundation's seven panels run on to \
         a waistline {:.0} cm under the waist at the centre front and {:.0} behind, a skirt in \
         seven panels gathered onto it {:.1} times as full and flaring {:.0} cm at each seam \
         edge to a {:.2} m hem, zipped at the centre back",
        GOWN_DROPS[0] * s * 100.,
        GOWN_DROPS[4] * s * 100.,
        g,
        flare * 100.,
        hem_round
    ));
    d.notes.push(format!(
        "Evening gown: the lowered line is {:.1} cm round with {:.0} mm added at each of its \
         six seam edges a side; the skirt's tops {:.2} m round",
        top_round * 100.,
        cut.delta * 1000.,
        g * top_round
    ));
    Ok(())
}

/// The princess dress's flare at the hem, metres on a 1.75 m body: each edge of a panel
/// seam, each edge of a side seam, the centre back (Aldrich's princess line).
const PRINCESS_FLARE: [f64; 3] = [0.035, 0.05, 0.02];
/// The side panels start this much nearer the centre than they are drafted, metres on a
/// 1.75 m body, so their shoulder straps start inside the arm's root: at the block's place
/// the straps spanned the root, the arm pushed them outside as the seams drew the panels
/// round, and each arm came out through the top of the panel seam instead of the armhole.
const SIDE_PANELS_IN: f64 = 0.04;

/// The princess-line dress on the block's frame: a front on the fold, side fronts, side
/// backs and backs zipped at the centre, from the shoulders to `hem` (metres above the
/// floor's origin).
pub(super) fn princess(
    d: &mut Draft,
    spec: &GarmentSpec,
    body: &Body,
    b: &Block,
    hem: f64,
    vertices: Option<&[DVec3]>,
) -> Result<(), String> {
    if !matches!(
        spec.straps,
        Straps::Sleeveless | Straps::LongSleeves | Straps::ShortSleeves
    ) {
        return Err("The princess dress is sleeveless or sleeved".into());
    }
    if spec.neckline != Neckline::Round || spec.neckline_depth_cm.is_some() {
        return Err("The princess dress keeps the block's neckline: leave neckline out".into());
    }
    let sleeved = matches!(spec.straps, Straps::LongSleeves | Straps::ShortSleeves);
    let fit = fitting::resolve(spec, body)?
        .with_fullness(false)
        .sleeved(sleeved);
    fit.note(
        d,
        Applies {
            bust: true,
            sleeve: sleeved,
            ..Applies::default()
        },
    );
    let f = frame(body, b, fit)?;
    let s = body.scale();
    let m = &f.m;
    let (y_w, y_s, bp) = (f.y_w, f.y_s, f.bust_point);
    let y_hip = y_w + (body.waist_y - body.hip_y).max(0.10 * s);
    let y_hem = y_w + (body.waist_y - hem);
    if y_hem < y_hip + 0.05 {
        return Err("The princess dress reaches at least 5 cm below the hip".into());
    }
    if hem < body.floor_y + 0.005 {
        return Err("The dress would reach below the floor".into());
    }
    let [flare_p, flare_s, flare_cb] = PRINCESS_FLARE.map(|k| k * s);
    let hip_delta = f.hip_half - f.half / 2.;
    let (nw_back, nw_front, neck_depth) = (f.neck_width, f.neck_width - 0.005, f.neck_width);
    let dome = m.dart / 3.;
    // The block's front in its own frame, the bust dart at the neck point, and the shoulder
    // with that dart closed (turned about its point).
    let y10 = BACK_NECK_RISE + m.scye_depth / 5. - 0.007;
    let y_top =
        (-(m.front_to_waist - m.nape_to_waist).clamp(0., 0.06)).max(y10 + 0.015 - 0.9 * m.shoulder);
    let p20 = DVec2::new(nw_front, y_top);
    let pivot = bp - DVec2::new(0., DART_SHORT_OF_BUST);
    let leg = p20.distance(pivot);
    let p27 = DVec2::new(
        pivot.x
            + (leg * leg - (pivot.y - y_top) * (pivot.y - y_top))
                .max(0.)
                .sqrt(),
        y_top,
    );
    let y30 = y10 + 0.015;
    let p30 = DVec2::new(
        p27.x
            + (m.shoulder * m.shoulder - (y30 - y_top) * (y30 - y_top))
                .max(0.)
                .sqrt(),
        y30,
    );
    let turn = {
        let (a, c) = (p20 - pivot, p27 - pivot);
        glam::DMat2::from_angle(a.y.atan2(a.x) - c.y.atan2(c.x))
    };
    let turned = |p: DVec2| pivot + turn * (p - pivot);
    let side_top = DVec2::new(f.w_front, y_s);
    let front_armhole = armhole(
        p30,
        side_top,
        f.x_front_scye,
        ARMHOLE_CLEARANCE[1],
        "armhole",
    );
    // The front seam: the shoulder's middle with the dart closed (the front panel) and open
    // (the side front), down through the dart's point.
    let mid_open = (p27 + p30) / 2.;
    let mid_closed = turned(mid_open);
    let x_p = f.x_front_dart;
    let front_w = f.front_dart;
    let front_right = vec![
        curved(
            DVec2::new(0., y_top + neck_depth),
            "neck-right",
            DVec2::new(0.55 * nw_front, y_top + neck_depth),
            DVec2::new(nw_front, y_top + 0.45 * neck_depth),
        ),
        Seg {
            at: p20,
            name: "shoulder-right".into(),
            bend: None,
        },
        bulge(mid_closed, pivot, DVec2::X, dome, "princess-right"),
        seg(pivot.x, pivot.y, "princess-right-2"),
        seg(x_p - front_w / 2., y_w, "princess-right-3"),
        seg(x_p, y_hip, "princess-right-4"),
        seg(x_p - flare_p, y_hem, "hem-right"),
    ];
    let front = symmetric(front_right, DVec2::new(0., y_hem));
    // The side front, in its frame from the seam's line, in the block's own orientation.
    let sx = |x: f64| x - x_p;
    let side_front = vec![
        Seg {
            at: DVec2::new(sx(mid_open.x), mid_open.y),
            name: "shoulder".into(),
            bend: None,
        },
        Seg {
            at: DVec2::new(sx(p30.x), p30.y),
            name: "armhole".into(),
            bend: front_armhole
                .bend
                .map(|[c1, c2]| [DVec2::new(sx(c1.x), c1.y), DVec2::new(sx(c2.x), c2.y)]),
        },
        seg(sx(f.w_front), y_s, "side"),
        seg(sx(f.w_front) - f.side_in, y_w, "side-2"),
        seg(sx(f.w_front) + hip_delta, y_hip, "side-3"),
        seg(sx(f.w_front) + hip_delta + flare_s, y_hem, "hem"),
        seg(flare_p, y_hem, "princess-4"),
        seg(0., y_hip, "princess-3"),
        seg(front_w / 2., y_w, "princess-2"),
        bulge(
            DVec2::new(sx(pivot.x), pivot.y),
            DVec2::new(sx(mid_open.x), mid_open.y),
            -DVec2::X,
            dome,
            "princess",
        ),
    ];
    // The back: the shoulder dart's legs become the seam's top, the seam through a point
    // as far from both legs' ends as from both waist points, so its two edges are equal.
    let back_shoulder = m.shoulder + BACK_SHOULDER_DART.0;
    let p9 = DVec2::new(nw_back, 0.);
    let p11 = DVec2::new(
        nw_back + (back_shoulder * back_shoulder - y10 * y10).max(0.).sqrt(),
        y10,
    );
    let along = (p11 - p9).normalize();
    let down = DVec2::new(-along.y, along.x);
    let p12 = (p9 + p11) / 2.;
    let dart_a = p12 - along * (BACK_SHOULDER_DART.0 / 2.);
    let dart_b = p12 + along * (BACK_SHOULDER_DART.0 / 2.);
    let x_b = f.x_back_dart;
    let back_w = f.back_dart;
    let q = if down.x.abs() > 1e-6 {
        let t = (x_b - p12.x) / down.x;
        p12 + down * t.max(0.03)
    } else {
        DVec2::new(x_b, f.back_apex_y)
    };
    let q = DVec2::new(x_b, q.y.clamp(y10 + 0.03, y_w - 0.05));
    let back_armhole = armhole(
        p11,
        DVec2::new(f.w_back, y_s),
        f.x_back_scye,
        ARMHOLE_CLEARANCE[0],
        "armhole",
    );
    // The back panel, from the centre back (zipped) in its frame.
    let back = vec![
        seg(-flare_cb, y_hem, "centre"),
        seg(0., y_hip, "centre-2"),
        curved(
            DVec2::new(0., BACK_NECK_RISE),
            "neck",
            DVec2::new(0.5 * nw_back, BACK_NECK_RISE),
            DVec2::new(0.85 * nw_back, 0.4 * BACK_NECK_RISE),
        ),
        seg(p9.x, p9.y, "shoulder"),
        seg(dart_a.x, dart_a.y, "princess"),
        seg(q.x, q.y, "princess-2"),
        seg(x_b - back_w / 2., y_w, "princess-3"),
        seg(x_b, y_hip, "princess-4"),
        seg(x_b - flare_p, y_hem, "hem"),
    ];
    let bx = |x: f64| x - x_b;
    let side_back = vec![
        seg(bx(dart_b.x), dart_b.y, "shoulder"),
        Seg {
            at: DVec2::new(bx(p11.x), p11.y),
            name: "armhole".into(),
            bend: back_armhole
                .bend
                .map(|[c1, c2]| [DVec2::new(bx(c1.x), c1.y), DVec2::new(bx(c2.x), c2.y)]),
        },
        seg(bx(f.w_back), y_s, "side"),
        seg(bx(f.w_back) - f.side_in, y_w, "side-2"),
        seg(bx(f.w_back) + hip_delta, y_hip, "side-3"),
        seg(bx(f.w_back) + hip_delta + flare_s, y_hem, "hem"),
        seg(flare_p, y_hem, "princess-4"),
        seg(0., y_hip, "princess-3"),
        seg(back_w / 2., y_w, "princess-2"),
        seg(0., q.y, "princess"),
    ];
    let (front_z, back_z) = bodice_z(body, spec);
    let origin = |x: f64, z: f64| DVec3::new(x, body.shoulder_y, z);
    d.pieces.push(Piece::new(
        "front",
        "front panel",
        front,
        origin(0., front_z),
    ));
    for (side, sign) in [("right", 1.), ("left", -1.)] {
        let mc = |o: &[Seg]| {
            if sign > 0. {
                o.to_vec()
            } else {
                mirror_closed(o)
            }
        };
        // The side panels start a layer in front of and behind their neighbours at the
        // block's own place: set out beside them instead, their shoulder straps started
        // beyond the arm's root and hooked round the arm, 8 cm from the shoulder seam.
        d.pieces.push(Piece::new(
            &format!("side-front-{side}"),
            &format!("side front {side}"),
            mc(&side_front),
            origin(sign * (x_p - SIDE_PANELS_IN * s), front_z + LAYER_GAP),
        ));
        d.pieces.push(Piece::new(
            &format!("side-back-{side}"),
            &format!("side back {side}"),
            mc(&side_back),
            origin(sign * (x_b - SIDE_PANELS_IN * s), back_z - LAYER_GAP),
        ));
        d.pieces.push(Piece::new(
            &format!("back-{side}"),
            &format!("back {side}"),
            mc(&back),
            origin(sign * (PANEL_GAP / 2. + flare_cb), back_z),
        ));
    }
    let r = |p: &str, e: &str| (p.to_owned(), e.to_owned());
    for side in ["right", "left"] {
        let (sf, sb, bk) = (
            format!("side-front-{side}"),
            format!("side-back-{side}"),
            format!("back-{side}"),
        );
        let right = side == "right";
        // Shoulders: the front panel's and the side front's against the back's and the
        // side back's, all from the neck to the tip on the right and back on the left.
        let shoulder = |a: Vec<(String, String)>| {
            if right {
                a
            } else {
                a.into_iter().rev().collect()
            }
        };
        d.sew(
            &format!("shoulder-{side}"),
            shoulder(vec![
                r("front", &format!("shoulder-{side}")),
                r(&sf, "shoulder"),
            ]),
            shoulder(vec![r(&bk, "shoulder"), r(&sb, "shoulder")]),
            false,
            false,
        );
        let chain = |piece: &str, base: &str, n: usize, forward: bool| -> Vec<(String, String)> {
            let names: Vec<String> = (1..=n)
                .map(|k| {
                    if k == 1 {
                        base.to_owned()
                    } else {
                        format!("{base}-{k}")
                    }
                })
                .collect();
            let it = names.iter().map(|e| r(piece, e));
            if forward {
                it.collect()
            } else {
                it.rev().collect()
            }
        };
        // The front seam: the front's four lengths top to hem against the side front's,
        // which run hem to top in its outline.
        d.sew(
            &format!("princess-front-{side}"),
            chain("front", &format!("princess-{side}"), 4, right),
            chain(&sf, "princess", 4, !right),
            true,
            false,
        );
        d.sew(
            &format!("side-{side}"),
            chain(&sf, "side", 3, right),
            chain(&sb, "side", 3, right),
            false,
            false,
        );
        d.sew(
            &format!("princess-back-{side}"),
            chain(&sb, "princess", 4, !right),
            chain(&bk, "princess", 4, right),
            true,
            false,
        );
        d.zippers.push(r(&bk, "centre-2"));
    }
    // The centre back: from the hem up on the right, down on the left.
    d.sew(
        "centre-back",
        vec![r("back-right", "centre"), r("back-right", "centre-2")],
        vec![r("back-left", "centre-2"), r("back-left", "centre")],
        true,
        false,
    );
    d.built.push("round neckline".into());
    if spec.straps == Straps::Sleeveless {
        d.built.push("sleeveless".into());
    } else {
        let hosts = |side: &str, front: bool| {
            (
                format!("side-{}-{side}", if front { "front" } else { "back" }),
                "armhole".to_owned(),
            )
        };
        sleeves(
            d,
            spec,
            body,
            vertices,
            &(front_armhole.clone(), side_top),
            &(back_armhole.clone(), DVec2::new(f.w_back, y_s)),
            y_s,
            &hosts,
            f.fit.upper_arm,
        )?;
    }
    d.built.push(format!(
        "princess-line dress on the bodice block: seven panels from the shoulders to the hem, \
         no waist seam, the front seams through the bust point, flared {:.1}, {:.1} and {:.1} cm \
         at the hem, zipped at the centre back",
        flare_p * 100.,
        flare_s * 100.,
        flare_cb * 100.
    ));
    d.notes.push(format!(
        "Princess dress: the panel seams take in {:.1} (front) and {:.1} cm (back) at the \
         waist and the side seams {:.1}, the front seam's dome {:.1} cm, {:.0} cm from the \
         shoulder line to the hem",
        front_w * 100.,
        back_w * 100.,
        f.side_in * 100.,
        dome * 100.,
        y_hem * 100.
    ));
    Ok(())
}

/// The empire line: under the bust point by the bust's radius, metres on a 1.75 m body
/// (Armstrong's 3 in. circle), and its dips at the centre front and the side (¾ in.) and at
/// the centre back (1¼ in.).
const EMPIRE_UNDER_BUST: f64 = 0.076;
const EMPIRE_DIPS: [f64; 2] = [0.019, 0.032];
/// The under-bust's ease, metres round, and the side seam taken in at the empire line
/// (Armstrong's ½ in. side ease).
const EMPIRE_UNDER_EASE: f64 = 0.02;
const EMPIRE_SIDE_IN: f64 = 0.012;
/// An under-bust dart is at most this wide, metres; the rest goes to the side seam.
const EMPIRE_DART_MAX: f64 = 0.05;
/// The empire skirt's flare at the hem, metres on a 1.75 m body: at each dart's line, at
/// each edge of a side seam, at the centre back (Aldrich's camisole dress).
const EMPIRE_FLARE: [f64; 3] = [0.07, 0.06, 0.04];

/// The empire-line dress on the block's frame: the block's upper front and backs to the
/// empire line, and skirts hung from it to `hem` (metres above the floor's origin).
pub(super) fn empire(
    d: &mut Draft,
    spec: &GarmentSpec,
    body: &Body,
    b: &Block,
    hem: f64,
    vertices: Option<&[DVec3]>,
) -> Result<(), String> {
    if !matches!(
        spec.straps,
        Straps::Sleeveless | Straps::LongSleeves | Straps::ShortSleeves
    ) {
        return Err("The empire dress is sleeveless or sleeved".into());
    }
    if spec.neckline != Neckline::Round || spec.neckline_depth_cm.is_some() {
        return Err("The empire dress keeps the block's neckline: leave neckline out".into());
    }
    let sleeved = matches!(spec.straps, Straps::LongSleeves | Straps::ShortSleeves);
    let fit = fitting::resolve(spec, body)?
        .with_fullness(false)
        .sleeved(sleeved);
    fit.note(
        d,
        Applies {
            shoulders: true,
            back: true,
            bust: true,
            sleeve: sleeved,
            ..Applies::default()
        },
    );
    let f = frame(body, b, fit)?;
    let s = body.scale();
    let (y_w, y_s, bp) = (f.y_w, f.y_s, f.bust_point);
    let [dip, dip_cb] = EMPIRE_DIPS.map(|k| k * s);
    // The line is kept at least 2 cm above the waist on a short-waisted figure, and a figure
    // whose waist is within a centimetre or two of its bust point has no room for one.
    let y_e = (bp.y + EMPIRE_UNDER_BUST * s).min(y_w - 0.02 - dip_cb);
    if y_e < bp.y + 0.01 {
        return Err(format!(
            "This avatar's waist is too close to its bust for an empire line ({:.0} cm under \
             the bust point)",
            (y_w - bp.y) * 100.
        ));
    }
    let (y_cf, y_side, y_cb) = (y_e + dip, y_e + dip, y_e + dip_cb);
    let y_hip = y_w + (body.waist_y - body.hip_y).max(0.10 * s);
    let y_hem = y_w + (body.waist_y - hem);
    if y_hem < y_hip + 0.05 {
        return Err("The empire dress reaches at least 5 cm below the hip".into());
    }
    if hem < body.floor_y + 0.005 {
        return Err("The dress would reach below the floor".into());
    }
    let t = tops(&f, body);
    // The under-bust: the body's girth there and its ease, shared as the bust's widths are;
    // the excess of the block's width at the line goes into a dart on each piece, the rest
    // to the side seam.
    let under = body.girth_at(body.shoulder_y - y_e) + EMPIRE_UNDER_EASE;
    let t_e = ((y_e - y_s) / (y_w - y_s)).clamp(0., 1.);
    let side_x = |w: f64| w - f.side_in * t_e - EMPIRE_SIDE_IN * s;
    let targets = [
        under / 2. * (f.w_front / f.half),
        under / 2. * (f.w_back / f.half),
    ];
    let mut side_xs = [side_x(f.w_front), side_x(f.w_back)];
    let mut darts = [0.; 2];
    for k in 0..2 {
        let excess = (side_xs[k] - targets[k]).max(0.);
        darts[k] = excess.min(EMPIRE_DART_MAX);
        side_xs[k] -= excess - darts[k];
    }
    let (x_p, x_b) = (f.x_front_dart, f.x_back_dart);
    let [flare_d, flare_s, flare_cb] = EMPIRE_FLARE.map(|k| k * s);
    // The upper front: the block's top, its side seam on to the line, the line with its dart.
    let e_s = DVec2::new(side_xs[0], y_side);
    let (fa, fb) = (
        DVec2::new(x_p - darts[0] / 2., y_e),
        DVec2::new(x_p + darts[0] / 2., y_e),
    );
    let mut front = t.front;
    front.push(Seg {
        at: t.side_dart,
        name: "side-right-2".into(),
        bend: None,
    });
    front.push(seg(e_s.x, e_s.y, "ub-right"));
    if darts[0] > 0.004 {
        front.push(seg(fb.x, fb.y, "ub-dart-right-a"));
        front.push(seg(x_p, bp.y + DART_SHORT_OF_BUST, "ub-dart-right-b"));
        front.push(seg(fa.x, fa.y, "ub-right-2"));
    } else {
        front.push(seg(x_p, y_e, "ub-right-2"));
    }
    let upper_front = symmetric(front, DVec2::new(0., y_cf));
    // The upper back, on the fold (a seam at the centre back opened 4 cm at the neck under
    // the skirt's pull): the block's back with the side seam on, the line level from the
    // side to the dart and sloping down to the centre.
    let e_sb = DVec2::new(side_xs[1], y_side);
    let (ba, bb) = (
        DVec2::new(x_b - darts[1] / 2., y_side),
        DVec2::new(x_b + darts[1] / 2., y_side),
    );
    let mut back = t.back;
    back.push(Seg {
        at: t.back_bend,
        name: "side-right-2".into(),
        bend: None,
    });
    back.push(seg(e_sb.x, e_sb.y, "ub-right"));
    if darts[1] > 0.004 {
        back.push(seg(bb.x, bb.y, "ub-dart-right-a"));
        back.push(seg(x_b, y_side - 0.06 * s, "ub-dart-right-b"));
        back.push(seg(ba.x, ba.y, "ub-right-2"));
    } else {
        back.push(seg(x_b, y_side, "ub-right-2"));
    }
    let upper_back = symmetric(back, DVec2::new(0., y_cb));
    // The skirts: their tops the line with the darts closed (the first length to the dart,
    // the second from it), the sides flaring, the hem wide enough for the hip and the
    // avatar's stance.
    let p1 = fa;
    let p2 = p1 + (e_s - fb);
    let p1b = ba;
    let p2b = p1b + (e_sb - bb);
    // The flare at each side seam's edge: the side's, the dart's line's, and half the centre
    // back's, since the backs are cut on the fold; the same on both pieces, so their side
    // seams are exactly as long.
    let mut flare = flare_s + flare_d + flare_cb / 2.;
    let span = y_hem - y_side;
    let at_hip = |x: f64, fl: f64| x + fl * (y_hip - y_side) / span;
    let needed = (body.hip + 0.05) / 2.;
    let have = at_hip(p2.x, flare) + at_hip(p2b.x, flare);
    if have < needed {
        flare += (needed - have) / 2. * span / (y_hip - y_side);
    }
    let legs = body.legs_quarter(hem);
    let short = legs - (p2.x + flare).min(p2b.x + flare);
    if short > 0. {
        flare += short;
        d.notes.push(format!(
            "The hem was widened to {:.0} cm round to clear the avatar's stance",
            (p2.x + p2b.x + 2. * flare) * 200.
        ));
    }
    let skirt_front = symmetric(
        vec![
            seg(0., y_cf, "top-right"),
            seg(p1.x, p1.y, "top-right-2"),
            seg(p2.x, p2.y, "side-right"),
            seg(p2.x + flare, y_hem, "hem-right"),
        ],
        DVec2::new(0., y_hem),
    );
    // The skirt back on the fold too, the centre back's flare taken at its sides.
    let skirt_back = symmetric(
        vec![
            seg(0., y_cb, "top-right"),
            seg(p1b.x, p1b.y, "top-right-2"),
            seg(p2b.x, p2b.y, "side-right"),
            seg(p2b.x + flare, y_hem, "hem-right"),
        ],
        DVec2::new(0., y_hem),
    );
    let (front_z, back_z) = bodice_z(body, spec);
    let origin = |x: f64, z: f64| DVec3::new(x, body.shoulder_y, z);
    d.pieces.push(Piece::new(
        "upper-front",
        "upper front",
        upper_front,
        origin(0., front_z),
    ));
    d.pieces.push(Piece::new(
        "skirt-front",
        "skirt front",
        skirt_front,
        origin(0., front_z + LAYER_GAP),
    ));
    d.pieces.push(Piece::new(
        "upper-back",
        "upper back",
        upper_back,
        origin(0., back_z),
    ));
    d.pieces.push(Piece::new(
        "skirt-back",
        "skirt back",
        skirt_back,
        origin(0., back_z - LAYER_GAP),
    ));
    let r = |p: &str, e: &str| (p.to_owned(), e.to_owned());
    let fwd = |v: Vec<(String, String)>, forward: bool| -> Vec<(String, String)> {
        if forward {
            v
        } else {
            v.into_iter().rev().collect()
        }
    };
    for side in ["right", "left"] {
        let right = side == "right";
        // Shoulders: the front's one length against the back's two round its dart.
        d.sew(
            &format!("shoulder-{side}"),
            vec![r("upper-front", &format!("shoulder-{side}"))],
            fwd(
                vec![
                    r("upper-back", &format!("shoulder-{side}")),
                    r("upper-back", &format!("shoulder-{side}-2")),
                ],
                right,
            ),
            false,
            false,
        );
        d.sew(
            &format!("side-{side}"),
            fwd(
                vec![
                    r("upper-front", &format!("side-{side}")),
                    r("upper-front", &format!("side-{side}-2")),
                ],
                right,
            ),
            fwd(
                vec![
                    r("upper-back", &format!("side-{side}")),
                    r("upper-back", &format!("side-{side}-2")),
                ],
                right,
            ),
            false,
            false,
        );
        let dart = |d: &mut Draft, id: String, piece: &str, base: &str| {
            let (a, b) = (format!("{base}-{side}-a"), format!("{base}-{side}-b"));
            d.sews.push(Sew {
                id,
                a: vec![r(piece, if right { &a } else { &b })],
                b: vec![r(piece, if right { &b } else { &a })],
                reverse_b: true,
                ease: false,
            });
        };
        dart(
            d,
            format!("shoulder-dart-{side}"),
            "upper-back",
            "shoulder-dart",
        );
        dart(d, format!("bust-dart-{side}"), "upper-front", "bust-dart");
        if darts[0] > 0.004 {
            dart(d, format!("ub-dart-front-{side}"), "upper-front", "ub-dart");
        }
        if darts[1] > 0.004 {
            dart(d, format!("ub-dart-back-{side}"), "upper-back", "ub-dart");
        }
        // The empire seams: the bodice's two lengths run side to centre in its outline, the
        // skirt's centre to side.
        for part in ["front", "back"] {
            d.sew(
                &format!("empire-{part}-{side}"),
                fwd(
                    vec![
                        r(&format!("upper-{part}"), &format!("ub-{side}")),
                        r(&format!("upper-{part}"), &format!("ub-{side}-2")),
                    ],
                    right,
                ),
                fwd(
                    vec![
                        r(&format!("skirt-{part}"), &format!("top-{side}")),
                        r(&format!("skirt-{part}"), &format!("top-{side}-2")),
                    ],
                    right,
                ),
                true,
                false,
            );
        }
        d.sew(
            &format!("skirt-side-{side}"),
            vec![r("skirt-front", &format!("side-{side}"))],
            vec![r("skirt-back", &format!("side-{side}"))],
            false,
            false,
        );
    }
    // Closed by a zip in the left side seam, drawn on the front's edge.
    d.zippers.push(r("upper-front", "side-left-2"));
    d.zippers.push(r("skirt-front", "side-left"));
    d.built.push("round neckline".into());
    if spec.straps == Straps::Sleeveless {
        d.built.push("sleeveless".into());
    } else {
        let hosts = |side: &str, front: bool| {
            (
                if front { "upper-front" } else { "upper-back" }.to_owned(),
                format!("armhole-{side}"),
            )
        };
        sleeves(
            d,
            spec,
            body,
            vertices,
            &t.front_scye,
            &t.back_scye,
            y_s,
            &hosts,
            f.fit.upper_arm,
        )?;
    }
    d.built.push(format!(
        "empire-line dress on the bodice block: the bodice cut off {:.0} cm under the bust \
         point and fitted there to {:.0} cm with darts {:.0} and {:.0} mm wide, the skirt hung \
         from it flaring {:.0} cm at each side to the hem, zipped in the left side seam",
        EMPIRE_UNDER_BUST * s * 100.,
        under * 100.,
        darts[0] * 1000.,
        darts[1] * 1000.,
        flare * 100.
    ));
    Ok(())
}

/// The bias-cut slip's bra-top: its top edge this far over the bust point at the centre front
/// and at the straps' roots, metres on a 1.75 m body (Armstrong's princess bra top a quarter
/// inch above the 3 in. bust arc).
const SLIP_TOP: f64 = 0.045;
/// The bra-top's side seam starts this far under the scye line, metres.
const SLIP_SIDE_TOP: f64 = 0.01;
/// The straps' width, metres (the engine's spaghetti straps).
const SLIP_STRAP: f64 = 0.02;
/// The back band's depth at the centre back, metres on a 1.75 m body.
const SLIP_BAND_DEPTH: f64 = 0.06;
/// How far above the shoulder line's middle the straps' ends meet, metres. The straps do
/// not set where the dress rests (2 cm shorter at each end it rested 1.3 cm lower): it hangs
/// on its under-bust seam.
const SLIP_STRAP_RISE: f64 = 0.03;
/// The skirt's ease at the hip, metres: the bias clings, Armstrong's slinky skirt is drafted
/// to the hip and let out after the bias has stretched.
const SLIP_HIP_EASE: f64 = 0.02;
/// Added to the block's waist darts before they are quartered for the hem's flare
/// (Armstrong's 1 in.), metres on a 1.75 m body.
const SLIP_FLARE_EXTRA: f64 = 0.025;
/// A bra-top's dart under the bust is at most this wide, metres.
const SLIP_DART_MAX: f64 = 0.06;

/// The width `d` of a dart centred on `x` at `y` between the edge's ends `a` and `b` that
/// leaves the sewn edge as long as `target`: the two lengths from each end to the dart leg
/// on its side.
fn dart_for(a: DVec2, b: DVec2, x: f64, y: f64, target: f64) -> f64 {
    let sewn = |d: f64| dart_sewn(a, b, x, y, d);
    if sewn(0.) <= target {
        return 0.;
    }
    let (mut lo, mut hi) = (0., SLIP_DART_MAX);
    if sewn(hi) > target {
        return hi;
    }
    for _ in 0..40 {
        let mid = (lo + hi) / 2.;
        if sewn(mid) > target {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    (lo + hi) / 2.
}

/// The sewn length of an edge from `a` to `b` with a dart `d` wide centred on `x` at `y`:
/// each end to the dart leg on its side.
fn dart_sewn(a: DVec2, b: DVec2, x: f64, y: f64, d: f64) -> f64 {
    let toward = |p: DVec2| DVec2::new(x + (d / 2.).copysign(p.x - x), y);
    a.distance(toward(a)) + toward(b).distance(b)
}

/// The bias-cut slip dress on the block's frame: a bra-top with spaghetti straps, its bust
/// dart closed under the bust, over a skirt cut on the true bias hung from the under-bust
/// seam, flaring from the hip to `hem` (metres above the floor's origin); zipped in the left
/// side seam.
pub(super) fn slip(
    d: &mut Draft,
    spec: &GarmentSpec,
    body: &Body,
    b: &Block,
    hem: f64,
) -> Result<(), String> {
    let strapless = match spec.straps {
        Straps::Spaghetti => false,
        Straps::Strapless => true,
        _ => {
            return Err(
                "The bias slip has spaghetti straps or none (straps: spaghetti or strapless)"
                    .into(),
            );
        }
    };
    if spec.neckline != Neckline::Round || spec.neckline_depth_cm.is_some() {
        return Err("The bias slip keeps its bra-top's edge: leave neckline out".into());
    }
    let fit = fitting::resolve(spec, body)?
        .with_fullness(false)
        .sleeved(false);
    fit.note(
        d,
        Applies {
            bust: true,
            ..Applies::default()
        },
    );
    let f = frame(body, b, fit)?;
    let s = body.scale();
    let (y_w, y_s, bp) = (f.y_w, f.y_s, f.bust_point);
    let [dip, dip_cb] = EMPIRE_DIPS.map(|k| k * s);
    let y_e = (bp.y + EMPIRE_UNDER_BUST * s).min(y_w - 0.02 - dip_cb);
    if y_e < bp.y + 0.01 {
        return Err(format!(
            "This avatar's waist is too close to its bust for a bra-top ({:.0} cm under the \
             bust point)",
            (y_w - bp.y) * 100.
        ));
    }
    let (y_cf, y_side, y_cb) = (y_e + dip, y_e + dip, y_e + dip_cb);
    let y_hip = y_w + (body.waist_y - body.hip_y).max(0.10 * s);
    let y_hem = y_w + (body.waist_y - hem);
    if y_hem < y_hip + 0.05 {
        return Err("The slip reaches at least 5 cm below the hip".into());
    }
    if hem < body.floor_y + 0.005 {
        return Err("The slip would reach below the floor".into());
    }
    let t = tops(&f, body);
    // The under-bust: the body's girth there and its ease, shared as the bust's widths are.
    let under = body.girth_at(body.shoulder_y - y_e) + EMPIRE_UNDER_EASE;
    let t_e = ((y_e - y_s) / (y_w - y_s)).clamp(0., 1.);
    let mut side_in = f.side_in * t_e + EMPIRE_SIDE_IN * s;
    let targets = [
        under / 2. * (f.w_front / f.half),
        under / 2. * (f.w_back / f.half),
    ];
    let (x_p, x_b) = (f.x_front_dart, f.x_back_dart);
    let w = SLIP_STRAP;
    let at = |p: DVec2, name: &str| Seg {
        at: p,
        name: name.into(),
        bend: None,
    };
    // The front: the straps' roots over the bust point, the shoulder line's middle; the
    // side region turned outward about the bust point by the block's bust dart, which so
    // closes under the bust (Armstrong: every dart but the one under the bust closed).
    let top_f = bp.y - SLIP_TOP * s;
    let neck_f = t
        .front
        .iter()
        .find(|g| g.name == "shoulder-right")
        .unwrap()
        .at;
    let tip_f = {
        let m = &f.m;
        let y_top = neck_f.y;
        DVec2::new(
            neck_f.x
                + (m.shoulder * m.shoulder - (0.015 - y_top).powi(2))
                    .max(0.)
                    .sqrt(),
            0.015,
        )
    };
    // The straps' ends meet above the shoulder's slope, not on it: on it, a strap end pulled
    // across from the far side of the body caught under the shoulder and rested 15 cm short.
    let shoulder_at = |neck: DVec2, tip: DVec2| {
        let x = (neck.x + tip.x) / 2.;
        DVec2::new(x, neck.y + (tip.y - neck.y) * 0.5 - SLIP_STRAP_RISE)
    };
    let st_f = shoulder_at(neck_f, tip_f);
    let dart_point = bp - DVec2::new(0., DART_SHORT_OF_BUST);
    let theta = f.m.dart / neck_f.distance(dart_point);
    let turn = glam::DMat2::from_angle(-theta);
    let turned = |p: DVec2| bp + turn * (p - bp);
    let cf_e = DVec2::new(0., y_cf);
    let cb_e = DVec2::new(0., y_cb);
    // What a dart as wide as the cap leaves over the target on each piece is taken in at
    // the side seams, the same on both so they stay congruent, and the darts solved again.
    let over = |side_in: f64| {
        let e_s = turned(DVec2::new(f.w_front - side_in, y_side));
        let e_sb = DVec2::new(f.w_back - side_in, y_side);
        let sewn = |a: DVec2, b: DVec2, x: f64, y: f64| dart_sewn(a, b, x, y, SLIP_DART_MAX);
        (sewn(e_s, cf_e, x_p, y_e) - targets[0]).max(sewn(e_sb, cb_e, x_b, y_side) - targets[1])
    };
    let extra_in = over(side_in).max(0.);
    side_in += extra_in;
    let side_top_f = turned(DVec2::new(
        f.w_front - STRAPLESS_TOP_IN,
        y_s + SLIP_SIDE_TOP,
    ));
    let e_s = turned(DVec2::new(f.w_front - side_in, y_side));
    let d_f = dart_for(e_s, cf_e, x_p, y_e, targets[0]);
    let (fa, fb) = (
        DVec2::new(x_p - d_f / 2., y_e),
        DVec2::new(x_p + d_f / 2., y_e),
    );
    let mut front = vec![curved(
        DVec2::new(0., top_f),
        "top-right",
        DVec2::new(0.4 * (x_p - w / 2.), top_f),
        DVec2::new(0.7 * (x_p - w / 2.), top_f),
    )];
    if strapless {
        front.push(at(DVec2::new(x_p, top_f), "top-right-2"));
    } else {
        front.push(at(DVec2::new(x_p - w / 2., top_f), "strap-right-inner"));
        front.push(at(DVec2::new(st_f.x - w / 2., st_f.y), "shoulder-right"));
        front.push(at(DVec2::new(st_f.x + w / 2., st_f.y), "strap-right-outer"));
        front.push(at(DVec2::new(x_p + w / 2., top_f), "underarm-right"));
    }
    front.push(at(side_top_f, "side-right"));
    front.push(at(e_s, "ub-right"));
    if d_f > 0.004 {
        front.push(at(fb, "ub-dart-right-a"));
        front.push(at(dart_point, "ub-dart-right-b"));
        front.push(at(fa, "ub-right-2"));
    } else {
        front.push(at(DVec2::new(x_p, y_e), "ub-right-2"));
    }
    let bra_front = symmetric(front, cf_e);
    // The back: a band, its top rising from the centre back to the straps' roots and the
    // underarm, a dart under each shoulder blade.
    let neck_b = t
        .back
        .iter()
        .find(|g| g.name == "shoulder-right")
        .unwrap()
        .at;
    let tip_b = {
        let m = &f.m;
        let y10 = BACK_NECK_RISE + m.scye_depth / 5. - 0.007;
        let back_shoulder = m.shoulder + BACK_SHOULDER_DART.0;
        DVec2::new(
            neck_b.x + (back_shoulder * back_shoulder - y10 * y10).max(0.).sqrt(),
            y10,
        )
    };
    let st_b = shoulder_at(neck_b, tip_b);
    let root_b = DVec2::new(st_b.x - 0.01, y_s - 0.01);
    let top_cb = y_cb - SLIP_BAND_DEPTH * s;
    let side_top_b = DVec2::new(f.w_back - STRAPLESS_TOP_IN, y_s + SLIP_SIDE_TOP);
    let e_sb = DVec2::new(f.w_back - side_in, y_side);
    let d_b = dart_for(e_sb, cb_e, x_b, y_side, targets[1]);
    let (ba, bb) = (
        DVec2::new(x_b - d_b / 2., y_side),
        DVec2::new(x_b + d_b / 2., y_side),
    );
    let mut back = Vec::new();
    if strapless {
        back.push(curved(
            DVec2::new(0., top_cb),
            "top-right",
            DVec2::new(0.5 * side_top_b.x, top_cb),
            DVec2::new(
                0.8 * side_top_b.x,
                side_top_b.y + 0.3 * (top_cb - side_top_b.y),
            ),
        ));
    } else {
        let inner = DVec2::new(root_b.x - w / 2., root_b.y);
        back.push(curved(
            DVec2::new(0., top_cb),
            "top-right",
            DVec2::new(0.5 * inner.x, top_cb),
            DVec2::new(0.8 * inner.x, inner.y + 0.3 * (top_cb - inner.y)),
        ));
        back.push(at(inner, "strap-right-inner"));
        back.push(at(DVec2::new(st_b.x - w / 2., st_b.y), "shoulder-right"));
        back.push(at(DVec2::new(st_b.x + w / 2., st_b.y), "strap-right-outer"));
        back.push(at(
            DVec2::new(root_b.x + w / 2., root_b.y),
            "underarm-right",
        ));
    }
    back.push(at(side_top_b, "side-right"));
    back.push(at(e_sb, "ub-right"));
    if d_b > 0.004 {
        back.push(at(bb, "ub-dart-right-a"));
        back.push(at(DVec2::new(x_b, y_side - 0.06 * s), "ub-dart-right-b"));
        back.push(at(ba, "ub-right-2"));
    } else {
        back.push(at(DVec2::new(x_b, y_side), "ub-right-2"));
    }
    let bra_back = symmetric(back, cb_e);
    // The skirts, on the true bias: their tops the under-bust line with the darts closed,
    // straight down to the hip, let out to it equally on both pieces, then straight to the
    // hem, flaring by Armstrong's rule (the darts' intake and an inch, quartered at the hip
    // and doubled at the hem).
    // The skirts' tops: the first length to the dart, the second as long as the bra's
    // from the dart to the side, ending on the under-bust line's side level on both pieces
    // (the front's turned side ends a little above it), so the side seams are congruent.
    let p1 = fa;
    let second = |p1: DVec2, len: f64| {
        DVec2::new(
            p1.x + (len * len - (y_side - p1.y).powi(2)).max(0.).sqrt(),
            y_side,
        )
    };
    let p2 = second(p1, e_s.distance(fb));
    let p1b = ba;
    let p2b = second(p1b, e_sb.distance(bb));
    let hip_half = (body.hip + SLIP_HIP_EASE) / 2.;
    let let_out = ((hip_half - (p2.x + p2b.x)) / 2.).max(0.);
    let hip_f = DVec2::new(p2.x + let_out, y_hip);
    let hip_b = DVec2::new(p2b.x + let_out, y_hip);
    let intake = f.front_dart + f.back_dart + SLIP_FLARE_EXTRA * s;
    let mut flare = intake / 2.;
    let legs = body.legs_quarter(hem);
    let short = legs - (hip_f.x + flare).min(hip_b.x + flare);
    if short > 0. {
        flare += short;
        d.notes.push(format!(
            "The hem was widened to {:.0} cm round to clear the avatar's stance",
            (hip_f.x + hip_b.x + 2. * flare) * 200.
        ));
    }
    let skirt = |top: DVec2, p1: DVec2, p2: DVec2, hip: DVec2| {
        symmetric(
            vec![
                at(top, "top-right"),
                at(p1, "top-right-2"),
                at(p2, "side-right"),
                at(hip, "side-right-2"),
                at(DVec2::new(hip.x + flare, y_hem), "hem-right"),
            ],
            DVec2::new(0., y_hem),
        )
    };
    let skirt_front = skirt(cf_e, p1, p2, hip_f);
    let skirt_back = skirt(cb_e, p1b, p2b, hip_b);
    let (front_z, back_z) = bodice_z(body, spec);
    let origin = |x: f64, z: f64| DVec3::new(x, body.shoulder_y, z);
    d.pieces.push(Piece::new(
        "bra-front",
        "bra-top front",
        bra_front,
        origin(0., front_z),
    ));
    let mut sk = Piece::new(
        "skirt-front",
        "skirt front",
        skirt_front,
        origin(0., front_z + LAYER_GAP),
    );
    sk.grain = 45.;
    d.pieces.push(sk);
    d.pieces.push(Piece::new(
        "bra-back",
        "bra-top back",
        bra_back,
        origin(0., back_z),
    ));
    let mut sk = Piece::new(
        "skirt-back",
        "skirt back",
        skirt_back,
        origin(0., back_z - LAYER_GAP),
    );
    sk.grain = 45.;
    d.pieces.push(sk);
    let r = |p: &str, e: &str| (p.to_owned(), e.to_owned());
    let fwd = |v: Vec<(String, String)>, forward: bool| -> Vec<(String, String)> {
        if forward {
            v
        } else {
            v.into_iter().rev().collect()
        }
    };
    for side in ["right", "left"] {
        let right = side == "right";
        if !strapless {
            // The straps' ends meet as the block's shoulders do, not crossed: sewn crossed,
            // the left strap locked 15 cm open.
            d.sew(
                &format!("shoulder-{side}"),
                vec![r("bra-front", &format!("shoulder-{side}"))],
                vec![r("bra-back", &format!("shoulder-{side}"))],
                false,
                false,
            );
        }
        d.sew(
            &format!("side-{side}"),
            vec![r("bra-front", &format!("side-{side}"))],
            vec![r("bra-back", &format!("side-{side}"))],
            false,
            false,
        );
        let dart = |d: &mut Draft, id: String, piece: &str| {
            let (a, b) = (format!("ub-dart-{side}-a"), format!("ub-dart-{side}-b"));
            d.sews.push(Sew {
                id,
                a: vec![r(piece, if right { &a } else { &b })],
                b: vec![r(piece, if right { &b } else { &a })],
                reverse_b: true,
                ease: false,
            });
        };
        if d_f > 0.004 {
            dart(d, format!("ub-dart-front-{side}"), "bra-front");
        }
        if d_b > 0.004 {
            dart(d, format!("ub-dart-back-{side}"), "bra-back");
        }
        for part in ["front", "back"] {
            d.sew(
                &format!("empire-{part}-{side}"),
                fwd(
                    vec![
                        r(&format!("bra-{part}"), &format!("ub-{side}")),
                        r(&format!("bra-{part}"), &format!("ub-{side}-2")),
                    ],
                    right,
                ),
                fwd(
                    vec![
                        r(&format!("skirt-{part}"), &format!("top-{side}")),
                        r(&format!("skirt-{part}"), &format!("top-{side}-2")),
                    ],
                    right,
                ),
                true,
                false,
            );
        }
        d.sew(
            &format!("skirt-side-{side}"),
            fwd(
                vec![
                    r("skirt-front", &format!("side-{side}")),
                    r("skirt-front", &format!("side-{side}-2")),
                ],
                right,
            ),
            fwd(
                vec![
                    r("skirt-back", &format!("side-{side}")),
                    r("skirt-back", &format!("side-{side}-2")),
                ],
                right,
            ),
            false,
            false,
        );
    }
    d.zippers.push(r("bra-front", "side-left"));
    d.zippers.push(r("skirt-front", "side-left"));
    d.built.push(
        if strapless {
            "strapless"
        } else {
            "spaghetti straps"
        }
        .into(),
    );
    d.built.push(format!(
        "bias-cut slip dress on the bodice block: a bra-top {:.1} cm over the bust point with \
         its bust dart closed under the bust ({:.0} mm wide, {:.0} behind), a skirt cut on the \
         true bias hung from the under-bust seam at {:.0} cm, let out {:.1} cm a side to the \
         hip and flaring {:.1} cm at each side seam edge to a {:.2} m hem, zipped in the left \
         side seam",
        SLIP_TOP * s * 100.,
        d_f * 1000.,
        d_b * 1000.,
        under * 100.,
        let_out * 100.,
        flare * 100.,
        (hip_f.x + hip_b.x + 2. * flare) * 2.
    ));
    d.notes.push(format!(
        "Bias slip: the side region turned {:.1}° about the bust point to close the bust dart \
         under the bust; the side seams take in {:.1} cm at the under-bust line ({:.1} of it \
         what the darts could not); the skirts' grain at 45°",
        theta.to_degrees(),
        side_in * 100.,
        extra_in * 100.
    ));
    Ok(())
}
