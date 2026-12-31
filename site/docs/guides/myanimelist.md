---
title: MyAnimeList sync
description: Keep a MyAnimeList list up to date from yomimi, import your MyAnimeList titles and copy your library over.
---

# MyAnimeList sync

yomimi can keep your [MyAnimeList](https://myanimelist.net) list up to date. When you change a status, a score or your progress in yomimi, the change is sent to MyAnimeList too. It works with or without an AniList account, so you can use AniList, MyAnimeList or both.

yomimi's catalogue still comes from AniList. Titles are linked to MyAnimeList through the MyAnimeList ID that AniList keeps for each title, so nothing has to be matched by hand.

## 1. Create a MyAnimeList API client

MyAnimeList only lets apps log in through an API client. You make your own once; it takes a minute.

1. Log in to MyAnimeList in your browser and open [myanimelist.net/apiconfig](https://myanimelist.net/apiconfig). The **Open MyAnimeList** button in yomimi opens the same page.
2. Click **Create ID** and fill in the form:
   - **App Type:** `other`
   - **App Redirect URL:** exactly

     ```
     yomimi://mal
     ```

   - The other fields can be anything, like `yomimi` for the name and description.
3. Submit the form, then copy the **Client ID**. You don't need the client secret.

## 2. Log in

1. In yomimi, open **Settings → AniList** and scroll to **MyAnimeList**.
2. Paste the client ID into the **Client ID** field at the bottom of the card.
3. Click **Log in with MyAnimeList**. Your browser opens MyAnimeList's authorisation page.
4. Click **Allow**. The browser hands the login back to yomimi and your MyAnimeList name appears in the card.

![The MyAnimeList card before logging in, with the login button, the code field and the client ID field](./images/mal-login.jpg)

If the browser doesn't return to yomimi, it shows an error about a `yomimi://mal?code=…` address it couldn't open. Copy that whole address into the field under the login button and click **Connect**.

The login is stored in your system keychain, like the AniList token, and yomimi renews it on its own.

## What gets synced

Once you're logged in:

- Changing a title's **status**, **progress** or **score** in yomimi sends it to MyAnimeList. This includes progress that moves forward on its own when you finish a chapter or an episode.
- Changes are sent in the background on the same **Sync interval** as AniList (5 minutes by default), when you close yomimi, and when you click **Sync now**.
- Changes made while you're offline wait until the next sync.
- The card shows how many changes are still waiting.

![The MyAnimeList card when logged in, with Sync now, Import and Copy](./images/mal-connected.jpg)

Statuses map like this:

| yomimi | MyAnimeList |
| --- | --- |
| Watching / Reading | Watching / Reading |
| Planning | Plan to Watch / Plan to Read |
| Completed | Completed |
| Paused | On-Hold |
| Dropped | Dropped |
| Repeating | Watching / Reading, marked as rewatching or rereading |

Scores are rounded to MyAnimeList's 1 to 10 scale. A title without a score keeps the score it already has on MyAnimeList, unless yomimi sent that score and you removed it since.

Logging in doesn't change anything on MyAnimeList by itself: only titles you change in yomimi afterwards are sent. Removing a title from your yomimi library doesn't remove it from MyAnimeList.

Some titles exist on AniList but not on MyAnimeList, such as a few recent web releases. Changes to those stay in yomimi.

## Importing from MyAnimeList

**Import from MyAnimeList** adds every title on your MyAnimeList anime and manga lists that isn't in yomimi yet, with its status, progress and score. Titles already in your yomimi library are left as they are.

If you're also logged in to AniList, imported titles are sent to AniList on the next sync.

## Copying your library to MyAnimeList

**Copy library to MyAnimeList** sends every title in your yomimi library to MyAnimeList, and replaces the status, progress and score there with yomimi's. Use it once if you're moving from AniList, or to repair a MyAnimeList list that drifted apart. yomimi asks you to confirm first.

## Logging out

**Log out** in the MyAnimeList card removes the login from this computer. Your MyAnimeList list isn't changed. Changes you make while logged out are sent when you log in to the same account again. To revoke yomimi's access entirely, delete the API client on [myanimelist.net/apiconfig](https://myanimelist.net/apiconfig).

## Troubleshooting

**Log in with MyAnimeList is greyed out.** Paste your client ID into the **Client ID** field first.

**MyAnimeList shows an error page instead of the login.** Check that the client's **App Redirect URL** is exactly `yomimi://mal` and that you copied the client ID, not the secret.

**"MyAnimeList rejected the login."** The login expired or was revoked. Log out in the MyAnimeList card and log in again.

**A title never reaches MyAnimeList.** It probably has no MyAnimeList entry. Search for it on MyAnimeList to check.
