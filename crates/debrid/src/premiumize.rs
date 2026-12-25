use std::collections::HashSet;

use anyhow::{Context, bail};
use serde_json::Value;
use yomimi_core::{DebridAccount, DebridFile, DebridTorrent};

const BASE: &str = "https://www.premiumize.me/api";
pub(crate) const SERVICE: &str = "Premiumize";
const MAX_DEPTH: usize = 4;

pub struct Premiumize {
    http: reqwest::Client,
    key: String,
    base: String,
}

async fn data(req: reqwest::RequestBuilder) -> anyhow::Result<Value> {
    let v = crate::json(crate::send(req, SERVICE).await?, SERVICE).await?;
    if v["status"].as_str() != Some("success") {
        if v["code"].as_str() == Some("authentication_failed") {
            bail!("{SERVICE} rejected the API key.");
        }
        bail!(
            "{SERVICE}: {}",
            v["message"].as_str().unwrap_or("request failed")
        );
    }
    Ok(v)
}

fn status(s: &str) -> &'static str {
    match s {
        "finished" | "seeding" => "ready",
        "running" => "downloading",
        "error" | "deleted" | "banned" | "timeout" => "error",
        _ => "queued",
    }
}

fn transfer(t: &Value, files: Vec<DebridFile>) -> DebridTorrent {
    let raw = t["status"].as_str().unwrap_or("");
    let state = status(raw);
    let message = t["message"].as_str().filter(|m| !m.is_empty());
    DebridTorrent {
        id: t["id"].as_str().unwrap_or("").to_string(),
        name: t["name"].as_str().unwrap_or("").to_string(),
        status: state.into(),
        progress: if state == "ready" {
            1.0
        } else {
            t["progress"].as_f64().unwrap_or(0.0)
        },
        speed: 0,
        size: files.iter().map(|f| f.size).sum(),
        files,
        error: (state == "error").then(|| message.unwrap_or("the transfer failed").to_string()),
    }
}

fn file(v: &Value, prefix: &str) -> DebridFile {
    let name = v["name"].as_str().unwrap_or("");
    DebridFile {
        id: v["id"].as_str().unwrap_or("").to_string(),
        name: if prefix.is_empty() {
            name.to_string()
        } else {
            format!("{prefix}/{name}")
        },
        size: v["size"].as_u64().unwrap_or(0),
        link: v["link"].as_str().map(str::to_string),
    }
}

impl Premiumize {
    pub fn new(http: reqwest::Client, key: String, base: Option<&str>) -> Self {
        Self {
            http,
            key,
            base: base.unwrap_or(BASE).trim_end_matches('/').to_string(),
        }
    }

    fn get(&self, path: &str) -> reqwest::RequestBuilder {
        self.http
            .get(format!("{}{path}", self.base))
            .bearer_auth(&self.key)
    }

    fn post(&self, path: &str) -> reqwest::RequestBuilder {
        self.http
            .post(format!("{}{path}", self.base))
            .bearer_auth(&self.key)
    }

    pub async fn account(&self) -> anyhow::Result<DebridAccount> {
        let v = data(self.get("/account/info")).await?;
        let until = v["premium_until"].as_i64().filter(|t| *t > 0);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        Ok(DebridAccount {
            provider: SERVICE.into(),
            username: v["customer_id"]
                .as_str()
                .map(str::to_string)
                .or(v["customer_id"].as_i64().map(|i| i.to_string()))
                .unwrap_or_default(),
            premium: until.is_some_and(|t| t > now),
            expires: until.map(crate::date),
        })
    }

    pub async fn add(&self, magnet: &str) -> anyhow::Result<String> {
        let v = data(self.post("/transfer/create").form(&[("src", magnet)])).await?;
        Ok(v["id"]
            .as_str()
            .context("Premiumize didn't return a transfer id")?
            .to_string())
    }

    async fn transfers(&self) -> anyhow::Result<Vec<Value>> {
        let v = data(self.get("/transfer/list")).await?;
        Ok(v["transfers"].as_array().cloned().unwrap_or_default())
    }

    async fn folder(
        &self,
        id: &str,
        prefix: &str,
        depth: usize,
        out: &mut Vec<DebridFile>,
    ) -> anyhow::Result<()> {
        let v = data(self.get("/folder/list").query(&[("id", id)])).await?;
        for item in v["content"].as_array().into_iter().flatten() {
            if item["type"].as_str() == Some("folder") {
                if depth < MAX_DEPTH {
                    let name = item["name"].as_str().unwrap_or("");
                    let path = if prefix.is_empty() {
                        name.to_string()
                    } else {
                        format!("{prefix}/{name}")
                    };
                    Box::pin(self.folder(item["id"].as_str().unwrap_or(""), &path, depth + 1, out))
                        .await?;
                }
            } else {
                out.push(file(item, prefix));
            }
        }
        Ok(())
    }

    async fn files(&self, t: &Value) -> anyhow::Result<Vec<DebridFile>> {
        if let Some(id) = t["file_id"].as_str() {
            let v = data(self.get("/item/details").query(&[("id", id)])).await?;
            return Ok(vec![file(&v, "")]);
        }
        let mut out = vec![];
        if let Some(id) = t["folder_id"].as_str() {
            self.folder(id, "", 0, &mut out).await?;
        }
        Ok(out)
    }

    pub async fn info(&self, id: &str) -> anyhow::Result<DebridTorrent> {
        let all = self.transfers().await?;
        let Some(t) = all.iter().find(|t| t["id"].as_str() == Some(id)) else {
            bail!("{SERVICE} doesn't have this transfer anymore.")
        };
        let files = if status(t["status"].as_str().unwrap_or("")) == "ready" {
            self.files(t).await?
        } else {
            vec![]
        };
        Ok(transfer(t, files))
    }

    pub async fn list(&self) -> anyhow::Result<Vec<DebridTorrent>> {
        Ok(self
            .transfers()
            .await?
            .iter()
            .map(|t| transfer(t, vec![]))
            .collect())
    }

    pub async fn cached(&self, magnets: &[String]) -> anyhow::Result<HashSet<String>> {
        if magnets.is_empty() {
            return Ok(HashSet::new());
        }
        let form: Vec<(&str, &str)> = magnets.iter().map(|m| ("items[]", m.as_str())).collect();
        let v = data(self.post("/cache/check").form(&form)).await?;
        let hits = v["response"].as_array().cloned().unwrap_or_default();
        Ok(magnets
            .iter()
            .zip(hits)
            .filter(|(_, hit)| hit.as_bool() == Some(true))
            .map(|(m, _)| m.clone())
            .collect())
    }

    pub async fn delete(&self, id: &str) -> anyhow::Result<()> {
        data(self.post("/transfer/delete").form(&[("id", id)])).await?;
        Ok(())
    }
}
