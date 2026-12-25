#!/usr/bin/env python3
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "src-tauri" / "src"
OUT = SRC / "remote" / "dispatch.rs"

# What a browser signed in to remote access may call. Everything else answers "This only works in
# the desktop app", so a new command stays private until it is added here. Leave out commands that
# change accounts, keys, extensions, programs or the app itself.
ALLOWED = {
    "browse", "search_media", "media_details", "find_streams", "play_episode", "play_torrent_file",
    "candidate_files", "skip_times", "filler_episodes", "close_session", "save_position", "media_server",
    "jimaku_has_key", "jimaku_search", "jimaku_load", "source_search", "source_chapters", "source_links",
    "link_source", "open_chapter", "reader_progress", "reader_prefs", "set_reader_prefs", "download_chapters",
    "downloaded_chapters", "resolve_url", "download_preview", "queue_batch", "bookmarks", "add_bookmark",
    "remove_bookmark", "check_bookmarks", "get_library", "library_entry", "library_stats", "custom_lists",
    "set_custom_lists", "set_status", "set_progress", "remove_entry", "palette_search", "playlists",
    "save_playlist", "delete_playlist", "play_playlist", "playlist_next", "party_state", "party_start",
    "party_sync", "party_stop", "debrid_account", "debrid_list", "debrid_delete", "debrid_fetch",
    "debrid_play", "debrid_files", "debrid_play_file", "debrid_cached", "debrid_download", "client_torrents",
    "send_to_client", "client_action", "airing_schedule", "behind_list", "auto_rules", "save_auto_rule",
    "delete_auto_rule", "auto_history", "check_airing_now", "scan_local_library", "is_scanning",
    "local_library", "local_files_for", "match_local_series", "play_local_episode", "local_chapters",
    "open_book", "book_chapter", "chapter_text", "set_book_position", "mal_state", "mal_sync_now", "kitsu_state",
    "kitsu_sync_now", "simkl_state", "simkl_sync_now", "mangaupdates_state", "mangaupdates_sync_now", "shikimori_state", "shikimori_sync_now", "local_series_chapters", "auth_state", "sync_now",
    "list_downloads", "list_torrents", "add_torrent", "torrent_action", "delete_download", "retry_download",
    "pause_download", "list_extensions", "get_settings", "save_settings", "clear_page_cache", "check_update",
    "whats_new", "dismiss_whats_new", "app_info", "page_cache_size", "storage_usage", "delete_manga_series",
    "prune_downloads", "history", "delete_history", "media_note", "set_media_note",
    "custom_covers", "source_usage", "titles_on_source", "match_title", "move_titles",
    "chapter_feed", "check_chapters",
}
HOST_ONLY_BODY = ("pick_file", "pick_folder", "super::pick_", "super::save_", "save_file", ".dialog()", "dialog::", "opener", "open_path", "reveal_item")


def split_params(s):
    out, depth, cur = [], 0, ""
    for ch in s:
        if ch in "<([":
            depth += 1
        elif ch in ">)]":
            depth -= 1
        if ch == "," and depth == 0:
            out.append(cur)
            cur = ""
        else:
            cur += ch
    if cur.strip():
        out.append(cur)
    return [p.strip() for p in out if p.strip()]


def camel(name):
    head, *rest = name.split("_")
    return head + "".join(w.title() for w in rest)


def commands():
    lib = (SRC / "lib.rs").read_text()
    handler = lib[lib.index("generate_handler!["):]
    handler = handler[: handler.index("]")]
    return re.findall(r"commands::(\w+)::(\w+)", handler)


def signature(module, name):
    text = (SRC / "commands" / f"{module}.rs").read_text()
    m = re.search(r"(#\[tauri::command[^\]]*\])\s*pub async fn " + name + r"\s*\(", text)
    if not m:
        sys.exit(f"no async command {module}::{name}")
    snake = "snake_case" in m.group(1)
    start = m.end()
    depth, i = 1, start
    while depth:
        depth += {"(": 1, ")": -1}.get(text[i], 0)
        i += 1
    params = split_params(text[start : i - 1])
    body_start = text.index("{", i)
    depth, j = 1, body_start + 1
    while depth:
        depth += {"{": 1, "}": -1}.get(text[j], 0)
        j += 1
    return snake, params, text[body_start:j]


def entry(module, name):
    snake, params, body = signature(module, name)
    # The body check catches an allowed command that starts opening dialogs or programs.
    host_only = name not in ALLOWED or any(k in body for k in HOST_ONLY_BODY)
    if host_only or any("WebviewWindow" in p or "Window" in p.split(":", 1)[1] for p in params):
        return f'        "{name}" => Err(HOST_ONLY.into()),'
    fields, args = [], []
    for p in params:
        pname, ptype = [x.strip() for x in p.split(":", 1)]
        pname = pname.removeprefix("mut ").strip()
        if ptype.startswith("State<"):
            args.append("app.state()")
        elif ptype == "AppHandle":
            args.append("app.clone()")
        else:
            key = pname if snake else camel(pname)
            rename = f'#[serde(rename = "{key}")] ' if key != pname else ""
            fields.append((pname, ptype, rename))
            args.append(pname)
    call = f"crate::commands::{module}::{name}({', '.join(args)}).await"
    if not fields:
        return f'        "{name}" => to_json({call}),'
    decl = ", ".join(f"{r}{n}: {t}" for n, t, r in fields)
    names = ", ".join(n for n, _, _ in fields)
    return (
        f'        "{name}" => {{\n'
        f"            #[derive(Deserialize)]\n"
        f"            struct A {{ {decl} }}\n"
        f"            let A {{ {names} }} = serde_json::from_value(args).map_err(|e| e.to_string())?;\n"
        f"            to_json({call})\n"
        f"        }}"
    )


def main():
    names = {n for _, n in commands()}
    if unknown := ALLOWED - names:
        sys.exit(f"ALLOWED has commands that don't exist: {', '.join(sorted(unknown))}")
    entries = [entry(m, n) for m, n in commands()]
    code = f"""use serde::Deserialize;
use serde_json::Value;
use tauri::{{AppHandle, Manager}};
#[allow(unused_imports)]
use yomimi_core::*;

const HOST_ONLY: &str = "This only works in the desktop app.";

fn to_json<T: serde::Serialize>(r: crate::error::Result<T>) -> Result<Value, String> {{
    match r {{
        Ok(v) => serde_json::to_value(v).map_err(|e| e.to_string()),
        Err(e) => Err(e.0),
    }}
}}

pub async fn dispatch(app: &AppHandle, name: &str, args: Value) -> Result<Value, String> {{
    match name {{
{chr(10).join(entries)}
        other => Err(format!("Unknown command: {{other}}")),
    }}
}}
"""
    OUT.parent.mkdir(exist_ok=True)
    OUT.write_text(code)
    subprocess.run(["rustfmt", "--edition", "2024", str(OUT)], check=True)
    print(f"wrote {OUT.relative_to(ROOT)} ({len(entries)} commands)")


if __name__ == "__main__":
    main()
