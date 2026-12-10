import DefaultTheme from "vitepress/theme";
import type { Theme } from "vitepress";
import HomePage from "./components/HomePage.vue";
import DownloadPicker from "./components/DownloadPicker.vue";
import ReleaseNotes from "./components/ReleaseNotes.vue";
import "./style.css";

export default {
  extends: DefaultTheme,
  enhanceApp({ app }) {
    app.component("HomePage", HomePage);
    app.component("DownloadPicker", DownloadPicker);
    app.component("ReleaseNotes", ReleaseNotes);
  },
} satisfies Theme;
