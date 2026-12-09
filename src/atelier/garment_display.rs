//! 3D display choices that never change the scene: avatar and garment visibility, avatar
//! colour, isolating the selected pieces, per-piece colours, state tints and the strain-map
//! range with its legend. Hidden or isolated-away cloth is also left out of 3D picking.
use super::*;
use fashioncraft::{garment::template::PanelRange, render};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Strain-map maximum limits, in percent.
pub(super) const STRAIN_MAX_PERCENT: std::ops::RangeInclusive<f64> = 1.0..=200.0;
/// Optional base colour per cloth triangle, linear RGB.
pub(super) type FaceColors = Vec<Option<[f32; 3]>>;
/// Frozen pieces are tinted icy blue (linear RGB).
const FROZEN_TINT: [f32; 3] = [0.42, 0.66, 0.92];
/// Deactivated pieces look washed out, as they no longer take part in the simulation.
const DEACTIVATED_TINT: [f32; 3] = [0.62, 0.62, 0.62];

/// How the garment's fabrics look in the 3D view (Display › Garment style).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum GarmentStyle {
    /// Textures, weave and each fabric's render thickness, as authored.
    #[default]
    TexturedThick,
    /// Textures and weave on a thin surface.
    Textured,
    /// Each fabric's plain colour: no texture, weave or thickness.
    Plain,
    /// Textures and weave on a thin surface, drawn see-through over the avatar.
    Translucent,
}

impl GarmentStyle {
    /// The fabrics' looks as drawn in this style.
    pub(super) fn apply(
        self,
        optics: &mut [Option<fashioncraft::garment::appearance::FabricAppearance>],
    ) {
        for look in optics.iter_mut().flatten() {
            if self != Self::TexturedThick {
                look.render_thickness_mm = 0.;
            }
            if self == Self::Plain {
                look.texture = None;
                look.weave = None;
            }
        }
    }
}

/// The unit the body comfort view shows pressures in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum PressureUnit {
    #[default]
    Kpa,
    MmHg,
}

impl PressureUnit {
    /// `pa` in this unit, with the unit: "1.85 kPa", "13.9 mmHg".
    pub(super) fn format(self, pa: f64) -> String {
        let kpa = pa / fashioncraft::body_comfort::PA_PER_KPA;
        match self {
            PressureUnit::Kpa => format!("{kpa:.2} kPa"),
            PressureUnit::MmHg => {
                format!("{:.1} mmHg", kpa * fashioncraft::body_comfort::MMHG_PER_KPA)
            }
        }
    }
}

/// X-ray wireframe opacities accepted.
pub(super) const XRAY_OPACITY: std::ops::RangeInclusive<f32> = 0.0..=0.8;
/// Comfort-map maxima accepted, kPa.
pub(super) const COMFORT_MAX_KPA: std::ops::RangeInclusive<f64> = 0.5..=50.0;

/// What the 3D view draws. Stored in the preferences file.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct GarmentDisplay {
    /// Show the avatar (Shift+A).
    pub(super) avatar: bool,
    /// Show the garment (Shift+C).
    pub(super) garment: bool,
    /// Avatar colour, sRGB.
    pub(super) avatar_color: [u8; 3],
    /// Show the avatar's skin, eyes and hair where it has them (avatars from the library or
    /// made with MakeHuman).
    pub(super) avatar_look: bool,
    /// One distinct colour per piece instead of the fabric colour.
    pub(super) piece_colors: bool,
    /// Tint frozen pieces so their state is visible at a glance.
    pub(super) state_colors: bool,
    /// Strain that reaches the strain map's last colour, in percent.
    pub(super) strain_max_percent: f64,
    /// Blend the strain map's eight colours instead of showing discrete bands.
    pub(super) strain_gradient: bool,
    /// Strain map against each fabric's limit instead of one global range.
    pub(super) strain_fabric: bool,
    /// Reference tension of the fabric mode, in N/m: the tension at which a fabric counts as
    /// stretched to its wearable limit.
    pub(super) reference_tension: f64,
    /// The fit map shows the pressure on the avatar instead of strain or tension.
    pub(super) pressure: bool,
    /// Pressure that reaches the pressure map's last colour, kPa.
    pub(super) pressure_max_kpa: f64,
    /// Show where the garment touches the avatar.
    pub(super) contacts: bool,
    /// Show the pins' heads on the cloth (always shown while pinning).
    pub(super) pins: bool,
    /// Show zippers, topstitching and other trims on the garment.
    pub(super) trims: bool,
    /// Show the graphics printed on the garment.
    pub(super) graphics: bool,
    /// How the fabrics look.
    pub(super) style: GarmentStyle,
    /// Show the pieces' internal lines on the 3D garment.
    pub(super) internal_lines: bool,
    /// Label each piece with its name in the 3D view.
    pub(super) piece_names: bool,
    /// High-quality 3D view: the scene drawn at twice the resolution and averaged down, for
    /// smoother edges and fine wrinkles (four times the pixels to draw).
    pub(super) high_quality: bool,
    /// Technical-flat rendering (Alt+0).
    pub(super) schematic: bool,
    pub(super) schematic_line_px: f32,
    pub(super) schematic_line_color: [u8; 3],
    pub(super) schematic_garment_color: [u8; 3],
    pub(super) schematic_silhouette: bool,
    pub(super) schematic_outlines: bool,
    /// Body comfort view (Alt+8): the contact pressure on the avatar as a thermal map, the
    /// garment as an X-ray wireframe over it.
    pub(super) body_comfort: bool,
    /// X-ray wireframe opacity, 0–0.8.
    pub(super) xray_opacity: f32,
    /// Seams, elastics and free edges drawn as construction lines in the X-ray view.
    pub(super) xray_construction: bool,
    /// Pressure at the comfort map's last colour, kPa.
    pub(super) comfort_max_kpa: f64,
    pub(super) comfort_unit: PressureUnit,
    /// Hotspot ratios against each anatomical zone's limit instead of the 2 kPa reference.
    pub(super) zone_weighting: bool,
    /// EMA factor of the pressure field per completed step, 0–1.
    pub(super) comfort_ema_alpha: f32,
}

/// Reference-tension limits of the fabric strain mode, in N/m.
pub(super) const REFERENCE_TENSION: std::ops::RangeInclusive<f64> = 1.0..=500.0;
/// Pressure-map maxima accepted, kPa.
pub(super) const PRESSURE_MAX_KPA: std::ops::RangeInclusive<f64> = 0.1..=50.0;

impl Default for GarmentDisplay {
    fn default() -> Self {
        Self {
            avatar: true,
            garment: true,
            avatar_color: render::AVATAR_COLOR.map(linear_to_srgb),
            avatar_look: true,
            piece_colors: false,
            state_colors: true,
            strain_max_percent: render::STRAIN_MAX * 100.,
            strain_gradient: true,
            strain_fabric: false,
            reference_tension: 20.,
            pressure: false,
            pressure_max_kpa: 2.,
            contacts: false,
            pins: true,
            trims: true,
            graphics: true,
            style: GarmentStyle::TexturedThick,
            internal_lines: true,
            piece_names: false,
            high_quality: false,
            schematic: false,
            schematic_line_px: 1.5,
            schematic_line_color: [0x1E, 0x1E, 0x22],
            schematic_garment_color: [0xF4, 0xF4, 0xF2],
            schematic_silhouette: true,
            schematic_outlines: true,
            body_comfort: false,
            xray_opacity: 0.28,
            xray_construction: true,
            comfort_max_kpa: 8.,
            comfort_unit: PressureUnit::Kpa,
            zone_weighting: true,
            comfort_ema_alpha: fashioncraft::body_comfort::DEFAULT_EMA_ALPHA as f32,
        }
    }
}

impl GarmentDisplay {
    pub(super) fn sanitize(&mut self) {
        if !self.strain_max_percent.is_finite() {
            self.strain_max_percent = render::STRAIN_MAX * 100.;
        }
        self.strain_max_percent = self
            .strain_max_percent
            .clamp(*STRAIN_MAX_PERCENT.start(), *STRAIN_MAX_PERCENT.end());
        if !self.reference_tension.is_finite() {
            self.reference_tension = 20.;
        }
        self.reference_tension = self
            .reference_tension
            .clamp(*REFERENCE_TENSION.start(), *REFERENCE_TENSION.end());
        if !self.pressure_max_kpa.is_finite() {
            self.pressure_max_kpa = 2.;
        }
        self.pressure_max_kpa = self
            .pressure_max_kpa
            .clamp(*PRESSURE_MAX_KPA.start(), *PRESSURE_MAX_KPA.end());
        if !self.schematic_line_px.is_finite() {
            self.schematic_line_px = 1.5;
        }
        self.schematic_line_px = self.schematic_line_px.clamp(0.5, 8.);
        if !self.xray_opacity.is_finite() {
            self.xray_opacity = 0.28;
        }
        self.xray_opacity = self
            .xray_opacity
            .clamp(*XRAY_OPACITY.start(), *XRAY_OPACITY.end());
        if !self.comfort_max_kpa.is_finite() {
            self.comfort_max_kpa = 8.;
        }
        self.comfort_max_kpa = self
            .comfort_max_kpa
            .clamp(*COMFORT_MAX_KPA.start(), *COMFORT_MAX_KPA.end());
        if !self.comfort_ema_alpha.is_finite() {
            self.comfort_ema_alpha = fashioncraft::body_comfort::DEFAULT_EMA_ALPHA as f32;
        }
        self.comfort_ema_alpha = self.comfort_ema_alpha.clamp(0.05, 1.);
    }
}

/// Transient 3D view state: the isolated pieces, captured when isolation starts.
#[derive(Default)]
pub(super) struct View3d {
    /// `Some` while isolating; the set is the selection at the moment isolation started and does
    /// not follow later selection changes. An empty set leaves the 3D view empty.
    pub(super) isolated: Option<BTreeSet<String>>,
}

fn linear_to_srgb(v: f32) -> u8 {
    let s = if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1. / 2.4) - 0.055
    };
    (s.clamp(0., 1.) * 255.).round() as u8
}

pub(super) fn srgb_to_linear(c: [u8; 3]) -> [f32; 3] {
    c.map(|v| {
        let s = f32::from(v) / 255.;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    })
}

/// "1 piece", "3 pieces".
pub(super) fn pieces(count: usize) -> String {
    counted(count, "piece", "pieces")
}

/// "1 guide", "3 guides": a count with the right noun form.
pub(super) fn counted(count: usize, one: &str, many: &str) -> String {
    if count == 1 {
        format!("1 {one}")
    } else {
        format!("{count} {many}")
    }
}

/// Per-triangle visibility, or `None` when every triangle is shown.
pub(super) fn face_mask(
    panels: &[PanelRange],
    triangle_count: usize,
    garment: bool,
    isolated: Option<&BTreeSet<String>>,
) -> Option<Vec<bool>> {
    if garment && isolated.is_none() {
        return None;
    }
    let mut shown = vec![false; triangle_count];
    if garment {
        for panel in panels {
            if isolated.is_none_or(|set| set.contains(&panel.id)) {
                shown[panel.triangles.clone()].fill(true);
            }
        }
    }
    Some(shown)
}

/// A distinct, stable colour for the piece at `index` (golden-ratio hue steps), linear RGB.
pub(super) fn piece_color(index: usize) -> [f32; 3] {
    let hue = (index as f32 * 0.618_034).fract();
    let (s, v) = (0.45, 0.85);
    let h = hue * 6.;
    let c = v * s;
    let x = c * (1. - (h % 2. - 1.).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.),
        1 => (x, c, 0.),
        2 => (0., c, x),
        3 => (0., x, c),
        4 => (x, 0., c),
        _ => (c, 0., x),
    };
    let m = v - c;
    srgb_to_linear([r + m, g + m, b + m].map(|u| (u.clamp(0., 1.) * 255.).round() as u8))
}

/// Per-triangle base colours: piece colours and the frozen tint, or `None` when neither applies.
pub(super) fn face_colors(
    panels: &[PanelRange],
    triangle_count: usize,
    piece_colors: bool,
    frozen: Option<&BTreeSet<String>>,
) -> Option<FaceColors> {
    if !piece_colors && frozen.is_none_or(BTreeSet::is_empty) {
        return None;
    }
    let mut colors = vec![None; triangle_count];
    for (index, panel) in panels.iter().enumerate() {
        let color = if frozen.is_some_and(|set| set.contains(&panel.id)) {
            Some(FROZEN_TINT)
        } else if piece_colors {
            Some(piece_color(index))
        } else {
            None
        };
        colors[panel.triangles.clone()].fill(color);
    }
    Some(colors)
}

impl Atelier {
    fn display_mask(&self) -> Option<Vec<bool>> {
        face_mask(
            &self.scene.garment.panels,
            self.scene.garment.mesh.triangles.len(),
            self.prefs.garment_display.garment,
            self.authoring.view3d.isolated.as_ref(),
        )
    }

    /// Whether a cloth triangle is drawn, and therefore pickable, in the 3D view.
    pub(super) fn cloth_face_shown(&self, face: usize) -> bool {
        let display = &self.prefs.garment_display;
        if !display.garment {
            return false;
        }
        let Some(isolated) = &self.authoring.view3d.isolated else {
            return true;
        };
        self.scene
            .garment
            .panels
            .iter()
            .find(|p| p.triangles.contains(&face))
            .is_some_and(|p| isolated.contains(&p.id))
    }

    /// Whether a piece is drawn, and therefore pickable, in the 3D view.
    pub(super) fn panel_shown_3d(&self, panel: &str) -> bool {
        self.prefs.garment_display.garment
            && self
                .authoring
                .view3d
                .isolated
                .as_ref()
                .is_none_or(|set| set.contains(panel))
    }

    /// Whether the avatar is drawn and blocks 3D picking.
    pub(super) fn avatar_shown(&self) -> bool {
        self.prefs.garment_display.avatar && !self.project.avatar_removed
    }

    /// The per-triangle arrays the renderer borrows for one frame.
    pub(super) fn display_buffers(&self) -> (Option<Vec<bool>>, Option<FaceColors>) {
        let display = &self.prefs.garment_display;
        let frozen: BTreeSet<String> = if display.state_colors {
            self.project
                .template
                .frozen_panels
                .iter()
                .map(|f| f.panel.clone())
                .collect()
        } else {
            BTreeSet::new()
        };
        let mut colors = face_colors(
            &self.scene.garment.panels,
            self.scene.garment.mesh.triangles.len(),
            display.piece_colors,
            Some(&frozen),
        );
        let deactivated: BTreeSet<&str> = self
            .project
            .template
            .deactivated_panels
            .iter()
            .map(|d| d.panel.as_str())
            .collect();
        if display.state_colors && !deactivated.is_empty() {
            let colors =
                colors.get_or_insert_with(|| vec![None; self.scene.garment.mesh.triangles.len()]);
            for panel in &self.scene.garment.panels {
                if deactivated.contains(panel.id.as_str()) {
                    colors[panel.triangles.clone()].fill(Some(DEACTIVATED_TINT));
                }
            }
        }
        (self.display_mask(), colors)
    }

    /// Start or stop isolating the current selection (Shift+I).
    pub(super) fn toggle_isolation(&mut self) {
        let ui_lang = self.prefs.language;
        if self.authoring.view3d.isolated.take().is_some() {
            self.status = i18n::tr(ui_lang, "Isolation ended: every piece is shown again").into();
            return;
        }
        let selected: BTreeSet<String> = self.selected_panels().into_iter().collect();
        self.status = if selected.is_empty() {
            "Isolating an empty selection: the 3D view stays empty until Shift+I".into()
        } else {
            format!(
                "Isolated {} in 3D · Shift+I shows every piece again",
                pieces(selected.len())
            )
        };
        self.authoring.view3d.isolated = Some(selected);
    }

    /// The renderer options these display choices amount to.
    pub(super) fn strain_mode(&self) -> render::StrainMode {
        let display = &self.prefs.garment_display;
        if display.pressure {
            render::StrainMode::Pressure {
                max_pa: display.pressure_max_kpa * 1000.,
            }
        } else if display.strain_fabric {
            render::StrainMode::Fabric {
                reference_n_per_m: display.reference_tension,
            }
        } else {
            render::StrainMode::Global
        }
    }

    pub(super) fn schematic_options(&self) -> Option<render::Schematic> {
        let display = &self.prefs.garment_display;
        display.schematic.then(|| render::Schematic {
            garment_color: srgb_to_linear(display.schematic_garment_color),
            line_color: srgb_to_linear(display.schematic_line_color),
            line_px: display.schematic_line_px,
            silhouette: display.schematic_silhouette,
            outlines: display.schematic_outlines,
        })
    }

    /// Shift+A, Shift+C, Shift+I, Alt+7, Alt+8 and Alt+0, unless a text field has the
    /// keyboard.
    pub(super) fn garment_display_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        let (avatar, garment, isolate, strain, schematic, comfort) = ctx.input(|i| {
            let shift = i.modifiers.shift && !i.modifiers.command && !i.modifiers.alt;
            let alt = i.modifiers.alt && !i.modifiers.command;
            (
                shift && i.key_pressed(egui::Key::A),
                shift && i.key_pressed(egui::Key::C),
                shift && i.key_pressed(egui::Key::I),
                alt && i.key_pressed(egui::Key::Num7),
                alt && i.key_pressed(egui::Key::Num0),
                alt && i.key_pressed(egui::Key::Num8),
            )
        });
        let display = &mut self.prefs.garment_display;
        if comfort {
            display.body_comfort = !display.body_comfort;
        }
        if avatar {
            display.avatar = !display.avatar;
        }
        if garment {
            display.garment = !display.garment;
        }
        if strain {
            self.heat = !self.heat;
        }
        if schematic {
            display.schematic = !display.schematic;
        }
        if isolate {
            self.toggle_isolation();
        }
    }

    /// The "Display" part of the 3D view's settings menu.
    pub(super) fn garment_display_controls(&mut self, ui: &mut egui::Ui) {
        let ui_lang = self.prefs.language;
        ui.separator();
        ui.strong(i18n::tr(ui_lang, "Display"));
        let avatar_label = format!(
            "{} · {}",
            i18n::tr(ui_lang, "Avatar"),
            self.tool_keys(commands::CommandId::ToggleAvatar)
        );
        let garment_label = format!(
            "{} · {}",
            i18n::tr(ui_lang, "Garment"),
            self.tool_keys(commands::CommandId::ToggleGarment)
        );
        let strain_label = format!(
            "{} · {}",
            i18n::tr(ui_lang, "Strain map"),
            self.tool_keys(commands::CommandId::StrainMap)
        );
        let display = &mut self.prefs.garment_display;
        ui.horizontal(|ui| {
            ui.checkbox(&mut display.avatar, avatar_label);
            ui.color_edit_button_srgb(&mut display.avatar_color)
                .on_hover_text(i18n::tr(ui_lang, "Avatar colour"));
            for (name, linear) in [
                ("Skin", render::AVATAR_COLOR),
                ("Grey", render::AVATAR_GREY),
            ] {
                if ui.small_button(i18n::tr(ui_lang, name)).clicked() {
                    display.avatar_color = linear.map(linear_to_srgb);
                }
            }
        });
        ui.checkbox(
            &mut display.avatar_look,
            i18n::tr(ui_lang, "Skin, eyes and hair"),
        )
        .on_hover_text(i18n::tr(
            ui_lang,
            "The avatar's skin, eyes and hair, where it has them (library and MakeHuman avatars)",
        ));
        ui.checkbox(&mut display.garment, garment_label);
        ui.checkbox(
            &mut display.piece_colors,
            i18n::tr(ui_lang, "Random piece colours"),
        )
        .on_hover_text(i18n::tr(
            ui_lang,
            "One distinct colour per piece instead of the fabric colour",
        ));
        ui.checkbox(
            &mut display.state_colors,
            i18n::tr(ui_lang, "Tint frozen and deactivated pieces"),
        );
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.heat, strain_label);
            ui.add(
                egui::DragValue::new(&mut display.strain_max_percent)
                    .range(STRAIN_MAX_PERCENT)
                    .speed(0.5)
                    .fixed_decimals(1)
                    .prefix("max ")
                    .suffix(" %"),
            )
            .on_hover_text(i18n::tr(
                ui_lang,
                "Strain that reaches the last of the eight colours",
            ));
        });
        ui.horizontal(|ui| {
            ui.add_space(22.);
            ui.selectable_value(
                &mut display.strain_gradient,
                true,
                i18n::tr(ui_lang, "Gradient"),
            );
            ui.selectable_value(
                &mut display.strain_gradient,
                false,
                i18n::tr(ui_lang, "Bands"),
            );
            ui.separator();
            let (global, fabric) = (
                !display.pressure && !display.strain_fabric,
                !display.pressure && display.strain_fabric,
            );
            if ui
                .selectable_label(global, i18n::tr(ui_lang, "Global"))
                .on_hover_text(i18n::tr(
                    ui_lang,
                    "|stretch − 1| against the same range for every fabric",
                ))
                .clicked()
            {
                display.pressure = false;
                display.strain_fabric = false;
            }
            if ui
                .selectable_label(fabric, i18n::tr(ui_lang, "Fabric"))
                .on_hover_text(i18n::tr(
                    ui_lang,
                    "Estimated tension against each fabric's limit: stiff fabrics reach it sooner",
                ))
                .clicked()
            {
                display.pressure = false;
                display.strain_fabric = true;
            }
            if ui
                .selectable_label(display.pressure, i18n::tr(ui_lang, "Pressure"))
                .on_hover_text(i18n::tr(
                    ui_lang,
                    "Pressure on the avatar where the garment touches it: each fibre's tension times the curvature along it",
                ))
                .clicked()
            {
                display.pressure = true;
            }
        });
        if display.pressure {
            ui.horizontal(|ui| {
                ui.add_space(22.);
                ui.label(i18n::tr(ui_lang, "Last colour at"));
                ui.add(
                    egui::DragValue::new(&mut display.pressure_max_kpa)
                        .range(PRESSURE_MAX_KPA)
                        .speed(0.05)
                        .fixed_decimals(2)
                        .suffix(" kPa"),
                );
            });
        }
        if display.strain_fabric && !display.pressure {
            ui.horizontal(|ui| {
                ui.add_space(22.);
                ui.label(i18n::tr(ui_lang, "Limit tension"));
                ui.add(
                    egui::DragValue::new(&mut display.reference_tension)
                        .range(REFERENCE_TENSION)
                        .speed(0.5)
                        .fixed_decimals(1)
                        .suffix(" N/m"),
                )
                .on_hover_text(i18n::tr(
                    ui_lang,
                    "Tension at which a fabric counts as stretched to its wearable limit (100 %)",
                ));
            });
        }
        ui.checkbox(&mut display.contacts, i18n::tr(ui_lang, "Contact points"))
            .on_hover_text(i18n::tr(ui_lang, "Cloth touching the avatar, in red"));
        ui.horizontal(|ui| {
            ui.checkbox(
                &mut display.schematic,
                i18n::tr(ui_lang, "Technical view · Alt+0"),
            )
            .on_hover_text(i18n::tr(
                ui_lang,
                "A flat sketch: plain garment colour with outline and silhouette lines",
            ));
            if display.schematic {
                ui.color_edit_button_srgb(&mut display.schematic_garment_color)
                    .on_hover_text(i18n::tr(ui_lang, "Garment colour"));
                ui.color_edit_button_srgb(&mut display.schematic_line_color)
                    .on_hover_text(i18n::tr(ui_lang, "Line colour"));
            }
        });
        if display.schematic {
            ui.horizontal(|ui| {
                ui.add_space(22.);
                ui.add(
                    egui::DragValue::new(&mut display.schematic_line_px)
                        .range(0.5..=8.0)
                        .speed(0.05)
                        .fixed_decimals(1)
                        .suffix(" px"),
                )
                .on_hover_text(i18n::tr(ui_lang, "Line width on screen"));
                ui.checkbox(&mut display.schematic_outlines, i18n::tr(ui_lang, "Edges"));
                ui.checkbox(
                    &mut display.schematic_silhouette,
                    i18n::tr(ui_lang, "Silhouette"),
                );
            });
        }
        body_comfort_controls(ui, display, ui_lang);
        let isolating = self.authoring.view3d.isolated.is_some();
        if ui
            .selectable_label(isolating, i18n::tr(ui_lang, "Isolate selection · Shift+I"))
            .on_hover_text(i18n::tr(
                ui_lang,
                "Show only the pieces selected now; press again to show every piece",
            ))
            .clicked()
        {
            self.toggle_isolation();
        }
    }

    /// Strain-map legend in the 3D view's lower-left corner: the colour bar as drawn (gradient
    /// or eight bands) with its 0 %, middle and maximum marks.
    pub(super) fn paint_strain_legend(&self, painter: &egui::Painter, rect: egui::Rect) {
        let display = &self.prefs.garment_display;
        let (max, title, suffix) = if display.pressure {
            (
                display.pressure_max_kpa,
                "Pressure on the body · tension × curvature",
                " kPa",
            )
        } else if display.strain_fabric {
            (
                100.,
                "Fabric limit · tension ÷ limit tension",
                i18n::tr_ui(" % of limit"),
            )
        } else {
            (display.strain_max_percent, "Strain |stretch − 1|", " %")
        };
        // Pressures are fractions of a kPa; strains whole percent.
        let number = |v: f64| {
            if display.pressure {
                format!("{v:.2}")
            } else {
                format!("{v:.0}")
            }
        };
        let tick = |v: f64| {
            format!(
                "{} {}",
                number(v),
                if display.pressure { "kPa" } else { "%" }
            )
        };
        let bar = egui::vec2(176., 12.);
        let origin = rect.left_bottom() + egui::vec2(12., -12. - bar.y);
        let font = egui::FontId::proportional(10.);
        let text = Color32::from_gray(0xE8);
        let color = |c: [f32; 3]| {
            let s = c.map(linear_to_srgb);
            Color32::from_rgb(s[0], s[1], s[2])
        };
        painter.text(
            origin + egui::vec2(0., -16.),
            egui::Align2::LEFT_BOTTOM,
            i18n::tr_ui(title),
            egui::FontId::proportional(11.),
            text,
        );
        let bands = render::STRAIN_BANDS.len();
        if display.strain_gradient {
            // Colour k sits at k/7 of the bar; neighbouring stops are blended per vertex.
            let mut mesh = egui::Mesh::default();
            for (k, c) in render::STRAIN_BANDS.iter().enumerate() {
                let x = origin.x + bar.x * k as f32 / (bands - 1) as f32;
                mesh.colored_vertex(egui::pos2(x, origin.y), color(*c));
                mesh.colored_vertex(egui::pos2(x, origin.y + bar.y), color(*c));
            }
            for k in 0..bands as u32 - 1 {
                let i = 2 * k;
                mesh.add_triangle(i, i + 1, i + 2);
                mesh.add_triangle(i + 1, i + 3, i + 2);
            }
            painter.add(egui::Shape::mesh(mesh));
        } else {
            let swatch = egui::vec2(bar.x / bands as f32, bar.y);
            for (band, c) in render::STRAIN_BANDS.iter().enumerate() {
                let min = origin + egui::vec2(band as f32 * swatch.x, 0.);
                painter.rect_filled(egui::Rect::from_min_size(min, swatch), 0., color(*c));
            }
        }
        for (fraction, align) in [
            (0., egui::Align2::LEFT_BOTTOM),
            (0.5, egui::Align2::CENTER_BOTTOM),
        ] {
            painter.text(
                origin + egui::vec2(bar.x * fraction, -2.),
                align,
                tick(max * fraction as f64),
                font.clone(),
                text,
            );
        }
        painter.text(
            origin + egui::vec2(bar.x + 4., bar.y * 0.5),
            egui::Align2::LEFT_CENTER,
            format!("≥ {}{suffix}", number(max)),
            font,
            text,
        );
    }

    /// Strain readout for the cloth under the pointer while the strain map is shown: the most
    /// stretched direction, its stretch and, in fabric mode, the share of the limit.
    pub(super) fn paint_strain_readout(
        &self,
        painter: &egui::Painter,
        rect: egui::Rect,
        pointer: egui::Pos2,
    ) {
        let (origin, dir) = self.camera.ray(pointer, rect);
        let garment = &self.scene.garment;
        let mut best: Option<(f64, usize)> = None;
        for (face, t) in garment.mesh.triangles.iter().enumerate() {
            if !self.cloth_face_shown(face) {
                continue;
            }
            if let Some((d, _)) = fashioncraft::picking::ray_triangle(
                origin,
                dir,
                t.vertices.map(|i| self.scene.state.x[i]),
            ) && best.is_none_or(|(b, _)| d < b)
            {
                best = Some((d, face));
            }
        }
        let Some((distance, face)) = best else {
            return;
        };
        if self.avatar_shown()
            && self
                .scene
                .collider
                .occludes_ray(origin, dir, distance - 1e-5)
        {
            return;
        }
        let t = &garment.mesh.triangles[face];
        let material = &garment.materials[t.material];
        let text = strain_readout(
            fashioncraft::energy::stretches(&self.scene.state.x, t, material),
            material,
            self.strain_mode(),
        );
        let galley = painter.layout_no_wrap(text, egui::FontId::proportional(11.), Color32::WHITE);
        let at = pointer + egui::vec2(14., 14.);
        let frame = egui::Rect::from_min_size(at, galley.size()).expand(4.);
        painter.rect_filled(frame, 3., Color32::from_black_alpha(190));
        painter.galley(at, galley, Color32::WHITE);
    }
}

/// "Weft · stretch 4.2 % · 61 % of limit": the most stretched direction and its values.
pub(super) fn strain_readout(
    stretch: [f64; 2],
    material: &fashioncraft::model::Material,
    mode: render::StrainMode,
) -> String {
    let tension = render::fibre_tension(stretch, material);
    let (name, index) = match mode {
        render::StrainMode::Fabric { .. } if tension[1] > tension[0] => ("Weft", 1),
        render::StrainMode::Fabric { .. } => ("Warp", 0),
        render::StrainMode::Pressure { .. } if tension[1] > tension[0] => ("Weft", 1),
        render::StrainMode::Pressure { .. } => ("Warp", 0),
        render::StrainMode::Global if (stretch[1] - 1.).abs() > (stretch[0] - 1.).abs() => {
            ("Weft", 1)
        }
        render::StrainMode::Global => ("Warp", 0),
    };
    let elongation = (stretch[index] - 1.) * 100.;
    let name = i18n::tr_ui(name);
    match mode {
        render::StrainMode::Fabric { reference_n_per_m } => i18n::trf!(
            "{name} · stretch {elongation:+.1} % · {:.0} % of limit",
            tension[index] / reference_n_per_m.max(1e-9) * 100.
        ),
        render::StrainMode::Global => i18n::trf!(
            "{name} · stretch {elongation:+.1} %",
            name = name,
            elongation = elongation
        ),
        render::StrainMode::Pressure { .. } => i18n::trf!(
            "{name} · stretch {elongation:+.1} % · tension {:.0} N/m",
            tension[index]
        ),
    }
}

impl Atelier {
    /// The display capsules floating at the top-left corner of the 3D view, as desktop cloth
    /// tools have them: each icon opens a menu of what it governs, with a check on what is
    /// shown. Render (quality and garment style), what is shown (garment, trims, avatar), the
    /// maps, and isolating the selection.
    pub(super) fn display_overlay(&mut self, ctx: &egui::Context, rect: egui::Rect) {
        self.display_capsules(
            ctx,
            "display_overlay",
            rect.min + egui::vec2(10., 10.),
            &DISPLAY_GROUPS,
        );
    }

    /// The corners of the 3D view: the world axes at the bottom left, as a camera reads them,
    /// and a quiet label at the bottom right naming what is chosen (a seam and its type, or
    /// the pieces).
    pub(super) fn paint_view_corners_3d(&self, ui: &egui::Ui, rect: egui::Rect) {
        let painter = ui.painter().with_clip_rect(rect);
        let matrix = self.camera.matrix(rect.width() / rect.height());
        let target = self.camera.target.as_dvec3();
        let reach = f64::from(self.camera.distance.max(0.01)) * 0.1;
        let origin = rect.left_bottom() + egui::vec2(30., -30.);
        let center = super::gizmo::project_matrix(matrix, rect, target);
        let axes = [
            (glam::DVec3::X, "X", Color32::from_rgb(0xE5, 0x53, 0x4B)),
            (glam::DVec3::Y, "Y", Color32::from_rgb(0x57, 0xAB, 0x5A)),
            (glam::DVec3::Z, "Z", Color32::from_rgb(0x53, 0x9B, 0xF5)),
        ];
        for (axis, name, color) in axes {
            let Some(direction) = center
                .zip(super::gizmo::project_matrix(
                    matrix,
                    rect,
                    target + axis * reach,
                ))
                .map(|(a, b)| b - a)
            else {
                continue;
            };
            // An axis pointing straight at the camera shrinks to a dot, as it should.
            let length = direction.length();
            let end = if length > 1e-3 {
                origin + direction / length * 20. * (length / (length + 4.))
            } else {
                origin
            };
            painter.line_segment([origin, end], egui::Stroke::new(2., color));
            painter.text(
                end + (end - origin).normalized() * 7.,
                egui::Align2::CENTER_CENTER,
                name,
                egui::FontId::proportional(9.5),
                color,
            );
        }
        let ui_lang = self.prefs.language;
        let chosen = if let Some(seam) = self
            .authoring
            .selection
            .seam
            .as_ref()
            .and_then(|id| self.project.template.seams.iter().find(|s| &s.id == id))
        {
            Some(format!(
                "{} · {}:{}",
                i18n::seam_display_name(ui_lang, &seam.id),
                1 + seam.a_tail.len(),
                1 + seam.b_tail.len()
            ))
        } else if self.authoring.selection.panels.len() > 1 {
            Some(pieces(self.authoring.selection.panels.len()))
        } else {
            self.authoring.selected.as_ref().and_then(|id| {
                self.project
                    .template
                    .panels
                    .iter()
                    .find(|p| &p.id == id)
                    .map(|p| i18n::piece_display_name(ui_lang, &p.name))
            })
        };
        if let Some(text) = chosen {
            let galley = painter.layout_no_wrap(
                text,
                egui::FontId::proportional(11.),
                Color32::from_white_alpha(220),
            );
            let size = galley.size() + egui::vec2(16., 6.);
            let place = super::workspace::clear_of_capsule(
                ui.ctx(),
                "garment-capsule",
                egui::Rect::from_min_size(rect.right_bottom() - size - egui::vec2(12., 10.), size),
            );
            painter.rect_filled(
                place,
                size.y * 0.5,
                Color32::from_rgba_unmultiplied(28, 29, 32, 150),
            );
            painter.galley(place.min + egui::vec2(8., 3.), galley, Color32::WHITE);
        }
    }

    /// Vertical icon rail docked to the right edge of the 2D pattern board: pattern
    /// information, board surface, rulers and guides, snapping and locking. Sitting outside
    /// the canvas keeps the whole drawing surface unobstructed.
    pub(super) fn board_display_rail(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        rail: egui::Rect,
    ) {
        if rail.width() < 20. || rail.height() < 20. {
            return;
        }
        let visuals = ui.visuals().clone();
        let painter = ui.painter();
        painter.rect_filled(rail, 0., visuals.panel_fill);
        painter.line_segment(
            [rail.left_top(), rail.left_bottom()],
            egui::Stroke::new(1., visuals.widgets.noninteractive.bg_stroke.color),
        );
        let inner = rail.shrink2(egui::vec2(4., 8.));
        let ui_lang = self.prefs.language;
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(inner)
                .layout(egui::Layout::top_down(egui::Align::Center)),
            |ui| {
                ui.spacing_mut().item_spacing.y = 4.;
                for (gi, group) in BOARD_DISPLAY_GROUPS.iter().enumerate() {
                    if gi > 0 {
                        ui.add_space(3.);
                        let (sep, _) =
                            ui.allocate_exact_size(egui::vec2(22., 1.), egui::Sense::hover());
                        ui.painter().line_segment(
                            [sep.left_center(), sep.right_center()],
                            egui::Stroke::new(1., visuals.widgets.noninteractive.bg_stroke.color),
                        );
                        ui.add_space(3.);
                    }
                    for menu in group.iter() {
                        self.display_menu(ui, ctx, menu, ui_lang);
                    }
                }
            },
        );
    }

    fn display_capsules(
        &mut self,
        ctx: &egui::Context,
        id: &str,
        at: egui::Pos2,
        groups: &[&[DisplayMenu]],
    ) {
        let ui_lang = self.prefs.language;
        egui::Area::new(egui::Id::new(id))
            .fixed_pos(at)
            .order(egui::Order::Middle)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.;
                    for group in groups {
                        let visuals = ui.visuals();
                        egui::Frame::new()
                            .fill(visuals.window_fill.gamma_multiply(0.88))
                            .stroke(egui::Stroke::new(
                                1.,
                                visuals.widgets.noninteractive.bg_stroke.color,
                            ))
                            .corner_radius(9.)
                            .inner_margin(3.)
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing.x = 2.;
                                for menu in group.iter() {
                                    self.display_menu(ui, ctx, menu, ui_lang);
                                }
                            });
                    }
                });
            });
    }

    /// Whether a display setting kept outside the command registry is on.
    fn view_checked(&self, kind: ViewToggle) -> bool {
        let viewport = &self.prefs.viewport;
        let pattern = &self.prefs.pattern_display;
        let board = &self.authoring.board;
        match kind {
            ViewToggle::Wireframe => self.wire,
            ViewToggle::SeamLinks => self.seam_links,
            ViewToggle::Floor => viewport.floor,
            ViewToggle::Grid => viewport.grid,
            ViewToggle::Shadow => viewport.shadow,
            ViewToggle::Smooth => {
                viewport.anti_aliasing == crate::render::appearance::AntiAliasing::Msaa4
            }
            ViewToggle::PieceNames2d => pattern.names,
            ViewToggle::Lengths2d => pattern.lengths,
            ViewToggle::Measurements2d => pattern.measurements,
            ViewToggle::BoardGrid => pattern.grid,
            ViewToggle::PaperBoard => pattern.paper,
            ViewToggle::Silhouette => pattern.silhouette,
            ViewToggle::Rulers => pattern.rulers,
            ViewToggle::Guides => pattern.guides,
            ViewToggle::SnapGrid => board.snap,
            ViewToggle::SmartGuides => board.smart_guides,
        }
    }

    fn toggle_view(&mut self, kind: ViewToggle) {
        let viewport = &mut self.prefs.viewport;
        let pattern = &mut self.prefs.pattern_display;
        let board = &mut self.authoring.board;
        match kind {
            ViewToggle::Wireframe => self.wire = !self.wire,
            ViewToggle::SeamLinks => self.seam_links = !self.seam_links,
            ViewToggle::Floor => viewport.floor = !viewport.floor,
            ViewToggle::Grid => viewport.grid = !viewport.grid,
            ViewToggle::Shadow => viewport.shadow = !viewport.shadow,
            ViewToggle::Smooth => {
                use crate::render::appearance::AntiAliasing;
                viewport.anti_aliasing = if viewport.anti_aliasing == AntiAliasing::Msaa4 {
                    AntiAliasing::Off
                } else {
                    AntiAliasing::Msaa4
                }
            }
            ViewToggle::PieceNames2d => pattern.names = !pattern.names,
            ViewToggle::Lengths2d => pattern.lengths = !pattern.lengths,
            ViewToggle::Measurements2d => pattern.measurements = !pattern.measurements,
            ViewToggle::BoardGrid => pattern.grid = !pattern.grid,
            ViewToggle::PaperBoard => pattern.paper = !pattern.paper,
            ViewToggle::Silhouette => pattern.silhouette = !pattern.silhouette,
            ViewToggle::Rulers => pattern.rulers = !pattern.rulers,
            ViewToggle::Guides => pattern.guides = !pattern.guides,
            ViewToggle::SnapGrid => board.snap = !board.snap,
            ViewToggle::SmartGuides => board.smart_guides = !board.smart_guides,
        }
        self.prefs_dirty = true;
    }

    /// One icon of the display capsules and the menu it opens (or, for a single toggle, the
    /// toggle itself).
    fn display_menu(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        menu: &DisplayMenu,
        ui_lang: i18n::Language,
    ) {
        let on = menu.items.iter().any(|item| match *item {
            DisplayItem::Cmd(id, ..) => menu.lit_by.contains(&id) && self.command_checked(id),
            DisplayItem::View(kind, ..) => {
                menu.lit_views.contains(&kind) && self.view_checked(kind)
            }
            DisplayItem::Sep => false,
        });
        let single = menu.items.len() == 1;
        let response =
            super::icons::icon_only(ui, menu.icon, 26., on, i18n::tr(ui_lang, menu.title));
        if single {
            if response.clicked()
                && let DisplayItem::Cmd(id, ..) = menu.items[0]
            {
                self.invoke_command(id, ctx);
            }
            return;
        }
        let width = menu
            .items
            .iter()
            .map(|item| match *item {
                DisplayItem::Cmd(id, _, label) => {
                    super::icons::menu_row_width(ui, i18n::tr(ui_lang, label), &self.tool_keys(id))
                        + 22.
                }
                DisplayItem::View(_, _, label) => {
                    super::icons::menu_row_width(ui, i18n::tr(ui_lang, label), "") + 22.
                }
                DisplayItem::Sep => 0.,
            })
            .fold(230., f32::max);
        egui::Popup::menu(&response).show(|ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing.y = 1.;
            ui.add_space(2.);
            ui.label(egui::RichText::new(i18n::tr(ui_lang, menu.title)).strong());
            ui.separator();
            for item in menu.items {
                match *item {
                    DisplayItem::Cmd(id, icon, label) => {
                        let keys = self.tool_keys(id);
                        if super::icons::check_row(
                            ui,
                            self.command_checked(id),
                            icon,
                            i18n::tr(ui_lang, label),
                            &keys,
                        )
                        .clicked()
                        {
                            self.invoke_command(id, ctx);
                        }
                    }
                    DisplayItem::View(kind, icon, label) => {
                        if super::icons::check_row(
                            ui,
                            self.view_checked(kind),
                            icon,
                            i18n::tr(ui_lang, label),
                            "",
                        )
                        .clicked()
                        {
                            self.toggle_view(kind);
                        }
                    }
                    DisplayItem::Sep => {
                        ui.separator();
                    }
                }
            }
        });
    }
}

/// A display setting kept outside the command registry.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ViewToggle {
    Wireframe,
    SeamLinks,
    Floor,
    Grid,
    Shadow,
    Smooth,
    PieceNames2d,
    Lengths2d,
    Measurements2d,
    BoardGrid,
    PaperBoard,
    Silhouette,
    Rulers,
    Guides,
    SnapGrid,
    SmartGuides,
}

#[derive(Clone, Copy)]
enum DisplayItem {
    Cmd(super::commands::CommandId, super::icons::Icon, &'static str),
    View(ViewToggle, super::icons::Icon, &'static str),
    Sep,
}

/// One icon of the display capsules: its menu, and which of its items light the icon up.
struct DisplayMenu {
    icon: super::icons::Icon,
    title: &'static str,
    items: &'static [DisplayItem],
    lit_by: &'static [super::commands::CommandId],
    lit_views: &'static [ViewToggle],
}

mod display_groups {
    use super::super::commands::CommandId as C;
    use super::super::icons::Icon;
    use super::DisplayItem::{Cmd, Sep, View};
    use super::{DisplayMenu, ViewToggle};

    pub(super) const RENDER: &[DisplayMenu] = &[
        DisplayMenu {
            icon: Icon::Gem,
            title: "Render quality (3D view)",
            items: &[
                Cmd(C::HighQualityView, Icon::Gem, "High-quality 3D view"),
                View(ViewToggle::Smooth, Icon::Curve, "Smooth edges"),
                Sep,
                View(ViewToggle::Shadow, Icon::Shadow, "Soft ground shadow"),
                View(ViewToggle::Floor, Icon::Floor, "Floor"),
                View(ViewToggle::Grid, Icon::Grid, "Floor grid"),
            ],
            lit_by: &[C::HighQualityView],
            lit_views: &[],
        },
        DisplayMenu {
            icon: Icon::Fabric,
            title: "Garment style",
            items: &[
                Cmd(
                    C::StyleTexturedThick,
                    Icon::Fabric,
                    "Textured with thickness",
                ),
                Cmd(C::StyleTextured, Icon::Texture, "Textured"),
                Cmd(C::StylePlain, Icon::Swatch, "Plain colour"),
                Cmd(C::StyleTranslucent, Icon::Layers, "Translucent"),
                Sep,
                Cmd(C::TechnicalView, Icon::Technical, "Technical view"),
                View(ViewToggle::Wireframe, Icon::Triangles, "Wireframe"),
            ],
            lit_by: &[],
            lit_views: &[],
        },
    ];

    pub(super) const SHOW: &[DisplayMenu] = &[
        DisplayMenu {
            icon: Icon::Garment,
            title: "Show garment",
            items: &[
                Cmd(C::ToggleGarment, Icon::Garment, "Show garment"),
                Sep,
                Cmd(
                    C::ShowInternalLines,
                    Icon::InternalLine,
                    "Show internal lines",
                ),
                Cmd(C::ShowGraphics, Icon::Graphic, "Show graphics"),
                Cmd(C::ShowPieceNames, Icon::Tag, "Show piece names"),
                View(ViewToggle::SeamLinks, Icon::Seam, "Seam links"),
                Cmd(C::RandomPieceColours, Icon::Colours, "Random piece colours"),
            ],
            lit_by: &[C::ToggleGarment],
            lit_views: &[],
        },
        DisplayMenu {
            icon: Icon::Button,
            title: "Show trims and pins",
            items: &[
                Cmd(C::ShowTrims, Icon::Button, "Show trims"),
                Cmd(C::ShowPins, Icon::Pin, "Show pins"),
            ],
            lit_by: &[C::ShowTrims],
            lit_views: &[],
        },
        DisplayMenu {
            icon: Icon::Avatar,
            title: "Show avatar",
            items: &[
                Cmd(C::ToggleAvatar, Icon::Avatar, "Show avatar"),
                Sep,
                Cmd(C::ToggleSkeleton, Icon::Skeleton, "Show joints"),
                Cmd(
                    C::ToggleArrangementPoints,
                    Icon::Points,
                    "Show arrangement points",
                ),
            ],
            lit_by: &[C::ToggleAvatar],
            lit_views: &[],
        },
    ];

    pub(super) const MAPS: &[DisplayMenu] = &[DisplayMenu {
        icon: Icon::Gradient,
        title: "Maps",
        items: &[
            Cmd(C::StrainMap, Icon::Gradient, "Strain map"),
            Cmd(C::StressMap, Icon::Force, "Stress map"),
            Cmd(C::PressureMap, Icon::Pressure, "Pressure map"),
        ],
        lit_by: &[C::StrainMap, C::StressMap, C::PressureMap],
        lit_views: &[],
    }];

    pub(super) const PATTERN_INFO: &[DisplayMenu] = &[
        DisplayMenu {
            icon: Icon::Tag,
            title: "Pattern information",
            items: &[
                View(ViewToggle::PieceNames2d, Icon::Tag, "Piece names"),
                View(ViewToggle::Lengths2d, Icon::Dimension, "Segment lengths"),
                View(ViewToggle::Measurements2d, Icon::Measure, "2D measurements"),
            ],
            lit_by: &[],
            lit_views: &[ViewToggle::Lengths2d],
        },
        DisplayMenu {
            icon: Icon::Page,
            title: "Pattern board",
            items: &[
                View(ViewToggle::PaperBoard, Icon::Page, "Paper / cutting table"),
                View(ViewToggle::BoardGrid, Icon::Grid, "Grid"),
                View(ViewToggle::Silhouette, Icon::Avatar, "Avatar silhouette"),
            ],
            lit_by: &[],
            lit_views: &[ViewToggle::PaperBoard],
        },
        DisplayMenu {
            icon: Icon::RulerCorner,
            title: "Rulers and guides",
            items: &[
                View(ViewToggle::Rulers, Icon::RulerCorner, "Rulers"),
                View(ViewToggle::Guides, Icon::Guide, "Guides"),
            ],
            lit_by: &[],
            lit_views: &[ViewToggle::Rulers],
        },
    ];

    pub(super) const BOARD_TOOLS: &[DisplayMenu] = &[
        DisplayMenu {
            icon: Icon::Snap,
            title: "Snap to",
            items: &[
                View(ViewToggle::SnapGrid, Icon::Grid, "Snap to grid"),
                Cmd(C::ToggleSnapToPattern, Icon::Points, "Snap to pattern"),
                View(ViewToggle::SmartGuides, Icon::Align, "Smart guides"),
            ],
            lit_by: &[C::ToggleSnapToPattern],
            lit_views: &[ViewToggle::SnapGrid, ViewToggle::SmartGuides],
        },
        DisplayMenu {
            icon: Icon::Lock,
            title: "Lock in 2D",
            items: &[
                Cmd(
                    C::LockSelectedPieces,
                    Icon::Lock,
                    "Lock selected pieces in 2D",
                ),
                Cmd(C::LockAllPieces, Icon::Lock, "Lock all pieces in 2D"),
                Cmd(C::UnlockAllPieces, Icon::Unlock, "Unlock all pieces in 2D"),
                Sep,
                Cmd(
                    C::LockInternalLines,
                    Icon::Lock,
                    "Lock all internal lines in 2D",
                ),
                Cmd(
                    C::UnlockInternalLines,
                    Icon::Unlock,
                    "Unlock all internal lines in 2D",
                ),
            ],
            lit_by: &[],
            lit_views: &[],
        },
    ];

    pub(super) const ISOLATE: &[DisplayMenu] = &[DisplayMenu {
        icon: Icon::Eye,
        title: "Isolate selection",
        items: &[Cmd(C::IsolateSelection, Icon::Eye, "Isolate selection")],
        lit_by: &[C::IsolateSelection],
        lit_views: &[],
    }];
}

/// The capsules, left to right.
const DISPLAY_GROUPS: [&[DisplayMenu]; 4] = [
    display_groups::RENDER,
    display_groups::SHOW,
    display_groups::MAPS,
    display_groups::ISOLATE,
];

/// The 2D view's capsules, left to right.
const BOARD_DISPLAY_GROUPS: [&[DisplayMenu]; 2] =
    [display_groups::PATTERN_INFO, display_groups::BOARD_TOOLS];

/// The "Body comfort (X-ray)" switch of the Display menu, with its settings under it.
pub(super) fn body_comfort_controls(
    ui: &mut egui::Ui,
    display: &mut GarmentDisplay,
    ui_lang: i18n::Language,
) {
    ui.checkbox(
        &mut display.body_comfort,
        i18n::tr(ui_lang, "Body comfort (X-ray) · Alt+8"),
    )
    .on_hover_text(i18n::tr(
        ui_lang,
        "Pressure the garment puts on the avatar, from the solver's contact forces, with the garment drawn as an X-ray wireframe",
    ));
    if display.body_comfort {
        ui.horizontal(|ui| {
            ui.add_space(22.);
            ui.vertical(|ui| comfort_settings(ui, display, ui_lang));
        });
    }
}

/// X-ray opacity, construction lines, zone weighting, unit, scale and smoothing.
fn comfort_settings(ui: &mut egui::Ui, display: &mut GarmentDisplay, ui_lang: i18n::Language) {
    ui.add(
        egui::Slider::new(&mut display.xray_opacity, XRAY_OPACITY)
            .custom_formatter(|v, _| format!("{:.0} %", v * 100.))
            .text(i18n::tr(ui_lang, "X-ray wireframe opacity")),
    );
    ui.checkbox(
        &mut display.xray_construction,
        i18n::tr(ui_lang, "Construction lines"),
    )
    .on_hover_text(i18n::tr(
        ui_lang,
        "Seams, elastic and tape lines and free edges drawn over the X-ray garment",
    ));
    ui.checkbox(
        &mut display.zone_weighting,
        i18n::tr(ui_lang, "Zone weighting"),
    )
    .on_hover_text(i18n::tr(
        ui_lang,
        "Hotspot ratios against each body zone's comfort limit instead of 2 kPa everywhere",
    ));
    ui.horizontal(|ui| {
        ui.label(i18n::tr(ui_lang, "Units"));
        ui.selectable_value(&mut display.comfort_unit, PressureUnit::Kpa, "kPa");
        ui.selectable_value(&mut display.comfort_unit, PressureUnit::MmHg, "mmHg");
    });
    ui.horizontal(|ui| {
        ui.label(i18n::tr(ui_lang, "Max scale"));
        ui.add(
            egui::DragValue::new(&mut display.comfort_max_kpa)
                .range(COMFORT_MAX_KPA)
                .speed(0.1)
                .fixed_decimals(1)
                .suffix(" kPa"),
        )
        .on_hover_text(i18n::tr(ui_lang, "Pressure at the last colour of the map"));
    });
    ui.horizontal(|ui| {
        ui.label(i18n::tr(ui_lang, "Smoothing EMA α"));
        ui.add(
            egui::DragValue::new(&mut display.comfort_ema_alpha)
                .range(0.05..=1.0)
                .speed(0.01)
                .fixed_decimals(2),
        )
        .on_hover_text(i18n::tr(
            ui_lang,
            "Share of each completed step in the shown pressure; 1 shows every step as it is",
        ));
    });
}

/// Colour of the comfort ramp at `pa` on the display's scale, for egui.
fn comfort_color32(pa: f64, max_kpa: f64) -> Color32 {
    let c = render::comfort_ramp(pa / fashioncraft::body_comfort::PA_PER_KPA, max_kpa)
        .map(linear_to_srgb);
    Color32::from_rgb(c[0], c[1], c[2])
}

/// The selection accent of the comfort view.
const COMFORT_ACCENT: Color32 = Color32::from_rgb(0xe6, 0x5f, 0xd9);
/// Most hotspot callouts drawn over the 3D view.
const MAX_CALLOUTS: usize = 7;

/// "comfortable", "tight", "pinching" for a discomfort ratio.
fn comfort_verdict(ratio: f64) -> &'static str {
    if ratio <= 1. {
        "comfortable"
    } else if ratio <= 2. {
        "tight"
    } else {
        "pinching"
    }
}

impl Atelier {
    /// The panel a comfort cause belongs to: its own, or a seam's first side's.
    fn comfort_cause_panel(&self, cause: &fashioncraft::body_comfort::Cause) -> Option<String> {
        if let fashioncraft::body_comfort::Cause::Seam { seam } = cause {
            return self
                .project
                .template
                .seams
                .iter()
                .find(|s| &s.id == seam)
                .map(|s| s.a.panel.clone());
        }
        cause.panel().map(str::to_owned)
    }

    /// The body comfort view's overlays: the thermal legend at the lower left, callouts on
    /// the hotspots, the probe under the pointer and the inspector card at the upper right.
    pub(super) fn paint_body_comfort(
        &mut self,
        ui: &mut egui::Ui,
        rect: egui::Rect,
        response: &egui::Response,
    ) {
        let ui_lang = self.prefs.language;
        let painter = ui.painter().with_clip_rect(rect);
        let glass = super::workspace::glass(ui.visuals());
        self.paint_comfort_legend(&painter, rect);
        let probe_avatar = self.animation_avatar();
        let selected = self.authoring.selected.clone();
        let display = self.prefs.garment_display;
        let unit = display.comfort_unit;
        let mut clicked: Option<fashioncraft::body_comfort::Cause> = None;
        if let Some(report) = self.viewport.comfort.report() {
            // Hotspot callouts: facing the camera, on screen, up to seven, never overlapping.
            let matrix_eye = self.camera.eye().as_dvec3();
            let mut placed: Vec<egui::Rect> = Vec::new();
            let font = egui::FontId::proportional(11.);
            let small = egui::FontId::proportional(10.);
            for (k, h) in report.hotspots.iter().take(MAX_CALLOUTS).enumerate() {
                let facing = if self.camera.orthographic {
                    h.normal.dot(self.camera.direction().as_dvec3()) > 0.
                } else {
                    h.normal.dot(matrix_eye - h.anchor) > 0.
                };
                let Some(at) = self.camera.project(h.anchor.as_vec3(), rect) else {
                    continue;
                };
                if !facing || !rect.contains(at) {
                    continue;
                }
                let title = painter.layout_no_wrap(h.cause.label(), font.clone(), glass.ink);
                let detail = painter.layout_no_wrap(
                    format!(
                        "{} · {} · {:.1}×",
                        unit.format(h.p95_pa),
                        i18n::tr(ui_lang, h.cause.kind_label()),
                        h.ratio
                    ),
                    small.clone(),
                    glass.muted,
                );
                let size = egui::vec2(
                    title.size().x.max(detail.size().x) + 16.,
                    title.size().y + detail.size().y + 8.,
                );
                let side = if at.x >= rect.center().x { 1. } else { -1. };
                let mut badge = None;
                for step in 0..10 {
                    let dy = [0., -1., 1., -2., 2., -3., 3., -4., 4., -5.][step] * (size.y + 4.);
                    let x = at.x + side * 46.;
                    let min = egui::pos2(
                        if side > 0. { x } else { x - size.x },
                        at.y - size.y - 18. + dy,
                    );
                    let r = egui::Rect::from_min_size(min, size);
                    let inside = rect.shrink(4.).contains_rect(r);
                    if inside && placed.iter().all(|p| !p.expand(3.).intersects(r)) {
                        badge = Some(r);
                        break;
                    }
                }
                let Some(r) = badge else { continue };
                placed.push(r);
                let id = ui.id().with(("comfort-callout", k));
                let hit = ui.interact(r, id, egui::Sense::click());
                let chosen = self
                    .comfort_cause_panel(&h.cause)
                    .is_some_and(|p| selected.as_deref() == Some(p.as_str()));
                let accent = hit.hovered() || chosen;
                let ink = if accent {
                    COMFORT_ACCENT
                } else {
                    comfort_color32(h.p95_pa, display.comfort_max_kpa)
                };
                let edge = if side > 0. {
                    r.left_center()
                } else {
                    r.right_center()
                };
                painter.line_segment([at, edge], Stroke::new(1.2, ink));
                painter.circle_stroke(
                    at,
                    4. + 2. * h.ratio.clamp(0., 4.) as f32,
                    Stroke::new(1.5, ink),
                );
                painter.circle_filled(at, 2., ink);
                painter.rect_filled(r, 5., glass.fill);
                painter.rect_stroke(
                    r,
                    5.,
                    Stroke::new(if h.over_limit || accent { 1.5 } else { 0.8 }, ink),
                    egui::StrokeKind::Inside,
                );
                let title_h = title.size().y;
                painter.galley(r.min + egui::vec2(8., 4.), title, glass.ink);
                painter.galley(r.min + egui::vec2(8., 4. + title_h), detail, glass.ink);
                if hit.clicked() {
                    clicked = Some(h.cause.clone());
                }
                hit.on_hover_text(format!(
                    "{} · {} {:.1} kPa",
                    i18n::tr(ui_lang, h.zone.label()),
                    i18n::tr(ui_lang, "limit"),
                    h.limit_pa / 1000.
                ));
            }
            // The probe: the avatar under the pointer.
            if let Some(pointer) = response.hover_pos().filter(|p| rect.contains(*p)) {
                let avatar = probe_avatar
                    .as_deref()
                    .unwrap_or(&self.scene.collider.surface);
                if avatar.vertices.len() == report.pressure_pa.len() {
                    let (origin, dir) = self.camera.ray(pointer, rect);
                    let hit = avatar
                        .triangles
                        .iter()
                        .filter_map(|t| {
                            fashioncraft::picking::ray_triangle(
                                origin,
                                dir,
                                t.map(|i| avatar.vertices[i]),
                            )
                            .map(|(d, bary)| (d, *t, bary))
                        })
                        .min_by(|a, b| a.0.total_cmp(&b.0));
                    if let Some((distance, t, bary)) = hit {
                        let pa = report.pressure_at(t, bary);
                        let corner = (0..3)
                            .max_by(|a, b| bary[*a].total_cmp(&bary[*b]))
                            .map_or(t[0], |k| t[k]);
                        let zone = report.zone.get(corner).copied();
                        let limit = report.limit_pa(corner);
                        let point = origin + dir * distance;
                        let cause = self.viewport.comfort.cause_at(point);
                        let ratio = pa / limit;
                        let lines = [
                            format!(
                                "{:.2} kPa · {:.1} mmHg",
                                pa / 1000.,
                                pa / 1000. * fashioncraft::body_comfort::MMHG_PER_KPA
                            ),
                            format!(
                                "{} · {} {:.1} kPa",
                                zone.map_or("—", |z| i18n::tr(ui_lang, z.label())),
                                i18n::tr(ui_lang, "limit"),
                                limit / 1000.
                            ),
                            format!(
                                "D {ratio:.2}× · {}",
                                i18n::tr(ui_lang, comfort_verdict(ratio))
                            ),
                            if pa > 0. {
                                format!(
                                    "{} · {}",
                                    i18n::tr(ui_lang, cause.kind_label()),
                                    cause.label()
                                )
                            } else {
                                i18n::tr(ui_lang, "No contact").to_owned()
                            },
                        ];
                        let galley = painter.layout_no_wrap(
                            lines.join("\n"),
                            egui::FontId::proportional(11.),
                            glass.ink,
                        );
                        let at = pointer + egui::vec2(16., 16.);
                        let frame = egui::Rect::from_min_size(at, galley.size()).expand(6.);
                        painter.rect_filled(frame, 4., glass.fill);
                        painter.rect_filled(
                            egui::Rect::from_min_size(frame.min, egui::vec2(3., frame.height())),
                            2.,
                            comfort_color32(pa, display.comfort_max_kpa),
                        );
                        painter.galley(at, galley, glass.ink);
                    }
                }
            }
        }
        if let Some(cause) = clicked {
            self.pick_comfort_cause(&cause);
        }
    }

    /// A hotspot picked in the 3D view or in the comfort panel: its piece is selected and, for
    /// a seam, the seam and its first side too, so both views show exactly where it is.
    pub(super) fn pick_comfort_cause(&mut self, cause: &fashioncraft::body_comfort::Cause) {
        let hotspot = self.viewport.comfort.report().and_then(|report| {
            report
                .hotspots
                .iter()
                .find(|h| &h.cause == cause)
                .map(|h| (h.cause.label(), h.p95_pa / 1000.))
        });
        if let Some(panel) = self.comfort_cause_panel(cause) {
            self.select_panel(panel, false);
        }
        if let fashioncraft::body_comfort::Cause::Seam { seam } = cause
            && let Some(spec) = self.project.template.seams.iter().find(|s| &s.id == seam)
        {
            self.authoring.selection.seam = Some(seam.clone());
            self.authoring.edge = Some(spec.a.clone());
        }
        self.dock.comfort_pick = hotspot;
        self.prefs.workspace.dock.active = Some(super::dock::PanelId::BodyComfort);
    }

    /// The thermal legend at the lower left: the nine-stop ramp from 0 to the scale's maximum,
    /// with kPa ticks above and mmHg ticks below, and the 2 kPa reference limit.
    pub(super) fn paint_comfort_legend(&self, painter: &egui::Painter, rect: egui::Rect) {
        let ui_lang = self.prefs.language;
        let max = self.prefs.garment_display.comfort_max_kpa;
        let bar = egui::vec2(200., 12.);
        let origin = rect.left_bottom() + egui::vec2(12., -26. - bar.y);
        let glass = super::workspace::glass(&painter.ctx().global_style().visuals);
        let text = glass.ink;
        let font = egui::FontId::proportional(10.);
        painter.rect_filled(
            egui::Rect::from_min_max(
                origin + egui::vec2(-8., -34.),
                origin + egui::vec2(bar.x + 44., bar.y + 22.),
            ),
            6.,
            glass.fill,
        );
        painter.text(
            origin + egui::vec2(0., -18.),
            egui::Align2::LEFT_BOTTOM,
            i18n::tr(ui_lang, "Pressure on the body (kPa)"),
            egui::FontId::proportional(11.),
            text,
        );
        let scale = max / render::COMFORT_STOPS_MAX_KPA;
        let x_of = |kpa: f64| origin.x + bar.x * (kpa / max).clamp(0., 1.) as f32;
        let mut mesh = egui::Mesh::default();
        for (kpa, hex) in render::COMFORT_STOPS {
            let x = x_of(kpa * scale);
            let c = Color32::from_rgb(hex[0], hex[1], hex[2]);
            mesh.colored_vertex(egui::pos2(x, origin.y), c);
            mesh.colored_vertex(egui::pos2(x, origin.y + bar.y), c);
        }
        for k in 0..render::COMFORT_STOPS.len() as u32 - 1 {
            let i = 2 * k;
            mesh.add_triangle(i, i + 1, i + 2);
            mesh.add_triangle(i + 1, i + 3, i + 2);
        }
        painter.add(egui::Shape::mesh(mesh));
        for k in 0..=4 {
            let kpa = max * f64::from(k) / 4.;
            let x = x_of(kpa);
            let label = if k == 4 {
                format!("{kpa:.1}+")
            } else {
                format!("{kpa:.1}")
            };
            painter.text(
                egui::pos2(x, origin.y - 2.),
                egui::Align2::CENTER_BOTTOM,
                label,
                font.clone(),
                text,
            );
            let mmhg = kpa * fashioncraft::body_comfort::MMHG_PER_KPA;
            painter.text(
                egui::pos2(x, origin.y + bar.y + 2.),
                egui::Align2::CENTER_TOP,
                format!("{mmhg:.0}"),
                font.clone(),
                glass.muted,
            );
        }
        painter.text(
            egui::pos2(origin.x + bar.x + 12., origin.y + bar.y + 2.),
            egui::Align2::LEFT_TOP,
            "mmHg",
            font.clone(),
            glass.muted,
        );
        // The reference comfort limit (weight 1).
        let limit = fashioncraft::body_comfort::REFERENCE_LIMIT_PA / 1000.;
        if limit < max {
            let x = x_of(limit);
            painter.line_segment(
                [
                    egui::pos2(x, origin.y - 1.),
                    egui::pos2(x, origin.y + bar.y + 1.),
                ],
                Stroke::new(1.5, glass.line),
            );
        }
    }

    /// The comfort panel in the dock: peak, worst zone, load split, the view's settings and
    /// the ranked hotspots, a click on one selecting its piece or seam.
    pub(super) fn comfort_panel(&mut self, ui: &mut egui::Ui) {
        let ui_lang = self.prefs.language;
        let selected = self.authoring.selected.clone();
        let seam_panels: Vec<(String, String)> = self
            .project
            .template
            .seams
            .iter()
            .map(|s| (s.id.clone(), s.a.panel.clone()))
            .collect();
        let mut picked: Option<fashioncraft::body_comfort::Cause> = None;
        let clicked = &mut picked;
        let report = self.viewport.comfort.report();
        let error = self.viewport.comfort.error();
        let display = &mut self.prefs.garment_display;
        let unit = display.comfort_unit;
        {
            {
                {
                    let Some(report) = report else {
                        ui.label(error.unwrap_or(i18n::tr(
                            ui_lang,
                            "Show the avatar and the garment to measure pressure on the body",
                        )));
                        return;
                    };
                    let worst = report.worst();
                    ui.horizontal(|ui| {
                        ui.label(i18n::tr(ui_lang, "Peak (95th percentile)"));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.strong(unit.format(report.peak_p95_pa()));
                        });
                    });
                    if let Some(w) = worst {
                        ui.horizontal(|ui| {
                            ui.label(i18n::tr(ui_lang, "Worst zone"));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let ink = comfort_color32(w.p95_pa, display.comfort_max_kpa);
                                    ui.colored_label(ink, format!("{:.1}×", w.ratio));
                                    ui.label(i18n::tr(ui_lang, w.zone.label()));
                                },
                            );
                        });
                    }
                    let percent = |part: f64| percent(part, report.avatar_area_m2);
                    ui.label(format!(
                        "{} {:.1} % · {} {:.1} %",
                        i18n::tr(ui_lang, "Contact"),
                        percent(report.contact_area_m2),
                        i18n::tr(ui_lang, "over limit"),
                        percent(report.over_limit_area_m2)
                    ));
                    // Membrane against seam and elastic lines.
                    let basis = match report.share_basis {
                        fashioncraft::body_comfort::ShareBasis::Discomfort => {
                            "Discomfort-weighted load Σ max(0, P − limit)·A"
                        }
                        fashioncraft::body_comfort::ShareBasis::Load => {
                            "Normal load Σ P·A (nothing over a limit)"
                        }
                        fashioncraft::body_comfort::ShareBasis::None => "No contact",
                    };
                    ui.label(egui::RichText::new(i18n::tr(ui_lang, basis)).small());
                    let (bar, _) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 8.),
                        egui::Sense::hover(),
                    );
                    for (r, colour) in share_bar(bar, report.share_basis, report.membrane_share) {
                        ui.painter().rect_filled(r, 3., colour);
                    }
                    ui.label(
                        egui::RichText::new(format!(
                            "{:.0} % {} · {:.0} % {}",
                            report.membrane_share * 100.,
                            i18n::tr(ui_lang, "fabric membrane"),
                            report.line_share * 100.,
                            i18n::tr(ui_lang, "seam, elastic and edge lines")
                        ))
                        .small(),
                    );
                    ui.separator();
                    comfort_settings(ui, display, ui_lang);
                    ui.separator();
                    ui.strong(format!(
                        "{} · {}",
                        i18n::tr(ui_lang, "Hotspots"),
                        report.hotspots.len()
                    ));
                    if report.hotspots.is_empty() {
                        ui.label(i18n::tr(ui_lang, "No pressure on the body"));
                    }
                    egui::ScrollArea::vertical()
                        .id_salt("comfort-hotspots")
                        .max_height(180.)
                        .show(ui, |ui| {
                            for h in &report.hotspots {
                                let panel = match &h.cause {
                                    fashioncraft::body_comfort::Cause::Seam { seam } => seam_panels
                                        .iter()
                                        .find(|(id, _)| id == seam)
                                        .map(|(_, p)| p.clone()),
                                    other => other.panel().map(str::to_owned),
                                };
                                let chosen =
                                    panel.is_some() && panel.as_deref() == selected.as_deref();
                                let text = format!(
                                    "{}  ·  {}  ·  {:.1}×\n{} · {}",
                                    h.cause.label(),
                                    unit.format(h.p95_pa),
                                    h.ratio,
                                    i18n::tr(ui_lang, h.zone.label()),
                                    i18n::tr(ui_lang, h.cause.kind_label())
                                );
                                let ink = if chosen {
                                    COMFORT_ACCENT
                                } else {
                                    comfort_color32(h.p95_pa, display.comfort_max_kpa)
                                };
                                let row = ui.horizontal(|ui| {
                                    let (dot, _) = ui.allocate_exact_size(
                                        egui::vec2(8., 8.),
                                        egui::Sense::hover(),
                                    );
                                    ui.painter().circle_filled(dot.center(), 4., ink);
                                    ui.selectable_label(chosen, text)
                                });
                                if row.inner.clicked() {
                                    *clicked = Some(h.cause.clone());
                                }
                            }
                        });
                    ui.separator();
                    ui.label(
                        egui::RichText::new(format!(
                            "VBD + OGC · {} {} · EMA α {:.2} · {:.1} ms",
                            report.contacts,
                            i18n::tr(ui_lang, "body contacts"),
                            display.comfort_ema_alpha,
                            report.compute_ms
                        ))
                        .small()
                        .weak(),
                    );
                    ui.label(
                                egui::RichText::new(i18n::tr(
                                    ui_lang,
                                    "Model estimate from the contact barrier, not a measured interface pressure; zone limits are design defaults.",
                                ))
                                .small()
                                .weak(),
                            );
                }
            }
        }
        if let Some(cause) = picked {
            self.pick_comfort_cause(&cause);
        }
    }
}

/// A share of the avatar's area, percent, never "-0.0" (an empty scene, a round-off).
pub(super) fn percent(part: f64, area: f64) -> f64 {
    if area > 0. && part.is_finite() {
        (100. * part / area).max(0.) + 0.
    } else {
        0.
    }
}

/// The load-split bar's rectangles: teal membrane then orange lines, or one neutral grey bar
/// when nothing touches the body.
pub(super) fn share_bar(
    bar: egui::Rect,
    basis: fashioncraft::body_comfort::ShareBasis,
    membrane_share: f64,
) -> Vec<(egui::Rect, Color32)> {
    let neutral = Color32::from_gray(0x50);
    if basis == fashioncraft::body_comfort::ShareBasis::None || !membrane_share.is_finite() {
        return vec![(bar, neutral)];
    }
    let split = bar.min.x + bar.width() * membrane_share.clamp(0., 1.) as f32;
    vec![
        (bar, neutral),
        (
            egui::Rect::from_min_max(bar.min, egui::pos2(split, bar.max.y)),
            Color32::from_rgb(0x2d, 0x89, 0x7f),
        ),
        (
            egui::Rect::from_min_max(egui::pos2(split, bar.min.y), bar.max),
            Color32::from_rgb(0xf3, 0x99, 0x33),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn garment_styles_strip_thickness_then_textures_and_weave() {
        use fashioncraft::garment::appearance::{FabricAppearance, Weave, WeaveKind};
        let rich = FabricAppearance {
            color_srgb: [200, 40, 40],
            render_thickness_mm: 2.,
            weave: Some(Weave {
                kind: WeaveKind::Plain,
                spacing_mm: 0.5,
                contrast: 0.3,
            }),
            ..Default::default()
        };
        let look = |style: GarmentStyle| {
            let mut optics = vec![Some(rich.clone()), None];
            style.apply(&mut optics);
            optics
        };
        assert_eq!(look(GarmentStyle::TexturedThick)[0], Some(rich.clone()));
        let thin = look(GarmentStyle::Textured);
        let thin = thin[0].as_ref().unwrap();
        assert_eq!(thin.render_thickness_mm, 0.);
        assert_eq!(thin.weave, rich.weave);
        // Translucent keeps the textured look on a thin surface; the renderer blends it.
        assert_eq!(look(GarmentStyle::Translucent)[0].as_ref(), Some(thin));
        let plain = look(GarmentStyle::Plain);
        let plain = plain[0].as_ref().unwrap();
        assert_eq!(
            (
                plain.render_thickness_mm,
                plain.weave.clone(),
                plain.color_srgb
            ),
            (0., None, rich.color_srgb)
        );
        assert!(plain.texture.is_none());
        // Fabrics without a look of their own stay without one.
        assert!(look(GarmentStyle::Plain)[1].is_none());
        assert_eq!(GarmentDisplay::default().style, GarmentStyle::TexturedThick);
    }
    use std::collections::BTreeMap;

    fn panels() -> Vec<PanelRange> {
        ["front", "back"]
            .iter()
            .enumerate()
            .map(|(i, id)| PanelRange {
                id: id.to_string(),
                vertices: i * 10..(i + 1) * 10,
                triangles: i * 4..(i + 1) * 4,
                material: 0,
                boundaries: BTreeMap::new(),
            })
            .collect()
    }

    #[test]
    fn everything_shown_needs_no_mask() {
        assert_eq!(face_mask(&panels(), 8, true, None), None);
    }

    #[test]
    fn hiding_the_garment_hides_every_triangle() {
        assert_eq!(face_mask(&panels(), 8, false, None), Some(vec![false; 8]));
    }

    #[test]
    fn isolation_keeps_only_the_captured_pieces() {
        let only_back: BTreeSet<String> = ["back".to_string()].into();
        let mask = face_mask(&panels(), 8, true, Some(&only_back)).unwrap();
        assert_eq!(mask, [vec![false; 4], vec![true; 4]].concat());
        // Isolating nothing leaves the view empty, as documented.
        let empty = BTreeSet::new();
        assert_eq!(
            face_mask(&panels(), 8, true, Some(&empty)),
            Some(vec![false; 8])
        );
    }

    #[test]
    fn piece_colours_are_stable_and_distinct_and_frozen_wins() {
        assert_eq!(piece_color(3), piece_color(3));
        assert_ne!(piece_color(0), piece_color(1));
        assert_eq!(face_colors(&panels(), 8, false, None), None);
        let frozen: BTreeSet<String> = ["front".to_string()].into();
        let colors = face_colors(&panels(), 8, true, Some(&frozen)).unwrap();
        assert_eq!(colors[0], Some(FROZEN_TINT));
        assert_eq!(colors[4], Some(piece_color(1)));
        let tint_only = face_colors(&panels(), 8, false, Some(&frozen)).unwrap();
        assert_eq!(
            tint_only[5], None,
            "unfrozen pieces keep their fabric colour"
        );
    }

    #[test]
    fn readout_names_the_most_stretched_direction() {
        let material = fashioncraft::model::Material {
            warp: 400.,
            weft: 100.,
            ..Default::default()
        };
        // Weft stretches more, but warp is four times stiffer: by tension the warp leads.
        let fabric = render::StrainMode::Fabric {
            reference_n_per_m: 20.,
        };
        assert_eq!(
            strain_readout([1.04, 1.1], &material, fabric),
            "Warp · stretch +4.0 % · 80 % of limit"
        );
        assert_eq!(
            strain_readout([1.04, 1.1], &material, render::StrainMode::Global),
            "Weft · stretch +10.0 %"
        );
        let (value, max) = render::fit_value([1.04, 1.1], &material, fabric, 0.2);
        assert!((value - 0.8).abs() < 1e-9 && max == 1.);
        let (value, max) =
            render::fit_value([0.97, 1.0], &material, render::StrainMode::Global, 0.2);
        assert!((value - 0.03).abs() < 1e-9 && max == 0.2);
        // Compression is not tension.
        assert_eq!(render::fibre_tension([0.9, 0.95], &material), [0., 0.]);
    }

    #[test]
    fn srgb_round_trips_and_display_defaults_are_sane() {
        for v in [0u8, 1, 10, 128, 200, 255] {
            assert_eq!(linear_to_srgb(srgb_to_linear([v; 3])[0]), v);
        }
        let mut display = GarmentDisplay {
            strain_max_percent: f64::NAN,
            ..Default::default()
        };
        display.sanitize();
        assert_eq!(display.strain_max_percent, 20.);
        display.strain_max_percent = 1e6;
        display.sanitize();
        assert_eq!(display.strain_max_percent, 200.);
    }

    #[test]
    fn body_comfort_preferences_default_sanitize_and_load_from_old_files() {
        let d = GarmentDisplay::default();
        assert!(!d.body_comfort && d.xray_construction && d.zone_weighting);
        assert_eq!((d.xray_opacity, d.comfort_max_kpa), (0.28, 8.));
        assert_eq!(d.comfort_unit, PressureUnit::Kpa);
        assert_eq!(d.comfort_ema_alpha, 0.25);
        // Preferences saved before the comfort view load with its defaults.
        let old: GarmentDisplay = serde_json::from_str(r#"{"pressure": true}"#).unwrap();
        assert!(old.pressure && !old.body_comfort && old.xray_opacity == 0.28);
        let mut bad = GarmentDisplay {
            xray_opacity: f32::NAN,
            comfort_max_kpa: f64::INFINITY,
            comfort_ema_alpha: 7.,
            ..Default::default()
        };
        bad.sanitize();
        assert_eq!((bad.xray_opacity, bad.comfort_max_kpa), (0.28, 8.));
        assert_eq!(bad.comfort_ema_alpha, 1.);
        bad.xray_opacity = 3.;
        bad.comfort_max_kpa = 0.;
        bad.sanitize();
        assert_eq!((bad.xray_opacity, bad.comfort_max_kpa), (0.8, 0.5));
        assert_eq!(PressureUnit::Kpa.format(1850.), "1.85 kPa");
        assert_eq!(PressureUnit::MmHg.format(2000.), "15.0 mmHg");
        assert_eq!(comfort_verdict(0.9), "comfortable");
        assert_eq!(comfort_verdict(1.5), "tight");
        assert_eq!(comfort_verdict(2.5), "pinching");
    }

    #[test]
    fn board_display_rail_and_popups_keep_contrast_in_light_and_dark_themes() {
        use super::super::board_display::{composite_over, contrast_ratio};
        use super::super::settings::{Preferences, ThemeChoice, apply};

        for theme in [ThemeChoice::Light, ThemeChoice::Dark] {
            let ctx = egui::Context::default();
            let prefs = Preferences {
                theme,
                ..Preferences::default()
            };
            apply(&ctx, &prefs);
            let egui_theme = match theme {
                ThemeChoice::Light => egui::Theme::Light,
                ThemeChoice::Dark => egui::Theme::Dark,
            };
            let visuals = &ctx.style_of(egui_theme).visuals;

            // Rail background, separator, hover fill, and active fuchsia icon/tint
            let rail_bg = visuals.panel_fill;
            let sep = composite_over(visuals.widgets.noninteractive.bg_stroke.color, rail_bg);
            let hover_bg = composite_over(visuals.widgets.hovered.bg_fill, rail_bg);
            let accent = super::super::workspace::accent(visuals);
            let active_bg = composite_over(accent.gamma_multiply(0.16), rail_bg);

            assert_ne!(sep, rail_bg, "{theme:?}: rail separator invisible");
            assert_ne!(hover_bg, rail_bg, "{theme:?}: rail hover fill invisible");
            assert!(
                contrast_ratio(visuals.text_color(), hover_bg) >= 7.0,
                "{theme:?}: hovered icon contrast"
            );
            assert!(
                contrast_ratio(accent, active_bg) >= 3.8,
                "{theme:?}: active fuchsia accent contrast={}",
                contrast_ratio(accent, active_bg)
            );

            // Popup legibility (panel surface, primary text, weak shortcut text, active checkmark)
            let popup_bg = visuals.window_fill;
            assert!(
                contrast_ratio(visuals.text_color(), popup_bg) >= 7.0,
                "{theme:?}: popup text contrast"
            );
            assert!(
                contrast_ratio(visuals.weak_text_color(), popup_bg) >= 4.5,
                "{theme:?}: popup weak text contrast"
            );
            assert!(
                contrast_ratio(accent, popup_bg) >= 4.5,
                "{theme:?}: popup check accent contrast"
            );
        }
    }

    /// Shares print "0.0", never "-0.0"; an empty contact paints one neutral bar, no orange
    /// or teal.
    #[test]
    fn empty_comfort_reads_zero_and_neutral() {
        assert_eq!(format!("{:.1}", percent(-0.0, 1.0)), "0.0");
        assert_eq!(format!("{:.1}", percent(-1e-12, 1.0)), "0.0");
        assert_eq!(format!("{:.1}", percent(1.0, 0.0)), "0.0");
        assert_eq!(format!("{:.1}", percent(0.25, 1.0)), "25.0");
        let bar = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(200., 8.));
        let none = share_bar(bar, fashioncraft::body_comfort::ShareBasis::None, 0.);
        assert_eq!(none, vec![(bar, Color32::from_gray(0x50))]);
        let load = share_bar(bar, fashioncraft::body_comfort::ShareBasis::Load, 0.25);
        assert_eq!(load.len(), 3);
        assert!((load[1].0.width() - 50.).abs() < 1e-3);
    }
}
