//! Reading and changing settings, and sending to a Kindle.

use anyhow::{Context, bail};
use serde_json::Value;
use yomimi_core::Settings;

use crate::Outcome;
use crate::app::App;
use crate::args::{ConfigAction, KindleAction};

/// The settings that matter on the command line. Others can be read and changed by name.
const SHOWN: [&str; 7] = [
    "download_dir",
    "downloads",
    "extension_repo",
    "kindle",
    "mangadex",
    "offline_mode",
    "show_adult",
];
const HIDDEN: &str = "torrent_client.password";

fn show(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        v => v.to_string(),
    }
}

fn print(key: &str, v: &Value) {
    match v {
        Value::Object(map) => {
            for (k, v) in map {
                print(&format!("{key}.{k}"), v);
            }
        }
        _ if key == HIDDEN => println!("{key} = (hidden)"),
        v => println!("{key} = {}", show(v)),
    }
}

fn pointer(key: &str) -> String {
    format!("/{}", key.replace('.', "/"))
}

/// `settings` with one value changed. It has to exist and fit.
fn changed(settings: &Settings, key: &str, text: &str) -> anyhow::Result<Settings> {
    let all = serde_json::to_value(settings)?;
    let unknown = || format!("there's no setting {key}. See `yomimi-cli config list`");
    let old = all.pointer(&pointer(key)).with_context(unknown)?;
    if old.is_object() {
        bail!("{key} is a group of settings. Change one of them, like `{key}.…`");
    }
    let attempt = |v: Value| {
        let mut all = all.clone();
        *all.pointer_mut(&pointer(key))? = v;
        serde_json::from_value::<Settings>(all).ok()
    };
    serde_json::from_str(text)
        .ok()
        .and_then(attempt)
        .or_else(|| attempt(Value::String(text.into())))
        .with_context(|| format!("{text:?} doesn't fit {key}, which is now {}", show(old)))
}

pub async fn config(app: &App, action: Option<ConfigAction>) -> anyhow::Result<Outcome> {
    // As saved, without what the environment adds.
    let settings = app.store.settings().await?;
    let all = serde_json::to_value(&settings)?;
    match action.unwrap_or(ConfigAction::List) {
        ConfigAction::List => {
            for key in SHOWN {
                print(key, &all[key]);
            }
        }
        ConfigAction::Get { key } => {
            let v = all
                .pointer(&pointer(&key))
                .with_context(|| format!("there's no setting {key}"))?;
            match v {
                Value::Object(_) => print(&key, v),
                _ if key == HIDDEN => println!("(hidden)"),
                v => println!("{}", show(v)),
            }
        }
        ConfigAction::Set { key, value } => {
            let Some(_lock) = yomimi_engine::lock_queue(&app.data)? else {
                bail!(
                    "yomimi is running and would undo this. Change it there, or close it and try again"
                );
            };
            let settings = changed(&settings, &key, &value)?;
            app.store.save_settings(&settings).await?;
            let all = serde_json::to_value(&settings)?;
            print(
                &key,
                &all.pointer(&pointer(&key)).cloned().unwrap_or_default(),
            );
        }
    }
    Ok(Outcome::Done)
}

pub async fn kindle(app: &App, action: KindleAction) -> anyhow::Result<Outcome> {
    let k = &app.settings.kindle;
    match action {
        KindleAction::Password => {
            let password = rpassword::prompt_password("Email password (not shown): ")?;
            if password.trim().is_empty() {
                bail!("no password was entered");
            }
            yomimi_engine::token::save_secret(
                &app.data,
                yomimi_engine::kindle::SECRET,
                password.trim(),
            )
            .await?;
            println!("Saved. Try it with `yomimi-cli kindle test`.");
        }
        KindleAction::Test => {
            app.check_online()?;
            yomimi_engine::kindle::test(&app.data, k).await?;
            println!("Signed in to {}.", k.host);
        }
        KindleAction::Send { file } => {
            app.check_online()?;
            yomimi_engine::kindle::send(&app.data, k, &file).await?;
            println!("Sent {} to {}.", file.display(), k.to);
        }
    }
    Ok(Outcome::Done)
}

#[cfg(test)]
mod tests {
    use super::*;
    use yomimi_core::OutputFormat;

    #[test]
    fn changes_one_setting() {
        let s = Settings::default();
        let set = |key, text| changed(&s, key, text);
        assert_eq!(
            set("downloads.format", "epub").unwrap().downloads.format,
            OutputFormat::Epub
        );
        assert_eq!(set("kindle.port", "465").unwrap().kindle.port, 465);
        assert!(set("kindle.enabled", "true").unwrap().kindle.enabled);
        let dir = set("download_dir", "/books").unwrap().download_dir;
        assert_eq!(dir.as_deref(), Some("/books"));
        assert_eq!(set("download_dir", "null").unwrap().download_dir, None);
        let id = set("anilist_client_id", "123").unwrap().anilist_client_id;
        assert_eq!(id, "123", "digits still work as text");
        for (key, text) in [
            ("downloads.format", "docx"),
            ("kindle.port", "many"),
            ("downloads", "{}"),
            ("nope", "1"),
            ("", "1"),
        ] {
            assert!(set(key, text).is_err(), "{key} {text}");
        }
    }
}
