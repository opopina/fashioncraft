//! User preferences: theme, board and simulation defaults.
//!
//! Preferences are persisted as JSON in the session output directory. A missing,
//! truncated or corrupt file never panics: the loader falls back to
//! [`Preferences::default`] and clamps hand-edited values into the ranges that
//! the board and `VbdSettings::validate` actually accept.
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Name of the preferences file inside the session output directory.
pub(super) const FILE_NAME: &str = "preferences.json";

/// The two workspace themes [`apply`] can install.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum ThemeChoice {
    Light,
    Dark,
}

/// How trackpad gestures, scroll wheels, and pointer drags navigate the 2D board and 3D view.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum NavigationMode {
    Trackpad,
    Mouse,
}

impl NavigationMode {
    pub(super) const ALL: [Self; 2] = [Self::Trackpad, Self::Mouse];

    /// Native trackpad ergonomics by default on macOS; classic mouse-wheel ergonomics elsewhere.
    pub(super) fn platform_default() -> Self {
        if cfg!(target_os = "macos") {
            Self::Trackpad
        } else {
            Self::Mouse
        }
    }

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Trackpad => "Trackpad",
            Self::Mouse => "Mouse",
        }
    }
}

impl Default for NavigationMode {
    fn default() -> Self {
        Self::platform_default()
    }
}

/// Board magnet step in millimetres.
pub(super) const SNAP_MM_MIN: f64 = 0.1;
pub(super) const SNAP_MM_MAX: f64 = 100.;
/// Physical time step in seconds, inside `VbdSettings::validate` (1e-6..=0.025).
pub(super) const DT_MIN: f64 = 1. / 240.;
pub(super) const DT_MAX: f64 = 0.025;
/// VBD iterations per step; the inspector slider offers the same range.
pub(super) const ITERATIONS_MIN: usize = 2;
pub(super) const ITERATIONS_MAX: usize = 128;

const DEFAULT_SNAP_MM: f64 = 10.;
const DEFAULT_DT: f64 = 1. / 60.;
const DEFAULT_ITERATIONS: usize = 16;

/// User preferences. Every field is read by the live atelier; nothing is stored
/// for show only.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Preferences {
    pub(super) workspace: super::layout::WorkspaceLayout,
    pub(super) viewport: crate::render::appearance::Appearance,
    /// Workspace theme installed at startup and whenever the switch changes.
    pub(super) theme: ThemeChoice,
    /// Board magnet step in millimetres; the 2D board snaps to this grid.
    pub(super) snap_mm: f64,
    /// Whether the 2D + 3D seam-link overlay starts enabled.
    pub(super) seam_links: bool,
    /// Whether the wireframe mesh overlay starts enabled.
    pub(super) wireframe: bool,
    /// What the 2D pattern board draws besides the pieces.
    pub(super) pattern_display: super::board_display::PatternDisplay,
    /// What the 3D view draws: avatar, garment, colours and the strain-map range.
    pub(super) garment_display: super::garment_display::GarmentDisplay,
    /// Vertical field of view of the 3D camera, in degrees.
    pub(super) camera_fov_degrees: f32,
    /// Physical time step in seconds for the fixed-step worker.
    pub(super) dt: f64,
    /// VBD iterations per physical step.
    pub(super) iterations: usize,
    /// Which keys run tools and piece actions.
    pub(super) keymap: super::keymap::KeymapName,
    /// Trackpad vs Mouse navigation mapping for the 2D board and 3D viewport.
    pub(super) navigation: NavigationMode,
    /// Folder the library window shows; none uses `library` in the session folder.
    pub(super) library_dir: Option<std::path::PathBuf>,
    /// Language of the menus and tool rows.
    pub(super) language: super::i18n::Language,
    /// Poses the user saved, by name, offered in the pose window on every project.
    pub(super) user_poses: std::collections::BTreeMap<String, fashioncraft::avatar_rig::Pose>,
    /// Which axes the placement gizmo follows (Settings › Gizmo).
    pub(super) gizmo_axes: super::gizmo::GizmoAxes,
    /// AI agents and the Assistant panel (Settings › AI agents).
    pub(super) ai: AiPrefs,
    /// Whether the Home screen opens when FashionCraft starts without a project.
    pub(super) home_at_startup: bool,
    /// Projects opened or saved last, newest first (File › Open recent, the Home screen).
    pub(super) recent_projects: Vec<std::path::PathBuf>,
    /// What the 100 mm square of the printer check page measured, mm across and down, by
    /// paper (File › Snapshot › 2D patterns at 1:1 › Check the printer); a paper not listed
    /// prints uncorrected.
    pub(super) printer_check_mm: std::collections::BTreeMap<String, [f64; 2]>,
    /// Whether the 1:1 print starts with its page of instructions, test square and page map.
    pub(super) print_cover: bool,
    /// Whether the simulation pauses itself, and stops redrawing, once the cloth has come to
    /// rest; it carries on at the next change.
    pub(super) sleep_at_rest: bool,
    /// Each tool's name under its icon in the tool rows (Display › Tool names under the icons).
    pub(super) tool_names: bool,
    /// Update checks (Settings › Updates).
    pub(super) updates: UpdatePrefs,
}

/// Update checks. A check reads the release manifest (`update.json`); nothing about the person
/// or their projects is sent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct UpdatePrefs {
    /// Whether FashionCraft checks by itself after it starts (at most once a day over the
    /// network; Help › Check for updates… asks at any time).
    pub(super) check_automatically: bool,
    /// The version whose notice the person dismissed with "Skip this version".
    pub(super) skipped_version: Option<String>,
}

impl Default for UpdatePrefs {
    fn default() -> Self {
        Self {
            check_automatically: true,
            skipped_version: None,
        }
    }
}

/// AI agents and the Assistant panel. API keys are not kept here: they go to the system's
/// keychain (see `assistant`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct AiPrefs {
    /// Whether MCP clients may work in this window through `fashioncraft-cli mcp`. Off until
    /// the person turns it on.
    pub(super) agents_allowed: bool,
    /// The Assistant panel's provider: anthropic, openai, gemini or local.
    pub(super) provider: String,
    /// The model it asks; empty uses the provider's default where there is one.
    pub(super) model: String,
    /// The provider's address; empty uses the provider's default.
    pub(super) base_url: String,
    /// Pause the Assistant for a review every this many steps (0: never, the default).
    pub(super) pause_every: usize,
    /// Pick the model by the size of each request: `model_small` for simple steps,
    /// `model_large` for new garments and fixes (Settings › Connection › Automatic).
    pub(super) model_auto: bool,
    pub(super) model_small: String,
    pub(super) model_large: String,
    /// The person's own instructions, at the start of every conversation.
    pub(super) instructions: String,
    /// What the Assistant may do without asking, by kind of action.
    pub(super) permissions: Permissions,
    /// A picture after each simulation, not only when one is needed.
    pub(super) picture_after_simulating: bool,
    /// With an API key, stop a conversation once it has cost this many US dollars (0: no cap).
    pub(super) spend_cap_usd: f64,
}

impl Default for AiPrefs {
    fn default() -> Self {
        Self {
            agents_allowed: false,
            provider: "anthropic".into(),
            model: String::new(),
            base_url: String::new(),
            pause_every: 0,
            model_auto: false,
            model_small: String::new(),
            model_large: String::new(),
            instructions: String::new(),
            permissions: Permissions::default(),
            picture_after_simulating: false,
            spend_cap_usd: 0.,
        }
    }
}

/// Whether the Assistant may do a kind of action.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Permission {
    /// Without asking.
    Free,
    /// It asks first, in the chat.
    Ask,
    Never,
}

/// The kinds of action, as Settings › Permissions lists them. Changes inside the project are
/// undone with Undo; what leaves the project (saving, files) is not, so it asks by default.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Permissions {
    /// Drawing, sewing, fabrics and colours.
    pub(super) edit: Permission,
    /// Simulating and taking pictures.
    pub(super) simulate: Permission,
    /// Opening what the person attached.
    pub(super) read: Permission,
    /// Saving the project file.
    pub(super) save: Permission,
    /// Exporting and writing other files.
    pub(super) export: Permission,
}

impl Default for Permissions {
    fn default() -> Self {
        Self {
            edit: Permission::Free,
            simulate: Permission::Free,
            read: Permission::Free,
            save: Permission::Ask,
            export: Permission::Ask,
        }
    }
}

/// Most poses the user can keep, and the longest name one may have.
pub(super) const USER_POSES_MAX: usize = 200;
pub(super) const POSE_NAME_MAX: usize = 60;

impl Default for Preferences {
    fn default() -> Self {
        Self {
            workspace: Default::default(),
            viewport: Default::default(),
            theme: ThemeChoice::Dark,
            snap_mm: DEFAULT_SNAP_MM,
            seam_links: true,
            wireframe: false,
            pattern_display: Default::default(),
            garment_display: Default::default(),
            camera_fov_degrees: fashioncraft::render::DEFAULT_FOV_DEGREES,
            dt: DEFAULT_DT,
            iterations: DEFAULT_ITERATIONS,
            keymap: Default::default(),
            navigation: Default::default(),
            library_dir: None,
            language: Default::default(),
            user_poses: Default::default(),
            gizmo_axes: Default::default(),
            ai: Default::default(),
            home_at_startup: true,
            recent_projects: Vec::new(),
            printer_check_mm: Default::default(),
            print_cover: true,
            sleep_at_rest: true,
            tool_names: false,
            updates: Default::default(),
        }
    }
}

impl Preferences {
    /// Clamp values that a hand-edited or corrupt file could otherwise push
    /// outside the ranges the board and `VbdSettings::validate` accept.
    fn sanitize(&mut self) {
        self.recent_projects.truncate(super::home::RECENT_MAX);
        self.workspace.sanitize();
        self.viewport.sanitize();
        self.garment_display.sanitize();
        let fov = fashioncraft::render::FOV_RANGE_DEGREES;
        self.camera_fov_degrees = if self.camera_fov_degrees.is_finite() {
            self.camera_fov_degrees.clamp(*fov.start(), *fov.end())
        } else {
            fashioncraft::render::DEFAULT_FOV_DEGREES
        };
        self.snap_mm = finite_or(self.snap_mm, DEFAULT_SNAP_MM).clamp(SNAP_MM_MIN, SNAP_MM_MAX);
        self.dt = finite_or(self.dt, DEFAULT_DT).clamp(DT_MIN, DT_MAX);
        self.iterations = self.iterations.clamp(ITERATIONS_MIN, ITERATIONS_MAX);
        // Poses a hand-edited file broke, or nameless ones, are dropped.
        self.user_poses.retain(|name, pose| {
            !name.trim().is_empty()
                && name.chars().count() <= POSE_NAME_MAX
                && pose.validate().is_ok()
        });
        while self.user_poses.len() > USER_POSES_MAX {
            let last = self.user_poses.keys().next_back().cloned();
            if let Some(last) = last {
                self.user_poses.remove(&last);
            }
        }
        // A printer correction a hand-edited file put out of range prints uncorrected.
        use fashioncraft::garment::print_pdf::{CHECK_MAX_MM, CHECK_MIN_MM};
        self.printer_check_mm.retain(|_, m| {
            m.iter()
                .all(|v| v.is_finite() && (CHECK_MIN_MM..=CHECK_MAX_MM).contains(v))
        });
    }
}

/// Replace a non-finite value before clamping; `f64::clamp` propagates NaN.
fn finite_or(value: f64, fallback: f64) -> f64 {
    if value.is_finite() { value } else { fallback }
}

/// Read preferences from `path`. A missing, unreadable, truncated or corrupt
/// file yields the defaults; no error is propagated and nothing panics. A file
/// with one bad value keeps every other section: only the section that does not
/// read (for example an unknown language) falls back to its default.
#[cfg(test)]
pub(super) fn load(path: &Path) -> Preferences {
    load_for_startup(path, false)
}

/// Read startup preferences from `path`, defaulting `language` to the host OS locale only when
/// `detect_system_language` is true and no preferences file exists on disk yet (`NotFound`).
pub(super) fn load_for_startup(path: &Path, detect_system_language: bool) -> Preferences {
    load_for_startup_with(path, detect_system_language, || {
        super::i18n::Language::system_default(super::workspace::has_chinese_font())
    })
}

fn load_for_startup_with(
    path: &Path,
    detect_system_language: bool,
    detect: impl FnOnce() -> super::i18n::Language,
) -> Preferences {
    match std::fs::read_to_string(path) {
        Ok(text) => {
            let mut prefs = parse(&text);
            prefs.sanitize();
            prefs
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            let mut prefs = Preferences::default();
            if detect_system_language {
                prefs.language = detect();
            }
            prefs
        }
        Err(_) => Preferences::default(),
    }
}

fn parse(text: &str) -> Preferences {
    if let Ok(prefs) = serde_json::from_str(text) {
        return prefs;
    }
    let Ok(serde_json::Value::Object(read)) = serde_json::from_str::<serde_json::Value>(text)
    else {
        return Preferences::default();
    };
    let Ok(serde_json::Value::Object(mut kept)) = serde_json::to_value(Preferences::default())
    else {
        return Preferences::default();
    };
    for (key, value) in read {
        let mut trial = kept.clone();
        trial.insert(key.clone(), value.clone());
        if serde_json::from_value::<Preferences>(serde_json::Value::Object(trial)).is_ok() {
            kept.insert(key, value);
        }
    }
    serde_json::from_value(serde_json::Value::Object(kept)).unwrap_or_default()
}

/// Write preferences to `path`, creating the parent directory when needed.
pub(super) fn save(path: &Path, prefs: &Preferences) -> std::io::Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(prefs).map_err(std::io::Error::other)?;
    std::fs::write(path, text)
}

/// Draw the Preferences window. `changed` is set when any value was edited so
/// the caller can re-apply the theme and re-save the file.
///
/// The window is opened from the menu bar by the caller; it stays resizable and
/// shows the current values, including a Restore defaults button.
pub(super) fn window(
    ctx: &egui::Context,
    open: &mut bool,
    prefs: &mut Preferences,
    changed: &mut bool,
) {
    if !*open {
        return;
    }
    let mut edited = false;
    let lang = prefs.language;
    let t = |text| super::i18n::tr(lang, text);
    egui::Window::new(t("Preferences"))
        .id(egui::Id::new("preferences-window"))
        .open(open)
        .resizable(true)
        .vscroll(true)
        .default_size([540., 1040.])
        .constrain_to(ctx.content_rect())
        .show(ctx, |ui| {
            super::workspace::group_title(ui, t("Appearance"));
            ui.horizontal(|ui| {
                ui.label(t("Theme"));
                edited |= ui
                    .selectable_value(&mut prefs.theme, ThemeChoice::Light, t("Light"))
                    .changed();
                edited |= ui
                    .selectable_value(&mut prefs.theme, ThemeChoice::Dark, t("Dark"))
                    .changed();
            });
            ui.small(t("Viewport appearance: use the gear above the 3D view. Pane sizes: drag a divider; double-click to reset."));
            ui.horizontal(|ui| {
                ui.label(t("Language"));
                for language in super::i18n::Language::ALL {
                    edited |= ui
                        .selectable_value(&mut prefs.language, language, language.name())
                        .changed();
                }
            })
            .response
            .on_hover_text(t("Language of the menus and the tool rows of the views"));
            ui.horizontal(|ui| {
                ui.label(t("Keyboard map"));
                for map in super::keymap::KeymapName::ALL {
                    edited |= ui
                        .selectable_value(&mut prefs.keymap, map, t(map.label()))
                        .changed();
                }
            })
            .response
            .on_hover_text(t(
                "Compatible: the single keys garment designers know (S rectangle, H polygon, \
                 Cmd+K freeze…). FashionCraft classic: this editor's earlier keys (G, R, M, K, D)",
            ));
            ui.horizontal(|ui| {
                ui.label(t("Navigation"));
                for mode in NavigationMode::ALL {
                    edited |= ui
                        .selectable_value(
                            &mut prefs.navigation,
                            mode,
                            t(mode.label()),
                        )
                        .changed();
                }
            })
            .response
            .on_hover_text(t(
                "Trackpad: two-finger pan (2D) or orbit (3D), Shift+scroll pans 3D, pinch or Cmd/Ctrl+scroll zooms, Option/Alt+drag orbits 3D. Mouse: wheel zooms, middle or right drag pans or orbits.",
            ));

            ui.separator();
            super::workspace::group_title(ui, t("Board"));
            ui.horizontal(|ui| {
                ui.label(t("Snap step (mm)"));
                edited |= ui
                    .add(
                        egui::DragValue::new(&mut prefs.snap_mm)
                            .speed(0.1)
                            .range(SNAP_MM_MIN..=SNAP_MM_MAX),
                    )
                    .changed();
            });

            ui.separator();
            super::workspace::group_title(ui, t("Overlays"));
            edited |= ui
                .checkbox(&mut prefs.seam_links, t("Seam links enabled at startup"))
                .changed();
            edited |= ui
                .checkbox(&mut prefs.wireframe, t("Wireframe enabled at startup"))
                .changed();

            ui.separator();
            super::workspace::group_title(ui, t("Dock"));
            edited |= ui
                .checkbox(
                    &mut prefs.workspace.dock.auto_collapse,
                    t("Fold the dock to its icon rail when the 2D view gets narrow"),
                )
                .changed();
            ui.horizontal(|ui| {
                ui.label(t("Floating panel opacity"));
                edited |= super::workspace::slim(
                    ui,
                    egui::Slider::new(&mut prefs.workspace.dock.float_opacity, 0.6..=1.0)
                        .fixed_decimals(2),
                )
                .changed();
            });

            ui.separator();
            super::workspace::group_title(ui, t("Simulation defaults for next launch"));
            ui.horizontal(|ui| {
                ui.label(t("Time step (s)"));
                edited |= ui
                    .add(
                        egui::DragValue::new(&mut prefs.dt)
                            .speed(0.0005)
                            .range(DT_MIN..=DT_MAX),
                    )
                    .changed();
            });
            ui.horizontal(|ui| {
                ui.label(t("Iterations"));
                edited |= ui
                    .add(
                        egui::DragValue::new(&mut prefs.iterations)
                            .speed(1.)
                            .range(ITERATIONS_MIN..=ITERATIONS_MAX),
                    )
                    .changed();
            });
            ui.separator();
            super::workspace::group_title(ui, t("AI agents"));
            let allow = ui.horizontal(|ui| {
                let allow = ui.checkbox(
                    &mut prefs.ai.agents_allowed,
                    t("Let AI agents use FashionCraft"),
                );
                super::workspace::info_tip(
                    ui,
                    t("MCP clients such as Claude Desktop, Claude Code, Cursor or ArtCraft's \
                        gateway work in this window through fashioncraft-cli mcp. Off, nothing \
                        listens."),
                );
                allow
            });
            edited |= allow.inner.changed();
            ui.label(
                egui::RichText::new(t(
                    "They work in the open window, with undo, and save and export only into \
                     Documents/FashionCraft.",
                ))
                .small()
                .weak(),
            );
            let entry = mcp_entry();
            // The client entry as a code card with its copy button, as developer docs show it.
            egui::Frame::new()
                .fill(ui.visuals().extreme_bg_color)
                .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
                .corner_radius(8.)
                .inner_margin(egui::Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(t("MCP client entry"))
                                .small()
                                .strong()
                                .color(super::workspace::accent(ui.visuals())),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button(t("Copy")).clicked() {
                                ui.ctx().copy_text(entry.clone());
                            }
                        });
                    });
                    ui.add(
                        egui::Label::new(egui::RichText::new(&entry).monospace().small()).wrap(),
                    );
                });
            ui.label(
                egui::RichText::new(t(
                    "The Assistant (Window › Assistant) works in this window with Claude, ChatGPT, \
                     Gemini or a local model; set its connection in its own window.",
                ))
                .small()
                .weak(),
            );
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(t("Updates"));
                edited |= ui
                    .selectable_value(
                        &mut prefs.updates.check_automatically,
                        true,
                        t("Check automatically on startup"),
                    )
                    .changed();
                edited |= ui
                    .selectable_value(&mut prefs.updates.check_automatically, false, t("Never"))
                    .changed();
                super::workspace::info_tip(
                    ui,
                    t("Help › Check for updates… checks now. The check reads update.json from \
                        FashionCraft's releases; nothing about your projects is sent."),
                );
            });
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                if ui.button(t("Restore defaults")).clicked() {
                    *prefs = Preferences::default();
                    edited = true;
                }
                ui.small(format!("{} {FILE_NAME}", t("Stored in the session folder as")));
            });
        });
    *changed |= edited;
}

/// The `mcpServers` entry that starts this installation's `fashioncraft-cli mcp`, for Claude
/// Desktop, Cursor, LM Studio and most other MCP clients.
fn mcp_entry() -> String {
    // An AppImage runs its fashioncraft-cli as `<AppImage> cli` (see scripts/package-linux.sh).
    if let Some(appimage) = std::env::var_os("APPIMAGE") {
        return serde_json::to_string_pretty(&serde_json::json!({
            "mcpServers": {"FashionCraft": {
                "command": appimage.to_string_lossy(), "args": ["cli", "mcp"]
            }}
        }))
        .unwrap_or_default();
    }
    let name = if cfg!(windows) {
        "fashioncraft-cli.exe"
    } else {
        "fashioncraft-cli"
    };
    let cli = std::env::current_exe()
        .ok()
        .and_then(|exe| Some(exe.parent()?.join(name)))
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| name.into());
    serde_json::to_string_pretty(&serde_json::json!({
        "mcpServers": {"FashionCraft": {"command": cli, "args": ["mcp"]}}
    }))
    .unwrap_or_default()
}

/// Install the workspace chrome for the selected theme, and select that theme so
/// widgets that branch on `dark_mode` agree with the installed palette.
pub(super) fn apply(ctx: &egui::Context, prefs: &Preferences) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(super::i18n::LANGUAGE_KEY), prefs.language));
    // Text drawn where no `Language` value is at hand follows the preferences as well.
    super::i18n::Language::show(prefs.language);
    ctx.set_theme(match prefs.theme {
        ThemeChoice::Light => egui::Theme::Light,
        ThemeChoice::Dark => egui::Theme::Dark,
    });
    match prefs.theme {
        ThemeChoice::Light => super::workspace::style(ctx),
        ThemeChoice::Dark => super::workspace::dark_style(ctx),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn one_bad_value_keeps_the_other_preferences() {
        let prefs = super::parse(
            r#"{"language": "Klingon", "ai": {"agents_allowed": true,
                "base_url": "http://127.0.0.1:18765/v1"}}"#,
        );
        assert_eq!(prefs.language, super::super::i18n::Language::English);
        assert!(prefs.ai.agents_allowed);
        assert_eq!(prefs.ai.base_url, "http://127.0.0.1:18765/v1");
        let spanish = super::parse(r#"{"language": "Spanish"}"#);
        assert_eq!(spanish.language, super::super::i18n::Language::Spanish);
        // The language is saved in snake case, and reads under its own names too.
        let saved = super::parse(r#"{"language": "chinese"}"#);
        assert_eq!(saved.language, super::super::i18n::Language::Chinese);
        let named = super::parse(r#"{"language": "简体中文"}"#);
        assert_eq!(named.language, super::super::i18n::Language::Chinese);
        assert_eq!(super::parse("not json"), super::Preferences::default());
    }

    #[test]
    fn japanese_language_is_saved_and_reloaded() {
        use super::super::i18n::Language;

        let path = scratch_path("japanese-language-prefs");
        let _ = std::fs::remove_file(&path);
        let prefs = Preferences {
            language: Language::Japanese,
            ..Preferences::default()
        };

        save(&path, &prefs).unwrap();
        let saved = std::fs::read_to_string(&path).unwrap();
        assert!(saved.contains("\"language\": \"japanese\""), "{saved}");
        assert_eq!(load(&path).language, Language::Japanese);
        assert_eq!(
            parse(r#"{"language":"Japanese"}"#).language,
            Language::Japanese
        );
        assert_eq!(
            parse(r#"{"language":"日本語"}"#).language,
            Language::Japanese
        );

        let _ = std::fs::remove_file(&path);
    }

    use super::*;

    fn sample() -> Preferences {
        Preferences {
            theme: ThemeChoice::Dark,
            snap_mm: 2.5,
            seam_links: false,
            wireframe: true,
            pattern_display: super::super::board_display::PatternDisplay {
                names: false,
                lengths: true,
                grid: false,
                silhouette: false,
                rulers: true,
                guides: false,
                ruler_unit: super::super::board_guides::RulerUnit::Inch,
                measurements: false,
                paper: true,
                seam_chips: false,
                seam_lines: true,
                grain: false,
                print_tiles: true,
                print_paper: super::super::board_display::TilePaper::A3,
                print_landscape: true,
            },
            dt: 1.0 / 120.0,
            iterations: 24,
            user_poses: [(
                "Waving".to_string(),
                fashioncraft::avatar_rig::preset("T-pose").unwrap(),
            )]
            .into(),
            ..Default::default()
        }
    }

    #[test]
    fn broken_or_nameless_user_poses_are_dropped_on_load() {
        let path = scratch_path("user-poses");
        let mut prefs = sample();
        let mut bad = fashioncraft::avatar_rig::Pose::default();
        bad.0.insert("no-such-bone".into(), [10., 0., 0.]);
        prefs.user_poses.insert("Broken".into(), bad);
        prefs.user_poses.insert("  ".into(), Default::default());
        save(&path, &prefs).unwrap();
        let loaded = load(&path);
        let names: Vec<_> = loaded.user_poses.keys().cloned().collect();
        assert_eq!(names, ["Waving"]);
        assert_eq!(loaded.user_poses["Waving"], sample().user_poses["Waving"]);
        let _ = std::fs::remove_file(path);
    }

    /// Scratch file under `target/`, which the test sandbox can always write.
    fn scratch_path(name: &str) -> std::path::PathBuf {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/preferences-tests");
        std::fs::create_dir_all(&dir).unwrap();
        dir.join(format!("{name}-{}.json", std::process::id()))
    }

    #[test]
    fn serde_round_trip_preserves_every_field() {
        let prefs = sample();
        let json = serde_json::to_string(&prefs).unwrap();
        assert_eq!(serde_json::from_str::<Preferences>(&json).unwrap(), prefs);
    }

    #[test]
    fn every_field_survives_a_save_load_cycle() {
        let path = scratch_path("cycle");
        let _ = std::fs::remove_file(&path);
        let prefs = sample();
        save(&path, &prefs).unwrap();
        assert_eq!(load(&path), prefs);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn corrupt_file_falls_back_to_defaults_without_panicking() {
        let path = scratch_path("corrupt");
        std::fs::write(&path, "{ this is not json").unwrap();
        assert_eq!(load(&path), Preferences::default());
        std::fs::write(&path, "[]").unwrap();
        assert_eq!(load(&path), Preferences::default());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn missing_file_returns_defaults() {
        let path = scratch_path("missing");
        let _ = std::fs::remove_file(&path);
        assert_eq!(load(&path), Preferences::default());
    }

    #[test]
    fn partial_file_keeps_stated_fields_and_defaults_the_rest() {
        let path = scratch_path("partial");
        std::fs::write(&path, "{\"theme\":\"dark\",\"iterations\":24}").unwrap();
        let prefs = load(&path);
        assert_eq!(prefs.theme, ThemeChoice::Dark);
        assert_eq!(prefs.iterations, 24);
        assert_eq!(prefs.snap_mm, Preferences::default().snap_mm);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn out_of_range_values_are_clamped_to_solver_and_board_ranges() {
        let path = scratch_path("clamped");
        std::fs::write(
            &path,
            "{\"snap_mm\":-5.0,\"dt\":9.0,\"iterations\":9999,\"mesh_mm\":1.0e9}",
        )
        .unwrap();
        let prefs = load(&path);
        assert_eq!(prefs.snap_mm, SNAP_MM_MIN);
        assert_eq!(prefs.dt, DT_MAX);
        assert_eq!(prefs.iterations, ITERATIONS_MAX);
        let _ = std::fs::remove_file(&path);
    }

    /// Preferences saved before updates existed check automatically; a skipped version and
    /// "Never" survive a reload.
    #[test]
    fn update_preferences_default_to_automatic_checks_and_round_trip() {
        let legacy = super::parse(r#"{"theme":"dark"}"#);
        assert!(legacy.updates.check_automatically);
        assert_eq!(legacy.updates.skipped_version, None);
        let never =
            super::parse(r#"{"updates":{"check_automatically":false,"skipped_version":"0.2.7"}}"#);
        assert!(!never.updates.check_automatically);
        assert_eq!(never.updates.skipped_version.as_deref(), Some("0.2.7"));
        let json = serde_json::to_string(&never).unwrap();
        assert_eq!(serde_json::from_str::<Preferences>(&json).unwrap(), never);
        // A broken updates section falls back alone.
        let broken = super::parse(r#"{"theme":"light","updates":{"check_automatically":"x"}}"#);
        assert_eq!(broken.theme, ThemeChoice::Light);
        assert!(broken.updates.check_automatically);
    }

    #[test]
    fn navigation_mode_defaults_by_platform_and_keeps_backward_compatibility() {
        assert_eq!(
            NavigationMode::default(),
            if cfg!(target_os = "macos") {
                NavigationMode::Trackpad
            } else {
                NavigationMode::Mouse
            }
        );

        let legacy = super::parse(r#"{"theme":"dark","iterations":20}"#);
        assert_eq!(legacy.theme, ThemeChoice::Dark);
        assert_eq!(legacy.iterations, 20);
        assert_eq!(legacy.navigation, NavigationMode::platform_default());

        let trackpad = super::parse(r#"{"navigation":"trackpad"}"#);
        assert_eq!(trackpad.navigation, NavigationMode::Trackpad);
        let mouse = super::parse(r#"{"navigation":"mouse"}"#);
        assert_eq!(mouse.navigation, NavigationMode::Mouse);

        let broken = super::parse(r#"{"theme":"light","navigation":"joystick"}"#);
        assert_eq!(broken.theme, ThemeChoice::Light);
        assert_eq!(broken.navigation, NavigationMode::platform_default());
    }

    #[test]
    fn apply_installs_a_real_dark_style_and_the_reviewed_light_style() {
        let ctx = egui::Context::default();
        let light = Preferences {
            theme: ThemeChoice::Light,
            ..Preferences::default()
        };
        let dark = Preferences {
            theme: ThemeChoice::Dark,
            ..Preferences::default()
        };
        let reviewed = egui::Color32::from_rgb(0xF2, 0xF1, 0xEE);

        apply(&ctx, &light);
        assert_eq!(
            ctx.style_of(egui::Theme::Light).visuals.panel_fill,
            reviewed
        );
        assert_eq!(ctx.style_of(egui::Theme::Dark).visuals.panel_fill, reviewed);
        assert!(!ctx.style_of(egui::Theme::Light).visuals.dark_mode);

        apply(&ctx, &dark);
        let dark_fill = ctx.style_of(egui::Theme::Dark).visuals.panel_fill;
        assert_ne!(dark_fill, reviewed, "dark must not reuse the light fill");
        assert_eq!(
            ctx.style_of(egui::Theme::Light).visuals.panel_fill,
            dark_fill
        );
        assert!(ctx.style_of(egui::Theme::Dark).visuals.dark_mode);

        // Switching back must restore the reviewed light palette exactly.
        apply(&ctx, &light);
        assert_eq!(
            ctx.style_of(egui::Theme::Light).visuals.panel_fill,
            reviewed
        );
        assert!(!ctx.style_of(egui::Theme::Light).visuals.dark_mode);
    }

    /// The window is drawn in the language the preferences name, its message with a value
    /// included.
    #[test]
    fn the_window_is_drawn_in_the_language_of_the_preferences() {
        use super::super::i18n::Language;
        let ctx = egui::Context::default();
        // What the window draws with these preferences, a text a line.
        let drawn = |prefs: &mut Preferences| -> Vec<String> {
            apply(&ctx, prefs);
            // The fonts a context is given take effect on its next pass, and a new window's
            // first pass only sizes it: the second frame is the first that shows its text.
            let frame = |prefs: &mut Preferences, changed: &mut bool| {
                let mut open = true;
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(1280., 1200.),
                        )),
                        ..Default::default()
                    },
                    |ctx| window(ctx, &mut open, prefs, changed),
                );
                output.textures_delta.clear();
                output
            };
            let mut changed = false;
            let _ = frame(prefs, &mut changed);
            let output = frame(prefs, &mut changed);
            // The texts of the window, those of the groups it nests included.
            fn texts_of(shapes: &[egui::Shape], out: &mut Vec<String>) {
                for shape in shapes {
                    match shape {
                        egui::Shape::Text(text) => out.push(text.galley.text().to_owned()),
                        egui::Shape::Vec(inner) => texts_of(inner, out),
                        _ => {}
                    }
                }
            }
            let mut texts = Vec::new();
            for clipped in &output.shapes {
                texts_of(std::slice::from_ref(&clipped.shape), &mut texts);
            }
            texts
        };
        let mut prefs = Preferences {
            language: Language::Chinese,
            ..Preferences::default()
        };
        let chinese = drawn(&mut prefs).join("\n");
        for text in [
            "首选项",
            "外观",
            "主题",
            "浅色",
            "吸附步长（mm）",
            "启动时显示线框",
            "更新",
            "恢复默认值",
        ] {
            assert!(chinese.contains(text), "{text:?} is not drawn: {chinese}");
        }
        // The line naming the preferences file is drawn with its file name.
        assert!(chinese.contains("preferences.json"), "{chinese}");
        prefs.language = Language::English;
        let english = drawn(&mut prefs).join("\n");
        assert!(english.contains("Snap step (mm)"), "{english}");
        prefs.language = Language::Japanese;
        let japanese = drawn(&mut prefs).join("\n");
        assert!(japanese.contains("日本語"), "{japanese}");
        assert!(japanese.contains("Snap step (mm)"), "{japanese}");
    }

    #[test]
    fn startup_load_uses_system_language_only_when_no_preferences_file_exists() {
        use super::super::i18n::Language;
        let path = scratch_path("missing-locale-prefs");
        let _ = std::fs::remove_file(&path);

        let detected = load_for_startup_with(&path, true, || Language::Chinese);
        assert_eq!(detected.language, Language::Chinese);

        let fixed = load_for_startup_with(&path, false, || Language::Chinese);
        assert_eq!(fixed.language, Language::English);

        // An unreadable/non-UTF-8 file is not a first-run absence: keep default English.
        std::fs::write(&path, [0xffu8, 0xfe]).unwrap();
        let corrupt = load_for_startup_with(&path, true, || Language::Chinese);
        assert_eq!(corrupt.language, Language::English);

        let saved = Preferences {
            language: Language::English,
            ..Preferences::default()
        };
        save(&path, &saved).unwrap();
        let kept = load_for_startup_with(&path, true, || Language::Chinese);
        assert_eq!(kept.language, Language::English);

        let _ = std::fs::remove_file(&path);
    }
}
