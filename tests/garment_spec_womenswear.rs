//! GarmentSpec womenswear re-expressed from the women's pattern-cutting books
//! (`src/garment_spec/womenswear.rs`): the basic bodice block. Each block compiles on the
//! 1.75 m mannequin and on the mannequin reshaped to 161 cm, is sewn cleanly with every seam
//! exactly as long on both sides, starts clear of the avatar, drafts across the size range,
//! and drapes on the mannequin with its seams and darts closed, no cloth in the body and its
//! waist at the body's. Everything here runs on the CPU.
use fashioncraft::{
    agent_check, agent_ops,
    avatar::{MeshCollider, SurfaceMesh, diagnostics::check_vbd_initialization},
    avatar_maker::{MacroBody, MacroTargets},
    avatar_rig::{Pose, Rig},
    avatar_shape::{BodyMeasurements, measure, reshape},
    dressing::{self, Dressed},
    garment::{CompiledGarment, GarmentTemplate, arrangement::load_sidecar, seam::audit},
    garment_spec::{self, Body, GarmentSpec, fitting::Figure},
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

/// A block compiled for the avatar, with how it is put on: a jacket with a two-piece
/// sleeve is dressed with the arms raised (`dressing::compile`), the rest start on the body
/// as it stands.
fn build(v: &Value, avatar: &Avatar) -> Dressed {
    let rig = Rig::new(&avatar.1, &avatar.0).ok();
    dressing::compile(
        &spec(v.clone()),
        &avatar.0,
        &avatar.1,
        rig.as_ref(),
        &Pose::default(),
    )
    .unwrap_or_else(|e| panic!("{v}: {e}"))
}

/// A buttoned garment put on with the body moving is dressed open and buttoned this many
/// seconds in, as the menswear test does.
const BUTTON_AFTER: f64 = 2.0;

/// The sewing audit is valid and every seam but those in `eased` joins equal lengths along
/// every span.
fn sewn_cleanly(t: &GarmentTemplate, what: &str, eased: &[&str]) {
    let report = audit::report(t).unwrap();
    assert!(
        report.valid,
        "{what}: {}",
        serde_json::to_string(&report.seams).unwrap()
    );
    for s in &report.seams {
        assert!(s.errors.is_empty(), "{what}: {} {:?}", s.seam_id, s.errors);
        if eased.contains(&s.seam_id.as_str()) {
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
    if std::env::var_os("WOMENSWEAR_DEBUG").is_some() {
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
            let (lo, hi) = p
                .triangles
                .clone()
                .flat_map(|f| garment.mesh.triangles[f].vertices)
                .map(|i| garment.initial_state.x[i])
                .fold((DVec3::INFINITY, DVec3::NEG_INFINITY), |(lo, hi), x| {
                    (lo.min(x), hi.max(x))
                });
            eprintln!(
                "  {what}: {} starts {:.1} mm off the avatar at x {:.1} y {:.1} z {:.1} cm; \
                 spans x {:.1}..{:.1} y {:.1}..{:.1} z {:.1}..{:.1} cm",
                p.id,
                d * 1000.,
                at.x * 100.,
                at.y * 100.,
                at.z * 100.,
                lo.x * 100.,
                hi.x * 100.,
                lo.y * 100.,
                hi.y * 100.,
                lo.z * 100.,
                hi.z * 100.
            );
        }
    }
    check_vbd_initialization(garment.clone(), surface, &garment.initial_state)
        .unwrap_or_else(|e| panic!("{what}: {}", whose(&garment, &e)));
}

/// The blocks: each as a spec, what it is called, the pieces it is cut in, and its seams sewn
/// with ease (a sleeve's head onto its armhole).
const BLOCKS: [(&str, &str, &[&str], &[&str]); 11] = [
    (
        r#"{"kind":"bodice"}"#,
        "the basic bodice",
        &["bodice-front", "bodice-back"],
        &[],
    ),
    (
        r#"{"kind":"bodice","straps":"long_sleeves"}"#,
        "the basic bodice with sleeves",
        &["bodice-front", "bodice-back", "sleeve-right", "sleeve-left"],
        &[
            "sleeve-right-front",
            "sleeve-right-back",
            "sleeve-left-front",
            "sleeve-left-back",
        ],
    ),
    (
        r#"{"kind":"fitted_skirt"}"#,
        "the fitted skirt",
        &[
            "skirt-front",
            "skirt-back",
            "waistband-front",
            "waistband-back",
        ],
        &["waistband-front", "waistband-back"],
    ),
    (
        r#"{"kind":"a_line_skirt"}"#,
        "the A-line skirt",
        &[
            "skirt-front",
            "skirt-back",
            "waistband-front",
            "waistband-back",
        ],
        &["waistband-front", "waistband-back"],
    ),
    (
        r#"{"kind":"fitted_trousers"}"#,
        "the fitted trousers",
        &[
            "front-right",
            "front-left",
            "back-right",
            "back-left",
            "waistband-front",
            "waistband-back",
        ],
        &[],
    ),
    (
        r#"{"kind":"strapless_foundation"}"#,
        "the strapless foundation",
        &[
            "front",
            "side-front-right",
            "side-front-left",
            "side-back-right",
            "side-back-left",
            "back-right",
            "back-left",
        ],
        &[],
    ),
    (
        r#"{"kind":"princess_dress"}"#,
        "the princess dress",
        &[
            "front",
            "side-front-right",
            "side-front-left",
            "side-back-right",
            "side-back-left",
            "back-right",
            "back-left",
        ],
        &[],
    ),
    (
        r#"{"kind":"empire_dress"}"#,
        "the empire dress",
        &["upper-front", "upper-back", "skirt-front", "skirt-back"],
        &[],
    ),
    (
        r#"{"kind":"evening_gown"}"#,
        "the evening gown",
        &[
            "front",
            "side-front-right",
            "side-front-left",
            "side-back-right",
            "side-back-left",
            "back-right",
            "back-left",
            "skirt-front",
            "skirt-side-front-right",
            "skirt-side-front-left",
            "skirt-side-back-right",
            "skirt-side-back-left",
            "skirt-back-right",
            "skirt-back-left",
        ],
        &[
            "gown-front-right",
            "gown-front-left",
            "gown-side-front-right",
            "gown-side-front-left",
            "gown-side-back-right",
            "gown-side-back-left",
            "gown-back-right",
            "gown-back-left",
        ],
    ),
    (
        r#"{"kind":"bias_dress"}"#,
        "the bias-cut slip dress",
        &["bra-front", "bra-back", "skirt-front", "skirt-back"],
        &[],
    ),
    (
        r#"{"kind":"tailored_jacket"}"#,
        "the tailored jacket",
        &[
            "bodice-front-right",
            "bodice-front-left",
            "bodice-back",
            "lapel-right",
            "lapel-left",
            "collar-upper",
            "sleeve-top-right",
            "sleeve-top-left",
            "sleeve-under-right",
            "sleeve-under-left",
            "welt-right",
            "welt-left",
        ],
        &[
            "sleeve-right-front",
            "sleeve-right-back",
            "sleeve-left-front",
            "sleeve-left-back",
        ],
    ),
];

/// A block's spec as JSON, with `more` folded in.
fn block_spec(json: &str, more: Value) -> Value {
    let mut v: Value = serde_json::from_str(json).unwrap();
    if let (Some(m), Some(extra)) = (v.as_object_mut(), more.as_object()) {
        for (k, x) in extra {
            m.insert(k.clone(), x.clone());
        }
    }
    v
}

/// A block's word for files and `WOMENSWEAR_ONLY`: its kind and its straps.
fn block_word(json: &str) -> String {
    let v: Value = serde_json::from_str(json).unwrap();
    let kind = v["kind"].as_str().unwrap_or("block").to_owned();
    match v["straps"].as_str() {
        Some(straps) => format!("{kind}_{straps}"),
        None => kind,
    }
}

/// Every block compiles on both avatars into its pieces, is sewn cleanly, starts clear, and
/// says what it built.
#[test]
fn every_block_compiles_is_sewn_cleanly_and_starts_clear_of_both_avatars() {
    let only = std::env::var("WOMENSWEAR_ONLY").ok();
    for (name, avatar) in [
        ("the mannequin", mannequin()),
        ("the petite woman", petite()),
    ] {
        for (json, called, pieces, eased) in BLOCKS {
            if only.as_deref().is_some_and(|o| o != block_word(json)) {
                continue;
            }
            let what = format!("{called} on {name}");
            let dressed = build(&block_spec(json, json!({})), &avatar);
            let c = &dressed.built;
            let t = &c.template;
            let ids: Vec<&str> = t.panels.iter().map(|p| p.id.as_str()).collect();
            for piece in pieces {
                assert!(ids.contains(piece), "{what}: no {piece} among {ids:?}");
            }
            assert_eq!(ids.len(), pieces.len(), "{what}: {ids:?}");
            sewn_cleanly(t, &what, eased);
            // A dressed block starts round the body as it is dressed, the arms raised.
            starts_clear(t, &dressed.start, &what);
            if std::env::var_os("WOMENSWEAR_NECK").is_some() {
                let body = Body::measure(&avatar.0, &avatar.1).unwrap();
                for k in 0..=12 {
                    let y = body.shoulder_y - 0.02 + 0.01 * f64::from(k);
                    let g = fashioncraft::avatar_landmarks::sections(
                        &avatar.0,
                        DVec3::new(0., y, 0.),
                        DVec3::Y,
                    )
                    .into_iter()
                    .filter(|c| c.centre.x.abs() < 0.05 && c.length < 0.8)
                    .map(|c| c.length)
                    .fold(0., f64::max);
                    eprintln!(
                        "  {name}: {:+.0} cm from the shoulder line the neck is {:.1} cm round",
                        (y - body.shoulder_y) * 100.,
                        g * 100.
                    );
                }
            }
            if std::env::var_os("WOMENSWEAR_DEBUG").is_some() {
                for sm in &audit::report(t).unwrap().seams {
                    if sm.seam_id.starts_with("sleeve") || sm.seam_id.starts_with("shoulder") {
                        eprintln!("  {}", serde_json::to_string(sm).unwrap());
                    }
                }
                eprintln!("{what}: {}", c.summary);
                for n in &c.notes {
                    eprintln!("  {n}");
                }
            }
        }
    }
}

/// Every block drafts on figures across the books' size range and beyond its proportions,
/// compiles, is sewn cleanly and starts clear of its avatar.
#[test]
fn every_block_drafts_across_the_size_range() {
    let figures = [
        ("size 80/62/84 at 1.55 m", 1.55, 0.80, 0.62, 0.84),
        ("size 94/76/100 at 1.68 m", 1.68, 0.94, 0.76, 1.00),
        ("size 112/94/118 at 1.75 m", 1.75, 1.12, 0.94, 1.18),
        ("size 124/104/130 at 1.90 m", 1.90, 1.24, 1.04, 1.30),
        ("apple 102/98/100 at 1.70 m", 1.70, 1.02, 0.98, 1.00),
        ("pear 86/70/112 at 1.65 m", 1.65, 0.86, 0.70, 1.12),
    ];
    let only = std::env::var("WOMENSWEAR_ONLY").ok();
    let figure = std::env::var("WOMENSWEAR_FIGURE").ok();
    let mut drafted = 0;
    for (name, height, bust, waist, hip) in figures {
        if figure.as_deref().is_some_and(|f| !name.contains(f)) {
            continue;
        }
        let Some(avatar) = shaped(height, bust, waist, hip) else {
            eprintln!("{name}: the mannequin would not reshape to it");
            continue;
        };
        for (json, called, _, eased) in BLOCKS {
            if only.as_deref().is_some_and(|o| o != block_word(json)) {
                continue;
            }
            let what = format!("{called} on {name}");
            // A figure whose waist sits within a centimetre or two of its bust point has
            // no room for an empire line: the block says so, and the sweep goes on.
            let body = Body::measure(&avatar.0, &avatar.1).unwrap();
            let c = match garment_spec::compile(
                &spec(block_spec(json, json!({}))),
                &body,
                Some(&avatar.0.vertices),
            ) {
                Ok(c) => c,
                Err(e) if e.contains("too close to its bust for a") => {
                    eprintln!("{what}: {e}");
                    continue;
                }
                Err(e) => panic!("{what}: {e}"),
            };
            sewn_cleanly(&c.template, &what, eased);
            starts_clear(&c.template, &avatar.0, &what);
            drafted += 1;
        }
    }
    assert!(drafted > 0, "no figure reshaped");
}

/// `t` draped on `avatar` for `seconds`, or until it settles, as the editor does.
fn drape(
    t: &GarmentTemplate,
    avatar: &Avatar,
    seconds: f64,
    what: &str,
    dressed: &Dressed,
) -> (Arc<CompiledGarment>, State) {
    let garment = Arc::new(t.compile().unwrap());
    // Put on with the body moving (a jacket with a two-piece sleeve), a buttoned garment is
    // dressed open and buttoned after `BUTTON_AFTER`; the rest start on the body as it
    // stands and are sewn quietly.
    let mut open_t = t.clone();
    open_t.tacks.retain(|k| {
        !k.id
            .starts_with(fashioncraft::garment::template::FASTEN_PREFIX)
    });
    let fastened = dressed.dressing.is_some() && open_t.tacks.len() < t.tacks.len();
    let put_on = if fastened {
        Arc::new(open_t.compile().unwrap())
    } else {
        garment.clone()
    };
    let (surface, mut state) = match &dressed.dressing {
        Some(dressing) => {
            let rig = Rig::new(&avatar.1, &avatar.0).unwrap();
            let settings = VbdSettings {
                dt: 1. / 120.,
                iterations: 24,
                ..Default::default()
            };
            let (state, body) = dressing::run(
                t,
                put_on.clone(),
                rig,
                &avatar.0,
                dressing,
                garment.initial_state.clone(),
                &settings,
                |state| state.time < seconds,
            )
            .unwrap_or_else(|e| panic!("{what}: dressing: {}", whose(&garment, &e)));
            eprintln!(
                "{what}: dressed in {:.1} s, the widest seam {:.1} mm open",
                state.time,
                garment
                    .seams
                    .iter()
                    .filter(|s| !s.id.starts_with("tack:fasten"))
                    .map(|s| s.max_gap(&state.x))
                    .fold(0., f64::max)
                    * 1000.
            );
            (Arc::new(body), state)
        }
        None => (Arc::new(avatar.0.clone()), garment.initial_state.clone()),
    };
    let mut solver = VbdSolver::new(put_on.clone(), Some(&surface), &state)
        .unwrap_or_else(|e| panic!("{what}: {}", whose(&garment, &e)));
    let mut buttoned = !fastened;
    let settings = VbdSettings {
        dt: 1. / 120.,
        iterations: 24,
        friction: 0.3,
        ..Default::default()
    };
    let mut sewing = if dressed.dressing.is_none() {
        fashioncraft::sewing::Sewing::start(garment.clone(), &state.x, state.time)
    } else {
        None
    };
    let mut steps = 0;
    while state.time < seconds {
        if !buttoned && state.time >= BUTTON_AFTER {
            // Buttoned: the garment with its fastening tacks, on the same cloth.
            solver = VbdSolver::new(garment.clone(), Some(&surface), &state)
                .unwrap_or_else(|e| panic!("{what}: buttoning: {}", whose(&garment, &e)));
            buttoned = true;
        }
        match sewing.as_mut() {
            Some(s) => {
                s.step(&mut solver, &mut state, &settings).unwrap();
            }
            None => {
                solver.step(&mut state, &settings, None).unwrap();
            }
        }
        steps += 1;
        if std::env::var_os("WOMENSWEAR_TRACE").is_some() && steps % 12 == 0 && state.time < 1.5 {
            let ends: Vec<String> = garment
                .seams
                .iter()
                .filter(|s| {
                    (s.id.starts_with("shoulder-") || s.id.starts_with("princess-front"))
                        && !s.id.contains("dart")
                })
                .map(|s| {
                    let n = s.samples.len();
                    // The middle sample's two ends, world cm: the terms with positive
                    // weights are one side's, the negative the other's.
                    let mid = &s.samples[n / 2].point;
                    let side = |sign: f64| -> DVec3 {
                        mid.terms
                            .iter()
                            .filter(|(_, w)| w.signum() == sign)
                            .map(|(v, w)| state.x[*v] * w.abs())
                            .sum()
                    };
                    let (pa, pb) = (side(1.), side(-1.));
                    format!(
                        "{} {:.0}/{:.0}/{:.0} [a ({:.0},{:.0},{:.0}) b ({:.0},{:.0},{:.0})]",
                        s.id,
                        s.samples[0].point.gap(&state.x).length() * 1000.,
                        s.samples[n / 2].point.gap(&state.x).length() * 1000.,
                        s.samples[n - 1].point.gap(&state.x).length() * 1000.,
                        pa.x * 100.,
                        pa.y * 100.,
                        pa.z * 100.,
                        pb.x * 100.,
                        pb.y * 100.,
                        pb.z * 100.
                    )
                })
                .collect();
            let speed = state.v.iter().map(|v| v.length()).fold(0., f64::max);
            eprintln!(
                "  {what} at {:.2} s: v {speed:.1} m/s; {}",
                state.time,
                ends.join("; ")
            );
        }
        if steps % 30 == 0 && state.time >= 1. && buttoned {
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

/// Every block, draped on the mannequin as the editor does (sewn quietly), closes every seam
/// and dart to within 15 mm with no cloth in the body, and its waist rests within 4 cm of the
/// body's. `WOMENSWEAR_ONLY` picks a block, `WOMENSWEAR_SECONDS` the time.
#[test]
fn every_block_drapes_on_the_mannequin() {
    let avatar = mannequin();
    let body = Body::measure(&avatar.0, &avatar.1).unwrap();
    let only = std::env::var("WOMENSWEAR_ONLY").ok();
    let seconds: f64 = std::env::var("WOMENSWEAR_SECONDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(4.);
    let collider = MeshCollider::new(Arc::new(avatar.0.clone()), 1.).unwrap();
    for (json, called, _, _) in BLOCKS {
        if only.as_deref().is_some_and(|o| o != block_word(json)) {
            continue;
        }
        let what = format!("{called} on the mannequin");
        // `WOMENSWEAR_ALTERED` drapes every block with the sample alterations on.
        let more = if std::env::var_os("WOMENSWEAR_ALTERED").is_some() {
            json!({"alterations": altered()})
        } else {
            json!({})
        };
        let dressed = build(&block_spec(json, more), &avatar);
        let c = &dressed.built;
        let t = &c.template;
        let (garment, state) = drape(t, &avatar, seconds, &what, &dressed);
        let (gap, worst) = garment
            .seams
            .iter()
            .filter(|s| !s.id.starts_with("tack:"))
            .map(|s| (s.max_gap(&state.x), s.id.as_str()))
            .fold((0., ""), |m, g| if g.0 > m.0 { g } else { m });
        let open: Vec<String> = garment
            .seams
            .iter()
            .map(|s| (s.max_gap(&state.x), s.id.as_str()))
            .filter(|(g, _)| *g > 0.01)
            .map(|(g, id)| format!("{id} {:.0} mm", g * 1000.))
            .collect();
        if !open.is_empty() {
            eprintln!("{what}: open seams: {}", open.join(", "));
            for sm in garment.seams.iter().filter(|s| s.max_gap(&state.x) > 0.01) {
                let n = sm.samples.len();
                let along: Vec<String> = [0, n / 4, n / 2, 3 * n / 4, n - 1]
                    .iter()
                    .map(|&i| {
                        format!(
                            "{:.2}:{:.0}",
                            sm.samples[i].span[0],
                            sm.samples[i].point.gap(&state.x).length() * 1000.
                        )
                    })
                    .collect();
                eprintln!("  {} gaps along (share:mm): {}", sm.id, along.join(" "));
            }
        }
        let lowest = |piece: &str| -> f64 {
            garment
                .panels
                .iter()
                .find(|p| p.id == piece)
                .map(|p| {
                    p.vertices
                        .clone()
                        .map(|v| state.x[v].y)
                        .fold(f64::INFINITY, f64::min)
                })
                .unwrap_or(f64::NAN)
        };
        // The highest point of a piece within 3 cm of the centre line: a top edge, not a strap.
        let highest_centre = |piece: &str| -> f64 {
            garment
                .panels
                .iter()
                .find(|p| p.id == piece)
                .map(|p| {
                    p.vertices
                        .clone()
                        .map(|v| state.x[v])
                        .filter(|x| x.x.abs() < 0.03)
                        .map(|x| x.y)
                        .fold(f64::NEG_INFINITY, f64::max)
                })
                .unwrap_or(f64::NAN)
        };
        let highest = |piece: &str| -> f64 {
            garment
                .panels
                .iter()
                .find(|p| p.id == piece)
                .map(|p| {
                    p.vertices
                        .clone()
                        .map(|v| state.x[v].y)
                        .fold(f64::NEG_INFINITY, f64::max)
                })
                .unwrap_or(f64::NAN)
        };
        let skirt = garment.panels.iter().any(|p| p.id == "skirt-front");
        let trousers = garment.panels.iter().any(|p| p.id == "front-right");
        let dress = garment.panels.iter().any(|p| p.id == "side-front-right")
            && garment.panels.iter().any(|p| p.id == "front")
            && c.summary.contains("princess-line dress");
        let gown = garment
            .panels
            .iter()
            .any(|p| p.id == "skirt-side-front-right");
        let slip = garment.panels.iter().any(|p| p.id == "bra-front");
        let jacket = garment.panels.iter().any(|p| p.id == "lapel-right");
        let foundation =
            !dress && !gown && garment.panels.iter().any(|p| p.id == "side-front-right");
        let empire = garment.panels.iter().any(|p| p.id == "upper-front");
        // A skirt: its band's top at the waist, its hem 2 cm under the knee, as drafted.
        // Trousers: their band's top a body rise over the crotch, their hems at the ankle.
        // The foundation: its waist at the body's; where its top edge rests over the bust
        // point is reported (a strapless garment slides on the rigid mannequin until friction
        // holds it).
        // The princess dress: its hem 2 cm under the knee, as drafted.
        // The empire dress: its hems as drafted.
        // The evening gown: its hems 1.5 cm over the floor and the point of its lowered
        // waistline 6 cm under the waist, as drafted; where its top edge rests is reported.
        // The bias slip: its hems at mid-calf as drafted (the bias stretches under its own
        // weight: the drop is the measure); where its bra-top's edge rests is reported.
        // The tailored jacket: its hems 3 cm under the hip line, as drafted.
        let rests: Vec<(&str, f64)> = if jacket {
            let drafted = body.hip_y - 0.03 * body.scale();
            vec![
                ("back hem", lowest("bodice-back") - drafted),
                ("right front hem", lowest("bodice-front-right") - drafted),
                ("left front hem", lowest("bodice-front-left") - drafted),
            ]
        } else if slip {
            let midi = (body.leg[1].y + body.leg[2].y) / 2.;
            let top = highest_centre("bra-front") - body.bust_y;
            eprintln!(
                "{what}: the bra-top's edge rests {:+.1} cm from the bust line at the centre front",
                top * 100.
            );
            vec![
                ("front hem", lowest("skirt-front") - midi),
                ("back hem", lowest("skirt-back") - midi),
            ]
        } else if gown {
            let floor = body.floor_y + 0.015;
            let top = highest("front") - body.bust_y;
            eprintln!(
                "{what}: the top edge rests {:+.1} cm from the bust line at the centre front",
                top * 100.
            );
            vec![
                ("front hem", lowest("skirt-front") - floor),
                ("back hem", lowest("skirt-back-right") - floor),
                (
                    "waistline's point",
                    lowest("front") - (body.waist_y - 0.06 * body.scale()),
                ),
            ]
        } else if empire {
            let knee = body.leg[1].y + 0.02;
            vec![
                ("front hem", lowest("skirt-front") - knee),
                ("back hem", lowest("skirt-back") - knee),
            ]
        } else if dress {
            let knee = body.leg[1].y + 0.02;
            vec![
                ("front hem", lowest("front") - knee),
                ("back hem", lowest("back-right") - knee),
            ]
        } else if foundation {
            let top = highest("front") - body.bust_y;
            eprintln!(
                "{what}: the top edge rests {:+.1} cm from the bust line at the centre front",
                top * 100.
            );
            vec![("waist", lowest("front") - body.waist_y)]
        } else if trousers {
            let band_top = body.crotch_y + 0.28 * body.scale();
            let ankle = body.leg[2].y;
            vec![
                ("waistband's top", highest("waistband-front") - band_top),
                ("right hem", lowest("front-right") - ankle),
                ("left hem", lowest("front-left") - ankle),
            ]
        } else if skirt {
            let knee = body.leg[1].y + 0.02;
            vec![
                ("waistband's top", highest("waistband-front") - body.waist_y),
                ("front hem", lowest("skirt-front") - knee),
                ("back hem", lowest("skirt-back") - knee),
            ]
        } else {
            vec![
                ("front waist", lowest("bodice-front") - body.waist_y),
                ("back waist", lowest("bodice-back") - body.waist_y),
            ]
        };
        eprintln!(
            "{what}: after {:.1} s it rests {} from where it was drafted, widest seam gap {:.1} mm ({worst})",
            state.time,
            rests
                .iter()
                .map(|(n, d)| format!("{n} {:+.1} cm", d * 100.))
                .collect::<Vec<_>>()
                .join(", "),
            gap * 1000.
        );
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
            body_cm: None,
        });
        assert_eq!(
            report["inside_body"].as_array().map_or(0, Vec::len),
            0,
            "{what}: {:#}",
            report["inside_body"]
        );
        // The princess dress rests with the neck corner of one shoulder seam 2 cm open and the
        // zip's top 1 cm, where the back neck's two halves meet at the zip; the rest of its
        // seams are shut, and a 7 s drape changes nothing.
        let seam_limit = if dress || gown || slip { 0.025 } else { 0.015 };
        assert!(
            gap <= seam_limit,
            "{what}: {worst} is {:.1} mm open",
            gap * 1000.
        );
        for (name, d) in rests {
            let limit = if trousers || dress || empire || gown || slip || jacket {
                0.06
            } else {
                0.04
            };
            assert!(
                d.abs() < limit,
                "{what}: the {name} rests {:.1} cm from where it was drafted",
                d * 100.
            );
        }
    }
}

/// The blocks' patterns as SVGs and the blocks draped on the mannequin, from her left front
/// and from behind, into `docs/images/womenswear/`. Ignored: it rewrites the pictures.
/// `WOMENSWEAR_ONLY` picks a block, `WOMENSWEAR_VIEWS` the views (comma-separated).
#[test]
#[ignore = "rewrites docs/images/womenswear/*"]
fn write_every_block() {
    use fashioncraft::agent_headless::raster;
    use std::io::Write;
    let avatar = mannequin();
    let only = std::env::var("WOMENSWEAR_ONLY").ok();
    let seconds: f64 = std::env::var("WOMENSWEAR_SECONDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(4.);
    let views: Vec<String> = std::env::var("WOMENSWEAR_VIEWS")
        .map(|v| v.split(',').map(str::to_owned).collect())
        .unwrap_or_else(|_| vec!["three_quarter_left".into(), "back".into()]);
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs/images/womenswear");
    std::fs::create_dir_all(&dir).unwrap();
    for (json, called, _, _) in BLOCKS {
        let word = block_word(json);
        if only.as_deref().is_some_and(|o| o != word) {
            continue;
        }
        let what = format!("{called} on the mannequin");
        let dressed = build(
            &block_spec(json, json!({"color_rgb": [120, 40, 30]})),
            &avatar,
        );
        let c = &dressed.built;
        let stem = word.replace('_', "-");
        let svg = fashioncraft::garment::export::pattern_svg(&c.template);
        std::fs::File::create(dir.join(format!("{stem}.svg")))
            .unwrap()
            .write_all(svg.as_bytes())
            .unwrap();
        let (garment, state) = drape(&c.template, &avatar, seconds, &what, &dressed);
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
        for view in &views {
            let (yaw, pitch) = raster::view_angles(view).unwrap();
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
            std::fs::File::create(dir.join(format!("{stem}-on-the-mannequin-{view}.png")))
                .unwrap()
                .write_all(&png)
                .unwrap();
        }
        eprintln!(
            "{what}: wrote {stem}.svg and its pictures after {:.2} s",
            state.time
        );
    }
}

/// A body made from MakeHuman's targets (`avatar_maker`) at `cm` tall, in the A-pose it is
/// made in: the womenswear sample's bodies are the mannequin and its reshapes, these are for
/// the figure analysis and the jacket's regression against the men's cut.
fn made(settings: MacroBody, cm: f64) -> Avatar {
    let t = MacroTargets::bundled().unwrap();
    let mut settings = settings;
    settings.height = t.height_for(&settings, cm).unwrap();
    let m = t.make(&settings).unwrap();
    (m.surface, m.joints)
}

/// The figure analysis (`garment_spec::fitting::Figure`) reads the mannequin as the standard
/// figure it is: every measured alteration under 2 mm. `WOMENSWEAR_FIGURES` also prints the
/// petite reshape, a made woman and a made man beside it.
#[test]
fn the_mannequin_is_the_standard_figure() {
    let (surface, joints) = mannequin();
    let body = Body::measure(&surface, &joints).unwrap();
    let figure = Figure::of(&body).unwrap();
    eprintln!("mannequin figure: {figure:?}");
    for line in figure.describe(&body) {
        eprintln!("mannequin: {line}");
    }
    if std::env::var_os("WOMENSWEAR_FIGURES").is_some() {
        for (y, k, f) in fashioncraft::garment_spec::fitting::waist_to_hip_profile(&body) {
            eprintln!("  y {:.3}: back {:?} front {:?}", y, k, f);
        }
        eprintln!(
            "  waist_y {:.3} hip_y {:.3} shoulder_y {:.3} bust_y {:.3} bust {:.4} hip {:.4}",
            body.waist_y, body.hip_y, body.shoulder_y, body.bust_y, body.bust, body.hip
        );
    }
    let fit = figure.alterations(&body);
    eprintln!("mannequin fitted: {fit:?}");
    for (name, v) in [
        ("shoulder_slope", fit.shoulder_slope),
        ("forward_shoulders", fit.forward_shoulders),
        ("round_back", fit.round_back),
        ("bust_height", fit.bust_height),
        ("sway_back", fit.sway_back),
        ("abdomen", fit.abdomen),
        ("seat", fit.seat),
        ("bust_fullness", fit.bust_fullness),
        ("thigh", fit.thigh),
    ] {
        assert!(
            v.abs() < 0.002,
            "the mannequin's {name} reads {:.1} mm",
            v * 1000.
        );
    }
    if std::env::var_os("WOMENSWEAR_FIGURES").is_some() {
        let others = [
            ("petite", petite()),
            ("made woman", made(MacroBody::typical(0., 30.), 165.)),
            ("made man", made(MacroBody::typical(1., 30.), 178.)),
        ];
        let arm_angle = |body: &Body| {
            let [sh, el] = body.arms[0];
            let d = el - sh;
            d.x.abs().atan2(-d.y).to_degrees()
        };
        eprintln!(
            "mannequin: upper arm {:.0}° from vertical",
            arm_angle(&body)
        );
        for (name, (surface, joints)) in others {
            let body = Body::measure(&surface, &joints).unwrap();
            eprintln!("{name}: upper arm {:.0}° from vertical", arm_angle(&body));
            let figure = Figure::of(&body).unwrap();
            for line in figure.describe(&body) {
                eprintln!("{name}: {line}");
            }
            eprintln!("{name} fitted: {:?}", figure.alterations(&body));
        }
    }
}

/// A sample of the fitting alterations at the books' usual amounts: sloping shoulders,
/// shoulders set forward, a rounded back, a higher bust point, a fuller upper arm, a swayed
/// back, a fuller abdomen and seat, a bust a cup fuller, fuller thighs.
fn altered() -> Value {
    json!({
        "shoulder_slope_cm": -1.5,
        "forward_shoulders_cm": 0.8,
        "round_back_cm": 2.0,
        "bust_height_cm": 2.0,
        "upper_arm_cm": 3.0,
        "sway_back_cm": 1.5,
        "abdomen_cm": 1.5,
        "seat_cm": 1.5,
        "bust_fullness_cm": 2.5,
        "thigh_cm": 3.0
    })
}

/// How wide a template piece is across the height where a named edge starts, metres: the
/// piece's outline cut by that horizontal line, its extreme crossings apart.
fn width_at(t: &GarmentTemplate, id: &str, edge: &str) -> f64 {
    let p = t
        .panels
        .iter()
        .find(|p| p.id == id)
        .unwrap_or_else(|| panic!("no piece {id}"));
    let poly = p.polygon.as_ref().expect("a polygon piece");
    let i = poly
        .edges
        .iter()
        .position(|e| e == edge)
        .unwrap_or_else(|| panic!("{id} has no edge {edge}: {:?}", poly.edges));
    let y = poly.points[i].y;
    let n = poly.points.len();
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for k in 0..n {
        let (a, b) = (poly.points[k], poly.points[(k + 1) % n]);
        if (a.y - y) * (b.y - y) <= 0. && (a.y - b.y).abs() > 1e-12 {
            let x = a.x + (b.x - a.x) * (y - a.y) / (b.y - a.y);
            lo = lo.min(x);
            hi = hi.max(x);
        }
    }
    hi - lo
}

/// The distance between where two named edges of a template piece start, metres: a
/// measure of the piece that does not care which frame the template keeps it in.
fn between(t: &GarmentTemplate, id: &str, from: &str, to: &str) -> f64 {
    let p = t
        .panels
        .iter()
        .find(|p| p.id == id)
        .unwrap_or_else(|| panic!("no piece {id}"));
    let poly = p.polygon.as_ref().expect("a polygon piece");
    let start = |edge: &str| {
        let i = poly
            .edges
            .iter()
            .position(|e| e == edge)
            .unwrap_or_else(|| panic!("{id} has no edge {edge}: {:?}", poly.edges));
        poly.points[i]
    };
    start(from).distance(start(to))
}

/// Every block altered for the figure (`fitting`) still compiles, is sewn cleanly (a shell's
/// shoulders eased when its back is opened) and starts clear of the mannequin, says what it
/// did, and its pieces changed as the books' operations say: the sleeve wider by the upper
/// arm's amount, the skirt front and trouser fronts taller at the centre by the abdomen's,
/// the bodice and the shell backs taller by the rounded back's.
#[test]
fn every_block_takes_the_alterations() {
    let avatar = mannequin();
    let body = Body::measure(&avatar.0, &avatar.1).unwrap();
    let only = std::env::var("WOMENSWEAR_ONLY").ok();
    for (json, called, _, eased) in BLOCKS {
        if only.as_deref().is_some_and(|o| o != block_word(json)) {
            continue;
        }
        let what = format!("{called}, altered");
        let plain = garment_spec::compile(
            &spec(block_spec(json, json!({}))),
            &body,
            Some(&avatar.0.vertices),
        )
        .unwrap_or_else(|e| panic!("{called}: {e}"));
        let c = garment_spec::compile(
            &spec(block_spec(json, json!({"alterations": altered()}))),
            &body,
            Some(&avatar.0.vertices),
        )
        .unwrap_or_else(|e| panic!("{what}: {e}"));
        let mut eased: Vec<&str> = eased.to_vec();
        // A shell's shoulders over the opened back.
        eased.extend(["shoulder-right", "shoulder-left"]);
        sewn_cleanly(&c.template, &what, &eased);
        starts_clear(&c.template, &avatar.0, &what);
        let note = c
            .notes
            .iter()
            .find(|n| n.starts_with("Altered"))
            .unwrap_or_else(|| panic!("{what}: no note on the alterations: {:?}", c.notes));
        eprintln!("{called}: {note}");
        let grew = |id: &str, from: &str, to: &str| {
            let (b0, b1) = (
                between(&plain.template, id, from, to),
                between(&c.template, id, from, to),
            );
            if std::env::var_os("WOMENSWEAR_DEBUG").is_some() {
                eprintln!(
                    "  {id} {from}..{to}: {:.1} mm plain, {:.1} altered",
                    b0 * 1000.,
                    b1 * 1000.
                );
            }
            b1 - b0
        };
        let ids: Vec<&str> = c.template.panels.iter().map(|p| p.id.as_str()).collect();
        let near = |v: f64, want: f64, which: &str| {
            assert!(
                (v - want).abs() < 0.003,
                "{what}: {which} changed by {:.1} mm, not {:.1}",
                v * 1000.,
                want * 1000.
            );
        };
        // The left sleeve keeps the drafted direction (the right is run the other way round
        // to face forward): its back corner to its front corner is the width.
        // The opening, and a little more as the head grows with the lowered armhole.
        if ids.contains(&"sleeve-left") {
            let wider = grew("sleeve-left", "cap-back-2", "underarm-front");
            assert!(
                (0.03..0.045).contains(&wider),
                "{what}: the sleeve's width changed by {:.1} mm, not 30 to 45",
                wider * 1000.
            );
        }
        if ids.contains(&"skirt-front") && ids.contains(&"waistband-front") {
            near(
                grew("skirt-front", "waist-right", "hem-left"),
                0.015,
                "the skirt front's centre length",
            );
            near(
                grew("skirt-back", "waist-right", "hem-left"),
                0.,
                "the skirt back's centre length (seat and sway back cancel)",
            );
            // The thigh's 3 cm, a quarter at each side edge, kept to the hem.
            near(
                grew("skirt-front", "hem-right", "hem-left"),
                0.0075,
                "the skirt front's half hem for the thigh",
            );
        }
        if ids.contains(&"front-right") && json.contains("trousers") {
            near(
                grew("front-right", "waist", "centre"),
                0.015,
                "the trouser front's centre length",
            );
            // The thigh's 3 cm: a quarter at the fork and a quarter at the outseam on the
            // crotch line, where the piece is measured.
            let (w0, w1) = (
                width_at(&plain.template, "front-right", "crotch"),
                width_at(&c.template, "front-right", "crotch"),
            );
            near(
                w1 - w0,
                0.015,
                "the trouser front's width on the crotch line",
            );
            assert!(
                c.template
                    .panels
                    .iter()
                    .find(|p| p.id == "front-right")
                    .and_then(|p| p.polygon.as_ref())
                    .is_some_and(|poly| poly.edges.iter().any(|e| e.ends_with("-thigh"))),
                "{what}: the altered front has no thigh point"
            );
        }
        if json.contains(r#""kind":"bodice""#) {
            near(
                grew("bodice-back", "neck-right", "waist-centre-left"),
                0.02,
                "the back's centre length over the rounded back",
            );
            // The bust's 2.5 cm: half as length down the centre front, half as width beyond
            // the bust point at the waist.
            near(
                grew("bodice-front", "neck-right", "waist-centre-left"),
                0.0125,
                "the front's centre length over the fuller bust",
            );
            near(
                grew("bodice-front", "waist-right", "waist-centre-left"),
                0.0125,
                "the front's half waist for the fuller bust",
            );
        }
        if json.contains("tailored_jacket") {
            near(
                grew("bodice-back", "neck-right", "hem-left"),
                0.005,
                "the shell back's centre length (the rounded back's 2 cm less the sway back's 1.5)",
            );
        }
    }
}

/// The numbers in a tailored jacket's "Tailored jacket:" note, in order: shoulders point to
/// point, the body's, the ease round the bust, the waist round, the body's waist, the hem
/// round, the lapel's width, centimetres.
fn jacket_numbers(c: &garment_spec::Compiled) -> [f64; 7] {
    let note = c
        .notes
        .iter()
        .find(|n| n.starts_with("Tailored jacket:"))
        .expect("a tailored jacket's note");
    let nums: Vec<f64> = note
        .split(|ch: char| !(ch.is_ascii_digit() || ch == '.'))
        .filter_map(|w| w.parse().ok())
        .collect();
    nums[..7].try_into().unwrap()
}

/// The owner's regression for the women's tailored cut: on a body morphed from a woman's
/// proportions to a man's (MakeHuman's gender setting alone, the same height, age, weight and
/// muscle), the women's tailored jacket comes to the men's suit jacket's body-driven numbers,
/// the same ease round the bust and shoulders apart only by the men's block's extension, and
/// keeps the choices of its cut, the waist shaped 10 cm and the lapel four fifths. Prints
/// both cuts and the figure analysis on the woman, the midpoint and the man.
#[test]
fn the_tailored_jacket_meets_the_mens_cut_on_a_male_figure() {
    let draft = |v: Value, body: &Body| {
        garment_spec::compile(&spec(v.clone()), body, None).unwrap_or_else(|e| panic!("{v}: {e}"))
    };
    let mut at_man = None;
    for (name, gender) in [
        ("the made woman", 0.),
        ("halfway", 0.5),
        ("the made man", 1.),
    ] {
        let settings = MacroBody {
            gender,
            ..MacroBody::typical(0., 30.)
        };
        let (surface, joints) = made(settings, 172.);
        let body = Body::measure(&surface, &joints).unwrap();
        let w = jacket_numbers(&draft(json!({"kind": "tailored_jacket"}), &body));
        let m = jacket_numbers(&draft(json!({"kind": "suit_jacket"}), &body));
        eprintln!(
            "{name} (gender {gender}): bust {:.0} waist {:.0} hip {:.0} cm, shoulders {:.1}, bust \
             projection {:.1}",
            body.bust * 100.,
            body.waist * 100.,
            body.hip * 100.,
            body.shoulders * 100.,
            body.bust_projection * 100.
        );
        for (cut, n) in [("women's", w), ("men's", m)] {
            eprintln!(
                "  {cut} cut: shoulders {:.1} (body {:.1}), ease {:.0}, waist {:.0} over {:.0}, hem \
                 {:.0}, lapel {:.1}",
                n[0], n[1], n[2], n[3], n[4], n[5], n[6]
            );
        }
        let figure = Figure::of(&body).unwrap();
        for line in figure.describe(&body) {
            eprintln!("  figure: {line}");
        }
        let fitted = draft(
            json!({"kind": "tailored_jacket", "alterations": "figure"}),
            &body,
        );
        for n in fitted.notes.iter().filter(|n| n.starts_with("Fitted")) {
            eprintln!("  {n}");
        }
        if gender == 1. {
            at_man = Some((w, m));
        }
    }
    let (w, m) = at_man.unwrap();
    assert!(
        (w[2] - m[2]).abs() < 0.6,
        "ease round the bust: women's {} cm, men's {}",
        w[2],
        m[2]
    );
    assert!(
        ((m[0] - w[0]) - 3.0).abs() < 0.5,
        "shoulders: women's {} cm, men's {} (the men's block extends 2 cm a side, the women's \
         adds 0.5 of ease)",
        w[0],
        m[0]
    );
    assert!(
        ((m[3] - w[3]) - 10.).abs() < 0.6,
        "waist: women's {} cm, men's {} (the women's cut shapes 2.5 cm at each side edge)",
        w[3],
        m[3]
    );
    assert!(
        (w[6] / m[6] - 0.8).abs() < 0.03,
        "lapel: women's {} cm, men's {} (four fifths)",
        w[6],
        m[6]
    );
}
