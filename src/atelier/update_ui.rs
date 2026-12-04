//! Help › Check for updates…, the check FashionCraft makes by itself after its first frame,
//! and the notice that offers a new version (see `fashioncraft::update`).
//!
//! The check, the download and the install run on threads of their own: the window never waits
//! for the network. An automatic check that cannot reach the server, or that finds a version
//! the person skipped, shows nothing. Installing in place restarts FashionCraft, so it is
//! refused while the project has unsaved changes; installs FashionCraft does not replace itself
//! (the ArtCraft launcher's, a tarball, a build from source) get the release page instead.
use super::*;
use fashioncraft::update as up;

/// What the update threads report.
enum Message {
    Checked(Box<up::UpdateCheck>),
    Downloaded(Result<std::path::PathBuf, String>),
    Installed(Result<up::InstallOutcome, String>),
}

/// The update check and its notice.
#[derive(Default)]
pub(super) struct UpdateUi {
    /// Whether the start-up check has been decided: made, or skipped.
    started: bool,
    receive: Option<mpsc::Receiver<Message>>,
    /// The check a person asked for: errors and "up to date" are shown too.
    manual: bool,
    /// A manual check was requested while an automatic check was still in flight.
    revalidate_after: bool,
    /// The latest check.
    result: Option<up::UpdateCheck>,
    /// Whether the notice shows.
    open: bool,
    checking: bool,
    installing: bool,
    /// A problem or a confirmation, under the notice's text.
    note: Option<String>,
    /// The install was refused because of unsaved changes.
    needs_save: bool,
}

/// What a button of the notice asks for.
enum Action {
    Install,
    OpenPage(String),
    Skip(String),
    Later,
    Save,
    Retry,
}

impl Atelier {
    /// Runs every frame: starts the automatic check once the first frame is drawn, takes the
    /// threads' results and draws the notice.
    pub(super) fn update_frame(&mut self, ctx: &egui::Context) {
        if !self.update.started && self.frames > 1 {
            self.update.started = true;
            let env = |key: &str| std::env::var_os(key);
            let exe = std::env::current_exe().ok();
            let scripted = self.smoke
                || self.demo.is_some()
                || self.perf.is_some()
                || self.authoring_smoke.is_some();
            if self.prefs.updates.check_automatically
                && !scripted
                && up::automatic_check_allowed(&env, exe.as_deref())
            {
                self.start_update_check(ctx, false);
            }
        }
        self.receive_update(ctx);
        self.update_window(ctx);
    }

    /// Help › Check for updates…: asks the server now and shows the answer, whatever it is.
    pub(super) fn check_for_updates_now(&mut self, ctx: &egui::Context) {
        self.update.open = true;
        self.update.note = None;
        self.update.needs_save = false;
        self.start_update_check(ctx, true);
    }

    fn start_update_check(&mut self, ctx: &egui::Context, manual: bool) {
        self.update.manual |= manual;
        if self.update.checking || self.update.installing {
            if manual && self.update.checking {
                self.update.revalidate_after = true;
            }
            return;
        }
        let (send, receive) = mpsc::channel();
        let url = up::manifest_url(&|key| std::env::var_os(key));
        let cache = self.output.join(up::CACHE_FILE);
        let repaint = ctx.clone();
        let mode = if manual {
            up::CheckMode::Revalidate
        } else {
            up::CheckMode::Automatic
        };
        let spawned = std::thread::Builder::new()
            .name("update-check".into())
            .spawn(move || {
                let installation = up::detect_current();
                let result = up::check(
                    &url,
                    &cache,
                    up::now_unix(),
                    mode,
                    &installation,
                    &mut up::Fetcher,
                );
                let _ = send.send(Message::Checked(Box::new(result)));
                repaint.request_repaint();
            });
        match spawned {
            Ok(_) => {
                self.update.receive = Some(receive);
                self.update.checking = true;
            }
            Err(error) if manual => self.update.note = Some(error.to_string()),
            Err(_) => {}
        }
    }

    fn receive_update(&mut self, ctx: &egui::Context) {
        let Some(receive) = &self.update.receive else {
            return;
        };
        let message = match receive.try_recv() {
            Ok(message) => message,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => {
                if self.update.manual || self.update.installing {
                    self.update.note =
                        Some(i18n::tr_ui("The update stopped unexpectedly").to_owned());
                }
                self.update.receive = None;
                self.update.checking = false;
                self.update.installing = false;
                self.update.revalidate_after = false;
                return;
            }
        };
        self.update.receive = None;
        match message {
            Message::Checked(result) => {
                self.update.checking = false;
                let revalidate_after = std::mem::take(&mut self.update.revalidate_after);
                let skipped = result.latest_version.is_some()
                    && self.prefs.updates.skipped_version == result.latest_version;
                if revalidate_after && result.check_status == up::CheckStatus::Cached {
                    self.update.result = Some(*result);
                    self.start_update_check(ctx, true);
                    return;
                }
                if self.update.manual || (result.update_available && !skipped) {
                    self.update.open = true;
                } else if let Some(error) = &result.error {
                    // An automatic check fails silently; the terminal keeps a trace.
                    eprintln!("FashionCraft: the update check did not answer: {error}");
                }
                self.update.result = Some(*result);
            }
            Message::Downloaded(Ok(file)) => {
                if self.document.dirty {
                    self.update.installing = false;
                    self.update.needs_save = true;
                    self.update.open = true;
                    self.update.note = Some(
                        i18n::tr_ui(
                            "Save or discard your changes first: updating restarts FashionCraft.",
                        )
                        .to_owned(),
                    );
                    return;
                }
                self.spawn_update_install(ctx, file);
            }
            Message::Downloaded(Err(error)) => {
                self.update.installing = false;
                self.update.note = Some(error);
                self.update.open = true;
            }
            Message::Installed(outcome) => {
                self.update.installing = false;
                match outcome {
                    Ok(outcome) if outcome.quit => {
                        self.status = outcome.message;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    Ok(outcome) => self.update.note = Some(outcome.message),
                    Err(error) => self.update.note = Some(error),
                }
                // The notice may have been closed meanwhile: what happened is shown again.
                self.update.open = true;
            }
        }
    }

    /// "Update and restart": refused with unsaved changes; otherwise downloads and verifies on a
    /// thread, re-checks unsaved changes on the UI thread, and installs only while still clean.
    fn start_update_install(&mut self, ctx: &egui::Context) {
        if self.update.checking || self.update.installing {
            return;
        }
        if self.document.dirty {
            self.update.needs_save = true;
            self.update.note = Some(
                i18n::tr_ui("Save or discard your changes first: updating restarts FashionCraft.")
                    .to_owned(),
            );
            return;
        }
        let Some(result) = &self.update.result else {
            return;
        };
        let (Some(_manifest), Some(asset), Some(_installation)) =
            (&result.manifest, result.asset.clone(), &result.installation)
        else {
            self.update.note =
                Some(i18n::tr_ui("update.json lists no file for this installation").to_owned());
            return;
        };
        let updates = self.output.join(up::UPDATES_DIR);
        let (send, receive) = mpsc::channel();
        let repaint = ctx.clone();
        let spawned = std::thread::Builder::new()
            .name("update-download".into())
            .spawn(move || {
                let outcome = up::download_verified(&asset, &updates, &mut up::Fetcher);
                let _ = send.send(Message::Downloaded(outcome));
                repaint.request_repaint();
            });
        match spawned {
            Ok(_) => {
                self.update.receive = Some(receive);
                self.update.installing = true;
                self.update.note = None;
                self.update.needs_save = false;
            }
            Err(error) => self.update.note = Some(error.to_string()),
        }
    }

    fn spawn_update_install(&mut self, ctx: &egui::Context, file: std::path::PathBuf) {
        let Some(result) = &self.update.result else {
            self.update.installing = false;
            return;
        };
        let (Some(manifest), Some(installation)) =
            (result.manifest.clone(), result.installation.clone())
        else {
            self.update.installing = false;
            self.update.note =
                Some(i18n::tr_ui("update.json lists no file for this installation").to_owned());
            self.update.open = true;
            return;
        };
        let updates = self.output.join(up::UPDATES_DIR);
        let (send, receive) = mpsc::channel();
        let repaint = ctx.clone();
        let spawned = std::thread::Builder::new()
            .name("update-install".into())
            .spawn(move || {
                let outcome = up::install(&installation, &manifest, &file, &updates, true);
                let _ = send.send(Message::Installed(outcome));
                repaint.request_repaint();
            });
        match spawned {
            Ok(_) => self.update.receive = Some(receive),
            Err(error) => {
                self.update.installing = false;
                self.update.note = Some(error.to_string());
                self.update.open = true;
            }
        }
    }

    fn update_window(&mut self, ctx: &egui::Context) {
        if !self.update.open {
            return;
        }
        let language = self.prefs.language;
        let t = |text| i18n::tr(language, text);
        let mut open = true;
        let mut action = None;
        let update = &self.update;
        egui::Window::new(t("FashionCraft update"))
            .id(egui::Id::new("update-window"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(360.)
            .anchor(egui::Align2::RIGHT_BOTTOM, [-16., -16.])
            .show(ctx, |ui| {
                if update.installing {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(t("Downloading and verifying the update…"));
                    });
                } else if update.checking {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(t("Checking for updates…"));
                    });
                } else if let Some(result) = &update.result {
                    let latest = result.latest_version.clone().unwrap_or_default();
                    if result.update_available {
                        ui.strong(i18n::trf!("FashionCraft {} is available", latest));
                        ui.label(i18n::trf!("You have version {}.", result.current_version));
                        ui.hyperlink_to(t("Release notes"), result.release_page());
                        if result.install_kind == up::InstallKind::ArtCraftLauncher {
                            ui.small(t(
                                "The ArtCraft launcher installs FashionCraft's updates: update it there.",
                            ));
                        } else if !result.can_install_in_place {
                            ui.small(t(
                                "This copy is not updated in place: download the new version from the release page.",
                            ));
                        }
                        ui.add_space(4.);
                        ui.horizontal_wrapped(|ui| {
                            if result.can_install_in_place {
                                if ui.button(t("Update and restart")).clicked() {
                                    action = Some(Action::Install);
                                }
                            } else if ui.button(t("Open download page")).clicked() {
                                action = Some(Action::OpenPage(result.release_page().to_owned()));
                            }
                            if ui.button(t("Skip this version")).clicked() {
                                action = Some(Action::Skip(latest.clone()));
                            }
                            if ui.button(t("Later")).clicked() {
                                action = Some(Action::Later);
                            }
                        });
                    } else if let (Some(error), true) = (&result.error, update.manual) {
                        ui.label(i18n::trf!("Could not check for updates: {}", error));
                        if ui.button(t("Try again")).clicked() {
                            action = Some(Action::Retry);
                        }
                    } else {
                        ui.label(i18n::trf!(
                            "FashionCraft is up to date ({}).",
                            result.current_version
                        ));
                    }
                }
                if let Some(note) = &update.note {
                    ui.add_space(4.);
                    ui.colored_label(ui.visuals().warn_fg_color, note);
                    if update.needs_save && ui.button(t("Save project")).clicked() {
                        action = Some(Action::Save);
                    }
                }
            });
        if !open {
            self.update.open = false;
        }
        match action {
            Some(Action::Install) => self.start_update_install(ctx),
            Some(Action::OpenPage(page)) => ctx.open_url(egui::OpenUrl::new_tab(page)),
            Some(Action::Skip(version)) => {
                self.prefs.updates.skipped_version = Some(version);
                self.update.open = false;
            }
            Some(Action::Later) => self.update.open = false,
            Some(Action::Save) => {
                self.invoke_command(commands::CommandId::SaveProject, ctx);
                if !self.document.dirty {
                    self.update.note = None;
                    self.update.needs_save = false;
                }
            }
            Some(Action::Retry) => self.check_for_updates_now(ctx),
            None => {}
        }
    }
}
