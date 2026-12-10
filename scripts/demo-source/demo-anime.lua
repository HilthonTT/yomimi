-- Test source for the player. Needs scripts/demo-source/serve.py running.
local BASE = "http://127.0.0.1:8765"

return {
  id = "demo-anime",
  name = "Demo episodes (local test)",
  kind = "anime",
  version = "1.0.0",

  episode = function(q)
    local ok, res = pcall(http.get, BASE .. "/episode?n=" .. math.floor(q.episode))
    if not ok then
      error("The demo server isn't running. Start it with: python3 scripts/demo-source/serve.py", 0)
    end
    if not res.ok then error("demo server: HTTP " .. res.status, 0) end
    return res:json()
  end,
}
