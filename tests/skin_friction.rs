//! Cloth on skin: the skin model's coefficient (moisture, load) and its effect on a patch
//! sliding down a skin-covered slope, the same analytic block as `tests/friction.rs` uses.
use fashioncraft::{
    avatar::SurfaceMesh,
    garment::{CompiledGarment, GarmentTemplate},
    model::State,
    vbd::{
        VbdSettings, VbdSolver,
        friction::{DEFAULT_TEXTILE_FRICTION, REFERENCE_PRESSURE_PA, SkinFriction},
    },
};
use glam::DVec3;
use std::sync::Arc;

const G: f64 = 9.81;
const DT: f64 = 1. / 240.;
const SLOPE_DEGREES: f64 = 30.;

#[test]
fn the_coefficient_follows_skin_moisture_and_load() {
    let normal = SkinFriction::normal();
    assert_eq!(normal.coefficient(None, None), DEFAULT_TEXTILE_FRICTION);
    assert!((SkinFriction::dry().moisture_factor() - 0.75).abs() < 1e-12);
    assert!((SkinFriction::wet().moisture_factor() - 2.).abs() < 1e-12);
    assert!((SkinFriction::moist().moisture_factor() - 1.5).abs() < 1e-12);
    // Gerhardt et al.: nylon 0.37 on normally moist skin; the fabric's own value is used.
    assert!((normal.coefficient(Some(0.37), None) - 0.37).abs() < 1e-12);
    // Amontons at the reference pressure; a tenfold pressure lowers it by 10^(n − 1).
    assert!((normal.load_factor(REFERENCE_PRESSURE_PA) - 1.).abs() < 1e-12);
    let tenfold = normal.load_factor(10. * REFERENCE_PRESSURE_PA);
    assert!((tenfold - 10f64.powf(normal.load_exponent - 1.)).abs() < 1e-12);
    assert!(tenfold < 1. && tenfold > 0.5);
    // Held between a half and twice, and off with the exponent at one.
    assert_eq!(normal.load_factor(1e9), 0.5);
    assert_eq!(normal.load_factor(1e-9), 2.);
    let amontons = SkinFriction {
        load_exponent: 1.,
        ..SkinFriction::normal()
    };
    assert_eq!(amontons.load_factor(1e9), 1.);
    assert!(SkinFriction::with_moisture(1.5).validate().is_err());
    assert!(
        SkinFriction {
            load_exponent: 0.2,
            ..SkinFriction::normal()
        }
        .validate()
        .is_err()
    );
}

/// A 12 cm patch lying flat just above a large one-triangle floor at y = 0, its fabric with
/// coefficient `own` on skin.
fn patch(own: Option<f64>) -> (Arc<CompiledGarment>, SurfaceMesh) {
    let mut t = GarmentTemplate::two_panel_demo();
    for f in &mut t.fabrics {
        f.properties.skin_friction = own;
    }
    t.panels.truncate(1);
    t.seams.clear();
    let p = &mut t.panels[0];
    p.pins.clear();
    p.pattern = fashioncraft::model::Pattern {
        width: 0.12,
        height: 0.12,
        nx: 3,
        ny: 3,
    };
    p.placement.rotation_degrees = DVec3::new(90., 0., 0.);
    p.placement.translation = DVec3::new(-0.06, 0.00305, 0.06);
    let floor = SurfaceMesh {
        vertices: vec![
            DVec3::new(-40., 0., -20.),
            DVec3::new(40., 0., -20.),
            DVec3::new(0., 0., 40.),
        ],
        triangles: vec![[0, 1, 2]],
    };
    (Arc::new(t.compile().unwrap()), floor)
}

fn settings(skin: Option<SkinFriction>, gravity: DVec3) -> VbdSettings {
    VbdSettings {
        dt: DT,
        iterations: 64,
        damping: 0.,
        friction: 0.,
        skin,
        gravity,
        ..Default::default()
    }
}

fn mean_vx(s: &State) -> f64 {
    s.v.iter().map(|v| v.x).sum::<f64>() / s.v.len() as f64
}

/// Settle under vertical gravity, tilt gravity by the slope, and measure the mean
/// acceleration along it; `skin_vertices` says whether the floor counts as skin.
fn slope_acceleration(skin: SkinFriction, own: Option<f64>, skin_vertices: usize) -> f64 {
    let (g, floor) = patch(own);
    let mut s = g.initial_state.clone();
    let mut solver = VbdSolver::new(g, Some(&floor), &s).unwrap();
    solver.set_skin_vertices(skin_vertices).unwrap();
    let rest = settings(Some(skin.clone()), DVec3::new(0., -G, 0.));
    for _ in 0..60 {
        solver.step(&mut s, &rest, None).unwrap();
    }
    s.v.fill(DVec3::ZERO);
    let a = SLOPE_DEGREES.to_radians();
    let tilted = settings(Some(skin), DVec3::new(G * a.sin(), -G * a.cos(), 0.));
    let mut samples = vec![];
    for i in 0..48 {
        solver.step(&mut s, &tilted, None).unwrap();
        assert!(s.x.iter().all(|p| p.y > 0.), "never through the floor");
        if i % 12 == 11 {
            samples.push(mean_vx(&s));
        }
    }
    (samples[3] - samples[0]) / (36. * DT)
}

fn expected(mu: f64) -> f64 {
    let a = SLOPE_DEGREES.to_radians();
    (G * (a.sin() - mu * a.cos())).max(0.)
}

#[test]
fn cloth_on_skin_slides_with_the_skin_coefficient() {
    // Amontons, so the analytic block applies whatever the patch's pressure.
    let amontons = |moisture: f64| SkinFriction {
        load_exponent: 1.,
        ..SkinFriction::with_moisture(moisture)
    };
    // Normally moist skin, the textile default 0.46.
    let acc = slope_acceleration(amontons(0.5), None, 3);
    let want = expected(DEFAULT_TEXTILE_FRICTION);
    assert!((acc - want).abs() / want < 0.05, "{acc} vs {want}");
    // The fabric's own 0.2 on skin.
    let acc = slope_acceleration(amontons(0.5), Some(0.2), 3);
    let want = expected(0.2);
    assert!((acc - want).abs() / want < 0.05, "{acc} vs {want}");
    // Wet skin doubles it: 0.92 holds the patch on a 30° slope.
    let acc = slope_acceleration(amontons(1.), None, 3);
    assert!(acc.abs() < 0.05 * G, "wet skin let it slide at {acc}");
    // The floor is not skin: the scene's zero friction, the full slope acceleration.
    let acc = slope_acceleration(amontons(0.5), None, 0);
    let want = expected(0.);
    assert!((acc - want).abs() / want < 0.03, "{acc} vs {want}");
}

#[test]
fn a_light_patch_presses_so_little_that_the_load_law_raises_its_friction() {
    // 0.2 kg/m² of cloth presses about 1.7 Pa, far under the 490 Pa reference: the
    // coefficient is held at twice the quoted value, 0.92, which holds the patch.
    let acc = slope_acceleration(SkinFriction::normal(), None, 3);
    assert!(acc.abs() < 0.05 * G, "slid at {acc}");
}

#[test]
fn skin_settings_round_trip_and_old_documents_read_without_them() {
    let moist = settings(Some(SkinFriction::moist()), DVec3::ZERO);
    let text = serde_json::to_string(&moist).unwrap();
    assert!(text.contains("\"skin\""));
    let back: VbdSettings = serde_json::from_str(&text).unwrap();
    assert_eq!(back, moist);
    let plain: VbdSettings =
        serde_json::from_str(&serde_json::to_string(&settings(None, DVec3::ZERO)).unwrap())
            .unwrap();
    assert!(plain.skin.is_none() && plain.soft_body.is_none());
}
