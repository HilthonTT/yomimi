use super::*;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const MANGA: &str = r#"
return {
  id = "test-manga",
  name = "Test Manga",
  kind = "manga",
  version = "1.0.0",
  headers = { Referer = "https://example.com/" },

  search = function(query)
    local doc = html.parse([[<div class="r"><a href="/m/1">One &amp; Only</a></div><div class="r"><a href="/m/2">Two</a></div>]])
    local results = {}
    for _, el in ipairs(doc:select(".r a")) do
      table.insert(results, { id = el:attr("href"), title = el:text() .. " " .. query })
    end
    return results
  end,

  chapters = function(id)
    local data = json.decode('[{"id":"c2","n":2},{"id":"c1","n":1.5}]')
    local out = {}
    for _, c in ipairs(data) do table.insert(out, { id = c.id, number = c.n }) end
    return out
  end,

  pages = function(chapter_id)
    return { "https://img/" .. url.encode("a b") .. ".jpg", { url = "https://img/2.jpg", headers = { ["X-Test"] = "1" } } }
  end,
}
"#;

fn ext(src: &str) -> anyhow::Result<LuaExtension> {
    LuaExtension::from_source(src, "t.lua".into(), Http::unguarded(reqwest::Client::new()))
}

#[tokio::test]
async fn manga_extension_works() {
    let e = ext(MANGA).unwrap();
    let r = MangaSource::search(&e, "q").await.unwrap();
    assert_eq!(r.len(), 2);
    assert_eq!(r[0].id, "/m/1");
    assert_eq!(r[0].title, "One & Only q");

    let ch = e.chapters("x").await.unwrap();
    assert_eq!(
        ch.iter().map(|c| c.number).collect::<Vec<_>>(),
        vec![1.5, 2.0]
    );

    let p = e.pages("c1").await.unwrap();
    assert_eq!(p[0].url, "https://img/a%20b.jpg");
    assert_eq!(
        p[0].headers.get("Referer").map(String::as_str),
        Some("https://example.com/")
    );
    assert_eq!(p[1].headers.get("X-Test").map(String::as_str), Some("1"));
}

#[tokio::test]
async fn sandbox_blocks_io() {
    let bad = MANGA.replace(
        "local results = {}",
        "local f = io.open('/etc/passwd') local results = {}",
    );
    let e = ext(&bad).unwrap();
    let err = MangaSource::search(&e, "q").await.unwrap_err().to_string();
    assert!(err.contains("io"), "{err}");

    for src in [
        "return os.execute('ls')",
        "return require('x')",
        "return load('return 1')()",
    ] {
        assert!(ext(src).is_err(), "{src} should fail");
    }
}

#[tokio::test]
async fn rejects_incomplete_extensions() {
    assert!(
        ext(r#"return { id = "x", kind = "manga", version = "1", search = function() end }"#)
            .is_err()
    );
    assert!(
        ext(r#"return { id = "bad id", kind = "anime", version = "1", episode = function() end }"#)
            .is_err()
    );
}

#[tokio::test]
async fn http_and_anime_episode() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        loop {
            let (mut s, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 2048];
            let _ = s.read(&mut buf).await;
            let body = r#"{"items":[{"name":"[Grp] Show - 05 [1080p].mkv","magnet":"magnet:?xt=urn:btih:abc","seeders":42}]}"#;
            let res = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            s.write_all(res.as_bytes()).await.unwrap();
        }
    });

    let src = format!(
        r#"
return {{
  id = "test-anime", kind = "anime", version = "0.1.0",
  episode = function(q)
    local res = http.get("http://{addr}/search?q=" .. url.encode(q.titles[1]) .. "&ep=" .. q.episode)
    assert(res.ok, "status " .. res.status)
    local out = {{}}
    for _, it in ipairs(res:json().items) do
      table.insert(out, {{ title = it.name, url = it.magnet, kind = "magnet", seeders = it.seeders, resolution = "1080" }})
    end
    return out
  end,
}}"#
    );
    let e = ext(&src).unwrap();
    let q = EpisodeQuery {
        anilist_id: 1,
        titles: vec!["Show".into()],
        episode: 5.0,
        ..Default::default()
    };
    let c = AnimeSource::episode(&e, &q).await.unwrap();
    assert_eq!(c.len(), 1);
    assert_eq!(c[0].seeders, Some(42));
    assert_eq!(c[0].kind, yomimi_core::StreamKind::Magnet);
}

#[test]
fn registry_install_and_uninstall() {
    let dir = std::env::temp_dir().join(format!("yomimi-ext-{}", std::process::id()));
    let reg = Registry::new(dir.clone(), Http::unguarded(reqwest::Client::new()));
    reg.reload().unwrap();
    let info = reg.install_source(MANGA).unwrap();
    assert_eq!(info.id, "test-manga");
    assert_eq!(reg.enabled(MediaKind::Manga).len(), 1);
    reg.set_enabled("test-manga", false);
    assert!(reg.get("test-manga").is_err());
    std::fs::write(dir.join("broken.lua"), "return 1").unwrap();
    reg.reload().unwrap();
    assert!(reg.list().iter().any(|e| e.error.is_some()));
    reg.uninstall("test-manga").unwrap();
    assert!(reg.list().iter().all(|e| e.id != "test-manga"));
    assert!(
        reg.install_source(MANGA).unwrap().enabled,
        "installed again, it starts enabled"
    );
    reg.uninstall("test-manga").unwrap();
    let outside = dir.with_extension("victim.lua");
    std::fs::write(&outside, "x").unwrap();
    let escape = format!("../{}", outside.file_stem().unwrap().to_string_lossy());
    assert!(reg.uninstall(&escape).is_err());
    assert!(outside.exists());
    std::fs::remove_file(&outside).unwrap();
    assert!(
        reg.install_source(include_str!("../../../extensions/template-manga.lua"))
            .is_err()
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn bundled_templates_load() {
    for src in [
        include_str!("../../../extensions/template-manga.lua"),
        include_str!("../../../extensions/template-novel.lua"),
        include_str!("../../../extensions/template-anime.lua"),
        include_str!("../../../scripts/demo-source/demo-manga.lua"),
        include_str!("../../../scripts/demo-source/demo-novel.lua"),
        include_str!("../../../scripts/demo-source/demo-anime.lua"),
    ] {
        ext(src).unwrap();
    }
    let index: Vec<yomimi_core::RepoExtension> =
        serde_json::from_str(include_str!("../../../extensions/index.example.json")).unwrap();
    assert_eq!(index.len(), 3);
}

#[tokio::test]
async fn runaway_scripts_are_stopped() {
    assert!(ext("while true do end").is_err());
    assert!(ext("while true do pcall(function() while true do end end) end").is_err());
    assert!(ext("while true do pcall(function() while true do pcall(function() while true do end end) end end) end").is_err());
    assert!(ext("while true do coroutine.resume(coroutine.create(function() while true do pcall(function() while true do end end) end end)) end").is_err());

    let looping = MANGA.replace("local results = {}", "while true do end local results = {}");
    let e = ext(&looping).unwrap();
    let err = MangaSource::search(&e, "q").await.unwrap_err().to_string();
    assert!(err.contains("too long"), "{err}");

    let in_coroutine = MANGA.replace(
        "local results = {}",
        "coroutine.wrap(function() while true do end end)() local results = {}",
    );
    let e = ext(&in_coroutine).unwrap();
    let err = MangaSource::search(&e, "q").await.unwrap_err().to_string();
    assert!(err.contains("too long"), "{err}");

    assert_eq!(
        MangaSource::search(&ext(MANGA).unwrap(), "q")
            .await
            .unwrap()
            .len(),
        2
    );
}

#[tokio::test]
async fn resolves_links_for_its_hosts() {
    let linked = MANGA.replace(
        "  search = function",
        r#"  hosts = { "www.Example.com" },
  resolve_url = function(link)
    local id = link:match("/m/(%d+)")
    if not id then return nil end
    return { id = "/m/" .. id, title = "Series " .. id, chapter = link:match("/c/(%w+)") }
  end,

  search = function"#,
    );
    let e = ext(&linked).unwrap();
    let parse = |s: &str| url::Url::parse(s).unwrap();
    assert!(e.handles(&parse("https://example.com/m/1")));
    assert!(e.handles(&parse("https://cdn.example.com/m/1")));
    assert!(!e.handles(&parse("https://notexample.com/m/1")));

    let found = e
        .resolve_url("https://example.com/m/7/c/x9")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(found.id, "/m/7");
    assert_eq!(found.title, "Series 7");
    assert_eq!(found.chapter.as_deref(), Some("x9"));
    assert_eq!(
        e.resolve_url("https://example.com/about").await.unwrap(),
        None
    );

    let plain = ext(MANGA).unwrap();
    assert!(!plain.handles(&parse("https://example.com/m/1")));
}

#[tokio::test]
async fn resolve_url_needs_hosts() {
    let bad = MANGA.replace(
        "  search = function",
        "  resolve_url = function(link) return nil end,\n  search = function",
    );
    let err = ext(&bad).err().unwrap().to_string();
    assert!(err.contains("hosts"), "{err}");
}

#[tokio::test]
async fn table_rows_keep_their_cells() {
    let src = MANGA.replace(
        "  chapters = function(id)\n",
        r#"  chapters = function(id)
    local doc = html.parse([[<table><tr data-id="c7"><td><a href="/c/7">Ch 7</a></td><td>x</td></tr></table>]])
    local out = {}
    for _, row in ipairs(doc:select("tr")) do
      local cells = row:select("td")
      table.insert(out, { id = row:attr("data-id") .. ":" .. #cells .. ":" .. row:select_one("a"):attr("href"), number = 7 })
    end
    if true then return out end
"#,
    );
    let e = ext(&src).unwrap();
    let ch = e.chapters("x").await.unwrap();
    assert_eq!(ch[0].id, "c7:2:/c/7");
}

#[tokio::test]
async fn guarded_extensions_cannot_reach_this_computer() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let http = Http::guarded(reqwest::Client::builder(), None).unwrap();
    for target in [
        format!("http://127.0.0.1:{port}/"),
        format!("http://localhost:{port}/"),
        format!("http://[::1]:{port}/"),
    ] {
        let src = format!(
            r#"return {{ id = "probe", kind = "manga", version = "1",
              search = function(q) http.get("{target}") return {{}} end,
              chapters = function() return {{}} end, pages = function() return {{}} end }}"#
        );
        let e = LuaExtension::from_source(&src, "t.lua".into(), http.clone()).unwrap();
        let err = MangaSource::search(&e, "q").await.unwrap_err().to_string();
        assert!(
            err.contains("can't connect to this computer"),
            "{target}: {err}"
        );
    }
}

#[tokio::test]
async fn links_from_extensions_are_checked() {
    let src = r#"return { id = "links", kind = "anime", version = "1",
      episode = function(q) return {
        { title = "ok", url = "https://1.1.1.1/a.mkv", kind = "direct" },
        { title = "magnet", url = "magnet:?xt=urn:btih:abc", kind = "magnet" },
        { title = "local", url = "http://127.0.0.1:8080/api", kind = "direct" },
        { title = "localhost", url = "http://localhost/x", kind = "torrent" },
        { title = "file", url = "file:///etc/passwd", kind = "direct" },
        { title = "fake magnet", url = "magnet:?xt=urn:btih:abc", kind = "direct" },
        { title = "option", url = "--sout=x", kind = "direct" },
      } end }"#;
    let q = EpisodeQuery {
        anilist_id: 1,
        titles: vec!["x".into()],
        episode: 1.0,
        ..Default::default()
    };

    let guarded = Http::guarded(reqwest::Client::builder(), None).unwrap();
    let e = LuaExtension::from_source(src, "t.lua".into(), guarded.clone()).unwrap();
    let titles: Vec<String> = AnimeSource::episode(&e, &q)
        .await
        .unwrap()
        .into_iter()
        .map(|c| c.title)
        .collect();
    assert_eq!(titles, ["ok", "magnet"]);

    // Unguarded (local development) still allows local addresses, but never other schemes.
    let e = ext(src).unwrap();
    let titles: Vec<String> = AnimeSource::episode(&e, &q)
        .await
        .unwrap()
        .into_iter()
        .map(|c| c.title)
        .collect();
    assert_eq!(titles, ["ok", "magnet", "local", "localhost"]);

    let pages = r#"return { id = "pages", kind = "manga", version = "1",
      search = function() return {} end, chapters = function() return {} end,
      pages = function() return { "https://1.1.1.1/1.jpg", "http://192.168.1.1/2.jpg" } end }"#;
    let e = LuaExtension::from_source(pages, "t.lua".into(), guarded).unwrap();
    let err = e.pages("c").await.unwrap_err().to_string();
    assert!(err.contains("won't open"), "{err}");
}

#[tokio::test]
async fn novel_extensions_return_text() {
    let src = r#"return { id = "novel", kind = "manga", version = "1", headers = { Referer = "https://example.com/" },
      search = function() return {} end, chapters = function() return {} end,
      text = function(id)
        if id == "plain" then return "<p>Hi</p>" end
        if id == "full" then return { html = "<p>Hi</p>", url = "https://example.com/c/1" } end
        if id == "empty" then return "  " end
      end }"#;
    let e = LuaExtension::from_source(
        src,
        "t.lua".into(),
        Http::guarded(reqwest::Client::builder(), None).unwrap(),
    )
    .unwrap();
    assert!(e.is_novel());
    assert_eq!(
        e.text("plain").await.unwrap(),
        ChapterText {
            html: "<p>Hi</p>".into(),
            url: None
        }
    );
    assert_eq!(
        e.text("full").await.unwrap().url.as_deref(),
        Some("https://example.com/c/1")
    );
    for id in ["empty", "nothing"] {
        assert!(
            e.text(id)
                .await
                .unwrap_err()
                .to_string()
                .contains("no text"),
            "{id}"
        );
    }
    assert!(e.pages("plain").await.is_err());
    let images = e
        .text_images(vec![
            "https://1.1.1.1/a.png".into(),
            "http://192.168.1.1/b.png".into(),
        ])
        .await;
    assert_eq!(
        images[0].as_ref().unwrap().headers["Referer"],
        "https://example.com/"
    );
    assert!(
        images[1].is_none(),
        "images on the local network are left out"
    );

    let manga = ext(MANGA).unwrap();
    assert!(!manga.is_novel());
    assert!(manga.text("c1").await.is_err());
}
