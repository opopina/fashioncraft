//! Help › Keyboard shortcuts: every command that has keys, under its menu and in menu order,
//! with the keys of the keyboard map chosen in Settings, and a search field.
use super::commands::CommandId;
use super::menus::{Item, MENUS};
use super::*;

const OPEN: &str = "shortcuts.open";
const QUERY: &str = "shortcuts.query";

/// Opens the shortcuts window.
pub(super) fn open(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(OPEN), true));
}

/// One row of the sheet: the menu, the command's name (after its submenu's, if any) and its
/// keys, in the interface language.
pub(super) struct Row {
    pub menu: &'static str,
    pub label: String,
    pub keys: String,
}

/// Every command of `items` with keys, depth first, once each; `path` holds the names of the
/// submenus it is in, so "Project…" reads "Save as › Project…".
fn walk(items: &[Item], menu: &'static str, path: &str, sheet: &mut Sheet) {
    for item in items {
        match *item {
            Item::Run(label, id) => {
                let k = (sheet.keys)(id);
                if !k.is_empty() && !sheet.seen.contains(&id) {
                    sheet.seen.push(id);
                    let name = i18n::tr(sheet.language, label);
                    sheet.rows.push(Row {
                        menu,
                        label: if path.is_empty() {
                            name.to_owned()
                        } else {
                            format!("{path} › {name}")
                        },
                        keys: k,
                    });
                }
            }
            Item::Sub(sub, inner) => {
                let name = i18n::tr(sheet.language, sub);
                let inner_path = if path.is_empty() {
                    name.to_owned()
                } else {
                    format!("{path} › {name}")
                };
                walk(inner, menu, &inner_path, sheet);
            }
            Item::Custom(_) | Item::Separator => {}
        }
    }
}

/// The rows being gathered and how to read a command's keys.
struct Sheet<'a> {
    keys: &'a dyn Fn(CommandId) -> String,
    language: i18n::Language,
    seen: Vec<CommandId>,
    rows: Vec<Row>,
}

/// All rows shown in the shortcuts sheet for `language` and `keymap`: every menu command
/// with keys (in menu order), any remaining registry commands with keys under "Tools", and
/// wired tool/viewport shortcuts from `keymap::EXTRA_SHORTCUTS`.
pub(super) fn rows(language: i18n::Language, keymap: super::keymap::KeymapName) -> Vec<Row> {
    let keys = |id: CommandId| {
        super::keymap::effective_label(keymap, id)
            .map(|k| super::keymap::shown(&k))
            .unwrap_or_default()
    };
    let mut sheet = Sheet {
        keys: &keys,
        language,
        seen: vec![],
        rows: vec![],
    };
    for (menu, items) in MENUS {
        walk(items, menu, "", &mut sheet);
    }
    for d in commands::REGISTRY {
        let k = keys(d.id);
        if !k.is_empty() && !sheet.seen.contains(&d.id) {
            sheet.seen.push(d.id);
            sheet.rows.push(Row {
                menu: "Tools",
                label: i18n::tr(language, d.label).to_owned(),
                keys: k,
            });
        }
    }
    for extra in super::keymap::EXTRA_SHORTCUTS {
        sheet.rows.push(Row {
            menu: extra.menu,
            label: i18n::tr(language, extra.label).to_owned(),
            keys: super::keymap::shown(extra.keys),
        });
    }
    sheet.rows
}

impl Atelier {
    /// The sheet's rows: the menus' commands with keys, in menu order, then the commands with
    /// keys that no menu lists (the tools of the tool rows), under "Tools", plus canvas/tool shortcuts.
    pub(super) fn shortcut_rows(&self) -> Vec<Row> {
        rows(self.prefs.language, self.prefs.keymap)
    }

    pub(super) fn shortcuts_window(&mut self, ctx: &egui::Context) {
        let id = egui::Id::new(OPEN);
        let mut open = ctx.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
        if !open {
            return;
        }
        let language = self.prefs.language;
        let query_id = egui::Id::new(QUERY);
        let mut query: String = ctx.data(|d| d.get_temp(query_id)).unwrap_or_default();
        let rows = self.shortcut_rows();
        egui::Window::new(i18n::tr(language, "Keyboard shortcuts"))
            .open(&mut open)
            .default_size([420., 520.])
            .show(ctx, |ui| {
                ui.small(i18n::tr(
                    language,
                    "The keys of the keyboard map chosen in Settings › Keyboard map. A tool shows \
                     its keys when you hover it, too.",
                ));
                ui.add(
                    egui::TextEdit::singleline(&mut query)
                        .hint_text(i18n::tr(language, "Search…"))
                        .desired_width(f32::INFINITY),
                );
                ui.separator();
                let q = query.to_lowercase();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let mut current = "";
                    let mut shown = 0;
                    for row in &rows {
                        let menu = i18n::tr(language, row.menu);
                        let label = row.label.as_str();
                        if !q.is_empty()
                            && ![menu, label, row.keys.as_str()]
                                .iter()
                                .any(|s| s.to_lowercase().contains(&q))
                        {
                            continue;
                        }
                        shown += 1;
                        if row.menu != current {
                            ui.add_space(6.);
                            ui.strong(menu);
                            current = row.menu;
                        }
                        ui.horizontal(|ui| {
                            ui.label(label);
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.monospace(&row.keys);
                                },
                            );
                        });
                    }
                    if shown == 0 {
                        ui.weak(i18n::tr(language, "No command has those keys or that name"));
                    }
                });
            });
        ctx.data_mut(|d| {
            d.insert_temp(id, open);
            d.insert_temp(query_id, query);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn menu_commands() -> Vec<(CommandId, &'static str)> {
        fn walk_ids(items: &[Item], out: &mut Vec<(CommandId, &'static str)>) {
            for item in items {
                match *item {
                    Item::Run(label, id) => {
                        if !out.iter().any(|(existing, _)| *existing == id) {
                            out.push((id, label));
                        }
                    }
                    Item::Sub(_, inner) => walk_ids(inner, out),
                    Item::Custom(_) | Item::Separator => {}
                }
            }
        }
        let mut out = Vec::new();
        for (_, items) in MENUS {
            walk_ids(items, &mut out);
        }
        out
    }

    #[test]
    fn help_sheet_tracks_every_wired_and_keymap_shortcut() {
        let menus = menu_commands();
        for map in super::super::keymap::KeymapName::ALL {
            for language in i18n::Language::ALL {
                let sheet = rows(language, map);
                // Every unique REGISTRY command that has an active key in `map` must appear once.
                let mut active_commands = Vec::new();
                for d in commands::REGISTRY {
                    if let Some(raw) = super::super::keymap::effective_label(map, d.id) {
                        active_commands.push((d.id, super::super::keymap::shown(&raw)));
                    }
                }
                let expected_extra: Vec<_> = super::super::keymap::EXTRA_SHORTCUTS
                    .iter()
                    .map(|e| {
                        (
                            e.menu,
                            i18n::tr(language, e.label).to_owned(),
                            super::super::keymap::shown(e.keys),
                        )
                    })
                    .collect();
                assert_eq!(
                    sheet.len(),
                    active_commands.len() + expected_extra.len(),
                    "row count mismatch in {map:?} / {language:?}"
                );

                // Every binding of `map` appears in the sheet with its shown key string.
                for b in super::super::keymap::bindings(map) {
                    let expected_key = super::super::keymap::shown(
                        &super::super::keymap::effective_label(map, b.command).unwrap(),
                    );
                    let expected_label = menus
                        .iter()
                        .find_map(|(id, label)| (*id == b.command).then_some(*label))
                        .unwrap_or(b.command.descriptor().label);
                    let translated = i18n::tr(language, expected_label);
                    assert!(
                        sheet.iter().any(|r| {
                            r.keys == expected_key
                                && (r.label == translated
                                    || r.label.ends_with(&format!("› {translated}")))
                        }),
                        "missing keymap command {:?} ({expected_key}) in {map:?}/{language:?}",
                        b.command
                    );
                }

                // Every EXTRA_SHORTCUTS entry is present and its menu/label has Spanish translation.
                for (menu, label, keys) in &expected_extra {
                    assert!(
                        sheet
                            .iter()
                            .any(|r| r.menu == *menu && r.label == *label && r.keys == *keys),
                        "missing extra shortcut {menu} / {label} ({keys})"
                    );
                }

                // Zero exact duplicate rows within any sheet section.
                let unique: BTreeSet<_> = sheet
                    .iter()
                    .map(|r| (r.menu, r.label.as_str(), r.keys.as_str()))
                    .collect();
                assert_eq!(unique.len(), sheet.len(), "duplicate shortcut row");
            }
        }
    }

    #[test]
    fn every_shortcuts_sheet_extra_entry_translates_into_spanish() {
        for extra in super::super::keymap::EXTRA_SHORTCUTS {
            if extra.menu != "Global" {
                assert_ne!(
                    i18n::tr(i18n::Language::Spanish, extra.menu),
                    extra.menu,
                    "missing Spanish menu header for {}",
                    extra.menu
                );
            }
            assert_ne!(
                i18n::tr(i18n::Language::Spanish, extra.label),
                extra.label,
                "missing Spanish translation for {}",
                extra.label
            );
        }
    }
}
