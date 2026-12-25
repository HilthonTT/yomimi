---
title: Simkl sync
description: Send your yomimi anime statuses, watched episodes and scores to a Simkl list.
---

# Simkl sync

yomimi can keep your [Simkl](https://simkl.com) anime list up to date. When you change the status, score or progress of an anime in yomimi, the change is sent to Simkl too. It works alongside AniList, MyAnimeList and Kitsu, or on its own. Simkl doesn't track manga, so manga changes aren't sent.

## Set up a Simkl app

Simkl only lets in apps registered by their owner, so yomimi needs a client ID from you, the same way MyAnimeList does. Builds that come with one skip this part.

1. Open the [Simkl developer settings](https://simkl.com/settings/developer/) and create a new app.
2. Register it for **AUTH V2**. Apps registered for the older AUTH V1 can't log in from yomimi.
3. Copy the app's **client ID**.
4. Open **Settings → AniList**, find the **Simkl** card and paste the ID in the **Client ID** field.

yomimi never needs the app's client secret.

## Log in

1. Click **Log in with Simkl** on the Simkl card.
2. yomimi shows a code like `BDWP-HQPK` and opens Simkl's page in your browser, usually with the code filled in. If the page doesn't open, click **Open Simkl**.
3. On Simkl, approve yomimi and allow it to change your list. The card switches to your account a few seconds later.

The code works for 15 minutes. **Cancel** stops waiting. If you only allow yomimi to read your list, the login is refused, because yomimi couldn't send anything.

yomimi keeps the login token in your system keychain and renews it before it runs out. A login stays valid as long as yomimi syncs at least once every six months.

Logging in doesn't change anything on Simkl yet. Only changes you make from then on are sent. To send all your anime once, use **Copy** next to **Copy your anime to Simkl**. It overwrites what Simkl has for those titles, so yomimi asks you to confirm.

## How syncing works

- Changes are sent in the background with your AniList sync, on the **Sync interval**, and when you close yomimi. **Sync now** sends them straight away.
- The card shows how many anime are still waiting.
- Titles are found on Simkl through their AniList ID and MyAnimeList ID. Titles Simkl doesn't have are skipped.
- Progress is sent as watched episodes: moving from episode 3 to 5 marks episodes 4 and 5. Lowering your progress unmarks the episodes after it. The first time you change an anime you had before logging in, all the episodes you've watched are marked. Watching an anime again keeps the marks Simkl has.
- Scores are rounded to Simkl's 1–10 scale. Clearing a score removes the rating on Simkl. **Repeating** is sent as **Watching**, and **Paused** as **On hold**.
- Simkl accepts about one change request a second, so yomimi sends changes in batches of up to 100 anime.

yomimi only sends changes to Simkl. It doesn't import your Simkl list.

## Log out

Click **Log out** on the Simkl card. yomimi forgets the token. Your Simkl list stays as it is. Changes you make while logged out are sent when you log in to the same account again. To remove yomimi's access completely, revoke it in Simkl's connected apps settings.
