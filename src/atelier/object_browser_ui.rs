//! Object browser: everything in the scene in one tree. The avatar with its pose, animation
//! and props; the garment's pieces with their fabric and state; the fabrics with how many
//! pieces use them; and the seams, trims, graphics, holds and archived pieces. Picking a piece
//! selects it in both views; picking a fabric selects the pieces cut from it and shows the
//! fabric in the inspector.
use super::*;
use fashioncraft::garment::trims::TrimKind;

#[derive(Default)]
pub(super) struct ObjectBrowserUi {
    pub open: bool,
}

enum Pick {
    Piece(String),
    Fabric(String),
}

/// A click in the Avatar tab.
enum AvatarPick {
    Body,
    Scene,
    Library,
}

/// One row of the piece list: its name, fabric and anything unusual about its state.
fn piece_row(
    t: &fashioncraft::garment::GarmentTemplate,
    p: &fashioncraft::garment::template::Panel,
    ui_lang: i18n::Language,
) -> String {
    let fabric = t.fabrics.iter().find(|f| f.id == p.fabric).map_or_else(
        || p.fabric.clone(),
        |f| i18n::fabric_display_name(ui_lang, &f.name),
    );
    let piece = i18n::piece_display_name(ui_lang, &p.name);
    let mut row = format!("{piece} · {fabric}");
    let mut flag = |on: bool, text: &'static str| {
        if on {
            row.push_str(" · ");
            row.push_str(i18n::tr(ui_lang, text));
        }
    };
    flag(t.frozen_panels.iter().any(|f| f.panel == p.id), "frozen");
    flag(
        t.deactivated_panels.iter().any(|d| d.panel == p.id),
        "deactivated",
    );
    flag(
        t.solidified_panels.iter().any(|s| s.panel == p.id),
        "solidified",
    );
    flag(t.strengthened_panels.contains(&p.id), "strengthened");
    flag(t.locked_panels.contains(&p.id), "locked in 2D");
    flag(t.flipped_panels.contains(&p.id), "flipped");
    if let Some(layer) = t.panel_layers.get(&p.id).filter(|l| **l > 0) {
        row.push_str(&format!(" · {} {layer}", i18n::tr(ui_lang, "layer")));
    }
    row
}

/// One piece in the pieces list: a thumbnail of its real outline, its name and fabric, and how
/// many to cut with a short note (on fold, pair). An amber dot marks a piece with a seam whose
/// sides differ in length.
fn piece_list_row(
    ui: &mut egui::Ui,
    outline: &[glam::DVec2],
    name: &str,
    fabric: &str,
    (count, note): (&str, Option<&str>),
    warn: bool,
    chosen: bool,
) -> egui::Response {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 40.), egui::Sense::click());
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let visuals = ui.visuals();
    let accent = super::board_display::FUCHSIA;
    let fill = if chosen {
        accent.gamma_multiply(0.14)
    } else if response.hovered() {
        visuals.widgets.hovered.bg_fill
    } else {
        Color32::TRANSPARENT
    };
    let painter = ui.painter();
    painter.rect_filled(rect, 3., fill);
    // The thumbnail, on the sunken board tone.
    let frame = egui::Rect::from_min_size(rect.left_top() + Vec2::new(6., 4.), Vec2::new(26., 32.));
    painter.rect_filled(frame, 3., visuals.extreme_bg_color);
    let inner = frame.shrink(4.);
    let thumb = super::board_display::thumbnail(
        outline,
        [
            glam::DVec2::new(f64::from(inner.min.x), f64::from(inner.min.y)),
            glam::DVec2::new(f64::from(inner.max.x), f64::from(inner.max.y)),
        ],
    );
    if thumb.len() >= 3 {
        let ink = if chosen {
            super::board_display::FUCHSIA_INK
        } else {
            visuals.text_color().gamma_multiply(0.8)
        };
        painter.add(egui::Shape::closed_line(
            thumb
                .iter()
                .map(|p| egui::pos2(p.x as f32, p.y as f32))
                .collect(),
            Stroke::new(1.2, ink),
        ));
    }
    // Count and note on the right.
    let mut right = rect.right() - 8.;
    if let Some(note) = note {
        let galley = painter.layout_no_wrap(
            note.to_owned(),
            egui::FontId::proportional(10.5),
            visuals.text_color(),
        );
        let badge = egui::Rect::from_min_size(
            egui::pos2(right - galley.size().x - 10., rect.center().y - 9.),
            Vec2::new(galley.size().x + 10., 18.),
        );
        painter.rect_filled(badge, 3., visuals.widgets.inactive.bg_fill);
        painter.galley(
            badge.center() - galley.size() * 0.5,
            galley,
            visuals.text_color(),
        );
        right = badge.left() - 6.;
    }
    let count = painter.layout_no_wrap(
        count.to_owned(),
        egui::FontId::monospace(12.5),
        visuals.strong_text_color(),
    );
    let count_at = egui::pos2(
        right - count.size().x,
        rect.center().y - count.size().y * 0.5,
    );
    right = count_at.x - 6.;
    painter.galley(count_at, count, visuals.strong_text_color());
    if warn {
        painter.circle_filled(
            egui::pos2(right - 3.5, rect.center().y),
            3.5,
            super::workspace::warn_ink(visuals),
        );
        right -= 13.;
    }
    // Name over fabric, truncated to the room left.
    let x = frame.right() + 10.;
    let room = (right - x).max(20.);
    let ink = if chosen {
        super::workspace::sel_ink(visuals)
    } else {
        visuals.text_color()
    };
    let line = |text: &str, size: f32, color: Color32| {
        egui::WidgetText::from(egui::RichText::new(text).size(size).color(color)).into_galley(
            ui,
            Some(egui::TextWrapMode::Truncate),
            room,
            egui::TextStyle::Body,
        )
    };
    let title = line(name, 13., ink);
    let sub = line(fabric, 11.5, visuals.weak_text_color());
    let top = rect.center().y - (title.size().y + sub.size().y) * 0.5;
    let sub_y = top + title.size().y;
    ui.painter().galley(egui::pos2(x, top), title, ink);
    ui.painter()
        .galley(egui::pos2(x, sub_y), sub, ui.visuals().weak_text_color());
    response
}

fn trim_kind(kind: &TrimKind) -> &'static str {
    match kind {
        TrimKind::Button { .. } => "Button",
        TrimKind::Buttonhole { .. } => "Buttonhole",
        TrimKind::Zipper { .. } => "Zipper",
        TrimKind::Topstitch { .. } => "Topstitch",
        TrimKind::Piping { .. } => "Piping",
        TrimKind::Fray { .. } => "Fray",
        TrimKind::Object { .. } => "Object",
    }
}

/// What the docked object browser lists.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
enum BrowserTab {
    #[default]
    Pieces,
    Fabrics,
    Trims,
    Graphics,
    Avatar,
}

/// A fabric's colour as its swatch shows it: its custom colour, else undyed cloth.
pub(super) fn fabric_swatch(
    t: &fashioncraft::garment::GarmentTemplate,
    fabric: &str,
) -> egui::Color32 {
    t.fabric_appearance
        .get(fabric)
        .map(|a| egui::Color32::from_rgb(a.color_srgb[0], a.color_srgb[1], a.color_srgb[2]))
        .unwrap_or(egui::Color32::from_rgb(0xe9, 0xe5, 0xdc))
}

impl Atelier {
    /// The object browser docked at the top of the properties panel, as desktop cloth tools
    /// have it: icon tabs for the pieces, fabrics, trims, graphics and the avatar, each a
    /// compact list. Picking a piece selects it in both views; picking a fabric selects the
    /// pieces cut from it and opens its properties.
    pub(super) fn object_browser(&mut self, ui: &mut egui::Ui) {
        let ui_lang = self.prefs.language;
        let tab_id = egui::Id::new("object-browser-tab");
        let mut tab: BrowserTab = ui.data(|d| d.get_temp(tab_id)).unwrap_or_default();
        let tabs = [
            (BrowserTab::Pieces, icons::Icon::Piece, "Pieces"),
            (BrowserTab::Fabrics, icons::Icon::Fabric, "Fabrics"),
            (BrowserTab::Trims, icons::Icon::Button, "Trims"),
            (BrowserTab::Graphics, icons::Icon::Graphic, "Graphics"),
            (BrowserTab::Avatar, icons::Icon::Avatar, "Avatar"),
        ];
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.;
            let width = (ui.available_width() / tabs.len() as f32).max(28.);
            for (value, icon, label) in tabs {
                super::workspace::icon_tab(
                    ui,
                    &mut tab,
                    value,
                    icon,
                    i18n::tr(ui_lang, label),
                    width,
                );
            }
        });
        ui.data_mut(|d| d.insert_temp(tab_id, tab));
        ui.separator();
        let t = &self.project.template;
        let count = match tab {
            BrowserTab::Pieces => t.panels.len(),
            BrowserTab::Fabrics => t.fabrics.len(),
            BrowserTab::Trims => t.trims.len(),
            BrowserTab::Graphics => t.graphics.len(),
            BrowserTab::Avatar => 1 + self.project.scene_objects.len(),
        };
        let title = tabs
            .iter()
            .find(|(v, ..)| *v == tab)
            .map_or("", |(.., l)| l);
        let lengths = fashioncraft::garment::grading::apply::seam_lengths(t);
        ui.horizontal(|ui| {
            ui.add_space(4.);
            ui.label(egui::RichText::new(i18n::tr(ui_lang, title)).strong());
            ui.label(egui::RichText::new(count.to_string()).weak());
            if tab == BrowserTab::Pieces {
                // How many pieces the cutting list asks for in all.
                let to_cut: u32 = t
                    .panels
                    .iter()
                    .map(|p| p.cutting.right + p.cutting.left)
                    .sum();
                ui.label(
                    egui::RichText::new(format!("· {to_cut} {}", i18n::tr(ui_lang, "to cut")))
                        .weak(),
                );
            }
        });
        let selected = self.selected_panels();
        let piece_name = |id: &str| {
            t.panels.iter().find(|p| p.id == id).map_or_else(
                || id.to_string(),
                |p| i18n::piece_display_name(ui_lang, &p.name),
            )
        };
        let mut pick = None;
        let rename_state_id = egui::Id::new("browser-rename-piece");
        let raw_renaming = ui.data(|d| d.get_temp::<(String, String)>(rename_state_id));
        let mut renaming: Option<(String, String)> = raw_renaming
            .as_ref()
            .filter(|(id, _)| t.panels.iter().any(|p| &p.id == id))
            .cloned();
        let mut rename_commit: Option<(String, String)> = None;
        let mut rename_changed = raw_renaming.is_some() && renaming.is_none();
        // The fabric last picked in the Fabrics tab: what Copy and Assign act on.
        let fabric_id = egui::Id::new("object-browser-fabric");
        let current_fabric: Option<String> = ui
            .data(|d| d.get_temp::<String>(fabric_id))
            .filter(|id| t.fabrics.iter().any(|f| &f.id == id));
        let mut chose_fabric = None;
        let mut avatar_pick: Option<AvatarPick> = None;
        let avatar_open = self.authoring.pose.open || self.authoring.avatar_shape.open;
        egui::ScrollArea::vertical()
            .id_salt(("object-browser-list", tab))
            .max_height(if tab == BrowserTab::Pieces {
                204.
            } else {
                156.
            })
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 1.;
                match tab {
                    BrowserTab::Pieces => {
                        for p in &t.panels {
                            if renaming.as_ref().is_some_and(|(id, _)| id == &p.id) {
                                let mut draft = renaming.as_ref().unwrap().1.clone();
                                let edit_id =
                                    ui.make_persistent_id(("browser-rename-input", &p.id));
                                let resp = ui.add(
                                    egui::TextEdit::singleline(&mut draft)
                                        .id(edit_id)
                                        .char_limit(80)
                                        .desired_width(ui.available_width()),
                                );
                                if !resp.has_focus() && !resp.lost_focus() {
                                    resp.request_focus();
                                }
                                let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
                                let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                                if escape {
                                    renaming = None;
                                    rename_changed = true;
                                } else if enter || resp.lost_focus() {
                                    let trimmed = draft.trim().to_owned();
                                    if !trimmed.is_empty() && trimmed != p.name {
                                        rename_commit = Some((p.id.clone(), trimmed));
                                    }
                                    renaming = None;
                                    rename_changed = true;
                                } else {
                                    renaming = Some((p.id.clone(), draft));
                                    rename_changed = true;
                                }
                                continue;
                            }
                            let fabric = t.fabrics.iter().find(|f| f.id == p.fabric).map_or_else(
                                || p.fabric.clone(),
                                |f| i18n::fabric_display_name(ui_lang, &f.name),
                            );
                            let piece = i18n::piece_display_name(ui_lang, &p.name);
                            let outline = p
                                .polygon
                                .as_ref()
                                .and_then(|poly| poly.outer_points().ok())
                                .unwrap_or_else(|| {
                                    let (w, h) = (p.pattern.width, p.pattern.height);
                                    vec![
                                        glam::DVec2::ZERO,
                                        glam::DVec2::new(w, 0.),
                                        glam::DVec2::new(w, h),
                                        glam::DVec2::new(0., h),
                                    ]
                                });
                            let (count, note) = super::board_display::cut_badge(
                                ui_lang,
                                &p.cutting,
                                p.fold_line().is_some(),
                            );
                            let warn = t.seams.iter().any(|s| {
                                s.references().any(|r| r.panel == p.id)
                                    && lengths.get(&s.id).is_some_and(|l| {
                                        super::board_display::seam_mismatched(*l, s.allow_ease)
                                    })
                            });
                            let row = piece_list_row(
                                ui,
                                &outline,
                                &piece,
                                &fabric,
                                (&count, note),
                                warn,
                                selected.contains(&p.id),
                            )
                            .on_hover_text(piece_row(t, p, ui_lang));
                            if row.clicked() {
                                pick = Some(Pick::Piece(p.id.clone()));
                            }
                            row.context_menu(|ui| {
                                if ui.button(i18n::tr(ui_lang, "Rename…")).clicked() {
                                    renaming = Some((p.id.clone(), p.name.clone()));
                                    rename_changed = true;
                                    ui.close();
                                }
                            });
                        }
                    }
                    BrowserTab::Fabrics => {
                        for f in &t.fabrics {
                            let used = t.panels.iter().filter(|p| p.fabric == f.id).count();
                            let chosen = current_fabric.as_deref() == Some(f.id.as_str())
                                || (used > 0
                                    && t.panels
                                        .iter()
                                        .filter(|p| p.fabric == f.id)
                                        .all(|p| selected.contains(&p.id)));
                            let fabric_label = i18n::fabric_display_name(ui_lang, &f.name);
                            let row = super::workspace::list_row(
                                ui,
                                Some(fabric_swatch(t, &f.id)),
                                &fabric_label,
                                &format!("{used} {}", i18n::tr(ui_lang, "pieces")),
                                chosen,
                            )
                            .on_hover_text(i18n::tr(
                                ui_lang,
                                "Select the pieces cut from this fabric",
                            ));
                            if row.clicked() {
                                chose_fabric = Some(f.id.clone());
                                if used > 0 {
                                    pick = Some(Pick::Fabric(f.id.clone()));
                                }
                            }
                        }
                    }
                    BrowserTab::Trims => {
                        if t.trims.is_empty() {
                            ui.small(i18n::tr(
                                ui_lang,
                                "No trims yet: add them from the 2D tool row.",
                            ));
                        }
                        for trim in &t.trims {
                            let row = super::workspace::list_row(
                                ui,
                                None,
                                i18n::tr(ui_lang, trim_kind(&trim.kind)),
                                &piece_name(&trim.panel_id),
                                false,
                            );
                            if row.clicked() {
                                pick = Some(Pick::Piece(trim.panel_id.clone()));
                            }
                        }
                    }
                    BrowserTab::Graphics => {
                        if t.graphics.is_empty() {
                            ui.small(i18n::tr(ui_lang, "No graphics yet."));
                        }
                        for g in &t.graphics {
                            let row = super::workspace::list_row(
                                ui,
                                None,
                                &g.asset_id,
                                &piece_name(&g.panel_id),
                                false,
                            );
                            if row.clicked() {
                                pick = Some(Pick::Piece(g.panel_id.clone()));
                            }
                        }
                    }
                    BrowserTab::Avatar => {
                        let avatar = self
                            .project
                            .avatar_path
                            .file_stem()
                            .map_or("avatar".into(), |s| s.to_string_lossy());
                        let posed = self
                            .project
                            .avatar_pose
                            .as_ref()
                            .is_some_and(|p| !p.pose.is_empty());
                        let body = super::workspace::list_row(
                            ui,
                            None,
                            avatar.as_ref(),
                            i18n::tr(ui_lang, if posed { "Posed" } else { "Rest pose" }),
                            avatar_open,
                        )
                        .on_hover_text(i18n::tr(
                            ui_lang,
                            "Open the avatar's pose and measurements",
                        ));
                        if body.clicked() {
                            avatar_pick = Some(AvatarPick::Body);
                        }
                        for object in &self.project.scene_objects {
                            let row = super::workspace::list_row(
                                ui,
                                None,
                                &object.name,
                                i18n::tr(ui_lang, "Object"),
                                false,
                            )
                            .on_hover_text(i18n::tr(ui_lang, "Open the scene's objects"));
                            if row.clicked() {
                                avatar_pick = Some(AvatarPick::Scene);
                            }
                        }
                        let library = ui
                            .add(
                                egui::Button::new(i18n::tr(ui_lang, "Choose or create avatar…"))
                                    .small(),
                            )
                            .on_hover_text(i18n::tr(
                                ui_lang,
                                "Ready-made avatars, or a new one from measurements",
                            ));
                        if library.clicked() {
                            avatar_pick = Some(AvatarPick::Library);
                        }
                    }
                }
            });
        if rename_changed {
            if let Some(state) = renaming {
                ui.data_mut(|d| d.insert_temp(rename_state_id, state));
            } else {
                ui.data_mut(|d| d.remove::<(String, String)>(rename_state_id));
            }
        }
        if let Some(id) = &chose_fabric {
            ui.data_mut(|d| d.insert_temp(fabric_id, id.clone()));
        }
        let current_fabric = chose_fabric.or(current_fabric);
        let shift = ui.input(|i| i.modifiers.shift);
        self.pick_object(pick, shift);
        if let Some((panel, name)) = rename_commit {
            self.edit(fashioncraft::authoring::Command::RenamePanel { panel, name });
        }
        match avatar_pick {
            Some(AvatarPick::Body) => {
                self.dock.avatar_tab = super::dock::AvatarTab::Pose;
                self.dock_focus(super::dock::PanelId::AvatarPose);
            }
            Some(AvatarPick::Scene) => self.authoring.scene.open = true,
            Some(AvatarPick::Library) => self.authoring.avatar_library.open = true,
            None => {}
        }
        if tab == BrowserTab::Pieces {
            self.sew_status(ui);
            self.archive_list(ui);
        }
        if tab == BrowserTab::Fabrics {
            self.fabric_actions(ui, current_fabric);
        }
    }

    /// The seams' state in one line under the pieces: ready to sew, or which seams differ in
    /// length (by more than 1.0 mm with no ease allowed), each with its numbered chip.
    fn sew_status(&self, ui: &mut egui::Ui) {
        let ui_lang = self.prefs.language;
        let t = &self.project.template;
        if t.seams.is_empty() {
            return;
        }
        let lengths = fashioncraft::garment::grading::apply::seam_lengths(t);
        let off: Vec<(usize, &fashioncraft::garment::seam::SeamSpec, f64)> = t
            .seams
            .iter()
            .enumerate()
            .filter_map(|(n, s)| {
                let l = lengths.get(&s.id)?;
                super::board_display::seam_mismatched(*l, s.allow_ease).then_some((n, s, l.1 - l.0))
            })
            .collect();
        let (tone, mark) = if off.is_empty() {
            (Color32::from_rgb(0x4a, 0xde, 0x80), "✔")
        } else {
            (Color32::from_rgb(0xff, 0xc1, 0x4d), "!")
        };
        ui.add_space(4.);
        egui::Frame::new()
            .fill(tone.gamma_multiply(0.08))
            .stroke(Stroke::new(1., tone.gamma_multiply(0.4)))
            .corner_radius(5)
            .inner_margin(egui::Margin::symmetric(9, 7))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(mark).color(tone).strong());
                    ui.label(
                        egui::RichText::new(super::board_display::sew_status(ui_lang, off.len()))
                            .strong(),
                    );
                });
                for (n, seam, delta) in &off {
                    ui.horizontal(|ui| {
                        super::seams_ui::seam_chip(ui, *n, &t.seams, 15.);
                    ui.label(
                             egui::RichText::new(
                             super::i18n::seam_display_name(ui_lang, &seam.id),
                              )
                              .small(),
                              );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                egui::RichText::new(format!(
                                    "{} mm",
                                    super::board_display::delta_text(*delta)
                                ))
                                .monospace()
                                .color(tone),
                            );
                        });
                    });
                }
            });
    }

    /// Copy the chosen fabric, or cut the selected pieces from it.
    fn fabric_actions(&mut self, ui: &mut egui::Ui, fabric: Option<String>) {
        let ui_lang = self.prefs.language;
        let pieces = self.selected_panels();
        let mut command = None;
        ui.horizontal(|ui| {
            ui.add_space(4.);
            if ui
                .add_enabled(
                    fabric.is_some(),
                    egui::Button::new(i18n::tr(ui_lang, "Copy")),
                )
                .on_hover_text(i18n::tr(
                    ui_lang,
                    "A new fabric with the same physics and look, cut from no piece yet",
                ))
                .on_disabled_hover_text(i18n::tr(ui_lang, "Pick a fabric in the list"))
                .clicked()
                && let Some(fabric) = &fabric
            {
                command = Some(fashioncraft::authoring::Command::DuplicateFabric {
                    fabric: fabric.clone(),
                });
            }
            let assign = ui
                .add_enabled(
                    fabric.is_some() && !pieces.is_empty(),
                    egui::Button::new(i18n::tr(ui_lang, "Assign")),
                )
                .on_hover_text(i18n::tr(
                    ui_lang,
                    "Cut the selected pieces from the chosen fabric",
                ))
                .on_disabled_hover_text(i18n::tr(
                    ui_lang,
                    "Pick a fabric in the list and select the pieces to cut from it",
                ));
            if assign.clicked()
                && let Some(fabric) = &fabric
            {
                command = Some(fashioncraft::authoring::Command::AssignFabric {
                    panels: pieces.to_vec(),
                    fabric: fabric.clone(),
                });
            }
        });
        if let Some(command) = command {
            self.edit(command);
        }
    }

    fn pick_object(&mut self, pick: Option<Pick>, shift: bool) {
        match pick {
            Some(Pick::Piece(id)) => {
                self.set_authoring_tool(Tool::Edit, false);
                self.cancel_preview();
                self.select_panel(id, shift);
                self.authoring.edge = None;
            }
            Some(Pick::Fabric(fabric)) => {
                let ids: Vec<String> = self
                    .project
                    .template
                    .panels
                    .iter()
                    .filter(|p| p.fabric == fabric)
                    .map(|p| p.id.clone())
                    .collect();
                self.set_authoring_tool(Tool::Edit, false);
                self.cancel_preview();
                for (k, id) in ids.into_iter().enumerate() {
                    self.select_panel(id, k > 0);
                }
                self.authoring.edge = None;
                self.inspector_tab = super::chrome::InspectorTab::Fabric;
            }
            None => {}
        }
    }

    /// Window › Object browser: the browser is the dock's first panel, so the command brings
    /// it forward instead of opening a second copy in a window of its own.
    pub(super) fn object_browser_window(&mut self, _ctx: &egui::Context) {
        if !self.authoring.object_browser.open {
            return;
        }
        self.authoring.object_browser.open = false;
        self.prefs.workspace.show_inspector();
        self.dock_focus(super::dock::PanelId::ObjectBrowser);
    }
}
