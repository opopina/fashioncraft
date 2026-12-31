//! The photo bench (`evals/photo-bench`): pictures of garments, the request a person types with
//! each, and the `garment_spec` values a correct reading may give. This module reads the cases,
//! says what the model under test is sent, scores a run per field and runs the bench three
//! ways (see `fashioncraft-cli photo-bench`):
//!
//! - **verify cases**: each case's `expected` map turned into a canonical spec, built, draped
//!   and checked in a [`HeadlessSession`], then scored; offline, no model. It shows the labels
//!   are reachable by `garment_spec` and the scorer gives them full marks.
//! - **saved transcripts**: runs recorded earlier, scored offline.
//! - **live**: each picture and request sent to a model (`assistant::Conversation` with the
//!   picture attached), its tools run in a [`HeadlessSession`], then scored.
//!
//! The model is sent the picture and `request`, nothing else: never `expected`, `soft`,
//! `notes`, `target` or `image_prompt` ([`model_input`]).
//!
//! Scoring is per field, as the NGL paper's per-parameter evaluation: the last `garment_spec`
//! call's arguments ([`last_garment_spec`]) are read field by field. A field given is correct
//! when its value is one of `expected[field]`; a field left out is read as `garment_spec`'s
//! effective value for the chosen kind (a style named as the kind fills in its fields, then
//! the kind's defaults: [`effective_value`]) and is correct when that is in the list. Fabric
//! and colour (`soft`) are scored apart; `must_mention` groups are matched in the reply.
//!
//! [`HeadlessSession`]: crate::agent_headless::HeadlessSession
use crate::agent_eval::{Call, Transcript};
use crate::agent_headless::{HeadlessOptions, HeadlessSession};
use crate::garment_spec::{self, Kind};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The cases file.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Bench {
    #[serde(default)]
    pub about: String,
    #[serde(default)]
    pub source: Value,
    #[serde(default)]
    pub style_suffix: String,
    pub cases: Vec<BenchCase>,
}

/// One picture, the request typed with it, and what a correct reading gives.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BenchCase {
    pub id: String,
    /// The picture, relative to the cases file.
    pub photo: PathBuf,
    /// What the person types with it: the only text the model is sent.
    pub request: String,
    pub lang: String,
    /// Which garment to make when the picture shows more than one. Scoring note only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    /// Every accepted value of each `garment_spec` field (`slit.position` reads a subfield,
    /// `style_cuts.count_min` the least number of style cuts).
    pub expected: BTreeMap<String, Vec<Value>>,
    /// Fabric (accepted presets) and colour (a name), scored apart.
    #[serde(default)]
    pub soft: BTreeMap<String, Value>,
    /// Groups of words; the reply should contain one word of each group.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub must_mention: Vec<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    /// How the picture was generated: provenance only, never sent to the model.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_prompt: Option<String>,
}

/// Reads the cases file. Each case is checked ([`check_case`]): its photo must stay inside the
/// cases file's folder and its id must be a plain file name; photo paths then become relative
/// to the working directory.
pub fn load(path: &Path) -> Result<Bench, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let bench: Bench =
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    let folder = path.parent().unwrap_or(Path::new("."));
    resolve(bench, folder).map_err(|e| format!("{}: {e}", path.display()))
}

/// A case's id (it names its transcript file) and photo (relative, inside the cases folder:
/// no `..`, root or drive prefix), checked before anything reads or writes a file for it.
pub fn check_case(case: &BenchCase) -> Result<(), String> {
    transcript_name(&case.id)?;
    crate::agent_eval::contained_path(&case.photo)
        .map_err(|e| format!("case {}: photo {e}", case.id))
}

/// Checks every case and puts its photo in `folder`, the cases file's folder.
pub fn resolve(mut bench: Bench, folder: &Path) -> Result<Bench, String> {
    for case in &mut bench.cases {
        check_case(case)?;
        case.photo = folder.join(&case.photo);
    }
    Ok(bench)
}

/// The transcript file of case `id`: `<id>.json`, the id a plain file name
/// ([`crate::agent::plain_name`]: no folders, no leading dot).
pub fn transcript_name(id: &str) -> Result<String, String> {
    let name = crate::agent::plain_name(id).map_err(|e| format!("case id: {e}"))?;
    if name != id {
        return Err(format!("case id '{id}' has surrounding spaces"));
    }
    Ok(format!("{name}.json"))
}

/// What the model under test receives for a case: the request, and the picture attached.
#[derive(Clone, Debug, PartialEq)]
pub struct ModelInput {
    pub text: String,
    pub attachments: Vec<PathBuf>,
}

/// The model's input for `case`: the request as typed and the photo, nothing of the labels.
pub fn model_input(case: &BenchCase) -> ModelInput {
    ModelInput {
        text: case.request.clone(),
        attachments: vec![case.photo.clone()],
    }
}

/// The last `garment_spec` call's arguments (directly or through `use_tool`): the last one
/// that did not fail when there is one, else the last one.
pub fn last_garment_spec(run: &Transcript) -> Option<Value> {
    let specs: Vec<(&Call, Value)> = run
        .calls
        .iter()
        .filter_map(|c| match c.name.as_str() {
            "garment_spec" => Some((c, c.arguments.clone())),
            "use_tool"
                if c.arguments.get("name").and_then(Value::as_str) == Some("garment_spec") =>
            {
                Some((
                    c,
                    c.arguments.get("arguments").cloned().unwrap_or(json!({})),
                ))
            }
            _ => None,
        })
        .collect();
    specs
        .iter()
        .rev()
        .find(|(c, _)| !c.is_error)
        .or(specs.last())
        .map(|(_, v)| v.clone())
}

/// A string compared without case, and with spaces and hyphens read as underscores.
fn normal(text: &str) -> String {
    text.trim().to_lowercase().replace([' ', '-'], "_")
}

/// Whether a value given (or effective) is the expected one.
pub fn same_value(expected: &Value, actual: &Value) -> bool {
    match (expected, actual) {
        (Value::String(a), Value::String(b)) => normal(a) == normal(b),
        (Value::Number(a), Value::Number(b)) => a
            .as_f64()
            .zip(b.as_f64())
            .is_some_and(|(a, b)| (a - b).abs() < 1e-9),
        _ => expected == actual,
    }
}

fn kind_of(map: &Map<String, Value>) -> Kind {
    serde_json::from_value(map.get("kind").cloned().unwrap_or(json!("dress"))).unwrap_or_default()
}

/// A spec's arguments as `garment_spec` reads them: `mode` dropped, the kind (dress when
/// absent) and the fields its style fills in ([`garment_spec::resolve_style`]).
pub fn resolved(args: &Value) -> Map<String, Value> {
    let mut map = args.as_object().cloned().unwrap_or_default();
    map.remove("mode");
    map.entry("kind").or_insert_with(|| json!("dress"));
    garment_spec::resolve_style(&mut map);
    map
}

/// The preset a fabric name is cut from, as `garment_spec` builds it
/// ([`garment_spec::fabric_preset_id`]: satin is silk, a knit jersey, Lycra stretch…).
pub fn fabric_preset(name: &str) -> String {
    normal(&garment_spec::fabric_preset_id(name))
}

/// `garment_spec`'s own default of `field` for a resolved spec `map` that leaves it out:
/// what it builds when the field is not given. Null when the kind has no such field.
pub fn default_value(map: &Map<String, Value>, field: &str) -> Value {
    let kind = kind_of(map);
    let text = |k: &str| map.get(k).and_then(Value::as_str).map(normal);
    match field {
        "kind" => json!(kind.word()),
        "silhouette" => json!("a_line"),
        "length" => {
            if map.contains_key("length_cm") {
                return Value::Null;
            }
            match kind {
                Kind::Dress | Kind::Skirt => json!("knee"),
                Kind::Top | Kind::Polo | Kind::Jacket | Kind::Cape => json!("hip"),
                Kind::Trousers | Kind::Jumpsuit => json!("ankle"),
                Kind::Bodysuit | Kind::Underwear | Kind::Corset | Kind::Waistcoat => Value::Null,
            }
        }
        "neckline" => json!("round"),
        "straps" => json!("sleeveless"),
        "bodice" => {
            let plain = matches!(kind, Kind::Bodysuit | Kind::Polo)
                || text("silhouette").as_deref() == Some("shift");
            json!(if plain { "plain" } else { "darts" })
        }
        "skirt" => json!("plain"),
        "tiers" => {
            if text("skirt").as_deref() == Some("tiers") {
                json!(3)
            } else {
                Value::Null
            }
        }
        "closure" => json!("none"),
        "leg_cut" => match kind {
            Kind::Bodysuit | Kind::Underwear => json!("classic"),
            _ => Value::Null,
        },
        "collar" => json!(if kind == Kind::Polo {
            "polo_rib"
        } else {
            "none"
        }),
        "cuffs" | "hem_band" | "pockets" => json!("none"),
        "front_opening" => json!(match kind {
            Kind::Cape => "open",
            Kind::Polo => "placket",
            _ => "closed",
        }),
        "lapel" => {
            if text("collar").as_deref() == Some("lapel") {
                json!("notched")
            } else {
                Value::Null
            }
        }
        "belt" => json!(false),
        "sleeve_style" => json!("set_in"),
        "underwear" => {
            if kind == Kind::Underwear {
                json!("briefs")
            } else {
                Value::Null
            }
        }
        "pouch" => match (kind, text("underwear").as_deref()) {
            (Kind::Underwear, Some("boxer_briefs")) => json!("contoured"),
            (Kind::Underwear, _) => json!("flat"),
            _ => Value::Null,
        },
        "fabric" => json!(match kind {
            Kind::Bodysuit | Kind::Underwear => "stretch",
            Kind::Polo => "jersey",
            Kind::Cape => "wool",
            _ => "cotton",
        }),
        "color_rgb" => json!(crate::garment::appearance::FabricAppearance::default().color_srgb),
        _ => Value::Null,
    }
}

/// Where a field's value came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// The spec gave it.
    Given,
    /// The style named as the kind filled it in (a trench's lapels).
    Style,
    /// `garment_spec`'s default for the kind.
    Default,
}

/// The value of `field` in a spec's arguments as typed (dotted paths read subfields).
fn raw_at(args: &Value, field: &str) -> Option<Value> {
    match field {
        "slit.position" => {
            let slit = args.get("slit")?;
            slit.get("position").or_else(|| slit.get("side")).cloned()
        }
        "style_cuts.count_min" => args
            .get("style_cuts")
            .and_then(Value::as_array)
            .map(|a| json!(a.len())),
        f => args.get(f).cloned(),
    }
}

/// `field`'s effective value in a spec's arguments, and where it came from: given, filled in
/// by the style named as the kind, or `garment_spec`'s default for the kind.
pub fn effective_value(args: &Value, field: &str) -> (Value, Source) {
    if let Some(v) = raw_at(args, field) {
        return (v, Source::Given);
    }
    if field == "kind" {
        return (json!(Kind::default().word()), Source::Default);
    }
    let map = resolved(args);
    let resolved_value = raw_at(&Value::Object(map.clone()), field);
    if let Some(v) = resolved_value {
        return (v, Source::Style);
    }
    let v = match field {
        "slit.position" => Value::Null,
        "style_cuts.count_min" => json!(0),
        f => default_value(&map, f),
    };
    (v, Source::Default)
}

/// One field's score.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FieldScore {
    pub field: String,
    pub expected: Vec<Value>,
    /// The value scored: given, or the effective one.
    pub value: Value,
    pub source: Source,
    pub correct: bool,
}

/// Scores `field` of a spec's arguments against its accepted values.
pub fn score_field(args: &Value, field: &str, expected: &[Value]) -> FieldScore {
    let (value, source) = effective_value(args, field);
    let correct = match field {
        "style_cuts.count_min" => {
            let least = expected
                .iter()
                .filter_map(Value::as_f64)
                .fold(f64::INFINITY, f64::min);
            value.as_f64().is_some_and(|n| n >= least)
        }
        "kind" => {
            // The kind as typed (`trench`), or as garment_spec reads it (`leotard` is a
            // bodysuit).
            let canonical = json!(kind_of(&resolved(args)).word());
            expected
                .iter()
                .any(|e| same_value(e, &value) || same_value(e, &canonical))
        }
        "fabric" => {
            let v = value.as_str().map(fabric_preset).map(Value::String);
            expected.iter().any(|e| {
                v.as_ref().is_some_and(|v| {
                    same_value(&Value::String(fabric_preset(e.as_str().unwrap_or(""))), v)
                })
            })
        }
        _ => !value.is_null() && expected.iter().any(|e| same_value(e, &value)),
    };
    FieldScore {
        field: field.to_owned(),
        expected: expected.to_vec(),
        value,
        source,
        correct,
    }
}

/// Reference sRGB values of the colour names the bench uses, several per name where fabrics
/// and dyes vary (a model may write a navy as pure web navy or as a dark blue-grey).
pub const COLOURS: &[(&str, &[[u8; 3]])] = &[
    (
        "dusty rose",
        &[[200, 145, 150], [220, 174, 170], [181, 120, 130]],
    ),
    (
        "navy blue",
        &[[0, 0, 128], [28, 38, 68], [20, 30, 60], [35, 45, 90]],
    ),
    (
        "navy",
        &[[0, 0, 128], [28, 38, 68], [20, 30, 60], [35, 45, 90]],
    ),
    (
        "olive green",
        &[[128, 128, 0], [85, 95, 50], [107, 112, 60]],
    ),
    ("olive", &[[128, 128, 0], [85, 95, 50], [107, 112, 60]]),
    ("charcoal grey", &[[54, 69, 79], [64, 64, 64], [80, 80, 85]]),
    ("charcoal", &[[54, 69, 79], [64, 64, 64], [80, 80, 85]]),
    (
        "heather grey",
        &[[160, 160, 160], [180, 180, 180], [140, 140, 145]],
    ),
    ("grey", &[[128, 128, 128], [160, 160, 160], [100, 100, 100]]),
    ("gray", &[[128, 128, 128], [160, 160, 160], [100, 100, 100]]),
    (
        "white",
        &[[255, 255, 255], [245, 245, 245], [232, 235, 240]],
    ),
    ("black", &[[0, 0, 0], [20, 20, 20], [40, 40, 40]]),
    (
        "beige",
        &[[245, 245, 220], [225, 210, 180], [200, 180, 150]],
    ),
    (
        "terracotta",
        &[[226, 114, 91], [190, 100, 70], [204, 78, 52]],
    ),
    ("camel", &[[193, 154, 107], [180, 140, 90], [200, 165, 120]]),
    ("red", &[[200, 30, 30], [170, 20, 30]]),
    ("blue", &[[30, 80, 200], [40, 60, 160]]),
    ("green", &[[40, 140, 60], [30, 100, 50]]),
    ("pink", &[[240, 160, 190], [230, 120, 160]]),
    ("yellow", &[[240, 210, 60], [230, 190, 40]]),
    ("brown", &[[120, 75, 40], [100, 60, 35]]),
];

/// The colour difference (CIE76 ΔE in L*a*b*) under which a colour counts as the named one.
pub const COLOUR_DELTA_E: f64 = 35.;

/// sRGB bytes to CIE L*a*b* (D65).
pub fn lab(rgb: [u8; 3]) -> [f64; 3] {
    let lin = |c: u8| {
        let c = f64::from(c) / 255.;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let [r, g, b] = rgb.map(lin);
    let x = (0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.95047;
    let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let z = (0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.08883;
    let f = |t: f64| {
        if t > 0.008856 {
            t.cbrt()
        } else {
            7.787 * t + 16. / 116.
        }
    };
    let (fx, fy, fz) = (f(x), f(y), f(z));
    [116. * fy - 16., 500. * (fx - fy), 200. * (fy - fz)]
}

/// CIE76 colour difference.
pub fn delta_e(a: [u8; 3], b: [u8; 3]) -> f64 {
    let (a, b) = (lab(a), lab(b));
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// The first colour name of [`COLOURS`] a label starts with or contains earliest ("navy blue
/// body, white side panels" is navy blue), with its references.
pub fn colour_named(label: &str) -> Option<(&'static str, &'static [[u8; 3]])> {
    let label = label.to_lowercase();
    COLOURS
        .iter()
        .filter_map(|(name, refs)| label.find(name).map(|at| (at, name.len(), *name, *refs)))
        .min_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)))
        .map(|(_, _, name, refs)| (name, refs))
}

/// Scores `color_rgb` (given, or the undyed default) against a colour name.
pub fn score_colour(args: &Value, label: &str) -> FieldScore {
    let (value, source) = effective_value(args, "color_rgb");
    let rgb: Option<[u8; 3]> = value.as_array().and_then(|a| {
        let v: Vec<u8> = a
            .iter()
            .filter_map(|c| c.as_u64().map(|c| c.min(255) as u8))
            .collect();
        v.try_into().ok()
    });
    let correct = match (rgb, colour_named(label)) {
        (Some(rgb), Some((_, refs))) => refs.iter().any(|r| delta_e(rgb, *r) <= COLOUR_DELTA_E),
        _ => false,
    };
    FieldScore {
        field: "color".into(),
        expected: vec![json!(label)],
        value,
        source,
        correct,
    }
}

/// One `must_mention` group and whether the reply has one of its words.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MentionScore {
    pub any: Vec<String>,
    pub matched: bool,
}

/// The `must_mention` groups the reply covers.
pub fn score_mentions(groups: &[Vec<String>], reply: &str) -> Vec<MentionScore> {
    let reply = reply.to_lowercase();
    groups
        .iter()
        .map(|any| MentionScore {
            any: any.clone(),
            matched: any.iter().any(|w| reply.contains(&w.to_lowercase())),
        })
        .collect()
}

/// One case's score.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CaseScore {
    pub id: String,
    /// The spec scored (the last garment_spec call's arguments), if the run made one.
    pub spec: Option<Value>,
    pub fields: Vec<FieldScore>,
    pub correct: usize,
    pub total: usize,
    pub accuracy: f64,
    pub soft: Vec<FieldScore>,
    /// None when the case has no `must_mention`.
    pub must_mention: Option<Vec<MentionScore>>,
    /// The built garment's simulation health, when it was built here.
    pub health: Option<Value>,
    pub failure: Option<String>,
}

fn share(correct: usize, total: usize) -> f64 {
    if total == 0 {
        0.
    } else {
        (correct as f64 / total as f64 * 1000.).round() / 1000.
    }
}

/// Scores one run of `case`.
pub fn score_case(case: &BenchCase, run: &Transcript, health: Option<Value>) -> CaseScore {
    let spec = last_garment_spec(run);
    // No garment_spec was built: there is no reading, so every expected field and every soft
    // field fails (and counts in the totals, so a run that builds nothing cannot raise the soft
    // accuracy by leaving them out).
    let missing = |field: &str, expected: Vec<Value>| FieldScore {
        field: field.to_owned(),
        expected,
        value: Value::Null,
        source: Source::Default,
        correct: false,
    };
    let fields: Vec<FieldScore> = case
        .expected
        .iter()
        .map(|(field, expected)| match &spec {
            Some(args) => score_field(args, field, expected),
            None => missing(field, expected.clone()),
        })
        .collect();
    let soft: Vec<FieldScore> = case
        .soft
        .iter()
        .map(|(field, wanted)| {
            let list = match wanted {
                Value::Array(list) => list.clone(),
                v => vec![v.clone()],
            };
            match (&spec, field.as_str(), wanted) {
                (None, f, _) => missing(f, list),
                (Some(args), "color", Value::String(label)) => score_colour(args, label),
                (Some(args), f, _) => score_field(args, f, &list),
            }
        })
        .collect();
    let correct = fields.iter().filter(|f| f.correct).count();
    let total = fields.len();
    CaseScore {
        id: case.id.clone(),
        spec,
        correct,
        total,
        accuracy: share(correct, total),
        fields,
        soft,
        must_mention: (!case.must_mention.is_empty())
            .then(|| score_mentions(&case.must_mention, &run.reply)),
        health,
        failure: run.failure.clone(),
    }
}

/// Correct out of total, and the share.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Tally {
    pub correct: usize,
    pub total: usize,
    pub accuracy: f64,
}

impl Tally {
    fn add(&mut self, correct: bool) {
        self.total += 1;
        self.correct += usize::from(correct);
        self.accuracy = share(self.correct, self.total);
    }
}

/// A whole run's scores.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Report {
    pub mode: String,
    pub model: Option<String>,
    pub cases: Vec<CaseScore>,
    /// Every expected field of every case.
    pub fields: Tally,
    /// Each field across the cases that expect it.
    pub per_field: BTreeMap<String, Tally>,
    /// Fabric and colour, apart.
    pub soft: BTreeMap<String, Tally>,
    pub must_mention: Tally,
    pub perfect_cases: usize,
    /// Over the cases built here: how many drapes had cloth inside the body, passed the check,
    /// and their worst comfort zones.
    pub health: Value,
}

/// Sums up case scores.
pub fn report(mode: &str, model: Option<String>, cases: Vec<CaseScore>) -> Report {
    let mut fields = Tally::default();
    let mut per_field: BTreeMap<String, Tally> = BTreeMap::new();
    let mut soft: BTreeMap<String, Tally> = BTreeMap::new();
    let mut must_mention = Tally::default();
    for c in &cases {
        for f in &c.fields {
            fields.add(f.correct);
            per_field.entry(f.field.clone()).or_default().add(f.correct);
        }
        for f in &c.soft {
            soft.entry(f.field.clone()).or_default().add(f.correct);
        }
        for m in c.must_mention.iter().flatten() {
            must_mention.add(m.matched);
        }
    }
    let built: Vec<&Value> = cases.iter().filter_map(|c| c.health.as_ref()).collect();
    let inside = built
        .iter()
        .filter(|h| h["cloth_inside_body"].as_u64().unwrap_or(0) > 0)
        .count();
    let ok = built.iter().filter(|h| h["ok"] == json!(true)).count();
    let errors = built.iter().filter(|h| !h["error"].is_null()).count();
    let mut zones: BTreeMap<String, usize> = BTreeMap::new();
    for h in &built {
        if let Some(z) = h["comfort"]["worst_zone"].as_str() {
            *zones.entry(z.to_owned()).or_default() += 1;
        }
    }
    let perfect_cases = cases
        .iter()
        .filter(|c| c.total > 0 && c.correct == c.total)
        .count();
    Report {
        mode: mode.to_owned(),
        model,
        fields,
        per_field,
        soft,
        must_mention,
        perfect_cases,
        health: json!({
            "cases_built": built.len(),
            "build_errors": errors,
            "cloth_inside_body_cases": inside,
            "check_ok_cases": ok,
            "worst_comfort_zones": zones,
        }),
        cases,
    }
}

/// The report as a short Markdown table.
pub fn markdown(report: &Report) -> String {
    let mut md = format!(
        "# Photo bench ({}{})\n\nFields correct: {}/{} ({:.1} %). Perfect cases: {}/{}.\n\n",
        report.mode,
        report
            .model
            .as_deref()
            .map(|m| format!(", {m}"))
            .unwrap_or_default(),
        report.fields.correct,
        report.fields.total,
        report.fields.accuracy * 100.,
        report.perfect_cases,
        report.cases.len()
    );
    md.push_str(
        "| case | fields | wrong | soft | inside body | check ok |\n|---|---|---|---|---|---|\n",
    );
    for c in &report.cases {
        let wrong: Vec<String> = c
            .fields
            .iter()
            .filter(|f| !f.correct)
            .map(|f| format!("{}={}", f.field, f.value))
            .collect();
        let soft: Vec<String> = c
            .soft
            .iter()
            .map(|f| format!("{}{}", f.field, if f.correct { "✓" } else { "✗" }))
            .collect();
        md.push_str(&format!(
            "| {} | {}/{} | {} | {} | {} | {} |\n",
            c.id,
            c.correct,
            c.total,
            wrong.join(", "),
            soft.join(" "),
            c.health
                .as_ref()
                .map_or("-".into(), |h| h["cloth_inside_body"].to_string()),
            c.health
                .as_ref()
                .map_or("-".into(), |h| h["ok"].to_string()),
        ));
    }
    md.push_str("\n| field | correct | total | accuracy |\n|---|---|---|---|\n");
    for (f, t) in &report.per_field {
        md.push_str(&format!(
            "| {f} | {} | {} | {:.1} % |\n",
            t.correct,
            t.total,
            t.accuracy * 100.
        ));
    }
    for (f, t) in &report.soft {
        md.push_str(&format!(
            "| {f} (soft) | {} | {} | {:.1} % |\n",
            t.correct,
            t.total,
            t.accuracy * 100.
        ));
    }
    if report.must_mention.total > 0 {
        md.push_str(&format!(
            "\nMust-mention groups matched: {}/{}.\n",
            report.must_mention.correct, report.must_mention.total
        ));
    }
    md
}

/// A canonical spec for `case`: each expected field's first accepted value, the first soft
/// fabric and the named colour. What a perfect reading could give.
pub fn canonical_spec(case: &BenchCase) -> Value {
    let mut map = Map::new();
    for (field, values) in &case.expected {
        let Some(first) = values.first() else {
            continue;
        };
        match field.as_str() {
            "slit.position" => {
                map.insert("slit".into(), json!({"position": first, "height_cm": 15}));
            }
            "style_cuts.count_min" => {
                let n = first.as_u64().unwrap_or(1).clamp(1, 4) as usize;
                let cut = json!({
                    "from_edge": "shoulder", "from_t": 0.5, "to_edge": "side", "to_t": 0.7,
                    "color_rgb": [245, 245, 245]
                });
                map.insert("style_cuts".into(), json!(vec![cut; n]));
            }
            f => {
                map.insert(f.into(), first.clone());
            }
        }
    }
    if let Some(fabric) = case
        .soft
        .get("fabric")
        .and_then(|f| f.as_array().and_then(|a| a.first()).or(Some(f)))
        .and_then(Value::as_str)
    {
        map.insert("fabric".into(), json!(fabric));
    }
    if let Some((_, refs)) = case
        .soft
        .get("color")
        .and_then(Value::as_str)
        .and_then(colour_named)
        && let Some(rgb) = refs.first()
    {
        map.insert("color_rgb".into(), json!(rgb));
    }
    map.insert("mode".into(), json!("replace"));
    Value::Object(map)
}

/// The built garment's health in short: its check, cloth inside the body, comfort, the run.
pub fn health_of(session: &HeadlessSession, built: &crate::agent::ToolResult) -> Value {
    let check = session.garment_check();
    let count = |k: &str| check[k].as_array().map_or(0, Vec::len);
    let answer: Value = serde_json::from_str(&built.joined_text()).unwrap_or(Value::Null);
    json!({
        "error": built.is_error.then(|| built.joined_text()),
        "ok": check["ok"],
        "cloth_inside_body": count("inside_body"),
        "seams_open": check["seams"]["open"].as_array().map_or(0, Vec::len),
        "seams_total": check["seams"]["total"],
        "strain_spots": count("strain_over_limit"),
        "problems": check["problems"],
        "comfort": session.comfort_report().map(|r| crate::agent_headless::comfort_summary(&r)),
        "simulated_s": answer["simulated_seconds"],
        "wall_s": answer["wall_seconds"],
        "stopped": answer["stopped"],
        "seam_ramp": answer["seam_ramp"],
        "pieces": session.project.template.panels.len(),
    })
}

/// Builds `spec` on a fresh session's avatar (replacing nothing: the session starts empty),
/// drapes and checks it. The transcript of those calls and the health.
pub fn build_and_check(
    spec: &Value,
    avatar: &Path,
    options: &HeadlessOptions,
) -> (Transcript, Option<Value>) {
    let mut session = match HeadlessSession::empty(avatar.to_owned(), options.clone()) {
        Ok(s) => s,
        Err(e) => {
            return (
                Transcript {
                    failure: Some(format!("The headless session did not start: {e}")),
                    ..Default::default()
                },
                None,
            );
        }
    };
    let built = session.call_tool("garment_spec", spec);
    let checked = session.call_tool("check_garment", &json!({"details": true}));
    let health = health_of(&session, &built);
    let calls = vec![
        Call {
            name: "garment_spec".into(),
            arguments: spec.clone(),
            is_error: built.is_error,
        },
        Call {
            name: "check_garment".into(),
            arguments: json!({"details": true}),
            is_error: checked.is_error,
        },
    ];
    (
        Transcript {
            calls,
            reply: String::new(),
            failure: built.is_error.then(|| built.joined_text()),
        },
        Some(health),
    )
}

/// `--verify-cases`: every case's canonical spec built, draped, checked and scored.
pub fn verify_cases(cases: &[BenchCase], avatar: &Path, options: &HeadlessOptions) -> Report {
    let scores = cases
        .iter()
        .map(|case| {
            let spec = canonical_spec(case);
            let (run, health) = build_and_check(&spec, avatar, options);
            score_case(case, &run, health)
        })
        .collect();
    report("verify-cases", None, scores)
}

/// A saved run: `<dir>/<case id>.json` holding a transcript (`calls`, `reply`, `failure`), or
/// an object with one under `transcript`.
pub fn read_transcript(dir: &Path, id: &str) -> Result<Transcript, String> {
    let path = dir.join(transcript_name(id)?);
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let value: Value =
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    let inner = value.get("transcript").cloned().unwrap_or(value);
    serde_json::from_value(inner).map_err(|e| format!("{}: {e}", path.display()))
}

/// `--transcripts <dir>`: saved runs scored offline; with `replay`, each run's last spec is
/// built again here for its simulation health.
pub fn score_transcripts(
    cases: &[BenchCase],
    dir: &Path,
    replay: Option<(&Path, &HeadlessOptions)>,
) -> Report {
    let scores = cases
        .iter()
        .map(|case| match read_transcript(dir, &case.id) {
            Err(e) => {
                let run = Transcript {
                    failure: Some(format!("No saved run: {e}")),
                    ..Default::default()
                };
                score_case(case, &run, None)
            }
            Ok(run) => {
                let health = match (replay, last_garment_spec(&run)) {
                    (Some((avatar, options)), Some(spec)) => {
                        let mut spec = spec;
                        if let Some(m) = spec.as_object_mut() {
                            m.insert("mode".into(), json!("replace"));
                        }
                        build_and_check(&spec, avatar, options).1
                    }
                    _ => None,
                };
                score_case(case, &run, health)
            }
        })
        .collect();
    report("transcripts", None, scores)
}

/// One case run live: the picture and the request sent to the model, its tools run in a
/// fresh headless session with the picture attached. The transcript and the health of what it
/// built.
pub fn run_live_case(
    case: &BenchCase,
    settings: &crate::assistant::Settings,
    transport: &mut dyn crate::assistant::Transport,
    avatar: &Path,
    options: &HeadlessOptions,
) -> (Transcript, Option<Value>) {
    let input = model_input(case);
    let mut options = options.clone();
    options.attachments = input.attachments.clone();
    let mut session = match HeadlessSession::empty(avatar.to_owned(), options) {
        Ok(s) => s,
        Err(e) => {
            return (
                Transcript {
                    failure: Some(format!("The headless session did not start: {e}")),
                    ..Default::default()
                },
                None,
            );
        }
    };
    let attachments: Vec<crate::attachments::Attachment> = input
        .attachments
        .iter()
        .map(|p| crate::attachments::from_path(p))
        .collect();
    let mut conversation = crate::assistant::Conversation::new(settings.provider);
    let mut calls: Vec<Call> = Vec::new();
    let mut reply: Vec<String> = Vec::new();
    let mut last_spec: Option<crate::agent::ToolResult> = None;
    let turn = conversation.turn_with(
        settings,
        &input.text,
        &attachments,
        transport,
        &mut |name, arguments| {
            let result = session.call_tool(name, arguments);
            if name == "garment_spec" {
                last_spec = Some(result.clone());
            }
            calls.push(Call {
                name: name.to_owned(),
                arguments: arguments.clone(),
                is_error: result.is_error,
            });
            result
        },
        &mut |event| {
            if let crate::assistant::Event::Text(text) = event {
                reply.push(text);
            }
        },
        &|| false,
    );
    let health = last_spec.map(|built| health_of(&session, &built));
    (
        Transcript {
            calls,
            reply: reply.join("\n"),
            failure: turn.err(),
        },
        health,
    )
}

/// Live: every case sent to the model, scored. Each transcript is written to `save` when
/// given, so the run can be scored again offline.
pub fn run_live(
    cases: &[BenchCase],
    settings: &crate::assistant::Settings,
    transport: &mut dyn crate::assistant::Transport,
    avatar: &Path,
    options: &HeadlessOptions,
    save: Option<&Path>,
) -> Report {
    let mut scores = Vec::new();
    for case in cases {
        let (run, health) = run_live_case(case, settings, transport, avatar, options);
        if let (Some(dir), Ok(name)) = (save, transcript_name(&case.id)) {
            let _ = std::fs::create_dir_all(dir);
            let _ = std::fs::write(
                dir.join(name),
                serde_json::to_string_pretty(&run).unwrap_or_default(),
            );
        }
        scores.push(score_case(case, &run, health));
    }
    report("live", Some(settings.model().to_owned()), scores)
}

/// HTTPS for live runs (rustls, Mozilla's roots), as the window's Assistant posts. Built with
/// the `desktop` feature, which brings the HTTP client.
#[cfg(feature = "desktop")]
pub struct Http(ureq::Agent);

#[cfg(feature = "desktop")]
impl Default for Http {
    fn default() -> Self {
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(std::time::Duration::from_secs(600)))
            .http_status_as_error(false)
            .build();
        Self(config.into())
    }
}

#[cfg(feature = "desktop")]
impl crate::assistant::Transport for Http {
    fn post(
        &mut self,
        url: &str,
        headers: &[(&str, String)],
        body: &Value,
    ) -> Result<Value, String> {
        let mut request = self.0.post(url);
        for (name, value) in headers {
            request = request.header(*name, value.as_str());
        }
        let mut response = request.send_json(body).map_err(|e| match e {
            ureq::Error::Timeout(_) => "The model took too long to answer".to_owned(),
            e => format!("Could not reach {url}: {e}"),
        })?;
        let status = response.status().as_u16();
        let text = response
            .body_mut()
            .with_config()
            .limit(64 << 20)
            .read_to_string()
            .map_err(|e| e.to_string())?;
        let value: Value = serde_json::from_str(&text).map_err(|_| {
            let start: String = text.chars().take(200).collect();
            format!("HTTP {status}: {start}")
        })?;
        if (200..300).contains(&status) {
            Ok(value)
        } else {
            Err(crate::assistant::describe_error(status, &value))
        }
    }
}
