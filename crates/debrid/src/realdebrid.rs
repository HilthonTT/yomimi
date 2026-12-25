use anyhow::{Context, bail};
use reqwest::{RequestBuilder, StatusCode};
use serde_json::Value;
use yomimi_core::{DebridAccount, DebridFile, DebridTorrent};

const BASE: &str = "https://api.real-debrid.com/rest/1.0";
pub(crate) const SERVICE: &str = "Real-Debrid";
const PAGE: usize = 100;
const MAX_PAGES: usize = 50;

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

fn failure(raw: &str) -> String {
    match raw {
        "magnet_error" => "couldn't read the magnet link".into(),
        "virus" => "the files were flagged as a virus".into(),
        "dead" => "the torrent is dead, nobody is sharing it anymore".into(),
        "error" => "the download failed".into(),
        other => other.replace('_', " "),
    }
}

fn error_message(code: i64) -> Option<&'static str> {
    Some(match code {
        5 | 34 => "too many requests right now. Wait a minute and try again.",
        9 => "permission denied. This needs a premium account.",
        14 => "your account is locked.",
        15 => "your account isn't activated yet.",
        20 => "this needs a premium account.",
        21 => {
            "you have too many active downloads. Remove some in Downloads → Debrid and try again."
        }
        22 => {
            "your IP address isn't allowed. If you're using a VPN, turn it off or switch servers."
        }
        23 => "you've used up your traffic.",
        24 => "this file isn't available anymore.",
        25 => "the service is temporarily unavailable. Try again later.",
        29 => "this torrent is too big.",
        30 => "the torrent is invalid.",
        33 => "this torrent is already active.",
        35 => "this file was blocked as infringing.",
        36 => "you've reached the fair usage limit.",
        _ => return None,
    })
}

fn is_sample(path: &str) -> bool {
    path.rsplit('/')
        .next()
        .unwrap_or(path)
        .to_ascii_lowercase()
        .contains("sample")
}

fn torrent(v: &Value) -> DebridTorrent {
    let raw = v["status"].as_str().unwrap_or("");
    let mut state = status(raw);
    let mut error = (state == "error").then(|| failure(raw));
    let links: Vec<&str> = v["links"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let files: &[Value] = v["files"].as_array().map(Vec::as_slice).unwrap_or_default();
    let selected = files
        .iter()
        .filter(|f| f["selected"].as_i64() == Some(1))
        .count();
    let matched = !v["files"].is_array() || links.len() == selected;
    if state == "ready" && !matched {
        state = "error";
        error = Some("it was packed into an archive, which can't be streamed".into());
    }
    let mut links = links.into_iter().filter(|_| matched);
    let files = files
        .iter()
        .filter(|f| selected == 0 || f["selected"].as_i64() == Some(1))
        .map(|f| DebridFile {
            id: f["id"].as_i64().map(|i| i.to_string()).unwrap_or_default(),
            name: f["path"]
                .as_str()
                .unwrap_or("")
                .trim_start_matches('/')
                .to_string(),
            size: f["bytes"].as_u64().unwrap_or(0),
            link: (f["selected"].as_i64() == Some(1))
                .then(|| links.next().map(str::to_string))
                .flatten(),
        })
        .collect();
    DebridTorrent {
        id: v["id"].as_str().unwrap_or("").to_string(),
        name: v["filename"].as_str().unwrap_or("").to_string(),
        status: state.into(),
        progress: v["progress"].as_f64().unwrap_or(0.0) / 100.0,
        speed: v["speed"].as_u64().unwrap_or(0),
        size: v["bytes"].as_u64().unwrap_or(0),
        files,
        error,
    }
}

impl RealDebrid {
    pub fn new(http: reqwest::Client, key: String, base: Option<&str>) -> Self {
        Self {
            http,
            key,
            base: base.unwrap_or(BASE).trim_end_matches('/').to_string(),
        }
    }

    fn get(&self, path: &str) -> RequestBuilder {
        self.http
            .get(format!("{}{path}", self.base))
            .bearer_auth(&self.key)
    }

    fn post(&self, path: &str) -> RequestBuilder {
        self.http
            .post(format!("{}{path}", self.base))
            .bearer_auth(&self.key)
    }

    async fn send(&self, req: RequestBuilder) -> anyhow::Result<Value> {
        let res = crate::send(req, SERVICE).await?;
        let (code, v) = crate::body(res, SERVICE).await?;
        if !code.is_success()
            && code != StatusCode::UNAUTHORIZED
            && let Some(msg) = v["error_code"].as_i64().and_then(error_message)
        {
            bail!("{SERVICE}: {msg}");
        }
        crate::check(code, v, SERVICE)
    }

    pub async fn account(&self) -> anyhow::Result<DebridAccount> {
        let v = self.send(self.get("/user")).await?;
        Ok(DebridAccount {
            provider: SERVICE.into(),
            username: v["username"].as_str().unwrap_or("").into(),
            premium: v["type"].as_str() == Some("premium"),
            expires: v["expiration"]
                .as_str()
                .map(|e| e.chars().take(10).collect()),
        })
    }

    pub async fn add(&self, magnet: &str) -> anyhow::Result<String> {
        let v = self
            .send(self.post("/torrents/addMagnet").form(&[("magnet", magnet)]))
            .await?;
        let id = v["id"]
            .as_str()
            .context("Real-Debrid didn't return a torrent id")?
            .to_string();
        if let Ok(info) = self.raw_info(&id).await {
            let _ = self.select_files(&id, &info).await;
        }
        Ok(id)
    }

    async fn select_files(&self, id: &str, info: &Value) -> anyhow::Result<bool> {
        if info["status"].as_str() != Some("waiting_files_selection") {
            return Ok(false);
        }
        let videos: Vec<(&str, String)> = info["files"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|f| {
                Some((
                    f["path"]
                        .as_str()
                        .filter(|p| yomimi_core::is_video_name(p))?,
                    f["id"].as_i64()?.to_string(),
                ))
            })
            .collect();
        let main: Vec<&str> = videos
            .iter()
            .filter(|(p, _)| !is_sample(p))
            .map(|(_, id)| id.as_str())
            .collect();
        let pick = if !main.is_empty() {
            main.join(",")
        } else if !videos.is_empty() {
            videos
                .iter()
                .map(|(_, id)| id.as_str())
                .collect::<Vec<_>>()
                .join(",")
        } else {
            "all".to_string()
        };
        self.send(
            self.post(&format!("/torrents/selectFiles/{id}"))
                .form(&[("files", pick.as_str())]),
        )
        .await?;
        Ok(true)
    }

    async fn raw_info(&self, id: &str) -> anyhow::Result<Value> {
        self.send(self.get(&format!("/torrents/info/{id}"))).await
    }

    pub async fn info(&self, id: &str) -> anyhow::Result<DebridTorrent> {
        let mut info = self.raw_info(id).await?;
        if self.select_files(id, &info).await? {
            info = self.raw_info(id).await?;
        }
        Ok(torrent(&info))
    }

    pub async fn list(&self) -> anyhow::Result<Vec<DebridTorrent>> {
        let mut all = Vec::new();
        for page in 1..=MAX_PAGES {
            let v = self
                .send(self.get(&format!("/torrents?limit={PAGE}&page={page}")))
                .await?;
            let items = v.as_array().map(Vec::as_slice).unwrap_or_default();
            all.extend(items.iter().map(torrent));
            if items.len() < PAGE {
                break;
            }
        }
        Ok(all)
    }

    pub async fn unrestrict(&self, link: &str) -> anyhow::Result<String> {
        if link.is_empty() {
            bail!("{SERVICE} hasn't finished this file yet.");
        }
        let v = self
            .send(self.post("/unrestrict/link").form(&[("link", link)]))
            .await?;
        Ok(v["download"]
            .as_str()
            .context("Real-Debrid didn't return a link")?
            .to_string())
    }

    pub async fn delete(&self, id: &str) -> anyhow::Result<()> {
        let url = format!("{}/torrents/delete/{id}", self.base);
        self.send(self.http.delete(url).bearer_auth(&self.key))
            .await?;
        Ok(())
    }
}
