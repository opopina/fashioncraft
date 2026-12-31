//! Polos, shirts and anatomical blocks (Pattern Compiler P1): a muscular man's long-sleeved
//! polo has no bust darts, sleeves as long as his arms at rest whatever their start, a collar
//! folded at its roll line, a buttoned placket and contrast tipping, starts clear of him and
//! drapes on the CPU with every seam closed and its rib cuffs barely stretched; a curvy
//! short-waisted woman and a heavy man whose waist is wider than his hip get tops, dresses,
//! polos and trousers; and a shirt's two-piece collar and buttoned front compile and start
//! clear.
use fashioncraft::{
    agent_check,
    avatar::{MeshCollider, SurfaceMesh, diagnostics::check_vbd_initialization},
    avatar_maker::{MacroBody, MacroTargets},
    avatar_shape::{BodyMeasurements, measure, reshape},
    garment::{CompiledGarment, GarmentTemplate, template::FASTEN_PREFIX, trims::TrimKind},
    garment_spec::{self, BUST_DART_PROJECTION, Body, GarmentSpec, WRIST_GAP},
    vbd::{VbdSettings, VbdSolver},
};
use glam::DVec3;
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::Arc};

type Avatar = (SurfaceMesh, BTreeMap<String, DVec3>);

/// A body made from MakeHuman's targets, `cm` tall.
fn made(settings: MacroBody, cm: f64) -> Avatar {
    let t = MacroTargets::bundled().unwrap();
    let mut settings = settings;
    settings.height = t.height_for(&settings, cm).unwrap();
    let m = t.make(&settings).unwrap();
    (m.surface, m.joints)
}

/// The muscular man of the polo report: 180.2 cm, muscle 0.85, weight 0.7 (about a 101 cm
/// chest, an 86 cm waist and 54 cm arms).
fn muscular() -> Avatar {
    made(
        MacroBody {
            muscle: 0.85,
            weight: 0.7,
            ..MacroBody::typical(1., 25.)
        },
        180.2,
    )
}

/// A curvy, short-waisted woman: 168 cm, a full bust and hip over a narrow waist set high.
fn curvy() -> Avatar {
    let mut settings = MacroBody {
        cupsize: 0.85,
        weight: 0.55,
        ..MacroBody::typical(0., 28.)
    };
    // Bust, waist and hip girths (MacroBody::measures: bust-circ, waist-circ, hips-circ).
    settings.measures[0] = 0.2;
    settings.measures[2] = -1.;
    settings.measures[3] = 0.6;
    made(settings, 168.)
}

/// A heavy man whose waist is wider than his hip: a made heavy man (waist 109, hip 117 cm)
/// reshaped to a 116 cm waist over a 108 cm hip.
fn heavy() -> Avatar {
    let mut settings = MacroBody {
        weight: 1.,
        muscle: 0.3,
        ..MacroBody::typical(1., 50.)
    };
    settings.measures[2] = 1.;
    let (surface, joints) = made(settings, 176.);
    let now = measure(&surface, &joints).unwrap();
    reshape(
        &surface,
        &joints,
        &BodyMeasurements {
            waist_m: 1.16,
            hip_m: 1.08,
            ..now
        },
    )
    .unwrap()
}

fn spec(v: &Value) -> GarmentSpec {
    serde_json::from_value(v.clone()).unwrap()
}

fn build(v: &Value, avatar: &Avatar) -> garment_spec::Compiled {
    let body = Body::measure(&avatar.0, &avatar.1).unwrap();
    garment_spec::compile(&spec(v), &body, Some(&avatar.0.vertices))
        .unwrap_or_else(|e| panic!("{v}: {e}"))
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

/// The solver accepts the start: no cloth in the body, no piece through another.
fn starts_clear(t: &GarmentTemplate, surface: &SurfaceMesh, what: &str) -> Arc<CompiledGarment> {
    let garment = Arc::new(t.compile().unwrap());
    check_vbd_initialization(garment.clone(), surface, &garment.initial_state)
        .unwrap_or_else(|e| panic!("{what}: {}", whose(&garment, &e)));
    garment
}

fn bust_darts(t: &GarmentTemplate) -> usize {
    t.seams
        .iter()
        .filter(|s| s.id.starts_with("bust-dart"))
        .count()
}

/// A piece's rest height (its outline's extent down its frame), metres.
fn rest_height(t: &GarmentTemplate, id: &str) -> f64 {
    let p = t.panels.iter().find(|p| p.id == id).unwrap();
    let (lo, hi) = p
        .polygon
        .as_ref()
        .unwrap()
        .points
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), q| {
            (l.min(q.y), h.max(q.y))
        });
    hi - lo
}

/// The long-sleeved polo of the report, with two tipping stripes (white and ochre), a
/// two-button placket and ribbed cuffs, in navy.
fn report_polo() -> Value {
    json!({
        "kind": "polo", "straps": "long_sleeves", "collar": "polo_rib", "cuffs": "rib",
        "front_opening": "placket", "placket": {"buttons": 2},
        "tipping_stripes": [
            {"color_rgb": [245, 245, 245], "width_mm": 8, "offset_mm": 8},
            {"color_rgb": [204, 153, 51], "width_mm": 8, "offset_mm": 24}
        ],
        "color_rgb": [22, 32, 70]
    })
}

#[test]
fn a_muscular_mans_long_sleeved_polo_is_built_whole() {
    let avatar = muscular();
    let body = Body::measure(&avatar.0, &avatar.1).unwrap();
    assert!((body.height - 1.802).abs() < 0.002, "{}", body.height);
    assert!(
        body.bust_projection < BUST_DART_PROJECTION,
        "a muscular chest is not a bust: {:.3} m",
        body.bust_projection
    );
    let built = build(&report_polo(), &avatar);
    let t = &built.template;
    // No bust darts on a man's knit polo; nor on a woven top over his chest.
    assert_eq!(bust_darts(t), 0, "{}", built.summary);
    let woven = build(
        &json!({"kind": "top", "fabric": "cotton", "silhouette": "fitted"}),
        &avatar,
    );
    assert_eq!(bust_darts(&woven.template), 0);
    // The collar folds at its roll line, outward.
    let fold = t
        .line_folds
        .iter()
        .find(|f| f.panel == "collar" && f.line == "roll-line")
        .expect("the collar's roll line is folded");
    assert!(fold.angle > 180., "{fold:?}");
    let collar = t.panels.iter().find(|p| p.id == "collar").unwrap();
    assert!(
        collar
            .polygon
            .as_ref()
            .unwrap()
            .lines
            .iter()
            .any(|l| l.id == "roll-line")
    );
    // The placket: the over one a layer out, the under one in the front's, two buttons on the
    // under one fastened to two buttonholes in the over one, and the box tack at its foot.
    assert_eq!(t.panel_layers.get("placket-over"), Some(&1));
    assert_eq!(t.panel_layers.get("placket-under").copied().unwrap_or(0), 0);
    let count = |f: &dyn Fn(&TrimKind) -> bool, panel: &str| {
        t.trims
            .iter()
            .filter(|x| x.panel_id == panel && f(&x.kind))
            .count()
    };
    assert_eq!(
        count(&|k| matches!(k, TrimKind::Button { .. }), "placket-under"),
        2
    );
    assert_eq!(
        count(
            &|k| matches!(k, TrimKind::Buttonhole { .. }),
            "placket-over"
        ),
        2
    );
    assert_eq!(
        t.tacks
            .iter()
            .filter(|k| k.id.starts_with(FASTEN_PREFIX))
            .count(),
        2
    );
    assert_eq!(
        t.tacks
            .iter()
            .filter(|k| k.id.starts_with("placket-box"))
            .count(),
        2
    );
    for (seam, panel) in [
        ("placket-over-attach", "placket-over"),
        ("placket-under-attach", "placket-under"),
        ("placket-base", "placket-under"),
    ] {
        let s = t.seams.iter().find(|s| s.id == seam).unwrap();
        assert!(s.references().any(|r| r.panel == panel), "{seam}");
    }
    // Tipping: two stripes in their own colours, strips of their own on the collar and both
    // cuffs.
    for (id, rgb) in [
        ("tipping-1", [245, 245, 245]),
        ("tipping-2", [204, 153, 51]),
    ] {
        assert_eq!(t.fabric_appearance[id].color_srgb, rgb);
        for band in ["collar", "cuff-right", "cuff-left"] {
            assert!(
                t.panels
                    .iter()
                    .any(|p| p.id.starts_with(&format!("{band}-tip")) && p.fabric == id),
                "{band} {id}"
            );
        }
    }
    // At rest a set-in sleeve and its cuff (with its tipping) span from the acromion shoulder
    // seam (`arm + body.sleeve_cap_rise()`) to `WRIST_GAP` (2 cm) above the wrist, whatever their
    // start in 3D.
    let arm = body.arm_length(0).min(body.arm_length(1));
    let expected = arm + body.sleeve_cap_rise() - WRIST_GAP;
    for side in ["right", "left"] {
        let sleeve = rest_height(t, &format!("sleeve-{side}"));
        let cuff: f64 = t
            .panels
            .iter()
            .filter(|p| p.id.starts_with(&format!("cuff-{side}")))
            .map(|p| rest_height(t, &p.id))
            .sum();
        let whole = sleeve + cuff;
        assert!(
            (whole - expected).abs() < 0.015,
            "sleeve-{side} {sleeve:.3} + cuff {cuff:.3} = {whole:.3} m, expected {expected:.3} m \
             (arm {arm:.3} m + cap rise {:.3} m - WRIST_GAP)",
            body.sleeve_cap_rise()
        );
    }
    let garment = starts_clear(t, &avatar.0, "the report's polo");
    drape_and_check(t, &garment, &avatar, &body);
}

/// Drapes the polo on the CPU until it rests (the check's thresholds, after a second) or for
/// 6 simulated seconds: every seam closes to 5 mm and the rib cuffs (with their tipping) are
/// stretched less than 10 % anywhere.
fn drape_and_check(
    t: &GarmentTemplate,
    garment: &Arc<CompiledGarment>,
    avatar: &Avatar,
    body: &Body,
) {
    let surface = Arc::new(avatar.0.clone());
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
    let mut settled = false;
    while state.time < 6. {
        solver.step(&mut state, &settings, None).unwrap();
        steps += 1;
        if steps % 30 == 0 && state.time >= 1. {
            let (sum, max) = state.v.iter().fold((0., 0f64), |(s, m), v| {
                (s + v.length_squared(), m.max(v.length()))
            });
            let rms = (sum / state.v.len() as f64).sqrt();
            if max < agent_check::SETTLED_MAX_SPEED && rms < agent_check::SETTLED_RMS_SPEED {
                settled = true;
                break;
            }
        }
    }
    assert!(state.x.iter().chain(&state.v).all(|p| p.is_finite()));
    let mut gaps: Vec<(f64, &str)> = garment
        .seams
        .iter()
        .map(|s| (s.max_gap(&state.x), s.id.as_str()))
        .collect();
    gaps.sort_by(|a, b| b.0.total_cmp(&a.0));
    let strain = |prefix: &str| {
        garment
            .panels
            .iter()
            .filter(|p| p.id.starts_with(prefix))
            .flat_map(|p| garment.mesh.triangles[p.triangles.clone()].iter())
            .map(|tri| {
                fashioncraft::energy::stretches(&state.x, tri, &garment.materials[tri.material])
                    .iter()
                    .map(|s| s - 1.)
                    .fold(0., f64::max)
            })
            .fold(0., f64::max)
    };
    let inside = state
        .x
        .iter()
        .filter(|p| collider.signed_distance(**p) < -0.002)
        .count();
    let vmax = state.v.iter().map(|v| v.length()).fold(0., f64::max);
    eprintln!(
        "polo on the muscular man: {:.2} s simulated, settled {settled} (fastest {vmax:.3} m/s), \
         widest gaps {:?}, cuff strain {:.1} %, sleeve {:.1} %, collar {:.1} %, {inside} \
         vertices inside",
        state.time,
        &gaps[..6],
        strain("cuff-") * 100.,
        strain("sleeve-") * 100.,
        strain("collar") * 100.
    );
    assert!(
        gaps[0].0 <= 0.005,
        "seam {} is {:.1} mm open",
        gaps[0].1,
        gaps[0].0 * 1000.
    );
    assert!(
        strain("cuff-") < 0.10,
        "the cuffs are stretched {:.1} %",
        strain("cuff-") * 100.
    );
    // The cuffs end near the wrist, not up the forearm.
    for (k, side) in [(0, "right"), (1, "left")] {
        let shoulder = body.arms[k][0];
        let along = (body.wrists[k] - shoulder).normalize();
        let reach = garment
            .panels
            .iter()
            .filter(|p| p.id.starts_with(&format!("cuff-{side}")))
            .flat_map(|p| p.vertices.clone())
            .map(|i| (state.x[i] - shoulder).dot(along))
            .fold(f64::NEG_INFINITY, f64::max);
        let wrist = body.wrists[k].distance(shoulder);
        assert!(
            reach > wrist - 0.08,
            "cuff-{side} ends {:.1} cm above the wrist",
            (wrist - reach) * 100.
        );
    }
    let _ = t;
}

#[test]
fn curvy_and_heavy_bodies_get_tops_dresses_polos_and_trousers() {
    let curvy = curvy();
    let heavy = heavy();
    let cb = Body::measure(&curvy.0, &curvy.1).unwrap();
    let hb = Body::measure(&heavy.0, &heavy.1).unwrap();
    eprintln!(
        "curvy: {:.1} cm, bust {:.1}, waist {:.1}, hip {:.1}, waist {:.1} cm under the shoulder \
         line, bust projection {:.1} cm; heavy: waist {:.1}, hip {:.1}",
        cb.height * 100.,
        cb.bust * 100.,
        cb.waist * 100.,
        cb.hip * 100.,
        (cb.shoulder_y - cb.waist_y) * 100.,
        cb.bust_projection * 100.,
        hb.waist * 100.,
        hb.hip * 100.
    );
    assert!((cb.height - 1.68).abs() < 0.005);
    assert!(
        cb.bust - cb.waist > 0.35 && cb.hip - cb.waist > 0.40,
        "{cb:?}"
    );
    assert!(hb.waist > hb.hip, "{hb:?}");
    let specs = [
        (
            "top",
            json!({"kind": "top", "fabric": "cotton", "silhouette": "fitted"}),
        ),
        (
            "dress",
            json!({"silhouette": "fitted", "straps": "short_sleeves"}),
        ),
        ("polo", json!({"kind": "polo"})),
        ("trousers", json!({"kind": "trousers"})),
    ];
    for (name, avatar) in [("curvy", &curvy), ("heavy", &heavy)] {
        for (kind, v) in &specs {
            let built = build(v, avatar);
            starts_clear(
                &built.template,
                &avatar.0,
                &format!("{kind} on the {name} body"),
            );
            let darts = bust_darts(&built.template);
            // A woven fitted top or dress keeps its bust darts over her contoured bust, none
            // over his chest; a knit polo has none.
            let expected = if name == "curvy" && matches!(*kind, "top" | "dress") {
                2
            } else {
                0
            };
            assert_eq!(darts, expected, "{kind} on the {name} body");
            if *kind == "trousers" && name == "heavy" {
                assert!(
                    built.notes.iter().any(|n| n.contains("wider than the hip")),
                    "{:?}",
                    built.notes
                );
            }
        }
    }
}

#[test]
fn a_shirt_collar_and_buttoned_front_compile_and_start_clear() {
    for (name, avatar) in [("muscular", muscular()), ("curvy", curvy())] {
        let built = build(
            &json!({"kind": "polo", "collar": "shirt_collar", "front_opening": "single_breasted",
                    "fabric": "cotton", "straps": "long_sleeves", "cuffs": "none"}),
            &avatar,
        );
        let t = &built.template;
        assert!(
            built.summary.starts_with("Built a shirt"),
            "{}",
            built.summary
        );
        // The front in two halves, each sewn to its placket all the way down.
        for id in [
            "bodice-front-right",
            "bodice-front-left",
            "placket-over",
            "placket-under",
            "collar-stand",
            "collar-fall",
        ] {
            assert!(t.panels.iter().any(|p| p.id == id), "{name}: no {id}");
        }
        assert!(!t.panels.iter().any(|p| p.id == "bodice-front"));
        // The fall folds down over the stand at the roll seam.
        assert!(
            t.seam_folds
                .get("collar-roll")
                .is_some_and(|f| f.angle > 180.)
        );
        let buttons = t
            .trims
            .iter()
            .filter(|x| matches!(x.kind, TrimKind::Button { .. }))
            .count();
        assert!(buttons >= 3, "{name}: {buttons} buttons");
        assert_eq!(
            t.tacks
                .iter()
                .filter(|k| k.id.starts_with(FASTEN_PREFIX))
                .count(),
            buttons
        );
        starts_clear(t, &avatar.0, &format!("the shirt on the {name} body"));
        // The `shirt` style is the same, with shirt cuffs (two more pieces).
        let styled = build(&json!({"kind": "shirt"}), &avatar);
        assert_eq!(styled.template.panels.len(), t.panels.len() + 2);
    }
}

#[test]
fn polo_fields_are_refused_where_they_do_not_belong() {
    let avatar = muscular();
    let body = Body::measure(&avatar.0, &avatar.1).unwrap();
    for (v, says) in [
        (
            json!({"kind": "top", "tipping_stripes": [{"color_rgb": [0, 0, 0], "width_mm": 8}]}),
            "polo",
        ),
        (json!({"kind": "dress", "placket": {"buttons": 3}}), "polo"),
        (
            json!({"kind": "jacket", "front_opening": "placket"}),
            "polos",
        ),
        (
            json!({"kind": "polo", "tipping_stripes": [
                {"color_rgb": [0, 0, 0], "width_mm": 8, "offset_mm": 0},
                {"color_rgb": [0, 0, 0], "width_mm": 8, "offset_mm": 12}
            ]}),
            "apart",
        ),
        (json!({"kind": "polo", "front_opening": "zip"}), "placket"),
        (json!({"kind": "polo", "collar": "hood"}), "polo_rib"),
    ] {
        let e = garment_spec::compile(&spec(&v), &body, None)
            .err()
            .unwrap_or_default();
        assert!(e.contains(says), "{v}: {e}");
    }
}
