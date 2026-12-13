<script setup lang="ts">
import { computed, ref } from "vue";
import { withBase } from "vitepress";
import { tabKeydown } from "./tabs";
import { useI18n } from "../i18n";

const { t } = useI18n();

const ids = ["home", "player", "details", "manga-details", "reader", "novel", "search", "library", "settings"];

const shots = computed(() => ids.map((id) => ({ id, ...t.value.shots.items[id] })));

const active = ref(0);
const loading = ref(false);

function select(i: number) {
  if (i === active.value) return;
  loading.value = true;
  const img = new Image();
  img.src = withBase(`/media/screenshots/${ids[i]}.png`);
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
    <div class="yb-tabs" role="tablist" :aria-label="t.shots.label">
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
