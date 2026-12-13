<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { withBase } from "vitepress";
import DownloadButton from "./DownloadButton.vue";
import ReadingModes from "./ReadingModes.vue";
import ScreenshotTabs from "./ScreenshotTabs.vue";
import { REPO_URL, loadReleases, state } from "../releases";
import { useI18n } from "../i18n";

const { t, href } = useI18n();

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

const icons = [
  "M2 5h8a2 2 0 0 1 2 2v13a2 2 0 0 0-2-2H2zM22 5h-8a2 2 0 0 0-2 2v13a2 2 0 0 1 2-2h8z",
  "M4 4h16v12H4zM8 20h8M12 16v4",
  "M3 7h18v10H3zM7 13h4M13 13h4",
  "M13 2 3 14h9l-1 8 10-12h-9z",
  "M12 3v12m0 0-4-4m4 4 4-4M4 21h16",
  "M3 12a9 9 0 1 0 3-6.7L3 8M3 3v5h5M12 7v5l3 2",
];

const features = computed(() => t.value.features.map((f, i) => ({ ...f, icon: icons[i] })));
</script>

<template>
  <div class="home">
    <section class="hero">
      <div class="hero-text">
        <p class="eyebrow">{{ t.hero.eyebrow }}</p>
        <h1>{{ t.hero.title }} <span>{{ t.hero.titleAccent }}</span></h1>
        <p class="lead">{{ t.hero.lead }}</p>
        <div class="actions">
          <DownloadButton />
          <a class="yb-btn yb-btn-alt" :href="href('/docs/getting-started')">{{ t.hero.docs }}</a>
        </div>
        <p class="fine">
          <template v-if="version">{{ version }} · </template>{{ t.hero.license }} ·
          <a :href="REPO_URL">{{ t.hero.source }}</a>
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
              :alt="t.hero.homeAlt"
              width="1440"
              height="900"
            />
          </figure>
        </div>
        <div class="dots" role="group" :aria-label="t.hero.dotsLabel">
          <button
            v-for="(name, i) in slides"
            :key="name"
            type="button"
            :class="{ on: slide === i }"
            :aria-pressed="slide === i"
            :aria-label="name === 'banner' ? t.hero.showBanner : t.hero.showApp"
            @click="show(i)"
          ></button>
        </div>
      </div>
    </section>

    <section class="section" aria-labelledby="how">
      <h2 id="how">{{ t.how.title }}</h2>
      <p class="sub">{{ t.how.sub }}</p>
      <div class="pillars">
        <a v-for="(p, i) in t.pillars" :key="p.title" class="pillar" :href="href(p.link)">
          <span class="index" aria-hidden="true">{{ i + 1 }}</span>
          <h3>{{ p.title }}</h3>
          <p>{{ p.text }}</p>
        </a>
      </div>
    </section>

    <section class="section" aria-labelledby="features">
      <h2 id="features">{{ t.featuresSection.title }}</h2>
      <p class="sub">{{ t.featuresSection.sub }}</p>
      <div class="grid">
        <a v-for="f in features" :key="f.title" class="card" :href="href(f.link)">
          <span class="icon" aria-hidden="true">
            <svg viewBox="0 0 24 24"><path :d="f.icon" /></svg>
          </span>
          <h3>{{ f.title }}</h3>
          <p>{{ f.text }}</p>
        </a>
      </div>
      <ul class="more" :aria-label="t.featuresSection.moreLabel">
        <li v-for="[name, d] in t.more" :key="name">
          <strong>{{ name }}</strong>
          <span>{{ d }}</span>
        </li>
      </ul>
    </section>

    <section class="section" aria-labelledby="modes">
      <h2 id="modes">{{ t.modesSection.title }}</h2>
      <p class="sub">{{ t.modesSection.sub }}</p>
      <ReadingModes />
    </section>

    <section class="section" aria-labelledby="look">
      <h2 id="look">{{ t.lookSection.title }}</h2>
      <p class="sub">{{ t.lookSection.sub }}</p>
      <ScreenshotTabs />
    </section>

    <section class="section" aria-labelledby="start">
      <h2 id="start">{{ t.startSection.title }}</h2>
      <p class="sub">{{ t.startSection.sub }}</p>
      <ol class="steps">
        <li v-for="(s, i) in t.steps" :key="s.title">
          <span class="index" aria-hidden="true">{{ i + 1 }}</span>
          <h3><a :href="href(s.link)">{{ s.title }}</a></h3>
          <p>{{ s.text }}</p>
        </li>
      </ol>
      <div class="cta">
        <DownloadButton />
        <a class="yb-btn yb-btn-alt" :href="href('/download')">{{ t.startSection.allDownloads }}</a>
        <a class="yb-btn yb-btn-alt" :href="href('/docs/disclaimer')">{{ t.startSection.disclaimer }}</a>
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
