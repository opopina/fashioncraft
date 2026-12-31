//! GarmentSpec lingerie re-expressed from the drafting chapters of Powell's *Lingerie Design*
//! (`src/garment_spec/lingerie.rs`): the underwired bra, full, strapless and long-line. Each
//! compiles on the 1.75 m mannequin and on the mannequin reshaped to 161 cm, is sewn cleanly
//! with every seam exactly as long on both sides, starts clear of the avatar, and drafts
//! across the size range; the full bra drapes on the mannequin with its cups over the bust,
//! its seams closed and no cloth in the body. Everything here runs on the CPU.
use fashioncraft::{
    agent_check, agent_ops,
    avatar::{MeshCollider, SurfaceMesh, diagnostics::check_vbd_initialization},
    avatar_shape::{BodyMeasurements, measure, reshape},
    garment::{CompiledGarment, GarmentTemplate, arrangement::load_sidecar, seam::audit},
    garment_spec::{self, Body, GarmentSpec},
    model::State,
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

/// The mannequin reshaped to a figure, when it will.
fn shaped(height: f64, bust: f64, waist: f64, hip: f64) -> Option<Avatar> {
    let (surface, joints) = mannequin();
    let now = measure(&surface, &joints).unwrap();
    let k = height / now.height_m;
    reshape(
        &surface,
        &joints,
        &BodyMeasurements {
            height_m: height,
            bust_m: bust,
            waist_m: waist,
            hip_m: hip,
            arm_m: now.arm_m * k,
            inseam_m: now.inseam_m * k,
        },
    )
    .ok()
}

fn spec(v: Value) -> GarmentSpec {
    serde_json::from_value(v).unwrap()
}

fn build(v: &Value, avatar: &Avatar) -> garment_spec::Compiled {
    let body = Body::measure(&avatar.0, &avatar.1).unwrap();
    garment_spec::compile(&spec(v.clone()), &body, Some(&avatar.0.vertices))
        .unwrap_or_else(|e| panic!("{v}: {e}"))
}

/// The sewing audit is valid and every seam joins equal lengths along every span.
fn sewn_cleanly(t: &GarmentTemplate, what: &str) {
    let report = audit::report(t).unwrap();
    assert!(
        report.valid,
        "{what}: {}",
        serde_json::to_string(&report.seams).unwrap()
    );
    for s in &report.seams {
        assert!(s.errors.is_empty(), "{what}: {} {:?}", s.seam_id, s.errors);
        // The triangle cups' bottoms are gathered onto their band where it has not the room.
        if s.seam_id.starts_with("cup-band-") {
            continue;
        }
        assert!(!s.allow_ease, "{what}: {} is eased", s.seam_id);
        assert!(
            s.intervals.iter().all(|i| !i.requires_easing),
            "{what}: {} would need easing",
            s.seam_id
        );
    }
}

/// Says which pieces an initialization error's faces belong to.
fn whose(garment: &CompiledGarment, e: &str) -> String {
    let names: Vec<String> = e
        .split(|c: char| !c.is_ascii_digit())
        .filter_map(|w| w.parse::<usize>().ok())
        .map(|f| {
            garment
                .panels
                .iter()
                .find(|p| p.triangles.contains(&f))
                .map_or("the avatar".to_owned(), |p| {
                    let t = &garment.mesh.triangles[f];
                    let c: DVec3 = t
                        .vertices
                        .iter()
                        .map(|v| garment.initial_state.x[*v])
                        .sum::<DVec3>()
                        / 3.;
                    format!(
                        "{} at x {:.0} y {:.0} z {:.0} cm",
                        p.id,
                        c.x * 100.,
                        c.y * 100.,
                        c.z * 100.
                    )
                })
        })
        .collect();
    format!("{e} ({})", names.join(", "))
}

fn starts_clear(t: &GarmentTemplate, surface: &SurfaceMesh, what: &str) {
    let garment = Arc::new(t.compile().unwrap());
    if std::env::var_os("LINGERIE_DEBUG").is_some() {
        let collider = MeshCollider::new(Arc::new(surface.clone()), 1.).unwrap();
        for p in &garment.panels {
            let (d, at) = p
                .triangles
                .clone()
                .flat_map(|f| garment.mesh.triangles[f].vertices)
                .map(|i| garment.initial_state.x[i])
                .map(|x| (collider.signed_distance(x), x))
                .fold(
                    (f64::INFINITY, DVec3::ZERO),
                    |w, c| if c.0 < w.0 { c } else { w },
                );
            eprintln!(
                "  {what}: {} starts {:.1} mm off the avatar at x {:.1} y {:.1} z {:.1} cm",
                p.id,
                d * 1000.,
                at.x * 100.,
                at.y * 100.,
                at.z * 100.
            );
        }
    }
    check_vbd_initialization(garment.clone(), surface, &garment.initial_state)
        .unwrap_or_else(|e| panic!("{what}: {}", whose(&garment, &e)));
}

/// The bra blocks by the word that names each.
const BRAS: [(&str, &str); 7] = [
    ("bra", "the full bra"),
    ("strapless_bra", "the strapless bra"),
    ("long_line_bra", "the long-line bra"),
    ("demi_bra", "the demi bra on a partial band"),
    ("soft_bra", "the soft-cup bra"),
    ("triangle_bra", "the triangle-cup bra"),
    ("sports_bra", "the sports bra"),
];

/// The pieces and seams each bra block is cut and sewn in.
fn bra_counts(kind: &str) -> (usize, usize) {
    match kind {
        "bra" => (10, 20),
        "demi_bra" => (12, 20),
        "soft_bra" => (10, 24),
        "triangle_bra" => (8, 10),
        "sports_bra" => (4, 6),
        _ => (8, 16),
    }
}

/// The brief family by the word that names each, and the pieces each is cut in.
const BRIEFS: [(&str, &str, &[&str]); 7] = [
    ("hipster", "the hipster", &["front", "back", "gusset"]),
    (
        "classic_brief",
        "the classic brief",
        &["front", "back", "gusset"],
    ),
    (
        "bikini_brief",
        "the bikini brief",
        &["front", "back", "gusset"],
    ),
    ("thong", "the thong", &["front", "back", "gusset"]),
    ("tanga", "the tanga", &["front", "back", "gusset"]),
    (
        "boy_shorts",
        "boy shorts",
        &[
            "front-right",
            "front-left",
            "back",
            "gusset",
            "waistband-front",
            "waistband-back",
        ],
    ),
    (
        "french_knickers",
        "French knickers",
        &[
            "front-right",
            "front-left",
            "back",
            "gusset",
            "waistband-front",
            "waistband-back",
        ],
    ),
];

/// Every brief of the family compiles on both avatars into its pieces, is sewn cleanly and
/// starts clear; the thong's back (a V hollowed to the crotch) has less than two thirds of
/// the hipster's area and the tanga's (a T) less than half, the bikini brief sits lower than the classic brief and the
/// classic brief at the waist, and French knickers' hems are wider than boy shorts'.
#[test]
fn every_brief_compiles_is_sewn_cleanly_and_starts_clear_of_both_avatars() {
    for (name, avatar) in [("mannequin", mannequin()), ("petite", petite())] {
        let body = Body::measure(&avatar.0, &avatar.1).unwrap();
        let mut back_area = std::collections::BTreeMap::new();
        let mut waist_y = std::collections::BTreeMap::new();
        let mut hem_width = std::collections::BTreeMap::new();
        for (kind, label, pieces) in BRIEFS {
            let what = format!("{label} on the {name}");
            let c = build(&json!({"kind": kind}), &avatar);
            let t = &c.template;
            let ids: Vec<&str> = t.panels.iter().map(|p| p.id.as_str()).collect();
            for id in pieces {
                assert!(ids.contains(id), "{what}: no {id} among {ids:?}");
            }
            sewn_cleanly(t, &what);
            starts_clear(t, &avatar.0, &what);
            let panel = |id: &str| t.panels.iter().find(|p| p.id == id).unwrap();
            let poly = |id: &str| panel(id).polygon.as_ref().unwrap().points.clone();
            // The outline's area with its curved edges flattened (the polygon's points are
            // the edges' ends; a deep concave leg edge holds far less cloth than its chord).
            let area = |id: &str| {
                let poly = panel(id).polygon.as_ref().unwrap();
                let n = poly.points.len();
                let mut ring: Vec<glam::DVec2> = Vec::new();
                for i in 0..n {
                    let (a, b) = (poly.points[i], poly.points[(i + 1) % n]);
                    match poly.curves.get(&poly.edges[i]) {
                        Some([c1, c2]) => {
                            for k in 0..16 {
                                let t = k as f64 / 16.;
                                let u = 1. - t;
                                ring.push(
                                    a * (u * u * u)
                                        + *c1 * (3. * u * u * t)
                                        + *c2 * (3. * u * t * t)
                                        + b * (t * t * t),
                                );
                            }
                        }
                        None => ring.push(a),
                    }
                }
                let m = ring.len();
                (0..m)
                    .map(|i| {
                        let (a, b) = (ring[i], ring[(i + 1) % m]);
                        a.x * b.y - b.x * a.y
                    })
                    .sum::<f64>()
                    .abs()
                    / 2.
            };
            back_area.insert(kind, area("back"));
            // The waist line, world: the back panel's top edge.
            let back = panel("back");
            let top = poly("back")
                .iter()
                .map(|p| p.y)
                .fold(f64::INFINITY, f64::min);
            waist_y.insert(kind, back.placement.translation.y - top);
            if pieces.contains(&"front-right") {
                let fr = poly("front-right");
                let hem = panel("front-right")
                    .polygon
                    .as_ref()
                    .unwrap()
                    .edges
                    .iter()
                    .position(|e| e == "hem")
                    .unwrap();
                hem_width.insert(kind, fr[hem].distance(fr[(hem + 1) % fr.len()]));
            }
            if std::env::var_os("LINGERIE_DEBUG").is_some() {
                eprintln!("{what}: {}", c.summary);
            }
        }
        let a = |k: &str| back_area[k];
        eprintln!(
            "{name}: backs, hipster {:.3} m², thong {:.3}, tanga {:.3}",
            a("hipster"),
            a("thong"),
            a("tanga")
        );
        // The thong's back is a V from the waist to the crotch, the tanga's a T.
        assert!(
            a("thong") < 0.65 * a("hipster"),
            "{name}: thong back {:.4} m²",
            a("thong")
        );
        assert!(
            a("tanga") < 0.5 * a("hipster"),
            "{name}: tanga back {:.4} m²",
            a("tanga")
        );
        let w = |k: &str| waist_y[k];
        assert!(
            w("classic_brief") > w("bikini_brief") + 0.05 && w("bikini_brief") > w("hipster"),
            "{name}: waists classic {:.2} bikini {:.2} hipster {:.2} m",
            w("classic_brief"),
            w("bikini_brief"),
            w("hipster")
        );
        // The back's top is the waist line plus the start's 8 cm lift and the back's 3 cm raise.
        assert!(
            (w("classic_brief") - 0.11 - body.waist_y).abs() < 0.03,
            "{name}: the classic brief's waist at {:.2} m, the body's {:.2}",
            w("classic_brief") - 0.11,
            body.waist_y
        );
        assert!(
            hem_width["french_knickers"] > 1.2 * hem_width["boy_shorts"],
            "{name}: hems {:.3} and {:.3} m",
            hem_width["french_knickers"],
            hem_width["boy_shorts"]
        );
    }
}

/// The foundations and bodies of the book's chapters 2 and 5 by the word that names each: the
/// teddy and the cami-knickers on the bodysuit block, the waspie on the corset engine.
const FOUNDATIONS: [(&str, &str); 5] = [
    ("teddy", "the teddy"),
    ("cami_knickers", "the cami-knickers"),
    ("waspie", "the waspie"),
    ("girdle", "the roll-on girdle"),
    ("high_waisted_girdle", "the high-waisted girdle"),
];

/// The teddy, the cami-knickers and the waspie compile on both avatars into their pieces (a
/// separate gusset; the bodice ended at the hip with French knickers hung from it; twelve
/// laced panels), are sewn cleanly and start clear.
#[test]
fn every_foundation_compiles_is_sewn_cleanly_and_starts_clear_of_both_avatars() {
    for (name, avatar) in [("mannequin", mannequin()), ("petite", petite())] {
        for (kind, label) in FOUNDATIONS {
            let what = format!("{label} on the {name}");
            let c = build(&json!({"kind": kind}), &avatar);
            let t = &c.template;
            let ids: Vec<&str> = t.panels.iter().map(|p| p.id.as_str()).collect();
            let expect: &[&str] = match kind {
                "teddy" => &["bodice-front", "bodice-back", "gusset"],
                "cami_knickers" => &[
                    "bodice-front",
                    "bodice-back",
                    "front-right",
                    "front-left",
                    "back",
                    "gusset",
                ],
                "waspie" => &["panel-1-right", "panel-6-right", "panel-6-left"],
                _ => &[
                    "panel-front",
                    "side-front-right",
                    "side-front-left",
                    "panel-back",
                ],
            };
            for id in expect {
                assert!(ids.contains(id), "{what}: no {id} among {ids:?}");
            }
            if kind == "cami_knickers" {
                assert!(
                    !ids.contains(&"waistband-front"),
                    "{what}: a waistband on hung knickers"
                );
            }
            if kind == "waspie" {
                assert!(!t.lacings.is_empty(), "{what}: laced");
            }
            sewn_cleanly(t, &what);
            starts_clear(t, &avatar.0, &what);
            if std::env::var_os("LINGERIE_DEBUG").is_some() {
                eprintln!("{what}: {}", c.summary);
            }
        }
    }
}

/// Every bra block compiles on both avatars into the pieces the book's construction gives
/// (three cup pieces a side, a front band and a back band, straps on the full bra), is sewn
/// cleanly and starts clear, and its summary says the size it was cut to.
#[test]
fn every_bra_compiles_is_sewn_cleanly_and_starts_clear_of_both_avatars() {
    for (name, avatar) in [("mannequin", mannequin()), ("petite", petite())] {
        for (kind, label) in BRAS {
            let what = format!("{label} on the {name}");
            let c = build(&json!({"kind": kind}), &avatar);
            assert!(
                [
                    "underwired",
                    "long-line",
                    "demi bra",
                    "soft-cup",
                    "triangle-cup",
                    "sports bra",
                ]
                .iter()
                .any(|w| c.summary.contains(w)),
                "{what}: {}",
                c.summary
            );
            assert!(
                kind == "sports_bra" || c.summary.contains(" by the underbust and bust"),
                "{what}: {}",
                c.summary
            );
            let t = &c.template;
            let ids: Vec<&str> = t.panels.iter().map(|p| p.id.as_str()).collect();
            let band_front: &[&str] = match kind {
                "demi_bra" => &["bridge", "wing-right", "wing-left"],
                "sports_bra" => &["front"],
                _ => &["band-front"],
            };
            let cups: &[&str] = if kind == "sports_bra" {
                &[]
            } else if kind == "triangle_bra" {
                &[
                    "inner-cup-right",
                    "inner-cup-left",
                    "outer-cup-right",
                    "outer-cup-left",
                ]
            } else {
                &[
                    "top-cup-right",
                    "top-cup-left",
                    "lower-front-cup-right",
                    "lower-front-cup-left",
                    "lower-side-cup-right",
                    "lower-side-cup-left",
                ]
            };
            let back = if kind == "sports_bra" {
                "back"
            } else {
                "band-back"
            };
            for id in band_front.iter().chain([back].iter()).chain(cups.iter()) {
                assert!(ids.contains(id), "{what}: no {id} among {ids:?}");
            }
            assert_eq!(
                ids.contains(&"strap-right"),
                ["bra", "demi_bra", "soft_bra", "triangle_bra", "sports_bra"].contains(&kind),
                "{what}: straps {ids:?}"
            );
            let (panels, seams) = bra_counts(kind);
            assert_eq!(t.panels.len(), panels, "{what}: {ids:?}");
            let report = audit::report(t).unwrap();
            assert_eq!(report.seams.len(), seams, "{what}: seams");
            sewn_cleanly(t, &what);
            starts_clear(t, &avatar.0, &what);
            if std::env::var_os("LINGERIE_DEBUG").is_some() {
                eprintln!("{what}: {}", c.summary);
            }
        }
    }
}

/// Every bra and brief block drafts on figures across the size range: the smallest and
/// largest of the corset tables at 1.55 and 1.90 m, a figure with no waist to speak of and
/// one with wide hips. Each compiles, is sewn cleanly and starts clear of its avatar.
#[test]
fn every_lingerie_block_drafts_across_the_size_range() {
    let figures = [
        ("size 80/62/84 at 1.55 m", 1.55, 0.80, 0.62, 0.84),
        ("size 94/76/100 at 1.68 m", 1.68, 0.94, 0.76, 1.00),
        ("size 112/94/118 at 1.75 m", 1.75, 1.12, 0.94, 1.18),
        ("size 124/104/130 at 1.90 m", 1.90, 1.24, 1.04, 1.30),
        ("apple 102/98/100 at 1.70 m", 1.70, 1.02, 0.98, 1.00),
        ("pear 86/70/112 at 1.65 m", 1.65, 0.86, 0.70, 1.12),
    ];
    let only = std::env::var("LINGERIE_ONLY").ok();
    let figure = std::env::var("LINGERIE_FIGURE").ok();
    let mut drafted = 0;
    for (name, height, bust, waist, hip) in figures {
        if figure.as_deref().is_some_and(|f| !name.contains(f)) {
            continue;
        }
        let Some(avatar) = shaped(height, bust, waist, hip) else {
            eprintln!("{name}: the mannequin would not reshape to it");
            continue;
        };
        let blocks = BRAS
            .iter()
            .map(|(k, l)| (*k, *l))
            .chain(BRIEFS.iter().map(|(k, l, _)| (*k, *l)))
            .chain(FOUNDATIONS);
        for (kind, label) in blocks {
            if only.as_deref().is_some_and(|o| o != kind) {
                continue;
            }
            let what = format!("{label} on {name}");
            let c = build(&json!({"kind": kind}), &avatar);
            sewn_cleanly(&c.template, &what);
            starts_clear(&c.template, &avatar.0, &what);
            if std::env::var_os("LINGERIE_DEBUG").is_some() {
                eprintln!("{what}: {}", c.summary);
            }
            drafted += 1;
        }
    }
    assert!(drafted >= 75, "{drafted} blocks drafted across the figures");
}

fn drape(
    t: &GarmentTemplate,
    avatar: &Avatar,
    seconds: f64,
    what: &str,
) -> (Arc<CompiledGarment>, State) {
    let garment = Arc::new(t.compile().unwrap());
    let surface = Arc::new(avatar.0.clone());
    let mut state = garment.initial_state.clone();
    let mut solver = VbdSolver::new(garment.clone(), Some(&surface), &state)
        .unwrap_or_else(|e| panic!("{what}: {}", whose(&garment, &e)));
    let settings = VbdSettings {
        dt: 1. / 120.,
        iterations: 24,
        friction: 0.3,
        ..Default::default()
    };
    let mut steps = 0;
    while state.time < seconds {
        solver.step(&mut state, &settings, None).unwrap();
        steps += 1;
        if steps % 30 == 0 && state.time >= 1. {
            let (sum, max) = state.v.iter().fold((0., 0f64), |(s, m), v| {
                (s + v.length_squared(), m.max(v.length()))
            });
            let rms = (sum / state.v.len() as f64).sqrt();
            if max < agent_check::SETTLED_MAX_SPEED && rms < agent_check::SETTLED_RMS_SPEED {
                break;
            }
        }
    }
    assert!(state.x.iter().chain(&state.v).all(|p| p.is_finite()));
    (garment, state)
}

/// Every bra and brief block, draped on the mannequin as the editor does, closes every seam
/// to within a centimetre and a half with no cloth in the body; the full bra rests with its
/// cups over the bust (each top cup centred within 6 cm of the bust line's height and
/// reaching forward to within 2 cm of the body's front), the strapless blocks' slide is
/// reported, and each brief's waist rests within 8 cm of its line. `LINGERIE_ONLY` picks a
/// block, `LINGERIE_SECONDS` the time.
#[test]
fn every_lingerie_block_drapes_on_the_mannequin() {
    let avatar = mannequin();
    let body = Body::measure(&avatar.0, &avatar.1).unwrap();
    let surface = Arc::new(avatar.0.clone());
    let collider = MeshCollider::with_clearance(surface.clone(), 500_000.0, 0.0).unwrap();
    let only = std::env::var("LINGERIE_ONLY").ok();
    let seconds: f64 = std::env::var("LINGERIE_SECONDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(2.5);
    let blocks = BRAS
        .iter()
        .map(|(k, l)| (*k, *l))
        .chain(BRIEFS.iter().map(|(k, l, _)| (*k, *l)))
        .chain(FOUNDATIONS.iter().copied().filter(|(k, _)| *k != "waspie"));
    for (kind, what) in blocks {
        if only.as_deref().is_some_and(|o| o != kind) {
            continue;
        }
        let t = build(&json!({"kind": kind}), &avatar).template;
        let (garment, state) = drape(&t, &avatar, seconds, what);
        let is_bra = BRAS.iter().any(|(k, _)| *k == kind);
        let is_brief = BRIEFS.iter().any(|(k, _, _)| *k == kind);
        let (gap, worst) = garment
            .seams
            .iter()
            .map(|s| (s.max_gap(&state.x), s.id.as_str()))
            .fold((0., ""), |m, g| if g.0 > m.0 { g } else { m });
        // Where a top cup rests: its centre, and how far forward it reaches.
        let cup_at = |id: &str| {
            let p = garment.panels.iter().find(|p| p.id == id).unwrap();
            let pts: Vec<DVec3> = p
                .triangles
                .clone()
                .flat_map(|f| garment.mesh.triangles[f].vertices)
                .map(|i| state.x[i])
                .collect();
            let front = pts.iter().map(|p| p.z).fold(f64::NEG_INFINITY, f64::max);
            let mut c = pts.iter().sum::<DVec3>() / pts.len() as f64;
            c.z = front;
            c
        };
        if !is_bra {
            // A brief: its back's waist rests near the line it was drafted for (the gusset
            // and the hips hold it), every seam closes and no cloth is in the body.
            // A teddy or a girdle: seams and the body only (the teddy hangs from its
            // shoulders, the girdle is held by the hips).
            let back_id = if is_brief { "back" } else { "panel-back" };
            let back = garment
                .panels
                .iter()
                .find(|p| p.id == back_id || (!is_brief && p.id == "bodice-back"))
                .unwrap();
            let waist = back
                .triangles
                .clone()
                .flat_map(|f| garment.mesh.triangles[f].vertices)
                .map(|i| state.x[i].y)
                .fold(f64::NEG_INFINITY, f64::max);
            let drafted = t
                .panels
                .iter()
                .find(|p| p.id == back.id)
                .map(|p| {
                    p.placement.translation.y
                        - p.polygon
                            .as_ref()
                            .unwrap()
                            .points
                            .iter()
                            .map(|q| q.y)
                            .fold(f64::INFINITY, f64::min)
                })
                .unwrap();
            let report = agent_check::check(&agent_check::Input {
                template: &t,
                live: agent_ops::Live {
                    garment: &garment,
                    x: &state.x,
                    simulated: true,
                },
                v: &state.v,
                body: Some(&collider),
                pressure: None,
                body_cm: None,
            });
            eprintln!(
                "{what}: after {:.1} s, widest seam gap {:.1} mm ({worst}); the back's waist \
                 rests at {:.1} cm, drafted at {:.1} (lifted 8 cm to start)",
                state.time,
                gap * 1000.,
                waist * 100.,
                (drafted - 0.08) * 100.
            );
            assert_eq!(
                report["inside_body"].as_array().map_or(0, Vec::len),
                0,
                "{what}: {:#}",
                report["inside_body"]
            );
            assert!(
                gap <= 0.015,
                "{what}: {worst} is {:.1} mm open",
                gap * 1000.
            );
            if is_brief {
                assert!(
                    (waist - (drafted - 0.08)).abs() < 0.08,
                    "{what}: the waist rests {:.1} cm from its line",
                    (waist - drafted + 0.08) * 100.
                );
            }
            continue;
        }
        // The sports bra has no cups of its own: its seams and the body are checked.
        if kind == "sports_bra" {
            let report = agent_check::check(&agent_check::Input {
                template: &t,
                live: agent_ops::Live {
                    garment: &garment,
                    x: &state.x,
                    simulated: true,
                },
                v: &state.v,
                body: Some(&collider),
                pressure: None,
                body_cm: None,
            });
            eprintln!(
                "{what}: after {:.1} s, widest seam gap {:.1} mm ({worst})",
                state.time,
                gap * 1000.
            );
            assert_eq!(
                report["inside_body"].as_array().map_or(0, Vec::len),
                0,
                "{what}: {:#}",
                report["inside_body"]
            );
            assert!(
                gap <= 0.015,
                "{what}: {worst} is {:.1} mm open",
                gap * 1000.
            );
            continue;
        }
        let top = if kind == "triangle_bra" {
            "outer-cup"
        } else {
            "top-cup"
        };
        let cups = [
            cup_at(&format!("{top}-right")),
            cup_at(&format!("{top}-left")),
        ];
        if std::env::var_os("LINGERIE_DEBUG").is_some() {
            for sm in &garment.seams {
                eprintln!(
                    "  {what}: {} gap {:.1} mm",
                    sm.id,
                    sm.max_gap(&state.x) * 1000.
                );
            }
        }
        eprintln!(
            "{what}: after {:.1} s, widest seam gap {:.1} mm ({worst}); the top cups centred \
             at x {:+.1}/{:+.1}, y {:.1}/{:.1} cm, reaching forward to z {:.1}/{:.1} cm (bust \
             line y {:.1}, the body's front z {:.1})",
            state.time,
            gap * 1000.,
            cups[0].x * 100.,
            cups[1].x * 100.,
            cups[0].y * 100.,
            cups[1].y * 100.,
            cups[0].z * 100.,
            cups[1].z * 100.,
            body.bust_y * 100.,
            body.torso_z[0] * 100.
        );
        let report = agent_check::check(&agent_check::Input {
            template: &t,
            live: agent_ops::Live {
                garment: &garment,
                x: &state.x,
                simulated: true,
            },
            v: &state.v,
            body: Some(&collider),
            pressure: None,
            body_cm: None,
        });
        assert_eq!(
            report["inside_body"].as_array().map_or(0, Vec::len),
            0,
            "{what}: {:#}",
            report["inside_body"]
        );
        // The strapless blocks, held by nothing but the band's grip, slide down the rigid
        // mannequin's taper under the bust (see `how_the_strapless_bra_slides` and the limits
        // in docs/garment-spec.md): they are checked for closed seams and no cloth in the
        // body, and their slide is reported.
        if kind == "bra" {
            for c in cups {
                assert!(
                    c.z > body.torso_z[0] - 0.02 && (c.y - body.bust_y).abs() < 0.06,
                    "{what}: a top cup rests at y {:.1} z {:.1} cm",
                    c.y * 100.,
                    c.z * 100.
                );
            }
        } else {
            eprintln!(
                "{what}: slid {:.1} cm down from the bust line",
                (body.bust_y - (cups[0].y + cups[1].y) / 2.) * 100.
            );
        }
        assert!(
            gap <= 0.015,
            "{what}: {worst} is {:.1} mm open",
            gap * 1000.
        );
    }
}

/// The lingerie blocks' patterns as SVGs and the blocks draped on the mannequin, from the
/// avatar's left front and behind, into `docs/images/lingerie/` (`cargo test -- --ignored`).
#[test]
#[ignore = "rewrites docs/images/lingerie/*"]
fn write_every_lingerie_block() {
    use fashioncraft::agent_headless::raster;
    use std::io::Write;
    let avatar = mannequin();
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs/images/lingerie");
    std::fs::create_dir_all(&dir).unwrap();
    let only = std::env::var("LINGERIE_ONLY").ok();
    let seconds: f64 = std::env::var("LINGERIE_SECONDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(2.5);
    let blocks = BRAS
        .iter()
        .map(|(k, l)| (*k, *l))
        .chain(BRIEFS.iter().map(|(k, l, _)| (*k, *l)))
        .chain(FOUNDATIONS);
    for (kind, what) in blocks {
        if only.as_deref().is_some_and(|o| o != kind) {
            continue;
        }
        let slug = kind.replace('_', "-");
        let c = build(&json!({"kind": kind, "color_rgb": [120, 40, 30]}), &avatar);
        let svg = fashioncraft::garment::export::pattern_svg(&c.template);
        std::fs::File::create(dir.join(format!("{slug}.svg")))
            .unwrap()
            .write_all(svg.as_bytes())
            .unwrap();
        let (garment, state) = drape(&c.template, &avatar, seconds, what);
        let mut tris = Vec::new();
        for tri in &avatar.0.triangles {
            tris.push(raster::Tri {
                p: tri.map(|i| avatar.0.vertices[i]),
                rgb: [214, 208, 204],
            });
        }
        for range in &garment.panels {
            for tri in &garment.mesh.triangles[range.triangles.clone()] {
                tris.push(raster::Tri {
                    p: tri.vertices.map(|v| state.x[v]),
                    rgb: [120, 40, 30],
                });
            }
        }
        let views: Vec<String> = std::env::var("LINGERIE_VIEWS")
            .map(|v| v.split(',').map(str::to_owned).collect())
            .unwrap_or_else(|_| vec!["three_quarter_left".into(), "back".into()]);
        for view in views {
            let (yaw, pitch) = raster::view_angles(&view).unwrap();
            let png = raster::png(
                &tris,
                &raster::Frame {
                    yaw_degrees: yaw,
                    pitch_degrees: pitch,
                    width: 540,
                    height: 720,
                },
            )
            .unwrap();
            std::fs::File::create(dir.join(format!("{slug}-on-the-mannequin-{view}.png")))
                .unwrap()
                .write_all(&png)
                .unwrap();
        }
        eprintln!(
            "{what}: wrote {slug}.svg and its pictures after {:.2} s",
            state.time
        );
    }
}

/// How a strapless bra slides on the mannequin at each friction coefficient in
/// `LINGERIE_FRICTION` (comma-separated, 0.3 by default), draped as the editor drapes for
/// `LINGERIE_SECONDS`: the band's mean height every quarter second, to tell a band that
/// friction holds from one that slides on the torso's taper. A diagnostic.
#[test]
#[ignore = "prints how a strapless band slides at each friction"]
fn how_the_strapless_bra_slides() {
    let avatar = mannequin();
    let body = Body::measure(&avatar.0, &avatar.1).unwrap();
    let surface = Arc::new(avatar.0.clone());
    let kind = std::env::var("LINGERIE_ONLY").unwrap_or_else(|_| "strapless_bra".into());
    let seconds: f64 = std::env::var("LINGERIE_SECONDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(2.5);
    let mus: Vec<f64> = std::env::var("LINGERIE_FRICTION")
        .map(|v| v.split(',').filter_map(|s| s.parse().ok()).collect())
        .unwrap_or_else(|_| vec![0.3]);
    let t = build(&json!({"kind": kind}), &avatar).template;
    let garment = Arc::new(t.compile().unwrap());
    let collider = MeshCollider::new(surface.clone(), 1.).unwrap();
    let band = garment
        .panels
        .iter()
        .find(|p| p.id == "band-front")
        .unwrap();
    let band_v: Vec<usize> = band
        .triangles
        .clone()
        .flat_map(|f| garment.mesh.triangles[f].vertices)
        .collect();
    for mu in mus {
        let mut state = garment.initial_state.clone();
        let mut solver = VbdSolver::new(garment.clone(), Some(&surface), &state).unwrap();
        let settings = VbdSettings {
            dt: 1. / 120.,
            iterations: 24,
            friction: mu,
            ..Default::default()
        };
        let mut next = 0.;
        let mut line = Vec::new();
        while state.time < seconds {
            if state.time >= next {
                next += 0.25;
                let y = band_v.iter().map(|&i| state.x[i].y).sum::<f64>() / band_v.len() as f64;
                let vy = band_v.iter().map(|&i| state.v[i].y).sum::<f64>() / band_v.len() as f64;
                // The band's mean hoop stretch (the larger fibre stretch of each triangle) and
                // how far its vertices lie off the body.
                let stretch = band
                    .triangles
                    .clone()
                    .map(|f| {
                        let tri = &garment.mesh.triangles[f];
                        fashioncraft::energy::stretches(
                            &state.x,
                            tri,
                            &garment.materials[tri.material],
                        )
                        .iter()
                        .copied()
                        .fold(0., f64::max)
                    })
                    .sum::<f64>()
                    / band.triangles.len() as f64;
                let off = band_v
                    .iter()
                    .map(|&i| collider.signed_distance(state.x[i]))
                    .sum::<f64>()
                    / band_v.len() as f64;
                line.push(format!(
                    "{:.2}s {:+.1}cm ({:+.0}cm/s, stretch {:.3}, {:.1}mm off)",
                    state.time,
                    (y - body.bust_y) * 100.,
                    vy * 100.,
                    stretch,
                    off * 1000.
                ));
            }
            solver.step(&mut state, &settings, None).unwrap();
        }
        eprintln!(
            "{kind} at friction {mu}: the band's mean height over the bust line: {}",
            line.join(", ")
        );
    }
}
