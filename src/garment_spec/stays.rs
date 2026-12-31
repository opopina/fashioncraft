//! Stays and corset bodices of 1598 to 1793, cut on the basic block: a back panel laced at
//! the centre back, a front panel, up to three panels between, straps over the shoulders and
//! tabs below the waist that spread over the hips. The method is Mandy Barrington's (*Stays
//! and Corsets*, Volumes 1 and 2), re-expressed as in `corset.rs`: the panels' widths are
//! held as shares of the reduced half girths on the block's bust line and the waist, the
//! necklines, armholes, strap seats and hems are set out from the avatar's own lines (the
//! underarm, the across-back and across-chest lines, the shoulder line, the waist and the hip
//! drop), and nothing is copied from the books.
//!
//! The block lines. The books draft on a female basic block whose "bust line" lies at the
//! underarm, its across-back line halfway from the nape to that, its shoulder line halfway
//! again less 2 cm, its across-chest line a tenth of the nape-to-waist above the bust line;
//! the mid-hip, high-hip and lower mid-hip lines divide the waist-to-hip drop. The avatar's
//! stations stand in for them. A block's "bust" widths are laid on the underarm line (the
//! 1793's on the point-to-point line, the fullest bust); where the avatar's chest at the
//! underarm is larger than its bust, as a small bust on a broad ribcage is, the widths are
//! laid on that girth instead, so the top is not cut tight.
//!
//! Tabs are grown on (the 1598's are cut separately in the book and sewn to the waist);
//! straps are straight strips sewn to the back's shoulder seat and to the front's landing
//! (the books tie them); the 1735's stomacher is tacked to the fronts' top corners and lies
//! outside the lacing rather than behind it (the start cannot put it inside the fronts).
//!
//! The start. A corset's ring, sized to pass between the torso and the arms at the armpit,
//! cannot hold cloth that rises above the armpit beside the arm, as a stays' shoulder
//! points and armholes do (the shoulders are wider than the ring, so the ring runs through
//! them there). The stays start as the bodice does: the back panels flat behind the body
//! and the front panels flat in front of it, each sheet pushed out until every point of it
//! lies clear of the avatar's surface, arms included, the halves and neighbours a layer
//! apart, the straps flat above the shoulders; the seams and the lacing draw them round.
//! The left pieces are the right ones placed mirrored, not mirrored outlines.
use super::corset::{
    CHANNEL, EDGE_BOW, EYELET_CHANNEL, LAYER_GAP, arm_free_height, chain_in_order, internal_line,
    lace_centre, wrap,
};
use super::outerwear::sew_flat;
use super::underwear::samples;
use super::{Body, CorsetStyle, Draft, GarmentSpec, Piece, Seg, curved, seg};
use crate::avatar::MeshCollider;
use crate::garment::template::Placement;
use glam::{DVec2, DVec3};

/// A height on the body: a block line and so many centimetres up from it (on a 1.75 m
/// body), or a share of the way between two lines.
#[derive(Clone, Copy)]
enum H {
    /// The block's bust line: the underarm.
    Underarm(f64),
    /// The fullest bust (the point-to-point line).
    Bust(f64),
    AcrossBack(f64),
    AcrossChest(f64),
    /// So far down from the shoulder line toward the across-back line, as a share.
    ShoulderDown(f64),
    /// So far up from the underarm toward the shoulder line, as a share.
    UnderarmUp(f64),
    /// So far up from the fullest bust toward the shoulder line, as a share.
    BustUp(f64),
    Waist(f64),
    /// So far down from the waist as a share of the waist-to-hip drop (the high-hip line a
    /// quarter, the mid-hip half, the lower mid-hip three quarters, the hip line one), and
    /// so many centimetres up from there.
    Drop(f64, f64),
}

/// Where a block measures its panels' top widths.
#[derive(Clone, Copy, PartialEq)]
enum Row {
    Underarm,
    Bust,
}

/// Where a back panel's shoulder point lies across: a share of the back panel's top-row
/// width, or of the half across-back (the panel's top may be wider than its body).
#[derive(Clone, Copy)]
enum SpX {
    Panel(f64),
    AcrossBack(f64),
}

/// The back panel's top: from the centre-back top (the panel's `top[0]`) to the end of the
/// neck edge, on to the shoulder point, and the armhole down to the panel's front top
/// corner. The last `seat` centimetres before the shoulder point (or, `seat_beyond`, the
/// seat running across from it) take the strap.
struct Back {
    neck: Option<(SpX, H)>,
    shoulder: (SpX, H),
    seat: f64,
    seat_beyond: bool,
}

/// The front panel's top: the armhole from its back top corner up to the strap point (a
/// share of the front's top-row width in from the centre front, and a height), the landing
/// the strap ties to, and the neckline down to the centre-front top. A strap grown on the
/// front (`grown`: how far it rises above the shoulder line, and its width) replaces the
/// landing.
struct Front {
    strap: (f64, H),
    landing: f64,
    neck_bow: f64,
    grown: Option<(f64, f64)>,
    cf: H,
}

#[derive(Clone, Copy)]
enum Closure {
    /// The fronts sewn together down the centre front.
    Seam,
    /// Laced through eyelets beside the centre front, the edges held this far apart at the
    /// top (centimetres) closing to the waist, or a stomacher's width apart when there is one.
    Laced(f64),
}

/// One panel's shape beyond its widths.
struct Panel {
    /// Its top corners' heights, `[back, front]` (the back panel's `[centre back, front]`,
    /// the front panel's `[back, centre front]`).
    top: [H; 2],
    /// The top edge's bow between the corners, centimetres, up positive.
    top_bow: f64,
    /// Its hem corners' heights, `[back, front]`.
    bottom: [H; 2],
    /// The hem's bow, centimetres, up positive (a hem that dips to a point is left straight
    /// between its corners).
    hem_bow: f64,
    /// How many tabs its hem is cut into (0: a plain hem that may be sewn to its neighbour's).
    tabs: u8,
    /// How much of the waist, from the back edge, the tabs cover (1 for all of it).
    tab_span: f64,
    /// The share of its width lying toward the centre back of its guide line, at the top row
    /// and the waist.
    lean: [f64; 2],
}

const P: Panel = Panel {
    top: [H::Underarm(0.), H::Underarm(0.)],
    top_bow: 0.,
    bottom: [H::Waist(0.), H::Waist(0.)],
    hem_bow: 0.,
    tabs: 0,
    tab_span: 1.,
    lean: [0.5, 0.5],
};

struct StaysStyle {
    name: &'static str,
    row: Row,
    /// Each panel's share of the half reduced girth at the top row and the waist; a
    /// stomacher's share last when there is one.
    bust: &'static [f64],
    waist: &'static [f64],
    stomacher: bool,
    /// Taken off the body's top-row and waist girths, metres on a 1.75 m body.
    reduction: [f64; 2],
    panels: &'static [Panel],
    back: Back,
    front: Front,
    /// The straps' width, centimetres (0: none, or grown on the front).
    strap: f64,
    closure: Closure,
    description: &'static str,
    not_built: &'static str,
}

/// How far apart neighbouring panels lie in the flat at the top row.
const GAP: f64 = 0.03;
/// How far either side of the body's side a top corner is held under the arm (the A-pose
/// arm's root spans about this much of the side, front and back).
const ARM_ZONE: f64 = 0.10;
/// A slit between two tabs: its width at the hem and how far below the waist its apex lies.
const SLIT: f64 = 0.006;
const SLIT_APEX: f64 = 0.008;
/// How far a tabbed hem flares beyond the waist corners, per metre of its depth.
const TAB_FLARE: f64 = 0.15;

const STAYS_1598: StaysStyle = StaysStyle {
    name: "1598 pair of bodies",
    row: Row::Underarm,
    bust: &[0.395, 0.605],
    waist: &[0.255, 0.745],
    stomacher: false,
    reduction: [0.02, 0.05],
    panels: &[
        Panel {
            top: [H::AcrossBack(0.3), H::Underarm(1.5)],
            bottom: [H::Waist(-1.), H::Waist(-5.)],
            tabs: 1,
            ..P
        },
        Panel {
            top: [H::Underarm(1.5), H::AcrossChest(0.)],
            bottom: [H::Waist(-5.), H::Drop(0.75, 0.)],
            tabs: 2,
            tab_span: 0.45,
            ..P
        },
    ],
    back: Back {
        neck: Some((SpX::Panel(0.75), H::AcrossBack(1.3))),
        shoulder: (SpX::Panel(0.75), H::ShoulderDown(0.12)),
        seat: 4.,
        seat_beyond: true,
    },
    front: Front {
        strap: (0.72, H::UnderarmUp(0.5)),
        landing: 4.,
        neck_bow: -1.,
        grown: None,
        cf: H::AcrossChest(0.),
    },
    strap: 4.,
    closure: Closure::Seam,
    description: "a wide front panel and two narrow back panels of corded silk, the back \
                  laced, straps, the front cut high and pointed low over the stomach, tabs \
                  at the waist (grown on here; the original's are sewn on)",
    not_built: "the shaped bones under the bust (the panels are stiffened as interfaced cloth)",
};

const STAYS_1680: StaysStyle = StaysStyle {
    name: "1680–1700 cream silk corset bodice",
    row: Row::Underarm,
    bust: &[0.133, 0.467, 0.4],
    waist: &[0.056, 0.860, 0.084],
    stomacher: false,
    reduction: [0.02, 0.05],
    panels: &[
        Panel {
            top: [H::ShoulderDown(0.33), H::Underarm(0.)],
            bottom: [H::Drop(0.875, 0.), H::Drop(0.875, 0.)],
            ..P
        },
        Panel {
            top: [H::Underarm(2.5), H::Underarm(2.5)],
            top_bow: -1.5,
            bottom: [H::Drop(0.875, 0.), H::Drop(0.78, 0.)],
            hem_bow: 4.,
            tabs: 8,
            lean: [0.6, 0.5],
            ..P
        },
        Panel {
            top: [H::Underarm(1.), H::AcrossChest(-1.)],
            bottom: [H::Drop(0.8, 0.), H::Drop(0.8, 0.)],
            ..P
        },
    ],
    back: Back {
        neck: Some((SpX::AcrossBack(0.4), H::AcrossBack(1.))),
        shoulder: (SpX::AcrossBack(0.8), H::AcrossBack(0.)),
        seat: 5.,
        seat_beyond: false,
    },
    front: Front {
        strap: (0.98, H::AcrossChest(1.4)),
        landing: 5.,
        neck_bow: -0.5,
        grown: None,
        cf: H::AcrossChest(-1.),
    },
    strap: 5.,
    closure: Closure::Seam,
    description: "a long narrow back panel laced down the centre back, a wide side panel cut \
                  into long thin tabs, a front panel pointed low in front, straps across the \
                  top of the arm and a wide straight neckline",
    not_built: "its full boning (the panels are stiffened as interfaced cloth) and the silk \
                top layer's own seam lines",
};

const STAYS_1735: StaysStyle = StaysStyle {
    name: "1735–50 fully-boned corset bodice",
    row: Row::Underarm,
    bust: &[0.136, 0.213, 0.233, 0.303, 0.115],
    waist: &[0.070, 0.312, 0.340, 0.182, 0.095],
    stomacher: true,
    reduction: [0.02, 0.05],
    panels: &[
        Panel {
            top: [H::ShoulderDown(0.33), H::ShoulderDown(0.33)],
            bottom: [H::Drop(0.667, 0.), H::Drop(0.5, 0.)],
            tabs: 1,
            ..P
        },
        Panel {
            top: [H::ShoulderDown(0.33), H::Underarm(1.)],
            top_bow: -1.5,
            bottom: [H::Drop(0.5, -0.5), H::Drop(0.5, -0.5)],
            tabs: 3,
            lean: [0., 0.],
            ..P
        },
        Panel {
            top: [H::Underarm(1.5), H::Underarm(0.)],
            top_bow: -0.5,
            bottom: [H::Drop(0.5, -1.), H::Drop(0.5, -1.)],
            tabs: 3,
            lean: [0.5, 0.333],
            ..P
        },
        Panel {
            top: [H::Underarm(0.), H::Underarm(0.)],
            bottom: [H::Drop(0.33, 0.), H::Drop(0.5, -1.)],
            tabs: 1,
            ..P
        },
    ],
    back: Back {
        neck: None,
        shoulder: (SpX::Panel(1.), H::ShoulderDown(0.33)),
        seat: 3.5,
        seat_beyond: false,
    },
    front: Front {
        strap: (0.667, H::UnderarmUp(0.45)),
        landing: 3.5,
        neck_bow: -1.5,
        grown: None,
        cf: H::Underarm(0.),
    },
    strap: 3.5,
    closure: Closure::Laced(0.),
    description: "a blue silk brocade bodice of four panels a side and straps, laced at the \
                  back and at the front over a stomacher, cut into tabs below the waist",
    not_built: "its full boning (the panels are stiffened as interfaced cloth); the stomacher \
                is tacked to the fronts and lies over the lacing",
};

const STAYS_1760_BROCADE: StaysStyle = StaysStyle {
    name: "1760 silk brocade corset bodice",
    row: Row::Underarm,
    bust: &[0.387, 0.159, 0.454],
    waist: &[0.442, 0.309, 0.249],
    stomacher: false,
    reduction: [0.02, 0.05],
    panels: &[
        Panel {
            top: [H::ShoulderDown(0.), H::Underarm(0.7)],
            bottom: [H::Waist(-1.), H::Waist(0.)],
            ..P
        },
        Panel {
            top: [H::Underarm(0.), H::Underarm(0.)],
            top_bow: -0.5,
            bottom: [H::Waist(0.), H::Drop(0.4, 0.)],
            hem_bow: 1.5,
            ..P
        },
        Panel {
            top: [H::Underarm(0.), H::Underarm(0.)],
            bottom: [H::Drop(0.4, 0.), H::Drop(0.75, 0.)],
            ..P
        },
    ],
    back: Back {
        neck: Some((SpX::AcrossBack(0.5), H::ShoulderDown(-0.1))),
        shoulder: (SpX::AcrossBack(0.9), H::ShoulderDown(0.33)),
        seat: 3.,
        seat_beyond: false,
    },
    front: Front {
        strap: (0.5, H::UnderarmUp(0.6)),
        landing: 3.,
        neck_bow: -3.,
        grown: None,
        cf: H::Underarm(0.),
    },
    strap: 3.,
    closure: Closure::Seam,
    description: "an orchid-pink silk brocade bodice of three panels a side without tabs, its \
                  back cut up to the shoulders and laced, straps sewn to the back's shoulders, \
                  pointed low in front",
    not_built: "its full boning and the horizontal shaping bones across the front; the straps \
                are cut separately (the original's are grown on the fronts)",
};

const STAYS_1760_STRAPLESS: StaysStyle = StaysStyle {
    name: "1760 strapless stays",
    row: Row::Underarm,
    bust: &[0.133, 0.115, 0.133, 0.115, 0.503],
    waist: &[0.147, 0.305, 0.185, 0.142, 0.221],
    stomacher: false,
    reduction: [0.02, 0.05],
    panels: &[
        Panel {
            top: [H::AcrossBack(0.7), H::AcrossBack(0.7)],
            bottom: [H::Drop(0.5, 0.), H::Drop(0.375, 0.)],
            tabs: 1,
            ..P
        },
        Panel {
            top: [H::AcrossBack(0.7), H::AcrossBack(0.)],
            bottom: [H::Drop(0.375, 0.), H::Drop(0.4, 0.)],
            tabs: 3,
            lean: [0.6, 0.5],
            ..P
        },
        Panel {
            top: [H::AcrossBack(-1.), H::Underarm(1.2)],
            top_bow: -1.,
            bottom: [H::Drop(0.5, 0.), H::Drop(0.625, 0.)],
            tabs: 2,
            lean: [0., 1.],
            ..P
        },
        Panel {
            top: [H::Underarm(1.), H::Underarm(0.7)],
            bottom: [H::Drop(0.75, 0.), H::Drop(0.75, 0.)],
            tabs: 2,
            lean: [0.84, 0.5],
            ..P
        },
        Panel {
            top: [H::Underarm(0.), H::Underarm(-1.)],
            bottom: [H::Drop(0.25, 0.), H::Drop(0.583, 0.)],
            tabs: 1,
            ..P
        },
    ],
    back: Back {
        neck: None,
        shoulder: (SpX::AcrossBack(0.33), H::AcrossBack(0.7)),
        seat: 0.,
        seat_beyond: false,
    },
    front: Front {
        strap: (0.6, H::AcrossChest(0.)),
        landing: 1.2,
        neck_bow: -0.3,
        grown: None,
        cf: H::Underarm(-1.),
    },
    strap: 0.,
    closure: Closure::Seam,
    description: "buff cotton stays of five panels a side set on the slant, no straps, a wide \
                  low neckline, laced at the back, cut into tabs below the waist",
    not_built: "its full boning (the panels are stiffened as interfaced cloth) and the \
                optional strap",
};

const STAYS_1776: StaysStyle = StaysStyle {
    name: "1776 half-boned stays",
    row: Row::Underarm,
    bust: &[0.41, 0.59],
    waist: &[0.40, 0.60],
    stomacher: false,
    reduction: [0.02, 0.05],
    panels: &[
        Panel {
            top: [H::AcrossBack(1.5), H::Underarm(0.)],
            bottom: [H::Drop(0.75, 0.), H::Drop(0.25, -1.)],
            tabs: 4,
            ..P
        },
        Panel {
            top: [H::Underarm(0.), H::Underarm(0.)],
            bottom: [H::Drop(0.25, -1.), H::Drop(0.75, -1.)],
            tabs: 5,
            ..P
        },
    ],
    back: Back {
        neck: Some((SpX::AcrossBack(0.4), H::AcrossBack(2.5))),
        shoulder: (SpX::Panel(0.75), H::AcrossBack(0.)),
        seat: 3.,
        seat_beyond: false,
    },
    front: Front {
        strap: (0.667, H::UnderarmUp(0.5)),
        landing: 3.,
        neck_bow: -3.,
        grown: None,
        cf: H::Underarm(0.),
    },
    strap: 3.,
    closure: Closure::Seam,
    description: "two back and two front panels and two straps, the shape in the slant of \
                  the bones rather than in seams, a long straight back, the back laced, tabs \
                  flaring from the waist over the hips",
    not_built: "the diagonal and the horizontal shaping bones (the panels are stiffened as \
                interfaced cloth)",
};

const STAYS_1785: StaysStyle = StaysStyle {
    name: "1785–88 half-boned stays",
    row: Row::Underarm,
    bust: &[0.169, 0.087, 0.262, 0.482],
    waist: &[0.182, 0.298, 0.361, 0.158],
    stomacher: false,
    reduction: [0.02, 0.05],
    panels: &[
        Panel {
            top: [H::AcrossBack(1.5), H::UnderarmUp(0.37)],
            bottom: [H::Drop(0.5, -1.5), H::Drop(0.5, 0.)],
            tabs: 1,
            ..P
        },
        Panel {
            top: [H::UnderarmUp(0.37), H::UnderarmUp(0.37)],
            bottom: [H::Drop(0.5, 0.), H::Drop(0.4, 0.)],
            tabs: 3,
            ..P
        },
        Panel {
            top: [H::Underarm(2.), H::Underarm(0.5)],
            top_bow: -0.5,
            bottom: [H::Drop(0.375, 0.), H::Drop(0.5, 0.)],
            tabs: 3,
            lean: [0.667, 0.5],
            ..P
        },
        Panel {
            top: [H::Underarm(0.), H::Underarm(-1.)],
            bottom: [H::Drop(0.25, -1.), H::Drop(0.25, -1.)],
            tabs: 1,
            ..P
        },
    ],
    back: Back {
        neck: Some((SpX::AcrossBack(0.33), H::AcrossBack(2.5))),
        shoulder: (SpX::Panel(1.), H::UnderarmUp(0.37)),
        seat: 3.,
        seat_beyond: false,
    },
    front: Front {
        strap: (0.75, H::UnderarmUp(0.2)),
        landing: 1.5,
        neck_bow: -1.,
        grown: None,
        cf: H::Underarm(-1.),
    },
    strap: 3.,
    closure: Closure::Seam,
    description: "brown cotton twill stays of four panels a side with straps tied at the \
                  front, a low neckline and a short body for the high waist of the 1780s, \
                  laced at the back, tabs spreading over the hips",
    not_built: "the stepped back panel (drawn as a plain top here), the diagonal bones and \
                the decorative front lacing",
};

const STAYS_1793: StaysStyle = StaysStyle {
    name: "1793 fully-boned short stays",
    row: Row::Bust,
    bust: &[0.123, 0.287, 0.59],
    waist: &[0.123, 0.428, 0.449],
    stomacher: false,
    reduction: [0.02, 0.05],
    panels: &[
        Panel {
            top: [H::AcrossBack(2.5), H::AcrossBack(1.5)],
            bottom: [H::Drop(0.5, -2.5), H::Drop(0.5, -2.5)],
            ..P
        },
        Panel {
            top: [H::AcrossBack(1.5), H::Bust(0.)],
            top_bow: -3.,
            bottom: [H::Drop(0.5, -2.5), H::Drop(0.167, 0.)],
            hem_bow: 1.,
            lean: [0.5, 0.],
            ..P
        },
        Panel {
            top: [H::Bust(0.), H::Bust(0.)],
            bottom: [H::Drop(0.167, 0.), H::Drop(0.5, 0.)],
            hem_bow: 1.5,
            ..P
        },
    ],
    back: Back {
        neck: Some((SpX::AcrossBack(0.25), H::AcrossBack(3.))),
        shoulder: (SpX::AcrossBack(0.5), H::AcrossBack(1.5)),
        seat: 4.,
        seat_beyond: false,
    },
    front: Front {
        strap: (0.5, H::BustUp(0.4)),
        landing: 3.,
        neck_bow: -3.,
        grown: None,
        cf: H::Bust(0.),
    },
    strap: 4.,
    closure: Closure::Laced(2.),
    description: "short stays of three panels a side and straps, without tabs, a very low \
                  front and a long centre back, laced at the back and at the front, the \
                  bust widths taken on the fullest bust",
    not_built: "its full boning and the horizontal bones round the armhole (the panels are \
                stiffened as interfaced cloth)",
};

/// A corset with shoulders after Powell's *Lingerie Design* (2016): the close-fitting sloper
/// with its side seams curved in a centimetre at the waist and out over the hips (Dior's New
/// Look hourglass), cut into panels with the darts moved into the seams, shoulders kept so
/// that straps, cap sleeves, a collar or a lapel can be added. Re-expressed on the stays
/// engine: four panels a side from the bust row to the hip line, the back panel rising to the
/// shoulder, the front to a strap point, 4 cm straps over the shoulders, sewn at the centre
/// front and laced at the back; no tabs.
const CORSET_SHOULDERS: StaysStyle = StaysStyle {
    name: "corset with shoulders",
    row: Row::Bust,
    bust: &[0.25, 0.25, 0.25, 0.25],
    waist: &[0.24, 0.26, 0.26, 0.24],
    stomacher: false,
    reduction: [0.02, 0.05],
    panels: &[
        Panel {
            top: [H::AcrossBack(0.5), H::Bust(1.)],
            bottom: [H::Drop(1., 0.), H::Drop(1., 0.)],
            ..P
        },
        Panel {
            top: [H::Bust(1.), H::Bust(2.)],
            bottom: [H::Drop(1., 0.), H::Drop(1., 0.)],
            ..P
        },
        Panel {
            top: [H::Bust(2.), H::Bust(2.)],
            bottom: [H::Drop(1., 0.), H::Drop(1., 0.)],
            ..P
        },
        Panel {
            top: [H::Bust(2.), H::BustUp(0.4)],
            bottom: [H::Drop(1., 0.), H::Drop(1., -1.)],
            ..P
        },
    ],
    back: Back {
        neck: Some((SpX::AcrossBack(0.4), H::AcrossBack(2.))),
        shoulder: (SpX::Panel(0.8), H::ShoulderDown(0.1)),
        seat: 4.,
        seat_beyond: false,
    },
    front: Front {
        strap: (0.6, H::BustUp(0.5)),
        landing: 4.,
        neck_bow: -2.,
        grown: None,
        cf: H::BustUp(0.4),
    },
    strap: 4.,
    closure: Closure::Seam,
    description: "four panels a side from the shoulders to the hip, the hourglass of the New \
                  Look, straps over the shoulders, sewn at the front and laced at the back",
    not_built: "its cap sleeves, collar and lapel options, the optional hip panel and its boning \
                (the panels are stiffened as interfaced cloth)",
};

fn style_of(style: CorsetStyle) -> &'static StaysStyle {
    match style {
        CorsetStyle::CorsetShoulders => &CORSET_SHOULDERS,
        CorsetStyle::Stays1598 => &STAYS_1598,
        CorsetStyle::Stays1680 => &STAYS_1680,
        CorsetStyle::Stays1735 => &STAYS_1735,
        CorsetStyle::Stays1760Brocade => &STAYS_1760_BROCADE,
        CorsetStyle::Stays1760Strapless => &STAYS_1760_STRAPLESS,
        CorsetStyle::Stays1776 => &STAYS_1776,
        CorsetStyle::Stays1785 => &STAYS_1785,
        CorsetStyle::Stays1793 => &STAYS_1793,
        _ => unreachable!("a corset is drafted by corset or corset_gusset"),
    }
}

/// Every stays block.
pub(super) const ALL: [CorsetStyle; 9] = [
    CorsetStyle::Stays1598,
    CorsetStyle::Stays1680,
    CorsetStyle::Stays1735,
    CorsetStyle::Stays1760Brocade,
    CorsetStyle::Stays1760Strapless,
    CorsetStyle::Stays1776,
    CorsetStyle::Stays1785,
    CorsetStyle::Stays1793,
    CorsetStyle::CorsetShoulders,
];

pub(super) fn is_stays(style: CorsetStyle) -> bool {
    ALL.contains(&style)
}

pub(super) fn name_of(style: CorsetStyle) -> &'static str {
    style_of(style).name
}

/// The block's lines on the avatar, world heights.
struct Lines {
    s: f64,
    underarm: f64,
    bust: f64,
    across_back: f64,
    across_chest: f64,
    shoulder: f64,
    waist: f64,
    hip: f64,
    arm_free: f64,
    half_across_back: f64,
}

impl Lines {
    fn of(body: &Body) -> Self {
        let s = body.scale();
        let nape = body.shoulder_y;
        let underarm = body.underarm_y;
        let across_back = underarm + (nape - underarm) / 2.;
        let shoulder = nape - ((nape - across_back) / 2. - 0.02 * s);
        let across_chest = underarm + 0.1 * (nape - body.waist_y);
        Self {
            s,
            underarm,
            bust: body.bust_y,
            across_back,
            across_chest,
            shoulder,
            waist: body.waist_y,
            hip: body.hip_y,
            arm_free: arm_free_height(body),
            half_across_back: body.shoulders / 2. - 0.02 * s,
        }
    }
    fn h(&self, h: H) -> f64 {
        let cm = |v: f64| v / 100. * self.s;
        match h {
            H::Underarm(c) => self.underarm + cm(c),
            H::Bust(c) => self.bust + cm(c),
            H::AcrossBack(c) => self.across_back + cm(c),
            H::AcrossChest(c) => self.across_chest + cm(c),
            H::ShoulderDown(sh) => self.shoulder - sh * (self.shoulder - self.across_back),
            H::UnderarmUp(sh) => self.underarm + sh * (self.shoulder - self.underarm),
            H::BustUp(sh) => self.bust + sh * (self.shoulder - self.bust),
            H::Waist(c) => self.waist + cm(c),
            H::Drop(sh, c) => self.waist - sh * (self.waist - self.hip) + cm(c),
        }
    }
}

/// Drafts a stays block for `body` into `d`.
pub(super) fn draft(
    d: &mut Draft,
    spec: &GarmentSpec,
    body: &Body,
    vertices: Option<&[DVec3]>,
) -> Result<(), String> {
    let st = style_of(spec.corset.unwrap_or_default());
    let ln = Lines::of(body);
    let s = ln.s;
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
    // The block's top-row reduction in the same proportion as the waist reduction asked for.
    let share = if st.reduction[1] > 0. {
        reduction / (st.reduction[1] * s)
    } else {
        1.
    };
    let top_reduction = st.reduction[0] * s * share;
    let row_y = match st.row {
        Row::Underarm => ln.underarm,
        Row::Bust => ln.bust,
    };
    // The girth the top widths are laid on: the bust, or the chest at the underarm where
    // that is larger (a small bust on a broad ribcage).
    let row_girth = match st.row {
        Row::Underarm => body.bust.max(body.girth_at(ln.underarm - 0.01)),
        Row::Bust => body.bust,
    };
    let hb = (row_girth - top_reduction) / 2.;
    let hw = (body.waist - reduction) / 2.;
    let n = st.panels.len();
    debug_assert_eq!(st.bust.len(), n + usize::from(st.stomacher));
    let bw: Vec<f64> = (0..n).map(|k| st.bust[k] * hb).collect();
    let ww: Vec<f64> = (0..n).map(|k| st.waist[k] * hw).collect();
    let (st_b, st_w) = if st.stomacher {
        (st.bust[n] * hb, st.waist[n] * hw)
    } else {
        (0., 0.)
    };
    let gap = GAP * s;
    // The frame: the back panel against the centre back, the front against the centre
    // front (less a stomacher's half width), the rest spaced evenly between by their waists.
    let frame = bw.iter().sum::<f64>() + (n - 1) as f64 * gap + st_b;
    let mut centre = vec![0.; n];
    centre[0] = ww[0] / 2.;
    centre[n - 1] = frame - st_w - ww[n - 1] / 2.;
    let (a0, b0) = (ww[0], frame - st_w - ww[n - 1]);
    for (k, c) in centre.iter_mut().enumerate().take(n - 1).skip(1) {
        *c = a0 + (b0 - a0) * k as f64 / (n - 1) as f64;
    }
    // The body's side in the frame: where the top widths reach half the half girth.
    let mut x_side = frame / 2.;
    let mut run = 0.;
    for k in 0..n {
        let start = if k == 0 {
            0.
        } else {
            centre[k] - st.panels[k].lean[0] * bw[k]
        };
        if run + bw[k] >= hb / 2. {
            x_side = start + (hb / 2. - run);
            break;
        }
        run += bw[k];
    }
    // Corners at the top row and the waist, `[back, front]` of each panel.
    let mut b = vec![[DVec2::ZERO; 2]; n];
    let mut w = vec![[DVec2::ZERO; 2]; n];
    for k in 0..n {
        let p = &st.panels[k];
        let (bx0, wx0) = if k == 0 {
            (0., 0.)
        } else {
            (centre[k] - p.lean[0] * bw[k], centre[k] - p.lean[1] * ww[k])
        };
        let (bx1, wx1) = if k == n - 1 {
            (frame - st_b, frame - st_w)
        } else {
            (bx0 + bw[k], wx0 + ww[k])
        };
        b[k] = [DVec2::new(bx0, row_y), DVec2::new(bx1, row_y)];
        w[k] = [DVec2::new(wx0, ln.waist), DVec2::new(wx1, ln.waist)];
    }
    // The side panels: middle panels whose middle lies within a third of the half girth of
    // the body's side. They start bent round the side on the ring, as the corsets' gores
    // do, since neither flat sheet can hold a panel that belongs at the side (laid flat in
    // front or behind, a stiffened side panel hung out beside the body and its seams
    // never drew it round). The backs and fronts start on the sheets.
    let straddles: Vec<bool> = (0..n)
        .map(|k| k != 0 && k != n - 1 && (centre[k] - x_side).abs() < 0.35 * hb)
        .collect();
    // A point on an edge's line through its waist and top-row corners at height `y`.
    let on_edge = |w: DVec2, b: DVec2, y: f64| -> DVec2 {
        let dir = b - w;
        if dir.y.abs() < 1e-9 {
            return DVec2::new(b.x, y);
        }
        w + dir * ((y - w.y) / dir.y)
    };
    let near_arm = |x: f64| (x - x_side).abs() < ARM_ZONE * s;
    let cap = |x: f64, y: f64| if near_arm(x) { y.min(ln.arm_free) } else { y };
    // Top corners: the back panel's front corner, the front panel's back corner and the
    // middle panels' corners under the arm where they lie near the body's side, and both
    // corners of a panel across the side (it starts bent round the side, where the arm
    // hangs over its whole top).
    let mut t = vec![[DVec2::ZERO; 2]; n];
    for k in 0..n {
        let p = &st.panels[k];
        for side in 0..2 {
            let y = ln.h(p.top[side]);
            let y = if (k == 0 && side == 0) || (k == n - 1 && side == 1) {
                y
            } else if straddles[k] {
                y.min(ln.arm_free)
            } else {
                cap(b[k][side].x, y)
            };
            t[k][side] = on_edge(w[k][side], b[k][side], y);
            // A corner held under the arm below the row: the row corner moves down to it.
            if y < row_y {
                b[k][side] = t[k][side];
            }
        }
    }
    // The back's shoulder point and the front's strap point. Where the shoulder point lies
    // at or beyond the back's front top corner (a back whose top is wider than its body: the
    // 1793's, the 1680's), the corner is the shoulder point itself and the edge runs from it
    // down through the top-row corner; where the strap point lies at or behind the front's
    // back top corner (the 1680's, at the side), likewise.
    let x_of = |sp: SpX| match sp {
        SpX::Panel(share) => share * bw[0],
        SpX::AcrossBack(share) => share * ln.half_across_back,
    };
    let mut shoulder_pt = DVec2::new(x_of(st.back.shoulder.0), ln.h(st.back.shoulder.1));
    let mut strap_pt = DVec2::new(
        frame - st_b - st.front.strap.0 * bw[n - 1],
        ln.h(st.front.strap.1),
    );
    let merged_shoulder = shoulder_pt.x >= t[0][1].x - 0.005;
    if merged_shoulder {
        t[0][1] = shoulder_pt;
    }
    let merged_strap = strap_pt.x <= t[n - 1][0].x + 0.005;
    if merged_strap {
        t[n - 1][0] = strap_pt;
    }
    // Neighbouring edges exactly as long above the waist: the longer side's top corner comes
    // down its edge (through its top-row corner if it must, which then moves down with it),
    // and what that cannot take the shorter side's corner goes up its own edge, never above
    // the arm where it is held under it.
    let above = |t: DVec2, b: DVec2, w: DVec2| t.distance(b) + b.distance(w);
    let caps: Vec<[f64; 2]> = (0..n)
        .map(|k| {
            [0, 1].map(|side| {
                if (k == 0 && side == 0) || (k == n - 1 && side == 1) {
                    f64::INFINITY
                } else if straddles[k] || near_arm(b[k][side].x) {
                    ln.arm_free
                } else {
                    f64::INFINITY
                }
            })
        })
        .collect();
    for k in 0..n - 1 {
        let la = above(t[k][1], b[k][1], w[k][1]);
        let lb = above(t[k + 1][0], b[k + 1][0], w[k + 1][0]);
        let (long, short, diff) = if la > lb {
            ((k, 1), (k + 1, 0), la - lb)
        } else {
            ((k + 1, 0), (k, 1), lb - la)
        };
        let (lk, ls) = (long.0, long.1);
        let (sk, ss) = (short.0, short.1);
        // Down the longer edge, keeping 3 cm above the waist.
        let edge_len = above(t[lk][ls], b[lk][ls], w[lk][ls]);
        let cut = diff.min((edge_len - 0.03).max(0.));
        let top_len = t[lk][ls].distance(b[lk][ls]);
        if cut <= top_len {
            let dir = (t[lk][ls] - b[lk][ls]).normalize_or_zero();
            t[lk][ls] = b[lk][ls] + dir * (top_len - cut);
        } else {
            let dir = (b[lk][ls] - w[lk][ls]).normalize_or_zero();
            let below = cut - top_len;
            t[lk][ls] = b[lk][ls] - dir * below;
            b[lk][ls] = t[lk][ls];
        }
        // Up the shorter edge with the rest, as far as its cap allows.
        let rest = diff - cut;
        if rest > 1e-9 {
            let dir = (t[sk][ss] - w[sk][ss]).normalize_or_zero();
            let room = if dir.y > 1e-9 {
                ((caps[sk][ss] - t[sk][ss].y) / dir.y).max(0.)
            } else {
                rest
            };
            t[sk][ss] += dir * rest.min(room);
        }
    }
    // Hems: the corners along the edges' lines, or flared beyond the waist on a tabbed
    // panel; a seam sewn below the waist (neither panel tabbed) ends where both agree.
    let mut e = vec![[DVec2::ZERO; 2]; n];
    for k in 0..n {
        let p = &st.panels[k];
        for side in 0..2 {
            let y = ln.h(p.bottom[side]).min(ln.waist - 0.005);
            let centre_line = (k == 0 && side == 0) || (k == n - 1 && side == 1);
            e[k][side] = if p.tabs > 0 && !centre_line {
                let depth = ln.waist - y;
                let out = if side == 0 { -1. } else { 1. };
                DVec2::new(w[k][side].x + out * TAB_FLARE * depth, y)
            } else {
                on_edge(w[k][side], b[k][side], y)
            };
        }
    }
    // A hem never crosses the centre back (a back that narrows to a point runs down it) nor
    // its own back corner.
    for (k, ek) in e.iter_mut().enumerate() {
        if k == 0 {
            ek[0].x = 0.;
        }
        ek[1].x = ek[1].x.max(ek[0].x + 0.01);
    }
    for k in 0..n - 1 {
        if st.panels[k].tabs == 0 && st.panels[k + 1].tabs == 0 {
            let y = (e[k][1].y + e[k + 1][0].y) / 2.;
            let dir = ((w[k][1] - b[k][1]) + (w[k + 1][0] - b[k + 1][0])).normalize_or_zero();
            let along = if dir.y.abs() > 1e-9 {
                dir * ((y - ln.waist) / dir.y)
            } else {
                DVec2::new(0., y - ln.waist)
            };
            e[k][1] = w[k][1] + along;
            e[k + 1][0] = w[k + 1][0] + along;
        }
    }
    if merged_shoulder {
        shoulder_pt = t[0][1];
    }
    if merged_strap {
        strap_pt = t[n - 1][0];
    }
    // The frame's top: the highest point of any piece (a corner, the back's neck end or
    // shoulder point, the strap point, a grown strap's top, a stomacher's bowed top).
    let grown_top = st
        .front
        .grown
        .map_or(f64::NEG_INFINITY, |(up, _)| strap_pt.y + cm(up));
    let neck_top = st.back.neck.map_or(f64::NEG_INFINITY, |(_, nh)| ln.h(nh));
    let stomacher_top = if st.stomacher {
        ln.h(st.front.cf) + cm(1.)
    } else {
        f64::NEG_INFINITY
    };
    let top_y = t
        .iter()
        .flatten()
        .map(|p| p.y)
        .chain([
            shoulder_pt.y,
            strap_pt.y,
            grown_top,
            neck_top,
            stomacher_top,
        ])
        .fold(f64::NEG_INFINITY, f64::max)
        + 0.015;
    // Frame coordinates: x as drafted, y down from the top.
    let f = |p: DVec2| DVec2::new(p.x, top_y - p.y);
    let fseg = |p: DVec2, name: &str| seg(p.x, top_y - p.y, name);
    // A cubic from `a` to `b` bowing `by` metres to the left of the way a→b runs (in world
    // coordinates, y up): a top edge from back to front bows up with a positive `by`.
    let bowed = |a: DVec2, b: DVec2, by: f64, name: &str| -> Seg {
        let ch = b - a;
        let left = DVec2::new(-ch.y, ch.x).normalize_or_zero() * by;
        let (c1, c2) = (a + ch / 3. + left, a + ch * 2. / 3. + left);
        // Frame y runs down, so the control points flip with the points.
        curved(f(a), name, f(c1), f(c2))
    };
    let origin = DVec3::new(0., top_y, 0.);
    // The strap is as wide as the back's seat as drawn (the seat may be clipped by a short
    // top edge), and the front's landing is exactly that long.
    let mut seat_len = cm(st.back.seat);
    if st.strap > 0. {
        let sp = shoulder_pt;
        let from = match st.back.neck {
            Some((nx, nh)) => DVec2::new(x_of(nx), ln.h(nh)),
            None => t[0][0],
        };
        let room = if st.back.seat_beyond {
            seat_len
        } else if st.back.neck.is_some() {
            sp.distance(from)
        } else {
            sp.distance(from) * 0.5
        };
        seat_len = seat_len.min(room).max(0.01);
    }
    let landing = if st.strap > 0. {
        seat_len
    } else {
        cm(st.front.landing)
    };
    let mut outlines: Vec<(usize, Vec<Seg>)> = Vec::new();
    for k in 0..n {
        let p = &st.panels[k];
        let (tb, tf) = (t[k][0], t[k][1]);
        let (bb, bf) = (b[k][0], b[k][1]);
        let (wb, wf) = (w[k][0], w[k][1]);
        let (eb, ef) = (e[k][0], e[k][1]);
        let mut o: Vec<Seg> = Vec::new();
        // The top, from the back top corner to the front top corner.
        if k == 0 {
            let c = tb;
            let sp = shoulder_pt;
            if st.strap > 0. || st.back.seat > 0. {
                let seat = seat_len;
                match st.back.neck {
                    Some((nx, nh)) => {
                        let s0 = DVec2::new(x_of(nx), ln.h(nh));
                        o.push(bowed(c, s0, -0.005, "back-neck"));
                        if st.back.seat_beyond {
                            o.push(fseg(s0, "riser"));
                            o.push(fseg(sp, "shoulder"));
                            o.push(bowed(sp + DVec2::new(seat, 0.), tf, -0.015, "armhole"));
                        } else {
                            let dir = (sp - s0).normalize_or_zero();
                            let s1 = sp - dir * seat.min(sp.distance(s0));
                            o.push(fseg(s0, "back-yoke"));
                            o.push(fseg(s1, "shoulder"));
                            if sp.distance(tf) > 1e-6 {
                                o.push(bowed(sp, tf, -0.015, "armhole"));
                            }
                        }
                    }
                    None => {
                        let dir = (sp - c).normalize_or_zero();
                        let s1 = sp - dir * seat.min(sp.distance(c) * 0.5);
                        o.push(bowed(c, s1, 0.01, "back-yoke"));
                        o.push(fseg(s1, "shoulder"));
                        if sp.distance(tf) > 1e-6 {
                            o.push(bowed(sp, tf, -0.015, "armhole"));
                        }
                    }
                }
            } else {
                o.push(fseg(c, "top"));
                if sp.distance(tf) > 1e-6 {
                    o.push(bowed(sp, tf, -0.01, "armhole"));
                }
            }
        } else if k == n - 1 {
            let pt = strap_pt;
            if tb.distance(pt) > 1e-6 {
                o.push(bowed(tb, pt, -0.015, "armhole"));
            }
            match st.front.grown {
                Some((up, width)) => {
                    let (up, width) = (cm(up), cm(width));
                    let pu = pt + DVec2::new(0., up);
                    let pu2 = pu + DVec2::new(width, 0.);
                    let p2 = pt + DVec2::new(width, 0.);
                    o.push(fseg(pt, "strap-outer"));
                    o.push(fseg(pu, "strap-end"));
                    o.push(fseg(pu2, "strap-inner"));
                    o.push(bowed(p2, tf, cm(st.front.neck_bow), "neck"));
                }
                None => {
                    // Level, exactly as long as the strap is wide.
                    let p2 = pt + DVec2::new(landing, 0.);
                    o.push(fseg(pt, "landing"));
                    o.push(bowed(p2, tf, cm(st.front.neck_bow), "neck"));
                }
            }
        } else if b[k][0].x < x_side && b[k][1].x > x_side {
            // A panel across the body's side: its top dips under the arm there (the books'
            // deep concave between the panels' top corners is the armhole's bottom).
            let dip = DVec2::new(x_side, tb.y.min(tf.y).min(ln.arm_free) - 0.005);
            o.push(bowed(tb, dip, cm(p.top_bow).min(0.) / 2., "top"));
            o.push(bowed(dip, tf, cm(p.top_bow).min(0.) / 2., "top-2"));
        } else {
            o.push(bowed(tb, tf, cm(p.top_bow), "top"));
        }
        // The front edge down to the waist and the hem.
        if tf.distance(bf) > 1e-6 {
            o.push(fseg(tf, "front-top"));
        }
        o.push(fseg(bf, "front-bust"));
        o.push(fseg(wf, "front-waist"));
        // The hem, from the front hem corner back to the back one, cut into tabs.
        if p.tabs <= 1 {
            o.push(bowed(ef, eb, -cm(p.hem_bow), "hem"));
        } else {
            let count = p.tabs as usize;
            let mut cuts: Vec<(DVec2, DVec2, DVec2)> = Vec::new();
            for i in 1..count {
                let tt = p.tab_span * i as f64 / count as f64;
                let apex = wb.lerp(wf, tt) + DVec2::new(0., -SLIT_APEX * s);
                let foot = eb.lerp(ef, tt);
                let along = (ef - eb).normalize_or_zero() * (SLIT / 2. * s);
                cuts.push((foot + along, apex, foot - along));
            }
            // Walking from the front hem corner back: the cuts in reverse, each edge named
            // once (a polygon's edge names are unique).
            let mut at = ef;
            for (i, (foot_front, apex, foot_back)) in cuts.iter().rev().enumerate() {
                o.push(fseg(at, &format!("hem-{i}")));
                o.push(fseg(*foot_front, &format!("slit-{i}-front")));
                o.push(fseg(*apex, &format!("slit-{i}-back")));
                at = *foot_back;
            }
            o.push(fseg(at, &format!("hem-{}", cuts.len())));
        }
        o.push(fseg(eb, "back-waist"));
        o.push(fseg(wb, "back-bust"));
        if tb.distance(bb) > 1e-6 {
            o.push(fseg(bb, "back-top"));
        }
        // A bow's control points never cross the centre back: the flat start lays the pieces
        // as drawn, inside the frame.
        for sg in &mut o {
            if let Some(bd) = &mut sg.bend {
                bd[0].x = bd[0].x.max(0.);
                bd[1].x = bd[1].x.max(0.);
            }
        }
        outlines.push((k + 1, o));
    }
    let names: Vec<String> = (0..n)
        .map(|k| {
            if k == 0 {
                "back".to_owned()
            } else if k == n - 1 {
                "front".to_owned()
            } else {
                format!("side {k}")
            }
        })
        .collect();
    // Which sheet each panel starts on: in front of the body or behind it. A panel across
    // the body's side starts bent round it on the ring instead (its top dips under the arm
    // there), as a mirrored outline, the way the corsets' gores do.
    let in_front: Vec<bool> = (0..n).map(|k| centre[k] > x_side).collect();
    let mut placed: Vec<Placed> = Vec::new();
    let mut any_ring = false;
    for (k, o) in &outlines {
        let id = format!("panel-{k}-right");
        let left = format!("panel-{k}-left");
        if straddles[k - 1] {
            any_ring = true;
            d.pieces.push(Piece::new(
                &id,
                &format!("{} right", names[k - 1]),
                o.clone(),
                origin,
            ));
            d.pieces.push(Piece::new(
                &left,
                &format!("{} left", names[k - 1]),
                super::mirror_path(o, o[0].at),
                origin,
            ));
        } else {
            d.pieces.push(Piece::new(
                &id,
                &format!("{} right", names[k - 1]),
                o.clone(),
                origin,
            ));
            d.pieces.push(Piece::new(
                &left,
                &format!("{} left", names[k - 1]),
                o.clone(),
                origin,
            ));
            placed.push((id.clone(), in_front[k - 1], false, k % 2));
            placed.push((left.clone(), in_front[k - 1], true, 2 + k % 2));
        }
        if st.panels[k - 1].tabs > 1 {
            d.meshing_edge.insert(id, 0.012);
            d.meshing_edge.insert(left, 0.012);
        }
    }
    // The stomacher: one piece across the centre front, tacked to the fronts' top corners.
    if st.stomacher {
        let y_top = ln.h(st.front.cf);
        let y_bot = e[n - 1][1].y - cm(1.);
        let o = vec![
            bowed(
                DVec2::new(frame - st_b, y_top),
                DVec2::new(frame + st_b, y_top),
                cm(1.),
                "top",
            ),
            fseg(DVec2::new(frame + st_b, y_top), "left-top"),
            fseg(DVec2::new(frame + st_w, ln.waist), "left-bottom"),
            fseg(DVec2::new(frame, y_bot), "right-bottom"),
            fseg(DVec2::new(frame - st_w, ln.waist), "right-top"),
        ];
        d.pieces
            .push(Piece::new("stomacher", "stomacher", o, origin));
        placed.push(("stomacher".into(), true, false, 4));
        d.lines.push((
            "stomacher".into(),
            internal_line(
                "waist",
                vec![
                    f(DVec2::new(frame - st_w, ln.waist)),
                    f(DVec2::new(frame + st_w, ln.waist)),
                ],
            ),
        ));
        let front = format!("panel-{n}-right");
        let front_left = format!("panel-{n}-left");
        let corner = f(DVec2::new(frame - st_b, y_top));
        d.tacks
            .push((("stomacher".into(), corner), (front.clone(), corner)));
        d.tacks.push((
            ("stomacher".into(), f(DVec2::new(frame + st_b, y_top))),
            (front_left, corner),
        ));
        d.tacks.push((
            ("stomacher".into(), f(DVec2::new(frame, y_bot))),
            (front, f(e[n - 1][1])),
        ));
    }
    // Seams between neighbours: above the waist always, below it where neither has tabs.
    for side in ["right", "left"] {
        let ch = |d: &Draft, k: usize, names: &[&str]| {
            chain_in_order(d, &format!("panel-{k}-{side}"), names)
        };
        for k in 1..n {
            let below = st.panels[k - 1].tabs == 0 && st.panels[k].tabs == 0;
            let (mut fa, mut fb) = (
                vec!["front-top", "front-bust"],
                vec!["back-top", "back-bust"],
            );
            if below {
                fa.push("front-waist");
                fb.push("back-waist");
            }
            let a = ch(d, k, &fa);
            let bch = ch(d, k + 1, &fb);
            sew_flat(d, &format!("seam-{side}-{k}"), a, bch, false);
        }
        // A strap grown on the front is sewn to the back's shoulder seat.
        if st.front.grown.is_some() {
            let a = ch(d, n, &["strap-end"]);
            let bch = ch(d, 1, &["shoulder"]);
            sew_flat(d, &format!("strap-{side}"), a, bch, false);
        }
    }
    // The centre front: a seam, or laced.
    let cf_top = t[n - 1][1].y;
    let cf_bottom = e[n - 1][1].y;
    let front_id = format!("panel-{n}");
    match st.closure {
        Closure::Seam => {
            let a = chain_in_order(
                d,
                &format!("{front_id}-right"),
                &["front-top", "front-bust", "front-waist"],
            );
            let bch = chain_in_order(
                d,
                &format!("{front_id}-left"),
                &["front-top", "front-bust", "front-waist"],
            );
            sew_flat(d, "centre-front", a, bch, false);
        }
        Closure::Laced(top_gap) => {
            let (top_f, bot_f) = (top_y - cf_top, top_y - cf_bottom);
            let gap_fn: Box<dyn Fn(f64) -> f64> = if st.stomacher {
                Box::new(move |_y: f64| 2. * st_b)
            } else {
                let waist_f = top_y - ln.waist;
                let g = cm(top_gap);
                Box::new(move |y: f64| {
                    if waist_f <= top_f {
                        0.
                    } else {
                        (g * (waist_f - y) / (waist_f - top_f)).clamp(0., g)
                    }
                })
            };
            lace_centre(
                d,
                &front_id,
                "front-lacing",
                frame - st_b,
                top_f,
                bot_f,
                s,
                false,
                &*gap_fn,
            );
        }
    }
    // The centre back, laced.
    let cb_top = t[0][0].y;
    let cb_bottom = e[0][0].y;
    let count = lace_centre(
        d,
        "panel-1",
        "back-lacing",
        0.,
        top_y - cb_top,
        top_y - cb_bottom,
        s,
        false,
        &|_| 0.,
    );
    // Straps: a strip over each shoulder, from the back's seat to the front's landing,
    // started flat above the shoulder and drawn down by its seams.
    if st.strap > 0. && st.front.grown.is_none() {
        let width = seat_len;
        let [front_z, back_z] = body.torso_z;
        let zc = (front_z + back_z) / 2.;
        let sx = 0.6 * body.shoulders / 2.;
        // The strap's path on the avatar: from the seat on the back (where a ray from
        // behind at the seat's height and the strap's distance from the neck meets the
        // surface) up to the top of the shoulder there (a ray from above) and down to the
        // landing on the chest (a ray from in front), plus 2 cm of ease.
        let collider = MeshCollider::new(body.surface.clone(), 1.0)?;
        let hit = |origin: DVec3, dir: DVec3| {
            collider
                .first_hit(origin, dir, 1.)
                .map(|(t, _)| origin + dir * t)
        };
        let seat_on = hit(DVec3::new(sx, shoulder_pt.y, back_z - 0.3), DVec3::Z)
            .unwrap_or(DVec3::new(sx, shoulder_pt.y, 0.6 * back_z));
        let top_on = hit(DVec3::new(sx, ln.shoulder + 0.3, zc), DVec3::NEG_Y)
            .unwrap_or(DVec3::new(sx, ln.shoulder - 0.02, zc));
        let landing_on = hit(DVec3::new(sx, strap_pt.y, front_z + 0.3), DVec3::NEG_Z)
            .unwrap_or(DVec3::new(sx, strap_pt.y, 0.5 * front_z));
        // The straight runs cut the shoulder's curve: 2 cm over the two of them.
        let length = seat_on.distance(top_on) + top_on.distance(landing_on) + cm(2.);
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
            d.sleeves.push((
                id.clone(),
                Placement {
                    translation: DVec3::new(
                        sign * sx - width / 2.,
                        ln.shoulder + 0.05,
                        zc + length / 2.,
                    ),
                    rotation_degrees: DVec3::new(-90., 0., 90.),
                },
                None,
            ));
            d.meshing_edge.insert(id.clone(), 0.012);
            // The strap's ends run +x; the back's seat runs outboard and the front's landing
            // toward the centre front, so on the right the back end runs with its seat and
            // the front end against its landing, and on the left the other way about.
            let right = side == "right";
            d.sew(
                &format!("strap-back-{side}"),
                vec![(id.clone(), "back-end".into())],
                vec![(format!("panel-1-{side}"), "shoulder".into())],
                !right,
                false,
            );
            d.sew(
                &format!("strap-front-{side}"),
                vec![(id.clone(), "front-end".into())],
                vec![(format!("panel-{n}-{side}"), "landing".into())],
                right,
                false,
            );
        }
    }
    // Lines: the waist across each panel and a bone down its middle.
    for k in 0..n {
        let (wb, wf) = (w[k][0], w[k][1]);
        let (tb, tf) = (t[k][0], t[k][1]);
        let inset = CHANNEL + EDGE_BOW * s;
        // Down the panel's middle from under its top edge (its lower corner, or the dip
        // under the arm) to the waist: a slanted panel's middle slants with it.
        let mid_waist = (wb + wf) / 2.;
        let mut top_low = tb.y.min(tf.y).min(row_y);
        if b[k][0].x < x_side && b[k][1].x > x_side {
            top_low = top_low.min(ln.arm_free - 0.005);
        }
        let bone_top = DVec2::new((b[k][0].x + b[k][1].x) / 2., top_low - inset - 0.015);
        for (piece, sign) in [
            (format!("panel-{}-right", k + 1), 1.),
            (
                format!("panel-{}-left", k + 1),
                if straddles[k] { -1. } else { 1. },
            ),
        ] {
            let m = |p: DVec2| DVec2::new(sign * p.x, top_y - p.y);
            d.lines
                .push((piece.clone(), internal_line("waist", vec![m(wb), m(wf)])));
            if (wf.x - wb.x) > 2.5 * CHANNEL + 2. * EYELET_CHANNEL * s
                && bone_top.y > mid_waist.y + 0.03
            {
                d.lines.push((
                    piece,
                    internal_line("bone", vec![m(bone_top), m(mid_waist)]),
                ));
            }
        }
    }
    if std::env::var_os("CORSET_DEBUG").is_some() {
        for p in &d.pieces {
            let (lo, hi) = p
                .outline
                .iter()
                .flat_map(|sg| std::iter::once(sg.at).chain(sg.bend.into_iter().flatten()))
                .fold(
                    (DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY)),
                    |(l, h), q| (l.min(q), h.max(q)),
                );
            let (alo, ahi) = p.outline.iter().map(|sg| sg.at).fold(
                (DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY)),
                |(l, h), q| (l.min(q), h.max(q)),
            );
            eprintln!(
                "{}: x {:.1}..{:.1} y {:.1}..{:.1} cm (points x {:.1}..{:.1} y {:.1}..{:.1})",
                p.id,
                lo.x * 100.,
                hi.x * 100.,
                lo.y * 100.,
                hi.y * 100.,
                alo.x * 100.,
                ahi.x * 100.,
                alo.y * 100.,
                ahi.y * 100.
            );
        }
    }
    // The start: the panels across the side on the ring first, then flat sheets in front
    // of and behind the body, outside the ring (see the module's notes). The sheet pieces
    // are entered as placed pieces before the ring is searched, so the search leaves them
    // out.
    let lowest = e
        .iter()
        .flatten()
        .map(|p| p.y)
        .fold(f64::INFINITY, f64::min)
        - 0.01;
    for (id, ..) in &placed {
        d.sleeves.push((id.clone(), Placement::default(), None));
    }
    let mut ring_z: Option<[f64; 2]> = None;
    if any_ring {
        let mut rings: Vec<usize> = (0..n).map(|k| k % 2).collect();
        rings.push(4);
        wrap(d, body, vertices, top_y, lowest, &rings)?;
        // Where the ring pieces reach, behind the body across the back sheet's width and
        // in front of it across the front sheet's: the sheets start outside that.
        let sheet_reach = |in_front: bool| -> f64 {
            placed
                .iter()
                .filter(|(_, f, ..)| *f == in_front)
                .flat_map(|(id, ..)| d.piece(id).outline.iter().map(|sg| sg.at.x))
                .map(|x| if in_front { frame - x } else { x })
                .fold(0., f64::max)
        };
        let (back_reach, front_reach) = (sheet_reach(false), sheet_reach(true));
        let mut z = [f64::INFINITY, f64::NEG_INFINITY];
        for (id, wr) in &d.wraps {
            let p = d.piece(id);
            for q in samples(&p.outline) {
                let bent = wr.bend(DVec3::new(q.x, -q.y, 0.));
                let (xw, zw) = (bent.x.abs(), p.origin.z + bent.z);
                if xw <= back_reach {
                    z[0] = z[0].min(zw);
                }
                if xw <= front_reach {
                    z[1] = z[1].max(zw);
                }
            }
        }
        ring_z = Some(z);
    }
    flat_start(d, body, frame, top_y, lowest, &placed, ring_z)?;
    d.built.push(format!(
        "{}: {}, cut {:.0} cm under the waist and {:.0} cm under the top girth, the panels \
         strengthened like interfaced cloth; the centre back laced shut spirally through {} \
         pairs of eyelets (untie the lace to open it){}",
        st.name,
        st.description,
        reduction * 100.,
        top_reduction * 100.,
        count,
        match st.closure {
            Closure::Seam => "",
            Closure::Laced(_) => ", and the centre front laced",
        }
    ));
    d.notes.push(format!("Not built: {}", st.not_built));
    if reduction > 0. {
        d.notes.push(format!(
            "The avatar does not compress: to see the fit, reshape it to a {:.0} cm waist, or \
             set waist_reduction_cm to 0",
            (body.waist - reduction) * 100.
        ));
    }
    Ok(())
}

/// A piece started on a sheet: its id, whether in front, whether the left one, its layer.
type Placed = (String, bool, bool, usize);

/// How far in front of and behind the body the sheets start, at least.
const SHEET_CLEARANCE: f64 = 0.03;
/// How far off the avatar's surface every point of a sheet starts.
const START_CLEARANCE: f64 = 0.004;

/// Starts every placed piece (`id`, in front, left, layer) flat: the front sheet facing the
/// body from in front, the back sheet from behind, each pushed out from the body's reach
/// over the stays' height until every point of every piece on it lies
/// [`START_CLEARANCE`] off the avatar's surface, arms included; the layers a gap apart. A
/// right front piece is turned about the vertical axis so its frame runs from the centre
/// front outward; a left piece is the same outline placed the other way, so the halves
/// mirror each other.
fn flat_start(
    d: &mut Draft,
    body: &Body,
    frame: f64,
    top_y: f64,
    lowest: f64,
    placed: &[Placed],
    ring_z: Option<[f64; 2]>,
) -> Result<(), String> {
    let surface = MeshCollider::new(body.surface.clone(), 1.0)?;
    let [mut front, mut back] = body.z_extent(lowest, top_y).unwrap_or(body.torso_z);
    // Outside the ring pieces, when there are any.
    if let Some([zmin, zmax]) = ring_z {
        if zmax.is_finite() {
            front = front.max(zmax);
        }
        if zmin.is_finite() {
            back = back.min(zmin);
        }
    }
    let placement = |in_front: bool, left: bool, layer: usize, z: f64| {
        let turned = in_front != left;
        let tx = if in_front {
            if left { -frame } else { frame }
        } else {
            0.
        };
        let dz = LAYER_GAP * layer as f64 * if in_front { 1. } else { -1. };
        Placement {
            translation: DVec3::new(tx, top_y, z + dz),
            rotation_degrees: DVec3::new(0., if turned { 180. } else { 0. }, 0.),
        }
    };
    for in_front in [true, false] {
        let pieces: Vec<(&Placed, Vec<DVec2>)> = placed
            .iter()
            .filter(|(_, f, ..)| *f == in_front)
            .map(|p| (p, samples(&d.piece(&p.0).outline)))
            .collect();
        let sign = if in_front { 1. } else { -1. };
        let mut z = if in_front {
            front + SHEET_CLEARANCE
        } else {
            back - SHEET_CLEARANCE
        };
        let clear = |z: f64| {
            pieces.iter().all(|((_, f, left, layer), pts)| {
                let pl = placement(*f, *left, *layer, z);
                pts.iter().all(|q| {
                    let world = pl.transform(DVec3::new(q.x, -q.y, 0.));
                    surface.signed_distance(world) >= START_CLEARANCE
                })
            })
        };
        let mut tries = 0;
        while !clear(z) {
            z += sign * 0.005;
            tries += 1;
            if tries > 60 {
                return Err(format!(
                    "The stays' {} could not be started clear of this avatar",
                    if in_front { "fronts" } else { "backs" }
                ));
            }
        }
        if std::env::var_os("CORSET_DEBUG").is_some() {
            eprintln!(
                "stays start: {} sheet at z {:.3} (body {:.3}, ring {:?})",
                if in_front { "front" } else { "back" },
                z,
                if in_front { front } else { back },
                ring_z
            );
        }
        for ((id, f, left, layer), _) in &pieces {
            let pl = placement(*f, *left, *layer, z);
            match d.sleeves.iter_mut().find(|(sid, ..)| sid == id) {
                Some(entry) => entry.1 = pl,
                None => d.sleeves.push((id.clone(), pl, None)),
            }
        }
    }
    Ok(())
}
