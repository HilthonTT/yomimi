use serde::Deserialize;
use serde_json::Value;
use tauri::{AppHandle, Manager};
#[allow(unused_imports)]
use yomimi_core::*;

const HOST_ONLY: &str = "This only works in the desktop app.";

fn to_json<T: serde::Serialize>(r: crate::error::Result<T>) -> Result<Value, String> {
    match r {
        Ok(v) => serde_json::to_value(v).map_err(|e| e.to_string()),
        Err(e) => Err(e.0),
    }
}

pub async fn dispatch(app: &AppHandle, name: &str, args: Value) -> Result<Value, String> {
    match name {
        "browse" => {
            #[derive(Deserialize)]
            struct A {
                kind: MediaKind,
                browse: Browse,
                page: Option<u32>,
            }
            let A { kind, browse, page } =
                serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::anime::browse(app.state(), kind, browse, page).await)
        }
        "search_media" => {
            #[derive(Deserialize)]
            struct A {
                kind: MediaKind,
                query: String,
                page: Option<u32>,
            }
            let A { kind, query, page } =
                serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::anime::search_media(app.state(), kind, query, page).await)
        }
        "media_details" => {
            #[derive(Deserialize)]
            struct A {
                id: i64,
            }
            let A { id } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::anime::media_details(app.state(), id).await)
        }
        "find_streams" => {
            #[derive(Deserialize)]
            struct A {
                media_id: i64,
                episode: f64,
            }
            let A { media_id, episode } =
                serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::anime::find_streams(app.state(), media_id, episode).await)
        }
        "test_torrent_site" => Err(HOST_ONLY.into()),
        "play_episode" => {
            #[derive(Deserialize)]
            struct A {
                media_id: i64,
                episode: f64,
                candidate: StreamCandidate,
            }
            let A {
                media_id,
                episode,
                candidate,
            } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(
                crate::commands::anime::play_episode(
                    app.clone(),
                    app.state(),
                    media_id,
                    episode,
                    candidate,
                )
                .await,
            )
        }
        "play_torrent_file" => {
            #[derive(Deserialize)]
            struct A {
                torrent_id: usize,
                file: usize,
            }
            let A { torrent_id, file } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(
                crate::commands::anime::play_torrent_file(
                    app.clone(),
                    app.state(),
                    torrent_id,
                    file,
                )
                .await,
            )
        }
        "candidate_files" => {
            #[derive(Deserialize)]
            struct A {
                candidate: StreamCandidate,
            }
            let A { candidate } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::downloads::candidate_files(app.state(), candidate).await)
        }
        "play_local_file" => Err(HOST_ONLY.into()),
        "skip_times" => {
            #[derive(Deserialize)]
            struct A {
                mal_id: i64,
                episode: f64,
                duration: f64,
            }
            let A {
                mal_id,
                episode,
                duration,
            } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(
                crate::commands::anime::skip_times(app.state(), mal_id, episode, duration).await,
            )
        }
        "filler_episodes" => {
            #[derive(Deserialize)]
            struct A {
                mal_id: i64,
            }
            let A { mal_id } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::anime::filler_episodes(app.state(), mal_id).await)
        }
        "close_session" => {
            #[derive(Deserialize)]
            struct A {
                id: String,
                position: f64,
            }
            let A { id, position } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::player::close_session(app.state(), id, position).await)
        }
        "save_position" => {
            #[derive(Deserialize)]
            struct A {
                media_id: i64,
                episode: f64,
                position: f64,
                duration: f64,
            }
            let A {
                media_id,
                episode,
                position,
                duration,
            } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(
                crate::commands::player::save_position(
                    app.clone(),
                    media_id,
                    episode,
                    position,
                    duration,
                )
                .await,
            )
        }
        "load_subtitle_file" => Err(HOST_ONLY.into()),
        "set_fullscreen" => Err(HOST_ONLY.into()),
        "is_fullscreen" => Err(HOST_ONLY.into()),
        "media_server" => to_json(crate::commands::player::media_server(app.state()).await),
        "save_screenshot" => Err(HOST_ONLY.into()),
        "cast_devices" => Err(HOST_ONLY.into()),
        "cast_start" => Err(HOST_ONLY.into()),
        "cast_action" => Err(HOST_ONLY.into()),
        "cast_stop" => Err(HOST_ONLY.into()),
        "cast_now" => Err(HOST_ONLY.into()),
        "jimaku_has_key" => to_json(crate::commands::jimaku::jimaku_has_key(app.state()).await),
        "jimaku_set_key" => Err(HOST_ONLY.into()),
        "jimaku_clear_key" => Err(HOST_ONLY.into()),
        "jimaku_search" => {
            #[derive(Deserialize)]
            struct A {
                media_id: i64,
                episode: f64,
            }
            let A { media_id, episode } =
                serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::jimaku::jimaku_search(app.state(), media_id, episode).await)
        }
        "jimaku_load" => {
            #[derive(Deserialize)]
            struct A {
                session: String,
                url: String,
                name: String,
            }
            let A { session, url, name } =
                serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::jimaku::jimaku_load(app.state(), session, url, name).await)
        }
        "source_search" => {
            #[derive(Deserialize)]
            struct A {
                source_id: String,
                query: String,
            }
            let A { source_id, query } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::manga::source_search(app.state(), source_id, query).await)
        }
        "source_chapters" => {
            #[derive(Deserialize)]
            struct A {
                media_id: Option<i64>,
                source_id: String,
                entry_id: String,
            }
            let A {
                media_id,
                source_id,
                entry_id,
            } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(
                crate::commands::manga::source_chapters(app.state(), media_id, source_id, entry_id)
                    .await,
            )
        }
        "source_links" => {
            #[derive(Deserialize)]
            struct A {
                media_id: i64,
            }
            let A { media_id } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::manga::source_links(app.state(), media_id).await)
        }
        "link_source" => {
            #[derive(Deserialize)]
            struct A {
                link: SourceLink,
            }
            let A { link } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::manga::link_source(app.state(), link).await)
        }
        "source_usage" => to_json(crate::commands::moving::source_usage(app.state()).await),
        "titles_on_source" => {
            #[derive(Deserialize)]
            struct A {
                source_id: String,
            }
            let A { source_id } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::moving::titles_on_source(app.state(), source_id).await)
        }
        "match_title" => {
            #[derive(Deserialize)]
            struct A {
                source_id: String,
                title: SourceTitle,
            }
            let A { source_id, title } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::moving::match_title(app.state(), source_id, title).await)
        }
        "move_titles" => {
            #[derive(Deserialize)]
            struct A {
                from: String,
                to: String,
                moves: Vec<SourceMove>,
            }
            let A { from, to, moves } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::moving::move_titles(app.state(), from, to, moves).await)
        }
        "open_chapter" => {
            #[derive(Deserialize)]
            struct A {
                media_id: Option<i64>,
                source_id: String,
                chapter_id: String,
                chapter: f64,
            }
            let A {
                media_id,
                source_id,
                chapter_id,
                chapter,
            } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(
                crate::commands::manga::open_chapter(
                    app.state(),
                    media_id,
                    source_id,
                    chapter_id,
                    chapter,
                )
                .await,
            )
        }
        "reader_progress" => {
            #[derive(Deserialize)]
            struct A {
                media_id: i64,
                chapter: f64,
                page: f64,
                pages: usize,
            }
            let A {
                media_id,
                chapter,
                page,
                pages,
            } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(
                crate::commands::manga::reader_progress(
                    app.clone(),
                    app.state(),
                    media_id,
                    chapter,
                    page,
                    pages,
                )
                .await,
            )
        }
        "reader_prefs" => {
            #[derive(Deserialize)]
            struct A {
                media_id: Option<i64>,
            }
            let A { media_id } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::manga::reader_prefs(app.state(), media_id).await)
        }
        "set_reader_prefs" => {
            #[derive(Deserialize)]
            struct A {
                media_id: Option<i64>,
                prefs: ReaderPrefs,
            }
            let A { media_id, prefs } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(
                crate::commands::manga::set_reader_prefs(app.clone(), app.state(), media_id, prefs)
                    .await,
            )
        }
        "download_chapters" => {
            #[derive(Deserialize)]
            struct A {
                media_id: i64,
                source_id: String,
                chapters: Vec<Chapter>,
            }
            let A {
                media_id,
                source_id,
                chapters,
            } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(
                crate::commands::manga::download_chapters(
                    app.state(),
                    media_id,
                    source_id,
                    chapters,
                )
                .await,
            )
        }
        "downloaded_chapters" => {
            #[derive(Deserialize)]
            struct A {
                media_id: i64,
            }
            let A { media_id } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::manga::downloaded_chapters(app.state(), media_id).await)
        }
        "resolve_url" => {
            #[derive(Deserialize)]
            struct A {
                url: String,
            }
            let A { url } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::downloader::resolve_url(app.state(), url).await)
        }
        "download_preview" => {
            #[derive(Deserialize)]
            struct A {
                source_id: String,
                entry_id: String,
            }
            let A {
                source_id,
                entry_id,
            } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(
                crate::commands::downloader::download_preview(app.state(), source_id, entry_id)
                    .await,
            )
        }
        "queue_batch" => {
            #[derive(Deserialize)]
            struct A {
                request: BatchRequest,
            }
            let A { request } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(
                crate::commands::downloader::queue_batch(app.clone(), app.state(), request).await,
            )
        }
        "bookmarks" => to_json(crate::commands::bookmarks::bookmarks(app.state()).await),
        "add_bookmark" => {
            #[derive(Deserialize)]
            struct A {
                source_id: String,
                entry: SourceEntry,
                latest: Option<f64>,
            }
            let A {
                source_id,
                entry,
                latest,
            } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(
                crate::commands::bookmarks::add_bookmark(app.state(), source_id, entry, latest)
                    .await,
            )
        }
        "remove_bookmark" => {
            #[derive(Deserialize)]
            struct A {
                source_id: String,
                entry_id: String,
            }
            let A {
                source_id,
                entry_id,
            } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(
                crate::commands::bookmarks::remove_bookmark(app.state(), source_id, entry_id).await,
            )
        }
        "check_bookmarks" => {
            to_json(crate::commands::bookmarks::check_bookmarks(app.state()).await)
        }
        "chapter_feed" => to_json(crate::commands::bookmarks::chapter_feed(app.state()).await),
        "check_chapters" => to_json(crate::commands::bookmarks::check_chapters(app.clone()).await),
        "get_library" => {
            #[derive(Deserialize)]
            struct A {
                kind: Option<MediaKind>,
            }
            let A { kind } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::library::get_library(app.state(), kind).await)
        }
        "library_entry" => {
            #[derive(Deserialize)]
            struct A {
                media_id: i64,
            }
            let A { media_id } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::library::library_entry(app.state(), media_id).await)
        }
        "library_stats" => to_json(crate::commands::library::library_stats(app.state()).await),
        "custom_lists" => {
            #[derive(Deserialize)]
            struct A {
                kind: Option<MediaKind>,
            }
            let A { kind } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::library::custom_lists(app.state(), kind).await)
        }
        "set_custom_lists" => {
            #[derive(Deserialize)]
            struct A {
                media_id: i64,
                lists: Vec<String>,
            }
            let A { media_id, lists } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::library::set_custom_lists(app.state(), media_id, lists).await)
        }
        "set_status" => {
            #[derive(Deserialize)]
            struct A {
                media_id: i64,
                status: ListStatus,
                score: Option<f64>,
            }
            let A {
                media_id,
                status,
                score,
            } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(
                crate::commands::library::set_status(
                    app.clone(),
                    app.state(),
                    media_id,
                    status,
                    score,
                )
                .await,
            )
        }
        "set_progress" => {
            #[derive(Deserialize)]
            struct A {
                media_id: i64,
                progress: f64,
            }
            let A { media_id, progress } =
                serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(
                crate::commands::library::set_progress(
                    app.clone(),
                    app.state(),
                    media_id,
                    progress,
                )
                .await,
            )
        }
        "remove_entry" => {
            #[derive(Deserialize)]
            struct A {
                media_id: i64,
            }
            let A { media_id } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(
                crate::commands::library::remove_entry(app.clone(), app.state(), media_id).await,
            )
        }
        "media_note" => {
            #[derive(Deserialize)]
            struct A {
                media_id: i64,
            }
            let A { media_id } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::library::media_note(app.state(), media_id).await)
        }
        "set_media_note" => {
            #[derive(Deserialize)]
            struct A {
                media_id: i64,
                text: String,
            }
            let A { media_id, text } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::library::set_media_note(app.state(), media_id, text).await)
        }
        "custom_covers" => to_json(crate::commands::library::custom_covers(app.state()).await),
        "choose_cover" => Err(HOST_ONLY.into()),
        "clear_cover" => Err(HOST_ONLY.into()),
        "palette_search" => {
            #[derive(Deserialize)]
            struct A {
                query: String,
            }
            let A { query } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::library::palette_search(app.state(), query).await)
        }
        "presence_watching" => Err(HOST_ONLY.into()),
        "presence_reading" => Err(HOST_ONLY.into()),
        "presence_clear" => Err(HOST_ONLY.into()),
        "stop_external" => Err(HOST_ONLY.into()),
        "choose_program" => Err(HOST_ONLY.into()),
        "playlists" => to_json(crate::commands::playlists::playlists(app.state()).await),
        "save_playlist" => {
            #[derive(Deserialize)]
            struct A {
                playlist: Playlist,
            }
            let A { playlist } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::playlists::save_playlist(app.state(), playlist).await)
        }
        "delete_playlist" => {
            #[derive(Deserialize)]
            struct A {
                id: i64,
            }
            let A { id } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::playlists::delete_playlist(app.state(), id).await)
        }
        "play_playlist" => {
            #[derive(Deserialize)]
            struct A {
                id: i64,
                index: Option<usize>,
            }
            let A { id, index } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(
                crate::commands::playlists::play_playlist(app.clone(), app.state(), id, index)
                    .await,
            )
        }
        "playlist_next" => to_json(crate::commands::playlists::playlist_next(app.clone()).await),
        "remote_status" => Err(HOST_ONLY.into()),
        "remote_set_password" => Err(HOST_ONLY.into()),
        "remote_sign_out_all" => Err(HOST_ONLY.into()),
        "party_state" => to_json(crate::commands::remote::party_state(app.state()).await),
        "party_start" => {
            #[derive(Deserialize)]
            struct A {
                host: String,
                session: PlaybackSession,
                position: f64,
            }
            let A {
                host,
                session,
                position,
            } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(
                crate::commands::remote::party_start(
                    app.clone(),
                    app.state(),
                    host,
                    session,
                    position,
                )
                .await,
            )
        }
        "party_sync" => {
            #[derive(Deserialize)]
            struct A {
                host: String,
                playing: bool,
                position: f64,
            }
            let A {
                host,
                playing,
                position,
            } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(
                crate::commands::remote::party_sync(
                    app.clone(),
                    app.state(),
                    host,
                    playing,
                    position,
                )
                .await,
            )
        }
        "party_stop" => {
            #[derive(Deserialize)]
            struct A {
                host: String,
            }
            let A { host } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::remote::party_stop(app.clone(), app.state(), host).await)
        }
        "debrid_set_key" => Err(HOST_ONLY.into()),
        "debrid_clear_key" => Err(HOST_ONLY.into()),
        "debrid_account" => to_json(crate::commands::debrid::debrid_account(app.state()).await),
        "debrid_list" => to_json(crate::commands::debrid::debrid_list(app.state()).await),
        "debrid_delete" => {
            #[derive(Deserialize)]
            struct A {
                id: String,
            }
            let A { id } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::debrid::debrid_delete(app.state(), id).await)
        }
        "debrid_fetch" => {
            #[derive(Deserialize)]
            struct A {
                id: String,
            }
            let A { id } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::debrid::debrid_fetch(app.clone(), app.state(), id).await)
        }
        "debrid_play" => {
            #[derive(Deserialize)]
            struct A {
                media_id: i64,
                episode: f64,
                candidate: StreamCandidate,
            }
            let A {
                media_id,
                episode,
                candidate,
            } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(
                crate::commands::debrid::debrid_play(
                    app.clone(),
                    app.state(),
                    media_id,
                    episode,
                    candidate,
                )
                .await,
            )
        }
        "debrid_files" => {
            #[derive(Deserialize)]
            struct A {
                id: String,
            }
            let A { id } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::debrid::debrid_files(app.state(), id).await)
        }
        "debrid_play_file" => {
            #[derive(Deserialize)]
            struct A {
                id: String,
                file_id: String,
            }
            let A { id, file_id } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(
                crate::commands::debrid::debrid_play_file(app.clone(), app.state(), id, file_id)
                    .await,
            )
        }
        "debrid_cached" => {
            #[derive(Deserialize)]
            struct A {
                urls: Vec<String>,
            }
            let A { urls } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::debrid::debrid_cached(app.state(), urls).await)
        }
        "debrid_download" => {
            #[derive(Deserialize)]
            struct A {
                media_id: i64,
                episode: f64,
                candidate: StreamCandidate,
            }
            let A {
                media_id,
                episode,
                candidate,
            } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(
                crate::commands::debrid::debrid_download(
                    app.clone(),
                    app.state(),
                    media_id,
                    episode,
                    candidate,
                )
                .await,
            )
        }
        "test_torrent_client" => Err(HOST_ONLY.into()),
        "client_torrents" => to_json(crate::commands::clients::client_torrents(app.state()).await),
        "send_to_client" => {
            #[derive(Deserialize)]
            struct A {
                media_id: Option<i64>,
                episode: Option<f64>,
                candidate: StreamCandidate,
            }
            let A {
                media_id,
                episode,
                candidate,
            } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(
                crate::commands::clients::send_to_client(
                    app.clone(),
                    app.state(),
                    media_id,
                    episode,
                    candidate,
                )
                .await,
            )
        }
        "client_action" => {
            #[derive(Deserialize)]
            struct A {
                hash: String,
                action: String,
            }
            let A { hash, action } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(
                crate::commands::clients::client_action(app.clone(), app.state(), hash, action)
                    .await,
            )
        }
        "airing_schedule" => {
            #[derive(Deserialize)]
            struct A {
                from: i64,
                to: i64,
            }
            let A { from, to } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::airing::airing_schedule(app.state(), from, to).await)
        }
        "behind_list" => to_json(crate::commands::airing::behind_list(app.state()).await),
        "auto_rules" => to_json(crate::commands::airing::auto_rules(app.state()).await),
        "save_auto_rule" => {
            #[derive(Deserialize)]
            struct A {
                rule: AutoRule,
            }
            let A { rule } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::airing::save_auto_rule(app.state(), rule).await)
        }
        "delete_auto_rule" => {
            #[derive(Deserialize)]
            struct A {
                id: i64,
            }
            let A { id } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::airing::delete_auto_rule(app.state(), id).await)
        }
        "auto_history" => to_json(crate::commands::airing::auto_history(app.state()).await),
        "check_airing_now" => to_json(crate::commands::airing::check_airing_now(app.state()).await),
        "scan_local_library" => {
            to_json(crate::commands::local::scan_local_library(app.clone()).await)
        }
        "is_scanning" => to_json(crate::commands::local::is_scanning(app.state()).await),
        "local_library" => to_json(crate::commands::local::local_library(app.state()).await),
        "local_files_for" => {
            #[derive(Deserialize)]
            struct A {
                media_id: i64,
            }
            let A { media_id } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::local::local_files_for(app.state(), media_id).await)
        }
        "match_local_series" => {
            #[derive(Deserialize)]
            struct A {
                kind: MediaKind,
                series_key: String,
                media_id: Option<i64>,
            }
            let A {
                kind,
                series_key,
                media_id,
            } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(
                crate::commands::local::match_local_series(
                    app.clone(),
                    app.state(),
                    kind,
                    series_key,
                    media_id,
                )
                .await,
            )
        }
        "play_local_episode" => {
            #[derive(Deserialize)]
            struct A {
                media_id: i64,
                episode: f64,
            }
            let A { media_id, episode } =
                serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(
                crate::commands::local::play_local_episode(app.clone(), media_id, episode).await,
            )
        }
        "local_chapters" => {
            #[derive(Deserialize)]
            struct A {
                media_id: i64,
            }
            let A { media_id } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::local::local_chapters(app.state(), media_id).await)
        }
        "open_book" => {
            #[derive(Deserialize)]
            struct A {
                path: String,
            }
            let A { path } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::novel::open_book(app.state(), path).await)
        }
        "book_chapter" => {
            #[derive(Deserialize)]
            struct A {
                key: String,
                index: usize,
            }
            let A { key, index } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::novel::book_chapter(app.state(), key, index).await)
        }
        "chapter_text" => {
            #[derive(Deserialize)]
            struct A {
                media_id: Option<i64>,
                source_id: String,
                chapter_id: String,
                chapter: f64,
            }
            let A {
                media_id,
                source_id,
                chapter_id,
                chapter,
            } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(
                crate::commands::novel::chapter_text(
                    app.state(),
                    media_id,
                    source_id,
                    chapter_id,
                    chapter,
                )
                .await,
            )
        }
        "set_book_position" => {
            #[derive(Deserialize)]
            struct A {
                path: String,
                chapter: usize,
                offset: f64,
            }
            let A {
                path,
                chapter,
                offset,
            } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(
                crate::commands::novel::set_book_position(app.state(), path, chapter, offset).await,
            )
        }
        "mal_state" => to_json(crate::commands::mal::mal_state(app.state()).await),
        "mal_login" => Err(HOST_ONLY.into()),
        "mal_login_url" => Err(HOST_ONLY.into()),
        "mal_finish_login" => Err(HOST_ONLY.into()),
        "mal_logout" => Err(HOST_ONLY.into()),
        "mal_sync_now" => to_json(crate::commands::mal::mal_sync_now(app.state()).await),
        "mal_copy_library" => Err(HOST_ONLY.into()),
        "mal_import" => Err(HOST_ONLY.into()),
        "kindle_has_password" => Err(HOST_ONLY.into()),
        "kindle_set_password" => Err(HOST_ONLY.into()),
        "kindle_test" => Err(HOST_ONLY.into()),
        "kitsu_state" => to_json(crate::commands::kitsu::kitsu_state(app.state()).await),
        "kitsu_login" => Err(HOST_ONLY.into()),
        "kitsu_logout" => Err(HOST_ONLY.into()),
        "kitsu_sync_now" => to_json(crate::commands::kitsu::kitsu_sync_now(app.state()).await),
        "kitsu_copy_library" => Err(HOST_ONLY.into()),
        "mangaupdates_state" => {
            to_json(crate::commands::mangaupdates::mangaupdates_state(app.state()).await)
        }
        "mangaupdates_login" => Err(HOST_ONLY.into()),
        "mangaupdates_logout" => Err(HOST_ONLY.into()),
        "mangaupdates_sync_now" => {
            to_json(crate::commands::mangaupdates::mangaupdates_sync_now(app.state()).await)
        }
        "mangaupdates_copy_library" => Err(HOST_ONLY.into()),
        "mangaupdates_link" => Err(HOST_ONLY.into()),
        "shikimori_state" => {
            to_json(crate::commands::shikimori::shikimori_state(app.state()).await)
        }
        "shikimori_set_secret" => Err(HOST_ONLY.into()),
        "shikimori_login" => Err(HOST_ONLY.into()),
        "shikimori_finish_login" => Err(HOST_ONLY.into()),
        "shikimori_logout" => Err(HOST_ONLY.into()),
        "shikimori_sync_now" => {
            to_json(crate::commands::shikimori::shikimori_sync_now(app.state()).await)
        }
        "shikimori_copy_library" => Err(HOST_ONLY.into()),
        "simkl_state" => to_json(crate::commands::simkl::simkl_state(app.state()).await),
        "simkl_login" => Err(HOST_ONLY.into()),
        "simkl_cancel_login" => Err(HOST_ONLY.into()),
        "simkl_logout" => Err(HOST_ONLY.into()),
        "simkl_sync_now" => to_json(crate::commands::simkl::simkl_sync_now(app.state()).await),
        "simkl_copy_library" => Err(HOST_ONLY.into()),
        "local_series_chapters" => {
            #[derive(Deserialize)]
            struct A {
                series_key: String,
            }
            let A { series_key } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::local::local_series_chapters(app.state(), series_key).await)
        }
        "auth_state" => to_json(crate::commands::auth::auth_state(app.state()).await),
        "anilist_login" => Err(HOST_ONLY.into()),
        "anilist_pin_url" => Err(HOST_ONLY.into()),
        "anilist_set_token" => Err(HOST_ONLY.into()),
        "anilist_logout" => Err(HOST_ONLY.into()),
        "sync_now" => to_json(crate::commands::auth::sync_now(app.clone(), app.state()).await),
        "list_downloads" => to_json(crate::commands::downloads::list_downloads(app.state()).await),
        "list_torrents" => to_json(crate::commands::downloads::list_torrents(app.state()).await),
        "add_torrent" => {
            #[derive(Deserialize)]
            struct A {
                url: String,
                file_hint: Option<String>,
                media_id: Option<i64>,
                episode: Option<f64>,
            }
            let A {
                url,
                file_hint,
                media_id,
                episode,
            } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(
                crate::commands::downloads::add_torrent(
                    app.state(),
                    url,
                    file_hint,
                    media_id,
                    episode,
                )
                .await,
            )
        }
        "torrent_action" => {
            #[derive(Deserialize)]
            struct A {
                id: usize,
                action: String,
            }
            let A { id, action } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::downloads::torrent_action(app.state(), id, action).await)
        }
        "delete_download" => {
            #[derive(Deserialize)]
            struct A {
                id: String,
                delete_file: bool,
            }
            let A { id, delete_file } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::downloads::delete_download(app.state(), id, delete_file).await)
        }
        "retry_download" => {
            #[derive(Deserialize)]
            struct A {
                id: String,
            }
            let A { id } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::downloads::retry_download(app.state(), id).await)
        }
        "pause_download" => {
            #[derive(Deserialize)]
            struct A {
                id: String,
            }
            let A { id } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::downloads::pause_download(app.state(), id).await)
        }
        "open_downloads_folder" => Err(HOST_ONLY.into()),
        "list_extensions" => {
            to_json(crate::commands::extensions::list_extensions(app.state()).await)
        }
        "install_extension_url" => Err(HOST_ONLY.into()),
        "install_extension_file" => Err(HOST_ONLY.into()),
        "uninstall_extension" => Err(HOST_ONLY.into()),
        "toggle_extension" => Err(HOST_ONLY.into()),
        "reload_extensions" => Err(HOST_ONLY.into()),
        "repo_index" => Err(HOST_ONLY.into()),
        "get_settings" => to_json(crate::commands::settings::get_settings(app.state()).await),
        "save_settings" => {
            #[derive(Deserialize)]
            struct A {
                settings: Settings,
                base: Option<Settings>,
            }
            let A { settings, base } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(
                crate::commands::settings::save_settings(app.clone(), app.state(), settings, base)
                    .await,
            )
        }
        "export_data" => Err(HOST_ONLY.into()),
        "save_calendar" => Err(HOST_ONLY.into()),
        "import_data" => Err(HOST_ONLY.into()),
        "backup_status" => Err(HOST_ONLY.into()),
        "backup_now" => Err(HOST_ONLY.into()),
        "open_backups_folder" => Err(HOST_ONLY.into()),
        "lock_status" => Err(HOST_ONLY.into()),
        "lock_now" => Err(HOST_ONLY.into()),
        "unlock" => Err(HOST_ONLY.into()),
        "set_lock_password" => Err(HOST_ONLY.into()),
        "clear_page_cache" => {
            to_json(crate::commands::settings::clear_page_cache(app.state()).await)
        }
        "detect_encoder" => Err(HOST_ONLY.into()),
        "check_update" => {
            to_json(crate::commands::settings::check_update(app.clone(), app.state()).await)
        }
        "install_update" => Err(HOST_ONLY.into()),
        "whats_new" => to_json(crate::commands::settings::whats_new(app.clone()).await),
        "dismiss_whats_new" => {
            to_json(crate::commands::settings::dismiss_whats_new(app.clone()).await)
        }
        "app_info" => to_json(crate::commands::settings::app_info(app.clone(), app.state()).await),
        "open_logs_folder" => Err(HOST_ONLY.into()),
        "choose_folder" => Err(HOST_ONLY.into()),
        "page_cache_size" => to_json(crate::commands::settings::page_cache_size(app.state()).await),
        "storage_usage" => to_json(crate::commands::settings::storage_usage(app.state()).await),
        "delete_manga_series" => {
            #[derive(Deserialize)]
            struct A {
                name: String,
            }
            let A { name } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::settings::delete_manga_series(app.state(), name).await)
        }
        "prune_downloads" => to_json(crate::commands::settings::prune_downloads(app.state()).await),
        "test_dns" => Err(HOST_ONLY.into()),
        "history" => {
            #[derive(Deserialize)]
            struct A {
                kind: Option<MediaKind>,
                limit: Option<i64>,
            }
            let A { kind, limit } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::history::history(app.state(), kind, limit).await)
        }
        "delete_history" => {
            #[derive(Deserialize)]
            struct A {
                media_id: Option<i64>,
            }
            let A { media_id } = serde_json::from_value(args).map_err(|e| e.to_string())?;
            to_json(crate::commands::history::delete_history(app.state(), media_id).await)
        }
        "choose_background" => Err(HOST_ONLY.into()),
        "clear_background" => Err(HOST_ONLY.into()),
        "post_download_command" => Err(HOST_ONLY.into()),
        "set_post_download_command" => Err(HOST_ONLY.into()),
        other => Err(format!("Unknown command: {other}")),
    }
}
