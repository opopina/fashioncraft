//! Coat tailoring in GarmentSpec: notched and peaked lapels cut on the fronts and folded back
//! along a roll line, single- and double-breasted overlaps buttoned by tacks, an upper collar
//! sewn exactly to the gorges and the back neckline, welt pockets and a waist belt. A trench
//! coat, a blazer and a peacoat are compiled and audited on the 1.75 m mannequin and on the
//! mannequin reshaped to 1.61 m, start clear of both, and the trench coat is draped briefly on
//! the CPU. Everything here runs on the CPU.
use fashioncraft::{
    avatar::{SurfaceMesh, diagnostics::check_vbd_initialization},
    avatar_shape::{BodyMeasurements, measure, reshape},
    fitting::FittingProject,
    garment::{
        CompiledGarment, GarmentTemplate, arrangement::load_sidecar, presets::GarmentKind,
        seam::audit, template::FASTEN_PREFIX, trims::TrimKind,
    },
    garment_spec::{
        self, Body, Collar, FrontOpening, GarmentSpec, Kind, LapelStyle, Length, Pockets,
    },
    vbd::{VbdSettings, VbdSolver},
};
use glam::{DVec2, DVec3};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::PathBuf, sync::Arc};

type Avatar = (SurfaceMesh, BTreeMap<String, DVec3>);

fn mannequin_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/makehuman/mannequin.obj")
}

fn mannequin() -> Avatar {
    let path = mannequin_path();
    let joints = load_sidecar(&path)
        .unwrap()
        .unwrap()
        .landmarks
        .into_iter()
        .map(|l| (l.id, l.position_m))
        .collect();
    (SurfaceMesh::load_obj(&path).unwrap(), joints)
}

/// The mannequin reshaped to a 1.61 m woman's proportions, as the library's first avatar.
fn petite() -> Avatar {
    let (surface, joints) = mannequin();
    let now = measure(&surface, &joints).unwrap();
    reshape(
        &surface,
        &joints,
        &BodyMeasurements {
            height_m: 1.61,
            bust_m: now.bust_m - 0.02,
            waist_m: now.waist_m - 0.03,
            hip_m: now.hip_m,
            arm_m: now.arm_m - 0.05,
            inseam_m: now.inseam_m * 1.61 / 1.75,
        },
    )
    .unwrap()
}

fn spec(v: Value) -> GarmentSpec {
    serde_json::from_value(v).unwrap()
}

/// (a) a trench coat: double-breasted, notched lapels, a belt, welt pockets.
fn trench() -> Value {
    json!({"kind": "trench", "front_opening": "double_breasted", "collar": "lapel",
           "lapel": "notched", "belt": true, "pockets": "welt"})
}

/// (b) a blazer: single-breasted, peaked lapels, welt pockets, to the hip.
fn blazer() -> Value {
    json!({"kind": "blazer", "length": "hip", "front_opening": "single_breasted",
           "collar": "lapel", "lapel": "peaked", "pockets": "welt"})
}

/// (c) a peacoat: double-breasted.
fn peacoat() -> Value {
    json!({"kind": "peacoat", "front_opening": "double_breasted"})
}

fn build(v: &Value, avatar: &Avatar) -> garment_spec::Compiled {
    let body = Body::measure(&avatar.0, &avatar.1).unwrap();
    garment_spec::compile(&spec(v.clone()), &body, Some(&avatar.0.vertices))
        .unwrap_or_else(|e| panic!("{v}: {e}"))
}

fn compile_error(v: Value) -> String {
    let avatar = mannequin();
    let body = Body::measure(&avatar.0, &avatar.1).unwrap();
    match serde_json::from_value::<GarmentSpec>(v.clone()) {
        Err(e) => e.to_string(),
        Ok(s) => garment_spec::compile(&s, &body, None)
            .err()
            .unwrap_or_default(),
    }
}

/// The sewing audit is valid and every seam not allowed to ease joins equal lengths along
/// every span.
fn sewn_cleanly(t: &GarmentTemplate, what: &str) {
    let report = audit::report(t).unwrap();
    assert!(
        report.valid,
        "{what}: {}",
        serde_json::to_string(&report.seams).unwrap()
    );
    for s in &report.seams {
        assert!(s.errors.is_empty(), "{what}: {} {:?}", s.seam_id, s.errors);
        if !s.allow_ease {
            assert!(
                s.intervals.iter().all(|i| !i.requires_easing),
                "{what}: {} would need easing",
                s.seam_id
            );
        }
    }
}

/// A seam of the audit that must join exactly equal lengths, not eased.
fn exact(report: &audit::SewingAudit, id: &str, what: &str) -> [f64; 2] {
    let s = report
        .seams
        .iter()
        .find(|s| s.seam_id == id)
        .unwrap_or_else(|| panic!("{what}: no seam {id}"));
    assert!(!s.allow_ease, "{what}: {id} is eased");
    let [a, b] = s.lengths_m.unwrap();
    assert!(
        (a - b).abs() <= 1e-8 * a.max(b),
        "{what}: {id} joins {a} and {b} m"
    );
    [a, b]
}

/// Says which pieces an initialization error's faces belong to.
fn whose(garment: &CompiledGarment, e: &str) -> String {
    let faces: Vec<usize> = e
        .split(|c: char| !c.is_ascii_digit())
        .filter_map(|w| w.parse().ok())
        .collect();
    let names: Vec<String> = faces
        .iter()
        .map(|f| {
            garment
                .panels
                .iter()
                .find(|p| p.triangles.contains(f))
                .map_or("the avatar".to_owned(), |p| p.id.clone())
        })
        .collect();
    format!("{e} ({})", names.join(", "))
}

/// The point of the triangle `t` closest to `p`.
fn closest_on_triangle(p: DVec3, [a, b, c]: [DVec3; 3]) -> DVec3 {
    // Ericson, Real-Time Collision Detection, 5.1.5.
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0. && d2 <= 0. {
        return a;
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0. && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0. && d1 >= 0. && d3 <= 0. {
        return a + ab * (d1 / (d1 - d3));
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0. && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0. && d2 >= 0. && d6 <= 0. {
        return a + ac * (d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0. && (d4 - d3) >= 0. && (d5 - d6) >= 0. {
        return b + (c - b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6)));
    }
    let denom = 1. / (va + vb + vc);
    a + ab * (vb * denom) + ac * (vc * denom)
}

/// The least distance between the surfaces of two panels as they start (each vertex of
/// either to each triangle of the other).
fn panel_gap(g: &CompiledGarment, x: &[DVec3], a: &str, b: &str) -> f64 {
    let range = |id: &str| g.panels.iter().find(|p| p.id == id).unwrap();
    let one_way = |from: &str, to: &str| {
        let (f, t) = (range(from), range(to));
        let tris: Vec<[DVec3; 3]> = g.mesh.triangles[t.triangles.clone()]
            .iter()
            .map(|tri| tri.vertices.map(|v| x[v]))
            .collect();
        f.vertices
            .clone()
            .flat_map(|v| {
                tris.iter()
                    .map(move |tri| x[v].distance(closest_on_triangle(x[v], *tri)))
            })
            .fold(f64::INFINITY, f64::min)
    };
    one_way(a, b).min(one_way(b, a))
}

/// Where a material point of a panel is, from its compiled mesh.
fn at(g: &CompiledGarment, x: &[DVec3], panel: &str, uv: DVec2) -> DVec3 {
    g.material_point(panel, uv)
        .unwrap_or_else(|| panic!("{panel} has no point {uv}"))
        .iter()
        .map(|(v, w)| x[*v] * *w)
        .sum()
}

/// The start of a panel's outline segment, in its material coordinates.
fn corner(t: &GarmentTemplate, panel: &str, edge: &str) -> DVec2 {
    let p = t.panels.iter().find(|p| p.id == panel).unwrap();
    let poly = p.polygon.as_ref().unwrap();
    let i = poly
        .edges
        .iter()
        .position(|e| e == edge)
        .unwrap_or_else(|| panic!("{panel} has no {edge}"));
    poly.points[i]
}

#[test]
fn trench_blazer_and_peacoat_fill_in_their_tailoring() {
    let t = spec(json!({"kind": "trench"}));
    assert_eq!(t.kind, Kind::Jacket);
    assert_eq!(t.front_opening, Some(FrontOpening::DoubleBreasted));
    assert_eq!(t.collar, Some(Collar::Lapel));
    assert_eq!(t.lapel, Some(LapelStyle::Notched));
    assert_eq!(t.belt, Some(true));
    assert_eq!(t.pockets, Some(Pockets::Welt));
    assert_eq!(t.length, Some(Length::Knee));
    let p = spec(json!({"kind": "peacoat"}));
    assert_eq!(p.front_opening, Some(FrontOpening::DoubleBreasted));
    assert_eq!(p.collar, Some(Collar::Lapel));
    assert_eq!(p.fabric.as_deref(), Some("wool"));
    assert_eq!(p.belt, None);
    let b = spec(json!({"kind": "blazer"}));
    assert_eq!(b.front_opening, Some(FrontOpening::SingleBreasted));
    assert_eq!(b.collar, Some(Collar::Lapel));
    // As before tailoring, a blazer is knee length unless the spec says otherwise.
    assert_eq!(b.length, Some(Length::Knee));
    // What the spec says wins: a trench without its belt, peaked lapels.
    let plain = spec(json!({"kind": "trench", "belt": false, "lapel": "peaked"}));
    assert_eq!(
        (plain.belt, plain.lapel),
        (Some(false), Some(LapelStyle::Peaked))
    );
    // Written back under the canonical kind and read back the same.
    let back = serde_json::to_value(&t).unwrap();
    assert_eq!(back["kind"], "jacket");
    assert_eq!(back["lapel"], "notched");
    assert_eq!(back["belt"], true);
    assert_eq!(spec(back), t);
    // A coat is still zipped, with neither lapels nor a belt written back.
    let coat = serde_json::to_value(spec(json!({"kind": "coat"}))).unwrap();
    assert!(coat.get("lapel").is_none() && coat.get("belt").is_none());
    assert_eq!(coat["front_opening"], "zip");
}

#[test]
fn tailoring_is_refused_where_it_is_not_built() {
    for (v, says) in [
        (json!({"kind": "dress", "lapel": "notched"}), "lapel"),
        (json!({"kind": "trousers", "belt": true}), "belt"),
        (json!({"kind": "trousers", "pockets": "welt"}), "reserved"),
        (
            json!({"kind": "jumpsuit", "front_opening": "double_breasted"}),
            "jackets and coats",
        ),
        (
            json!({"kind": "cape", "collar": "lapel", "front_opening": "single_breasted"}),
            "reserved",
        ),
        (json!({"kind": "jacket", "collar": "lapel"}), "reserved"),
        (
            json!({"kind": "jacket", "front_opening": "single_breasted"}),
            "collar lapel",
        ),
        (
            json!({"kind": "trench", "sleeve_style": "raglan"}),
            "raglan",
        ),
        (json!({"kind": "peacoat", "hem_band": "rib"}), "hem_band"),
    ] {
        let e = compile_error(v.clone());
        assert!(e.contains(says), "{v}: {e}");
    }
}

/// Each coat compiles on both avatars, is sewn cleanly (the upper collar to the gorges and
/// the back neckline, the welts to their stitching lines and the belt's ends exactly), has
/// its folds, buttons fastened by tacks and layers, and starts clear: no initial OGC
/// intersection, the over front at least 8 mm outside the under front, the welts and the belt
/// outside the fronts, and nothing within 8 mm of the avatar.
#[test]
fn coats_compile_sew_and_start_clear_on_both_avatars() {
    let cases: [(&str, Value, usize, bool, bool); 3] = [
        ("trench", trench(), 6, true, true),
        ("blazer", blazer(), 2, false, true),
        ("peacoat", peacoat(), 6, false, false),
    ];
    for (name, avatar) in [("mannequin", mannequin()), ("petite", petite())] {
        let collider =
            fashioncraft::avatar::MeshCollider::new(Arc::new(avatar.0.clone()), 1.).unwrap();
        for (id, v, buttons, belted, welts) in &cases {
            let what = format!("{id} on the {name}");
            let built = build(v, &avatar);
            let t = &built.template;
            sewn_cleanly(t, &what);
            let report = audit::report(t).unwrap();
            let [gorges, collar] = exact(&report, "collar-upper-attach", &what);
            assert!(gorges > 0.15 && collar > 0.15, "{what}: {gorges}");
            if *welts {
                for side in ["right", "left"] {
                    exact(&report, &format!("welt-{side}-stitch"), &what);
                }
            } else {
                assert!(!t.panels.iter().any(|p| p.id.starts_with("welt")), "{what}");
            }
            if *belted {
                exact(&report, "belt-closing", &what);
                for loop_id in ["belt-loop-back", "belt-loop-right", "belt-loop-left"] {
                    assert!(t.tacks.iter().any(|k| k.id == loop_id), "{what}: {loop_id}");
                }
            } else {
                assert!(!t.panels.iter().any(|p| p.id == "belt"), "{what}");
            }
            // The roll lines fold the lapels and the collar's fall outward.
            for panel in ["bodice-front-right", "bodice-front-left", "collar-upper"] {
                let fold = t
                    .line_folds
                    .iter()
                    .find(|f| f.panel == panel && f.line == "roll-line")
                    .unwrap_or_else(|| panic!("{what}: no fold on {panel}"));
                assert!(fold.angle > 300. && fold.angle < 360., "{what}: {fold:?}");
            }
            // Buttons and buttonholes, each pair fastened by a tack.
            let count = |k: fn(&TrimKind) -> bool| t.trims.iter().filter(|z| k(&z.kind)).count();
            assert_eq!(
                count(|k| matches!(k, TrimKind::Button { .. })),
                *buttons,
                "{what}"
            );
            assert_eq!(
                count(|k| matches!(k, TrimKind::Buttonhole { .. })),
                *buttons,
                "{what}"
            );
            for z in &t.trims {
                z.validate().unwrap();
            }
            // Each at its centre and round its rim, all unfastened together.
            let fastened = t
                .tacks
                .iter()
                .filter(|k| k.id.starts_with(FASTEN_PREFIX))
                .count();
            assert_eq!(fastened, 5 * *buttons, "{what}");
            for z in t
                .trims
                .iter()
                .filter(|z| matches!(z.kind, TrimKind::Button { .. }))
            {
                assert!(
                    t.tacks
                        .iter()
                        .any(|k| k.id.starts_with(&format!("{FASTEN_PREFIX}{}:", z.id))
                            && !k.id.contains(":rim")),
                    "{what}: {} is not fastened",
                    z.id
                );
            }
            // Layers: the over front over the under front, the belt over both.
            let layer = |p: &str| t.panel_layers.get(p).copied().unwrap_or(0);
            assert_eq!(layer("bodice-front-right"), 1, "{what}");
            assert_eq!(layer("bodice-front-left"), 0, "{what}");
            if *belted {
                assert_eq!(layer("belt"), 2, "{what}");
            }
            if *welts {
                assert_eq!(layer("welt-right"), 2, "{what}");
                assert_eq!(layer("welt-left"), 1, "{what}");
            }
            // No front is sewn shut at the centre and no zipper is drawn.
            assert!(!t.seams.iter().any(|s| s.id == "front-center"), "{what}");
            assert!(
                !t.trims
                    .iter()
                    .any(|z| matches!(z.kind, TrimKind::Zipper { .. })),
                "{what}"
            );
            // It starts clear.
            let garment = Arc::new(t.compile().unwrap());
            let x = &garment.initial_state.x;
            check_vbd_initialization(garment.clone(), &avatar.0, &garment.initial_state)
                .unwrap_or_else(|e| panic!("{what}: {}", whose(&garment, &e)));
            let over = panel_gap(&garment, x, "bodice-front-right", "bodice-front-left");
            assert!(over >= 0.008, "{what}: the fronts start {over:.4} m apart");
            for side in ["right", "left"] {
                if *welts {
                    let host = format!("bodice-front-{side}");
                    let gap = panel_gap(&garment, x, &format!("welt-{side}"), &host);
                    assert!(gap >= 0.006, "{what}: welt-{side} starts {gap:.4} m out");
                }
                if *belted {
                    let host = format!("bodice-front-{side}");
                    let gap = panel_gap(&garment, x, "belt", &host);
                    assert!(
                        gap >= 0.008,
                        "{what}: the belt starts {gap:.4} m from {host}"
                    );
                }
            }
            let closest = x
                .iter()
                .map(|p| collider.signed_distance(*p))
                .fold(f64::INFINITY, f64::min);
            assert!(
                closest >= 0.008,
                "{what}: cloth starts {closest:.4} m from the body"
            );
        }
    }
}

/// The trench coat draped on the CPU for 0.45 simulated seconds, as the spec bench drapes
/// (the window's scene, collider and settings): the over front's lapel has turned out over
/// the chest, the buttons' tacks hold the double-breasted overlap closed, the belt and the
/// rest of the coat stay out of the body, and every position is finite.
#[test]
fn a_trench_coat_folds_its_lapels_and_holds_its_overlap_on_the_cpu() {
    let avatar = mannequin();
    let t = build(&trench(), &avatar).template;
    let mut project = FittingProject::basic(GarmentKind::Tshirt, 2, mannequin_path());
    project.template = t.clone();
    let scene = project.compile().unwrap();
    let garment = scene.garment.clone();
    let mut state = scene.state.clone();
    let mut solver =
        VbdSolver::new(garment.clone(), Some(&scene.collider.surface), &state).unwrap();
    let settings = VbdSettings {
        dt: 1. / 120.,
        iterations: 24,
        friction: 0.3,
        ..Default::default()
    };
    // The over front's lapel: its point, the roll line's ends (the break point and where the
    // gorge meets it), and a point of the chest 6 cm in from the roll line's middle.
    let front = "bodice-front-right";
    let (b, g, p) = (
        corner(&t, front, "lapel-edge-right"),
        corner(&t, front, "gorge-right"),
        corner(&t, front, "lapel-top-right"),
    );
    let dir = (g - b).normalize();
    // Toward the chest (+x) from the roll line, in the front's material coordinates.
    let inward = DVec2::new(-dir.y, dir.x);
    let chest = (b + g) / 2. + inward * 0.06;
    let range = garment.panels.iter().find(|r| r.id == front).unwrap();
    // The front's triangles on the chest's side of the roll line, 2 cm or more from it.
    let body_side: Vec<[usize; 3]> = garment.mesh.triangles[range.triangles.clone()]
        .iter()
        .map(|t| t.vertices)
        .filter(|t| {
            t.iter()
                .all(|v| (garment.mesh.uv[*v] - b).dot(inward) > 0.02)
        })
        .collect();
    // The lapel's opening angle about the roll line, degrees (180 flat, 30 folded to rest),
    // and how far its point lies outside the chest under it: from the nearest point of the
    // chest's triangles, along their normal turned away from the body (positive: the lapel lies
    // over the front, turned out; negative: under it, turned in).
    let fold = |x: &[DVec3]| {
        let (bw, gw, pw, mw) = (
            at(&garment, x, front, b),
            at(&garment, x, front, g),
            at(&garment, x, front, p),
            at(&garment, x, front, chest),
        );
        let u = (gw - bw).normalize();
        let (vm, vp) = ((mw - bw).reject_from(u), (pw - bw).reject_from(u));
        let angle = vm.angle_between(vp).to_degrees();
        let (tri, under) = body_side
            .iter()
            .map(|t| {
                let tri = t.map(|v| x[v]);
                (tri, closest_on_triangle(pw, tri))
            })
            .min_by(|a, c| a.1.distance(pw).total_cmp(&c.1.distance(pw)))
            .unwrap();
        let mut normal = (tri[1] - tri[0]).cross(tri[2] - tri[0]).normalize();
        let sd = |q: DVec3| scene.collider.signed_distance(q);
        if sd(under + normal * 0.01) < sd(under - normal * 0.01) {
            normal = -normal;
        }
        (angle, (pw - under).dot(normal))
    };
    let (start_angle, _) = fold(&state.x);
    assert!(start_angle > 170., "the lapel starts at {start_angle:.0}°");
    while state.time < 0.45 {
        solver.step(&mut state, &settings, None).unwrap();
    }
    assert!(state.x.iter().chain(&state.v).all(|q| q.is_finite()));
    let (angle, outside) = fold(&state.x);
    eprintln!(
        "trench at {:.2} s: lapel {start_angle:.0}° -> {angle:.0}°, point {:.1} mm over the chest",
        state.time,
        outside * 1000.
    );
    assert!(
        angle < 120. && outside > 0.,
        "the lapel opened to {angle:.0}° (from {start_angle:.0}°), its point {outside:.3} m \
         further out than the chest under it"
    );
    // The fastened buttons hold the overlap closed: every tack of every button, from 12.7 mm
    // apart at the start, within twice the contact radius (3 mm) of each other.
    let fastened: Vec<_> = garment
        .seams
        .iter()
        .filter(|s| s.id.starts_with(&format!("tack:{FASTEN_PREFIX}")))
        .collect();
    assert_eq!(fastened.len(), 6 * 5);
    for s in fastened {
        let (from, to) = (s.max_gap(&scene.state.x), s.max_gap(&state.x));
        eprintln!("{}: {:.1} -> {:.1} mm", s.id, from * 1000., to * 1000.);
        assert!(
            from > 0.008 && to < 0.006,
            "{} went from {:.1} to {:.1} mm open",
            s.id,
            from * 1000.,
            to * 1000.
        );
    }
    // Nothing went inside the body, the belt included.
    let inside: Vec<&str> = garment
        .panels
        .iter()
        .filter(|p| {
            p.vertices
                .clone()
                .any(|v| scene.collider.signed_distance(state.x[v]) < 0.)
        })
        .map(|p| p.id.as_str())
        .collect();
    assert!(inside.is_empty(), "inside the body: {inside:?}");
    let belt = garment.panels.iter().find(|p| p.id == "belt").unwrap();
    let lowest = belt
        .vertices
        .clone()
        .map(|v| scene.collider.signed_distance(state.x[v]))
        .fold(f64::INFINITY, f64::min);
    eprintln!(
        "the belt's nearest point is {:.1} mm from the body",
        lowest * 1000.
    );
    assert!(lowest > 0., "the belt is {lowest:.4} m from the body");
}
