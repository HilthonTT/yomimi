-- Manga source template. Copy it, change `id`, `name` and the URLs, then
-- install it from Settings → Extensions → From file.
-- The site below (example.com) is a placeholder; replace it with one you are allowed to use.

local BASE = "https://example.com"

return {
  id = "template-manga",
  name = "Template (manga)",
  kind = "manga",
  version = "1.0.0",
  -- Sent with every request yomimi makes for this source, including page images.
  headers = { Referer = BASE .. "/" },
  hosts = { "example.com" },

  -- Returns { { id, title, cover? }, ... }
  search = function(query)
    local res = http.get(BASE .. "/search?q=" .. url.encode(query))
    if not res.ok then error("search failed: HTTP " .. res.status) end
    local results = {}
    for _, card in ipairs(res:select(".result")) do
      local link = card:select_one("a")
      local img = card:select_one("img")
      if link then
        table.insert(results, {
          id = link:attr("href"),
          title = link:text(),
          cover = img and url.join(BASE, img:attr("src") or "") or nil,
        })
      end
    end
    return results
  end,

  -- Returns { { id, number, title?, volume?, group?, date? }, ... } in any order.
  chapters = function(entry_id)
    local doc = http.get(url.join(BASE, entry_id))
    local out = {}
    for _, row in ipairs(doc:select(".chapter-list a")) do
      local number = tonumber((row:text()):match("([%d%.]+)"))
      if number then
        table.insert(out, { id = row:attr("href"), number = number, title = row:attr("title") })
      end
    end
    return out
  end,

  -- Returns image URLs in reading order. An entry can also be
  -- { url = "...", headers = { ... } } when a page needs its own headers.
  resolve_url = function(link)
    local path = link:match("^https?://[^/]+(/manga/[^/?#]+)")
    if not path then return nil end
    local doc = http.get(url.join(BASE, path))
    local heading = doc:select_one("h1")
    return {
      id = path,
      title = heading and heading:text() or path,
      chapter = link:match("(/manga/[^/]+/chapter/[^/?#]+)"),
    }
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
