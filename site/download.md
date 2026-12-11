---
title: Download
description: Download yomimi for Windows, macOS or Linux.
---

# Download

yomimi is a desktop app for reading manga and watching anime, with AniList sync. It includes a built-in MangaDex source that uses MangaDex's official API; other sites come through Lua extensions that you add yourself. Read the [disclaimer](./docs/disclaimer) first.

The button for your system is highlighted. Every file comes from the latest release on GitHub.

<DownloadPicker />

## After downloading

The builds aren't code-signed yet, so Windows and macOS show a warning the first time you open yomimi. [Install and set up](./docs/getting-started#install) walks through it for each system, then covers connecting AniList and adding sources.

## Verify a download

When a release includes SHA-256 checksums, they're linked in the table above. Compare one with the checksum of your file:

::: code-group

```sh [Linux]
sha256sum yomimi-linux-x86_64.AppImage
```

```sh [macOS]
shasum -a 256 yomimi-macos-*.dmg
```

```powershell [Windows]
Get-FileHash .\yomimi-windows-x64-setup.exe -Algorithm SHA256
```

:::

## Build from source

To compile yomimi yourself, see [Building](https://github.com/HilthonTT/yomimi#building) in the README. You need Rust, Trunk and the Tauri CLI.

## What's new

Release notes for every version are on the [changelog](./changelog).
