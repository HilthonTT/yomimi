<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { withBase } from "vitepress";
import DownloadButton from "./DownloadButton.vue";
import ReadingModes from "./ReadingModes.vue";
import ScreenshotTabs from "./ScreenshotTabs.vue";
import { REPO_URL, loadReleases, state } from "../releases";

onMounted(loadReleases);

const slides = ["banner", "app"] as const;
const slide = ref(0);
const paused = ref(false);
let timer: ReturnType<typeof setInterval> | undefined;

function show(i: number) {
  slide.value = i;
  restart();
}

function restart() {
  if (timer) clearInterval(timer);
  if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  timer = setInterval(() => {
    if (!paused.value && !document.hidden) slide.value = (slide.value + 1) % slides.length;
  }, 5000);
}

onMounted(restart);
onBeforeUnmount(() => timer && clearInterval(timer));

const version = computed(() => state.latest?.tag_name || "");

const pillars = [
  {
    title: "AniList is the catalogue",
    text: "Titles, covers, seasons and your lists come from AniList. Browse and search without an account, or log in to keep statuses and progress in sync.",
    link: "/docs/guides/library",
  },
  {
    title: "MangaDex built in, the rest is yours",
    text: "yomimi includes a MangaDex source that uses its official API. Every other site comes through small Lua extensions that you write or install from a repository you choose.",
    link: "/docs/guides/extensions",
  },
  {
    title: "Everything stays on your computer",
    text: "Your library, history, downloads and page cache live locally. Offline changes are queued and pushed to AniList when you're back online.",
    link: "/docs/guides/downloads",
  },
];

const features = [
  {
    icon: "M2 5h8a2 2 0 0 1 2 2v13a2 2 0 0 0-2-2H2zM22 5h-8a2 2 0 0 0-2 2v13a2 2 0 0 1 2-2h8z",
    title: "A reader built for manga",
    text: "Paged, double-page and long-strip layouts, right-to-left or left-to-right, with auto-scroll, auto-next and a chapter panel.",
    link: "/docs/guides/reading",
  },
  {
    icon: "M4 4h16v12H4zM8 20h8M12 16v4",
    title: "Torrents that play while they download",
    text: "Episodes start as soon as enough is downloaded. Direct links and local files work too, and seeding can be turned off.",
    link: "/docs/guides/watching",
  },
  {
    icon: "M3 7h18v10H3zM7 13h4M13 13h4",
    title: "Styled subtitles",
    text: "ASS/SSA subtitles keep their fonts and styling. Switch audio tracks, load your own subtitle file and skip intros with AniSkip.",
    link: "/docs/guides/watching#subtitles-and-audio",
  },
  {
    icon: "M13 2 3 14h9l-1 8 10-12h-9z",
    title: "Plays what the webview can't",
    text: "Videos the system can't decode are converted on the fly by a bundled ffmpeg, using a hardware encoder when one is available.",
    link: "/docs/guides/watching#video-conversion",
  },
  {
    icon: "M12 3v12m0 0-4-4m4 4 4-4M4 21h16",
    title: "Offline reading",
    text: "Select chapters and download them as CBZ files with ComicInfo.xml. A storage manager shows what each series takes up.",
    link: "/docs/guides/downloads",
  },
  {
    icon: "M3 12a9 9 0 1 0 3-6.7L3 8M3 3v5h5M12 7v5l3 2",
    title: "History and resume",
    text: "Recently read and watched titles grouped by day. Long strips reopen at the exact scroll position you left.",
    link: "/docs/guides/history",
  },
];

const more = [
  ["Local files", "Play and read folders on your own disk."],
  ["Airing schedule", "A calendar of what airs from your list."],
  ["Auto-download", "Rules that fetch new episodes as they air."],
  ["External players", "Hand episodes to mpv, VLC or MPC-HC."],
  ["Torrent clients", "Send torrents to qBittorrent or Transmission."],
  ["Debrid services", "Real-Debrid, TorBox or AllDebrid."],
  ["Remote access", "Use yomimi from a browser on your network."],
  ["MyAnimeList sync", "Send your progress to MyAnimeList too."],
  ["Novel reader", "EPUBs with themes, fonts and contents."],
  ["OPDS catalog", "Read your library in KOReader and others."],
  ["Watch parties", "Watch in sync with others on your network."],
  ["DNS-over-HTTPS", "For sources and AniList on filtered networks."],
];

const steps = [
  { title: "Install yomimi", text: "Pick the installer for your system. Builds are not code-signed yet, so the first launch needs one extra click.", link: "/docs/getting-started#install" },
  { title: "Connect AniList", text: "Optional. Logging in syncs your lists and progress both ways.", link: "/docs/getting-started#connect-anilist" },
  { title: "Add your sources", text: "Install Lua extensions from a file, a URL or a repository index.", link: "/docs/getting-started#add-sources" },
  { title: "Read and watch", text: "Open any title, pick a source and start. Progress is saved as you go.", link: "/docs/guides/reading" },
];
</script>

<template>
  <div class="home">
    <section class="hero">
      <div class="hero-text">
        <p class="eyebrow">Desktop app for Windows, macOS and Linux</p>
        <h1>Read manga and watch anime <span>in one app.</span></h1>
        <p class="lead">
          yomimi is an open-source client with AniList sync, a manga reader with three layouts and a player that
          streams torrents while they download. It hosts no content. MangaDex is built in through its official API, and
          other sites come through Lua extensions you add yourself.
        </p>
        <div class="actions">
          <DownloadButton />
          <a class="yb-btn yb-btn-alt" :href="withBase('/docs/getting-started')">Read the docs</a>
        </div>
        <p class="fine">
          <template v-if="version">{{ version }} · </template>MIT licensed ·
          <a :href="REPO_URL">Source on GitHub</a>
        </p>
      </div>
      <div
        class="hero-art"
        @mouseenter="paused = true"
        @mouseleave="paused = false"
        @focusin="paused = true"
        @focusout="paused = false"
      >
        <div class="stage">
          <figure class="layer banner" :class="{ active: slide === 0 }" :aria-hidden="slide !== 0">
            <img
              :src="withBase('/media/brand/banner.png')"
              alt="yomimi"
              width="2400"
              height="1260"
              fetchpriority="high"
            />
          </figure>
          <figure class="layer yb-window" :class="{ active: slide === 1 }" :aria-hidden="slide !== 1">
            <div class="yb-titlebar" aria-hidden="true"><i></i><i></i><i></i></div>
            <img
              :src="withBase('/media/screenshots/home.png')"
              alt="yomimi home screen with trending anime and Continue watching"
              width="1440"
              height="900"
            />
          </figure>
        </div>
        <div class="dots" role="group" aria-label="Hero image">
          <button
            v-for="(name, i) in slides"
            :key="name"
            type="button"
            :class="{ on: slide === i }"
            :aria-pressed="slide === i"
            :aria-label="name === 'banner' ? 'Show the yomimi banner' : 'Show the app'"
            @click="show(i)"
          ></button>
        </div>
      </div>
    </section>

    <section class="section" aria-labelledby="how">
      <h2 id="how">How it works</h2>
      <p class="sub">Three parts, each with a clear job.</p>
      <div class="pillars">
        <a v-for="(p, i) in pillars" :key="p.title" class="pillar" :href="withBase(p.link)">
          <span class="index" aria-hidden="true">{{ i + 1 }}</span>
          <h3>{{ p.title }}</h3>
          <p>{{ p.text }}</p>
        </a>
      </div>
    </section>

    <section class="section" aria-labelledby="features">
      <h2 id="features">What you get</h2>
      <p class="sub">Your lists, your shows and your manga, without juggling a browser, a torrent client, a video player and a reader.</p>
      <div class="grid">
        <a v-for="f in features" :key="f.title" class="card" :href="withBase(f.link)">
          <span class="icon" aria-hidden="true">
            <svg viewBox="0 0 24 24"><path :d="f.icon" /></svg>
          </span>
          <h3>{{ f.title }}</h3>
          <p>{{ f.text }}</p>
        </a>
      </div>
      <ul class="more" aria-label="More features">
        <li v-for="[t, d] in more" :key="t">
          <strong>{{ t }}</strong>
          <span>{{ d }}</span>
        </li>
      </ul>
    </section>

    <section class="section" aria-labelledby="modes">
      <h2 id="modes">Reading modes</h2>
      <p class="sub">Pick the layout that suits the series. Try them here: click the arrows or use the arrow keys.</p>
      <ReadingModes />
    </section>

    <section class="section" aria-labelledby="look">
      <h2 id="look">Take a look</h2>
      <p class="sub">Screenshots of the app with live AniList data.</p>
      <ScreenshotTabs />
    </section>

    <section class="section" aria-labelledby="start">
      <h2 id="start">Getting started</h2>
      <p class="sub">From download to your first chapter in a few minutes.</p>
      <ol class="steps">
        <li v-for="(s, i) in steps" :key="s.title">
          <span class="index" aria-hidden="true">{{ i + 1 }}</span>
          <h3><a :href="withBase(s.link)">{{ s.title }}</a></h3>
          <p>{{ s.text }}</p>
        </li>
      </ol>
      <div class="cta">
        <DownloadButton />
        <a class="yb-btn yb-btn-alt" :href="withBase('/download')">All downloads</a>
        <a class="yb-btn yb-btn-alt" :href="withBase('/docs/disclaimer')">Disclaimer</a>
      </div>
    </section>
  </div>
</template>

<style scoped>
.home {
  max-width: 1152px;
  margin: 0 auto;
  overflow-x: clip;
  padding: 0 24px 96px;
}
.hero {
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(0, 1.25fr);
  gap: 56px;
  align-items: center;
  padding: 64px 0 40px;
}
.eyebrow {
  margin: 0 0 16px;
  font-size: 14px;
  font-weight: 600;
  letter-spacing: 0.02em;
  color: var(--vp-c-brand-1);
}
h1 {
  margin: 0;
  font-size: clamp(36px, 5vw, 56px);
  line-height: 1.08;
  font-weight: 700;
  letter-spacing: -0.03em;
  color: var(--vp-c-text-1);
}
h1 span {
  display: block;
  color: var(--vp-c-brand-1);
}
.lead {
  margin: 20px 0 0;
  max-width: 34em;
  font-size: 18px;
  line-height: 1.65;
  color: var(--vp-c-text-2);
}
.actions,
.cta {
  display: flex;
  flex-wrap: wrap;
  gap: 12px;
  margin-top: 28px;
}
.cta {
  justify-content: center;
  margin-top: 40px;
}
.fine {
  margin: 16px 0 0;
  font-size: 14px;
  color: var(--vp-c-text-2);
}
.fine a {
  color: var(--vp-c-brand-1);
  text-decoration: underline;
  text-underline-offset: 3px;
}
.hero-art {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 12px;
}
.stage {
  display: grid;
  width: 100%;
  align-items: center;
  perspective: 1400px;
}
.layer {
  grid-area: 1 / 1;
  margin: 0;
  opacity: 0;
  pointer-events: none;
  transform: translateX(48px) rotateY(-22deg) scale(0.9);
  filter: blur(10px);
  transition:
    opacity 0.7s ease,
    transform 1s cubic-bezier(0.22, 1, 0.36, 1),
    filter 0.8s ease;
}
.layer.active {
  opacity: 1;
  pointer-events: auto;
  transform: none;
  filter: none;
}
.layer:not(.active) {
  transform: translateX(-48px) rotateY(22deg) scale(0.9);
}
.layer.active ~ .layer:not(.active) {
  transform: translateX(48px) rotateY(-22deg) scale(0.9);
}
.layer img {
  display: block;
  width: 100%;
  height: auto;
}
.banner.active {
  transform: rotate(-1.5deg);
}
.banner img {
  border-radius: 28px;
  box-shadow: 0 30px 60px -30px rgba(44, 75, 184, 0.55), 0 0 0 1px var(--vp-c-divider);
}
.dots {
  display: flex;
}
.dots button {
  display: grid;
  place-items: center;
  width: 32px;
  height: 32px;
  padding: 0;
  border-radius: 999px;
}
.dots button::before {
  content: "";
  width: 8px;
  height: 8px;
  border-radius: 999px;
  background: var(--vp-c-divider);
  transition:
    width 0.3s ease,
    background-color 0.3s ease;
}
.dots button.on::before {
  width: 24px;
  background: var(--vp-c-brand-1);
}
.dots button:focus-visible {
  outline: 2px solid var(--vp-c-brand-1);
  outline-offset: -2px;
}
@media (prefers-reduced-motion: reduce) {
  .layer,
  .layer:not(.active),
  .layer.active ~ .layer:not(.active),
  .banner.active {
    transform: none;
    filter: none;
  }
}
.section {
  padding-top: 96px;
}
.section > h2 {
  margin: 0;
  text-align: center;
  font-size: clamp(28px, 3.5vw, 36px);
  line-height: 1.2;
  font-weight: 700;
  letter-spacing: -0.02em;
  color: var(--vp-c-text-1);
  border: 0;
  padding: 0;
}
.sub {
  max-width: 40em;
  margin: 12px auto 40px;
  text-align: center;
  font-size: 17px;
  line-height: 1.6;
  color: var(--vp-c-text-2);
}
.pillars {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 16px;
}
.pillar,
.card {
  display: block;
  padding: 24px;
  border-radius: 16px;
  border: 1px solid var(--vp-c-divider);
  background: var(--vp-c-bg-soft);
  color: inherit;
  text-decoration: none;
  transition: border-color 0.2s, transform 0.2s;
}
.pillar:hover,
.card:hover {
  border-color: var(--vp-c-brand-1);
}
.pillar:focus-visible,
.card:focus-visible {
  outline: 2px solid var(--vp-c-brand-1);
  outline-offset: 2px;
}
.index {
  display: inline-grid;
  place-items: center;
  width: 28px;
  height: 28px;
  border-radius: 8px;
  font-size: 14px;
  font-weight: 700;
  color: var(--vp-c-brand-1);
  background: var(--vp-c-brand-soft);
}
.pillar h3,
.card h3,
.steps h3 {
  margin: 14px 0 6px;
  font-size: 17px;
  line-height: 1.4;
  font-weight: 600;
  color: var(--vp-c-text-1);
}
.pillar p,
.card p,
.steps p {
  margin: 0;
  font-size: 15px;
  line-height: 1.6;
  color: var(--vp-c-text-2);
}
.grid {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 16px;
}
.icon {
  display: grid;
  place-items: center;
  width: 40px;
  height: 40px;
  border-radius: 10px;
  background: var(--vp-c-brand-soft);
  color: var(--vp-c-brand-1);
}
.icon svg {
  width: 20px;
  height: 20px;
  fill: none;
  stroke: currentColor;
  stroke-width: 1.8;
  stroke-linecap: round;
  stroke-linejoin: round;
}
.more {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 24px 20px;
  margin: 40px 0 0;
  padding: 28px 0 0;
  list-style: none;
  border-top: 1px solid var(--vp-c-divider);
}
.more li {
  display: flex;
  flex-direction: column;
  gap: 2px;
  font-size: 14px;
  line-height: 1.5;
}
.more strong {
  color: var(--vp-c-text-1);
  font-weight: 600;
}
.more span {
  color: var(--vp-c-text-2);
}
.steps {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 16px;
  margin: 0;
  padding: 0;
  list-style: none;
}
.steps li {
  padding: 20px;
  border-radius: 16px;
  border: 1px solid var(--vp-c-divider);
}
.steps h3 a {
  color: inherit;
  text-decoration: none;
}
.steps h3 a:hover {
  color: var(--vp-c-brand-1);
  text-decoration: underline;
  text-underline-offset: 3px;
}
@media (max-width: 1000px) {
  .hero {
    grid-template-columns: 1fr;
    gap: 40px;
    padding-top: 40px;
  }
  .grid,
  .steps {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  .more {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}
@media (max-width: 640px) {
  .home {
    padding: 0 16px 64px;
  }
  .banner.active {
    transform: none;
  }
  .actions > * {
    flex: 1 1 auto;
    justify-content: center;
  }
  .banner img {
    border-radius: 16px;
  }
  .pillars,
  .grid,
  .steps {
    grid-template-columns: 1fr;
  }
  .section {
    padding-top: 64px;
  }
  .lead {
    font-size: 17px;
  }
}
</style>
