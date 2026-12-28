//! Garments drafted with their construction kept: the drafts of [`presets`], each with the
//! measurements and steps that give the same outline.
//!
//! The steps run from a line that stays put when a measurement changes: the centre line of
//! bodices, skirts and sleeves, the crotch of trousers. The pieces therefore grow away from
//! where they are placed around the body.
use super::{
    Construction, ConstructionStep, DraftUnit, PanelBinding, StepOp, Variable, VariableKind,
    VariableRole::{self, Derived, Design, Ease, Measurement},
};
use crate::garment::{
    GarmentTemplate,
    presets::{
        self, DressMeasurements, ShirtMeasurements, SkirtMeasurements, TrousersMeasurements,
        TshirtMeasurements,
    },
};
use glam::DVec3;

/// A measurement in metres as an expression.
fn shown(metres: f64) -> String {
    // Hundredths of a millimetre: enough for any draft, and no rounding noise in the list.
    format!("{} cm", (metres * 1e5).round() / 1e3)
}

/// A length with the limits its draft has, as expressions.
fn length(name: &str, value: String, role: VariableRole, min: &str, max: &str) -> Variable {
    let limit = |text: &str| (!text.is_empty()).then(|| text.to_owned());
    Variable {
        name: name.into(),
        value,
        kind: VariableKind::Length,
        role,
        min: limit(min),
        max: limit(max),
        note: String::new(),
    }
}

fn derived(name: &str, value: &str) -> Variable {
    length(name, value.into(), Derived, "", "")
}

fn step(id: impl Into<String>, op: StepOp) -> ConstructionStep {
    ConstructionStep { id: id.into(), op }
}

fn point(id: impl Into<String>, x: &str, y: &str) -> ConstructionStep {
    let (x, y) = (x.into(), y.into());
    step(id, StepOp::Point { x, y })
}

/// Points right of the centre line, each with its mirror image: `name_right`, `name_left`.
fn both_sides(points: &[(&str, &str, &str)]) -> Vec<ConstructionStep> {
    let mut steps = Vec::with_capacity(points.len() * 2);
    for (name, x, y) in points {
        steps.push(point(format!("{name}_right"), x, y));
        steps.push(point(format!("{name}_left"), &format!("-({x})"), y));
    }
    steps
}

/// A piece that follows `points`: the boundary that starts at each point, and its step.
fn bind(panel: &str, points: &[(&str, &str)], flip_x: bool) -> PanelBinding {
    PanelBinding {
        panel: panel.into(),
        points: (points.iter())
            .map(|(edge, id)| ((*edge).into(), (*id).into()))
            .collect(),
        flip_x,
        ..Default::default()
    }
}

fn keep(
    mut template: GarmentTemplate,
    variables: Vec<Variable>,
    steps: Vec<ConstructionStep>,
    bindings: Vec<PanelBinding>,
) -> Result<GarmentTemplate, String> {
    let construction = Construction {
        unit: DraftUnit::Centimetre,
        variables,
        steps,
        bindings,
        sizes: Default::default(),
    };
    construction.validate()?;
    super::apply::check_bindings(&template, &construction)?;
    template.construction = Some(construction);
    Ok(template)
}

/// The skirt of [`presets::skirt`].
pub fn skirt(m: &SkirtMeasurements, subdivisions: u32) -> Result<GarmentTemplate, String> {
    let template = presets::skirt(m, subdivisions)?;
    let variables = vec![
        length(
            "waist",
            shown(m.waist_m),
            Measurement,
            "40",
            "min(200, hip)",
        ),
        length("hip", shown(m.hip_m), Measurement, "50", "220"),
        length("hip_depth", shown(m.hip_depth_m), Measurement, "8", "40"),
        length("ease", shown(m.ease_m), Ease, "0", "40"),
        length(
            "length",
            shown(m.length_m),
            Design,
            "max(20, hip_depth + 5)",
            "130",
        ),
        length("flare", shown(m.flare_m), Design, "0", "200"),
        derived("waist_quarter", "(waist + ease)/4"),
        derived("hip_quarter", "(hip + ease)/4"),
        derived("hem_quarter", "hip_quarter + flare/4"),
    ];
    let steps = both_sides(&[
        ("waist", "waist_quarter", "0"),
        ("hip", "hip_quarter", "hip_depth"),
        ("hem", "hem_quarter", "length"),
    ]);
    let points = [
        ("waist", "waist_left"),
        ("hip-right", "waist_right"),
        ("side-right", "hip_right"),
        ("hem", "hem_right"),
        ("side-left", "hem_left"),
        ("hip-left", "hip_left"),
    ];
    let bindings = ["front", "back"].map(|p| bind(p, &points, false)).into();
    keep(template, variables, steps, bindings)
}

/// How a drafted neckline is given: its half width by the draft, and the depths.
fn neckline(half_width: &str) -> Vec<Variable> {
    vec![
        length("neck_depth", "6.5 cm".into(), Design, "1", "30"),
        length("back_neck_depth", "2 cm".into(), Design, "0.5", "30"),
        length("shoulder_drop", "4 cm".into(), Design, "0", "12"),
        derived("neck_half", half_width),
        derived(
            "back_neck_inner",
            "max(neck_half - back_neck_depth, neck_half/2)",
        ),
    ]
}

fn neckline_steps() -> Vec<ConstructionStep> {
    both_sides(&[
        ("neck", "neck_half", "0"),
        ("front_neck", "neck_half/2", "neck_depth"),
        ("back_neck", "back_neck_inner", "back_neck_depth"),
    ])
}

/// The front and the back of a bodice: `outline`, and each its own neckline.
fn bodice_bindings(outline: &[(&str, &str)]) -> Vec<PanelBinding> {
    [
        ("front", "front_neck_left", "front_neck_right"),
        ("back", "back_neck_left", "back_neck_right"),
    ]
    .map(|(panel, left, right)| {
        let neck = [
            ("neck-left", "neck_left"),
            ("neck-bottom", left),
            ("neck-right", right),
            ("shoulder-right", "neck_right"),
        ];
        bind(panel, &[&neck[..], outline].concat(), false)
    })
    .into()
}

/// The outline the dress and the shirt share below the neckline.
const BODICE: [(&str, &str); 6] = [
    ("armhole-right", "shoulder_right"),
    ("side-right", "underarm_right"),
    ("hem", "hem_right"),
    ("side-left", "hem_left"),
    ("armhole-left", "underarm_left"),
    ("shoulder-left", "shoulder_left"),
];

fn bodice_steps() -> Vec<ConstructionStep> {
    let mut steps = neckline_steps();
    steps.extend(both_sides(&[
        ("shoulder", "shoulder/2", "shoulder_drop"),
        ("underarm", "chest_quarter", "shoulder_drop + armhole_depth"),
        ("hem", "hem_quarter", "length"),
    ]));
    steps
}

/// The T-shirt of [`presets::tshirt`].
pub fn tshirt(m: &TshirtMeasurements, subdivisions: u32) -> Result<GarmentTemplate, String> {
    let template = presets::tshirt(m, subdivisions)?;
    let mut variables = vec![
        length("bust", shown(m.bust_m), Measurement, "50", "200"),
        length("hip", shown(m.hip_m), Measurement, "50", "220"),
        length(
            "shoulder",
            shown(m.shoulder_m),
            Measurement,
            "25",
            "min(70, 2*chest_quarter + 24)",
        ),
        length("ease", shown(m.ease_m), Ease, "0", "40"),
        length("length", shown(m.length_m), Design, "30", "120"),
        length("sleeve", shown(m.sleeve_m), Design, "8", "80"),
        length("cuff", shown(m.cuff_m), Design, "20", "80"),
        Variable {
            kind: VariableKind::Angle,
            ..length("sleeve_slope", "atan(0.2/0.26)".into(), Design, "0", "75")
        },
    ];
    variables.extend(neckline("min(shoulder*2/11, shoulder/2 - 4)"));
    variables.extend([
        derived("chest_quarter", "(bust + ease)/4"),
        derived("hem_quarter", "max((hip + ease)/4, chest_quarter)"),
        derived("armhole_depth", "max((bust + ease)*0.26, 16)"),
        // How far the sleeve reaches past the underarm.
        length(
            "sleeve_reach",
            "x(cuff_under_right) - x(underarm_right)".into(),
            Derived,
            "2",
            "",
        ),
    ]);
    let mut steps = bodice_steps();
    for (side, along, across) in [
        ("right", "-sleeve_slope", "-sleeve_slope - 90"),
        ("left", "sleeve_slope + 180", "sleeve_slope - 90"),
    ] {
        steps.push(step(
            format!("cuff_top_{side}"),
            StepOp::Polar {
                from: format!("shoulder_{side}"),
                angle: along.into(),
                distance: "sleeve".into(),
            },
        ));
        steps.push(step(
            format!("cuff_under_{side}"),
            StepOp::Polar {
                from: format!("cuff_top_{side}"),
                angle: across.into(),
                distance: "cuff/2".into(),
            },
        ));
    }
    let bindings = bodice_bindings(&[
        ("sleeve-top-right", "shoulder_right"),
        ("cuff-right", "cuff_top_right"),
        ("sleeve-under-right", "cuff_under_right"),
        ("side-right", "underarm_right"),
        ("hem", "hem_right"),
        ("side-left", "hem_left"),
        ("sleeve-under-left", "underarm_left"),
        ("cuff-left", "cuff_under_left"),
        ("sleeve-top-left", "cuff_top_left"),
        ("shoulder-left", "shoulder_left"),
    ]);
    keep(template, variables, steps, bindings)
}

/// The dress of [`presets::dress`].
pub fn dress(m: &DressMeasurements, subdivisions: u32) -> Result<GarmentTemplate, String> {
    let template = presets::dress(m, subdivisions)?;
    let mut variables = vec![
        length("bust", shown(m.bust_m), Measurement, "50", "200"),
        length("hip", shown(m.hip_m), Measurement, "50", "220"),
        length(
            "shoulder",
            shown(m.shoulder_m),
            Measurement,
            "25",
            "min(70, 2*chest_quarter + 10)",
        ),
        length(
            "hip_depth",
            shown(m.hip_depth_m),
            Measurement,
            "max(30, shoulder_drop + armhole_depth + 5)",
            "100",
        ),
        length("ease", shown(m.ease_m), Ease, "0", "40"),
        length(
            "length",
            shown(m.length_m),
            Design,
            "max(50, hip_depth + 5)",
            "160",
        ),
        length("flare", shown(m.flare_m), Design, "0", "200"),
    ];
    variables.extend(neckline("min(shoulder*2/11, shoulder/2 - 4)"));
    variables.extend([
        derived("chest_quarter", "(bust + ease)/4"),
        derived("hip_quarter", "(hip + ease)/4"),
        derived("armhole_depth", "max((bust + ease)*0.22, 16)"),
        // The straight side clears the hip where it crosses the hip line.
        derived(
            "side_slope",
            "max(hip_quarter - chest_quarter, 0)/(hip_depth - shoulder_drop - armhole_depth)",
        ),
        derived(
            "hem_quarter",
            "chest_quarter + side_slope*(length - shoulder_drop - armhole_depth) + flare/4",
        ),
    ]);
    if let Some(slope) = variables.iter_mut().find(|v| v.name == "side_slope") {
        slope.kind = VariableKind::Number;
    }
    keep(
        template,
        variables,
        bodice_steps(),
        bodice_bindings(&BODICE),
    )
}

/// The shirt of [`presets::shirt`].
pub fn shirt(m: &ShirtMeasurements, subdivisions: u32) -> Result<GarmentTemplate, String> {
    shirt_around(m, subdivisions, None)
}

/// The shirt of [`presets::shirt_around`]. The sleeves' caps follow the armholes.
pub fn shirt_around(
    m: &ShirtMeasurements,
    subdivisions: u32,
    body: Option<&[DVec3]>,
) -> Result<GarmentTemplate, String> {
    let template = presets::shirt_around(m, subdivisions, body)?;
    let mut variables = vec![
        length("bust", shown(m.bust_m), Measurement, "50", "200"),
        length("hip", shown(m.hip_m), Measurement, "50", "220"),
        length(
            "shoulder",
            shown(m.shoulder_m),
            Measurement,
            "25",
            "min(70, 2*chest_quarter + 10)",
        ),
        length("upper_arm", shown(m.upper_arm_m), Measurement, "15", "60"),
        length("ease", shown(m.ease_m), Ease, "0", "40"),
        length("sleeve_ease", "6 cm".into(), Ease, "0", "40"),
        length("cap_ease", "1 cm".into(), Ease, "0", "5"),
        length("length", shown(m.length_m), Design, "30", "120"),
        length(
            "sleeve",
            shown(m.sleeve_m),
            Design,
            "max(12, cap_height + 3)",
            "80",
        ),
        length("cuff", shown(m.cuff_m), Design, "15", "60"),
    ];
    variables.extend(neckline("min(shoulder*2/11, shoulder/2 - 4)"));
    variables.extend([
        derived("chest_quarter", "(bust + ease)/4"),
        derived("hem_quarter", "max((hip + ease)/4, chest_quarter)"),
        derived("sleeve_width", "upper_arm + sleeve_ease"),
        derived("cuff_width", "min(cuff, sleeve_width)"),
        derived("armhole_reach", "abs(chest_quarter - shoulder/2)"),
        // Deep enough for a cap to rise over the sleeve's half width.
        derived(
            "armhole_depth",
            "max((bust + ease)*0.2, 15, \
             sqrt(max((sleeve_width/2 + 3)^2 - armhole_reach^2, 0*armhole_reach^2)))",
        ),
        derived(
            "cap_height",
            "sqrt((sqrt(armhole_reach^2 + armhole_depth^2) + cap_ease)^2 - sleeve_width^2/4)",
        ),
    ]);
    let mut steps = bodice_steps();
    steps.push(point("cap_top", "0", "0"));
    steps.extend(both_sides(&[
        ("cap", "sleeve_width/2", "cap_height"),
        ("cuff", "cuff_width/2", "sleeve"),
    ]));
    let mut bindings = bodice_bindings(&BODICE);
    for panel in ["sleeve-right", "sleeve-left"] {
        let points = [
            ("cap-right", "cap_top"),
            ("underarm-right", "cap_right"),
            ("hem", "cuff_right"),
            ("underarm-left", "cuff_left"),
            ("cap-left", "cap_left"),
        ];
        bindings.push(bind(panel, &points, false));
    }
    keep(template, variables, steps, bindings)
}

/// The trousers of [`presets::trousers`]. The left leg is the right one mirrored.
pub fn trousers(m: &TrousersMeasurements, subdivisions: u32) -> Result<GarmentTemplate, String> {
    let template = presets::trousers(m, subdivisions)?;
    let variables = vec![
        length(
            "waist",
            shown(m.waist_m),
            Measurement,
            "40",
            "min(200, hip)",
        ),
        length("hip", shown(m.hip_m), Measurement, "50", "220"),
        length("hip_depth", shown(m.hip_depth_m), Measurement, "8", "40"),
        length(
            "rise",
            shown(m.rise_m),
            Measurement,
            "max(15, hip_depth + 4)",
            "50",
        ),
        length("ease", shown(m.ease_m), Ease, "0", "40"),
        length(
            "length",
            shown(m.length_m),
            Design,
            "max(30, rise + 15)",
            "140",
        ),
        length(
            "hem",
            shown(m.hem_m),
            Design,
            "20",
            "min(120, 4*leg_middle - 4)",
        ),
        derived("waist_quarter", "(waist + ease)/4"),
        derived("hip_quarter", "(hip + ease)/4"),
        derived("waist_inset", "(hip_quarter - waist_quarter)/2"),
        derived("front_reach", "(hip + ease)/16"),
        derived("back_reach", "(hip + ease)/10"),
        // From the hip's side to the middle of the leg, the same on the front and the back.
        derived("leg_middle", "(hip_quarter + front_reach)/2"),
    ];
    // Each piece hangs from its crotch point, which stays at the body's middle.
    let mut steps = vec![];
    let mut bindings = vec![];
    for part in ["front", "back"] {
        let side = format!("{part}_side");
        let id = |name: &str| format!("{part}_{name}");
        steps.push(point(
            &side,
            &format!("-(hip_quarter + {part}_reach)"),
            "hip_depth",
        ));
        for (name, x, y) in [
            ("waist_side", "waist_inset", "0"),
            ("waist_centre", "hip_quarter - waist_inset", "0"),
            ("hip_centre", "hip_quarter", "hip_depth"),
            ("hem_inside", "leg_middle + hem/4", "length"),
            ("hem_side", "leg_middle - hem/4", "length"),
        ] {
            steps.push(point(id(name), &format!("x({side}) + {x}"), y));
        }
        steps.push(point(id("crotch"), "0", "rise"));
        let named: Vec<(&str, String)> = [
            ("waist", "waist_side"),
            ("centre", "waist_centre"),
            ("crotch", "hip_centre"),
            ("inseam", "crotch"),
            ("hem", "hem_inside"),
            ("outseam-lower", "hem_side"),
            ("outseam-upper", "side"),
        ]
        .map(|(edge, name)| (edge, id(name)))
        .into();
        // The mirrored outline runs the other way: a boundary starts where it ended.
        let mirrored: Vec<(&str, &str)> = (0..named.len())
            .map(|k| (named[k].0, named[(k + 1) % named.len()].1.as_str()))
            .collect();
        let right: Vec<(&str, &str)> = named.iter().map(|(e, s)| (*e, s.as_str())).collect();
        bindings.push(bind(&format!("{part}-right"), &right, false));
        bindings.push(bind(&format!("{part}-left"), &mirrored, true));
    }
    keep(template, variables, steps, bindings)
}
