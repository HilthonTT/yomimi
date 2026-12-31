<p align="center"><img src="assets/brand/banner.png" alt="yomimi" width="820"></p>

<p align="center">Read manga and stream anime in one app, with AniList sync.</p>

<p align="center"><a href="https://hilthontt.github.io/yomimi/">Website</a> · <a href="https://hilthontt.github.io/yomimi/docs/getting-started">Docs</a> · <a href="https://github.com/HilthonTT/yomimi/releases/latest">Download</a> · <a href="DISCLAIMER.md">Disclaimer</a></p>

yomimi is a desktop app for Windows, macOS and Linux, built with Rust, [Tauri 2](https://tauri.app)
and [Leptos](https://leptos.dev). It keeps your AniList lists in sync, streams anime straight from
torrents while they download, and reads manga with paged, double-page or long-strip layouts.

> [!IMPORTANT]
> yomimi does not provide, host or distribute any anime, manga or other media. The only source it
> ships with is the **built-in MangaDex source**, which uses MangaDex's official API. Torrent sites
> and other sources are added by you, through feeds and Lua extensions that are not affiliated with
> yomimi. You are responsible for getting media legally and for following the laws where you live.
> Read the [disclaimer](DISCLAIMER.md).

## Download

| Windows | macOS | Linux |
| --- | --- | --- |
| [Installer (.exe)](https://github.com/HilthonTT/yomimi/releases/latest/download/yomimi-windows-x64-setup.exe) | [Apple Silicon](https://github.com/HilthonTT/yomimi/releases/latest/download/yomimi-macos-apple-silicon.dmg) · [Intel](https://github.com/HilthonTT/yomimi/releases/latest/download/yomimi-macos-intel.dmg) | [AppImage](https://github.com/HilthonTT/yomimi/releases/latest/download/yomimi-linux-x86_64.AppImage) · [.deb](https://github.com/HilthonTT/yomimi/releases/latest/download/yomimi-linux-amd64.deb) · [.rpm](https://github.com/HilthonTT/yomimi/releases/latest/download/yomimi-linux-x86_64.rpm) |

These links always fetch the newest release. The builds are not code-signed yet; the [install guide](https://hilthontt.github.io/yomimi/docs/getting-started#install) explains the first-launch warning. Checksums are in the [release notes](https://github.com/HilthonTT/yomimi/releases/latest).

### Docker and command line

Run yomimi on a server and use it from a browser, with [compose.yaml](compose.yaml):

```bash
echo 'YOMIMI_REMOTE_PASSWORD=<at least 6 characters>' > .env
docker compose up -d   # then open http://localhost:43210
```

`yomimi-cli` follows and downloads manga without the app, on its own or in a small Docker image. See the
[Docker](https://hilthontt.github.io/yomimi/docs/guides/docker) and [command line](https://hilthontt.github.io/yomimi/docs/guides/cli) guides.

## Screenshots

| | |
|---|---|
| ![Home](docs/screenshots/home.png) | ![Browse anime](docs/screenshots/anime.png) |
| ![Anime details](docs/screenshots/details.png) | ![Manga details](docs/screenshots/manga-details.png) |
| ![Player streaming a torrent](docs/screenshots/player.png) | ![Reader](docs/screenshots/reader.png) |
| ![Search](docs/screenshots/search.png) | ![Library](docs/screenshots/library.png) |
| ![Settings](docs/screenshots/settings.png) | ![Downloads](docs/screenshots/downloads.png) |
| ![Novel reader](docs/screenshots/novel.png) | |

The player is streaming [*Sintel*](https://durian.blender.org/) (© Blender Foundation, [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/))
from its public torrent. The reader shows [*Pepper&Carrot*](https://www.peppercarrot.com/) episode 6 by David Revoy
([CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)), opened from a local folder.

## Features

- **AniList**
  - Browse trending, popular, seasonal and top titles, and search with <kbd>Ctrl</kbd>/<kbd>⌘</kbd> <kbd>K</kbd>.
  - Library with statuses, scores and progress. Changes work offline and sync in the background.
  - Your AniList custom lists show up as filters in the Library, and you can add a title to them from its page.
  - A stats page with titles, episodes and chapters, time watched, your score spread, and your top genres and formats.
- **MyAnimeList:** changes are sent to your MyAnimeList list too, with or without AniList. Import your MyAnimeList titles, or copy your whole library over.
- **Kitsu:** log in with your Kitsu email and password, and changes are sent to Kitsu as well.
- **Simkl:** log in with a code, and anime statuses, watched episodes and scores are sent to Simkl as well.
- **MangaUpdates:** log in with your username and password, and manga statuses, chapters and scores are sent to MangaUpdates as well.
- **Shikimori:** log in with your own Shikimori app, and changes to anime and manga are sent to Shikimori as well.
- **Anime**
  - Plays torrents while they download, or direct links and local files.
  - Debrid services (Real-Debrid, TorBox, AllDebrid, Premiumize and Debrid-Link) stream and download torrents from their servers. Finished torrents play straight from Downloads, and with TorBox or Premiumize, releases that are already cached are marked.
  - Searches the torrent sites you add (Nyaa-style or Tokyo Toshokan-style feeds) and ranks releases by resolution, preferred groups and seeders. **Play best release** starts the top one.
  - Videos the webview can't decode are converted on the fly by a bundled ffmpeg (hardware encoders when available).
  - Styled ASS/SSA subtitles with embedded fonts (JASSUB), and external subtitle files.
  - A second subtitle track at the top of the video, to read along in two languages.
  - Upscaling with Anime4K, for sharper lines on a large screen.
  - Play on a Chromecast or a TV with Google Cast, with subtitles, and control it from yomimi.
  - Audio track switching, skip intro and outro (AniSkip), next-episode autoplay and resume.
  - Filler and recap episodes are marked, and Next episode can skip filler.
  - Search Japanese subtitles on Jimaku from the subtitle menu (needs a free Jimaku API key).
  - Repeat a part of the episode, or go through it frame by frame.
  - Playback speed, subtitle timing, screenshots, picture-in-picture (where the system supports it) and gamepad control.
  - A sleep timer pauses at the end of the episode or after 15 to 90 minutes.
- **Manga**
  - Paged, double-page (wide spreads are detected, and pairs can be shifted by a page) and long-strip modes, with left-to-right or right-to-left reading.
  - Progress syncs as you read, and long strips reopen at the exact scroll position. Pages are cached for faster re-reading.
  - Auto-scroll for long strips with adjustable speed, double-click zoom and drag-to-pan for pages, and a chapter panel inside the reader.
  - Auto-next opens the following chapter after a short countdown, and the next chapter is fetched before you reach the end.
  - Lower the page brightness, or show pages in sepia, grey or inverted colors for reading at night.
  - A list of new chapters for the manga you're reading and your bookmarks, with notifications.
  - Select chapters to mark them read or unread, or to download them together. A Continue button picks up where you stopped.
- **Novels:** EPUB books and light novels from your folders open in a reader made for text, with a table of contents, adjustable size, spacing and width, serif or sans fonts, and dark, black, sepia and light themes. Books can be read aloud with your system's voices. Extensions can add online novels, and their chapters can be saved as EPUB. Your position is saved down to the paragraph.
- **Manga downloader**
  - Paste a MangaDex link or a link to any site your extensions support, or search any manga source, then pick chapters with ranges like `1-10`, `1,3,5-8` or `100-`.
  - Save as CBZ (with ComicInfo.xml), fixed-layout EPUB 3, PDF or a folder of images, right-to-left or left-to-right.
  - One file per chapter, one bundle for the whole selection, or one per volume, with file name templates.
  - Filter by language and scanlation group. Several files and pages download at once, with retries, pause and resume.
  - Bookmark series from any source, AniList or not, and check them for new chapters.
  - Run your own command after each download, for example to copy files to an e-reader, or email each file to a Kindle.
- **Built-in MangaDex:** search, chapters and pages through the official MangaDex API, credited to MangaDex and each scanlation group.
- **Notes and covers:** write something down about any title on its details page, or give it your own cover.
- **History:** recently read and watched titles, grouped by day, with search and resume.
- **Schedule:** what airs this week, which you can save to your calendar app as an `.ics` file.
- **Library:** search, sort by what's closest to being finished, or let **Surprise me** pick a title.
- **Remote access:** use yomimi from a browser on your network, start watch parties, and read your local library in KOReader, Panels, Chunky or any OPDS app, with page streaming for CBZ files.
- **Command line:** follow titles, download new chapters on a schedule, and fall back to a backup source when one is late or fails.
- **Extensions:** sandboxed Lua 5.4 scripts for any other site, installed from a URL, a file or a repository index. If a site closes, move your titles to another source together. See [extensions/README.md](extensions/README.md).
- **Other:** an incognito mode that leaves history, progress and lists alone, an app lock, a storage manager (page cache and saved chapters per series), DNS-over-HTTPS for sources and AniList, automatic backups, backup export and import, English, French and Japanese UI, in-app updates with release notes and a check at startup, keyboard shortcuts you can change for the player and reader, and an option to keep running in the system tray when the window is closed.

## Keyboard shortcuts

| Player                          |                 | Reader                                                |                                  |
| ------------------------------- | --------------- | ----------------------------------------------------- | -------------------------------- |
| <kbd>Space</kbd> / <kbd>K</kbd> | Play / pause    | <kbd>←</kbd> <kbd>→</kbd> / <kbd>A</kbd> <kbd>D</kbd> | Turn page (follows direction)    |
| <kbd>←</kbd> <kbd>→</kbd>       | Seek 5 s        | <kbd>Space</kbd> / <kbd>PgUp</kbd> <kbd>PgDn</kbd>    | Next page, or scroll a screen    |
| <kbd>↑</kbd> <kbd>↓</kbd>       | Volume          | <kbd>↑</kbd> <kbd>↓</kbd>                             | Scroll the long strip            |
| <kbd>M</kbd>                    | Mute            | <kbd>P</kbd>                                          | Auto-scroll (long strip)         |
| <kbd>F</kbd>                    | Fullscreen      | <kbd>+</kbd> <kbd>−</kbd> / <kbd>0</kbd>              | Zoom, or scroll speed in strip   |
| <kbd>S</kbd>                    | Cycle subtitles | <kbd>[</kbd> <kbd>]</kbd>                             | Previous / next chapter          |
| <kbd>N</kbd>                    | Next episode    | <kbd>C</kbd>                                          | Chapter panel                    |
| <kbd><</kbd> <kbd>></kbd>       | Slower / faster | <kbd>M</kbd> · <kbd>F</kbd> · <kbd>Tab</kbd>          | Layout · fullscreen · toolbar    |
| <kbd>Z</kbd> <kbd>X</kbd>       | Subtitles earlier / later | <kbd>Esc</kbd>                              | Reset zoom, close panels or back |
| <kbd>C</kbd>                    | Screenshot      | <kbd>O</kbd>                                          | Shift page pairs (double page)   |
| <kbd>P</kbd>                    | Picture-in-picture |                                                    |                                  |
| <kbd>U</kbd>                    | Upscaling          |                                                    |                                  |
| <kbd>,</kbd> <kbd>.</kbd>       | Previous / next frame |                                                 |                                  |
| <kbd>R</kbd>                    | Repeat a part      |                                                    |                                  |

A gamepad works in the player too: <kbd>A</kbd> or <kbd>Start</kbd> plays and pauses, the D-pad seeks 5 s and changes the volume, the bumpers seek 30 s, <kbd>X</kbd> cycles subtitles, <kbd>Y</kbd> toggles fullscreen, <kbd>RT</kbd> plays the next episode and <kbd>B</kbd> goes back.

## Building

### Prerequisites

- Rust (stable) with the WebAssembly target, plus Trunk and the Tauri CLI:

  ```bash
  rustup target add wasm32-unknown-unknown
  cargo install trunk tauri-cli --locked
  ```

- **Linux (Debian/Ubuntu):**

  ```bash
  sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev \
    libssl-dev libdbus-1-dev libxdo-dev build-essential \
    gstreamer1.0-plugins-good gstreamer1.0-plugins-bad gstreamer1.0-libav
  ```

  The GStreamer plugins are needed for H.264/AAC playback in WebKitGTK.

- **macOS:** `xcode-select --install`
- **Windows:** Visual Studio Build Tools with "Desktop development with C++". WebView2 is already present on Windows 10 and 11.

### Run

```bash
./scripts/fetch-ffmpeg.sh   # downloads the ffmpeg/ffprobe sidecars for your platform (once)
cargo tauri dev
```

`cargo tauri build` produces installers in `target/release/bundle/`.

### AniList login

Each build needs an AniList API client:

1. Create one at [anilist.co/settings/developer](https://anilist.co/settings/developer) with the redirect URL `yomimi://auth`.
2. Paste its ID in **Settings → AniList**, or bake in a default at build time with `YOMIMI_ANILIST_CLIENT_ID=<id>`.

### Simkl login

Simkl sync is optional and needs a Simkl app registered for **AUTH V2** at [simkl.com/settings/developer](https://simkl.com/settings/developer/). People can paste its client ID in **Settings → AniList → Simkl**, or bake in a default at build time with `YOMIMI_SIMKL_CLIENT_ID=<id>`. The device login needs no client secret.

### Release notes

The release workflow writes each release's notes from the `feat` and `fix` commit subjects since the previous tag (`scripts/release-notes.sh`). The app shows them before updating and in its **What's new** window, so keep commit subjects readable.

## Project layout

| Path             | Contents                                                                                                 |
| ---------------- | -------------------------------------------------------------------------------------------------------- |
| `src/`           | Leptos frontend (compiled to WebAssembly with Trunk), styled with Tailwind                               |
| `src-tauri/`     | Tauri app: commands, background sync and the download worker                                             |
| `crates/core`    | Shared types                                                                                             |
| `crates/store`   | SQLite storage and migrations                                                                            |
| `crates/anilist` | AniList GraphQL client                                                                                   |
| `crates/kitsu`   | Kitsu client for sending list updates                                                                    |
| `crates/simkl`   | Simkl client: device login and batched list updates                                                      |
| `crates/mangaupdates` | MangaUpdates client: finding series and list updates                                               |
| `crates/shikimori` | Shikimori client: OAuth login and list updates                                                          |
| `crates/cast` | Google Cast: finding TVs, talking to them and serving them the video                                          |
| `crates/engine` | What the app and the command line share: the download engine, chapter checks, Kindle email and secrets     |
| `crates/cli` | The command line, `yomimi-cli`                                                                         |
| `Dockerfile`, `docker/` | Images of the app and of the command line                                                   |
| `crates/sources` | Lua extension runtime and registry                                                                       |
| `crates/media`   | Torrents, ffmpeg pipeline, MKV subtitle and font extraction, page cache, CBZ, and the local media server |
| `extensions/`    | Extension templates and the API guide                                                                    |
| `assets/brand/`  | Logo, icon, banner and social preview, generated by `scripts/brand-png.sh`                                                 |
| `site/`          | Website and documentation (VitePress), built by `scripts/build-site.sh` and deployed by `.github/workflows/pages.yml` |
| `scripts/demo-source/` | Local test server and extensions for trying the reader and player without real sources       |

## Tests

```bash
cargo test --workspace --exclude yomimi-ui
cargo test -p yomimi-media --test pipeline -- --ignored   # end-to-end with the real ffmpeg sidecar
```

## License

[MIT](LICENSE). Release builds bundle a GPL build of ffmpeg as a separate program. Set
`FFMPEG_VARIANT=lgpl` when fetching the sidecars for an LGPL build (this drops the libx264 software encoder).
