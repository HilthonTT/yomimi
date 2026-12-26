---
title: Docker
description: Run yomimi on a server or NAS with Docker and use it from any browser, or run only the command line.
---

# Docker

The Docker image runs yomimi on a server or NAS, and you use it from a browser through [remote access](./remote). There is also a much smaller image with [only the command line](#command-line-only). Both are for x86-64 processors.

## Start it

1. Save [compose.yaml](https://github.com/HilthonTT/yomimi/blob/main/compose.yaml) in a new folder and remove its `build` lines.
2. Next to it, create a file named `.env` with a password of at least 6 characters:

   ```sh
   YOMIMI_REMOTE_PASSWORD=choose-a-password
   ```

3. Run `docker compose up -d`, then open `http://<server>:43210` and sign in.

To add manga and anime you already have, uncomment the `/manga` and `/anime` lines and put in your folders.

::: warning Keep it on your own network
Remote access is made for a home network. Don't expose port 43210 to the internet.
:::

## The desktop window {#the-desktop-window}

Logging in to accounts, installing extensions and changing folders [only work in the desktop app](./remote#in-a-browser). With `YOMIMI_DESKTOP=1`, which the compose file sets, its window is at `http://localhost:6080/vnc.html` on the server itself. It asks for the same password, but only checks the first 8 characters.

That connection isn't encrypted, so the compose file keeps it to the server. From another computer, use an SSH tunnel and then open the same address there:

```sh
ssh -L 6080:localhost:6080 user@server
```

The container has no web browser. To log in to AniList, open its login page on your own computer and paste the token into **Access token**, as described in [Connect AniList](../getting-started#connect-anilist). The clipboard is in the panel on the left edge of the window.

## Options

| Variable | Meaning |
| --- | --- |
| `YOMIMI_REMOTE_PASSWORD` | The password for the browser. Required. It replaces one set in the app each time the container starts. |
| `YOMIMI_REMOTE_PASSWORD_FILE` | A file with the password, for Docker secrets |
| `YOMIMI_DESKTOP` | `1` to serve the desktop window on port 6080 |
| `PUID`, `PGID` | The user and group that own the files, 1000 by default |
| `TZ` | Time zone, like `Europe/Brussels` |
| `YOMIMI_SMTP_PASSWORD` | The email password for [Send to Kindle](./downloads#send-to-kindle) |

| Folder | Holds |
| --- | --- |
| `/config` | Library, settings, extensions and cache |
| `/downloads` | Everything yomimi downloads |
| `/manga`, `/anime` | Your own files, which can be read-only |

Accounts and passwords are kept in private files in `/config`, because a container has no keychain. Anyone who can read that folder can use them.

## Update

```sh
docker compose pull
docker compose up -d
```

Updates from inside the app don't work in a container.

## Command line only {#command-line-only}

The `cli` image has only [`yomimi-cli`](./cli), with its own library. With the same compose file:

```sh
docker compose run --rm cli search "title"
docker compose --profile cli up -d cli      # check every 6 hours
```

It runs as user 1000, so folders you use instead of the volumes have to be writable for that user.

The app's image has the command too, for the library in that container:

```sh
docker compose exec -u 1000 yomimi yomimi-cli list
```

## Build it yourself

```sh
git clone https://github.com/HilthonTT/yomimi
cd yomimi
docker build -t yomimi .
docker build -t yomimi-cli --target cli .
```
