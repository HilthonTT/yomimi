---
title: Writing extensions
description: The yomimi extension format, the Lua API, repositories and how to test an extension locally.
---

# Writing extensions

An extension is a Lua 5.4 file that returns a table. The fastest way to start is to copy one of the templates in the repository and change it:

- [`template-manga.lua`](https://github.com/HilthonTT/yomimi/blob/main/extensions/template-manga.lua): search, chapter list and page images.
- [`template-novel.lua`](https://github.com/HilthonTT/yomimi/blob/main/extensions/template-novel.lua): search, chapter list and chapter text.
- [`template-anime.lua`](https://github.com/HilthonTT/yomimi/blob/main/extensions/template-anime.lua): stream candidates for an episode.

Then install your file from **Settings → Extensions → From file**. After editing it, click the reload button in the same section.

Only write extensions for sites you are allowed to use, and follow their terms and your local laws.

## Module shape

| Field | Required | Description |
| --- | --- | --- |
| `id` | yes | Unique. Letters, digits, `-` and `_` only. Installing another file with the same id replaces it. |
| `name` | no | Display name. Defaults to `id`. |
| `kind` | yes | `"manga"` or `"anime"`. |
| `version` | yes | Any string. The repository list offers an update when it changes. |
| `headers` | no | Headers added to every request yomimi makes for this source, page images and streams included. |

## Manga extensions

A manga extension provides three functions:

| Function | Returns |
| --- | --- |
| `search(query)` | `{ { id, title, cover? } }` |
| `chapters(entry_id)` | `{ { id, number, title?, volume?, group?, date? } }`, in any order |
| `pages(chapter_id)` | Image URLs in reading order, or `{ url, headers }` tables for pages that need their own headers |

It can also accept pasted links. List the sites in `hosts` and add `resolve_url(link)`. When someone
pastes a link to one of those sites (subdomains included) in **Download manga**, yomimi calls
`resolve_url` with it. Return `{ id, title, cover?, chapter? }`, where `id` is the series id that
`chapters` takes, and `chapter` is set when the link points to one chapter. Return `nil` for links
that aren't a series or a chapter.

```lua
  hosts = { "example.com" },

  resolve_url = function(link)
    local path = link:match("^https?://[^/]+(/manga/[^/?#]+)")
    if not path then return nil end
    local doc = http.get(url.join(BASE, path))
    return {
      id = path,
      title = doc:select_one("h1"):text(),
      chapter = link:match("(/manga/[^/]+/chapter/[^/?#]+)"),
    }
  end,
```

A shortened example, based on the template:

```lua
local BASE = "https://example.com"

return {
  id = "my-manga-source",
  name = "My manga source",
  kind = "manga",
  version = "1.0.0",
  headers = { Referer = BASE .. "/" },

  search = function(query)
    local res = http.get(BASE .. "/search?q=" .. url.encode(query))
    if not res.ok then error("search failed: HTTP " .. res.status) end
    local results = {}
    for _, card in ipairs(res:select(".result")) do
      local link = card:select_one("a")
      if link then
        table.insert(results, { id = link:attr("href"), title = link:text() })
      end
    end
    return results
  end,

  chapters = function(entry_id)
    local doc = http.get(url.join(BASE, entry_id))
    local out = {}
    for _, row in ipairs(doc:select(".chapter-list a")) do
      local number = tonumber((row:text()):match("([%d%.]+)"))
      if number then
        table.insert(out, { id = row:attr("href"), number = number })
      end
    end
    return out
  end,

  pages = function(chapter_id)
    local doc = http.get(url.join(BASE, chapter_id))
    local pages = {}
    for _, img in ipairs(doc:select(".reader img")) do
      table.insert(pages, url.join(BASE, img:attr("data-src") or img:attr("src")))
    end
    return pages
  end,
}
```

## Novel extensions {#novel-extensions}

A novel source is a manga extension (`kind = "manga"`) with a `text(chapter_id)` function instead of `pages`. Its chapters open in the [novel reader](./novels).

| `text` returns | Description |
| --- | --- |
| A string | The chapter's HTML. Plain text works too, with a paragraph per line. |
| `{ html, url }` | The same, with the address of the page it comes from, so relative links and images work |

```lua
  text = function(chapter_id)
    local page = url.join(BASE, chapter_id)
    local body = http.get(page):select_one(".chapter-text")
    return { html = body and body:inner_html() or "", url = page }
  end,
```

yomimi removes scripts, styles and everything else that isn't text or an image, so there's no need to clean the HTML. Set `language` on the chapters, for example `"en"`, so [reading aloud](./novels#reading-aloud) picks the right voice. Pasted links work as they do for manga sources, with `hosts` and `resolve_url`.

## Anime extensions

An anime extension provides one function, `episode(q)`. The `q` table describes the episode yomimi wants:

| Field | Meaning |
| --- | --- |
| `anilist_id`, `mal_id` | IDs of the show |
| `titles` | Romaji, English, native and synonyms |
| `episode` | Episode number within the season |
| `absolute_episode` | Episode counted across seasons, when known |
| `total_episodes` | Episode count of the show |
| `resolution` | The preferred resolution from settings, for example `"1080"` |

It returns a list of stream candidates:

| Field | Required | Description |
| --- | --- | --- |
| `title` | yes | Shown in the stream list |
| `url` | yes | The magnet link, `.torrent` URL or video URL |
| `kind` | yes | `"magnet"`, `"torrent"` (a `.torrent` URL) or `"direct"` (an HTTP video URL) |
| `seeders` | no | Number of seeders |
| `size` | no | Size in bytes |
| `resolution` | no | For example `"1080"` |
| `file_hint` | no | Helps pick the right file in a batch torrent. Without it, yomimi matches the episode number in file names. |
| `headers` | no | Headers for this stream |

## Lua API

The sandbox has the `string`, `table`, `math`, `utf8` and `coroutine` libraries. There is no `io`, `os`, `require`, `load` or file access. Each call has 60 seconds to finish and the script has 64 MB of memory.

### `http`

```lua
local res = http.get(url, { headers = { ... } })
local res = http.post(url, body, { headers = { ... }, form = { ... } })
```

`body` is a string, a table (sent as JSON) or `nil`. Only `http` and `https` URLs are allowed. Requests time out after 20 seconds and bodies are capped at 16 MB.

| Response member | Description |
| --- | --- |
| `res.status`, `res.ok`, `res.url` | Status code, whether it's 2xx, and the final URL after redirects |
| `res.body` / `res:text()` | Body as a string |
| `res:header(name)` | A response header, case-insensitive |
| `res:json()` | Body decoded to Lua values |
| `res:select(css)` / `res:select_one(css)` | CSS selection over the body as HTML |

### `html`

`html.parse(str)` returns a document with `:select(css)`, `:select_one(css)` and `:text()`. Elements have `:text()`, `:attr(name)`, `:html()`, `:inner_html()`, `:select(css)` and `:select_one(css)`.

### Other functions

| Function | Description |
| --- | --- |
| `json.decode(str)` / `json.encode(value)` | JSON conversion |
| `url.encode(str)` | Percent-encodes a query component |
| `url.join(base, relative)` | Resolves a relative URL |
| `log(msg)` / `print(msg)` | Writes to the app log |

Raise errors with `error("message")`. The message is shown in the app.

## Publishing a repository

A repository is any URL that serves an `index.json` like this one:

```json
[
  {
    "id": "my-source",
    "name": "My Source",
    "kind": "manga",
    "version": "1.0.0",
    "file": "my-source.lua",
    "nsfw": false
  }
]
```

- `file` is relative to the index URL, or an absolute URL.
- Entries with `"nsfw": true` are hidden unless **Show adult content** is on.
- Bump `version` when you change an extension so users are offered the update.

Any static host works, for example GitHub Pages or a raw file URL. Users add the index URL under **Settings → Extensions → Repository**. See [`index.example.json`](https://github.com/HilthonTT/yomimi/blob/main/extensions/index.example.json) in the repository.

## Testing without a real source {#testing-without-a-real-source}

The repository includes a local test server and three extensions for it in [`scripts/demo-source/`](https://github.com/HilthonTT/yomimi/tree/main/scripts/demo-source). It generates numbered manga pages and 2-minute test episodes with ffmpeg, so no real manga or anime is involved.

```sh
python3 scripts/demo-source/serve.py
```

Keep it running, then install `demo-manga.lua`, `demo-novel.lua` and/or `demo-anime.lua` from **Settings → Extensions → From file**.

Extensions can only reach public internet addresses, not this computer or other devices on your network. The same goes for the page and stream links they return: they must be `http` or `https` links to public addresses (or `magnet` links for `kind = "magnet"`). Pages with other links make the chapter fail, and other streams are left out. To let them reach the test server, start yomimi with `YOMIMI_EXTENSIONS_ALLOW_LOCAL=1` set, for example `YOMIMI_EXTENSIONS_ALLOW_LOCAL=1 cargo tauri dev`.

- **Manga:** any manga lists four test chapters. Chapter 2 has a two-page spread, and chapter 4 uses tall pages for long-strip mode.
- **Novel:** any manga or novel lists five test chapters, each with an image.
- **Anime:** any episode offers one direct stream. Each episode has two silent audio tracks and two subtitle tracks (English and Signs), and takes a few seconds to generate the first time.

## Debugging

- If an extension fails to load, the error appears under it in **Settings → Extensions**.
- Errors raised during a search or stream lookup are shown in the app.
- `log()` and `print()` write to the app log, which you can open from **Settings → About**. See [Troubleshooting](../troubleshooting#getting-logs).
