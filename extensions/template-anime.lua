-- Anime source template. Copy it, change `id`, `name` and the API, then
-- install it from Settings → Extensions → From file.
-- The API below (example.com) is a placeholder; replace it with one you are allowed to use.

local API = "https://example.com/api"

return {
  id = "template-anime",
  name = "Template (anime)",
  kind = "anime",
  version = "1.0.0",

  -- `q` describes the episode yomimi wants:
  --   q.anilist_id, q.mal_id, q.titles (romaji, english, native, synonyms),
  --   q.episode, q.absolute_episode, q.total_episodes, q.resolution ("1080")
  -- Returns stream candidates:
  --   { title, url, kind = "magnet" | "torrent" | "direct",
  --     seeders?, size? (bytes), resolution?, file_hint?, headers? }
  episode = function(q)
    local results = {}
    for _, title in ipairs(q.titles) do
      local search = string.format("%s %02d", title, math.floor(q.episode))
      local res = http.get(API .. "/search?q=" .. url.encode(search), { headers = { Accept = "application/json" } })
      if res.ok then
        for _, item in ipairs(res:json().items or {}) do
          table.insert(results, {
            title = item.name,
            url = item.magnet,
            kind = "magnet",
            seeders = item.seeders,
            size = item.size,
            resolution = (item.name or ""):match("(%d%d%d%d?)p"),
          })
        end
      end
      if #results > 0 then break end
    end
    return results
  end,
}
