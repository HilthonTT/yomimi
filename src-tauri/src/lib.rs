mod airing;
mod backup;
mod cast;
mod chapters;
mod clients;
mod commands;
mod covers;
mod debrid;
mod error;
mod external;
mod kitsu;
mod lock;
mod logs;
mod mal;
mod mangaupdates;
mod presence;
mod remote;
mod shikimori;
mod simkl;
mod state;
mod sync;
mod tray;
mod updates;
mod worker;

use tauri::{Emitter, Manager, RunEvent};
use tauri_plugin_deep_link::DeepLinkExt;

pub use state::AppState;
pub(crate) use yomimi_engine::{dns, spool, token};

pub fn run() {
    #[cfg(target_os = "linux")]
    wsl_software_rendering();

    let mut builder = tauri::Builder::default();

    // Must be first: a second launch (e.g. from a yomimi:// link) forwards its URL here.
    #[cfg(any(windows, target_os = "linux"))]
    {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            tray::show(app);
        }));
    }

    let app = builder
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let handle = app.handle().clone();
            logs::init(&handle.path().app_log_dir()?);
            tracing::info!(
                "yomimi {} on {}",
                handle.package_info().version,
                std::env::consts::OS
            );
            let state = tauri::async_runtime::block_on(state::init(&handle))?;
            handle.manage(state);

            #[cfg(any(windows, target_os = "linux"))]
            if let Err(e) = app.deep_link().register_all() {
                tracing::warn!("could not register yomimi:// links: {e}");
            }
            let h = handle.clone();
            app.deep_link().on_open_url(move |event| {
                for url in event.urls() {
                    let h = h.clone();
                    tauri::async_runtime::spawn(async move {
                        if url.as_str().starts_with("yomimi://mal") {
                            if let Err(e) = commands::mal::handle_redirect(&h, url.as_str()).await {
                                let _ = h.emit("toast", format!("MyAnimeList login failed: {e:#}"));
                            }
                        } else if url.as_str().starts_with("yomimi://shikimori") {
                            if let Err(e) =
                                commands::shikimori::handle_redirect(&h, url.as_str()).await
                            {
                                let _ = h.emit("toast", format!("Shikimori login failed: {e:#}"));
                            }
                        } else if let Err(e) =
                            commands::auth::handle_redirect(&h, url.as_str()).await
                        {
                            let _ = h.emit("toast", format!("AniList login failed: {e:#}"));
                        }
                    });
                }
            });

            tray::init(&handle);
            sync::spawn(handle.clone());
            worker::spawn(handle.clone());
            airing::spawn(handle.clone());
            backup::spawn(handle.clone());
            chapters::spawn(handle.clone());
            remote::forward_events(&handle);
            let h = handle.clone();
            tauri::async_runtime::spawn(async move { remote::start(&h).await });
            clients::spawn(handle.clone());
            let h = handle.clone();
            tauri::async_runtime::spawn(async move {
                let local = h.state::<AppState>().settings().await.local;
                if local.scan_on_startup
                    && !(local.anime_dirs.is_empty() && local.manga_dirs.is_empty())
                    && let Err(e) = commands::local::scan(&h).await
                {
                    tracing::warn!("library scan failed: {e:#}");
                }
            });
            Ok(())
        })
        .on_window_event(tray::on_window_event)
        .invoke_handler(tauri::generate_handler![
            commands::anime::browse,
            commands::anime::search_media,
            commands::anime::media_details,
            commands::anime::find_streams,
            commands::anime::test_torrent_site,
            commands::anime::play_episode,
            commands::anime::play_torrent_file,
            commands::downloads::candidate_files,
            commands::anime::play_local_file,
            commands::anime::skip_times,
            commands::anime::filler_episodes,
            commands::player::close_session,
            commands::player::save_position,
            commands::player::load_subtitle_file,
            commands::player::set_fullscreen,
            commands::player::is_fullscreen,
            commands::player::media_server,
            commands::player::save_screenshot,
            commands::cast::cast_devices,
            commands::cast::cast_start,
            commands::cast::cast_action,
            commands::cast::cast_stop,
            commands::cast::cast_now,
            commands::jimaku::jimaku_has_key,
            commands::jimaku::jimaku_set_key,
            commands::jimaku::jimaku_clear_key,
            commands::jimaku::jimaku_search,
            commands::jimaku::jimaku_load,
            commands::manga::source_search,
            commands::manga::source_chapters,
            commands::manga::source_links,
            commands::manga::link_source,
            commands::moving::source_usage,
            commands::moving::titles_on_source,
            commands::moving::match_title,
            commands::moving::move_titles,
            commands::manga::open_chapter,
            commands::manga::reader_progress,
            commands::manga::reader_prefs,
            commands::manga::set_reader_prefs,
            commands::manga::download_chapters,
            commands::manga::downloaded_chapters,
            commands::downloader::resolve_url,
            commands::downloader::download_preview,
            commands::downloader::queue_batch,
            commands::bookmarks::bookmarks,
            commands::bookmarks::add_bookmark,
            commands::bookmarks::remove_bookmark,
            commands::bookmarks::check_bookmarks,
            commands::bookmarks::chapter_feed,
            commands::bookmarks::check_chapters,
            commands::library::get_library,
            commands::library::library_entry,
            commands::library::library_stats,
            commands::library::custom_lists,
            commands::library::set_custom_lists,
            commands::library::set_status,
            commands::library::set_progress,
            commands::library::remove_entry,
            commands::library::media_note,
            commands::library::set_media_note,
            commands::library::custom_covers,
            commands::library::choose_cover,
            commands::library::clear_cover,
            commands::library::palette_search,
            commands::player::presence_watching,
            commands::player::presence_reading,
            commands::player::presence_clear,
            commands::player::stop_external,
            commands::player::choose_program,
            commands::playlists::playlists,
            commands::playlists::save_playlist,
            commands::playlists::delete_playlist,
            commands::playlists::play_playlist,
            commands::playlists::playlist_next,
            commands::remote::remote_status,
            commands::remote::remote_set_password,
            commands::remote::remote_sign_out_all,
            commands::remote::party_state,
            commands::remote::party_start,
            commands::remote::party_sync,
            commands::remote::party_stop,
            commands::debrid::debrid_set_key,
            commands::debrid::debrid_clear_key,
            commands::debrid::debrid_account,
            commands::debrid::debrid_list,
            commands::debrid::debrid_delete,
            commands::debrid::debrid_fetch,
            commands::debrid::debrid_play,
            commands::debrid::debrid_files,
            commands::debrid::debrid_play_file,
            commands::debrid::debrid_cached,
            commands::debrid::debrid_download,
            commands::clients::test_torrent_client,
            commands::clients::client_torrents,
            commands::clients::send_to_client,
            commands::clients::client_action,
            commands::airing::airing_schedule,
            commands::airing::behind_list,
            commands::airing::auto_rules,
            commands::airing::save_auto_rule,
            commands::airing::delete_auto_rule,
            commands::airing::auto_history,
            commands::airing::check_airing_now,
            commands::local::scan_local_library,
            commands::local::is_scanning,
            commands::local::local_library,
            commands::local::local_files_for,
            commands::local::match_local_series,
            commands::local::play_local_episode,
            commands::local::local_chapters,
            commands::novel::open_book,
            commands::novel::book_chapter,
            commands::novel::chapter_text,
            commands::novel::set_book_position,
            commands::mal::mal_state,
            commands::mal::mal_login,
            commands::mal::mal_login_url,
            commands::mal::mal_finish_login,
            commands::mal::mal_logout,
            commands::mal::mal_sync_now,
            commands::mal::mal_copy_library,
            commands::mal::mal_import,
            commands::kindle::kindle_has_password,
            commands::kindle::kindle_set_password,
            commands::kindle::kindle_test,
            commands::kitsu::kitsu_state,
            commands::kitsu::kitsu_login,
            commands::kitsu::kitsu_logout,
            commands::kitsu::kitsu_sync_now,
            commands::kitsu::kitsu_copy_library,
            commands::mangaupdates::mangaupdates_state,
            commands::mangaupdates::mangaupdates_login,
            commands::mangaupdates::mangaupdates_logout,
            commands::mangaupdates::mangaupdates_sync_now,
            commands::mangaupdates::mangaupdates_copy_library,
            commands::mangaupdates::mangaupdates_link,
            commands::shikimori::shikimori_state,
            commands::shikimori::shikimori_set_secret,
            commands::shikimori::shikimori_login,
            commands::shikimori::shikimori_finish_login,
            commands::shikimori::shikimori_logout,
            commands::shikimori::shikimori_sync_now,
            commands::shikimori::shikimori_copy_library,
            commands::simkl::simkl_state,
            commands::simkl::simkl_login,
            commands::simkl::simkl_cancel_login,
            commands::simkl::simkl_logout,
            commands::simkl::simkl_sync_now,
            commands::simkl::simkl_copy_library,
            commands::local::local_series_chapters,
            commands::auth::auth_state,
            commands::auth::anilist_login,
            commands::auth::anilist_pin_url,
            commands::auth::anilist_set_token,
            commands::auth::anilist_logout,
            commands::auth::sync_now,
            commands::downloads::list_downloads,
            commands::downloads::list_torrents,
            commands::downloads::add_torrent,
            commands::downloads::torrent_action,
            commands::downloads::delete_download,
            commands::downloads::retry_download,
            commands::downloads::pause_download,
            commands::downloads::open_downloads_folder,
            commands::extensions::list_extensions,
            commands::extensions::install_extension_url,
            commands::extensions::install_extension_file,
            commands::extensions::uninstall_extension,
            commands::extensions::toggle_extension,
            commands::extensions::reload_extensions,
            commands::extensions::repo_index,
            commands::settings::get_settings,
            commands::settings::save_settings,
            commands::settings::export_data,
            commands::settings::save_calendar,
            commands::settings::import_data,
            commands::settings::backup_status,
            commands::settings::backup_now,
            commands::settings::open_backups_folder,
            commands::settings::lock_status,
            commands::settings::lock_now,
            commands::settings::unlock,
            commands::settings::set_lock_password,
            commands::settings::clear_page_cache,
            commands::settings::detect_encoder,
            commands::settings::check_update,
            commands::settings::install_update,
            commands::settings::whats_new,
            commands::settings::dismiss_whats_new,
            commands::settings::app_info,
            commands::settings::open_logs_folder,
            commands::settings::choose_folder,
            commands::settings::page_cache_size,
            commands::settings::storage_usage,
            commands::settings::delete_manga_series,
            commands::settings::prune_downloads,
            commands::settings::test_dns,
            commands::history::history,
            commands::history::delete_history,
            commands::settings::choose_background,
            commands::settings::clear_background,
            commands::settings::post_download_command,
            commands::settings::set_post_download_command,
        ])
        .build(tauri::generate_context!())
        .expect("failed to build yomimi");

    app.run(|handle, event| {
        if let RunEvent::ExitRequested { .. } = event
            && let Some(state) = handle.try_state::<AppState>()
        {
            tauri::async_runtime::block_on(cast::stop(&state));
            state.hub.close_all();
            tauri::async_runtime::block_on(async {
                if tokio::time::timeout(std::time::Duration::from_secs(8), sync::push_all(&state))
                    .await
                    .is_err()
                {
                    tracing::warn!("sync on exit timed out");
                }
            });
        }
    });
}

/// WebKitGTK's GPU path through WSLg's D3D12 bridge fails and can hang the host display.
#[cfg(target_os = "linux")]
fn wsl_software_rendering() {
    let wsl = std::env::var_os("WSL_DISTRO_NAME").is_some()
        || std::fs::read_to_string("/proc/sys/kernel/osrelease")
            .is_ok_and(|r| r.to_lowercase().contains("microsoft"));
    if !wsl {
        return;
    }
    for key in [
        "LIBGL_ALWAYS_SOFTWARE",
        "WEBKIT_DISABLE_DMABUF_RENDERER",
        "WEBKIT_DISABLE_COMPOSITING_MODE",
    ] {
        if std::env::var_os(key).is_none() {
            // SAFETY: runs first thing in `run`, before any other thread exists.
            unsafe { std::env::set_var(key, "1") };
        }
    }
}
