//! The first minute on an empty project: a welcome card on the 2D board with four one-click
//! starts (draft a base pattern, ask the Assistant, import a pattern, choose an avatar) and
//! the Pen and Rectangle tools, and, in the 3D view, a pill with the avatar's measurements so
//! the body is known from the first second. Both go as soon as the first piece exists.
use super::commands::CommandId;
use super::*;

/// What the welcome card asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum WelcomeAction {
    DraftTshirt,
    DraftSkirt,
    DraftTrousers,
    AskAssistant,
    ImportDxf,
    ImportSvg,
    ChooseAvatar,
    Pen,
    Rectangle,
    Dismiss,
}

/// The four starts: icon, title, hint and what a click does.
pub(super) const STARTS: [(icons::Icon, &str, &str, WelcomeAction); 4] = [
    (
        icons::Icon::Garment,
        "Draft base pattern",
        "A T-shirt, skirt or trousers made to the avatar",
        WelcomeAction::DraftTshirt,
    ),
    (
        icons::Icon::Wave,
        "Ask Vicu",
        "Describe a garment or paste a photo",
        WelcomeAction::AskAssistant,
    ),
    (
        icons::Icon::Export,
        "Import DXF / SVG",
        "Bring in pattern outlines at their real size",
        WelcomeAction::ImportDxf,
    ),
    (
        icons::Icon::Avatar,
        "Choose or create avatar",
        "Ready-made bodies, or one from measurements",
        WelcomeAction::ChooseAvatar,
    ),
];

/// One start: an icon, a title and a quiet hint in a card that lights up under the pointer.
fn start_card(
    ui: &mut egui::Ui,
    icon: icons::Icon,
    title: &str,
    hint: &str,
    width: f32,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 58.), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let visuals = ui.visuals();
        let hot = response.hovered() || response.has_focus();
        ui.painter().rect(
            rect,
            6.,
            if hot {
                workspace::accent_soft(visuals)
            } else {
                visuals.extreme_bg_color
            },
            Stroke::new(
                1.,
                if hot {
                    workspace::accent(visuals)
                } else {
                    visuals.widgets.noninteractive.bg_stroke.color
                },
            ),
            egui::StrokeKind::Inside,
        );
        let ink = if hot {
            workspace::accent(visuals)
        } else {
            visuals.text_color()
        };
        icons::glyph(
            ui.painter(),
            egui::Rect::from_center_size(
                egui::pos2(rect.left() + 22., rect.center().y),
                Vec2::splat(20.),
            ),
            icon,
            ink,
            1.5,
        );
        let room = rect.width() - 50.;
        let galley = |text: &str, size: f32, color: Color32| {
            let mut job = egui::text::LayoutJob::single_section(
                text.to_owned(),
                egui::TextFormat::simple(egui::FontId::proportional(size), color),
            );
            job.wrap = egui::text::TextWrapping::truncate_at_width(room);
            ui.painter().layout_job(job)
        };
        let title = galley(title, 13., visuals.strong_text_color());
        let hint = galley(hint, 11., visuals.weak_text_color());
        let top = rect.center().y - (title.size().y + hint.size().y + 2.) * 0.5;
        let x = rect.left() + 42.;
        let title_h = title.size().y;
        ui.painter()
            .galley(egui::pos2(x, top), title, visuals.strong_text_color());
        ui.painter().galley(
            egui::pos2(x, top + title_h + 2.),
            hint,
            visuals.weak_text_color(),
        );
    }
    response.on_hover_text(hint)
}

impl Atelier {
    /// The welcome card over the empty board, centred in `rect`.
    pub(super) fn welcome_card(&mut self, ctx: &egui::Context, rect: egui::Rect) {
        let lang = self.prefs.language;
        let t = |text| i18n::tr(lang, text);
        let pen_keys = self.tool_keys(CommandId::ToolDraw);
        let rect_keys = self.tool_keys(CommandId::ToolRectangle);
        let width = (rect.width() - 48.).clamp(260., 520.);
        let columns = if width >= 440. { 2 } else { 1 };
        let card_w = (width - 24. - 8. * (columns as f32 - 1.)) / columns as f32;
        let mut action = None;
        egui::Area::new(egui::Id::new("board.welcome"))
            .order(egui::Order::Middle)
            .fixed_pos(rect.center())
            .pivot(egui::Align2::CENTER_CENTER)
            .constrain_to(rect.shrink(8.))
            .show(ctx, |ui| {
                let visuals = ui.visuals().clone();
                egui::Frame::new()
                    .fill(visuals.window_fill)
                    .stroke(Stroke::new(
                        1.,
                        visuals.widgets.noninteractive.bg_stroke.color,
                    ))
                    .corner_radius(10)
                    .inner_margin(egui::Margin::same(12))
                    .shadow(visuals.popup_shadow)
                    .show(ui, |ui| {
                        ui.set_width(width - 24.);
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(t("Start a pattern"))
                                    .size(15.)
                                    .strong()
                                    .color(visuals.strong_text_color()),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.small_button("×").on_hover_text(t("Close")).clicked() {
                                        action = Some(WelcomeAction::Dismiss);
                                    }
                                },
                            );
                        });
                        ui.label(
                            egui::RichText::new(t("Pick a start; everything can be undone."))
                                .size(11.5)
                                .color(visuals.weak_text_color()),
                        );
                        ui.add_space(6.);
                        egui::Grid::new("board.welcome.grid")
                            .num_columns(columns)
                            .spacing(Vec2::splat(8.))
                            .show(ui, |ui| {
                                for (k, (icon, title, hint, act)) in STARTS.iter().enumerate() {
                                    let card = start_card(ui, *icon, t(title), t(hint), card_w);
                                    super::demo::mark(
                                        ui.ctx(),
                                        format_args!("welcome.{k}"),
                                        card.rect,
                                    );
                                    if *act == WelcomeAction::DraftTshirt {
                                        let card = card.on_hover_text(t(
                                            "Right-click for the skirt or the trousers",
                                        ));
                                        card.context_menu(|ui| {
                                            for (label, act) in [
                                                ("T-shirt", WelcomeAction::DraftTshirt),
                                                ("Skirt", WelcomeAction::DraftSkirt),
                                                ("Trousers", WelcomeAction::DraftTrousers),
                                            ] {
                                                if ui.button(t(label)).clicked() {
                                                    action = Some(act);
                                                    ui.close();
                                                }
                                            }
                                        });
                                        if card.clicked() {
                                            action = Some(*act);
                                        }
                                    } else if card.clicked() {
                                        action = Some(*act);
                                    }
                                    if (k + 1) % columns == 0 {
                                        ui.end_row();
                                    }
                                }
                            });
                        ui.add_space(6.);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                egui::RichText::new(t("Or draw by hand:"))
                                    .size(11.5)
                                    .color(visuals.weak_text_color()),
                            );
                            let key = |keys: &str| {
                                if keys.is_empty() {
                                    String::new()
                                } else {
                                    format!(" ({keys})")
                                }
                            };
                            if ui
                                .small_button(format!("{}{}", t("Pen"), key(&pen_keys)))
                                .on_hover_text(t("Pen: click for corners, drag for curves"))
                                .clicked()
                            {
                                action = Some(WelcomeAction::Pen);
                            }
                            if ui
                                .small_button(format!("{}{}", t("Rectangle"), key(&rect_keys)))
                                .on_hover_text(t("Rectangle: drag between two opposite corners"))
                                .clicked()
                            {
                                action = Some(WelcomeAction::Rectangle);
                            }
                            if ui
                                .small_button(t("SVG…"))
                                .on_hover_text(t("Import an SVG pattern"))
                                .clicked()
                            {
                                action = Some(WelcomeAction::ImportSvg);
                            }
                        });
                    });
            });
        if let Some(action) = action {
            self.welcome_action(ctx, action);
        }
    }

    fn welcome_action(&mut self, ctx: &egui::Context, action: WelcomeAction) {
        let command = match action {
            WelcomeAction::DraftTshirt => CommandId::DraftTshirt,
            WelcomeAction::DraftSkirt => CommandId::DraftSkirt,
            WelcomeAction::DraftTrousers => CommandId::DraftTrousers,
            WelcomeAction::ImportDxf => CommandId::ImportDxf,
            WelcomeAction::ImportSvg => CommandId::ImportSvg,
            WelcomeAction::ChooseAvatar => CommandId::OpenAvatarLibrary,
            WelcomeAction::Pen => CommandId::ToolDraw,
            WelcomeAction::Rectangle => CommandId::ToolRectangle,
            WelcomeAction::Dismiss => {
                self.authoring.welcome_dismissed = true;
                return;
            }
            WelcomeAction::AskAssistant => {
                self.dock_focus(dock::PanelId::Assistant);
                return;
            }
        };
        self.invoke_command(command, ctx);
    }

    /// The avatar's measurements as a pill at the bottom of the 3D view of an empty project,
    /// with a button to change the avatar.
    pub(super) fn avatar_pill(&mut self, ctx: &egui::Context, pane: egui::Rect) {
        if !self.project.template.panels.is_empty() || self.project.avatar_removed {
            return;
        }
        let lang = self.prefs.language;
        let t = |text| i18n::tr(lang, text);
        let path = self.project.avatar_path.clone();
        if self.dock.avatar_summary.as_ref().map(|(p, _)| p) != Some(&path) {
            let cm = avatar_shape_ui::summary_cm(&path);
            self.dock.avatar_summary = Some((path.clone(), cm));
        }
        let name = path
            .file_stem()
            .map_or_else(|| "avatar".to_owned(), |s| s.to_string_lossy().into_owned());
        let text = match self.dock.avatar_summary.as_ref().and_then(|(_, cm)| *cm) {
            Some(cm) => format!(
                "{} · {name} · {:.0} cm · {} {:.0} · {} {:.0} · {} {:.0}",
                t("Avatar"),
                cm[0],
                t("Bust"),
                cm[1],
                t("Waist"),
                cm[2],
                t("Hip"),
                cm[3]
            ),
            None => format!("{} · {name}", t("Avatar")),
        };
        let mut change = false;
        egui::Area::new(egui::Id::new("garment.avatar-pill"))
            .order(egui::Order::Middle)
            .pivot(egui::Align2::CENTER_BOTTOM)
            .fixed_pos(pane.center_bottom() - Vec2::new(0., 14.))
            .constrain_to(pane.shrink(6.))
            .show(ctx, |ui| {
                let visuals = ui.visuals().clone();
                egui::Frame::new()
                    .fill(visuals.window_fill.gamma_multiply(0.92))
                    .stroke(Stroke::new(
                        1.,
                        visuals.widgets.noninteractive.bg_stroke.color,
                    ))
                    .corner_radius(12)
                    .inner_margin(egui::Margin::symmetric(10, 4))
                    .show(ui, |ui| {
                        ui.set_max_width((pane.width() - 40.).max(160.));
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::Label::new(egui::RichText::new(&text).size(11.5)).truncate(),
                            )
                            .on_hover_text(&text);
                            change = ui
                                .small_button(t("Change"))
                                .on_hover_text(t("Ready-made bodies, or one from measurements"))
                                .clicked();
                        });
                    });
            });
        if change {
            self.invoke_command(CommandId::OpenAvatarLibrary, ctx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every start and every word of the card has its Spanish.
    #[test]
    fn welcome_card_speaks_spanish() {
        for (_, title, hint, _) in STARTS {
            assert_ne!(i18n::tr(i18n::Language::Spanish, title), title, "{title}");
            assert_ne!(i18n::tr(i18n::Language::Spanish, hint), hint, "{hint}");
        }
        for text in [
            "Pick a start; everything can be undone.",
            "Or draw by hand:",
            "Right-click for the skirt or the trousers",
            "Import an SVG pattern",
        ] {
            assert_ne!(i18n::tr(i18n::Language::Spanish, text), text, "{text}");
        }
    }
}
