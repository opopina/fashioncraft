//! A changed construction carried onto the panels.
//!
//! Bound points move by the difference between the new and the old construction, not to the
//! new construction's coordinates: an outline edited by hand keeps its edits, and an outline
//! never edited lands exactly on the new draft. The movement itself is the grading's
//! ([`grading::apply::template_in_sizes`]), so holes, internal lines, notches, graphics,
//! trims, pins and steam follow the outline as they do in another size.
use super::{Construction, PanelBinding, eval::Solved};
use crate::garment::{
    GarmentTemplate,
    grading::{self, Grading, PanelRules, Rule, Size, SizeGroup},
    polygon::PolygonPattern,
};
use glam::{DVec2, DVec3};
use std::collections::{BTreeMap, BTreeSet};

/// Movements below this are rounding, metres.
const STILL_M: f64 = 1e-12;

impl PanelBinding {
    /// A construction vector as the panel has it.
    fn vector(&self, v: DVec2) -> DVec2 {
        DVec2::new(if self.flip_x { -v.x } else { v.x }, v.y)
    }
    /// How far each bound point moves from `old` to `new`, by boundary name. A binding that
    /// was not there before, or named another step, does not move anything.
    fn movements(
        &self,
        before: Option<&PanelBinding>,
        old: &Solved,
        new: &Solved,
    ) -> Result<BTreeMap<String, DVec2>, String> {
        let same = before.filter(|b| b.flip_x == self.flip_x);
        self.points
            .iter()
            .map(|(edge, step)| {
                let to = new.point(step)?;
                let from = match same.and_then(|b| b.points.get(edge)) {
                    Some(was) if was == step => old.point(step)?,
                    _ => to,
                };
                Ok((edge.clone(), self.vector(to - from)))
            })
            .collect()
    }
    /// How far the handles of each bound curve move from `old` to `new`.
    fn handles(
        &self,
        before: Option<&PanelBinding>,
        old: &Solved,
        new: &Solved,
    ) -> Result<BTreeMap<String, [DVec2; 2]>, String> {
        let same = before.filter(|b| b.flip_x == self.flip_x);
        self.curves
            .iter()
            .map(|(edge, step)| {
                let to = new.curve(step)?;
                let from = match same.and_then(|b| b.curves.get(edge)) {
                    Some(was) if was == step => old.curve(step)?,
                    _ => to,
                };
                Ok((
                    edge.clone(),
                    [1, 2].map(|i: usize| self.vector(to[i] - from[i])),
                ))
            })
            .collect()
    }
}

/// Checks that bindings name panels, boundaries and steps that exist, each panel once.
pub fn check_bindings(
    template: &GarmentTemplate,
    construction: &Construction,
) -> Result<(), String> {
    let solved = construction.solve()?;
    let mut seen = BTreeSet::new();
    for binding in &construction.bindings {
        let panel = template
            .panels
            .iter()
            .find(|p| p.id == binding.panel)
            .ok_or_else(|| format!("There is no piece {}", binding.panel))?;
        if !seen.insert(&binding.panel) {
            return Err(format!("{} is bound twice", panel.name));
        }
        let polygon = panel
            .polygon
            .as_ref()
            .ok_or_else(|| format!("{} has no editable contour", panel.name))?;
        for (edge, step) in &binding.points {
            if !polygon.edges.contains(edge) {
                return Err(format!("{} has no boundary {edge}", panel.name));
            }
            solved.point(step)?;
        }
        for (edge, step) in &binding.curves {
            if !polygon.curves.contains_key(edge) {
                return Err(format!("{edge} of {} is not a curve", panel.name));
            }
            solved.curve(step)?;
        }
    }
    Ok(())
}

/// Drop what points at panels and boundaries an edit removed. A boundary that lost its
/// curve keeps its points bound.
pub fn prune(template: &mut GarmentTemplate) {
    let Some(construction) = template.construction.as_mut() else {
        return;
    };
    let panels = &template.panels;
    construction.bindings.retain_mut(|b| {
        let Some(polygon) = panels
            .iter()
            .find(|p| p.id == b.panel)
            .and_then(|p| p.polygon.as_ref())
        else {
            return false;
        };
        b.points.retain(|edge, _| polygon.edges.contains(edge));
        b.curves.retain(|edge, _| polygon.curves.contains_key(edge));
        !b.points.is_empty()
    });
}

fn rule(size: &str, delta: DVec2) -> Rule {
    Rule {
        deltas: BTreeMap::from([(size.to_owned(), delta)]),
        step: None,
    }
}

/// Replace the garment's construction by `new` and move what it binds. Seams keep whether
/// they may ease, so a change that would leave two sewn sides unequal is refused when the
/// garment is compiled.
pub fn rebuild(template: &mut GarmentTemplate, new: Construction) -> Result<(), String> {
    new.validate()?;
    check_bindings(template, &new)?;
    let next = new.solve()?;
    if let Some(old) = template.construction.take() {
        let previous = old.solve()?;
        let before = |panel: &str| old.bindings.iter().find(|b| b.panel == panel);
        let mut moves = BTreeMap::new();
        for binding in &new.bindings {
            let was = before(&binding.panel);
            let points = binding.movements(was, &previous, &next)?;
            let handles = binding.handles(was, &previous, &next)?;
            if (points.values())
                .chain(handles.values().flatten())
                .any(|d| d.length() > STILL_M)
            {
                moves.insert(binding.panel.clone(), (points, handles));
            }
        }
        if !moves.is_empty() {
            move_panels(template, &moves)?;
        }
    }
    write_grade_rules(template, &new, &next)?;
    template.construction = Some(new);
    Ok(())
}

/// A seam whose sides would no longer have the same length, metres.
#[derive(Clone, Debug, PartialEq)]
pub struct UnequalSeam {
    pub id: String,
    pub a_m: f64,
    pub b_m: f64,
}

/// The seams of `template` that may not ease and whose sides differ, as the compiler refuses
/// them.
pub fn unequal_seams(template: &GarmentTemplate) -> Vec<UnequalSeam> {
    let lengths = grading::apply::seam_lengths(template);
    (template.seams.iter())
        .filter(|s| !s.allow_ease)
        .filter_map(|s| {
            let (a_m, b_m) = *lengths.get(&s.id)?;
            ((a_m - b_m).abs() > 1e-8 * a_m.max(b_m)).then(|| UnequalSeam {
                id: s.id.clone(),
                a_m,
                b_m,
            })
        })
        .collect()
}

type Moves = BTreeMap<String, (BTreeMap<String, DVec2>, BTreeMap<String, [DVec2; 2]>)>;

fn move_panels(template: &mut GarmentTemplate, moves: &Moves) -> Result<(), String> {
    for id in moves.keys() {
        if template.frozen_panels.iter().any(|f| &f.panel == id) {
            return Err(format!(
                "Unfreeze {} before changing its construction",
                name_of(template, id)
            ));
        }
    }
    // A grading of two sizes, before and after, with the bound points as grade points.
    // Pieces that stay are in a group of their own that shows its base.
    let group = |id: &str| SizeGroup {
        id: id.into(),
        name: id.into(),
        sizes: ["old", "new"]
            .map(|s| Size {
                id: s.into(),
                name: "the new construction".into(),
                hidden: false,
            })
            .into(),
        base: "old".into(),
        active: None,
    };
    let mut panels = BTreeMap::new();
    for (id, (points, _)) in moves {
        let polygon = polygon_of(template, id)?;
        panels.insert(
            id.clone(),
            PanelRules {
                points: (points.iter())
                    .map(|(edge, d)| (edge.clone(), rule("new", *d)))
                    .collect(),
                proportional: (polygon.edges.iter())
                    .filter(|e| !points.contains_key(*e))
                    .cloned()
                    .collect(),
                ..Default::default()
            },
        );
    }
    let mut source = template.clone();
    source.grading = Some(Grading {
        groups: vec![group("still"), group("moved")],
        panel_groups: moves
            .keys()
            .map(|id| (id.clone(), "moved".into()))
            .collect(),
        panels,
        graphics: BTreeMap::new(),
        measurements: vec![],
    });
    let mut moved = grading::apply::template_in_sizes(
        &source,
        &BTreeMap::from([("moved".to_string(), "new".to_string())]),
    )?;
    moved.grading = template.grading.take();
    // An edit is not a size on show: seams keep whether they ease, and required lengths stay.
    for (seam, was) in moved.seams.iter_mut().zip(&source.seams) {
        seam.allow_ease = was.allow_ease;
    }
    for (id, (points, handles)) in moves {
        let old = polygon_of(&source, id)?.clone();
        let index = (moved.panels.iter())
            .position(|p| &p.id == id)
            .ok_or("Panel not found")?;
        let panel = &mut moved.panels[index];
        let name = panel.name.clone();
        let polygon = panel.polygon.as_mut().ok_or("Panel not found")?;
        polygon.target_lengths.clone_from(&old.target_lengths);
        // Growing past the left or top edge shifts the material frame.
        let (edge, delta) = points.iter().next().ok_or("A binding needs a point")?;
        let at = (old.edges.iter())
            .position(|e| e == edge)
            .ok_or("Boundary not found")?;
        let shift = polygon.points[at] - old.points[at] - *delta;
        for (edge, by) in handles {
            if let (Some(to), Some(from)) = (polygon.curves.get_mut(edge), old.curves.get(edge)) {
                *to = [from[0] + by[0] + shift, from[1] + by[1] + shift];
            }
        }
        if !handles.is_empty() {
            grading::apply::check(polygon).map_err(|e| format!("{name}: {e}"))?;
        }
        let turn = DVec2::from_angle(panel.layout_rotation_degrees.to_radians());
        if let Some(layout) = panel.layout_2d.as_mut() {
            *layout -= turn.rotate(shift);
        }
        if let Some(wrap) = moved.panel_wraps.get_mut(id) {
            wrap.axis_x_m += shift.x;
        }
        debug_assert!(
            moved.panels[index]
                .placement
                .transform(DVec3::ZERO)
                .is_finite()
        );
    }
    *template = moved;
    Ok(())
}

/// Grade rules of the bound points in every size the construction has values for. Rules of
/// other points, notches and graphics stay as they are.
fn write_grade_rules(
    template: &mut GarmentTemplate,
    construction: &Construction,
    base: &Solved,
) -> Result<(), String> {
    if construction.sizes.is_empty() {
        return Ok(());
    }
    let mut grading = (template.grading.take())
        .ok_or("Add the sizes to the garment before giving variables values in them")?;
    for id in construction.sizes.keys() {
        let known = grading.groups.iter().any(|g| g.rank(id).is_some());
        if !known {
            return Err(format!("There is no size {id}"));
        }
    }
    for binding in &construction.bindings {
        let polygon = polygon_of(template, &binding.panel)?;
        let group = grading
            .group_of(&binding.panel)
            .ok_or("The garment has no sizes")?
            .clone();
        let rules = grading.panels.entry(binding.panel.clone()).or_default();
        for edge in &polygon.edges {
            if !binding.points.contains_key(edge) && !rules.points.contains_key(edge) {
                rules.proportional.insert(edge.clone());
            }
        }
        for size in group.sizes.iter().filter(|s| !group.is_base(&s.id)) {
            if !construction.sizes.contains_key(&size.id) {
                continue;
            }
            let solved = construction
                .solve_size(&size.id)
                .map_err(|e| format!("Size {}: {e}", size.name))?;
            let grown = binding.movements(Some(binding), base, &solved)?;
            for (edge, delta) in &grown {
                set_growth(&mut rules.points, &group, edge, &size.id, *delta);
                rules.proportional.remove(edge);
            }
            for (edge, by) in binding.handles(Some(binding), base, &solved)? {
                // The rule moves the curve's middle on top of what its ends bring.
                let index = polygon.edges.iter().position(|e| *e == edge);
                let ends = index.map(|i| {
                    let next = &polygon.edges[(i + 1) % polygon.edges.len()];
                    [&edge, next].map(|e| grown.get(e).copied())
                });
                let Some([Some(a), Some(b)]) = ends else {
                    continue;
                };
                let bulge = ((by[0] + by[1]) - (a + b)) * 0.5 * 0.75;
                set_growth(&mut rules.curves, &group, &edge, &size.id, bulge);
            }
        }
    }
    grading.validate()?;
    template.grading = Some(grading);
    Ok(())
}

fn set_growth(
    rules: &mut BTreeMap<String, Rule>,
    group: &SizeGroup,
    edge: &str,
    size: &str,
    delta: DVec2,
) {
    let rule = rules.entry(edge.to_owned()).or_default();
    if rule.step.is_some() {
        *rule = rule.spelled(group);
    }
    if delta.length() > STILL_M {
        rule.deltas.insert(size.to_owned(), delta);
    } else {
        rule.deltas.remove(size);
    }
}

fn polygon_of<'a>(template: &'a GarmentTemplate, id: &str) -> Result<&'a PolygonPattern, String> {
    (template.panels.iter())
        .find(|p| p.id == id)
        .and_then(|p| p.polygon.as_ref())
        .ok_or_else(|| format!("{id} has no editable contour"))
}

fn name_of(template: &GarmentTemplate, id: &str) -> String {
    (template.panels.iter())
        .find(|p| p.id == id)
        .map_or_else(|| id.to_owned(), |p| p.name.clone())
}
