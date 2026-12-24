---
title: Reading novels
description: Read EPUB novels and light novels in yomimi, with a table of contents, adjustable text and themes, and saved positions.
---

# Reading novels

yomimi reads EPUB books, such as light novels, web novels you have saved and public-domain classics, and online novels through extensions. They use their own reader, built for text: the words reflow to fit the window, and you choose the size, spacing, width, font and colours.

![The novel reader showing a chapter of Pride and Prejudice in the dark theme](./images/novel.jpg)

## Adding books

Books come from your [local files](./local-files), in the same folders as your manga.

1. Open **Local files** in the rail and choose the **Manga** tab.
2. Click **Add folder** and pick the folder with your `.epub` files, or put them in a manga folder you already use.
3. Click **Scan**.

Like manga, each book is matched to AniList by name. Light novels usually match their AniList entry. Books that don't match, such as most novels that aren't Japanese, are listed under **Not matched**, with a **Read** button that opens them straight away. **Match…** links one to an AniList title by hand.

Put the volumes of a series in one folder, named with their number, like `Volume 03.epub`. yomimi groups them into one series and lists them in order.

::: tip Free books to try
[Project Gutenberg](https://www.gutenberg.org) and [Standard Ebooks](https://standardebooks.org) have thousands of public-domain novels as EPUB files.
:::

## Online novels {#online-novels}

A [novel extension](./writing-extensions#novel-extensions) adds a site to the **Source** menu on details pages, like a manga extension does. Novels show novel sources first. Pick a chapter from the list to open it in the novel reader.

The contents panel lists every chapter, and the next one opens when you go past the end. The bar at the bottom shows how far you are into the chapter. Reaching the end marks the chapter as read, and yomimi remembers where you stopped in the chapter you're on.

To read on an e-reader or without a connection, download chapters with **Download unread**, or **Select** and then **Download**. They're saved together as one EPUB, with a table of contents and the chapters' images. The reader then uses the downloaded copy. The chapter list on the details page still comes from the site, so to read with no connection, add the `manga` folder of your download folder to your [local files](#adding-books) and open the book from there. To choose the chapters, the file name or one file per chapter, use the [Downloader](./downloads#the-downloader).

## Opening a book

- **Matched books:** open the title's details page and pick a volume from the list, or click **Start reading** or **Continue**.
- **Books that aren't matched:** click **Read** next to the book in **Local files**.

The book opens where you stopped last time, down to the paragraph.

Some EPUB files are made of fixed pages instead of text, like comic EPUBs and the EPUBs that yomimi's own [downloader](./downloads#the-downloader) makes from manga. Those open in the [manga reader](./reading) instead.

## Moving around

- Scroll with the mouse wheel or the trackpad.
- <kbd>→</kbd>, <kbd>PgDn</kbd> or <kbd>Space</kbd> scroll down by one screen. At the end of a chapter, they open the next one.
- <kbd>←</kbd>, <kbd>PgUp</kbd> or <kbd>Shift</kbd> <kbd>Space</kbd> scroll up. At the top of a chapter, they go back to the end of the previous one.
- <kbd>[</kbd> and <kbd>]</kbd> go to the previous or next chapter.
- At the bottom of each chapter, **Previous** and **Next** buttons do the same. The last chapter of a volume offers **Next volume** when the series has one.

Links inside the book work: a footnote or a link to another chapter jumps there, and links to websites open in your browser.

The thin bar at the bottom of the window and the percentage beside it show how far you are into the book.

## Contents

Click the list button in the toolbar, or press <kbd>T</kbd> or <kbd>C</kbd>, to open the book's table of contents. The section you're reading is highlighted, and the panel opens scrolled to it. Click any entry to jump there.

![The contents panel open beside the text](./images/novel-contents.jpg)

The name of the current section also shows under the book title in the toolbar. When a book has no table of contents, the panel lists its sections by number.

## Text and colours

Click **Aa** in the toolbar to change how the text looks.

![The text settings menu with the sepia theme](./images/novel-text.jpg)

| Setting | Range | Default |
| --- | --- | --- |
| Text size | 12 to 34 | 19 |
| Line spacing | 1.2 to 2.4 | 1.7 |
| Width | 480 to 1200 pixels | 720 |
| Font | Serif or Sans | Serif |
| Theme | Dark, Black, Sepia or Light | Dark |

Changes apply straight away and are kept for every book. **Black** uses a pure black background, which saves power on OLED screens.

## Fullscreen

Click the fullscreen button or press <kbd>F</kbd>. <kbd>Esc</kbd> closes the contents panel or the text menu if one is open, then stops [reading aloud](#reading-aloud), and otherwise goes back.

## Reading aloud {#reading-aloud}

Click the speaker button in the toolbar or press <kbd>R</kbd> to have the book read to you, starting from the top of the screen. The sentence being read is highlighted, the page follows it, and the next chapter starts on its own. If you scroll away, the page stays where you put it.

The bar at the bottom pauses, moves by a paragraph, and changes the speed and the voice. <kbd>R</kbd> pauses and resumes, and <kbd>Esc</kbd> stops. The voice you pick is remembered for each language on that device.

yomimi uses the voices your system or browser provides, and picks one in the book's language that runs on your device. Voices marked **(online)** send the text to the company that makes them. To get more voices, or one for another language, add them in your system's text-to-speech settings.

On Linux, voices depend on how your distribution builds WebKitGTK, and there may be none. In that case, open yomimi in a browser through [remote access](./remote).

## Progress

Your position is saved a moment after you stop scrolling, so you can close yomimi at any time.

For a book matched to AniList, reaching the end of the last chapter marks that volume as read and moves your library progress forward, the same way finishing a manga chapter does. With AniList or [MyAnimeList](./myanimelist) connected, the change is synced.

## Reading on other devices

To read your books on a phone, tablet or e-reader, turn on [remote access](./remote) and add yomimi's [OPDS catalog](./remote#opds-catalog) to a reading app such as KOReader.
