//! The keyboard shortcuts from the settings, for key handlers and button tooltips.
//!
//! These are methods on [`AppSettings`] because key listeners run outside the reactive owner,
//! where `use_context` finds nothing: components take the handle when they are created.

use leptos::prelude::*;
use yomimi_core::{ShortcutGroup, key_label};

use crate::app::AppSettings;

impl AppSettings {
    /// The action a key press runs. Doesn't subscribe to the settings.
    pub fn shortcut(&self, group: ShortcutGroup, key: &str) -> Option<&'static str> {
        self.0.with_untracked(|s| match s {
            Some(s) => s.shortcuts.action(group, key),
            None => yomimi_core::Shortcuts::default().action(group, key),
        })
    }

    /// A button label followed by the first key of its action, like "Mute (M)".
    /// Follows changes to the settings.
    pub fn titled(&self, label: &str, group: ShortcutGroup, action: &str) -> String {
        let keys = self.0.with(|s| match s {
            Some(s) => s.shortcuts.keys(group, action),
            None => yomimi_core::Shortcuts::default().keys(group, action),
        });
        match keys.first() {
            Some(key) => format!("{label} ({})", key_label(key)),
            None => label.to_string(),
        }
    }
}
