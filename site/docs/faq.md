---
title: FAQ
description: Frequently asked questions about yomimi.
---

# Frequently asked questions

Short answers, with links to the guides for more. For things that went wrong, see [Troubleshooting](./troubleshooting).

## General

### What is yomimi?

A desktop app for Windows, macOS and Linux to read manga and watch anime in one place, with AniList sync. It's built with Rust, [Tauri](https://tauri.app) and [Leptos](https://leptos.dev).

### Is it free?

Yes. yomimi is open source under the [MIT License](https://github.com/HilthonTT/yomimi/blob/main/LICENSE), with no ads or account of its own.

### Where does the anime and manga come from?

yomimi hosts no content. It includes one built-in manga source, MangaDex, which it reaches through MangaDex's official public API and credits along with each chapter's scanlation group. For anything else you can read and play files from your own computer, or install Lua extensions that connect to sites you choose. Extensions are written and published by third parties, and you're responsible for the ones you install and how you use them. See the [disclaimer](./disclaimer).

### Why is MangaDex the only built-in source?

MangaDex offers an official public API meant for apps like this one, so yomimi can use it without scraping and while respecting its rate limits. Other sites come through extensions, so what you access beyond that is your choice, under the rules that apply to you. You can turn MangaDex off in **Settings → Downloads**. yomimi is a client: the reader, player, library and sync are the same whatever source you use.

### Can I download manga to read elsewhere?

Yes. The **Downloader** page takes a MangaDex link or a search on any manga source, and saves chapters as CBZ, EPUB, PDF or plain images, one per chapter, bundled, or by volume. See [Downloads and storage](./guides/downloads#the-downloader).

### Is there a mobile version?

No, yomimi is a desktop app. With [remote access](./guides/remote) turned on, you can use it from a phone or tablet browser on the same network while your computer runs it, and reading apps like KOReader can download your manga and books through its [OPDS catalog](./guides/remote#opds-catalog).

### Which languages does the interface support?

English, French and Japanese. Change it in **Settings → Data → Language**.

### How do I update yomimi?

yomimi looks for a new version when it starts and shows a notice when one is out. Click **Install … and restart**: yomimi downloads the update, installs it and opens again. **Settings → About → Check for updates** checks by hand, and **Settings → About → Check for updates at startup** turns the automatic check off. After an update, a **What's new** window lists the changes once.

You can also download the latest release from the [download page](/download) and install it over the existing one. You don't need to uninstall first. Your library and settings are kept in the data folder.

### Why does Windows or macOS warn me when I open it?

The builds aren't code-signed or notarised yet. See [Install](./getting-started#install) for the one-time steps.

### How do I check that a download is genuine?

When a release includes SHA-256 checksums, they're linked in the file table on the [download page](/download). Compare them with the output of `sha256sum` on Linux, `shasum -a 256` on macOS or `Get-FileHash` in PowerShell on Windows.

## AniList and the library

### Do I need an AniList account?

No. Browsing, searching, reading, watching and your local library all work without one. Logging in syncs your statuses and progress with AniList.

### Does it work with MyAnimeList?

Yes. yomimi can send your changes to a MyAnimeList list, import titles from it, and copy your library over, with or without AniList. You need your own MyAnimeList API client, which takes a minute to create. See [MyAnimeList sync](./guides/myanimelist).

### Why do I need my own AniList client ID?

AniList requires every app that logs in to have an API client. Some builds include one; if yours doesn't, creating one takes a minute. See [Connect AniList](./getting-started#connect-anilist).

### Where is my AniList token stored?

In your system keychain. On Linux sessions without a secret service, it's kept in a file only your user can read. It isn't included in backups.

### Does it work offline?

Yes. Your library, history, downloaded chapters and local files are on your computer, and changes are synced to AniList when you're back online. Home and the Anime and Manga pages show the lists they last loaded. **Settings → Data → Offline mode** stops new searches, syncs and downloads. See [what still uses the network](./guides/settings#offline-mode).

### Can I back up my library?

Yes. **Settings → Data → Backup → Export** saves your library, progress, history, notes, playlists, bookmarks, auto-download rules, source links, reader options and settings as a JSON file, and **Import** restores it.

## Sources and extensions

### How do I add a source?

Install an extension in **Settings → Extensions**, from a repository, a URL or a file. See [Extensions](./guides/extensions).

### Are extensions safe?

They run in a sandbox: they can make web requests and parse pages, but can't read your files, run programs or load other code. They can still send requests to any site, so only install extensions from people you trust.

### Can I write my own?

Yes. Extensions are short Lua scripts. Start from the templates and the API in [Writing extensions](./guides/writing-extensions).

### Can I try yomimi without any real source?

Yes. The repository has a demo server that generates numbered test pages and short test episodes. See [Testing without a real source](./guides/writing-extensions#testing-without-a-real-source).

## Reading

### Which reading modes are there?

Paged, double page and long strip, right-to-left or left-to-right. See [Reading manga](./guides/reading).

### Can I read offline?

Yes. Download chapters as CBZ files from a manga's details page, and they open from disk. See [Downloading chapters](./guides/reading#downloading-chapters).

### Can I read manga I already have?

Yes. Add the folder in **Local files**. CBZ, ZIP and EPUB files and folders of images are matched to AniList by name. See [Local files](./guides/local-files).

### Can I read novels and light novels?

Yes. EPUB files in your manga folders open in a reader made for text, with a table of contents, adjustable text size, spacing and width, and dark, black, sepia and light themes. See [Reading novels](./guides/novels).

### Can I read my library on an e-reader or tablet?

Yes, through OPDS. Turn on remote access and add yomimi's catalog to KOReader, Panels, Chunky or another OPDS app. See [OPDS catalog](./guides/remote#opds-catalog).

## Watching

### Does yomimi upload while I watch torrents?

Yes, by default. While a torrent is active and seeding is on, yomimi shares the pieces you've downloaded with other peers, only while the app is open. Turn it off or limit it in **Settings → Playback → Torrents**. See [Seeding](./guides/watching#seeding).

### Can I avoid torrents?

Extensions can return direct video links instead. You can also play local files, or use a debrid service so torrents are downloaded on its servers. See [Torrent clients and debrid](./guides/watching#torrent-clients-and-debrid).

### Can I use mpv or VLC?

Yes, and MPC-HC or MPC-BE too. Choose it in **Settings → Playback → External player**. yomimi still follows your progress.

### Why does it say "Converting video for playback"?

The video uses a format the system webview can't play, such as HEVC. yomimi converts it on the fly with a bundled ffmpeg. See [Video conversion](./guides/watching#video-conversion).

### Where do skip times come from?

From [AniSkip](https://aniskip.com), when it has timestamps for the episode.

## Help

### I found a bug. Where do I report it?

Open an issue on [GitHub](https://github.com/HilthonTT/yomimi/issues). Include your system, yomimi version and the steps to reproduce it, and [logs](./troubleshooting#getting-logs) if you can.
