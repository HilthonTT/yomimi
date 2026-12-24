---
title: MangaUpdates sync
description: Send your yomimi manga progress, statuses and scores to MangaUpdates lists.
---

# MangaUpdates sync

yomimi can keep your [MangaUpdates](https://www.mangaupdates.com) lists up to date. When you change the status, score or progress of a manga in yomimi, the change is sent to MangaUpdates too. It works alongside AniList and the other services, or on its own. MangaUpdates doesn't track anime, so anime changes aren't sent.

## Log in

1. Open **Settings → AniList** and find the **MangaUpdates** card.
2. Enter your MangaUpdates username and password and click **Log in with MangaUpdates**.

Your password goes straight to MangaUpdates and isn't saved. yomimi keeps the login token MangaUpdates sends back, in your system keychain. When it runs out, the card asks you to log in again.

Logging in doesn't change anything on MangaUpdates yet. Only changes you make from then on are sent. To send all your manga once, use **Copy** next to **Copy your manga to MangaUpdates**. It overwrites what MangaUpdates has for them, so yomimi asks you to confirm.

## How syncing works

- Changes are sent in the background with your AniList sync, on the **Sync interval**, and when you close yomimi. **Sync now** sends them straight away.
- MangaUpdates limits how often lists can change, so sending takes a few seconds, and copying a large library several minutes.
- Chapters are sent as whole numbers. Volumes aren't sent.
- Scores are sent as your MangaUpdates rating, from 1 to 10.

| yomimi status | MangaUpdates list |
| --- | --- |
| Reading, Rereading | Reading |
| Planning | Wish |
| Completed | Complete |
| Paused | On Hold |
| Dropped | Unfinished |

A series you already have on one of your own lists of the same type stays there.

yomimi only sends changes to MangaUpdates. It doesn't import your lists.

## Manga that aren't found {#manga-that-arent-found}

yomimi finds each manga on MangaUpdates by its title, type and year, and only accepts an exact title. The ones it isn't sure about are listed on the card. Click **Search**, open the right series, then paste its address and click **Match**.

## Log out

Click **Log out** on the MangaUpdates card. yomimi forgets the token. Your lists stay as they are. Changes you make while logged out are sent when you log in to the same account again.
