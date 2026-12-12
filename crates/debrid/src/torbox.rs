use anyhow::{Context, bail};
use serde_json::{Value, json};
use yomimi_core::{DebridAccount, DebridFile, DebridTorrent};

const BASE: &str = "https://api.torbox.app/v1/api";
const SERVICE: &str = "TorBox";

pub struct TorBox {
    http: reqwest::Client,
    key: String,
    base: String,
}

async fn data(res: reqwest::Response) -> anyhow::Result<Value> {
    let v = crate::json(res, SERVICE).await?;
    if v["success"].as_bool() == Some(false) {
        bail!("TorBox: {}", v["detail"].as_str().or(v["error"].as_str()).unwrap_or("request failed"));
    }
    Ok(v["data"].clone())
}

fn torrent(v: &Value) -> DebridTorrent {
    let state = v["download_state"].as_str().unwrap_or("").to_lowercase();
    let ready = v["download_present"].as_bool() == Some(true) || v["download_finished"].as_bool() == Some(true);
    let status = if ready {
        "ready"
    } else if state.contains("error") || state.contains("failed") {
        "error"
    } else if state.contains("download") || state.contains("stalled") || state.contains("meta") {
        "downloading"
    } else {
        "queued"
    };
    DebridTorrent {
        id: v["id"].as_i64().map(|i| i.to_string()).or(v["id"].as_str().map(str::to_string)).unwrap_or_default(),
        name: v["name"].as_str().unwrap_or("").to_string(),
        status: status.into(),
        progress: if ready { 1.0 } else { v["progress"].as_f64().unwrap_or(0.0) },
        speed: v["download_speed"].as_u64().unwrap_or(0),
        size: v["size"].as_u64().unwrap_or(0),
        files: v["files"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|f| DebridFile {
                id: f["id"].as_i64().map(|i| i.to_string()).unwrap_or_default(),
                name: f["name"].as_str().or(f["short_name"].as_str()).unwrap_or("").to_string(),
                size: f["size"].as_u64().unwrap_or(0),
                link: None,
            })
            .collect(),
        error: (status == "error").then_some(state),
    }
}

impl TorBox {
    pub fn new(http: reqwest::Client, key: String, base: Option<&str>) -> Self {
        Self { http, key, base: base.unwrap_or(BASE).trim_end_matches('/').to_string() }
    }

    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base)
    }

    pub async fn account(&self) -> anyhow::Result<DebridAccount> {
        let v = data(self.http.get(self.url("/user/me")).bearer_auth(&self.key).send().await.map_err(|e| crate::unreachable(e, SERVICE))?).await?;
        Ok(DebridAccount {
            provider: SERVICE.into(),
            username: v["email"].as_str().unwrap_or("").into(),
            premium: v["plan"].as_i64().unwrap_or(0) > 0,
            expires: v["premium_expires_at"].as_str().map(|e| e.chars().take(10).collect()),
        })
    }

    pub async fn add(&self, magnet: &str) -> anyhow::Result<String> {
        let form = reqwest::multipart::Form::new().text("magnet", magnet.to_string());
        let v = data(self.http.post(self.url("/torrents/createtorrent")).bearer_auth(&self.key).multipart(form).send().await.map_err(|e| crate::unreachable(e, SERVICE))?).await?;
        v["torrent_id"]
            .as_i64()
            .map(|i| i.to_string())
            .or(v["torrent_id"].as_str().map(str::to_string))
            .context("TorBox didn't return a torrent id")
    }

    pub async fn info(&self, id: &str) -> anyhow::Result<DebridTorrent> {
        let res = self.http.get(self.url("/torrents/mylist")).query(&[("id", id), ("bypass_cache", "true")]).bearer_auth(&self.key).send().await.map_err(|e| crate::unreachable(e, SERVICE))?;
        Ok(torrent(&data(res).await?))
    }

    pub async fn list(&self) -> anyhow::Result<Vec<DebridTorrent>> {
        let res = self.http.get(self.url("/torrents/mylist")).query(&[("bypass_cache", "true")]).bearer_auth(&self.key).send().await.map_err(|e| crate::unreachable(e, SERVICE))?;
        Ok(data(res).await?.as_array().into_iter().flatten().map(torrent).collect())
    }

    pub async fn link(&self, torrent_id: &str, file_id: &str) -> anyhow::Result<String> {
        let res = self
            .http
            .get(self.url("/torrents/requestdl"))
            .query(&[("token", self.key.as_str()), ("torrent_id", torrent_id), ("file_id", file_id), ("redirect", "false")])
            .bearer_auth(&self.key)
            .send()
            .await
            .map_err(|e| crate::unreachable(e, SERVICE))?;
        Ok(data(res).await?.as_str().context("TorBox didn't return a link")?.to_string())
    }

    pub async fn delete(&self, id: &str) -> anyhow::Result<()> {
        let id: i64 = id.parse().context("bad TorBox id")?;
        data(self.http.post(self.url("/torrents/controltorrent")).bearer_auth(&self.key).json(&json!({ "torrent_id": id, "operation": "delete" })).send().await.map_err(|e| crate::unreachable(e, SERVICE))?).await?;
        Ok(())
    }
}
