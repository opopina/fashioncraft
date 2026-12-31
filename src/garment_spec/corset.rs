//! Corsets and stays: historical blocks drafted from the avatar's own measurements.
//!
//! The blocks follow the method of Mandy Barrington, *Stays and Corsets: Historical Patterns
//! Translated for the Modern Body* (Focal Press, 2016) and *Volume 2* (Routledge, 2019): the
//! corset is cut from gores, each as wide at the bust, waist and hip lines as its share of the
//! body's girth there *taken in* (a corset is smaller than the body it reshapes), sewn edge to
//! edge round the torso with the front closed by a busk and the back left open for lacing.
//! Nothing is copied from the books: the gore widths are held as shares of the reduced girth
//! (the books give them as centimetres for each size, and the shares hold to a percent or so
//! across every size), and the geometry is drafted here from the avatar.
//!
//! How a gore gets its shape. The gores of a half are laid out from the centre back to the
//! centre front on a frame as wide as the widest half-girth (the hip, usually): the back gore
//! against the centre back, the front gore against the centre front, the others centred on
//! their own vertical lines, evenly placed between. Each is a wedge, narrow at the waist and
//! wide at the bust and hip, so neighbouring gores do not touch in the flat: their edges are
//! different lines of the same length (the shorter is lengthened at its top and bottom corners,
//! as the books "transfer" a measurement from one panel to the next). Sewn, two edges that bow
//! opposite ways make a seam curved in space, and the corset its three-dimensional shape: the
//! same trick as a cup made from gores.
//!
//! Every gore is interfaced (strengthened cloth stands in for the bones or cording), starts bent
//! round the body on one elliptical ring from the centre back round to the centre front, and
//! carries its bone channel and waist line as internal lines. The back is laced shut with a cord
//! through eyelets down the centre back (`crate::garment::lacing`), so the corset is a closed
//! tube (without it the bent start flattens out and slides off the body). The avatar does not
//! compress, so a corset cut to its reduction closes only on an avatar reshaped to the corseted
//! girths; `waist_reduction_cm: 0` cuts it to the body's own waist instead.
//!
//! The blocks differ in where they measure (the bust or under it; the lower mid-hip, the high
//! mid-hip or the hip line), in how each gore sits about its guide line, and in where each
//! gore's corners lie above and below the rows: a [`Style`] holds all of that, and the gores are
//! built the same way from it. Where a top or bottom corner lies inside the rows (the 1905's
//! plunge front, the 1915's short front) the row corner is left out of the outline.
use super::bodysuit::STRETCH_EASE;
use super::outerwear::sew_flat;
use super::underwear::{Hung, bottom, samples_at};
use super::{
    Body, BriefStyle, CorsetStyle, Draft, GarmentSpec, LegCut, Piece, Pouch, curved, mirror_path,
    seg,
};
use crate::avatar::MeshCollider;
use crate::garment::domain::InternalLine;
use crate::garment::lacing::Lacing;
use crate::garment::template::{PanelWrap, TackPoint};
use glam::{DVec2, DVec3};
use std::f64::consts::PI;

/// How far of the way from the waist line down to the hip line the gores' hip widths are set
/// at: the books' "lower mid-hip line", three quarters of the way.
const HIP_ROW: f64 = 0.75;
/// A corset's top edge rides just over the bust, and under the armpit the arm hangs close
/// beside the torso, so equalising an edge may not raise a top corner higher than this above
/// the bust (or above where the block itself put it): what it would add above that goes to
/// the bottom corner instead.
pub(super) const TOP_MOST: f64 = 0.02;
/// How much the top and bottom edges bow, metres.
pub(super) const EDGE_BOW: f64 = 0.004;
/// How far from the centre back or centre front a top corner may stand above the underarm
/// (the body is clear of the arms there), and how far under the arm the tops are kept
/// elsewhere, on a 1.75 m body.
pub(super) const SIDE_TOP_REACH: f64 = 0.06;
pub(super) const SIDE_TOP_UNDER: f64 = 0.01;
/// How far over the bust a top corner at the side may be set (equalising may still raise it
/// to [`TOP_MOST`]): the armpit gap beside the torso is a few millimetres wide, so a side cut
/// 2 cm over the bust (the 1915's) could not start clear of the arm.
pub(super) const SIDE_TOP_OVER_BUST: f64 = 0.01;
/// How far apart, in depth, the rings neighbouring gores and the two halves start on, metres.
pub(super) const LAYER_GAP: f64 = 0.012;
/// How far apart the lacing's eyelets are down the centre back, and how far in from the top and
/// bottom edges the first and last lie, on a 1.75 m body.
pub(super) const LACING_SPACING: f64 = 0.025;
const LACING_END: f64 = 0.03;
/// Stiffness of the lacing cord, N/m per stretch: stiffer than a new lace's, as a corset's
/// cord holds the back shut against a body the corset is cut smaller than (see
/// `docs/garment-spec.md`, Corsets).
pub(super) const LACE_STIFFNESS: f64 = 5000.;
/// How wide a bone channel is, and how far in from the centre lines the first runs.
pub(super) const CHANNEL: f64 = 0.007;
pub(super) const EYELET_CHANNEL: f64 = 0.01;
/// How far from the avatar's torso a wrapped gore starts, metres: the upper arm hangs beside
/// a corset's top corners, so the ring cannot be wide enough to start 2 cm from everything.
const CLEARANCE: f64 = 0.008;
/// How far beside the torso the ring's sides are, metres: no more than a corset's top corners
/// can spare under the arms, and more than the solver's contact radius.
const SIDE_CLEARANCE: f64 = 0.004;
/// Avatar vertices no further from the centre line than this, on a 1.75 m body, are the torso's.
const TORSO_REACH: f64 = 0.2;
/// An upper arm's radius, on a 1.75 m body: where its inner surface lies beside the torso.
const ARM_RADIUS: f64 = 0.055;
/// How far inside the upper arm's inner surface the ring's sides stay, on a 1.75 m body.
const ARM_CLEARANCE: f64 = 0.005;
/// How far the arm's inner surface must lie outside the torso's side, on a 1.75 m body, for
/// a side seam's top to start there: the base ring's clearance, two outer rings' gaps (a
/// gusset over its slit) and the clearance beyond them.
const ARM_ROOM: f64 = 0.035;
/// How far off the avatar's surface every point of a start is, metres, measured exactly:
/// the armpit gap is a few millimetres wide, so no more than this is asked.
const START_CLEARANCE: f64 = 0.004;
/// How far behind the back the ring starts per metre of its depth, beyond the clearance: an
/// ellipse curves forward along the back faster than a flat back does.
const BACK_SHEAR: f64 = 0.12;

/// Where a block measures its gores on the body: a line's height and the girth laid on it.
/// The books draft on a basic block whose lines lie at set shares of the body's heights; the
/// avatar's own stations stand in for them.
#[derive(Clone, Copy, PartialEq)]
enum Row {
    /// The fullest bust (the books' point-to-point line), the bust girth.
    Bust,
    /// Halfway from the bust down to the waist (the books' under-bust line), the torso's girth
    /// there: the riding corset is cut under the bust.
    UnderBust,
    /// Three quarters of the way from the waist down to the hip (the books' lower mid-hip
    /// line), the hip girth laid there.
    LowerMidHip,
    /// 2 cm above halfway from the waist to the hip (the books' high mid-hip line), the
    /// torso's girth halfway (their mid-hip measurement).
    HighMidHip,
    /// The hip line, the hip girth.
    Hip,
}

impl Row {
    fn y(self, body: &Body) -> f64 {
        let s = body.scale();
        let drop = body.waist_y - body.hip_y;
        match self {
            Row::Bust => body.bust_y,
            Row::UnderBust => (body.bust_y + body.waist_y) / 2.,
            Row::LowerMidHip => body.waist_y - HIP_ROW * drop,
            Row::HighMidHip => body.waist_y - drop / 2. + 0.02 * s,
            Row::Hip => body.hip_y,
        }
    }
    fn girth(self, body: &Body) -> f64 {
        match self {
            Row::Bust => body.bust,
            Row::UnderBust => body.girth_at(self.y(body)),
            Row::LowerMidHip | Row::Hip => body.hip,
            Row::HighMidHip => body.girth_at((body.waist_y + body.hip_y) / 2.),
        }
    }
}

/// Where a gore's top or bottom corner lies: a base line and so many centimetres beyond it
/// (up for a top corner, down for a bottom one), on a 1.75 m body. The corner lies on its
/// edge's line through the waist and the measurement row, at that height.
#[derive(Clone, Copy)]
struct At(Base, f64);

#[derive(Clone, Copy)]
enum Base {
    /// The gore's own measurement row: the top row for a top corner, the hip row for a bottom.
    Row,
    /// A top corner: so far up from the top row toward the bust line, as a share (1 is the
    /// bust line); a bottom corner: so far down from the hip row toward the hip line.
    Toward(f64),
    /// A top corner: so far above the waist, as a share of the waist to the top row (a plunge
    /// front's low centre).
    AboveWaist(f64),
    /// A top corner: so far from the bust line up toward the underarm, as a share (the books'
    /// bust line of the basic block lies at the underarm, their point-to-point line at the
    /// bust; a high back reaches toward the across-chest line above it).
    TowardUnderarm(f64),
    /// A bottom corner: so far down from the waist as a share of the waist-to-hip drop (the
    /// books' mid-hip and lower mid-hip lines on a block whose hip row is the hip line).
    WaistToHip(f64),
    /// A bottom corner: so far below the hip line, as a share of the waist-to-hip drop (the
    /// 1915's skirt reaches a whole drop below the hip, the books' "above knee line").
    BelowHip(f64),
}

const ROW: At = At(Base::Row, 0.);

/// A historical block: its gores' widths at its top, waist and hip rows as shares of the half
/// reduced girth there (centre back to centre front), what it takes off the body, where each
/// gore sits about its guide line and where its corners lie.
struct Style {
    /// Its name, as the answer gives it.
    name: &'static str,
    /// The gores of one half.
    gores: usize,
    /// The top row and the hip row; the waist lies between.
    rows: [Row; 2],
    bust: &'static [f64],
    waist: &'static [f64],
    hip: &'static [f64],
    /// Taken off the body's top-row, waist and hip-row girths, on a 1.75 m body.
    reduction: [f64; 3],
    /// What the top row's half girth is short by at the centre front, on a 1.75 m body: a
    /// plunge front's gap between the fronts.
    front_gap: f64,
    /// Each gore's share of its width lying toward the centre back of its guide line, at the
    /// top row, the waist and the hip row (the books distribute a width "two-thirds to the left
    /// of line A"); the end gores lie against their centre lines whatever this says.
    lean: &'static [[f64; 3]],
    /// Each gore's top corners, `[back, front]`.
    top: &'static [[At; 2]],
    /// Each gore's bottom corners, `[back, front]`.
    bottom: &'static [[At; 2]],
    /// The front seam (the last two gores') is sewn only down to the waist: a slit lets the
    /// wearer of a deep-skirted corset walk (the block's runs to just above the hip).
    front_slit: bool,
    /// What the books say of the garment, in a line.
    description: &'static str,
    /// What the block has that is not built (straps tied across the arms), in a line.
    not_built: Option<&'static str>,
}

const CORSET_1860: Style = Style {
    name: "1860 closed-front corset",
    gores: 5,
    rows: [Row::Bust, Row::LowerMidHip],
    bust: &[0.197, 0.188, 0.177, 0.23, 0.208],
    waist: &[0.263, 0.216, 0.195, 0.137, 0.188],
    hip: &[0.263, 0.274, 0.244, 0.091, 0.127],
    reduction: [0.02, 0.05, 0.02],
    front_gap: 0.,
    lean: &[[0.5; 3]; 5],
    top: &[[At(Base::Row, 0.5); 2]; 5],
    bottom: &[
        [At(Base::Toward(0.4), 0.); 2],
        [At(Base::Toward(0.), 0.); 2],
        [At(Base::Toward(0.1), 0.); 2],
        [At(Base::Toward(0.45), 0.); 2],
        [At(Base::Toward(0.65), 0.), At(Base::Toward(1.), 0.)],
    ],
    front_slit: false,
    description: "ten panels, closed at the front by a wooden busk and laced at the back, its \
                  front longer than its back",
    not_built: None,
};

/// The 1830–45 buff corded corset (Volume 2): four panels a side, corded rather than boned,
/// its back cut high toward the across-chest line with straps tied at the front across the
/// tops of the arms, for the wide necklines of the period.
const CORSET_1830: Style = Style {
    name: "1830–45 corded corset",
    gores: 4,
    rows: [Row::Bust, Row::LowerMidHip],
    bust: &[0.3, 0.22, 0.25, 0.23],
    waist: &[0.349, 0.218, 0.201, 0.231],
    hip: &[0.312, 0.248, 0.242, 0.198],
    reduction: [0.02, 0.05, 0.],
    front_gap: 0.,
    lean: &[[0.5; 3], [0.5, 0., 0.5], [0.75, 1., 0.], [0.5; 3]],
    top: &[
        [
            At(Base::TowardUnderarm(1.), 3.5),
            At(Base::TowardUnderarm(0.9), 0.),
        ],
        [At(Base::TowardUnderarm(0.9), 0.), ROW],
        [ROW, At(Base::TowardUnderarm(1.), 5.)],
        [
            At(Base::TowardUnderarm(1.), 5.),
            At(Base::TowardUnderarm(1.), 3.5),
        ],
    ],
    bottom: &[
        [At(Base::Toward(0.5), 0.), At(Base::Row, 0.5)],
        [At(Base::Row, 0.5), At(Base::Row, 1.)],
        [At(Base::Row, 1.), At(Base::Row, 2.5)],
        [At(Base::Row, 2.5), At(Base::Toward(1.), -1.3)],
    ],
    front_slit: false,
    description: "eight panels, corded, long in the body with a high back for the wide \
                  necklines of its day, a busk at the front and laced at the back",
    not_built: Some("its straps, sewn inside the back and tied at the front across the arms"),
};

/// The 1890 riding corset (Volume 1): fourteen panels cut under the bust and high on the hip
/// for riding and sport, measured at the under-bust, waist and mid-hip.
const CORSET_1890_RIDING: Style = Style {
    name: "1890 riding corset",
    gores: 7,
    rows: [Row::UnderBust, Row::HighMidHip],
    bust: &[0.191, 0.128, 0.128, 0.133, 0.102, 0.128, 0.191],
    waist: &[0.203, 0.129, 0.136, 0.141, 0.113, 0.12, 0.158],
    hip: &[0.172, 0.127, 0.168, 0.173, 0.128, 0.122, 0.11],
    reduction: [0.02, 0.05, 0.],
    front_gap: 0.,
    lean: &[
        [0.5; 3],
        [0.5, 0.5, 0.667],
        [0.5; 3],
        [0.5; 3],
        [0.5, 0.5, 0.333],
        [0.5; 3],
        [0.5; 3],
    ],
    top: &[
        [At(Base::Toward(0.5), 0.), At(Base::Row, 1.)],
        [At(Base::Row, 1.), ROW],
        [ROW, At(Base::Row, 0.5)],
        [At(Base::Row, 0.5), At(Base::Row, 0.5)],
        [At(Base::Row, 0.5), ROW],
        [ROW, At(Base::Row, 1.5)],
        [At(Base::Row, 1.5), At(Base::Toward(1.), 0.)],
    ],
    bottom: &[
        [At(Base::Toward(0.5), 0.), At(Base::Row, 2.)],
        [At(Base::Row, 2.), ROW],
        [ROW, At(Base::Row, 0.5)],
        [At(Base::Row, 0.5), ROW],
        [ROW, At(Base::Row, 2.)],
        [At(Base::Row, 2.), At(Base::Row, 3.5)],
        [At(Base::Row, 3.5), At(Base::Toward(0.5), 0.)],
    ],
    front_slit: false,
    description: "fourteen panels cut under the bust and high on the hip, lightly boned, a \
                  split busk at the front and laced at the back: a corset for riding and sport",
    not_built: None,
};

/// The 1890 wasp-waist corset (Volume 1, Symington collection): fourteen panels shaped to an
/// hour-glass with a spoon busk, heavily boned and corded.
const CORSET_1890_WASP: Style = Style {
    name: "1890 wasp-waist corset",
    gores: 7,
    rows: [Row::Bust, Row::LowerMidHip],
    bust: &[0.159, 0.095, 0.213, 0.108, 0.17, 0.19, 0.066],
    waist: &[0.215, 0.125, 0.241, 0.115, 0.097, 0.097, 0.11],
    hip: &[0.221, 0.173, 0.293, 0.081, 0.066, 0.066, 0.099],
    reduction: [0.02, 0.05, 0.02],
    front_gap: 0.,
    lean: &[
        [0.5; 3],
        [0.667, 0.5, 0.5],
        [0.333, 0.5, 0.5],
        [0.5; 3],
        [0.5; 3],
        [0.5; 3],
        [0.5; 3],
    ],
    top: &[
        [
            At(Base::TowardUnderarm(1.), 0.),
            At(Base::TowardUnderarm(0.5), 0.),
        ],
        [At(Base::TowardUnderarm(0.5), 0.), At(Base::Row, 1.)],
        [At(Base::Row, 1.), At(Base::Row, 1.5)],
        [At(Base::Row, 1.5), At(Base::Row, 1.)],
        [At(Base::Row, 1.), At(Base::Row, 1.)],
        [At(Base::Row, 1.), ROW],
        [ROW, At(Base::Row, 1.)],
    ],
    bottom: &[
        [At(Base::Row, 1.5), At(Base::Row, 1.5)],
        [At(Base::Row, 1.5), At(Base::Row, 2.5)],
        [At(Base::Row, 2.5), At(Base::Row, 2.5)],
        [At(Base::Row, 2.5), ROW],
        [ROW, At(Base::Row, 1.)],
        [At(Base::Row, 1.), At(Base::Toward(0.5), 0.)],
        [At(Base::Toward(0.5), 0.), At(Base::Toward(1.), 0.)],
    ],
    front_slit: false,
    description: "fourteen panels shaped to an hour-glass, heavily boned and corded, with a \
                  spoon busk at the front and laced at the back",
    not_built: None,
};

/// The 1890 black cotton corset (Volume 2, Hereford): only eight panels, lightly boned, a
/// generic mid-to-late Victorian shape, its hips measured on the hip line itself.
const CORSET_1890_BLACK: Style = Style {
    name: "1890 black cotton corset",
    gores: 4,
    rows: [Row::Bust, Row::Hip],
    bust: &[0.248, 0.308, 0.217, 0.227],
    waist: &[0.316, 0.355, 0.161, 0.169],
    hip: &[0.335, 0.422, 0.123, 0.119],
    reduction: [0.02, 0.05, 0.],
    front_gap: 0.,
    lean: &[[0.5; 3], [0.8, 0.5, 0.4], [0.4, 0., 0.], [0.5; 3]],
    top: &[
        [At(Base::TowardUnderarm(0.5), 0.), At(Base::Row, 0.6)],
        [At(Base::Row, 0.6), At(Base::Row, 1.6)],
        [At(Base::Row, 1.6), At(Base::Row, 0.6)],
        [At(Base::Row, 0.6), At(Base::Row, 0.6)],
    ],
    bottom: &[
        [
            At(Base::WaistToHip(0.875), 0.),
            At(Base::WaistToHip(0.75), 0.6),
        ],
        [
            At(Base::WaistToHip(0.75), 0.6),
            At(Base::WaistToHip(0.75), 0.6),
        ],
        [
            At(Base::WaistToHip(0.75), 0.6),
            At(Base::WaistToHip(0.917), 0.),
        ],
        [
            At(Base::WaistToHip(0.917), 0.),
            At(Base::WaistToHip(1.), 0.),
        ],
    ],
    front_slit: false,
    description: "eight panels only, lightly boned, cinched at the waist, a busk at the front \
                  and laced at the back: a simple corset of the mid to late nineteenth century",
    not_built: None,
};

/// The 1890 Celebrated C.B. Bridal Corset (Volume 2, Hampshire): twelve panels, steam
/// moulded, a spoon busk, bust panels that give the effect of gussets.
const CORSET_1890_BRIDAL: Style = Style {
    name: "1890 C.B. bridal corset",
    gores: 6,
    rows: [Row::Bust, Row::LowerMidHip],
    bust: &[0.179, 0.154, 0.141, 0.141, 0.166, 0.219],
    waist: &[0.232, 0.168, 0.168, 0.151, 0.116, 0.164],
    hip: &[0.223, 0.212, 0.204, 0.161, 0.083, 0.115],
    reduction: [0.02, 0.05, 0.02],
    front_gap: 0.,
    lean: &[
        [0.5; 3],
        [0.5, 1., 0.833],
        [0.5, 1., 0.667],
        [0.5, 0., 0.],
        [0.5; 3],
        [0.5; 3],
    ],
    top: &[
        [At(Base::TowardUnderarm(1.), 1.5), At(Base::Row, 2.)],
        [At(Base::Row, 2.), ROW],
        [At(Base::Row, 0.7), ROW],
        [At(Base::Row, 0.7), ROW],
        [ROW, At(Base::TowardUnderarm(0.5), 0.)],
        [At(Base::TowardUnderarm(0.5), 0.), At(Base::Row, 0.5)],
    ],
    bottom: &[
        [ROW, At(Base::Row, 1.)],
        [At(Base::Row, 1.), At(Base::WaistToHip(0.625), 0.)],
        [At(Base::WaistToHip(0.625), 0.), At(Base::Row, 1.3)],
        [At(Base::Row, 1.3), ROW],
        [ROW, At(Base::Toward(0.333), 0.)],
        [At(Base::Toward(0.333), 0.), At(Base::Toward(0.667), 0.)],
    ],
    front_slit: false,
    description: "twelve panels, steam moulded to an hour-glass, with a spoon busk at the \
                  front and laced at the back",
    not_built: None,
};

/// The 1905 plunge front corset (Volume 2, Symington): eight panels, a short busk beginning
/// under the bust, the front dipping low in a V between the bust and the waist.
const CORSET_1905_PLUNGE: Style = Style {
    name: "1905 plunge front corset",
    gores: 4,
    rows: [Row::Bust, Row::LowerMidHip],
    bust: &[0.253, 0.501, 0.232, 0.],
    waist: &[0.182, 0.434, 0.266, 0.115],
    hip: &[0.192, 0.442, 0.202, 0.164],
    reduction: [0.02, 0.05, 0.02],
    front_gap: 0.02,
    lean: &[[0.5; 3], [0.5, 0.5, 0.6], [0., 1., 0.], [0.5; 3]],
    top: &[
        [At(Base::Row, 1.6), At(Base::Row, -1.)],
        [At(Base::Row, -1.), At(Base::Row, 0.5)],
        [At(Base::Row, 0.5), At(Base::AboveWaist(0.5), -1.)],
        [
            At(Base::AboveWaist(0.5), -1.),
            At(Base::AboveWaist(0.5), -1.),
        ],
    ],
    bottom: &[
        [
            At(Base::WaistToHip(0.5), 0.6),
            At(Base::WaistToHip(0.667), 0.),
        ],
        [At(Base::WaistToHip(0.667), 0.), At(Base::Row, -0.5)],
        [At(Base::Row, -0.5), At(Base::WaistToHip(0.625), 0.)],
        [At(Base::WaistToHip(0.625), 0.), At(Base::Toward(1.), -1.2)],
    ],
    front_slit: false,
    description: "eight panels that nip the waist, scoop over the hips and dip low at the \
                  front, with a short busk under the bust and laced at the back",
    not_built: None,
};

/// The 1915 deep skirted corset (Volume 2, Symington): fourteen panels, short above the waist
/// and reaching almost to the knees, its hips measured on the hip line, the front seam left
/// open below the hip.
const CORSET_1915_SKIRTED: Style = Style {
    name: "1915 deep skirted corset",
    gores: 7,
    rows: [Row::Bust, Row::Hip],
    bust: &[0.157, 0.138, 0.129, 0.098, 0.095, 0.135, 0.249],
    waist: &[0.183, 0.125, 0.145, 0.121, 0.116, 0.088, 0.222],
    hip: &[0.147, 0.135, 0.189, 0.189, 0.114, 0.063, 0.162],
    reduction: [0.03, 0.05, 0.],
    front_gap: 0.,
    lean: &[
        [0.5; 3],
        [0.4, 0.5, 0.5],
        [0.6, 0.5, 0.6],
        [0., 0., 0.333],
        [0.5; 3],
        [0.5; 3],
        [0.5; 3],
    ],
    top: &[
        [At(Base::Row, 1.5), At(Base::Row, 1.)],
        [At(Base::Row, 1.), At(Base::Row, 1.5)],
        [At(Base::Row, 1.5), At(Base::Row, 2.)],
        [At(Base::Row, 2.), At(Base::Row, 2.)],
        [At(Base::Row, 2.), At(Base::Row, 1.8)],
        [At(Base::Row, 1.8), At(Base::Row, 1.2)],
        [At(Base::Row, 1.2), At(Base::AboveWaist(0.75), 0.)],
    ],
    bottom: &[
        [At(Base::BelowHip(0.375), 0.), At(Base::BelowHip(0.583), 0.)],
        [At(Base::BelowHip(0.583), 0.), At(Base::BelowHip(1.), -1.5)],
        [At(Base::BelowHip(1.), -1.5), At(Base::BelowHip(1.), -2.5)],
        [At(Base::BelowHip(1.), -2.5), At(Base::BelowHip(0.583), 0.)],
        [At(Base::BelowHip(0.583), 0.), At(Base::BelowHip(0.167), 0.)],
        [At(Base::BelowHip(0.167), 0.), At(Base::Row, 5.)],
        [At(Base::Row, 5.), At(Base::WaistToHip(0.8), 0.)],
    ],
    // Sewn only to the waist the front seam gaped 3 cm and the skirt slid 8 cm: sewn whole.
    front_slit: false,
    description: "fourteen panels, short above the waist and skirted almost to the knees for \
                  the narrow skirts of its day, a busk at the front and laced at the back",
    not_built: Some("its six suspenders, and the front seam's slit below the hip"),
};

/// The waspie of Powell's *Lingerie Design* (2016): a wide belt from under the bust to the
/// high hip, about 15 cm deep, its four-panel princess sloper's side panels split in half (six
/// panels a side), boned beside the seams, laced at the centre back with a centimetre taken in
/// there; the powernet's stretch is taken out at the waist. Re-expressed on the gored engine:
/// the under-bust and high-mid-hip rows, even shares, the waist taken in as a corset's is.
const WASPIE: Style = Style {
    name: "waspie",
    gores: 6,
    rows: [Row::UnderBust, Row::HighMidHip],
    bust: &[0.18, 0.16, 0.16, 0.16, 0.16, 0.18],
    waist: &[0.18, 0.16, 0.16, 0.16, 0.16, 0.18],
    hip: &[0.18, 0.16, 0.16, 0.16, 0.16, 0.18],
    reduction: [0.02, 0.05, 0.02],
    front_gap: 0.,
    lean: &[[0.5; 3]; 6],
    top: &[[ROW; 2]; 6],
    bottom: &[[ROW; 2]; 6],
    front_slit: false,
    description: "a wide belt from under the bust to the high hip, twelve panels, boned beside \
                  the seams, closed at the front and laced at the back",
    not_built: Some("its garters, and a front opening in place of the busk"),
};

/// The S-bend corset of the Belle Époque after Powell's *Lingerie Design* (2016), drawn on
/// her four-panel princess sloper: a heart-shaped neckline over the bust, a centre-front panel
/// 3 cm wide at the waist, two bust panels shaped by darts, a side panel, two back panels and
/// a centre-back panel with 2.5 cm taken in at the waist, hip yokes under the side panels, the
/// hem a centimetre lower at the centre front and higher at the side. Re-expressed on the
/// gored engine: seven gores a side from the bust row to the hip, narrow at the front and
/// wide at the side and back, the front tops raised over the bust, the hem shaped; the hip
/// yokes and the bust panels' darts are not built. The book lets it be laced tighter than the
/// corsets' 5 cm.
const CORSET_1900_SBEND: Style = Style {
    name: "1900 S-bend corset",
    gores: 7,
    rows: [Row::Bust, Row::Hip],
    bust: &[0.19, 0.17, 0.18, 0.15, 0.12, 0.10, 0.09],
    waist: &[0.19, 0.16, 0.16, 0.15, 0.12, 0.11, 0.11],
    hip: &[0.20, 0.17, 0.19, 0.15, 0.11, 0.09, 0.09],
    reduction: [0.02, 0.05, 0.02],
    front_gap: 0.,
    lean: &[[0.5; 3]; 7],
    top: &[
        [At(Base::Row, 1.), At(Base::Row, 1.)],
        [At(Base::Row, 1.), At(Base::Row, 1.5)],
        [At(Base::Row, 1.5), At(Base::TowardUnderarm(0.3), 0.)],
        [
            At(Base::TowardUnderarm(0.3), 0.),
            At(Base::TowardUnderarm(0.4), 0.),
        ],
        [
            At(Base::TowardUnderarm(0.4), 0.),
            At(Base::TowardUnderarm(0.45), 0.),
        ],
        [
            At(Base::TowardUnderarm(0.45), 0.),
            At(Base::TowardUnderarm(0.4), 0.),
        ],
        [
            At(Base::TowardUnderarm(0.4), 0.),
            At(Base::TowardUnderarm(0.55), 0.),
        ],
    ],
    bottom: &[
        [At(Base::Row, 0.6), At(Base::Row, 0.)],
        [At(Base::Row, 0.), At(Base::Row, -1.)],
        [At(Base::Row, -1.), At(Base::Row, -1.)],
        [At(Base::Row, -1.), At(Base::Row, 0.)],
        [At(Base::Row, 0.), At(Base::Row, 0.5)],
        [At(Base::Row, 0.5), At(Base::Row, 1.)],
        [At(Base::Row, 1.), At(Base::Row, 1.)],
    ],
    front_slit: false,
    description: "fourteen panels from a neckline over the bust to the hip, narrow bust panels \
                  at the front and wide ones at the side and back, a busk at the front and \
                  laced at the back",
    not_built: Some("its hip yokes, the bust panels' darts and a tighter lacing"),
};

/// The S-bend corset lengthened into a dress (Powell): the panels run on from the hip line
/// to the hem with equal fullness added to each, here a whole waist-to-hip drop below the hip
/// along the gores' own lines.
const CORSET_1900_SBEND_DRESS: Style = Style {
    name: "1900 S-bend corset dress",
    gores: 7,
    rows: [Row::Bust, Row::Hip],
    bust: &[0.19, 0.17, 0.18, 0.15, 0.12, 0.10, 0.09],
    waist: &[0.19, 0.16, 0.16, 0.15, 0.12, 0.11, 0.11],
    hip: &[0.20, 0.17, 0.19, 0.15, 0.11, 0.09, 0.09],
    reduction: [0.02, 0.05, 0.02],
    front_gap: 0.,
    lean: &[[0.5; 3]; 7],
    top: &[
        [At(Base::Row, 1.), At(Base::Row, 1.)],
        [At(Base::Row, 1.), At(Base::Row, 1.5)],
        [At(Base::Row, 1.5), At(Base::TowardUnderarm(0.3), 0.)],
        [
            At(Base::TowardUnderarm(0.3), 0.),
            At(Base::TowardUnderarm(0.4), 0.),
        ],
        [
            At(Base::TowardUnderarm(0.4), 0.),
            At(Base::TowardUnderarm(0.45), 0.),
        ],
        [
            At(Base::TowardUnderarm(0.45), 0.),
            At(Base::TowardUnderarm(0.4), 0.),
        ],
        [
            At(Base::TowardUnderarm(0.4), 0.),
            At(Base::TowardUnderarm(0.55), 0.),
        ],
    ],
    bottom: &[[At(Base::BelowHip(1.), 0.); 2]; 7],
    front_slit: false,
    description: "the S-bend corset's fourteen panels run on below the hip into a dress, a \
                  busk at the front and laced at the back",
    not_built: Some("its hip yokes and the skirt's added fullness beyond the gores' own flare"),
};

fn style_of(style: CorsetStyle) -> &'static Style {
    match style {
        CorsetStyle::Corset1820 | CorsetStyle::Corset1875 => {
            unreachable!("a gusseted block is drafted by corset_gusset")
        }
        CorsetStyle::Stays1598
        | CorsetStyle::Stays1680
        | CorsetStyle::Stays1735
        | CorsetStyle::Stays1760Brocade
        | CorsetStyle::Stays1760Strapless
        | CorsetStyle::Stays1776
        | CorsetStyle::Stays1785
        | CorsetStyle::Stays1793 => unreachable!("stays are drafted by stays"),
        CorsetStyle::Corset1860 => &CORSET_1860,
        CorsetStyle::Corset1830 => &CORSET_1830,
        CorsetStyle::Corset1890Riding => &CORSET_1890_RIDING,
        CorsetStyle::Corset1890Wasp => &CORSET_1890_WASP,
        CorsetStyle::Corset1890Black => &CORSET_1890_BLACK,
        CorsetStyle::Corset1890Bridal => &CORSET_1890_BRIDAL,
        CorsetStyle::Corset1905Plunge => &CORSET_1905_PLUNGE,
        CorsetStyle::Corset1915Skirted => &CORSET_1915_SKIRTED,
        CorsetStyle::Waspie => &WASPIE,
        CorsetStyle::Corset1900Sbend | CorsetStyle::Corset1900SbendCrotch => &CORSET_1900_SBEND,
        CorsetStyle::Corset1900SbendDress => &CORSET_1900_SBEND_DRESS,
        CorsetStyle::CorsetShoulders => {
            unreachable!("the corset with shoulders is drafted by stays")
        }
    }
}

/// Every block, for the tests: the gored ones, the gusseted ones and the stays.
pub(super) const ALL: [CorsetStyle; 23] = [
    CorsetStyle::Corset1860,
    CorsetStyle::Corset1830,
    CorsetStyle::Corset1890Riding,
    CorsetStyle::Corset1890Wasp,
    CorsetStyle::Corset1890Black,
    CorsetStyle::Corset1890Bridal,
    CorsetStyle::Corset1905Plunge,
    CorsetStyle::Corset1915Skirted,
    CorsetStyle::Corset1820,
    CorsetStyle::Corset1875,
    CorsetStyle::Stays1598,
    CorsetStyle::Stays1680,
    CorsetStyle::Stays1735,
    CorsetStyle::Stays1760Brocade,
    CorsetStyle::Stays1760Strapless,
    CorsetStyle::Stays1776,
    CorsetStyle::Stays1785,
    CorsetStyle::Stays1793,
    CorsetStyle::Waspie,
    CorsetStyle::Corset1900Sbend,
    CorsetStyle::Corset1900SbendDress,
    CorsetStyle::Corset1900SbendCrotch,
    CorsetStyle::CorsetShoulders,
];

/// The block's name, as the answer gives it.
pub(super) fn name_of(style: CorsetStyle) -> &'static str {
    match style {
        CorsetStyle::Corset1820 | CorsetStyle::Corset1875 => super::corset_gusset::name_of(style),
        _ if super::stays::is_stays(style) => super::stays::name_of(style),
        _ => style_of(style).name,
    }
}

impl Style {
    /// Whether the shares of each row sum to one (the 1905's bust row to one less its front
    /// gap's share, so a little under) and every table has a gore's worth of entries: a table
    /// transcribed wrong does not.
    fn sane(&self) -> bool {
        let n = self.gores;
        let row_ok = |row: &[f64], low: f64| {
            let sum: f64 = row.iter().sum();
            row.len() == n && sum > low && sum < 1.005
        };
        row_ok(self.bust, if self.front_gap > 0. { 0.9 } else { 0.995 })
            && row_ok(self.waist, 0.995)
            && row_ok(self.hip, 0.995)
            && self.lean.len() == n
            && self.top.len() == n
            && self.bottom.len() == n
    }
}

/// A gore's corners, in the frame (x from the centre back, y down): its top, top-row, waist,
/// hip-row and bottom corners on each side, `[back, front]` (the top-row and hip-row corners
/// absent where the top or bottom corner lies inside the rows), the directions its top and
/// bottom corners move along when its edges are lengthened, and the highest its top corners
/// may be moved to.
struct Gore {
    t: [DVec2; 2],
    b: [Option<DVec2>; 2],
    w: [DVec2; 2],
    h: [Option<DVec2>; 2],
    e: [DVec2; 2],
    up: [DVec2; 2],
    down: [DVec2; 2],
    cap: [f64; 2],
}

impl Gore {
    /// The length of an edge above the waist corner, and below it.
    fn parts(&self, side: usize) -> (f64, f64) {
        let above = match self.b[side] {
            Some(b) => self.t[side].distance(b) + b.distance(self.w[side]),
            None => self.t[side].distance(self.w[side]),
        };
        let below = match self.h[side] {
            Some(h) => self.w[side].distance(h) + h.distance(self.e[side]),
            None => self.w[side].distance(self.e[side]),
        };
        (above, below)
    }
    /// The extent of the gore across the frame.
    fn extent(&self) -> [f64; 2] {
        let xs = self
            .t
            .iter()
            .chain(&self.w)
            .chain(&self.e)
            .chain(self.b.iter().flatten())
            .chain(self.h.iter().flatten());
        xs.fold([f64::INFINITY, f64::NEG_INFINITY], |e, p| {
            [e[0].min(p.x), e[1].max(p.x)]
        })
    }
}

/// Drafts the corset `spec` asks for into `d`.
pub(super) fn draft(
    d: &mut Draft,
    spec: &GarmentSpec,
    body: &Body,
    vertices: Option<&[DVec3]>,
    _fabric: &str,
) -> Result<(), String> {
    let st = style_of(spec.corset.unwrap_or_default());
    if !st.sane() {
        return Err(format!(
            "The {} block's gore widths do not sum to its girths",
            st.name
        ));
    }
    let s = body.scale();
    let reduction = spec
        .waist_reduction_cm
        .map(|cm| cm / 100.)
        .unwrap_or(st.reduction[1] * s);
    if body.waist - reduction < 0.35 {
        return Err(format!(
            "A waist reduced by {:.1} cm is too small for this avatar",
            reduction * 100.
        ));
    }
    // The three lines the gores are measured on, and half the corset's girth at each.
    let drop = body.waist_y - body.hip_y;
    if drop < 0.08 {
        return Err("This avatar's hip is too close to its waist for a corset".into());
    }
    let [top_row, hip_row] = st.rows;
    let rows = [top_row.y(body), body.waist_y, hip_row.y(body)];
    let half = [
        (top_row.girth(body) - st.reduction[0] * s) / 2. - st.front_gap * s,
        (body.waist - reduction) / 2.,
        (hip_row.girth(body) - st.reduction[2] * s) / 2.,
    ];
    if half.iter().any(|h| *h < 0.1) {
        return Err(format!(
            "This avatar is too small for the {} block",
            st.name
        ));
    }
    let frame = half.iter().copied().fold(0., f64::max);
    let n = st.gores;
    // Each row's shares are divided by their sum: the tables are rounded, and the row must
    // be exactly the reduced girth.
    let sums = [
        st.bust.iter().sum::<f64>(),
        st.waist.iter().sum::<f64>(),
        st.hip.iter().sum::<f64>(),
    ];
    let shares: Vec<Vec<f64>> = [st.bust, st.waist, st.hip]
        .iter()
        .zip(sums)
        .map(|(row, sum)| row.iter().map(|w| w / sum).collect())
        .collect();
    let centres = centres(n, half[1], frame, &shares[1]);
    let laid = |row: usize, k: usize| -> [f64; 2] {
        let w = shares[row][k] * half[row];
        match k {
            0 => [0., w],
            k if k == n - 1 => [frame - w, frame],
            _ => {
                let left = centres[k] - st.lean[k][row] * w;
                [left, left + w]
            }
        }
    };
    let x = laid;
    // The frame's origin: the highest any top corner is asked for, above the top row;
    // material y runs down from it.
    let height_of = |at: At, top: bool| -> f64 {
        let At(base, cm) = at;
        let beyond = cm / 100. * s;
        if top {
            let from = match base {
                Base::Row => rows[0],
                Base::Toward(f) => rows[0] + f * (body.bust_y - rows[0]),
                Base::AboveWaist(f) => body.waist_y + f * (rows[0] - body.waist_y),
                Base::TowardUnderarm(f) => body.bust_y + f * (body.underarm_y - body.bust_y),
                Base::WaistToHip(_) | Base::BelowHip(_) => rows[0],
            };
            from + beyond
        } else {
            let from = match base {
                Base::Row => rows[2],
                Base::Toward(f) => rows[2] - f * (rows[2] - body.hip_y),
                Base::WaistToHip(f) => body.waist_y - f * drop,
                Base::BelowHip(f) => body.hip_y - f * drop,
                Base::AboveWaist(_) | Base::TowardUnderarm(_) => rows[2],
            };
            from - beyond
        }
    };
    let arm_free = arm_free_height(body);
    let highest = (0..n)
        .flat_map(|k| st.top[k].iter().map(|at| height_of(*at, true)))
        .fold(rows[0], f64::max);
    let top_y = highest + 0.002;
    let p = |world: f64| top_y - world;
    let mut gores: Vec<Gore> = Vec::with_capacity(n);
    for k in 0..n {
        let corner = |row: usize, side: usize| DVec2::new(x(row, k)[side], p(rows[row]));
        let b = [corner(0, 0), corner(0, 1)];
        let w = [corner(1, 0), corner(1, 1)];
        let h = [corner(2, 0), corner(2, 1)];
        let mut g = Gore {
            t: [DVec2::ZERO; 2],
            b: [None; 2],
            w,
            h: [None; 2],
            e: [DVec2::ZERO; 2],
            up: [DVec2::ZERO; 2],
            down: [DVec2::ZERO; 2],
            cap: [0.; 2],
        };
        for side in 0..2 {
            // The edge's line runs from the waist corner through the row corners; the top and
            // bottom corners lie on it at the heights the block sets, the row corners kept
            // only when the edge reaches past them.
            let u = (b[side] - w[side]).normalize_or_zero();
            let v = (h[side] - w[side]).normalize_or_zero();
            let u = if u.y.abs() < 1e-9 {
                DVec2::new(0., -1.)
            } else {
                u
            };
            let v = if v.y.abs() < 1e-9 {
                DVec2::new(0., 1.)
            } else {
                v
            };
            g.up[side] = u;
            g.down[side] = v;
            // A top asked for above the underarm is kept only near the centre lines, where
            // the body is clear of the arms: at the sides the A-pose arms hang close beside
            // the torso, so a high neckline (the 1830's, cut toward the across-chest line and
            // held by straps over the arms) dips to just under the arm there.
            let mut top_height = height_of(st.top[k][side], true);
            let from_centre = b[side].x.min(frame - b[side].x);
            if from_centre > SIDE_TOP_REACH * s {
                top_height = top_height
                    .min(arm_free)
                    .min(body.bust_y + SIDE_TOP_OVER_BUST * s);
            }
            let ty = p(top_height);
            g.t[side] = w[side] + u * ((ty - w[side].y) / u.y);
            if ty < b[side].y - 1e-6 {
                g.b[side] = Some(b[side]);
            }
            let ey = p(height_of(st.bottom[k][side], false));
            if matches!(st.bottom[k][side].0, Base::BelowHip(_)) {
                // A skirt below the hip falls straight: along the gore's edge it would flare
                // as the hip flares from the waist.
                g.down[side] = DVec2::new(0., 1.);
                g.e[side] = DVec2::new(h[side].x, ey);
            } else {
                g.e[side] = w[side] + v * ((ey - w[side].y) / v.y);
            }
            if ey > h[side].y + 1e-6 {
                g.h[side] = Some(h[side]);
            }
            // Equalising may raise a top corner to the bust and a little over, or to where the
            // block itself put it, whichever is higher: under the armpit the arm hangs close
            // beside the torso.
            g.cap[side] = p(body.bust_y + TOP_MOST * s).min(ty);
            if from_centre > SIDE_TOP_REACH * s {
                g.cap[side] = g.cap[side].max(p(arm_free));
            }
        }
        gores.push(g);
    }
    // Equalise neighbouring edges above and below the waist corner, lengthening the shorter at
    // its top or bottom corner along its edge, so the waist corners meet when they are sewn
    // (the books "transfer" each edge's length to the next panel).
    for k in 0..n - 1 {
        let (ua, la) = gores[k].parts(1);
        let (ub, lb) = gores[k + 1].parts(0);
        let dt = ub - ua;
        let de = lb - la;
        let (front, back) = gores.split_at_mut(k + 1);
        let (a, b) = (&mut front[k], &mut back[0]);
        // Lengthen the shorter edge at its top corner as far as its cap allows, the rest of
        // the way at its bottom corner.
        let grow = |g: &mut Gore, side: usize, amount: f64| {
            let room = ((g.t[side].y - g.cap[side]) / -g.up[side].y).max(0.);
            let up = amount.min(room);
            g.t[side] += g.up[side] * up;
            g.e[side] += g.down[side] * (amount - up);
        };
        if dt > 0. {
            grow(a, 1, dt);
        } else {
            grow(b, 0, -dt);
        }
        if de > 0. {
            a.e[1] += a.down[1] * de;
        } else {
            b.e[0] += b.down[0] * -de;
        }
    }
    let bow = |from: DVec2, to: DVec2, sign: f64| -> [DVec2; 2] {
        let ch = to - from;
        let off = DVec2::new(0., sign * EDGE_BOW / 0.75 * s);
        [from + ch / 3. + off, from + ch * 2. / 3. + off]
    };
    let origin = DVec3::new(0., top_y, 0.);
    for (k, g) in gores.iter().enumerate() {
        let [tb, tf] = g.t;
        let [wb, wf] = g.w;
        let [eb, ef] = g.e;
        let [ct, cb] = bow(tb, tf, -1.);
        let [ce, cf] = bow(ef, eb, 1.);
        // A segment is named for the corner it starts at, walking the outline clockwise: the
        // front edge down from the top, the back edge up from the bottom.
        let mut outline = vec![curved(tb, "top", ct, cb), seg(tf.x, tf.y, "front-top")];
        if let Some(bf) = g.b[1] {
            outline.push(seg(bf.x, bf.y, "front-bust"));
        }
        outline.push(seg(wf.x, wf.y, "front-waist"));
        if let Some(hf) = g.h[1] {
            outline.push(seg(hf.x, hf.y, "front-hip"));
        }
        outline.push(curved(ef, "bottom", ce, cf));
        outline.push(seg(eb.x, eb.y, "back-hip"));
        if let Some(hb) = g.h[0] {
            outline.push(seg(hb.x, hb.y, "back-waist"));
        }
        outline.push(seg(wb.x, wb.y, "back-bust"));
        if let Some(bb) = g.b[0] {
            outline.push(seg(bb.x, bb.y, "back-top"));
        }
        let id = format!("panel-{}-right", k + 1);
        let left = format!("panel-{}-left", k + 1);
        let name = format!("panel {} right", k + 1);
        let mirrored = mirror_path(&outline, tb);
        d.pieces.push(Piece::new(&id, &name, outline, origin));
        d.pieces.push(Piece::new(
            &left,
            &format!("panel {} left", k + 1),
            mirrored,
            origin,
        ));
    }
    // The gores sewn to each other, front edge to back edge, and the busk at the centre front.
    // A slit front seam stops at the waist (the block's at the hip row, where the two gores'
    // edges run on to different widths and would not match).
    let front_names: &[&str] = &["front-top", "front-bust", "front-waist", "front-hip"];
    let back_names: &[&str] = &["back-hip", "back-waist", "back-bust", "back-top"];
    for k in 0..n - 1 {
        let slit = st.front_slit && k == n - 2;
        for side in ["right", "left"] {
            let a = format!("panel-{}-{side}", k + 1);
            let b = format!("panel-{}-{side}", k + 2);
            let front: Vec<&str> = front_names
                .iter()
                .copied()
                .filter(|e| !(slit && matches!(*e, "front-hip" | "front-waist")))
                .collect();
            let back: Vec<&str> = back_names
                .iter()
                .copied()
                .filter(|e| !(slit && matches!(*e, "back-hip" | "back-waist")))
                .collect();
            sew_flat(
                d,
                &format!("seam-{side}-{}", k + 1),
                chain_in_order(d, &a, &front),
                chain_in_order(d, &b, &back),
                false,
            );
        }
    }
    let front = format!("panel-{n}-");
    sew_flat(
        d,
        "busk",
        chain_in_order(d, &format!("{front}right"), front_names),
        chain_in_order(d, &format!("{front}left"), front_names),
        false,
    );
    // Bone channels down each gore's middle, the waist line across it, and the busk and eyelet
    // channels at the centre lines.
    let line = |id: &str, points: Vec<DVec2>| InternalLine {
        id: id.into(),
        tangents: vec![DVec2::ZERO; points.len()],
        points,
        closed: false,
        group: None,
    };
    for (k, g) in gores.iter().enumerate() {
        // The bone runs down the gore's middle: from the middle of its top edge through the
        // middle of its waist to the middle of its bottom edge (a gore sheared about its guide
        // line, as the 1830's third is, has no vertical line inside it), ending a little
        // inside the edges.
        if g.w[1].x - g.w[0].x < 2.5 * CHANNEL {
            continue;
        }
        let inset = CHANNEL + EDGE_BOW * s;
        let wm = (g.w[0] + g.w[1]) / 2.;
        let tm = (g.t[0] + g.t[1]) / 2.;
        let em = (g.e[0] + g.e[1]) / 2.;
        let top = tm + (wm - tm).normalize_or_zero() * inset;
        let bottom = em + (wm - em).normalize_or_zero() * inset;
        if bottom.y <= top.y + 0.02 {
            continue;
        }
        let waist = line("waist", vec![g.w[0], g.w[1]]);
        let flipped = |q: DVec2| DVec2::new(-q.x, q.y);
        let mut lines = vec![(
            format!("panel-{}-right", k + 1),
            line("bone", vec![top, wm, bottom]),
        )];
        lines.push((format!("panel-{}-right", k + 1), waist.clone()));
        let left = format!("panel-{}-left", k + 1);
        lines.push((
            left.clone(),
            line("bone", vec![flipped(top), flipped(wm), flipped(bottom)]),
        ));
        lines.push((
            left,
            InternalLine {
                points: waist.points.iter().map(|q| flipped(*q)).collect(),
                ..waist
            },
        ));
        d.lines.extend(lines);
    }
    // The eyelet channels beside the centre back, two a side, and the busk channel beside the
    // centre front, each down its gore's whole height.
    let bottom_of = |k: usize, side: usize| gores[k].e[side].y - CHANNEL - EDGE_BOW * s;
    let top_line = gores[0].t[0].y + CHANNEL + EDGE_BOW * s;
    let front_top = gores[n - 1].t[1].y + CHANNEL + EDGE_BOW * s;
    let mut channel = |piece: String, id: &str, xs: [f64; 2], bottom: f64| {
        let points = match xs[0] == xs[1] {
            true => vec![DVec2::new(xs[0], top_line), DVec2::new(xs[0], bottom)],
            false => vec![
                DVec2::new(xs[0], top_line),
                DVec2::new(xs[0], bottom),
                DVec2::new(xs[1], bottom),
                DVec2::new(xs[1], top_line),
            ],
        };
        d.lines.push((piece, line(id, points)));
    };
    channel(
        "panel-1-right".into(),
        "eyelet",
        [0., EYELET_CHANNEL * s],
        bottom_of(0, 0),
    );
    channel(
        "panel-1-left".into(),
        "eyelet",
        [0., -EYELET_CHANNEL * s],
        bottom_of(0, 0),
    );
    for side in ["right", "left"] {
        let x = if side == "right" {
            frame - CHANNEL
        } else {
            -frame + CHANNEL
        };
        d.lines.push((
            format!("{front}{side}"),
            InternalLine {
                points: vec![DVec2::new(x, front_top), DVec2::new(x, bottom_of(n - 1, 1))],
                ..line("busk", vec![DVec2::ZERO; 2])
            },
        ));
    }
    let count = lace_centre_back(d, "panel-1", gores[0].t[0].y, gores[0].e[0].y, s);
    let lowest = gores
        .iter()
        .flat_map(|g| g.e)
        .map(|e| top_y - e.y)
        .fold(f64::INFINITY, f64::min);
    // The ring each gore starts on: the first on which it overlaps none before it (two gores
    // that overlap from the centre back must not share a ring).
    let extent = |k: usize| gores[k].extent();
    let mut rings = vec![0usize; n];
    for k in 1..n {
        let e = extent(k);
        rings[k] = (0..=k)
            .find(|&r| {
                (0..k)
                    .filter(|&j| rings[j] == r)
                    .all(|j| extent(j)[1] <= e[0] || extent(j)[0] >= e[1])
            })
            .unwrap_or(k);
    }
    wrap(d, body, vertices, top_y, lowest, &rings)?;

    d.built.push(format!(
        "{}: {}, its {} gores cut {:.0} cm under the waist, {:.0} cm under the {} and \
         {:.0} cm under the {}, sewn round the torso and strengthened like interfaced cloth; \
         the centre back laced shut spirally through {} pairs of eyelets (untie the lace \
         to open it)",
        st.name,
        st.description,
        2 * n,
        reduction * 100.,
        st.reduction[0] * s * 100.,
        match top_row {
            Row::UnderBust => "under-bust",
            _ => "bust",
        },
        st.reduction[2] * s * 100.,
        match hip_row {
            Row::HighMidHip => "mid-hip",
            _ => "hip",
        },
        count,
    ));
    if let Some(what) = st.not_built {
        d.notes.push(format!("Not built: {what}"));
    }
    if reduction > 0. {
        d.notes.push(format!(
            "The avatar does not compress: to see the fit, reshape it to a {:.0} cm waist and \
             {:.0} cm bust (the corset's girths there), or set waist_reduction_cm to 0",
            (body.waist - reduction) * 100.,
            (body.bust - st.reduction[0] * s) * 100.
        ));
    }
    d.notes.push(
        "Bones are stood in for by the interfacing and drawn as channels only; the lacing \
         cord keeps the length it was tied with between each pair of eyelets (it does not \
         slide through them)"
            .into(),
    );
    if spec.corset == Some(CorsetStyle::Corset1900SbendCrotch) {
        hang_briefs(d, body, vertices, n)?;
    }
    Ok(())
}

/// Briefs hung from the hem at the hip line (Powell's corset with a crotch: the brief sloper's
/// lower hipline laid on the corset's hipline, the leg and crotch reshaped there). The hem is
/// split between back and front gores where their bottoms sum nearest half of it; the front
/// gores' hems, from the centre front, take the briefs' front waist and the back gores' the
/// back, each a quarter of the briefs' waist as long as its chain.
fn hang_briefs(
    d: &mut Draft,
    body: &Body,
    vertices: Option<&[DVec3]>,
    n: usize,
) -> Result<(), String> {
    let r = |k: usize, side: &str| (format!("panel-{}-{side}", k + 1), "bottom".to_owned());
    // Each gore's bottom measured as the template measures it (its cubic flattened), so the
    // briefs' waist is exactly as long as the hems it is sewn to.
    let bottom_of = |k: usize| -> Result<f64, String> {
        let p = d.piece(&format!("panel-{}-right", k + 1));
        let i = p
            .outline
            .iter()
            .position(|sg| sg.name == "bottom")
            .ok_or("a gore has a bottom")?;
        let a = p.outline[i].at;
        let b = p.outline[(i + 1) % p.outline.len()].at;
        Ok(match p.outline[i].bend {
            Some([c1, c2]) => {
                crate::garment::curves::flatten([a, c1, c2, b], crate::garment::curves::FLATNESS_M)?
                    .windows(2)
                    .map(|w| w[0].distance(w[1]))
                    .sum()
            }
            None => a.distance(b),
        })
    };
    let lens: Vec<f64> = (0..n).map(bottom_of).collect::<Result<_, _>>()?;
    let half: f64 = lens.iter().sum();
    let mut split = 0;
    let mut acc = 0.;
    let mut best = f64::INFINITY;
    for (k, len) in lens.iter().enumerate() {
        acc += len;
        if (acc - half / 2.).abs() < best {
            best = (acc - half / 2.).abs();
            split = k + 1;
        }
    }
    let back: f64 = lens[..split].iter().sum();
    let front = half - back;
    bottom(
        d,
        body,
        vertices,
        STRETCH_EASE,
        false,
        Pouch::Flat,
        LegCut::Classic,
        BriefStyle::Hipster,
        Some(Hung {
            waist_quarter: front,
            back_quarter: Some(back),
        }),
    )?;
    // Each gore's bottom runs from its front corner to its back one; the briefs' front waist
    // runs from the centre front to the side and the back's from the centre back to the side,
    // their left halves the other way round. The left gores are the right's outlines placed
    // mirrored, so as worn each bottom runs the other way along the chain: those segments are
    // marked reversed (sewn with the gaps peaking at every gore's ends otherwise).
    for k in 0..n {
        d.reversed
            .insert((format!("panel-{}-left", k + 1), "bottom".to_owned()));
    }
    for (side, front_rev, back_rev) in [("right", false, true), ("left", true, false)] {
        d.sew(
            &format!("crotch-front-{side}"),
            (split..n).rev().map(|k| r(k, side)).collect(),
            vec![("front".to_owned(), format!("waist-{side}"))],
            front_rev,
            false,
        );
        d.sew(
            &format!("crotch-back-{side}"),
            (0..split).rev().map(|k| r(k, side)).collect(),
            vec![("back".to_owned(), format!("waist-{side}"))],
            back_rev,
            false,
        );
    }
    d.built
        .push("briefs hung from the hem at the hip line, a crotch gusset between them".into());
    Ok(())
}

/// Where the torso's side lies at height `y` and how far outside it the arm hangs, on the
/// `sign` side (+x the avatar's left), from rays cast through the avatar's surface at the
/// torso's fore-and-aft centre: the first surface met from the centre line outward is the
/// torso's side, the next the arm's inner surface. `None` where the torso and the arm are
/// one solid (the armpit and above: the first surface met is then the arm's outside, past
/// [`TORSO_REACH`] and a quarter) or the ray meets nothing. The arm's gap is `None` with no arm
/// within 30 cm.
fn side_at(collider: &MeshCollider, body: &Body, y: f64, sign: f64) -> Option<(f64, Option<f64>)> {
    let s = body.scale();
    let zc = body
        .profile
        .iter()
        .min_by(|a, b| {
            (a[0] + 0.025 - y)
                .abs()
                .partial_cmp(&(b[0] + 0.025 - y).abs())
                .unwrap()
        })
        .map_or((body.torso_z[0] + body.torso_z[1]) / 2., |[_, f, k]| {
            (f + k) / 2.
        });
    // Rays at the torso's centre and a little before and behind it: the side's widest point
    // at a height need not lie at the centre.
    let dir = DVec3::new(sign, 0., 0.);
    let mut widest: Option<(f64, Option<f64>)> = None;
    for dz in [-0.04, -0.02, 0., 0.02, 0.04] {
        let origin = DVec3::new(0., y, zc + dz * s);
        let Some((t1, _)) = collider.first_hit(origin, dir, 0.6) else {
            continue;
        };
        if t1 > 1.25 * TORSO_REACH * s {
            continue;
        }
        let gap = collider
            .first_hit(origin + dir * (t1 + 0.002), dir, 0.3)
            .map(|(t2, _)| t2 + 0.002);
        let narrower_gap = |g: Option<f64>, h: Option<f64>| match (g, h) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, None) | (None, a) => a,
        };
        widest = Some(match widest {
            None => (t1, gap),
            Some((t0, g0)) => (t0.max(t1), narrower_gap(g0, gap)),
        });
    }
    widest
}

/// The highest height at which a corset's side tops may start: [`SIDE_TOP_UNDER`] below the
/// underarm, and lower where the A-pose arms still hang close beside the torso there, as a
/// wide-waisted figure's do. Scanned down from that height in 1 cm steps with [`side_at`]: a height
/// is clear when the arm hangs at least [`ARM_ROOM`] outside the torso's side, room for a
/// side seam's two edges and a gusset's outer ring between them.
pub(super) fn arm_free_height(body: &Body) -> f64 {
    let s = body.scale();
    let fallback = body.underarm_y - SIDE_TOP_UNDER * s;
    let Ok(collider) = MeshCollider::new(body.surface.clone(), 1.0) else {
        return fallback;
    };
    let mut y = fallback;
    while y > body.waist_y {
        let clear = [1., -1.].iter().all(|sign| {
            matches!(side_at(&collider, body, y, *sign), Some((_, gap)) if gap.is_none_or(|g| g >= ARM_ROOM * s))
        });
        if clear {
            return y;
        }
        y -= 0.01;
    }
    body.waist_y
}

/// An internal line through `points`, straight between them.
pub(super) fn internal_line(id: &str, points: Vec<DVec2>) -> InternalLine {
    InternalLine {
        id: id.into(),
        tangents: vec![DVec2::ZERO; points.len()],
        points,
        closed: false,
        group: None,
    }
}

/// Laces the centre back shut: an eyelet in the middle of each eyelet channel (5 mm in from
/// the edge) every [`LACING_SPACING`] down the back of the `piece` pair (`<piece>-right` and
/// `<piece>-left`, whose centre-back edges lie on x = 0 of their frames) between frame
/// heights `top` and `bottom`, each row on an `eyelets` internal line so every stretch of cord
/// meets mesh vertices, and one cord laced spirally through them (a bar straight across at
/// every pair, a diagonal up to the next), tied with just the cord each stretch needs when
/// the two edges touch, so the corset is a closed tube that stays round on the body and the
/// cord pulls only as the back opens (`crate::garment::lacing`). Untie the lace to open the
/// back. Spiral, not criss-cross: the bars hold the back shut pair by pair whatever the edge
/// does between them, where two strands of diagonals let the lower back, curled round the
/// hip, open to 20 mm with every diagonal at its rest length. Returns how many pairs.
pub(super) fn lace_centre_back(d: &mut Draft, piece: &str, top: f64, bottom: f64, s: f64) -> usize {
    lace_centre(d, piece, "back-lacing", 0., top, bottom, s, true, &|_| 0.)
}

/// Laces a pair of pieces shut down a centre line: the centre back (`edge_x` 0, the pieces'
/// edges on x = 0 of their frames) or the centre front (`edge_x` the frame's width, the
/// right piece's edge there and the left's mirrored). `gap` gives how far apart the two
/// edges are held at a frame height (0 for edges that touch; a stomacher's width behind a
/// laced front), which the cord's rest lengths allow for. The left piece's outline is the
/// right's mirrored about x = 0 (`mirrored`), or the same outline placed mirrored (the
/// stays' flat start), when its eyelets lie at the same x as the right's. See
/// [`lace_centre_back`].
#[allow(clippy::too_many_arguments)]
pub(super) fn lace_centre(
    d: &mut Draft,
    piece: &str,
    id: &str,
    edge_x: f64,
    top: f64,
    bottom: f64,
    s: f64,
    mirrored: bool,
    gap: &dyn Fn(f64) -> f64,
) -> usize {
    let eyelet_in = EYELET_CHANNEL / 2. * s;
    // The right piece's eyelets, half a channel inside its edge; the left's mirrored.
    let eyelet_x = if edge_x > 0. {
        edge_x - eyelet_in
    } else {
        eyelet_in
    };
    let lace_top = top + LACING_END * s;
    let lace_bottom = bottom - LACING_END * s;
    let count = if lace_bottom > lace_top {
        (((lace_bottom - lace_top) / (LACING_SPACING * s)).round() as usize).clamp(2, 40)
    } else {
        return 0;
    };
    let ys: Vec<f64> = (0..count)
        .map(|k| lace_top + (lace_bottom - lace_top) * k as f64 / (count - 1) as f64)
        .collect();
    let (right, left) = (format!("{piece}-right"), format!("{piece}-left"));
    let left_sign = if mirrored { -1. } else { 1. };
    for (side, sign) in [(&right, 1.), (&left, left_sign)] {
        d.lines.push((
            side.clone(),
            internal_line(
                "eyelets",
                ys.iter().map(|y| DVec2::new(sign * eyelet_x, *y)).collect(),
            ),
        ));
    }
    let eyelet = |is_right: bool, k: usize| TackPoint {
        panel: if is_right {
            right.clone()
        } else {
            left.clone()
        },
        uv: DVec2::new(
            if is_right {
                eyelet_x
            } else {
                left_sign * eyelet_x
            },
            ys[k],
        ),
    };
    // The cord between two eyelets with the edges touching: the rows' 1 cm apart across,
    // the eyelets' spacing along.
    let cord = |a: &TackPoint, b: &TackPoint| {
        let across = if a.panel == b.panel {
            0.
        } else {
            2. * eyelet_in + gap((a.uv.y + b.uv.y) / 2.)
        };
        (across * across + (a.uv.y - b.uv.y).powi(2)).sqrt()
    };
    let order: Vec<TackPoint> = (0..count)
        .flat_map(|k| [eyelet(true, k), eyelet(false, k)])
        .collect();
    let rest_m = order.windows(2).map(|w| cord(&w[0], &w[1])).collect();
    d.lacings.push(Lacing {
        rest_m,
        stiffness: LACE_STIFFNESS,
        ..Lacing::new(id, order)
    });
    count
}

/// A chain of a piece's segments named `names` (those the piece has: a gore whose top or
/// bottom lies inside its rows lacks a corner's segment), in the piece's own outline order:
/// a mirrored gore runs its edges the other way round, and a seam's direction is read from
/// where its chain's ends lie.
pub(super) fn chain_in_order(d: &Draft, piece: &str, names: &[&str]) -> Vec<(String, String)> {
    let outline = &d.piece(piece).outline;
    let mut chain: Vec<(usize, &str)> = names
        .iter()
        .filter_map(|e| outline.iter().position(|s| s.name == *e).map(|i| (i, *e)))
        .collect();
    chain.sort_by_key(|(i, _)| *i);
    chain
        .into_iter()
        .map(|(_, e)| (piece.to_owned(), e.to_string()))
        .collect()
}

/// Where each gore's guide line lies along the waist line, between the back gore against the
/// centre back and the front gore against the centre front: those two where their widths put
/// them, the middle one (with an odd count) on the frame's centre line, the rest evenly
/// between their neighbours' inner waist corners.
fn centres(n: usize, half_waist: f64, frame: f64, waist: &[f64]) -> Vec<f64> {
    let w = |k: usize| waist[k] * half_waist;
    let mut c = vec![0.; n];
    c[0] = w(0) / 2.;
    c[n - 1] = frame - w(n - 1) / 2.;
    if n % 2 == 1 {
        c[(n - 1) / 2] = frame / 2.;
    }
    let pins: Vec<usize> = (0..n).filter(|&k| c[k] > 0.).collect();
    for (i, j) in pins.windows(2).map(|w| (w[0], w[1])) {
        let (a, b) = (c[i] + w(i) / 2., c[j] - w(j) / 2.);
        for (k, ck) in c.iter_mut().enumerate().take(j).skip(i + 1) {
            *ck = a + (b - a) * (k - i) as f64 / (j - i) as f64;
        }
    }
    c
}

/// Starts every gore bent round the body on one elliptical ring about the centre line, from
/// the centre back round past the side to the centre front. The ring's half width is the
/// torso's at the shoulder joints (as a jacket's shell's wrap is), never wider than the upper
/// arms' inner surfaces beside it, so the gores start under the arms, not in them; its depth
/// is half the body's reach front to back. The ring is deepened, and when deepening alone
/// cannot clear a flat back or a full bust, widened a step at a time: it grows as a larger
/// copy of the body's own shape, starting further behind the back as it deepens, until every
/// point of every gore starts [`START_CLEARANCE`] off the avatar's surface, arms included.
/// Returns the base ring: its half width, its depth and its flare, metres.
pub(super) fn wrap(
    d: &mut Draft,
    body: &Body,
    vertices: Option<&[DVec3]>,
    top: f64,
    bottom: f64,
    rings: &[usize],
) -> Result<(f64, f64, f64), String> {
    let s = body.scale();
    let _ = vertices;
    let lo = bottom - 0.05;
    let hi = top + 0.08;
    // The avatar's surface itself, arms and all: a start is tested against its exact
    // distance, since a ring that passes between its vertices (the armpit gap is a few
    // millimetres wide) still cuts its faces.
    let surface = MeshCollider::new(body.surface.clone(), 1.0)?;
    // The torso's half width where the ring must pass between the torso and the arms: from
    // the side tops' height ([`arm_free_height`]) up to the top, by rays through the
    // surface. Below, where the arms have swung clear, a wider body (a wide waist beside
    // the elbow, the hips) is cleared by the ring's flare, not its width.
    let arm_free = arm_free_height(body);
    let mut torso_half = f64::NEG_INFINITY;
    let mut y = (arm_free - 0.02).max(lo);
    // No higher than the underarm: above it the arm and the torso are one solid, and the
    // ring's sides never reach there (the side tops are capped below it).
    let band_top = hi.min(body.underarm_y - 0.005);
    while y <= band_top {
        for sign in [1., -1.] {
            if let Some((x, _)) = side_at(&surface, body, y, sign) {
                torso_half = torso_half.max(x);
            }
        }
        y += 0.01;
    }
    let a0 = if torso_half.is_finite() {
        torso_half
    } else {
        0.16 * s
    } + SIDE_CLEARANCE;
    // How far in from the centre line the upper arms' inner surfaces are, over the corset's
    // height: the ring's sides stay inside them.
    let arm_inner = |y: f64| {
        body.arms
            .iter()
            .copied()
            .map(|[shoulder, elbow]| {
                let t = ((shoulder.y - y) / (shoulder.y - elbow.y)).clamp(0., 1.);
                shoulder.lerp(elbow, t).x.abs() - ARM_RADIUS * s - ARM_CLEARANCE * s
            })
            .fold(f64::INFINITY, f64::min)
    };
    // An estimate from the joints: the exact test against the surface, arms included,
    // decides, so the search may go on past it by a hand's breadth when nothing narrower
    // clears (a wide waist, beside the elbow, is wider than its vertices between
    // the arm lines say).
    let a_max = (0..=((top - lo) / 0.02) as usize)
        .map(|i| arm_inner(lo + 0.02 * i as f64))
        .fold(f64::INFINITY, f64::min)
        .max(a0)
        + 0.06;
    let [f, k] = body.z_extent(lo, hi).unwrap_or(body.torso_z);
    // Where the ring starts, behind the back: a clearance, and more as it deepens.
    let back_of = |b: f64| k - CLEARANCE - BACK_SHEAR * b;
    let height = (top - bottom).max(0.1);
    // Each piece's ring: which of the rings it starts on and how far its top lies below the
    // frame's. Neighbouring gores overlap where they lie from the centre back (each is a
    // wedge, and they are cut apart), so they start on two rings a gap apart, alternately: a
    // gore passes outside its neighbours, as the sewn corset's do. The left half starts a
    // ring further out, so the halves meet apart at the centre front and centre back (the
    // busk edges begin apart rather than in each other); the two halves lie on opposite
    // sides of the body, so sharing a ring's number beyond that overlaps nothing.
    struct Ring {
        gap: f64,
        top_down: f64,
        above_waist: bool,
    }
    let ring_of = |p: &Piece| {
        let (k, left) = match p.id.split_once('-') {
            Some(("panel", rest)) => (
                rest.split('-')
                    .next()
                    .unwrap_or("1")
                    .parse::<usize>()
                    .unwrap_or(1)
                    - 1,
                p.id.ends_with("-left"),
            ),
            // A stomacher spans the centre front behind a laced front: the last ring entry.
            _ => (rings.len() - 1, false),
        };
        let gap = LAYER_GAP * (rings[k] + usize::from(left)) as f64;
        let (dy, dy_bottom) = p
            .outline
            .iter()
            .map(|sg| sg.at.y)
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), y| {
                (lo.min(y), hi.max(y))
            });
        Ring {
            gap,
            top_down: dy.max(0.),
            above_waist: dy_bottom < top - body.waist_y,
        }
    };
    // The wrap a piece starts with on the base ring `(a, b)` flared by `flare` toward the hem
    // (a negative taper, growing by `flare` over the corset's height: the arms allow it no
    // wider at the top, and a skirt reaching the thighs needs more room below them than the
    // legs, spread in the A-pose, leave a plain ring), and how far behind the back its origin
    // lies. An outer ring is deeper than the base ring all the way down, and as wide as it at
    // the top, where the arm hangs beside the top corners and leaves no width to spare,
    // growing wider by the gap toward the hem: two ellipses as wide as each other touch at
    // the sides, and a gore sheared about its guide line, as the 1830's third is, overlaps
    // its neighbours there. A tapered wrap grows its section about a fixed centre
    // (the base ring's centre, a depth `b` in front of its back point), so every ring is
    // concentric with the base ring and stays a gap outside it. The template measures a
    // piece's wrap from the piece's own top, and a piece whose top lies below the frame's (a
    // plunge front, a gusset over its slit) starts where its ring has already grown: it
    // begins at that size, grows on at the same rate, and its origin lies back by what the
    // growth took.
    let wrap_of = |r: &Ring, a: f64, b: f64, flare: f64| {
        let g = r.gap;
        if g > 0. && r.above_waist {
            // A piece on an outer ring that ends above the waist (a bust gusset over its
            // slit) starts on the base ring enlarged by its gap all round, and grows on as
            // the base ring does: its top lies at the side cap or below, where the arm has
            // swung clear of the torso by [`ARM_ROOM`] and leaves the width, and an outer
            // ring only deeper would touch its panel's at the body's side, where the slit
            // may lie.
            let slope0 = flare / (a * height);
            let k0 = (1. + g / a) * (1. + slope0 * r.top_down);
            let origin_z = back_of(b) + b - b * k0;
            let wr = PanelWrap {
                axis_x_m: 0.,
                radius_m: -b * k0,
                max_angle_degrees: 180.,
                half_width_m: Some(a * k0),
                taper_per_m: (slope0 > 0.).then_some(-(slope0 / k0)),
            };
            return (origin_z, wr);
        }
        let slope = (flare + g) / (a * height);
        let k0 = 1. + slope * r.top_down;
        let origin_z = back_of(b) + b - (b + g) * k0;
        let wr = PanelWrap {
            axis_x_m: 0.,
            radius_m: -(b + g) * k0,
            max_angle_degrees: 180.,
            half_width_m: Some(a * k0),
            taper_per_m: (slope > 0.).then_some(-(slope / k0)),
        };
        (origin_z, wr)
    };
    // Pieces placed on their own (a strap over the shoulder, in `d.sleeves`) start where
    // their placement puts them, not on the ring.
    let on_ring = |p: &Piece| !d.sleeves.iter().any(|(id, ..)| *id == p.id);
    // A 1 cm grid: a bust point between 2 cm samples poked through a ring they cleared.
    let samples: Vec<(DVec3, Ring, Vec<DVec2>, &str)> = d
        .pieces
        .iter()
        .filter(|p| on_ring(p))
        .map(|p| {
            (
                p.origin,
                ring_of(p),
                samples_at(&p.outline, 0.01),
                p.id.as_str(),
            )
        })
        .collect();
    if std::env::var_os("CORSET_DEBUG").is_some() {
        for p in &d.pieces {
            let (lo, hi) = p
                .outline
                .iter()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), sg| {
                    (l.min(sg.at.x), h.max(sg.at.x))
                });
            eprintln!(
                "  {} spans x {:.1}..{:.1} cm of the frame",
                p.id,
                lo * 100.,
                hi * 100.
            );
        }
    }
    // Every piece on the ring it starts on, every sample point of it clear of the torso.
    let blocked = |a: f64, b: f64, flare: f64| -> Option<(f64, DVec3, DVec3, &str)> {
        let mut worst: Option<(f64, DVec3, DVec3, &str)> = None;
        for (o, r, pts, id) in &samples {
            let (origin_z, wr) = wrap_of(r, a, b, flare);
            // As the template places it: the polygon rebased to its own top, so the wrap's
            // taper runs from there (what `k0` allows for), and the frame's `y` down from
            // the origin.
            for q in pts {
                let bent = wr.bend(DVec3::new(q.x, -(q.y - r.top_down), 0.));
                let world = DVec3::new(o.x + bent.x, o.y - r.top_down + bent.y, origin_z + bent.z);
                let (nearest, ..) = surface.nearest_point(world);
                let by = surface.signed_distance(world) - START_CLEARANCE;
                if by < 0. && worst.is_none_or(|w| by < w.0) {
                    worst = Some((by, world, nearest, *id));
                }
            }
        }
        worst
    };
    // The ring must also be long enough: a half's pieces run from the centre back round to
    // the centre front by their frame x, and past half the ring's perimeter a piece runs on
    // flat into the other half's pieces (a frame as wide as a pear figure's half hip on a
    // ring sized to its narrow ribs). Ramanujan's perimeter of the base ring's top.
    let reach = d
        .pieces
        .iter()
        .filter(|p| on_ring(p))
        .flat_map(|p| p.outline.iter().map(|sg| sg.at.x.abs()))
        .fold(0., f64::max)
        + 0.01;
    let long_enough = |a: f64, b: f64| {
        let half = PI * (3. * (a + b) - ((3. * a + b) * (a + 3. * b)).sqrt()) / 2.;
        half >= reach
    };
    // The same test, stopping at the first point that is not clear.
    let clear = |a: f64, b: f64, flare: f64| {
        long_enough(a, b)
            && samples.iter().all(|(o, r, pts, _)| {
                let (origin_z, wr) = wrap_of(r, a, b, flare);
                pts.iter().all(|q| {
                    let bent = wr.bend(DVec3::new(q.x, -(q.y - r.top_down), 0.));
                    let world =
                        DVec3::new(o.x + bent.x, o.y - r.top_down + bent.y, origin_z + bent.z);
                    surface.signed_distance(world) >= START_CLEARANCE
                })
            })
    };
    // The narrowest ring first (the arms hang beside the top corners, so width is the last
    // resort), and on it the clear ring that costs the cloth the least travel to the body:
    // depth moves the front and back out (a full bust needs it), a flare widens the hem all
    // round (the hips and the thighs under a skirt, spread in the A-pose, need it: a ring
    // deep enough to clear them by depth alone stands far off the front and back). Each
    // 1 cm of flare counts as 1.5 cm of depth, since it moves the whole hem.
    let b_min = (f - k) / 2. + 2. * CLEARANCE;
    let mut found = None;
    for j in 0..=((a_max - a0) / 0.005) as usize {
        let a = a0 + 0.005 * j as f64;
        let mut best: Option<(f64, (f64, f64, f64))> = None;
        for flare in [0., 0.03, 0.06, 0.09] {
            let mut b = b_min;
            while b <= 0.6 {
                let cost = (b - b_min) + 1.5 * flare;
                if best.is_some_and(|(c, _)| cost >= c) {
                    break;
                }
                if clear(a, b, flare) {
                    best = Some((cost, (a, b, flare)));
                    break;
                }
                b += 0.005;
            }
        }
        if let Some((_, ring)) = best {
            found = Some(ring);
            break;
        }
    }
    if std::env::var_os("CORSET_DEBUG").is_some() {
        eprintln!(
            "wrap: range {:.2}..{:.2} m, arm free {arm_free:.3}, torso half {:.3}, a0 {:.3}, a_max {:.3}, found {:?}",
            lo, hi, torso_half, a0, a_max, found
        );
        for (a, b, flare) in [(a0, b_min, 0.), (a0, b_min + 0.03, 0.), (a0, b_min, 0.06)] {
            if let Some((by, at, hit, id)) = blocked(a, b, flare) {
                eprintln!(
                    "  ring {a:.3} x {b:.3} flare {flare:.2}: {id} blocked by {:.1} mm at {:?} by the surface at {:?} ({})",
                    -by * 1000.,
                    (at * 100.).to_array().map(|c| (c * 10.).round() / 10.),
                    (hit * 100.).to_array().map(|c| (c * 10.).round() / 10.),
                    if hit.x.abs() > TORSO_REACH * s {
                        "an arm or the side"
                    } else {
                        "the torso"
                    }
                );
            }
        }
    }
    let Some((a, b, flare)) = found else {
        // The ring that came closest to clearing the body, and where it still met it: for
        // the error.
        let mut best: Option<(f64, f64, f64, DVec3)> = None;
        for j in 0..=((a_max - a0) / 0.005) as usize {
            let a = a0 + 0.005 * j as f64;
            let mut b = b_min;
            while b <= 0.6 {
                let (by, at, ..) = blocked(a, b, 0.).unwrap_or((0., DVec3::ZERO, DVec3::ZERO, ""));
                if best.as_ref().is_none_or(|(d, ..)| by > *d) {
                    best = Some((by, a, b, at));
                }
                b += 0.01;
            }
        }
        let (d, a, b, at) = best.unwrap_or((0., a0, 0., DVec3::ZERO));
        let d = START_CLEARANCE + d;
        return Err(format!(
            "The corset's gores could not be started clear of this avatar's torso inside \
             its arms (rings up to {:.0} cm wide were tried, from {:.0} cm up to {:.0} cm; \
             a ring {:.0} cm wide and {:.0} cm deep came closest, within {:.0} mm of the body \
             at x {:.0} y {:.0} z {:.0} cm)",
            a_max * 2. * 100.,
            lo * 100.,
            hi * 100.,
            a * 2. * 100.,
            b * 2. * 100.,
            d * 1000.,
            at.x * 100.,
            at.y * 100.,
            at.z * 100.
        ));
    };
    let placed: Vec<String> = d.sleeves.iter().map(|(id, ..)| id.clone()).collect();
    for p in d.pieces.iter_mut().filter(|p| !placed.contains(&p.id)) {
        let r = ring_of(p);
        let (origin_z, wr) = wrap_of(&r, a, b, flare);
        p.origin.z = origin_z;
        if std::env::var_os("CORSET_DEBUG").is_some() {
            eprintln!(
                "  {}: ring gap {:.3}, top {:.3} down, half width {:.4} (base {:.4}), flare {flare:.2}",
                p.id,
                r.gap,
                r.top_down,
                wr.half_width_m.unwrap_or(0.),
                a
            );
        }
        d.wraps.push((p.id.clone(), wr));
    }
    Ok((a, b, flare))
}
