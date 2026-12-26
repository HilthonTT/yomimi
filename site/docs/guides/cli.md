---
title: Command line
description: Follow manga, download new chapters and send them to a Kindle with yomimi-cli, on a computer or a server.
---

# Command line

`yomimi-cli` searches, follows and downloads manga without the desktop app. On a computer that has the app, both share the same library, settings, extensions and download queue.

## Install

With [Rust](https://rustup.rs) installed:

```sh
cargo install --locked --git https://github.com/HilthonTT/yomimi yomimi-cli
```

Or use the [Docker image](./docker#command-line-only). Run `yomimi-cli` on its own for a menu, or `yomimi-cli help` for every command.

## Follow a title

```sh
yomimi-cli search "title"                      # pick a result to follow
yomimi-cli add https://mangadex.org/title/…    # or use its link
yomimi-cli list
```

From then on, chapters that come out count as new. To start earlier, add `--from 20` or `--all`. Titles you follow are also [bookmarks](./downloads#bookmarks) in the app.

Commands that take a title accept its name, a part of it, or its number in `list` in quotes, like `"#2"`.

## Download

```sh
yomimi-cli check                    # list new chapters and ask
yomimi-cli check --download         # download them without asking
yomimi-cli check --dry-run          # only list them
yomimi-cli download "title" --chapters 1-10 --format epub
yomimi-cli failed                   # what went wrong; `failed retry` tries again
```

`check --download` leaves out titles followed with `--manual` and bookmarks made in the app, unless you name them. Turn that around with `yomimi-cli edit "title" --auto`.

If the desktop app is open, it does the downloading.

## Backup sources {#backup-sources}

Give a title a second source, for chapters that are late or fail on the first one:

```sh
yomimi-cli edit "title" --backup https://… --backup-days 2
```

A chapter that only the backup has is downloaded once the main source has had that many days to catch up. A chapter that fails on the main source is tried on the backup straight away. Chapters are matched by their number.

## Check on a schedule

`yomimi-cli watch --every 6h` keeps running and downloads new chapters. With cron or another scheduler, run `yomimi-cli check --download` instead.

## Sources

MangaDex is built in. Other sites come through [extensions](./extensions) that you install yourself:

```sh
yomimi-cli sources
yomimi-cli sources install my-source.lua       # or a link
yomimi-cli config set extension_repo https://…/index.json
yomimi-cli sources repo                        # then `sources install <id>`
```

## Settings

`yomimi-cli config list` shows the settings that matter here, and `yomimi-cli config set downloads.format epub` changes one. Close the desktop app first.

For [Send to Kindle](./downloads#send-to-kindle), set `kindle.to`, `kindle.from` and `kindle.enabled`, run `yomimi-cli kindle password`, then `yomimi-cli kindle test`. On a server, the password can come from the `YOMIMI_SMTP_PASSWORD` environment variable.

## In scripts

`search`, `list`, `chapters` and `sources list` take `--json`. Without a terminal, nothing is asked.

| Exit code | Meaning |
| --- | --- |
| 0 | Everything worked |
| 1 | The command failed |
| 2 | The command was written wrong |
| 3 | Some titles, sources or chapters failed |
| 130 | Stopped |

`yomimi-cli completion bash` prints a script for completing commands; it also knows `zsh`, `fish`, `powershell` and `elvish`.
