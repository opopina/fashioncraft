//! Dockable panels: the right-hand drawer, the 36 px icon rail beside it, flyouts from the
//! rail and floating windows. Presentation only: a panel's place never enters a garment file,
//! and the dock layout is saved with the other workspace preferences.
//!
//! Every panel lives in one of three places ([`DockMode`]): pinned in the drawer, stacked in
//! [`DockLayout::order`]; floating in its own window (or folded to a small pill); or in the
//! rail alone, opening as a flyout beside it. When the drawer is folded (by hand, or because
//! the 2D view would get narrower than [`MIN_2D`]) pinned panels open as flyouts too.
use super::*;
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::BTreeMap;

/// Width of the vertical icon rail at the right edge, points.
pub(super) const RAIL_WIDTH: f32 = 36.;
/// The 2D view's smallest comfortable width: below it the drawer folds to the rail.
pub(super) const MIN_2D: f32 = 520.;
/// The 3D view's smallest width when the views are split.
pub(super) const MIN_3D: f32 = 240.;
/// Width of the magnetic drop zone along the dock's edge, points.
pub(super) const MAGNET: f32 = 24.;
/// Floating windows stay at least this far inside the window, points.
const INSIDE: f32 = 8.;

/// Every panel the dock can host, in default rail order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum PanelId {
    ObjectBrowser,
    PropertyEditor,
    BodyComfort,
    Assistant,
    AvatarPose,
    Library,
    FrenchCurves,
    History,
}

impl PanelId {
    pub(super) const ALL: [PanelId; 8] = [
        PanelId::ObjectBrowser,
        PanelId::PropertyEditor,
        PanelId::BodyComfort,
        PanelId::Assistant,
        PanelId::AvatarPose,
        PanelId::Library,
        PanelId::FrenchCurves,
        PanelId::History,
    ];

    /// The panel's title, in English (translated where shown).
    pub(super) fn title(self) -> &'static str {
        match self {
            PanelId::ObjectBrowser => "Object browser",
            PanelId::PropertyEditor => "Property editor",
            PanelId::BodyComfort => "Body comfort",
            PanelId::Assistant => "Assistant",
            PanelId::AvatarPose => "Avatar",
            PanelId::Library => "Library",
            PanelId::FrenchCurves => "French curves",
            PanelId::History => "History",
        }
    }

    fn icon(self) -> icons::Icon {
        match self {
            PanelId::ObjectBrowser => icons::Icon::Layers,
            PanelId::PropertyEditor => icons::Icon::Settings,
            PanelId::BodyComfort => icons::Icon::Gradient,
            PanelId::Assistant => icons::Icon::Wave,
            PanelId::AvatarPose => icons::Icon::Avatar,
            PanelId::Library => icons::Icon::Sheet,
            PanelId::FrenchCurves => icons::Icon::Arc,
            PanelId::History => icons::Icon::Undo,
        }
    }

    /// The inspector's own panels: always open, never closed from the dock.
    pub(super) fn core(self) -> bool {
        matches!(self, PanelId::ObjectBrowser | PanelId::PropertyEditor)
    }

    /// Whether the panel sizes itself (a short list) rather than taking a share of the drawer.
    fn natural_height(self) -> bool {
        matches!(self, PanelId::ObjectBrowser)
    }
}

/// Where a panel lives.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum DockMode {
    /// In the drawer, stacked in [`DockLayout::order`].
    #[default]
    Pinned,
    /// Its own window, top-left corner in points; a small pill when `collapsed`.
    Floating { pos: [f32; 2], collapsed: bool },
    /// Docked in the rail only, shown as a flyout beside it.
    RailFlyout,
}

/// The dock's saved layout. Every field has a default, so preferences and workspace profiles
/// written before the dock existed load with everything pinned, as it was.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct DockLayout {
    /// Panels that are not pinned; a missing panel is pinned.
    #[serde(deserialize_with = "lenient_modes")]
    pub modes: BTreeMap<PanelId, DockMode>,
    /// The drawer's stack and the rail's icons, top first.
    #[serde(deserialize_with = "lenient_order")]
    pub order: Vec<PanelId>,
    /// The panel last brought forward: highlighted in the rail, given the larger share of the
    /// drawer.
    #[serde(deserialize_with = "lenient_active")]
    pub active: Option<PanelId>,
    /// ⇥ The drawer folded to the 36 px rail.
    pub rail_only: bool,
    /// Fold the drawer when the 2D view would be narrower than [`MIN_2D`].
    pub auto_collapse: bool,
    /// Opacity of floating panels, 0.6 ..= 1.0.
    pub float_opacity: f32,
}

impl Default for DockLayout {
    fn default() -> Self {
        Self {
            modes: BTreeMap::new(),
            order: PanelId::ALL.to_vec(),
            active: Some(PanelId::PropertyEditor),
            rail_only: false,
            auto_collapse: true,
            float_opacity: 1.,
        }
    }
}

/// Panel ids a newer or hand-edited file may hold that this build does not know are dropped,
/// not a reason to lose the whole preferences file.
fn lenient_order<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<PanelId>, D::Error> {
    let raw = Vec::<serde_json::Value>::deserialize(d)?;
    Ok(raw
        .into_iter()
        .filter_map(|v| serde_json::from_value(v).ok())
        .collect())
}

fn lenient_modes<'de, D: Deserializer<'de>>(d: D) -> Result<BTreeMap<PanelId, DockMode>, D::Error> {
    let raw = BTreeMap::<String, serde_json::Value>::deserialize(d)?;
    Ok(raw
        .into_iter()
        .filter_map(|(k, v)| {
            let id = serde_json::from_value(serde_json::Value::String(k)).ok()?;
            Some((id, serde_json::from_value(v).ok()?))
        })
        .collect())
}

fn lenient_active<'de, D: Deserializer<'de>>(d: D) -> Result<Option<PanelId>, D::Error> {
    let raw = Option::<serde_json::Value>::deserialize(d)?;
    Ok(raw.and_then(|v| serde_json::from_value(v).ok()))
}

impl DockLayout {
    pub(super) fn mode(&self, id: PanelId) -> DockMode {
        self.modes.get(&id).copied().unwrap_or_default()
    }

    pub(super) fn set_mode(&mut self, id: PanelId, mode: DockMode) {
        if mode == DockMode::Pinned {
            self.modes.remove(&id);
        } else {
            self.modes.insert(id, mode);
        }
    }

    /// Brings a panel forward: it becomes the active one, and a floating pill opens again.
    pub(super) fn focus(&mut self, id: PanelId) {
        self.active = Some(id);
        if let DockMode::Floating {
            pos,
            collapsed: true,
        } = self.mode(id)
        {
            self.set_mode(
                id,
                DockMode::Floating {
                    pos,
                    collapsed: false,
                },
            );
        }
    }

    /// Repairs a layout read from disk or edited by hand: every panel once in `order`, no
    /// non-finite position, the opacity in range and, given the window, every floating panel
    /// at least [`INSIDE`] points inside it so its title bar stays reachable.
    pub(super) fn sanitize(&mut self, screen: Option<egui::Rect>) {
        let mut seen = std::collections::BTreeSet::new();
        self.order.retain(|id| seen.insert(*id));
        for id in PanelId::ALL {
            if !self.order.contains(&id) {
                self.order.push(id);
            }
        }
        self.float_opacity = if self.float_opacity.is_finite() {
            self.float_opacity.clamp(0.6, 1.)
        } else {
            1.
        };
        let ids: Vec<PanelId> = self.modes.keys().copied().collect();
        for id in ids {
            let DockMode::Floating { pos, collapsed } = self.mode(id) else {
                continue;
            };
            if !(pos[0].is_finite() && pos[1].is_finite()) {
                self.set_mode(id, DockMode::Pinned);
                continue;
            }
            if let Some(screen) = screen.filter(|s| s.is_positive()) {
                let x = pos[0].clamp(
                    screen.left(),
                    (screen.right() - 4. * INSIDE).max(screen.left()),
                );
                let y = pos[1].clamp(
                    screen.top(),
                    (screen.bottom() - 4. * INSIDE).max(screen.top()),
                );
                self.set_mode(
                    id,
                    DockMode::Floating {
                        pos: [x, y],
                        collapsed,
                    },
                );
            }
        }
    }

    /// Whether the drawer is wanted unfolded (before the automatic fold).
    pub(super) fn drawer_shown(&self) -> bool {
        !self.rail_only
    }

    /// Whether the drawer folds itself for a work area `work_w` wide (the room left of the
    /// rail) with a drawer `inspector_w` wide: when the 3D view at its smallest would leave
    /// the 2D view narrower than [`MIN_2D`].
    pub(super) fn auto_folds(&self, work_w: f32, inspector_w: f32) -> bool {
        self.auto_collapse && work_w - inspector_w < MIN_3D + MIN_2D
    }
}

/// The dock's state for this session only: never saved.
#[derive(Default)]
pub(super) struct DockUi {
    /// The panel open as a flyout beside the rail.
    pub flyout: Option<PanelId>,
    /// The rail and the drawer (when shown) as last laid out.
    pub rail: Option<egui::Rect>,
    pub drawer: Option<egui::Rect>,
    /// The work area's right part where the views end, for the flyout's height.
    pub area: Option<egui::Rect>,
    /// Panels open last frame, to bring forward the ones opened since.
    pub was_open: Vec<PanelId>,
    /// The object browser's height as last drawn, for sharing the drawer.
    pub natural: BTreeMap<PanelId, f32>,
    /// The avatar panel's tab.
    pub avatar_tab: AvatarTab,
    /// Whether demos and smoke runs keep the drawer from folding itself.
    pub keep_drawer: bool,
    /// The comfort hotspot last picked: its label and its 95th-percentile pressure, kPa.
    pub comfort_pick: Option<(String, f64)>,
    /// The property editor's tab last frame: a change made elsewhere (the Fabric tab opened
    /// from the object browser, a seam to inspect) shows the editor even when folded.
    pub inspector_tab: Option<super::chrome::InspectorTab>,
    /// The avatar's measurements in centimetres, by avatar file, for the empty project's pill.
    pub avatar_summary: Option<(std::path::PathBuf, Option<[f64; 6]>)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum AvatarTab {
    #[default]
    Pose,
    Measurements,
}

/// What a panel's header asked for this frame.
#[derive(Default)]
struct HeaderAction {
    close: bool,
    unpin: bool,
    pin: bool,
    minimize: bool,
    expand: bool,
}

/// Glyphs of the dock's controls, all in the workspace fonts (the pin is drawn as an icon).
pub(super) mod glyphs {
    pub const UNPIN: &str = "🗗";
    pub const FOLD: &str = "⇥";
    pub const UNFOLD: &str = "⇤";
    pub const MINIMIZE: &str = "—";
    pub const EXPAND: &str = "🗖";
    pub const CLOSE: &str = "×";
}

/// The heights of the drawer's sections: `natural` ones as last measured, the rest sharing
/// what is left, the active one twice as much as the others. Every section gets at least its
/// header.
pub(super) fn share_heights(
    sections: &[(PanelId, bool)],
    active: Option<PanelId>,
    total: f32,
    natural: &BTreeMap<PanelId, f32>,
    header: f32,
) -> Vec<f32> {
    let fixed: f32 = sections
        .iter()
        .filter(|(id, _)| id.natural_height())
        .map(|(id, _)| natural.get(id).copied().unwrap_or(260.) + header)
        .sum();
    let weight = |id: PanelId| if Some(id) == active { 2. } else { 1. };
    let flex: f32 = sections
        .iter()
        .filter(|(id, _)| !id.natural_height())
        .map(|(id, _)| weight(*id))
        .sum();
    let room = (total - fixed).max(0.);
    sections
        .iter()
        .map(|(id, _)| {
            if id.natural_height() {
                natural.get(id).copied().unwrap_or(260.) + header
            } else if flex > 0. {
                (room * weight(*id) / flex).max(header + 60.)
            } else {
                header
            }
        })
        .collect()
}

impl Atelier {
    /// The panels open now, in the dock's order.
    pub(super) fn dock_open_panels(&self) -> Vec<PanelId> {
        self.prefs
            .workspace
            .dock
            .order
            .iter()
            .copied()
            .filter(|id| self.dock_panel_open(*id))
            .collect()
    }

    pub(super) fn dock_panel_open(&self, id: PanelId) -> bool {
        match id {
            PanelId::ObjectBrowser | PanelId::PropertyEditor => true,
            PanelId::BodyComfort => self.prefs.garment_display.body_comfort,
            PanelId::Assistant => self.assistant.open,
            PanelId::AvatarPose => self.authoring.pose.open || self.authoring.avatar_shape.open,
            PanelId::Library => self.authoring.library.open,
            PanelId::FrenchCurves => self.authoring.french_curves.open,
            PanelId::History => self.authoring.history_ui.open,
        }
    }

    fn dock_set_open(&mut self, id: PanelId, open: bool) {
        match id {
            PanelId::ObjectBrowser | PanelId::PropertyEditor => {}
            PanelId::BodyComfort => self.prefs.garment_display.body_comfort = open,
            PanelId::Assistant => self.assistant.open = open,
            PanelId::AvatarPose => {
                if open {
                    match self.dock.avatar_tab {
                        AvatarTab::Pose => self.authoring.pose.open = true,
                        AvatarTab::Measurements => self.authoring.avatar_shape.open = true,
                    }
                } else {
                    self.authoring.pose.open = false;
                    self.authoring.avatar_shape.open = false;
                }
            }
            PanelId::Library => self.authoring.library.open = open,
            PanelId::FrenchCurves => self.authoring.french_curves.open = open,
            PanelId::History => self.authoring.history_ui.open = open,
        }
    }

    /// Brings `id` forward wherever it lives: opened, made active and, when the drawer is
    /// folded and the panel is docked, shown as the flyout.
    pub(super) fn dock_focus(&mut self, id: PanelId) {
        self.dock_set_open(id, true);
        self.prefs.workspace.dock.focus(id);
        let folded = self.dock.drawer.is_none();
        match self.prefs.workspace.dock.mode(id) {
            DockMode::RailFlyout => self.dock.flyout = Some(id),
            DockMode::Pinned if folded => self.dock.flyout = Some(id),
            _ => {}
        }
    }

    /// Once per frame, before the panels are drawn: panels opened elsewhere (a menu, a
    /// shortcut, the Assistant's button) come forward.
    pub(super) fn dock_tick(&mut self, ctx: &egui::Context) {
        self.prefs.workspace.dock.sanitize(Some(ctx.content_rect()));
        let open = self.dock_open_panels();
        let opened: Vec<PanelId> = open
            .iter()
            .copied()
            .filter(|id| !id.core() && !self.dock.was_open.contains(id))
            .collect();
        for id in opened {
            if id == PanelId::AvatarPose {
                self.dock.avatar_tab =
                    if self.authoring.avatar_shape.open && !self.authoring.pose.open {
                        AvatarTab::Measurements
                    } else {
                        AvatarTab::Pose
                    };
            }
            self.dock_focus(id);
        }
        if let Some(id) = self.dock.flyout
            && !self.dock_panel_open(id)
        {
            self.dock.flyout = None;
        }
        let tab_changed = self
            .dock
            .inspector_tab
            .is_some_and(|tab| tab != self.inspector_tab);
        let editor_hidden = self.dock.drawer.is_none()
            || matches!(
                self.prefs.workspace.dock.mode(PanelId::PropertyEditor),
                DockMode::Floating { .. }
            );
        if tab_changed && editor_hidden {
            self.dock_focus(PanelId::PropertyEditor);
        }
        self.dock.inspector_tab = Some(self.inspector_tab);
        // A pose window closed by the dock forgets its draft, as its own window did.
        if !self.authoring.pose.open {
            self.authoring.pose.draft = None;
            self.authoring.pose.error = None;
        }
        self.dock.was_open = open;
    }

    /// A panel's body, wherever it is drawn.
    pub(super) fn dock_body(&mut self, ui: &mut egui::Ui, id: PanelId) {
        match id {
            PanelId::ObjectBrowser => self.object_browser(ui),
            PanelId::PropertyEditor => self.property_editor(ui),
            PanelId::BodyComfort => {
                egui::ScrollArea::vertical()
                    .id_salt("dock.comfort")
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.comfort_panel(ui));
            }
            PanelId::Assistant => self.assistant_panel(ui),
            PanelId::AvatarPose => self.avatar_panel(ui),
            PanelId::Library => {
                egui::ScrollArea::vertical()
                    .id_salt("dock.library")
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.library_panel(ui));
            }
            PanelId::FrenchCurves => {
                egui::ScrollArea::vertical()
                    .id_salt("dock.french_curves")
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.french_curves_panel(ui));
            }
            PanelId::History => self.history_panel(ui),
        }
    }

    /// The Avatar panel: its pose and its measurements, as two tabs.
    fn avatar_panel(&mut self, ui: &mut egui::Ui) {
        let lang = self.prefs.language;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.;
            for (tab, label) in [
                (AvatarTab::Pose, "Pose"),
                (AvatarTab::Measurements, "Measurements"),
            ] {
                let before = self.dock.avatar_tab;
                workspace::tab(ui, &mut self.dock.avatar_tab, tab, i18n::tr(lang, label));
                if before != self.dock.avatar_tab {
                    match self.dock.avatar_tab {
                        AvatarTab::Pose => self.authoring.pose.open = true,
                        AvatarTab::Measurements => self.authoring.avatar_shape.open = true,
                    }
                }
            }
        });
        ui.separator();
        egui::ScrollArea::vertical()
            .id_salt(("dock.avatar", self.dock.avatar_tab == AvatarTab::Pose))
            .auto_shrink([false, false])
            .show(ui, |ui| match self.dock.avatar_tab {
                AvatarTab::Pose => {
                    self.authoring.pose.open = true;
                    self.pose_panel(ui);
                }
                AvatarTab::Measurements => {
                    self.authoring.avatar_shape.open = true;
                    self.avatar_shape_panel(ui);
                }
            });
    }

    /// The header of a docked, flyout or floating panel: its icon and title, then pin or
    /// unpin, minimise and close.
    fn dock_header(&mut self, ui: &mut egui::Ui, id: PanelId, place: Place) -> HeaderAction {
        let lang = self.prefs.language;
        let mut action = HeaderAction::default();
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.), egui::Sense::hover());
        let visuals = ui.visuals().clone();
        ui.painter()
            .rect_filled(rect, 0., visuals.faint_bg_color.gamma_multiply(0.5));
        let active = self.prefs.workspace.dock.active == Some(id);
        let ink = if active {
            workspace::accent(&visuals)
        } else {
            visuals.weak_text_color()
        };
        icons::glyph(
            ui.painter(),
            egui::Rect::from_center_size(
                egui::pos2(rect.left() + 13., rect.center().y),
                Vec2::splat(14.),
            ),
            id.icon(),
            ink,
            1.3,
        );
        ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 2.;
                let button = |ui: &mut egui::Ui, glyph: &str, tip: &'static str| {
                    ui.add(
                        egui::Button::new(glyph)
                            .frame(false)
                            .min_size(Vec2::splat(20.)),
                    )
                    .on_hover_text(i18n::tr(lang, tip))
                };
                let pin = |ui: &mut egui::Ui, tip: &'static str| {
                    icons::icon_only(ui, icons::Icon::Pin, 20., false, i18n::tr(lang, tip))
                };
                let closable = !id.core() || place == Place::Flyout;
                if closable
                    && button(
                        ui,
                        glyphs::CLOSE,
                        if place == Place::Flyout && id.core() {
                            "Close the flyout"
                        } else {
                            "Close"
                        },
                    )
                    .clicked()
                {
                    action.close = true;
                }
                if place == Place::Floating {
                    if button(ui, glyphs::MINIMIZE, "Minimize to pill").clicked() {
                        action.minimize = true;
                    }
                    if pin(ui, "Re-pin · drop on dock").clicked() {
                        action.pin = true;
                    }
                } else {
                    if button(ui, glyphs::UNPIN, "Unpin · drag anywhere").clicked() {
                        action.unpin = true;
                    }
                    if place == Place::Flyout
                        && self.prefs.workspace.dock.mode(id) == DockMode::RailFlyout
                        && pin(ui, "Keep docked").clicked()
                    {
                        action.pin = true;
                    }
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add_space(24.);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(i18n::tr(lang, id.title()))
                                .size(12.)
                                .color(visuals.text_color()),
                        )
                        .truncate()
                        .selectable(false),
                    );
                });
            });
        });
        action
    }

    fn dock_apply(&mut self, id: PanelId, action: HeaderAction, at: egui::Pos2) {
        if action.close {
            if self.dock.flyout == Some(id) {
                self.dock.flyout = None;
            }
            if !id.core() {
                self.dock_set_open(id, false);
            }
        }
        let dock = &mut self.prefs.workspace.dock;
        if action.unpin {
            dock.set_mode(
                id,
                DockMode::Floating {
                    pos: [at.x, at.y],
                    collapsed: false,
                },
            );
            dock.focus(id);
            if self.dock.flyout == Some(id) {
                self.dock.flyout = None;
            }
        }
        if action.pin {
            dock.set_mode(id, DockMode::Pinned);
            dock.focus(id);
            if self.dock.flyout == Some(id) && self.dock.drawer.is_some() {
                self.dock.flyout = None;
            }
        }
        if let DockMode::Floating { pos, collapsed } = dock.mode(id) {
            if action.minimize && !collapsed {
                dock.set_mode(
                    id,
                    DockMode::Floating {
                        pos,
                        collapsed: true,
                    },
                );
            }
            if action.expand && collapsed {
                dock.set_mode(
                    id,
                    DockMode::Floating {
                        pos,
                        collapsed: false,
                    },
                );
            }
        }
    }

    /// The 36 px rail: fold toggle, then an icon per panel, the active one marked, the comfort
    /// hotspots counted and the Assistant's readiness as a green dot.
    pub(super) fn dock_rail(
        &mut self,
        ui: &mut egui::Ui,
        rail: egui::Rect,
        folded: bool,
        auto_folded: bool,
    ) {
        let lang = self.prefs.language;
        let visuals = ui.visuals().clone();
        ui.painter().rect_filled(rail, 0., visuals.extreme_bg_color);
        ui.painter().line_segment(
            [rail.left_top(), rail.left_bottom()],
            Stroke::new(1., visuals.widgets.noninteractive.bg_stroke.color),
        );
        let mut y = rail.top() + 4.;
        let cell = |y: f32| {
            egui::Rect::from_min_size(
                egui::pos2(rail.left() + 2., y),
                Vec2::new(RAIL_WIDTH - 4., 30.),
            )
        };
        // Fold or unfold the drawer.
        let fold_rect = cell(y);
        let fold = ui
            .interact(fold_rect, ui.id().with("dock.fold"), egui::Sense::click())
            .on_hover_text(i18n::tr(
                lang,
                if auto_folded {
                    "The dock folded itself to give the 2D view room; click to keep it open"
                } else if folded {
                    "Show the dock"
                } else {
                    "Collapse the dock to the icon rail"
                },
            ));
        if fold.hovered() {
            ui.painter()
                .rect_filled(fold_rect, 3., visuals.widgets.hovered.weak_bg_fill);
        }
        ui.painter().text(
            fold_rect.center(),
            egui::Align2::CENTER_CENTER,
            if folded { glyphs::UNFOLD } else { glyphs::FOLD },
            egui::FontId::proportional(15.),
            visuals.text_color(),
        );
        if fold.clicked() {
            let layout = &mut self.prefs.workspace;
            if folded {
                layout.dock.rail_only = false;
                layout.inspector_open = true;
                // Folded by the window's width: unfolding means stop folding by itself.
                if auto_folded {
                    layout.dock.auto_collapse = false;
                }
                self.dock.flyout = None;
            } else {
                layout.dock.rail_only = true;
            }
        }
        y += 34.;
        ui.painter().line_segment(
            [
                egui::pos2(rail.left() + 8., y - 2.),
                egui::pos2(rail.right() - 8., y - 2.),
            ],
            Stroke::new(1., visuals.widgets.noninteractive.bg_stroke.color),
        );
        let hotspots = self
            .prefs
            .garment_display
            .body_comfort
            .then(|| self.viewport.comfort.report().map(|r| r.hotspots.len()))
            .flatten()
            .unwrap_or(0);
        let assistant_ready = {
            let state = self.assistant_state();
            state == vicu::AssistantState::Idle && self.assistant_ready()
        };
        let order = self.prefs.workspace.dock.order.clone();
        for id in order {
            let rect = cell(y);
            y += 32.;
            let open = self.dock_panel_open(id);
            let active = self.prefs.workspace.dock.active == Some(id) && open
                || self.dock.flyout == Some(id);
            let response = ui
                .interact(rect, ui.id().with(("dock.rail", id)), egui::Sense::click())
                .on_hover_text(i18n::tr(lang, id.title()));
            super::demo::mark(ui.ctx(), format_args!("dock.rail.{id:?}"), rect);
            let fill = if active {
                visuals.selection.bg_fill
            } else if response.hovered() {
                visuals.widgets.hovered.weak_bg_fill
            } else {
                Color32::TRANSPARENT
            };
            ui.painter().rect_filled(rect, 3., fill);
            if active {
                ui.painter().line_segment(
                    [
                        egui::pos2(rect.left(), rect.top() + 6.),
                        egui::pos2(rect.left(), rect.bottom() - 6.),
                    ],
                    Stroke::new(2., workspace::accent(&visuals)),
                );
            }
            let ink = if active {
                workspace::accent(&visuals)
            } else if open {
                visuals.text_color()
            } else {
                visuals.weak_text_color()
            };
            icons::glyph(
                ui.painter(),
                egui::Rect::from_center_size(rect.center(), Vec2::splat(18.)),
                id.icon(),
                ink,
                1.4,
            );
            if id == PanelId::BodyComfort && hotspots > 0 {
                let text = if hotspots > 99 {
                    "99+".to_owned()
                } else {
                    hotspots.to_string()
                };
                let center = rect.right_top() + Vec2::new(-7., 7.);
                ui.painter()
                    .circle_filled(center, 7., workspace::accent(&visuals));
                ui.painter().text(
                    center,
                    egui::Align2::CENTER_CENTER,
                    text,
                    egui::FontId::proportional(9.),
                    workspace::on_accent(&visuals),
                );
            }
            if id == PanelId::Assistant && assistant_ready {
                ui.painter().circle_filled(
                    rect.right_bottom() + Vec2::new(-7., -7.),
                    3.5,
                    workspace::ok_ink(&visuals),
                );
            }
            if response.clicked() {
                self.dock_rail_click(id, folded);
            }
        }
    }

    fn dock_rail_click(&mut self, id: PanelId, folded: bool) {
        let mode = self.prefs.workspace.dock.mode(id);
        let open = self.dock_panel_open(id);
        let flyout_here =
            matches!(mode, DockMode::RailFlyout) || (folded && mode == DockMode::Pinned);
        if flyout_here {
            if self.dock.flyout == Some(id) {
                self.dock.flyout = None;
            } else {
                self.dock_set_open(id, true);
                self.prefs.workspace.dock.focus(id);
                self.dock.flyout = Some(id);
            }
            return;
        }
        if open && self.prefs.workspace.dock.active == Some(id) && !id.core() {
            self.dock_set_open(id, false);
            return;
        }
        self.dock_set_open(id, true);
        self.prefs.workspace.dock.focus(id);
    }

    /// The drawer: the pinned, open panels stacked in order, each under its header.
    pub(super) fn dock_drawer(&mut self, ui: &mut egui::Ui, drawer: egui::Rect) {
        let header = 26.;
        let sections: Vec<(PanelId, bool)> = self
            .dock_open_panels()
            .into_iter()
            .filter(|id| self.prefs.workspace.dock.mode(*id) == DockMode::Pinned)
            .map(|id| (id, true))
            .collect();
        let heights = share_heights(
            &sections,
            self.prefs.workspace.dock.active,
            drawer.height(),
            &self.dock.natural,
            header,
        );
        let mut top = drawer.top();
        let last = sections.len().saturating_sub(1);
        for (k, ((id, _), height)) in sections.iter().zip(heights).enumerate() {
            let bottom = if k == last {
                drawer.bottom()
            } else {
                (top + height).min(drawer.bottom())
            };
            if bottom - top < header {
                break;
            }
            let slot = egui::Rect::from_x_y_ranges(drawer.x_range(), top..=bottom);
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt(("dock.slot", *id))
                    .max_rect(slot)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            child.set_clip_rect(slot.intersect(ui.clip_rect()));
            let action = self.dock_header(&mut child, *id, Place::Drawer);
            let body_top = child.cursor().top();
            self.dock_body(&mut child, *id);
            if id.natural_height() {
                let used = (child.min_rect().bottom() - body_top).max(40.);
                if (self.dock.natural.get(id).copied().unwrap_or(0.) - used).abs() > 0.5 {
                    self.dock.natural.insert(*id, used);
                    ui.ctx().request_repaint();
                }
            }
            let at = slot.left_top() - Vec2::new(self.prefs.workspace.inspector_width * 0.5, 0.);
            self.dock_apply(*id, action, at);
            if k != last {
                ui.painter().line_segment(
                    [
                        egui::pos2(slot.left(), bottom),
                        egui::pos2(slot.right(), bottom),
                    ],
                    Stroke::new(1., ui.visuals().widgets.noninteractive.bg_stroke.color),
                );
            }
            top = bottom + 2.;
        }
    }

    /// Floating panels, the folded pills and the flyout, drawn over the views after them.
    pub(super) fn dock_floating(&mut self, ctx: &egui::Context) {
        let screen = ctx.content_rect();
        let lang = self.prefs.language;
        let opacity = self.prefs.workspace.dock.float_opacity;
        let dock_zone = self.dock.rail.map(|rail| {
            let left = self.dock.drawer.map_or(rail.left(), |d| d.left());
            egui::Rect::from_min_max(egui::pos2(left - MAGNET, rail.top()), rail.max)
        });
        let mut magnet_hot = false;
        for id in self.dock_open_panels() {
            let DockMode::Floating { pos, collapsed } = self.prefs.workspace.dock.mode(id) else {
                continue;
            };
            let window_id = egui::Id::new(("dock.float", id));
            let mut action = HeaderAction::default();
            let response = if collapsed {
                egui::Area::new(window_id.with("pill"))
                    .order(egui::Order::Middle)
                    .movable(true)
                    .default_pos(egui::pos2(pos[0], pos[1]))
                    .constrain_to(screen.shrink(INSIDE))
                    .show(ctx, |ui| {
                        let visuals = ui.visuals().clone();
                        egui::Frame::new()
                            .fill(visuals.window_fill.gamma_multiply(opacity))
                            .stroke(Stroke::new(
                                1.,
                                visuals.widgets.noninteractive.bg_stroke.color,
                            ))
                            .corner_radius(14)
                            .inner_margin(egui::Margin::symmetric(10, 4))
                            .shadow(visuals.popup_shadow)
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let (icon, _) = ui.allocate_exact_size(
                                        Vec2::splat(16.),
                                        egui::Sense::hover(),
                                    );
                                    icons::glyph(
                                        ui.painter(),
                                        icon,
                                        id.icon(),
                                        workspace::accent(&visuals),
                                        1.3,
                                    );
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(i18n::tr(lang, id.title()))
                                                .size(12.),
                                        )
                                        .selectable(false),
                                    );
                                    if ui
                                        .add(egui::Button::new(glyphs::EXPAND).frame(false))
                                        .on_hover_text(i18n::tr(lang, "Expand"))
                                        .clicked()
                                    {
                                        action.expand = true;
                                    }
                                    if ui
                                        .add(egui::Button::new(glyphs::CLOSE).frame(false))
                                        .on_hover_text(i18n::tr(lang, "Close"))
                                        .clicked()
                                    {
                                        action.close = true;
                                    }
                                });
                            });
                    })
                    .response
            } else {
                let frame = egui::Frame::window(&ctx.global_style());
                let frame = frame.fill(frame.fill.gamma_multiply(opacity));
                let shown = egui::Window::new(i18n::tr(lang, id.title()))
                    .id(window_id)
                    .title_bar(false)
                    .frame(frame)
                    .resizable(true)
                    .default_pos(egui::pos2(pos[0], pos[1]))
                    .default_size(floating_size(id, screen))
                    .min_width(240.)
                    .min_height(160.)
                    .constrain_to(screen.shrink(INSIDE))
                    .show(ctx, |ui| {
                        action = self.dock_header(ui, id, Place::Floating);
                        self.dock_body(ui, id);
                    });
                let Some(shown) = shown else { continue };
                shown.response
            };
            // Follow the window where it was dragged; a drop on the dock's edge pins it.
            let at = response.rect.min;
            if (at.x - pos[0]).abs() > 0.5 || (at.y - pos[1]).abs() > 0.5 {
                self.prefs.workspace.dock.set_mode(
                    id,
                    DockMode::Floating {
                        pos: [at.x, at.y],
                        collapsed,
                    },
                );
            }
            let pointer = ctx.pointer_interact_pos();
            let over_dock = pointer
                .zip(dock_zone)
                .is_some_and(|(p, zone)| zone.contains(p));
            if response.dragged() && over_dock {
                magnet_hot = true;
            }
            if response.drag_stopped() && over_dock {
                action.pin = true;
            }
            self.dock_apply(id, action, at);
        }
        if magnet_hot && let Some(zone) = dock_zone {
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("dock.magnet"),
            ));
            let strip = egui::Rect::from_min_size(zone.min, Vec2::new(MAGNET, zone.height()));
            let accent = workspace::ACCENT;
            painter.rect_filled(strip, 3., accent.gamma_multiply(0.35));
            painter.rect_stroke(strip, 3., Stroke::new(2., accent), egui::StrokeKind::Inside);
            icons::glyph(
                &painter,
                egui::Rect::from_center_size(strip.center(), Vec2::splat(16.)),
                icons::Icon::Pin,
                Color32::WHITE,
                1.5,
            );
            egui::Tooltip::always_open(
                ctx.clone(),
                egui::LayerId::new(egui::Order::Foreground, egui::Id::new("dock.magnet")),
                egui::Id::new("dock.magnet.tip"),
                egui::PopupAnchor::Position(strip.left_center()),
            )
            .show(|ui| {
                ui.label(i18n::tr(lang, "Drop to dock"));
            });
        }
        self.dock_flyout(ctx);
    }

    /// The flyout beside the rail: one docked panel over the views, as wide as the drawer.
    fn dock_flyout(&mut self, ctx: &egui::Context) {
        let (Some(id), Some(rail)) = (self.dock.flyout, self.dock.rail) else {
            return;
        };
        if matches!(
            self.prefs.workspace.dock.mode(id),
            DockMode::Floating { .. }
        ) {
            self.dock.flyout = None;
            return;
        }
        let width = self.prefs.workspace.inspector_width;
        let rect = egui::Rect::from_min_max(
            egui::pos2(rail.left() - width, rail.top()),
            egui::pos2(rail.left(), rail.bottom()),
        );
        let mut action = HeaderAction::default();
        egui::Area::new(egui::Id::new("dock.flyout"))
            .order(egui::Order::Middle)
            .fixed_pos(rect.min)
            .show(ctx, |ui| {
                let visuals = ui.visuals().clone();
                egui::Frame::new()
                    .fill(visuals.panel_fill)
                    .stroke(Stroke::new(
                        1.,
                        visuals.widgets.noninteractive.bg_stroke.color,
                    ))
                    .shadow(visuals.popup_shadow)
                    .inner_margin(egui::Margin::same(2))
                    .show(ui, |ui| {
                        ui.set_min_size(rect.size() - Vec2::splat(4.));
                        ui.set_max_size(rect.size() - Vec2::splat(4.));
                        action = self.dock_header(ui, id, Place::Flyout);
                        self.dock_body(ui, id);
                    });
            });
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && !ctx.egui_wants_keyboard_input() {
            action.close = true;
        }
        self.dock_apply(id, action, rect.min);
    }
}

/// Where a panel is drawn this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    Drawer,
    Flyout,
    Floating,
}

/// A floating panel's first size: the Assistant tall, the others compact.
fn floating_size(id: PanelId, screen: egui::Rect) -> Vec2 {
    let height = (screen.height() - 120.).max(240.);
    match id {
        PanelId::Assistant => Vec2::new(380., height.min(720.)),
        PanelId::BodyComfort => Vec2::new(290., height.min(560.)),
        _ => Vec2::new(300., height.min(480.)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Preferences written before the dock existed load with everything pinned and the
    /// inspector's two panels open first; a round trip keeps a floating panel's place.
    #[test]
    fn dock_layout_defaults_and_round_trips() {
        let old: layout::WorkspaceLayout =
            serde_json::from_str(r#"{"split":0.5,"inspector_width":300,"inspector_open":true}"#)
                .unwrap();
        assert_eq!(old.dock, DockLayout::default());
        for id in PanelId::ALL {
            assert_eq!(old.dock.mode(id), DockMode::Pinned);
        }
        assert_eq!(
            &old.dock.order[..2],
            &[PanelId::ObjectBrowser, PanelId::PropertyEditor]
        );
        let mut dock = DockLayout::default();
        dock.set_mode(
            PanelId::Assistant,
            DockMode::Floating {
                pos: [120., 64.],
                collapsed: true,
            },
        );
        dock.set_mode(PanelId::History, DockMode::RailFlyout);
        let text = serde_json::to_string(&dock).unwrap();
        let back: DockLayout = serde_json::from_str(&text).unwrap();
        assert_eq!(back, dock);
        assert_eq!(
            back.mode(PanelId::Assistant),
            DockMode::Floating {
                pos: [120., 64.],
                collapsed: true
            }
        );
    }

    /// Unknown ids are dropped, every panel appears once, opacity is clamped, a non-finite
    /// position is pinned and an outside one is brought back inside the window.
    #[test]
    fn dock_layout_sanitize_repairs_what_it_reads() {
        let mut dock: DockLayout = serde_json::from_str(
            r#"{"order":["history","timeline","history","assistant"],
                "modes":{"assistant":{"floating":{"pos":[5000,-40],"collapsed":false}},
                         "rocket":"pinned","library":{"floating":{"pos":[null,3],"collapsed":false}}},
                "active":"nowhere","float_opacity":0.1}"#,
        )
        .unwrap();
        assert_eq!(dock.active, None);
        assert!(!dock.modes.contains_key(&PanelId::Library));
        dock.set_mode(
            PanelId::AvatarPose,
            DockMode::Floating {
                pos: [f32::NAN, 10.],
                collapsed: false,
            },
        );
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(1280., 800.));
        dock.sanitize(Some(screen));
        assert_eq!(dock.order.len(), PanelId::ALL.len());
        for id in PanelId::ALL {
            assert_eq!(dock.order.iter().filter(|o| **o == id).count(), 1);
        }
        assert_eq!(&dock.order[..2], &[PanelId::History, PanelId::Assistant]);
        assert_eq!(dock.float_opacity, 0.6);
        assert_eq!(dock.mode(PanelId::AvatarPose), DockMode::Pinned);
        let DockMode::Floating { pos, .. } = dock.mode(PanelId::Assistant) else {
            panic!("the assistant stays floating");
        };
        assert!(
            screen.shrink(INSIDE).contains(egui::pos2(pos[0], pos[1]))
                || pos[0] <= screen.right() - 4. * INSIDE
        );
        assert!(pos[0] <= screen.right() - 4. * INSIDE && pos[1] >= 0.);
        dock.float_opacity = f32::INFINITY;
        dock.sanitize(None);
        assert_eq!(dock.float_opacity, 1.);
        dock.float_opacity = 3.;
        dock.sanitize(None);
        assert_eq!(dock.float_opacity, 1.);
    }

    /// Focusing a pill opens it again; the drawer folds itself only when 2D would be too
    /// narrow.
    #[test]
    fn focus_expands_pills_and_auto_fold_follows_min_2d() {
        let mut dock = DockLayout::default();
        dock.set_mode(
            PanelId::BodyComfort,
            DockMode::Floating {
                pos: [10., 10.],
                collapsed: true,
            },
        );
        dock.focus(PanelId::BodyComfort);
        assert_eq!(dock.active, Some(PanelId::BodyComfort));
        assert_eq!(
            dock.mode(PanelId::BodyComfort),
            DockMode::Floating {
                pos: [10., 10.],
                collapsed: false
            }
        );
        assert!(!dock.auto_folds(1192., 280.));
        assert!(dock.auto_folds(950., 280.));
        dock.auto_collapse = false;
        assert!(!dock.auto_folds(950., 280.));
    }

    /// The natural panel keeps its height; the active panel gets twice the others' share.
    #[test]
    fn drawer_shares_room_with_the_active_panel_first() {
        let natural = BTreeMap::from([(PanelId::ObjectBrowser, 200.)]);
        let sections = [
            (PanelId::ObjectBrowser, true),
            (PanelId::PropertyEditor, true),
            (PanelId::Assistant, true),
        ];
        let h = share_heights(&sections, Some(PanelId::Assistant), 826., &natural, 26.);
        assert_eq!(h[0], 226.);
        assert!((h[2] - 2. * h[1]).abs() < 1e-3, "{h:?}");
        assert!((h.iter().sum::<f32>() - 826.).abs() < 1e-3);
    }

    /// The dock's control glyphs are in the workspace fonts.
    #[test]
    fn dock_glyphs_are_in_the_fonts() {
        let ctx = egui::Context::default();
        workspace::style(&ctx);
        let mut output = ctx.run_ui(Default::default(), |_| {});
        output.textures_delta.clear();
        for symbol in [
            glyphs::UNPIN,
            glyphs::FOLD,
            glyphs::UNFOLD,
            glyphs::MINIMIZE,
            glyphs::EXPAND,
            glyphs::CLOSE,
            // The numeric pill's angle and lock marks.
            "θ",
            "✓",
        ] {
            let shown = ctx.fonts_mut(|f| f.has_glyphs(&egui::FontId::proportional(13.), symbol));
            assert!(shown, "{symbol} has no glyph in the workspace fonts");
        }
    }
}
