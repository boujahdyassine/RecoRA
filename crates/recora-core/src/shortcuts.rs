//! Customizable keyboard shortcuts matching Recordly's editor workflow.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ShortcutAction {
    AddZoom,
    SplitClip,
    TrimStart,
    TrimEnd,
    AddAnnotation,
    AddKeyframe,
    DeleteSelected,
    DuplicateSelected,
    PlayPause,
    Undo,
    Redo,
    SaveProject,
    OpenExport,
    ToggleRecording,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShortcutBinding {
    pub key: String,
    #[serde(default)]
    pub ctrl: bool,
    #[serde(default)]
    pub shift: bool,
    #[serde(default)]
    pub alt: bool,
}

impl ShortcutBinding {
    pub fn simple(key: &str) -> Self {
        Self {
            key: key.to_string(),
            ctrl: false,
            shift: false,
            alt: false,
        }
    }

    pub fn ctrl(key: &str) -> Self {
        Self {
            key: key.to_string(),
            ctrl: true,
            shift: false,
            alt: false,
        }
    }

    pub fn ctrl_shift(key: &str) -> Self {
        Self {
            key: key.to_string(),
            ctrl: true,
            shift: true,
            alt: false,
        }
    }

    pub fn format_label(&self) -> String {
        let mut parts = Vec::new();
        if self.ctrl {
            parts.push("Ctrl");
        }
        if self.shift {
            parts.push("Shift");
        }
        if self.alt {
            parts.push("Alt");
        }
        let key_upper = self.key.to_uppercase();
        parts.push(&key_upper);
        parts.join("+")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShortcutsConfig {
    pub version: u32,
    pub bindings: HashMap<ShortcutAction, ShortcutBinding>,
}

impl Default for ShortcutsConfig {
    fn default() -> Self {
        let mut bindings = HashMap::new();
        bindings.insert(ShortcutAction::AddZoom, ShortcutBinding::simple("Z"));
        bindings.insert(ShortcutAction::SplitClip, ShortcutBinding::simple("S"));
        bindings.insert(ShortcutAction::TrimStart, ShortcutBinding::simple("["));
        bindings.insert(ShortcutAction::TrimEnd, ShortcutBinding::simple("]"));
        bindings.insert(ShortcutAction::AddAnnotation, ShortcutBinding::simple("A"));
        bindings.insert(ShortcutAction::AddKeyframe, ShortcutBinding::simple("K"));
        bindings.insert(ShortcutAction::DeleteSelected, ShortcutBinding::simple("Delete"));
        bindings.insert(ShortcutAction::DuplicateSelected, ShortcutBinding::ctrl("D"));
        bindings.insert(ShortcutAction::PlayPause, ShortcutBinding::simple("Space"));
        bindings.insert(ShortcutAction::Undo, ShortcutBinding::ctrl("Z"));
        bindings.insert(ShortcutAction::Redo, ShortcutBinding::ctrl_shift("Z"));
        bindings.insert(ShortcutAction::SaveProject, ShortcutBinding::ctrl("S"));
        bindings.insert(ShortcutAction::OpenExport, ShortcutBinding::ctrl("E"));
        bindings.insert(
            ShortcutAction::ToggleRecording,
            ShortcutBinding::ctrl_shift("R"),
        );
        Self {
            version: 1,
            bindings,
        }
    }
}
