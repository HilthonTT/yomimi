mod commands;
mod error;
mod state;
mod sync;
mod token;
mod worker;

use tauri::{Emitter, Manager, RunEvent};
use tauri_plugin_deep_link::DeepLinkExt;

pub use state::AppState;

pub fn run() {
    #[cfg(target_os = "linux")]
    wsl_software_rendering();

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,librqbit=warn,librqbit_dht=warn,tracker_comms=warn".into()),
        )
        .init();

    let mut builder = tauri::Builder::default();

    // Must be first: a second launch (e.g. from a yomimi:// link) forwards its URL here.
    #[cfg(any(windows, target_os = "linux"))]
    {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }));
    }

    let app = builder
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let handle = app.handle().clone();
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
                        if let Err(e) = commands::auth::handle_redirect(&h, url.as_str()).await {
                            let _ = h.emit("toast", format!("AniList login failed: {e}"));
                        }
                    });
                }
            });

            sync::spawn(handle.clone());
            worker::spawn(handle.clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::anime::browse,
            commands::anime::search_media,
            commands::anime::media_details,
            commands::anime::find_streams,
            commands::anime::play_episode,
            commands::anime::play_torrent_file,
            commands::anime::play_local_file,
            commands::anime::skip_times,
            commands::player::close_session,
            commands::player::save_position,
            commands::player::load_subtitle_file,
            commands::player::set_fullscreen,
            commands::player::is_fullscreen,
            commands::player::media_server,
            commands::manga::source_search,
            commands::manga::source_chapters,
            commands::manga::source_links,
            commands::manga::link_source,
            commands::manga::open_chapter,
            commands::manga::reader_progress,
            commands::manga::reader_prefs,
            commands::manga::set_reader_prefs,
            commands::manga::download_chapters,
            commands::manga::downloaded_chapters,
            commands::library::get_library,
            commands::library::library_entry,
            commands::library::set_status,
            commands::library::set_progress,
            commands::library::remove_entry,
            commands::library::palette_search,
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
            commands::settings::import_data,
            commands::settings::clear_page_cache,
            commands::settings::detect_encoder,
            commands::settings::check_update,
            commands::settings::install_update,
            commands::settings::app_info,
            commands::settings::choose_folder,
            commands::settings::page_cache_size,
        ])
        .build(tauri::generate_context!())
        .expect("failed to build yomimi");

    app.run(|handle, event| {
        if let RunEvent::ExitRequested { .. } = event
            && let Some(state) = handle.try_state::<AppState>()
        {
            state.hub.close_all();
            tauri::async_runtime::block_on(async {
                let push = sync::push(&state);
                if tokio::time::timeout(std::time::Duration::from_secs(5), push).await.is_err() {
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
