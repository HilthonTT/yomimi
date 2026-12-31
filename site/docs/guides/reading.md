---
title: Reading manga
description: Reading modes, direction, zoom, auto-scroll, auto-next, chapter selection and downloads in the yomimi reader.
---

# Reading manga

The reader has three layouts, works right-to-left or left-to-right, and remembers where you stopped. This page covers the reader itself and the chapter list on a manga's details page.

To read anything you need a manga source: the built-in [MangaDex](./downloads#built-in-mangadex) source, a manga extension (see [Extensions](./extensions)), or manga files in a [local folder](./local-files). For novels, see [Reading novels](./novels).

![The reader in paged mode with a page of Pepper&Carrot](/media/screenshots/reader.png)

## Opening a chapter

On a manga's details page:

1. Pick a source in the **Source** menu. If yomimi asks **Which of these is the right series?**, choose the matching result. **Change match** lets you fix it later.
2. Click **Start reading** or **Continue · Ch N** to pick up after the last chapter you read, or click any chapter in the list.

Use **Newest first** and **Oldest first** to sort the list. Read chapters are dimmed.

## The reader toolbar

The bar at the top has, from left to right: **Back**, the title and chapter, the layout menu, the fit menu, the direction button, **Chapters**, **Reader settings** and **Fullscreen**. A second bar at the bottom has previous and next chapter buttons and a page slider, plus the auto-scroll controls in long-strip mode.

The bars hide after a couple of seconds. Move the mouse to the top of the window or click the middle of the page to bring them back, and press <kbd>Tab</kbd> to show or hide them for good.

## Layouts

Switch layouts from the toolbar or press <kbd>M</kbd> to cycle through them.

### Paged

One page at a time. Click the left or right third of the page, or use the arrow keys, to turn pages.

### Double page

Two pages side by side, in reading order, like a printed volume. The first page is shown on its own, and so are wide pages (pages wider than they are tall), so two-page spreads aren't split.

Some chapters have no cover, which puts the two halves of a spread on different screens. Turn on **Shift page pairs** in the reader's settings menu, or press <kbd>O</kbd>, to pair the first page with the second. It's remembered for each title.

### Long strip

All pages in one continuous vertical scroll, for webtoons and other vertical comics. Scroll with the mouse, <kbd>↑</kbd> <kbd>↓</kbd>, <kbd>Space</kbd> or <kbd>PgUp</kbd> <kbd>PgDn</kbd>. When you come back to a chapter, it reopens at the exact scroll position.

## Fit

The fit menu sets how pages are scaled:

- **Fit height:** the whole page fits on screen. This is the default.
- **Fit width:** the page fills the width; scroll to see the rest.
- **Original size:** the image at its own resolution.

## Reading direction

The direction button switches between **Right to left**, used by most manga, and **Left to right**. The default is right to left.

In paged and double-page modes, the direction decides which way the arrow keys, <kbd>A</kbd> <kbd>D</kbd> and the page-click areas move. In right-to-left mode, <kbd>←</kbd> goes to the next page. <kbd>Space</kbd> and <kbd>PgDn</kbd> always go forward, whatever the direction.

Direction doesn't apply to long strip, which always scrolls down.

## Per-title preferences

Layout, fit, direction, auto-next and auto-scroll speed changed inside the reader are remembered for that title. Titles you haven't customised use the defaults from **Settings → Reader**.

## Zoom

In paged and double-page modes:

- **Double-click** a point on the page to zoom in there. Double-click again to reset.
- Hold <kbd>Ctrl</kbd> and use the mouse wheel to zoom around the pointer.
- <kbd>+</kbd> and <kbd>−</kbd> zoom in and out, <kbd>0</kbd> resets.
- While zoomed in, drag the page or use the mouse wheel to pan.
- <kbd>Esc</kbd> resets the zoom before it does anything else.

## Page colours {#page-colours}

The reader's settings menu has two controls for reading in the dark:

- **Brightness** dims the pages, down to 30%.
- **Colors** shows pages as **Normal**, **Sepia**, **Gray** or **Invert**. Invert turns white pages black and keeps colour pages' hues close to the original.

Like the layout, these are remembered for each title.

![Opening a chapter and changing the page brightness and colours](/media/screenshots/howto-reader.gif)

## Auto-scroll

In long-strip mode, press <kbd>P</kbd> or click **Auto-scroll** in the bottom bar to scroll on its own. Adjust the speed from 1 to 10 with <kbd>+</kbd> and <kbd>−</kbd> or the buttons next to it. Scrolling with the mouse wheel, clicking the page or using the scroll keys stops it.

The default speed is in **Settings → Reader → Auto-scroll speed**.

## Auto-next

When you reach the end of a chapter, the reader shows **End of chapter** and a **Next chapter** button. With **Auto-next chapter** on, the next chapter opens on its own after a 3-second countdown. Click **Cancel** to stay.

Auto-next is on by default. Change it in the reader's settings menu, or set the default in **Settings → Reader**.

The next chapter's pages start loading before you reach the end, so it opens without a wait.

## Chapter panel

Press <kbd>C</kbd> or click **Chapters** in the toolbar to open a list of all chapters, scrolled to the one you're reading. Read chapters have a check mark. Click a chapter to jump to it. <kbd>[</kbd> and <kbd>]</kbd> go to the previous and next chapter without opening the panel.

## Progress

The reader saves your position as you read. A chapter counts as read, and your library progress moves forward, when you reach its last page. If you're logged in to AniList, that change is synced. See [Library and AniList sync](./library).

## Selecting chapters {#selecting-chapters}

On a manga's details page you can act on several chapters at once:

1. Click **Select**, right-click a chapter, or <kbd>Shift</kbd>-click a chapter.
2. Tick the chapters you want, or use **All** or **Unread** to select them in one go.
3. Choose an action:
   - **Mark read** sets your progress to the highest selected chapter.
   - **Mark unread** sets your progress back to just before the lowest selected chapter.
   - **Download** queues the selected chapters for offline reading.
4. Click **Done** or press <kbd>Esc</kbd> to leave selection mode.

## Downloading chapters

Chapters download as CBZ files with a `ComicInfo.xml` inside by default, so other comic readers can open them too. Change the format, or bundle chapters by volume, in **Settings → Downloads**, or use the [Downloader](./downloads#the-downloader) page for one batch.

- **Download unread** on the details page queues every chapter after your current progress.
- **Select**, then **Download**, queues the chapters you picked.

When a chapter has been downloaded as CBZ or images, the reader opens it from disk instead of the source. **Settings → Data → Offline mode** limits yomimi to downloaded chapters and local files. Downloads that are queued wait until it's off. Follow the queue on the **Downloads** page, under **Manga chapters**. See [Downloads and storage](./downloads).

When the source can't be reached, or offline mode is on, the details page lists the downloaded chapters the reader can open, with the reason above them. Click **Retry** to load the full list again.

## Page cache

Pages you read online are cached on disk so they open faster the next time. Set the cache size in **Settings → Data → Page cache** (2 GB by default) or clear it there.

## Shortcuts

See [Keyboard shortcuts](./shortcuts#reader) for the full list.
