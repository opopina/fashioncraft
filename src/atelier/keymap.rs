//! Keyboard maps for tools and piece actions. "Compatible" (the default) puts each command
//! on the key garment designers already use in desktop cloth tools; "ClothCraft classic"
//! keeps this editor's earlier single keys. Keys shared by both (views, Space, Cmd+Z,
//! Shift+A…) are handled where they always were. Every binding runs a registry command.
use super::commands::CommandId;
use eframe::egui;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum KeymapName {
    #[default]
    Compatible,
    Classic,
}

impl KeymapName {
    pub(super) const ALL: [Self; 2] = [Self::Compatible, Self::Classic];
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Compatible => "Compatible",
            Self::Classic => "FashionCraft classic",
        }
    }
}

/// Modifier combinations a binding may use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mods {
    None,
    Shift,
    Alt,
    Cmd,
    ShiftCmd,
}

impl Mods {
    fn of(m: egui::Modifiers) -> Option<Self> {
        Some(match (m.shift, m.alt, m.command) {
            (false, false, false) => Self::None,
            (true, false, false) => Self::Shift,
            (false, true, false) => Self::Alt,
            (false, false, true) => Self::Cmd,
            (true, false, true) => Self::ShiftCmd,
            _ => return None,
        })
    }
    fn prefix(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Shift => "Shift+",
            Self::Alt => "Alt+",
            Self::Cmd => "Cmd+",
            Self::ShiftCmd => "Shift+Cmd+",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Binding {
    pub key: egui::Key,
    pub mods: Mods,
    pub command: CommandId,
}

const fn bind(key: egui::Key, mods: Mods, command: CommandId) -> Binding {
    Binding { key, mods, command }
}

use CommandId as C;
use egui::Key as K;

const COMPATIBLE: &[Binding] = &[
    bind(K::A, Mods::None, C::ToolEdit),
    bind(K::Z, Mods::None, C::ToolEdit),
    bind(K::H, Mods::None, C::ToolDraw),
    bind(K::S, Mods::None, C::ToolRectangle),
    bind(K::E, Mods::None, C::ToolEllipse),
    bind(K::G, Mods::None, C::ToolInternalLine),
    bind(K::B, Mods::None, C::ToolSew),
    bind(K::N, Mods::None, C::ToolSew),
    bind(K::T, Mods::None, C::ToolGraphic),
    bind(K::Y, Mods::None, C::ToggleLibrary),
    bind(K::D, Mods::None, C::ToolInspect),
    bind(K::W, Mods::Shift, C::ToggleGarment),
    bind(K::F, Mods::Shift, C::ToggleArrangementPoints),
    bind(K::Num6, Mods::Alt, C::StrainMap),
    bind(K::K, Mods::Cmd, C::FreezePieces),
    bind(K::J, Mods::Cmd, C::DeactivatePieces),
    bind(K::L, Mods::Cmd, C::StrengthenPieces),
    bind(K::E, Mods::Cmd, C::SolidifyPieces),
    bind(K::F, Mods::Cmd, C::ResetSelectedPieces3d),
    bind(K::Y, Mods::Cmd, C::Redo),
    bind(K::N, Mods::Cmd, C::NewProject),
    bind(K::A, Mods::ShiftCmd, C::ImportAvatar),
];

const CLASSIC: &[Binding] = &[
    bind(K::D, Mods::None, C::ToolInspect),
    bind(K::M, Mods::None, C::ToolMeasure),
    bind(K::R, Mods::None, C::ToolRotate),
    bind(K::G, Mods::None, C::ToolMove),
    bind(K::K, Mods::None, C::ToolGraphic),
];

pub(super) fn bindings(map: KeymapName) -> &'static [Binding] {
    match map {
        KeymapName::Compatible => COMPATIBLE,
        KeymapName::Classic => CLASSIC,
    }
}

/// The key a command has in `map`, written like "Cmd+K" or "H".
pub(super) fn label(map: KeymapName, command: CommandId) -> Option<String> {
    bindings(map)
        .iter()
        .find(|b| b.command == command)
        .map(|b| format!("{}{}", b.mods.prefix(), b.key.name()))
        .or_else(|| match command {
            C::ToolMove => Some("G".into()),
            C::ToolRotate => Some("R".into()),
            _ => None,
        })
}

/// The active key string for `command` in `map`, falling back to its shared descriptor shortcut.
pub(super) fn effective_label(map: KeymapName, command: CommandId) -> Option<String> {
    label(map, command).or_else(|| command.descriptor().shortcut.map(String::from))
}

/// Context within which a keyboard shortcut fires without conflicting with peers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) enum ShortcutContext {
    Global,
    Board2d,
    Viewport3dSew,
    Viewport3dPlace,
    Viewport3dBrush,
}

/// Non-registry wired shortcuts audited alongside `commands::REGISTRY` and `keymap::bindings`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ExtraShortcut {
    pub context: ShortcutContext,
    pub menu: &'static str,
    pub label: &'static str,
    pub keys: &'static str,
}

pub(super) const EXTRA_SHORTCUTS: &[ExtraShortcut] = &[
    ExtraShortcut {
        context: ShortcutContext::Global,
        menu: "Global",
        label: "Command palette",
        keys: "Shift+Cmd+P",
    },
    ExtraShortcut {
        context: ShortcutContext::Global,
        menu: "Global",
        label: "Quick actions",
        keys: "Q",
    },
    ExtraShortcut {
        context: ShortcutContext::Board2d,
        menu: "2D board",
        label: "Rotate 2D view -15°",
        keys: "[",
    },
    ExtraShortcut {
        context: ShortcutContext::Board2d,
        menu: "2D board",
        label: "Rotate 2D view +15°",
        keys: "]",
    },
    ExtraShortcut {
        context: ShortcutContext::Board2d,
        menu: "2D board",
        label: "Reset 2D view",
        keys: "Home",
    },
    ExtraShortcut {
        context: ShortcutContext::Board2d,
        menu: "2D board",
        label: "Nudge selected points 1 mm",
        keys: "Arrows",
    },
    ExtraShortcut {
        context: ShortcutContext::Board2d,
        menu: "2D board",
        label: "Nudge selected points 10 mm",
        keys: "Shift+Arrows",
    },
    ExtraShortcut {
        context: ShortcutContext::Board2d,
        menu: "2D board",
        label: "Undo last polygon point",
        keys: "Backspace",
    },
    ExtraShortcut {
        context: ShortcutContext::Board2d,
        menu: "2D board",
        label: "Close polygon or finish internal line",
        keys: "Enter",
    },
    ExtraShortcut {
        context: ShortcutContext::Viewport3dSew,
        menu: "3D view",
        label: "Flip sewing direction",
        keys: "F",
    },
    ExtraShortcut {
        context: ShortcutContext::Viewport3dSew,
        menu: "3D view",
        label: "Toggle seam easing",
        keys: "E",
    },
    ExtraShortcut {
        context: ShortcutContext::Viewport3dSew,
        menu: "3D view",
        label: "Create seam",
        keys: "Enter",
    },
    ExtraShortcut {
        context: ShortcutContext::Viewport3dSew,
        menu: "3D view",
        label: "Apply chained seam",
        keys: "Cmd+Enter",
    },
    ExtraShortcut {
        context: ShortcutContext::Viewport3dPlace,
        menu: "3D view",
        label: "Switch to Move 3D",
        keys: "G",
    },
    ExtraShortcut {
        context: ShortcutContext::Viewport3dPlace,
        menu: "3D view",
        label: "Switch to Rotate 3D",
        keys: "R",
    },
    ExtraShortcut {
        context: ShortcutContext::Viewport3dBrush,
        menu: "3D view",
        label: "Smaller 3D selection brush",
        keys: "[",
    },
    ExtraShortcut {
        context: ShortcutContext::Viewport3dBrush,
        menu: "3D view",
        label: "Larger 3D selection brush",
        keys: "]",
    },
];

/// `keys` ("Cmd+K") as this platform writes it: with the Mac's symbols on macOS (⌘K), and with
/// Ctrl outside it, as `egui::Modifiers::command` already presses it there.
pub(super) fn shown(keys: &str) -> String {
    if cfg!(target_os = "macos") {
        // As Mac menus write them: ⇧⌘Z, ⌥7.
        keys.replace("Shift+", "⇧")
            .replace("Alt+", "⌥")
            .replace("Cmd+", "⌘")
    } else {
        keys.replace("Cmd+", "Ctrl+")
    }
}

/// The commands whose keys were pressed this frame, consuming those key presses.
pub(super) fn pressed(map: KeymapName, ctx: &egui::Context) -> Vec<CommandId> {
    ctx.input_mut(|i| {
        let mut hits = vec![];
        for b in bindings(map) {
            let Some(mods) = Mods::of(i.modifiers) else {
                continue;
            };
            if mods == b.mods {
                let wanted = match mods {
                    Mods::None => egui::Modifiers::NONE,
                    Mods::Shift => egui::Modifiers::SHIFT,
                    Mods::Alt => egui::Modifiers::ALT,
                    Mods::Cmd => egui::Modifiers::COMMAND,
                    Mods::ShiftCmd => egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
                };
                if i.consume_key(wanted, b.key) {
                    hits.push(b.command);
                }
            }
        }
        hits
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_key_is_bound_twice_in_a_map() {
        for map in KeymapName::ALL {
            let list = bindings(map);
            for (i, a) in list.iter().enumerate() {
                for b in &list[i + 1..] {
                    assert!(
                        !(a.key == b.key && a.mods == b.mods),
                        "{map:?}: {:?} {:?} twice",
                        a.mods,
                        a.key
                    );
                }
            }
        }
    }

    #[test]
    fn labels_read_like_menu_shortcuts() {
        assert_eq!(
            label(KeymapName::Compatible, C::FreezePieces).as_deref(),
            Some("Cmd+K")
        );
        assert_eq!(
            label(KeymapName::Compatible, C::ToolRectangle).as_deref(),
            Some("S")
        );
        assert_eq!(
            label(KeymapName::Classic, C::ToolGraphic).as_deref(),
            Some("K")
        );
        assert_eq!(label(KeymapName::Classic, C::FreezePieces), None);
        assert_eq!(
            label(KeymapName::Compatible, C::ToolMove).as_deref(),
            Some("G")
        );
        assert_eq!(
            label(KeymapName::Compatible, C::ToolRotate).as_deref(),
            Some("R")
        );
        // The compatible map is the default for new preferences.
        assert_eq!(KeymapName::default(), KeymapName::Compatible);
    }

    #[test]
    fn the_command_key_reads_ctrl_outside_macos() {
        let undo = super::shown("Shift+Cmd+Z");
        if cfg!(target_os = "macos") {
            assert_eq!(undo, "⇧⌘Z");
            assert_eq!(super::shown("Alt+7"), "⌥7");
        } else {
            assert_eq!(undo, "Shift+Ctrl+Z");
        }
        assert_eq!(super::shown("H"), "H");
    }

    #[test]
    fn keys_shared_by_both_maps_are_not_rebound_here() {
        // Views, Space, F, Shift+A/C/I, Alt+0/7/8 and the file and edit keys keep their own
        // handlers; a map binding them again would run the command twice.
        let shared = [
            (K::F, Mods::None),
            (K::A, Mods::Shift),
            (K::C, Mods::Shift),
            (K::I, Mods::Shift),
            (K::Num7, Mods::Alt),
            (K::Num0, Mods::Alt),
            (K::Num8, Mods::Alt),
            (K::Z, Mods::Cmd),
            (K::S, Mods::Cmd),
            (K::O, Mods::Cmd),
            (K::A, Mods::Cmd),
            (K::C, Mods::Cmd),
            (K::V, Mods::Cmd),
            (K::Q, Mods::None),
            (K::Num2, Mods::None),
        ];
        for map in KeymapName::ALL {
            for b in bindings(map) {
                assert!(
                    !shared.contains(&(b.key, b.mods)),
                    "{map:?} rebinds {:?} {:?}",
                    b.mods,
                    b.key
                );
            }
        }
    }

    #[test]
    fn zero_shortcut_collisions_within_any_context_and_registry_stays_wired() {
        use super::super::commands::{CommandId, REGISTRY};
        use std::collections::BTreeMap;

        #[derive(Clone, Debug, PartialEq, Eq)]
        enum Owner {
            Cmd(CommandId),
            Extra(&'static str),
        }

        // Every REGISTRY descriptor that declares a shortcut must have an active handler in code.
        const WIRED_REGISTRY_SHORTCUTS: &[CommandId] = &[
            CommandId::ToggleSimulation,
            CommandId::InvertSelection,
            CommandId::OpenProject,
            CommandId::SaveProject,
            CommandId::SaveProjectAs,
            CommandId::Undo,
            CommandId::Redo,
            CommandId::ViewFront,
            CommandId::ViewBack,
            CommandId::ViewAvatarRight,
            CommandId::ViewAvatarLeft,
            CommandId::ViewTop,
            CommandId::ViewBottom,
            CommandId::ViewThreeQuarterRight,
            CommandId::ViewThreeQuarterLeft,
            CommandId::FrameView,
            CommandId::ToggleAvatar,
            CommandId::ToggleGarment,
            CommandId::IsolateSelection,
            CommandId::StrainMap,
            CommandId::TechnicalView,
            CommandId::BodyComfortMap,
            CommandId::SelectAllPieces,
            CommandId::CopyPieces,
            CommandId::PastePieces,
            CommandId::DeletePieces,
        ];
        for desc in REGISTRY {
            if desc.shortcut.is_some() {
                assert!(
                    WIRED_REGISTRY_SHORTCUTS.contains(&desc.id),
                    "REGISTRY command {:?} advertises shortcut {:?} but is missing from WIRED_REGISTRY_SHORTCUTS",
                    desc.id,
                    desc.shortcut
                );
            }
        }
        for &id in WIRED_REGISTRY_SHORTCUTS {
            assert!(
                id.descriptor().shortcut.is_some(),
                "{id:?} in WIRED_REGISTRY_SHORTCUTS has no shortcut on REGISTRY"
            );
        }

        for map in KeymapName::ALL {
            let mut seen: BTreeMap<(ShortcutContext, String), Owner> = BTreeMap::new();
            let mut register = |ctx: ShortcutContext, raw_key: &str, owner: Owner| {
                let norm = raw_key.trim().to_ascii_lowercase();
                if let Some(prev) = seen.get(&(ctx, norm.clone())) {
                    assert_eq!(
                        prev, &owner,
                        "Shortcut collision in {map:?} [{ctx:?}] for '{raw_key}': {prev:?} vs {owner:?}"
                    );
                } else {
                    seen.insert((ctx, norm), owner);
                }
            };

            for desc in REGISTRY {
                if let Some(s) = desc.shortcut {
                    register(ShortcutContext::Global, s, Owner::Cmd(desc.id));
                }
            }
            for b in bindings(map) {
                let key_str = format!("{}{}", b.mods.prefix(), b.key.name());
                register(ShortcutContext::Global, &key_str, Owner::Cmd(b.command));
            }
            for extra in EXTRA_SHORTCUTS {
                register(extra.context, extra.keys, Owner::Extra(extra.label));
            }
        }
    }
}
