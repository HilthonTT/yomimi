---
title: Settings reference
description: Every option in yomimi's Settings page, tab by tab, with defaults.
---

# Settings reference

**Settings** is at the bottom of the rail. It has ten tabs: AniList, Appearance, Playback, Reader, Shortcuts, Downloads, Extensions, Remote access, Data and About. Changes are saved as soon as you make them.

## AniList

### Account

When you're logged out, this card has **Log in with AniList** and an **Access token** field for pasting the token if the browser doesn't hand the login back. When you're logged in, it shows your name and avatar, how many changes are waiting to sync, **Sync now** and **Log out**. See [Connect AniList](../getting-started#connect-anilist).

### API client

| Option | Default | Description |
| --- | --- | --- |
| Client ID | Empty, unless the build includes one | The ID of your AniList API client. Its redirect URL must be `yomimi://auth`. **Open AniList** opens the developer settings. |
| Sync interval | 5 min | How often local changes are sent to your connected lists and your AniList lists are pulled: 1, 5, 15, 30 or 60 minutes. |

### MyAnimeList

Sends the changes you make in yomimi to a MyAnimeList list. See [MyAnimeList sync](./myanimelist).

| Option | Default | Description |
| --- | --- | --- |
| Client ID | Empty | The ID of your MyAnimeList API client, with the app type `other` and the redirect URL `yomimi://mal`. **Open MyAnimeList** opens the API settings. |

When you're logged out, the card has **Log in with MyAnimeList** and a field for pasting the `yomimi://mal?code=…` address if the browser doesn't hand the login back. When you're logged in, it shows your name, how many changes are waiting, **Sync now**, **Log out**, **Import from MyAnimeList** and **Copy library to MyAnimeList**.

### Kitsu

Sends the changes you make in yomimi to Kitsu. Log in with your Kitsu email and password. When you're logged in, the card shows your name, how many changes are waiting, **Sync now**, **Log out** and **Copy your library to Kitsu**. See [Kitsu sync](./kitsu).

### Simkl

Sends the changes you make to anime in yomimi to Simkl. See [Simkl sync](./simkl).

| Option | Default | Description |
| --- | --- | --- |
| Client ID | Empty, unless the build includes one | The ID of your Simkl app, registered for AUTH V2. **Open Simkl** opens the developer settings. |

When you're logged out, the card has **Log in with Simkl**. While a login waits for approval, it shows the code to enter on Simkl, **Open Simkl** and **Cancel**. When you're logged in, it shows your name, how many anime are waiting, **Sync now**, **Log out** and **Copy your anime to Simkl**.

### MangaUpdates

Sends the changes you make to manga in yomimi to MangaUpdates. Log in with your MangaUpdates username and password. When you're logged in, the card shows your name, how many manga are waiting, **Sync now**, **Log out**, **Copy your manga to MangaUpdates** and the manga that weren't found. See [MangaUpdates sync](./mangaupdates).

### Shikimori

Sends the changes you make in yomimi to Shikimori. See [Shikimori sync](./shikimori).

| Option | Default | Description |
| --- | --- | --- |
| Client ID | Empty | The ID of your Shikimori app, with the redirect URL `yomimi://shikimori`. **Open Shikimori** opens the page where you create it. |
| Client secret | Empty | The app's secret, if it has one. It's kept in your system keychain. |

When you're logged out, the card has **Log in with Shikimori** and a field for pasting the `yomimi://shikimori?code=…` address if the browser doesn't hand the login back. When you're logged in, it shows your name, how many changes are waiting, **Sync now**, **Log out** and **Copy your library to Shikimori**.

## Appearance

| Option | Default | Description |
| --- | --- | --- |
| Accent colour | Indigo | Used for buttons, highlights and progress bars. Choose from indigo, violet, plum, crimson, red, orange, grass, teal and cyan. |
| Background image | None | An image shown softly behind the app. It's copied into yomimi's data folder. **Remove** takes it away. |
| Visibility | 25% | How strongly the background image shows through, from 5% to 80%. |
| Blur | On | Blurs the background image. |

## Playback

### Playback

| Option | Default | Description |
| --- | --- | --- |
| Preferred resolution | 1080p | Used to rank streams and for autoplay: 2160p, 1080p, 720p or 480p. |
| Autoplay next episode | On | Starts the next episode when one ends. |
| Skip filler episodes | Off | **Next episode** jumps over episodes marked as filler. See [Filler episodes](./watching#filler). |
| Skip intros automatically | Off | Skips openings using AniSkip timestamps when they exist. |
| Video encoder | Auto | Only used when a video has to be converted for playback. **Detect** finds the best encoder that works on this computer. See [Video conversion](./watching#video-conversion). |

### Torrent sites

Where yomimi searches for releases. See [Torrent sites](./watching#torrent-sites).

| Option | Default | Description |
| --- | --- | --- |
| Sites | None | Each site has a feed kind (Nyaa-style or Tokyo Toshokan-style), an address, a switch, **Test** and a remove button. |
| Preferred groups | Empty | Release groups to rank first, comma separated. |
| Avoided groups | Empty | Release groups whose releases are never shown, comma separated. |

### External player

| Option | Default | Description |
| --- | --- | --- |
| Player | Built-in | Built-in, mpv, VLC or MPC-HC / MPC-BE. |
| Program | Auto-detect | Path to the player. Leave empty to look in the usual install locations and your PATH. |
| Web interface port | 13579 | MPC-HC only. Turn on **Options → Player → Web Interface** in MPC-HC so yomimi can read your progress. |

### Torrent client

Sends torrents to qBittorrent or Transmission instead of downloading them inside yomimi.

| Option | Default | Description |
| --- | --- | --- |
| Client | None | None, qBittorrent or Transmission. |
| Address | `http://127.0.0.1:8080` (qBittorrent), `http://127.0.0.1:9091` (Transmission) | Where the client's web interface listens. |
| Username, Password | Empty | Leave the username empty if the client doesn't ask for one. |
| Category | `yomimi` | yomimi only shows torrents in this category (label in Transmission). |
| Save to | Client default | A folder as the client sees it. Use one of your [local library](./local-files) folders to have episodes show up there. |
| Use for auto-downloads | On | Sends [auto-downloads](./downloads#schedule-and-auto-download) to the client. |
| Rescan the local library when a download finishes | On | |

**Test connection** checks the address and login.

### Debrid

A debrid service downloads torrents on its own servers and gives yomimi a direct link, so nothing is shared from your connection. It needs a paid account.

| Option | Default | Description |
| --- | --- | --- |
| Service | None | None, Real-Debrid, TorBox, AllDebrid, Premiumize or Debrid-Link. |
| API key | | Get it from your service's account page. It's kept in your system keychain. **Remove key** forgets it. |
| Stream torrents through it | On | Plays magnet links from the service instead of downloading them peer-to-peer. |
| Use for auto-downloads | Off | Sends auto-downloads to the service. |
| Wait for uncached torrents | 1.5 minutes | How long to wait before giving up when you press play: 30 seconds, 1.5, 5 or 15 minutes. |

### Jimaku

| Option | Default | Description |
| --- | --- | --- |
| API key | | Your key from jimaku.cc, used for **Search Jimaku…** in the player's subtitle menu. It's kept in your system keychain. **Remove key** forgets it. See [Japanese subtitles from Jimaku](./watching#jimaku). |

### Discord

Shows what you're watching or reading on your Discord profile. Discord has to be running on the same computer.

| Option | Default | Description |
| --- | --- | --- |
| Rich Presence | Off | Turns the feature on. |
| Show manga too | On | Also shows what you're reading. |
| Application ID | Empty | From an application you create at discord.com/developers. Its name is what your profile shows. |

### Torrents {#torrents}

Seeding shares finished episodes back with other peers while yomimi is open.

| Option | Default | Description |
| --- | --- | --- |
| Seed after downloading | On | Turn off to stop uploading once a download finishes. |
| Keep files after watching | On | Off removes a torrent's files once you finish the episode. |
| Download limit | Unlimited | In KB/s. |
| Upload limit | Unlimited | In KB/s. |
| Download folder | Inside the app data folder | Where torrents and manga chapters are saved. Used after a restart. |

## Reader

Defaults for titles you haven't customised. Changes made inside the reader are remembered per title. See [Reading manga](./reading).

The novel reader has its own text settings, changed from its **Aa** menu. See [Reading novels](./novels#text-and-colours).

| Option | Default | Description |
| --- | --- | --- |
| Layout | Paged | Paged, Double page or Long strip. |
| Fit | Fit height | Fit height, Fit width or Original size. |
| Reading direction | Right to left | Right to left or Left to right. |
| Auto-next chapter | On | At the end of a chapter, opens the next one after a 3-second countdown. |
| Auto-scroll speed | 4 / 10 | Long strip only. Press <kbd>P</kbd> in the reader to start or stop. |

Page brightness and colours are set from the reader's settings menu and kept per title. See [Page colours](./reading#page-colours).

## Shortcuts

The keyboard shortcuts of the player and the manga reader, one list each. Click **+** next to an action and press a key to add it, or **×** on a key to remove it. A key runs one action, so giving it to another action takes it from the first, and yomimi tells you which. **Reset to defaults** restores a list. See [Keyboard shortcuts](./shortcuts).

## Downloads {#downloads}

### Built-in sources

| Option | Default | Description |
| --- | --- | --- |
| MangaDex | On | The built-in MangaDex source, which uses MangaDex's official API. Turn it off to hide it from every source menu. |
| MangaDex languages | `en` | Language codes to list chapters in, comma separated, like `en, es-la`. Empty lists every language. |
| MangaDex data saver | Off | Downloads and reads smaller, compressed pages. |

### Defaults

Used by **Download** on a title's page and as the starting point on the Downloader page. See [The Downloader](./downloads#the-downloader).

| Option | Default | Description |
| --- | --- | --- |
| Format | CBZ | CBZ, EPUB, PDF or Images (a folder of image files). |
| Files | One per chapter | One per chapter, one bundle for the whole selection, or one per volume. |
| Reading direction | Right to left | Page order in EPUB and PDF files, and the Manga field in `ComicInfo.xml`. |
| Chapter file name | `{series} - Ch {number}` | Template for single chapters. See [File names](./downloads#file-names). |
| Bundle file name | `{series} - {range}` | Template for bundles. |
| Volume file name | `{series} Vol. {volume}` | Template for volumes. |
| Skip files that already exist | On | Marks a download finished without downloading when its file is already there. |
| Folder per series | On | Saves into `manga/<series>/` instead of straight into `manga/`. |

### Speed

| Option | Default | Description |
| --- | --- | --- |
| Files at once | 3 | How many downloads run at the same time, 1 to 5. |
| Pages at once | 6 | How many pages of one file download at the same time, 1 to 10. |
| Retries per page | 3 | How many times a failed page is tried again, 0 to 10, with a pause that doubles each time. |

MangaDex requests always stay under MangaDex's rate limits, whatever these are set to.

## Extensions

| Section | Description |
| --- | --- |
| Installed | The built-in MangaDex source and your extensions, with a switch to enable or disable each one. Extensions also have a button to uninstall them. Install from a URL or **From file**, and reload after editing files. |
| Repository | The URL of a repository `index.json`. Its extensions are listed with **Install**, **Update** or **Installed**. |

See [Extensions](./extensions).

## Remote access {#remote-access}

Use yomimi from a phone, tablet or another computer on the same network, in any browser. Everything still runs on this computer, which has to stay on.

| Option | Default | Description |
| --- | --- | --- |
| Password | Not set | Required to sign in from another device. At least 6 characters. Changing it signs everyone out. |
| Allow remote access | Off | Starts the server once a password is set. |
| Use HTTPS | Off | Encrypts the connection with a certificate yomimi makes itself. See [HTTPS](./remote#https). |
| Port | 43210 | Change it if something else on this computer already uses it. |

When it's running, the card lists the addresses to open on the other device, and the address of the **OPDS catalog** for reading apps. Only devices on your network can reach it, and your firewall may ask whether to allow yomimi. See [Remote access and OPDS](./remote).

**Watch parties** are started from the player's menu. Everyone signed in to remote access gets a **Join** button and stays in sync with your playback. Guests can't pause or seek for everyone. They work with the built-in player only.

## Data {#data}

### General

| Option | Default | Description |
| --- | --- | --- |
| Language | English | English, Français or 日本語. The interface reloads to apply it. |
| Show adult content | Off | Shows adult titles and repository entries marked as adult. |
| Offline mode | Off | Only what's on this computer. See [Offline mode](#offline-mode). |
| Incognito mode | Off | Read and watch without recording it. See [Incognito mode](./history#incognito-mode). |
| Close to tray | Off | Desktop app only. Closing the window keeps yomimi running in the system tray, so downloads and new-episode checks continue. Click the tray icon to bring the window back, or choose **Quit** from its menu. |

### Offline mode

With offline mode on, yomimi doesn't search, sync, log in, check for updates or start downloads. Anything that needs the internet says that offline mode is on. Downloaded chapters, local files and saved lists still work, and changes to your library are synced once it's off.

Some things still use the network:

- Chapters and videos that are already open, and downloads that are already running. Queued chapters wait, and so do debrid downloads between two files.
- An episode you're watching from a torrent, until you close it. All other torrents are paused, and the ones that were running resume when you turn offline mode off. Episodes that are fully downloaded still play.
- The torrent engine itself. It exchanges small messages with the BitTorrent network (DHT) while yomimi is open, even with every torrent paused.
- Cover images that aren't saved yet.
- Remote access, casting, Discord status and your own torrent client, if you set them up.

### App lock

Desktop app only. Set a password of at least 4 characters and yomimi asks for it when it starts, after a while without input, and when you bring it back from the tray. The **Lock** button on the rail locks it straight away.

| Option | Default | Description |
| --- | --- | --- |
| Lock after | 15 min | Never, or 1, 5, 15, 30 or 60 minutes without mouse or keyboard input. Playing a video or having a novel read aloud counts as activity. |

The lock keeps other people who use your computer out of the app. It doesn't encrypt your library or downloads, which can still be opened from the file manager. Downloads, new-episode checks and their notifications carry on while it's locked, and [remote access](./remote) keeps using its own password.

If you forget the password, delete the file named `app-lock` in yomimi's data folder and start yomimi again. Nothing else is lost. The folder is:

- Windows: `%APPDATA%\app.yomimi.desktop`
- macOS: `~/Library/Application Support/app.yomimi.desktop`
- Linux: `~/.local/share/app.yomimi.desktop`

### Data

| Option | Default | Description |
| --- | --- | --- |
| Backup | | **Export** saves your library, progress, history, notes, playlists, bookmarks, auto-download rules, source links, reader options and settings as JSON. **Import** loads such a file. Passwords, API keys and account logins are not included. |
| Automatic backups | On | Saves the same file as **Export** while yomimi is running: every 12 hours, day, 3 days or week. |
| Backups to keep | 7 | 3, 7, 14 or 30. Older automatic backups are deleted. |
| Backup folder | `backups` in the data folder | Where automatic backups go. **Back up now** makes one straight away. Pick a synced folder or another drive to be safe if this one fails. |
| Page cache | 2 GB | Manga pages kept on disk for faster re-reading: 512 MB, 1, 2, 4 or 8 GB. **Clear** empties it. |

### Storage

What yomimi keeps on this computer: saved chapters, page cache, other downloads and the database. **Clear cache**, **Clean up** for downloads whose files are gone, and deleting saved chapters per series. See [Storage manager](./downloads#storage-manager).

### Network

| Option | Default | Description |
| --- | --- | --- |
| DNS-over-HTTPS | System resolver | System resolver, Cloudflare (1.1.1.1), Google, AdGuard or Custom. Looks up sources and AniList over an encrypted connection, which gets around DNS blocking on some networks. If it fails, yomimi falls back to the system resolver. Torrents aren't affected. Restart yomimi after changing it. |
| Server | | Custom only. A JSON DNS-over-HTTPS endpoint starting with `https://`, like `https://dns.example/resolve`. |

**Test** resolves a name with the current choice and shows which resolver answered, how long it took and the addresses.

## About

Shows the version, **Check for updates**, and the paths yomimi uses: **Data**, **Downloads**, **Logs**, **ffmpeg** and the video **Encoder**. **Open logs** opens the folder with the [log files](../troubleshooting#getting-logs) of the last 7 days. When an update is found, **Install … and restart** downloads it with a progress bar, and **What's new** lists its changes.

| Option | Default | Description |
| --- | --- | --- |
| Check for updates at startup | On | Looks for a new version each time yomimi starts, and shows a notice with **Install … and restart** when there is one. Nothing is installed without asking. Off in offline mode. |
