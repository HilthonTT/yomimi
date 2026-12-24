---
title: Shikimori sync
description: Send your yomimi progress, statuses and scores to a Shikimori list.
---

# Shikimori sync

yomimi can keep your [Shikimori](https://shikimori.io) list up to date. When you change the status, score or progress of an anime or manga in yomimi, the change is sent to Shikimori too. It works alongside AniList and the other services, or on its own.

Shikimori uses MyAnimeList's IDs, and AniList knows the MyAnimeList ID of its titles, so nothing has to be matched by hand. You don't need a MyAnimeList account.

## 1. Create a Shikimori app

Shikimori only lets apps log in through an app registered on the site. You make your own once.

1. Log in to Shikimori in your browser and open [shikimori.io/oauth/applications](https://shikimori.io/oauth/applications). The **Open Shikimori** button in yomimi opens the same page.
2. Create an application. The name can be anything, except that the redirect URL has to be exactly:

   ```
   yomimi://shikimori
   ```

3. If you can choose what the app may do, allow `user_rates`. That's your list, and all yomimi asks for.
4. Copy the client ID, and the client secret if you get one.

## 2. Log in

1. In yomimi, open **Settings → AniList** and scroll to **Shikimori**.
2. Paste the client ID into the **Client ID** field. If you have a client secret, paste it below and click **Save**.
3. Click **Log in with Shikimori**. Your browser opens Shikimori's authorisation page.
4. Allow the app. The browser hands the login back to yomimi and your Shikimori name appears in the card.

If the browser doesn't return to yomimi, it shows an error about a `yomimi://shikimori?code=…` address it couldn't open. Copy that whole address into the field under the login button and click **Connect**.

The login and the client secret are stored in your system keychain, and yomimi renews the login on its own.

Logging in doesn't change anything on Shikimori yet. Only changes you make from then on are sent. To send your whole library once, use **Copy** next to **Copy your library to Shikimori**. It overwrites the status, progress and score Shikimori has for those titles, so yomimi asks you to confirm.

## How syncing works

- Changes are sent in the background with your AniList sync, on the **Sync interval**, and when you close yomimi. **Sync now** sends them straight away.
- Shikimori limits how many requests an app can make, so copying a large library takes several minutes.
- Episodes and chapters are sent as whole numbers. Volumes aren't sent.
- Scores are rounded to a whole number from 1 to 10. A title without a score in yomimi keeps the one it has on Shikimori, unless yomimi sent that score.
- Titles that aren't on Shikimori are skipped.

| yomimi status | Shikimori status |
| --- | --- |
| Watching / Reading | Watching |
| Planning | Planned |
| Completed | Completed |
| Paused | On hold |
| Dropped | Dropped |
| Repeating | Rewatching |

Shikimori marks a title as completed by itself when your progress reaches its last episode or chapter.

yomimi only sends changes to Shikimori. It doesn't import your list, and removing a title from yomimi leaves it on Shikimori.

## Log out

Click **Log out** on the Shikimori card. yomimi forgets the login. Your list stays as it is. Changes you make while logged out are sent when you log in to the same account again.
