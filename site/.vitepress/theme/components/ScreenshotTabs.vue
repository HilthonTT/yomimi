<script setup lang="ts">
import { ref } from "vue";
import { withBase } from "vitepress";
import { tabKeydown } from "./tabs";

const shots = [
  { id: "home", label: "Home", alt: "yomimi home screen with trending anime and Continue watching" },
  { id: "player", label: "Player", alt: "The built-in player showing an episode with styled subtitles" },
  { id: "details", label: "Anime details", alt: "An anime details page with the episode list" },
  { id: "manga-details", label: "Manga details", alt: "A manga details page with the chapter list" },
  { id: "reader", label: "Reader", alt: "The manga reader in paged mode" },
  { id: "novel", label: "Novels", alt: "The novel reader showing a chapter of an EPUB book" },
  { id: "search", label: "Search", alt: "The search palette with anime and manga results" },
  { id: "library", label: "Library", alt: "The library filtered by list status" },
  { id: "settings", label: "Settings", alt: "The Settings page" },
];

const active = ref(0);
const loading = ref(false);

function select(i: number) {
  if (i === active.value) return;
  loading.value = true;
  const img = new Image();
  img.src = withBase(`/media/screenshots/${shots[i].id}.png`);
  img
    .decode()
    .catch(() => {})
    .finally(() => {
      active.value = i;
      loading.value = false;
    });
}
</script>

<template>
  <div class="shots">
    <div class="yb-tabs" role="tablist" aria-label="Screenshots">
      <button
        v-for="(s, i) in shots"
        :id="`shot-tab-${s.id}`"
        :key="s.id"
        type="button"
        role="tab"
        :aria-selected="i === active"
        aria-controls="shot-panel"
        :tabindex="i === active ? 0 : -1"
        @click="select(i)"
        @keydown="tabKeydown($event, i, shots.length, select)"
      >
        {{ s.label }}
      </button>
    </div>
    <figure
      id="shot-panel"
      class="yb-window"
      role="tabpanel"
      tabindex="0"
      :aria-labelledby="`shot-tab-${shots[active].id}`"
    >
      <div class="yb-titlebar" aria-hidden="true"><i></i><i></i><i></i></div>
      <img
        :class="{ fading: loading }"
        :src="withBase(`/media/screenshots/${shots[active].id}.png`)"
        :alt="shots[active].alt"
        width="1440"
        height="900"
        loading="lazy"
      />
    </figure>
  </div>
</template>

<style scoped>
.shots {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 24px;
}
figure {
  width: 100%;
  max-width: 1080px;
  margin: 0;
}
img {
  display: block;
  width: 100%;
  height: auto;
  transition: opacity 0.2s ease;
}
img.fading {
  opacity: 0.35;
}
</style>
