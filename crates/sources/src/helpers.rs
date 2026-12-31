//! The only functions extensions can call: http, html, json, url, log.

use std::collections::BTreeMap;
use std::time::Duration;

use mlua::{Lua, LuaSerdeExt, MetaMethod, Table, UserData, UserDataMethods, Value};
use scraper::{ElementRef, Html, Selector};

use crate::net::Http;

const HTTP_TIMEOUT: Duration = Duration::from_secs(20);
const MAX_BODY: usize = 16 * 1024 * 1024;

pub fn install(lua: &Lua, http: Http) -> mlua::Result<()> {
    let g = lua.globals();

    let http_t = lua.create_table()?;
    let client = http.clone();
    http_t.set(
        "get",
        lua.create_async_function(move |_, (url, opts): (String, Option<Table>)| {
            let client = client.clone();
            async move { request(client, "GET", url, None, opts).await }
        })?,
    )?;
    let client = http.clone();
    http_t.set(
        "post",
        lua.create_async_function(
            move |lua, (url, body, opts): (String, Value, Option<Table>)| {
                let client = client.clone();
                async move {
                    let body = match body {
                        Value::Nil => None,
                        Value::String(s) => Some(Body::Raw(s.to_str()?.to_string())),
                        Value::Table(t) => Some(Body::Json(lua.from_value(Value::Table(t))?)),
                        _ => {
                            return Err(mlua::Error::runtime(
                                "http.post body must be a string or table",
                            ));
                        }
                    };
                    request(client, "POST", url, body, opts).await
                }
            },
        )?,
    )?;
    g.set("http", http_t)?;

    let html = lua.create_table()?;
    html.set(
        "parse",
        lua.create_function(|_, s: String| Ok(Document(s)))?,
    )?;
    g.set("html", html)?;

    let json = lua.create_table()?;
    json.set(
        "decode",
        lua.create_function(|lua, s: String| {
            let v: serde_json::Value = serde_json::from_str(&s).map_err(mlua::Error::external)?;
            lua.to_value(&v)
        })?,
    )?;
    json.set(
        "encode",
        lua.create_function(|lua, v: Value| {
            let v: serde_json::Value = lua.from_value(v)?;
            serde_json::to_string(&v).map_err(mlua::Error::external)
        })?,
    )?;
    g.set("json", json)?;

    let url_t = lua.create_table()?;
    url_t.set(
        "encode",
        lua.create_function(|_, s: String| {
            Ok(url::form_urlencoded::byte_serialize(s.as_bytes())
                .collect::<String>()
                .replace('+', "%20"))
        })?,
    )?;
    url_t.set(
        "join",
        lua.create_function(|_, (base, rel): (String, String)| {
            let base = url::Url::parse(&base).map_err(mlua::Error::external)?;
            Ok(base.join(&rel).map_err(mlua::Error::external)?.to_string())
        })?,
    )?;
    g.set("url", url_t)?;

    let log = lua.create_function(|_, msg: String| {
        tracing::info!(target: "extension", "{msg}");
        Ok(())
    })?;
    g.set("print", log.clone())?;
    g.set("log", log)?;
    Ok(())
}

enum Body {
    Raw(String),
    Json(serde_json::Value),
}

async fn request(
    http: Http,
    method: &str,
    url: String,
    body: Option<Body>,
    opts: Option<Table>,
) -> mlua::Result<Response> {
    let parsed = url::Url::parse(&url).map_err(mlua::Error::external)?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err(mlua::Error::runtime("only http and https URLs are allowed"));
    }
    http.check(&parsed).map_err(mlua::Error::runtime)?;
    let client = &http.client;
    let mut req = match method {
        "POST" => client.post(parsed),
        _ => client.get(parsed),
    }
    .timeout(HTTP_TIMEOUT);
    if let Some(opts) = &opts
        && let Some(h) = opts.get::<Option<BTreeMap<String, String>>>("headers")?
    {
        for (k, v) in h {
            req = req.header(k, v);
        }
    }
    if let Some(opts) = &opts
        && let Some(form) = opts.get::<Option<BTreeMap<String, String>>>("form")?
    {
        req = req.form(&form);
    }
    req = match body {
        Some(Body::Raw(s)) => req.body(s),
        Some(Body::Json(v)) => req.json(&v),
        None => req,
    };
    let mut res = req.send().await.map_err(mlua::Error::external)?;
    let status = res.status().as_u16();
    let headers = res
        .headers()
        .iter()
        .filter_map(|(k, v)| Some((k.as_str().to_string(), v.to_str().ok()?.to_string())))
        .collect();
    let final_url = res.url().to_string();
    let too_large = || mlua::Error::runtime("response body too large");
    if res.content_length().is_some_and(|n| n > MAX_BODY as u64) {
        return Err(too_large());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = res.chunk().await.map_err(mlua::Error::external)? {
        if bytes.len() + chunk.len() > MAX_BODY {
            return Err(too_large());
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(Response {
        status,
        url: final_url,
        headers,
        body: String::from_utf8_lossy(&bytes).into_owned(),
    })
}

pub struct Response {
    status: u16,
    url: String,
    headers: BTreeMap<String, String>,
    body: String,
}

impl UserData for Response {
    fn add_fields<F: mlua::UserDataFields<Self>>(f: &mut F) {
        f.add_field_method_get("status", |_, r| Ok(r.status));
        f.add_field_method_get("url", |_, r| Ok(r.url.clone()));
        f.add_field_method_get("body", |_, r| Ok(r.body.clone()));
        f.add_field_method_get("ok", |_, r| Ok((200..300).contains(&r.status)));
    }

    fn add_methods<M: UserDataMethods<Self>>(m: &mut M) {
        m.add_method("text", |_, r, ()| Ok(r.body.clone()));
        m.add_method("header", |_, r, name: String| {
            Ok(r.headers.get(&name.to_ascii_lowercase()).cloned())
        });
        m.add_method("json", |lua, r, ()| {
            let v: serde_json::Value =
                serde_json::from_str(&r.body).map_err(mlua::Error::external)?;
            lua.to_value(&v)
        });
        m.add_method("select", |_, r, css: String| {
            select(&Html::parse_document(&r.body), &css)
        });
        m.add_method("select_one", |_, r, css: String| {
            Ok(select(&Html::parse_document(&r.body), &css)?
                .into_iter()
                .next())
        });
        m.add_meta_method(MetaMethod::ToString, |_, r, ()| Ok(r.body.clone()));
    }
}

pub struct Document(String);

impl UserData for Document {
    fn add_methods<M: UserDataMethods<Self>>(m: &mut M) {
        m.add_method("select", |_, d, css: String| {
            select(&Html::parse_document(&d.0), &css)
        });
        m.add_method("select_one", |_, d, css: String| {
            Ok(select(&Html::parse_document(&d.0), &css)?
                .into_iter()
                .next())
        });
        m.add_method("text", |_, d, ()| {
            Ok(text_of(Html::parse_document(&d.0).root_element()))
        });
    }
}

/// An element is kept as its outer HTML so it stays `Send`; methods re-parse it.
#[derive(Clone)]
pub struct Element(String);

impl Element {
    fn tag(&self) -> String {
        self.0
            .trim_start()
            .strip_prefix('<')
            .map(|r| {
                r.chars()
                    .take_while(|c| !c.is_whitespace() && !matches!(c, '/' | '>'))
                    .collect::<String>()
                    .to_ascii_lowercase()
            })
            .unwrap_or_default()
    }

    fn parse(&self) -> Html {
        let html = &self.0;
        let tag = self.tag();
        // A fragment can't have these.
        if matches!(tag.as_str(), "html" | "head" | "body") {
            return Html::parse_document(html);
        }
        Html::parse_fragment(&match tag.as_str() {
            "tr" => format!("<table><tbody>{html}</tbody></table>"),
            "td" | "th" => format!("<table><tbody><tr>{html}</tr></tbody></table>"),
            "tbody" | "thead" | "tfoot" | "caption" | "colgroup" => {
                format!("<table>{html}</table>")
            }
            "col" => format!("<table><colgroup>{html}</colgroup></table>"),
            _ => html.clone(),
        })
    }

    fn with<R>(&self, f: impl FnOnce(ElementRef) -> R) -> Option<R> {
        let frag = self.parse();
        let tag = self.tag();
        let el = frag
            .root_element()
            .descendants()
            .filter_map(ElementRef::wrap)
            .find(|e| e.value().name() == tag)?;
        Some(f(el))
    }
}

impl UserData for Element {
    fn add_methods<M: UserDataMethods<Self>>(m: &mut M) {
        m.add_method("text", |_, e, ()| Ok(e.with(text_of).unwrap_or_default()));
        m.add_method("attr", |_, e, name: String| {
            Ok(e.with(|el| el.value().attr(&name).map(String::from))
                .flatten())
        });
        m.add_method("html", |_, e, ()| Ok(e.0.clone()));
        m.add_method("inner_html", |_, e, ()| {
            Ok(e.with(|el| el.inner_html()).unwrap_or_default())
        });
        m.add_method("select", |_, e, css: String| select(&e.parse(), &css));
        m.add_method("select_one", |_, e, css: String| {
            Ok(select(&e.parse(), &css)?.into_iter().next())
        });
        m.add_meta_method(MetaMethod::ToString, |_, e, ()| Ok(e.0.clone()));
    }
}

fn select(doc: &Html, css: &str) -> mlua::Result<Vec<Element>> {
    let sel = Selector::parse(css)
        .map_err(|e| mlua::Error::runtime(format!("bad selector {css:?}: {e}")))?;
    Ok(doc.select(&sel).map(|el| Element(el.html())).collect())
}

fn text_of(el: ElementRef) -> String {
    el.text()
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_custom_elements_and_the_body() {
        let doc = Html::parse_document(
            r#"<body class="dark"><chapter-list data-id="7">One <b>two</b></chapter-list></body>"#,
        );
        let one = |css: &str| select(&doc, css).unwrap().remove(0);
        let list = one("chapter-list");
        assert_eq!(list.with(text_of).as_deref(), Some("One two"));
        let id = list.with(|e| e.value().attr("data-id").map(String::from));
        assert_eq!(id.flatten().as_deref(), Some("7"));
        let body = one("body");
        assert_eq!(body.with(text_of).as_deref(), Some("One two"));
        let class = body.with(|e| e.value().attr("class").map(String::from));
        assert_eq!(class.flatten().as_deref(), Some("dark"));
    }
}
