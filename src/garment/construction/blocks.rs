//! Garments drafted with their construction kept.
use super::{
    Construction, ConstructionStep, DraftUnit, PanelBinding, StepOp, Variable, VariableKind,
    VariableRole,
};
use crate::garment::{
    GarmentTemplate,
    presets::{self, SkirtMeasurements},
};

fn length(name: &str, metres: f64, role: VariableRole, range: Option<[f64; 2]>) -> Variable {
    // Hundredths of a millimetre: enough for any draft, and no rounding noise in the list.
    let shown = |m: f64| format!("{} cm", (m * 1e5).round() / 1e3);
    Variable {
        name: name.into(),
        value: shown(metres),
        kind: VariableKind::Length,
        role,
        min: range.map(|r| shown(r[0])),
        max: range.map(|r| shown(r[1])),
        note: String::new(),
    }
}

/// The skirt of [`presets::skirt`] with its measurements and drafting steps, so that it can
/// be redrafted after it was edited.
pub fn skirt(m: &SkirtMeasurements, subdivisions: u32) -> Result<GarmentTemplate, String> {
    let mut template = presets::skirt(m, subdivisions)?;
    let mut variables = vec![
        length(
            "waist",
            m.waist_m,
            VariableRole::Measurement,
            Some([0.4, 2.0]),
        ),
        length("hip", m.hip_m, VariableRole::Measurement, Some([0.5, 2.2])),
        length(
            "hip_depth",
            m.hip_depth_m,
            VariableRole::Measurement,
            Some([0.08, 0.4]),
        ),
        length("ease", m.ease_m, VariableRole::Ease, Some([0.0, 0.4])),
        length("length", m.length_m, VariableRole::Design, Some([0.2, 1.3])),
        length("flare", m.flare_m, VariableRole::Design, Some([0.0, 2.0])),
    ];
    for (name, value) in [
        ("waist_quarter", "(waist + ease)/4"),
        ("hip_quarter", "(hip + ease)/4"),
        ("hem_quarter", "hip_quarter + flare/4"),
    ] {
        variables.push(Variable {
            name: name.into(),
            value: value.into(),
            kind: VariableKind::Length,
            role: VariableRole::Derived,
            min: None,
            max: None,
            note: String::new(),
        });
    }
    let points = [
        ("waist", "waist_left", "-waist_quarter", "0"),
        ("hip-right", "waist_right", "waist_quarter", "0"),
        ("side-right", "hip_right", "hip_quarter", "hip_depth"),
        ("hem", "hem_right", "hem_quarter", "length"),
        ("side-left", "hem_left", "-hem_quarter", "length"),
        ("hip-left", "hip_left", "-hip_quarter", "hip_depth"),
    ];
    template.construction = Some(Construction {
        unit: DraftUnit::Centimetre,
        variables,
        steps: (points.iter())
            .map(|(_, id, x, y)| ConstructionStep {
                id: (*id).into(),
                op: StepOp::Point {
                    x: (*x).into(),
                    y: (*y).into(),
                },
            })
            .collect(),
        bindings: (template.panels.iter())
            .map(|p| PanelBinding {
                panel: p.id.clone(),
                points: (points.iter())
                    .map(|(edge, id, ..)| ((*edge).into(), (*id).into()))
                    .collect(),
                ..Default::default()
            })
            .collect(),
        sizes: Default::default(),
    });
    template.compile()?;
    Ok(template)
}
