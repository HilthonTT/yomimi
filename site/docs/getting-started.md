---
title: Install and set up
description: Install yomimi on Windows, macOS or Linux, connect AniList and add your first sources.
---

# Install and set up

This page takes you from a fresh download to reading your first chapter. It covers installing yomimi on each system, the first launch, connecting AniList and adding sources.

::: info Where content comes from
yomimi is a client. It does not host any anime or manga. It includes a built-in MangaDex source that uses MangaDex's official API; other chapters and all streams come from Lua extensions that you install yourself. Read the [disclaimer](./disclaimer) before you add any.
:::

## Install

Get the file for your system from the [download page](/download). Releases are published on [GitHub](https://github.com/HilthonTT/yomimi/releases).

| System | Files | Requirements |
| --- | --- | --- |
| Windows | `yomimi-windows-x64-setup.exe` (or `yomimi-windows-x64.msi`) | Windows 10 or 11, 64-bit |
| macOS | `yomimi-macos-apple-silicon.dmg` or `yomimi-macos-intel.dmg` | macOS 11 or later |
| Linux | `yomimi-linux-x86_64.AppImage`, `yomimi-linux-amd64.deb` or `yomimi-linux-x86_64.rpm` | x86_64 |

The builds are not code-signed yet, so Windows and macOS warn you the first time you open yomimi. The steps below get past that warning. The code and the [release workflow](https://github.com/HilthonTT/yomimi/blob/main/.github/workflows/release.yml) that builds them are public.

### Windows

1. Run `yomimi-windows-x64-setup.exe`, or the `.msi` if you prefer Windows Installer packages.
2. If Microsoft Defender SmartScreen shows **Windows protected your PC**, click **More info**, then **Run anyway**.
3. Start yomimi from the Start menu.

yomimi uses the Microsoft Edge WebView2 runtime, which is already part of Windows 10 and 11.

### macOS

1. Open the `.dmg` that matches your Mac: `apple-silicon` for M1 and later, `intel` for older Macs. **Apple menu → About This Mac** shows which chip you have.
2. Drag **yomimi** into **Applications**.
3. Open yomimi. macOS refuses the first time because the app isn't notarised.
4. Open **System Settings → Privacy & Security**, scroll to the message about yomimi and click **Open Anyway**. Confirm with your password.

If macOS says the app **is damaged and can't be opened**, remove the quarantine flag that the browser added to the download, then open it again:

```sh
xattr -dr com.apple.quarantine /Applications/yomimi.app
```

### Linux

Pick one package:

::: code-group

```sh [AppImage]
chmod +x yomimi-linux-x86_64.AppImage
./yomimi-linux-x86_64.AppImage
```

```sh [Debian, Ubuntu]
sudo apt install ./yomimi-linux-amd64.deb
```

```sh [Fedora, openSUSE]
sudo dnf install ./yomimi-linux-x86_64.rpm
```

:::

- The **AppImage** bundles the GStreamer media framework that video playback needs. AppImages need FUSE 2; see [Troubleshooting](./troubleshooting#the-appimage-doesn-t-start) if it doesn't start.
- The **.deb** package pulls in the GStreamer plugins it needs (`gstreamer1.0-plugins-good`, `-bad` and `-libav`).
- With the **.rpm**, install your distribution's GStreamer good, bad and libav plugins if videos don't play. WebKitGTK needs them for H.264 and AAC.

### Build from source

If there is no build for your system, or you'd rather compile it yourself, follow [Building](https://github.com/HilthonTT/yomimi#building) in the README.

## First launch

yomimi opens on **Home**. The rail on the left has Home, Anime, Manga, Library, Schedule, History, Local files, Downloader, Downloads and Settings. It expands when you hover it.

![yomimi's Home page with trending anime and the rail on the left](./guides/images/first-launch.jpg)

You don't need an account or any extensions to look around:

- **Anime** and **Manga** list trending, popular, this season's and top rated titles from AniList.
- Press <kbd>Ctrl</kbd> <kbd>K</kbd> (<kbd>⌘</kbd> <kbd>K</kbd> on macOS) anywhere to search anime, manga and your library.
- Open a title to see its details, episodes or chapters, and related titles.

![The search palette with results from the library](./guides/images/search.jpg)

To change the interface language (English, French or Japanese), go to **Settings → Data → Language**.

## Connect AniList {#connect-anilist}

Logging in to AniList is optional. Without it, your library and progress stay on this computer. With it, statuses and progress sync both ways.

### 1. Get a client ID

yomimi talks to AniList through an API client. Some builds come with one already set; if **Log in with AniList** in **Settings → AniList** is greyed out, create your own:

1. Open [anilist.co/settings/developer](https://anilist.co/settings/developer) (or click **Open AniList** next to the Client ID field).
2. Create a new client. Use any name, and set the **Redirect URL** to exactly:

   ```
   yomimi://auth
   ```

3. Copy the client's **ID** (a number) into **Settings → AniList → API client → Client ID**.

![The AniList and API client cards in Settings, before logging in](./guides/images/settings-anilist.jpg)

### 2. Log in

1. Click **Log in with AniList**. Your browser opens AniList's authorisation page.
2. Approve the request. The browser hands the login back to yomimi through the `yomimi://` link and your avatar appears in Settings.

If the browser doesn't return to yomimi, copy the access token, or the whole address the browser ended up on, into the **Access token** field under the login button and click **Save**.

The token is stored in your system keychain. On Linux sessions without a secret service, yomimi keeps it in a file that only your user can read.

### 3. Sync

Your AniList lists are pulled when you log in and each time yomimi starts. Changes you make in yomimi are pushed in the background on the **Sync interval** you choose (5 minutes by default) and when you close the app. **Sync now** pushes and pulls straight away. See [Library and AniList sync](./guides/library) for details.

::: tip Use MyAnimeList too
yomimi can also keep a MyAnimeList list up to date, with or without AniList. See [MyAnimeList sync](./guides/myanimelist).
:::

## Add sources {#add-sources}

MangaDex is built in and turned on from the start, so you can read and download from it straight away. It uses MangaDex's official API and only shows chapters in English unless you change **MangaDex languages** in **Settings → Downloads**, where you can also turn it off.

Every other source is a Lua extension. There are three ways to install them, all in **Settings → Extensions**:

- **From a repository.** Paste the URL of a repository's `index.json` into the **Repository** field. Its extensions are listed with an **Install** button, and an **Update** button appears when a newer version is published.
- **From a URL.** Paste a link to a `.lua` file into the field under **Installed** and click **Install**.
- **From a file.** Click **From file** and pick a `.lua` file on your computer.

![Settings → Extensions with the built-in sources and an installed extension](./guides/images/settings-extensions.jpg)

Only install extensions you trust, and only use sites you are allowed to use. The yomimi project doesn't provide or vet extensions or repositories. To write your own, start with [Writing extensions](./guides/writing-extensions).

::: tip Try it without a real source
The repository has a local demo server that generates numbered test pages and short test episodes. See [Testing without a real source](./guides/writing-extensions#testing-without-a-real-source).
:::

## Read or watch something

1. Open a manga or anime from Home, Browse or search.
2. Choose a source in the **Source** menu on the details page, such as **MangaDex** for manga. The first time, yomimi may ask **Which of these is the right series?** Pick the matching result. You can change it later with **Change match**.
3. For manga, click **Start reading** or **Continue**, or click any chapter. For anime, click an episode, then **Play** next to one of the streams that the source found.

Your progress is saved as you go. Next, read the guides for [reading manga](./guides/reading) and [watching anime](./guides/watching).

## Already have files?

You don't need a source for what's already on your disk. Add your anime, manga, comic and EPUB folders in **Local files** to play and read them, with progress tracked like everything else. See [Local files](./guides/local-files) and [Reading novels](./guides/novels).
