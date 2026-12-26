//! The French-curve tool UI: a dockable/floating palette of the Wichmann set, plus the state for
//! positioning a curve on the board and tracing a section of it (the on-board drawing and commit
//! live in `board.rs`). Presentation only — geometry commits through authoring `Command`s.
use super::*;
use fashioncraft::garment::french_curve::{self, Placement};

/// Palette + in-progress placement state for the French-curve tool.
#[derive(Default)]
pub(super) struct FrenchCurvesUi {
    pub open: bool,
    /// The curve being positioned on the board, if any.
    pub placing: Option<Placing>,
}

/// A French curve laid on the board, being positioned and traced.
pub(super) struct Placing {
    /// Index into `french_curve::library()`.
    pub template: usize,
    /// Which contour (0 = outer silhouette, 1.. = cutouts) is active for tracing.
    pub contour: usize,
    pub placement: Placement,
    /// The two arc-length ends (0..=1) of the section being traced, each set by a board click.
    pub section: [Option<f64>; 2],
}

impl Placing {
    fn new(template: usize) -> Self {
        Placing {
            template,
            contour: 0,
            placement: Placement {
                scale: 0.2,
                ..Default::default()
            },
            section: [None, None],
        }
    }
    /// Both section ends chosen, as an ordered `(s0, s1)` window.
    pub fn section_window(&self) -> Option<(f64, f64)> {
        match (self.section[0], self.section[1]) {
            (Some(a), Some(b)) if (a - b).abs() > 1e-3 => Some((a.min(b), a.max(b))),
            _ => None,
        }
    }
}

impl Atelier {
    /// The French curves panel of the dock: the Wichmann set as a grid of thumbnails, plus the
    /// controls for the curve currently laid on the board.
    pub(super) fn french_curves_panel(&mut self, ui: &mut egui::Ui) {
        let lang = self.prefs.language;
        let lib = french_curve::library();
        ui.small(i18n::tr(
            lang,
            "Pick a curve, drop it on the board, trace a section.",
        ));
        ui.separator();

        let active = self
            .authoring
            .french_curves
            .placing
            .as_ref()
            .map(|p| p.template);
        let mut pick: Option<usize> = None;
        egui::Grid::new("french_curves.grid")
            .spacing([6., 6.])
            .show(ui, |ui| {
                for (i, fc) in lib.iter().enumerate() {
                    if fc_thumbnail(ui, fc, active == Some(i)).clicked() {
                        pick = Some(i);
                    }
                    if (i + 1) % 3 == 0 {
                        ui.end_row();
                    }
                }
            });
        if let Some(i) = pick {
            let mut placing = Placing::new(i);
            // Drop it over the selected piece (if any) so it lands in view.
            if let Some(sel) = self.authoring.selected.clone()
                && let Some(idx) = self
                    .project
                    .template
                    .panels
                    .iter()
                    .position(|p| p.id == sel)
            {
                placing.placement.origin =
                    fashioncraft::authoring::layout(&self.project.template, idx);
            }
            self.authoring.french_curves.placing = Some(placing);
            self.authoring.tool = Tool::FrenchCurve;
        }

        let mut commit = false;
        let mut close = false;
        if let Some(pl) = self.authoring.french_curves.placing.as_mut() {
            ui.separator();
            ui.label(format!("Placing: {}", lib[pl.template].name));
            ui.checkbox(
                &mut pl.placement.flip,
                i18n::tr(lang, "Flip (turn the stencil over)"),
            );
            ui.add(
                egui::Slider::new(&mut pl.placement.scale, 0.02..=1.5)
                    .text(i18n::tr(lang, "Size (m)")),
            );
            let mut deg = pl.placement.angle.to_degrees() as f32;
            if ui
                .add(egui::Slider::new(&mut deg, -180.0..=180.0).text(i18n::tr(lang, "Angle")))
                .changed()
            {
                pl.placement.angle = (deg as f64).to_radians();
            }
            let contours = lib[pl.template].contours.len();
            if contours > 1 {
                ui.horizontal(|ui| {
                    ui.label(i18n::tr(lang, "Edge:"));
                    for c in 0..contours {
                        let label = if c == 0 {
                            i18n::tr(lang, "Outer edge").to_string()
                        } else {
                            format!("{} {c}", i18n::tr(lang, "Cutout"))
                        };
                        if ui.selectable_label(pl.contour == c, label).clicked() {
                            pl.contour = c;
                        }
                    }
                });
            }
            ui.small(i18n::tr(
                lang,
                "Drag on the board to move it. Click two points on the curve for a section.",
            ));
            ui.horizontal(|ui| {
                if pl.section_window().is_some()
                    && ui
                        .button(i18n::tr(lang, "Trace to internal line"))
                        .clicked()
                {
                    commit = true;
                }
                if pl.section.iter().any(|s| s.is_some())
                    && ui.button(i18n::tr(lang, "Clear section")).clicked()
                {
                    pl.section = [None, None];
                }
                if ui.button(i18n::tr(lang, "Done")).clicked() {
                    close = true;
                }
            });
        }
        if commit {
            self.commit_french_curve_trace();
        } else if close {
            self.authoring.french_curves.placing = None;
            self.authoring.tool = Tool::Edit;
        }
    }

    /// Commit the traced section as an internal design line on the selected piece: sample the
    /// board-space cubic into points with Catmull–Rom tangents, convert to panel-local coordinates,
    /// and emit `Command::InternalLine`.
    pub(super) fn commit_french_curve_trace(&mut self) {
        let Some((template, contour, placement, window)) =
            self.authoring.french_curves.placing.as_ref().and_then(|p| {
                p.section_window()
                    .map(|w| (p.template, p.contour, p.placement, w))
            })
        else {
            return;
        };
        let fc = &french_curve::library()[template];
        // The committed line is a piecewise cubic fitted to the stencil edge: smooth within each of
        // the implement's arcs, with a sharp break where two arcs meet — not a single stiff cubic
        // that cuts across the shape, nor a faceted polyline.
        let Some((arc_pts, arc_tans)) = fc.trace_spline(&placement, contour, window.0, window.1)
        else {
            return;
        };
        if arc_pts.len() < 2 {
            return;
        }
        let Some(panel_id) = self.authoring.selected.clone() else {
            self.authoring.error = Some(i18n::tr_ui("Select a piece to trace onto").into());
            return;
        };
        let Some(i) = self
            .project
            .template
            .panels
            .iter()
            .position(|p| p.id == panel_id)
        else {
            return;
        };
        let origin = fashioncraft::authoring::layout(&self.project.template, i);
        let angle = self.project.template.panels[i].layout_rotation_degrees;
        let points: Vec<_> = arc_pts
            .iter()
            .map(|p| fashioncraft::authoring::rotate_2d(*p - origin, -angle))
            .collect();
        let tangents: Vec<_> = arc_tans
            .iter()
            .map(|t| fashioncraft::authoring::rotate_2d(*t, -angle))
            .collect();
        if self.edit(fashioncraft::authoring::Command::InternalLine {
            panel: panel_id,
            points,
            tangents,
        }) {
            self.authoring.french_curves.placing = None;
            self.set_authoring_tool(Tool::Edit, false);
        }
    }
}

/// Draw one French-curve template as a small clickable thumbnail (outer silhouette + cutouts).
fn fc_thumbnail(
    ui: &mut egui::Ui,
    fc: &french_curve::FrenchCurve,
    selected: bool,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(74., 74.), egui::Sense::click());
    let painter = ui.painter_at(rect);
    let bg = if selected {
        ui.visuals().selection.bg_fill
    } else {
        ui.visuals().faint_bg_color
    };
    painter.rect_filled(rect, 4., bg);
    let mut lo = glam::DVec2::splat(f64::INFINITY);
    let mut hi = glam::DVec2::splat(f64::NEG_INFINITY);
    for p in fc.contours.iter().flatten() {
        lo = lo.min(*p);
        hi = hi.max(*p);
    }
    if !lo.is_finite() || !hi.is_finite() {
        return resp;
    }
    let span = (hi - lo).max(glam::DVec2::splat(1e-6));
    let scale = ((rect.width() - 12.) as f64 / span.x).min((rect.height() - 12.) as f64 / span.y);
    let center = (lo + hi) * 0.5;
    let color = ui.visuals().strong_text_color();
    for (ci, contour) in fc.contours.iter().enumerate() {
        let mut pts: Vec<egui::Pos2> = contour
            .iter()
            .map(|p| {
                let d = (*p - center) * scale;
                rect.center() + egui::vec2(d.x as f32, -d.y as f32) // y-up local → y-down screen
            })
            .collect();
        if !pts.is_empty() {
            pts.push(pts[0]);
        }
        let w = if ci == 0 { 1.6 } else { 1.0 };
        painter.add(egui::Shape::line(pts, egui::Stroke::new(w, color)));
    }
    resp
}
