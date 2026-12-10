---
title: Downloads and storage
description: The Downloads page, manga chapter downloads, auto-download rules, and how to see and free the space yomimi uses.
---

# Downloads and storage

This page covers what yomimi downloads, where it goes and how to free up space.

## The Downloads page

**Downloads** in the rail has a tab for each kind of download:

- **Torrents:** episodes downloading or seeding inside yomimi. Pause, resume or remove each one, and choose whether to keep or delete its files when you remove it. A notice at the top shows when yomimi is uploading to other peers.
- **Manga chapters:** queued, downloading, finished and failed chapter downloads. Failed downloads can be retried.
- **qBittorrent** or **Transmission:** shown when you've set up a [torrent client](./watching#torrent-clients-and-debrid). Lists the torrents in yomimi's category.
- **Real-Debrid**, **TorBox** or **AllDebrid:** shown when you've set up a debrid service. Lists the torrents in your account, with **Download to this computer**.

**Open folder** opens the download folder in your file manager.

## Manga chapters

Chapters are saved as CBZ files, one per chapter, with a `ComicInfo.xml` inside so other comic readers show the right series and chapter. They go in a folder per series inside the `manga` folder of your download folder, named like `Series - Ch 0012.cbz`.

To download chapters:

- Click **Download unread** on a manga's details page to queue every chapter after your current progress.
- Or use **Select**, tick chapters and click **Download**. See [Selecting chapters](./reading#selecting-chapters).

The reader opens downloaded chapters from disk instead of the source.

## Episodes

Click **Download** next to a stream to download an episode without playing it. Torrents you play are also downloaded as you watch. What happens to the files after you finish an episode depends on **Keep files after watching**; see [Seeding](./watching#seeding).

## Schedule and auto-download

**Schedule** in the rail has two views.

**Calendar** shows what airs this week, with a **Catch up** list of episodes that aired since you last watched. **Only my list** limits it to shows in your library.

**Auto-download** downloads new episodes of shows you follow as they air. yomimi checks AniList every 15 minutes. When a new episode of a show with a rule airs, it searches your anime extensions and downloads the best release that passes the rule's filters.

To add a rule, click **Auto-download** on an airing show's details page, or **Add rule** in the Auto-download view. A rule has:

| Option | Description |
| --- | --- |
| Extension | **All anime extensions**, or one in particular |
| Quality | **Any quality**, or one resolution |
| Must contain | Words the release name must include, comma separated, for example a release group |
| Must not contain | Words that rule a release out |
| Start from episode | The first episode to download |
| Wait after airing (minutes) | How long to wait after an episode airs before searching |

Three switches at the top apply to all rules: **Download automatically**, **Notify me about new episodes** and **Notify me when a download starts**. **Check now** runs a check straight away, and **Recent activity** lists what was downloaded or failed.

To send automatic downloads to your torrent client or debrid service instead, turn on **Use for auto-downloads** in its settings.

## Where files are stored

**Settings → About → Paths** shows:

- **Data:** the database (your library, history and settings), installed extensions and other app data.
- **Downloads:** torrents and saved manga chapters. By default this is a `downloads` folder inside the data folder. Change it in **Settings → Playback → Torrents → Download folder**; the new folder is used after a restart.
- **ffmpeg** and **Encoder:** the video converter in use.

## Storage manager

**Settings → Data → Storage** shows what yomimi keeps on this computer, as a bar split into saved chapters, page cache, other downloads and the database.

- **Clear cache** empties the page cache.
- **Clean up** forgets finished downloads whose files were moved or deleted.
- **Saved chapters by series** lists every series with downloaded chapters, with its file count and size. Click the bin icon next to a series, then **Delete**, to remove its downloads.

Your library and history live in the database and are never removed here.

## Page cache

Manga pages you read online are kept on disk so they open faster next time. Choose the maximum size in **Settings → Data → Page cache** (512 MB to 8 GB, 2 GB by default) and clear it with **Clear**.
