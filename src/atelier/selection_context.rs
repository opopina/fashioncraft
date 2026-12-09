//! What the property editor is about, as a chip at its top: derived each frame from the
//! authoring state and never saved (files keep panel and boundary ids, not this).
use super::*;

/// The most specific thing selected, with the names the chip shows.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum SelectionContext {
    /// No pieces yet.
    Empty,
    /// Pieces, nothing chosen.
    Garment {
        pieces: usize,
        seams: usize,
    },
    Panel {
        name: String,
    },
    Points {
        panel: String,
        count: usize,
    },
    Segment {
        panel: String,
        edge: String,
    },
    /// A Bézier handle being dragged.
    Handle {
        panel: String,
    },
    Seam {
        a: String,
        b: String,
    },
    InternalLine {
        panel: String,
        line: String,
    },
    /// A trim waiting to be placed.
    Trim {
        kind: String,
    },
    ComfortHotspot {
        label: String,
        kpa: f64,
    },
}

/// What [`derive`] reads, by name, so it can be tested without an editor.
#[derive(Default)]
pub(super) struct ContextInput<'a> {
    pub pieces: usize,
    pub seams: usize,
    pub panel: Option<&'a str>,
    pub points: usize,
    /// The chosen boundary: its piece's name, its own name and whether it is an internal line.
    pub edge: Option<(&'a str, &'a str, bool)>,
    pub handle: bool,
    /// The chosen seam's two sides, as piece names.
    pub seam: Option<(&'a str, &'a str)>,
    pub trim: Option<&'a str>,
    pub hotspot: Option<(&'a str, f64)>,
}

/// The most specific context wins: a hotspot, a handle in hand, a seam, points, a boundary,
/// a trim, a piece, then the garment.
pub(super) fn derive(input: &ContextInput<'_>) -> SelectionContext {
    let panel = input.panel.unwrap_or_default().to_owned();
    if let Some((label, kpa)) = input.hotspot {
        return SelectionContext::ComfortHotspot {
            label: label.to_owned(),
            kpa,
        };
    }
    if input.handle {
        return SelectionContext::Handle { panel };
    }
    if let Some((a, b)) = input.seam {
        return SelectionContext::Seam {
            a: a.to_owned(),
            b: b.to_owned(),
        };
    }
    if input.points > 0 && input.panel.is_some() {
        return SelectionContext::Points {
            panel,
            count: input.points,
        };
    }
    if let Some((owner, edge, internal)) = input.edge {
        return if internal {
            SelectionContext::InternalLine {
                panel: owner.to_owned(),
                line: edge.to_owned(),
            }
        } else {
            SelectionContext::Segment {
                panel: owner.to_owned(),
                edge: edge.to_owned(),
            }
        };
    }
    if let Some(kind) = input.trim {
        return SelectionContext::Trim {
            kind: kind.to_owned(),
        };
    }
    if input.panel.is_some() {
        return SelectionContext::Panel { name: panel };
    }
    if input.pieces == 0 {
        SelectionContext::Empty
    } else {
        SelectionContext::Garment {
            pieces: input.pieces,
            seams: input.seams,
        }
    }
}

impl SelectionContext {
    /// The chip's kind and its detail, in `lang`.
    pub(super) fn label(&self, lang: i18n::Language) -> (&'static str, String) {
        let t = |text| i18n::tr(lang, text);
        match self {
            Self::Empty => (t("New project"), t("No pieces yet").to_owned()),
            Self::Garment { pieces, seams } => (
                t("Garment"),
                format!(
                    "{pieces} {} · {seams} {}",
                    t(if *pieces == 1 { "piece" } else { "pieces" }),
                    t(if *seams == 1 { "seam" } else { "seams" })
                ),
            ),
            Self::Panel { name } => (t("Piece"), i18n::piece_display_name(lang, name)),
            Self::Points { panel, count } => (
                t("Points"),
                format!(
                    "{} · {count} {}",
                    i18n::piece_display_name(lang, panel),
                    t(if *count == 1 { "point" } else { "points" })
                ),
            ),
            Self::Segment { panel, edge } => (
                t("Segment"),
                format!("{} · {edge}", i18n::piece_display_name(lang, panel)),
            ),
            Self::Handle { panel } => (t("Bézier handle"), i18n::piece_display_name(lang, panel)),
            Self::Seam { a, b } => (
                t("Seam"),
                format!(
                    "{} ↔ {}",
                    i18n::piece_display_name(lang, a),
                    i18n::piece_display_name(lang, b)
                ),
            ),
            Self::InternalLine { panel, line } => (
                t("Internal line"),
                format!("{} · {line}", i18n::piece_display_name(lang, panel)),
            ),
            Self::Trim { kind } => (t("Trim"), kind.clone()),
            Self::ComfortHotspot { label, kpa } => {
                (t("Comfort hotspot"), format!("{label} · {kpa:.1} kPa"))
            }
        }
    }
}

/// The chip: the kind in FashionCraft's colour, the detail after it, cut with a tooltip
/// when the drawer is narrow.
pub(super) fn chip(ui: &mut egui::Ui, lang: i18n::Language, context: &SelectionContext) {
    let (kind, detail) = context.label(lang);
    let visuals = ui.visuals().clone();
    let full = format!("{kind} · {detail}");
    egui::Frame::new()
        .fill(workspace::accent_soft(&visuals))
        .stroke(Stroke::new(
            1.,
            workspace::accent(&visuals).gamma_multiply(0.45),
        ))
        .corner_radius(10)
        .inner_margin(egui::Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.set_max_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.;
                ui.label(
                    egui::RichText::new(kind)
                        .strong()
                        .size(11.5)
                        .color(workspace::sel_ink(&visuals)),
                );
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(detail)
                            .size(11.5)
                            .color(visuals.text_color()),
                    )
                    .truncate(),
                )
                .on_hover_text(full);
            });
        });
    super::demo::mark(ui.ctx(), "inspector.context", ui.min_rect());
    ui.add_space(2.);
}

impl Atelier {
    /// The property editor's context, from the current selection.
    pub(super) fn selection_context(&self) -> SelectionContext {
        let t = &self.project.template;
        let name_of = |id: &str| {
            t.panels
                .iter()
                .find(|p| p.id == id)
                .map(|p| p.name.as_str())
        };
        let panel = self.authoring.selected.as_deref().and_then(name_of);
        let edge = self.authoring.edge.as_ref().and_then(|e| {
            let owner = t.panels.iter().find(|p| p.id == e.panel)?;
            let name = e.edge.as_deref()?;
            let internal = owner
                .polygon
                .as_ref()
                .is_some_and(|poly| poly.lines.iter().any(|l| l.id == name));
            Some((owner.name.as_str(), name, internal))
        });
        let seam = self.authoring.selection.seam.as_ref().and_then(|id| {
            let s = t.seams.iter().find(|s| &s.id == id)?;
            Some((
                name_of(&s.a.panel).unwrap_or(s.a.panel.as_str()),
                name_of(&s.b.panel).unwrap_or(s.b.panel.as_str()),
            ))
        });
        let lang = self.prefs.language;
        let trim = self.authoring.trim_place.as_ref().map(|k| {
            use fashioncraft::garment::trims::TrimKind as K;
            i18n::tr(
                lang,
                match k {
                    K::Button { .. } => "Button",
                    K::Buttonhole { .. } => "Buttonhole",
                    K::Zipper { .. } => "Zipper",
                    K::Topstitch { .. } => "Topstitch",
                    K::Piping { .. } => "Piping",
                    K::Fray { .. } => "Fray",
                    K::Object { .. } => "Object",
                },
            )
        });
        let hotspot = self
            .prefs
            .garment_display
            .body_comfort
            .then_some(self.dock.comfort_pick.as_ref())
            .flatten()
            .map(|(label, kpa)| (label.as_str(), *kpa));
        let points = if self.authoring.board.selection_panel.as_deref()
            == self.authoring.selected.as_deref()
        {
            self.authoring.board.selection.len()
        } else {
            0
        };
        derive(&ContextInput {
            pieces: t.panels.len(),
            seams: t.seams.len(),
            panel,
            points,
            edge,
            handle: self.authoring.board.dragging_handle(),
            seam,
            trim,
            hotspot,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_most_specific_selection_names_the_inspector() {
        assert_eq!(derive(&ContextInput::default()), SelectionContext::Empty);
        let garment = ContextInput {
            pieces: 4,
            seams: 6,
            ..Default::default()
        };
        assert_eq!(
            derive(&garment),
            SelectionContext::Garment {
                pieces: 4,
                seams: 6
            }
        );
        let piece = ContextInput {
            panel: Some("Front"),
            ..garment
        };
        assert!(matches!(derive(&piece), SelectionContext::Panel { .. }));
        let edge = ContextInput {
            edge: Some(("Front", "armhole-left", false)),
            ..piece
        };
        assert!(matches!(derive(&edge), SelectionContext::Segment { .. }));
        let line = ContextInput {
            edge: Some(("Front", "dart-1", true)),
            panel: Some("Front"),
            ..Default::default()
        };
        assert!(matches!(
            derive(&line),
            SelectionContext::InternalLine { .. }
        ));
        let seam = ContextInput {
            seam: Some(("Front", "Back")),
            edge: Some(("Front", "side-left", false)),
            panel: Some("Front"),
            ..Default::default()
        };
        let seam_ctx = derive(&seam);
        assert_eq!(
            seam_ctx,
            SelectionContext::Seam {
                a: "Front".into(),
                b: "Back".into()
            }
        );
        assert_eq!(
            seam_ctx.label(i18n::Language::Spanish),
            ("Costura", "Delantero ↔ Espalda".to_owned())
        );
        let hot = ContextInput {
            hotspot: Some(("armhole", 5.4)),
            seam: Some(("Front", "Back")),
            ..Default::default()
        };
        let context = derive(&hot);
        assert!(matches!(context, SelectionContext::ComfortHotspot { .. }));
        let (kind, detail) = context.label(i18n::Language::Spanish);
        assert_eq!(kind, "Hotspot de confort");
        assert_eq!(detail, "armhole · 5.4 kPa");
        let (kind, _) = SelectionContext::Empty.label(i18n::Language::Spanish);
        assert_eq!(kind, "Nuevo proyecto");
    }
}
