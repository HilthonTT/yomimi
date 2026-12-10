const REPO = "HilthonTT/yomimi";
const API = `https://api.github.com/repos/${REPO}`;
const THEME_KEY = "yomimi-theme";

const root = document.documentElement;
const themeToggle = document.getElementById("theme-toggle");
const themeMeta = document.querySelector('meta[name="theme-color"]');
const prefersLight = window.matchMedia("(prefers-color-scheme: light)");

function storedTheme() {
  try {
    const t = localStorage.getItem(THEME_KEY);
    return t === "light" || t === "dark" ? t : null;
  } catch {
    return null;
  }
}

function applyTheme(theme) {
  root.dataset.theme = theme;
  themeMeta.content = theme === "light" ? "#f5f0e6" : "#111113";
  themeToggle.setAttribute(
    "aria-label",
    theme === "light" ? "Switch to dark theme" : "Switch to light theme",
  );
}

applyTheme(
  storedTheme() || (root.dataset.theme === "light" ? "light" : "dark"),
);

themeToggle.addEventListener("click", () => {
  const next = root.dataset.theme === "light" ? "dark" : "light";
  applyTheme(next);
  try {
    localStorage.setItem(THEME_KEY, next);
  } catch {}
});

prefersLight.addEventListener?.("change", (e) => {
  if (!storedTheme()) applyTheme(e.matches ? "light" : "dark");
});

function setupTabs(list, onSelect) {
  const tabs = [...list.querySelectorAll('[role="tab"]')];
  const select = (tab, focus) => {
    tabs.forEach((t) => {
      const on = t === tab;
      t.setAttribute("aria-selected", on);
      t.tabIndex = on ? 0 : -1;
    });
    if (focus) tab.focus();
    onSelect(tab);
  };
  tabs.forEach((tab, i) => {
    tab.type = "button";
    tab.tabIndex = tab.getAttribute("aria-selected") === "true" ? 0 : -1;
    tab.addEventListener("click", () => select(tab));
    tab.addEventListener("keydown", (e) => {
      const target = {
        ArrowRight: i + 1,
        ArrowLeft: i - 1,
        Home: 0,
        End: tabs.length - 1,
      }[e.key];
      if (target === undefined) return;
      e.preventDefault();
      select(tabs[(target + tabs.length) % tabs.length], true);
    });
  });
}

const shot = document.getElementById("shot");
setupTabs(document.querySelector("#screenshots .tabs"), (tab) => {
  const src = `media/screenshots/${tab.dataset.shot}.png`;
  if (shot.getAttribute("src") === src) return;
  shot.classList.add("fading");
  const next = new Image();
  next.src = src;
  next
    .decode()
    .catch(() => {})
    .finally(() => {
      shot.src = src;
      shot.alt = `yomimi ${tab.textContent.trim()} screenshot`;
      shot.classList.remove("fading");
    });
});

setupTabs(document.querySelector("#reader .tabs"), (tab) => {
  document.querySelectorAll("#reader .mode").forEach((panel) => {
    panel.hidden = panel.id !== tab.getAttribute("aria-controls");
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
  document
    .querySelectorAll(`.asset-table tr[data-row^="${os}-"]`)
    .forEach((row) => row.classList.add("mine"));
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
const SUMS = /^sha256sums(\.txt)?$/i;

const escapeHtml = (s) =>
  String(s).replace(
    /[&<>"']/g,
    (c) =>
      ({
        "&": "&amp;",
        "<": "&lt;",
        ">": "&gt;",
        '"': "&quot;",
        "'": "&#39;",
      })[c],
  );

function formatDate(iso) {
  const d = new Date(iso);
  return isNaN(d)
    ? ""
    : d.toLocaleDateString("en", {
        year: "numeric",
        month: "long",
        day: "numeric",
      });
}

function formatSize(bytes) {
  if (!bytes) return "–";
  const mb = bytes / 1048576;
  return mb >= 1 ? `${mb.toFixed(1)} MB` : `${Math.ceil(bytes / 1024)} KB`;
}

function inlineMarkdown(text) {
  return escapeHtml(text)
    .split(/(`[^`]+`)/)
    .map((part, i) =>
      i % 2
        ? `<code>${part.slice(1, -1)}</code>`
        : part
            .replace(/\*\*(.+?)\*\*/g, "<strong>$1</strong>")
            .replace(
              /\[([^\]]+)\]\((https?:\/\/[^\s)]+)\)/g,
              '<a href="$2" rel="noopener">$1</a>',
            ),
    )
    .join("");
}

function renderMarkdown(md) {
  const out = [];
  let para = [];
  let list = null;
  const flush = () => {
    if (para.length) out.push(`<p>${inlineMarkdown(para.join(" "))}</p>`);
    para = [];
  };
  const closeList = () => {
    if (list) out.push(`<ul>${list.join("")}</ul>`);
    list = null;
  };
  const lines = md
    .replace(/<!--[\s\S]*?-->/g, "")
    .replace(/\r\n?/g, "\n")
    .split("\n");
  for (const raw of lines) {
    const line = raw.trim();
    let m;
    if (!line) {
      flush();
      closeList();
    } else if ((m = line.match(/^(#{1,6})\s+(.*?)\s*#*$/))) {
      flush();
      closeList();
      const level = Math.min(m[1].length + 3, 6);
      out.push(`<h${level}>${inlineMarkdown(m[2])}</h${level}>`);
    } else if ((m = line.match(/^[-*+]\s+(.*)$/))) {
      flush();
      (list ||= []).push(`<li>${inlineMarkdown(m[1])}</li>`);
    } else {
      closeList();
      para.push(line);
    }
  }
  flush();
  closeList();
  return out.join("");
}

function fillDownloads(release) {
  const assets = release.assets || [];
  document.getElementById("version").textContent = release.tag_name;

  for (const [key, re] of Object.entries(PATTERNS)) {
    const asset = assets.find((a) => re.test(a.name));
    if (asset) {
      document
        .querySelectorAll(`[data-asset="${key}"]`)
        .forEach((link) => (link.href = asset.browser_download_url));
    }
    const row = document.querySelector(`tr[data-row="${key}"]`);
    if (!row) continue;
    const file = row.querySelector(".file a");
    if (!asset) {
      row.classList.add("missing");
      file.textContent = "Not in this release";
      file.href = release.html_url;
      continue;
    }
    file.textContent = asset.name;
    row.querySelector(".size").textContent = formatSize(asset.size);
    const sum = assets.find(
      (a) => a.name.toLowerCase() === `${asset.name.toLowerCase()}.sha256`,
    );
    if (sum) {
      const cell = row.querySelector(".sum");
      cell.textContent = "";
      const a = document.createElement("a");
      a.href = sum.browser_download_url;
      a.textContent = ".sha256";
      a.setAttribute("aria-label", `SHA-256 checksum for ${asset.name}`);
      cell.append(a);
    }
  }

  const primary = os && assets.find((a) => PATTERNS[PRIMARY[os]].test(a.name));
  if (primary) hero.href = primary.browser_download_url;

  const meta = document.getElementById("release-meta");
  const parts = [
    `<a href="${escapeHtml(release.html_url)}">${escapeHtml(release.tag_name)}</a>`,
  ];
  const date = formatDate(release.published_at || release.created_at);
  if (date) parts.push(`released ${escapeHtml(date)}`);
  const sums = assets.find((a) => SUMS.test(a.name));
  if (sums) {
    parts.push(
      `<a href="${escapeHtml(sums.browser_download_url)}">${escapeHtml(sums.name)}</a>`,
    );
  }
  meta.innerHTML = parts.join(" · ");
}

function renderReleases(releases) {
  const list = document.getElementById("release-list");
  if (!releases.length) {
    list.innerHTML = '<p class="empty">No releases yet.</p>';
    return;
  }
  list.innerHTML = releases
    .slice(0, 5)
    .map((r, i) => {
      const date = formatDate(r.published_at || r.created_at);
      const title =
        r.name && r.name !== r.tag_name
          ? ` <span class="badge">${escapeHtml(r.name)}</span>`
          : "";
      const pre = r.prerelease ? ' <span class="badge">Pre-release</span>' : "";
      const body = r.body?.trim()
        ? renderMarkdown(r.body)
        : "<p>No notes for this release.</p>";
      return `<details class="release"${i === 0 ? " open" : ""}>
        <summary><span class="tag">${escapeHtml(r.tag_name)}${title}${pre}${
          date
            ? ` <time datetime="${escapeHtml(r.published_at || r.created_at)}">${escapeHtml(date)}</time>`
            : ""
        }</span></summary>
        <div class="notes">${body}<a class="link" href="${escapeHtml(r.html_url)}">View on GitHub</a></div>
      </details>`;
    })
    .join("");
}

function releasesFailed() {
  document.getElementById("release-list").innerHTML =
    `<p class="empty">Release notes couldn't be loaded right now. You can read them on <a href="https://github.com/${REPO}/releases">GitHub</a>.</p>`;
}

fetch(`${API}/releases?per_page=10`)
  .then((r) => (r.ok ? r.json() : Promise.reject(r.status)))
  .then((all) => {
    const releases = all.filter((r) => !r.draft);
    renderReleases(releases);
    const latest = releases.find((r) => !r.prerelease) || releases[0];
    if (!latest) {
      document.getElementById("release-note").textContent =
        "The first release isn't out yet. Until then, you can build yomimi from source.";
      return;
    }
    fillDownloads(latest);
  })
  .catch(() => {
    releasesFailed();
    document.getElementById("release-note").textContent =
      "Couldn't reach GitHub just now. The links below open the latest release page.";
  });
