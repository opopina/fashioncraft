//! `set_sleeve`: a sleeve the agent unsewed and moved away by hand is set back into its armhole
//! by the engine, and the armholes close when it drapes on the stock mannequin.
use fashioncraft::{
    agent_build,
    authoring::{self, Command},
    avatar::SurfaceMesh,
    fitting::AvatarPose,
    garment::presets::{ShirtMeasurements, shirt_around},
    vbd::{VbdSettings, VbdSolver},
};
use glam::DVec3;
use serde_json::json;
use std::path::PathBuf;

fn mannequin() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/makehuman/mannequin.obj")
}

fn arms() -> [[DVec3; 2]; 2] {
    let joints = AvatarPose::from_sidecar(&mannequin()).unwrap().joints;
    let joint = |id: &str| DVec3::from_array(joints[id]);
    let mut arms = [
        [joint("joint-l-shoulder"), joint("joint-l-elbow")],
        [joint("joint-r-shoulder"), joint("joint-r-elbow")],
    ];
    if arms[0][0].x < arms[1][0].x {
        arms.swap(0, 1);
    }
    arms
}

#[test]
fn sleeves_moved_by_hand_are_set_back_and_their_armholes_close() {
    let body = SurfaceMesh::load_obj(&mannequin()).unwrap();
    let arms = arms();
    let shirt = shirt_around(
        &ShirtMeasurements {
            arms,
            ..Default::default()
        },
        1,
        Some(&body.vertices),
    )
    .unwrap();
    // As an agent left them: unsewn, unwrapped and moved off to the side.
    let sleeve_seams: Vec<String> = shirt
        .seams
        .iter()
        .filter(|s| s.references().any(|r| r.panel.starts_with("sleeve-")))
        .map(|s| s.id.clone())
        .collect();
    let mut t = authoring::apply(
        &shirt,
        Command::RemoveSeams {
            seams: sleeve_seams,
        },
    )
    .unwrap()
    .template;
    for (id, dx) in [("sleeve-right", 0.6), ("sleeve-left", -0.6)] {
        let mut placement = t
            .panels
            .iter()
            .find(|p| p.id == id)
            .unwrap()
            .placement
            .clone();
        placement.translation += DVec3::new(dx, -0.3, 0.2);
        t = authoring::apply(
            &t,
            Command::Arrange {
                panel: id.into(),
                placement,
                wrap: None,
            },
        )
        .unwrap()
        .template;
    }
    // The engine sets each back: the shirt's "right" pieces are on +x, the avatar's left.
    for (id, side, armhole) in [
        ("sleeve-right", "left", "armhole-right"),
        ("sleeve-left", "right", "armhole-left"),
    ] {
        let build = agent_build::set_sleeve(
            &t,
            &json!({
                "sleeve": id, "side": side,
                "cap": ["cap-right", "cap-left"],
                "underarm": ["underarm-right", "underarm-left"],
                // Back first: the order does not matter.
                "armhole": [{"piece": "back", "segment": armhole}, {"piece": "front", "segment": armhole}],
            }),
            arms,
            Some(&body.vertices),
        )
        .unwrap_or_else(|e| panic!("{id}: {e}"));
        t = agent_build::applied(&t, &build).unwrap();
    }
    assert_eq!(t.seams.len(), shirt.seams.len());
    for id in ["sleeve-right", "sleeve-left"] {
        let set = &t.panels.iter().find(|p| p.id == id).unwrap().placement;
        let drafted = &shirt.panels.iter().find(|p| p.id == id).unwrap().placement;
        assert!(
            set.translation.distance(drafted.translation) < 0.02,
            "{id} starts where the shirt draft puts it"
        );
    }

    let garment = std::sync::Arc::new(t.compile().unwrap());
    let mut state = garment.initial_state.clone();
    let mut solver = VbdSolver::new(garment.clone(), Some(&body), &state).unwrap();
    let settings = VbdSettings::default();
    for _ in 0..300 {
        solver.step(&mut state, &settings, None).unwrap();
    }
    for seam in garment.seams.iter().filter(|s| {
        t.seams
            .iter()
            .find(|spec| spec.id == s.id)
            .is_some_and(|spec| spec.references().any(|r| r.panel.starts_with("sleeve-")))
    }) {
        let gap = seam.max_gap(&state.x);
        assert!(
            gap < 0.008,
            "seam {} still {:.1} mm open",
            seam.id,
            gap * 1000.
        );
    }
}

#[test]
fn a_puffed_sleeve_is_gathered_into_the_armhole() {
    let body = SurfaceMesh::load_obj(&mannequin()).unwrap();
    let arms = arms();
    let shirt = shirt_around(
        &ShirtMeasurements {
            arms,
            ..Default::default()
        },
        1,
        Some(&body.vertices),
    )
    .unwrap();
    // A wider sleeve: its cap is much longer than the armhole.
    let wide = agent_build::applied(
        &shirt,
        &agent_build::Build {
            commands: vec![Command::ScalePanel {
                panel: "sleeve-right".into(),
                scale: glam::DVec2::new(1.5, 1.),
            }],
            names: vec![],
            done: String::new(),
            history_name: "",
            lay: None,
        },
    )
    .unwrap();
    let build = agent_build::set_sleeve(
        &wide,
        &json!({
            "sleeve": "sleeve-right", "side": "left",
            "cap": ["cap-right", "cap-left"], "underarm": ["underarm-right", "underarm-left"],
            "armhole": [{"piece": "front", "segment": "armhole-right"}, {"piece": "back", "segment": "armhole-right"}],
        }),
        arms,
        Some(&body.vertices),
    )
    .unwrap();
    assert!(build.done.contains("replacing seams"));
    let t = agent_build::applied(&wide, &build).unwrap();
    let cap_seams: Vec<_> = t
        .seams
        .iter()
        .filter(|s| {
            s.references().any(|r| {
                r.panel == "sleeve-right" && r.edge.as_deref().is_some_and(|e| e.starts_with("cap"))
            })
        })
        .collect();
    assert_eq!(cap_seams.len(), 2);
    assert!(
        cap_seams.iter().all(|s| s.allow_ease),
        "gathered: ease allowed"
    );
    t.compile().unwrap();
}

#[test]
fn both_sleeves_sit_on_their_arms_symmetrically() {
    let body = SurfaceMesh::load_obj(&mannequin()).unwrap();
    let arms = arms();
    let mut t = shirt_around(
        &ShirtMeasurements {
            arms,
            ..Default::default()
        },
        1,
        Some(&body.vertices),
    )
    .unwrap();
    for (id, side, armhole) in [
        ("sleeve-right", "left", "armhole-right"),
        ("sleeve-left", "right", "armhole-left"),
    ] {
        let build = agent_build::set_sleeve(
            &t,
            &json!({"sleeve": id, "side": side, "cap": ["cap-right", "cap-left"],
                    "underarm": ["underarm-right", "underarm-left"],
                    "armhole": [{"piece": "front", "segment": armhole}, {"piece": "back", "segment": armhole}]}),
            arms,
            Some(&body.vertices),
        )
        .unwrap();
        t = agent_build::applied(&t, &build).unwrap();
    }
    let g = t.compile().unwrap();
    let centre = |id: &str| {
        let r = g.panels.iter().find(|p| p.id == id).unwrap();
        r.vertices
            .clone()
            .map(|v| g.initial_state.x[v])
            .sum::<DVec3>()
            / r.vertices.len() as f64
    };
    let (a, b) = (centre("sleeve-right"), centre("sleeve-left"));
    // Mirror images across the body's middle: x opposite, the same height and depth.
    assert!((a.x + b.x).abs() < 0.02, "x {:.3} and {:.3}", a.x, b.x);
    assert!(
        (a.y - b.y).abs() < 0.02 && (a.z - b.z).abs() < 0.02,
        "{a:?} {b:?}"
    );
    // Each on its own arm: beside the shoulder, not in front of or behind the body.
    for (c, arm) in [(a, arms[0]), (b, arms[1])] {
        assert!(
            c.distance(arm[0].lerp(arm[1], 0.5)) < 0.15,
            "{c:?} far from its arm"
        );
    }
}

/// A wrapped piece scaled (as a fitted sleeve is scaled back after `set_sleeve` placed it
/// widened) keeps its wrap round the same line: its arrangement, which is where a reopened
/// project without a drape starts it, stays on the cylinder it was on. The wrap axis is a
/// material coordinate, so it has to follow both the scale and `normalize`'s new origin.
#[test]
fn a_scaled_wrapped_sleeve_stays_round_the_same_axis() {
    use fashioncraft::garment::template::PanelWrap;
    use glam::DVec2;
    let body = SurfaceMesh::load_obj(&mannequin()).unwrap();
    let shirt = shirt_around(
        &ShirtMeasurements {
            arms: arms(),
            ..Default::default()
        },
        1,
        Some(&body.vertices),
    )
    .unwrap();
    let id = "sleeve-left";
    let panel = shirt.panels.iter().find(|p| p.id == id).unwrap();
    let width = panel.pattern.width;
    // Off the piece's centre, so scaling about the centre moves it; no taper, so every point
    // of the piece lies on one cylinder of this radius.
    let wrap = PanelWrap {
        axis_x_m: width * 0.6,
        radius_m: 0.11,
        max_angle_degrees: 180.,
        half_width_m: None,
        taper_per_m: None,
    };
    let wrapped = authoring::apply(
        &shirt,
        Command::Arrange {
            panel: id.into(),
            placement: panel.placement.clone(),
            wrap: Some(wrap),
        },
    )
    .unwrap()
    .template;
    // The cylinder's axis in the world: the wrap axis, a radius in from the piece.
    let axis_line = |t: &fashioncraft::garment::template::GarmentTemplate| {
        let p = t.panels.iter().find(|p| p.id == id).unwrap();
        let w = t.panel_wraps[id];
        let s = w.radius_m.signum();
        [
            p.placement
                .transform(DVec3::new(w.axis_x_m, 0., -s * w.radius_m.abs())),
            p.placement
                .transform(DVec3::new(w.axis_x_m, -1., -s * w.radius_m.abs())),
        ]
    };
    let [a, b] = axis_line(&wrapped);
    let u = (b - a).normalize();
    // Fault census: every scale's faults, then one assertion.
    let mut faults: Vec<String> = Vec::new();
    for scale in [
        DVec2::new(0.8, 1.0),
        DVec2::new(1.25, 1.0),
        DVec2::new(0.9, 0.95),
    ] {
        let edit = authoring::apply(
            &wrapped,
            Command::ScalePanel {
                panel: id.into(),
                scale,
            },
        )
        .unwrap();
        let [a2, b2] = axis_line(&edit.template);
        let off_line = |q: DVec3| ((q - a) - u * (q - a).dot(u)).length();
        if off_line(a2) >= 1e-9 || off_line(b2) >= 1e-9 {
            faults.push(format!(
                "scale {scale}: the wrap axis left its line ({:.4} m, {:.4} m off)",
                off_line(a2),
                off_line(b2)
            ));
        }
        let range = edit.garment.panels.iter().find(|p| p.id == id).unwrap();
        let worst = range
            .vertices
            .clone()
            .map(|v| (off_line(edit.garment.initial_state.x[v]) - 0.11).abs())
            .fold(0.0, f64::max);
        if worst >= 1e-6 {
            faults.push(format!(
                "scale {scale}: the scaled sleeve starts {worst:.4} m off its cylinder"
            ));
        }
    }
    assert!(
        faults.is_empty(),
        "{} faults:\n{}",
        faults.len(),
        faults.join("\n")
    );
}

/// A linked mirror pair of wrapped sleeves, one on each side of the body: scaling (or reshaping)
/// either one leaves both on their own cylinders, and still mirror images of each other. The
/// partner's outline is rewritten from the edited piece, so its material origin moves too.
#[test]
fn a_linked_mirror_pair_scaled_on_one_side_keeps_both_wraps_on_their_axes() {
    use fashioncraft::garment::{
        shapes::MirrorAxis,
        template::{GarmentTemplate, PanelWrap, Placement},
    };
    use glam::DVec2;
    let body = SurfaceMesh::load_obj(&mannequin()).unwrap();
    let shirt = shirt_around(
        &ShirtMeasurements {
            arms: arms(),
            ..Default::default()
        },
        1,
        Some(&body.vertices),
    )
    .unwrap();
    let id = "sleeve-left";
    let panel = shirt.panels.iter().find(|p| p.id == id).unwrap();
    let (width, height) = (panel.pattern.width, panel.pattern.height);
    let wrap = PanelWrap {
        axis_x_m: width * 0.6,
        radius_m: 0.11,
        max_angle_degrees: 180.,
        half_width_m: None,
        taper_per_m: None,
    };
    let at = |t: &GarmentTemplate, id: &str, p: DVec2| {
        let panel = t.panels.iter().find(|p| p.id == id).unwrap();
        panel
            .placement
            .transform(t.panel_wraps[id].bend(DVec3::new(p.x, -p.y, 0.)))
    };
    let axis_line = |t: &GarmentTemplate, id: &str| {
        let p = &t.panels.iter().find(|p| p.id == id).unwrap().placement;
        let w = t.panel_wraps[id];
        [0., -1.].map(|y| p.transform(DVec3::new(w.axis_x_m, y, -w.radius_m)))
    };
    let mut faults: Vec<String> = Vec::new();
    for axis in [MirrorAxis::X, MirrorAxis::Y] {
        // The world reflection that takes the piece to its partner, and the partner's placement
        // and wrap under it.
        let (flip, turn, far, partner_axis) = match axis {
            MirrorAxis::X => (
                DVec3::new(-1., 1., 1.),
                DVec3::new(1., -1., -1.),
                DVec3::new(width, 0., 0.),
                width - wrap.axis_x_m,
            ),
            MirrorAxis::Y => (
                DVec3::new(1., -1., 1.),
                DVec3::new(-1., 1., -1.),
                DVec3::new(0., -height, 0.),
                wrap.axis_x_m,
            ),
        };
        let arrange = |t: &GarmentTemplate, id: &str, placement: Placement, wrap: PanelWrap| {
            authoring::apply(
                t,
                Command::Arrange {
                    panel: id.into(),
                    placement,
                    wrap: Some(wrap),
                },
            )
            .unwrap()
            .template
        };
        let t = arrange(&shirt, id, panel.placement.clone(), wrap);
        let linked = authoring::apply(
            &t,
            Command::LinkedMirror {
                panel: id.into(),
                axis,
            },
        )
        .unwrap();
        let partner = linked.selected.clone().unwrap();
        let pair = arrange(
            &linked.template,
            &partner,
            Placement {
                translation: panel.placement.transform(far) * flip,
                rotation_degrees: panel.placement.rotation_degrees * turn,
            },
            PanelWrap {
                axis_x_m: partner_axis,
                ..wrap
            },
        );
        // Farthest the two pieces are from being each other's reflection.
        let asymmetry = |t: &GarmentTemplate| {
            let p = t.panels.iter().find(|p| p.id == id).unwrap();
            let size = DVec2::new(p.pattern.width, p.pattern.height);
            p.polygon
                .as_ref()
                .unwrap()
                .points
                .iter()
                .map(|&q| {
                    let r = match axis {
                        MirrorAxis::X => DVec2::new(size.x - q.x, q.y),
                        MirrorAxis::Y => DVec2::new(q.x, size.y - q.y),
                    };
                    (at(t, id, q) * flip).distance(at(t, &partner, r))
                })
                .fold(0., f64::max)
        };
        assert!(
            asymmetry(&pair) < 1e-9,
            "the fixture's pair is not mirrored"
        );
        for edited in [id, partner.as_str()] {
            let scale = |x, y| Command::ScalePanel {
                panel: edited.into(),
                scale: DVec2::new(x, y),
            };
            for (what, command) in [
                ("scaled 0.8 x 1", scale(0.8, 1.)),
                ("scaled 1.25 x 1", scale(1.25, 1.)),
                ("scaled 0.9 x 0.95", scale(0.9, 0.95)),
            ] {
                let what = format!("{axis:?} pair, {edited} {what}");
                let edit = authoring::apply(&pair, command).unwrap();
                for piece in [id, partner.as_str()] {
                    let [a, b] = axis_line(&pair, piece);
                    let u = (b - a).normalize();
                    let off = |q: DVec3| ((q - a) - u * (q - a).dot(u)).length();
                    let axis_off = axis_line(&edit.template, piece)
                        .map(off)
                        .into_iter()
                        .fold(0., f64::max);
                    let range = edit.garment.panels.iter().find(|p| p.id == piece).unwrap();
                    let cloth_off = range
                        .vertices
                        .clone()
                        .map(|v| (off(edit.garment.initial_state.x[v]) - 0.11).abs())
                        .fold(0., f64::max);
                    if axis_off >= 1e-9 || cloth_off >= 1e-6 {
                        faults.push(format!(
                            "{what}: {piece} axis {axis_off:.4} m, cloth {cloth_off:.4} m off"
                        ));
                    }
                }
                let apart = asymmetry(&edit.template);
                if apart >= 1e-9 {
                    faults.push(format!(
                        "{what}: the pieces are {apart:.4} m from mirroring each other"
                    ));
                }
            }
        }
    }
    assert!(
        faults.is_empty(),
        "{} faults:\n{}",
        faults.len(),
        faults.join("\n")
    );
}
