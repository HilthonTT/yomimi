use anyhow::{Context, bail};
use reqwest::StatusCode;
use serde_json::{Value, json};
use tokio::sync::Mutex;
use yomimi_core::ClientTorrent;

pub struct Transmission {
    http: reqwest::Client,
    endpoint: String,
    username: String,
    password: String,
    session: Mutex<String>,
}

const FIELDS: &[&str] = &[
    "hashString",
    "name",
    "percentDone",
    "status",
    "rateDownload",
    "rateUpload",
    "sizeWhenDone",
    "totalSize",
    "eta",
    "downloadDir",
    "labels",
    "error",
    "errorString",
];

impl Transmission {
    pub fn new(http: reqwest::Client, base: String, username: &str, password: &str) -> Self {
        let endpoint = if base.ends_with("/rpc") {
            base
        } else {
            format!("{base}/transmission/rpc")
        };
        Self {
            http,
            endpoint,
            username: username.into(),
            password: password.into(),
            session: Mutex::new(String::new()),
        }
    }

    pub async fn call(&self, method: &str, arguments: Value) -> anyhow::Result<Value> {
        let body = json!({ "method": method, "arguments": arguments });
        for _ in 0..2 {
            let session = self.session.lock().await.clone();
            let mut req = self
                .http
                .post(&self.endpoint)
                .header("X-Transmission-Session-Id", session)
                .json(&body);
            if !self.username.is_empty() {
                req = req.basic_auth(&self.username, Some(&self.password));
            }
            let res = req
                .send()
                .await
                .context("Couldn't reach Transmission. Is remote access turned on?")?;
            match res.status() {
                StatusCode::CONFLICT => {
                    let id = res
                        .headers()
                        .get("X-Transmission-Session-Id")
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or("")
                        .to_string();
                    *self.session.lock().await = id;
                    continue;
                }
                StatusCode::UNAUTHORIZED => {
                    bail!("Transmission rejected the username or password.")
                }
                _ => {}
            }
            let v: Value = res.error_for_status()?.json().await?;
            let result = v["result"].as_str().unwrap_or("");
            if result != "success" {
                bail!("Transmission: {result}");
            }
            return Ok(v["arguments"].clone());
        }
        bail!("Transmission kept rejecting the session id.")
    }

    pub async fn version(&self) -> anyhow::Result<String> {
        let v = self
            .call("session-get", json!({ "fields": ["version"] }))
            .await?;
        Ok(
            format!("Transmission {}", v["version"].as_str().unwrap_or(""))
                .trim()
                .to_string(),
        )
    }

    pub async fn add(
        &self,
        url: &str,
        category: &str,
        save_path: &str,
    ) -> anyhow::Result<Option<String>> {
        let mut args = json!({ "filename": url });
        if !category.is_empty() {
            args["labels"] = json!([category]);
        }
        if !save_path.is_empty() {
            args["download-dir"] = json!(save_path);
        }
        let v = self.call("torrent-add", args).await?;
        let added = if v["torrent-added"].is_object() {
            &v["torrent-added"]
        } else {
            &v["torrent-duplicate"]
        };
        Ok(added["hashString"]
            .as_str()
            .map(str::to_string)
            .or_else(|| crate::magnet_hash(url)))
    }

    pub async fn list(&self, category: &str) -> anyhow::Result<Vec<ClientTorrent>> {
        let v = self
            .call("torrent-get", json!({ "fields": FIELDS }))
            .await?;
        Ok(v["torrents"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|t| {
                category.is_empty()
                    || t["labels"]
                        .as_array()
                        .is_some_and(|l| l.iter().any(|x| x.as_str() == Some(category)))
            })
            .map(|t| {
                let progress = t["percentDone"].as_f64().unwrap_or(0.0);
                let error = t["errorString"]
                    .as_str()
                    .filter(|e| !e.is_empty() && t["error"].as_i64().unwrap_or(0) != 0);
                let state = match t["status"].as_i64().unwrap_or(0) {
                    _ if error.is_some() => "error",
                    0 if progress >= 1.0 => "completed",
                    0 => "paused",
                    1 | 2 => "checking",
                    3 | 5 => "queued",
                    4 => "downloading",
                    6 => "seeding",
                    _ => "downloading",
                };
                let name = t["name"].as_str().unwrap_or("").to_string();
                let dir = t["downloadDir"]
                    .as_str()
                    .unwrap_or("")
                    .trim_end_matches(['/', '\\'])
                    .to_string();
                ClientTorrent {
                    hash: t["hashString"].as_str().unwrap_or("").to_string(),
                    save_path: if dir.is_empty() {
                        name.clone()
                    } else {
                        format!("{dir}/{name}")
                    },
                    name,
                    progress,
                    state: state.into(),
                    down_speed: t["rateDownload"].as_u64().unwrap_or(0),
                    up_speed: t["rateUpload"].as_u64().unwrap_or(0),
                    size: t["sizeWhenDone"]
                        .as_u64()
                        .or(t["totalSize"].as_u64())
                        .unwrap_or(0),
                    eta: t["eta"].as_i64().filter(|e| *e >= 0),
                    error: error.map(str::to_string),
                }
            })
            .collect())
    }
}
