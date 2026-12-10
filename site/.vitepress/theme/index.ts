import DefaultTheme from "vitepress/theme";
import { nextTick, onMounted, watch } from "vue";
import { useRoute } from "vitepress";
import type { Theme } from "vitepress";
import HomePage from "./components/HomePage.vue";
import DownloadPicker from "./components/DownloadPicker.vue";
import ReleaseNotes from "./components/ReleaseNotes.vue";
import "./style.css";

function stackTables() {
  for (const table of document.querySelectorAll<HTMLTableElement>(".vp-doc table")) {
    const heads = [...table.querySelectorAll("thead th")].map((th) => th.textContent?.trim() ?? "");
    if (heads.length < 3) continue;
    table.classList.add("yb-stack");
    for (const row of table.querySelectorAll("tbody tr")) {
      [...row.children].forEach((cell, i) => cell.setAttribute("data-label", heads[i] ?? ""));
    }
  }
}

export default {
  extends: DefaultTheme,
  setup() {
    const route = useRoute();
    onMounted(stackTables);
    watch(
      () => route.path,
      () => nextTick(stackTables),
    );
  },
  enhanceApp({ app }) {
    app.component("HomePage", HomePage);
    app.component("DownloadPicker", DownloadPicker);
    app.component("ReleaseNotes", ReleaseNotes);
  },
} satisfies Theme;
