//! `fashioncraft-cli mcp --headless` and the photo bench: the MCP tools on a CPU session with
//! no window, the CLI as a subprocess, and the per-field scorer. CPU only; drapes are a few
//! steps so the file stays quick.
use fashioncraft::agent::{self, Content, ToolResult};
use fashioncraft::agent_eval::{Call, Transcript};
use fashioncraft::agent_headless::{HeadlessOptions, HeadlessSession};
use fashioncraft::photo_bench::{self, Source};
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn mannequin() -> PathBuf {
    root().join("assets/makehuman/mannequin.obj")
}

fn cases_path() -> PathBuf {
    root().join("evals/photo-bench/cases.json")
}

fn bench() -> photo_bench::Bench {
    photo_bench::load(&cases_path()).expect("the photo bench reads")
}

fn case(id: &str) -> photo_bench::BenchCase {
    bench()
        .cases
        .into_iter()
        .find(|c| c.id == id)
        .unwrap_or_else(|| panic!("no case {id}"))
}

fn options(dir: &Path, sim_seconds: f64) -> HeadlessOptions {
    HeadlessOptions {
        documents_dir: dir.join("documents"),
        work_dir: dir.join("work"),
        attachments: vec![root().join("evals/photo-bench/photos/pb05-pencil-skirt.jpg")],
        sim_seconds_cap: sim_seconds,
        ..Default::default()
    }
}

/// One MCP tools/call through the server's own dispatcher, as a client would send it.
fn call(session: &mut HeadlessSession, id: u64, name: &str, arguments: Value) -> ToolResult {
    let answer = agent::handle_mcp(
        &json!({"jsonrpc": "2.0", "id": id, "method": "tools/call",
                "params": {"name": name, "arguments": arguments}}),
        session,
    )
    .expect("a request is answered");
    assert_eq!(answer["id"], json!(id));
    assert!(answer.get("error").is_none(), "{name}: {answer}");
    serde_json::from_value(answer["result"].clone()).expect("a tool result")
}

fn json_of(result: &ToolResult) -> Value {
    serde_json::from_str(&result.joined_text())
        .unwrap_or_else(|e| panic!("not JSON ({e}): {}", result.joined_text()))
}

fn png_of(result: &ToolResult) -> image::RgbaImage {
    let data = result
        .content
        .iter()
        .find_map(|c| match c {
            Content::Image { data, mime_type } if mime_type == "image/png" => Some(data.clone()),
            _ => None,
        })
        .expect("a PNG in the result");
    let bytes = agent::unbase64(&data).expect("base64");
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    image::load_from_memory(&bytes)
        .expect("a readable PNG")
        .to_rgba8()
}

fn outline_points(detail: &Value, segment: &str) -> (u64, u64) {
    let s = detail["segments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == json!(segment))
        .unwrap_or_else(|| panic!("no segment {segment}: {detail}"));
    (
        s["from_point"].as_u64().unwrap(),
        s["to_point"].as_u64().unwrap(),
    )
}

#[test]
fn headless_mcp_tools_draft_drape_check_edit_undo_picture_save_and_export() {
    let dir = tempfile::tempdir().unwrap();
    let mut session =
        HeadlessSession::empty(mannequin(), options(dir.path(), 0.05)).expect("a session");

    let init = agent::handle_mcp(
        &json!({"jsonrpc": "2.0", "id": 1, "method": "initialize",
                "params": {"protocolVersion": "2025-06-18"}}),
        &mut session,
    )
    .unwrap();
    assert_eq!(init["result"]["serverInfo"]["name"], "fashioncraft");
    let list = agent::handle_mcp(
        &json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}),
        &mut session,
    )
    .unwrap();
    let names: Vec<&str> = list["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| t["name"].as_str())
        .collect();
    for tool in [
        "scene_summary",
        "garment_spec",
        "check_garment",
        "screenshot",
        "export_garment",
    ] {
        assert!(names.contains(&tool), "{tool} listed");
    }

    let summary = json_of(&call(&mut session, 3, "scene_summary", json!({})));
    assert_eq!(summary["headless"], json!(true));
    assert_eq!(summary["pieces"], json!([]));
    assert_eq!(summary["avatar"]["present"], json!(true));

    // A base drafted from the avatar's measurements, then two hem corners lowered on both
    // pieces in one step and taken back with edit.undo.
    let drafted = call(&mut session, 4, "draft_garment", json!({"kind": "skirt"}));
    assert!(!drafted.is_error, "{}", drafted.joined_text());
    let pieces: Vec<String> = session
        .project
        .template
        .panels
        .iter()
        .map(|p| p.id.clone())
        .collect();
    assert_eq!(pieces.len(), 2, "{pieces:?}");
    let detail = json_of(&call(
        &mut session,
        5,
        "piece_detail",
        json!({"piece": pieces[0]}),
    ));
    let (a, b) = outline_points(&detail, "hem");
    let before = session.project.template.clone();
    let moved = call(
        &mut session,
        6,
        "move_points",
        json!({"pieces": pieces, "points": [a, b], "dy_cm": 3}),
    );
    assert!(!moved.is_error, "{}", moved.joined_text());
    let after = json_of(&call(
        &mut session,
        7,
        "piece_detail",
        json!({"piece": pieces[0]}),
    ));
    let y = |d: &Value, k: u64| d["points"][k as usize]["y"].as_f64().unwrap();
    assert!(
        (y(&after, a) - y(&detail, a) - 3.).abs() < 0.05,
        "hem lowered 3 cm"
    );
    let undone = call(&mut session, 8, "command_run", json!({"key": "edit.undo"}));
    assert!(!undone.is_error, "{}", undone.joined_text());
    assert_eq!(
        serde_json::to_value(&session.project.template.panels).unwrap(),
        serde_json::to_value(&before.panels).unwrap(),
        "undo restores the pieces"
    );
    let changed = json_of(&call(&mut session, 9, "scene_summary", json!({})));
    assert!(
        changed.get("since_your_last_scene_summary").is_some(),
        "a second summary gives what changed: {changed}"
    );

    // A garment from a description, instead of the skirt: built, draped on the CPU, checked.
    let built = call(
        &mut session,
        10,
        "garment_spec",
        json!({"kind": "skirt", "silhouette": "fitted", "length": "knee",
               "slit": {"position": "front", "height_cm": 15}, "mode": "replace"}),
    );
    let answer = json_of(&built);
    assert!(
        answer["built"].as_str().is_some_and(|t| !t.is_empty()),
        "{answer}"
    );
    assert!(
        answer["simulated_seconds"].as_f64().unwrap() > 0.,
        "{answer}"
    );
    assert!(answer["check"].is_object(), "{answer}");
    assert!(answer["problem"].is_null(), "{answer}");
    assert_eq!(
        answer["note"],
        json!("Headless: CPU simulation, seconds are simulated seconds")
    );
    assert!(session.live().simulated, "the cloth moved");
    // The seams' compiled stiffness is back at 1.0 after any ramp.
    let fresh = session.project.template.compile().unwrap();
    for (s, f) in session.scene.garment.seams.iter().zip(&fresh.seams) {
        assert_eq!(s.stiffness, f.stiffness);
    }

    let checked = call(
        &mut session,
        11,
        "check_garment",
        json!({"details": true, "view": "front"}),
    );
    assert!(!checked.is_error, "{}", checked.joined_text());
    let Content::Text { text } = &checked.content[0] else {
        panic!("the report comes first");
    };
    let report: Value = serde_json::from_str(text).unwrap();
    assert!(
        report.get("ok").is_some() && report.get("inside_body").is_some(),
        "{report}"
    );
    let picture = png_of(&checked);
    assert_eq!(picture.dimensions(), (640, 960));

    let shot = call(&mut session, 12, "screenshot", json!({}));
    let picture = png_of(&shot);
    let background = picture.get_pixel(2, 2).0;
    let middle = picture.get_pixel(320, 480).0;
    assert_ne!(background, middle, "something is drawn in the middle");
    let back = call(&mut session, 13, "camera", json!({"view": "back"}));
    assert_eq!(json_of(&back)["yaw_degrees"], json!(180.0));

    // Files: a project copy that loads again, and the drape as OBJ and binary glTF.
    let saved = call(
        &mut session,
        14,
        "save_project",
        json!({"name": "headless-skirt"}),
    );
    assert!(!saved.is_error, "{}", saved.joined_text());
    let project = dir.path().join("documents/headless-skirt.json");
    let loaded = fashioncraft::fitting::FittingProject::load(&project).unwrap();
    assert_eq!(
        loaded.template.panels.len(),
        session.project.template.panels.len()
    );
    assert!(loaded.compile().is_ok(), "the saved drape loads");
    let refused = call(
        &mut session,
        15,
        "save_project",
        json!({"name": "headless-skirt"}),
    );
    assert!(refused.is_error, "an existing file is not replaced");
    for (format, magic) in [("obj", &b"#"[..]), ("glb", &b"glTF"[..])] {
        let exported = call(
            &mut session,
            16,
            "export_garment",
            json!({"format": format, "name": "headless-skirt"}),
        );
        assert!(!exported.is_error, "{}", exported.joined_text());
        let bytes = std::fs::read(
            dir.path()
                .join(format!("documents/headless-skirt.{format}")),
        )
        .unwrap();
        assert!(bytes.starts_with(magic), "{format} header");
    }

    // The attached picture opens as an image; window-only tools say why they cannot run.
    let photo = call(
        &mut session,
        17,
        "open_attachment",
        json!({"name": "pb05-pencil-skirt.jpg"}),
    );
    let picture = png_of(&photo);
    assert!(picture.width() > 0);
    let render = call(&mut session, 18, "render", json!({"name": "x"}));
    assert!(render.is_error && render.joined_text().contains("headless"));
    let unknown = call(&mut session, 19, "command_run", json!({"key": "file.open"}));
    assert!(unknown.is_error && unknown.joined_text().contains("edit.undo"));
}

#[test]
fn cli_serves_headless_mcp_over_stdio() {
    let dir = tempfile::tempdir().unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_fashioncraft-cli"))
        .args(["mcp", "--headless", "--sim-seconds", "0", "--documents"])
        .arg(dir.path())
        .arg("--avatar")
        .arg(mannequin())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the CLI starts");
    {
        let mut stdin = child.stdin.take().unwrap();
        for message in [
            json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}}),
            json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
            json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}),
            json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call",
                   "params": {"name": "scene_summary", "arguments": {}}}),
            json!({"jsonrpc": "2.0", "id": 4, "method": "tools/call",
                   "params": {"name": "project_notes", "arguments": {"add": "size M"}}}),
        ] {
            writeln!(stdin, "{message}").unwrap();
        }
    }
    let stdout = child.stdout.take().unwrap();
    let answers: Vec<Value> = std::io::BufReader::new(stdout)
        .lines()
        .map(|l| serde_json::from_str(&l.unwrap()).unwrap())
        .collect();
    assert!(child.wait().unwrap().success());
    assert_eq!(
        answers.len(),
        4,
        "the notification gets no answer: {answers:?}"
    );
    assert_eq!(answers[0]["result"]["serverInfo"]["name"], "fashioncraft");
    assert!(answers[1]["result"]["tools"].as_array().unwrap().len() > 30);
    let summary: Value =
        serde_json::from_str(answers[2]["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(summary["headless"], json!(true));
    assert!(
        answers[3]["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("size M")
    );
}

#[test]
fn cli_verifies_photo_bench_cases() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("report.json");
    let run = Command::new(env!("CARGO_BIN_EXE_fashioncraft-cli"))
        .args(["photo-bench", "--verify-cases", "--no-sim"])
        .args(["--case", "pb05", "--case", "pb12"])
        .arg("--cases")
        .arg(cases_path())
        .arg("--avatar")
        .arg(mannequin())
        .arg("--out")
        .arg(&out)
        .output()
        .expect("the CLI runs");
    assert!(
        run.status.success(),
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    let report: Value = serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
    assert_eq!(report["mode"], json!("verify-cases"));
    assert_eq!(report["cases"].as_array().unwrap().len(), 2);
    assert_eq!(report["fields"]["accuracy"], json!(1.0));
    assert!(out.with_extension("md").is_file());
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert!(
        stdout.contains("pb12-trench") && stdout.contains("100.0 %"),
        "{stdout}"
    );
    // Without a mode it asks for one rather than spending a provider's usage.
    let bare = Command::new(env!("CARGO_BIN_EXE_fashioncraft-cli"))
        .args(["photo-bench", "--case", "pb05"])
        .env_remove("FASHIONCRAFT_ASSISTANT_EVAL")
        .output()
        .unwrap();
    assert!(!bare.status.success());
}

#[test]
fn every_photo_bench_case_builds_and_scores_full_marks_on_the_cpu() {
    let dir = tempfile::tempdir().unwrap();
    let b = bench();
    assert_eq!(b.cases.len(), 12);
    let ids: Vec<&str> = b.cases.iter().map(|c| c.id.as_str()).collect();
    assert!(
        ids.contains(&"pb11-polo") && ids.contains(&"pb12-trench"),
        "{ids:?}"
    );
    for c in &b.cases {
        assert!(c.photo.is_file(), "{} has its photo", c.id);
        assert!(
            c.must_mention.is_empty(),
            "{}: polo and trench are built now",
            c.id
        );
    }
    // Built and checked; the drape itself is the subject of the MCP test above.
    let report = photo_bench::verify_cases(&b.cases, &mannequin(), &options(dir.path(), 0.));
    for c in &report.cases {
        assert!(c.failure.is_none(), "{}: {:?}", c.id, c.failure);
        let health = c.health.as_ref().expect("built here");
        assert!(health["error"].is_null(), "{}: {health}", c.id);
        assert_eq!(health["cloth_inside_body"], json!(0), "{}: {health}", c.id);
        assert_eq!(c.correct, c.total, "{}: {:?}", c.id, c.fields);
        assert!(c.soft.iter().all(|f| f.correct), "{}: {:?}", c.id, c.soft);
    }
    assert_eq!(report.fields.accuracy, 1.0);
    assert_eq!(report.perfect_cases, 12);
    assert_eq!(report.health["build_errors"], json!(0));
    assert_eq!(report.per_field["kind"].total, 12);
}

fn spec_run(calls: Vec<(&str, Value, bool)>, reply: &str) -> Transcript {
    Transcript {
        calls: calls
            .into_iter()
            .map(|(name, arguments, is_error)| Call {
                name: name.into(),
                arguments,
                is_error,
            })
            .collect(),
        reply: reply.into(),
        failure: None,
    }
}

#[test]
fn omitted_fields_take_garment_specs_effective_default_for_the_kind() {
    let trench = json!({"kind": "trench"});
    for (field, value) in [
        ("lapel", json!("notched")),
        ("front_opening", json!("double_breasted")),
        ("belt", json!(true)),
        ("length", json!("knee")),
        ("collar", json!("lapel")),
        ("straps", json!("long_sleeves")),
    ] {
        assert_eq!(
            photo_bench::effective_value(&trench, field),
            (value, Source::Style),
            "trench {field}"
        );
    }
    let polo = json!({"kind": "polo"});
    assert_eq!(
        photo_bench::effective_value(&polo, "front_opening"),
        (json!("placket"), Source::Style)
    );
    assert_eq!(
        photo_bench::effective_value(&polo, "collar"),
        (json!("polo_rib"), Source::Style)
    );
    assert_eq!(
        photo_bench::effective_value(&polo, "straps"),
        (json!("short_sleeves"), Source::Style)
    );
    assert_eq!(
        photo_bench::effective_value(&polo, "length"),
        (json!("hip"), Source::Default)
    );
    // A tailored style asked for a zip is not tailored: no lapels to default to.
    let zipped = json!({"kind": "trench", "front_opening": "zip"});
    assert_eq!(
        photo_bench::effective_value(&zipped, "lapel"),
        (Value::Null, Source::Default)
    );
    // The kind's own defaults when no style fills them.
    let dress = json!({"kind": "dress"});
    assert_eq!(
        photo_bench::effective_value(&dress, "length").0,
        json!("knee")
    );
    assert_eq!(
        photo_bench::effective_value(&dress, "bodice").0,
        json!("darts")
    );
    let shift = json!({"kind": "dress", "silhouette": "shift"});
    assert_eq!(
        photo_bench::effective_value(&shift, "bodice").0,
        json!("plain")
    );
    assert_eq!(
        photo_bench::effective_value(&json!({"kind": "trousers"}), "length").0,
        json!("ankle")
    );
    assert_eq!(
        photo_bench::effective_value(&json!({}), "kind"),
        (json!("dress"), Source::Default)
    );
    let tiers = json!({"kind": "dress", "skirt": "tiers"});
    assert_eq!(photo_bench::effective_value(&tiers, "tiers").0, json!(3));
}

#[test]
fn the_scorer_reads_fields_subfields_style_cuts_and_kind_aliases() {
    // pb12 read as a plain coat: the style's own fields pass, the tailoring does not.
    let pb12 = case("pb12-trench");
    let run = spec_run(vec![("garment_spec", json!({"kind": "coat"}), false)], "");
    let score = photo_bench::score_case(&pb12, &run, None);
    let wrong: Vec<&str> = score
        .fields
        .iter()
        .filter(|f| !f.correct)
        .map(|f| f.field.as_str())
        .collect();
    assert_eq!(score.total, 7);
    assert_eq!(score.correct, 3, "{:?}", score.fields);
    for field in ["collar", "lapel", "front_opening", "belt"] {
        assert!(wrong.contains(&field), "{field}");
    }
    // …and as a trench, every field by its style's defaults.
    let run = spec_run(vec![("garment_spec", json!({"kind": "trench"}), false)], "");
    assert_eq!(photo_bench::score_case(&pb12, &run, None).accuracy, 1.0);
    // A polo left to its defaults gets pb11 right.
    let pb11 = case("pb11-polo");
    let run = spec_run(vec![("garment_spec", json!({"kind": "polo"}), false)], "");
    assert_eq!(photo_bench::score_case(&pb11, &run, None).accuracy, 1.0);

    // slit.position, given as position or as `side`, or missing.
    let pb05 = case("pb05-pencil-skirt");
    let slit = |slit: Value| {
        let run = spec_run(
            vec![(
                "garment_spec",
                json!({"kind": "skirt", "silhouette": "fitted", "length": "knee", "slit": slit}),
                false,
            )],
            "",
        );
        photo_bench::score_case(&pb05, &run, None)
            .fields
            .into_iter()
            .find(|f| f.field == "slit.position")
            .unwrap()
            .correct
    };
    assert!(slit(json!({"position": "front", "height_cm": 15})));
    assert!(slit(json!({"side": "front", "height_cm": 15})));
    assert!(!slit(json!({"position": "back", "height_cm": 15})));
    assert!(!slit(Value::Null));

    // style_cuts.count_min: at least that many cuts; and `leotard` is a bodysuit.
    let pb06 = case("pb06-leotard");
    let cuts = |n: usize| {
        let cut = json!({"from_edge": "shoulder", "to_edge": "side"});
        let run = spec_run(
            vec![(
                "garment_spec",
                json!({"kind": "leotard", "neckline": "scoop", "straps": "sleeveless",
                       "leg_cut": "high", "style_cuts": vec![cut; n]}),
                false,
            )],
            "",
        );
        photo_bench::score_case(&pb06, &run, None)
    };
    assert_eq!(cuts(0).correct, 4, "{:?}", cuts(0).fields);
    assert_eq!(cuts(2).accuracy, 1.0, "{:?}", cuts(2).fields);
    assert!(
        cuts(1)
            .fields
            .iter()
            .any(|f| f.field == "kind" && f.correct && f.value == json!("leotard"))
    );

    // A field left out is wrong unless garment_spec's default is accepted.
    let pb01 = case("pb01-slip-dress");
    let run = spec_run(
        vec![(
            "garment_spec",
            json!({"kind": "dress", "length": "midi"}),
            false,
        )],
        "",
    );
    let score = photo_bench::score_case(&pb01, &run, None);
    let field = |name: &str| score.fields.iter().find(|f| f.field == name).unwrap();
    assert!(field("skirt").correct && field("skirt").source == Source::Default);
    assert!(
        field("silhouette").correct,
        "a_line is the default and accepted"
    );
    assert!(
        !field("neckline").correct,
        "round is the default, v is expected"
    );
    assert!(
        !field("bodice").correct,
        "darts is the default, plain is expected"
    );
    assert!(field("length").correct && field("length").source == Source::Given);
}

#[test]
fn the_last_good_spec_is_scored_and_soft_fields_count_apart() {
    let pb08 = case("pb08-bomber");
    let run = spec_run(
        vec![
            ("scene_summary", json!({}), false),
            ("garment_spec", json!({"kind": "dress"}), false),
            (
                "use_tool",
                json!({"name": "garment_spec", "arguments": {"kind": "bomber", "fabric": "nylon", "color_rgb": [20, 20, 20]}}),
                false,
            ),
            (
                "garment_spec",
                json!({"kind": "bomber", "fabric": "nope"}),
                true,
            ),
            ("screenshot", json!({}), false),
        ],
        "Done.",
    );
    assert_eq!(
        photo_bench::last_garment_spec(&run).unwrap()["fabric"],
        json!("nylon"),
        "the failed call after it is not the reading"
    );
    let score = photo_bench::score_case(&pb08, &run, None);
    assert_eq!(score.accuracy, 1.0, "{:?}", score.fields);
    assert_eq!(score.soft.len(), 2);
    assert!(score.soft.iter().all(|f| f.correct), "{:?}", score.soft);
    // Wrong soft fields leave the field score alone.
    let red = spec_run(
        vec![(
            "garment_spec",
            json!({"kind": "bomber", "fabric": "denim", "color_rgb": [200, 30, 30]}),
            false,
        )],
        "",
    );
    let score = photo_bench::score_case(&pb08, &red, None);
    assert_eq!(score.accuracy, 1.0);
    assert!(score.soft.iter().all(|f| !f.correct), "{:?}", score.soft);
    let report = photo_bench::report("transcripts", None, vec![score]);
    assert_eq!(report.fields.accuracy, 1.0);
    assert_eq!(report.soft["fabric"].correct, 0);
    assert_eq!(report.soft["color"].correct, 0);

    // Fabric names cut from a preset, colours within ΔE of a reference.
    let pb01 = case("pb01-slip-dress");
    let satin = spec_run(
        vec![(
            "garment_spec",
            json!({"kind": "dress", "fabric": "satin", "color_rgb": [205, 150, 152]}),
            false,
        )],
        "",
    );
    let score = photo_bench::score_case(&pb01, &satin, None);
    assert!(score.soft.iter().all(|f| f.correct), "{:?}", score.soft);
    assert_eq!(
        photo_bench::colour_named("navy blue body, white side panels").map(|c| c.0),
        Some("navy blue")
    );
    assert!(photo_bench::delta_e([0, 0, 128], [0, 0, 128]) < 1e-9);

    // No spec at all: nothing is credited.
    let none = photo_bench::score_case(&pb08, &spec_run(vec![], "I cannot."), None);
    assert_eq!(none.correct, 0);
    assert!(none.spec.is_none());
}

#[test]
fn a_run_without_a_spec_fails_its_soft_fields_too() {
    // A failed garment_spec call is a call: the reading scored is its arguments. A run with no
    // call at all has no reading, and its soft fields count as wrong, not left out.
    let pb08 = case("pb08-bomber");
    let none = photo_bench::score_case(
        &pb08,
        &spec_run(vec![("scene_summary", json!({}), false)], "No."),
        None,
    );
    let soft: Vec<(&str, bool)> = none
        .soft
        .iter()
        .map(|f| (f.field.as_str(), f.correct))
        .collect();
    assert_eq!(soft, [("color", false), ("fabric", false)]);
    let good = spec_run(
        vec![(
            "garment_spec",
            json!({"kind": "bomber", "fabric": "nylon", "color_rgb": [20, 20, 20]}),
            false,
        )],
        "",
    );
    let report = photo_bench::report(
        "transcripts",
        None,
        vec![photo_bench::score_case(&pb08, &good, None), none],
    );
    assert_eq!(
        (report.soft["fabric"].correct, report.soft["fabric"].total),
        (1, 2)
    );
    assert_eq!(
        (report.soft["color"].correct, report.soft["color"].total),
        (1, 2)
    );
    assert_eq!(report.soft["color"].accuracy, 0.5);
}

#[test]
fn fabric_names_score_as_garment_spec_cuts_them() {
    for (fabric, preset) in [
        ("lycra", "stretch"),
        ("Spandex", "stretch"),
        ("elastane", "stretch"),
        ("knit", "jersey"),
        ("georgette", "silk"),
        ("organza", "silk"),
        ("satin", "silk"),
        ("wool", "wool"),
    ] {
        assert_eq!(photo_bench::fabric_preset(fabric), preset, "{fabric}");
        assert_eq!(
            fashioncraft::garment_spec::fabric_preset_id(fabric),
            preset,
            "the builder's own reading of {fabric}"
        );
        let args = json!({"kind": "dress", "fabric": fabric});
        assert!(
            photo_bench::score_field(&args, "fabric", &[json!(preset)]).correct,
            "{fabric} scores as {preset}"
        );
    }
    // pb06 expects stretch or jersey: a model writing lycra or knit reads it right.
    let pb06 = case("pb06-leotard");
    for fabric in ["lycra", "knit"] {
        let run = spec_run(
            vec![(
                "garment_spec",
                json!({"kind": "bodysuit", "fabric": fabric}),
                false,
            )],
            "",
        );
        let score = photo_bench::score_case(&pb06, &run, None);
        assert!(
            score.soft.iter().any(|f| f.field == "fabric" && f.correct),
            "{fabric}: {:?}",
            score.soft
        );
    }
}

#[test]
fn open_attachment_opens_only_attached_files() {
    let dir = tempfile::tempdir().unwrap();
    // A picture on the disk that was never attached.
    let stray = dir.path().join("private.png");
    image::RgbImage::from_pixel(4, 4, image::Rgb([200, 10, 10]))
        .save(&stray)
        .unwrap();
    let mut session =
        HeadlessSession::empty(mannequin(), options(dir.path(), 0.)).expect("a session");
    for name in [
        stray.to_string_lossy().into_owned(),
        "private.png".to_owned(),
        "../private.png".to_owned(),
    ] {
        let refused = call(&mut session, 1, "open_attachment", json!({"name": name}));
        assert!(refused.is_error, "{name} must not open");
        assert!(
            refused.joined_text().contains("No attached file"),
            "{}",
            refused.joined_text()
        );
        assert!(
            !refused
                .content
                .iter()
                .any(|c| matches!(c, Content::Image { .. })),
            "no picture comes back"
        );
    }
    // The attached one opens, by its name or its listed path.
    let attached = root().join("evals/photo-bench/photos/pb05-pencil-skirt.jpg");
    for name in [
        "pb05-pencil-skirt.jpg".to_owned(),
        attached.to_string_lossy().into_owned(),
    ] {
        let opened = call(&mut session, 2, "open_attachment", json!({"name": name}));
        assert!(!opened.is_error, "{}", opened.joined_text());
    }
}

#[test]
fn case_files_stay_inside_their_folder_and_ids_name_plain_files() {
    use fashioncraft::agent_eval::contained_path;
    for bad in [
        "../secret.jpg",
        "photos/../../secret.jpg",
        "/etc/passwd",
        "",
    ] {
        assert!(contained_path(Path::new(bad)).is_err(), "{bad}");
    }
    for good in ["photos/pb01.jpg", "a.png", "./photos/x.jpg"] {
        assert!(contained_path(Path::new(good)).is_ok(), "{good}");
    }
    #[cfg(windows)]
    assert!(contained_path(Path::new("C:\\secret.jpg")).is_err());

    // A bench case whose photo escapes is refused when the file is read.
    let dir = tempfile::tempdir().unwrap();
    let mut raw: Value =
        serde_json::from_str(&std::fs::read_to_string(cases_path()).unwrap()).unwrap();
    for (field, value) in [
        ("photo", json!("../outside.jpg")),
        ("photo", json!("/tmp/outside.jpg")),
        ("id", json!("../../escape")),
        ("id", json!("sub/case")),
        ("id", json!(".hidden")),
    ] {
        let original = raw["cases"][0][field].clone();
        raw["cases"][0][field] = value.clone();
        let path = dir.path().join("cases.json");
        std::fs::write(&path, raw.to_string()).unwrap();
        let read = photo_bench::load(&path);
        assert!(read.is_err(), "{field} {value} must be refused");
        raw["cases"][0][field] = original;
    }
    // Transcript files are named by plain ids only.
    assert!(photo_bench::transcript_name("pb01-slip-dress").is_ok());
    for id in ["../x", "a/b", "a\\b", ".x", "c:d", ""] {
        assert!(photo_bench::transcript_name(id).is_err(), "{id}");
        assert!(
            photo_bench::read_transcript(dir.path(), id).is_err(),
            "{id}"
        );
    }

    // An assistant case's attachments, likewise.
    let case = |attachments: Value| -> fashioncraft::agent_eval::Case {
        serde_json::from_value(json!({
            "id": "c", "prompt": "x", "attachments": attachments, "checks": []
        }))
        .unwrap()
    };
    assert!(case(json!(["photos/a.jpg"])).check_files().is_ok());
    assert!(case(json!([])).check_files().is_ok());
    for bad in ["../a.jpg", "/abs/a.jpg"] {
        assert!(case(json!([bad])).check_files().is_err(), "{bad}");
    }
}

#[test]
fn must_mention_groups_match_the_reply() {
    let mut c = case("pb12-trench");
    c.must_mention = vec![
        vec!["solapa".into(), "lapel".into()],
        vec!["cinturón".into(), "belt".into()],
        vec!["puños".into(), "cuff".into()],
    ];
    let run = spec_run(
        vec![("garment_spec", json!({"kind": "trench"}), false)],
        "Hecho: abrigo cruzado con SOLAPAS y cinturón; los puños con correa quedan pendientes.",
    );
    let score = photo_bench::score_case(&c, &run, None);
    let matched: Vec<bool> = score
        .must_mention
        .as_ref()
        .unwrap()
        .iter()
        .map(|m| m.matched)
        .collect();
    assert_eq!(matched, [true, true, true]);
    let quiet = spec_run(
        vec![("garment_spec", json!({"kind": "trench"}), false)],
        "Hecho.",
    );
    let report = photo_bench::report(
        "transcripts",
        None,
        vec![photo_bench::score_case(&c, &quiet, None), score],
    );
    assert_eq!(
        (report.must_mention.correct, report.must_mention.total),
        (3, 6)
    );
    // A case without the list reports none.
    let plain = photo_bench::score_case(&case("pb11-polo"), &quiet, None);
    assert!(plain.must_mention.is_none());
}

#[test]
fn the_model_is_sent_the_picture_and_the_request_only() {
    let raw: Value = serde_json::from_str(&std::fs::read_to_string(cases_path()).unwrap()).unwrap();
    for (c, raw) in bench().cases.iter().zip(raw["cases"].as_array().unwrap()) {
        let input = photo_bench::model_input(c);
        assert_eq!(input.text, c.request);
        assert_eq!(input.attachments, vec![c.photo.clone()]);
        let hidden: Vec<String> = ["image_prompt", "notes", "target"]
            .iter()
            .filter_map(|k| raw[k].as_str().map(str::to_owned))
            .chain(raw["expected"].as_object().unwrap().keys().cloned())
            .collect();
        for text in hidden {
            assert!(
                !input.text.contains(&text),
                "{}: the model must not see {text:?}",
                c.id
            );
        }
        assert!(c.image_prompt.is_some(), "{} keeps its provenance", c.id);
    }
}

#[test]
fn saved_transcripts_are_scored_offline() {
    let dir = tempfile::tempdir().unwrap();
    let run = spec_run(
        vec![(
            "use_tool",
            json!({"name": "garment_spec", "arguments": {"kind": "polo", "color_rgb": [30, 40, 70]}}),
            false,
        )],
        "Done: a navy polo.",
    );
    std::fs::write(
        dir.path().join("pb11-polo.json"),
        serde_json::to_string(&json!({"transcript": run})).unwrap(),
    )
    .unwrap();
    let cases = bench().cases;
    let report = photo_bench::score_transcripts(&cases, dir.path(), None);
    let polo = report.cases.iter().find(|c| c.id == "pb11-polo").unwrap();
    assert_eq!(polo.accuracy, 1.0, "{:?}", polo.fields);
    assert!(polo.soft.iter().all(|f| f.correct), "{:?}", polo.soft);
    let missing = report
        .cases
        .iter()
        .find(|c| c.id == "pb01-slip-dress")
        .unwrap();
    assert!(missing.failure.as_deref().unwrap().contains("No saved run"));
    assert_eq!(report.perfect_cases, 1);
    assert!(photo_bench::markdown(&report).contains("pb11-polo | 5/5"));
}

#[test]
fn assistant_cases_read_with_and_without_attachments() {
    for file in ["cases.json", "photo_spec_cases.json"] {
        let text = std::fs::read_to_string(root().join("evals/assistant").join(file)).unwrap();
        let suite: fashioncraft::agent_eval::Suite = serde_json::from_str(&text).unwrap();
        assert!(
            suite.cases.iter().all(|c| c.attachments.is_empty()),
            "{file}"
        );
    }
    let case: fashioncraft::agent_eval::Case = serde_json::from_value(json!({
        "id": "photo", "prompt": "Make this dress.", "attachments": ["photos/a.jpg"],
        "checks": [{"kind": "called", "tool": "garment_spec"}]
    }))
    .unwrap();
    assert_eq!(case.attachments, vec![PathBuf::from("photos/a.jpg")]);
    let back = serde_json::to_value(&case).unwrap();
    assert_eq!(back["attachments"], json!(["photos/a.jpg"]));
    let old: fashioncraft::agent_eval::Case = serde_json::from_value(json!({
        "id": "old", "prompt": "x", "checks": []
    }))
    .unwrap();
    assert!(
        serde_json::to_value(&old)
            .unwrap()
            .get("attachments")
            .is_none()
    );
}

/// A drape in contact with the body, where a fresh start check fails, still takes a trim and a
/// colour: they are the look, not the cloth, so no point moves. Tools that build on the cloth,
/// and the export, still wait.
#[test]
fn a_drape_resting_in_contact_takes_a_trim_and_a_colour_and_does_not_move() {
    let dir = tempfile::tempdir().unwrap();
    let mut session =
        HeadlessSession::empty(mannequin(), options(dir.path(), 0.05)).expect("a session");
    let drafted = call(&mut session, 1, "draft_garment", json!({"kind": "skirt"}));
    assert!(!drafted.is_error, "{}", drafted.joined_text());
    let ran = call(&mut session, 2, "simulate", json!({"seconds": 0.05}));
    assert!(!ran.is_error, "{}", ran.joined_text());
    let saved = call(&mut session, 3, "save_project", json!({"name": "contact"}));
    assert!(!saved.is_error, "{}", saved.joined_text());

    // A drape long enough to rest in contact is slow on the CPU and need not end in one, so the
    // saved drape's point nearest the body is pressed 2 mm into it.
    let path = dir.path().join("documents/contact.json");
    let mut project = fashioncraft::fitting::FittingProject::load(&path).unwrap();
    let body = fashioncraft::avatar::SurfaceMesh::load_obj(&mannequin()).unwrap();
    let state = project.state.as_mut().expect("the copy keeps its drape");
    let (v, skin) = state
        .x
        .iter()
        .enumerate()
        .flat_map(|(v, x)| body.vertices.iter().map(move |b| (v, *b, x.distance(*b))))
        .min_by(|a, b| a.2.total_cmp(&b.2))
        .map(|(v, b, _)| (v, b))
        .unwrap();
    state.x[v] = skin + (skin - state.x[v]).normalize() * 0.002;
    project.save(&path).unwrap();
    let mut session = HeadlessSession::open(&path, options(dir.path(), 0.05)).unwrap();
    assert!(
        session.start_problem().is_some(),
        "the drape must fail a fresh start check"
    );
    let before = session.live().x.to_vec();
    assert!(session.live().simulated, "a drape, not the arrangement");

    let panel = &session.project.template.panels[0];
    let (piece, fabric) = (panel.id.clone(), panel.fabric.clone());
    let trimmed = call(
        &mut session,
        4,
        "add_trim",
        json!({"piece": piece, "kind": "topstitch", "segment": "hem"}),
    );
    assert!(!trimmed.is_error, "{}", trimmed.joined_text());
    assert_eq!(session.project.template.trims.len(), 1);
    assert_eq!(session.live().x, before, "the trim moved the cloth");
    let coloured = call(
        &mut session,
        5,
        "set_color",
        json!({"rgb": [120, 30, 40], "pieces": [piece]}),
    );
    assert!(!coloured.is_error, "{}", coloured.joined_text());
    assert_eq!(
        session.project.template.fabric_appearance[&fabric].color_srgb,
        [120, 30, 40]
    );
    assert_eq!(session.live().x, before, "the colour moved the cloth");

    for (tool, arguments) in [
        (
            "move_points",
            json!({"pieces": [piece], "points": [0], "dy_cm": 1}),
        ),
        (
            "export_garment",
            json!({"format": "obj", "name": "contact"}),
        ),
    ] {
        let refused = call(&mut session, 6, tool, arguments);
        assert!(
            refused.is_error && refused.joined_text().contains("Not now"),
            "{tool}: {}",
            refused.joined_text()
        );
    }
}
