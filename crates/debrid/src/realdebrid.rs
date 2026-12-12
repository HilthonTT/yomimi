use anyhow::{Context, bail};
use serde_json::Value;
use yomimi_core::{DebridAccount, DebridFile, DebridTorrent};

const BASE: &str = "https://api.real-debrid.com/rest/1.0";
const SERVICE: &str = "Real-Debrid";

pub struct RealDebrid {
    http: reqwest::Client,
    key: String,
    base: String,
}

fn status(s: &str) -> &'static str {
    match s {
        "downloaded" => "ready",
        "downloading" | "compressing" | "uploading" => "downloading",
        "error" | "magnet_error" | "virus" | "dead" => "error",
        _ => "queued",
    }
}

fn torrent(v: &Value) -> DebridTorrent {
    let raw = v["status"].as_str().unwrap_or("");
    let mut links = v["links"].as_array().into_iter().flatten().filter_map(Value::as_str);
    let files = v["files"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|f| {
            let selected = f["selected"].as_i64() == Some(1);
            DebridFile {
                id: f["id"].as_i64().map(|i| i.to_string()).unwrap_or_default(),
                name: f["path"].as_str().unwrap_or("").trim_start_matches('/').to_string(),
                size: f["bytes"].as_u64().unwrap_or(0),
                link: if selected { links.next().map(str::to_string) } else { None },
            }
        })
        .collect();
    DebridTorrent {
        id: v["id"].as_str().unwrap_or("").to_string(),
        name: v["filename"].as_str().unwrap_or("").to_string(),
        status: status(raw).into(),
        progress: v["progress"].as_f64().unwrap_or(0.0) / 100.0,
        speed: v["speed"].as_u64().unwrap_or(0),
        size: v["bytes"].as_u64().unwrap_or(0),
        files,
        error: (status(raw) == "error").then(|| raw.replace('_', " ")),
    }
}

impl RealDebrid {
    pub fn new(http: reqwest::Client, key: String, base: Option<&str>) -> Self {
        Self { http, key, base: base.unwrap_or(BASE).trim_end_matches('/').to_string() }
    }

    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base)
    }

    pub async fn account(&self) -> anyhow::Result<DebridAccount> {
        let v = crate::json(self.http.get(self.url("/user")).bearer_auth(&self.key).send().await.map_err(|e| crate::unreachable(e, SERVICE))?, SERVICE).await?;
        Ok(DebridAccount {
            provider: SERVICE.into(),
            username: v["username"].as_str().unwrap_or("").into(),
            premium: v["type"].as_str() == Some("premium"),
            expires: v["expiration"].as_str().map(|e| e.chars().take(10).collect()),
        })
    }

    pub async fn add(&self, magnet: &str) -> anyhow::Result<String> {
        let res = self.http.post(self.url("/torrents/addMagnet")).bearer_auth(&self.key).form(&[("magnet", magnet)]).send().await.map_err(|e| crate::unreachable(e, SERVICE))?;
        let v = crate::json(res, SERVICE).await?;
        let id = v["id"].as_str().context("Real-Debrid didn't return a torrent id")?.to_string();
        let info = self.raw_info(&id).await?;
        self.select_files(&id, &info).await?;
        Ok(id)
    }

    async fn select_files(&self, id: &str, info: &Value) -> anyhow::Result<bool> {
        if info["status"].as_str() != Some("waiting_files_selection") {
            return Ok(false);
        }
        let files: Vec<&Value> = info["files"].as_array().map(|a| a.iter().collect()).unwrap_or_default();
        let videos: Vec<String> = files
            .iter()
            .filter(|f| f["path"].as_str().is_some_and(yomimi_core::is_video_name))
            .filter_map(|f| f["id"].as_i64().map(|i| i.to_string()))
            .collect();
        let pick = if videos.is_empty() { "all".to_string() } else { videos.join(",") };
        let res = self
            .http
            .post(self.url(&format!("/torrents/selectFiles/{id}")))
            .bearer_auth(&self.key)
            .form(&[("files", pick.as_str())])
            .send()
            .await
            .map_err(|e| crate::unreachable(e, SERVICE))?;
        if !res.status().is_success() {
            crate::json(res, SERVICE).await?;
        }
        Ok(true)
    }

    async fn raw_info(&self, id: &str) -> anyhow::Result<Value> {
        crate::json(self.http.get(self.url(&format!("/torrents/info/{id}"))).bearer_auth(&self.key).send().await.map_err(|e| crate::unreachable(e, SERVICE))?, SERVICE).await
    }

    pub async fn info(&self, id: &str) -> anyhow::Result<DebridTorrent> {
        let mut info = self.raw_info(id).await?;
        if self.select_files(id, &info).await? {
            info = self.raw_info(id).await?;
        }
        Ok(torrent(&info))
    }

    pub async fn list(&self) -> anyhow::Result<Vec<DebridTorrent>> {
        let v = crate::json(self.http.get(self.url("/torrents?limit=100")).bearer_auth(&self.key).send().await.map_err(|e| crate::unreachable(e, SERVICE))?, SERVICE).await?;
        Ok(v.as_array().into_iter().flatten().map(torrent).collect())
    }

    pub async fn unrestrict(&self, link: &str) -> anyhow::Result<String> {
        if link.is_empty() {
            bail!("Real-Debrid hasn't finished this file yet.");
        }
        let res = self.http.post(self.url("/unrestrict/link")).bearer_auth(&self.key).form(&[("link", link)]).send().await.map_err(|e| crate::unreachable(e, SERVICE))?;
        let v = crate::json(res, SERVICE).await?;
        Ok(v["download"].as_str().context("Real-Debrid didn't return a link")?.to_string())
    }

    pub async fn delete(&self, id: &str) -> anyhow::Result<()> {
        let res = self.http.delete(self.url(&format!("/torrents/delete/{id}"))).bearer_auth(&self.key).send().await.map_err(|e| crate::unreachable(e, SERVICE))?;
        if !res.status().is_success() {
            crate::json(res, SERVICE).await?;
        }
        Ok(())
    }
}
