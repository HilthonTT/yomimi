---
title: Extensions
description: Install, update, enable and remove Lua extensions, and use extension repositories.
---

# Extensions

yomimi includes one built-in manga source, MangaDex, through MangaDex's official API (see [Built-in MangaDex](./downloads#built-in-mangadex)). Extensions are what connect it to any other site: a manga extension searches a site and returns chapters and page images, a [novel extension](./novels#online-novels) returns chapters as text, and an anime extension returns streams for an episode. Each one is a small Lua 5.4 script that runs in a sandbox.

::: warning Only install extensions you trust
The yomimi project doesn't provide, endorse or vet third-party extensions or repositories, and isn't affiliated with the sites they access. Only use sources you have the right to use, and follow their terms and your local laws. See the [disclaimer](../disclaimer).
:::

Everything on this page happens in **Settings → Extensions**.

![Settings → Extensions with the built-in sources, an installed extension and the repository field](./images/settings-extensions.jpg)

## Installing

There are three ways to install an extension.

### From a repository

A repository is a URL serving an `index.json` file that lists extensions.

1. Paste the index URL, for example `https://example.com/yomimi/index.json`, into the **Repository** field.
2. Its extensions appear underneath, each with its type, name and version.
3. Click **Install** next to the ones you want.

When the repository publishes a new version of an extension you have, its button changes to **Update**. Extensions you already have at the listed version show **Installed**. Click the refresh button next to the field to load the index again.

Entries marked as adult content (shown as **18+**) are hidden unless **Settings → Data → Show adult content** is on.

### From a URL

Paste a link to a `.lua` file into the field under **Installed** and press <kbd>Enter</kbd> or click **Install**.

### From a file

Click **From file** and pick a `.lua` file on your computer. This is the quickest way to try an extension you're writing.

Installing an extension with the same `id` as one you already have replaces it.

## Managing installed extensions

The **Installed** list shows each extension's type, name, id and version.

- **Toggle** an extension off to stop using it without removing it.
- **Uninstall** with the bin icon, then confirm.
- **Reload** with the refresh button next to **From file**, after you edit an extension's file on disk.

If an extension fails to load, its error is shown in red under its name.

Installed extensions are stored in the `extensions` folder inside yomimi's data folder. **Settings → About → Paths** shows where that is.

## Using extensions

Once an extension is installed, it appears in the **Source** menu on details pages of its type: manga extensions on manga, anime extensions on anime. If no extension of that type is installed, the details page says so.

The first time you open a manga with a source, yomimi searches it by title and may ask **Which of these is the right series?** Your choice is remembered. Use **Change match** to pick a different result.

## Moving titles to another source {#moving-titles}

When a site closes or an extension stops working, **Settings → Extensions → Move titles to another source** switches your manga over together:

1. Choose the source to move from. It can be one you've already turned off or uninstalled. The number is how many library titles and [bookmarks](./downloads#bookmarks) are matched to it.
2. Choose the source to move to and click **Find matches**. yomimi searches it for each title.
3. Check the list. Titles with exactly the same name are ticked; for the others, pick the right series from the menu. The line underneath shows how far the new source goes, in red when that's behind where you are.
4. Click **Move**. Titles you leave unticked stay where they are.

Your progress, history and downloaded chapters don't change.

## What extensions can do

The sandbox keeps extensions limited:

- They can make HTTP and HTTPS requests, parse HTML and JSON, and log messages.
- They have no access to your files, can't run programs and can't load other code.
- Each call has 60 seconds to finish, and each script can use up to 64 MB of memory.

To write your own, see [Writing extensions](./writing-extensions).
