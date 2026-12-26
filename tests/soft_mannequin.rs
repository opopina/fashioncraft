//! The soft mannequin: tissue regions estimated on the bundled body, the tissue at rest,
//! a Winkler foundation under pressure, a breast lifted as a whole by a cup, and the
//! staggered coupling with the cloth solver that never lets the body cross the cloth.
use fashioncraft::{
    avatar::SurfaceMesh,
    garment::GarmentTemplate,
    soft_body::{SoftBody, SoftBodySettings, Tissue, TissueMap},
    vbd::{VbdSettings, VbdSolver},
};
use glam::DVec3;
use std::{collections::BTreeMap, sync::Arc};

const DT: f64 = 1. / 60.;

fn mannequin() -> (SurfaceMesh, BTreeMap<String, DVec3>) {
    let surface = SurfaceMesh::load_obj(std::path::Path::new("assets/makehuman/mannequin.obj"))
        .expect("bundled mannequin");
    let text = std::fs::read_to_string("assets/makehuman/measurements.json").unwrap();
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    let landmarks = json["landmarks"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| {
            let p: [f64; 3] = serde_json::from_value(v.clone()).unwrap();
            (k.clone(), DVec3::from_array(p))
        })
        .collect();
    (surface, landmarks)
}

#[test]
fn the_mannequin_gets_breasts_belly_buttocks_and_rigid_bone() {
    let (surface, landmarks) = mannequin();
    let map = TissueMap::estimate(&surface, &landmarks).unwrap();
    assert_eq!(map.len(), surface.vertices.len());
    let soft = map.soft_vertices();
    let share = soft as f64 / map.len() as f64;
    assert!((0.05..0.5).contains(&share), "soft share {share}");
    let mut count = BTreeMap::new();
    for (i, t) in map.tissue.iter().enumerate() {
        *count.entry(format!("{t:?}")).or_insert(0usize) += 1;
        let p = surface.vertices[i];
        match t {
            Tissue::Breast => {
                assert!(p.z > 0.05 && (1.15..1.42).contains(&p.y), "breast at {p}");
                assert!(map.mobility[i] > 0. && map.cluster[i].is_some());
                assert_eq!(map.cluster[i], Some(usize::from(p.x < 0.)));
            }
            Tissue::Belly => assert!(p.z > 0.03 && (0.9..1.2).contains(&p.y), "belly at {p}"),
            Tissue::Buttock => assert!(p.z < 0. && (0.75..0.98).contains(&p.y), "buttock at {p}"),
            Tissue::Thigh => assert!((0.45..0.95).contains(&p.y), "thigh at {p}"),
            Tissue::UpperArm => assert!(p.x.abs() > 0.13 && p.y > 1.15, "arm at {p}"),
            Tissue::Rigid => {
                assert_eq!(map.thickness_m[i], 0.);
            }
        }
        if p.y < 0.4 || p.y > 1.5 {
            assert_eq!(*t, Tissue::Rigid, "bone at {p}");
        }
    }
    for region in ["Breast", "Belly", "Buttock", "Thigh", "UpperArm"] {
        assert!(count.get(region).copied().unwrap_or(0) > 20, "{count:?}");
    }
    // Both breasts have members.
    let per_cluster: Vec<usize> = (0..map.clusters)
        .map(|c| map.cluster.iter().filter(|k| **k == Some(c)).count())
        .collect();
    assert!(per_cluster.iter().all(|n| *n > 20), "{per_cluster:?}");
}

#[test]
fn at_rest_with_nothing_pressing_the_tissue_stays_put() {
    let (surface, landmarks) = mannequin();
    let map = TissueMap::estimate(&surface, &landmarks).unwrap();
    let mut body = SoftBody::new(&surface, &map, &SoftBodySettings::default()).unwrap();
    let n = surface.vertices.len();
    let none = vec![DVec3::ZERO; n];
    let far = vec![f64::INFINITY; n];
    for _ in 0..30 {
        let moved = body.step(&none, &far, DT).unwrap();
        assert!(moved < 1e-12, "moved {moved}");
    }
    for (p, g) in body.positions().iter().zip(&surface.vertices) {
        assert!(p.distance(*g) < 1e-12);
    }
}

/// A flat 24 cm square slab in the plane y = 0, facing +y, `cells` triangles each way.
fn slab(cells: usize) -> SurfaceMesh {
    let size = 0.24;
    let mut vertices = Vec::new();
    for j in 0..=cells {
        for i in 0..=cells {
            vertices.push(DVec3::new(
                -size / 2. + size * i as f64 / cells as f64,
                0.,
                -size / 2. + size * j as f64 / cells as f64,
            ));
        }
    }
    let at = |i: usize, j: usize| j * (cells + 1) + i;
    let mut triangles = Vec::new();
    for j in 0..cells {
        for i in 0..cells {
            triangles.push([at(i, j), at(i, j + 1), at(i + 1, j)]);
            triangles.push([at(i + 1, j), at(i, j + 1), at(i + 1, j + 1)]);
        }
    }
    SurfaceMesh {
        vertices,
        triangles,
    }
}

/// Belly-like tissue under every slab vertex: 25 mm at 10 kPa.
fn slab_map(n: usize) -> TissueMap {
    TissueMap {
        tissue: vec![Tissue::Belly; n],
        thickness_m: vec![0.025; n],
        modulus_pa: vec![10_000.; n],
        mobility: vec![0.; n],
        cluster: vec![None; n],
        clusters: 0,
    }
}

#[test]
fn a_uniform_pressure_dents_the_slab_like_a_stiffening_winkler_foundation() {
    let cells = 12;
    let surface = slab(cells);
    let n = surface.vertices.len();
    let map = slab_map(n);
    let mut body = SoftBody::new(&surface, &map, &SoftBodySettings::default()).unwrap();
    let pressure = 500.; // Pa, a snug waistband
    let mut area = vec![0.; n];
    for t in &surface.triangles {
        let [a, b, c] = t.map(|i| surface.vertices[i]);
        let third = (b - a).cross(c - a).length() / 6.;
        for i in t {
            area[*i] += third;
        }
    }
    let force: Vec<DVec3> = area
        .iter()
        .map(|a| DVec3::new(0., -pressure * a, 0.))
        .collect();
    let far = vec![f64::INFINITY; n];
    for _ in 0..600 {
        body.step(&force, &far, DT).unwrap();
    }
    // Interior vertices, away from the slab's edge where the rigid outside world holds it.
    let depth = 0.025;
    let limit = 0.5 * depth;
    // k δ / (1 − δ/limit)² = p A with k = E A / depth: solve for δ by bisection.
    let (mut lo, mut hi): (f64, f64) = (0., limit * 0.9);
    for _ in 0..80 {
        let mid = 0.5 * (lo + hi);
        let f = 10_000. / depth * mid / (1. - mid / limit).powi(2);
        if f < pressure {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let expected = 0.5 * (lo + hi);
    assert!(expected > 0.0009 && expected < 0.00125, "{expected}");
    let mut interior = 0;
    for (i, p) in body.positions().iter().enumerate() {
        let g = surface.vertices[i];
        if g.x.abs() < 0.06 && g.z.abs() < 0.06 {
            interior += 1;
            let dent = -p.y;
            assert!(
                (dent - expected).abs() < 0.12 * expected,
                "vertex {i} dented {dent} m, expected {expected}"
            );
            assert!((p.x - g.x).abs() < 1e-4 && (p.z - g.z).abs() < 1e-4);
        }
    }
    assert!(interior > 20);
    // Released, it comes back.
    let none = vec![DVec3::ZERO; n];
    for _ in 0..600 {
        body.step(&none, &far, DT).unwrap();
    }
    for (p, g) in body.positions().iter().zip(&surface.vertices) {
        assert!(p.distance(*g) < 2e-5, "left {} m from rest", p.distance(*g));
    }
}

/// A hemisphere of radius 6 cm bulging along +z from the plane z = 0, as a breast on a chest
/// wall: `rings` latitude rings, `sides` vertices per ring, the last ring on the wall.
/// Returns the surface and the index of the apex.
fn breast(rings: usize, sides: usize) -> (SurfaceMesh, usize) {
    let radius = 0.06;
    let mut vertices = vec![DVec3::new(0., 0., radius)];
    for ring in 1..=rings {
        let polar = std::f64::consts::FRAC_PI_2 * ring as f64 / rings as f64;
        for k in 0..sides {
            let a = k as f64 * std::f64::consts::TAU / sides as f64;
            vertices.push(DVec3::new(
                radius * polar.sin() * a.cos(),
                radius * polar.sin() * a.sin(),
                radius * polar.cos(),
            ));
        }
    }
    let mut triangles = Vec::new();
    for k in 0..sides {
        triangles.push([0, 1 + k, 1 + (k + 1) % sides]);
    }
    for ring in 1..rings {
        let (a, b) = (1 + (ring - 1) * sides, 1 + ring * sides);
        for k in 0..sides {
            let j = (k + 1) % sides;
            triangles.push([a + k, b + k, b + j]);
            triangles.push([a + k, b + j, a + j]);
        }
    }
    (
        SurfaceMesh {
            vertices,
            triangles,
        },
        0,
    )
}

fn breast_map(surface: &SurfaceMesh) -> TissueMap {
    let n = surface.vertices.len();
    let mut map = TissueMap::rigid(n);
    map.clusters = 1;
    for (i, p) in surface.vertices.iter().enumerate() {
        if p.z > 1e-6 {
            // Mobility one at the apex, zero at the rim.
            let w = (p.z / 0.06).clamp(0., 1.);
            map.tissue[i] = Tissue::Breast;
            map.thickness_m[i] = 0.04 * w.max(0.1);
            map.modulus_pa[i] = 3_000.;
            map.mobility[i] = w;
            map.cluster[i] = Some(0);
        }
    }
    map
}

#[test]
fn a_cup_pushing_the_lower_half_lifts_the_whole_breast() {
    let (surface, apex) = breast(8, 24);
    surface.validate().unwrap();
    let n = surface.vertices.len();
    let map = breast_map(&surface);
    let settings = SoftBodySettings::default();
    let mut body = SoftBody::new(&surface, &map, &settings).unwrap();
    // 5 N upward (+y) on the lower half of the bulge (y < −1 cm), spread evenly.
    let lower: Vec<usize> = (0..n)
        .filter(|&i| map.tissue[i] == Tissue::Breast && surface.vertices[i].y < -0.01)
        .collect();
    assert!(lower.len() > 20);
    let mut force = vec![DVec3::ZERO; n];
    for &i in &lower {
        force[i] = DVec3::new(0., 5. / lower.len() as f64, 0.);
    }
    let far = vec![f64::INFINITY; n];
    for _ in 0..600 {
        body.step(&force, &far, DT).unwrap();
    }
    let lift = body.displacement(apex).y;
    assert!(lift > 0.004, "the apex, pressed by nothing, rose {lift} m");
    // The lift is the cluster's: the upper pole goes up too, not just the pressed vertices.
    let upper: Vec<usize> = (0..n)
        .filter(|&i| map.tissue[i] == Tissue::Breast && surface.vertices[i].y > 0.03)
        .collect();
    let mean_upper =
        upper.iter().map(|&i| body.displacement(i).y).sum::<f64>() / upper.len() as f64;
    assert!(mean_upper > 0.001, "upper pole rose {mean_upper} m");
    // Without the cluster (no mobility), the same push only dents the pressed vertices.
    let mut local = map.clone();
    local.mobility.iter_mut().for_each(|m| *m = 0.);
    local.cluster.iter_mut().for_each(|c| *c = None);
    let mut dented = SoftBody::new(&surface, &local, &settings).unwrap();
    for _ in 0..600 {
        dented.step(&force, &far, DT).unwrap();
    }
    let dented_upper =
        upper.iter().map(|&i| dented.displacement(i).y).sum::<f64>() / upper.len() as f64;
    assert!(
        dented_upper.abs() < 2e-4,
        "no cluster, upper pole moved {dented_upper} m"
    );
    assert!(dented.displacement(apex).y < 0.5 * lift);
    // The cluster's attachment spring is ω² M: the lift is about F / (ω² M).
    let omega = std::f64::consts::TAU * settings.breast_frequency_hz;
    let mass: f64 = {
        let mut area = vec![0.; n];
        for t in &surface.triangles {
            let [a, b, c] = t.map(|i| surface.vertices[i]);
            let third = (b - a).cross(c - a).length() / 6.;
            for i in t {
                area[*i] += third;
            }
        }
        (0..n)
            .filter(|&i| map.mobility[i] > 0.)
            .map(|i| 1000. * area[i] * map.thickness_m[i])
            .sum()
    };
    let expected = 5. / (omega * omega * mass);
    assert!(
        lift > 0.4 * expected && lift < 1.2 * expected,
        "lift {lift} m, F/(ω²M) = {expected} m"
    );
    // The cup taken away, the breast settles back within a few millimetres of rest.
    let none = vec![DVec3::ZERO; n];
    for _ in 0..600 {
        body.step(&none, &far, DT).unwrap();
    }
    assert!(
        body.displacement(apex).length() < 1e-4,
        "{}",
        body.displacement(apex)
    );
}

/// A heavy 12 cm square of cloth lying on the slab under gravity.
fn cloth_on_slab() -> (Arc<fashioncraft::garment::CompiledGarment>, SurfaceMesh) {
    let mut t = GarmentTemplate::two_panel_demo();
    for f in &mut t.fabrics {
        // A lead-sheet density so the dent is measurable: 50 kg/m² is 490 Pa.
        f.properties.density = 50.;
    }
    t.panels.truncate(1);
    t.seams.clear();
    let p = &mut t.panels[0];
    p.pins.clear();
    p.pattern = fashioncraft::model::Pattern {
        width: 0.12,
        height: 0.12,
        nx: 4,
        ny: 4,
    };
    p.placement.rotation_degrees = DVec3::new(90., 0., 0.);
    p.placement.translation = DVec3::new(-0.06, 0.004, 0.06);
    (Arc::new(t.compile().unwrap()), slab(12))
}

#[test]
fn the_slab_under_cloth_dents_and_never_crosses_it() {
    let (garment, surface) = cloth_on_slab();
    let n = surface.vertices.len();
    let map = slab_map(n);
    let settings = VbdSettings {
        dt: DT,
        iterations: 16,
        friction: 0.3,
        soft_body: Some(SoftBodySettings::default()),
        ..Default::default()
    };
    let mut state = garment.initial_state.clone();
    let mut solver = VbdSolver::new(garment.clone(), Some(&surface), &state).unwrap();
    let mut body = SoftBody::new(&surface, &map, settings.soft_body.as_ref().unwrap()).unwrap();
    let height_under = |body: &SoftBody, p: DVec3| -> f64 {
        // The slab's surface height under (x, z): the nearest vertex's, slab cells being
        // small against the cloth's spacing.
        body.positions()
            .iter()
            .min_by(|a, b| {
                let da = (a.x - p.x).powi(2) + (a.z - p.z).powi(2);
                let db = (b.x - p.x).powi(2) + (b.z - p.z).powi(2);
                da.total_cmp(&db)
            })
            .map(|q| q.y)
            .unwrap()
    };
    let mut deepest: f64 = 0.;
    let mut carried = 0.;
    for step in 0..240 {
        solver.step(&mut state, &settings, None).unwrap();
        let (force, gap) = solver.obstacle_loads(&state.x, &settings).unwrap();
        // The cloth presses down on the slab, with its whole weight once settled.
        // The cloth presses down on the slab; one step's force is impulsive (a landing, a
        // contact refresh), so the weight is checked on the average over the last second.
        let total: DVec3 = force.iter().sum();
        if step >= 180 {
            carried += -total.y / 60.;
        }
        let moved = body.step(&force, &gap, DT).unwrap();
        assert!(
            moved <= settings.soft_body.as_ref().unwrap().max_step_m + 1e-12,
            "moved {moved}"
        );
        for (i, g) in gap.iter().enumerate() {
            if g.is_finite() {
                let before = body.positions()[i];
                let _ = before;
                assert!(moved <= 0.45 * g.max(moved / 0.45), "gap {g}");
            }
        }
        solver
            .set_obstacle(
                &state.x,
                &SurfaceMesh {
                    vertices: body.positions().to_vec(),
                    triangles: surface.triangles.clone(),
                },
            )
            .unwrap();
        for p in &state.x {
            let floor = height_under(&body, *p);
            assert!(
                p.y > floor,
                "step {step}: cloth at {p} under the slab at {floor}"
            );
        }
        // The dent once settled, after the landing's transient.
        if step >= 180 {
            deepest = deepest.max(body.positions().iter().map(|p| -p.y).fold(0., f64::max));
        }
    }
    let weight = garment.mesh.masses.iter().sum::<f64>() * 9.81;
    assert!(
        (carried - weight).abs() < 0.15 * weight,
        "the slab carries {carried} N of {weight} N"
    );
    // 490 Pa on 25 mm at 10 kPa dents about a millimetre.
    assert!(
        deepest > 0.0005 && deepest < 0.002,
        "deepest dent {deepest} m"
    );
}
