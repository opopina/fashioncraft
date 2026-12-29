//! The capped stitch energy (#107): a stitch sample's pull is quadratic in its gap up to the cap
//! gap and bounded past it, inside the implicit objective, so a seam that starts far open is
//! drawn shut under a bounded pull while a seam at rest, whose gaps are under the cap, is
//! exactly where it was. Every seam compiles unbounded; a garment is capped on purpose with
//! `CompiledGarment::with_seam_cap`.
use fashioncraft::{
    authoring::{self, Command},
    garment::{
        CompiledGarment, GarmentTemplate,
        seam::{SEAM_CAP_GAP_M, capped_pull, stitch_energy},
        template::{Tack, TackPoint},
    },
    math::Jet,
    vbd::{VbdSettings, VbdSolver},
};
use glam::{DVec2, DVec3};
use std::sync::Arc;

/// The two-panel demo with its right panel moved `apart` metres from the left one's sewn edge,
/// square to it.
fn panels_apart(apart: f64) -> GarmentTemplate {
    let mut t = GarmentTemplate::two_panel_demo();
    t.panels[1].placement.translation = DVec3::new(apart, 1.0, 0.0);
    t.panels[1].placement.rotation_degrees = DVec3::ZERO;
    t
}

/// The garment capped at `cap` metres of gap on every seam but tacks.
fn with_cap(g: &CompiledGarment, cap: f64) -> Arc<CompiledGarment> {
    Arc::new(g.with_seam_cap(cap))
}

fn settings() -> VbdSettings {
    VbdSettings {
        dt: 1. / 120.,
        gravity: DVec3::ZERO,
        ..Default::default()
    }
}

/// Runs `seconds` and returns the fastest any vertex moved, when the seam first closed under
/// 5 mm, the widest gap at the end and the state.
fn run(
    g: Arc<CompiledGarment>,
    seconds: f64,
) -> (f64, Option<f64>, f64, fashioncraft::model::State) {
    let mut s = g.initial_state.clone();
    let mut solver = VbdSolver::new(g.clone(), None, &s).unwrap();
    let settings = settings();
    let (mut fastest, mut closed) = (0.0_f64, None);
    while s.time < seconds {
        solver
            .step(&mut s, &settings, None)
            .unwrap_or_else(|e| panic!("{e} at {:.3} s", s.time));
        fastest = fastest.max(s.v.iter().map(|v| v.length()).fold(0., f64::max));
        if closed.is_none() && g.max_seam_gap(&s.x) < 0.005 {
            closed = Some(s.time);
        }
    }
    (fastest, closed, g.max_seam_gap(&s.x), s)
}

#[test]
fn the_energy_is_quadratic_under_the_cap_and_its_pull_bounded_past_it() {
    let (k, cap) = (300., 0.01);
    let jet = |d: DVec3| {
        stitch_energy(
            [
                Jet::<3>::variable(d.x, 0),
                Jet::<3>::variable(d.y, 1),
                Jet::<3>::variable(d.z, 2),
            ],
            k,
            cap,
        )
    };
    // Under the cap: the quadratic, isotropic Hessian k·I.
    let d = DVec3::new(0.003, -0.004, 0.002);
    let j = jet(d);
    assert!((j.v - 0.5 * k * d.length_squared()).abs() < 1e-12);
    assert!((DVec3::from_array(j.g) - k * d).length() < 1e-9);
    for r in 0..3 {
        for c in 0..3 {
            let want = if r == c { k } else { 0. };
            assert!((j.h[r][c] - want).abs() < 1e-9);
        }
    }
    // Past it: the pull along the gap as capped_pull says, never over 1.5·k·cap, level past
    // twice the cap; the Hessian φ′ along the gap and φ/r across it, semi-definite.
    for d in [
        DVec3::new(0.012, 0., 0.),
        DVec3::new(-0.01, 0.012, 0.009),
        DVec3::new(0.02, 0., 0.),
        DVec3::new(-0.1, 0.25, 0.3),
        DVec3::new(0., 0., 2.),
    ] {
        let j = jet(d);
        let len = d.length();
        let (e, phi, dphi) = capped_pull(len, k, cap);
        assert!((j.v - e).abs() < 1e-9 * e.abs().max(1.));
        let g = DVec3::from_array(j.g);
        assert!(
            (g.length() - phi).abs() < 1e-9,
            "pull {} vs {phi}",
            g.length()
        );
        assert!(phi <= 1.5 * k * cap + 1e-12 && phi >= k * cap);
        if len >= 2. * cap {
            assert!((phi - 1.5 * k * cap).abs() < 1e-12 && dphi == 0.);
        }
        assert!((g.normalize() - d / len).length() < 1e-9);
        let u = d / len;
        for r in 0..3 {
            for c in 0..3 {
                let delta = f64::from(u8::from(r == c));
                let want = dphi * u[r] * u[c] + phi / len * (delta - u[r] * u[c]);
                assert!(
                    (j.h[r][c] - want).abs() < 1e-7,
                    "{r}{c}: {} vs {want}",
                    j.h[r][c]
                );
            }
        }
        for dir in [DVec3::X, DVec3::Y, DVec3::Z, u, DVec3::new(0.3, -0.5, 0.8)] {
            let q: f64 = (0..3)
                .flat_map(|r| (0..3).map(move |c| (r, c)))
                .map(|(r, c)| dir[r] * j.h[r][c] * dir[c])
                .sum();
            assert!(q >= -1e-9, "indefinite along {dir:?}: {q}");
        }
    }
    // Continuous with both derivatives at the cap and at twice the cap.
    for edge in [cap, 2. * cap] {
        let (below, above) = (
            jet(DVec3::new(edge * (1. - 1e-7), 0., 0.)),
            jet(DVec3::new(edge * (1. + 1e-7), 0., 0.)),
        );
        assert!((below.v - above.v).abs() < 1e-6 * above.v);
        assert!(
            (DVec3::from_array(below.g) - DVec3::from_array(above.g)).length() < 1e-5 * k * cap
        );
        for r in 0..3 {
            for c in 0..3 {
                assert!(
                    (below.h[r][c] - above.h[r][c]).abs() < 1e-4 * k,
                    "at {edge}: {r}{c}"
                );
            }
        }
    }
    // An infinite cap is the plain quadratic.
    let far = DVec3::new(0.3, 0.4, 0.);
    let plain = stitch_energy(far.to_array(), k, f64::INFINITY);
    assert_eq!(plain, 0.5 * k * far.length_squared());
}

#[test]
fn the_seam_elements_match_finite_differences_of_the_energy_below_and_above_the_cap() {
    let g = with_cap(&panels_apart(0.035).compile().unwrap(), SEAM_CAP_GAP_M);
    let seam = &g.seams[0];
    assert_eq!(seam.cap_gap_m, SEAM_CAP_GAP_M);
    // Positions with the seam's gaps spread from under the cap to over twice it.
    let mut x = g.initial_state.x.clone();
    for (v, p) in x.iter_mut().enumerate() {
        *p += 0.03
            * DVec3::new(
                (1.7 * v as f64).sin(),
                (2.3 * v as f64).cos(),
                (3.1 * v as f64 + 0.4).sin(),
            );
    }
    let n = x.len();
    let gaps: Vec<f64> = seam
        .samples
        .iter()
        .map(|s| s.point.gap(&x).length())
        .collect();
    assert!(
        gaps.iter().any(|g| *g < seam.cap_gap_m)
            && gaps
                .iter()
                .any(|g| *g > seam.cap_gap_m && *g < 2. * seam.cap_gap_m)
            && gaps.iter().any(|g| *g > 2. * seam.cap_gap_m),
        "{gaps:?}"
    );
    let elements = seam.elements(&x);
    assert!((elements.iter().map(|e| e.energy).sum::<f64>() - seam.energy(&x)).abs() < 1e-12);
    // The assembled gradient against central differences of the energy.
    let mut gradient = vec![DVec3::ZERO; n];
    for e in &elements {
        for (i, &dof) in e.dofs.iter().enumerate() {
            gradient[dof / 3][dof % 3] += e.gradient[i];
        }
    }
    let h = 1e-7;
    for v in 0..n {
        for k in 0..3 {
            let mut plus = x.clone();
            plus[v][k] += h;
            let mut minus = x.clone();
            minus[v][k] -= h;
            let fd = (seam.energy(&plus) - seam.energy(&minus)) / (2. * h);
            assert!(
                (fd - gradient[v][k]).abs() < 1e-6 * gradient[v][k].abs().max(1.),
                "vertex {v} axis {k}: {fd} vs {}",
                gradient[v][k]
            );
        }
    }
    // Every sample pulls with at most 1.5·k·w·cap on its gap.
    for (s, e) in seam.samples.iter().zip(&elements) {
        let coefficient = seam.stiffness * s.weight_m;
        for (i, (_, a)) in s.point.terms.iter().enumerate() {
            let pull = DVec3::new(
                e.gradient[3 * i],
                e.gradient[3 * i + 1],
                e.gradient[3 * i + 2],
            );
            assert!(pull.length() <= 1.5 * coefficient * seam.cap_gap_m * a.abs() * (1. + 1e-9));
        }
    }
    // The Hessian against second differences along random directions, and semi-definite.
    for seed in 0..6 {
        let dir: Vec<DVec3> = (0..n)
            .map(|v| {
                let t = (seed * 97 + v) as f64;
                DVec3::new((1.3 * t).sin(), (0.7 * t).cos(), (2.1 * t + 0.5).sin())
            })
            .collect();
        let quadratic: f64 = elements
            .iter()
            .map(|e| {
                let m = e.dofs.len();
                let u: Vec<f64> = e.dofs.iter().map(|&d| dir[d / 3][d % 3]).collect();
                (0..m)
                    .flat_map(|i| (0..m).map(move |j| (i, j)))
                    .map(|(i, j)| u[i] * e.hessian[i * m + j] * u[j])
                    .sum::<f64>()
            })
            .sum();
        let h = 1e-5;
        let shifted = |s: f64| -> f64 {
            let y: Vec<DVec3> = x.iter().zip(&dir).map(|(p, d)| *p + *d * s).collect();
            seam.energy(&y)
        };
        let fd = (shifted(h) - 2. * shifted(0.) + shifted(-h)) / (h * h);
        assert!(
            (fd - quadratic).abs() < 1e-4 * quadratic.abs().max(1.),
            "direction {seed}: {fd} vs {quadratic}"
        );
        assert!(
            quadratic >= -1e-9,
            "direction {seed}: indefinite {quadratic}"
        );
    }
}

#[test]
fn a_seam_forty_centimetres_open_closes_under_a_bounded_pull() {
    let plain = Arc::new(panels_apart(0.4).compile().unwrap());
    assert!(
        plain.seams[0].cap_gap_m.is_infinite(),
        "unbounded as compiled"
    );
    let g = with_cap(&plain, SEAM_CAP_GAP_M);
    let open = g.max_seam_gap(&g.initial_state.x);
    assert!(open > 0.39, "the seam starts {open:.3} m open");
    let seam = &g.seams[0];
    // The whole seam's pull is bounded by the sum of its samples' bounds, 1.5·k·w·cap each.
    let pull: f64 = seam
        .samples
        .iter()
        .map(|s| 1.5 * seam.stiffness * s.weight_m * seam.cap_gap_m)
        .sum();
    let right = &g.panels[1];
    let mass: f64 = right.vertices.clone().map(|v| g.mesh.masses[v]).sum();
    // A free piece pulled that hard over that distance would reach this speed at the most.
    let bound = (2. * pull * open / mass).sqrt();
    let (capped_peak, capped_closed, capped_gap, _) = run(g.clone(), 1.5);
    let (plain_peak, plain_closed, plain_gap, _) = run(plain.clone(), 1.5);
    let (tight_peak, tight_closed, _, _) = run(with_cap(&plain, 0.01), 1.5);
    eprintln!(
        "pull cap {pull:.1} N on {mass:.3} kg, speed bound {bound:.2} m/s; capped at \
         {SEAM_CAP_GAP_M} m: peak {capped_peak:.2} m/s, closed at {capped_closed:?} s, {:.1} mm \
         at the end; at 1 cm: peak {tight_peak:.2} m/s, closed at {tight_closed:?} s; plain: \
         peak {plain_peak:.2} m/s, closed at {plain_closed:?} s, {:.1} mm at the end",
        capped_gap * 1000.,
        plain_gap * 1000.
    );
    // The bound is a rigid piece's; a corner of the cloth can briefly move faster than the
    // piece as a whole (measured 46.8 against 47.4 m/s at 3 cm on 29 December 2026).
    assert!(
        capped_peak <= 1.1 * bound,
        "capped peak {capped_peak} m/s over the bound {bound}"
    );
    assert!(
        capped_peak < plain_peak,
        "the cap slows the closing: {capped_peak} vs {plain_peak}"
    );
    // A tight cap halves it: measured 25.8 against 51.6 m/s at 1 cm on 29 December 2026 (no
    // gravity, nothing to stop a 48 g piece but the solver's own damping).
    assert!(
        tight_peak < 0.7 * plain_peak,
        "a 1 cm cap should slow the closing well: {tight_peak} vs {plain_peak} m/s"
    );
    assert!(
        capped_closed.is_some() && tight_closed.is_some(),
        "the capped seams close"
    );
    assert!(capped_gap < 0.005 && plain_gap < 0.005, "both end shut");
}

#[test]
fn a_seam_at_rest_under_the_cap_is_exactly_where_it_was() {
    // Settle the demo unbounded, then go on from that state with and without the cap: every
    // gap is under the cap, so the two objectives are the same function and the steps agree
    // bit for bit.
    let plain = Arc::new(panels_apart(0.08).compile().unwrap());
    let g = with_cap(&plain, SEAM_CAP_GAP_M);
    let (_, _, gap, rested) = run(plain.clone(), 2.0);
    assert!(gap < SEAM_CAP_GAP_M, "at rest the seam is {gap:.4} m open");
    let settings = settings();
    let mut a = rested.clone();
    let mut b = rested.clone();
    let mut capped = VbdSolver::new(g.clone(), None, &a).unwrap();
    let mut uncapped = VbdSolver::new(plain.clone(), None, &b).unwrap();
    for _ in 0..30 {
        capped.step(&mut a, &settings, None).unwrap();
        uncapped.step(&mut b, &settings, None).unwrap();
        assert!(g.max_seam_gap(&a.x) < SEAM_CAP_GAP_M);
    }
    for (p, q) in a.x.iter().zip(&b.x) {
        assert_eq!(
            p.to_array().map(f64::to_bits),
            q.to_array().map(f64::to_bits)
        );
    }
}

#[test]
fn seams_compile_unbounded_and_tacks_stay_so_when_a_garment_is_capped() {
    let t = panels_apart(0.08);
    let tack = Tack {
        id: "baste".into(),
        a: TackPoint {
            panel: t.panels[0].id.clone(),
            uv: DVec2::new(0.1, 0.05),
        },
        b: TackPoint {
            panel: t.panels[1].id.clone(),
            uv: DVec2::new(0.1, 0.05),
        },
    };
    let tacked = authoring::apply(&t, Command::AddTack { tack })
        .unwrap()
        .template;
    let g = tacked.compile().unwrap();
    assert!(
        g.seams.iter().all(|s| s.cap_gap_m.is_infinite()),
        "unbounded as compiled"
    );
    let capped = g.with_seam_cap(SEAM_CAP_GAP_M);
    for s in &capped.seams {
        if s.id.starts_with("tack:") {
            assert!(
                s.cap_gap_m.is_infinite(),
                "{}: a tack holds whatever pulls",
                s.id
            );
        } else {
            assert_eq!(s.cap_gap_m, SEAM_CAP_GAP_M, "{}", s.id);
        }
    }
    // The capped garment is the same mesh and seams, so a running solver takes it.
    let mut solver = VbdSolver::new(Arc::new(g.clone()), None, &g.initial_state).unwrap();
    solver.set_garment(Arc::new(capped)).unwrap();
}
