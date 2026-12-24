# Writing extensions

yomimi includes a built-in MangaDex source that uses MangaDex's official API. Every other site
comes through extensions: small Lua 5.4 scripts that you write or install yourself from
**Settings → Extensions**. Start from one of the templates:

- [`template-manga.lua`](template-manga.lua): search, chapter list and page images
- [`template-novel.lua`](template-novel.lua): search, chapter list and chapter text
- [`template-anime.lua`](template-anime.lua): stream candidates for an episode

Only use sites you are allowed to use, and follow their terms and your local laws.

## Module shape

An extension is a file that returns a table:

| Field | Required | Description |
|---|---|---|
| `id` | yes | Unique; letters, digits, `-` and `_` only. Installing another file with the same id replaces it. |
| `name` | no | Display name; defaults to `id`. |
| `kind` | yes | `"manga"` or `"anime"`. |
| `version` | yes | Any string; the repository browser offers an update when it changes. |
| `headers` | no | Headers added to every request yomimi makes for this source, page images and streams included. |

### Manga

| Function | Returns |
|---|---|
| `search(query)` | `{ { id, title, cover? } }` |
| `chapters(entry_id)` | `{ { id, number, title?, volume?, group?, date? } }`, any order |
| `pages(chapter_id)` | Image URLs in order, or `{ url, headers }` tables |
| `resolve_url(link)` | Optional. `{ id, title, cover?, chapter? }` for a link to one of your `hosts`, or `nil` |

A manga extension that defines `resolve_url` must also list its sites in `hosts`, like
`hosts = { "example.com" }` (subdomains match too). Links to those sites pasted in **Download manga**
are passed to `resolve_url`. Return the series `id` and `title` as `chapters` expects them, and a
`chapter` id when the link points to a single chapter, so yomimi selects it.

### Novels

A novel source is a manga extension with `text(chapter_id)` instead of `pages`. It returns the
chapter's HTML, or `{ html, url }` where `url` is the page it comes from, so relative links and
images work. yomimi removes scripts, styles and everything else that isn't text or an image. Plain
text works too, with a paragraph per line. Set `language` on chapters (like `"en"`) to pick the
voice for reading aloud. Links pasted in **Download manga** aren't sent to novel sources.

### Anime

`episode(q)` receives:

| Field | Meaning |
|---|---|
| `anilist_id`, `mal_id` | IDs of the show |
| `titles` | Romaji, English, native and synonyms |
| `episode` | Episode number within the season |
| `absolute_episode` | Episode counted across seasons, when known |
| `total_episodes`, `resolution` | Episode count and the preferred resolution (`"1080"`) |

It returns a list of `{ title, url, kind, seeders?, size?, resolution?, file_hint?, headers? }` where
`kind` is `"magnet"`, `"torrent"` (a `.torrent` URL) or `"direct"` (an HTTP video URL). For batch
torrents, `file_hint` helps pick the right file; yomimi otherwise matches the episode number in file names.

## Lua API

The sandbox has `string`, `table`, `math`, `utf8` and `coroutine`. There is no `io`, `os`,
`require`, `load` or file access. Each call has 60 seconds and the script 64 MB of memory.

### `http`

```lua
local res = http.get(url, { headers = { ... } })
local res = http.post(url, body, { headers = { ... }, form = { ... } })  -- body: string, table (sent as JSON) or nil
```

Only `http` and `https` URLs are allowed; requests time out after 20 s and bodies are capped at 16 MB.

| Response member | Description |
|---|---|
| `res.status`, `res.ok`, `res.url` | Status code, whether it's 2xx, final URL after redirects |
| `res.body` / `res:text()` | Body as a string |
| `res:header(name)` | A response header (case-insensitive) |
| `res:json()` | Body decoded to Lua values |
| `res:select(css)` / `res:select_one(css)` | CSS selection over the body as HTML |

### `html`

`html.parse(str)` returns a document with `:select(css)`, `:select_one(css)` and `:text()`.
Elements have `:text()`, `:attr(name)`, `:html()`, `:inner_html()`, `:select(css)` and `:select_one(css)`.

### Others

| Function | Description |
|---|---|
| `json.decode(str)` / `json.encode(value)` | JSON conversion |
| `url.encode(str)` | Percent-encodes a query component |
| `url.join(base, relative)` | Resolves a relative URL |
| `log(msg)` / `print(msg)` | Writes to the app log |

Raise errors with `error("message")`; the message is shown in the app.

## Repositories

A repository is any URL serving an `index.json` like [`index.example.json`](index.example.json):

```json
[
  { "id": "my-source", "name": "My Source", "kind": "manga", "version": "1.0.0", "file": "my-source.lua", "nsfw": false }
]
```

`file` is relative to the index URL or absolute. Entries with `nsfw: true` are hidden unless
**Show adult content** is on. Add the index URL under **Settings → Extensions → Repository**.

## Testing without a real source

`scripts/demo-source/` has a local test server and three extensions for it. It generates numbered manga pages and 2-minute test episodes (with ffmpeg), so no real manga or anime is involved:

```bash
python3 scripts/demo-source/serve.py
```

Keep it running, then install `demo-manga.lua`, `demo-novel.lua` and/or `demo-anime.lua` from Settings → Extensions → From file.

Extensions can only reach public internet addresses, not this computer or other devices on your network. The same goes for the page and stream links they return: they must be `http` or `https` links to public addresses (or `magnet` links for `kind = "magnet"`). Pages with other links make the chapter fail, and other streams are left out. To let them reach the test server, start yomimi with `YOMIMI_EXTENSIONS_ALLOW_LOCAL=1` set, for example `YOMIMI_EXTENSIONS_ALLOW_LOCAL=1 cargo tauri dev`.

- **Manga:** any manga lists four test chapters. Chapter 2 has a two-page spread; chapter 4 uses tall pages for long-strip mode.
- **Novel:** any manga or novel lists five test chapters, each with an image.
- **Anime:** any episode offers one direct stream. Each episode has two silent audio tracks and two subtitle tracks (English and Signs), and takes a few seconds to generate the first time.
