use anyhow::{Context, bail};
use reqwest::{RequestBuilder, Response, StatusCode};
use serde_json::Value;
use tokio::sync::Mutex;
use yomimi_core::ClientTorrent;

pub struct Qbittorrent {
    http: reqwest::Client,
    base: String,
    username: String,
    password: String,
    logged_in: Mutex<bool>,
}

fn state(s: &str, progress: f64) -> &'static str {
    match s {
        "downloading" | "stalledDL" | "metaDL" | "forcedDL" | "forcedMetaDL" | "allocating" => {
            "downloading"
        }
        "uploading" | "stalledUP" | "forcedUP" => "seeding",
        "pausedDL" | "stoppedDL" => "paused",
        "pausedUP" | "stoppedUP" => "completed",
        "queuedDL" | "queuedUP" => "queued",
        "checkingDL" | "checkingUP" | "checkingResumeData" | "moving" => "checking",
        "error" | "missingFiles" => "error",
        _ if progress >= 1.0 => "completed",
        _ => "downloading",
    }
}

impl Qbittorrent {
    pub fn new(http: reqwest::Client, base: String, username: &str, password: &str) -> Self {
        Self {
            http,
            base,
            username: username.into(),
            password: password.into(),
            logged_in: Mutex::new(false),
        }
    }

    fn url(&self, path: &str) -> String {
        format!("{}/api/v2/{path}", self.base)
    }

    async fn login(&self) -> anyhow::Result<()> {
        let res = self
            .http
            .post(self.url("auth/login"))
            .header("Referer", &self.base)
            .form(&[
                ("username", self.username.as_str()),
                ("password", self.password.as_str()),
            ])
            .send()
            .await
            .context("Couldn't reach qBittorrent. Is its Web UI turned on?")?;
        if res.status() == StatusCode::FORBIDDEN {
            bail!(
                "qBittorrent blocked this login after too many failed attempts. Try again later."
            );
        }
        let text = res.error_for_status()?.text().await?;
        if text.trim() != "Ok." {
            bail!("qBittorrent rejected the username or password.");
        }
        *self.logged_in.lock().await = true;
        Ok(())
    }

    async fn send(&self, build: impl Fn() -> RequestBuilder) -> anyhow::Result<Response> {
        if !*self.logged_in.lock().await && !self.username.is_empty() {
            self.login().await?;
        }
        let res = build()
            .header("Referer", &self.base)
            .send()
            .await
            .context("Couldn't reach qBittorrent")?;
        if res.status() != StatusCode::FORBIDDEN {
            return Ok(res);
        }
        self.login().await?;
        Ok(build().header("Referer", &self.base).send().await?)
    }

    pub async fn version(&self) -> anyhow::Result<String> {
        let res = self
            .send(|| self.http.get(self.url("app/version")))
            .await?
            .error_for_status()?;
        Ok(format!("qBittorrent {}", res.text().await?.trim()))
    }

    pub async fn add(
        &self,
        url: &str,
        category: &str,
        save_path: &str,
    ) -> anyhow::Result<Option<String>> {
        if !category.is_empty() {
            let _ = self
                .send(|| {
                    self.http
                        .post(self.url("torrents/createCategory"))
                        .form(&[("category", category), ("savePath", "")])
                })
                .await;
        }
        let res = self
            .send(|| {
                let mut form = reqwest::multipart::Form::new().text("urls", url.to_string());
                if !category.is_empty() {
                    form = form.text("category", category.to_string());
                }
                if !save_path.is_empty() {
                    form = form.text("savepath", save_path.to_string());
                }
                self.http.post(self.url("torrents/add")).multipart(form)
            })
            .await?
            .error_for_status()?;
        let text = res.text().await?;
        if text.trim() == "Fails." {
            bail!("qBittorrent refused the torrent.");
        }
        Ok(crate::magnet_hash(url))
    }

    pub async fn list(&self, category: &str) -> anyhow::Result<Vec<ClientTorrent>> {
        let res = self
            .send(|| {
                let mut req = self.http.get(self.url("torrents/info"));
                if !category.is_empty() {
                    req = req.query(&[("category", category)]);
                }
                req
            })
            .await?
            .error_for_status()?;
        let list: Vec<Value> = res.json().await?;
        Ok(list
            .iter()
            .map(|t| {
                let progress = t["progress"].as_f64().unwrap_or(0.0);
                let raw = t["state"].as_str().unwrap_or("");
                ClientTorrent {
                    hash: t["hash"].as_str().unwrap_or("").to_string(),
                    name: t["name"].as_str().unwrap_or("").to_string(),
                    progress,
                    state: state(raw, progress).into(),
                    down_speed: t["dlspeed"].as_u64().unwrap_or(0),
                    up_speed: t["upspeed"].as_u64().unwrap_or(0),
                    size: t["size"].as_u64().or(t["total_size"].as_u64()).unwrap_or(0),
                    eta: t["eta"].as_i64().filter(|e| *e >= 0 && *e < 8_640_000),
                    save_path: t["content_path"].as_str().or(t["save_path"].as_str()).unwrap_or("").to_string(),
                    error: match raw {
                        "missingFiles" => Some("qBittorrent can't find this torrent's files on disk.".to_string()),
                        "error" => Some("qBittorrent reported an error for this torrent. Open qBittorrent to see why.".to_string()),
                        _ => None,
                    },
                }
            })
            .collect())
    }

    async fn action(&self, new: &str, old: &str, hash: &str) -> anyhow::Result<()> {
        let res = self
            .send(|| self.http.post(self.url(new)).form(&[("hashes", hash)]))
            .await?;
        if res.status() == StatusCode::NOT_FOUND {
            self.send(|| self.http.post(self.url(old)).form(&[("hashes", hash)]))
                .await?
                .error_for_status()?;
            return Ok(());
        }
        res.error_for_status()?;
        Ok(())
    }

    pub async fn pause(&self, hash: &str) -> anyhow::Result<()> {
        self.action("torrents/stop", "torrents/pause", hash).await
    }

    pub async fn resume(&self, hash: &str) -> anyhow::Result<()> {
        self.action("torrents/start", "torrents/resume", hash).await
    }

    pub async fn remove(&self, hash: &str, delete_files: bool) -> anyhow::Result<()> {
        let flag = if delete_files { "true" } else { "false" };
        self.send(|| {
            self.http
                .post(self.url("torrents/delete"))
                .form(&[("hashes", hash), ("deleteFiles", flag)])
        })
        .await?
        .error_for_status()?;
        Ok(())
    }
}
