//! Size charts and the size of a draft: the shipped charts are valid runs, a body is matched
//! to the nearest size on one key (the smaller of two equally near), a measured garment is
//! turned into the body it was drafted for by the kind's typical ease, a grading is created
//! from a chart with bodies, and a group's bodies are filled from a chart by size name.
use fashioncraft::{
    authoring,
    garment::{
        GarmentTemplate,
        grading::{
            Grading,
            body::{Body, Level},
            chart::{self, GarmentKind, SizeKey},
            ease,
        },
        presets::{TshirtMeasurements, tshirt},
    },
};

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

fn body(bust: f64, waist: f64, hip: f64) -> Body {
    Body {
        height_m: 1.7,
        bust_m: bust,
        waist_m: waist,
        hip_m: hip,
        arm_m: 0.6,
        inseam_m: 0.78,
    }
}

#[test]
fn the_shipped_charts_are_valid_runs_with_a_medium_in_the_middle() {
    let presets = chart::presets();
    assert!(presets.len() >= 5);
    for c in &presets {
        c.validate().unwrap();
        assert!(c.sizes.len() >= 5, "{}", c.name);
        assert!(!c.note.is_empty());
        for pair in c.sizes.windows(2) {
            assert!(pair[1].body.bust_m > pair[0].body.bust_m);
        }
        assert_eq!(chart::preset(&c.id).as_ref(), Some(c));
    }
    let women = chart::preset("women-4cm").unwrap();
    let m = women.size("m").unwrap();
    assert!(close(m.body.bust_m, 0.88, 1e-12));
    assert!(close(women.size("L").unwrap().body.bust_m, 0.92, 1e-12));
    let men = chart::preset("men-4cm").unwrap();
    let l = men.size("L").unwrap().body;
    assert!(close(l.bust_m, 1.00, 1e-12));
    assert!(close(l.waist_m, 0.88, 1e-12));
    assert!(close(l.hip_m, 1.02, 1e-12));
    assert!(chart::preset("no-such-chart").is_none());
    // A chart that runs the wrong way is refused.
    let mut wrong = women.clone();
    wrong.sizes.reverse();
    assert!(wrong.validate().is_err());
}

#[test]
fn a_body_matches_the_nearest_size_on_its_key_and_the_smaller_of_two() {
    let women = chart::preset("women-4cm").unwrap();
    let m = chart::match_size(&women, &body(0.95, 0.80, 1.00), SizeKey::Bust).unwrap();
    assert_eq!(m.name, "XL");
    assert!(close(m.residual_m[0], 0.01, 1e-12), "chart 96 less body 95");
    assert!(
        close(m.residual_m[1], -0.02, 1e-12),
        "chart 78 less body 80"
    );
    assert!(close(m.residual_m[2], 0.02, 1e-12));
    assert!(close(m.worst_m(), 0.02, 1e-12));
    // Exactly between M (88) and L (92): the smaller.
    let between = chart::match_size(&women, &body(0.90, 0.70, 0.94), SizeKey::Bust).unwrap();
    assert_eq!(between.name, "M");
    // Trousers are sized by the hip: a 1.02 hip is L on this chart whatever the bust says.
    let by_hip = chart::match_size(&women, &body(0.80, 0.70, 1.02), SizeKey::Hip).unwrap();
    assert_eq!(by_hip.name, "XL");
    assert_eq!(GarmentKind::Trousers.key(), SizeKey::Hip);
    assert_eq!(GarmentKind::Jacket.key(), SizeKey::Bust);
    // Beyond the run, the end size.
    let big = chart::match_size(&women, &body(1.40, 1.20, 1.40), SizeKey::Bust).unwrap();
    assert_eq!(big.name, "3XL");
}

#[test]
fn a_measured_garment_implies_the_body_it_was_drafted_for() {
    let fallback = body(0.88, 0.70, 0.94);
    let implied = chart::implied_body(
        [Some(0.95), None, Some(1.00)],
        GarmentKind::Bodice,
        &fallback,
    );
    assert!(
        close(implied.bust_m, 0.88, 1e-12),
        "95 less a bodice's 7 cm"
    );
    assert!(close(implied.hip_m, 0.95, 1e-12), "100 less 5 cm");
    assert!(
        close(implied.waist_m, 0.70, 1e-12),
        "not measured: the fallback"
    );
    assert!(close(implied.height_m, 1.7, 1e-12));
    let loose = chart::implied_body([Some(0.95), None, None], GarmentKind::Shirt, &fallback);
    assert!(
        loose.bust_m < implied.bust_m,
        "a shirt carries more ease, so reads smaller"
    );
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
fn an_ungraded_garment_is_measured_and_sized_then_graded_from_the_chart() {
    let t = tshirt(&TshirtMeasurements::default(), 0).unwrap();
    assert!(t.grading.is_none());
    let placements = authoring::board_placements(&t);
    let v = body_line(&t);
    let rows = ease::base_girths(&t, &placements, None, &[(Level::Bust, v)]).unwrap();
    let bust = rows[0].garment_m;
    assert_eq!(rows[0].pieces.len(), 2, "both pieces, no group needed");
    assert!(rows[0].missed.is_empty());
    assert!(rows[0].body_m.is_none());
    let women = chart::preset("women-4cm").unwrap();
    let medium = women.size("M").unwrap().body;
    let implied = chart::implied_body([Some(bust), None, None], GarmentKind::Shirt, &medium);
    assert!(close(implied.bust_m, bust - 0.12, 1e-12));
    let m = chart::match_size(&women, &implied, SizeKey::Bust).unwrap();
    // A grading from the chart with the matched size as the base: every size has its body.
    let g = Grading::from_chart("Sizes", &women, m.index).unwrap();
    let group = &g.groups[0];
    assert_eq!(group.sizes.len(), women.sizes.len());
    assert_eq!(group.base_name(), m.name);
    assert_eq!(group.bodies.len(), women.sizes.len());
    assert!(close(
        group.bodies[&group.base].bust_m,
        women.sizes[m.index].body.bust_m,
        1e-12
    ));
    for (s, c) in group.sizes.iter().zip(&women.sizes) {
        assert_eq!(s.name, c.name);
        assert_eq!(group.bodies[&s.id], c.body);
    }
    assert!(Grading::from_chart("Sizes", &women, 99).is_err());
}

#[test]
fn a_groups_bodies_come_from_a_chart_by_size_name() {
    let mut g = Grading::new("Women", &["S", "m", "Large", "XL"], 1).unwrap();
    let women = chart::preset("women-4cm").unwrap();
    let group = g.groups[0].id.clone();
    let unmatched = g.bodies_from_chart(&group, &women).unwrap();
    assert_eq!(unmatched, vec!["Large".to_string()]);
    let grp = &g.groups[0];
    assert_eq!(grp.bodies.len(), 3);
    let id = |name: &str| {
        grp.sizes
            .iter()
            .find(|s| s.name == name)
            .unwrap()
            .id
            .clone()
    };
    assert!(close(grp.bodies[&id("S")].bust_m, 0.84, 1e-12));
    assert!(
        close(grp.bodies[&id("m")].bust_m, 0.88, 1e-12),
        "names match in any case"
    );
    assert!(close(grp.bodies[&id("XL")].bust_m, 0.96, 1e-12));
    assert!(!grp.bodies.contains_key(&id("Large")));
    g.validate().unwrap();
}
