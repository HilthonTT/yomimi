---
title: Local files
description: Play and read anime and manga from folders on your own computer, and queue episodes in playlists.
---

# Local files

yomimi can play video files and read manga that are already on your computer. No extension is needed. Local files are matched to AniList, so they show up on the right details pages and count towards your progress.

Open **Local files** in the rail and use the **Anime** and **Manga** tabs.

## Adding folders

1. Click **Add folder** under **Anime folders** or **Manga folders** and choose a folder.
2. Click **Scan**. yomimi looks through the folder and matches what it finds to AniList by name.
   - **Anime:** video files anywhere inside the folder.
   - **Manga:** CBZ, ZIP and EPUB files, and folders of images.
3. Matched titles appear as a grid of covers.

![Local files on the Manga tab, with a folder and two titles that aren't matched yet](./images/local-manga.jpg)

To stop using a folder, click the remove button next to it.

Two options sit under the folder list:

- **Scan when yomimi starts:** on by default.
- **Prefer local files when playing and reading:** on by default. When an episode or chapter is in your local library, yomimi uses the file instead of asking a source.

## Fixing matches

Files that couldn't be matched automatically are listed under **Not matched**. Click **Match…**, search AniList and pick the right title, or click **Read** to open a manga or book without matching it. Titles that aren't on AniList, like most western comics and classic novels, can stay unmatched.

For anime, **Missing episodes** lists the episode numbers you don't have on disk for each matched series. Click one to open its details page.

## Playing and reading

Click a cover to open its details page. Episodes and chapters you have locally can be played or read from there, and the player and reader work as usual. EPUB books open in the [novel reader](./novels).

To play a single file that isn't in a library folder, open an anime's details page and click **Local file**.

## Playlists

On the **Anime** tab, **Playlists** lets you queue episodes from your local files and play them back to back.

1. Click **New playlist** and give it a name.
2. Choose a series, then use **Add all** or **Add unwatched** to add its episodes. Repeat for other series.
3. Reorder with **Move up** and **Move down**, then **Save playlist**.

Playing a playlist moves on to the next item when an episode ends, whatever the autoplay setting.

## Reading on other devices

With [remote access](./remote) on, reading apps such as KOReader can browse and download your local manga and books through yomimi's [OPDS catalog](./remote#opds-catalog).

## Torrent client downloads

If you send torrents to qBittorrent or Transmission, set **Save to** in the torrent client settings to one of your local anime folders, and turn on **Rescan the local library when a download finishes**. Finished episodes then show up here on their own. See [Torrent clients and debrid](./watching#torrent-clients-and-debrid).
