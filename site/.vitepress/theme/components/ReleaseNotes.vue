<script setup lang="ts">
import { computed, onMounted } from "vue";
import { REPO_URL, formatDate, loadReleases, renderMarkdown, state } from "../releases";
import { useI18n } from "../i18n";

const { t, locale } = useI18n();

const props = withDefaults(defineProps<{ limit?: number }>(), { limit: 10 });

onMounted(loadReleases);

const releases = computed(() =>
  state.releases.slice(0, props.limit).map((r) => {
    const when = r.published_at || r.created_at;
    return {
      tag: r.tag_name,
      name: r.name && r.name !== r.tag_name ? r.name : "",
      prerelease: r.prerelease,
      url: r.html_url,
      when,
      date: formatDate(when, locale.value),
      body: r.body?.trim() ? renderMarkdown(r.body) : `<p>${t.value.notes.none}</p>`,
    };
  }),
);
</script>

<template>
  <div class="notes" aria-live="polite">
    <p v-if="state.status === 'idle' || state.status === 'loading'" class="empty">{{ t.notes.loading }}</p>
    <p v-else-if="state.status === 'error'" class="empty">
      {{ t.notes.errorBefore }}<a :href="`${REPO_URL}/releases`">{{ t.notes.errorLink }}</a>{{ t.notes.errorAfter }}
    </p>
    <p v-else-if="!releases.length" class="empty">{{ t.notes.empty }}</p>
    <template v-else>
      <details v-for="(r, i) in releases" :key="r.tag" class="release" :open="i === 0">
        <summary>
          <span class="tag">{{ r.tag }}</span>
          <span v-if="r.name" class="badge">{{ r.name }}</span>
          <span v-if="r.prerelease" class="badge">{{ t.notes.prerelease }}</span>
          <time v-if="r.date" :datetime="r.when">{{ r.date }}</time>
        </summary>
        <div class="body">
          <div v-html="r.body"></div>
          <a class="no-icon" :href="r.url">{{ t.notes.view(r.tag) }}</a>
        </div>
      </details>
    </template>
  </div>
</template>

<style scoped>
.notes {
  margin-top: 16px;
}
.empty {
  color: var(--vp-c-text-2);
}
.release {
  border: 1px solid var(--vp-c-divider);
  border-radius: 12px;
  background: var(--vp-c-bg-soft);
  margin: 0 0 12px;
}
summary {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 10px;
  padding: 14px 18px;
  cursor: pointer;
  list-style: none;
}
summary::-webkit-details-marker {
  display: none;
}
summary::before {
  content: "";
  width: 7px;
  height: 7px;
  border-right: 2px solid var(--vp-c-text-2);
  border-bottom: 2px solid var(--vp-c-text-2);
  transform: rotate(-45deg);
  transition: transform 0.2s;
}
.release[open] summary::before {
  transform: rotate(45deg);
}
summary:focus-visible {
  outline: 2px solid var(--vp-c-brand-1);
  outline-offset: -2px;
  border-radius: 12px;
}
.tag {
  font-weight: 600;
  font-size: 16px;
}
.badge {
  padding: 1px 8px;
  border-radius: 999px;
  font-size: 12px;
  background: var(--vp-c-default-soft);
  color: var(--vp-c-text-2);
}
time {
  margin-left: auto;
  font-size: 14px;
  color: var(--vp-c-text-2);
}
.body {
  padding: 0 18px 16px;
  border-top: 1px solid var(--vp-c-divider);
}
.body :deep(h4),
.body :deep(h5),
.body :deep(h6) {
  margin: 16px 0 4px;
  font-size: 15px;
}
</style>
