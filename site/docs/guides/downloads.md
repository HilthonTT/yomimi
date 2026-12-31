---
title: Downloads and storage
description: The Downloader page, the built-in MangaDex source, chapter ranges, CBZ, EPUB, PDF and image output, bundles and volumes, the Downloads page, auto-download rules, and how to free space.
---

# Downloads and storage

This page covers what yomimi downloads, where it goes and how to free up space.

## The Downloads page

**Downloads** in the rail has a tab for each kind of download:

- **Torrents:** episodes downloading or seeding inside yomimi. Pause, resume or remove each one, and choose whether to keep or delete its files when you remove it. A notice at the top shows when yomimi is uploading to other peers.
- **Manga chapters:** queued, downloading, paused, finished and failed manga downloads. Each row shows the series, which chapters it holds (`Ch 12`, `Ch 1-10` or `Vol. 03`), the format, whether it's a single chapter, a bundle or a volume, and its progress. Pause a queued or running download and resume it later, retry a failed one, or remove it. Removing a finished download also deletes its file or folder.
- **qBittorrent** or **Transmission:** shown when you've set up a [torrent client](./watching#torrent-clients-and-debrid). Lists the torrents in yomimi's category.
- **Real-Debrid**, **TorBox** or **AllDebrid:** shown when you've set up a debrid service. Lists the torrents in your account, with **Download to this computer**. Folders inside a torrent are kept.

**Open folder** opens the download folder in your file manager.

## The Downloader {#the-downloader}

**Downloader** in the rail saves manga to files you can keep, copy to an e-reader or open in other apps.

1. **Find the series.** Paste a MangaDex link, or a link to any site one of your extensions supports, into **Paste a link** and click **Open**. A series link (`https://mangadex.org/title/…`) opens the series; a chapter link (`https://mangadex.org/chapter/…`) opens its series with that chapter already selected. Or pick a source under **or search a source**, type a title and click a result. Any enabled manga source works here, built in or an extension.
2. **Check the series.** yomimi shows the cover, the title, the source it comes from and the scanlation groups. **Save as** is the series name used for the folder and file names; change it if you like.
3. **Filter the chapters.** **Language** limits the list to one language. **Scanlation group** decides what happens when several groups released the same chapter: **Every release** lists them all, **One per chapter** keeps one of each, and **Prefer *group*** keeps that group's release where there is one and fills the gaps with others.
4. **Pick chapters.** Type a range in **Chapters**, tick chapters in the list, or use **Select all** and **Clear**. The count updates as you type, and a mistake in the range is shown in red.
5. **Choose the output.** Pick a format, how chapters are split into files, the reading direction and the file name. The line under **File name** shows the first file that will be made.
6. Click **Download**. The files are queued, and **Open Downloads** takes you to the queue.

### Chapter ranges {#chapter-ranges}

| You type | You get |
| --- | --- |
| `all` | Every chapter in the list |
| `5` | Chapter 5 only |
| `1,3,5-10` | Chapters 1, 3 and 5 to 10 |
| `1000-` | Chapter 1000 and everything after it |
| `2.5-4` | Chapters 2.5 to 4 |

Spaces don't matter. Ranges include both ends and any extra chapters between them, so `10-11` includes 10.5, but `1-10` doesn't include 10.5. Chapters are matched against the list after the language and group filters. Something that isn't a number, a range that ends before it starts, or an empty item between two commas is rejected with a message saying what's wrong.

### Formats {#formats}

| Format | What you get |
| --- | --- |
| CBZ | A zip of the page images with a `ComicInfo.xml` inside, for comic readers like Kavita, Komga, Tachiyomi forks and CDisplayEx. The default. |
| EPUB | A fixed-layout EPUB 3 book: one page per image, each sized to its image, with a table of contents listing every chapter. For e-readers and book apps. |
| PDF | One page per image, each sized to its image, with a bookmark per chapter. |
| Images | A plain folder of images named `000.jpg`, `001.jpg` and so on. |

The **reading direction** sets the page order of EPUB books and the PDF viewer preference (right to left by default), and the **Manga** field in `ComicInfo.xml`.

`ComicInfo.xml` holds the series, chapter number, title, volume, page count, the scanlation group (as **Translator** and **ScanInformation**) and, for titles opened from their details page, the AniList summary, genres and year.

PDF can't hold AVIF images. If a source serves AVIF pages, that download fails with a message suggesting CBZ; pick CBZ, EPUB or Images for it instead.

Chapters from a [novel source](./novels#online-novels) are text, so they're always saved as EPUB, with text that adapts to the screen instead of fixed pages. The Downloader suggests one bundle for them. An image that can't be fetched is left out.

### Bundles and volumes {#bundles-and-volumes}

**Files** decides how the selected chapters are split:

- **One per chapter** makes a file per chapter. The default.
- **One bundle** puts every selected chapter in a single file. In a CBZ or an image folder each chapter gets its own subfolder, like `001 - Chapter 1`; in an EPUB or PDF each chapter is an entry in the table of contents.
- **One per volume** makes a file per volume. Leave **Volumes** empty to use the volumes the source lists; chapters the source hasn't put in a volume yet are saved one per chapter. Or type the chapters in each volume, separated by `/`: `1-7/8-16` makes volume 1 from chapters 1 to 7 and volume 2 from chapters 8 to 16. Chapters outside every group are left out.

### File names {#file-names}

File names come from a template with these placeholders:

| Placeholder | Becomes |
| --- | --- |
| `{series}` | The series name from **Save as** |
| `{number}` | The first chapter's number, padded to four digits: `0012`, `0010.5` |
| `{title}` | The chapter title, for single chapters |
| `{group}` | The scanlation group, when there is only one |
| `{volume}` | The volume, padded to two digits: `03` |
| `{range}` | The chapters in the file, like `1-10` |

The defaults are `{series} - Ch {number}` for chapters, `{series} - {range}` for bundles and `{series} Vol. {volume}` for volumes, so a chapter is saved as `Series - Ch 0012.cbz`. Placeholders with nothing to fill them are dropped along with leftover separators and empty brackets, and characters that aren't allowed in file names are replaced with `_`.

Files go in a folder per series inside the `manga` folder of your download folder. Turn off **Folder per series** in **Settings → Downloads** to save straight into `manga`.

### Speed and the queue {#speed-and-the-queue}

The queue works on several files at once and fetches several pages of each at once, keeping the pages in order. A page that fails is tried again after a short pause that doubles each time. If any page still fails, the download is marked failed and can be retried. Pages are kept in a hidden `.unfinished` folder inside your download folder until the file is written, so a failed, paused or interrupted download continues after its last complete chapter. Files are written under a temporary name and only renamed when complete, so a half-finished download never looks like a finished one.

| Option | Default | Range |
| --- | --- | --- |
| Files at once | 3 | 1 to 5 |
| Pages at once | 6 per file | 1 to 10 |
| Retries per page | 3 | 0 to 10 |

Set the defaults in **Settings → Downloads**. Under **More options**, the Downloader page can change pages at once, retries, **Skip files that already exist** and **Put files in a folder named after the series** for one batch; files at once is always the setting's value.

With **Skip files that already exist** on (the default), a download whose file is already there is marked finished without downloading anything. A file that is already waiting in the queue isn't queued twice. When a file with the same name holds other chapters, the new one is saved next to it as `Name (2)`.

### Bookmarks {#bookmarks}

Click **Bookmark** next to a series on the Downloader page to keep it, whatever source it comes from and whether or not it's on AniList. Bookmarks appear as covers on the Downloader page; click one to open its chapters, or the **×** on its cover to remove it. **Check for new chapters** asks each source for its newest chapter and marks the series that have moved on since you last opened them with **New**. Opening the series clears the mark. Bookmarks are included in backups.

### After a download {#after-a-download}

**Settings → Downloads → After a download** takes a command that runs each time a file finishes, for example to copy it to an e-reader. It runs in your system shell (`sh` on macOS and Linux, `cmd` on Windows) with these environment variables:

| Variable | Value |
| --- | --- |
| `YOMIMI_FILE` | The file, or the folder for Images |
| `YOMIMI_FOLDER` | The folder it was saved in |
| `YOMIMI_SERIES` | The series name |
| `YOMIMI_CHAPTERS` | Chapter numbers, like `1,2,3` |
| `YOMIMI_FORMAT` | `cbz`, `epub`, `pdf` or `raw` |
| `YOMIMI_SOURCE` | The source id |

```sh
cp "$YOMIMI_FILE" /media/kobo/manga/
```

On Windows, write the variables as `%YOMIMI_FILE%`. The command doesn't run for files that were skipped because they already existed. If it fails or runs longer than 10 minutes, yomimi shows a message. The command can only be set in the desktop app, not over [remote access](./remote).

### Send to Kindle {#send-to-kindle}

yomimi can email each finished download to a Kindle. In **Settings → Downloads → Send to Kindle**:

1. Enter your **Kindle address**, which ends in `@kindle.com`, and the address to **Send from**. Approve that second address at Amazon, under **Manage Your Content and Devices → Preferences → Personal Document Settings**.
2. Save the password of the sending account. Gmail needs an [app password](https://support.google.com/mail/answer/185833). For another provider, change the **Mail server**.
3. Click **Test sign-in**, then turn on **Send every download**.

Amazon takes PDF and EPUB, so choose one of them as the format. Files over 18 MB aren't sent, because most mail servers refuse them; yomimi shows a message and keeps the file.

### From a title's page {#from-a-titles-page}

On a manga's details page:

- **Download unread** queues every chapter after your current progress.
- **Select**, then **Download**, queues the chapters you picked. See [Selecting chapters](./reading#selecting-chapters).

These use the defaults from **Settings → Downloads**. The reader opens downloaded chapters from disk instead of the source when they're CBZ files or image folders, including chapters inside bundles and volumes. EPUB and PDF files are for other apps; the reader fetches those chapters online. Novels are the exception: their chapters are saved together in one EPUB, unless the setting is one file per volume, and the [novel reader](./novels) opens them from it.

## Built-in MangaDex {#built-in-mangadex}

yomimi includes a MangaDex source that uses [MangaDex's official public API](https://api.mangadex.org/docs/). It appears as **MangaDex** in every source menu, and is on from the start.

- **Search** finds series by title. Pasting a series link into a search box works too.
- **Chapters** are listed in the languages set in **Settings → Downloads → MangaDex languages** (`en` by default; comma separated, like `en, es-la`; empty for every language). Chapters hosted on other sites and chapters with no pages are left out.
- **Pages** come from MangaDex's image servers. **MangaDex data saver** downloads smaller, compressed pages instead.
- **Credit.** The Downloader shows MangaDex and the scanlation groups, the details page notes that chapters come from MangaDex, and downloads record the group in `ComicInfo.xml`.
- **Rate limits.** yomimi spaces its requests to stay under MangaDex's limits and waits as long as MangaDex asks when it's told to slow down. Large series can take a moment to list.
- Adult titles are only included when **Settings → Data → Show adult content** is on.

Turn MangaDex off with its switch in **Settings → Downloads** or **Settings → Extensions**. yomimi isn't affiliated with MangaDex; see the [disclaimer](../disclaimer).

## Episodes

Click **Download** next to a stream to download an episode without playing it. Torrents you play are also downloaded as you watch. What happens to the files after you finish an episode depends on **Keep files after watching**; see [Seeding](./watching#seeding).

## Schedule and auto-download

**Schedule** in the rail has three views.

**Calendar** shows what airs this week, with a **Catch up** list of episodes that aired since you last watched. **Only my list** limits it to shows in your library. **Add to calendar** saves the coming episodes of those shows as an `.ics` file, which calendar apps like Google Calendar, Apple Calendar and Outlook can import. Saving and importing it again updates episodes that moved.

**New chapters** lists new chapters of manga with the status **Reading** or **Repeating**, and of your [bookmarks](#bookmarks). Click **Read** to open the first one you haven't read. Chapters you've read are dimmed, and they're listed for 60 days.

yomimi looks for them every 12 hours while it's running, on the source you read each title from. Change that next to **Check**, from every 3 hours to never, or click **Check now**. For a manga to be checked, pick its series on a source once from its details page. The first check of a title only notes where it is, so new chapters show up from the next one.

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
- **Downloads:** torrents and saved manga chapters. By default this is a `downloads` folder inside the data folder. Change it in **Settings → Playback → Torrents → Download folder**; the new folder is used after a restart. Torrents you already have stay in the folder they were saved in.
- **ffmpeg** and **Encoder:** the video converter in use.

## Storage manager

**Settings → Data → Storage** shows what yomimi keeps on this computer, as a bar split into saved chapters, page cache, other downloads and the database.

- **Clear cache** empties the page cache.
- **Clean up** forgets finished downloads whose files were moved or deleted.
- **Saved chapters by series** lists every series with downloaded chapters, with its file count and size. Click the bin icon next to a series, then **Delete**, to remove its downloads.

Your library and history live in the database and are never removed here.

## Page cache

Manga pages you read online are kept on disk so they open faster next time. Choose the maximum size in **Settings → Data → Page cache** (512 MB to 8 GB, 2 GB by default) and clear it with **Clear**.
