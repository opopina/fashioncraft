//! The "Fit to French curve" authoring edit snaps a curved boundary edge to the closest Wichmann
//! template section, keeping the edge's endpoints.
use fashioncraft::{
    authoring::{self, Command},
    garment::{
        GarmentTemplate,
        meshing::MeshingSettings,
        presets::{self, GarmentKind},
    },
};
use glam::DVec2;

/// Draft a quad whose edges are curved (Catmull–Rom pen tangents), returning the template plus the
/// first panel id and its first edge name.
fn draft(points: &[DVec2], curved: bool) -> (GarmentTemplate, String, String) {
    let n = points.len();
    let tangents: Vec<DVec2> = (0..n)
        .map(|i| {
            if curved {
                (points[(i + 1) % n] - points[(i + n - 1) % n]) / 6.
            } else {
                DVec2::ZERO
            }
        })
        .collect();
    let t = authoring::apply(
        &presets::basic(GarmentKind::Tshirt, 0),
        Command::Polygon {
            points: points.to_vec(),
            tangents,
            meshing: MeshingSettings {
                target_edge_m: 0.03,
                ..Default::default()
            },
            fabric: "woven-reference".into(),
            replace: true,
        },
    )
    .unwrap()
    .template;
    let panel = t.panels[0].id.clone();
    let edge = t.panels[0].polygon.as_ref().unwrap().edges[0].clone();
    (t, panel, edge)
}

#[test]
fn fit_french_curve_snaps_a_curved_edge_keeping_endpoints() {
    let pts = [
        DVec2::new(0.00, 0.00),
        DVec2::new(0.30, 0.02),
        DVec2::new(0.33, 0.40),
        DVec2::new(0.02, 0.42),
    ];
    let (t, panel, edge) = draft(&pts, true);
    let poly = t.panels[0].polygon.as_ref().unwrap();
    let ei = poly.edges.iter().position(|e| e == &edge).unwrap();
    let n = poly.points.len();
    let (a, b) = (poly.points[ei], poly.points[(ei + 1) % n]);
    let before = *poly.curves.get(&edge).expect("edge starts curved");

    let out = authoring::apply(
        &t,
        Command::FitFrenchCurve {
            panel,
            edge: edge.clone(),
        },
    )
    .expect("fit applies");
    let poly2 = out.template.panels[0].polygon.as_ref().unwrap();
    let ei2 = poly2.edges.iter().position(|e| e == &edge).unwrap();
    let n2 = poly2.points.len();

    // The edge keeps its chord — endpoints don't move relative to each other — though `normalize`
    // may recenter the whole panel. No points are added or removed.
    let (a2, b2) = (poly2.points[ei2], poly2.points[(ei2 + 1) % n2]);
    assert!((b2 - a2).distance(b - a) < 1e-9, "edge chord changed");
    assert_eq!(poly2.points.len(), n, "points added or removed");
    // The curve was reshaped toward a template: its controls, relative to the edge's endpoints,
    // changed from the drafted Catmull–Rom shape. Everything stays finite.
    let after = *poly2.curves.get(&edge).expect("edge still curved");
    let moved = (after[0] - a2).distance(before[0] - a) + (after[1] - b2).distance(before[1] - b);
    assert!(
        moved > 1e-6,
        "fit should snap the curve to a template section"
    );
    assert!(after.iter().all(|p| p.is_finite()));
}

#[test]
fn fit_french_curve_rejects_a_straight_edge() {
    let pts = [
        DVec2::new(0.0, 0.0),
        DVec2::new(0.3, 0.0),
        DVec2::new(0.3, 0.3),
        DVec2::new(0.0, 0.3),
    ];
    let (t, panel, edge) = draft(&pts, false);
    // A straight edge has no curve shape to match.
    assert!(authoring::apply(&t, Command::FitFrenchCurve { panel, edge }).is_err());
}
