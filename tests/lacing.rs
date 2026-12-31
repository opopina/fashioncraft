//! Lacing: a cord through eyelets of the cloth, each stretch of it a tension-only spring
//! with the rest length it was tied with, compiled as one `lace:` seam. The stitch law is
//! checked against central finite differences (energy, gradient, Hessian, symmetry and
//! positive semidefiniteness, nothing while slack); two weightless squares laced across a gap
//! close to the cord's length and no further, a lace tied where the cloth hangs moves nothing,
//! an untied lace holds nothing, and the document round-trips. Everything here runs on the CPU.
use fashioncraft::{
    authoring::{self, Command},
    avatar::SurfaceMesh,
    garment::{
        CompiledGarment, GarmentTemplate,
        lacing::{self, EdgeLacing, LACE_PREFIX, LacePattern, Lacing},
        seam::{BoundaryRef, Side},
        template::TackPoint,
    },
    model::State,
    vbd::{VbdSettings, VbdSolver},
};
use glam::{DVec2, DVec3};
use std::sync::Arc;

/// Two upright 10 cm squares, the second `dx` to the right of the first.
fn pair(dx: f64) -> GarmentTemplate {
    let mut t = GarmentTemplate::two_panel_demo();
    t.seams.clear();
    for (k, p) in t.panels.iter_mut().enumerate() {
        p.pins.clear();
        p.placement.rotation_degrees = DVec3::ZERO;
        p.pattern = fashioncraft::model::Pattern {
            width: 0.1,
            height: 0.1,
            nx: 5,
            ny: 5,
        };
        p.placement.translation = DVec3::new(dx * k as f64, 1., 0.);
    }
    t
}

fn at(panel: &str, x: f64, y: f64) -> TackPoint {
    TackPoint {
        panel: panel.into(),
        uv: DVec2::new(x, y),
    }
}

fn world(g: &CompiledGarment, s: &State, p: &TackPoint) -> DVec3 {
    g.material_point(&p.panel, p.uv)
        .unwrap()
        .iter()
        .map(|(v, w)| s.x[*v] * *w)
        .sum()
}

fn settle(t: &GarmentTemplate, seconds: f64) -> (Arc<CompiledGarment>, State) {
    let g = Arc::new(t.clone().compile().unwrap());
    let far = SurfaceMesh {
        vertices: vec![
            DVec3::new(50., 0.5, 50.),
            DVec3::new(50.1, 0.5, 50.),
            DVec3::new(50., 0.6, 50.),
        ],
        triangles: vec![[0, 1, 2]],
    };
    let mut s = g.initial_state.clone();
    let mut solver = VbdSolver::new(g.clone(), Some(&far), &s).unwrap();
    let settings = VbdSettings {
        dt: 1. / 240.,
        iterations: 32,
        damping: 3.,
        gravity: DVec3::ZERO,
        ..Default::default()
    };
    for _ in 0..(seconds * 240.) as usize {
        solver.step(&mut s, &settings, None).unwrap();
    }
    (g, s)
}

/// A zigzag lace between the facing edges of the two squares: three eyelets a side, inside
/// the cloth (so each end spreads over a triangle's three vertices), the cord lengths given.
fn zigzag(t: &GarmentTemplate, rest_m: Vec<f64>) -> Lacing {
    let (a, b) = (t.panels[0].id.as_str(), t.panels[1].id.as_str());
    let mut lace = Lacing::new(
        "back",
        vec![
            at(a, 0.093, 0.017),
            at(b, 0.007, 0.033),
            at(a, 0.093, 0.051),
            at(b, 0.007, 0.067),
            at(a, 0.093, 0.083),
        ],
    );
    lace.rest_m = rest_m;
    lace
}

#[test]
fn a_lace_stitch_matches_finite_differences_and_holds_nothing_while_slack() {
    let t = pair(0.15);
    let mut laced = t.clone();
    laced.lacings = vec![zigzag(&t, vec![0.02, 0.0, 0.3, 0.045])];
    let g = laced.compile().unwrap();
    let seam = g
        .seams
        .iter()
        .find(|s| s.id == format!("{LACE_PREFIX}back"))
        .expect("the lace is a seam");
    assert!(seam.is_lace());
    assert_eq!(seam.samples.len(), 4);
    assert!(seam.samples.iter().all(|s| s.point.terms.len() >= 4));
    // Scatter the cloth a little so every stretch is at an angle.
    let mut x = g.initial_state.x.clone();
    for (v, p) in x.iter_mut().enumerate() {
        *p += 0.004
            * DVec3::new(
                (1.7 * v as f64).sin(),
                (2.3 * v as f64).cos(),
                (3.1 * v as f64 + 0.4).sin(),
            );
    }
    let n = 3 * x.len();
    let energy = |x: &[DVec3]| seam.energy(x);
    let assembled = |x: &[DVec3]| {
        let mut gradient = vec![0.; n];
        let mut hessian = vec![0.; n * n];
        for e in seam.elements(x) {
            let m = e.dofs.len();
            for (i, &di) in e.dofs.iter().enumerate() {
                gradient[di] += e.gradient[i];
                for (j, &dj) in e.dofs.iter().enumerate() {
                    hessian[di * n + dj] += e.hessian[i * m + j];
                }
            }
        }
        (gradient, hessian)
    };
    let (gradient, hessian) = assembled(&x);
    // The third stretch's cord (30 cm) is longer than the gap it spans: no pull from it.
    let slack = seam.elements(&x)[2].clone();
    assert_eq!(slack.energy, 0.);
    assert!(slack.gradient.iter().all(|g| *g == 0.));
    assert!(slack.hessian.iter().all(|h| *h == 0.));
    let tensions = seam.tensions(&x);
    assert_eq!(tensions[2], 0.);
    assert!(tensions[0] > 0. && tensions[1] > 0. && tensions[3] > 0.);
    let e0 = energy(&x);
    assert!(e0 > 0.);
    let h = 1e-6;
    let dofs: Vec<usize> = (0..n)
        .filter(|d| gradient[*d] != 0. || hessian[d * n + d] != 0.)
        .collect();
    assert!(dofs.len() >= 12, "{}", dofs.len());
    let scale = gradient.iter().map(|g| g.abs()).fold(0., f64::max);
    for &d in &dofs {
        let mut plus = x.clone();
        let mut minus = x.clone();
        plus[d / 3][d % 3] += h;
        minus[d / 3][d % 3] -= h;
        let fd = (energy(&plus) - energy(&minus)) / (2. * h);
        assert!(
            (fd - gradient[d]).abs() <= 1e-6 * scale.max(1e-3),
            "dof {d}: finite-difference gradient {fd} vs assembled {}",
            gradient[d]
        );
        let (gp, _) = assembled(&plus);
        let (gm, _) = assembled(&minus);
        for &c in &dofs {
            let fd = (gp[c] - gm[c]) / (2. * h);
            let got = hessian[c * n + d];
            assert!(
                (fd - got).abs()
                    <= 1e-5 * (hessian[d * n + d].abs() + hessian[c * n + c].abs()).max(1.),
                "dofs ({c}, {d}): finite-difference Hessian {fd} vs assembled {got}"
            );
            assert!(
                (hessian[c * n + d] - hessian[d * n + c]).abs() <= 1e-12 * got.abs().max(1.),
                "symmetric"
            );
        }
    }
    // Positive semidefinite on a few directions, as a convex penalty must be.
    for k in 0..8 {
        let dir: Vec<f64> = (0..n).map(|d| ((d * 7 + k * 13) as f64).sin()).collect();
        let mut q = 0.;
        for &a in &dofs {
            for &b in &dofs {
                q += dir[a] * hessian[a * n + b] * dir[b];
            }
        }
        assert!(q >= -1e-9, "direction {k}: xᵀHx = {q}");
    }
}

#[test]
fn a_lace_draws_two_squares_to_its_cord_length_and_no_further() {
    let t = pair(0.15);
    let mut laced = t.clone();
    // Every stretch allowed 3 cm of cord: the squares close to about that, not to touching.
    laced.lacings = vec![zigzag(&t, vec![0.03; 4])];
    let g = Arc::new(laced.clone().compile().unwrap());
    let lace = &laced.lacings[0];
    let before = lacing::current_lengths(lace, &g, &g.initial_state.x).unwrap();
    assert!(before.iter().all(|l| *l > 0.05), "{before:?}");
    let (g, s) = settle(&laced, 2.);
    let after = lacing::current_lengths(lace, &g, &s.x).unwrap();
    for l in &after {
        assert!(*l < 0.036, "drawn to the cord: {after:?}");
        assert!(*l > 0.024, "and no further than the cord: {after:?}");
    }
    let pulls = lacing::tensions(lace, &g, &s.x).unwrap();
    assert!(
        pulls.iter().all(|p| *p < 10.),
        "nearly slack at rest: {pulls:?}"
    );
    // Pulled tight (no cord to spare), the eyelets are drawn together as by tacks.
    let mut tight = laced.clone();
    tight.lacings[0].rest_m.clear();
    let (g, s) = settle(&tight, 2.);
    let after = lacing::current_lengths(&tight.lacings[0], &g, &s.x).unwrap();
    assert!(after.iter().all(|l| *l < 0.01), "{after:?}");
    // Untied, the cord holds nothing: no seam is compiled and the squares stay apart.
    let mut untied = laced.clone();
    untied.lacings[0].tied = false;
    let g = untied.clone().compile().unwrap();
    assert!(!g.seams.iter().any(|s| s.is_lace()));
    let (g, s) = settle(&untied, 0.5);
    let after = lacing::current_lengths(&untied.lacings[0], &g, &s.x).unwrap();
    assert!(after.iter().all(|l| *l > 0.05), "{after:?}");
}

#[test]
fn a_lace_tied_where_the_cloth_hangs_moves_nothing() {
    let t = pair(0.15);
    let g = t.clone().compile().unwrap();
    let mut lace = zigzag(&t, vec![]);
    lace.rest_m = lacing::current_lengths(&lace, &g, &g.initial_state.x).unwrap();
    let mut laced = t.clone();
    laced.lacings = vec![lace.clone()];
    let (g, s) = settle(&laced, 0.5);
    let moved =
        s.x.iter()
            .zip(&g.initial_state.x)
            .map(|(a, b)| a.distance(*b))
            .fold(0., f64::max);
    assert!(moved < 1e-4, "tied as it hangs, nothing moves: {moved}");
    let pulls = lacing::tensions(&lace, &g, &s.x).unwrap();
    assert!(pulls.iter().all(|p| *p < 1e-6), "{pulls:?}");
    // Tightened by 2 cm, it pulls.
    let mut tighter = laced.clone();
    tighter.lacings[0].tighten(0.02);
    let (g, s) = settle(&tighter, 1.);
    let after = lacing::current_lengths(&tighter.lacings[0], &g, &s.x).unwrap();
    for (l, before) in after.iter().zip(&lace.rest_m) {
        assert!(*l < before - 0.012, "tighter by 2 cm: {l} was {before}");
    }
}

#[test]
fn lacings_are_authored_validated_and_round_trip() {
    let t = pair(0.15);
    let (a, b) = (t.panels[0].id.clone(), t.panels[1].id.clone());
    let bad = Lacing::new("l", vec![at(&a, 0.05, 0.05)]);
    assert!(authoring::apply(&t, Command::AddLacing { lacing: bad }).is_err());
    let nowhere = Lacing::new("l", vec![at(&a, 0.05, 0.05), at("nowhere", 0., 0.)]);
    assert!(authoring::apply(&t, Command::AddLacing { lacing: nowhere }).is_err());
    let ok = zigzag(&t, vec![0.01; 4]);
    let one = authoring::apply(&t, Command::AddLacing { lacing: ok.clone() })
        .unwrap()
        .template;
    assert!(
        authoring::apply(&one, Command::AddLacing { lacing: ok.clone() }).is_err(),
        "same id"
    );
    let json = serde_json::to_string(&one).unwrap();
    assert!(json.contains("\"lacings\""));
    let back: GarmentTemplate = serde_json::from_str(&json).unwrap();
    assert_eq!(back.lacings, one.lacings);
    assert!(!serde_json::to_string(&t).unwrap().contains("lacings"));
    // Set: the cord let out and the lace untied; remove.
    let mut looser = ok.clone();
    looser.tighten(-0.02);
    looser.tied = false;
    let set = authoring::apply(
        &one,
        Command::SetLacing {
            lacing: looser.clone(),
        },
    )
    .unwrap()
    .template;
    assert_eq!(set.lacings[0].rest_m, vec![0.03; 4]);
    assert!(!set.lacings[0].tied);
    assert!(
        authoring::apply(
            &one,
            Command::SetLacing {
                lacing: Lacing::new("other", ok.eyelets.clone())
            }
        )
        .is_err(),
        "no such lace"
    );
    let none = authoring::apply(
        &one,
        Command::RemoveLacings {
            ids: vec!["back".into()],
        },
    )
    .unwrap()
    .template;
    assert!(none.lacings.is_empty());
    // The edge helper as a command: a criss-cross between the facing edges, two strands.
    let edges = EdgeLacing {
        pitch_m: 0.03,
        margin_m: 0.02,
        inset_m: 0.007,
        pattern: LacePattern::CrissCross,
        ..EdgeLacing::new(
            "back",
            BoundaryRef {
                reversed: false,
                panel: a.clone(),
                side: Side::Right,
                edge: None,
                range: [0., 1.],
            },
            BoundaryRef {
                reversed: true,
                panel: b.clone(),
                side: Side::Left,
                edge: None,
                range: [0., 1.],
            },
        )
    };
    let laced = authoring::apply(&t, Command::LaceEdges { edges }).unwrap();
    assert!(laced.reset_simulation);
    assert_eq!(laced.template.lacings.len(), 2);
    let ids: Vec<&str> = laced
        .template
        .lacings
        .iter()
        .map(|l| l.id.as_str())
        .collect();
    assert_eq!(ids, ["back-1", "back-2"]);
    assert_eq!(
        laced.garment.seams.iter().filter(|s| s.is_lace()).count(),
        2
    );
    // Laced, the squares' facing edges close to touching (the bar's cord is the two insets).
    let (g, s) = settle(&laced.template, 2.);
    let bar = &laced.template.lacings[1];
    let gap = world(&g, &s, &bar.eyelets[0]).distance(world(&g, &s, &bar.eyelets[1]));
    assert!(
        gap < 0.02,
        "the first pair of eyelets meets across the edges: {gap}"
    );
}
