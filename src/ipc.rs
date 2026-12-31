//! Typed wrappers around Tauri's `invoke()` and the media server.

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::json;
use wasm_bindgen::prelude::*;
use yomimi_core::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "core"], catch)]
    async fn invoke(cmd: &str, args: JsValue) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "event"], catch)]
    async fn listen(event: &str, handler: &Closure<dyn FnMut(JsValue)>)
    -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "event"], js_name = listen, catch)]
    async fn listen_fn(event: &str, handler: &js_sys::Function) -> Result<JsValue, JsValue>;
}

#[wasm_bindgen(module = "/src/js/glue.js")]
extern "C" {
    #[wasm_bindgen(js_name = fetchJson, catch)]
    async fn fetch_json_js(url: &str) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_name = preloadImage)]
    pub fn preload_image(url: &str);
    #[wasm_bindgen(js_name = downloadDataUrl)]
    pub fn download_data_url(url: &str, name: &str);
    #[wasm_bindgen(js_name = isMac)]
    pub fn is_mac() -> bool;
    #[wasm_bindgen(js_name = isTauri)]
    pub fn is_tauri() -> bool;
    #[wasm_bindgen(js_name = webInvoke, catch)]
    async fn web_invoke(cmd: &str, args: JsValue) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_name = webListen)]
    fn web_listen(name: &str, cb: &Closure<dyn FnMut(JsValue)>);
    #[wasm_bindgen(js_name = webListen)]
    fn web_listen_fn(name: &str, cb: &js_sys::Function);
    #[wasm_bindgen(js_name = webUnlisten)]
    fn web_unlisten(name: &str, cb: &js_sys::Function);
    #[wasm_bindgen(js_name = webFullscreen)]
    async fn web_fullscreen(on: bool);
}

fn js_err(e: JsValue) -> String {
    e.as_string()
        .or_else(|| {
            js_sys::Reflect::get(&e, &"message".into())
                .ok()
                .and_then(|m| m.as_string())
        })
        .unwrap_or_else(|| format!("{e:?}"))
}

pub async fn call<A: Serialize, R: DeserializeOwned>(cmd: &str, args: &A) -> Result<R, String> {
    let ser = serde_wasm_bindgen::Serializer::json_compatible();
    let args = args.serialize(&ser).map_err(|e| e.to_string())?;
    let out = if is_tauri() {
        invoke(cmd, args).await
    } else {
        web_invoke(cmd, args).await
    }
    .map_err(js_err)?;
    serde_wasm_bindgen::from_value(out).map_err(|e| e.to_string())
}

async fn call0<R: DeserializeOwned>(cmd: &str) -> Result<R, String> {
    call(cmd, &json!({})).await
}

pub async fn fetch_json<R: DeserializeOwned>(url: &str) -> Result<R, String> {
    let v = fetch_json_js(url).await.map_err(js_err)?;
    serde_wasm_bindgen::from_value(v).map_err(|e| e.to_string())
}

/// Subscribes for the app's lifetime.
pub fn on_event(name: &'static str, f: impl Fn(JsValue) + 'static) {
    let cb = Closure::<dyn FnMut(JsValue)>::new(move |ev: JsValue| {
        let payload = js_sys::Reflect::get(&ev, &"payload".into()).unwrap_or(JsValue::NULL);
        f(payload)
    });
    if !is_tauri() {
        web_listen(name, &cb);
        cb.forget();
        return;
    }
    wasm_bindgen_futures::spawn_local(async move {
        let _ = listen(name, &cb).await;
        cb.forget();
    });
}

pub fn on_event_scoped(name: &'static str, f: impl Fn(JsValue) + 'static) {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;
    let cb = Closure::<dyn FnMut(JsValue)>::new(move |ev: JsValue| {
        let payload = js_sys::Reflect::get(&ev, &"payload".into()).unwrap_or(JsValue::NULL);
        f(payload)
    });
    let func: js_sys::Function = cb.as_ref().unchecked_ref::<js_sys::Function>().clone();
    let holder = Rc::new(RefCell::new(Some(cb)));
    let unlisten = Rc::new(RefCell::new(None::<js_sys::Function>));
    let done = Rc::new(Cell::new(false));
    if is_tauri() {
        let (holder, unlisten, done, func) =
            (holder.clone(), unlisten.clone(), done.clone(), func.clone());
        wasm_bindgen_futures::spawn_local(async move {
            let res = listen_fn(name, &func).await;
            match res {
                Ok(u) => {
                    let u: js_sys::Function = u.unchecked_into();
                    if done.get() {
                        let _ = u.call0(&JsValue::NULL);
                        holder.borrow_mut().take();
                    } else {
                        *unlisten.borrow_mut() = Some(u);
                    }
                }
                Err(_) if done.get() => {
                    holder.borrow_mut().take();
                }
                Err(_) => {}
            }
        });
    } else {
        web_listen_fn(name, &func);
    }
    let state = leptos::prelude::StoredValue::new_local((holder, unlisten, done, func));
    leptos::prelude::on_cleanup(move || {
        let Some((holder, unlisten, done, func)) = leptos::prelude::GetValue::try_get_value(&state)
        else {
            return;
        };
        done.set(true);
        if !is_tauri() {
            web_unlisten(name, &func);
            holder.borrow_mut().take();
        } else if let Some(u) = unlisten.borrow_mut().take() {
            let _ = u.call0(&JsValue::NULL);
            holder.borrow_mut().take();
        }
    });
}

// ---- AniList -----------------------------------------------------------------

pub async fn browse(
    kind: MediaKind,
    browse: Browse,
    page: u32,
) -> Result<Vec<MediaSummary>, String> {
    call(
        "browse",
        &json!({ "kind": kind, "browse": browse, "page": page }),
    )
    .await
}

pub async fn search_media(
    kind: MediaKind,
    query: &str,
    page: u32,
) -> Result<Vec<MediaSummary>, String> {
    call(
        "search_media",
        &json!({ "kind": kind, "query": query, "page": page }),
    )
    .await
}

pub async fn media_details(id: i64) -> Result<MediaDetails, String> {
    call("media_details", &json!({ "id": id })).await
}

pub async fn palette_search(query: &str) -> Result<PaletteResults, String> {
    call("palette_search", &json!({ "query": query })).await
}

// ---- library -----------------------------------------------------------------

pub async fn get_library(kind: Option<MediaKind>) -> Result<Vec<LibraryEntry>, String> {
    call("get_library", &json!({ "kind": kind })).await
}

pub async fn set_status(
    media_id: i64,
    status: ListStatus,
    score: Option<f64>,
) -> Result<LibraryEntry, String> {
    call(
        "set_status",
        &json!({ "media_id": media_id, "status": status, "score": score }),
    )
    .await
}

pub async fn set_progress(media_id: i64, progress: f64) -> Result<LibraryEntry, String> {
    call(
        "set_progress",
        &json!({ "media_id": media_id, "progress": progress }),
    )
    .await
}

pub async fn remove_entry(media_id: i64) -> Result<(), String> {
    call("remove_entry", &json!({ "media_id": media_id })).await
}

// ---- anime / player ------------------------------------------------------------

pub async fn find_streams(media_id: i64, episode: f64) -> Result<Vec<StreamResults>, String> {
    call(
        "find_streams",
        &json!({ "media_id": media_id, "episode": episode }),
    )
    .await
}

pub async fn test_torrent_site(site: &TorrentSite) -> Result<usize, String> {
    call("test_torrent_site", &json!({ "site": site })).await
}

pub async fn play_episode(
    media_id: i64,
    episode: f64,
    candidate: &StreamCandidate,
) -> Result<PlaybackSession, String> {
    call(
        "play_episode",
        &json!({ "media_id": media_id, "episode": episode, "candidate": candidate }),
    )
    .await
}

pub async fn candidate_files(
    candidate: &StreamCandidate,
) -> Result<Vec<yomimi_core::CandidateFile>, String> {
    call("candidate_files", &json!({ "candidate": candidate })).await
}

pub async fn play_torrent_file(torrent_id: usize, file: usize) -> Result<PlaybackSession, String> {
    call(
        "play_torrent_file",
        &json!({ "torrent_id": torrent_id, "file": file }),
    )
    .await
}

pub async fn play_local_file() -> Result<Option<PlaybackSession>, String> {
    call("play_local_file", &json!({ "path": null })).await
}

pub async fn filler_episodes(mal_id: i64) -> Result<FillerInfo, String> {
    call("filler_episodes", &json!({ "mal_id": mal_id })).await
}

pub async fn skip_times(mal_id: i64, episode: f64, duration: f64) -> Result<SkipTimes, String> {
    call(
        "skip_times",
        &json!({ "mal_id": mal_id, "episode": episode, "duration": duration }),
    )
    .await
}

pub async fn close_session(id: &str, position: f64) -> Result<(), String> {
    call("close_session", &json!({ "id": id, "position": position })).await
}

pub async fn save_position(
    media_id: i64,
    episode: f64,
    position: f64,
    duration: f64,
) -> Result<Option<LibraryEntry>, String> {
    call("save_position", &json!({ "media_id": media_id, "episode": episode, "position": position, "duration": duration })).await
}

pub async fn jimaku_has_key() -> Result<bool, String> {
    call("jimaku_has_key", &json!({})).await
}

pub async fn kindle_has_password() -> Result<bool, String> {
    call0("kindle_has_password").await
}

pub async fn kindle_set_password(password: &str) -> Result<(), String> {
    call("kindle_set_password", &json!({ "password": password })).await
}

pub async fn kindle_test() -> Result<(), String> {
    call0("kindle_test").await
}

pub async fn jimaku_set_key(key: &str) -> Result<(), String> {
    call("jimaku_set_key", &json!({ "key": key })).await
}

pub async fn jimaku_clear_key() -> Result<(), String> {
    call("jimaku_clear_key", &json!({})).await
}

pub async fn jimaku_search(media_id: i64, episode: f64) -> Result<Vec<JimakuFile>, String> {
    call(
        "jimaku_search",
        &json!({ "media_id": media_id, "episode": episode }),
    )
    .await
}

pub async fn jimaku_load(session: &str, url: &str, name: &str) -> Result<SubtitleTrack, String> {
    call(
        "jimaku_load",
        &json!({ "session": session, "url": url, "name": name }),
    )
    .await
}

pub async fn load_subtitle_file(session: &str) -> Result<Option<SubtitleTrack>, String> {
    call("load_subtitle_file", &json!({ "session": session })).await
}

pub async fn save_screenshot(name: &str, data: &str) -> Result<String, String> {
    call("save_screenshot", &json!({ "name": name, "data": data })).await
}

pub async fn set_fullscreen(on: bool) -> Result<(), String> {
    if !is_tauri() {
        web_fullscreen(on).await;
        return Ok(());
    }
    call("set_fullscreen", &json!({ "fullscreen": on })).await
}

// ---- manga -----------------------------------------------------------------------

pub async fn source_search(source_id: &str, query: &str) -> Result<Vec<SourceEntry>, String> {
    call(
        "source_search",
        &json!({ "source_id": source_id, "query": query }),
    )
    .await
}

pub async fn source_chapters(
    media_id: Option<i64>,
    source_id: &str,
    entry_id: &str,
) -> Result<ChapterList, String> {
    call(
        "source_chapters",
        &json!({ "media_id": media_id, "source_id": source_id, "entry_id": entry_id }),
    )
    .await
}

pub async fn source_links(media_id: i64) -> Result<Vec<SourceLink>, String> {
    call("source_links", &json!({ "media_id": media_id })).await
}

pub async fn link_source(link: &SourceLink) -> Result<(), String> {
    call("link_source", &json!({ "link": link })).await
}

pub async fn open_chapter(
    media_id: Option<i64>,
    source_id: &str,
    chapter_id: &str,
    chapter: f64,
) -> Result<ReaderChapter, String> {
    call("open_chapter", &json!({ "media_id": media_id, "source_id": source_id, "chapter_id": chapter_id, "chapter": chapter })).await
}

pub async fn reader_progress(
    media_id: i64,
    chapter: f64,
    page: f64,
    pages: usize,
) -> Result<Option<LibraryEntry>, String> {
    call(
        "reader_progress",
        &json!({ "media_id": media_id, "chapter": chapter, "page": page, "pages": pages }),
    )
    .await
}

pub async fn reader_prefs(media_id: Option<i64>) -> Result<ReaderPrefs, String> {
    call("reader_prefs", &json!({ "media_id": media_id })).await
}

pub async fn chapter_text(
    media_id: Option<i64>,
    source_id: &str,
    chapter: &Chapter,
) -> Result<String, String> {
    call("chapter_text", &json!({ "media_id": media_id, "source_id": source_id, "chapter_id": chapter.id, "chapter": chapter.number })).await
}

pub async fn chapter_feed() -> Result<ChapterFeed, String> {
    call0("chapter_feed").await
}

pub async fn check_chapters() -> Result<ChapterCheck, String> {
    call0("check_chapters").await
}

pub async fn source_usage() -> Result<Vec<SourceUsage>, String> {
    call0("source_usage").await
}

pub async fn titles_on_source(source_id: &str) -> Result<Vec<SourceTitle>, String> {
    call("titles_on_source", &json!({ "source_id": source_id })).await
}

pub async fn match_title(source_id: &str, title: &SourceTitle) -> Result<TitleMatch, String> {
    call(
        "match_title",
        &json!({ "source_id": source_id, "title": title }),
    )
    .await
}

pub async fn move_titles(from: &str, to: &str, moves: &[SourceMove]) -> Result<usize, String> {
    call(
        "move_titles",
        &json!({ "from": from, "to": to, "moves": moves }),
    )
    .await
}

pub async fn custom_covers() -> Result<Vec<(i64, String)>, String> {
    call0("custom_covers").await
}

pub async fn choose_cover(media_id: i64) -> Result<(), String> {
    call("choose_cover", &json!({ "media_id": media_id })).await
}

pub async fn clear_cover(media_id: i64) -> Result<(), String> {
    call("clear_cover", &json!({ "media_id": media_id })).await
}

pub async fn media_note(media_id: i64) -> Result<Option<String>, String> {
    call("media_note", &json!({ "media_id": media_id })).await
}

pub async fn set_media_note(media_id: i64, text: &str) -> Result<(), String> {
    call(
        "set_media_note",
        &json!({ "media_id": media_id, "text": text }),
    )
    .await
}

pub async fn set_reader_prefs(media_id: Option<i64>, prefs: ReaderPrefs) -> Result<(), String> {
    call(
        "set_reader_prefs",
        &json!({ "media_id": media_id, "prefs": prefs }),
    )
    .await
}

pub async fn download_chapters(
    media_id: i64,
    source_id: &str,
    chapters: &[Chapter],
) -> Result<usize, String> {
    call(
        "download_chapters",
        &json!({ "media_id": media_id, "source_id": source_id, "chapters": chapters }),
    )
    .await
}

pub async fn downloaded_chapters(media_id: i64) -> Result<Vec<DownloadedChapter>, String> {
    call("downloaded_chapters", &json!({ "media_id": media_id })).await
}

pub async fn resolve_url(url: &str) -> Result<ResolvedUrl, String> {
    call("resolve_url", &json!({ "url": url })).await
}

pub async fn download_preview(source_id: &str, entry_id: &str) -> Result<DownloadPreview, String> {
    call(
        "download_preview",
        &json!({ "source_id": source_id, "entry_id": entry_id }),
    )
    .await
}

pub async fn bookmarks() -> Result<Vec<Bookmark>, String> {
    call0("bookmarks").await
}

pub async fn add_bookmark(
    source_id: &str,
    entry: &SourceEntry,
    latest: Option<f64>,
) -> Result<(), String> {
    call(
        "add_bookmark",
        &json!({ "source_id": source_id, "entry": entry, "latest": latest }),
    )
    .await
}

pub async fn remove_bookmark(source_id: &str, entry_id: &str) -> Result<(), String> {
    call(
        "remove_bookmark",
        &json!({ "source_id": source_id, "entry_id": entry_id }),
    )
    .await
}

pub async fn check_bookmarks() -> Result<Vec<Bookmark>, String> {
    call0("check_bookmarks").await
}

pub async fn queue_batch(request: &BatchRequest) -> Result<usize, String> {
    call("queue_batch", &json!({ "request": request })).await
}

// ---- downloads -------------------------------------------------------------------

pub async fn list_downloads() -> Result<Vec<MangaDownload>, String> {
    call0("list_downloads").await
}

pub async fn list_torrents() -> Result<Vec<TorrentStatus>, String> {
    call0("list_torrents").await
}

pub async fn add_torrent(
    c: &StreamCandidate,
    media_id: i64,
    episode: f64,
) -> Result<usize, String> {
    call("add_torrent", &json!({ "url": c.url, "file_hint": c.file_hint, "media_id": media_id, "episode": episode })).await
}

pub async fn torrent_action(id: usize, action: &str) -> Result<(), String> {
    call("torrent_action", &json!({ "id": id, "action": action })).await
}

pub async fn delete_download(id: &str, delete_file: bool) -> Result<(), String> {
    call(
        "delete_download",
        &json!({ "id": id, "delete_file": delete_file }),
    )
    .await
}

pub async fn retry_download(id: &str) -> Result<(), String> {
    call("retry_download", &json!({ "id": id })).await
}

pub async fn pause_download(id: &str) -> Result<(), String> {
    call("pause_download", &json!({ "id": id })).await
}

pub async fn open_downloads_folder() -> Result<(), String> {
    call0("open_downloads_folder").await
}

// ---- auth --------------------------------------------------------------------------

pub async fn auth_state() -> Result<AuthState, String> {
    call0("auth_state").await
}

pub async fn anilist_login() -> Result<(), String> {
    call0("anilist_login").await
}

pub async fn anilist_set_token(token: &str) -> Result<(), String> {
    call("anilist_set_token", &json!({ "token": token })).await
}

pub async fn anilist_logout() -> Result<(), String> {
    call0("anilist_logout").await
}

pub async fn sync_now() -> Result<AuthState, String> {
    call0("sync_now").await
}

pub async fn open_book(path: &str) -> Result<BookInfo, String> {
    call("open_book", &json!({ "path": path })).await
}

pub async fn book_chapter(key: &str, index: usize) -> Result<String, String> {
    call("book_chapter", &json!({ "key": key, "index": index })).await
}

pub async fn set_book_position(path: &str, chapter: usize, offset: f64) -> Result<(), String> {
    call(
        "set_book_position",
        &json!({ "path": path, "chapter": chapter, "offset": offset }),
    )
    .await
}

pub async fn shikimori_state() -> Result<ShikimoriState, String> {
    call0("shikimori_state").await
}

pub async fn shikimori_set_secret(secret: &str) -> Result<ShikimoriState, String> {
    call("shikimori_set_secret", &json!({ "secret": secret })).await
}

pub async fn shikimori_login() -> Result<(), String> {
    call0("shikimori_login").await
}

pub async fn shikimori_finish_login(input: &str) -> Result<(), String> {
    call("shikimori_finish_login", &json!({ "input": input })).await
}

pub async fn shikimori_logout() -> Result<(), String> {
    call0("shikimori_logout").await
}

pub async fn shikimori_sync_now() -> Result<ShikimoriState, String> {
    call0("shikimori_sync_now").await
}

pub async fn shikimori_copy_library() -> Result<ShikimoriState, String> {
    call0("shikimori_copy_library").await
}

pub async fn mangaupdates_state() -> Result<MangaUpdatesState, String> {
    call0("mangaupdates_state").await
}

pub async fn mangaupdates_login(
    username: &str,
    password: &str,
) -> Result<MangaUpdatesState, String> {
    call(
        "mangaupdates_login",
        &json!({ "username": username, "password": password }),
    )
    .await
}

pub async fn mangaupdates_logout() -> Result<(), String> {
    call0("mangaupdates_logout").await
}

pub async fn mangaupdates_sync_now() -> Result<MangaUpdatesState, String> {
    call0("mangaupdates_sync_now").await
}

pub async fn mangaupdates_copy_library() -> Result<MangaUpdatesState, String> {
    call0("mangaupdates_copy_library").await
}

pub async fn mangaupdates_link(media_id: i64, url: &str) -> Result<MangaUpdatesState, String> {
    call(
        "mangaupdates_link",
        &json!({ "media_id": media_id, "url": url }),
    )
    .await
}

pub async fn kitsu_state() -> Result<KitsuState, String> {
    call("kitsu_state", &json!({})).await
}

pub async fn kitsu_login(email: &str, password: &str) -> Result<KitsuState, String> {
    call(
        "kitsu_login",
        &json!({ "email": email, "password": password }),
    )
    .await
}

pub async fn kitsu_logout() -> Result<(), String> {
    call("kitsu_logout", &json!({})).await
}

pub async fn kitsu_sync_now() -> Result<KitsuState, String> {
    call("kitsu_sync_now", &json!({})).await
}

pub async fn kitsu_copy_library() -> Result<KitsuState, String> {
    call("kitsu_copy_library", &json!({})).await
}

pub async fn simkl_state() -> Result<SimklState, String> {
    call0("simkl_state").await
}

pub async fn simkl_login() -> Result<SimklState, String> {
    call0("simkl_login").await
}

pub async fn simkl_cancel_login() -> Result<SimklState, String> {
    call0("simkl_cancel_login").await
}

pub async fn simkl_logout() -> Result<(), String> {
    call0("simkl_logout").await
}

pub async fn simkl_sync_now() -> Result<SimklState, String> {
    call0("simkl_sync_now").await
}

pub async fn simkl_copy_library() -> Result<SimklState, String> {
    call0("simkl_copy_library").await
}

pub async fn mal_state() -> Result<MalState, String> {
    call0("mal_state").await
}

pub async fn mal_login() -> Result<(), String> {
    call0("mal_login").await
}

pub async fn mal_login_url() -> Result<String, String> {
    call0("mal_login_url").await
}

pub async fn mal_finish_login(input: &str) -> Result<(), String> {
    call("mal_finish_login", &json!({ "input": input })).await
}

pub async fn mal_logout() -> Result<(), String> {
    call0("mal_logout").await
}

pub async fn mal_sync_now() -> Result<MalState, String> {
    call0("mal_sync_now").await
}

pub async fn mal_copy_library() -> Result<MalState, String> {
    call0("mal_copy_library").await
}

pub async fn mal_import() -> Result<usize, String> {
    call0("mal_import").await
}

// ---- extensions ----------------------------------------------------------------------

pub async fn list_extensions() -> Result<Vec<ExtensionInfo>, String> {
    call0("list_extensions").await
}

pub async fn install_extension_url(url: &str) -> Result<ExtensionInfo, String> {
    call("install_extension_url", &json!({ "url": url })).await
}

pub async fn install_extension_file() -> Result<Option<ExtensionInfo>, String> {
    call0("install_extension_file").await
}

pub async fn uninstall_extension(id: &str) -> Result<(), String> {
    call("uninstall_extension", &json!({ "id": id })).await
}

pub async fn toggle_extension(id: &str, enabled: bool) -> Result<(), String> {
    call("toggle_extension", &json!({ "id": id, "enabled": enabled })).await
}

pub async fn reload_extensions() -> Result<Vec<ExtensionInfo>, String> {
    call0("reload_extensions").await
}

pub async fn repo_index(url: Option<&str>) -> Result<Vec<RepoExtension>, String> {
    call("repo_index", &json!({ "url": url })).await
}

// ---- settings --------------------------------------------------------------------------

pub async fn get_settings() -> Result<Settings, String> {
    call0("get_settings").await
}

pub async fn media_server() -> Result<MediaServer, String> {
    call0("media_server").await
}

pub async fn choose_background() -> Result<Option<Settings>, String> {
    call0("choose_background").await
}

pub async fn clear_background() -> Result<Settings, String> {
    call0("clear_background").await
}

/// Saves the differences between `base` and `s`.
pub async fn save_settings(s: &Settings, base: Option<&Settings>) -> Result<Settings, String> {
    call("save_settings", &json!({ "settings": s, "base": base })).await
}

pub async fn export_data() -> Result<Option<String>, String> {
    call0("export_data").await
}

/// Saves a calendar file. A browser puts it in its downloads folder instead of asking where.
pub async fn save_calendar(content: &str) -> Result<Option<String>, String> {
    if !is_tauri() {
        let data = format!(
            "data:text/calendar;charset=utf-8,{}",
            js_sys::encode_uri_component(content)
        );
        download_data_url(&data, "yomimi-schedule.ics");
        return Ok(None);
    }
    call("save_calendar", &json!({ "content": content })).await
}

pub async fn custom_lists(kind: Option<MediaKind>) -> Result<Vec<CustomList>, String> {
    call("custom_lists", &json!({ "kind": kind })).await
}

pub async fn set_custom_lists(media_id: i64, lists: &[String]) -> Result<(), String> {
    call(
        "set_custom_lists",
        &json!({ "media_id": media_id, "lists": lists }),
    )
    .await
}

pub async fn library_stats() -> Result<LibraryStats, String> {
    call("library_stats", &json!({})).await
}

pub async fn library_entry(media_id: i64) -> Result<Option<LibraryEntry>, String> {
    call("library_entry", &json!({ "media_id": media_id })).await
}

pub async fn import_data() -> Result<Option<usize>, String> {
    call0("import_data").await
}

pub async fn backup_status() -> Result<BackupStatus, String> {
    call0("backup_status").await
}

pub async fn backup_now() -> Result<Option<String>, String> {
    call0("backup_now").await
}

pub async fn open_backups_folder() -> Result<(), String> {
    call0("open_backups_folder").await
}

pub async fn lock_status() -> Result<LockStatus, String> {
    call0("lock_status").await
}

pub async fn lock_now() -> Result<(), String> {
    call0("lock_now").await
}

pub async fn unlock(password: &str) -> Result<(), String> {
    call("unlock", &json!({ "password": password })).await
}

pub async fn set_lock_password(
    current: &str,
    password: Option<&str>,
) -> Result<LockStatus, String> {
    call(
        "set_lock_password",
        &json!({ "current": current, "password": password }),
    )
    .await
}

pub async fn clear_page_cache() -> Result<(), String> {
    call0("clear_page_cache").await
}

pub async fn detect_encoder() -> Result<Option<String>, String> {
    call0("detect_encoder").await
}

pub async fn post_download_command() -> Result<String, String> {
    call0("post_download_command").await
}

pub async fn set_post_download_command(command: &str) -> Result<(), String> {
    call("set_post_download_command", &json!({ "command": command })).await
}

pub async fn check_update() -> Result<Option<UpdateInfo>, String> {
    call0("check_update").await
}

pub async fn whats_new() -> Result<Option<UpdateInfo>, String> {
    call0("whats_new").await
}

pub async fn dismiss_whats_new() -> Result<(), String> {
    call0("dismiss_whats_new").await
}

pub async fn install_update() -> Result<bool, String> {
    call0("install_update").await
}

pub async fn open_logs_folder() -> Result<(), String> {
    call0("open_logs_folder").await
}

pub async fn app_info() -> Result<AppInfo, String> {
    call0("app_info").await
}

pub async fn presence_watching(
    media_id: i64,
    episode: f64,
    position: f64,
    duration: f64,
    paused: bool,
) -> Result<(), String> {
    call("presence_watching", &json!({ "media_id": media_id, "episode": episode, "position": position, "duration": duration, "paused": paused })).await
}

pub async fn presence_reading(
    media_id: i64,
    chapter: f64,
    page: usize,
    pages: usize,
) -> Result<(), String> {
    call(
        "presence_reading",
        &json!({ "media_id": media_id, "chapter": chapter, "page": page, "pages": pages }),
    )
    .await
}

pub async fn presence_clear() -> Result<(), String> {
    call0("presence_clear").await
}

pub async fn cast_devices() -> Result<Vec<CastDevice>, String> {
    call0("cast_devices").await
}

pub async fn cast_start(request: &CastRequest) -> Result<(), String> {
    call("cast_start", &json!({ "request": request })).await
}

pub async fn cast_action(action: &CastAction) -> Result<(), String> {
    call("cast_action", &json!({ "action": action })).await
}

pub async fn cast_stop() -> Result<(), String> {
    call0("cast_stop").await
}

pub async fn cast_now() -> Result<Option<CastNow>, String> {
    call0("cast_now").await
}

pub async fn stop_external() -> Result<(), String> {
    call0("stop_external").await
}

pub async fn choose_program() -> Result<Option<String>, String> {
    call0("choose_program").await
}

pub async fn playlists() -> Result<Vec<Playlist>, String> {
    call0("playlists").await
}

pub async fn save_playlist(playlist: &Playlist) -> Result<i64, String> {
    call("save_playlist", &json!({ "playlist": playlist })).await
}

pub async fn delete_playlist(id: i64) -> Result<(), String> {
    call("delete_playlist", &json!({ "id": id })).await
}

pub async fn play_playlist(id: i64, index: Option<usize>) -> Result<PlaybackSession, String> {
    call("play_playlist", &json!({ "id": id, "index": index })).await
}

pub async fn playlist_next() -> Result<Option<PlaybackSession>, String> {
    call0("playlist_next").await
}

pub async fn test_torrent_client(client: &TorrentClient) -> Result<String, String> {
    call("test_torrent_client", &json!({ "client": client })).await
}

pub async fn client_torrents() -> Result<Vec<ClientTorrent>, String> {
    call0("client_torrents").await
}

pub async fn send_to_client(
    media_id: Option<i64>,
    episode: Option<f64>,
    candidate: &StreamCandidate,
) -> Result<String, String> {
    call(
        "send_to_client",
        &json!({ "media_id": media_id, "episode": episode, "candidate": candidate }),
    )
    .await
}

pub async fn client_action(hash: &str, action: &str) -> Result<(), String> {
    call("client_action", &json!({ "hash": hash, "action": action })).await
}

pub async fn debrid_set_key(provider: &str, key: &str) -> Result<DebridAccount, String> {
    call(
        "debrid_set_key",
        &json!({ "provider": provider, "key": key }),
    )
    .await
}

pub async fn debrid_clear_key(provider: &str) -> Result<(), String> {
    call("debrid_clear_key", &json!({ "provider": provider })).await
}

pub async fn debrid_account() -> Result<Option<DebridAccount>, String> {
    call0("debrid_account").await
}

pub async fn debrid_list() -> Result<Vec<DebridTorrent>, String> {
    call0("debrid_list").await
}

pub async fn debrid_delete(id: &str) -> Result<(), String> {
    call("debrid_delete", &json!({ "id": id })).await
}

pub async fn debrid_fetch(id: &str) -> Result<(), String> {
    call("debrid_fetch", &json!({ "id": id })).await
}

pub async fn debrid_files(id: &str) -> Result<Vec<DebridFile>, String> {
    call("debrid_files", &json!({ "id": id })).await
}

pub async fn debrid_cached(urls: &[String]) -> Result<Vec<String>, String> {
    call("debrid_cached", &json!({ "urls": urls })).await
}

pub async fn debrid_play_file(id: &str, file_id: &str) -> Result<PlaybackSession, String> {
    call("debrid_play_file", &json!({ "id": id, "file_id": file_id })).await
}

pub async fn debrid_download(
    media_id: i64,
    episode: f64,
    candidate: &StreamCandidate,
) -> Result<String, String> {
    call(
        "debrid_download",
        &json!({ "media_id": media_id, "episode": episode, "candidate": candidate }),
    )
    .await
}

pub async fn remote_status() -> Result<RemoteStatus, String> {
    call0("remote_status").await
}

pub async fn remote_set_password(password: &str) -> Result<RemoteStatus, String> {
    call("remote_set_password", &json!({ "password": password })).await
}

pub async fn remote_sign_out_all() -> Result<RemoteStatus, String> {
    call0("remote_sign_out_all").await
}

pub async fn party_state() -> Result<Option<PartyState>, String> {
    call0("party_state").await
}

pub async fn party_start(
    host: &str,
    session: &PlaybackSession,
    position: f64,
) -> Result<PartyState, String> {
    call(
        "party_start",
        &json!({ "host": host, "session": session, "position": position }),
    )
    .await
}

pub async fn party_sync(host: &str, playing: bool, position: f64) -> Result<(), String> {
    call(
        "party_sync",
        &json!({ "host": host, "playing": playing, "position": position }),
    )
    .await
}

pub async fn party_stop(host: &str) -> Result<(), String> {
    call("party_stop", &json!({ "host": host })).await
}

pub async fn airing_schedule(from: i64, to: i64) -> Result<Vec<AiringEpisode>, String> {
    call("airing_schedule", &json!({ "from": from, "to": to })).await
}

pub async fn behind_list() -> Result<Vec<BehindEntry>, String> {
    call0("behind_list").await
}

pub async fn auto_rules() -> Result<Vec<AutoRuleView>, String> {
    call0("auto_rules").await
}

pub async fn save_auto_rule(rule: &AutoRule) -> Result<i64, String> {
    call("save_auto_rule", &json!({ "rule": rule })).await
}

pub async fn delete_auto_rule(id: i64) -> Result<(), String> {
    call("delete_auto_rule", &json!({ "id": id })).await
}

pub async fn auto_history() -> Result<Vec<AutoHistory>, String> {
    call0("auto_history").await
}

pub async fn check_airing_now() -> Result<(), String> {
    call0("check_airing_now").await
}

pub async fn scan_local_library() -> Result<ScanSummary, String> {
    call0("scan_local_library").await
}

pub async fn is_scanning() -> Result<bool, String> {
    call0("is_scanning").await
}

pub async fn local_library() -> Result<Vec<LocalSeries>, String> {
    call0("local_library").await
}

pub async fn local_files_for(media_id: i64) -> Result<Vec<LocalFile>, String> {
    call("local_files_for", &json!({ "media_id": media_id })).await
}

pub async fn match_local_series(
    kind: MediaKind,
    series_key: &str,
    media_id: Option<i64>,
) -> Result<(), String> {
    call(
        "match_local_series",
        &json!({ "kind": kind, "series_key": series_key, "media_id": media_id }),
    )
    .await
}

pub async fn play_local_episode(media_id: i64, episode: f64) -> Result<PlaybackSession, String> {
    call(
        "play_local_episode",
        &json!({ "media_id": media_id, "episode": episode }),
    )
    .await
}

pub async fn local_chapters(media_id: i64) -> Result<Vec<Chapter>, String> {
    call("local_chapters", &json!({ "media_id": media_id })).await
}

pub async fn local_series_chapters(series_key: &str) -> Result<Vec<Chapter>, String> {
    call(
        "local_series_chapters",
        &json!({ "series_key": series_key }),
    )
    .await
}

pub async fn choose_folder() -> Result<Option<String>, String> {
    call0("choose_folder").await
}

pub async fn page_cache_size() -> Result<u64, String> {
    call0("page_cache_size").await
}

pub async fn history(kind: Option<MediaKind>) -> Result<Vec<HistoryEntry>, String> {
    call("history", &json!({ "kind": kind })).await
}

pub async fn delete_history(media_id: Option<i64>) -> Result<(), String> {
    call("delete_history", &json!({ "media_id": media_id })).await
}

pub async fn storage_usage() -> Result<StorageUsage, String> {
    call0("storage_usage").await
}

pub async fn delete_manga_series(name: &str) -> Result<usize, String> {
    call("delete_manga_series", &json!({ "name": name })).await
}

pub async fn prune_downloads() -> Result<usize, String> {
    call0("prune_downloads").await
}

pub async fn test_dns(dns: &Dns, host: Option<&str>) -> Result<DnsTest, String> {
    call("test_dns", &json!({ "dns": dns, "host": host })).await
}
