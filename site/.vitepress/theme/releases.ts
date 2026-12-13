import { reactive } from "vue";
import type { Lang } from "./i18n";

export const REPO = "HilthonTT/yomimi";
export const REPO_URL = `https://github.com/${REPO}`;
export const LATEST_URL = `${REPO_URL}/releases/latest`;
const API = `https://api.github.com/repos/${REPO}/releases?per_page=10`;

export type Os = "windows" | "mac" | "linux";

export interface Asset {
  name: string;
  size: number;
  browser_download_url: string;
}

export interface Release {
  tag_name: string;
  name: string | null;
  html_url: string;
  body: string | null;
  draft: boolean;
  prerelease: boolean;
  published_at: string | null;
  created_at: string;
  assets: Asset[];
}

export const OS_LABEL: Record<Os, string> = {
  windows: "Windows",
  mac: "macOS",
  linux: "Linux",
};

export interface Package {
  key: string;
  os: Os;
  label: string;
  pattern: RegExp;
}

export const PACKAGES: Package[] = [
  { key: "windows-exe", os: "windows", label: "Installer (.exe)", pattern: /setup\.exe$/i },
  { key: "windows-msi", os: "windows", label: ".msi package", pattern: /\.msi$/i },
  { key: "mac-arm", os: "mac", label: "Apple Silicon (.dmg)", pattern: /(apple-silicon|aarch64)\.dmg$/i },
  { key: "mac-intel", os: "mac", label: "Intel (.dmg)", pattern: /(intel|x64)\.dmg$/i },
  { key: "linux-appimage", os: "linux", label: "AppImage", pattern: /\.AppImage$/i },
  { key: "linux-deb", os: "linux", label: ".deb (Debian, Ubuntu)", pattern: /\.deb$/i },
  { key: "linux-rpm", os: "linux", label: ".rpm (Fedora, openSUSE)", pattern: /\.rpm$/i },
];

export const PRIMARY: Record<Os, string> = {
  windows: "windows-exe",
  mac: "mac-arm",
  linux: "linux-appimage",
};

const SUMS = /^sha256sums(\.txt)?$/i;

type Status = "idle" | "loading" | "ready" | "empty" | "error";

export const state = reactive<{
  status: Status;
  releases: Release[];
  latest: Release | null;
}>({ status: "idle", releases: [], latest: null });

let pending: Promise<void> | null = null;

export function loadReleases(): Promise<void> {
  if (pending) return pending;
  state.status = "loading";
  pending = fetch(API, { headers: { Accept: "application/vnd.github+json" } })
    .then((r) => (r.ok ? r.json() : Promise.reject(r.status)))
    .then((all: Release[]) => {
      const releases = all.filter((r) => !r.draft);
      state.releases = releases;
      state.latest = releases.find((r) => !r.prerelease) || releases[0] || null;
      state.status = state.latest ? "ready" : "empty";
    })
    .catch(() => {
      state.status = "error";
    });
  return pending;
}

export function detectOs(): Os | null {
  if (typeof navigator === "undefined") return null;
  const nav = navigator as Navigator & { userAgentData?: { platform?: string } };
  const p = (nav.userAgentData?.platform || nav.platform || nav.userAgent || "").toLowerCase();
  if (/android|iphone|ipad/i.test(nav.userAgent)) return null;
  if (p.includes("win")) return "windows";
  if (p.includes("mac")) return "mac";
  if (p.includes("linux")) return "linux";
  return null;
}

export function findAsset(release: Release | null, key: string): Asset | null {
  const pkg = PACKAGES.find((p) => p.key === key);
  if (!release || !pkg) return null;
  return release.assets.find((a) => pkg.pattern.test(a.name)) || null;
}

export function checksumFor(release: Release | null, asset: Asset | null): Asset | null {
  if (!release || !asset) return null;
  const want = `${asset.name.toLowerCase()}.sha256`;
  return release.assets.find((a) => a.name.toLowerCase() === want) || null;
}

export function sumsFile(release: Release | null): Asset | null {
  return release?.assets.find((a) => SUMS.test(a.name)) || null;
}

export function formatDate(iso: string | null | undefined, lang: Lang = "en"): string {
  if (!iso) return "";
  const d = new Date(iso);
  return isNaN(d.getTime())
    ? ""
    : d.toLocaleDateString(lang, { year: "numeric", month: "long", day: "numeric" });
}

export function formatSize(bytes: number | undefined, lang: Lang = "en"): string {
  if (!bytes) return "–";
  const mb = bytes / 1048576;
  if (lang === "fr") {
    return mb >= 1 ? `${mb.toFixed(1).replace(".", ",")}\u00a0Mo` : `${Math.ceil(bytes / 1024)}\u00a0Ko`;
  }
  return mb >= 1 ? `${mb.toFixed(1)} MB` : `${Math.ceil(bytes / 1024)} KB`;
}

const escapeHtml = (s: string) =>
  String(s).replace(
    /[&<>"']/g,
    (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c] as string,
  );

function inline(text: string): string {
  return escapeHtml(text)
    .split(/(`[^`]+`)/)
    .map((part, i) =>
      i % 2
        ? `<code>${part.slice(1, -1)}</code>`
        : part
            .replace(/\*\*(.+?)\*\*/g, "<strong>$1</strong>")
            .replace(
              /\[([^\]]+)\]\((https?:\/\/[^\s)]+)\)/g,
              '<a href="$2" target="_blank" rel="noopener">$1</a>',
            ),
    )
    .join("");
}

export function renderMarkdown(md: string): string {
  const out: string[] = [];
  let para: string[] = [];
  let list: string[] | null = null;
  const flush = () => {
    if (para.length) out.push(`<p>${inline(para.join(" "))}</p>`);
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
    let m: RegExpMatchArray | null;
    if (!line) {
      flush();
      closeList();
    } else if ((m = line.match(/^(#{1,6})\s+(.*?)\s*#*$/))) {
      flush();
      closeList();
      const level = Math.min(m[1].length + 3, 6);
      out.push(`<h${level}>${inline(m[2])}</h${level}>`);
    } else if ((m = line.match(/^[-*+]\s+(.*)$/))) {
      flush();
      (list ||= []).push(`<li>${inline(m[1])}</li>`);
    } else {
      closeList();
      para.push(line);
    }
  }
  flush();
  closeList();
  return out.join("");
}
