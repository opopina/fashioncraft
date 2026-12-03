//! Falsifiable CPU tests for 2D workshop capabilities:
//! 1) Hem & seam-allowance corner treatments (`MirroredHem`, `Squared90`, `AngledCut`, `Prolonged`, `Miter`).
//! 2) Grain lines with double arrowheads in 1:1 PDF (tiled A4, Projector, printer correction, legend) and print SVG.
//! 3) Pure 2D seam walking geometry on curved armhole <-> sleeve cap and M:N chains, plus single-undo matched notch pairs.

use fashioncraft::{
    authoring::{self, Command, History, seam_walk::SeamWalk},
    garment::{
        GarmentTemplate,
        dxf_aama::template as dxf_template,
        export,
        markings::{CornerTreatment, NotchKind},
        meshing::MeshingSettings,
        polygon::PolygonPattern,
        presets::{self, GarmentKind},
        print_pdf::{Paper, PrintLanguage, PrintOptions, print_pattern_pdf},
        seam::{BoundaryRef, DEFAULT_SEAM_STIFFNESS, SeamSpec, Side, audit},
    },
};
use glam::DVec2;

fn tapered_sleeve_template() -> GarmentTemplate {
    let mut t = presets::basic(GarmentKind::Tshirt, 0);
    t.panels.truncate(1);
    t.seams.clear();
    let panel = &mut t.panels[0];
    panel.id = "sleeve".into();
    panel.name = "Tapered sleeve".into();
    panel.pins.clear();
    panel.pin_points.clear();
    panel.pattern.width = 0.40;
    panel.pattern.height = 0.50;
    panel.grain_degrees = 37.5;
    // Tapered sleeve: 400 mm wide at top (y = 0), 300 mm wide at hem (y = 0.5).
    // Right side seam slopes inward (dx = -0.05, dy = +0.50); left slopes outward (-0.05, -0.50).
    panel.polygon = Some(PolygonPattern {
        points: vec![
            DVec2::new(0.00, 0.00),
            DVec2::new(0.40, 0.00),
            DVec2::new(0.35, 0.50),
            DVec2::new(0.05, 0.50),
        ],
        edges: vec![
            "top".into(),
            "side_right".into(),
            "hem".into(),
            "side_left".into(),
        ],
        subdivisions: 0,
        meshing: Some(MeshingSettings {
            target_edge_m: 0.08,
            ..Default::default()
        }),
        curves: Default::default(),
        holes: vec![],
        lines: vec![],
        target_lengths: Default::default(),
        seam_allowances: Default::default(),
        notches: Default::default(),
        corner_treatments: Default::default(),
    });
    t
}

#[test]
fn mirrored_hem_reflects_side_seam_across_hem_fold_line() {
    let base = tapered_sleeve_template();
    let base_json = serde_json::to_string(&base).unwrap();

    // Apply 10 mm side seam allowances and a 40 mm hem allowance.
    let mut t = base.clone();
    for (edge, w) in [("side_right", 0.010), ("hem", 0.040), ("side_left", 0.010)] {
        let edit = authoring::apply(
            &t,
            Command::SeamAllowance {
                panel: "sleeve".into(),
                edge: edge.into(),
                width_m: w,
            },
        )
        .unwrap();
        assert!(!edit.reset_simulation);
        t = edit.template;
    }

    // Apply MirroredHem to both hem corners ("hem" starts at bottom-right, "side_left" at bottom-left).
    for corner_edge in ["hem", "side_left"] {
        let edit = authoring::apply(
            &t,
            Command::SetCornerTreatment {
                panel: "sleeve".into(),
                edge: corner_edge.into(),
                treatment: CornerTreatment::MirroredHem,
            },
        )
        .unwrap();
        assert!(!edit.reset_simulation);
        assert!(authoring::same_physics(&base, &edit.template));
        assert!(authoring::only_appearance_changed(&t, &edit.template));
        t = edit.template;
    }

    let poly = t.panels[0].polygon.as_ref().unwrap();
    let contour = poly.cutting_contour().unwrap().unwrap();

    // Right side seam runs (0.40, 0) -> (0.35, 0.50); hem fold line is y = 0.50, cut line y = 0.54.
    let d_right = (DVec2::new(0.35, 0.50) - DVec2::new(0.40, 0.00)).normalize();
    let n_right = DVec2::new(d_right.y, -d_right.x);
    let side_cut_start = DVec2::new(0.40, 0.00) + n_right * 0.010;
    // Where the right side cut line meets the hem fold line y = 0.50:
    let s_fold = (0.50 - side_cut_start.y) / d_right.y;
    let expected_fold_r = side_cut_start + d_right * s_fold;
    // Reflecting the right side cut line across y = 0.50 to y = 0.54:
    // At y = 0.46 on the side cut line, x = expected_fold_r.x - (0.04 / d_right.y) * d_right.x.
    let expected_hem_r = DVec2::new(expected_fold_r.x - (0.040 / d_right.y) * d_right.x, 0.54);

    let nearest = |target: DVec2| {
        contour
            .outer
            .iter()
            .map(|p| p.distance(target))
            .fold(f64::INFINITY, f64::min)
    };
    let err_fold_r = nearest(expected_fold_r);
    let err_hem_r = nearest(expected_hem_r);
    assert!(
        err_fold_r < 1e-5,
        "right fold point off by {:.4} mm (expected {expected_fold_r:?})",
        err_fold_r * 1000.
    );
    assert!(
        err_hem_r < 1e-5,
        "right mirrored hem corner off by {:.4} mm (expected {expected_hem_r:?})",
        err_hem_r * 1000.
    );
    // Symmetric left hem corner: reflected across x = 0.20.
    let expected_fold_l = DVec2::new(0.40 - expected_fold_r.x, expected_fold_r.y);
    let expected_hem_l = DVec2::new(0.40 - expected_hem_r.x, expected_hem_r.y);
    assert!(nearest(expected_fold_l) < 1e-5);
    assert!(nearest(expected_hem_l) < 1e-5);

    // DXF-AAMA/ASTM export consumes the exact same cutting contour.
    let dxf_piece = dxf_template::piece(&t, &t.panels[0], &Default::default()).unwrap();
    assert_eq!(dxf_piece.cut.points.len(), contour.outer.len());

    // Setting back to Miter removes the entries so serialization omits `corner_treatments`.
    let mut cleared = t.clone();
    for corner_edge in ["hem", "side_left"] {
        cleared = authoring::apply(
            &cleared,
            Command::SetCornerTreatment {
                panel: "sleeve".into(),
                edge: corner_edge.into(),
                treatment: CornerTreatment::Miter,
            },
        )
        .unwrap()
        .template;
    }
    let cleared_json = serde_json::to_string(&cleared).unwrap();
    assert!(!cleared_json.contains("corner_treatments"));
    for edge in ["side_right", "hem", "side_left"] {
        cleared = authoring::apply(
            &cleared,
            Command::SeamAllowance {
                panel: "sleeve".into(),
                edge: edge.into(),
                width_m: 0.0,
            },
        )
        .unwrap()
        .template;
    }
    assert_eq!(serde_json::to_string(&cleared).unwrap(), base_json);
}

#[test]
fn squared_90_angled_cut_and_prolonged_corner_treatments() {
    let mut t = tapered_sleeve_template();
    for (edge, w) in [("side_right", 0.010), ("hem", 0.040), ("side_left", 0.010)] {
        t = authoring::apply(
            &t,
            Command::SeamAllowance {
                panel: "sleeve".into(),
                edge: edge.into(),
                width_m: w,
            },
        )
        .unwrap()
        .template;
    }

    // Squared90 at both hem corners: verify 90.00° ± 0.01° at both squared cut corners.
    let mut sq = t.clone();
    for corner_edge in ["hem", "side_left"] {
        sq = authoring::apply(
            &sq,
            Command::SetCornerTreatment {
                panel: "sleeve".into(),
                edge: corner_edge.into(),
                treatment: CornerTreatment::Squared90,
            },
        )
        .unwrap()
        .template;
    }
    let sq_outer = sq.panels[0]
        .polygon
        .as_ref()
        .unwrap()
        .cutting_contour()
        .unwrap()
        .unwrap()
        .outer;
    let n = sq_outer.len();
    let mut right_angles_on_hem = 0usize;
    for i in 0..n {
        if (sq_outer[i].y - 0.54).abs() < 1e-6 {
            let prev = (sq_outer[i] - sq_outer[(i + n - 1) % n]).normalize();
            let next = (sq_outer[(i + 1) % n] - sq_outer[i]).normalize();
            let angle_deg = (-prev).angle_to(next).abs().to_degrees();
            assert!(
                (angle_deg - 90.0).abs() <= 0.01,
                "Squared90 hem corner angle was {angle_deg:.6}°, expected 90.00° ± 0.01°"
            );
            right_angles_on_hem += 1;
        }
    }
    assert_eq!(right_angles_on_hem, 2);

    // AngledCut trims corner bulk compared to Miter.
    let area = |ring: &[DVec2]| -> f64 {
        (0..ring.len())
            .map(|i| ring[i].perp_dot(ring[(i + 1) % ring.len()]))
            .sum::<f64>()
            * 0.5
    };
    let miter_outer = t.panels[0]
        .polygon
        .as_ref()
        .unwrap()
        .cutting_contour()
        .unwrap()
        .unwrap()
        .outer;
    let angled = authoring::apply(
        &t,
        Command::SetCornerTreatment {
            panel: "sleeve".into(),
            edge: "hem".into(),
            treatment: CornerTreatment::AngledCut,
        },
    )
    .unwrap()
    .template;
    let angled_outer = angled.panels[0]
        .polygon
        .as_ref()
        .unwrap()
        .cutting_contour()
        .unwrap()
        .unwrap()
        .outer;
    assert!(area(&angled_outer) < area(&miter_outer) - 1e-6);

    // Prolonged extends a sharp acute corner (10°) without the standard 8x miter bevel cap.
    let mut wedge = tapered_sleeve_template();
    let theta = 10.0_f64.to_radians();
    let tip = DVec2::new(0.40, 0.00);
    let p_top = tip + DVec2::new(-0.30, 0.0);
    let p_bot = tip + DVec2::new(-0.30 * theta.cos(), 0.30 * theta.sin());
    let poly = wedge.panels[0].polygon.as_mut().unwrap();
    poly.points = vec![p_top, tip, p_bot];
    poly.edges = vec!["upper".into(), "lower".into(), "base".into()];
    poly.seam_allowances.insert("upper".into(), 0.010);
    poly.seam_allowances.insert("lower".into(), 0.010);
    poly.seam_allowances.insert("base".into(), 0.010);
    let miter_wedge = poly.cutting_contour().unwrap().unwrap().outer;
    // Standard Miter caps the 10° tip (1 / sin(5°) ≈ 11.47 > 8.0) with a 2-point bevel.
    assert_eq!(miter_wedge.len(), 4);
    poly.corner_treatments
        .insert("lower".into(), CornerTreatment::Prolonged);
    let prolonged_wedge = poly.cutting_contour().unwrap().unwrap().outer;
    // Prolonged joins the offset lines at their exact single sharp intersection.
    assert_eq!(prolonged_wedge.len(), 3);
}

#[test]
fn seam_walk_matches_audit_on_curved_armhole_sleeve_and_mn_chain_without_mutating() {
    // 1. Curved armhole <-> sleeve cap with ease and two correspondence notches.
    let mut t = presets::basic(GarmentKind::Tshirt, 0);
    t.panels.truncate(2);
    t.seams.clear();
    t.panels[0].id = "bodice".into();
    t.panels[0].name = "Bodice".into();
    t.panels[0].pins.clear();
    t.panels[0].pin_points.clear();
    t.panels[0].layout_2d = Some(DVec2::new(0.0, 0.0));
    t.panels[0].layout_rotation_degrees = 12.0;
    let mut bodice_poly = PolygonPattern {
        points: vec![
            DVec2::new(0.0, 0.0),
            DVec2::new(0.22, 0.0),
            DVec2::new(0.28, 0.24),
            DVec2::new(0.28, 0.50),
            DVec2::new(0.0, 0.50),
        ],
        edges: vec![
            "shoulder".into(),
            "armhole".into(),
            "side".into(),
            "hem".into(),
            "center".into(),
        ],
        subdivisions: 0,
        meshing: Some(MeshingSettings {
            target_edge_m: 0.08,
            ..Default::default()
        }),
        curves: Default::default(),
        holes: vec![],
        lines: vec![],
        target_lengths: Default::default(),
        seam_allowances: Default::default(),
        notches: Default::default(),
        corner_treatments: Default::default(),
    };
    bodice_poly.curves.insert(
        "armhole".into(),
        [DVec2::new(0.21, 0.12), DVec2::new(0.23, 0.21)],
    );
    t.panels[0].polygon = Some(bodice_poly);

    t.panels[1].id = "sleeve".into();
    t.panels[1].name = "Sleeve".into();
    t.panels[1].pins.clear();
    t.panels[1].pin_points.clear();
    t.panels[1].layout_2d = Some(DVec2::new(0.45, 0.0));
    let mut sleeve_poly = PolygonPattern {
        points: vec![
            DVec2::new(0.16, 0.0),
            DVec2::new(0.32, 0.16),
            DVec2::new(0.26, 0.45),
            DVec2::new(0.06, 0.45),
            DVec2::new(0.0, 0.16),
        ],
        edges: vec![
            "cap_front".into(),
            "under_front".into(),
            "cuff".into(),
            "under_back".into(),
            "cap_back".into(),
        ],
        subdivisions: 0,
        meshing: Some(MeshingSettings {
            target_edge_m: 0.08,
            ..Default::default()
        }),
        curves: Default::default(),
        holes: vec![],
        lines: vec![],
        target_lengths: Default::default(),
        seam_allowances: Default::default(),
        notches: Default::default(),
        corner_treatments: Default::default(),
    };
    sleeve_poly.curves.insert(
        "cap_back".into(),
        [DVec2::new(0.04, 0.05), DVec2::new(0.10, -0.02)],
    );
    sleeve_poly.curves.insert(
        "cap_front".into(),
        [DVec2::new(0.22, -0.02), DVec2::new(0.28, 0.05)],
    );
    t.panels[1].polygon = Some(sleeve_poly);

    // Curved 1:1 armhole <-> cap_back seam with reverse_b = true and interior notches.
    t.seams.push(SeamSpec {
        id: "armhole_seam".into(),
        a: BoundaryRef {
            reversed: false,
            panel: "bodice".into(),
            side: Side::Top,
            edge: Some("armhole".into()),
            range: [0., 1.],
        },
        b: BoundaryRef {
            reversed: false,
            panel: "sleeve".into(),
            side: Side::Top,
            edge: Some("cap_back".into()),
            range: [0., 1.],
        },
        a_tail: vec![],
        b_tail: vec![],
        reverse_b: true,
        notches: vec![[0.35, 0.30], [0.75, 0.72]],
        stiffness: DEFAULT_SEAM_STIFFNESS,
        allow_ease: true,
    });

    // 2. Also add a 1:2 M:N seam (bodice hem <-> sleeve cuff + under_front, trimmed) with reverse_b = true.
    t.seams.push(SeamSpec {
        id: "mn_seam".into(),
        a: BoundaryRef {
            reversed: false,
            panel: "bodice".into(),
            side: Side::Top,
            edge: Some("hem".into()),
            range: [0.05, 0.95],
        },
        b: BoundaryRef {
            reversed: false,
            panel: "sleeve".into(),
            side: Side::Top,
            edge: Some("under_front".into()),
            range: [0.5, 1.0],
        },
        a_tail: vec![],
        b_tail: vec![BoundaryRef {
            reversed: false,
            panel: "sleeve".into(),
            side: Side::Top,
            edge: Some("cuff".into()),
            range: [0.0, 0.8],
        }],
        reverse_b: true,
        notches: vec![[0.50, 0.45]],
        stiffness: DEFAULT_SEAM_STIFFNESS,
        allow_ease: true,
    });

    let before_json = serde_json::to_string(&t).unwrap();
    let report = audit::report(&t).unwrap();
    assert!(report.valid, "audit errors: {:?}", report.seams);

    for seam_id in ["armhole_seam", "mn_seam"] {
        let audited = report
            .seams
            .iter()
            .find(|s| s.seam_id == seam_id)
            .expect("audited seam");
        let walk = SeamWalk::new(&t, seam_id).unwrap();
        let intervals = walk.intervals();
        assert_eq!(intervals.len(), audited.intervals.len());
        for (wi, ai) in intervals.iter().zip(&audited.intervals) {
            assert!(
                (wi.a_length_m - ai.lengths_m[0]).abs() < 1e-5,
                "{seam_id}: A interval length mismatch"
            );
            assert!(
                (wi.b_length_m - ai.lengths_m[1]).abs() < 1e-5,
                "{seam_id}: B interval length mismatch"
            );
            assert!(
                (wi.difference_m - ai.difference_m).abs() < 1e-5,
                "{seam_id}: interval diff mismatch ({:.5} vs {:.5})",
                wi.difference_m * 1000.,
                ai.difference_m * 1000.
            );
        }
        for frac in [0.0, 0.25, 0.5, 0.75, 1.0] {
            let s = frac * walk.max_walk_m();
            let readout = walk.walk(&t, s);
            assert!(
                (readout.difference_m - audited.difference_m.unwrap()).abs() < 1e-5,
                "{seam_id} at s={s}: walked diff {:.5} mm vs audit {:.5} mm",
                readout.difference_m * 1000.,
                audited.difference_m.unwrap() * 1000.
            );
            assert!(
                ((readout.remaining_b_m - readout.remaining_a_m) - audited.difference_m.unwrap())
                    .abs()
                    < 1e-5
            );
            // Position, tangent, and opposing outward normal alignment at s.
            let p_b = readout
                .transform_b
                .map_point(readout.transform_b.pos_b_local);
            let t_b = readout
                .transform_b
                .map_dir(readout.transform_b.tangent_b_local);
            let n_b = readout
                .transform_b
                .map_dir(readout.transform_b.normal_b_local);
            assert!(p_b.distance(readout.contact_a_board) < 1e-12);
            assert!((t_b - readout.tangent_a_board).length() < 1e-12);
            assert!((n_b + readout.normal_a_board).length() < 1e-12);
        }
    }

    // Walking is strictly read-only on the template JSON.
    assert_eq!(serde_json::to_string(&t).unwrap(), before_json);

    // Optional matched notch pair placement commits both sides in one undoable transaction.
    let walk = SeamWalk::new(&t, "armhole_seam").unwrap();
    let s = walk.max_walk_m() * 0.5;
    let cmd = walk
        .matched_notch_command(&t, s, 0.005, NotchKind::V)
        .unwrap();
    let mut history = History::default();
    history.record(t.clone());
    let edit = authoring::apply(&t, cmd).unwrap();
    assert!(!edit.reset_simulation);
    assert!(authoring::only_appearance_changed(&t, &edit.template));
    assert_eq!(
        edit.template.panels[0]
            .polygon
            .as_ref()
            .unwrap()
            .notches
            .get("armhole")
            .map(Vec::len),
        Some(1)
    );
    assert_eq!(
        edit.template.panels[1]
            .polygon
            .as_ref()
            .unwrap()
            .notches
            .get("cap_back")
            .map(Vec::len),
        Some(1)
    );
    let undone = history.restore(&edit.template, false).unwrap();
    assert_eq!(
        serde_json::to_string(&undone.template).unwrap(),
        before_json
    );
}

/// Extract line segments `(p0, p1)` matching a given RGB stroke prefix from all PDF streams.
fn pdf_segments_with_rgb(pdf: &[u8], rgb_prefix: &str) -> Vec<(DVec2, DVec2)> {
    let text: String = pdf
        .iter()
        .map(|b| if *b < 0x80 { *b as char } else { '?' })
        .collect();
    let mut out = Vec::new();
    for line in text.lines() {
        if !line.starts_with(rgb_prefix) || !line.ends_with(" l S") {
            continue;
        }
        // Format: "r g b RG w w [] 0 d x0 y0 m x1 y1 l S"
        let tokens: Vec<&str> = line.split_whitespace().collect();
        if let Some(m_pos) = tokens.iter().position(|&t| t == "m")
            && m_pos >= 2
            && tokens.len() >= m_pos + 4
            && tokens[m_pos + 3] == "l"
            && let (Ok(x0), Ok(y0), Ok(x1), Ok(y1)) = (
                tokens[m_pos - 2].parse::<f64>(),
                tokens[m_pos - 1].parse::<f64>(),
                tokens[m_pos + 1].parse::<f64>(),
                tokens[m_pos + 2].parse::<f64>(),
            )
        {
            out.push((DVec2::new(x0, y0), DVec2::new(x1, y1)));
        }
    }
    out
}

#[test]
fn print_pdf_and_svg_include_grain_line_aligned_to_panel_grain_degrees() {
    let mut t = tapered_sleeve_template();
    t.panels[0].grain_degrees = 37.5;

    // 1. A4 tiled PDF (English cover legend + grain shaft aligned to 37.5° ± 0.01°).
    let (a4_pdf, summary) = print_pattern_pdf(&t, &PrintOptions::on(Paper::A4)).unwrap();
    assert!(summary.cover);
    assert!(summary.pattern_pages >= 1);
    let a4_text = String::from_utf8_lossy(&a4_pdf);
    assert!(
        a4_text.contains("(Grain line)"),
        "A4 cover legend must include Grain line"
    );
    // Paper grain ink is 0.120 0.360 0.480 RG; pick the longest shaft (excluding 14 mm legend swatch).
    let a4_grain = pdf_segments_with_rgb(&a4_pdf, "0.120 0.360 0.480 RG");
    let longest_a4 = a4_grain
        .into_iter()
        .max_by(|(a0, a1), (b0, b1)| a0.distance(*a1).total_cmp(&b0.distance(*b1)))
        .expect("grain line shaft in A4 PDF");
    assert!(longest_a4.0.distance(longest_a4.1) > 100.0);
    let a4_angle = (longest_a4.1 - longest_a4.0)
        .y
        .atan2((longest_a4.1 - longest_a4.0).x)
        .to_degrees()
        .rem_euclid(180.0);
    assert!(
        (a4_angle - 37.5).abs() <= 0.01,
        "A4 PDF grain angle was {a4_angle:.5}°, expected 37.50° ± 0.01°"
    );

    // Spanish cover page legend includes "Línea de hilo".
    let (es_pdf, _) = print_pattern_pdf(
        &t,
        &PrintOptions {
            language: PrintLanguage::Spanish,
            ..PrintOptions::on(Paper::A4)
        },
    )
    .unwrap();
    // WinAnsi byte 0xed is 'í'.
    assert!(
        es_pdf
            .windows(b"(L\xednea de hilo)".len())
            .any(|w| w == b"(L\xednea de hilo)"),
        "Spanish cover legend must include Línea de hilo"
    );

    // 2. Projector PDF (dark background, cyan grain ink 0.450 0.880 0.950 RG, aligned to 37.5° ± 0.01°).
    let (proj_pdf, proj_summary) =
        print_pattern_pdf(&t, &PrintOptions::on(Paper::Projector)).unwrap();
    assert!(!proj_summary.cover);
    assert_eq!(proj_summary.pattern_pages, 1);
    let proj_grain = pdf_segments_with_rgb(&proj_pdf, "0.450 0.880 0.950 RG");
    let longest_proj = proj_grain
        .into_iter()
        .max_by(|(a0, a1), (b0, b1)| a0.distance(*a1).total_cmp(&b0.distance(*b1)))
        .expect("grain line shaft in Projector PDF");
    assert!(longest_proj.0.distance(longest_proj.1) > 100.0);
    let proj_angle = (longest_proj.1 - longest_proj.0)
        .y
        .atan2((longest_proj.1 - longest_proj.0).x)
        .to_degrees()
        .rem_euclid(180.0);
    assert!(
        (proj_angle - 37.5).abs() <= 0.01,
        "Projector PDF grain angle was {proj_angle:.5}°, expected 37.50° ± 0.01°"
    );

    // 3. Printer check scale correction stretches the grain line accordingly.
    let (scaled_pdf, _) = print_pattern_pdf(
        &t,
        &PrintOptions {
            paper: Paper::Projector,
            cover: false,
            measured_check_mm: [98.0, 100.0],
            language: PrintLanguage::English,
        },
    )
    .unwrap();
    let scaled_grain = pdf_segments_with_rgb(&scaled_pdf, "0.450 0.880 0.950 RG")
        .into_iter()
        .max_by(|(a0, a1), (b0, b1)| a0.distance(*a1).total_cmp(&b0.distance(*b1)))
        .expect("scaled grain line shaft");
    let dx_ratio = (scaled_grain.1.x - scaled_grain.0.x) / (longest_proj.1.x - longest_proj.0.x);
    assert!(
        (dx_ratio - 100.0 / 98.0).abs() < 1e-3,
        "printer scale correction ratio was {dx_ratio:.5}, expected {:.5}",
        100.0 / 98.0
    );

    // 4. Print SVG includes the grain-line path with arrowheads.
    let svg = export::print_pattern_svg(&t).unwrap();
    assert!(
        svg.contains("data-role=\"grain-line\""),
        "print_pattern_svg must emit grain-line"
    );
}
