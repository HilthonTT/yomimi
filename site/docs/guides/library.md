---
title: Library and AniList sync
description: How the yomimi library works, how progress is tracked and how it syncs with AniList.
---

# Library and AniList sync

The library is your list of anime and manga, with a status and progress for each title. It lives in a local database, so it works with or without an AniList account. When you're logged in, it stays in sync with your AniList lists.

## Adding and removing titles

- On a title's details page, click **Add to library**. The title is added as **Planning**.
- Starting to read or watch a title also adds it to the library.
- To remove a title, open the status menu on its details page and choose **Remove from library**, then confirm. When you're logged in to AniList, the title is deleted from your AniList account too, with its progress, score and notes. MyAnimeList, Kitsu, Simkl, MangaUpdates and Shikimori keep their copy.

![Searching for a title with Ctrl K, adding it to the library, setting its status and progress](/media/screenshots/howto-add.gif)

## Status and progress

Once a title is in your library, its details page shows a status menu and a progress counter.

| Status | Meaning |
| --- | --- |
| Watching / Reading | You're currently on it |
| Planning | You want to start it |
| Completed | You've finished it |
| Paused | On hold |
| Dropped | You stopped |
| Repeating | You're going through it again |

Use the **−** and **+** buttons next to the status to change progress by one episode or chapter. The counter shows the total when it's known, for example `Ep 5 / 12`.

Progress also moves forward on its own:

- **Manga:** a chapter counts as read when you reach its last page.
- **Anime:** an episode counts as watched once you've seen 85% of it.

Progress only moves forward this way. Reading an older chapter again doesn't lower it. To go back, use **−**, or select chapters and choose **Mark unread** (see [Selecting chapters](./reading#selecting-chapters)).

When you set a finished title to **Repeating**, its progress goes back to 0, so the new round is counted from the start. Finishing it sets it to **Completed** again.

## Notes {#notes}

Click **Add a note** on a title's details page to write something down about it, like where you stopped or who recommended it. It saves as you type. To delete a note, clear its text.

Notes are only kept in yomimi. They aren't sent to AniList or your other lists, and your AniList notes aren't shown here. A note stays if you remove the title from your library, and it's included in [backups](#backups).

## Custom covers {#custom-covers}

In the desktop app, point at the cover on a title's details page and click **Change cover** to use your own image instead: PNG, JPEG, WebP, GIF or AVIF, up to 20 MB. It shows everywhere the title does, including in browsers using [remote access](./remote). **Use original** goes back to AniList's cover.

yomimi keeps its own copy, so you can move or delete the image you picked. Covers are in the `covers` folder of yomimi's data folder and aren't included in backups, so copy that folder too when you move to another computer.

## The Library page

**Library** in the rail shows every title in your library. Use the **All**, **Anime** and **Manga** tabs to filter by type, and the chips underneath to filter by status. Each chip shows how many titles have that status.

Type in the search box to find a title by its English, romaji or native name. The menu next to it sorts the list by last update, title, your score, year, or the fewest episodes or chapters left to finish.

**Surprise me** opens a random title from the list you're looking at, for example your planned anime.

![The Library page with status chips and covers showing progress](./images/library.jpg)

Each cover shows your progress under the title, like `Ep 9 / 24`, and a bar along its bottom edge.

![Filtering the Library by status and by a custom list, then opening Stats](/media/screenshots/howto-library.gif)

### Custom lists {#custom-lists}

When you're logged in to AniList, your AniList custom lists appear under the status chips, with how many titles each one holds. Click a list to show only its titles, and click it again to show everything.

To put a title on a custom list, open its details page and click **Lists** next to the status menu, then tick the lists you want. The button shows up once the title is on your AniList list, and the change goes straight to AniList.

### Stats {#stats}

Click **Stats** at the top of the Library page to see:

- how many titles you have, how many episodes you've watched and chapters you've read,
- roughly how long you've spent watching, from each show's episode length,
- your mean score and how your scores are spread from 1 to 10,
- how your titles are split by status, and your most common genres and formats.

Stats come from your library in yomimi, so they work without an AniList account.

## Syncing with AniList

To connect your account, follow [Connect AniList](../getting-started#connect-anilist).

When you're logged in:

- Your AniList lists are pulled when you log in, each time yomimi starts and on the **Sync interval**. A title you delete on AniList is removed from yomimi too, unless it has changes that haven't been sent yet.
- Changes you make in yomimi are saved locally first, then pushed to AniList in the background on the **Sync interval** (1, 5, 15, 30 or 60 minutes; 5 by default) and when you close the app.
- Changes made while you're offline wait until the next successful sync.
- When a title is new in yomimi, or changed while you were logged out, it's compared with AniList first. Whichever is further along is kept, or the newer one if they're equal.
- A title with changes that haven't reached AniList yet shows **● not synced yet** on its details page.

**Settings → AniList** shows your account, how many changes are waiting to sync, when the last sync worked or why it failed, a **Sync now** button that pushes and pulls straight away, and **Log out**.

## Syncing with MyAnimeList

yomimi can send the same changes to MyAnimeList, alongside AniList or on its own. It can also import your MyAnimeList list. See [MyAnimeList sync](./myanimelist).

## Syncing with Kitsu

yomimi can also send your changes to [Kitsu](./kitsu).

## Syncing with MangaUpdates

Changes to manga can go to [MangaUpdates](./mangaupdates) too.

## Syncing with Shikimori

yomimi can also send your changes to [Shikimori](./shikimori).

## Backups

**Settings → Data → Backup** exports your library, progress, history, notes, playlists, bookmarks, auto-download rules, source links, reader options and settings to a JSON file, and imports them again. Passwords, API keys and account logins aren't included, so log in again after restoring on another computer. See the [settings reference](./settings#data).

yomimi also saves a backup every day while it's running and keeps the last 7. To restore one, click **Import** and pick a `yomimi-auto-….json` file from the backup folder shown in **Settings → Data**. The date and time in the name are in UTC. You can change how often they're made, how many are kept and where they go, or turn them off.
