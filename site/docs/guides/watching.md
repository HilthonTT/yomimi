---
title: Watching anime
description: Streams, torrents, seeding, subtitles, audio tracks, video conversion, skip intro and other player features.
---

# Watching anime

yomimi plays torrents while they download, direct video links and files on your disk. This page covers finding a stream, the built-in player and what happens behind it.

To find streams you need a torrent site (see [Torrent sites](#torrent-sites)), an anime extension (see [Extensions](./extensions)), or video files in a [local folder](./local-files).

## Finding a stream

1. Open an anime's details page and pick a source in the **Source** menu.
2. Click an episode. yomimi searches your torrent sites and asks your extensions for that episode, then lists what it found: magnet links, `.torrent` files or direct links, with seeders, size and resolution when the source provides them.
3. Click **Play best release** to start the top result, or **Play** next to any result.

![Opening an episode, finding streams and playing the best release](/media/screenshots/howto-watch.gif)

Results are ranked in this order:

1. Releases with no seeders go last.
2. Releases in your **Preferred resolution** (1080p by default) come first.
3. Releases from your **Preferred groups** come before other groups.
4. Single episodes come before batches that hold a whole season.
5. More seeders rank higher.

Releases from your **Avoided groups** are hidden. Autoplay and auto-downloads use the same ranking. Next to each result you can also:

- **Download** it without playing, to watch later.
- **Send to** your torrent client, if you set one up (see [Torrent clients](#torrent-clients-and-debrid)).
- **Download with** your debrid service, if you set one up.

If the episode is in your [local library](./local-files), you can play the file from disk instead. **Local file** plays any video file you pick.

With TorBox or Premiumize set up as your [debrid service](#torrent-clients-and-debrid), results that the service already has are marked **Cached**. They start right away instead of waiting for the service to download them.

### Filler episodes {#filler}

Episodes that MyAnimeList marks as filler or recap get a **Filler** or **Recap** tag in the episode list. Turn on **Settings → Playback → Skip filler episodes** and **Next episode** jumps over filler, with a short message saying how many episodes it skipped.

## Torrent sites {#torrent-sites}

yomimi can search torrent sites itself, so you don't need an extension to watch. It comes with no sites. Add sites you're allowed to use in **Settings → Playback → Torrent sites**:

1. Choose the kind of feed the site serves: **Nyaa-style** or **Tokyo Toshokan-style**.
2. Paste the site's address, for example `https://example.org`, and click **Add**.
3. Click **Test** to check that yomimi can read the site's feed.

yomimi searches every site that's switched on, using the title's romaji and English names with and without the episode number. It then keeps the releases for that episode, plus batches that cover it. Each site's results are listed under its name.

## Torrents

When you play a torrent, yomimi downloads it inside the app and starts playback as soon as enough of the file is there. For batch torrents that hold a whole season, yomimi picks the file for your episode from the file names.

Torrents and their progress are listed on the **Downloads** page under **Torrents**.

### Seeding {#seeding}

While a torrent is active and seeding is on, yomimi uploads the pieces you have to other peers. Seeding is **on by default** and only happens while yomimi is open. The Downloads page shows when it's active.

Change this in **Settings → Playback → Torrents**:

- **Seed after downloading:** turn it off to stop uploading once a download finishes.
- **Upload limit** and **Download limit:** in KB/s. Leave empty for no limit.
- **Keep files after watching:** on by default. Turn it off to remove a torrent's files once you've watched at least 85% of the episode. A torrent with several episodes is removed when you've watched all the ones you chose from it.
- **Download folder:** where torrents are saved. The new folder is used after a restart.

Copyright and file-sharing rules differ between countries. Read the [disclaimer](../disclaimer).

## Direct links

Extensions can also return plain HTTP video links. These play straight away, with any headers the extension asks for.

## The player

![The player with its controls showing](/media/screenshots/player.png)

Move the mouse to show the controls. Click the video to play or pause, and double-click it to toggle fullscreen.

Your position is saved every few seconds, and the episode resumes there next time. An episode counts as watched, and your progress moves forward, once you've seen 85% of it.

### Subtitles and audio

- The **Subtitles** menu lists the subtitle tracks in the file, **Off**, and **Load file…** to add your own `.ass`, `.ssa`, `.srt` or `.vtt` file. Press <kbd>S</kbd> to cycle through tracks.
- **Timing** in the same menu moves subtitles earlier or later in steps of 0.1 seconds, for subtitles that don't line up with the video. <kbd>Z</kbd> and <kbd>X</kbd> do the same from the keyboard. Click the value to reset it.
- **Second subtitles…** shows another track at the same time, at the top of the video, for example Japanese below and English above. It's plain text without the track's styling, and leaves out signs. It has its own timing. yomimi keeps both tracks for the next episodes when they have the same languages, until you leave the player. To use a file you load as the main track, load it, then pick the other one here.
- ASS and SSA subtitles are rendered with their original styling and the fonts embedded in the video, using JASSUB.
- The **Audio** menu switches between the audio tracks in the file, for example Japanese and English.

![Changing the subtitle track, the subtitle timing and the playback speed](/media/screenshots/howto-player.gif)

### Japanese subtitles from Jimaku {#jimaku}

[Jimaku](https://jimaku.cc) collects Japanese subtitles for anime. To search it from the player:

1. Make a free account on jimaku.cc and copy the API key from your account page.
2. Paste it in **Settings → Playback → Jimaku** and click **Save**.
3. In the player, open the **Subtitles** menu and choose **Search Jimaku…**. yomimi lists the subtitle files for this episode. Click one to load it.

### Speed, screenshots and picture-in-picture

- The speed button (**1×**) sets the playback speed from 0.25× to 2×. <kbd>&lt;</kbd> and <kbd>&gt;</kbd> step through the speeds.
- The camera button, or <kbd>C</kbd>, saves the current frame as a PNG in the **Screenshots** folder inside your downloads folder.
- The picture-in-picture button, or <kbd>P</kbd>, keeps the video playing in a small window on top of other apps. It only shows when your system supports it.

The volume is remembered from one episode to the next, and so is the speed until you close yomimi.

### Repeat a part {#repeat}

To watch a moment again and again, press <kbd>R</kbd> where it starts and <kbd>R</kbd> again where it ends. The times show next to the speed button. Click them, or press <kbd>R</kbd> once more, to play on.

<kbd>,</kbd> and <kbd>.</kbd> go back or forward one frame. Videos that yomimi converts can only be stepped through where they're already loaded.

### Upscaling {#upscaling}

The sparkles button, or <kbd>U</kbd>, sharpens lines and enlarges the video to your screen with [Anime4K](https://github.com/bloc97/Anime4K), a set of shaders made for anime. It helps most with 480p and 720p episodes on a larger screen. When the video is already about as large as the player, it only sharpens.

- **Light**, **Medium** and **Strong** use larger and larger neural networks. If the video stutters, pick a lighter one.
- It runs on your graphics card, so it uses more power. It does nothing while the video is paused.
- The choice is kept on this device for the next episodes. If it's too slow, or the graphics card can't run it, yomimi says so, turns it off and plays the video as usual.
- Under WSL, yomimi draws without the graphics card, so upscaling is usually too slow there.
- Picture-in-picture, screenshots and external players show the original video.
- Colors can look slightly more saturated in standard-definition videos.

### Gamepad

A connected gamepad controls the player: **A** or **Start** plays and pauses, **B** goes back, **X** cycles subtitles, **Y** toggles fullscreen, the shoulder buttons seek 30 seconds, the d-pad seeks 5 seconds and changes the volume, and the right trigger starts the next episode.

### Skip intro and outro

When [AniSkip](https://aniskip.com) has timestamps for an episode, a **Skip intro** or **Skip outro** button appears during the opening or ending. Turn on **Settings → Playback → Skip intros automatically** to skip openings without clicking.

### Next episode

Press <kbd>N</kbd> or click **Next episode** to move on. With **Settings → Playback → Autoplay next episode** on (the default), the next episode starts when the current one ends.

### Sleep timer {#sleep-timer}

The moon button pauses playback for you, so you don't wake up three episodes later. Choose **End of this episode**, or 15, 30, 45, 60 or 90 minutes. <kbd>T</kbd> steps through the same choices.

- While a timer runs, the button shows the time left, or **End**.
- The timer carries on into the next episode, and stops when you leave the player.
- With **End of this episode**, the next episode doesn't start even when autoplay is on.
- When the timer stops playback, **Keep watching** resumes it, or starts the next episode.

## Video conversion {#video-conversion}

The system webview can't play every video format. HEVC (H.265) and 10-bit H.264 are common examples in anime releases. yomimi checks each video with ffprobe, and when the webview can't decode it, converts it on the fly with a bundled ffmpeg. While it starts, the player shows **Converting video for playback** and the encoder it's using.

yomimi tries encoders in this order and uses the first one that works: VideoToolbox (macOS), NVENC (NVIDIA), Quick Sync (Intel), AMF (AMD, Windows), VA-API (Linux), then the libx264 or OpenH264 software encoders. Software encoding works everywhere but uses more CPU.

**Settings → Playback → Video encoder → Detect** checks which encoder works on your computer. **Settings → About → Paths** shows the ffmpeg in use and the detected encoder.

## Playing on a TV {#casting}

The cast button in the player plays the episode on a Chromecast, a Google TV or a TV with Google Cast built in. Choose the TV from the list. It continues from where you are, with the same audio and subtitles, and the player turns into a remote control: pause, seek, volume, subtitles, audio and next episode.

- The TV and the computer must be on the same network, and yomimi must stay open, because the TV gets the video from it. You can use the rest of yomimi meanwhile. A button in the corner brings you back to the controls.
- Your progress is saved as you watch, and the next episode starts on the TV too when autoplay is on and the controls are open.
- Subtitles are shown as plain text in the TV's own style. Fonts, colors, positions and translated signs are left out.
- Seeking takes a few seconds, because the video is prepared again from the new position.
- **Watch here** stops the TV and continues on the computer.
- Older Chromecasts may not play videos above 1080p.

If no TV shows up, check that a firewall isn't blocking yomimi on private networks (Windows may ask the first time) and that a VPN isn't on. On macOS, allow yomimi in **System Settings → Privacy & Security → Local Network**. Guest Wi-Fi networks often keep devices from seeing each other.

While something is cast, yomimi opens a port on your network that only answers that TV and only has the video and subtitles it's playing. Casting works from the desktop app, not from a browser using [remote access](./remote).

## External players

To use mpv, VLC or MPC-HC / MPC-BE instead of the built-in player, choose one in **Settings → Playback → External player**. yomimi looks in the usual install locations and your PATH, or you can point it at the program. It follows your progress and marks episodes watched when you finish them.

For MPC-HC, turn on **Options → Player → Web Interface** in MPC-HC and enter its port (13579 by default) so yomimi can read your progress.

## Torrent clients and debrid {#torrent-clients-and-debrid}

You don't have to download torrents inside yomimi.

- **Torrent client:** in **Settings → Playback → Torrent client**, choose qBittorrent or Transmission and enter its web interface address and login. Turn on the Web UI in qBittorrent, or remote access in Transmission, first. yomimi only shows torrents in its **Category** (`yomimi` by default). **Test connection** checks the settings.
- **Debrid:** a debrid service (Real-Debrid, TorBox, AllDebrid, Premiumize or Debrid-Link) downloads torrents on its own servers and gives yomimi a direct link, so nothing is uploaded from your connection. It needs a paid account. Paste your API key in **Settings → Playback → Debrid**; it's kept in your system keychain. With **Stream torrents through it** on, magnet links play through the service.

Both get their own tab on the **Downloads** page. On the debrid tab, finished torrents have a **Play** button. A torrent with several episodes opens its file list so you can pick one. See the [settings reference](./settings#playback) for every option.

![Connecting a debrid service and playing a finished torrent from the Downloads page](/media/screenshots/howto-debrid.gif)

## Watch parties

With [remote access](./remote) on, you can start a watch party from the player. Everyone signed in to remote access gets a **Join** button and follows your playback. Guests can't pause or seek for everyone. Watch parties work with the built-in player only.

## Shortcuts

See [Keyboard shortcuts](./shortcuts#player).
