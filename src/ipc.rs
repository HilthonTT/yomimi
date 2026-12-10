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
    async fn listen(event: &str, handler: &Closure<dyn FnMut(JsValue)>) -> Result<JsValue, JsValue>;
}

#[wasm_bindgen(module = "/src/js/glue.js")]
extern "C" {
    #[wasm_bindgen(js_name = fetchJson, catch)]
    async fn fetch_json_js(url: &str) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_name = preloadImage)]
    pub fn preload_image(url: &str);
    #[wasm_bindgen(js_name = isMac)]
    pub fn is_mac() -> bool;
}

fn js_err(e: JsValue) -> String {
    e.as_string()
        .or_else(|| js_sys::Reflect::get(&e, &"message".into()).ok().and_then(|m| m.as_string()))
        .unwrap_or_else(|| format!("{e:?}"))
}

pub async fn call<A: Serialize, R: DeserializeOwned>(cmd: &str, args: &A) -> Result<R, String> {
    let ser = serde_wasm_bindgen::Serializer::json_compatible();
    let args = args.serialize(&ser).map_err(|e| e.to_string())?;
    let out = invoke(cmd, args).await.map_err(js_err)?;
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
    wasm_bindgen_futures::spawn_local(async move {
        let _ = listen(name, &cb).await;
        cb.forget();
    });
}

// ---- AniList -----------------------------------------------------------------

pub async fn browse(kind: MediaKind, browse: Browse, page: u32) -> Result<Vec<MediaSummary>, String> {
    call("browse", &json!({ "kind": kind, "browse": browse, "page": page })).await
}

pub async fn search_media(kind: MediaKind, query: &str) -> Result<Vec<MediaSummary>, String> {
    call("search_media", &json!({ "kind": kind, "query": query })).await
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

pub async fn set_status(media_id: i64, status: ListStatus, score: Option<f64>) -> Result<LibraryEntry, String> {
    call("set_status", &json!({ "media_id": media_id, "status": status, "score": score })).await
}

pub async fn set_progress(media_id: i64, progress: f64) -> Result<LibraryEntry, String> {
    call("set_progress", &json!({ "media_id": media_id, "progress": progress })).await
}

pub async fn remove_entry(media_id: i64) -> Result<(), String> {
    call("remove_entry", &json!({ "media_id": media_id })).await
}

// ---- anime / player ------------------------------------------------------------

pub async fn find_streams(media_id: i64, episode: f64) -> Result<Vec<StreamResults>, String> {
    call("find_streams", &json!({ "media_id": media_id, "episode": episode })).await
}

pub async fn play_episode(media_id: i64, episode: f64, candidate: &StreamCandidate) -> Result<PlaybackSession, String> {
    call("play_episode", &json!({ "media_id": media_id, "episode": episode, "candidate": candidate })).await
}

pub async fn play_torrent_file(torrent_id: usize, file: usize) -> Result<PlaybackSession, String> {
    call("play_torrent_file", &json!({ "torrent_id": torrent_id, "file": file })).await
}

pub async fn play_local_file() -> Result<Option<PlaybackSession>, String> {
    call("play_local_file", &json!({ "path": null })).await
}

pub async fn skip_times(mal_id: i64, episode: f64, duration: f64) -> Result<SkipTimes, String> {
    call("skip_times", &json!({ "mal_id": mal_id, "episode": episode, "duration": duration })).await
}

pub async fn close_session(id: &str) -> Result<(), String> {
    call("close_session", &json!({ "id": id })).await
}

pub async fn save_position(media_id: i64, episode: f64, position: f64, duration: f64) -> Result<Option<LibraryEntry>, String> {
    call("save_position", &json!({ "media_id": media_id, "episode": episode, "position": position, "duration": duration })).await
}

pub async fn load_subtitle_file(session: &str) -> Result<Option<SubtitleTrack>, String> {
    call("load_subtitle_file", &json!({ "session": session })).await
}

pub async fn set_fullscreen(on: bool) -> Result<(), String> {
    call("set_fullscreen", &json!({ "fullscreen": on })).await
}


// ---- manga -----------------------------------------------------------------------

pub async fn source_search(source_id: &str, query: &str) -> Result<Vec<SourceEntry>, String> {
    call("source_search", &json!({ "source_id": source_id, "query": query })).await
}

pub async fn source_chapters(source_id: &str, entry_id: &str) -> Result<Vec<Chapter>, String> {
    call("source_chapters", &json!({ "source_id": source_id, "entry_id": entry_id })).await
}

pub async fn source_links(media_id: i64) -> Result<Vec<SourceLink>, String> {
    call("source_links", &json!({ "media_id": media_id })).await
}

pub async fn link_source(link: &SourceLink) -> Result<(), String> {
    call("link_source", &json!({ "link": link })).await
}

pub async fn open_chapter(media_id: Option<i64>, source_id: &str, chapter_id: &str, chapter: f64) -> Result<ReaderChapter, String> {
    call("open_chapter", &json!({ "media_id": media_id, "source_id": source_id, "chapter_id": chapter_id, "chapter": chapter })).await
}

pub async fn reader_progress(media_id: i64, chapter: f64, page: usize, pages: usize) -> Result<Option<LibraryEntry>, String> {
    call("reader_progress", &json!({ "media_id": media_id, "chapter": chapter, "page": page, "pages": pages })).await
}

pub async fn reader_prefs(media_id: Option<i64>) -> Result<ReaderPrefs, String> {
    call("reader_prefs", &json!({ "media_id": media_id })).await
}

pub async fn set_reader_prefs(media_id: Option<i64>, prefs: ReaderPrefs) -> Result<(), String> {
    call("set_reader_prefs", &json!({ "media_id": media_id, "prefs": prefs })).await
}

pub async fn download_chapters(media_id: i64, source_id: &str, chapters: &[Chapter]) -> Result<usize, String> {
    call("download_chapters", &json!({ "media_id": media_id, "source_id": source_id, "chapters": chapters })).await
}

pub async fn downloaded_chapters(media_id: i64) -> Result<Vec<f64>, String> {
    call("downloaded_chapters", &json!({ "media_id": media_id })).await
}

// ---- downloads -------------------------------------------------------------------

pub async fn list_downloads() -> Result<Vec<MangaDownload>, String> {
    call0("list_downloads").await
}

pub async fn list_torrents() -> Result<Vec<TorrentStatus>, String> {
    call0("list_torrents").await
}

pub async fn add_torrent(c: &StreamCandidate, media_id: i64, episode: f64) -> Result<usize, String> {
    call("add_torrent", &json!({ "url": c.url, "file_hint": c.file_hint, "media_id": media_id, "episode": episode })).await
}

pub async fn torrent_action(id: usize, action: &str) -> Result<(), String> {
    call("torrent_action", &json!({ "id": id, "action": action })).await
}

pub async fn delete_download(id: &str, delete_file: bool) -> Result<(), String> {
    call("delete_download", &json!({ "id": id, "delete_file": delete_file })).await
}

pub async fn retry_download(id: &str) -> Result<(), String> {
    call("retry_download", &json!({ "id": id })).await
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

pub async fn save_settings(s: &Settings) -> Result<Settings, String> {
    call("save_settings", &json!({ "settings": s })).await
}

pub async fn export_data() -> Result<Option<String>, String> {
    call0("export_data").await
}

pub async fn library_entry(media_id: i64) -> Result<Option<LibraryEntry>, String> {
    call("library_entry", &json!({ "media_id": media_id })).await
}

pub async fn import_data() -> Result<Option<usize>, String> {
    call0("import_data").await
}

pub async fn clear_page_cache() -> Result<(), String> {
    call0("clear_page_cache").await
}

pub async fn detect_encoder() -> Result<Option<String>, String> {
    call0("detect_encoder").await
}

pub async fn check_update() -> Result<Option<String>, String> {
    call0("check_update").await
}

pub async fn install_update() -> Result<bool, String> {
    call0("install_update").await
}

pub async fn app_info() -> Result<AppInfo, String> {
    call0("app_info").await
}

pub async fn choose_folder() -> Result<Option<String>, String> {
    call0("choose_folder").await
}

pub async fn page_cache_size() -> Result<u64, String> {
    call0("page_cache_size").await
}

