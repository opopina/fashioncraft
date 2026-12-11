//! CPU integration tests for two-phase topological seam welding (`VbdSettings::weld_seams`).
use fashioncraft::{
    authoring::{self, Command},
    avatar::SurfaceMesh,
    fitting::FittingProject,
    garment::{
        CompiledGarment, GarmentTemplate,
        meshing::MeshingSettings,
        presets::{self, GarmentKind},
        seam::{BoundaryRef, SeamSpec, Side},
        shapes::Primitive,
        template::{Placement, SeamFold, SeamZipper},
    },
    model::Pattern,
    vbd::{
        FinalDiagnosticsBackend, VbdSettings, VbdSolver, build_welded_render_projector,
        closed_eligible_seam_mask,
        seam_weld::{WELD_CLOSE_GAP_M, seam_close_gap_m},
    },
};
use glam::{DMat3, DQuat, DVec2, DVec3};
use std::{collections::BTreeSet, path::PathBuf, sync::Arc};

fn mannequin() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/makehuman/mannequin.obj")
}

fn far_floor() -> SurfaceMesh {
    SurfaceMesh {
        vertices: vec![
            DVec3::new(50.0, -50.0, 50.0),
            DVec3::new(51.0, -50.0, 50.0),
            DVec3::new(50.0, -50.0, 51.0),
        ],
        triangles: vec![[0, 1, 2]],
    }
}

fn two_panel_pair(
    left_nx: usize,
    left_ny: usize,
    right_nx: usize,
    right_ny: usize,
    right_height: f64,
    initial_gap: f64,
) -> GarmentTemplate {
    let mut t = GarmentTemplate::two_panel_demo();
    t.seams.clear();
    t.panels[0].pins.clear();
    t.panels[0].pattern = Pattern {
        width: 0.10,
        height: 0.10,
        nx: left_nx,
        ny: left_ny,
    };
    t.panels[0].placement = Placement {
        translation: DVec3::new(-0.10 - 0.5 * initial_gap, 1.0, 0.0),
        rotation_degrees: DVec3::ZERO,
    };
    t.panels[1].pins.clear();
    t.panels[1].pattern = Pattern {
        width: 0.10,
        height: right_height,
        nx: right_nx,
        ny: right_ny,
    };
    t.panels[1].placement = Placement {
        translation: DVec3::new(0.5 * initial_gap, 1.0, 0.0),
        rotation_degrees: DVec3::ZERO,
    };
    let r = |panel: &str, side, range: [f64; 2]| BoundaryRef {
        reversed: false,
        panel: panel.into(),
        side,
        edge: None,
        range,
    };
    t.seams.push(SeamSpec {
        id: "middle".into(),
        a: r(&t.panels[0].id, Side::Right, [0.0, 1.0]),
        b: r(&t.panels[1].id, Side::Left, [0.0, 1.0]),
        a_tail: vec![],
        b_tail: vec![],
        reverse_b: true,
        notches: vec![],
        stiffness: 50_000.0,
        allow_ease: (right_height - 0.10).abs() > 1e-6,
    });
    t
}

fn pin_outer_edges(g: &mut CompiledGarment, pull_right_x: f64) {
    let x = g.initial_state.x.clone();
    let left: Vec<_> = g.panels[0].vertices.clone().collect();
    let right: Vec<_> = g.panels[1].vertices.clone().collect();
    let lo = left.iter().map(|&v| x[v].x).fold(f64::INFINITY, f64::min);
    let hi = right
        .iter()
        .map(|&v| x[v].x)
        .fold(f64::NEG_INFINITY, f64::max);
    for v in left {
        if (x[v].x - lo).abs() < 1e-9 {
            g.mesh.pins[v] = Some(x[v]);
        }
    }
    for v in right {
        if (x[v].x - hi).abs() < 1e-9 {
            let p = x[v] + DVec3::new(pull_right_x, 0.0, 0.0);
            g.mesh.pins[v] = Some(p);
            g.initial_state.x[v] = p;
        }
    }
}

fn base_settings(weld_seams: bool) -> VbdSettings {
    VbdSettings {
        dt: 1.0 / 60.0,
        iterations: 16,
        gravity: DVec3::ZERO,
        damping: 1.0,
        weld_seams,
        ..Default::default()
    }
}

#[test]
fn welded_seam_eliminates_gap_under_lateral_tension() {
    let template = two_panel_pair(4, 4, 4, 4, 0.10, 0.004);
    let mut g_unwelded = template.clone().compile().unwrap();
    pin_outer_edges(&mut g_unwelded, 0.01);
    let g_welded = g_unwelded.clone();
    let g_unwelded = Arc::new(g_unwelded);
    let g_welded = Arc::new(g_welded);

    let floor = far_floor();
    let mut state_u = g_unwelded.initial_state.clone();
    let mut solver_u = VbdSolver::new(g_unwelded, Some(&floor), &state_u).unwrap();
    let settings_u = base_settings(false);
    let mut last_u = Default::default();
    for _ in 0..30 {
        last_u = solver_u.step(&mut state_u, &settings_u, None).unwrap();
    }
    assert_eq!(solver_u.welded_seam_count(), 0);
    assert!(
        last_u.max_seam_gap_m > 1e-4,
        "penalty spring should retain a Hooke equilibrium gap under lateral tension, got {}",
        last_u.max_seam_gap_m
    );

    let mut state_w = g_welded.initial_state.clone();
    let mut solver_w = VbdSolver::new(g_welded, Some(&floor), &state_w).unwrap();
    let settings_w = base_settings(true);
    let mut last_w = Default::default();
    for _ in 0..30 {
        last_w = solver_w.step(&mut state_w, &settings_w, None).unwrap();
    }
    assert_eq!(solver_w.welded_seam_count(), 1);
    assert_eq!(last_w.welded_seams, 1);
    assert_eq!(last_w.max_seam_gap_m, 0.0);
    assert!(solver_w.welded_render_mesh().is_some());
}

#[test]
fn weld_transition_conserves_mass_and_linear_momentum_with_nonmatching_splits() {
    let template = two_panel_pair(4, 3, 6, 7, 0.10, 1e-9);
    let garment = Arc::new(template.compile().unwrap());
    let floor = far_floor();

    let mut state = garment.initial_state.clone();
    state.v.fill(DVec3::new(0.05, -0.03, 0.07));

    let mass_before: f64 = garment.mesh.masses.iter().sum();
    let momentum_before: DVec3 = garment
        .mesh
        .masses
        .iter()
        .zip(&state.v)
        .map(|(m, v)| *v * *m)
        .sum();

    let mut solver = VbdSolver::new(garment, Some(&floor), &state).unwrap();
    let settings = VbdSettings {
        dt: 1.0 / 240.0,
        iterations: 100,
        gravity: DVec3::ZERO,
        damping: 0.0,
        max_substeps: 1,
        weld_seams: true,
        ..Default::default()
    };
    let metrics = solver.step(&mut state, &settings, None).unwrap();
    assert_eq!(metrics.welded_seams, 1);
    assert_eq!(metrics.max_seam_gap_m, 0.0);
    assert_eq!(metrics.truncated_vertices, 0);

    let (mass_after, momentum_after) = solver
        .welded_mass_and_momentum()
        .expect("welded mass and momentum must be present");
    assert!(
        (mass_after - mass_before).abs() <= 1e-10 * mass_before,
        "mass before={mass_before}, after={mass_after}"
    );
    assert!(
        (momentum_after - momentum_before).length() <= 1e-6 * momentum_before.length(),
        "momentum before={momentum_before:?}, after={momentum_after:?}"
    );
}

#[test]
fn welded_objective_audits_transition_and_keeps_rigid_objectivity() {
    let template = two_panel_pair(4, 3, 5, 6, 0.10, 0.002);
    let mut garment = template.compile().unwrap();
    pin_outer_edges(&mut garment, 0.006);
    let garment = Arc::new(garment);
    let floor = far_floor();

    let mut state = garment.initial_state.clone();
    let mut solver = VbdSolver::new(garment.clone(), Some(&floor), &state).unwrap();
    let settings = VbdSettings {
        dt: 1.0 / 60.0,
        iterations: 32,
        gravity: DVec3::ZERO,
        damping: 1.0,
        weld_seams: true,
        ..Default::default()
    };

    // Transition step: sample_final_diagnostics must succeed on the weld step itself.
    let prev = state.clone();
    let m0 = solver.step(&mut state, &settings, None).unwrap();
    assert_eq!(m0.welded_seams, 1);
    let diag0 = solver
        .sample_final_diagnostics(&prev, &state, &settings, None, FinalDiagnosticsBackend::Cpu)
        .unwrap();
    assert!(diag0.residual_rms_n.unwrap().is_finite());

    for _ in 0..20 {
        solver.step(&mut state, &settings, None).unwrap();
    }
    let prev_steady = state.clone();
    let m_base = solver.step(&mut state, &settings, None).unwrap();
    let diag_steady = solver
        .sample_final_diagnostics(
            &prev_steady,
            &state,
            &settings,
            None,
            FinalDiagnosticsBackend::Cpu,
        )
        .unwrap();
    assert!(diag_steady.residual_rms_n.unwrap().is_finite());

    // Rigid SO(3) rotation + translation objectivity check at matching step counts (22 steps).
    let rot = DQuat::from_axis_angle(DVec3::new(0.3, 0.8, -0.5).normalize(), 0.7);
    let rmat = DMat3::from_quat(rot);
    let shift = DVec3::new(-1.2, 0.4, 0.9);
    let rot_template = two_panel_pair(4, 3, 5, 6, 0.10, 0.002);
    let mut g_rot = rot_template.compile().unwrap();
    pin_outer_edges(&mut g_rot, 0.006);
    for x in &mut g_rot.initial_state.x {
        *x = rmat * *x + shift;
    }
    for p in &mut g_rot.mesh.pins {
        *p = p.map(|v| rmat * v + shift);
    }
    let g_rot = Arc::new(g_rot);
    let rot_floor = SurfaceMesh {
        vertices: floor.vertices.iter().map(|v| rmat * *v + shift).collect(),
        triangles: floor.triangles.clone(),
    };
    let mut state_r = g_rot.initial_state.clone();
    let mut solver_r = VbdSolver::new(g_rot, Some(&rot_floor), &state_r).unwrap();
    for _ in 0..21 {
        solver_r.step(&mut state_r, &settings, None).unwrap();
    }
    let prev_r = state_r.clone();
    let mr = solver_r.step(&mut state_r, &settings, None).unwrap();
    let diag_r = solver_r
        .sample_final_diagnostics(
            &prev_r,
            &state_r,
            &settings,
            None,
            FinalDiagnosticsBackend::Cpu,
        )
        .unwrap();
    assert_eq!(mr.welded_seams, 1);
    assert_eq!(mr.max_seam_gap_m, 0.0);
    // Note: `VbdSolver::local_step` uses a coordinate-axis Gershgorin SPD shift, so a
    // finite-iteration rotated trajectory differs slightly (~0.025%); exact SO(3) objective/force
    // invariance is verified in `vbd::seam_weld::tests`.
    assert!(
        (mr.extension_max_percent - m_base.extension_max_percent).abs() < 1e-2,
        "base ext={}, rot ext={}",
        m_base.extension_max_percent,
        mr.extension_max_percent
    );
    assert!(diag_r.residual_rms_n.unwrap().is_finite());
}

#[test]
fn unequal_length_eased_seam_welds_without_corrupting_2d_rest_geometry() {
    let template = two_panel_pair(4, 4, 5, 5, 0.12, 0.003);
    let garment = Arc::new(template.compile().unwrap());
    let uv_before = garment.mesh.uv.clone();
    let floor = far_floor();
    let mut state = garment.initial_state.clone();
    let mut solver = VbdSolver::new(garment.clone(), Some(&floor), &state).unwrap();
    let mut settings = base_settings(true);
    settings.iterations = 24;

    let mut metrics = Default::default();
    for _ in 0..25 {
        metrics = solver.step(&mut state, &settings, None).unwrap();
    }
    assert_eq!(metrics.welded_seams, 1);
    assert_eq!(metrics.max_seam_gap_m, 0.0);
    assert_eq!(garment.mesh.uv, uv_before);
    assert!(
        metrics.extension_max_percent > 0.1,
        "eased panels with different 2D rest lengths must retain physical strain, got {}",
        metrics.extension_max_percent
    );
    let render = solver.welded_render_mesh().unwrap();
    assert!(render.positions.iter().all(|p| p.is_finite()));
    assert!(!render.topology.triangles.is_empty());
}

#[test]
fn ineligible_seams_stay_on_springs_without_error() {
    // 1. Partial zipper seam + 2. unweldable exclusion + 3. shared internal-line seam (3-face hazard).
    let full = two_panel_pair(4, 4, 4, 4, 0.10, 0.002);
    let partial = authoring::apply(
        &full,
        Command::SetSeamZipper {
            seam: "middle".into(),
            zipper: Some(SeamZipper {
                closed: 0.5,
                width_m: 0.01,
            }),
        },
    )
    .unwrap()
    .template;
    let g_partial = Arc::new(partial.compile().unwrap());
    assert!(g_partial.seams[0].partial);
    let floor = far_floor();
    let mut s_partial = g_partial.initial_state.clone();
    let mut sol_partial = VbdSolver::new(g_partial, Some(&floor), &s_partial).unwrap();
    let settings = base_settings(true);
    let m = sol_partial.step(&mut s_partial, &settings, None).unwrap();
    assert_eq!(m.welded_seams, 0);

    let g_full = Arc::new(full.compile().unwrap());
    let mut s_full = g_full.initial_state.clone();
    let mut sol_full = VbdSolver::new(g_full, Some(&floor), &s_full).unwrap();
    sol_full.set_unweldable_seams(["middle".to_string()]);
    assert_eq!(
        sol_full
            .step(&mut s_full, &settings, None)
            .unwrap()
            .welded_seams,
        0
    );
    sol_full.set_unweldable_seams(Vec::<String>::new());
    assert_eq!(
        sol_full
            .step(&mut s_full, &settings, None)
            .unwrap()
            .welded_seams,
        1
    );

    // Internal-line seam (2 incident faces already on one side): welding would create a 3-face
    // non-manifold edge, so static eligibility leaves it on penalty springs without error.
    let rect = authoring::apply(
        &presets::basic(GarmentKind::Tshirt, 0),
        Command::Primitive {
            kind: Primitive::Rectangle,
            size: DVec2::splat(0.6),
            sweep_degrees: 180.0,
            origin: DVec2::ZERO,
            meshing: MeshingSettings {
                target_edge_m: 0.06,
                ..Default::default()
            },
            fabric: "woven-reference".into(),
            replace: true,
        },
    )
    .unwrap()
    .template;
    let lined = authoring::apply(
        &rect,
        Command::InternalLine {
            panel: rect.panels[0].id.clone(),
            points: vec![DVec2::new(0.1, 0.2), DVec2::new(0.5, 0.2)],
            tangents: vec![DVec2::new(0.08, 0.03); 2],
        },
    )
    .unwrap()
    .template;
    let line_id = lined.panels[0].polygon.as_ref().unwrap().lines[0]
        .id
        .clone();
    let ruffled = authoring::apply(
        &lined,
        Command::Ruffle {
            panel: lined.panels[0].id.clone(),
            line: line_id,
            width: 0.06,
            ratio: 1.5,
        },
    )
    .unwrap()
    .template;
    let g_internal = Arc::new(ruffled.compile().unwrap());
    assert_eq!(g_internal.seams.len(), 1);
    let mut s_internal = g_internal.initial_state.clone();
    let mut sol_internal = VbdSolver::new(g_internal, Some(&floor), &s_internal).unwrap();
    let m_internal = sol_internal.step(&mut s_internal, &settings, None).unwrap();
    assert_eq!(m_internal.welded_seams, 0);

    // 4. Finite breaking strength (`seam_strengths`) sets `CompiledSeam::breakable` and stays on
    //    penalty springs automatically even when `weld_seams: true` without manual overrides.
    let mut breakable_t = two_panel_pair(4, 4, 4, 4, 0.10, 0.002);
    breakable_t.seam_strengths.insert("middle".into(), 500.0);
    let g_breakable = Arc::new(breakable_t.compile().unwrap());
    assert!(g_breakable.seams[0].breakable);
    let mut s_breakable = g_breakable.initial_state.clone();
    let mut sol_breakable = VbdSolver::new(g_breakable, Some(&floor), &s_breakable).unwrap();
    let m_breakable = sol_breakable
        .step(&mut s_breakable, &settings, None)
        .unwrap();
    assert_eq!(m_breakable.welded_seams, 0);
}

#[test]
fn transactional_rollback_when_obstacle_blocks_seam_closing() {
    // Two panels 4 mm apart (within close gap) with an obstacle triangle standing
    // between them at x = 0 so merging across x = 0 intersects the obstacle.
    let initial_gap = 0.004;
    assert!(initial_gap < WELD_CLOSE_GAP_M);
    let mut template = two_panel_pair(3, 3, 3, 3, 0.10, initial_gap);
    let mut garment = template.compile().unwrap();
    pin_outer_edges(&mut garment, 0.0);
    let garment = Arc::new(garment);
    let barrier = SurfaceMesh {
        vertices: vec![
            DVec3::new(0.0, 0.90, -0.10),
            DVec3::new(0.0, 1.15, -0.10),
            DVec3::new(0.0, 1.02, 0.10),
        ],
        triangles: vec![[0, 1, 2]],
    };
    let mut state = garment.initial_state.clone();
    let mut solver = VbdSolver::new(garment, Some(&barrier), &state).unwrap();
    let settings = base_settings(true);

    let metrics = solver.step(&mut state, &settings, None).unwrap();
    assert_eq!(metrics.welded_seams, 0);
    assert!(state.x.iter().all(|p| p.is_finite()));
    let _ = &mut template;
}

#[test]
fn tshirt_preset_welds_closed_seams_on_mannequin_and_eliminates_gap() {
    let mut project = FittingProject::basic(GarmentKind::Tshirt, 1, mannequin());
    let back = project.template.panels[1].polygon.as_mut().unwrap();
    back.meshing.as_mut().unwrap().target_edge_m = 0.037;
    let scene = project.compile().unwrap();
    let garment = scene.garment.clone();
    let mut state = scene.state.clone();
    let mut solver = VbdSolver::new(garment, Some(&scene.collider.surface), &state).unwrap();
    let settings = VbdSettings {
        dt: 1.0 / 60.0,
        iterations: 16,
        weld_seams: true,
        ..Default::default()
    };

    let mut metrics = Default::default();
    for _ in 0..80 {
        metrics = solver.step(&mut state, &settings, None).unwrap();
    }
    assert!(state.x.iter().all(|p| p.is_finite()));
    assert!(
        metrics.welded_seams > 0,
        "expected closed seams on T-shirt preset to weld"
    );
    assert!(
        metrics.max_seam_gap_m < 1e-4,
        "expected welded T-shirt seam gap < 0.1 mm, got {}",
        metrics.max_seam_gap_m
    );
}

#[test]
fn toggling_weld_seams_off_unwelds_cleanly_and_serde_defaults_false() {
    assert!(!VbdSettings::default().weld_seams);
    let raw = serde_json::to_value(VbdSettings::default()).unwrap();
    assert!(
        !raw.as_object().unwrap().contains_key("weld_seams"),
        "default weld_seams=false should be omitted when serializing"
    );
    let decoded: VbdSettings = serde_json::from_value(raw.clone()).unwrap();
    assert!(!decoded.weld_seams);

    let mut on_raw = raw;
    on_raw
        .as_object_mut()
        .unwrap()
        .insert("weld_seams".into(), serde_json::json!(true));
    let decoded_on: VbdSettings = serde_json::from_value(on_raw).unwrap();
    assert!(decoded_on.weld_seams);

    let template = two_panel_pair(4, 4, 4, 4, 0.10, 0.002);
    let mut garment = template.compile().unwrap();
    pin_outer_edges(&mut garment, 0.005);
    let garment = Arc::new(garment);
    let floor = far_floor();
    let mut state = garment.initial_state.clone();
    let mut solver = VbdSolver::new(garment, Some(&floor), &state).unwrap();

    let on = base_settings(true);
    for _ in 0..5 {
        solver.step(&mut state, &on, None).unwrap();
    }
    assert_eq!(solver.welded_seam_count(), 1);
    assert!(solver.welded_render_mesh().is_some());

    let before_toggle: Vec<DVec3> = state.x.clone();
    let off = base_settings(false);
    let m = solver.step(&mut state, &off, None).unwrap();
    assert_eq!(m.welded_seams, 0);
    assert_eq!(solver.welded_seam_count(), 0);
    assert!(solver.welded_render_mesh().is_none());
    let max_jump = state
        .x
        .iter()
        .zip(&before_toggle)
        .map(|(a, b)| a.distance(*b))
        .fold(0.0, f64::max);
    assert!(
        max_jump < 0.02,
        "unexpected jump when toggling off: {max_jump}"
    );
}

#[test]
fn convex_obstacle_sagitta_welds_safely_without_piercing_obstacle() {
    // Two flat panels resting outside a shallow convex ridge with a 10 mm seam gap whose
    // straight chord midpoint at (x = 0, z = 0) dips 0.2 mm below the ridge apex at z = +0.2 mm.
    let mut template = two_panel_pair(4, 4, 4, 4, 0.10, 0.010);
    let mut garment = template.compile().unwrap();
    pin_outer_edges(&mut garment, 0.0);
    let garment = Arc::new(garment);

    let ridge = SurfaceMesh {
        vertices: vec![
            DVec3::new(-0.04, 0.95, -0.008),
            DVec3::new(0.0, 0.95, 0.0002),
            DVec3::new(0.0, 1.15, 0.0002),
            DVec3::new(-0.04, 1.15, -0.008),
            DVec3::new(0.04, 0.95, -0.008),
            DVec3::new(0.04, 1.15, -0.008),
        ],
        triangles: vec![[0, 1, 2], [0, 2, 3], [1, 4, 5], [1, 5, 2]],
    };
    let mut state = garment.initial_state.clone();
    let mut solver = VbdSolver::new(garment, Some(&ridge), &state).unwrap();
    let settings = base_settings(true);

    let mut metrics = Default::default();
    for _ in 0..30 {
        metrics = solver.step(&mut state, &settings, None).unwrap();
    }
    assert_eq!(metrics.welded_seams, 1);
    assert!(solver.is_seam_welded("middle"));
    assert_eq!(metrics.max_seam_gap_m, 0.0);
    assert!(metrics.minimum_distance_m > 0.0);
    let _ = &mut template;
}

#[test]
fn welded_seam_unfolds_origami_crease_and_preserves_explicit_seam_fold() {
    let mean_panel_normal = |garment: &CompiledGarment, x: &[DVec3], panel: usize| {
        garment.mesh.triangles[garment.panels[panel].triangles.clone()]
            .iter()
            .map(|t| {
                let [a, b, c] = t.vertices;
                (x[b] - x[a]).cross(x[c] - x[a]).normalize()
            })
            .sum::<DVec3>()
            .normalize()
    };

    // Part A: Two panels starting in a 60° V-crease flatten out cleanly under cross-seam hinges.
    let template = two_panel_pair(4, 4, 4, 4, 0.10, 0.002);
    let garment = Arc::new(template.clone().compile().unwrap());
    let floor = far_floor();
    let mut state = garment.initial_state.clone();
    let half_crease = 60.0_f64.to_radians();
    let (s, c) = half_crease.sin_cos();
    for v in garment.panels[0].vertices.clone() {
        let dx = state.x[v].x - (-0.001);
        state.x[v].x = -0.001 + dx * c;
        state.x[v].z = -dx * s;
    }
    for v in garment.panels[1].vertices.clone() {
        let dx = state.x[v].x - 0.001;
        state.x[v].x = 0.001 + dx * c;
        state.x[v].z = dx * s;
    }
    let initial_interior = 180.0
        - mean_panel_normal(&garment, &state.x, 0)
            .angle_between(mean_panel_normal(&garment, &state.x, 1))
            .to_degrees();
    assert!((initial_interior - 60.0).abs() < 1.0, "{initial_interior}");

    let mut solver = VbdSolver::new(garment.clone(), Some(&floor), &state).unwrap();
    let settings = VbdSettings {
        dt: 1.0 / 120.0,
        iterations: 16,
        gravity: DVec3::ZERO,
        damping: 0.5,
        weld_seams: true,
        ..Default::default()
    };
    let mut metrics = Default::default();
    for _ in 0..360 {
        metrics = solver.step(&mut state, &settings, None).unwrap();
    }
    assert_eq!(solver.welded_seam_count(), 1);
    assert_eq!(metrics.max_seam_gap_m, 0.0);
    let settled_interior = 180.0
        - mean_panel_normal(&garment, &state.x, 0)
            .angle_between(mean_panel_normal(&garment, &state.x, 1))
            .to_degrees();
    assert!(
        settled_interior > 150.0,
        "expected welded seam cross-bending to unfold 60° crease above 150°, got {settled_interior}°"
    );

    // Part B: An authored `SeamFold` at 90° is preserved and not overridden by flat cross-hinges.
    let folded_template = authoring::apply(
        &template,
        Command::SetSeamFold {
            seam: "middle".into(),
            fold: Some(SeamFold {
                angle: 90.0,
                strength: 50.0,
            }),
        },
    )
    .unwrap()
    .template;
    let folded_garment = Arc::new(folded_template.compile().unwrap());
    let mut folded_state = folded_garment.initial_state.clone();
    for p in &mut folded_state.x {
        p.z += 0.002 * p.x.abs();
    }
    let mut folded_solver =
        VbdSolver::new(folded_garment.clone(), Some(&floor), &folded_state).unwrap();
    let fold_settings = VbdSettings {
        dt: 1.0 / 240.0,
        iterations: 32,
        gravity: DVec3::ZERO,
        damping: 3.0,
        weld_seams: true,
        ..Default::default()
    };
    for _ in 0..480 {
        folded_solver
            .step(&mut folded_state, &fold_settings, None)
            .unwrap();
    }
    assert_eq!(folded_solver.welded_seam_count(), 1);
    let fold_angle = mean_panel_normal(&folded_garment, &folded_state.x, 0)
        .angle_between(mean_panel_normal(&folded_garment, &folded_state.x, 1))
        .to_degrees();
    assert!(
        (fold_angle - 90.0).abs() < 15.0,
        "expected welded explicit 90° SeamFold near 90°, got {fold_angle}°"
    );
}

#[test]
fn adaptive_weld_threshold_scales_with_mesh_edge_and_contact_radius() {
    let make_polygon_pair = |edge_m: f64, initial_gap: f64| {
        let mut t = authoring::apply(
            &presets::basic(GarmentKind::Tshirt, 0),
            Command::Polygon {
                points: vec![
                    DVec2::ZERO,
                    DVec2::new(0.08, 0.0),
                    DVec2::new(0.08, 0.08),
                    DVec2::new(0.0, 0.08),
                ],
                tangents: vec![],
                meshing: MeshingSettings {
                    target_edge_m: edge_m,
                    ..Default::default()
                },
                fabric: "woven-reference".into(),
                replace: true,
            },
        )
        .unwrap()
        .template;
        t.panels[0].placement = Placement {
            translation: DVec3::new(-0.08 - 0.5 * initial_gap, 1.0, 0.0),
            rotation_degrees: DVec3::ZERO,
        };
        t = authoring::apply(
            &t,
            Command::Duplicate {
                panel: t.panels[0].id.clone(),
            },
        )
        .unwrap()
        .template;
        t.panels[1].placement = Placement {
            translation: DVec3::new(0.5 * initial_gap, 1.0, 0.0),
            rotation_degrees: DVec3::ZERO,
        };
        t.seams.push(SeamSpec {
            id: "middle".into(),
            a: BoundaryRef {
                reversed: false,
                panel: t.panels[0].id.clone(),
                side: Side::Right,
                edge: Some("edge_2".into()),
                range: [0.0, 1.0],
            },
            b: BoundaryRef {
                reversed: false,
                panel: t.panels[1].id.clone(),
                side: Side::Left,
                edge: Some("edge_4".into()),
                range: [0.0, 1.0],
            },
            a_tail: vec![],
            b_tail: vec![],
            reverse_b: true,
            notches: vec![],
            stiffness: 50_000.0,
            allow_ease: false,
        });
        t
    };

    let fine_garment = Arc::new(make_polygon_pair(0.006, 0.012).compile().unwrap());
    let coarse_garment = Arc::new(make_polygon_pair(0.040, 0.012).compile().unwrap());

    let fine_gap_1mm = seam_close_gap_m(&fine_garment, &fine_garment.seams[0], 0.001);
    let fine_gap_4mm = seam_close_gap_m(&fine_garment, &fine_garment.seams[0], 0.004);
    let coarse_gap_3mm = seam_close_gap_m(&coarse_garment, &coarse_garment.seams[0], 0.003);

    assert!(
        fine_gap_1mm < 0.006,
        "fine 6 mm mesh with 1 mm contact radius should gate below 6 mm, got {fine_gap_1mm}"
    );
    assert!(
        coarse_gap_3mm > 0.020,
        "coarse 40 mm mesh should scale above nominal 20 mm, got {coarse_gap_3mm}"
    );
    assert!(
        (fine_gap_4mm / 0.004 - 2.5).abs() < 1e-6,
        "larger contact radius should dominate 2.5*r, got {fine_gap_4mm}"
    );

    // At 12 mm initial gap with r = 1 mm, the fine 6 mm mesh stays unwelded on step 1 rather
    // than snapping across two full triangles prematurely.
    let floor = far_floor();
    let mut state = fine_garment.initial_state.clone();
    let mut solver = VbdSolver::new(fine_garment, Some(&floor), &state).unwrap();
    let mut settings = base_settings(true);
    settings.contact.radius = 0.001;
    let metrics = solver.step(&mut state, &settings, None).unwrap();
    assert_eq!(metrics.welded_seams, 0);
}

#[test]
fn alm_tightens_high_tension_seam_below_two_mm_and_matches_finite_differences() {
    // Stretch two stiff 100 mm panels across a seam (25 mm lateral pull) so pure penalty
    // springs equilibrate well above tight_gap, while leaky ALM smoothly tightens the gap
    // below 2.5 mm in Phase 1 before welding with exact energy/force consistency and SO(3) objectivity.
    let mut template = two_panel_pair(4, 4, 4, 4, 0.10, 0.006);
    template.fabrics[0].properties.warp = 3000.0;
    template.fabrics[0].properties.weft = 3000.0;
    let mut g_ref = template.clone().compile().unwrap();
    pin_outer_edges(&mut g_ref, 0.025);
    let g_ref = Arc::new(g_ref);
    let floor = far_floor();

    let mut state_plain = g_ref.initial_state.clone();
    let mut solver_plain = VbdSolver::new(g_ref.clone(), Some(&floor), &state_plain).unwrap();
    let settings_plain = base_settings(false);
    let mut plain_gap = 0.0;
    for _ in 0..40 {
        plain_gap = solver_plain
            .step(&mut state_plain, &settings_plain, None)
            .unwrap()
            .max_seam_gap_m;
    }
    assert!(
        plain_gap > 0.003,
        "pure penalty springs under 40 mm lateral pull should exceed 3 mm gap, got {plain_gap}"
    );

    let mut state_alm = g_ref.initial_state.clone();
    let mut solver_alm = VbdSolver::new(g_ref.clone(), Some(&floor), &state_alm).unwrap();
    let settings_alm = base_settings(true);
    let mut min_phase1_gap = f64::INFINITY;
    let mut audited_phase1 = false;
    let mut welded = false;

    for _ in 0..40 {
        let before = state_alm.clone();
        let m = solver_alm
            .step(&mut state_alm, &settings_alm, None)
            .unwrap();
        if m.welded_seams == 0 {
            min_phase1_gap = min_phase1_gap.min(m.max_seam_gap_m);
            if !audited_phase1 {
                let contacts = solver_alm
                    .world
                    .detect(
                        &solver_alm.world.positions(&before.x),
                        4.0 * settings_alm.contact.radius,
                        &settings_alm.contact,
                    )
                    .unwrap();
                let step_audit = solver_alm
                    .audit_step(&before, &state_alm, &settings_alm, &contacts, None)
                    .unwrap();
                assert!(
                    step_audit.balance_error_j.abs() < 1e-12,
                    "ALM audit_step balance error={}",
                    step_audit.balance_error_j
                );
                let free: Vec<usize> = (0..g_ref.mesh.uv.len())
                    .filter(|&v| g_ref.mesh.pins[v].is_none())
                    .take(6)
                    .collect();
                let forces = solver_alm
                    .audit_vertex_forces(&state_alm, &settings_alm, &contacts, None, &free)
                    .unwrap();
                let eps = 1e-7;
                for (&v, &f) in free.iter().zip(&forces) {
                    for k in 0..3 {
                        let mut plus = state_alm.clone();
                        let mut minus = state_alm.clone();
                        plus.x[v][k] += eps;
                        minus.x[v][k] -= eps;
                        let ep = solver_alm
                            .audit_energy(&plus, &settings_alm, &contacts, None)
                            .unwrap()
                            .potential_j();
                        let em = solver_alm
                            .audit_energy(&minus, &settings_alm, &contacts, None)
                            .unwrap()
                            .potential_j();
                        let fd = -(ep - em) / (2.0 * eps);
                        assert!(
                            (f[k] - fd).abs() < 1e-6,
                            "ALM force mismatch vertex {v} axis {k}: analytic={}, fd={fd}",
                            f[k]
                        );
                    }
                }
                audited_phase1 = true;
            }
        } else {
            welded = true;
            assert_eq!(m.max_seam_gap_m, 0.0);
            break;
        }
    }
    assert!(
        audited_phase1,
        "expected at least one Phase 1 ALM step before welding"
    );
    assert!(
        min_phase1_gap < 0.0025,
        "expected Phase 1 ALM to tighten high-tension seam below 2.5 mm before welding, got {min_phase1_gap}"
    );
    assert!(
        welded,
        "expected ALM-tightened seam to transition to zero-gap weld"
    );

    // Verify SO(3) rigid rotation + translation equivariance through ALM tightening.
    let rot = DQuat::from_axis_angle(DVec3::new(0.4, 0.7, -0.5).normalize(), 0.9);
    let rmat = DMat3::from_quat(rot);
    let shift = DVec3::new(0.7, -0.3, 1.1);
    let mut g_rot = template.compile().unwrap();
    pin_outer_edges(&mut g_rot, 0.025);
    for p in &mut g_rot.initial_state.x {
        *p = rmat * *p + shift;
    }
    for pin in g_rot.mesh.pins.iter_mut().flatten() {
        *pin = rmat * *pin + shift;
    }
    let g_rot = Arc::new(g_rot);
    let mut s_base = g_ref.initial_state.clone();
    let mut sol_base = VbdSolver::new(g_ref.clone(), Some(&floor), &s_base).unwrap();
    let mut s_rot = g_rot.initial_state.clone();
    let mut sol_rot = VbdSolver::new(g_rot, Some(&floor), &s_rot).unwrap();
    let obj_settings = VbdSettings {
        dt: 1.0 / 60.0,
        iterations: 32,
        gravity: DVec3::ZERO,
        damping: 1.0,
        weld_seams: true,
        ..Default::default()
    };
    let mut mb = Default::default();
    for _ in 0..10 {
        mb = sol_base.step(&mut s_base, &obj_settings, None).unwrap();
        let mr = sol_rot.step(&mut s_rot, &obj_settings, None).unwrap();
        assert_eq!(mb.welded_seams, mr.welded_seams);
    }
    assert_eq!(mb.welded_seams, 1);
    let max_obj_err = s_base
        .x
        .iter()
        .zip(&s_rot.x)
        .map(|(a, b)| (rmat * *a + shift).distance(*b))
        .fold(0.0, f64::max);
    assert!(
        max_obj_err < 1e-4,
        "ALM trajectory should preserve SO(3) objectivity within Gershgorin SPD margin, err={max_obj_err}"
    );
}

#[test]
fn alm_backs_off_when_obstacle_blocks_seam() {
    let template = two_panel_pair(4, 4, 4, 4, 0.10, 0.008);
    let mut garment = template.compile().unwrap();
    pin_outer_edges(&mut garment, 0.0);
    let garment = Arc::new(garment);
    let barrier = SurfaceMesh {
        vertices: vec![
            DVec3::new(0.0, 0.85, -0.15),
            DVec3::new(0.0, 1.20, -0.15),
            DVec3::new(0.0, 1.02, 0.15),
        ],
        triangles: vec![[0, 1, 2]],
    };
    let mut state = garment.initial_state.clone();
    let mut solver = VbdSolver::new(garment, Some(&barrier), &state).unwrap();
    let settings = base_settings(true);

    let mut last = Default::default();
    for _ in 0..30 {
        last = solver.step(&mut state, &settings, None).unwrap();
    }
    assert_eq!(last.welded_seams, 0);
    assert!(last.minimum_distance_m > 0.0);
    assert!(state.x.iter().all(|p| p.is_finite()));
}

#[test]
fn conformal_2d_meshing_aligns_mismatched_and_curved_polygon_seams_with_zero_runtime_splits() {
    use fashioncraft::garment::meshing;

    let make_curved_pair = |edge_a: f64, edge_b: f64, ease_b: bool| {
        let h_b = if ease_b { 0.14 } else { 0.12 };
        let mut t = authoring::apply(
            &presets::basic(GarmentKind::Tshirt, 0),
            Command::Polygon {
                points: vec![
                    DVec2::ZERO,
                    DVec2::new(0.10, 0.0),
                    DVec2::new(0.10, 0.12),
                    DVec2::new(0.0, 0.12),
                ],
                tangents: vec![],
                meshing: MeshingSettings {
                    target_edge_m: edge_a,
                    ..Default::default()
                },
                fabric: "woven-reference".into(),
                replace: true,
            },
        )
        .unwrap()
        .template;
        let poly_a = t.panels[0].polygon.as_mut().unwrap();
        poly_a.curves.insert(
            "edge_2".into(),
            [DVec2::new(0.11, 0.04), DVec2::new(0.09, 0.08)],
        );
        t.panels[0].placement = Placement {
            translation: DVec3::new(-0.110, 1.0, 0.0),
            rotation_degrees: DVec3::ZERO,
        };
        t = authoring::apply(
            &t,
            Command::Duplicate {
                panel: t.panels[0].id.clone(),
            },
        )
        .unwrap()
        .template;
        let poly_b = t.panels[1].polygon.as_mut().unwrap();
        poly_b.points = vec![
            DVec2::ZERO,
            DVec2::new(0.10, 0.0),
            DVec2::new(0.10, h_b),
            DVec2::new(0.0, h_b),
        ];
        poly_b.curves.clear();
        poly_b.curves.insert(
            "edge_4".into(),
            [DVec2::new(-0.01, h_b - 0.04), DVec2::new(0.01, 0.04)],
        );
        poly_b.meshing.as_mut().unwrap().target_edge_m = edge_b;
        t.panels[1].pattern.height = h_b;
        t.panels[1].placement = Placement {
            translation: DVec3::new(0.010, 1.0, 0.0),
            rotation_degrees: DVec3::ZERO,
        };
        t.seams.push(SeamSpec {
            id: "curved_mid".into(),
            a: BoundaryRef {
                reversed: false,
                panel: t.panels[0].id.clone(),
                side: Side::Right,
                edge: Some("edge_2".into()),
                range: [0.0, 1.0],
            },
            b: BoundaryRef {
                reversed: false,
                panel: t.panels[1].id.clone(),
                side: Side::Left,
                edge: Some("edge_4".into()),
                range: [0.0, 1.0],
            },
            a_tail: vec![],
            b_tail: vec![],
            reverse_b: true,
            notches: vec![],
            stiffness: 50_000.0,
            allow_ease: true,
        });
        t
    };

    // Case 1 & 2: mismatched edge sizes + curved Bézier boundaries (both equal and eased)
    // via opt-in `GarmentTemplate::compile_conformal`.
    for (edge_a, edge_b, ease_b) in [(0.025, 0.015, false), (0.025, 0.018, true)] {
        let mut t = make_curved_pair(edge_a, edge_b, ease_b);
        let garment = Arc::new(t.clone().compile_conformal().unwrap());
        for (p, r) in t.panels.iter().zip(&garment.panels) {
            let m = p.polygon.as_ref().unwrap().meshing_settings();
            let q = meshing::quality(&garment.mesh.triangles[r.triangles.clone()], &m);
            assert!(
                q.max_metric_triangle_area <= 3.0_f64.sqrt() / 4.0 + 1e-9,
                "{q:?}"
            );
            assert!(q.min_metric_angle_degrees >= 24.999, "{q:?}");
        }

        let floor = far_floor();
        let mut state = garment.initial_state.clone();
        let mut solver = VbdSolver::new(garment.clone(), Some(&floor), &state).unwrap();
        let settings = base_settings(true);
        let mut metrics = Default::default();
        for _ in 0..40 {
            metrics = solver.step(&mut state, &settings, None).unwrap();
            if metrics.welded_seams == 1 {
                break;
            }
        }
        assert_eq!(metrics.welded_seams, 1);
        assert_eq!(metrics.max_seam_gap_m, 0.0);
        assert_eq!(
            solver.welded_added_splits(),
            0,
            "conformal 2D meshing should require zero runtime splits (ease={ease_b})"
        );

        // Non-geometric simulation edits must keep identical compiled mesh UV geometry.
        let base_uv = garment.mesh.uv.clone();
        let mut torn = t.clone();
        torn.seam_tears
            .insert("curved_mid".into(), vec![[0.2, 0.6]]);
        assert_eq!(torn.compile_conformal().unwrap().mesh.uv, base_uv);

        let mut zipped = t.clone();
        zipped.seam_zippers.insert(
            "curved_mid".into(),
            SeamZipper {
                closed: 0.4,
                width_m: 0.01,
            },
        );
        assert_eq!(zipped.compile_conformal().unwrap().mesh.uv, base_uv);

        let mut inactive = t.clone();
        inactive.inactive_seams.insert("curved_mid".into());
        assert_eq!(inactive.compile_conformal().unwrap().mesh.uv, base_uv);

        t.seam_strengths.insert("curved_mid".into(), 200.0);
        assert_eq!(t.compile_conformal().unwrap().mesh.uv, base_uv);
    }

    // Case 3: Tshirt preset with mismatched front/back target_edge_m compiles conformally
    // via `compile_conformal()` and welds with zero runtime edge splits.
    let mut project = FittingProject::basic(GarmentKind::Tshirt, 1, mannequin());
    project.template.panels[1]
        .polygon
        .as_mut()
        .unwrap()
        .meshing
        .as_mut()
        .unwrap()
        .target_edge_m = 0.037;
    let scene = project.compile().unwrap();
    let conformal_garment = Arc::new(project.template.compile_conformal().unwrap());
    let mut state = conformal_garment.initial_state.clone();
    let mut solver =
        VbdSolver::new(conformal_garment, Some(&scene.collider.surface), &state).unwrap();
    let settings = VbdSettings {
        dt: 1.0 / 60.0,
        iterations: 16,
        weld_seams: true,
        ..Default::default()
    };
    let mut metrics = Default::default();
    for _ in 0..80 {
        metrics = solver.step(&mut state, &settings, None).unwrap();
    }
    assert!(metrics.welded_seams > 0);
    assert_eq!(
        solver.welded_added_splits(),
        0,
        "conformal T-shirt preset should weld closed seams with zero runtime edge splits"
    );
}

#[test]
fn welded_multi_panel_draped_state_reinitializes_vbd_cleanly() {
    let project = FittingProject::basic(GarmentKind::Tshirt, 1, mannequin());
    let scene = project.compile().unwrap();
    let mut state = scene.state.clone();
    let mut solver =
        VbdSolver::new(scene.garment.clone(), Some(&scene.collider.surface), &state).unwrap();
    let settings = VbdSettings {
        dt: 1.0 / 60.0,
        iterations: 10,
        weld_seams: true,
        ..Default::default()
    };
    let mut metrics = solver.step(&mut state, &settings, None).unwrap();
    while state.time < 0.8 && metrics.welded_seams < 4 {
        metrics = solver.step(&mut state, &settings, None).unwrap();
    }
    assert!(
        metrics.welded_seams >= 4,
        "expected >= 4 welded seams during drape, got {}",
        metrics.welded_seams
    );

    let mut reopened = VbdSolver::new(scene.garment.clone(), Some(&scene.collider.surface), &state)
        .expect("draped welded multi-panel state must reinitialize VBD cleanly");
    let reopen_settings = VbdSettings {
        weld_seams: true,
        ..Default::default()
    };
    let m1 = reopened.step(&mut state, &reopen_settings, None).unwrap();
    assert!(m1.welded_seams > 0);
    assert_eq!(m1.max_seam_gap_m, 0.0);
    let m2 = reopened.step(&mut state, &reopen_settings, None).unwrap();
    assert!(m2.welded_seams > 0);
    assert_eq!(m2.max_seam_gap_m, 0.0);
}

#[test]
fn welded_render_projector_covers_reloaded_drape_and_animation_frames() {
    let project = FittingProject::basic(GarmentKind::Tshirt, 1, mannequin());
    let scene = project.compile().unwrap();
    let empty = BTreeSet::new();

    // Flat open state has no closed eligible seams.
    let flat_mask = closed_eligible_seam_mask(&scene.garment, &scene.state.x, &empty);
    assert!(flat_mask.iter().all(|w| !*w));
    assert!(build_welded_render_projector(&scene.garment, &flat_mask).is_none());

    // Drape until seams weld cleanly.
    let mut state = scene.state.clone();
    let mut solver =
        VbdSolver::new(scene.garment.clone(), Some(&scene.collider.surface), &state).unwrap();
    let settings = VbdSettings {
        dt: 1.0 / 60.0,
        iterations: 10,
        weld_seams: true,
        ..Default::default()
    };
    let mut metrics = solver.step(&mut state, &settings, None).unwrap();
    while state.time < 0.8 && metrics.welded_seams < 4 {
        metrics = solver.step(&mut state, &settings, None).unwrap();
    }
    assert!(metrics.welded_seams >= 4);

    // Pure-geometry projection from reloaded author positions builds a valid welded surface.
    let closed_mask = closed_eligible_seam_mask(&scene.garment, &state.x, &empty);
    let closed_count = closed_mask.iter().filter(|w| **w).count();
    assert!(closed_count >= 4);
    let projector = build_welded_render_projector(&scene.garment, &closed_mask).unwrap();
    let frame1 = projector.project_mesh(&state.x).unwrap();
    assert!(!frame1.topology.triangles.is_empty());
    assert!(frame1.positions.iter().all(|p| p.is_finite()));

    // A second deformed/translated animation frame reuses the exact same topology Arc.
    let shift = DVec3::new(0.05, 0.02, -0.03);
    let anim_x: Vec<DVec3> = state.x.iter().map(|p| *p + shift).collect();
    let anim_mask = closed_eligible_seam_mask(&scene.garment, &anim_x, &empty);
    assert_eq!(anim_mask, projector.seam_mask());
    let frame2 = projector.project_mesh(&anim_x).unwrap();
    assert!(Arc::ptr_eq(&frame1.topology, &frame2.topology));
    for (a, b) in frame1.positions.iter().zip(&frame2.positions) {
        assert!((*a + shift).distance(*b) < 1e-12);
    }

    // Marking one closed seam unweldable excludes it from the render projection mask.
    let first_seam = closed_mask
        .iter()
        .position(|w| *w)
        .map(|i| scene.garment.seams[i].id.clone())
        .unwrap();
    let excluded: BTreeSet<String> = [first_seam].into_iter().collect();
    let filtered_mask = closed_eligible_seam_mask(&scene.garment, &state.x, &excluded);
    assert_eq!(
        filtered_mask.iter().filter(|w| **w).count(),
        closed_count - 1
    );
}

#[test]
fn trousers_four_way_crotch_welds_and_toggles_off_cleanly() {
    use fashioncraft::garment::presets::TrousersMeasurements;

    let template = presets::trousers(&TrousersMeasurements::default(), 1).unwrap();
    let mut project = FittingProject::basic(GarmentKind::Tshirt, 1, mannequin());
    project.template = template;
    project.prearrange = false;
    let scene = project.compile().unwrap();
    let mut state = scene.state.clone();
    let mut solver =
        VbdSolver::new(scene.garment.clone(), Some(&scene.collider.surface), &state).unwrap();

    // 1. Drape initially with weld_seams=false (matching desktop editor defaults) until close.
    let off = VbdSettings {
        dt: 1.0 / 60.0,
        iterations: 16,
        damping: 1.5,
        friction: 0.3,
        weld_seams: false,
        ..Default::default()
    };
    for _ in 0..90 {
        solver.step(&mut state, &off, None).unwrap();
    }

    // 2. Toggle weld_seams=true on the 4-panel trousers (10 seams incl. 4-way crotch junction).
    let on = VbdSettings {
        weld_seams: true,
        ..off.clone()
    };
    let total_seams = scene.garment.seams.len();
    let mut m_on = Default::default();
    for _ in 0..180 {
        m_on = solver.step(&mut state, &on, None).unwrap();
        if m_on.welded_seams == total_seams {
            break;
        }
    }
    assert_eq!(
        m_on.welded_seams, total_seams,
        "expected all {total_seams} trouser seams (incl. 4-way crotch) to weld, got {}",
        m_on.welded_seams
    );
    for id in [
        "centre-front",
        "crotch-front",
        "crotch-back",
        "inseam-right",
        "inseam-left",
    ] {
        assert!(solver.is_seam_welded(id), "expected {id} to be welded");
    }
    assert_eq!(m_on.max_seam_gap_m, 0.0);

    // 3. Toggle weld_seams back off: outer OgcWorld must accept coincident 4-way crotch corners
    //    and T-junctions without failing OGC separation.
    for step_idx in 0..30 {
        let m_off = solver
            .step(&mut state, &off, None)
            .unwrap_or_else(|e| panic!("unweld step {step_idx} failed: {e}"));
        assert_eq!(m_off.welded_seams, 0);
    }
    assert!(state.x.iter().chain(&state.v).all(|p| p.is_finite()));

    // 4. Toggle weld_seams back on once more to verify repeated toggling stays valid.
    for step_idx in 0..15 {
        let m_re = solver
            .step(&mut state, &on, None)
            .unwrap_or_else(|e| panic!("re-weld step {step_idx} failed: {e}"));
        assert!(m_re.welded_seams > 0);
    }
}
