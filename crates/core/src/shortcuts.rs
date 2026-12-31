//! Keyboard shortcuts for the player and the reader. Only the keys someone changed are saved;
//! every other action keeps its default keys, so actions added later get theirs too.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ShortcutGroup {
    Player,
    Reader,
}

impl ShortcutGroup {
    /// Every action of the group with its default keys, in the order they are listed in Settings.
    pub fn actions(self) -> &'static [(&'static str, &'static [&'static str])] {
        match self {
            Self::Player => PLAYER,
            Self::Reader => READER,
        }
    }
}

const PLAYER: &[(&str, &[&str])] = &[
    ("play_pause", &["Space", "k"]),
    ("back", &["ArrowLeft"]),
    ("forward", &["ArrowRight"]),
    ("volume_up", &["ArrowUp"]),
    ("volume_down", &["ArrowDown"]),
    ("mute", &["m"]),
    ("fullscreen", &["f"]),
    ("subtitles", &["s"]),
    ("next_episode", &["n"]),
    ("slower", &["<"]),
    ("faster", &[">"]),
    ("sub_earlier", &["z"]),
    ("sub_later", &["x"]),
    ("screenshot", &["c"]),
    ("pip", &["p"]),
    ("sleep_timer", &["t"]),
    ("upscaling", &["u"]),
    ("prev_frame", &[","]),
    ("next_frame", &["."]),
    ("repeat", &["r"]),
];

const READER: &[(&str, &[&str])] = &[
    ("left", &["ArrowLeft", "a"]),
    ("right", &["ArrowRight", "d"]),
    ("next_page", &["Space", "PageDown"]),
    ("prev_page", &["PageUp"]),
    ("scroll_down", &["ArrowDown"]),
    ("scroll_up", &["ArrowUp"]),
    ("first_page", &["Home"]),
    ("last_page", &["End"]),
    ("zoom_in", &["+", "="]),
    ("zoom_out", &["-", "_"]),
    ("reset_zoom", &["0"]),
    ("autoscroll", &["p"]),
    ("chapters", &["c"]),
    ("prev_chapter", &["["]),
    ("next_chapter", &["]"]),
    ("toggle_bar", &["Tab"]),
    ("fullscreen", &["f"]),
    ("reading_mode", &["m"]),
    ("shift_pairs", &["o"]),
];

/// Turns a `KeyboardEvent.key` into the form shortcuts are saved in: the space bar is `Space`
/// and single characters are lower case, so `F` and `f` are the same shortcut.
pub fn normalize_key(key: &str) -> String {
    match key {
        " " | "Spacebar" => "Space".into(),
        k if k.chars().count() == 1 => k.to_lowercase(),
        k => k.into(),
    }
}

/// Whether a key can be given to an action. Escape always leaves fullscreen or the reader,
/// and modifier keys only matter together with another key.
pub fn bindable(key: &str) -> bool {
    !matches!(
        key,
        "Escape"
            | "Shift"
            | "Control"
            | "Alt"
            | "AltGraph"
            | "Meta"
            | "OS"
            | "CapsLock"
            | "Fn"
            | "Dead"
            | "Unidentified"
            | "Process"
    ) && !key.is_empty()
}

/// How a saved key is shown to people.
pub fn key_label(key: &str) -> String {
    match key {
        "ArrowLeft" => "←".into(),
        "ArrowRight" => "→".into(),
        "ArrowUp" => "↑".into(),
        "ArrowDown" => "↓".into(),
        "PageUp" => "Page Up".into(),
        "PageDown" => "Page Down".into(),
        k if k.chars().count() == 1 => k.to_uppercase(),
        k => k.into(),
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shortcuts {
    /// Changed player actions and their keys. Actions not listed keep their defaults.
    pub player: BTreeMap<String, Vec<String>>,
    pub reader: BTreeMap<String, Vec<String>>,
}

impl Shortcuts {
    fn changed(&self, group: ShortcutGroup) -> &BTreeMap<String, Vec<String>> {
        match group {
            ShortcutGroup::Player => &self.player,
            ShortcutGroup::Reader => &self.reader,
        }
    }

    fn changed_mut(&mut self, group: ShortcutGroup) -> &mut BTreeMap<String, Vec<String>> {
        match group {
            ShortcutGroup::Player => &mut self.player,
            ShortcutGroup::Reader => &mut self.reader,
        }
    }

    /// The keys that run `action`.
    pub fn keys(&self, group: ShortcutGroup, action: &str) -> Vec<String> {
        if let Some(keys) = self.changed(group).get(action) {
            return keys.clone();
        }
        group
            .actions()
            .iter()
            .find(|(id, _)| *id == action)
            .map(|(_, keys)| keys.iter().map(|k| k.to_string()).collect())
            .unwrap_or_default()
    }

    /// The action a key press runs. `key` is a `KeyboardEvent.key`.
    pub fn action(&self, group: ShortcutGroup, key: &str) -> Option<&'static str> {
        let key = normalize_key(key);
        group
            .actions()
            .iter()
            .map(|(id, _)| *id)
            .find(|id| self.keys(group, id).contains(&key))
    }

    fn set(&mut self, group: ShortcutGroup, action: &str, keys: Vec<String>) {
        let default = group
            .actions()
            .iter()
            .find(|(id, _)| *id == action)
            .map(|(_, k)| *k)
            .unwrap_or_default();
        if keys.iter().map(String::as_str).eq(default.iter().copied()) {
            self.changed_mut(group).remove(action);
        } else {
            self.changed_mut(group).insert(action.to_string(), keys);
        }
    }

    /// Adds `key` to `action`. A key runs one action only, so it is taken from the action
    /// that had it, which is returned.
    pub fn bind(&mut self, group: ShortcutGroup, action: &str, key: &str) -> Option<&'static str> {
        let key = normalize_key(key);
        let previous = self.action(group, &key).filter(|a| *a != action);
        if let Some(prev) = previous {
            let keys = self
                .keys(group, prev)
                .into_iter()
                .filter(|k| *k != key)
                .collect();
            self.set(group, prev, keys);
        }
        let mut keys = self.keys(group, action);
        if !keys.contains(&key) {
            keys.push(key);
        }
        self.set(group, action, keys);
        previous
    }

    pub fn unbind(&mut self, group: ShortcutGroup, action: &str, key: &str) {
        let keys = self
            .keys(group, action)
            .into_iter()
            .filter(|k| k != key)
            .collect();
        self.set(group, action, keys);
    }

    pub fn reset(&mut self, group: ShortcutGroup) {
        self.changed_mut(group).clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ShortcutGroup::{Player, Reader};

    #[test]
    fn defaults_match_any_case() {
        let s = Shortcuts::default();
        assert_eq!(s.action(Player, " "), Some("play_pause"));
        assert_eq!(s.action(Player, "F"), Some("fullscreen"));
        assert_eq!(s.action(Reader, "D"), Some("right"));
        assert_eq!(s.action(Player, "Escape"), None);
    }

    #[test]
    fn binding_moves_a_key_and_reverting_forgets_the_change() {
        let mut s = Shortcuts::default();
        assert_eq!(s.bind(Player, "screenshot", "k"), Some("play_pause"));
        assert_eq!(s.action(Player, "k"), Some("screenshot"));
        assert_eq!(s.keys(Player, "play_pause"), ["Space"]);

        s.unbind(Player, "screenshot", "k");
        s.bind(Player, "play_pause", "K");
        assert!(s.player.is_empty(), "{:?}", s.player);
    }

    #[test]
    fn an_action_can_lose_every_key() {
        let mut s = Shortcuts::default();
        s.unbind(Reader, "fullscreen", "f");
        assert_eq!(s.action(Reader, "f"), None);
        assert!(s.keys(Reader, "fullscreen").is_empty());
        s.reset(Reader);
        assert_eq!(s.action(Reader, "f"), Some("fullscreen"));
    }

    #[test]
    fn old_settings_load() {
        let s: Shortcuts = serde_json::from_str("{}").unwrap();
        assert_eq!(s, Shortcuts::default());
    }
}
