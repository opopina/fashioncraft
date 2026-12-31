//! GarmentSpec underwear and swimwear (adapted from FreeSewing `bruce`, `uma`, `umbra` and
//! `bee`, MIT): boxer briefs with a flat front or a contoured pouch, briefs, a bralette and a
//! bikini. Each compiles on the 1.75 m mannequin and on the mannequin reshaped to 161 cm, is
//! sewn cleanly and starts clear of the avatar, and of a 2.5 cm groin bulge too. On a copy of
//! the mannequin given a 2.6 cm dome over the groin, boxer briefs with a contoured pouch close
//! every seam with no cloth in the body and strain less over the dome than flat-fronted ones.
//! Everything here runs on the CPU.
use fashioncraft::{
    agent_check, agent_ops,
    avatar::{MeshCollider, SurfaceMesh, diagnostics::check_vbd_initialization},
    avatar_shape::{BodyMeasurements, measure, reshape},
    garment::{GarmentTemplate, arrangement::load_sidecar, seam::audit},
    garment_spec::{self, Body, GarmentSpec, Kind, Pouch, UnderwearStyle},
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

/// A copy of `avatar` with a smooth dome `height` metres high over the front of the groin:
/// the front-facing vertices within 8 cm (across and up) of a point 6 cm over the crotch are
/// pushed forward by `height` times a raised cosine of their distance from it.
fn with_groin_bulge(avatar: &Avatar, height: f64) -> Avatar {
    let (surface, joints) = avatar;
    let body = Body::measure(surface, joints).unwrap();
    let centre_y = body.crotch_y + 0.06;
    let mut bulged = surface.clone();
    let zc = (body.torso_z[0] + body.torso_z[1]) / 2.;
    for v in &mut bulged.vertices {
        let r = ((v.x / 0.08).powi(2) + ((v.y - centre_y) / 0.08).powi(2)).sqrt();
        if r < 1. && v.z > zc {
            v.z += height * (0.5 + 0.5 * (std::f64::consts::PI * r).cos());
        }
    }
    (bulged, joints.clone())
}

fn spec(v: Value) -> GarmentSpec {
    serde_json::from_value(v).unwrap()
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

/// The specs of the bench file by id.
fn bench(id: &str) -> Value {
    let text = include_str!("../evals/garment-specs/bench.json");
    let v: Value = serde_json::from_str(text).unwrap();
    v["specs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == id)
        .unwrap_or_else(|| panic!("no bench spec {id}"))["spec"]
        .clone()
}

/// Every underwear shape the compiler builds.
fn cases() -> Vec<(&'static str, Value)> {
    vec![
        (
            "boxer briefs, flat",
            json!({"kind": "boxer_briefs", "pouch": "flat"}),
        ),
        (
            "boxer briefs, contoured",
            json!({"kind": "boxer_briefs", "pouch": "contoured"}),
        ),
        (
            "boxer briefs, full",
            json!({"kind": "trunks", "pouch": "full"}),
        ),
        ("briefs", json!({"kind": "briefs"})),
        (
            "briefs, high cut, contoured",
            json!({"kind": "briefs", "leg_cut": "high", "pouch": "contoured"}),
        ),
        (
            "briefs, low cut",
            json!({"kind": "panties", "leg_cut": "low"}),
        ),
        ("bralette", json!({"kind": "bralette"})),
        ("bikini", json!({"kind": "bikini"})),
        ("boxer-briefs-pouch", bench("boxer-briefs-pouch")),
        ("bikini-set", bench("bikini-set")),
    ]
}

/// The sewing audit is valid and every seam not allowed to ease joins equal lengths along
/// every span: no length mismatch that is not meant.
fn sewn_cleanly(t: &GarmentTemplate, what: &str) {
    let report = audit::report(t).unwrap();
    assert!(
        report.valid,
        "{what}: {}",
        serde_json::to_string(&report.seams).unwrap()
    );
    for s in &report.seams {
        assert!(s.errors.is_empty(), "{what}: {} {:?}", s.seam_id, s.errors);
        assert!(!s.allow_ease, "{what}: {} is eased", s.seam_id);
        assert!(
            s.intervals.iter().all(|i| !i.requires_easing),
            "{what}: {} would need easing",
            s.seam_id
        );
    }
}

/// Says which pieces an initialization error's faces belong to.
fn whose(garment: &fashioncraft::garment::CompiledGarment, e: &str) -> String {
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

fn starts_clear(t: &GarmentTemplate, surface: &SurfaceMesh, what: &str) {
    let garment = Arc::new(t.compile().unwrap());
    check_vbd_initialization(garment.clone(), surface, &garment.initial_state)
        .unwrap_or_else(|e| panic!("{what}: {}", whose(&garment, &e)));
}

#[test]
fn styles_named_as_the_kind_fill_in_underwear_fields() {
    for (word, style, pouch) in [
        (
            "boxer_briefs",
            UnderwearStyle::BoxerBriefs,
            Some(Pouch::Contoured),
        ),
        (
            "boxers",
            UnderwearStyle::BoxerBriefs,
            Some(Pouch::Contoured),
        ),
        (
            "trunks",
            UnderwearStyle::BoxerBriefs,
            Some(Pouch::Contoured),
        ),
        ("briefs", UnderwearStyle::Briefs, Some(Pouch::Flat)),
        ("panties", UnderwearStyle::Briefs, Some(Pouch::Flat)),
        ("bikini_bottom", UnderwearStyle::Briefs, Some(Pouch::Flat)),
        ("bralette", UnderwearStyle::Bralette, None),
        ("bikini_top", UnderwearStyle::Bralette, None),
        // The underwired bra (tests/garment_spec_lingerie.rs), no longer a word for the bralette.
        ("bra", UnderwearStyle::Bra, None),
        ("strapless_bra", UnderwearStyle::Bra, None),
        ("long_line_bra", UnderwearStyle::Bra, None),
        ("bustier", UnderwearStyle::Bra, None),
        ("thong", UnderwearStyle::Briefs, Some(Pouch::Flat)),
        ("tanga", UnderwearStyle::Briefs, Some(Pouch::Flat)),
        ("boy_shorts", UnderwearStyle::Briefs, Some(Pouch::Flat)),
        ("french_knickers", UnderwearStyle::Briefs, Some(Pouch::Flat)),
        ("hipster", UnderwearStyle::Briefs, Some(Pouch::Flat)),
        ("bikini", UnderwearStyle::Bikini, Some(Pouch::Flat)),
        ("underwear_set", UnderwearStyle::Bikini, Some(Pouch::Flat)),
        ("underwear", UnderwearStyle::Briefs, Some(Pouch::Flat)),
    ] {
        let s = spec(json!({ "kind": word }));
        assert_eq!(s.kind, Kind::Underwear, "{word}");
        assert_eq!(s.underwear, Some(style), "{word}");
        assert_eq!(s.pouch, pouch, "{word}");
        assert_eq!(s.fabric.as_deref(), Some("stretch"), "{word}");
        // Written back canonically and read back the same.
        let back = serde_json::to_value(&s).unwrap();
        assert_eq!(back["kind"], "underwear");
        assert_eq!(spec(back), s, "{word}");
    }
    // What the spec says wins over the style's defaults.
    let flat = spec(json!({"kind": "boxers", "pouch": "flat", "fabric": "jersey"}));
    assert_eq!(flat.pouch, Some(Pouch::Flat));
    assert_eq!(flat.fabric.as_deref(), Some("jersey"));
    let boxer = spec(json!({"kind": "underwear", "underwear": "boxer_briefs"}));
    assert_eq!(boxer.pouch, Some(Pouch::Contoured));
}

#[test]
fn misplaced_underwear_fields_say_why() {
    for (v, says) in [
        (json!({"pouch": "contoured"}), "pouch is for underwear"),
        (
            json!({"kind": "trousers", "underwear": "briefs"}),
            "underwear is for underwear",
        ),
        (json!({"kind": "boxers", "collar": "hood"}), "collar"),
        (
            json!({"kind": "briefs", "style_cuts": [{"from_edge": "side", "to_edge": "leg"}]}),
            "style_cuts",
        ),
    ] {
        let e = compile_error(v.clone());
        assert!(e.contains(says), "{v}: {e}");
    }
    // Fields that do not apply are left out with a note.
    let avatar = mannequin();
    let built = build(
        &json!({"kind": "bralette", "neckline": "v", "leg_cut": "high"}),
        &avatar,
    );
    assert!(
        built.notes.iter().any(|n| n.contains("neckline")),
        "{:?}",
        built.notes
    );
    assert!(
        built.notes.iter().any(|n| n.contains("leg_cut")),
        "{:?}",
        built.notes
    );
}

#[test]
fn every_underwear_compiles_is_sewn_cleanly_and_starts_clear_of_both_avatars() {
    for (name, avatar) in [("mannequin", mannequin()), ("petite", petite())] {
        // A male groin's 2.5 cm, which neither avatar models: the bottoms start clear of it.
        let bulged = with_groin_bulge(&avatar, 0.025);
        for (what, v) in cases() {
            let built = build(&v, &avatar);
            let t = &built.template;
            let what = format!("{what} on the {name}");
            assert!(!built.summary.is_empty(), "{what}");
            sewn_cleanly(t, &what);
            starts_clear(t, &avatar.0, &what);
            starts_clear(t, &bulged.0, &format!("{what}, groin bulge"));
        }
    }
}

fn panel_ids(t: &GarmentTemplate) -> Vec<&str> {
    t.panels.iter().map(|p| p.id.as_str()).collect()
}

fn seam_lengths(t: &GarmentTemplate, id: &str) -> [f64; 2] {
    audit::report(t)
        .unwrap()
        .seams
        .iter()
        .find(|s| s.seam_id == id)
        .unwrap_or_else(|| panic!("no seam {id}"))
        .lengths_m
        .unwrap()
}

/// Area of a piece's outline, m².
fn area(t: &GarmentTemplate, id: &str) -> f64 {
    let poly = t
        .panels
        .iter()
        .find(|p| p.id == id)
        .and_then(|p| p.polygon.as_ref())
        .unwrap();
    let ring: Vec<glam::DVec2> = (0..poly.edges.len())
        .flat_map(|i| {
            let mut pts = poly.edge_points(i).unwrap();
            pts.pop();
            pts
        })
        .collect();
    let n = ring.len();
    ((0..n)
        .map(|k| ring[k].perp_dot(ring[(k + 1) % n]))
        .sum::<f64>()
        / 2.)
        .abs()
}

#[test]
fn the_pieces_follow_bruce_uma_and_bee() {
    let avatar = mannequin();
    // Boxer briefs: side fronts with the fronts of the legs, a back with the backs, a gusset
    // between them, a waistband; flat fronts meet down the centre, a pouch is set in.
    let flat = build(&json!({"kind": "boxers", "pouch": "flat"}), &avatar).template;
    let contoured = build(&json!({"kind": "boxers"}), &avatar).template;
    let full = build(&json!({"kind": "boxers", "pouch": "full"}), &avatar).template;
    for id in [
        "front-right",
        "front-left",
        "back",
        "gusset",
        "waistband-front",
        "waistband-back",
    ] {
        assert!(panel_ids(&flat).contains(&id), "{:?}", panel_ids(&flat));
        assert!(panel_ids(&contoured).contains(&id));
    }
    assert!(flat.seams.iter().any(|s| s.id == "centre-front"));
    assert!(!panel_ids(&flat).contains(&"pouch"));
    assert!(panel_ids(&contoured).contains(&"pouch"));
    for t in [&flat, &contoured] {
        for id in [
            "gusset-front",
            "crotch",
            "gusset-right",
            "inseam-left",
            "outseam-right",
            "waistband-front-attach",
        ] {
            let [a, b] = seam_lengths(t, id);
            assert!((a - b).abs() < 1e-6, "{id}: {a} {b}");
        }
    }
    // The pouch's curved sides are exactly as long as the side fronts' edges they are sewn to,
    // and a full pouch has more cloth than a contoured one: the convex edges on both sides
    // hold a dome.
    for t in [&contoured, &full] {
        for id in ["pouch-right", "pouch-left"] {
            let [a, b] = seam_lengths(t, id);
            assert!((a - b).abs() < 1e-6, "{id}: {a} {b}");
        }
    }
    let front_area = |t: &GarmentTemplate| {
        ["front-right", "front-left", "pouch"]
            .iter()
            .filter(|id| panel_ids(t).contains(id))
            .map(|id| area(t, id))
            .sum::<f64>()
    };
    let (af, ac, au) = (front_area(&flat), front_area(&contoured), front_area(&full));
    assert!(ac > af + 0.002 && au > ac + 0.001, "{af} {ac} {au}");
    // The waistband is interfaced, as waistband elastic is much stiffer than the knit.
    assert!(contoured.strengthened_panels.contains("waistband-front"));
    // Briefs: front, gusset (its sides free, part of the leg openings), back.
    let briefs = build(&json!({"kind": "briefs"}), &avatar).template;
    assert_eq!(panel_ids(&briefs), ["front", "back", "gusset"]);
    assert!(
        !briefs
            .seams
            .iter()
            .flat_map(|s| s.references())
            .any(|r| r.panel == "gusset" && r.edge.as_deref().unwrap_or("").starts_with("leg"))
    );
    // A higher leg cut has a shorter side seam.
    let side = |v: Value| seam_lengths(&build(&v, &avatar).template, "side-right")[0];
    let (low, classic, high) = (
        side(json!({"kind": "briefs", "leg_cut": "low"})),
        side(json!({"kind": "briefs"})),
        side(json!({"kind": "briefs", "leg_cut": "high"})),
    );
    assert!(low > classic && classic > high, "{low} {classic} {high}");
    // Bralette: cups on a band, straps to the back band; a bikini is both sets of pieces.
    let bra = build(&json!({"kind": "bralette"}), &avatar).template;
    for id in [
        "cup-right",
        "cup-left",
        "band-front",
        "band-back",
        "strap-right",
        "strap-left",
    ] {
        assert!(panel_ids(&bra).contains(&id), "{:?}", panel_ids(&bra));
    }
    for id in [
        "cup-right",
        "shoulder-left",
        "strap-right-back",
        "band-left",
    ] {
        let [a, b] = seam_lengths(&bra, id);
        assert!((a - b).abs() < 1e-6, "{id}: {a} {b}");
    }
    let bikini = build(&json!({"kind": "bikini"}), &avatar).template;
    assert_eq!(bikini.panels.len(), bra.panels.len() + briefs.panels.len());
    assert_eq!(bikini.fabrics[0].id, "stretch");
}

/// Drapes `t` on `avatar` on the CPU until it rests (the check's thresholds, after a second) or
/// for `seconds`, as the spec bench does; returns the widest seam gap, metres, the check's
/// report, the largest and the mean strain among the triangles over the dome (see
/// [`DOME_CORE`]), as shares, and the simulated time.
fn drape_on(t: &GarmentTemplate, avatar: &Avatar, seconds: f64) -> (f64, Value, [f64; 2], f64) {
    let body = Body::measure(&avatar.0, &avatar.1).unwrap();
    let garment = Arc::new(t.compile().unwrap());
    let surface = Arc::new(avatar.0.clone());
    // The window's collider (FittingProject's contact stiffness, no clearance) and settings.
    let collider = MeshCollider::with_clearance(surface.clone(), 500_000.0, 0.0).unwrap();
    let mut state = garment.initial_state.clone();
    let mut solver = VbdSolver::new(garment.clone(), Some(&surface), &state).unwrap();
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
    let gap = garment
        .seams
        .iter()
        .map(|s| s.max_gap(&state.x))
        .fold(0., f64::max);
    let report = agent_check::check(&agent_check::Input {
        template: t,
        live: agent_ops::Live {
            garment: &garment,
            x: &state.x,
            simulated: true,
        },
        v: &state.v,
        body: Some(&collider),
        pressure: None,
        body_cm: Some([
            body.height * 100.,
            body.bust * 100.,
            body.waist * 100.,
            body.hip * 100.,
            body.arm * 100.,
            0.,
        ]),
    });
    let centre_y = body.crotch_y + 0.06;
    let zc = (body.torso_z[0] + body.torso_z[1]) / 2.;
    let strains: Vec<f64> = garment
        .mesh
        .triangles
        .iter()
        .filter(|tri| {
            let c = tri.vertices.iter().map(|&i| state.x[i]).sum::<DVec3>() / 3.;
            ((c.x / 0.08).powi(2) + ((c.y - centre_y) / 0.08).powi(2)).sqrt() < DOME_CORE
                && c.z > zc
        })
        .map(|tri| {
            fashioncraft::energy::stretches(&state.x, tri, &garment.materials[tri.material])
                .iter()
                .map(|s| s - 1.)
                .fold(0., f64::max)
        })
        .collect();
    assert!(
        strains.len() > 20,
        "{} triangles over the dome",
        strains.len()
    );
    let peak = strains.iter().copied().fold(0., f64::max);
    let mean = strains.iter().sum::<f64>() / strains.len() as f64;
    (gap, report, [peak, mean], state.time)
}

/// The share of the dome's 8 cm radius within which the strain over it is measured: where it
/// stands at least 5 mm proud of the body. Its rim reaches the crotch, where one triangle at
/// the corner of the pouch, gusset and side-front seams strained 18 % while the dome above it
/// strained under 1 %: a seam's corner, as the check counts small spots, not the dome.
const DOME_CORE: f64 = 0.7;

/// On the mannequin given a 2.6 cm dome over the groin, built for that body, boxer briefs
/// with a contoured pouch and with a flat front, each draped on the CPU until it rests, both
/// close every seam to 6 mm with no cloth in the body, and the contoured pouch's peak strain
/// over the dome is at least a point lower than the flat front's: its convex seams give the
/// dome cloth of its own, where the flat front has to stretch over it.
#[test]
fn a_contoured_pouch_strains_less_over_a_groin_bulge_than_a_flat_front() {
    let avatar = with_groin_bulge(&mannequin(), 0.026);
    let mut peaks = Vec::new();
    for pouch in ["flat", "contoured"] {
        let t = build(&json!({"kind": "boxer_briefs", "pouch": pouch}), &avatar).template;
        sewn_cleanly(&t, pouch);
        let (gap, report, [peak, mean], time) = drape_on(&t, &avatar, SECONDS);
        eprintln!(
            "boxer briefs, {pouch} front, on a 2.6 cm groin bulge after {time:.2} s: \
             widest seam gap {:.1} mm, front-groin peak strain {:.1} % (mean {:.1} %), check \
             ok {}, problems {}",
            gap * 1000.,
            peak * 100.,
            mean * 100.,
            report["ok"],
            report["problems"]
        );
        assert!(
            gap <= 0.006,
            "{pouch}: a seam is {:.1} mm open",
            gap * 1000.
        );
        assert_eq!(
            report["inside_body"].as_array().map_or(0, Vec::len),
            0,
            "{pouch}: {report:#}"
        );
        peaks.push(peak);
    }
    assert!(
        peaks[1] < peaks[0] - 0.01,
        "contoured {:.1} % against flat {:.1} %",
        peaks[1] * 100.,
        peaks[0] * 100.
    );
}

/// Most simulated seconds of the bulge drape.
const SECONDS: f64 = 4.0;
