-- Novel source template. Copy it, change `id`, `name` and the URLs, then
-- install it from Settings → Extensions → From file.
-- The site below (example.com) is a placeholder; replace it with one you are allowed to use.

local BASE = "https://example.com"

return {
  id = "template-novel",
  name = "Template (novel)",
  -- Novels are manga on AniList. Having `text` instead of `pages` makes this a novel source.
  kind = "manga",
  version = "1.0.0",
  -- Sent with every request yomimi makes for this source, including images in the text.
  headers = { Referer = BASE .. "/" },

  -- Returns { { id, title, cover? }, ... }
  search = function(query)
    local res = http.get(BASE .. "/search?q=" .. url.encode(query))
    if not res.ok then error("search failed: HTTP " .. res.status) end
    local results = {}
    for _, link in ipairs(res:select(".result a")) do
      table.insert(results, { id = link:attr("href"), title = link:text() })
    end
    return results
  end,

  -- Returns { { id, number, title?, date?, language? }, ... } in any order.
  -- `language` (like "en") picks the voice when the novel is read aloud.
  chapters = function(entry_id)
    local doc = http.get(url.join(BASE, entry_id))
    local out = {}
    for i, row in ipairs(doc:select(".chapter-list a")) do
      table.insert(out, { id = row:attr("href"), number = i, title = row:text(), language = "en" })
    end
    return out
  end,

  -- Returns the chapter's HTML. yomimi removes scripts, styles and anything else that isn't text.
  -- `url` is the page it comes from, so relative links and images work.
  text = function(chapter_id)
    local page = url.join(BASE, chapter_id)
    local res = http.get(page)
    if not res.ok then error("chapter failed: HTTP " .. res.status) end
    local body = res:select_one(".chapter-text")
    return { html = body and body:inner_html() or "", url = page }
  end,
}
