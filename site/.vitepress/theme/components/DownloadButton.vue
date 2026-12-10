<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { withBase } from "vitepress";
import { OS_LABEL, PRIMARY, detectOs, findAsset, loadReleases, state, type Os } from "../releases";

const os = ref<Os | null>(null);

onMounted(() => {
  os.value = detectOs();
  loadReleases();
});

const asset = computed(() => (os.value ? findAsset(state.latest, PRIMARY[os.value]) : null));
const href = computed(() => asset.value?.browser_download_url || withBase("/download"));
const label = computed(() => (os.value ? `Download for ${OS_LABEL[os.value]}` : "Download"));
</script>

<template>
  <a class="yb-btn yb-btn-primary" :href="href">
    <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
      <path d="M12 3v12m0 0-4-4m4 4 4-4M4 21h16" />
    </svg>
    <span>{{ label }}</span>
  </a>
</template>
