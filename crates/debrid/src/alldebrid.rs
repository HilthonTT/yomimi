use anyhow::{Context, bail};
use serde_json::Value;
use yomimi_core::{DebridAccount, DebridFile, DebridTorrent};

const BASE: &str = "https://api.alldebrid.com";
pub(crate) const SERVICE: &str = "AllDebrid";
const AGENT: (&str, &str) = ("agent", "yomimi");

pub struct AllDebrid {
    http: reqwest::Client,
    key: String,
    base: String,
}

async fn data(req: reqwest::RequestBuilder) -> anyhow::Result<Value> {
    let v = crate::json(crate::send(req, SERVICE).await?, SERVICE).await?;
    if v["status"].as_str() != Some("success") {
        let msg = v["error"]["message"].as_str().unwrap_or("request failed");
        if v["error"]["code"]
            .as_str()
            .is_some_and(|c| c.starts_with("AUTH_"))
        {
            bail!("{SERVICE} rejected the API key.");
        }
        bail!("{SERVICE}: {msg}");
    }
    Ok(v["data"].clone())
}

fn flatten(entries: &Value, prefix: &str, out: &mut Vec<DebridFile>) {
    for e in entries.as_array().into_iter().flatten() {
        let name = e["n"].as_str().unwrap_or("");
        let path = if prefix.is_empty() {
            name.to_string()
        } else {
            format!("{prefix}/{name}")
        };
        if e["e"].is_array() {
            flatten(&e["e"], &path, out);
        } else {
            out.push(DebridFile {
                id: out.len().to_string(),
                name: path,
                size: e["s"].as_u64().unwrap_or(0),
                link: e["l"].as_str().map(str::to_string),
            });
        }
    }
}

fn torrent(m: &Value, files: Vec<DebridFile>) -> DebridTorrent {
    let code = m["statusCode"].as_i64().unwrap_or(0);
    let status = match code {
        4 => "ready",
        1..=3 => "downloading",
        0 => "queued",
        _ => "error",
    };
    let size = m["size"].as_u64().unwrap_or(0);
    let downloaded = m["downloaded"].as_u64().unwrap_or(0);
    DebridTorrent {
        id: m["id"].as_i64().map(|i| i.to_string()).unwrap_or_default(),
        name: m["filename"].as_str().unwrap_or("").to_string(),
        status: status.into(),
        progress: if code == 4 {
            1.0
        } else if size > 0 {
            downloaded as f64 / size as f64
        } else {
            0.0
        },
        speed: m["downloadSpeed"].as_u64().unwrap_or(0),
        size,
        files,
        error: (status == "error").then(|| m["status"].as_str().unwrap_or("failed").to_string()),
    }
}

impl AllDebrid {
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
            .query(&[AGENT])
            .bearer_auth(&self.key)
    }

    fn post(&self, path: &str) -> reqwest::RequestBuilder {
        self.http
            .post(format!("{}{path}", self.base))
            .query(&[AGENT])
            .bearer_auth(&self.key)
    }

    pub async fn account(&self) -> anyhow::Result<DebridAccount> {
        let v = data(self.get("/v4/user")).await?;
        let u = &v["user"];
        Ok(DebridAccount {
            provider: SERVICE.into(),
            username: u["username"].as_str().unwrap_or("").into(),
            premium: u["isPremium"].as_bool().unwrap_or(false),
            expires: u["premiumUntil"]
                .as_i64()
                .filter(|t| *t > 0)
                .map(crate::date),
        })
    }

    pub async fn add(&self, magnet: &str) -> anyhow::Result<String> {
        let v = data(
            self.post("/v4/magnet/upload")
                .form(&[("magnets[]", magnet)]),
        )
        .await?;
        let m = &v["magnets"][0];
        if let Some(e) = m["error"]["message"].as_str() {
            bail!("{SERVICE}: {e}");
        }
        m["id"]
            .as_i64()
            .map(|i| i.to_string())
            .context("AllDebrid didn't return a magnet id")
    }

    async fn files(&self, id: &str) -> anyhow::Result<Vec<DebridFile>> {
        let v = data(self.post("/v4/magnet/files").form(&[("id[]", id)])).await?;
        let mut out = vec![];
        flatten(&v["magnets"][0]["files"], "", &mut out);
        Ok(out)
    }

    pub async fn info(&self, id: &str) -> anyhow::Result<DebridTorrent> {
        let v = data(self.get("/v4.1/magnet/status").query(&[("id", id)])).await?;
        let m = if v["magnets"].is_array() {
            v["magnets"][0].clone()
        } else {
            v["magnets"].clone()
        };
        let files = if m["statusCode"].as_i64() == Some(4) {
            self.files(id).await?
        } else {
            vec![]
        };
        Ok(torrent(&m, files))
    }

    pub async fn list(&self) -> anyhow::Result<Vec<DebridTorrent>> {
        let v = data(self.get("/v4.1/magnet/status")).await?;
        Ok(v["magnets"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|m| torrent(m, vec![]))
            .collect())
    }

    pub async fn unlock(&self, link: &str) -> anyhow::Result<String> {
        if link.is_empty() {
            bail!("{SERVICE} hasn't finished this file yet.");
        }
        let v = data(self.get("/v4/link/unlock").query(&[("link", link)])).await?;
        Ok(v["link"]
            .as_str()
            .context("AllDebrid didn't return a link")?
            .to_string())
    }

    pub async fn delete(&self, id: &str) -> anyhow::Result<()> {
        data(self.get("/v4/magnet/delete").query(&[("id", id)])).await?;
        Ok(())
    }
}
