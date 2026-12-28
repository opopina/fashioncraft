//! Variables panel: the garment's measurements, ease and style values, edited as expressions.
//! While a value is being typed the board shows the outline it gives, dashed over the pieces,
//! and the panel lists the seams that would no longer match. Apply is one undo step.
use super::*;
use fashioncraft::{
    authoring::{self, Command, VariablesPreview},
    garment::construction::{Construction, VariableKind, VariableRole},
};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct VariablesUi {
    pub open: bool,
    /// Expressions typed and not applied yet, by variable.
    texts: BTreeMap<String, String>,
    /// What they give, worked out once per frame.
    preview: Option<Result<VariablesPreview, String>>,
}

impl VariablesUi {
    /// Forgets what is no longer a change and works out the rest.
    fn update(&mut self, template: &fashioncraft::garment::GarmentTemplate) {
        let construction = template.construction.as_ref();
        self.texts.retain(|name, text| {
            construction
                .and_then(|c| c.variables.iter().find(|v| &v.name == name))
                .is_some_and(|v| v.value != *text)
        });
        self.preview = (self.open && !self.texts.is_empty())
            .then(|| authoring::preview_variables(template, &self.texts));
    }
}

/// Names a control for the CPU widget harness.
fn mark(_ui: &egui::Ui, _response: &egui::Response, _name: &str) {
    #[cfg(test)]
    super::authoring_smoke::widget_harness::named(_ui, _response, _name);
}

const ROLES: [(VariableRole, &str); 4] = [
    (VariableRole::Measurement, "Measurements"),
    (VariableRole::Ease, "Wearing ease"),
    (VariableRole::Design, "Style values"),
    (VariableRole::Derived, "Calculated"),
];

const FIELD_WIDTH: f32 = 100.;

/// A number with or without a unit, which needs no result beside it.
fn is_plain(text: &str) -> bool {
    let number = text.trim_end_matches(|c: char| c.is_alphabetic() || c == '°');
    number.trim().parse::<f64>().is_ok()
}

/// What is wrong with the change typed so far and the buttons, above the variables so they
/// stay in sight in a low panel, then the variables by role with their expressions and values.
/// True when the change is to be applied.
fn variables_form(
    ui: &mut egui::Ui,
    lang: i18n::Language,
    construction: &Construction,
    state: &mut VariablesUi,
) -> bool {
    let VariablesUi { texts, preview, .. } = state;
    let mut fits = false;
    match preview {
        None => {
            ui.weak(i18n::tr(
                lang,
                "Type a value or a formula, such as waist*1.3 or 74 cm.",
            ));
        }
        Some(Err(e)) => {
            ui.colored_label(ui.visuals().error_fg_color, i18n::status(lang, e).as_ref());
        }
        Some(Ok(p)) if p.unequal.is_empty() => {
            fits = true;
            ui.weak(i18n::tr(
                lang,
                "Dashed on the board: the outline after the change.",
            ));
        }
        Some(Ok(p)) => {
            let warn = ui.visuals().warn_fg_color;
            ui.colored_label(warn, i18n::tr(lang, "Seams that would no longer match:"));
            for seam in &p.unequal {
                ui.label(format!(
                    "{}: {:.1} / {:.1} cm",
                    i18n::seam_display_name(lang, &seam.id),
                    seam.a_m * 100.,
                    seam.b_m * 100.
                ));
            }
        }
    }
    let mut apply = false;
    ui.horizontal(|ui| {
        let button = ui.add_enabled(fits, egui::Button::new(i18n::tr(lang, "Apply")));
        mark(ui, &button, "variables.apply");
        apply = button.clicked();
        let reset = ui.add_enabled(
            !texts.is_empty(),
            egui::Button::new(i18n::tr(lang, "Reset")),
        );
        mark(ui, &reset, "variables.reset");
        if reset.clicked() {
            texts.clear();
        }
    });
    ui.separator();
    // Nothing is shown for a change that cannot be worked out: the old results are not its own.
    let solved = match preview {
        Some(Ok(p)) => p.template.construction.as_ref(),
        Some(Err(_)) => None,
        None => Some(construction),
    }
    .and_then(|c| c.solve().ok());
    for (role, title) in ROLES {
        if !construction.variables.iter().any(|v| v.role == role) {
            continue;
        }
        ui.add_space(4.);
        ui.label(workspace::section(i18n::tr(lang, title)));
        egui::Grid::new(("variables", title))
            .num_columns(3)
            .min_col_width(72.)
            .spacing([8., 4.])
            .show(ui, |ui| {
                for v in construction.variables.iter().filter(|v| v.role == role) {
                    let name = if texts.contains_key(&v.name) {
                        egui::RichText::new(&v.name).strong()
                    } else {
                        egui::RichText::new(&v.name)
                    };
                    let label = ui.label(name);
                    if !v.note.is_empty() {
                        label.on_hover_text(&v.note);
                    }
                    let mut text = texts.get(&v.name).unwrap_or(&v.value).clone();
                    // A grid offers a new cell no more than its smallest width, so ask for more.
                    let field = ui.add_sized(
                        [FIELD_WIDTH, ui.spacing().interact_size.y],
                        egui::TextEdit::singleline(&mut text)
                            .id_salt(("variable", &v.name))
                            .vertical_align(egui::Align::Center),
                    );
                    mark(ui, &field, &format!("variables.{}", v.name));
                    let result = solved.as_ref().and_then(|s| s.number(&v.name));
                    if let Some(x) = result.filter(|_| !is_plain(&text)) {
                        let unit = construction.unit;
                        ui.weak(match v.kind {
                            VariableKind::Length => {
                                format!("= {:.2} {}", x / unit.metres(), unit.symbol())
                            }
                            VariableKind::Angle => format!("= {:.1}°", x.to_degrees()),
                            VariableKind::Number => format!("= {x:.3}"),
                        });
                    }
                    if field.changed() {
                        texts.insert(v.name.clone(), text);
                    }
                    ui.end_row();
                }
            });
    }
    apply
}

impl Atelier {
    /// Once per frame, before the panels and the board are drawn.
    pub(super) fn variables_tick(&mut self) {
        self.authoring.variables.update(&self.project.template);
    }

    /// The Variables panel of the dock.
    pub(super) fn variables_panel(&mut self, ui: &mut egui::Ui) {
        let lang = self.prefs.language;
        let Some(construction) = &self.project.template.construction else {
            ui.weak(i18n::tr(
                lang,
                "This garment keeps no variables. T-shirts, skirts and trousers drafted from measurements keep theirs.",
            ));
            return;
        };
        if variables_form(ui, lang, construction, &mut self.authoring.variables) {
            let values = self.authoring.variables.texts.clone();
            if self.edit(Command::SetVariables { values }) {
                self.authoring.variables.texts.clear();
            }
        }
    }

    /// The outlines the typed values would give, dashed over the pieces that would move.
    pub(super) fn paint_variables_2d(&self, painter: &egui::Painter, rect: egui::Rect) {
        let Some(Ok(preview)) = &self.authoring.variables.preview else {
            return;
        };
        let color = workspace::accent(&egui::Visuals::default());
        for ring in preview_rings(&self.project.template, &preview.template) {
            let points: Vec<egui::Pos2> = (ring.iter())
                .map(|p| self.authoring.board.screen(rect, *p))
                .collect();
            painter.extend(egui::Shape::dashed_line(
                &points,
                egui::Stroke::new(1.8, color),
                6.,
                4.,
            ));
        }
    }
}

/// The closed board outlines of the pieces that differ between `now` and `then`.
fn preview_rings(
    now: &fashioncraft::garment::GarmentTemplate,
    then: &fashioncraft::garment::GarmentTemplate,
) -> Vec<Vec<glam::DVec2>> {
    let ring = |t: &fashioncraft::garment::GarmentTemplate, i: usize| {
        let panel = &t.panels[i];
        let origin = authoring::layout(t, i);
        let mut points: Vec<glam::DVec2> = (panel.polygon.as_ref()?.outer_points().ok()?.iter())
            .map(|p| origin + authoring::rotate_2d(*p, panel.layout_rotation_degrees))
            .collect();
        points.push(*points.first()?);
        Some(points)
    };
    if now.panels.len() != then.panels.len() {
        return vec![];
    }
    (0..then.panels.len())
        .filter_map(|i| {
            let (old, new) = (ring(now, i)?, ring(then, i)?);
            let still =
                old.len() == new.len() && old.iter().zip(&new).all(|(a, b)| a.distance(*b) < 1e-7);
            (!still).then_some(new)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::authoring_smoke::widget_harness::Harness;
    use super::*;
    use fashioncraft::garment::{GarmentTemplate, construction::blocks};

    struct Case {
        template: GarmentTemplate,
        ui: VariablesUi,
        applied: usize,
        width: f32,
    }

    impl Case {
        fn new(template: GarmentTemplate) -> Self {
            Self {
                template,
                ui: VariablesUi {
                    open: true,
                    ..Default::default()
                },
                applied: 0,
                width: 0.,
            }
        }
    }

    fn draw(ui: &mut egui::Ui, case: &mut Case) {
        case.ui.update(&case.template);
        let construction = case.template.construction.clone().unwrap();
        if variables_form(ui, i18n::Language::English, &construction, &mut case.ui) {
            let values = case.ui.texts.clone();
            let edit = authoring::apply(&case.template, Command::SetVariables { values }).unwrap();
            case.template = edit.template;
            case.ui.texts.clear();
            case.applied += 1;
        }
        case.width = ui.min_rect().width();
    }

    fn harness(case: &mut Case) -> Harness {
        let mut harness = Harness::new(egui::vec2(420., 900.));
        harness.frame(case, &mut draw);
        harness
    }

    #[test]
    fn a_typed_value_is_previewed_before_it_is_applied() {
        let skirt = blocks::skirt(&Default::default(), 2).unwrap();
        let mut case = Case::new(skirt.clone());
        let mut h = harness(&mut case);
        assert!(h.click("variables.apply", &mut case, &mut draw).is_err());

        h.replace_text("variables.waist", "84", &mut case, &mut draw)
            .unwrap();
        h.frame(&mut case, &mut draw);
        assert_eq!(case.template.construction, skirt.construction);
        let Some(Ok(preview)) = &case.ui.preview else {
            panic!("a preview is shown");
        };
        assert_eq!(preview_rings(&case.template, &preview.template).len(), 2);

        h.click("variables.apply", &mut case, &mut draw).unwrap();
        h.frame(&mut case, &mut draw);
        assert_eq!(case.applied, 1);
        assert!(case.ui.preview.is_none() && case.ui.texts.is_empty());
        let solved = case.template.construction.as_ref().unwrap().solve();
        assert!((solved.unwrap().number("waist").unwrap() - 0.84).abs() < 1e-12);
    }

    #[test]
    fn a_change_that_cannot_be_applied_says_why_and_can_be_reset() {
        let mut skirt = blocks::skirt(&Default::default(), 2).unwrap();
        let bindings = &mut skirt.construction.as_mut().unwrap().bindings;
        bindings.truncate(1);
        let mut case = Case::new(skirt);
        let mut h = harness(&mut case);
        for text in ["70", "20 +", "5"] {
            h.replace_text("variables.length", text, &mut case, &mut draw)
                .unwrap();
            h.frame(&mut case, &mut draw);
            match &case.ui.preview {
                Some(Ok(p)) => assert_eq!((text, p.unequal.len()), ("70", 2)),
                Some(Err(e)) => assert!(e.contains("length"), "{e}"),
                None => panic!("{text} is a change"),
            }
            assert!(h.click("variables.apply", &mut case, &mut draw).is_err());
        }
        h.click("variables.reset", &mut case, &mut draw).unwrap();
        h.frame(&mut case, &mut draw);
        assert!(case.ui.texts.is_empty() && case.ui.preview.is_none());
        assert_eq!(case.applied, 0);
    }

    #[test]
    fn a_field_is_wide_enough_for_its_value() {
        let mut case = Case::new(blocks::skirt(&Default::default(), 2).unwrap());
        let h = harness(&mut case);
        for name in ["waist", "hip", "waist_quarter"] {
            let rect = h.rect(&format!("variables.{name}")).unwrap();
            assert!(rect.width() >= FIELD_WIDTH, "{name}: {}", rect.width());
        }
        assert!(is_plain("70.5 cm") && is_plain("12") && is_plain("8°"));
        assert!(!is_plain("waist*1.3") && !is_plain("70 + 4 cm"));
    }

    #[test]
    fn typing_the_old_value_is_no_change_and_a_removed_variable_is_forgotten() {
        let mut case = Case::new(blocks::skirt(&Default::default(), 2).unwrap());
        let old = case.template.construction.as_ref().unwrap().variables[0]
            .value
            .clone();
        case.ui.texts = BTreeMap::from([("waist".into(), old), ("gone".into(), "3".into())]);
        case.ui.update(&case.template);
        assert!(case.ui.texts.is_empty() && case.ui.preview.is_none());
    }
}
