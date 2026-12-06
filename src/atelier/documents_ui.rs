//! Document lifecycle. Dialog cancellation never changes the document or saved path.
use super::*;
use rfd::{FileDialog, MessageButtons, MessageDialog, MessageDialogResult};
use std::time::Instant;
#[path = "avatar_import_ui.rs"]
mod avatar_import_ui;
#[path = "dxf_aama_ui.rs"]
mod dxf_aama_ui;
#[path = "pattern_import_ui.rs"]
mod pattern_import_ui;
#[path = "svg_import_ui.rs"]
mod svg_import_ui;
#[path = "template_browser.rs"]
mod template_browser;

pub(super) struct DocumentUi {
    browser: template_browser::Browser,
    avatar_import: avatar_import_ui::ImportUi,
    pattern_import: pattern_import_ui::ImportUi,
    dxf_aama: dxf_aama_ui::DxfAamaUi,
    svg_import: svg_import_ui::ImportUi,
    staged_avatar: Option<fashioncraft::avatar_import::StagedAvatar>,
    pub(super) path: Option<PathBuf>,
    pub dirty: bool,
    last_recovery: Instant,
    recovery: PathBuf,
    /// Held locked while this window is open, so another window starting knows that this
    /// window's recovery snapshot is in use and not left by a crash.
    _recovery_lock: Option<std::fs::File>,
    checked_recovery: bool,
    closing: bool,
    smoke_fixture: Option<PathBuf>,
    /// The window title last sent. Sending one asks egui for another frame, so it is sent only
    /// when it changes: sent every frame, the window redrew without end even when idle (four
    /// CPU cores busy on a software-rendered Windows).
    title_sent: String,
}
impl DocumentUi {
    fn dismiss_modals_for_close(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().close_requested()) {
            // Let the ordinary Save/Discard/Cancel close flow run below.
            // A modal's early return must not bypass dirty-document protection.
            self.avatar_import = Default::default();
            self.pattern_import = Default::default();
            self.dxf_aama.import = Default::default();
            self.svg_import = Default::default();
            self.browser.open = false;
            self.browser.confirming = false;
        }
    }
    pub fn new(output: &std::path::Path, path: Option<PathBuf>, modified: bool) -> Self {
        // A window opened on a document opens that document, not a snapshot.
        let opened_a_document = path.is_some();
        Self {
            browser: Default::default(),
            avatar_import: Default::default(),
            pattern_import: Default::default(),
            dxf_aama: Default::default(),
            svg_import: Default::default(),
            staged_avatar: None,
            // The example the app opens with is not the user's work until they change it, so
            // New and Open do not ask to save it.
            dirty: modified,
            path,
            last_recovery: Instant::now(),
            recovery: output.join(format!("recovery-{}.json", std::process::id())),
            _recovery_lock: recovery_lock(output),
            checked_recovery: opened_a_document,
            closing: false,
            title_sent: String::new(),
            smoke_fixture: None,
        }
    }
}
/// This window's lock on its recovery snapshot (`recovery-<pid>.lock`), held while it is open.
fn recovery_lock(output: &std::path::Path) -> Option<std::fs::File> {
    std::fs::create_dir_all(output).ok()?;
    let file =
        std::fs::File::create(output.join(format!("recovery-{}.lock", std::process::id()))).ok()?;
    file.try_lock().ok()?;
    Some(file)
}

/// Whether the window that saved `snapshot` is still open: its lock is held. Snapshots of
/// closed or crashed windows (or of versions without locks) are not in use.
fn snapshot_in_use(snapshot: &std::path::Path) -> bool {
    std::fs::OpenOptions::new()
        .write(true)
        .open(snapshot.with_extension("lock"))
        .is_ok_and(|f| matches!(f.try_lock(), Err(std::fs::TryLockError::WouldBlock)))
}

/// Moves a recovery snapshot that was not taken up, with its assets folder, into
/// `recovery-archive/` beside it, so it is no longer offered but can still be opened by hand.
/// Its lock goes. The assets move with the snapshot, so its relative paths still resolve.
fn archive_snapshot(output: &std::path::Path, snapshot: &std::path::Path) {
    let archive = output.join("recovery-archive");
    let Some(name) = snapshot.file_name() else {
        return;
    };
    if std::fs::create_dir_all(&archive).is_err() {
        return;
    }
    let _ = std::fs::rename(snapshot, archive.join(name));
    let mut assets = name.to_os_string();
    assets.push(".assets");
    let assets_dir = snapshot.with_file_name(&assets);
    if assets_dir.is_dir() {
        let _ = std::fs::rename(&assets_dir, archive.join(&assets));
    }
    let _ = std::fs::remove_file(snapshot.with_extension("lock"));
}

/// Removes `recovery-*.lock` files that no open window holds and that have no snapshot beside
/// them: a window that crashed or was killed never removes its own.
fn remove_stale_locks(output: &std::path::Path, own: &std::path::Path) {
    let own_lock = own.with_extension("lock");
    for path in std::fs::read_dir(output)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|e| e.path())
    {
        let is_lock = path
            .file_name()
            .and_then(|s| s.to_str())
            .is_some_and(|s| s.starts_with("recovery-") && s.ends_with(".lock"));
        if is_lock
            && path != own_lock
            && !path.with_extension("json").exists()
            && !snapshot_in_use(&path.with_extension("json"))
        {
            let _ = std::fs::remove_file(&path);
        }
    }
}

fn install_avatar(
    prepared: fashioncraft::avatar_import::Prepared,
    project: &mut FittingProject,
    scene: &mut FittingScene,
    authoring: &mut AuthoringUi,
    document: &mut DocumentUi,
    generation: &mut u64,
) {
    let (new_project, new_scene, asset) = prepared.into_parts();
    *project = new_project;
    *scene = new_scene;
    *authoring = AuthoringUi::default();
    authoring.selected = project.template.panels.first().map(|p| p.id.clone());
    document.staged_avatar = Some(asset);
    document.avatar_import = Default::default();
    document.dirty = true;
    *generation += 1;
}
fn prepare_pattern_edit(
    import: &pattern_import_ui::ImportUi,
    project: &FittingProject,
    scene: &FittingScene,
) -> Result<fashioncraft::authoring::Edit, String> {
    import.prepare(
        &project.template,
        pattern_arrangement_origin(project, scene),
    )
}
fn prepare_svg_edit(
    import: &svg_import_ui::ImportUi,
    project: &FittingProject,
    scene: &FittingScene,
) -> Result<fashioncraft::authoring::Edit, String> {
    import.prepare(
        &project.template,
        pattern_arrangement_origin(project, scene),
    )
}
fn pattern_arrangement_origin(project: &FittingProject, scene: &FittingScene) -> glam::DVec3 {
    // Separate the new row along X from both the current drape and the avatar.
    // Use current positions, not only the original arrangement.
    let right = scene
        .state
        .x
        .iter()
        .chain(scene.collider.surface.vertices.iter())
        .map(|p| p.x)
        .fold(0., f64::max);
    let thickness = project
        .template
        .fabrics
        .iter()
        .map(|f| f.properties.thickness)
        .fold(0., f64::max);
    glam::DVec3::new(right + 0.2 + scene.collider.clearance + thickness, 1.5, 0.5)
}
fn install_template(
    prepared: fashioncraft::template_catalog::Prepared,
    project: &mut FittingProject,
    scene: &mut FittingScene,
    authoring: &mut AuthoringUi,
    document: &mut DocumentUi,
) {
    *project = prepared.project;
    *scene = prepared.scene;
    *authoring = AuthoringUi::default();
    authoring.selected = project.template.panels.first().map(|p| p.id.clone());
    document.path = None;
    document.dirty = true;
    document.browser = Default::default();
}
impl Atelier {
    /// Offer `path` in the avatar import confirmation, as if it had been chosen there.
    pub(super) fn offer_avatar(&mut self, path: &std::path::Path) {
        let import = &mut self.document.avatar_import;
        import.open = true;
        import.choose(path);
    }
}

impl Atelier {
    pub(super) fn svg_dialog_status(&self) -> (bool, bool, usize, bool) {
        self.document.svg_import.smoke_status()
    }
    pub(super) fn open_svg_import(&mut self) {
        let ui_lang = self.prefs.language;
        if self.authoring.preview.is_some() || self.has_document_draft() {
            self.status = i18n::tr(ui_lang, "Finish or cancel the current drawing, placement or sewing before importing patterns").into();
            return;
        }
        self.playing = false;
        self.document.svg_import.begin(&self.project.template);
    }
    fn svg_import_tick(&mut self, ctx: &egui::Context) {
        let ui_lang = self.prefs.language;
        use svg_import_ui::Action;
        match self.document.svg_import.show(ctx, &self.project.template) {
            Some(Action::Choose) => {
                if let Some(path) = self.svg_smoke_fixture() {
                    self.document.svg_import.choose(&path);
                } else if let Some(path) = FileDialog::new()
                    .set_title(i18n::tr(ui_lang, "Import SVG patterns"))
                    .add_filter("SVG", &["svg"])
                    .pick_file()
                {
                    self.document.svg_import.choose(&path);
                }
            }
            Some(Action::Cancel) => self.document.svg_import = Default::default(),
            Some(Action::Confirm) => {
                match prepare_svg_edit(&self.document.svg_import, &self.project, &self.scene) {
                    Ok(edit) => {
                        let delayed = match self.svg_smoke_worker(ctx) {
                            Ok(done) => done,
                            Err(error) => {
                                self.svg_smoke_failure(error);
                                return;
                            }
                        };
                        self.authoring.history.record(self.project.template.clone());
                        self.install_edit(edit);
                        self.svg_smoke_deliver(delayed);
                        self.authoring.board.request_fit();
                        self.document.svg_import = Default::default();
                        self.status = i18n::tr(ui_lang, "SVG panels added · move and sew them in the workspace · Undo is available").into();
                    }
                    Err(error) => self.document.svg_import.error = Some(error),
                }
            }
            None => {}
        }
    }
    pub(super) fn open_pattern_import(&mut self) {
        let ui_lang = self.prefs.language;
        if self.authoring.preview.is_some() || self.has_document_draft() {
            self.status = i18n::tr(ui_lang, "Finish or cancel the current drawing, placement or sewing before importing patterns").into();
            return;
        }
        self.playing = false;
        self.document.pattern_import.begin(&self.project.template);
    }
    fn pattern_import_tick(&mut self, ctx: &egui::Context) {
        let ui_lang = self.prefs.language;
        use pattern_import_ui::Action;
        match self
            .document
            .pattern_import
            .show(ctx, &self.project.template)
        {
            Some(Action::Choose) => {
                if let Some(path) = FileDialog::new()
                    .set_title(i18n::tr(ui_lang, "Import DXF patterns"))
                    .add_filter("ASCII DXF", &["dxf"])
                    .pick_file()
                {
                    // An apparel DXF goes to the importer that keeps its allowances, notches
                    // and grain.
                    let apparel = fashioncraft::garment::dxf_aama::load(&path)
                        .is_ok_and(|text| fashioncraft::garment::dxf_aama::is_apparel(&text));
                    if apparel {
                        self.document.pattern_import = Default::default();
                        self.document.dxf_aama.import.begin(&self.project.template);
                        self.document.dxf_aama.import.choose(&path);
                    } else {
                        self.document.pattern_import.choose(&path);
                    }
                }
            }
            Some(Action::Cancel) => self.document.pattern_import = Default::default(),
            Some(Action::Confirm) => {
                match prepare_pattern_edit(
                    &self.document.pattern_import,
                    &self.project,
                    &self.scene,
                ) {
                    Ok(edit) => {
                        self.authoring.history.record(self.project.template.clone());
                        self.install_edit(edit);
                        self.document.pattern_import = Default::default();
                        self.status = i18n::tr(ui_lang, "DXF panels added · move and sew them in the workspace · Undo is available").into();
                    }
                    Err(error) => self.document.pattern_import.error = Some(error),
                }
            }
            None => {}
        }
    }
    /// Open the importer that reads `path` with the file already chosen, as if the person had
    /// picked it in the importer's dialog: they review it and confirm, as one undoable step.
    /// Returns which importer opened.
    pub(super) fn open_importer_with(
        &mut self,
        ctx: &egui::Context,
        path: &std::path::Path,
    ) -> Result<&'static str, String> {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        match fashioncraft::attachments::kind_of(&path.to_string_lossy()) {
            fashioncraft::attachments::Kind::Pattern if ext == "svg" => {
                self.open_svg_import();
                self.document.svg_import.choose(path);
                Ok("the SVG pattern importer")
            }
            fashioncraft::attachments::Kind::Pattern => {
                let apparel = fashioncraft::garment::dxf_aama::load(path)
                    .is_ok_and(|text| fashioncraft::garment::dxf_aama::is_apparel(&text));
                if apparel {
                    self.open_dxf_aama_import();
                    self.document.dxf_aama.import.choose(path);
                    Ok("the DXF-AAMA/ASTM importer")
                } else {
                    self.open_pattern_import();
                    self.document.pattern_import.choose(path);
                    Ok("the DXF importer")
                }
            }
            fashioncraft::attachments::Kind::Model => {
                self.open_avatar_import(ctx);
                self.choose_avatar(path);
                Ok("the avatar importer")
            }
            other => Err(format!(
                "FashionCraft has no importer an agent can open for a {}",
                other.label()
            )),
        }
    }
    /// Put an avatar file in the open importer, as if picked in its dialog.
    pub(super) fn choose_avatar(&mut self, path: &std::path::Path) {
        self.document.avatar_import.choose(path);
    }
    pub(super) fn open_avatar_import(&mut self, ctx: &egui::Context) {
        // Pause controls without changing generation or rewinding the worker.
        // Cancelling the importer is not a document replacement.
        self.playing = false;
        self.submit(ctx, false);
        self.document.avatar_import = avatar_import_ui::ImportUi {
            open: true,
            ..Default::default()
        };
    }
    fn avatar_import_tick(&mut self, ctx: &egui::Context) {
        use avatar_import_ui::Action;
        match self.document.avatar_import.show(ctx, self.prefs.language) {
            Some(Action::Choose) => {
                if let Some(path) = FileDialog::new()
                    .set_title(i18n::tr(self.prefs.language, "Import static avatar"))
                    .add_filter(
                        "Static mesh",
                        &[
                            "obj", "gltf", "glb", "vrm", "stl", "ply", "dae", "fbx", "abc", "usda",
                            "usd", "usdz",
                        ],
                    )
                    .pick_file()
                {
                    self.document.avatar_import.choose(&path);
                }
            }
            Some(Action::Cancel) => self.document.avatar_import = Default::default(),
            Some(Action::Confirm) => {
                if let Err(error) = self.install_avatar_candidate() {
                    self.document.avatar_import.error = Some(error);
                }
            }
            None => {}
        }
    }
    /// Replace the avatar with the one chosen in the import confirmation, as its Confirm
    /// button does; agents call it after choosing a file themselves.
    pub(super) fn install_avatar_candidate(&mut self) -> Result<(), String> {
        self.install_avatar_checked()
    }
    /// Choose `path` as the avatar to install and install it, without the confirmation.
    pub(super) fn install_avatar_file(&mut self, path: &std::path::Path) -> Result<(), String> {
        self.document.avatar_import.choose(path);
        if let Some(e) = self.document.avatar_import.error.take() {
            return Err(e);
        }
        self.install_avatar_checked()
    }
    fn install_avatar_checked(&mut self) -> Result<(), String> {
        let candidate = self
            .document
            .avatar_import
            .candidate
            .as_ref()
            .ok_or("No avatar chosen")?;
        let prepared = candidate.prepare(&self.project, self.settings.clone())?;
        let source = self.redrape_source();
        self.remove_recovery();
        install_avatar(
            prepared,
            &mut self.project,
            &mut self.scene,
            &mut self.authoring,
            &mut self.document,
            &mut self.generation,
        );
        self.authoring.board.snap_mm = self.prefs.snap_mm;
        self.authoring.redrape_from = source;
        self.playing = false;
        self.pending = false;
        self.grab = None;
        self.drag_plane = None;
        self.issue.invalidate();
        self.metrics = None;
        self.simulation_error = None;
        self.status = i18n::tr(
            self.prefs.language,
            "Avatar replaced · drape reset · Re-drape brings the drape from the previous avatar",
        )
        .into();
        Ok(())
    }
    pub(super) fn template_browser_open(&self) -> bool {
        self.document.browser.open
    }
    pub(super) fn open_template_browser(&mut self, ctx: &egui::Context) {
        self.pause_document(ctx);
        self.document.browser.begin();
    }
    fn template_browser_tick(&mut self, ctx: &egui::Context) {
        use template_browser::Action;
        let dirty =
            self.document.dirty || self.authoring.preview.is_some() || self.has_document_draft();
        let action = self.document.browser.show(ctx, dirty);
        match action {
            Some(Action::Cancel) => {
                self.document.browser.open = false;
                self.document.browser.confirming = false;
            }
            Some(Action::Import) => {
                if let Some(path) = FileDialog::new()
                    .set_title(i18n::tr_ui("Import native garment template"))
                    .add_filter("FashionCraft template JSON", &["json"])
                    .pick_file()
                {
                    use std::io::Read;
                    let result = (|| {
                        let mut bytes = Vec::new();
                        std::fs::File::open(&path)
                            .map_err(|e| e.to_string())?
                            .take(8 * 1024 * 1024 + 1)
                            .read_to_end(&mut bytes)
                            .map_err(|e| e.to_string())?;
                        fashioncraft::template_catalog::Selection::external(
                            &bytes,
                            path.display().to_string(),
                        )
                    })();
                    match result {
                        Ok(selection) => {
                            self.document.browser.selection = Some(selection);
                            self.document.browser.error = None;
                        }
                        Err(error) => {
                            self.document.browser.selection = None;
                            self.document.browser.error = Some(error);
                        }
                    }
                }
            }
            Some(Action::Prepare) => {
                if let Some(selection) = &self.document.browser.selection {
                    match selection
                        .prepare_with_simulation(&self.project, Some(self.settings.clone()))
                    {
                        Ok(_) => {
                            self.document.browser.confirming = true;
                            self.document.browser.error = None;
                        }
                        Err(error) => self.document.browser.error = Some(error),
                    }
                }
            }
            Some(Action::SaveAndOpen) | Some(Action::Open) => {
                if action == Some(Action::SaveAndOpen) && !self.save_document(ctx, false) {
                    return;
                }
                if let Some(selection) = &self.document.browser.selection {
                    // Revalidate against the current avatar/settings at confirmation.
                    // Only a complete candidate may replace the document.
                    match selection
                        .prepare_with_simulation(&self.project, Some(self.settings.clone()))
                    {
                        Ok(prepared) => {
                            self.pause_document(ctx);
                            self.remove_recovery();
                            install_template(
                                prepared,
                                &mut self.project,
                                &mut self.scene,
                                &mut self.authoring,
                                &mut self.document,
                            );
                            // A paused request still references the previous scene.
                            // Its eventual response must never overwrite this garment.
                            self.generation += 1;
                            self.pending = false;
                            self.playing = false;
                            self.authoring.board.snap_mm = self.prefs.snap_mm;
                            if let Some(poly) = self
                                .project
                                .template
                                .panels
                                .iter()
                                .find_map(|p| p.polygon.as_ref())
                            {
                                let m = poly.meshing_settings();
                                self.mesh_mm = m.target_edge_m * 1000.;
                                self.anisotropy = m.anisotropy;
                                self.mesh_axis = m.axis_degrees;
                            }
                            self.issue.invalidate();
                            self.metrics = None;
                            self.simulation_error = None;
                            self.grab = None;
                            self.drag_plane = None;
                            self.status =
                                "Template opened as a new project · Save As to keep it".into();
                        }
                        Err(error) => self.document.browser.error = Some(error),
                    }
                }
            }
            None => {}
        }
    }
    fn has_document_draft(&self) -> bool {
        !self.authoring.draft.is_empty()
            || !self.authoring.ends.is_empty()
            || self.authoring.sewing.sides.iter().any(|s| !s.is_empty())
            || self.authoring.sewing.start.is_some()
    }
    fn pause_document(&mut self, ctx: &egui::Context) {
        self.playing = false;
        self.generation += 1;
        self.pending = false;
        self.submit(ctx, false);
    }
    pub(super) fn snapshot_document(&self) -> FittingProject {
        let mut project = self.project.clone();
        project.prearrange = false;
        project.simulation = Some(self.settings.clone());
        project.state = Some(self.scene.state.clone());
        project.animation_take = self.take_to_save();
        project
    }
    /// Saves a copy of the project to `path` without a dialog (agents use it). Unlike Save As,
    /// the open document stays tied to its own file, keeps its unsaved mark and its recovery
    /// snapshot: the copy is not where the person's next Save goes. Returns the path.
    pub(super) fn save_document_copy(
        &mut self,
        ctx: &egui::Context,
        path: PathBuf,
    ) -> Result<String, String> {
        self.pause_document(ctx);
        if !self.commit_placement() {
            return Err(self.status.clone());
        }
        self.snapshot_document()
            .save(&path)
            .map_err(|e| e.to_string())?;
        self.remember_recent(&path);
        self.status = format!("Saved a copy at {}", path.display());
        Ok(path.display().to_string())
    }
    pub(super) fn save_document(&mut self, ctx: &egui::Context, save_as: bool) -> bool {
        self.pause_document(ctx);
        let path = if save_as || self.document.path.is_none() {
            FileDialog::new()
                .add_filter("FashionCraft project", &["json"])
                .set_file_name(
                    self.document
                        .path
                        .as_ref()
                        .and_then(|p| p.file_name())
                        .and_then(|s| s.to_str())
                        .unwrap_or("garment.clothcraft.json"),
                )
                .save_file()
        } else {
            self.document.path.clone()
        };
        let Some(path) = path else {
            return false;
        };
        if !self.commit_placement() {
            return false;
        }
        match self.snapshot_document().save(&path) {
            Ok(()) => {
                self.document.path = Some(path.clone());
                self.document.dirty = false;
                self.remove_recovery();
                self.remember_recent(&path);
                self.status = format!(
                    "Saved {}{}",
                    path.display(),
                    if self.has_document_draft() {
                        " · unfinished drawing/sewing is not included"
                    } else {
                        ""
                    }
                );
                true
            }
            Err(e) => {
                self.status = format!("Save failed: {e}");
                false
            }
        }
    }
    pub(super) fn can_replace_document(&mut self, ctx: &egui::Context) -> bool {
        self.pause_document(ctx);
        if !self.document.dirty && self.authoring.preview.is_none() && !self.has_document_draft() {
            return true;
        }
        match MessageDialog::new()
            .set_title(i18n::tr_ui("Unsaved garment"))
            .set_description(format!(
                "{}\n{}\n{}",
                i18n::tr_ui("Save committed changes before continuing?"),
                i18n::tr_ui("Unfinished drawing/sewing drafts are not saved."),
                i18n::tr_ui("Yes: save · No: discard · Cancel: stay here.")
            ))
            .set_buttons(MessageButtons::YesNoCancel)
            .show()
        {
            MessageDialogResult::Yes => self.save_document(ctx, false),
            MessageDialogResult::No => true,
            _ => false,
        }
    }
    pub(super) fn open_document_path(&mut self, path: PathBuf, recovered: bool) {
        let result = (|| {
            let mut project = FittingProject::load(&path)?;
            let mut relinked = false;
            if !project.avatar_path.is_file() {
                if self.smoke
                    && self
                        .authoring_smoke
                        .as_ref()
                        .is_some_and(|smoke| smoke.tests_documents())
                {
                    return Err("Appearance fixture avatar is missing; no dialog opened".to_owned());
                }
                let Some(avatar) = FileDialog::new()
                    .set_title(i18n::tr_ui("Locate missing avatar OBJ"))
                    .add_filter("Avatar mesh", &["obj"])
                    .pick_file()
                else {
                    return Err("Open cancelled: avatar was not located".to_owned());
                };
                project.avatar_path = avatar;
                relinked = true;
            }
            let scene = project.compile()?;
            Ok((project, scene, relinked))
        })();
        match result {
            Ok((project, scene, relinked)) => {
                self.remove_recovery();
                self.settings = project.simulation.clone().unwrap_or_else(|| VbdSettings {
                    dt: self.prefs.dt,
                    iterations: self.prefs.iterations,
                    friction: super::environment_ui::DEFAULT_FRICTION,
                    ..Default::default()
                });
                if let Some(poly) = project
                    .template
                    .panels
                    .iter()
                    .find_map(|p| p.polygon.as_ref())
                {
                    let m = poly.meshing_settings();
                    self.mesh_mm = m.target_edge_m * 1000.;
                    self.anisotropy = m.anisotropy;
                    self.mesh_axis = m.axis_degrees;
                }
                self.project = project;
                self.scene = scene;
                self.document.staged_avatar = None;
                self.authoring = AuthoringUi::default();
                self.authoring.board.snap_mm = self.prefs.snap_mm;
                self.restore_take(self.project.animation_take.clone());
                self.generation += 1;
                self.pending = false;
                self.playing = false;
                self.metrics = None;
                self.simulation_error = None;
                self.grab = None;
                self.drag_plane = None;
                if !recovered {
                    self.remember_recent(&path);
                }
                self.document.path = (!recovered).then_some(path);
                self.document.dirty = recovered || relinked;
                self.status = if recovered {
                    "Recovery opened · Save As to keep it"
                } else {
                    "Project opened"
                }
                .into();
            }
            Err(e) => self.status = format!("Open failed; current document retained: {e}"),
        }
    }
    pub(super) fn open_document(&mut self, ctx: &egui::Context, recovery: bool) {
        if !self.can_replace_document(ctx) {
            return;
        }
        let picker = FileDialog::new().add_filter("FashionCraft project", &["json"]);
        let picker = if recovery {
            picker
                .set_directory(&self.output)
                .set_title(i18n::tr_ui("Open a recovery-*.json snapshot"))
        } else {
            picker
        };
        if let Some(path) = picker.pick_file() {
            self.open_document_path(path, recovery);
        }
    }
    /// File › New: an empty project, the avatar and nothing else.
    pub(super) fn new_document(&mut self, ctx: &egui::Context) {
        // The scripted demos draw beside the rectangle new projects used to start with, and
        // delete it later: they keep it.
        if self.demo.is_some() {
            self.new_rectangle_document(ctx);
        } else {
            self.new_empty_document(ctx);
        }
    }
    /// A new project with a single unsewn, unpinned rectangle, for the scripted demos.
    fn new_rectangle_document(&mut self, ctx: &egui::Context) {
        let ui_lang = self.prefs.language;
        if !self.can_replace_document(ctx) {
            return;
        }
        let mut p = self.project.clone();
        let command = fashioncraft::authoring::Command::Primitive {
            kind: fashioncraft::garment::shapes::Primitive::Rectangle,
            size: glam::DVec2::new(0.4, 0.6),
            sweep_degrees: 180.,
            origin: glam::DVec2::ZERO,
            meshing: Default::default(),
            fabric: p.template.fabrics[0].id.clone(),
            replace: true,
        };
        match fashioncraft::authoring::apply(&p.template, command) {
            Ok(edit) => {
                p.template = edit.template;
                p.state = None;
                p.mesh_signature = None;
                p.prearrange = false;
                if !self.load(p) {
                    return;
                }
                self.begin_new_document();
                self.document.dirty = true;
                self.status = i18n::tr(ui_lang, "New project · one unsewn rectangle").into();
            }
            Err(e) => self.status = e,
        }
    }
    /// After a new document was loaded (File › New, the Home screen): it has no file, no
    /// history and nothing to save yet.
    pub(super) fn begin_new_document(&mut self) {
        self.remove_recovery();
        self.authoring.reset_for_new_document();
        self.document.path = None;
        self.document.dirty = false;
    }
    fn remove_recovery(&mut self) {
        if self.document.recovery.is_file() {
            let _ = std::fs::remove_file(&self.document.recovery);
        }
        // Its assets folder goes with it, or it is left behind on every discarded snapshot.
        let mut assets = self.document.recovery.clone().into_os_string();
        assets.push(".assets");
        let assets = std::path::PathBuf::from(assets);
        if assets.is_dir() {
            let _ = std::fs::remove_dir_all(&assets);
        }
        self.document.last_recovery = Instant::now();
    }
    // Only the explicitly selected acceptance scenario reaches this adapter.
    // It substitutes a fixture path for dialogs, not the Save/Open transactions.
    fn appearance_document_smoke(&mut self, ctx: &egui::Context) {
        let ui_lang = self.prefs.language;
        let save = ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::S));
        let open = ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::O));
        if save {
            if self.document.smoke_fixture.is_none() {
                match reserve_appearance_fixture(&self.output) {
                    Ok(path) => self.document.smoke_fixture = Some(path),
                    Err(error) => {
                        self.status = error;
                        return;
                    }
                }
            }
            self.document.path = self.document.smoke_fixture.clone();
            self.save_document(ctx, false);
        } else if open {
            let Some(path) = self.document.smoke_fixture.clone() else {
                self.status = i18n::tr(ui_lang, "Appearance fixture has not been saved").into();
                return;
            };
            // The normal loader performs the missing-avatar check immediately
            // before any picker, with dialogs disabled for this scenario.
            self.open_document_path(path, false);
        }
    }
    pub(super) fn document_tick(&mut self, ctx: &egui::Context) {
        self.svg_smoke_tick(ctx);
        self.document.dismiss_modals_for_close(ctx);
        self.svg_import_tick(ctx);
        if self.document.svg_import.open {
            return;
        }
        self.dxf_aama_tick(ctx);
        if self.document.dxf_aama.import.open {
            return;
        }
        self.pattern_import_tick(ctx);
        if self.document.pattern_import.open {
            return;
        }
        self.avatar_import_tick(ctx);
        if self.document.avatar_import.open {
            return;
        }
        self.template_browser_tick(ctx);
        if self.document.browser.open {
            return;
        }
        if self.smoke {
            if self
                .authoring_smoke
                .as_ref()
                .is_some_and(|smoke| smoke.tests_documents())
            {
                self.appearance_document_smoke(ctx);
            }
            return;
        }
        if !self.document.checked_recovery {
            self.document.checked_recovery = true;
            // Locks left by windows that are gone (a crash, a killed process) mean nothing.
            remove_stale_locks(&self.output, &self.document.recovery);
            let stale: Vec<PathBuf> = std::fs::read_dir(&self.output)
                .ok()
                .into_iter()
                .flatten()
                .filter_map(Result::ok)
                .map(|e| e.path())
                .filter(|p| {
                    p.file_name()
                        .and_then(|s| s.to_str())
                        .is_some_and(|s| s.starts_with("recovery-") && s.ends_with(".json"))
                })
                // Another open window's snapshot is its live work, not something to recover.
                .filter(|p| *p != self.document.recovery && !snapshot_in_use(p))
                .collect();
            let newest = stale
                .iter()
                .max_by_key(|p| p.metadata().and_then(|m| m.modified()).ok())
                .cloned();
            let ui_lang = self.prefs.language;
            // A demo runs unattended and must not stop at a question.
            if let Some(path) = newest.filter(|_| self.demo.is_none()) {
                let open = MessageDialog::new()
                    .set_title(i18n::tr(ui_lang, "Recovery available"))
                    .set_description(format!(
                        "{}\n{}",
                        i18n::tr(ui_lang, "Open the last recovery snapshot?"),
                        path.display()
                    ))
                    .set_buttons(MessageButtons::YesNo)
                    .show()
                    == MessageDialogResult::Yes;
                // Whatever the answer, these snapshots are not offered again: "No" used to bring
                // the question back on every start. They are kept in recovery-archive/.
                for snapshot in stale.iter().filter(|p| !open || **p != path) {
                    archive_snapshot(&self.output, snapshot);
                }
                if open {
                    self.open_document_path(path, true);
                }
            }
        }
        let shortcut = if self.palette.open || self.profiles.open {
            0
        } else {
            ctx.input_mut(|i| {
                if i.consume_key(
                    egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
                    egui::Key::S,
                ) {
                    3
                } else if i.consume_key(egui::Modifiers::COMMAND, egui::Key::S) {
                    2
                } else if i.consume_key(egui::Modifiers::COMMAND, egui::Key::O) {
                    1
                } else {
                    0
                }
            })
        };
        match shortcut {
            1 => self.open_document(ctx, false),
            2 => {
                self.save_document(ctx, false);
            }
            3 => {
                self.save_document(ctx, true);
            }
            _ => {}
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.document.closing {
            if self.can_replace_document(ctx) {
                self.document.closing = true;
                self.remove_recovery();
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            }
        }
        if self.document.dirty
            && self.authoring.preview.is_none()
            && self.document.last_recovery.elapsed().as_secs() >= 60
        {
            let _ = std::fs::create_dir_all(&self.output);
            match self.snapshot_document().save(&self.document.recovery) {
                Ok(()) => {}
                Err(e) => self.status = format!("Recovery save failed: {e}"),
            }
            self.document.last_recovery = Instant::now();
        }
        let name = self
            .document
            .path
            .as_ref()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str())
            .unwrap_or(i18n::tr(self.prefs.language, "Untitled"));
        let title = format!(
            "{}{} — FashionCraft",
            name,
            if self.document.dirty { " *" } else { "" }
        );
        if title != self.document.title_sent {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.document.title_sent = title;
        }
        ctx.request_repaint_after(Duration::from_secs(5));
    }
}

#[cfg(test)]
mod template_tests {
    use super::super::authoring_smoke::widget_harness::Harness;
    use super::*;
    use fashioncraft::{garment::presets::GarmentKind, template_catalog::Selection};

    struct Case {
        browser: template_browser::Browser,
        document: DocumentUi,
        project: FittingProject,
        scene: FittingScene,
        authoring: AuthoringUi,
        installs: usize,
    }
    fn draw(ui: &mut egui::Ui, case: &mut Case) {
        let action = case.browser.show(ui.ctx(), case.document.dirty);
        match action {
            Some(template_browser::Action::Prepare) => {
                match case
                    .browser
                    .selection
                    .as_ref()
                    .unwrap()
                    .prepare(&case.project)
                {
                    Ok(_) => case.browser.confirming = true,
                    Err(e) => case.browser.error = Some(e),
                }
            }
            Some(template_browser::Action::Cancel) => {
                case.browser.open = false;
                case.browser.confirming = false;
            }
            Some(template_browser::Action::Open) => {
                let prepared = case
                    .browser
                    .selection
                    .as_ref()
                    .unwrap()
                    .prepare(&case.project)
                    .unwrap();
                install_template(
                    prepared,
                    &mut case.project,
                    &mut case.scene,
                    &mut case.authoring,
                    &mut case.document,
                );
                case.browser.open = false;
                case.installs += 1;
            }
            None => {}
            other => panic!("Unexpected action: {other:?}"),
        }
    }
    fn fixture(directory: &std::path::Path) -> Case {
        let avatar = directory.join("avatar.obj");
        std::fs::write(&avatar, "v 0 0 -10\nv 1 0 -10\nv 0 1 -10\nf 1 2 3\n").unwrap();
        let project = FittingProject::basic(GarmentKind::Dress, 1, avatar);
        let scene = project.compile().unwrap();
        let mut authoring = AuthoringUi::default();
        authoring.history.record(project.template.clone());
        let mut browser = template_browser::Browser::default();
        browser.begin();
        Case {
            browser,
            document: DocumentUi::new(directory, Some(directory.join("existing.json")), true),
            project,
            scene,
            authoring,
            installs: 0,
        }
    }
    #[test]
    fn named_widgets_templates_cancel_preserves_then_confirm_starts_new_document() {
        let directory = tempfile::tempdir().unwrap();
        let mut case = fixture(directory.path());
        let original = serde_json::to_vec(&case.project).unwrap();
        let saved = case.document.path.clone();
        let avatar = case.project.avatar_path.clone();
        let mut h = Harness::new(egui::vec2(900., 850.));
        for _ in 0..4 {
            h.frame(&mut case, &mut draw);
        }
        h.click("templates.choose.two-panel", &mut case, &mut draw)
            .unwrap();
        h.frame(&mut case, &mut draw);
        h.frame(&mut case, &mut draw);
        h.click("templates.prepare", &mut case, &mut draw).unwrap();
        h.frame(&mut case, &mut draw);
        h.frame(&mut case, &mut draw);
        assert!(case.browser.confirming);
        assert_eq!(case.installs, 0);
        h.click("templates.cancel", &mut case, &mut draw).unwrap();
        assert_eq!(serde_json::to_vec(&case.project).unwrap(), original);
        assert_eq!(case.document.path, saved);
        assert!(case.authoring.history.can_undo());
        h.frame(&mut case, &mut draw);
        case.browser.begin();
        h.frame(&mut case, &mut draw);
        h.frame(&mut case, &mut draw);
        h.frame(&mut case, &mut draw);
        h.frame(&mut case, &mut draw);
        h.click("templates.prepare", &mut case, &mut draw).unwrap();
        h.frame(&mut case, &mut draw);
        h.frame(&mut case, &mut draw);
        h.click("templates.confirm", &mut case, &mut draw).unwrap();
        assert_eq!(case.installs, 1);
        assert!(case.document.path.is_none());
        assert!(case.document.dirty);
        assert!(!case.authoring.history.can_undo());
        assert!(!case.authoring.history.can_redo());
        assert_eq!(case.project.avatar_path, avatar);
        assert_eq!(case.project.template.name, "Two panels / nonmatching seam");
        assert!(case.project.state.is_none());
        assert!(case.project.mesh_signature.is_none());
        assert!(!directory.path().join("existing.json").exists());
    }
    #[test]
    fn named_widgets_templates_small_window_keeps_confirmation_accessible() {
        let directory = tempfile::tempdir().unwrap();
        let mut case = fixture(directory.path());
        let mut h = Harness::new(egui::vec2(480., 360.));
        for _ in 0..4 {
            h.frame(&mut case, &mut draw);
        }
        h.click("templates.choose.two-panel", &mut case, &mut draw)
            .unwrap();
        h.frame(&mut case, &mut draw);
        h.frame(&mut case, &mut draw);
        h.click("templates.prepare", &mut case, &mut draw).unwrap();
        h.frame(&mut case, &mut draw);
        h.frame(&mut case, &mut draw);
        h.click("templates.cancel", &mut case, &mut draw).unwrap();
        assert_eq!(case.installs, 0);
    }
    #[test]
    fn named_widgets_templates_owns_keyboard_and_escape_preserves_document() {
        let directory = tempfile::tempdir().unwrap();
        let mut case = fixture(directory.path());
        let original = serde_json::to_vec(&case.project).unwrap();
        let mut h = Harness::new(egui::vec2(900., 850.));
        h.frame(&mut case, &mut draw);
        h.frame(&mut case, &mut draw);
        assert!(h.ctx.egui_wants_keyboard_input());
        h.key(
            "templates.close",
            egui::Key::Escape,
            egui::Modifiers::NONE,
            &mut case,
            &mut draw,
        )
        .unwrap();
        assert!(!case.browser.open);
        assert_eq!(case.installs, 0);
        assert_eq!(serde_json::to_vec(&case.project).unwrap(), original);
        assert!(case.authoring.history.can_undo());
    }
    #[test]
    fn named_widgets_templates_invalid_avatar_never_replaces_document() {
        let directory = tempfile::tempdir().unwrap();
        let mut case = fixture(directory.path());
        case.project.avatar_path = directory.path().join("missing.obj");
        let original = serde_json::to_vec(&case.project).unwrap();
        let saved = case.document.path.clone();
        let mut h = Harness::new(egui::vec2(900., 850.));
        for _ in 0..4 {
            h.frame(&mut case, &mut draw);
        }
        h.click("templates.choose.two-panel", &mut case, &mut draw)
            .unwrap();
        h.frame(&mut case, &mut draw);
        h.frame(&mut case, &mut draw);
        h.click("templates.prepare", &mut case, &mut draw).unwrap();
        h.frame(&mut case, &mut draw);
        h.frame(&mut case, &mut draw);
        assert!(case.browser.error.is_some());
        assert!(!case.browser.confirming);
        assert_eq!(case.installs, 0);
        assert_eq!(serde_json::to_vec(&case.project).unwrap(), original);
        assert_eq!(case.document.path, saved);
        assert!(Selection::external(b"invalid", "broken".into()).is_err());
    }
}

// Atomically refuse an existing fixture, including a dangling symlink. The file
// is reserved for this scenario before the ordinary atomic project writer runs.
fn reserve_appearance_fixture(output: &std::path::Path) -> Result<PathBuf, String> {
    let path = output.join("appearance-acceptance.clothcraft.json");
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|error| format!("Cannot reserve fresh appearance fixture: {error}"))?;
    Ok(path)
}

#[cfg(test)]
mod appearance_fixture_tests {
    use super::*;
    #[test]
    fn reservation_is_output_local_and_never_overwrites_existing_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let path = reserve_appearance_fixture(dir.path()).unwrap();
        assert_eq!(path.parent(), Some(dir.path()));
        std::fs::write(&path, b"existing project").unwrap();
        assert!(reserve_appearance_fixture(dir.path()).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"existing project");
    }
    #[test]
    fn missing_output_directory_fails_without_creating_a_fixture() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("missing");
        assert!(reserve_appearance_fixture(&missing).is_err());
        assert!(!missing.exists());
    }

    #[test]
    fn only_snapshots_of_closed_windows_are_offered_for_recovery() {
        let dir = tempfile::tempdir().unwrap();
        let snapshot = dir.path().join("recovery-41.json");
        std::fs::write(&snapshot, "{}").unwrap();
        // No lock at all: left by a version without locks, or never locked.
        assert!(!super::snapshot_in_use(&snapshot));
        // Its window is open: the lock is held.
        let held = std::fs::File::create(dir.path().join("recovery-41.lock")).unwrap();
        held.try_lock().unwrap();
        assert!(super::snapshot_in_use(&snapshot));
        // The window closed or crashed: the lock was let go.
        drop(held);
        assert!(!super::snapshot_in_use(&snapshot));
        // This window's own lock is taken and held.
        let own = super::recovery_lock(dir.path()).expect("own lock");
        let own_snapshot = dir
            .path()
            .join(format!("recovery-{}.json", std::process::id()));
        assert!(super::snapshot_in_use(&own_snapshot));
        drop(own);
    }

    #[test]
    fn a_snapshot_not_taken_up_is_archived_and_stale_locks_go() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path();
        // A declined snapshot of a crashed window, with its assets and its released lock.
        let snapshot = out.join("recovery-41.json");
        std::fs::write(&snapshot, "{}").unwrap();
        std::fs::create_dir_all(out.join("recovery-41.json.assets")).unwrap();
        std::fs::write(out.join("recovery-41.json.assets/avatar.obj"), "v 0 0 0").unwrap();
        std::fs::write(out.join("recovery-41.lock"), "").unwrap();
        super::archive_snapshot(out, &snapshot);
        assert!(!snapshot.exists() && !out.join("recovery-41.lock").exists());
        let archived = out.join("recovery-archive");
        assert!(archived.join("recovery-41.json").exists());
        assert!(archived.join("recovery-41.json.assets/avatar.obj").exists());
        // Locks of windows that are gone, with no snapshot, go; a held one and our own stay.
        std::fs::write(out.join("recovery-5180.lock"), "").unwrap();
        let held = std::fs::File::create(out.join("recovery-77.lock")).unwrap();
        held.try_lock().unwrap();
        let own = super::recovery_lock(out).expect("own lock");
        let own_snapshot = out.join(format!("recovery-{}.json", std::process::id()));
        super::remove_stale_locks(out, &own_snapshot);
        assert!(!out.join("recovery-5180.lock").exists());
        assert!(out.join("recovery-77.lock").exists());
        assert!(own_snapshot.with_extension("lock").exists());
        drop((held, own));
    }
}
