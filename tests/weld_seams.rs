//! Welded seams (#108): once a seam has stayed shut, the vertex pairs it joins are merged into
//! one solver degree of freedom, one position with the group's mass; the mesh, rest geometry
//! and export are untouched. Only pairs whose two points are mesh vertices weld: a seam
//! between alike subdivisions welds at every partition point, an eased one never does.
use fashioncraft::{
    avatar::SurfaceMesh,
    garment::{
        CompiledGarment, GarmentTemplate,
        presets::{self, GarmentKind},
        seam::{BoundaryRef, DEFAULT_SEAM_STIFFNESS, SeamSpec, Side},
        template::Corner,
    },
    model::State,
    vbd::{
        VbdSettings, VbdSolver,
        weld::{WELD_GAP_M, WELD_STEPS},
    },
};
use glam::DVec3;
use std::sync::Arc;

/// Two 10 × 10 cm squares subdivided alike, `gap` metres apart, sewn along their facing edges.
fn matched_pair(gap: f64, pins: Vec<Corner>) -> GarmentTemplate {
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
        p.placement.translation = DVec3::new((0.1 + gap) * k as f64, 1., 0.);
    }
    t.panels[0].pins = pins;
    t.seams.push(SeamSpec {
        id: "join".into(),
        a: BoundaryRef {
            reversed: false,
            panel: t.panels[0].id.clone(),
            side: Side::Right,
            edge: None,
            range: [0., 1.],
        },
        b: BoundaryRef {
            reversed: false,
            panel: t.panels[1].id.clone(),
            side: Side::Left,
            edge: None,
            range: [0., 1.],
        },
        a_tail: vec![],
        b_tail: vec![],
        reverse_b: true,
        notches: vec![],
        stiffness: DEFAULT_SEAM_STIFFNESS,
        allow_ease: false,
    });
    t
}

fn settings() -> VbdSettings {
    VbdSettings {
        dt: 1. / 120.,
        gravity: DVec3::ZERO,
        damping: 3.,
        ..Default::default()
    }
}

/// The seam's pairs whose two points are mesh vertices.
fn vertex_pairs(g: &CompiledGarment) -> Vec<[usize; 2]> {
    let vertex = |side: &[(usize, f64); 2]| {
        side.iter()
            .find(|(_, w)| (*w - 1.).abs() < 1e-9)
            .map(|(v, _)| *v)
    };
    let mut pairs: Vec<[usize; 2]> = g.seams[0]
        .weld_pairs()
        .iter()
        .filter_map(|[a, b]| Some([vertex(a)?, vertex(b)?]))
        .collect();
    pairs.sort_unstable();
    pairs.dedup();
    pairs
}

/// Steps until the seam is welded (or `seconds` pass), returning the solver, the state and
/// the step the weld happened at.
fn step_until_welded(g: &Arc<CompiledGarment>, seconds: f64) -> (VbdSolver, State, Option<usize>) {
    let mut s = g.initial_state.clone();
    let mut solver = VbdSolver::new(g.clone(), None, &s).unwrap();
    solver.set_welding(true).unwrap();
    let settings = settings();
    let mut welded_at = None;
    let mut step = 0;
    while s.time < seconds {
        let m = solver.step(&mut s, &settings, None).unwrap();
        if m.welded_seams > 0 && welded_at.is_none() {
            welded_at = Some(step);
        }
        step += 1;
        if welded_at.is_some_and(|w| step > w + 5) {
            break;
        }
    }
    (solver, s, welded_at)
}

#[test]
fn a_matched_seam_welds_once_shut_and_its_pairs_move_as_one() {
    let g = Arc::new(matched_pair(0.03, vec![]).compile().unwrap());
    let pairs = vertex_pairs(&g);
    assert_eq!(
        pairs.len(),
        6,
        "six vertices along each 5-way subdivided edge"
    );
    let (mut solver, mut s, welded_at) = step_until_welded(&g, 3.);
    let welded_at = welded_at.expect("the seam welds once shut");
    // It was shut for WELD_STEPS steps first (the step index counts from 0; the two squares,
    // 3 cm apart and unloaded, shut within the first step).
    assert!(welded_at + 1 >= WELD_STEPS, "welded at step {welded_at}");
    for [a, b] in &pairs {
        assert_eq!(
            s.x[*a].to_array().map(f64::to_bits),
            s.x[*b].to_array().map(f64::to_bits),
            "welded pair {a}-{b} shares one position"
        );
    }
    // The solver goes on, the pairs stay one, and the seam's gap is nothing.
    let settings = settings();
    for _ in 0..30 {
        let m = solver.step(&mut s, &settings, None).unwrap();
        assert_eq!(m.welded_seams, 1);
        assert_eq!(m.welded_vertices, 6);
        assert!(m.max_seam_gap_m <= 1e-12, "{}", m.max_seam_gap_m);
    }
    for [a, b] in &pairs {
        assert_eq!(
            s.x[*a].to_array().map(f64::to_bits),
            s.x[*b].to_array().map(f64::to_bits)
        );
    }
    // A push on the left piece carries the right one along through the weld.
    let centroid = |s: &State, k: usize| -> DVec3 {
        g.panels[k].vertices.clone().map(|v| s.x[v]).sum::<DVec3>()
            / g.panels[k].vertices.len() as f64
    };
    let (left_before, right_before) = (centroid(&s, 0), centroid(&s, 1));
    for v in g.panels[0].vertices.clone() {
        s.v[v] += DVec3::new(0., 0., 0.5);
    }
    for _ in 0..30 {
        solver.step(&mut s, &settings, None).unwrap();
    }
    let (left_moved, right_moved) = (
        centroid(&s, 0).z - left_before.z,
        centroid(&s, 1).z - right_before.z,
    );
    // Measured 1.35 cm of 7.4 cm on 29 December 2026: the right piece is dragged by its edge
    // alone over a quarter second, damped.
    assert!(
        right_moved > 0.005 && right_moved > 0.1 * left_moved,
        "the right piece followed: {right_moved:.4} m of the left's {left_moved:.4} m"
    );
    for [a, b] in &pairs {
        assert_eq!(
            s.x[*a].to_array().map(f64::to_bits),
            s.x[*b].to_array().map(f64::to_bits)
        );
    }
}

#[test]
fn an_eased_seam_welds_only_where_both_sides_have_a_vertex() {
    // The two-panel demo: 3 × 4 against 4 × 7 along the seam, so only its two ends are
    // vertices on both sides; the rest stays a stitched spring.
    let mut t = GarmentTemplate::two_panel_demo();
    t.panels[1].placement.translation = DVec3::new(0.02, 1., 0.);
    t.panels[1].placement.rotation_degrees = DVec3::ZERO;
    let g = Arc::new(t.compile().unwrap());
    let pairs = vertex_pairs(&g);
    assert!(
        !pairs.is_empty() && pairs.len() <= 2,
        "only an end or two of the seam: {pairs:?}"
    );
    // The demo pins the left panel's top corners: a pinned end cannot weld.
    let free: Vec<[usize; 2]> = pairs
        .iter()
        .copied()
        .filter(|[a, b]| g.mesh.pins[*a].is_none() && g.mesh.pins[*b].is_none())
        .collect();
    assert!(!free.is_empty(), "{pairs:?}");
    let (mut solver, mut s, welded_at) = step_until_welded(&g, 3.);
    assert!(welded_at.is_some(), "the ends weld once the seam is shut");
    let m = solver.step(&mut s, &settings(), None).unwrap();
    assert_eq!(m.welded_vertices, free.len());
    for [a, b] in &free {
        assert_eq!(
            s.x[*a].to_array().map(f64::to_bits),
            s.x[*b].to_array().map(f64::to_bits)
        );
    }
    // Between the ends the seam is still sewn by its stitches: shut, not merged.
    assert!(g.max_seam_gap(&s.x) < WELD_GAP_M * 10.);
}

#[test]
fn a_seam_whose_stiffness_changes_is_unwelded_and_welds_again() {
    let g = Arc::new(matched_pair(0.03, vec![]).compile().unwrap());
    let (mut solver, mut s, welded_at) = step_until_welded(&g, 3.);
    assert!(welded_at.is_some());
    let mut stiffer = (*g).clone();
    for seam in &mut stiffer.seams {
        seam.stiffness *= 2.;
    }
    solver.set_garment(Arc::new(stiffer)).unwrap();
    let settings = settings();
    let m = solver.step(&mut s, &settings, None).unwrap();
    // Unwelded by the change, shut all the while, so welded again after WELD_STEPS steps.
    let mut welded = m.welded_seams;
    let mut steps = 1;
    while welded == 0 && steps <= WELD_STEPS + 2 {
        welded = solver.step(&mut s, &settings, None).unwrap().welded_seams;
        steps += 1;
    }
    assert_eq!(welded, 1, "welded again after {steps} steps");
    assert!(steps >= WELD_STEPS, "not before it has stayed shut");
}

#[test]
fn welding_is_off_unless_asked_and_turning_it_off_unwelds() {
    let g = Arc::new(matched_pair(0.03, vec![]).compile().unwrap());
    let mut s = g.initial_state.clone();
    let mut solver = VbdSolver::new(g.clone(), None, &s).unwrap();
    let settings = settings();
    for _ in 0..120 {
        let m = solver.step(&mut s, &settings, None).unwrap();
        assert_eq!(m.welded_seams, 0, "every seam a spring unless asked");
    }
    assert!(g.max_seam_gap(&s.x) < WELD_GAP_M, "shut, but not welded");
    solver.set_welding(true).unwrap();
    let mut welded = 0;
    for _ in 0..WELD_STEPS + 1 {
        welded = solver.step(&mut s, &settings, None).unwrap().welded_seams;
    }
    assert_eq!(welded, 1);
    solver.set_welding(false).unwrap();
    let m = solver.step(&mut s, &settings, None).unwrap();
    assert_eq!((m.welded_seams, m.welded_vertices), (0, 0));
}

#[test]
fn pinned_vertices_are_never_welded() {
    let g = Arc::new(
        matched_pair(0.03, vec![Corner::TopRight, Corner::BottomRight])
            .compile()
            .unwrap(),
    );
    let (mut solver, mut s, welded_at) = step_until_welded(&g, 3.);
    assert!(welded_at.is_some());
    let m = solver.step(&mut s, &settings(), None).unwrap();
    // Six pairs along the edge, two of them at pinned corners: four weld.
    assert_eq!(m.welded_vertices, 4);
    for (v, pin) in g.mesh.pins.iter().enumerate() {
        if let Some(p) = pin {
            assert_eq!(s.x[v], *p, "a pinned vertex stays at its pin");
        }
    }
}

/// A T-shirt draped on the mannequin for three seconds, welding off and on: seams open at the
/// end, how much the cloth still moves at the end of each second (the chatter two sewn vertices
/// make pulling each other between their local solves is part of it) and the seams welded.
/// Printed for the record; the welds must leave no seam wider open than the springs did.
#[test]
fn welding_measured_on_a_tshirt_drape() {
    let path =
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/makehuman/mannequin.obj");
    let body = SurfaceMesh::load_obj(&path).unwrap();
    let g = Arc::new(presets::basic(GarmentKind::Tshirt, 0).compile().unwrap());
    let settings = VbdSettings {
        dt: 1. / 60.,
        ..Default::default()
    };
    let steps = 180;
    let drape = |welding: bool| -> (usize, f64, Vec<f64>) {
        let mut s = g.initial_state.clone();
        let mut solver = VbdSolver::new(g.clone(), Some(&body), &s).unwrap();
        solver.set_welding(welding).unwrap();
        let (mut welded, mut per_second) = (0, Vec::new());
        for step in 0..steps {
            let m = solver.step(&mut s, &settings, None).unwrap();
            welded = m.welded_seams;
            if (step + 1) % 60 == 0 {
                let rms =
                    (s.v.iter().map(|v| v.length_squared()).sum::<f64>() / s.v.len() as f64).sqrt();
                per_second.push(rms);
            }
        }
        (welded, g.max_seam_gap(&s.x), per_second)
    };
    let (w0, gap0, rms0) = drape(false);
    let (w1, gap1, rms1) = drape(true);
    let mm_s =
        |v: &Vec<f64>| -> Vec<String> { v.iter().map(|r| format!("{:.1}", r * 1000.)).collect() };
    eprintln!(
        "T-shirt on the mannequin, {steps} steps at {} Hz: springs: widest seam {:.2} mm, rms \
         speed at each second {:?} mm/s; welded ({w1} of {} seams): widest seam {:.2} mm, rms \
         speed {:?} mm/s",
        1. / settings.dt,
        gap0 * 1000.,
        mm_s(&rms0),
        g.seams.len(),
        gap1 * 1000.,
        mm_s(&rms1)
    );
    assert_eq!(w0, 0);
    assert!(w1 > 0, "the T-shirt's matched seams weld");
    assert!(gap1.is_finite() && rms1.iter().all(|r| r.is_finite()));
    assert!(
        gap1 <= gap0 + 0.002,
        "welding must not leave seams wider open: {gap1:.4} vs {gap0:.4} m"
    );
}
