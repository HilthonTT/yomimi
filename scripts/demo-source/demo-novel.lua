-- Test source for the novel reader. Needs scripts/demo-source/serve.py running.
local BASE = "http://127.0.0.1:8765"

local function get(path)
  local ok, res = pcall(http.get, BASE .. path)
  if not ok then
    error("The demo server isn't running. Start it with: python3 scripts/demo-source/serve.py", 0)
  end
  if not res.ok then error("demo server: HTTP " .. res.status, 0) end
  return res:json()
end

return {
  id = "demo-novel",
  name = "Demo novel (local test)",
  kind = "manga",
  version = "1.0.0",

  search = function(query)
    return get("/search?q=" .. url.encode(query))
  end,

  chapters = function(_)
    return get("/novel")
  end,

  text = function(chapter_id)
    return get("/novel/" .. chapter_id)
  end,
}
