//! A check of grading from the bodies through the interface, on the T-shirt FashionCraft
//! opens with: the chart reads the draft's size from the pieces on the board, the chart's
//! sizes are made with their bodies, the rule engine writes every point's rule, a size is
//! shown and draped, every size is laid over the base, and the pattern is refitted to a
//! fuller body in one step.
//!
//!     FASHIONCRAFT_DEMO=auto-grading [FASHIONCRAFT_DEMO_RECORD=1] fashioncraft
use super::demo::{Step, act, caption, click, until};
use super::grading_ui::Change;
use super::*;
use fashioncraft::garment::grading::Target as Row;
use glam::DVec2;

/// Seconds each result stays on screen for a look.
const LOOK: f64 = 4.;

fn size_id(a: &Atelier, name: &str) -> Option<String> {
    let g = a.project.template.grading.as_ref()?;
    g.groups
        .first()?
        .sizes
        .iter()
        .find(|s| s.name == name)
        .map(|s| s.id.clone())
}

/// The growth of a contour point of the front in size `name`.
fn growth(a: &Atelier, edge: &str, name: &str) -> Option<DVec2> {
    let g = a.project.template.grading.as_ref()?;
    let group = g.groups.first()?;
    let rule = g.rule(&Row::Point {
        panel: "front".into(),
        edge: edge.into(),
    })?;
    Some(rule.delta(group, &size_id(a, name)?))
}

fn shown(a: &Atelier) -> Option<String> {
    let g = a.project.template.grading.as_ref()?;
    let group = g.groups.first()?;
    Some(group.name_of(group.active()).to_string())
}

/// Chest width of the front as drawn: the underarm corners' distance, metres.
fn chest(a: &Atelier) -> f64 {
    let Some(p) = a
        .project
        .template
        .panels
        .iter()
        .find(|p| p.id == "front")
        .and_then(|p| p.polygon.as_ref())
    else {
        return 0.;
    };
    let at = |name: &str| {
        p.edges
            .iter()
            .position(|e| e == name)
            .map_or(0., |i| p.points[i].x)
    };
    at("side-right") - at("side-left")
}

pub(super) fn auto_grading() -> Vec<Step> {
    let chest_before = std::rc::Rc::new(std::cell::Cell::new(0.));
    let remember = chest_before.clone();
    let wider = chest_before.clone();
    let mut s = vec![
        Step::CloseWhenRecorded,
        act("start from the default workspace", |a, ctx| {
            a.prefs.workspace = Default::default();
            a.prefs.garment_display = Default::default();
            a.clean_view = false;
            a.prefs.language = i18n::Language::English;
            a.dispatch_command(commands::CommandId::SplitView, ctx)
        }),
        Step::Wait(1.0),
        Step::Record(true),
        act("select the front piece", move |a, _| {
            a.authoring.selected = Some("front".into());
            remember.set(chest(a));
            Ok(())
        }),
        caption("Grading from the bodies: 2D Pattern › Grading › Sizes and grade rules"),
    ];
    s.extend([
        act(
            "open the grading window (the menu is the computer's own on a Mac)",
            |a, ctx| a.dispatch_command(commands::CommandId::GradingTable, ctx),
        ),
        until(
            "the grading window is open",
            |a| a.authoring.grading.open,
            5.,
        ),
        Step::Wait(1.0),
        caption(
            "Which size is this draft? The chart reads it from the pieces beside the silhouette",
        ),
        Step::Wait(LOOK),
        caption("Create the chart's sizes, each with its body, the closest as the base"),
        click("grading.chart.create"),
        until(
            "the garment has the chart's sizes with their bodies",
            |a| {
                a.project.template.grading.as_ref().is_some_and(|g| {
                    let group = &g.groups[0];
                    group.sizes.len() >= 5 && group.bodies.len() == group.sizes.len()
                })
            },
            5.,
        ),
        Step::Wait(1.0),
        click("grading.bodies"),
        Step::Wait(1.0),
        caption(
            "Every size has its body; the ease table measures the pattern along the body's lines",
        ),
        Step::Wait(LOOK),
        caption("Grade automatically: a rule for every point from the bodies"),
        act("scroll the window to the button", |a, _| {
            a.authoring.grading.scroll_to = Some("auto");
            Ok(())
        }),
        Step::Wait(1.0),
        click("grading.auto"),
        until(
            "the side seam grows in the largest size",
            |a| {
                let g = a.project.template.grading.as_ref();
                let last = g
                    .and_then(|g| g.groups[0].sizes.last())
                    .map(|s| s.name.clone());
                last.is_some_and(|name| growth(a, "side-right", &name).is_some_and(|d| d.x > 0.005))
            },
            5.,
        ),
        Step::Wait(LOOK),
        caption("Show the largest size from the 2D bar"),
        act("pick the largest size", |a, _| {
            let g = a.project.template.grading.as_ref().ok_or("no grading")?;
            let group = &g.groups[0];
            let last = group.sizes.last().ok_or("no sizes")?;
            a.apply_grading_change(Change::Show(group.id.clone(), last.id.clone()));
            Ok(())
        }),
        until(
            "the largest size is shown",
            |a| {
                a.project.template.grading.as_ref().is_some_and(|g| {
                    let group = &g.groups[0];
                    group.sizes.last().is_some_and(|s| s.id == group.active())
                })
            },
            10.,
        ),
        Step::Wait(1.0),
        caption("Drape it"),
        click("toolbar.simulate"),
        until(
            "it has draped for 1.5 s",
            |a| a.scene.state.time > 1.5,
            180.,
        ),
        click("toolbar.simulate"),
        until("the simulation is paused", |a| !a.playing, 5.),
        Step::Wait(LOOK),
        caption("Every size over the base"),
        click("grading.all_sizes"),
        until(
            "the board shows every size",
            |a| a.authoring.grading.review,
            5.,
        ),
        Step::Wait(LOOK),
        click("grading.all_sizes"),
        until(
            "the board shows one size again",
            |a| !a.authoring.grading.review,
            5.,
        ),
        act("back to the base size", |a, _| {
            let g = a.project.template.grading.as_ref().ok_or("no grading")?;
            let group = &g.groups[0];
            a.apply_grading_change(Change::Show(group.id.clone(), group.base.clone()));
            Ok(())
        }),
        until(
            "the base is shown again",
            |a| {
                a.project.template.grading.as_ref().is_some_and(|g| {
                    let group = &g.groups[0];
                    group.is_base(group.active())
                }) && shown(a).is_some()
            },
            5.,
        ),
        caption("Fit to a body: the same pattern redrawn for a body 4 cm fuller, in one step"),
        act("type a target body 4 cm fuller at every girth", |a, _| {
            let g = a.project.template.grading.as_ref().ok_or("no grading")?;
            let group = &g.groups[0];
            let base = group
                .bodies
                .get(&group.base)
                .copied()
                .ok_or("no base body")?;
            let mut target = base;
            target.bust_m += 0.04;
            target.waist_m += 0.04;
            target.hip_m += 0.04;
            a.authoring.grading.fit_body = Some(target);
            Ok(())
        }),
        act("scroll the window to the button", |a, _| {
            a.authoring.grading.scroll_to = Some("fit");
            Ok(())
        }),
        Step::Wait(1.0),
        click("grading.fit"),
        until(
            "the front's chest is 2 cm wider and the sizes are still there",
            move |a| {
                chest(a) > wider.get() + 0.019
                    && a.project
                        .template
                        .grading
                        .as_ref()
                        .is_some_and(|g| g.groups[0].sizes.len() >= 5)
            },
            10.,
        ),
        Step::Wait(LOOK),
        caption("Undo takes the refit back"),
        act("undo", |a, ctx| {
            a.dispatch_command(commands::CommandId::Undo, ctx)
        }),
        until(
            "the chest is as drawn again",
            move |a| (chest(a) - chest_before.get()).abs() < 1e-6,
            10.,
        ),
        Step::Wait(1.0),
        caption(""),
        Step::Wait(1.0),
        Step::Record(false),
    ]);
    s
}
