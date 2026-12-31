//! A start round a shrunk body (#109): the avatar drawn in toward its bones by a few
//! centimetres, the garment placed and sewn round it with its seams a few centimetres open,
//! and the body grown back under the cloth.
use fashioncraft::{
    avatar::{SurfaceMesh, diagnostics::check_vbd_initialization},
    garment::{GarmentTemplate, arrangement::load_sidecar},
    garment_spec::{self, Body, GarmentSpec},
    shrunk_start::{self, SHRINK_M, SHUT_M},
    vbd::{VbdSettings, VbdSolver},
};
use glam::DVec3;
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::PathBuf, sync::Arc};

type Avatar = (SurfaceMesh, BTreeMap<String, DVec3>);

fn mannequin() -> Avatar {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/makehuman/mannequin.obj");
    let joints = load_sidecar(&path)
        .unwrap()
        .unwrap()
        .landmarks
        .into_iter()
        .map(|l| (l.id, l.position_m))
        .collect();
    (SurfaceMesh::load_obj(&path).unwrap(), joints)
}

fn spec(v: &Value) -> GarmentSpec {
    serde_json::from_value(v.clone()).unwrap()
}

/// The garment as it starts today, on the body as it stands.
fn as_it_stands(v: &Value, avatar: &Avatar) -> GarmentTemplate {
    let body = Body::measure(&avatar.0, &avatar.1).unwrap();
    garment_spec::compile(&spec(v), &body, Some(&avatar.0.vertices))
        .unwrap_or_else(|e| panic!("{v}: {e}"))
        .template
}

/// Sleeved garments, and whether their shell starts on the torso wrap (a jacket's, a
/// jumpsuit's: placed at the body's reach) or on the bodice's fixed planes (a polo's, a
/// dress's), which a shrunk body does not move.
fn sleeved_specs() -> Vec<(&'static str, Value, bool)> {
    vec![
        ("blazer", json!({"kind": "blazer"}), true),
        ("bomber", json!({"kind": "bomber"}), true),
        ("polo", json!({"kind": "polo"}), false),
        (
            "dress with long sleeves",
            json!({"kind": "dress", "straps": "long_sleeves"}),
            false,
        ),
        (
            "jumpsuit with long sleeves",
            json!({"kind": "jumpsuit", "straps": "long_sleeves"}),
            true,
        ),
    ]
}

#[test]
fn a_shrunk_body_comes_in_toward_its_bones_with_its_joints_where_they_were() {
    let (surface, joints) = mannequin();
    let shrunk = shrunk_start::shrunk_body(&surface, &joints, SHRINK_M).unwrap();
    assert_eq!(shrunk.vertices.len(), surface.vertices.len());
    assert_eq!(shrunk.triangles.len(), surface.triangles.len());
    let moved: Vec<f64> = surface
        .vertices
        .iter()
        .zip(&shrunk.vertices)
        .map(|(a, b)| a.distance(*b))
        .collect();
    // No vertex moves further than the shrink, and most of the body moves by the whole of it
    // (the extremities thinner than the least radius move less).
    assert!(moved.iter().all(|m| *m <= SHRINK_M + 1e-9));
    let whole = moved.iter().filter(|m| **m > SHRINK_M - 1e-6).count();
    // Measured 7,589 of 13,380 on the mannequin: hands, feet, face and the blends at the
    // joints move less.
    assert!(
        whole as f64 > 0.5 * moved.len() as f64,
        "{whole} of {} vertices moved the whole shrink",
        moved.len()
    );
    // Measured, the joints and so the shoulders and arms are where they were, and the torso
    // is thinner by about 2π times the shrink.
    let (full, small) = (
        Body::measure(&surface, &joints).unwrap(),
        Body::measure(&shrunk, &joints).unwrap(),
    );
    assert_eq!(full.arms, small.arms);
    assert_eq!(full.wrists, small.wrists);
    assert_eq!(full.shoulders, small.shoulders);
    let thinner = full.bust - small.bust;
    assert!(
        (thinner - std::f64::consts::TAU * SHRINK_M).abs() < 0.06,
        "the bust came in by {:.3} m",
        thinner
    );
    assert!(small.torso_z[0] < full.torso_z[0] && small.torso_z[1] > full.torso_z[1]);
    // The full shrink is refused past the limit, and nothing comes nearer its bone than the
    // least radius: a shrink of the whole limit still leaves the fingers a body.
    assert!(shrunk_start::shrunk_body(&surface, &joints, 0.2).is_err());
    let hard = shrunk_start::shrunk_body(&surface, &joints, shrunk_start::MAX_SHRINK_M).unwrap();
    assert!(hard.vertices.iter().all(|p| p.is_finite()));
    // No vertex moves further than the limit, and the mesh keeps its faces (the least radius
    // leaves the fingers a body).
    let hardest = surface
        .vertices
        .iter()
        .zip(&hard.vertices)
        .map(|(a, b)| a.distance(*b))
        .fold(0., f64::max);
    assert!(hardest <= shrunk_start::MAX_SHRINK_M + 1e-9, "{hardest}");
    hard.validate().unwrap();
}

#[test]
fn every_sleeved_garment_starts_closer_round_the_shrunk_body_and_clear_of_it() {
    let avatar = mannequin();
    let mut closer = Vec::new();
    for (what, v, wrapped) in sleeved_specs() {
        let stands = Arc::new(as_it_stands(&v, &avatar).compile().unwrap());
        let (built, start) =
            shrunk_start::compile(&spec(&v), &avatar.0, &avatar.1, SHRINK_M).unwrap();
        let shrunk = Arc::new(built.template.compile().unwrap());
        // The same pattern: measured on the full body, only placed round the shrunk one.
        assert_eq!(
            shrunk.mesh.uv, stands.mesh.uv,
            "{what}: the same rest geometry"
        );
        assert_eq!(shrunk.seams.len(), stands.seams.len());
        check_vbd_initialization(shrunk.clone(), &start.shrunk, &shrunk.initial_state)
            .unwrap_or_else(|e| panic!("{what}: does not start clear of the shrunk body: {e}"));
        let (open_stands, open_shrunk) = (
            stands.max_seam_gap(&stands.initial_state.x),
            shrunk.max_seam_gap(&shrunk.initial_state.x),
        );
        eprintln!(
            "{what}: widest seam at the start {:.1} cm as it stands, {:.1} cm round the shrunk \
             body",
            open_stands * 100.,
            open_shrunk * 100.
        );
        if wrapped {
            // Both wraps come in by the shrink: up to twice it off the shoulder seams
            // (measured 5.5 cm on the blazer, 5.4 on the bomber, 2.9 on the jumpsuit).
            assert!(
                open_shrunk < open_stands - 0.5 * SHRINK_M,
                "{what}: {open_shrunk:.3} m round the shrunk body against {open_stands:.3} m"
            );
            closer.push(open_stands - open_shrunk);
        } else {
            assert!(open_shrunk <= open_stands + 1e-9, "{what}: no further");
        }
    }
    let mean = closer.iter().sum::<f64>() / closer.len() as f64;
    assert!(
        mean > SHRINK_M,
        "the wrapped shells start {:.3} m closer on average",
        mean
    );
}

#[test]
fn a_bomber_put_on_round_a_shrunk_body_grows_back_to_the_full_one() {
    let avatar = mannequin();
    let v = json!({"kind": "bomber"});
    let settings = VbdSettings {
        dt: 1. / 60.,
        ..Default::default()
    };
    let total_s = 2.0;
    // As it stands today.
    let stands = Arc::new(as_it_stands(&v, &avatar).compile().unwrap());
    let open_stands = stands.max_seam_gap(&stands.initial_state.x);
    let mut s0 = stands.initial_state.clone();
    let mut solver0 = VbdSolver::new(stands.clone(), Some(&avatar.0), &s0).unwrap();
    let mut peak0 = 0.0_f64;
    while s0.time < total_s {
        solver0.step(&mut s0, &settings, None).unwrap();
        peak0 = peak0.max(s0.v.iter().map(|v| v.length()).fold(0., f64::max));
    }
    eprintln!(
        "bomber on the mannequin, {total_s} s at 60 Hz, as it stands: seams {:.1} cm open at the \
         start, peak {peak0:.2} m/s, widest seam {:.1} mm at the end",
        open_stands * 100.,
        stands.max_seam_gap(&s0.x) * 1000.
    );
    // Round the shrunk body, sewn there and grown back, then as long again on the full body.
    for shrink in [SHRINK_M, 2. * SHRINK_M] {
        let (built, start) =
            shrunk_start::compile(&spec(&v), &avatar.0, &avatar.1, shrink).unwrap();
        let shrunk = Arc::new(built.template.compile().unwrap());
        let mut s1 = shrunk.initial_state.clone();
        let (mut solver1, growth) =
            shrunk_start::put_on(shrunk.clone(), &start, &mut s1, &settings, 0.5, 1.0, |_| {
                true
            })
            .unwrap();
        assert!(growth.open_at_start_m < open_stands - shrink, "{growth:?}");
        assert!(growth.grown_s > 0.99, "{growth:?}");
        assert!(
            s1.x.iter().all(|p| p.is_finite()),
            "finite after the growth"
        );
        // The cloth sits outside the full body once it is grown: a solver starts on it.
        check_vbd_initialization(shrunk.clone(), &avatar.0, &s1)
            .unwrap_or_else(|e| panic!("after a {shrink} m shrink's growth: {e}"));
        let mut peak1 = growth.peak_speed_m_s;
        while s1.time < total_s {
            solver1.step(&mut s1, &settings, None).unwrap();
            peak1 = peak1.max(s1.v.iter().map(|v| v.length()).fold(0., f64::max));
        }
        let gap1 = shrunk.max_seam_gap(&s1.x);
        eprintln!(
            "bomber round the body shrunk {:.0} cm: {:.1} cm open at the start, shut at {:?} s, \
             peak {peak1:.2} m/s, {:.1} mm at the end of the growth, {:.1} mm at the end",
            shrink * 100.,
            growth.open_at_start_m * 100.,
            growth.shut_at_s,
            growth.open_at_end_m * 1000.,
            gap1 * 1000.
        );
        assert!(gap1 < 0.01, "the seams end shut: {gap1:.4} m");
        assert!(growth.shut_at_s.is_some_and(|t| t <= 0.5) || growth.open_at_end_m < SHUT_M * 4.);
    }
}
