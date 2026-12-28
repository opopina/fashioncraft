//! Checks of variables, drafting steps and how a change reaches edited pieces.
use super::*;
use crate::{
    authoring::{self, Command},
    garment::{
        GarmentTemplate, curves,
        grading::{self, Grading, Size, SizeGroup},
        markings::{Notch, NotchKind, polyline_length},
        presets::{self, SkirtMeasurements},
    },
};
use glam::DVec2;

fn variable(name: &str, value: &str) -> Variable {
    Variable {
        name: name.into(),
        value: value.into(),
        kind: VariableKind::Length,
        role: VariableRole::Design,
        min: None,
        max: None,
        note: String::new(),
    }
}
fn step(id: &str, op: StepOp) -> ConstructionStep {
    ConstructionStep { id: id.into(), op }
}
fn point(id: &str, x: &str, y: &str) -> ConstructionStep {
    let (x, y) = (x.into(), y.into());
    step(id, StepOp::Point { x, y })
}
fn draft(variables: &[(&str, &str)], steps: Vec<ConstructionStep>) -> Construction {
    Construction {
        variables: variables.iter().map(|(n, v)| variable(n, v)).collect(),
        steps,
        ..Default::default()
    }
}
/// A length worked out in metres, with `a` = 10 cm.
fn length(text: &str) -> Result<f64, String> {
    let mut c = draft(&[("a", "10 cm"), ("result", text)], vec![]);
    c.variables[1].name = "result".into();
    c.solve().map(|s| s.number("result").unwrap())
}
fn skirt() -> GarmentTemplate {
    blocks::skirt(&SkirtMeasurements::default(), 3).unwrap()
}
fn set(t: &GarmentTemplate, values: &[(&str, &str)]) -> Result<GarmentTemplate, String> {
    let values = (values.iter())
        .map(|(n, v)| (n.to_string(), v.to_string()))
        .collect();
    authoring::apply(t, Command::SetVariables { values }).map(|e| e.template)
}
fn edit(t: &GarmentTemplate, command: Command) -> GarmentTemplate {
    authoring::apply(t, command).unwrap().template
}
/// A piece's outline moved so that its waist starts at zero: pieces that differ only in
/// where their material frame lies compare equal.
fn outline(t: &GarmentTemplate, panel: usize) -> Vec<DVec2> {
    let points = &t.panels[panel].polygon.as_ref().unwrap().points;
    points.iter().map(|p| *p - points[0]).collect()
}
fn assert_close(a: &[DVec2], b: &[DVec2]) {
    assert_eq!(a.len(), b.len());
    for (a, b) in a.iter().zip(b) {
        assert!(a.distance(*b) < 1e-9, "{a} is not {b}");
    }
}

#[test]
fn expressions_carry_units() {
    for (text, metres) in [
        ("74", 0.74),
        ("740 mm", 0.74),
        ("a + 1", 0.11),
        ("(a + 4)/4 - 5mm", 0.03),
        ("2*3 + 1", 0.07),
        ("a*sin(30)", 0.05),
        ("a*sin(30deg)", 0.05),
        ("a*cos(60°)", 0.05),
        ("-a^2/a", -0.1),
        ("sqrt(a^2 + (a*0)^2)", 0.1),
        ("max(a, 12, 3 cm)", 0.12),
        ("clamp(a, 2, 5)", 0.05),
        ("1 in", 0.0254),
    ] {
        let value = length(text).unwrap_or_else(|e| panic!("{text}: {e}"));
        assert!((value - metres).abs() < 1e-12, "{text} gives {value}");
    }
}

#[test]
fn expressions_that_mean_nothing_are_refused() {
    for (text, reason) in [
        ("a + 30deg", "cannot be added"),
        ("a*a", "expected a length"),
        ("a + a/a", "cannot be added"),
        ("a/0", "division by zero"),
        ("sqrt(a)", "no square root"),
        ("asin(2)", "outside"),
        ("a +", "ends too early"),
        ("1,5", "not understood"),
        ("missing + 1", "no variable or step missing"),
        ("tangent(1)", "no function"),
        ("1..2", "not a number"),
        ("a $ 1", "not understood"),
        ("result + 1", "circle"),
    ] {
        let error = length(text).expect_err(text);
        assert!(error.contains(reason), "{text}: {error}");
    }
    assert!(length(&"(".repeat(300)).unwrap_err().contains("too deeply"));
    assert!(length(&"1+".repeat(400)).unwrap_err().contains("longer"));
}

#[test]
fn a_circle_of_steps_names_its_way_round() {
    let c = draft(
        &[("a", "b"), ("b", "dist(P, Q)")],
        vec![point("P", "0", "0"), point("Q", "a", "0")],
    );
    let error = c.solve().unwrap_err();
    for name in ["a", "b", "Q"] {
        assert!(error.contains(name), "{error}");
    }
    assert!(error.contains('→'), "{error}");
}

#[test]
fn a_long_chain_ends_in_an_error_and_not_in_a_crash() {
    // Each step needs the next, which is the worst order there is.
    let mut steps: Vec<_> = (0..1500)
        .map(|i| point(&format!("p{i}"), &format!("x(p{}) + 1", i + 1), "0"))
        .collect();
    steps.push(point("p1500", "0", "0"));
    assert!(
        draft(&[], steps.clone())
            .solve()
            .unwrap_err()
            .contains("depend on each other")
    );
    steps.reverse();
    let solved = draft(&[], steps).solve().unwrap();
    assert!((solved.point("p0").unwrap().x - 15.).abs() < 1e-9);
}

#[test]
fn steps_construct_as_drawn() {
    let name = |s: &str| s.to_string();
    let c = draft(
        &[],
        vec![
            point("O", "0", "0"),
            point("X", "10", "0"),
            // Anticlockwise as seen, so up: a smaller y on the board.
            step(
                "Up",
                StepOp::Polar {
                    from: name("O"),
                    angle: name("angle(O, X) + 90"),
                    distance: name("dist(O, X)/2"),
                },
            ),
            step(
                "Mid",
                StepOp::Along {
                    from: name("O"),
                    to: name("X"),
                    distance: name("4"),
                },
            ),
            step(
                "Off",
                StepOp::Offset {
                    from: name("Mid"),
                    dx: name("0"),
                    dy: name("3"),
                },
            ),
            step(
                "Foot",
                StepOp::Foot {
                    from: name("Off"),
                    a: name("O"),
                    b: name("X"),
                },
            ),
            step(
                "Back",
                StepOp::Mirror {
                    from: name("Off"),
                    a: name("O"),
                    b: name("X"),
                },
            ),
            step(
                "Cross",
                StepOp::Cross {
                    a: name("Up"),
                    b: name("X"),
                    c: name("Off"),
                    d: name("Back"),
                },
            ),
        ],
    );
    let solved = c.solve().unwrap();
    for (id, x, y) in [
        ("Up", 0., -0.05),
        ("Mid", 0.04, 0.),
        ("Off", 0.04, 0.03),
        ("Foot", 0.04, 0.),
        ("Back", 0.04, -0.03),
        ("Cross", 0.04, -0.03),
    ] {
        let p = solved.point(id).unwrap();
        assert!(p.distance(DVec2::new(x, y)) < 1e-12, "{id} is at {p}");
    }
    let mut parallel = c;
    parallel.steps[7].op = StepOp::Cross {
        a: name("O"),
        b: name("X"),
        c: name("Mid"),
        d: name("Foot"),
    };
    // Mid and Foot are one point, so there is no line to cross.
    assert!(parallel.solve().unwrap_err().contains("lie on each other"));
}

/// A sleeve cap `width` wide whose height is solved so that its curve has the length of an
/// armhole.
fn cap(armhole: &str) -> Construction {
    let name = |s: &str| s.to_string();
    draft(
        &[("width", "32 cm"), ("armhole", armhole)],
        vec![
            point("L", "0", "0"),
            point("R", "width", "0"),
            point("H1", "width/3", "-cap_height*4/3"),
            point("H2", "width*2/3", "-cap_height*4/3"),
            step(
                "cap",
                StepOp::Curve {
                    from: name("L"),
                    c1: name("H1"),
                    c2: name("H2"),
                    to: name("R"),
                },
            ),
            step(
                "cap_height",
                StepOp::Solve {
                    value: name("len(cap)"),
                    goal: name("armhole + 1.5 cm"),
                    low: name("1"),
                    high: name("40"),
                },
            ),
        ],
    )
}

#[test]
fn a_solve_makes_a_curve_as_long_as_asked() {
    for armhole in [0.40, 0.46, 0.52] {
        let solved = cap(&format!("{armhole} m")).solve().unwrap();
        let curve = solved.curve("cap").unwrap();
        let long = polyline_length(&curves::flatten(curve, curves::FLATNESS_M).unwrap());
        assert!(
            (long - armhole - 0.015).abs() < 2e-5,
            "{long} for {armhole}"
        );
    }
    assert!(cap("20 cm").solve().unwrap_err().contains("not reached"));
}

#[test]
fn the_skirt_and_its_construction_are_the_same_draft() {
    let t = skirt();
    let solved = t.construction.as_ref().unwrap().solve().unwrap();
    for (panel, binding) in t
        .panels
        .iter()
        .zip(&t.construction.as_ref().unwrap().bindings)
    {
        let polygon = panel.polygon.as_ref().unwrap();
        let drafted: Vec<DVec2> = (polygon.edges.iter())
            .map(|e| solved.point(&binding.points[e]).unwrap())
            .collect();
        let drafted: Vec<DVec2> = drafted.iter().map(|p| *p - drafted[0]).collect();
        assert_close(
            &drafted,
            &polygon
                .points
                .iter()
                .map(|p| *p - polygon.points[0])
                .collect::<Vec<_>>(),
        );
    }
}

#[test]
fn changed_variables_give_the_fresh_draft_of_an_unedited_piece() {
    let m = SkirtMeasurements {
        waist_m: 0.84,
        hip_m: 1.08,
        flare_m: 0.4,
        length_m: 0.62,
        ..Default::default()
    };
    let fresh = presets::skirt(&m, 3).unwrap();
    let t = skirt();
    let values = [
        ("waist", "84"),
        ("hip", "108"),
        ("flare", "40"),
        ("length", "62 cm"),
    ];
    let changed = set(&t, &values).unwrap();
    for panel in 0..2 {
        assert_close(&outline(&changed, panel), &outline(&fresh, panel));
        // The waist's middle stays where it was in space, though the frame moved.
        let middle = |t: &GarmentTemplate| {
            let p = &t.panels[panel];
            let q = &p.polygon.as_ref().unwrap().points;
            let m = (q[0] + q[1]) * 0.5;
            p.placement.transform(glam::DVec3::new(m.x, -m.y, 0.))
        };
        assert!(middle(&changed).distance(middle(&t)) < 1e-9);
        let axis = |t: &GarmentTemplate| {
            let p = &t.panels[panel];
            let q = &p.polygon.as_ref().unwrap().points;
            (q[0].x + q[1].x) * 0.5 - t.panel_wraps[&p.id].axis_x_m
        };
        assert!((axis(&changed) - axis(&t)).abs() < 1e-9);
    }
}

#[test]
fn edits_by_hand_stay_when_a_variable_changes() {
    let t = skirt();
    // Pull the hem's left corner of both pieces down by 3 cm, open the hem at a new point,
    // notch the waist and sew on.
    let hem_left = 4;
    let mut edited = edit(
        &t,
        Command::MovePointGroups {
            groups: (t.panels.iter())
                .map(|p| (p.id.clone(), vec![hem_left]))
                .collect(),
            board_delta: DVec2::new(0., 0.03),
        },
    );
    edited = edit(
        &edited,
        Command::SplitBoundary {
            panel: edited.panels[0].id.clone(),
            edge: "hem".into(),
            at_m: 0.2,
        },
    );
    let notch = Notch::new(0.25, 0.005, NotchKind::Slit);
    edited = edit(
        &edited,
        Command::SetNotch {
            panel: edited.panels[0].id.clone(),
            edge: "waist".into(),
            index: None,
            notch,
        },
    );
    let changed = set(
        &edited,
        &[("waist", "90"), ("hip", "112"), ("length", "60")],
    )
    .unwrap();
    let fresh = set(&t, &[("waist", "90"), ("hip", "112"), ("length", "60")]).unwrap();

    let polygon = changed.panels[0].polygon.as_ref().unwrap();
    assert_eq!(polygon.points.len(), 7, "the added point is kept");
    assert_eq!(polygon.notches["waist"].len(), 1);
    assert!((polygon.notches["waist"][0].at - 0.25).abs() < 1e-9);
    assert_eq!(changed.seams.len(), t.seams.len());
    assert!(changed.seams.iter().all(|s| !s.allow_ease));
    // The other piece has no added point: it is the fresh draft with the pulled corner.
    let mut expected = outline(&fresh, 1);
    expected[hem_left].y += 0.03;
    assert_close(&outline(&changed, 1), &expected);

    // Changing the variables back gives the edited piece again.
    let back = set(
        &changed,
        &[("waist", "74"), ("hip", "98"), ("length", "55")],
    )
    .unwrap();
    assert_close(&outline(&back, 1), &outline(&edited, 1));
    let near = |a: DVec2, b: DVec2| a.distance(b) < 1e-9;
    assert!((outline(&back, 0).iter().zip(&outline(&edited, 0))).all(|(a, b)| near(*a, *b)));
}

#[test]
fn a_changed_variable_is_undone_and_redone_in_one_step() {
    let before = skirt();
    let after = set(&before, &[("waist", "90")]).unwrap();
    let mut history = authoring::History::default();
    history.record_named(before.clone(), "Change variables");
    let undone = history.restore(&after, false).unwrap().template;
    let json = |t: &GarmentTemplate| serde_json::to_string(t).unwrap();
    assert_eq!(json(&undone), json(&before));
    assert!(!history.can_undo());
    let redone = history.restore(&undone, true).unwrap().template;
    assert_eq!(json(&redone), json(&after));
}

#[test]
fn a_change_that_leaves_a_seam_unequal_is_refused() {
    let mut t = skirt();
    // Only the front follows the construction from now on.
    t.construction.as_mut().unwrap().bindings.truncate(1);
    let before = serde_json::to_string(&t).unwrap();
    let error = set(&t, &[("length", "60")]).unwrap_err();
    assert!(!error.is_empty());
    assert_eq!(before, serde_json::to_string(&t).unwrap());
    // Widening both girths alike moves the sides out without changing their length.
    set(&t, &[("ease", "6")]).unwrap();
}

#[test]
fn limits_and_unknown_names_are_refused() {
    let t = skirt();
    let error = set(&t, &[("waist", "20")]).unwrap_err();
    assert!(
        error.contains("waist is 20.00 cm, below its minimum of 40.00 cm"),
        "{error}"
    );
    assert!(
        set(&t, &[("wiast", "80")])
            .unwrap_err()
            .contains("no variable wiast")
    );
    let mut twice = t.construction.clone().unwrap();
    twice.steps[0].id = "waist".into();
    let command = Command::SetConstruction {
        construction: Some(Box::new(twice)),
    };
    let error = authoring::apply(&t, command).err().unwrap();
    assert!(error.contains("used twice"), "{error}");
}

#[test]
fn a_construction_survives_saving_and_leaves_with_its_piece() {
    let t = set(&skirt(), &[("waist", "hip*0.8")]).unwrap();
    let text = serde_json::to_string(&t).unwrap();
    let read: GarmentTemplate = serde_json::from_str(&text).unwrap();
    assert_eq!(read.construction, t.construction);
    set(&read, &[("hip", "104")]).unwrap();
    // Documents without one do not mention it.
    let plain = presets::skirt(&Default::default(), 3).unwrap();
    assert!(
        !serde_json::to_string(&plain)
            .unwrap()
            .contains("construction")
    );

    let id = t.panels[1].id.clone();
    let gone = edit(&t, Command::RemovePanel { panel: id });
    assert_eq!(gone.construction.as_ref().unwrap().bindings.len(), 1);
    let none = edit(&t, Command::SetConstruction { construction: None });
    assert!(none.construction.is_none());
    assert_close(&outline(&none, 0), &outline(&t, 0));
}

#[test]
fn binding_a_drawn_piece_does_not_move_it() {
    let plain = presets::skirt(&Default::default(), 3).unwrap();
    // A construction that does not match the piece: only later changes count.
    let mut construction = skirt().construction.unwrap();
    construction = construction
        .with_values(&BTreeMap::from([("waist".into(), "80".into())]))
        .unwrap();
    let bound = edit(
        &plain,
        Command::SetConstruction {
            construction: Some(Box::new(construction)),
        },
    );
    assert_close(&outline(&bound, 0), &outline(&plain, 0));
    assert!(authoring::same_physics(&bound, &plain));
    let wider = set(&bound, &[("waist", "84")]).unwrap();
    let grown = outline(&wider, 0)[1].x - outline(&plain, 0)[1].x;
    assert!((grown - 0.02).abs() < 1e-9, "{grown}");
}

#[test]
fn a_bound_curve_lands_on_its_new_handles() {
    // The waist of the front becomes a curve that follows a depth.
    let mut t = skirt();
    let polygon = t.panels[0].polygon.as_mut().unwrap();
    let (a, b) = (polygon.points[0], polygon.points[1]);
    let dip = DVec2::new(0., 0.02);
    let handles = [a.lerp(b, 1. / 3.) + dip, a.lerp(b, 2. / 3.) + dip];
    polygon.curves.insert("waist".into(), handles);
    let c = t.construction.as_mut().unwrap();
    c.variables.push(variable("dip", "2"));
    c.steps.push(point("d1", "-waist_quarter/3", "dip"));
    c.steps.push(point("d2", "waist_quarter/3", "dip"));
    let [from, c1, c2, to] = ["waist_left", "d1", "d2", "waist_right"].map(String::from);
    c.steps
        .push(step("neckline", StepOp::Curve { from, c1, c2, to }));
    c.bindings[0]
        .curves
        .insert("waist".into(), "neckline".into());

    let deeper = set(&t, &[("dip", "5"), ("waist", "90")]).unwrap();
    let polygon = deeper.panels[0].polygon.as_ref().unwrap();
    let solved = deeper.construction.as_ref().unwrap().solve().unwrap();
    let want = solved.curve("neckline").unwrap();
    let got = polygon.curves["waist"];
    for i in 0..2 {
        assert!((got[i] - polygon.points[0]).distance(want[i + 1] - want[0]) < 1e-9);
    }
}

#[test]
fn sizes_of_variables_become_grade_rules() {
    let mut t = skirt();
    let size = |id: &str| Size {
        id: id.into(),
        name: id.to_uppercase(),
        hidden: false,
    };
    t.grading = Some(Grading {
        groups: vec![SizeGroup {
            id: "women".into(),
            name: "Women".into(),
            sizes: ["s", "m", "l"].map(size).into(),
            base: "m".into(),
            active: None,
        }],
        panel_groups: BTreeMap::new(),
        panels: BTreeMap::new(),
        graphics: BTreeMap::new(),
        measurements: vec![],
    });
    let mut construction = t.construction.clone().unwrap();
    let sized = |waist: &str, hip: &str| {
        BTreeMap::from([
            ("waist".to_string(), waist.to_string()),
            ("hip".to_string(), hip.to_string()),
        ])
    };
    construction.sizes = BTreeMap::from([
        ("s".to_string(), sized("68", "92")),
        ("l".to_string(), sized("82", "106")),
    ]);
    let graded = edit(
        &t,
        Command::SetConstruction {
            construction: Some(Box::new(construction)),
        },
    );
    for (id, waist_m, hip_m) in [("s", 0.68, 0.92), ("l", 0.82, 1.06)] {
        let in_size = grading::apply::template_in_size(&graded, "women", id).unwrap();
        assert!(in_size.construction.is_none());
        let m = SkirtMeasurements {
            waist_m,
            hip_m,
            ..Default::default()
        };
        let fresh = presets::skirt(&m, 3).unwrap();
        assert_close(&outline(&in_size, 0), &outline(&fresh, 0));
    }
    // A design change reaches every size.
    let longer = set(&graded, &[("length", "60"), ("flare", "36")]).unwrap();
    let in_size = grading::apply::template_in_size(&longer, "women", "l").unwrap();
    let m = SkirtMeasurements {
        waist_m: 0.82,
        hip_m: 1.06,
        length_m: 0.60,
        flare_m: 0.36,
        ..Default::default()
    };
    assert_close(
        &outline(&in_size, 1),
        &outline(&presets::skirt(&m, 3).unwrap(), 1),
    );
}

/// Every garment that is drafted with its construction, by name, with the plain draft of the
/// same measurements after `values` were changed.
type Case = (
    &'static str,
    GarmentTemplate,
    GarmentTemplate,
    Vec<(&'static str, &'static str)>,
);

fn drafts() -> Vec<Case> {
    use presets::{DressMeasurements, ShirtMeasurements, TrousersMeasurements, TshirtMeasurements};
    let d = Default::default();
    vec![
        (
            "skirt",
            blocks::skirt(&d, 2).unwrap(),
            presets::skirt(
                &SkirtMeasurements {
                    waist_m: 0.88,
                    hip_m: 1.12,
                    length_m: 0.7,
                    ..Default::default()
                },
                2,
            )
            .unwrap(),
            vec![("waist", "88"), ("hip", "112"), ("length", "70")],
        ),
        (
            "t-shirt",
            blocks::tshirt(&Default::default(), 2).unwrap(),
            presets::tshirt(
                &TshirtMeasurements {
                    bust_m: 1.04,
                    hip_m: 1.08,
                    shoulder_m: 0.47,
                    sleeve_m: 0.4,
                    cuff_m: 0.46,
                    length_m: 0.7,
                    ..Default::default()
                },
                2,
            )
            .unwrap(),
            vec![
                ("bust", "104"),
                ("hip", "108"),
                ("shoulder", "47"),
                ("sleeve", "40"),
                ("cuff", "46"),
                ("length", "700 mm"),
            ],
        ),
        (
            "dress",
            blocks::dress(&Default::default(), 2).unwrap(),
            presets::dress(
                &DressMeasurements {
                    bust_m: 0.96,
                    hip_m: 1.0,
                    shoulder_m: 0.4,
                    length_m: 1.1,
                    flare_m: 0.5,
                    ..Default::default()
                },
                2,
            )
            .unwrap(),
            vec![
                ("bust", "96"),
                ("hip", "100"),
                ("shoulder", "40"),
                ("length", "110"),
                ("flare", "50"),
            ],
        ),
        (
            "shirt",
            blocks::shirt(&Default::default(), 2).unwrap(),
            presets::shirt(
                &ShirtMeasurements {
                    bust_m: 1.0,
                    hip_m: 1.06,
                    shoulder_m: 0.43,
                    upper_arm_m: 0.33,
                    sleeve_m: 0.3,
                    cuff_m: 0.36,
                    ..Default::default()
                },
                2,
            )
            .unwrap(),
            vec![
                ("bust", "100"),
                ("hip", "106"),
                ("shoulder", "43"),
                ("upper_arm", "33"),
                ("sleeve", "30"),
                ("cuff", "36"),
            ],
        ),
        (
            "trousers",
            blocks::trousers(&Default::default(), 2).unwrap(),
            presets::trousers(
                &TrousersMeasurements {
                    waist_m: 0.86,
                    hip_m: 1.1,
                    rise_m: 0.29,
                    length_m: 0.9,
                    hem_m: 0.5,
                    ..Default::default()
                },
                2,
            )
            .unwrap(),
            vec![
                ("waist", "86"),
                ("hip", "110"),
                ("rise", "29"),
                ("length", "90"),
                ("hem", "50"),
            ],
        ),
    ]
}

#[test]
fn every_draft_changes_into_the_fresh_draft() {
    for (name, t, fresh, values) in drafts() {
        let changed = set(&t, &values).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(changed.panels.len(), fresh.panels.len());
        for k in 0..fresh.panels.len() {
            let (a, b) = (outline(&changed, k), outline(&fresh, k));
            for (a, b) in a.iter().zip(&b) {
                assert!(
                    a.distance(*b) < 1e-9,
                    "{name}, {}: {a} is not {b}",
                    t.panels[k].id
                );
            }
        }
    }
}

#[test]
fn a_changed_leg_stays_at_the_middle_of_the_body() {
    let (_, t, _, values) = drafts().pop().unwrap();
    let changed = set(&t, &values).unwrap();
    for k in 0..4 {
        let crotch = |t: &GarmentTemplate| {
            let p = &t.panels[k];
            let q = p.polygon.as_ref().unwrap();
            // The crotch point lies between the crotch edge and the inside leg.
            let (a, b) = (
                q.edges.iter().position(|e| e == "crotch").unwrap(),
                q.edges.iter().position(|e| e == "inseam").unwrap(),
            );
            let q = q.points[if (a + 1) % q.points.len() == b { b } else { a }];
            p.placement.transform(glam::DVec3::new(q.x, -q.y, 0.)).x
        };
        assert!((crotch(&changed) - crotch(&t)).abs() < 1e-9);
    }
}

#[test]
fn every_draft_keeps_edits_through_a_file_and_a_change() {
    for (name, t, _, values) in drafts() {
        // A notch, a point added to the hem and a corner of it pulled down.
        let id = t.panels[0].id.clone();
        let edited = edit(
            &t,
            Command::SplitBoundary {
                panel: id.clone(),
                edge: "hem".into(),
                at_m: 0.05,
            },
        );
        let hem = |t: &GarmentTemplate| {
            let q = t.panels[0].polygon.as_ref().unwrap();
            q.edges.iter().position(|e| e == "hem").unwrap()
        };
        let edited = edit(
            &edited,
            Command::MovePointGroups {
                groups: vec![(id.clone(), vec![hem(&edited) + 1])],
                board_delta: DVec2::new(0., 0.02),
            },
        );
        let edited = edit(
            &edited,
            Command::SetNotch {
                panel: id,
                edge: "hem".into(),
                index: None,
                notch: Notch::new(0.5, 0.004, NotchKind::Slit),
            },
        );
        let file = serde_json::to_string(&edited).unwrap();
        let read: GarmentTemplate = serde_json::from_str(&file).unwrap();
        let changed = set(&read, &values).unwrap_or_else(|e| panic!("{name}: {e}"));
        let polygon = changed.panels[0].polygon.as_ref().unwrap();
        assert_eq!(polygon.notches["hem"].len(), 1, "{name}");
        assert_eq!(
            polygon.points.len(),
            t.panels[0].polygon.as_ref().unwrap().points.len() + 1,
            "{name}"
        );
        // The old values give the edited garment again.
        let construction = t.construction.as_ref().unwrap();
        let old: Vec<(&str, &str)> = (values.iter())
            .map(|(n, _)| {
                let v = construction.variables.iter().find(|v| v.name == *n);
                (*n, v.unwrap().value.as_str())
            })
            .collect();
        let back = set(&changed, &old).unwrap();
        for k in 1..t.panels.len() {
            assert_close(&outline(&back, k), &outline(&edited, k));
        }
        // The added point follows by its share of the hem, measured along the outline as it
        // is, so it comes back to within a tenth of a millimetre rather than exactly.
        for (a, b) in outline(&back, 0).iter().zip(&outline(&edited, 0)) {
            assert!(a.distance(*b) < 1e-4, "{name}: {a} is not {b}");
        }
    }
}

#[test]
fn a_draft_refuses_what_its_measurements_refuse() {
    for (k, values, reason) in [
        (0, [("waist", "120")], "waist"),
        (1, [("sleeve", "9")], "sleeve_reach"),
        (2, [("length", "55")], "length"),
        (3, [("sleeve", "13")], "sleeve"),
        (4, [("hem", "110")], "hem"),
    ] {
        let (name, t, ..) = drafts().swap_remove(k);
        let error = set(&t, &values).err().unwrap_or_else(|| panic!("{name}"));
        assert!(error.contains(reason), "{name}: {error}");
    }
}

#[test]
fn a_preview_is_the_change_and_lists_the_seams_that_no_longer_match() {
    let t = skirt();
    let values = |v: &str| BTreeMap::from([("length".to_string(), v.to_string())]);
    let preview = authoring::preview_variables(&t, &values("70")).unwrap();
    assert!(preview.unequal.is_empty());
    let applied = set(&t, &[("length", "70")]).unwrap();
    for k in 0..2 {
        assert_close(&outline(&preview.template, k), &outline(&applied, k));
        assert_eq!(
            preview.template.panels[k].layout_2d,
            applied.panels[k].layout_2d
        );
    }
    // With only the front bound, both sides below the hip stop matching.
    let mut one = t;
    one.construction.as_mut().unwrap().bindings.truncate(1);
    let preview = authoring::preview_variables(&one, &values("70")).unwrap();
    let ids: Vec<&str> = preview.unequal.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, ["side-right", "side-left"]);
    assert!(preview.unequal.iter().all(|s| s.a_m > s.b_m + 0.1));
    assert!(set(&one, &[("length", "70")]).is_err());
}

#[test]
fn joined_constructions_keep_both_sets_of_names() {
    let mut all = drafts();
    let (skirt, shirt) = (all.remove(0).1, all.remove(2).1);
    let (a, b) = (skirt.construction.unwrap(), shirt.construction.unwrap());
    let joined = a.joined(&b, "t-shirt").unwrap();
    let solved = joined.solve().unwrap();
    let (first, second) = (a.solve().unwrap(), b.solve().unwrap());
    assert_eq!(solved.number("hip"), first.number("hip"));
    for v in &b.variables {
        assert_eq!(
            solved.number(&format!("t_shirt_{}", v.name)),
            second.number(&v.name),
            "{}",
            v.name
        );
    }
    // A third one finds a name that is free.
    let three = joined.joined(&b, "t-shirt").unwrap();
    assert!(three.variables.iter().any(|v| v.name == "t_shirt2_hip"));
    assert_eq!(
        expr::prefixed("dist(A, B) + 2 cm*sin(a)", "x_").unwrap(),
        "dist(x_A, x_B) + 2 cm*sin(x_a)"
    );
}

/// A measurement may be a formula of another one that limits it: every draft has such pairs.
#[test]
fn a_limit_is_no_circle() {
    let skirt = blocks::skirt(&Default::default(), 2).unwrap();
    let change = |value: &str| {
        let values = BTreeMap::from([("hip".to_owned(), value.to_owned())]);
        authoring::apply(&skirt, Command::SetVariables { values })
    };
    let wider = change("waist*1.6").unwrap().template;
    let solved = wider.construction.unwrap().solve().unwrap();
    let ratio = solved.number("hip").unwrap() / solved.number("waist").unwrap();
    assert!((ratio - 1.6).abs() < 1e-12);
    let Err(e) = change("waist*0.9") else {
        panic!("a hip narrower than the waist was accepted");
    };
    assert!(e.contains("minimum") || e.contains("maximum"), "{e}");
}
