//! Lacing in the editor: the Grab tool's Lace mode (click the eyelets in order, tie the cord
//! where it hangs or pull it tight, then tighten or let it out), the laced-edges helper on the
//! sewing card (rows of eyelets down two edges, laced criss-cross, spiral or ladder) and the
//! eyelets and cords drawn over the 3D view and the 2D board. Every change is one validated
//! undo step through `authoring`; the cords themselves are drawn with the trims.
use super::*;
use fashioncraft::{
    authoring,
    garment::{
        lacing::{self, EdgeLacing, LACE_STIFFNESS, LacePattern, Lacing, STIFFNESS_RANGE},
        template::TackPoint,
    },
};

/// The Lace mode's state: the eyelets picked so far, the lace under the capsule's controls,
/// and what a new lace or a pair of laced edges is made with.
pub(super) struct LaceTool {
    /// The eyelets clicked so far, in order.
    pub draft: Vec<TackPoint>,
    /// The lacing the capsule's controls act on.
    pub selected: Option<String>,
    /// The cord's stiffness for a new lace, N/m.
    pub stiffness: f64,
    /// How much Tighten and Loosen shorten or lengthen every stretch, mm.
    pub step_mm: f64,
    /// The laced-edges helper's eyelet pitch, inset and end margin, the gap the edges are held
    /// at, and the pattern.
    pub pitch_mm: f64,
    pub inset_mm: f64,
    pub margin_mm: f64,
    pub gap_mm: f64,
    pub pattern: LacePattern,
}

impl Default for LaceTool {
    fn default() -> Self {
        Self {
            draft: vec![],
            selected: None,
            stiffness: LACE_STIFFNESS,
            step_mm: 5.,
            pitch_mm: 25.,
            inset_mm: 8.,
            margin_mm: 15.,
            gap_mm: 0.,
            pattern: LacePattern::CrissCross,
        }
    }
}

/// How close to an eyelet a click must land to pick its lace, in points.
const EYELET_PICK_PX: f32 = 8.;

fn pattern_name(pattern: LacePattern) -> &'static str {
    match pattern {
        LacePattern::CrissCross => "Criss-cross",
        LacePattern::Spiral => "Spiral",
        LacePattern::Ladder => "Ladder",
    }
}

impl Atelier {
    /// The Lace mode's controls in the 3D floating capsule.
    pub(super) fn lace_tool_bar(&mut self, ui: &mut egui::Ui) {
        let ui_lang = self.prefs.language;
        let count = self.project.template.lacings.len();
        let picked = self.authoring.pin_tool.lacing.draft.len();
        let mut tie: Option<bool> = None;
        let mut clear = false;
        ui.separator();
        ui.label(super::garment_display::counted(
            count,
            i18n::tr(ui_lang, "lace"),
            i18n::tr(ui_lang, "laces"),
        ));
        if picked > 0 {
            ui.label(format!("{picked} {}", i18n::tr(ui_lang, "eyelets picked")));
        }
        if ui
            .add_enabled(
                picked >= 2,
                egui::Button::new(i18n::tr(ui_lang, "Tie here")),
            )
            .on_hover_text(i18n::tr(
                ui_lang,
                "Lace the picked eyelets in order with the cord as long as it hangs now: \
                 the lace holds the cloth where it is, and Tighten pulls it in",
            ))
            .clicked()
        {
            tie = Some(false);
        }
        if ui
            .add_enabled(
                picked >= 2,
                egui::Button::new(i18n::tr(ui_lang, "Pull tight")),
            )
            .on_hover_text(i18n::tr(
                ui_lang,
                "Lace the picked eyelets in order and pull the cord tight between pieces \
                 (a stretch along one piece keeps its length)",
            ))
            .clicked()
        {
            tie = Some(true);
        }
        if ui
            .add_enabled(picked > 0, egui::Button::new(i18n::tr(ui_lang, "Clear")))
            .clicked()
        {
            clear = true;
        }
        let tool = &mut self.authoring.pin_tool.lacing;
        ui.spacing_mut().slider_width = 72.;
        super::workspace::slim(
            ui,
            egui::Slider::new(&mut tool.stiffness, STIFFNESS_RANGE[0]..=STIFFNESS_RANGE[1])
                .logarithmic(true)
                .text(i18n::tr(ui_lang, "Cord N/m")),
        )
        .on_hover_text(i18n::tr(
            ui_lang,
            "How hard a new lace's cord pulls per metre it is stretched beyond its length",
        ));
        if clear {
            self.authoring.pin_tool.lacing.draft.clear();
            self.status = i18n::tr(ui_lang, "Eyelets cleared").into();
        }
        if let Some(tight) = tie {
            self.commit_lace(tight);
        }
        self.lace_selected_controls(ui);
    }

    /// The controls of the selected lace: tighten, let out, tie where it hangs, untie, remove,
    /// and its pull.
    fn lace_selected_controls(&mut self, ui: &mut egui::Ui) {
        let ui_lang = self.prefs.language;
        let ids: Vec<String> = self
            .project
            .template
            .lacings
            .iter()
            .map(|l| l.id.clone())
            .collect();
        if ids.is_empty() {
            self.authoring.pin_tool.lacing.selected = None;
            return;
        }
        let tool = &mut self.authoring.pin_tool.lacing;
        if tool.selected.as_ref().is_none_or(|id| !ids.contains(id)) {
            tool.selected = ids.first().cloned();
        }
        let Some(selected) = tool.selected.clone() else {
            return;
        };
        ui.separator();
        egui::ComboBox::from_id_salt("lace-selected")
            .selected_text(selected.as_str())
            .width(96.)
            .show_ui(ui, |ui| {
                for id in &ids {
                    ui.selectable_value(&mut tool.selected, Some(id.clone()), id);
                }
            });
        let mut step = tool.step_mm;
        ui.add(
            egui::DragValue::new(&mut step)
                .range(0.5..=100.)
                .speed(0.5)
                .suffix(" mm"),
        )
        .on_hover_text(i18n::tr(
            ui_lang,
            "How much Tighten and Loosen take in or let out every stretch of the cord",
        ));
        tool.step_mm = step;
        let Some(lacing) = self
            .project
            .template
            .lacings
            .iter()
            .find(|l| l.id == selected)
            .cloned()
        else {
            return;
        };
        let by = step / 1000.;
        let mut action: Option<Lacing> = None;
        let mut tie_here = false;
        let mut remove = false;
        if ui
            .add_enabled(lacing.tied, egui::Button::new(i18n::tr(ui_lang, "Tighten")))
            .clicked()
        {
            let mut l = lacing.clone();
            l.tighten(by);
            action = Some(l);
        }
        if ui
            .add_enabled(lacing.tied, egui::Button::new(i18n::tr(ui_lang, "Loosen")))
            .clicked()
        {
            let mut l = lacing.clone();
            l.tighten(-by);
            action = Some(l);
        }
        if ui
            .button(i18n::tr(ui_lang, "Tie here"))
            .on_hover_text(i18n::tr(
                ui_lang,
                "Set every stretch of the cord to its length now: the lace holds the cloth \
                 where it hangs",
            ))
            .clicked()
        {
            tie_here = true;
        }
        if ui
            .button(if lacing.tied {
                i18n::tr(ui_lang, "Untie")
            } else {
                i18n::tr(ui_lang, "Tie")
            })
            .clicked()
        {
            let mut l = lacing.clone();
            l.tied = !l.tied;
            action = Some(l);
        }
        let mut stiffness = lacing.stiffness;
        let slider = super::workspace::slim(
            ui,
            egui::Slider::new(&mut stiffness, STIFFNESS_RANGE[0]..=STIFFNESS_RANGE[1])
                .logarithmic(true)
                .text(i18n::tr(ui_lang, "N/m")),
        );
        if slider.drag_stopped() || (slider.changed() && !slider.dragged()) {
            let mut l = lacing.clone();
            l.stiffness = stiffness;
            action = Some(l);
        }
        if ui.button(i18n::tr(ui_lang, "Remove")).clicked() {
            remove = true;
        }
        // Its pull: the hardest stretch and the widest, as they are now.
        if let Some(pulls) = lacing::tensions(&lacing, &self.scene.garment, &self.scene.state.x)
            && let Some(lengths) =
                lacing::current_lengths(&lacing, &self.scene.garment, &self.scene.state.x)
        {
            let pull = pulls.iter().copied().fold(0., f64::max);
            let widest = lengths.iter().copied().fold(0., f64::max);
            ui.small(format!(
                "{} {pull:.1} N · {} {:.0} mm",
                i18n::tr(ui_lang, "pull"),
                i18n::tr(ui_lang, "widest"),
                widest * 1000.
            ))
            .on_hover_text(i18n::tr(
                ui_lang,
                "The hardest pull of any stretch of the cord, and the longest stretch, eyelet \
                 to eyelet",
            ));
        }
        if let Some(l) = action {
            let tied = l.tied;
            if self.edit(authoring::Command::SetLacing { lacing: l }) {
                self.status = if tied {
                    i18n::tr(ui_lang, "Lacing set").into()
                } else {
                    i18n::tr(ui_lang, "Lace untied · it holds nothing until tied").into()
                };
            }
        }
        if tie_here {
            match authoring::prepare_lacing_tie_edit(
                &self.project.template,
                &self.scene.garment,
                &self.scene.state,
                &selected,
                0.,
            ) {
                Ok(edit) => {
                    self.authoring
                        .history
                        .record_named(self.project.template.clone(), "Tie lace");
                    self.install_edit(edit);
                    self.status = i18n::tr(ui_lang, "Lace tied where it hangs").into();
                }
                Err(error) => self.status = error,
            }
        }
        if remove
            && self.edit(authoring::Command::RemoveLacings {
                ids: vec![selected],
            })
        {
            self.status = i18n::tr(ui_lang, "Lacing removed").into();
        }
    }

    /// The picked eyelets become a lace: tied with the cord as long as it hangs now, or
    /// (`tight`) pulled tight between pieces, a stretch along one piece keeping its length.
    fn commit_lace(&mut self, tight: bool) {
        let ui_lang = self.prefs.language;
        let draft = std::mem::take(&mut self.authoring.pin_tool.lacing.draft);
        if draft.len() < 2 {
            self.authoring.pin_tool.lacing.draft = draft;
            self.status = i18n::tr(ui_lang, "Pick at least two eyelets").into();
            return;
        }
        let n = (1..)
            .find(|k| {
                !self
                    .project
                    .template
                    .lacings
                    .iter()
                    .any(|l| l.id == format!("lace_{k}"))
            })
            .unwrap_or(1);
        let mut lacing = Lacing::new(&format!("lace_{n}"), draft);
        lacing.stiffness = self.authoring.pin_tool.lacing.stiffness;
        let Some(lengths) =
            lacing::current_lengths(&lacing, &self.scene.garment, &self.scene.state.x)
        else {
            self.status = i18n::tr(ui_lang, "Those eyelets are not on simulated cloth").into();
            return;
        };
        lacing.rest_m = lengths
            .iter()
            .zip(lacing.eyelets.windows(2))
            .map(|(l, pair)| {
                if tight && pair[0].panel != pair[1].panel {
                    0.
                } else {
                    *l
                }
            })
            .collect();
        if lacing.rest_m.iter().all(|r| *r == 0.) {
            lacing.rest_m.clear();
        }
        let id = lacing.id.clone();
        if self.edit(authoring::Command::AddLacing { lacing }) {
            self.authoring.pin_tool.lacing.selected = Some(id);
            self.status = if tight {
                i18n::tr(ui_lang, "Laced and pulled tight").into()
            } else {
                i18n::tr(ui_lang, "Laced where it hangs · Tighten pulls the cord in").into()
            };
        }
    }

    /// Lace-mode click: an eyelet of a lace picks that lace; the cloth adds an eyelet to the
    /// draft.
    pub(super) fn lace_click(&mut self, pos: egui::Pos2, rect: egui::Rect) {
        let ui_lang = self.prefs.language;
        let nearest = self
            .eyelets_on_screen(rect)
            .into_iter()
            .map(|(id, at)| (id, at.distance(pos)))
            .filter(|(_, d)| *d <= EYELET_PICK_PX)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((id, _)) = nearest {
            self.status = format!("{} {id}", i18n::tr(ui_lang, "Lace picked:"));
            self.authoring.pin_tool.lacing.selected = Some(id);
            return;
        }
        let Some((panel, uv, _)) = self.picked_cloth_point(pos, rect) else {
            self.status = i18n::tr(ui_lang, "Click the cloth where an eyelet goes").into();
            return;
        };
        let draft = &mut self.authoring.pin_tool.lacing.draft;
        if draft
            .last()
            .is_some_and(|e| e.panel == panel && e.uv.distance(uv) < 0.002)
        {
            return;
        }
        draft.push(TackPoint { panel, uv });
        let n = draft.len();
        self.status = if n == 1 {
            i18n::tr(
                ui_lang,
                "First eyelet · click the next ones in the order the lace runs, then Tie here \
                 or Pull tight (Enter ties, Escape clears)",
            )
            .into()
        } else {
            format!("{n} {}", i18n::tr(ui_lang, "eyelets picked"))
        };
    }

    /// Enter ties the draft where it hangs; Escape clears it. Only while eyelets are picked.
    pub(super) fn lace_keys(&mut self, ctx: &egui::Context) {
        if self.authoring.pin_tool.lacing.draft.is_empty() {
            return;
        }
        let (enter, escape) = ctx.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
                i.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
            )
        });
        if enter {
            self.commit_lace(false);
        } else if escape {
            self.authoring.pin_tool.lacing.draft.clear();
        }
    }

    /// Every eyelet of every lace on screen: its lace's id and where it projects.
    fn eyelets_on_screen(&self, rect: egui::Rect) -> Vec<(String, egui::Pos2)> {
        let matrix = self.camera.matrix(rect.width() / rect.height());
        let mut out = vec![];
        for lacing in &self.project.template.lacings {
            let Some(points) =
                lacing::eyelet_points(lacing, &self.scene.garment, &self.scene.state.x)
            else {
                continue;
            };
            for (p, _) in points {
                if let Some(at) = super::gizmo::project_matrix(matrix, rect, p) {
                    out.push((lacing.id.clone(), at));
                }
            }
        }
        out
    }

    /// The draft's eyelets and the cord between them, and the picked lace's eyelets ringed,
    /// over the 3D view in Lace mode.
    pub(super) fn paint_lacing_3d(&self, ui: &egui::Ui, rect: egui::Rect) {
        let tool = &self.authoring.pin_tool;
        if !(tool.enabled && tool.lace) {
            return;
        }
        let painter = ui.painter().with_clip_rect(rect);
        let matrix = self.camera.matrix(rect.width() / rect.height());
        let project = |p| super::gizmo::project_matrix(matrix, rect, p);
        let cord = Color32::from_rgb(255, 194, 64);
        if let Some(selected) = &tool.lacing.selected
            && let Some(lacing) = self
                .project
                .template
                .lacings
                .iter()
                .find(|l| &l.id == selected)
            && let Some(points) =
                lacing::eyelet_points(lacing, &self.scene.garment, &self.scene.state.x)
        {
            for (p, _) in points {
                if let Some(at) = project(p) {
                    painter.circle_stroke(at, 6., Stroke::new(1.5, cord));
                }
            }
        }
        let g = &self.scene.garment;
        let x = &self.scene.state.x;
        let mut last: Option<egui::Pos2> = None;
        for (k, e) in tool.lacing.draft.iter().enumerate() {
            let Some(terms) = g.material_point(&e.panel, e.uv) else {
                continue;
            };
            let p: glam::DVec3 = terms.iter().map(|(v, w)| x[*v] * *w).sum();
            let Some(at) = project(p) else {
                last = None;
                continue;
            };
            if let Some(from) = last {
                painter.line_segment([from, at], Stroke::new(2., cord));
            }
            painter.circle_filled(at, 4., cord);
            painter.circle_stroke(at, 4., Stroke::new(1., Color32::from_rgb(90, 60, 0)));
            painter.text(
                at + egui::vec2(6., -6.),
                egui::Align2::LEFT_BOTTOM,
                (k + 1).to_string(),
                egui::FontId::proportional(11.),
                cord,
            );
            last = Some(at);
        }
    }

    /// The laces on the 2D board: a ring at each eyelet and a line from eyelet to eyelet.
    pub(super) fn paint_lacing_2d(&self, painter: &egui::Painter) {
        let template = &self.project.template;
        if template.lacings.is_empty() {
            return;
        }
        let index = |panel: &str| template.panels.iter().position(|p| p.id == panel);
        let ring = Color32::from_rgb(170, 140, 80);
        for lacing in &template.lacings {
            let cord = if lacing.tied {
                Color32::from_rgb(70, 55, 45)
            } else {
                Color32::from_rgb(150, 135, 120)
            };
            let mut last: Option<egui::Pos2> = None;
            for e in &lacing.eyelets {
                let at = index(&e.panel).and_then(|i| self.board_point_screen(i, e.uv));
                if let (Some(from), Some(to)) = (last, at) {
                    painter.line_segment([from, to], Stroke::new(1., cord));
                }
                if let Some(at) = at {
                    let r = (0.5 * lacing.eyelet_m * self.authoring.board.scale as f64).max(2.);
                    painter.circle_stroke(at, r as f32, Stroke::new(1.5, ring));
                }
                last = at;
            }
        }
    }

    /// The laced-edges helper on the sewing card: the two drafted sides laced instead of sewn.
    pub(super) fn lace_edges_card(&mut self, ui: &mut egui::Ui) {
        let ui_lang = self.prefs.language;
        if self.authoring.sewing.editing.is_some()
            || self.authoring.sewing.chain_mode
            || self.authoring.ends.len() != 2
        {
            return;
        }
        let mut lace = false;
        ui.collapsing(i18n::tr(ui_lang, "Lace these edges instead"), |ui| {
            let tool = &mut self.authoring.pin_tool.lacing;
            egui::ComboBox::from_id_salt("lace-pattern")
                .selected_text(i18n::tr(ui_lang, pattern_name(tool.pattern)))
                .show_ui(ui, |ui| {
                    for p in [
                        LacePattern::CrissCross,
                        LacePattern::Spiral,
                        LacePattern::Ladder,
                    ] {
                        ui.selectable_value(
                            &mut tool.pattern,
                            p,
                            i18n::tr(ui_lang, pattern_name(p)),
                        );
                    }
                });
            for (label, value, range, hint) in [
                (
                    "Pitch",
                    &mut tool.pitch_mm,
                    2.0..=500.0,
                    "Eyelets this far apart along each edge",
                ),
                (
                    "Inset",
                    &mut tool.inset_mm,
                    0.0..=100.0,
                    "Eyelets this far in from the edge",
                ),
                (
                    "Margin",
                    &mut tool.margin_mm,
                    0.0..=500.0,
                    "The first and last eyelets this far from the ends",
                ),
                (
                    "Gap",
                    &mut tool.gap_mm,
                    0.0..=500.0,
                    "How far apart the edges are held when the lace is tied: 0 touching",
                ),
            ] {
                super::workspace::prop_row(ui, i18n::tr(ui_lang, label), |ui| {
                    ui.add(
                        egui::DragValue::new(value)
                            .range(range)
                            .speed(0.5)
                            .suffix(" mm"),
                    )
                    .on_hover_text(i18n::tr(ui_lang, hint));
                });
            }
            lace = ui
                .button(i18n::tr(ui_lang, "Lace"))
                .on_hover_text(i18n::tr(
                    ui_lang,
                    "Set rows of eyelets down both edges and lace them, tied with the edges \
                     the gap apart; Reverse the B side turns its row round",
                ))
                .clicked();
        });
        if !lace {
            return;
        }
        let tool = &self.authoring.pin_tool.lacing;
        let mut b = self.authoring.ends[1].clone();
        b.reversed ^= self.authoring.reverse;
        let n =
            (1..)
                .find(|k| {
                    let id = format!("lacing_{k}");
                    !self.project.template.lacings.iter().any(|l| {
                        l.id == id || l.id == format!("{id}-1") || l.id == format!("{id}-2")
                    })
                })
                .unwrap_or(1);
        let edges = EdgeLacing {
            pattern: tool.pattern,
            pitch_m: tool.pitch_mm / 1000.,
            inset_m: tool.inset_mm / 1000.,
            margin_m: tool.margin_mm / 1000.,
            gap_m: tool.gap_mm / 1000.,
            stiffness: tool.stiffness,
            ..EdgeLacing::new(&format!("lacing_{n}"), self.authoring.ends[0].clone(), b)
        };
        if self.edit(authoring::Command::LaceEdges { edges }) {
            self.authoring.ends.clear();
            self.authoring.sewing = Default::default();
            self.status = i18n::tr(
                ui_lang,
                "Edges laced · the Grab tool's Lace mode tightens or lets out the cord",
            )
            .into();
        }
    }
}
