//! GarmentSpec corsets: the 1860 closed-front corset drafted from the avatar's measurements.
//! It compiles on the 1.75 m mannequin and on the mannequin reshaped to 161 cm, is sewn cleanly
//! with every seam exactly as long on both sides, starts clear of the avatar, and its gores are
//! as wide at the waist and the bust as the block says (the body's girths, taken in). Laced
//! shut spirally through the eyelets down its back, it closes on an avatar reshaped to the
//! corseted girths and rests where it was drafted; on the avatar as it is the lacing stays
//! further open: the body does not compress, so the reduction is not lost. Everything here
//! runs on the CPU.
use fashioncraft::{
    agent_check, agent_ops,
    avatar::{MeshCollider, SurfaceMesh, diagnostics::check_vbd_initialization},
    avatar_shape::{BodyMeasurements, measure, reshape},
    garment::CompiledGarment,
    garment::{GarmentTemplate, arrangement::load_sidecar, seam::audit},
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

/// `avatar` reshaped to a waist and bust `waist` and `bust` metres smaller than its own: the
/// body a corset cut to its reduction closes on.
fn corseted(avatar: &Avatar, waist: f64, bust: f64) -> Avatar {
    let now = measure(&avatar.0, &avatar.1).unwrap();
    reshape(
        &avatar.0,
        &avatar.1,
        &BodyMeasurements {
            height_m: now.height_m,
            bust_m: now.bust_m - bust,
            waist_m: now.waist_m - waist,
            hip_m: now.hip_m,
            arm_m: now.arm_m,
            inseam_m: now.inseam_m,
        },
    )
    .unwrap()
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

/// The sewing audit is valid and every seam joins equal lengths along every span.
fn sewn_cleanly(t: &GarmentTemplate, what: &str) {
    let report = audit::report(t).unwrap();
    assert!(
        report.valid,
        "{what}: {}",
        serde_json::to_string(&report.seams).unwrap()
    );
    assert_eq!(
        report.seams.len(),
        9,
        "{what}: four seams a side and the busk"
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
    if std::env::var_os("CORSET_DEBUG").is_some() {
        // How deep each panel's start reaches into the avatar, exactly.
        let collider =
            fashioncraft::avatar::MeshCollider::new(Arc::new(surface.clone()), 1.).unwrap();
        for p in &garment.panels {
            let (d, at) = p
                .triangles
                .clone()
                .flat_map(|f| garment.mesh.triangles[f].vertices)
                .map(|i| garment.initial_state.x[i])
                .map(|x| (collider.signed_distance(x), x))
                .fold((f64::INFINITY, glam::DVec3::ZERO), |w, c| {
                    if c.0 < w.0 { c } else { w }
                });
            eprintln!(
                "  {what}: {} starts {:.1} mm off the avatar at x {:.1} y {:.1} z {:.1} cm",
                p.id,
                d * 1000.,
                at.x * 100.,
                at.y * 100.,
                at.z * 100.
            );
            // Where the panel's start lies in a height band, CORSET_BAND "lo,hi" in metres.
            if let Ok(band) = std::env::var("CORSET_BAND") {
                let b: Vec<f64> = band.split(',').filter_map(|s| s.parse().ok()).collect();
                let pts: Vec<glam::DVec3> = p
                    .triangles
                    .clone()
                    .flat_map(|f| garment.mesh.triangles[f].vertices)
                    .map(|i| garment.initial_state.x[i])
                    .filter(|x| x.y >= b[0] && x.y <= b[1])
                    .collect();
                if !pts.is_empty() {
                    let (lo, hi) = pts.iter().fold(
                        (
                            glam::DVec3::splat(f64::INFINITY),
                            glam::DVec3::splat(f64::NEG_INFINITY),
                        ),
                        |(l, h), x| (l.min(*x), h.max(*x)),
                    );
                    eprintln!(
                        "    in the band: x {:.1}..{:.1}, z {:.1}..{:.1} cm",
                        lo.x * 100.,
                        hi.x * 100.,
                        lo.z * 100.,
                        hi.z * 100.
                    );
                }
            }
        }
    }
    check_vbd_initialization(garment.clone(), surface, &garment.initial_state)
        .unwrap_or_else(|e| panic!("{what}: {}", whose(&garment, &e)));
}

/// A gore's width at a station: at the waist the length of its waist line (an internal line
/// from its back waist corner to its front one); at the bust the distance between its back
/// and front bust corners (the start of `front-bust` and the end of `back-bust`).
fn width(t: &GarmentTemplate, panel: &str, station: &str) -> f64 {
    let p = t.panels.iter().find(|p| p.id == panel).unwrap();
    let poly = p.polygon.as_ref().unwrap();
    if station == "waist" {
        let line = poly.lines.iter().find(|l| l.id == "waist").unwrap();
        return line.points[0].distance(line.points[1]);
    }
    // A segment is named for where it starts, so the back edge's segments (run upward) end
    // at the corner named: the next segment's point.
    let at = |edge: &str, next: usize| {
        poly.points[(poly
            .edges
            .iter()
            .position(|e| e == edge)
            .unwrap_or_else(|| panic!("{panel} has {edge}"))
            + next)
            % poly.points.len()]
        .x
    };
    (at(&format!("front-{station}"), 0) - at(&format!("back-{station}"), 1)).abs()
}

/// The lacing's eyelets paired across the centre back, right and left, from the top down:
/// each pair's material points.
fn back_eyelets(t: &GarmentTemplate) -> Vec<[fashioncraft::garment::template::TackPoint; 2]> {
    let mut rows: [Vec<fashioncraft::garment::template::TackPoint>; 2] = [vec![], vec![]];
    // The back's lacing (a stays may be laced at the front too).
    for l in t
        .lacings
        .iter()
        .filter(|l| l.id == "back-lacing" || t.lacings.len() == 1)
    {
        for e in &l.eyelets {
            let row = if e.panel.ends_with("-right") { 0 } else { 1 };
            if !rows[row].iter().any(|q| q.uv.distance(e.uv) < 1e-9) {
                rows[row].push(e.clone());
            }
        }
    }
    for row in &mut rows {
        row.sort_by(|a, b| a.uv.y.total_cmp(&b.uv.y));
    }
    assert_eq!(rows[0].len(), rows[1].len(), "as many eyelets a side");
    let [r, l] = rows;
    r.into_iter().zip(l).map(|(a, b)| [a, b]).collect()
}

/// How far open the laced back is at each pair of eyelets across it, from the top down.
fn back_openings(t: &GarmentTemplate, garment: &CompiledGarment, state: &State) -> Vec<f64> {
    let at = |p: &fashioncraft::garment::template::TackPoint| -> DVec3 {
        garment
            .material_point(&p.panel, p.uv)
            .unwrap()
            .iter()
            .map(|(v, w)| state.x[*v] * *w)
            .sum()
    };
    back_eyelets(t)
        .iter()
        .map(|[a, b]| at(a).distance(at(b)))
        .collect()
}

/// How far open the laced back is: the mean distance between paired eyelets across it (the
/// pairs at the ends, held by one strand's diagonal alone, splay a little wider).
fn back_opening(t: &GarmentTemplate, garment: &CompiledGarment, state: &State) -> f64 {
    let openings = back_openings(t, garment, state);
    openings.iter().sum::<f64>() / openings.len().max(1) as f64
}

/// Drapes `t` on `avatar` on the CPU until it rests or `seconds`, and checks it: the widest
/// gap of its sewn seams, how far open the laced back is at its widest pair of eyelets, the
/// mean height it rests at, the check and the simulated time.
/// Drapes `t` on `avatar` on the CPU until it rests or `seconds`: the compiled garment and
/// its state.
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

fn check_or_set(
    t: &GarmentTemplate,
    avatar: &Avatar,
    seconds: f64,
    what: &str,
) -> (f64, f64, f64, f64, Value, f64) {
    let body = Body::measure(&avatar.0, &avatar.1).unwrap();
    let (garment, state) = drape(t, avatar, seconds, what);
    let surface = Arc::new(avatar.0.clone());
    // The window's collider (FittingProject's contact stiffness, no clearance).
    let collider = MeshCollider::with_clearance(surface.clone(), 500_000.0, 0.0).unwrap();
    let seams = garment
        .seams
        .iter()
        .filter(|s| !s.is_lace())
        .map(|s| s.max_gap(&state.x))
        .fold(0., f64::max);
    let lacing = back_opening(t, &garment, &state);
    let openings: Vec<String> = back_openings(t, &garment, &state)
        .iter()
        .map(|o| format!("{:.0}", o * 1000.))
        .collect();
    eprintln!(
        "{what}: the back open, pair by pair from the top, mm: {}",
        openings.join(" ")
    );
    if std::env::var_os("CORSET_LACE_DUMP").is_some() {
        for l in &t.lacings {
            let lengths =
                fashioncraft::garment::lacing::current_lengths(l, &garment, &state.x).unwrap();
            let pulls = fashioncraft::garment::lacing::tensions(l, &garment, &state.x).unwrap();
            let rows: Vec<String> = lengths
                .iter()
                .zip(&l.rest_m)
                .zip(&pulls)
                .map(|((len, rest), pull)| {
                    format!("{:.1}/{:.1}:{pull:.1}N", len * 1000., rest * 1000.)
                })
                .collect();
            eprintln!(
                "{what}: {} stretches length/rest mm: {}",
                l.id,
                rows.join(" ")
            );
        }
        let at = |p: &fashioncraft::garment::template::TackPoint| -> DVec3 {
            garment
                .material_point(&p.panel, p.uv)
                .unwrap()
                .iter()
                .map(|(v, w)| state.x[*v] * *w)
                .sum()
        };
        for [a, b] in back_eyelets(t) {
            let (pa, pb) = (at(&a), at(&b));
            eprintln!(
                "{what}: pair right {:.3?} left {:.3?} d={:.1} dy={:.1}",
                pa.to_array(),
                pb.to_array(),
                pa.distance(pb) * 1000.,
                (pa.y - pb.y) * 1000.
            );
        }
    }
    let pull = t
        .lacings
        .iter()
        .filter_map(|l| fashioncraft::garment::lacing::tensions(l, &garment, &state.x))
        .flatten()
        .fold(0., f64::max);
    let mean_y = state.x.iter().map(|p| p.y).sum::<f64>() / state.x.len() as f64;
    eprintln!(
        "{what}: after {:.2} s at {:.1} cm mean height, widest seam gap {:.1} mm, the back \
         open {:.1} mm on average across its eyelets, the cord pulling {pull:.1} N at most",
        state.time,
        mean_y * 100.,
        seams * 1000.,
        lacing * 1000.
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
        body_cm: Some([
            body.height * 100.,
            body.bust * 100.,
            body.waist * 100.,
            body.hip * 100.,
            body.arm * 100.,
            0.,
        ]),
    });
    (seams, lacing, pull, mean_y, report, state.time)
}

/// Most simulated seconds of a drape.
const SECONDS: f64 = 10.0;

#[test]
fn the_1860_corset_compiles_is_sewn_cleanly_and_starts_clear_of_both_avatars() {
    for (name, avatar) in [("mannequin", mannequin()), ("petite", petite())] {
        let body = Body::measure(&avatar.0, &avatar.1).unwrap();
        let s = body.scale();
        for (what, v) in [
            ("default", json!({"kind": "corset"})),
            ("named", json!({"kind": "corset", "corset": "corset_1860"})),
            (
                "not reduced",
                json!({"kind": "corset", "waist_reduction_cm": 0}),
            ),
        ] {
            let t = build(&v, &avatar).template;
            sewn_cleanly(&t, what);
            starts_clear(&t, &avatar.0, what);
            assert_eq!(t.panels.len(), 10, "{what}: panels");
            assert!(
                t.panels
                    .iter()
                    .all(|p| t.strengthened_panels.contains(&p.id)),
                "{what}: every gore interfaced"
            );
            // The lacing: one cord spiralling through the eyelets down the centre back, no
            // tacks, every stretch with the cord it needs when the edges touch.
            assert!(t.tacks.is_empty(), "{what}: the back is laced, not tacked");
            assert_eq!(t.lacings.len(), 1, "{what}: one cord");
            for l in &t.lacings {
                assert!(l.eyelets.len() >= 16, "{what}: {} eyelets", l.eyelets.len());
                assert_eq!(
                    l.rest_m.len(),
                    l.stretches(),
                    "{what}: a cord length per stretch"
                );
                assert!(l.tied);
                assert!(l.validate(|_| true).is_ok());
            }
            let eyelets = back_eyelets(&t);
            assert!(
                eyelets.len() >= 8,
                "{what}: {} pairs of eyelets",
                eyelets.len()
            );
            let reduction = match what {
                "not reduced" => 0.,
                _ => 0.05 * s,
            };
            let waist: f64 = (1..=5)
                .map(|k| width(&t, &format!("panel-{k}-right"), "waist"))
                .sum();
            assert!(
                (waist - (body.waist - reduction) / 2.).abs() < 1e-3,
                "{what} on {name}: gores {:.1} cm wide at the waist, the block's {:.1}",
                waist * 100.,
                (body.waist - reduction) / 2. * 100.
            );
            let bust: f64 = (1..=5)
                .map(|k| width(&t, &format!("panel-{k}-right"), "bust"))
                .sum();
            assert!(
                (bust - (body.bust - 0.02 * s) / 2.).abs() < 1e-3,
                "{what} on {name}: gores {:.1} cm wide at the bust, the block's {:.1}",
                bust * 100.,
                (body.bust - 0.02 * s) / 2. * 100.
            );
            // The left half is the right's mirror image: each piece is laid out from its own
            // left edge, so the right's least x and the left's greatest x are the same point.
            for k in 1..=5 {
                let xs = |side: &str| {
                    let p = t
                        .panels
                        .iter()
                        .find(|p| p.id == format!("panel-{k}-{side}"))
                        .unwrap();
                    let mut v: Vec<f64> = p
                        .polygon
                        .as_ref()
                        .unwrap()
                        .points
                        .iter()
                        .map(|q| q.x)
                        .collect();
                    v.sort_by(f64::total_cmp);
                    v
                };
                let (r, mut l) = (xs("right"), xs("left"));
                l.reverse();
                let (span_r, span_l) = (r[r.len() - 1] - r[0], l[0] - l[l.len() - 1]);
                assert!(
                    (span_r - span_l).abs() < 1e-9,
                    "{what} on {name}: panel {k} is not mirrored: {span_r} {span_l}"
                );
            }
        }
    }
}

#[test]
fn the_corset_closes_on_the_reshaped_avatar_it_was_cut_for_and_its_lace_pulls_harder_on_one_that_is_not()
 {
    let avatar = mannequin();
    let body = Body::measure(&avatar.0, &avatar.1).unwrap();
    let s = body.scale();
    let t = build(&json!({"kind": "corset"}), &avatar).template;
    let worn = corseted(&avatar, 0.05 * s, 0.02 * s);
    let (seams, lacing, pull, mean_y, report, time) =
        check_or_set(&t, &worn, SECONDS, "reshaped avatar");
    eprintln!(
        "1860 corset on the avatar reshaped to its girths: check ok {}, strain spots {}, inside \\
         body {}, problems {}",
        report["ok"], report["strain_over_limit"], report["inside_body"], report["problems"]
    );
    assert!(seams <= 0.006, "a seam is {:.1} mm open", seams * 1000.);
    // The back laced shut: the rows of eyelets 1 cm apart (the two insets), the centre-back
    // edges meeting, the cord barely pulling on the body it was cut for.
    assert!(
        lacing < 0.013,
        "the back is {:.1} mm open on average across its eyelets",
        lacing * 1000.
    );
    assert!(
        pull < 12.,
        "the cord pulls {pull:.1} N on the avatar it was cut for"
    );
    assert_eq!(
        report["inside_body"].as_array().map_or(0, Vec::len),
        0,
        "{report:#}"
    );
    // The cord loads one mesh vertex at each eyelet, so the triangle there strains (a point
    // load on a 2.5 cm mesh); it must stay a spot, under 1 % of its piece.
    for spot in report["strain_over_limit"].as_array().into_iter().flatten() {
        assert!(
            spot["share_of_piece_over_limit_percent"]
                .as_f64()
                .unwrap_or(0.)
                < 1.,
            "strained on the avatar it was cut for: {spot:#}"
        );
    }
    // It rests where it was drafted: laced shut it is a closed tube, and hangs on nothing.
    let start_y = {
        let x = &Arc::new(t.compile().unwrap()).initial_state.x;
        x.iter().map(|p| p.y).sum::<f64>() / x.len() as f64
    };
    assert!(
        (mean_y - start_y).abs() < 0.03,
        "the corset rested {:.1} cm from where it was drafted",
        (mean_y - start_y) * 100.
    );
    let _ = time;
    // The same corset laced on the avatar as it is: the body does not give, so the cord
    // carries the difference (pulling at least twice as hard, the back no further shut) and
    // the corset strains at its seams: the reduction is not lost.
    let (_, lacing_open, pull_open, _, report, _) =
        check_or_set(&t, &avatar, SECONDS, "avatar as it is");
    eprintln!(
        "1860 corset on the avatar as it is: strain spots {}, problems {}",
        report["strain_over_limit"], report["problems"]
    );
    assert!(
        pull_open > 2. * pull && lacing_open > lacing - 0.001,
        "the lace pulls {pull_open:.1} N on the unreduced avatar against {pull:.1} N on the \
         reshaped one, the back {:.1} mm open against {:.1} mm: the waist reduction did nothing",
        lacing_open * 1000.,
        lacing * 1000.
    );
}

/// Writes the 1860 corset, cut to the mannequin's own waist, as a fitting project beside the
/// mannequin for the editor to open (`CORSET_PROJECT_OUT=<dir> cargo test -- --ignored`).
#[test]
#[ignore = "writes a project where CORSET_PROJECT_OUT says"]
fn write_the_1860_project() {
    let Some(dir) = std::env::var_os("CORSET_PROJECT_OUT") else {
        return;
    };
    let avatar = mannequin();
    let c = build(
        &json!({"kind": "corset", "waist_reduction_cm": 0, "color_rgb": [120, 40, 30]}),
        &avatar,
    );
    let mannequin_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/makehuman/mannequin.obj");
    let mut project = fashioncraft::fitting::FittingProject::empty(mannequin_path);
    project.template = c.template;
    project.simulation = Some(VbdSettings {
        dt: 1. / 60.,
        friction: fashioncraft::vbd::EDITOR_FRICTION,
        ..Default::default()
    });
    let path = PathBuf::from(dir).join("corset-1860-laced.json");
    project.save_json(&path).unwrap();
    eprintln!("wrote {}", path.display());
}

#[test]
fn corset_fields_are_refused_elsewhere_and_other_fields_on_a_corset() {
    for (v, why) in [
        (json!({"kind": "dress", "corset": "corset_1860"}), "corset"),
        (
            json!({"kind": "dress", "waist_reduction_cm": 5}),
            "waist_reduction_cm",
        ),
        (
            json!({"kind": "corset", "corset": "corset_1999"}),
            "unknown variant",
        ),
        (json!({"kind": "corset", "collar": "stand"}), "collar"),
        (json!({"kind": "corset", "pockets": "patch"}), "pockets"),
        (
            json!({"kind": "corset", "waist_reduction_cm": 40}),
            "0 to 25",
        ),
    ] {
        let e = compile_error(v.clone());
        assert!(e.contains(why), "{v}: {e}");
    }
    // A style named as the kind, and a field of a dress's left out with a note.
    let c = build(&json!({"kind": "1860"}), &mannequin());
    assert!(
        c.summary.contains("1860 closed-front corset"),
        "{}",
        c.summary
    );
    assert!(
        c.notes.iter().any(|n| n.contains("reshape")),
        "{:?}",
        c.notes
    );
    let c = build(
        &json!({"kind": "corset", "silhouette": "fitted"}),
        &mannequin(),
    );
    assert!(c.notes.iter().any(|n| n.contains("silhouette")));
}

/// Drapes the corset cut to the mannequin's own waist on the mannequin as the editor does
/// (dt 1/60, 16 iterations, its friction), writes pictures of the back with the lacing drawn
/// where `CORSET_PROJECT_OUT` says, and prints how the laced back fares: a diagnostic for what
/// the editor shows (`CORSET_PROJECT_OUT=<dir> cargo test -- --ignored`).
#[test]
#[ignore = "writes pictures where CORSET_PROJECT_OUT says"]
fn drape_the_project_like_the_editor() {
    use fashioncraft::agent_headless::raster;
    use std::io::Write;
    let Some(dir) = std::env::var_os("CORSET_PROJECT_OUT") else {
        return;
    };
    let avatar = mannequin();
    let t = build(&json!({"kind": "corset", "waist_reduction_cm": 0}), &avatar).template;
    let garment = Arc::new(t.compile().unwrap());
    let surface = Arc::new(avatar.0.clone());
    let mut state = garment.initial_state.clone();
    let mut solver = VbdSolver::new(garment.clone(), Some(&surface), &state).unwrap();
    let settings = VbdSettings {
        dt: 1. / 60.,
        friction: fashioncraft::vbd::EDITOR_FRICTION,
        ..Default::default()
    };
    let seconds: f64 = std::env::var("CORSET_SECONDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(4.);
    let at = |p: &fashioncraft::garment::template::TackPoint, x: &[DVec3]| -> DVec3 {
        garment
            .material_point(&p.panel, p.uv)
            .unwrap()
            .iter()
            .map(|(v, w)| x[*v] * *w)
            .sum()
    };
    let report = |state: &State, when: &str| {
        let pairs = back_eyelets(&t);
        let openings: Vec<String> = pairs
            .iter()
            .map(|[a, b]| format!("{:.0}", at(a, &state.x).distance(at(b, &state.x)) * 1000.))
            .collect();
        let along = |row: usize| -> Vec<String> {
            pairs
                .windows(2)
                .map(|w| {
                    format!(
                        "{:.0}",
                        at(&w[0][row], &state.x).distance(at(&w[1][row], &state.x)) * 1000.
                    )
                })
                .collect()
        };
        let seams = garment
            .seams
            .iter()
            .filter(|s| !s.is_lace())
            .map(|s| s.max_gap(&state.x))
            .fold(0., f64::max);
        let pull = t
            .lacings
            .iter()
            .filter_map(|l| fashioncraft::garment::lacing::tensions(l, &garment, &state.x))
            .flatten()
            .fold(0., f64::max);
        eprintln!(
            "{when} t={:.2}: pairs across mm: {}",
            state.time,
            openings.join(" ")
        );
        eprintln!("{when}: right row along mm: {}", along(0).join(" "));
        eprintln!("{when}: left row along mm: {}", along(1).join(" "));
        eprintln!(
            "{when}: widest seam gap {:.1} mm, cord pull {pull:.1} N at most",
            seams * 1000.
        );
    };
    report(&state, "start");
    let mut next = 1.;
    while state.time < seconds {
        solver.step(&mut state, &settings, None).unwrap();
        if state.time >= next {
            report(&state, "drape");
            next += 1.;
        }
    }
    let dir = PathBuf::from(dir);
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
    for tri in fashioncraft::garment::lacing::lacing_triangles(&t.lacings, &garment, &state.x) {
        tris.push(raster::Tri {
            p: tri.points,
            rgb: tri.color.map(|c| (c.clamp(0., 1.) * 255.).round() as u8),
        });
    }
    for (view, _) in raster::VIEWS
        .iter()
        .filter(|(v, _)| matches!(*v, "back" | "three_quarter_left"))
    {
        let (yaw, pitch) = raster::view_angles(view).unwrap();
        let png = raster::png(
            &tris,
            &raster::Frame {
                yaw_degrees: yaw,
                pitch_degrees: pitch,
                width: 900,
                height: 1200,
            },
        )
        .unwrap();
        let path = dir.join(format!("editor-drape-{view}.png"));
        std::fs::File::create(&path)
            .unwrap()
            .write_all(&png)
            .unwrap();
        eprintln!("wrote {}", path.display());
    }
}

/// Every block compiles on both avatars, is sewn cleanly (a seam between neighbouring gores
/// and the busk, every seam exactly equal on both sides and none eased), starts clear of the
/// avatar, is laced, and its gores sum to the block's reduced girths at the waist.
#[test]
fn every_block_compiles_is_sewn_cleanly_and_starts_clear() {
    use fashioncraft::garment_spec::CorsetStyle;
    for (name, avatar) in [("mannequin", mannequin()), ("petite", petite())] {
        let body = Body::measure(&avatar.0, &avatar.1).unwrap();
        for style in CorsetStyle::ALL {
            let key = serde_json::to_value(style).unwrap();
            let what = format!("{} on {name}", style.name());
            let c = build(&json!({"kind": "corset", "corset": key}), &avatar);
            assert!(c.summary.contains(style.name()), "{what}: {}", c.summary);
            let t = &c.template;
            let gusseted = matches!(style, CorsetStyle::Corset1820 | CorsetStyle::Corset1875);
            let stays = key.as_str().unwrap().starts_with("stays_") || key == "corset_shoulders";
            let gores = t
                .panels
                .iter()
                .filter(|p| p.id.starts_with("panel-") && p.id.ends_with("-right"))
                .count();
            assert!(
                gores >= if stays { 2 } else { 4 },
                "{what}: {} panels",
                t.panels.len()
            );
            let report = audit::report(t).unwrap();
            assert!(
                report.valid,
                "{what}: {}",
                serde_json::to_string(&report.seams).unwrap()
            );
            // The S-bend with a crotch adds the briefs' seams.
            if !gusseted && !stays && key != "corset_1900_sbend_crotch" {
                assert_eq!(report.seams.len(), 2 * (gores - 1) + 1, "{what}: seams");
            }
            for sm in &report.seams {
                assert!(
                    sm.errors.is_empty(),
                    "{what}: {} {:?}",
                    sm.seam_id,
                    sm.errors
                );
                assert!(!sm.allow_ease, "{what}: {} is eased", sm.seam_id);
                assert!(
                    sm.intervals.iter().all(|i| !i.requires_easing),
                    "{what}: {} would need easing",
                    sm.seam_id
                );
            }
            starts_clear(t, &avatar.0, &what);
            assert!(!t.lacings.is_empty(), "{what}: laced");
            // A waspie is 15 cm deep: five eyelets a side at the lacing's spacing.
            let waspie = style == CorsetStyle::Waspie;
            assert!(
                t.lacings[0].eyelets.len() >= if waspie { 8 } else { 10 },
                "{what}: {} eyelets",
                t.lacings[0].eyelets.len()
            );
            // The gores' waist widths sum to the reduced half waist: the waist line is an
            // internal line of each gore from its back waist corner to its front one.
            // A stomacher across the centre front counts half to each side.
            let waist: f64 =
                t.panels
                    .iter()
                    .filter(|p| p.id.ends_with("-right") || p.id == "stomacher")
                    .filter_map(|p| p.polygon.as_ref().map(|poly| (p.id == "stomacher", poly)))
                    .filter_map(|(half, poly)| {
                        poly.lines.iter().find(|l| l.id == "waist").map(|l| {
                            l.points[0].distance(l.points[1]) * if half { 0.5 } else { 1. }
                        })
                    })
                    .sum();
            let s = body.scale();
            // The blocks take 5 cm off the waist but the 1820, which is corded, not boned,
            // and takes 2 cm.
            let reduction = if style == CorsetStyle::Corset1820 {
                0.02
            } else {
                0.05
            } * s;
            assert!(
                (waist - (body.waist - reduction) / 2.).abs() < 2e-3,
                "{what}: gores {:.1} cm wide at the waist, the block's {:.1}",
                waist * 100.,
                (body.waist - reduction) / 2. * 100.
            );
        }
    }
}

/// Every block, cut to the mannequin's own waist, drapes on the mannequin as the editor does
/// (its step, friction and iterations): it rests near where it was drafted, its seams close,
/// no cloth ends inside the body, and the laced back holds shut to within a few millimetres
/// of the rows' spacing.
#[test]
fn every_block_drapes_laced_shut_on_the_mannequin() {
    use fashioncraft::garment_spec::CorsetStyle;
    let avatar = mannequin();
    let surface = Arc::new(avatar.0.clone());
    let collider = MeshCollider::with_clearance(surface.clone(), 500_000.0, 0.0).unwrap();
    let only = std::env::var("CORSET_ONLY").ok();
    for style in CorsetStyle::ALL {
        let key = serde_json::to_value(style).unwrap();
        if only.as_deref().is_some_and(|o| o != key.as_str().unwrap()) {
            continue;
        }
        let what = style.name();
        let t = build(
            &json!({"kind": "corset", "corset": key, "waist_reduction_cm": 0}),
            &avatar,
        )
        .template;
        let garment = Arc::new(t.compile().unwrap());
        let mut state = garment.initial_state.clone();
        let mut solver = VbdSolver::new(garment.clone(), Some(&surface), &state)
            .unwrap_or_else(|e| panic!("{what}: {}", whose(&garment, &e)));
        let settings = VbdSettings {
            dt: 1. / 60.,
            friction: fashioncraft::vbd::EDITOR_FRICTION,
            ..Default::default()
        };
        let seconds: f64 = std::env::var("CORSET_SECONDS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(2.5);
        let start_y = garment.initial_state.x.iter().map(|p| p.y).sum::<f64>()
            / garment.initial_state.x.len() as f64;
        let mut next_report = 0.5;
        while state.time < seconds {
            solver.step(&mut state, &settings, None).unwrap();
            if std::env::var_os("CORSET_DEBUG").is_some() && state.time >= next_report {
                next_report += 0.5;
                let mean_y = state.x.iter().map(|p| p.y).sum::<f64>() / state.x.len() as f64;
                let (seams, worst) = garment
                    .seams
                    .iter()
                    .filter(|s| !s.is_lace())
                    .map(|s| (s.max_gap(&state.x), s.id.as_str()))
                    .fold((0., ""), |m, g| if g.0 > m.0 { g } else { m });
                eprintln!(
                    "  {what} at {:.1} s: {:.1} cm from its draft, widest seam gap {:.1} mm ({worst})",
                    state.time,
                    (mean_y - start_y) * 100.,
                    seams * 1000.
                );
            }
        }
        assert!(state.x.iter().all(|p| p.is_finite()), "{what}");
        let mean_y = state.x.iter().map(|p| p.y).sum::<f64>() / state.x.len() as f64;
        let (seams, worst) = garment
            .seams
            .iter()
            .filter(|s| !s.is_lace())
            .map(|s| (s.max_gap(&state.x), s.id.as_str()))
            .fold((0., ""), |m, g| if g.0 > m.0 { g } else { m });
        let back = back_opening(&t, &garment, &state);
        let pull = t
            .lacings
            .iter()
            .filter_map(|l| fashioncraft::garment::lacing::tensions(l, &garment, &state.x))
            .flatten()
            .fold(0., f64::max);
        if std::env::var_os("CORSET_DEBUG").is_some() {
            for l in &t.lacings {
                let pulls = fashioncraft::garment::lacing::tensions(l, &garment, &state.x)
                    .unwrap_or_default();
                let lengths = fashioncraft::garment::lacing::current_lengths(l, &garment, &state.x)
                    .unwrap_or_default();
                let stretch: Vec<String> = lengths
                    .iter()
                    .zip(&l.rest_m)
                    .map(|(now, rest)| format!("{:+.0}", (now - rest) * 1000.))
                    .collect();
                eprintln!(
                    "  {what}: {} pulls {:.1} N at most; stretch mm: {}",
                    l.id,
                    pulls.iter().cloned().fold(0., f64::max),
                    stretch.join(" ")
                );
            }
            for sm in &garment.seams {
                if sm.id.starts_with("strap") || sm.id.starts_with("crotch") {
                    eprintln!(
                        "  {what}: {} gap {:.1} mm",
                        sm.id,
                        sm.max_gap(&state.x) * 1000.
                    );
                }
            }
        }
        eprintln!(
            "{what}: after {:.1} s rests {:.1} cm from its draft, widest seam gap {:.1} mm \
             ({worst}), the back open {:.1} mm on average, the cord pulling {pull:.1} N at most",
            state.time,
            (mean_y - start_y) * 100.,
            seams * 1000.,
            back * 1000.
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
        // The riding corset, cut under the bust with nothing above it to hold it, settles
        // about 4 cm down, and the 1820, a strapped design built without its straps and cut
        // 7 cm over the bust line, slides about 5 cm; the rest under 3 cm.
        // The stays, started as flat sheets in front of and behind the body with their
        // straps flat above the shoulders, settle 2–6 cm as the straps take up.
        let stays = key.as_str().unwrap().starts_with("stays_") || key == "corset_shoulders";
        assert!(
            (mean_y - start_y).abs() < if stays { 0.07 } else { 0.06 },
            "{what} rested {:.1} cm from where it was drafted",
            (mean_y - start_y) * 100.
        );
        if seams > 0.015
            && let Some(sm) = garment.seams.iter().find(|s| s.id == worst)
        {
            {
                let gaps: Vec<String> = sm
                    .probes
                    .iter()
                    .map(|p| format!("{:.0}", p.gap(&state.x).length() * 1000.))
                    .collect();
                eprintln!("{what}: {worst} gaps along it, mm: {}", gaps.join(" "));
                if std::env::var_os("CORSET_DEBUG").is_some() {
                    let n = sm.probes.len();
                    for (i, p) in sm.probes.iter().enumerate() {
                        if i >= 3 && i + 3 < n {
                            continue;
                        }
                        let g = p.gap(&state.x);
                        // Side A of the stitch: the terms with positive weights.
                        let at: DVec3 = p
                            .terms
                            .iter()
                            .filter(|(_, w)| *w > 0.)
                            .map(|(v, w)| state.x[*v] * *w)
                            .sum();
                        eprintln!(
                            "    probe {i}: at x {:.1} y {:.1} z {:.1} cm, gap x {:.1} y {:.1} z {:.1} mm",
                            at.x * 100.,
                            at.y * 100.,
                            at.z * 100.,
                            g.x * 1000.,
                            g.y * 1000.,
                            g.z * 1000.
                        );
                    }
                }
            }
        }
        // Most blocks' seams close to 5–7 mm; the 1830's sheared third gore and the 1905's
        // back gore (small beside its wide neighbour) stay 11–14 mm open. The gusseted
        // blocks' side seam, one long seam between a straight back edge and a front edge
        // leaning 4 cm to the waist, opens 14–16 mm at its top corner under the arm (its
        // middle closes to 3–4 mm), the seam's end carrying the top edge's pull.
        // The stays' seams close to 15–30 mm at their shoulder and armhole ends and their
        // straps' seams to 5–20 mm: stiffened panels started flat and drawn round the body,
        // and straps drawn down over the shoulders, in 2.5 s.
        let gusseted = matches!(style, CorsetStyle::Corset1820 | CorsetStyle::Corset1875);
        // The corset with shoulders' straps pull its front panel up and open the top of the
        // side-front seam to 36 mm.
        let limit = if key == "corset_shoulders" {
            0.040
        } else if stays {
            0.030
        } else if gusseted {
            0.020
        } else {
            0.015
        };
        assert!(
            seams <= limit,
            "{what}: a seam is {:.1} mm open",
            seams * 1000.
        );
        assert!(
            back < 0.016,
            "{what}: the back is {:.1} mm open",
            back * 1000.
        );
    }
}

/// Every block's pattern as an SVG and the block draped on the mannequin reshaped to its
/// girths, from the avatar's left front with the lacing drawn, into `docs/images/corsets/`
/// (`cargo test -- --ignored`): one picture per block, to show one against another.
#[test]
#[ignore = "rewrites docs/images/corsets/corset-<block>-*"]
fn write_every_block() {
    use fashioncraft::agent_headless::raster;
    use fashioncraft::garment_spec::CorsetStyle;
    use std::io::Write;
    let avatar = mannequin();
    let body = Body::measure(&avatar.0, &avatar.1).unwrap();
    let s = body.scale();
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs/images/corsets");
    let only = std::env::var("CORSET_ONLY").ok();
    for style in CorsetStyle::ALL {
        let key = serde_json::to_value(style).unwrap();
        if only.as_deref().is_some_and(|o| o != key.as_str().unwrap()) {
            continue;
        }
        let slug = key.as_str().unwrap().replace('_', "-");
        let c = build(
            &json!({"kind": "corset", "corset": key, "color_rgb": [120, 40, 30]}),
            &avatar,
        );
        let svg = fashioncraft::garment::export::pattern_svg(&c.template);
        let path = dir.join(format!("{slug}.svg"));
        std::fs::File::create(&path)
            .unwrap()
            .write_all(svg.as_bytes())
            .unwrap();
        // The block's own reduction at the bust (2 or 3 cm) and the waist (5 cm).
        let bust_reduction = if style == CorsetStyle::Corset1915Skirted {
            0.03
        } else {
            0.02
        };
        let worn = corseted(&avatar, 0.05 * s, bust_reduction * s);
        let t = c.template;
        let (garment, state) = drape(&t, &worn, SECONDS, style.name());
        let mut tris = Vec::new();
        for tri in &worn.0.triangles {
            tris.push(raster::Tri {
                p: tri.map(|i| worn.0.vertices[i]),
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
        for tri in fashioncraft::garment::lacing::lacing_triangles(&t.lacings, &garment, &state.x) {
            tris.push(raster::Tri {
                p: tri.points,
                rgb: tri.color.map(|c| (c.clamp(0., 1.) * 255.).round() as u8),
            });
        }
        if style == CorsetStyle::Corset1860 {
            let obj = fashioncraft::garment::export::obj(&garment, &state);
            let path = dir.join(format!("{slug}-on-the-mannequin.obj"));
            std::fs::File::create(&path)
                .unwrap()
                .write_all(obj.as_bytes())
                .unwrap();
        }
        for view in ["three_quarter_left", "back"] {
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
            let path = dir.join(format!("{slug}-on-the-mannequin-{view}.png"));
            std::fs::File::create(&path)
                .unwrap()
                .write_all(&png)
                .unwrap();
        }
        eprintln!(
            "{}: wrote {slug}.svg and its pictures after {:.2} s",
            style.name(),
            state.time
        );
    }
}

/// Pictures of one block draped exactly as `every_block_drapes_laced_shut_on_the_mannequin`
/// drapes it (CORSET_ONLY, CORSET_SECONDS, CORSET_VIEWS as a comma-separated list; a
/// diagnostic), written to CORSET_OUT or the current directory.
#[test]
#[ignore = "writes diagnostic pictures"]
fn picture_the_laced_drape() {
    use fashioncraft::agent_headless::raster;
    use fashioncraft::garment_spec::CorsetStyle;
    use std::io::Write;
    let avatar = mannequin();
    let surface = Arc::new(avatar.0.clone());
    let only = std::env::var("CORSET_ONLY").unwrap_or_else(|_| "corset_1875".into());
    let seconds: f64 = std::env::var("CORSET_SECONDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(2.5);
    let views = std::env::var("CORSET_VIEWS").unwrap_or_else(|_| "left,front".into());
    let out = std::path::PathBuf::from(std::env::var("CORSET_OUT").unwrap_or_else(|_| ".".into()));
    let style = CorsetStyle::ALL
        .into_iter()
        .find(|s| serde_json::to_value(s).unwrap().as_str() == Some(only.as_str()))
        .expect("a known block");
    let key = serde_json::to_value(style).unwrap();
    let t = build(
        &json!({"kind": "corset", "corset": key, "waist_reduction_cm": 0}),
        &avatar,
    )
    .template;
    let garment = Arc::new(t.compile().unwrap());
    let mut state = garment.initial_state.clone();
    let mut solver = VbdSolver::new(garment.clone(), Some(&surface), &state).unwrap();
    let settings = VbdSettings {
        dt: 1. / 60.,
        friction: fashioncraft::vbd::EDITOR_FRICTION,
        ..Default::default()
    };
    while state.time < seconds {
        solver.step(&mut state, &settings, None).unwrap();
    }
    let mut tris = Vec::new();
    for tri in &avatar.0.triangles {
        tris.push(raster::Tri {
            p: tri.map(|i| avatar.0.vertices[i]),
            rgb: [214, 208, 204],
        });
    }
    for (k, range) in garment.panels.iter().enumerate() {
        // Each panel its own shade, so the seams and the gussets can be told apart.
        let shade = [
            [120, 40, 30],
            [40, 90, 140],
            [60, 130, 60],
            [170, 120, 30],
            [120, 60, 140],
            [30, 130, 130],
        ];
        for tri in &garment.mesh.triangles[range.triangles.clone()] {
            tris.push(raster::Tri {
                p: tri.vertices.map(|v| state.x[v]),
                rgb: shade[(k / 2) % shade.len()],
            });
        }
    }
    // CORSET_CROP "lo,hi" keeps only the triangles between those heights (metres), so the
    // picture frames the torso.
    if let Ok(crop) = std::env::var("CORSET_CROP") {
        let b: Vec<f64> = crop.split(',').filter_map(|s| s.parse().ok()).collect();
        tris.retain(|t| {
            let y = (t.p[0].y + t.p[1].y + t.p[2].y) / 3.;
            y >= b[0] && y <= b[1]
        });
    }
    for view in views.split(',') {
        let (yaw, pitch) = raster::view_angles(view).unwrap_or_else(|| panic!("view {view}"));
        let png = raster::png(
            &tris,
            &raster::Frame {
                yaw_degrees: yaw,
                pitch_degrees: pitch,
                width: 1080,
                height: 1440,
            },
        )
        .unwrap();
        let path = out.join(format!("{only}-laced-{view}.png"));
        std::fs::File::create(&path)
            .unwrap()
            .write_all(&png)
            .unwrap();
        eprintln!("wrote {}", path.display());
    }
}

/// The top edge of one block against the body's girth at its height (CORSET_ONLY; a
/// diagnostic).
#[test]
#[ignore = "prints a block's top-edge length against the body"]
fn measure_the_top_edge() {
    use fashioncraft::garment_spec::CorsetStyle;
    let avatar = mannequin();
    let body = Body::measure(&avatar.0, &avatar.1).unwrap();
    let only = std::env::var("CORSET_ONLY").unwrap_or_else(|_| "corset_1875".into());
    let style = CorsetStyle::ALL
        .into_iter()
        .find(|s| serde_json::to_value(s).unwrap().as_str() == Some(only.as_str()))
        .expect("a known block");
    let key = serde_json::to_value(style).unwrap();
    let t = build(
        &json!({"kind": "corset", "corset": key, "waist_reduction_cm": 0}),
        &avatar,
    )
    .template;
    let mut top_len = 0.;
    let mut top_y = f64::NEG_INFINITY;
    for p in &t.panels {
        let poly = p.polygon.as_ref().unwrap();
        let n = poly.points.len();
        for (i, name) in poly.edges.iter().enumerate() {
            if name.starts_with("top") || name == "top" {
                let (a, b) = (poly.points[i], poly.points[(i + 1) % n]);
                top_len += a.distance(b);
                // The panel's top in the world: its placement y minus the polygon y.
                top_y = top_y.max(p.placement.translation.y - a.y.min(b.y));
            }
        }
    }
    eprintln!(
        "{}: top edges total {:.1} cm, top at y {:.3} m; body bust {:.1} cm at {:.3}, underarm {:.3}",
        style.name(),
        top_len * 100.,
        top_y,
        body.bust * 100.,
        body.bust_y,
        body.underarm_y
    );
    for dy in [0., -0.02, -0.04, -0.06, -0.08] {
        let y = top_y + dy;
        let g = fashioncraft::avatar_shape::torso_girth(&avatar.0, &avatar.1, y).unwrap();
        eprintln!(
            "  body girth at {y:.3} m: {:?} cm",
            g.map(|g| (g * 1000.).round() / 10.)
        );
    }
}

/// Where the 1820's hip gusset and back start relative to each other (a diagnostic).
#[test]
#[ignore = "prints the 1820's start geometry"]
fn where_the_1820_hip_gusset_starts() {
    let avatar = mannequin();
    let t = build(
        &json!({"kind": "corset", "corset": "corset_1820", "waist_reduction_cm": 0}),
        &avatar,
    )
    .template;
    for p in &t.panels {
        if p.id == "panel-1-right" || p.id == "panel-2-right" {
            eprintln!(
                "{}: placement {:?}, wrap {:?}",
                p.id,
                p.placement.translation.to_array(),
                t.panel_wraps.get(&p.id)
            );
        }
    }
    let g = t.compile().unwrap();
    let x = &g.initial_state.x;
    for p in &t.panels {
        if p.id == "panel-1-left" || p.id == "panel-2-left" {
            eprintln!(
                "{}: placement {:?}, wrap {:?}",
                p.id,
                p.placement.translation.to_array(),
                t.panel_wraps.get(&p.id)
            );
        }
    }
    let back = g.panels.iter().find(|r| r.id == "panel-1-left").unwrap();
    let gusset = g.panels.iter().find(|r| r.id == "panel-2-left").unwrap();
    let mut worst = (f64::INFINITY, DVec3::ZERO, DVec3::ZERO);
    for v in gusset.vertices.clone() {
        for w in back.vertices.clone() {
            let d = x[v].distance(x[w]);
            if d < worst.0 {
                worst = (d, x[v], x[w]);
            }
        }
    }
    eprintln!(
        "closest gusset vertex to a back vertex: {:.1} mm, gusset {:?} back {:?}",
        worst.0 * 1000.,
        (worst.1 * 100.).to_array(),
        (worst.2 * 100.).to_array()
    );
    // Does the start equal the placement plus the wrap's bend of the local point?
    for (id, range) in [("panel-1-left", back), ("panel-2-left", gusset)] {
        let panel = t.panels.iter().find(|p| p.id == id).unwrap();
        let wrap = t.panel_wraps[id];
        let v = range
            .vertices
            .clone()
            .max_by(|a, b| g.mesh.uv[*a].y.partial_cmp(&g.mesh.uv[*b].y).unwrap())
            .unwrap();
        let uv = g.mesh.uv[v];
        let bent = wrap.bend(DVec3::new(uv.x, -uv.y, 0.));
        let predicted = panel.placement.translation + bent;
        eprintln!(
            "{id}: uv {:?} start {:?} predicted {:?} (rotation {:?})",
            (uv * 100.).to_array(),
            (x[v] * 100.).to_array(),
            (predicted * 100.).to_array(),
            panel.placement.rotation_degrees.to_array()
        );
    }
    // The gusset's vertices nearest the hem and the back's vertices near them.
    let mut gv: Vec<usize> = gusset.vertices.clone().collect();
    gv.sort_by(|a, b| x[*b].y.partial_cmp(&x[*a].y).unwrap());
    for v in gv.iter().rev().take(5) {
        let near = back
            .vertices
            .clone()
            .min_by(|a, b| {
                x[*a]
                    .distance(x[*v])
                    .partial_cmp(&x[*b].distance(x[*v]))
                    .unwrap()
            })
            .unwrap();
        eprintln!(
            "gusset uv {:?} at {:?} nearest back uv {:?} at {:?} ({:.1} mm)",
            (g.mesh.uv[*v] * 100.).to_array(),
            (x[*v] * 100.).to_array(),
            (g.mesh.uv[near] * 100.).to_array(),
            (x[near] * 100.).to_array(),
            x[*v].distance(x[near]) * 1000.
        );
    }
}

/// The mannequin reshaped to `height`, `bust`, `waist` and `hip` (metres), arms and inseam
/// scaled with the height.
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

/// Every block drafts on figures across the books' size range and beyond its proportions: the
/// smallest and largest sizes of the tables (bust 80 to 124 cm, waist 62 to 104, hip 84 to
/// 130) at 1.55 and 1.90 m, a figure with no waist to speak of and one with wide hips. Each
/// compiles, is sewn cleanly, starts clear of its avatar and sums to the reduced half waist.
#[test]
fn every_block_drafts_across_the_size_range() {
    use fashioncraft::garment_spec::CorsetStyle;
    let figures = [
        ("size 80/62/84 at 1.55 m", 1.55, 0.80, 0.62, 0.84),
        ("size 94/76/100 at 1.68 m", 1.68, 0.94, 0.76, 1.00),
        ("size 112/94/118 at 1.75 m", 1.75, 1.12, 0.94, 1.18),
        ("size 124/104/130 at 1.90 m", 1.90, 1.24, 1.04, 1.30),
        ("apple 102/98/100 at 1.70 m", 1.70, 1.02, 0.98, 1.00),
        ("pear 86/70/112 at 1.65 m", 1.65, 0.86, 0.70, 1.12),
    ];
    let only = std::env::var("CORSET_ONLY").ok();
    let figure = std::env::var("CORSET_FIGURE").ok();
    let mut drafted = 0;
    for (name, height, bust, waist, hip) in figures {
        if figure.as_deref().is_some_and(|f| !name.contains(f)) {
            continue;
        }
        let Some(avatar) = shaped(height, bust, waist, hip) else {
            eprintln!("{name}: the mannequin would not reshape to it");
            continue;
        };
        let body = Body::measure(&avatar.0, &avatar.1).unwrap();
        for style in CorsetStyle::ALL {
            let key = serde_json::to_value(style).unwrap();
            if only.as_deref().is_some_and(|o| key.as_str() != Some(o)) {
                continue;
            }
            let what = format!("{} on {name}", style.name());
            let body_ref = &body;
            let c = garment_spec::compile(
                &spec(json!({"kind": "corset", "corset": key})),
                body_ref,
                Some(&avatar.0.vertices),
            )
            .unwrap_or_else(|e| panic!("{what}: {e}"));
            let t = &c.template;
            let report = audit::report(t).unwrap();
            assert!(
                report.valid,
                "{what}: {}",
                serde_json::to_string(&report.seams).unwrap()
            );
            for sm in &report.seams {
                assert!(
                    sm.errors.is_empty(),
                    "{what}: {} {:?}",
                    sm.seam_id,
                    sm.errors
                );
                assert!(!sm.allow_ease, "{what}: {} is eased", sm.seam_id);
            }
            starts_clear(t, &avatar.0, &what);
            // A stomacher across the centre front counts half to each side.
            let waist_drafted: f64 =
                t.panels
                    .iter()
                    .filter(|p| p.id.ends_with("-right") || p.id == "stomacher")
                    .filter_map(|p| p.polygon.as_ref().map(|poly| (p.id == "stomacher", poly)))
                    .filter_map(|(half, poly)| {
                        poly.lines.iter().find(|l| l.id == "waist").map(|l| {
                            (l.points[0].distance(l.points[1])) * if half { 0.5 } else { 1. }
                        })
                    })
                    .sum();
            let s = body.scale();
            let reduction = if style == CorsetStyle::Corset1820 {
                0.02
            } else {
                0.05
            } * s;
            assert!(
                (waist_drafted - (body.waist - reduction) / 2.).abs() < 2e-3,
                "{what}: gores {:.1} cm wide at the waist, the block's {:.1}",
                waist_drafted * 100.,
                (body.waist - reduction) / 2. * 100.
            );
            drafted += 1;
        }
    }
    assert!(drafted >= 40, "{drafted} blocks drafted across the figures");
}
