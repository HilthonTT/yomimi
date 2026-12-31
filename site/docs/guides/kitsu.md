---
title: Kitsu sync
description: Send your yomimi progress, statuses and scores to a Kitsu list.
---

# Kitsu sync

yomimi can keep your [Kitsu](https://kitsu.app) list up to date. When you change a status, a score or your progress in yomimi, the change is sent to Kitsu too. It works alongside AniList and MyAnimeList, or on its own.

## Log in

1. Open **Settings → AniList** and find the **Kitsu** card.
2. Enter the email and password of your Kitsu account and click **Log in with Kitsu**.

Your password goes straight to Kitsu and isn't saved. yomimi keeps the login token Kitsu sends back, in your system keychain, and renews it before it runs out.

Logging in doesn't change anything on Kitsu yet. Only changes you make from then on are sent. To send your whole library once, use **Copy** next to **Copy your library to Kitsu**. It overwrites what Kitsu has for those titles, so yomimi asks you to confirm.

## How syncing works

- Changes are sent in the background with your AniList sync, on the **Sync interval**, and when you close yomimi. **Sync now** sends them straight away.
- The card shows how many changes are still waiting.
- Titles are found on Kitsu through their AniList ID, or their MyAnimeList ID when Kitsu doesn't know the AniList one. Titles Kitsu doesn't have are skipped.
- Scores are converted to Kitsu's 1–10 scale in half steps. A title without a score keeps the one it has on Kitsu, unless yomimi sent it and you removed it since. **Repeating** is sent as **Currently watching** or **Currently reading** with the rewatch flag on.

yomimi only sends changes to Kitsu. It doesn't import your Kitsu list.

## Log out

Click **Log out** on the Kitsu card. yomimi forgets the token. Your Kitsu list stays as it is. Changes you make while logged out are sent when you log in to the same account again.
