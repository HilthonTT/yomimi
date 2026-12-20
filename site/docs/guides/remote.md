---
title: Remote access and OPDS
description: Use yomimi from a phone, tablet or another computer, start watch parties, and read your library in OPDS apps like KOReader.
---

# Remote access and OPDS

Remote access lets other devices on your network use yomimi. Everything still runs on the computer where yomimi is installed, which has to stay on. Another device can use it in three ways:

- **In a browser:** the full yomimi interface, on a phone, tablet or another computer.
- **In a watch party:** everyone signed in watches in sync with your player.
- **In a reading app:** apps that support OPDS, like KOReader, list your local manga, comics and books, and download or stream them.

## Turning it on

1. Open **Settings → Remote access**.
2. Enter a **Password** of at least 6 characters and click **Save**. Every device needs it to sign in.
3. Turn on **Allow remote access**.

The card then lists the addresses to use on other devices.

![Remote access settings with the browser address and the OPDS catalog address](./images/remote-opds.jpg)

Only devices on the same network can reach yomimi. The first time, your firewall may ask whether to allow yomimi; allow it on private networks. If something else on the computer already uses port 43210, choose another **Port**.

Changing the password signs every device out. **Sign out all devices** does the same without changing it; reading apps that send the password keep working.

## HTTPS {#https}

Turn on **Use HTTPS** to encrypt the connection. yomimi makes its own certificate for this, so browsers warn about it the first time you open the address. Check that the **Certificate fingerprint** shown in Settings matches the one your browser shows in the certificate details, then continue. A new certificate (with a new fingerprint) is made when the computer's network address changes.

Some reading apps don't accept certificates like this one. Leave HTTPS off if your app can't connect.

::: warning Keep it on your own network
Remote access is meant for your home network. Don't forward its port on your router or expose it to the internet. Without [HTTPS](#https) the connection isn't encrypted, so anyone on the same network could see the password; don't use it that way on public or shared Wi-Fi.
:::

## In a browser

Open one of the listed addresses, like `http://192.168.1.20:43210`, in any browser on the other device and sign in with the password. You get the same interface as on the computer: browsing, your library, the reader and the player all work, and progress is saved on the computer.

A few things only work on the computer itself, such as choosing folders, installing updates and extensions, logging in to accounts, entering API keys, and changing remote access, network and torrent client settings.

## Watch parties

Start a watch party from the player's menu. Everyone signed in to remote access gets a **Join** button and follows your playback. Guests can't pause or seek for everyone. Watch parties work with the built-in player only.

## OPDS catalog {#opds-catalog}

[OPDS](https://opds.io) is the standard way reading apps browse online libraries. yomimi's catalog lists your [local files](./local-files) and the chapters you downloaded, so a reading app can download them or stream their pages.

### What's in the catalog

| Section | What it lists |
| --- | --- |
| Local library | Each manga, comic and book series in your manga folders, with its AniList cover when it's matched. Open a series to see its files. |
| Downloaded chapters | Chapters saved by the manga downloader. |

Each file can be downloaded as it is: CBZ, ZIP, EPUB or PDF. CBZ and ZIP files can also be read page by page without downloading the whole file, in apps that support page streaming (OPDS-PSE), such as Chunky, Panels and KOReader.

### Adding it to a reading app

Use the address shown under **OPDS catalog for reading apps**: the remote access address followed by `/opds`, like `http://192.168.1.20:43210/opds`.

When the app asks for a login, use **any user name** and your **remote access password**.

::: details KOReader
1. Open the top menu, then **Search** (the magnifying glass) → **OPDS catalog**.
2. Tap the **+** in the top left corner.
3. Enter a name like `yomimi`, the catalog address, any user name and your remote access password.
4. Tap **Save**, then open the catalog. Tap a file to download it; for CBZ files, KOReader also offers **Stream**.
:::

::: details Other apps
Panels and Chunky on iPad and iPhone, Moon+ Reader on Android and most other comic and e-book readers have an option to add an OPDS catalog or server, often called **Add server**, **Net library** or **Online catalogs**. Enter the catalog address, then any user name and your remote access password when asked.
:::

### Notes

- The catalog only shares files from your library folders and the downloader, never anything else on your computer.
- Reading in an OPDS app doesn't update your progress in yomimi.
- Too many wrong passwords in a row block sign-ins from that device for a minute. Other devices can still sign in.
- The password is stored as a hash, not as plain text.

## Troubleshooting

**The other device can't connect.** Check that both devices are on the same network, that the address matches the one in the card, and that your firewall allows yomimi. Guest or public Wi-Fi networks often keep devices apart.

**The reading app says the login failed.** Use the remote access password, not your AniList or MyAnimeList one. The user name can be anything but can't be empty in some apps.

**A series is missing from the catalog.** It isn't in a manga folder yet, or the folder hasn't been scanned. Open **Local files** and click **Scan**.
