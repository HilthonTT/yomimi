const REPO = "HilthonTT/yomimi";

const shot = document.getElementById("shot");
document.querySelectorAll(".tabs button").forEach((tab) => {
  tab.addEventListener("click", () => {
    document
      .querySelectorAll(".tabs button")
      .forEach((t) => t.setAttribute("aria-selected", t === tab));
    shot.classList.add("fading");
    const next = new Image();
    next.src = `media/screenshots/${tab.dataset.shot}.png`;
    next
      .decode()
      .catch(() => {})
      .finally(() => {
        shot.src = next.src;
        shot.alt = `yomimi ${tab.textContent} screenshot`;
        shot.classList.remove("fading");
      });
  });
});

function detectOs() {
  const p = (
    navigator.userAgentData?.platform ||
    navigator.platform ||
    navigator.userAgent
  ).toLowerCase();
  if (p.includes("win")) return "windows";
  if (p.includes("mac")) return "mac";
  if (p.includes("linux") && !/android/i.test(navigator.userAgent))
    return "linux";
  return null;
}

const os = detectOs();
const hero = document.getElementById("hero-download");
if (os) {
  const label = { windows: "Windows", mac: "macOS", linux: "Linux" }[os];
  hero.querySelector("span").textContent = `Download for ${label}`;
  document.querySelector(`.dl[data-os="${os}"]`)?.classList.add("mine");
}

const PATTERNS = {
  "windows-exe": /setup\.exe$/i,
  "windows-msi": /\.msi$/i,
  "mac-arm": /aarch64\.dmg$/i,
  "mac-intel": /x64\.dmg$/i,
  "linux-appimage": /\.AppImage$/i,
  "linux-deb": /\.deb$/i,
  "linux-rpm": /\.rpm$/i,
};
const PRIMARY = {
  windows: "windows-exe",
  mac: "mac-arm",
  linux: "linux-appimage",
};

fetch(`https://api.github.com/repos/${REPO}/releases/latest`)
  .then((r) => (r.ok ? r.json() : Promise.reject(r.status)))
  .then((release) => {
    document.getElementById("version").textContent = release.tag_name;
    for (const [key, re] of Object.entries(PATTERNS)) {
      const asset = release.assets.find((a) => re.test(a.name));
      const link = document.querySelector(`[data-asset="${key}"]`);
      if (asset && link) link.href = asset.browser_download_url;
    }
    const primary =
      os && release.assets.find((a) => PATTERNS[PRIMARY[os]].test(a.name));
    if (primary) hero.href = primary.browser_download_url;
  })
  .catch(() => {
    document.getElementById("release-note").textContent =
      "The first release isn't out yet. Until then, you can build yomimi from source.";
  });
