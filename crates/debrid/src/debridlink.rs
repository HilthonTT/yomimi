use anyhow::{Context, bail};
use serde_json::{Value, json};
use yomimi_core::{DebridAccount, DebridFile, DebridTorrent};

const BASE: &str = "https://debrid-link.com/api/v2";
pub(crate) const SERVICE: &str = "Debrid-Link";
const PAGE: usize = 500;
const MAX_PAGES: usize = 10;

pub struct DebridLink {
    http: reqwest::Client,
    key: String,
    base: String,
}

fn error_message(code: &str) -> Option<&'static str> {
    Some(match code {
        "badToken" | "notToken" | "badSign" => return None,
        "maxTorrent" => {
            "you have too many torrents. Remove some in Downloads → Debrid and try again."
        }
        "maxData" | "maxDataHost" => "you've used up your data for now.",
        "freeServerOverload" | "serverNotAllowed" => {
            "the service is busy for free accounts. Try again later."
        }
        "notDebrid" | "hostNotValid" => "this link can't be added.",
        "torrentTooBig" => "this torrent is too big.",
        "notFreeHost" | "needPremium" => "this needs a premium account.",
        "floodDetected" => "too many requests right now. Wait a minute and try again.",
        "fileNotFound" | "notFound" => "this torrent isn't there anymore.",
        _ => return None,
    })
}

async fn data(req: reqwest::RequestBuilder) -> anyhow::Result<Value> {
    let (status, v) = crate::body(crate::send(req, SERVICE).await?, SERVICE).await?;
    if v["success"].as_bool() == Some(true) {
        return Ok(v);
    }
    let code = v["error"].as_str().unwrap_or("");
    if matches!(code, "badToken" | "notToken" | "badSign")
        || status == reqwest::StatusCode::UNAUTHORIZED
    {
        bail!("{SERVICE} rejected the API key.");
    }
    if let Some(msg) = error_message(code) {
        bail!("{SERVICE}: {msg}");
    }
    crate::check(status, v.clone(), SERVICE)?;
    bail!(
        "{SERVICE}: {}",
        if code.is_empty() {
            "request failed"
        } else {
            code
        }
    )
}

fn torrent(t: &Value) -> DebridTorrent {
    let code = t["status"].as_i64().unwrap_or(1);
    let percent = t["downloadPercent"].as_f64().unwrap_or(0.0);
    let state = match code {
        8 | 100 => "ready",
        2 | 4 => "downloading",
        _ => "queued",
    };
    let files = t["files"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|f| DebridFile {
            id: f["id"].as_str().unwrap_or("").to_string(),
            name: f["name"].as_str().unwrap_or("").to_string(),
            size: f["size"].as_u64().unwrap_or(0),
            link: f["downloadUrl"]
                .as_str()
                .filter(|_| f["downloadPercent"].as_f64().unwrap_or(0.0) >= 100.0)
                .map(str::to_string),
        })
        .collect();
    DebridTorrent {
        id: t["id"].as_str().unwrap_or("").to_string(),
        name: t["name"].as_str().unwrap_or("").to_string(),
        status: state.into(),
        progress: if state == "ready" {
            1.0
        } else {
            percent / 100.0
        },
        speed: t["downloadSpeed"].as_u64().unwrap_or(0),
        size: t["totalSize"].as_u64().unwrap_or(0),
        files,
        error: None,
    }
}

impl DebridLink {
    pub fn new(http: reqwest::Client, key: String, base: Option<&str>) -> Self {
        Self {
            http,
            key,
            base: base.unwrap_or(BASE).trim_end_matches('/').to_string(),
        }
    }

    fn req(&self, method: reqwest::Method, path: &str) -> reqwest::RequestBuilder {
        self.http
            .request(method, format!("{}{path}", self.base))
            .bearer_auth(&self.key)
    }

    pub async fn account(&self) -> anyhow::Result<DebridAccount> {
        let v = data(self.req(reqwest::Method::GET, "/account/infos")).await?;
        let u = &v["value"];
        let kind = u["accountType"].as_i64().unwrap_or(0);
        let left = u["premiumLeft"].as_i64().unwrap_or(0);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        Ok(DebridAccount {
            provider: SERVICE.into(),
            username: u["username"].as_str().unwrap_or("").into(),
            premium: kind >= 1,
            expires: (kind == 1 && left > 0).then(|| crate::date(now + left)),
        })
    }

    pub async fn add(&self, magnet: &str) -> anyhow::Result<String> {
        let v = data(
            self.req(reqwest::Method::POST, "/seedbox/add")
                .json(&json!({ "url": magnet })),
        )
        .await?;
        Ok(v["value"]["id"]
            .as_str()
            .context("Debrid-Link didn't return a torrent id")?
            .to_string())
    }

    pub async fn info(&self, id: &str) -> anyhow::Result<DebridTorrent> {
        let v = data(
            self.req(reqwest::Method::GET, "/seedbox/list")
                .query(&[("ids", id)]),
        )
        .await?;
        match v["value"].as_array().and_then(|a| a.first()) {
            Some(t) => Ok(torrent(t)),
            None => bail!("{SERVICE} doesn't have this torrent anymore."),
        }
    }

    pub async fn list(&self) -> anyhow::Result<Vec<DebridTorrent>> {
        let mut all = Vec::new();
        for page in 0..MAX_PAGES {
            let query = [("page", page.to_string()), ("perPage", PAGE.to_string())];
            let v = data(
                self.req(reqwest::Method::GET, "/seedbox/list")
                    .query(&query),
            )
            .await?;
            all.extend(v["value"].as_array().into_iter().flatten().map(torrent));
            if v["pagination"]["next"].as_i64().is_none_or(|n| n < 0) {
                break;
            }
        }
        Ok(all)
    }

    pub async fn delete(&self, id: &str) -> anyhow::Result<()> {
        data(self.req(reqwest::Method::DELETE, &format!("/seedbox/{id}/remove"))).await?;
        Ok(())
    }
}
