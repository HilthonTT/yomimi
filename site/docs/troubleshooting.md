---
title: Troubleshooting
description: Fixes for common problems installing yomimi, logging in to AniList, using extensions, playback and reading.
---

# Troubleshooting

Find your problem below. If it isn't listed, check the [FAQ](./faq) or [open an issue](https://github.com/HilthonTT/yomimi/issues) with your system, yomimi version and the steps to reproduce it. [Logs](#getting-logs) help a lot.

## Installing and starting

### Windows says "Windows protected your PC"

The builds aren't code-signed yet, so Microsoft Defender SmartScreen doesn't recognise them. Click **More info**, then **Run anyway**.

### macOS says yomimi can't be opened

The app isn't notarised by Apple. After the first attempt to open it, go to **System Settings → Privacy & Security**, find the message about yomimi and click **Open Anyway**.

If macOS says the app **is damaged and can't be opened**, the download is quarantined. Remove the flag and open it again:

```sh
xattr -dr com.apple.quarantine /Applications/yomimi.app
```

### The AppImage doesn't start {#the-appimage-doesn-t-start}

- Make sure it's executable: `chmod +x yomimi-linux-x86_64.AppImage`.
- AppImages need FUSE 2. If you see an error about `libfuse.so.2`, install it: `sudo apt install libfuse2` on Ubuntu 22.04 and Debian, or `libfuse2t64` on Ubuntu 24.04 and later.
- Or install the `.deb` or `.rpm` package instead.

### The window is blank or flickers on Linux

This is usually a problem between WebKitGTK and the graphics driver. Start yomimi from a terminal with these variables set:

```sh
WEBKIT_DISABLE_DMABUF_RENDERER=1 WEBKIT_DISABLE_COMPOSITING_MODE=1 yomimi
```

yomimi already sets them, plus software rendering, when it runs under WSL.

## AniList

### "Log in with AniList" is greyed out

yomimi needs an AniList API client ID first. Create a client at [anilist.co/settings/developer](https://anilist.co/settings/developer) with the redirect URL `yomimi://auth`, then paste its ID into **Settings → AniList → API client**. See [Connect AniList](./getting-started#connect-anilist).

### The browser doesn't return to yomimi after logging in

The `yomimi://` link may not be registered on your system, or the browser blocked it. Copy the access token, or the whole address the browser ended up on, and paste it into the **Access token** field in **Settings → AniList**, then click **Save**.

If AniList shows an error about the redirect instead, check that the client's redirect URL is exactly `yomimi://auth`.

### My changes don't show up on AniList

- **Settings → AniList** shows how many changes are waiting. Click **Sync now** to push them straight away.
- Titles with changes that haven't been sent show **● not synced yet** on their details page.
- Changes made offline, or with **Offline mode** on, are sent at the next sync after you're back online.

## Extensions and sources

### The Source menu is empty

No enabled extension of that type is installed. Manga extensions only show on manga, and anime extensions on anime. Check **Settings → Extensions** and make sure the extension's switch is on.

### An extension shows an error

The error under the extension in **Settings → Extensions** comes from the script. If you wrote it, fix the file and click the reload button. If you installed it, contact whoever publishes it, or install an updated version. Errors during a search or stream lookup are shown as messages in the app.

### "No results on this source"

The extension didn't find the title. The match may be wrong: use **Change match** on the details page and pick another result.

### The repository doesn't load

- The URL must point at the `index.json` file itself, not a folder or a web page about it.
- Check the address opens in a browser.
- If the site is blocked on your network, try **Settings → Data → Network → DNS-over-HTTPS**, then restart yomimi.

## Playback

### "Finding streams…" ends with no streams

The extension didn't return anything for that episode. Try another source, or check the extension's error in **Settings → Extensions**.

### A torrent stays on "Loading…"

A torrent can only start when there are peers sharing it. Pick a result with more seeders, or wait a little. Check its progress on the **Downloads** page.

### "Playback failed. The stream may not be ready yet"

The player tried to read part of the file that isn't available yet. Seek a little, or close the player and play the episode again.

### Video doesn't play on Linux

WebKitGTK uses GStreamer to decode video. If you installed the `.rpm`, or built yomimi yourself, install the GStreamer good, bad and libav plugins from your distribution. The `.deb` installs them, and the AppImage bundles them.

### Playback stutters while "Converting video for playback"

The video uses a format the webview can't play, so yomimi converts it on the fly. Go to **Settings → Playback → Video encoder** and click **Detect** so yomimi finds a hardware encoder. **Settings → About → Paths** shows the encoder in use. Without one, the conversion runs on the CPU. See [Video conversion](./guides/watching#video-conversion).

### Subtitles are missing

Open the **Subtitles** menu in the player: the file may have several tracks, or subtitles may be off. If the release has no subtitles, use **Load file…** to add an `.ass`, `.ssa`, `.srt` or `.vtt` file.

### yomimi keeps uploading

That's seeding, which is on by default while torrents are active. Turn off **Seed after downloading** or set an **Upload limit** in **Settings → Playback → Torrents**. See [Seeding](./guides/watching#seeding).

## Reading

### "This chapter isn't downloaded and offline mode is on"

**Settings → Data → Offline mode** limits yomimi to downloaded chapters and local files. Turn it off to read online.

### Pages load slowly

Pages are cached on disk after the first read. Make sure **Settings → Data → Page cache** is large enough, and download chapters you plan to read again. See [Downloads and storage](./guides/downloads).

## Storage

### yomimi uses a lot of disk space

Open **Settings → Data → Storage** to see what takes the space. Clear the page cache, delete saved chapters per series, and turn off **Keep files after watching** so torrents are removed once you finish an episode.

## Getting logs {#getting-logs}

Open **Settings → About** and click **Open logs**. The folder has one file per day for the last 7 days, named like `yomimi.2026-12-18.log`; attach the newest one to your report. It includes messages from extensions.

yomimi hides the API keys and tokens it recognises, but have a quick look through the file before you post it publicly: it can contain titles, file names and site addresses.

For more detail, start yomimi from a terminal with `RUST_LOG=debug` set, for example `RUST_LOG=debug yomimi`. The log is printed there too, except on Windows.
