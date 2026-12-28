//! The rule engine: growth spread from the bodies over the points of each piece. The side
//! seam takes the piece's share of the level's growth, a mid-armhole point half, the fold
//! nothing; shares follow the distribution and the per-piece override; lengths follow the
//! height, the armscye and waist-to-hip depths, the arm and the inside leg; a rotated piece
//! gets the same material rules; the written grading keeps the ease at every level.
use fashioncraft::{
    authoring,
    garment::{
        GarmentTemplate,
        grading::{
            Grading, apply,
            body::{Body, Level},
            chart::GarmentKind,
            distribute::{
                self, Anchor, GradeFrame, PieceKind, SCYE_PER_BUST, SLEEVE_TOP_PER_BUST,
                SLEEVE_WRIST_PER_BUST, WAIST_HIP_PER_HIP, distribution_by_id,
            },
            ease::{self, Placement2d},
        },
        presets::{TshirtMeasurements, tshirt},
    },
};
use glam::DVec2;
use std::collections::BTreeMap;

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

const MEDIUM: Body = Body {
    height_m: 1.68,
    bust_m: 0.88,
    waist_m: 0.70,
    hip_m: 0.94,
    arm_m: 0.60,
    inseam_m: 0.78,
};

fn grown(by_girth: f64, by_height: f64) -> Body {
    Body {
        height_m: MEDIUM.height_m + by_height,
        bust_m: MEDIUM.bust_m + by_girth,
        waist_m: MEDIUM.waist_m + by_girth,
        hip_m: MEDIUM.hip_m + by_girth,
        arm_m: MEDIUM.arm_m + by_height * 0.31,
        inseam_m: MEDIUM.inseam_m + by_height * 0.5,
    }
}

fn size_id(t: &GarmentTemplate, name: &str) -> String {
    let g = &t.grading.as_ref().unwrap().groups[0];
    g.sizes.iter().find(|s| s.name == name).unwrap().id.clone()
}

/// The bundled T-shirt with shorter sleeves and a closer cuff, so the cuffs hang above the
/// underarm and the bust line can run through the underarm corners.
fn short_sleeved() -> TshirtMeasurements {
    TshirtMeasurements {
        sleeve_m: 0.20,
        cuff_m: 0.26,
        ..TshirtMeasurements::default()
    }
}

/// The T-shirt in S, M (base), L and XL with bodies 40 mm apart at every girth, XL also
/// 10 mm taller.
fn bodied_tshirt(m: &TshirtMeasurements) -> GarmentTemplate {
    let mut t = tshirt(m, 0).unwrap();
    let mut g = Grading::new("Women", &["S", "M", "L", "XL"], 1).unwrap();
    let group = g.groups[0].id.clone();
    let ids: Vec<String> = g.groups[0].sizes.iter().map(|s| s.id.clone()).collect();
    g.set_body(&group, &ids[0], grown(-0.04, 0.)).unwrap();
    g.set_body(&group, &ids[1], MEDIUM).unwrap();
    g.set_body(&group, &ids[2], grown(0.04, 0.)).unwrap();
    g.set_body(&group, &ids[3], grown(0.08, 0.01)).unwrap();
    t.grading = Some(g);
    t
}

/// Board lines through the T-shirt: the bust at the underarm, or a centimetre below the
/// cuffs when they hang lower, the waist halfway down, the hip 2 cm above the hem.
fn tshirt_levels(t: &GarmentTemplate) -> Vec<(Level, f64)> {
    let i = t.panels.iter().position(|p| p.id == "front").unwrap();
    let poly = t.panels[i].polygon.as_ref().unwrap();
    let under = poly.edges.iter().position(|e| e == "side-right").unwrap();
    let cuff = poly
        .edges
        .iter()
        .position(|e| e == "sleeve-under-right")
        .unwrap();
    let hem = poly.points.iter().map(|p| p.y).fold(f64::MIN, f64::max);
    let y0 = authoring::layout(t, i).y;
    let bust = y0 + poly.points[under].y.max(poly.points[cuff].y + 0.01);
    let hip = y0 + hem - 0.02;
    vec![
        (Level::Bust, bust),
        (Level::Waist, (bust + hip) * 0.5),
        (Level::Hip, hip),
    ]
}

fn delta(w: &distribute::Written, panel: &str, edge: &str, size: &str) -> DVec2 {
    w.rules[panel][edge]
        .deltas
        .get(size)
        .copied()
        .unwrap_or(DVec2::ZERO)
}

#[test]
fn the_tshirt_grows_a_quarter_a_side_and_keeps_its_ease_at_every_level() {
    let mut t = bodied_tshirt(&short_sleeved());
    let (s, l, xl) = (size_id(&t, "S"), size_id(&t, "L"), size_id(&t, "XL"));
    let levels = tshirt_levels(&t);
    let placements = authoring::board_placements(&t);
    let frames = distribute::effective_frames(&t, Some(GarmentKind::Shirt));
    assert_eq!(frames["front"].kind, PieceKind::BodiceFront);
    assert_eq!(frames["back"].kind, PieceKind::BodiceBack);
    assert_eq!(frames["front"].anchor, Anchor::Centre);
    let even = distribution_by_id("even").unwrap();
    let group = t.grading.as_ref().unwrap().groups[0].clone();
    let written = distribute::distribute(&t, &placements, &group, &frames, &even, &levels).unwrap();
    assert!(written.skipped.is_empty(), "{:?}", written.skipped);
    assert!(written.unbodied.is_empty());
    assert_eq!(written.pieces.len(), 2);
    assert!(written.pieces.iter().all(|p| close(p.share, 0.5, 1e-12)));
    // Whole pieces, front and back alike: 40 mm of bust is 20 per piece, 10 a side.
    for panel in ["front", "back"] {
        assert!(
            close(delta(&written, panel, "side-right", &l).x, 0.010, 1e-9),
            "{panel} {}",
            delta(&written, panel, "side-right", &l).x
        );
        assert!(close(
            delta(&written, panel, "side-left", &l).x,
            -0.010,
            1e-9
        ));
        assert!(close(
            delta(&written, panel, "side-right", &s).x,
            -0.010,
            1e-9
        ));
        assert!(close(
            delta(&written, panel, "side-right", &xl).x,
            0.020,
            1e-9
        ));
        // The hem corner is wider than the hip line's span: it grows like the hip, no more.
        assert!(close(delta(&written, panel, "hem", &l).x, 0.010, 1e-9));
        // The cuff lies above the bust line, beyond the body's width: like the side.
        assert!(close(
            delta(&written, panel, "cuff-right", &l).x,
            0.010,
            1e-9
        ));
        // Neck points grow by their small distance from the centre.
        let neck = delta(&written, panel, "neck-left", &l).x;
        assert!(neck < 0. && neck > -0.004, "{neck}");
        // The outline's mirror pairs: the neck point starting "neck-left" and the one
        // starting "shoulder-right", the neckline's two lower corners.
        assert!(close(
            delta(&written, panel, "shoulder-right", &l).x,
            -delta(&written, panel, "neck-left", &l).x,
            1e-9
        ));
        assert!(close(
            delta(&written, panel, "neck-right", &l).x,
            -delta(&written, panel, "neck-bottom", &l).x,
            1e-9
        ));
    }
    // Along: the neck sits at the piece's top, the full armscye-depth growth above the bust.
    let neck_up = delta(&written, "front", "neck-left", &l).y;
    assert!(close(neck_up, -SCYE_PER_BUST * 0.04, 1e-9), "{neck_up}");
    assert!(close(
        delta(&written, "front", "side-right", &l).y,
        0.,
        1e-9
    ));
    // The hem is below the waist: waist-to-hip depth grows with the hip, continued below.
    let i = t.panels.iter().position(|p| p.id == "front").unwrap();
    let poly = t.panels[i].polygon.as_ref().unwrap();
    let hem_y =
        authoring::layout(&t, i).y + poly.points.iter().map(|p| p.y).fold(f64::MIN, f64::max);
    let (yw, yh) = (levels[1].1, levels[2].1);
    let expected_hem = (hem_y - yw) / (yh - yw) * WAIST_HIP_PER_HIP * 0.04;
    assert!(close(
        delta(&written, "front", "hem", &l).y,
        expected_hem,
        1e-9
    ));
    // XL: twice the girth-linked growth plus the height's share about the bust line.
    let yb = levels[0].1;
    let expected_xl = 2. * expected_hem + (hem_y - yb) * 0.01 / MEDIUM.height_m;
    assert!(close(
        delta(&written, "front", "hem", &xl).y,
        expected_xl,
        1e-9
    ));
    // Written into the grading, the ease holds at every level in every size.
    t.grading.as_mut().unwrap().write_rules(&written).unwrap();
    t.grading.as_ref().unwrap().validate().unwrap();
    let group = t.grading.as_ref().unwrap().groups[0].clone();
    let table = ease::table(&t, &placements, &group, &levels).unwrap();
    for size in [&s, &l, &xl] {
        for level in Level::ALL {
            let drift = table.drift_m(&group, size, level).unwrap();
            assert!(close(drift, 0., 1e-6), "{size} {level:?}: {drift}");
        }
        let graded = apply::panel_in_size(&t, "front", size).unwrap().unwrap();
        assert!(graded.problem.is_none());
    }
    assert_eq!(
        written.rule_count(),
        t.grading
            .as_ref()
            .unwrap()
            .panels
            .values()
            .map(|p| p.points.len())
            .sum::<usize>()
    );
    // The bundled T-shirt's cuffs hang below the underarm, so the bust line runs below them
    // and the underarm corners lie above it on sloping sides: each is graded as its side's
    // crossing of the bust line, and the ease still holds exactly.
    let mut dropped = bodied_tshirt(&TshirtMeasurements::default());
    let levels = tshirt_levels(&dropped);
    let placements = authoring::board_placements(&dropped);
    let frames = distribute::effective_frames(&dropped, Some(GarmentKind::Shirt));
    let group = dropped.grading.as_ref().unwrap().groups[0].clone();
    let written =
        distribute::distribute(&dropped, &placements, &group, &frames, &even, &levels).unwrap();
    assert!(written.skipped.is_empty(), "{:?}", written.skipped);
    assert!(close(
        delta(&written, "front", "side-right", &l).x,
        0.010,
        1e-9
    ));
    // The cuff's corners are not on an edge through the level: their own place, clamped.
    assert!(close(
        delta(&written, "front", "cuff-right", &l).x,
        0.010,
        1e-9
    ));
    dropped
        .grading
        .as_mut()
        .unwrap()
        .write_rules(&written)
        .unwrap();
    let table = ease::table(&dropped, &placements, &group, &levels).unwrap();
    for size in [&s, &l, &xl] {
        for level in Level::ALL {
            let drift = table.drift_m(&group, size, level).unwrap();
            assert!(close(drift, 0., 1e-6), "{size} {level:?}: {drift}");
        }
    }
    // Frames are saved only when set, and come back.
    let json = serde_json::to_string(&t).unwrap();
    assert!(!json.contains("\"frames\""));
    let g = t.grading.as_mut().unwrap();
    g.set_frame(
        "front",
        Some(GradeFrame {
            kind: PieceKind::BodiceFront,
            anchor: Anchor::Edge("side-left".into()),
            share: Some(0.6),
        }),
    )
    .unwrap();
    let json = serde_json::to_string(&t).unwrap();
    assert!(json.contains("\"frames\""));
    let back: GarmentTemplate = serde_json::from_str(&json).unwrap();
    assert_eq!(back.grading, t.grading);
    assert!(
        t.grading
            .as_mut()
            .unwrap()
            .set_frame(
                "front",
                Some(GradeFrame {
                    kind: PieceKind::BodiceFront,
                    anchor: Anchor::Centre,
                    share: Some(1.5),
                }),
            )
            .is_err()
    );
}

/// Two half pieces on the fold: a 30 cm wide block with a shoulder across the top, a
/// mid-armhole corner at half the width, a side seam and a hem.
fn fold_bodice() -> GarmentTemplate {
    let mut t = tshirt(&TshirtMeasurements::default(), 0).unwrap();
    t.seams.clear();
    for panel in &mut t.panels {
        let centre = format!("centre-{}", panel.id);
        let poly = panel.polygon.as_mut().unwrap();
        poly.points = vec![
            DVec2::new(0., 0.),
            DVec2::new(0.15, 0.),
            DVec2::new(0.15, 0.1),
            DVec2::new(0.3, 0.2),
            DVec2::new(0.3, 0.6),
            DVec2::new(0., 0.6),
        ];
        poly.edges = ["shoulder", "armhole-upper", "armhole-lower", "side", "hem"]
            .iter()
            .map(|e| e.to_string())
            .chain([centre.clone()])
            .collect();
        poly.curves.clear();
        poly.notches.clear();
        poly.seam_allowances.clear();
        poly.target_lengths.clear();
        poly.corner_treatments.clear();
        panel.cutting.fold_edge = Some(centre);
        panel.cutting.right = 1;
        panel.cutting.left = 0;
    }
    let mut g = Grading::new("Sizes", &["M", "L"], 0).unwrap();
    let group = g.groups[0].id.clone();
    let ids: Vec<String> = g.groups[0].sizes.iter().map(|s| s.id.clone()).collect();
    g.set_body(&group, &ids[0], MEDIUM).unwrap();
    g.set_body(&group, &ids[1], grown(0.04, 0.)).unwrap();
    t.grading = Some(g);
    t
}

fn at_origin(t: &GarmentTemplate) -> Vec<Placement2d> {
    t.panels
        .iter()
        .map(|_| Placement2d {
            origin: DVec2::ZERO,
            angle_degrees: 0.,
        })
        .collect()
}

fn fold_frames(front_share: Option<f64>) -> BTreeMap<String, GradeFrame> {
    [
        (
            "front",
            GradeFrame {
                kind: PieceKind::BodiceFront,
                anchor: Anchor::Edge("centre-front".into()),
                share: front_share,
            },
        ),
        (
            "back",
            GradeFrame {
                kind: PieceKind::BodiceBack,
                anchor: Anchor::Edge("centre-back".into()),
                share: None,
            },
        ),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect()
}

const BODICE_LEVELS: [(Level, f64); 3] =
    [(Level::Bust, 0.2), (Level::Waist, 0.4), (Level::Hip, 0.55)];

#[test]
fn a_fold_piece_grows_from_the_fold_and_the_shares_split_the_half() {
    let t = fold_bodice();
    let l = size_id(&t, "L");
    let group = t.grading.as_ref().unwrap().groups[0].clone();
    let placements = at_origin(&t);
    let even = distribution_by_id("even").unwrap();
    let w = distribute::distribute(
        &t,
        &placements,
        &group,
        &fold_frames(None),
        &even,
        &BODICE_LEVELS,
    )
    .unwrap();
    assert!(w.skipped.is_empty(), "{:?}", w.skipped);
    // Half the garment's 40 mm is 20 per half: 10 to the front side seam, 10 to the back's.
    assert!(close(delta(&w, "front", "side", &l).x, 0.010, 1e-9));
    assert!(close(delta(&w, "back", "side", &l).x, 0.010, 1e-9));
    // The fold does not move; the mid-armhole corner at half the width takes an eighth.
    assert!(close(delta(&w, "front", "shoulder", &l).x, 0., 1e-12));
    assert!(close(delta(&w, "front", "centre-front", &l).x, 0., 1e-12));
    assert!(close(
        delta(&w, "front", "armhole-upper", &l).x,
        0.005,
        1e-9
    ));
    assert!(close(
        delta(&w, "front", "armhole-lower", &l).x,
        0.005,
        1e-9
    ));
    assert!(close(delta(&w, "front", "hem", &l).x, 0.010, 1e-9));
    // Along: the shoulder at the top takes the armscye depth up, the hem the waist-to-hip
    // depth continued below the hip.
    assert!(close(
        delta(&w, "front", "shoulder", &l).y,
        -SCYE_PER_BUST * 0.04,
        1e-9
    ));
    assert!(
        close(delta(&w, "front", "side", &l).y, 0., 1e-12),
        "on the bust line"
    );
    assert!(close(
        delta(&w, "front", "hem", &l).y,
        (0.6 - 0.4) / (0.55 - 0.4) * WAIST_HIP_PER_HIP * 0.04,
        1e-9
    ));
    // The form distribution: 2/5 to the back, 3/5 to the front.
    let form = distribution_by_id("form").unwrap();
    let w = distribute::distribute(
        &t,
        &placements,
        &group,
        &fold_frames(None),
        &form,
        &BODICE_LEVELS,
    )
    .unwrap();
    assert!(close(delta(&w, "back", "side", &l).x, 0.008, 1e-9));
    assert!(close(delta(&w, "front", "side", &l).x, 0.012, 1e-9));
    // A piece's own share is normalised with the others': 1.0 against the back's 0.4.
    let w = distribute::distribute(
        &t,
        &placements,
        &group,
        &fold_frames(Some(1.0)),
        &form,
        &BODICE_LEVELS,
    )
    .unwrap();
    assert!(close(delta(&w, "front", "side", &l).x, 0.02 / 1.4, 1e-9));
    assert!(close(
        delta(&w, "back", "side", &l).x,
        0.02 * 0.4 / 1.4,
        1e-9
    ));
    assert!(close(
        w.pieces.iter().map(|p| p.share).sum::<f64>(),
        1.,
        1e-12
    ));
    // The tailored distribution with a side body: a quarter, a third and the rest.
    let tailored = distribution_by_id("tailored").unwrap();
    assert!(close(tailored.share(PieceKind::BodiceBack), 0.25, 1e-12));
    assert!(close(tailored.share(PieceKind::SideBody), 0.35, 1e-12));
    assert!(close(tailored.share(PieceKind::BodiceFront), 0.40, 1e-12));
    assert_eq!(distribute::distributions().len(), 3);
    assert!(distribution_by_id("no-such").is_none());
}

/// The engine reads the board's vertical as the body's, so a piece turned upside down is
/// graded upside down along the body; across the body its rules are the same in its own
/// material frame, the anchor and the width being read where the piece lies.
#[test]
fn a_piece_turned_on_the_board_grows_across_from_its_own_anchor() {
    let t = fold_bodice();
    let l = size_id(&t, "L");
    let group = t.grading.as_ref().unwrap().groups[0].clone();
    let even = distribution_by_id("even").unwrap();
    let upright = distribute::distribute(
        &t,
        &at_origin(&t),
        &group,
        &fold_frames(None),
        &even,
        &BODICE_LEVELS,
    )
    .unwrap();
    // Turned 180° about its corner and moved so it covers the same board area upside down,
    // with the levels turned with it.
    let turned: Vec<Placement2d> = t
        .panels
        .iter()
        .map(|_| Placement2d {
            origin: DVec2::new(0.3, 0.6),
            angle_degrees: 180.,
        })
        .collect();
    let levels: Vec<(Level, f64)> = BODICE_LEVELS.iter().map(|(l, v)| (*l, 0.6 - v)).collect();
    let w =
        distribute::distribute(&t, &turned, &group, &fold_frames(None), &even, &levels).unwrap();
    for edge in [
        "shoulder",
        "armhole-upper",
        "armhole-lower",
        "side",
        "hem",
        "centre-front",
    ] {
        let (a, b) = (
            delta(&upright, "front", edge, &l),
            delta(&w, "front", edge, &l),
        );
        assert!(close(a.x, b.x, 1e-9), "{edge}: {a} vs {b}");
        assert!(b.y.is_finite());
    }
    // Upside down, the hem is at the top and takes the armscye depth; the levels read in the
    // board's order, so the waist-to-hip depth has no direction and is left out.
    assert!(close(
        delta(&w, "front", "hem", &l).y,
        SCYE_PER_BUST * 0.04,
        1e-9
    ));
    assert!(close(delta(&w, "front", "shoulder", &l).y, 0., 1e-12));
}

#[test]
fn skirts_follow_the_hip_trousers_the_inside_leg_and_sleeves_the_arm() {
    let mut t = fold_bodice();
    let l = size_id(&t, "L");
    // L also 10 mm taller than M, with the arm and the inside leg to match.
    {
        let g = t.grading.as_mut().unwrap();
        let group = g.groups[0].id.clone();
        g.set_body(&group, &l, grown(0.04, 0.01)).unwrap();
    }
    let group = t.grading.as_ref().unwrap().groups[0].clone();
    let placements = at_origin(&t);
    let even = distribution_by_id("even").unwrap();
    let frames = |kind: PieceKind| -> BTreeMap<String, GradeFrame> {
        ["front", "back"]
            .into_iter()
            .map(|p| {
                (
                    p.to_string(),
                    GradeFrame {
                        kind,
                        anchor: Anchor::Edge(format!("centre-{p}")),
                        share: None,
                    },
                )
            })
            .collect()
    };
    let lower = [(Level::Waist, 0.1), (Level::Hip, 0.3)];
    // Skirt: the hip line stays, the waist rises and the hem falls by the waist-to-hip depth
    // rate, plus the height about the hip line; the side takes the hip's quarter.
    let w = distribute::distribute(
        &t,
        &placements,
        &group,
        &frames(PieceKind::SkirtFront),
        &even,
        &lower,
    )
    .unwrap();
    let depth = WAIST_HIP_PER_HIP * 0.04;
    let height = |y: f64| (y - 0.3) * 0.01 / MEDIUM.height_m;
    assert!(close(
        delta(&w, "front", "shoulder", &l).y,
        -1.5 * depth + height(0.),
        1e-9
    ));
    assert!(close(
        delta(&w, "front", "hem", &l).y,
        1.5 * depth + height(0.6),
        1e-9
    ));
    assert!(close(delta(&w, "front", "side", &l).x, 0.010, 1e-9));
    // Trousers: the leg below the hip line follows the inside leg, the waist above it rises
    // as a skirt's.
    let w = distribute::distribute(
        &t,
        &placements,
        &group,
        &frames(PieceKind::TrouserFront),
        &even,
        &lower,
    )
    .unwrap();
    assert!(
        close(delta(&w, "front", "hem", &l).y, 0.005, 1e-9),
        "the inside leg's 5 mm"
    );
    assert!(close(
        delta(&w, "front", "shoulder", &l).y,
        -1.5 * depth + height(0.),
        1e-9
    ));
    // A sleeve: no levels; width grows with the bust at the top arm's rate, less at the
    // wrist, about the centre; length follows the arm from the crown down.
    let w = distribute::distribute(
        &t,
        &placements,
        &group,
        &frames(PieceKind::Sleeve),
        &even,
        &lower,
    )
    .unwrap();
    assert!(w.skipped.is_empty());
    assert!(
        close(delta(&w, "front", "armhole-upper", &l).x, 0., 1e-12),
        "at the centre"
    );
    assert!(
        close(
            delta(&w, "front", "hem", &l).x,
            0.5 * SLEEVE_WRIST_PER_BUST * 0.04,
            1e-9
        ),
        "the wrist's rate at the bottom"
    );
    assert!(close(
        delta(&w, "front", "shoulder", &l).x,
        -0.5 * SLEEVE_TOP_PER_BUST * 0.04,
        1e-9
    ));
    let third = SLEEVE_TOP_PER_BUST + (SLEEVE_WRIST_PER_BUST - SLEEVE_TOP_PER_BUST) / 3.;
    assert!(close(
        delta(&w, "front", "side", &l).x,
        0.5 * third * 0.04,
        1e-9
    ));
    assert!(
        close(delta(&w, "front", "hem", &l).y, 0.0031, 1e-9),
        "the arm's 3.1 mm"
    );
    assert!(close(delta(&w, "front", "shoulder", &l).y, 0., 1e-12));
    assert!(w.pieces.iter().all(|p| p.share == 0.));
}

#[test]
fn pieces_and_sizes_the_engine_cannot_grade_are_reported() {
    let mut t = bodied_tshirt(&short_sleeved());
    let levels = tshirt_levels(&t);
    let l = size_id(&t, "L");
    let even = distribution_by_id("even").unwrap();
    // Guesses.
    let front = t.panels.iter().find(|p| p.id == "front").unwrap();
    assert_eq!(
        distribute::guess_kind(front, Some(GarmentKind::Skirt)),
        PieceKind::SkirtFront
    );
    assert_eq!(
        distribute::guess_kind(front, Some(GarmentKind::Trousers)),
        PieceKind::TrouserFront
    );
    assert_eq!(distribute::guess_kind(front, None), PieceKind::BodiceFront);
    let mut named = front.clone();
    named.id = "sleeve-right".into();
    named.name = "Sleeve".into();
    assert_eq!(distribute::guess_kind(&named, None), PieceKind::Sleeve);
    named.id = "side-body".into();
    named.name = "Side body".into();
    assert_eq!(distribute::guess_kind(&named, None), PieceKind::SideBody);
    assert_eq!(
        distribute::guess_kind(&named, Some(GarmentKind::Skirt)),
        PieceKind::Other
    );
    named.id = "collar".into();
    named.name = "Collar".into();
    assert_eq!(distribute::guess_kind(&named, None), PieceKind::Other);
    named.cutting.fold_edge = Some("hem".into());
    assert_eq!(
        distribute::guess_frame(&named, None).anchor,
        Anchor::Edge("hem".into())
    );
    named.cutting.fold_edge = Some("not-an-edge".into());
    assert_eq!(distribute::guess_frame(&named, None).anchor, Anchor::Centre);
    // A piece set to Other is skipped and the rest of its family takes the growth.
    let mut frames = distribute::effective_frames(&t, Some(GarmentKind::Shirt));
    frames.get_mut("back").unwrap().kind = PieceKind::Other;
    let group = t.grading.as_ref().unwrap().groups[0].clone();
    let placements = authoring::board_placements(&t);
    let w = distribute::distribute(&t, &placements, &group, &frames, &even, &levels).unwrap();
    assert_eq!(w.skipped.len(), 1);
    assert_eq!(w.skipped[0].0, "back");
    assert!(!w.rules.contains_key("back"));
    assert!(close(delta(&w, "front", "side-right", &l).x, 0.020, 1e-9));
    // A piece no level crosses.
    let frames = distribute::effective_frames(&t, Some(GarmentKind::Shirt));
    let mut far = placements.clone();
    far[1].origin.y -= 5.;
    let w = distribute::distribute(&t, &far, &group, &frames, &even, &levels).unwrap();
    assert_eq!(w.skipped.len(), 1);
    assert!(w.skipped[0].1.contains("No body level"));
    // A size without a body gets nothing; without the base's body nothing can be graded.
    let group_id = group.id.clone();
    t.grading
        .as_mut()
        .unwrap()
        .clear_bodies(&group_id, Some(&l))
        .unwrap();
    let group = t.grading.as_ref().unwrap().groups[0].clone();
    let w = distribute::distribute(&t, &placements, &group, &frames, &even, &levels).unwrap();
    assert_eq!(w.unbodied, vec![l.clone()]);
    assert!(delta(&w, "front", "side-right", &l) == DVec2::ZERO);
    let base = group.base.clone();
    t.grading
        .as_mut()
        .unwrap()
        .clear_bodies(&group_id, Some(&base))
        .unwrap();
    let group = t.grading.as_ref().unwrap().groups[0].clone();
    assert!(distribute::distribute(&t, &placements, &group, &frames, &even, &levels).is_err());
    // Frames of removed pieces are dropped by sanitize.
    let g = t.grading.as_mut().unwrap();
    g.set_frame("back", Some(frames["back"].clone())).unwrap();
    g.set_frame("gone", Some(frames["back"].clone())).unwrap();
    assert_eq!(g.frames.len(), 2);
    let template = t.clone();
    t.grading.as_mut().unwrap().sanitize(&template);
    assert_eq!(t.grading.as_ref().unwrap().frames.len(), 1);
    t.grading.as_mut().unwrap().set_frame("back", None).unwrap();
    assert!(t.grading.as_ref().unwrap().frames.is_empty());
}

#[test]
fn a_refit_redraws_the_pieces_for_the_target_body_and_keeps_the_grading() {
    let t = bodied_tshirt(&short_sleeved());
    let levels = tshirt_levels(&t);
    let placements = authoring::board_placements(&t);
    let frames = distribute::effective_frames(&t, Some(GarmentKind::Shirt));
    let even = distribution_by_id("even").unwrap();
    let target = grown(0.04, 0.01);
    let (fit, written) =
        distribute::refit(&t, &placements, &levels, &frames, &even, MEDIUM, target).unwrap();
    assert!(written.skipped.is_empty());
    assert_eq!(fit.panels.len(), t.panels.len());
    // The pieces are redrawn: the front's chest is 20 mm wider, the back's too; names stay.
    let width = |t: &GarmentTemplate, id: &str| {
        let p = t
            .panels
            .iter()
            .find(|p| p.id == id)
            .unwrap()
            .polygon
            .as_ref()
            .unwrap();
        let right = p.edges.iter().position(|e| e == "side-right").unwrap();
        let left = p.edges.iter().position(|e| e == "side-left").unwrap();
        p.points[right].x - p.points[left].x
    };
    for id in ["front", "back"] {
        assert!(close(width(&fit, id), width(&t, id) + 0.020, 1e-9), "{id}");
        let (a, b) = (
            t.panels.iter().find(|p| p.id == id).unwrap(),
            fit.panels.iter().find(|p| p.id == id).unwrap(),
        );
        assert_eq!(
            a.polygon.as_ref().unwrap().edges,
            b.polygon.as_ref().unwrap().edges
        );
    }
    assert_eq!(fit.seams.len(), t.seams.len());
    fit.compile().unwrap();
    // The grading stays, its rules untouched, its base body now the target's.
    let g = fit.grading.as_ref().unwrap();
    assert_eq!(g.groups[0].sizes.len(), 4);
    assert_eq!(g.groups[0].bodies[&g.groups[0].base], target);
    assert_eq!(g.panels, t.grading.as_ref().unwrap().panels);
    // The pieces stay where they were on the board (baking moved their material origin, and
    // the layout moved back), so measured along the same board lines the garment grew by the
    // body's 40 mm at every level: exactly at the bust line through the underarm corners,
    // within a couple of millimetres lower down, where the hem moved with the taller body
    // and a fixed line crosses the sloping sides a little higher than before.
    let fit_placements = authoring::board_placements(&fit);
    let before = ease::base_girths(&t, &placements, None, &levels).unwrap();
    let after = ease::base_girths(&fit, &fit_placements, None, &levels).unwrap();
    for (b, a) in before.iter().zip(&after) {
        let tol = if a.level == Level::Bust { 1e-6 } else { 2e-3 };
        assert!(
            close(a.garment_m - b.garment_m, 0.040, tol),
            "{:?}: {} -> {}",
            a.level,
            b.garment_m,
            a.garment_m
        );
    }
    // Refitting back gives the outline back within a fifth of a millimetre (the depths are
    // spread over the refitted piece's own height), up to where it sits in material
    // coordinates (baking starts them at zero; the board layout keeps the piece in place).
    let (back, _) = distribute::refit(
        &fit,
        &fit_placements,
        &levels,
        &frames,
        &even,
        target,
        MEDIUM,
    )
    .unwrap();
    for (a, b) in t.panels.iter().zip(&back.panels) {
        let (pa, pb) = (
            &a.polygon.as_ref().unwrap().points,
            &b.polygon.as_ref().unwrap().points,
        );
        for (p, q) in pa.iter().zip(pb) {
            let (p, q) = (*p - pa[0], *q - pb[0]);
            assert!(p.distance(q) < 2e-4, "{p} vs {q}");
        }
    }
    let back_placements = authoring::board_placements(&back);
    let again = ease::base_girths(&back, &back_placements, None, &levels).unwrap();
    for (b, a) in before.iter().zip(&again) {
        assert!(close(a.garment_m, b.garment_m, 2e-3), "{:?}", a.level);
    }
    // A garment without outlines, or a body out of range, is refused.
    let mut bare = t.clone();
    for p in &mut bare.panels {
        p.polygon = None;
    }
    assert!(
        distribute::refit(&bare, &placements, &levels, &frames, &even, MEDIUM, target).is_err()
    );
    let mut bad = target;
    bad.bust_m = 9.;
    assert!(distribute::refit(&t, &placements, &levels, &frames, &even, MEDIUM, bad).is_err());
    // Without a grading the refit leaves none behind.
    let mut plain = t.clone();
    plain.grading = None;
    let (fit, _) =
        distribute::refit(&plain, &placements, &levels, &frames, &even, MEDIUM, target).unwrap();
    assert!(fit.grading.is_none());
    assert!(close(
        width(&fit, "front"),
        width(&t, "front") + 0.020,
        1e-9
    ));
}

#[test]
fn pieces_are_read_at_the_height_their_placement_hangs_them() {
    let t = tshirt(&TshirtMeasurements::default(), 0).unwrap();
    let board = authoring::board_placements(&t);
    // The T-shirt hangs with its shoulder line 1.50 m up; the head's top is at 1.75 m: on the
    // silhouette's board the pieces' top edges sit 0.25 m below v = 0, where they lie on the
    // board notwithstanding.
    let on_body = ease::placements_on_body(&t, 1.75, &board);
    assert_eq!(on_body.len(), t.panels.len());
    for (i, p) in on_body.iter().enumerate() {
        assert!(close(p.origin.y, 1.75 - 1.50, 1e-9), "{}", p.origin.y);
        assert!(
            close(p.origin.x, board[i].origin.x, 1e-12),
            "the board's x is kept"
        );
        assert_eq!(p.angle_degrees, 0.);
    }
    // A piece laid flat in 3D (turned about the body's width) is read where it lies on the
    // board.
    let mut flat = t.clone();
    flat.panels[0].placement.rotation_degrees.x = 90.;
    flat.panels[0].layout_2d = Some(DVec2::new(0.3, 2.0));
    let board = authoring::board_placements(&flat);
    let on_body = ease::placements_on_body(&flat, 1.75, &board);
    assert_eq!(on_body[0], board[0]);
    assert!(close(on_body[1].origin.y, 0.25, 1e-9));
    // Leaning a little keeps the body's height; turned over (upside down) does not.
    let mut lean = t.clone();
    lean.panels[0].placement.rotation_degrees.z = 10.;
    assert!(close(
        ease::placements_on_body(&lean, 1.75, &board)[0].origin.y,
        0.25,
        1e-9
    ));
    lean.panels[0].placement.rotation_degrees.z = 180.;
    assert_eq!(ease::placements_on_body(&lean, 1.75, &board)[0], board[0]);
    // The silhouette's level lines then cross the T-shirt where they cross the body: the bust
    // line of a 1.75 m figure runs about 0.5 m below the head's top, above the shirt's
    // underarm, through its cut-on sleeves; the bust is read just under the underarm, where
    // the sleeves part from the body, and the sleeves are left out.
    let on_body = ease::placements_on_body(&t, 1.75, &authoring::board_placements(&t));
    let poly = t.panels[0].polygon.as_ref().unwrap();
    let under = poly.edges.iter().position(|e| e == "side-right").unwrap();
    let underarm_v = on_body[0].origin.y + poly.points[under].y;
    let read_at = ease::underarm_line(poly, on_body[0], 0.5, Some(0.7));
    assert!(
        read_at > underarm_v && read_at < underarm_v + 0.01,
        "{read_at} vs {underarm_v}"
    );
    assert_eq!(
        ease::underarm_line(poly, on_body[0], 0.5, None),
        0.5,
        "no waist: as given"
    );
    let rows = ease::base_girths(
        &t,
        &on_body,
        None,
        &[(Level::Bust, 0.5), (Level::Waist, 0.7)],
    )
    .unwrap();
    assert_eq!(rows[0].pieces.len(), 2);
    assert!(rows[0].missed.is_empty());
    assert!(
        rows[0].garment_m > 0.9 && rows[0].garment_m < 1.1,
        "{}",
        rows[0].garment_m
    );
}
