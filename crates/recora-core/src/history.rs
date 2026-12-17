//! Bounded immutable undo/redo history stack for editor state mutations.

use crate::project::ProjectEditorState;
use serde::{Deserialize, Serialize};

const DEFAULT_MAX_HISTORY: usize = 100;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersistedEditorHistory {
    pub past: Vec<ProjectEditorState>,
    pub future: Vec<ProjectEditorState>,
}

#[derive(Debug, Clone)]
pub struct EditorHistory {
    past: Vec<ProjectEditorState>,
    future: Vec<ProjectEditorState>,
    max_entries: usize,
}

impl Default for EditorHistory {
    fn default() -> Self {
        Self::new(DEFAULT_MAX_HISTORY)
    }
}

impl EditorHistory {
    pub fn new(max_entries: usize) -> Self {
        Self {
            past: Vec::new(),
            future: Vec::new(),
            max_entries: max_entries.max(1),
        }
    }

    pub fn from_persisted(persisted: PersistedEditorHistory) -> Self {
        let mut h = Self::default();
        h.past = persisted.past;
        h.future = persisted.future;
        if h.past.len() > h.max_entries {
            let overflow = h.past.len() - h.max_entries;
            h.past.drain(0..overflow);
        }
        h
    }

    pub fn to_persisted(&self) -> PersistedEditorHistory {
        PersistedEditorHistory {
            past: self.past.clone(),
            future: self.future.clone(),
        }
    }

    pub fn push(&mut self, previous_state: ProjectEditorState) {
        if self.past.last() == Some(&previous_state) {
            return;
        }
        self.past.push(previous_state);
        if self.past.len() > self.max_entries {
            self.past.remove(0);
        }
        self.future.clear();
    }

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    pub fn undo(&mut self, current: ProjectEditorState) -> Option<ProjectEditorState> {
        let prev = self.past.pop()?;
        self.future.push(current);
        Some(prev)
    }

    pub fn redo(&mut self, current: ProjectEditorState) -> Option<ProjectEditorState> {
        let next = self.future.pop()?;
        self.past.push(current);
        Some(next)
    }

    pub fn clear(&mut self) {
        self.past.clear();
        self.future.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_and_redo_preserve_state_transitions() {
        let mut history = EditorHistory::new(4);
        let mut state = ProjectEditorState::default();
        state.border_radius = 12.0;

        history.push(state.clone());
        state.border_radius = 24.0;
        assert!(history.can_undo());
        assert!(!history.can_redo());

        let undone = history.undo(state).expect("undo should return prior state");
        assert_eq!(undone.border_radius, 12.0);
        assert!(history.can_redo());

        let redone = history.redo(undone).expect("redo should restore state");
        assert_eq!(redone.border_radius, 24.0);
    }
}
