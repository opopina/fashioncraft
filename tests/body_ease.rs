//! Bodies per size and the ease table: a size group remembers the body each size is graded
//! for (saved only when present, so old files are unchanged), fills the sizes from the base by
//! steps and interpolates a body for an inserted size; the ease table measures the pattern
//! along a board line in the base and in a graded size, counts pieces by how they are cut,
//! and lists the pieces a line misses.
use fashioncraft::{
    authoring,
    garment::{
        GarmentTemplate,
        grading::{
            Grading, Target,
            body::{Body, Level},
            ease,
        },
        presets::{TshirtMeasurements, tshirt},
    },
};
use glam::DVec2;

const MM: f64 = 0.001;

fn point(panel: &str, edge: &str) -> Target {
    Target::Point {
        panel: panel.into(),
        edge: edge.into(),
    }
}

/// The T-shirt in S, M (base), L and XL, 10 mm wider at each side a size on both pieces.
fn graded_tshirt() -> GarmentTemplate {
    let mut t = tshirt(&TshirtMeasurements::default(), 0).unwrap();
    let mut g = Grading::new("Women", &["S", "M", "L", "XL"], 1).unwrap();
    for panel in ["front", "back"] {
        for (edge, step) in [
            ("sleeve-under-right", DVec2::new(10., 6.)),
            ("side-right", DVec2::new(10., 6.)),
            ("hem", DVec2::new(10., 15.)),
            ("side-left", DVec2::new(-10., 15.)),
            ("sleeve-under-left", DVec2::new(-10., 6.)),
        ] {
            g.set_step(&point(panel, edge), step * MM).unwrap();
        }
    }
    t.grading = Some(g);
    t
}

fn size_id(t: &GarmentTemplate, name: &str) -> String {
    let g = &t.grading.as_ref().unwrap().groups[0];
    g.sizes.iter().find(|s| s.name == name).unwrap().id.clone()
}

fn group_id(t: &GarmentTemplate) -> String {
    t.grading.as_ref().unwrap().groups[0].id.clone()
}

fn body(height: f64, bust: f64, waist: f64, hip: f64) -> Body {
    Body {
        height_m: height,
        bust_m: bust,
        waist_m: waist,
        hip_m: hip,
        arm_m: 0.6,
        inseam_m: 0.78,
    }
}

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn bodies_save_only_when_present_and_come_back() {
    let mut t = graded_tshirt();
    let json = serde_json::to_string(&t).unwrap();
    assert!(
        !json.contains("bodies"),
        "a grading without bodies saves as before"
    );
    let group = group_id(&t);
    let m = size_id(&t, "M");
    t.grading
        .as_mut()
        .unwrap()
        .set_body(&group, &m, body(1.68, 0.88, 0.68, 0.94))
        .unwrap();
    let json = serde_json::to_string_pretty(&t).unwrap();
    assert!(json.contains("bodies"));
    let back: GarmentTemplate = serde_json::from_str(&json).unwrap();
    assert_eq!(back.grading, t.grading);
    // A body for a size that is not in the group, or out of range, is refused.
    let g = t.grading.as_mut().unwrap();
    assert!(
        g.set_body(&group, "s99", body(1.68, 0.88, 0.68, 0.94))
            .is_err()
    );
    assert!(g.set_body(&group, &m, body(0.1, 0.88, 0.68, 0.94)).is_err());
    assert!(
        g.set_body(&group, &m, body(1.68, f64::NAN, 0.68, 0.94))
            .is_err()
    );
}

#[test]
fn bodies_fill_by_steps_interpolate_on_insert_and_go_with_their_size() {
    let mut t = graded_tshirt();
    let group = group_id(&t);
    let (s, m, l, xl) = (
        size_id(&t, "S"),
        size_id(&t, "M"),
        size_id(&t, "L"),
        size_id(&t, "XL"),
    );
    let g = t.grading.as_mut().unwrap();
    let step = Body {
        height_m: 0.004,
        bust_m: 0.04,
        waist_m: 0.04,
        hip_m: 0.04,
        arm_m: 0.001,
        inseam_m: 0.002,
    };
    assert!(
        g.fill_bodies_by_steps(&group, step).is_err(),
        "filling needs the base size's body"
    );
    g.set_body(&group, &m, body(1.68, 0.88, 0.68, 0.94))
        .unwrap();
    g.fill_bodies_by_steps(&group, step).unwrap();
    let at = |g: &Grading, id: &str| g.groups[0].bodies[id];
    assert!(close(at(g, &s).bust_m, 0.84, 1e-12));
    assert!(close(at(g, &l).bust_m, 0.92, 1e-12));
    assert!(close(at(g, &xl).bust_m, 0.96, 1e-12));
    assert!(close(at(g, &xl).height_m, 1.688, 1e-12));
    assert!(close(at(g, &s).hip_m, 0.90, 1e-12));
    // A size put between L and XL takes the body halfway between theirs.
    let between = g.add_size(&group, "L+", Some(&l)).unwrap();
    assert!(close(at(g, &between).bust_m, 0.94, 1e-12));
    assert!(close(at(g, &between).waist_m, 0.74, 1e-12));
    // A new largest size carries the last step on.
    let xxl = g.add_size(&group, "XXL", None).unwrap();
    assert!(close(at(g, &xxl).bust_m, 0.98, 1e-12));
    // A removed size takes its body with it; the others stay.
    g.remove_size(&group, &s).unwrap();
    assert!(!g.groups[0].bodies.contains_key(&s));
    assert!(close(at(g, &l).bust_m, 0.92, 1e-12));
    g.validate().unwrap();
    g.clear_bodies(&group, Some(&l)).unwrap();
    assert!(!g.groups[0].bodies.contains_key(&l));
    g.clear_bodies(&group, None).unwrap();
    assert!(g.groups[0].bodies.is_empty());
}

/// Width of the chord outline of `panel` along the board line `v`, by a plain crossing
/// count, independent of the library's sampling.
fn chord_width(t: &GarmentTemplate, panel: &str, v: f64) -> f64 {
    let i = t.panels.iter().position(|p| p.id == panel).unwrap();
    let origin = authoring::layout(t, i);
    let pts = &t.panels[i].polygon.as_ref().unwrap().points;
    let mut xs: Vec<f64> = vec![];
    for k in 0..pts.len() {
        let (a, b) = (origin + pts[k], origin + pts[(k + 1) % pts.len()]);
        if (a.y < v) != (b.y < v) {
            xs.push(a.x + (b.x - a.x) * (v - a.y) / (b.y - a.y));
        }
    }
    xs.sort_by(|a, b| a.total_cmp(b));
    xs.chunks(2).map(|p| p[1] - p[0]).sum()
}

/// A board line through both pieces' bodies, halfway between the underarm and the hem.
fn body_line(t: &GarmentTemplate) -> f64 {
    let i = t.panels.iter().position(|p| p.id == "front").unwrap();
    let poly = t.panels[i].polygon.as_ref().unwrap();
    let under = poly.edges.iter().position(|e| e == "side-right").unwrap();
    let hem = poly.points.iter().map(|p| p.y).fold(f64::MIN, f64::max);
    authoring::layout(t, i).y + (poly.points[under].y + hem) * 0.5
}

#[test]
fn ease_measures_the_pattern_along_a_board_line_in_every_size() {
    let mut t = graded_tshirt();
    let group = group_id(&t);
    let (m, l, xl) = (size_id(&t, "M"), size_id(&t, "L"), size_id(&t, "XL"));
    let v = body_line(&t);
    let expected = chord_width(&t, "front", v) + chord_width(&t, "back", v);
    assert!(
        expected > 0.8,
        "the T-shirt's body is wider than 80 cm: {expected}"
    );
    {
        let g = t.grading.as_mut().unwrap();
        g.set_body(&group, &m, body(1.68, 0.88, 0.68, 0.94))
            .unwrap();
        g.set_body(&group, &l, body(1.68, 0.92, 0.72, 0.98))
            .unwrap();
        // XL's body grows 50 mm at the bust where the grade gives 40: a drift of −10 mm.
        g.set_body(&group, &xl, body(1.68, 0.97, 0.76, 1.02))
            .unwrap();
    }
    let placements = authoring::board_placements(&t);
    let g = t.grading.as_ref().unwrap().groups[0].clone();
    let levels = [(Level::Bust, v)];
    let table = ease::table(&t, &placements, &g, &levels).unwrap();
    let base = table.at(&m, Level::Bust).unwrap();
    assert!(
        close(base.garment_m, expected, 1e-9),
        "{} vs {expected}",
        base.garment_m
    );
    assert_eq!(base.pieces.len(), 2);
    assert!(base.pieces.iter().all(|p| p.multiplicity == 1));
    assert!(base.missed.is_empty());
    assert!(close(base.ease_m().unwrap(), expected - 0.88, 1e-9));
    // L: each piece 20 mm wider along the same line, the body 40 mm fuller: no drift.
    let in_l = table.at(&l, Level::Bust).unwrap();
    assert!(
        close(in_l.garment_m, expected + 0.040, 1e-9),
        "{}",
        in_l.garment_m
    );
    assert!(close(table.drift_m(&g, &l, Level::Bust).unwrap(), 0., 1e-9));
    // XL: the pattern grows 80 mm, the body 90: the ease drifts by −10 mm.
    let in_xl = table.at(&xl, Level::Bust).unwrap();
    assert!(close(in_xl.garment_m, expected + 0.080, 1e-9));
    assert!(close(
        table.drift_m(&g, &xl, Level::Bust).unwrap(),
        -0.010,
        1e-9
    ));
    // S has no body: its garment is measured, its ease is unknown.
    let s = size_id(&t, "S");
    let in_s = table.at(&s, Level::Bust).unwrap();
    assert!(close(in_s.garment_m, expected - 0.040, 1e-9));
    assert!(in_s.ease_m().is_none());
    assert!(table.drift_m(&g, &s, Level::Bust).is_none());
}

#[test]
fn pieces_count_by_their_cutting_and_a_line_that_misses_them_is_reported() {
    let mut t = graded_tshirt();
    let v = body_line(&t);
    let i = t.panels.iter().position(|p| p.id == "front").unwrap();
    assert_eq!(ease::multiplicity(&t.panels[i]), 1);
    t.panels[i].cutting.left = 1;
    assert_eq!(ease::multiplicity(&t.panels[i]), 2);
    t.panels[i].cutting.fold_edge = Some("not-an-edge".into());
    assert_eq!(
        ease::multiplicity(&t.panels[i]),
        2,
        "a fold edge that names nothing is ignored"
    );
    t.panels[i].cutting.fold_edge = Some("side-left".into());
    assert_eq!(ease::multiplicity(&t.panels[i]), 4);
    let placements = authoring::board_placements(&t);
    let g = t.grading.as_ref().unwrap().groups[0].clone();
    let m = size_id(&t, "M");
    let table = ease::table(&t, &placements, &g, &[(Level::Hip, v)]).unwrap();
    let cell = table.at(&m, Level::Hip).unwrap();
    let front = chord_width(&t, "front", v);
    let back = chord_width(&t, "back", v);
    assert!(close(cell.garment_m, 4. * front + back, 1e-9));
    // A line above every piece crosses nothing: zero girth and both pieces listed.
    let above = table.sizes.len();
    assert_eq!(above, 4);
    let table = ease::table(&t, &placements, &g, &[(Level::Waist, -1.0)]).unwrap();
    let cell = table.at(&m, Level::Waist).unwrap();
    assert_eq!(cell.garment_m, 0.);
    assert_eq!(cell.pieces.len(), 0);
    assert_eq!(cell.missed, vec!["front".to_string(), "back".to_string()]);
}
