//! One handle per point on cutouts: an internal line's anchor is smooth (one tangent, mirrored
//! on both sides) unless it is a corner with its own incoming tangent. Old documents have no
//! corners and keep their bytes; the pen rule, edits, mirroring, scaling, splitting, trimming,
//! curve simplification, cloning a shape as a piece and grading carry the corners along.
use fashioncraft::{
    authoring::{self, Command},
    garment::{
        GarmentTemplate,
        domain::InternalLine,
        grading::{Grading, Target, apply::template_in_size},
        meshing::MeshingSettings,
        presets::{self, GarmentKind, TshirtMeasurements, tshirt},
        shapes::{self, MirrorAxis, Primitive},
    },
};
use glam::DVec2;

const MM: f64 = 0.001;

fn close(a: DVec2, b: DVec2) -> bool {
    (a - b).length() < 1e-9
}

/// A closed rounded diamond: four anchors with mirrored tangents.
fn diamond(at: DVec2) -> InternalLine {
    InternalLine {
        in_tangents: Vec::new(),
        id: "diamond".into(),
        points: vec![
            at + DVec2::new(0.05, 0.),
            at + DVec2::new(0., 0.05),
            at + DVec2::new(-0.05, 0.),
            at + DVec2::new(0., -0.05),
        ],
        tangents: vec![
            DVec2::new(0., 0.02),
            DVec2::new(-0.02, 0.),
            DVec2::new(0., -0.02),
            DVec2::new(0.02, 0.),
        ],
        closed: true,
        group: None,
    }
}

/// A lone 40 × 60 cm piece; the lines are pushed by each test.
fn piece() -> GarmentTemplate {
    authoring::apply(
        &presets::basic(GarmentKind::Tshirt, 0),
        Command::Primitive {
            kind: Primitive::Rectangle,
            size: DVec2::new(0.4, 0.6),
            sweep_degrees: 180.,
            origin: DVec2::ZERO,
            meshing: MeshingSettings {
                target_edge_m: 0.04,
                ..Default::default()
            },
            fabric: "woven-reference".into(),
            replace: true,
        },
    )
    .unwrap()
    .template
}

fn lo(t: &GarmentTemplate) -> DVec2 {
    t.panels[0]
        .polygon
        .as_ref()
        .unwrap()
        .points
        .iter()
        .fold(DVec2::MAX, |m, p| m.min(*p))
}

fn push(t: &mut GarmentTemplate, line: InternalLine) {
    t.panels[0].polygon.as_mut().unwrap().lines.push(line);
}

fn line<'a>(t: &'a GarmentTemplate, id: &str) -> &'a InternalLine {
    t.panels
        .iter()
        .flat_map(|p| p.polygon.as_ref().unwrap().lines.iter())
        .find(|l| l.id == id)
        .unwrap_or_else(|| panic!("line {id} not found"))
}

#[test]
fn old_documents_have_no_corners_and_keep_their_bytes() {
    let json = r#"{"id":"l","points":[[0.0,0.0],[0.1,0.0],[0.1,0.1]],"tangents":[[0.02,0.0],[0.01,0.01],[0.0,0.02]]}"#;
    let line: InternalLine = serde_json::from_str(json).unwrap();
    assert!(line.in_tangents.is_empty());
    assert!((0..3).all(|i| !line.is_corner(i) && line.in_tangent(i) == line.tangents[i]));
    assert_eq!(
        serde_json::to_string(&line).unwrap(),
        json,
        "no new key on an old line"
    );
    // The spans are the same cubics as before: the incoming control point mirrors the tangent.
    assert_eq!(
        line.span_controls(0),
        [
            line.points[0],
            line.points[0] + line.tangents[0],
            line.points[1] - line.tangents[1],
            line.points[1]
        ]
    );

    // A document that spells every anchor smooth loads, and saves without the key again.
    let spelled = r#"{"id":"l","points":[[0.0,0.0],[0.1,0.0]],"tangents":[[0.0,0.0],[0.0,0.0]],"in_tangents":[null,null]}"#;
    let mut smooth: InternalLine = serde_json::from_str(spelled).unwrap();
    assert_eq!(smooth.in_tangents.len(), 2);
    smooth.tidy();
    assert!(smooth.in_tangents.is_empty());
    assert!(
        !serde_json::to_string(&smooth)
            .unwrap()
            .contains("in_tangents")
    );

    // A corner is saved as its own incoming tangent, the others as null.
    let mut corner = line.clone();
    corner.set_in_tangent(1, Some(DVec2::new(0.03, 0.)));
    let text = serde_json::to_string(&corner).unwrap();
    assert!(
        text.contains(r#""in_tangents":[null,[0.03,0.0],null]"#),
        "{text}"
    );
    let back: InternalLine = serde_json::from_str(&text).unwrap();
    assert!(back.is_corner(1) && close(back.in_tangent(1), DVec2::new(0.03, 0.)));
    assert_eq!(
        back.span_controls(0)[2],
        back.points[1] - DVec2::new(0.03, 0.)
    );
    assert_eq!(back.span_controls(1)[1], back.points[1] + back.tangents[1]);
    // Smoothing it again drops the key.
    corner.set_in_tangent(1, None);
    assert_eq!(serde_json::to_string(&corner).unwrap(), json);
}

#[test]
fn a_corner_changes_only_the_incoming_span_and_bad_corner_lists_are_refused() {
    let smooth = diamond(DVec2::splat(0.2));
    let mut corner = smooth.clone();
    corner.set_in_tangent(1, Some(DVec2::new(-0.04, 0.)));
    let a = smooth.samples().unwrap();
    let b = corner.samples().unwrap();
    // The first span (0 → 1) changes, every other span is sampled identically.
    let first_differs = a.len() != b.len() || a.iter().zip(&b).any(|(p, q)| !close(*p, *q));
    assert!(first_differs);
    let tail = |s: &[DVec2]| -> Vec<DVec2> {
        let from = s
            .iter()
            .position(|p| close(*p, DVec2::splat(0.2) + DVec2::new(0., 0.05)))
            .unwrap();
        s[from..].to_vec()
    };
    assert_eq!(tail(&a), tail(&b), "spans after the corner are unchanged");
    assert!(!corner.is_straight() && !smooth.is_straight());
    let mut straight = smooth.clone();
    straight.tangents = vec![DVec2::ZERO; 4];
    assert!(straight.is_straight());
    straight.set_in_tangent(2, Some(DVec2::new(0.01, 0.)));
    assert!(
        !straight.is_straight(),
        "a corner's incoming handle makes it curved"
    );

    let mut short = smooth.clone();
    short.in_tangents = vec![Some(DVec2::ZERO)];
    assert!(short.check().unwrap_err().contains("corners"));
    let mut nan = smooth.clone();
    nan.in_tangents = vec![None, Some(DVec2::new(f64::NAN, 0.)), None, None];
    assert!(nan.check().is_err());
    // The template refuses such a line too.
    let mut t = piece();
    push(&mut t, short);
    let poly = t.panels[0].polygon.clone().unwrap();
    let err = authoring::apply(
        &t,
        Command::Shape {
            panel: t.panels[0].id.clone(),
            polygon: poly,
        },
    )
    .err()
    .unwrap();
    assert!(err.contains("corners"), "{err}");
}

#[test]
fn moving_a_handle_follows_the_pen_rule() {
    let mut l = diamond(DVec2::ZERO);
    // Smooth: either handle moves both.
    l.move_handle(1, DVec2::new(-0.03, 0.01), false, false);
    assert!(close(l.tangents[1], DVec2::new(-0.03, 0.01)) && !l.is_corner(1));
    l.move_handle(1, DVec2::new(-0.01, 0.), true, false);
    assert!(close(l.tangents[1], DVec2::new(-0.01, 0.)) && !l.is_corner(1));
    // Alt: the incoming handle breaks away, the outgoing one stays.
    l.move_handle(1, DVec2::new(-0.05, -0.02), true, true);
    assert!(l.is_corner(1));
    assert!(close(l.tangents[1], DVec2::new(-0.01, 0.)));
    assert!(close(l.in_tangent(1), DVec2::new(-0.05, -0.02)));
    // On a corner each side moves alone, Alt or not.
    l.move_handle(1, DVec2::new(-0.02, 0.02), false, true);
    assert!(close(l.tangents[1], DVec2::new(-0.02, 0.02)));
    assert!(close(l.in_tangent(1), DVec2::new(-0.05, -0.02)));
    l.move_handle(1, DVec2::new(-0.06, 0.), true, false);
    assert!(close(l.in_tangent(1), DVec2::new(-0.06, 0.)));
    assert!(close(l.tangents[1], DVec2::new(-0.02, 0.02)));
    // Out of range is ignored.
    l.move_handle(9, DVec2::X, true, true);
    assert_eq!(l.in_tangents.len(), 4);
}

#[test]
fn removing_truncating_draining_and_reordering_keep_corners_with_their_anchors() {
    let mut l = diamond(DVec2::ZERO);
    l.set_in_tangent(2, Some(DVec2::new(0.01, -0.03)));
    let v = l.in_tangent(2);
    let p2 = l.points[2];
    let mut r = l.clone();
    r.remove_point(0);
    assert!(r.is_corner(1) && close(r.in_tangent(1), v) && r.points[1] == p2);
    let mut o = l.clone();
    o.reorder(&[2, 3, 0, 1]);
    assert!(o.is_corner(0) && close(o.in_tangent(0), v) && o.points[0] == p2);
    assert!((1..4).all(|k| !o.is_corner(k)));
    let mut d = l.clone();
    d.drain_front(2);
    assert!(d.is_corner(0) && close(d.in_tangent(0), v) && d.points.len() == 2);
    let mut t = l.clone();
    t.truncate(2);
    assert!(
        t.in_tangents.is_empty(),
        "no corner left: the list is dropped"
    );
    let mut s = l.clone();
    s.map_tangents(|t| DVec2::new(-t.x, t.y));
    assert!(close(s.in_tangent(2), DVec2::new(-0.01, -0.03)));
    assert!(close(s.tangents[2], DVec2::new(0., -0.02)));
}

#[test]
fn mirroring_and_resizing_a_piece_carry_the_incoming_handles() {
    let mut t = piece();
    let mut d = diamond(lo(&t) + DVec2::new(0.2, 0.3));
    d.set_in_tangent(1, Some(DVec2::new(-0.04, 0.01)));
    push(&mut t, d.clone());

    let mut poly = t.panels[0].polygon.clone().unwrap();
    shapes::mirror(&mut poly, MirrorAxis::X, DVec2::new(0.4, 0.6));
    let m = &poly.lines[0];
    assert!(m.is_corner(1));
    // Both handles of the corner went through the same reflection as every other tangent.
    let reflected = |v: DVec2| DVec2::new(-v.x, v.y);
    assert!(
        close(m.tangents[3], reflected(d.tangents[3])),
        "{:?}",
        m.tangents
    );
    assert!(
        close(m.in_tangent(1), reflected(d.in_tangent(1))),
        "{:?}",
        m.in_tangent(1)
    );

    let resized = authoring::apply(
        &t,
        Command::Dimensions {
            panel: t.panels[0].id.clone(),
            width: 0.8,
            height: 0.3,
        },
    )
    .unwrap()
    .template;
    let r = line(&resized, "diamond");
    assert!(r.is_corner(1));
    let scale = DVec2::new(2., 0.5);
    assert!(close(r.tangents[0], d.tangents[0] * scale));
    assert!(close(r.in_tangent(1), d.in_tangent(1) * scale));
    assert!(!r.is_corner(0) && close(r.in_tangent(0), r.tangents[0]));
}

#[test]
fn splitting_and_trimming_keep_corners_with_their_anchors() {
    let mut t = piece();
    let at = lo(&t);
    let mut zig = InternalLine {
        in_tangents: Vec::new(),
        id: "zig".into(),
        points: vec![
            at + DVec2::new(0.05, 0.1),
            at + DVec2::new(0.15, 0.15),
            at + DVec2::new(0.25, 0.1),
            at + DVec2::new(0.35, 0.15),
        ],
        tangents: vec![
            DVec2::ZERO,
            DVec2::new(0.02, 0.),
            DVec2::new(0.02, 0.),
            DVec2::ZERO,
        ],
        closed: false,
        group: None,
    };
    zig.set_in_tangent(1, Some(DVec2::new(0.02, 0.01)));
    push(&mut t, zig);
    let mut d = diamond(at + DVec2::new(0.2, 0.4));
    d.set_in_tangent(3, Some(DVec2::new(0.01, 0.01)));
    push(&mut t, d);
    let panel = t.panels[0].id.clone();

    // Splitting the open line at its third anchor: the corner stays in the first part, the
    // split anchor is smooth and sharp in both parts.
    let split = authoring::apply(
        &t,
        Command::SplitLine {
            panel: panel.clone(),
            line: "zig".into(),
            point: 2,
        },
    )
    .unwrap()
    .template;
    let first = line(&split, "zig");
    assert_eq!(first.points.len(), 3);
    assert!(first.is_corner(1) && close(first.in_tangent(1), DVec2::new(0.02, 0.01)));
    assert!(!first.is_corner(2) && first.tangents[2] == DVec2::ZERO);
    let second = line(&split, "zig_2");
    assert_eq!(second.points.len(), 2);
    assert!(second.in_tangents.is_empty());

    // Trimming the second segment of the closed shape opens it from anchor 2 round to 1: the
    // corner that was anchor 3 is now anchor 1.
    let trimmed = authoring::apply(
        &t,
        Command::TrimLine {
            panel,
            line: "diamond".into(),
            segment: 1,
        },
    )
    .unwrap()
    .template;
    let open = line(&trimmed, "diamond");
    assert!(!open.closed && open.points.len() == 4);
    assert!(open.is_corner(1) && close(open.in_tangent(1), DVec2::new(0.01, 0.01)));
    assert!(close(
        open.points[1],
        at + DVec2::new(0.2, 0.4) + DVec2::new(0., -0.05)
    ));
    assert!((0..4).filter(|&k| open.is_corner(k)).count() == 1);
}

#[test]
fn curve_simplification_keeps_corners_and_their_two_handles() {
    let mut t = piece();
    let at = lo(&t);
    let mut wave = InternalLine {
        in_tangents: Vec::new(),
        id: "wave".into(),
        points: (0..5)
            .map(|k| {
                at + DVec2::new(
                    0.05 + 0.075 * k as f64,
                    0.3 + if k % 2 == 0 { 0. } else { 0.03 },
                )
            })
            .collect(),
        tangents: vec![
            DVec2::ZERO,
            DVec2::new(0.02, 0.),
            DVec2::new(0.02, 0.),
            DVec2::new(0.02, 0.),
            DVec2::ZERO,
        ],
        closed: false,
        group: None,
    };
    // The corner arrives from above, going down and right, and leaves level.
    wave.set_in_tangent(2, Some(DVec2::new(0.02, -0.03)));
    push(&mut t, wave);
    let panel = t.panels[0].id.clone();
    let out = authoring::apply(
        &t,
        Command::OptimizeCurvePoints {
            panels: vec![panel],
            ratio: 0.,
        },
    )
    .unwrap()
    .template;
    let w = line(&out, "wave");
    // The two smooth curve anchors went; the corner stayed with its own two directions.
    assert_eq!(w.points.len(), 3, "{:?}", w.points);
    assert!(close(w.points[1], at + DVec2::new(0.2, 0.3)));
    assert!(w.is_corner(1));
    let dir = |v: DVec2| v.normalize();
    assert!(
        close(dir(w.tangents[1]), DVec2::X),
        "out {:?}",
        w.tangents[1]
    );
    assert!(
        close(dir(w.in_tangent(1)), dir(DVec2::new(0.02, -0.03))),
        "in {:?} (out {:?})",
        w.in_tangent(1),
        w.tangents[1]
    );
    assert!(w.tangents[1].length() > 0. && w.in_tangent(1).length() > 0.);
}

#[test]
fn a_shape_cloned_as_a_piece_keeps_the_corner_geometry() {
    let mut t = piece();
    let centre = lo(&t) + DVec2::new(0.2, 0.3);
    let mut d = diamond(centre);
    d.set_in_tangent(1, Some(DVec2::new(-0.04, 0.01)));
    push(&mut t, d.clone());
    let cloned = authoring::apply(
        &t,
        Command::CloneShapeAsPanel {
            panel: t.panels[0].id.clone(),
            line: "diamond".into(),
            origin: DVec2::new(1., 0.),
        },
    )
    .unwrap()
    .template;
    let piece = cloned.panels.last().unwrap().polygon.as_ref().unwrap();
    assert_eq!(piece.points.len(), 4);
    // The edge arriving at the corner ends with the corner's own incoming control point, the
    // edge leaving it starts with the outgoing one; the piece may be re-based, so compare
    // handle vectors.
    let k = piece
        .points
        .iter()
        .position(|p| close(*p - piece.points[0], d.points[1] - d.points[0]))
        .unwrap();
    let n = piece.points.len();
    let arriving = &piece.curves[&piece.edges[(k + n - 1) % n]];
    let leaving = &piece.curves[&piece.edges[k]];
    assert!(close(
        piece.points[k] - arriving[1],
        DVec2::new(-0.04, 0.01)
    ));
    assert!(close(leaving[0] - piece.points[k], d.tangents[1]));
    let smooth = (k + 2) % n;
    let arriving = &piece.curves[&piece.edges[(smooth + n - 1) % n]];
    let leaving = &piece.curves[&piece.edges[smooth]];
    assert!(close(
        piece.points[smooth] - arriving[1],
        leaving[0] - piece.points[smooth]
    ));
}

#[test]
fn an_outline_cloned_as_a_shape_keeps_its_corners() {
    // A piece whose right edge bows out with unequal handles: both of its ends are corners of
    // the outline, the other two points are plain.
    let mut t = piece();
    let base = lo(&t);
    let (c0, c1) = {
        let polygon = t.panels[0].polygon.as_mut().unwrap();
        let k = polygon
            .points
            .iter()
            .position(|p| close(*p, base + DVec2::new(0.4, 0.)))
            .expect("bottom-right corner");
        let c0 = polygon.points[k] + DVec2::new(0.03, 0.1);
        let c1 = polygon.points[(k + 1) % polygon.points.len()] + DVec2::new(0.06, -0.2);
        polygon.curves.insert(polygon.edges[k].clone(), [c0, c1]);
        (c0, c1)
    };
    let outline = t.panels[0].polygon.clone().unwrap();
    // A larger second piece receives the copy, centred on it.
    let t = authoring::apply(
        &t,
        Command::Primitive {
            kind: Primitive::Rectangle,
            size: DVec2::new(1., 1.4),
            sweep_degrees: 180.,
            origin: DVec2::new(2., 0.),
            meshing: MeshingSettings {
                target_edge_m: 0.04,
                ..Default::default()
            },
            fabric: "woven-reference".into(),
            replace: false,
        },
    )
    .unwrap()
    .template;
    let target = t.panels.last().unwrap();
    let centre = {
        let (a, b) =
            fashioncraft::authoring::arrange2d::bounds(&target.polygon.as_ref().unwrap().points)
                .unwrap();
        (a + b) * 0.5
    };
    let shift = {
        let mut ring = Vec::new();
        for k in 0..outline.points.len() {
            ring.extend(outline.edge_points(k).unwrap());
        }
        let (a, b) = fashioncraft::authoring::arrange2d::bounds(&ring).unwrap();
        centre - (a + b) * 0.5
    };
    let after = authoring::apply(
        &t,
        Command::ClonePanelAsShape {
            source: t.panels[0].id.clone(),
            target: target.id.clone(),
            center: centre,
        },
    )
    .unwrap()
    .template;
    let shape = after
        .panels
        .last()
        .unwrap()
        .polygon
        .as_ref()
        .unwrap()
        .lines
        .last()
        .unwrap();
    assert!(shape.closed);
    assert_eq!(shape.points.len(), outline.points.len());
    let k = shape
        .points
        .iter()
        .position(|p| close(*p, c0 - DVec2::new(0.03, 0.1) + shift))
        .expect("the curved edge's start");
    let n = shape.points.len();
    // Exactly the two ends of the curved edge are corners, and the span between them has the
    // outline's control points, moved with the shape.
    for i in 0..n {
        assert_eq!(shape.is_corner(i), i == k || i == (k + 1) % n, "point {i}");
    }
    let span = shape.span_controls(k);
    assert!(close(span[1], c0 + shift) && close(span[2], c1 + shift));
    // The other spans are straight, and the whole copy encloses the outline's area.
    for i in 0..n {
        if i != k {
            let s = shape.span_controls(i);
            assert!(close(s[1], s[0]) && close(s[2], s[3]), "span {i} straight");
        }
    }
    let area = fashioncraft::garment::domain::area(&shape.samples().unwrap()).abs();
    let mut ring = Vec::new();
    for i in 0..n {
        let samples = outline.edge_points(i).unwrap();
        ring.extend_from_slice(&samples[..samples.len() - 1]);
    }
    let reference = fashioncraft::garment::domain::area(&ring).abs();
    assert!((area - reference).abs() < 1e-9, "{area} vs {reference}");
}

#[test]
fn graded_sizes_carry_the_corner_through_the_same_map_as_the_tangent() {
    let mut t = tshirt(&TshirtMeasurements::default(), 0).unwrap();
    let front = t.panels.iter().position(|p| p.id == "front").unwrap();
    let poly = t.panels[front].polygon.as_mut().unwrap();
    let (lo, hi) = poly
        .points
        .iter()
        .fold((DVec2::MAX, DVec2::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
    let mut d = diamond((lo + hi) * 0.5);
    d.points
        .iter_mut()
        .for_each(|p| *p = (lo + hi) * 0.5 + (*p - (lo + hi) * 0.5) * 0.6);
    d.tangents.iter_mut().for_each(|t| *t *= 0.6);
    // The corner's incoming tangent is twice its outgoing one: a linear map keeps that ratio.
    d.set_in_tangent(1, Some(d.tangents[1] * 2.));
    poly.lines.push(d.clone());
    let mut g = Grading::new("Women", &["S", "M", "L"], 1).unwrap();
    for (edge, step) in [
        ("side-right", DVec2::new(10., 6.)),
        ("hem", DVec2::new(10., 15.)),
        ("side-left", DVec2::new(-10., 15.)),
        ("shoulder-right", DVec2::new(5., 0.)),
        ("shoulder-left", DVec2::new(-5., 0.)),
    ] {
        g.set_step(
            &Target::Point {
                panel: "front".into(),
                edge: edge.into(),
            },
            step * MM,
        )
        .unwrap();
    }
    let group = g.groups[0].id.clone();
    let large = g.groups[0].sizes[2].id.clone();
    t.grading = Some(g);
    let big = template_in_size(&t, &group, &large).unwrap();
    let l = line(&big, "diamond");
    assert!(l.is_corner(1));
    assert!(
        close(l.in_tangent(1), l.tangents[1] * 2.),
        "in {:?} out {:?}",
        l.in_tangent(1),
        l.tangents[1]
    );
    assert!((0..4).filter(|&k| l.is_corner(k)).count() == 1);
    assert!(l.samples().is_ok());
}
