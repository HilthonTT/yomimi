<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { tabKeydown } from "./tabs";
import { useI18n } from "../i18n";

const { t } = useI18n();

type Mode = "paged" | "double" | "strip";

const ids: Mode[] = ["paged", "double", "strip"];

const modes = computed(() => ids.map((id) => ({ id, ...t.value.modes[id] })));

const PAGES = 8;
const WIDE = 3;
const groups = [[0], [1, 2], [3], [4, 5], [6, 7]];

const mode = ref<Mode>("paged");
const rtl = ref(true);
const step = ref(0);
const scrolling = ref(false);

const activeIndex = computed(() => ids.indexOf(mode.value));
const current = computed(() => modes.value[activeIndex.value]);
const total = computed(() => (mode.value === "double" ? groups.length : PAGES));

watch(mode, () => {
  step.value = 0;
  scrolling.value = false;
});

const shown = computed(() => {
  if (mode.value === "paged") return [step.value];
  const g = groups[step.value];
  return rtl.value ? [...g].reverse() : g;
});

const position = computed(() => {
  if (mode.value === "strip") return t.value.modes.pageCount(PAGES);
  const pages = mode.value === "paged" ? [step.value] : groups[step.value];
  const range = pages.length > 1 ? `${pages[0] + 1}–${pages[pages.length - 1] + 1}` : `${pages[0] + 1}`;
  return t.value.modes.pagePosition(range, PAGES, pages.length > 1);
});

function move(delta: number) {
  step.value = Math.min(Math.max(step.value + delta, 0), total.value - 1);
}

function goLeft() {
  move(rtl.value ? 1 : -1);
}

function goRight() {
  move(rtl.value ? -1 : 1);
}

function selectMode(i: number) {
  mode.value = ids[i];
}

function onKey(e: KeyboardEvent) {
  if (mode.value === "strip") {
    if (e.key === "p" || e.key === "P") {
      scrolling.value = !scrolling.value;
      e.preventDefault();
    }
    return;
  }
  if (e.key === "ArrowLeft") goLeft();
  else if (e.key === "ArrowRight") goRight();
  else return;
  e.preventDefault();
}
</script>

<template>
  <div class="modes">
    <div class="yb-tabs" role="tablist" :aria-label="t.modes.tablistLabel">
      <button
        v-for="(m, i) in modes"
        :id="`mode-tab-${m.id}`"
        :key="m.id"
        type="button"
        role="tab"
        :aria-selected="m.id === mode"
        aria-controls="mode-panel"
        :tabindex="m.id === mode ? 0 : -1"
        @click="selectMode(i)"
        @keydown="tabKeydown($event, i, modes.length, selectMode)"
      >
        {{ m.label }}
      </button>
    </div>

    <div id="mode-panel" class="panel" role="tabpanel" :aria-labelledby="`mode-tab-${mode}`">
      <div class="stage" tabindex="0" :aria-label="t.modes.preview(current.label, position)" @keydown="onKey">
        <div class="toolbar">
          <span class="pos" aria-live="polite">{{ position }}</span>
          <div class="controls">
            <button
              v-if="mode !== 'strip'"
              type="button"
              class="chip"
              :aria-pressed="rtl"
              @click="rtl = !rtl"
            >
              {{ rtl ? t.modes.rtl : t.modes.ltr }}
            </button>
            <button
              v-else
              type="button"
              class="chip"
              :aria-pressed="scrolling"
              @click="scrolling = !scrolling"
            >
              {{ scrolling ? t.modes.scrolling : t.modes.autoScroll }} <kbd>P</kbd>
            </button>
          </div>
        </div>

        <div v-if="mode !== 'strip'" class="book" :class="mode">
          <button type="button" class="turn" :aria-label="t.modes.turnLeft" @click="goLeft">
            <svg viewBox="0 0 24 24" width="20" height="20" aria-hidden="true"><path d="m15 6-6 6 6 6" /></svg>
          </button>
          <div class="spread">
            <div
              v-for="p in shown"
              :key="p"
              class="page"
              :class="{ wide: mode === 'double' && p === WIDE }"
            >
              <span class="num">{{ p + 1 }}</span>
            </div>
          </div>
          <button type="button" class="turn" :aria-label="t.modes.turnRight" @click="goRight">
            <svg viewBox="0 0 24 24" width="20" height="20" aria-hidden="true"><path d="m9 6 6 6-6 6" /></svg>
          </button>
        </div>

        <div v-else class="strip" :class="{ running: scrolling }">
          <div class="reel">
            <div v-for="n in PAGES * 2" :key="n" class="page tall">
              <span class="num">{{ ((n - 1) % PAGES) + 1 }}</span>
            </div>
          </div>
        </div>

        <p v-if="mode !== 'strip'" class="hint">
          {{ rtl ? t.modes.hintRtl : t.modes.hintLtr }}
        </p>
        <p v-else class="hint">{{ t.modes.hintStrip }}</p>
      </div>

      <div class="text">
        <h3>{{ current.title }}</h3>
        <ul>
          <li v-for="p in current.points" :key="p">{{ p }}</li>
        </ul>
        <p class="more">
          {{ t.modes.switchBefore }}<kbd>M</kbd>{{ t.modes.switchAfter }}
        </p>
      </div>
    </div>
  </div>
</template>

<style scoped>
.modes {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 24px;
}
.panel {
  display: grid;
  grid-template-columns: minmax(0, 1.2fr) minmax(0, 1fr);
  gap: 40px;
  align-items: center;
  width: 100%;
}
.stage {
  display: flex;
  flex-direction: column;
  gap: 12px;
  padding: 16px;
  border-radius: 16px;
  background: var(--yb-stage);
  border: 1px solid var(--vp-c-divider);
}
.stage:focus-visible {
  outline: 2px solid var(--vp-c-brand-1);
  outline-offset: 2px;
}
.toolbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  font-size: 13px;
  color: var(--vp-c-text-2);
}
.pos {
  font-variant-numeric: tabular-nums;
}
.chip {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  padding: 4px 12px;
  border-radius: 999px;
  border: 1px solid var(--vp-c-divider);
  background: var(--vp-c-bg);
  color: var(--vp-c-text-1);
  font-size: 13px;
  font-weight: 500;
  transition: border-color 0.2s;
}
.chip:hover {
  border-color: var(--vp-c-brand-1);
}
.book {
  display: flex;
  align-items: center;
  gap: 8px;
  height: 300px;
}
.turn {
  display: grid;
  place-items: center;
  flex: none;
  width: 36px;
  height: 36px;
  border-radius: 50%;
  color: var(--vp-c-text-2);
  transition: background-color 0.2s, color 0.2s;
}
.turn:hover {
  background: var(--vp-c-default-soft);
  color: var(--vp-c-text-1);
}
.turn svg {
  fill: none;
  stroke: currentColor;
  stroke-width: 2;
  stroke-linecap: round;
  stroke-linejoin: round;
}
.spread {
  flex: 1;
  display: flex;
  justify-content: center;
  align-items: center;
  gap: 3px;
  height: 100%;
  container-type: size;
}
.page {
  position: relative;
  height: 100%;
  aspect-ratio: 0.7;
  border-radius: 4px;
  background:
    linear-gradient(var(--yb-ink), var(--yb-ink)) 12% 10% / 34% 30% no-repeat,
    linear-gradient(var(--yb-ink), var(--yb-ink)) 88% 10% / 38% 30% no-repeat,
    linear-gradient(var(--yb-ink), var(--yb-ink)) 50% 72% / 76% 34% no-repeat,
    var(--yb-paper);
  box-shadow: 0 1px 2px rgb(0 0 0 / 0.15);
}
.book .page {
  height: min(100cqh, calc(100cqw / 0.7));
}
.book.double .page {
  height: min(100cqh, calc((100cqw - 3px) / 1.4));
}
.book.double .page.wide {
  aspect-ratio: 1.4;
  height: min(100cqh, calc(100cqw / 1.4));
}
.num {
  position: absolute;
  right: 6px;
  bottom: 4px;
  font-size: 11px;
  font-weight: 600;
  color: var(--vp-c-text-2);
  font-variant-numeric: tabular-nums;
}
.strip {
  height: 300px;
  overflow: hidden;
  mask-image: linear-gradient(transparent, #000 12%, #000 88%, transparent);
  -webkit-mask-image: linear-gradient(transparent, #000 12%, #000 88%, transparent);
}
.reel {
  display: flex;
  flex-direction: column;
  align-items: center;
  animation: reel 24s linear infinite;
  animation-play-state: paused;
}
.strip.running .reel {
  animation-play-state: running;
}
.page.tall {
  flex: none;
  width: 44%;
  height: auto;
  aspect-ratio: 0.55;
  border-radius: 0;
  box-shadow: none;
}
@keyframes reel {
  to {
    transform: translateY(-50%);
  }
}
.hint {
  margin: 0;
  font-size: 13px;
  color: var(--vp-c-text-2);
  text-align: center;
}
.text h3 {
  margin: 0 0 12px;
  font-size: 22px;
  font-weight: 600;
  letter-spacing: -0.01em;
  color: var(--vp-c-text-1);
}
.text ul {
  margin: 0;
  padding: 0;
  list-style: none;
  display: flex;
  flex-direction: column;
  gap: 10px;
}
.text li {
  position: relative;
  padding-left: 22px;
  color: var(--vp-c-text-2);
  line-height: 1.6;
}
.text li::before {
  content: "";
  position: absolute;
  left: 2px;
  top: 0.55em;
  width: 8px;
  height: 8px;
  border-radius: 2px;
  background: var(--vp-c-brand-1);
}
.more {
  margin: 20px 0 0;
  font-size: 14px;
  color: var(--vp-c-text-2);
}
kbd {
  font-size: 11px;
}
@media (max-width: 860px) {
  .panel {
    grid-template-columns: 1fr;
    gap: 24px;
  }
  .book,
  .strip {
    height: 240px;
  }
}
@media (prefers-reduced-motion: reduce) {
  .reel {
    animation-duration: 60s;
  }
}
</style>
