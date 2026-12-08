//! Garments and poses as files of their own: File › Save as › Garment / Pose, File › Add ›
//! Garment and File › Open › Pose. A garment file is the pattern template the template browser
//! opens; a pose file holds the joint rotations only, so it fits any avatar with those bones.
use super::*;
use fashioncraft::{
    authoring::{
        Command,
        clipboard::{self, PatternClipboard},
    },
    avatar_rig::Pose,
    garment::GarmentTemplate,
};
use glam::DVec2;
use rfd::AsyncFileDialog;
use std::{io::Read, path::Path};

/// Largest garment or project file read, as in the template browser.
const MAX_BYTES: u64 = 8 * 1024 * 1024;

/// The garment in a saved garment, a saved project, or a parametric pattern
/// specification (`*_specification.json`).
fn read_garment(path: &Path) -> Result<GarmentTemplate, String> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(format!("{} is larger than 8 MiB", path.display()));
    }
    if let Ok(template) = serde_json::from_slice::<GarmentTemplate>(&bytes) {
        return Ok(template);
    }
    if let Ok(project) = serde_json::from_slice::<FittingProject>(&bytes) {
        return Ok(project.template);
    }
    fashioncraft::garment::spec_json_import::from_slice(&bytes)
        .map(|mut template| {
            if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                let name = stem.strip_suffix("_specification").unwrap_or(stem).trim();
                if !name.is_empty() {
                    template.name = name.into();
                }
            }
            template
        })
        .map_err(|spec_err| {
            format!(
                "{} is not a FashionCraft garment, project, or parametric pattern specification ({spec_err})",
                path.display()
            )
        })
}

impl Atelier {
    pub(super) fn save_garment(&mut self) -> Result<(), String> {
        let dialog = AsyncFileDialog::new()
            .set_title(i18n::tr_ui("Save the garment"))
            .add_filter("FashionCraft template JSON", &["json"])
            .set_file_name("garment.json");
        self.spawn_save_file(dialog, |atelier, _ctx, path| {
            let Some(path) = path else {
                return;
            };
            let result = serde_json::to_string_pretty(&atelier.project.template)
                .map_err(|e| e.to_string())
                .and_then(|text| fashioncraft::document::atomic_write(&path, text.as_bytes()));
            atelier.status = match result {
                Ok(()) => format!(
                    "Garment saved: {} in {} · open it from the garment templates or add it to another project",
                    super::garment_display::pieces(atelier.project.template.panels.len()),
                    path.display()
                ),
                Err(e) => e,
            };
        });
        Ok(())
    }

    pub(super) fn add_garment(&mut self) -> Result<(), String> {
        let dialog = AsyncFileDialog::new()
            .set_title(i18n::tr_ui("Add a garment"))
            .add_filter("FashionCraft garment, project, or pattern spec", &["json"]);
        self.spawn_pick_file(dialog, |atelier, _ctx, path| {
            let Some(path) = path else {
                return;
            };
            if let Err(e) =
                read_garment(&path).and_then(|template| atelier.add_garment_template(template))
            {
                atelier.status = e;
            }
        });
        Ok(())
    }

    /// The pieces, seams, trims and graphics of `incoming`, added to the right of the pieces
    /// already on the board. Pins and frozen holds stay behind: they belong to its own drape.
    pub(super) fn add_garment_template(
        &mut self,
        mut incoming: GarmentTemplate,
    ) -> Result<(), String> {
        let held = !incoming.pin_targets.is_empty() || !incoming.frozen_panels.is_empty();
        incoming.pin_targets.clear();
        incoming.frozen_panels.clear();
        let ids: Vec<String> = incoming.panels.iter().map(|p| p.id.clone()).collect();
        let (lo, hi) =
            clipboard::layout_bounds(&incoming, &ids).ok_or("That garment has no pieces")?;
        let clip = PatternClipboard::capture(&incoming, &ids)?;
        let current = &self.project.template;
        let here: Vec<String> = current.panels.iter().map(|p| p.id.clone()).collect();
        let corner = clipboard::layout_bounds(current, &here)
            .map_or(DVec2::ZERO, |(l, h)| DVec2::new(h.x + 0.1, l.y));
        let before = current.panels.len();
        self.playing = false;
        if !self.edit(Command::Paste {
            clipboard: clip,
            center: corner + (hi - lo) * 0.5,
        }) {
            return Err(self.status.clone());
        }
        self.authoring.selected = None;
        self.authoring.selection.panels.clear();
        self.authoring.edge = None;
        self.status = format!(
            "Garment added: {} with their seams, to the right on the board{} · arrange them in 3D before simulating",
            super::garment_display::pieces(self.project.template.panels.len() - before),
            if held { " (its pins stay behind)" } else { "" }
        );
        Ok(())
    }

    /// A drafted garment worn over the one on the avatar, which keeps its pieces and drape
    /// (see [`fashioncraft::agent_build::wear_over`]): each try is checked as the edit would
    /// start, the drape kept ([`fashioncraft::agent_build::starts_clear`]). One undo step.
    pub(super) fn wear_over(
        &mut self,
        incoming: GarmentTemplate,
        garment: &str,
    ) -> Result<String, String> {
        let body = std::sync::Arc::clone(&self.scene.collider.surface);
        let axis = if body.vertices.is_empty() {
            glam::DVec3::ZERO
        } else {
            body.vertices.iter().copied().sum::<glam::DVec3>() / body.vertices.len() as f64
        };
        let (draped, state) = (self.scene.garment.clone(), self.scene.state.clone());
        let contact = self.settings.contact.clone();
        let laid = &self.scene.garment.initial_state.x;
        let draped_now = state.x.len() == laid.len()
            && state
                .x
                .iter()
                .zip(laid)
                .any(|(a, b)| a.distance(*b) > 0.002);
        let (build, _) = fashioncraft::agent_build::wear_over(
            &self.project.template,
            &incoming,
            garment,
            axis,
            draped_now,
            &mut |edit, added| {
                fashioncraft::agent_build::starts_clear(
                    edit, added, &draped, &state, &body, &contact,
                )
            },
        )?;
        self.playing = false;
        if !self.edit_sequence(build.commands, &build.names, build.history_name) {
            return Err(self.status.clone());
        }
        self.authoring.selected = None;
        self.authoring.selection.panels.clear();
        Ok(build.done)
    }

    /// The pose on show: the one being edited in the pose window, or the avatar's own.
    fn pose_on_show(&self) -> Pose {
        self.authoring
            .pose
            .draft
            .as_ref()
            .or(self.project.avatar_pose.as_ref())
            .map(|p| p.pose.clone())
            .unwrap_or_default()
    }

    /// File › Save as › Avatar: the avatar as it stands now (shaped and posed), as an OBJ mesh
    /// the avatar importer reads back.
    pub(super) fn save_avatar(&mut self) -> Result<(), String> {
        let body = std::sync::Arc::clone(&self.scene.collider.surface);
        if body.triangles.is_empty() {
            return Err("There is no avatar to save".into());
        }
        let dialog = AsyncFileDialog::new()
            .set_title(i18n::tr_ui("Save the avatar"))
            .add_filter("OBJ mesh", &["obj"])
            .set_file_name("avatar.obj");
        self.spawn_save_file(dialog, move |atelier, _ctx, path| {
            let Some(path) = path else {
                return;
            };
            let text = body.to_obj("FashionCraft avatar, posed, metres, y up");
            atelier.status = match fashioncraft::document::atomic_write(&path, text.as_bytes()) {
                Ok(()) => format!(
                    "Avatar saved: {} vertices, {} triangles in {}",
                    body.vertices.len(),
                    body.triangles.len(),
                    path.display()
                ),
                Err(e) => e,
            };
        });
        Ok(())
    }

    pub(super) fn save_pose_file(&mut self) -> Result<(), String> {
        let pose = self.pose_on_show();
        let dialog = AsyncFileDialog::new()
            .set_title(i18n::tr_ui("Save the pose"))
            .add_filter("FashionCraft pose", &["json"])
            .set_file_name("pose.json");
        self.spawn_save_file(dialog, move |atelier, _ctx, path| {
            let Some(path) = path else {
                return;
            };
            let result = pose
                .to_file()
                .and_then(|text| fashioncraft::document::atomic_write(&path, text.as_bytes()));
            atelier.status = match result {
                Ok(()) => format!(
                    "Pose saved: {} rotated bones in {}",
                    pose.0.len(),
                    path.display()
                ),
                Err(e) => e,
            };
        });
        Ok(())
    }

    pub(super) fn load_pose_file(&mut self) -> Result<(), String> {
        let dialog = AsyncFileDialog::new()
            .set_title(i18n::tr_ui("Open a pose"))
            .add_filter("FashionCraft pose", &["json"]);
        self.spawn_pick_file(dialog, |atelier, _ctx, path| {
            let Some(path) = path else {
                return;
            };
            let result = std::fs::read_to_string(&path)
                .map_err(|e| format!("{}: {e}", path.display()))
                .and_then(|text| Pose::from_file(&text))
                .and_then(|pose| atelier.put_on_pose(pose));
            if let Err(e) = result {
                atelier.status = e;
            }
        });
        Ok(())
    }

    /// Put the avatar in `pose`, keeping its own joints, added bones and painted weights.
    pub(super) fn put_on_pose(&mut self, pose: Pose) -> Result<(), String> {
        let mut avatar = self.current_pose()?;
        avatar.pose = pose;
        if !self.apply_pose(avatar) {
            return Err(self.status.clone());
        }
        self.authoring.pose.draft = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::read_garment;
    use fashioncraft::garment::presets::{self, GarmentKind};
    use std::path::PathBuf;

    fn temp_json_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "fashioncraft_garment_files_{}_{name}.json",
            std::process::id()
        ))
    }

    #[test]
    fn read_garment_loads_parametric_pattern_specification() {
        let spec = r#"{
            "pattern": {
                "panels": {
                    "front": {
                        "translation": [0.0, 100.0, 12.0],
                        "rotation": [0.0, 0.0, 0.0],
                        "vertices": [[-15.0, 0.0], [15.0, 0.0], [15.0, 40.0], [-15.0, 40.0]],
                        "edges": [
                            {"endpoints": [0, 1]},
                            {"endpoints": [1, 2]},
                            {"endpoints": [2, 3]},
                            {"endpoints": [3, 0]}
                        ]
                    },
                    "back": {
                        "translation": [0.0, 100.0, -12.0],
                        "rotation": [0.0, 0.0, 0.0],
                        "vertices": [[-15.0, 0.0], [-15.0, 40.0], [15.0, 40.0], [15.0, 0.0]],
                        "edges": [
                            {"endpoints": [0, 1]},
                            {"endpoints": [1, 2]},
                            {"endpoints": [2, 3]},
                            {"endpoints": [3, 0]}
                        ]
                    }
                },
                "stitches": [
                    [{"panel": "front", "edge": 1}, {"panel": "back", "edge": 2}],
                    [{"panel": "front", "edge": 3}, {"panel": "back", "edge": 0}]
                ]
            },
            "properties": {"units_in_meter": 100, "curvature_coords": "relative"}
        }"#;
        let path = temp_json_path("sample_skirt_specification");
        std::fs::write(&path, spec).unwrap();
        let loaded = read_garment(&path);
        let _ = std::fs::remove_file(&path);
        let template = loaded.expect("parametric spec should load via read_garment");
        assert_eq!(template.version, 2);
        assert_eq!(
            template.name,
            "fashioncraft_garment_files_".to_string()
                + &format!("{}_sample_skirt", std::process::id())
        );
        assert_eq!(template.panels.len(), 2);
        assert_eq!(template.seams.len(), 2);
        assert!(template.compile().is_ok());
    }

    #[test]
    fn read_garment_keeps_native_template_and_reports_invalid_json() {
        let native = presets::basic(GarmentKind::Tshirt, 0);
        let native_path = temp_json_path("native_tshirt");
        std::fs::write(&native_path, serde_json::to_vec(&native).unwrap()).unwrap();
        let loaded = read_garment(&native_path);
        let _ = std::fs::remove_file(&native_path);
        assert_eq!(loaded.unwrap().panels.len(), native.panels.len());

        let bad_path = temp_json_path("invalid");
        std::fs::write(&bad_path, r#"{"unrelated": true}"#).unwrap();
        let err = read_garment(&bad_path).unwrap_err();
        let _ = std::fs::remove_file(&bad_path);
        assert!(
            err.contains("parametric pattern specification"),
            "unexpected error: {err}"
        );
    }
}
