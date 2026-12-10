<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import {
  LATEST_URL,
  OS_LABEL,
  PACKAGES,
  REPO_URL,
  checksumFor,
  detectOs,
  findAsset,
  formatDate,
  formatSize,
  loadReleases,
  state,
  sumsFile,
  type Os,
} from "../releases";

const os = ref<Os | null>(null);

onMounted(() => {
  os.value = detectOs();
  loadReleases();
});

const cards: { os: Os; requirement: string; primary: string; alts: string[] }[] = [
  { os: "windows", requirement: "Windows 10 or 11, 64-bit", primary: "windows-exe", alts: ["windows-msi"] },
  { os: "mac", requirement: "macOS 11 or later, Apple Silicon or Intel", primary: "mac-arm", alts: ["mac-intel"] },
  { os: "linux", requirement: "x86_64. AppImage, Debian/Ubuntu or Fedora/openSUSE", primary: "linux-appimage", alts: ["linux-deb", "linux-rpm"] },
];

const ordered = computed(() => {
  if (!os.value) return cards;
  return [...cards].sort((a, b) => Number(b.os === os.value) - Number(a.os === os.value));
});

const latest = computed(() => state.latest);

function href(key: string) {
  return findAsset(latest.value, key)?.browser_download_url || LATEST_URL;
}

function label(key: string) {
  return PACKAGES.find((p) => p.key === key)?.label || key;
}

const rows = computed(() =>
  PACKAGES.map((p) => {
    const asset = findAsset(latest.value, p.key);
    return {
      ...p,
      osLabel: OS_LABEL[p.os],
      asset,
      sum: checksumFor(latest.value, asset),
      mine: p.os === os.value,
    };
  }),
);

const sums = computed(() => sumsFile(latest.value));
const date = computed(() => formatDate(latest.value?.published_at || latest.value?.created_at));

const note = computed(() => {
  switch (state.status) {
    case "empty":
      return "The first release isn't out yet. Until then you can build yomimi from source.";
    case "error":
      return "GitHub couldn't be reached just now. The links below open the latest release page instead.";
    default:
      return "";
  }
});
</script>

<template>
  <div class="picker">
    <p class="meta" aria-live="polite">
      <template v-if="latest">
        Latest release
        <a class="no-icon" :href="latest.html_url">{{ latest.tag_name }}</a>
        <template v-if="date">, published {{ date }}</template>
        <template v-if="sums">
          · <a class="no-icon" :href="sums.browser_download_url">{{ sums.name }}</a>
        </template>
      </template>
      <template v-else-if="note">{{ note }}</template>
      <template v-else>Looking up the latest release…</template>
    </p>

    <div class="cards">
      <article v-for="c in ordered" :key="c.os" class="card" :class="{ mine: c.os === os }">
        <div class="head">
          <svg v-if="c.os === 'windows'" class="os" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
            <path d="M3 5.5 10.5 4.4v7.1H3zM11.5 4.3 21 3v8.5h-9.5zM3 12.5h7.5v7.1L3 18.5zM11.5 12.5H21V21l-9.5-1.3z" />
          </svg>
          <svg v-else-if="c.os === 'mac'" class="os" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
            <path d="M16.4 12.6c0-2.5 2-3.7 2.1-3.8a4.6 4.6 0 0 0-3.6-2c-1.5-.2-3 .9-3.8.9s-2-.9-3.3-.9a4.9 4.9 0 0 0-4.1 2.5c-1.8 3.1-.5 7.6 1.3 10.1.8 1.2 1.8 2.6 3.1 2.6s1.7-.8 3.3-.8 2 .8 3.3.8 2.2-1.3 3-2.5a10 10 0 0 0 1.4-2.8 4.3 4.3 0 0 1-2.7-4.1ZM14 5.2A4.3 4.3 0 0 0 15 2a4.4 4.4 0 0 0-2.9 1.5 4.1 4.1 0 0 0-1 3.1A3.7 3.7 0 0 0 14 5.2Z" />
          </svg>
          <svg v-else class="os" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M4 17V7l8-4 8 4v10l-8 4z" />
            <path d="m4 7 8 4 8-4M12 11v10" />
          </svg>
          <div>
            <div class="title">
              <h3>{{ OS_LABEL[c.os] }}</h3>
              <span v-if="c.os === os" class="badge">Your system</span>
            </div>
            <p>{{ c.requirement }}</p>
          </div>
        </div>
        <div class="get">
          <a class="yb-btn no-icon" :class="c.os === os ? 'yb-btn-primary' : 'yb-btn-alt'" :href="href(c.primary)">
            {{ label(c.primary) }}
          </a>
          <p class="alts">
            <template v-for="(a, i) in c.alts" :key="a">
              <span v-if="i" aria-hidden="true"> · </span>
              <a class="no-icon" :href="href(a)">{{ label(a) }}</a>
            </template>
          </p>
        </div>
      </article>
    </div>

    <div class="table-wrap">
      <table>
        <caption>All files in the latest release</caption>
        <thead>
          <tr>
            <th scope="col">Platform</th>
            <th scope="col">Package</th>
            <th scope="col">File</th>
            <th scope="col">Size</th>
            <th scope="col">SHA-256</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="r in rows" :key="r.key" :class="{ mine: r.mine, missing: latest && !r.asset }">
            <td>{{ r.osLabel }}</td>
            <td>{{ r.label }}</td>
            <td class="file">
              <a v-if="r.asset" class="no-icon" :href="r.asset.browser_download_url">{{ r.asset.name }}</a>
              <a v-else-if="latest" class="no-icon" :href="latest.html_url">Not in this release</a>
              <a v-else class="no-icon" :href="LATEST_URL">Latest release</a>
            </td>
            <td class="num">{{ formatSize(r.asset?.size) }}</td>
            <td>
              <a v-if="r.sum" class="no-icon" :href="r.sum.browser_download_url" :aria-label="`SHA-256 checksum for ${r.asset?.name}`">.sha256</a>
              <span v-else>–</span>
            </td>
          </tr>
        </tbody>
      </table>
    </div>

    <p class="fine">
      Older versions and the source code are on the
      <a class="no-icon" :href="`${REPO_URL}/releases`">GitHub releases page</a>.
    </p>
  </div>
</template>

<style scoped>
.picker {
  margin-top: 24px;
}
.meta {
  margin: 0 0 20px;
  color: var(--vp-c-text-2);
  font-size: 15px;
}
.cards {
  display: flex;
  flex-direction: column;
  gap: 12px;
}
.card {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 20px;
  padding: 18px 20px;
  border-radius: 14px;
  border: 1px solid var(--vp-c-divider);
  background: var(--vp-c-bg-soft);
}
.card.mine {
  border-color: var(--vp-c-brand-1);
  box-shadow: 0 0 0 1px var(--vp-c-brand-1);
}
.head {
  display: flex;
  align-items: flex-start;
  gap: 14px;
  min-width: 0;
}
.os {
  flex: none;
  width: 28px;
  height: 28px;
  color: var(--vp-c-text-1);
}
.title {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
}
.card h3 {
  margin: 0;
  padding: 0;
  border: 0;
  font-size: 17px;
  line-height: 28px;
}
.card .head p {
  margin: 2px 0 0;
  font-size: 14px;
  line-height: 1.5;
  color: var(--vp-c-text-2);
}
.badge {
  padding: 1px 8px;
  border-radius: 999px;
  font-size: 12px;
  font-weight: 600;
  color: var(--vp-c-brand-1);
  background: var(--vp-c-brand-soft);
}
.get {
  display: flex;
  flex: none;
  flex-direction: column;
  align-items: center;
  gap: 8px;
}
.get .yb-btn {
  min-width: 200px;
  justify-content: center;
}
.alts {
  margin: 0;
  font-size: 14px;
  text-align: center;
  color: var(--vp-c-text-3);
}
.table-wrap {
  margin-top: 32px;
  overflow-x: auto;
}
table {
  display: table;
  width: 100%;
  min-width: 640px;
  margin: 0;
  border-collapse: collapse;
}
caption {
  text-align: left;
  font-weight: 600;
  padding-bottom: 8px;
  color: var(--vp-c-text-1);
}
tr.mine td {
  background: var(--vp-c-brand-soft);
}
tr.missing td {
  color: var(--vp-c-text-3);
}
td.file {
  overflow-wrap: anywhere;
}
td.num {
  white-space: nowrap;
  font-variant-numeric: tabular-nums;
}
.fine {
  font-size: 14px;
  color: var(--vp-c-text-2);
}
@media (max-width: 640px) {
  .card {
    flex-direction: column;
    align-items: stretch;
  }
  .get .yb-btn {
    width: 100%;
  }
}
</style>
