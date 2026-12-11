import { defineConfig } from "vitepress";

const repo = "https://github.com/HilthonTT/yomimi";
const base = "/yomimi/";
const siteUrl = "https://hilthontt.github.io/yomimi/";

export default defineConfig({
  lang: "en",
  title: "yomimi",
  titleTemplate: ":title · yomimi",
  description:
    "A desktop app for Windows, macOS and Linux to read manga and stream anime, with AniList sync. It includes a built-in MangaDex source through MangaDex's official API, and other sites come through Lua extensions.",
  base,
  cleanUrls: true,
  lastUpdated: true,
  srcExclude: ["README.md"],

  head: [
    ["link", { rel: "icon", type: "image/svg+xml", href: `${base}media/brand/mark-flat.svg` }],
    ["meta", { name: "theme-color", content: "#3e63dd" }],
    ["meta", { property: "og:type", content: "website" }],
    ["meta", { property: "og:site_name", content: "yomimi" }],
    ["meta", { property: "og:image", content: `${siteUrl}media/brand/banner.png` }],
    ["meta", { name: "twitter:card", content: "summary_large_image" }],
  ],

  sitemap: { hostname: siteUrl },

  themeConfig: {
    logo: { src: "/media/brand/mark-flat.svg", alt: "" },
    siteTitle: "yomimi",

    nav: [
      { text: "Docs", link: "/docs/getting-started", activeMatch: "^/docs/(getting-started|guides/)" },
      { text: "Download", link: "/download" },
      { text: "FAQ", link: "/docs/faq" },
      { text: "Changelog", link: "/changelog" },
    ],

    sidebar: {
      "/": [
        {
          text: "Getting started",
          items: [
            { text: "Download", link: "/download" },
            { text: "Install and set up", link: "/docs/getting-started" },
          ],
        },
        {
          text: "Guides",
          items: [
            { text: "Library and AniList sync", link: "/docs/guides/library" },
            { text: "MyAnimeList sync", link: "/docs/guides/myanimelist" },
            { text: "Reading manga", link: "/docs/guides/reading" },
            { text: "Reading novels", link: "/docs/guides/novels" },
            { text: "Watching anime", link: "/docs/guides/watching" },
            { text: "Extensions", link: "/docs/guides/extensions" },
            { text: "Writing extensions", link: "/docs/guides/writing-extensions" },
            { text: "Local files", link: "/docs/guides/local-files" },
            { text: "Downloads and storage", link: "/docs/guides/downloads" },
            { text: "History", link: "/docs/guides/history" },
            { text: "Remote access and OPDS", link: "/docs/guides/remote" },
            { text: "Settings reference", link: "/docs/guides/settings" },
            { text: "Keyboard shortcuts", link: "/docs/guides/shortcuts" },
          ],
        },
        {
          text: "Help",
          items: [
            { text: "Troubleshooting", link: "/docs/troubleshooting" },
            { text: "FAQ", link: "/docs/faq" },
          ],
        },
        {
          text: "Project",
          items: [
            { text: "Changelog", link: "/changelog" },
            { text: "Disclaimer", link: "/docs/disclaimer" },
          ],
        },
      ],
    },

    outline: { level: [2, 3], label: "On this page" },

    search: { provider: "local" },

    editLink: {
      pattern: `${repo}/edit/main/site/:path`,
      text: "Edit this page on GitHub",
    },

    lastUpdated: {
      text: "Last updated",
      formatOptions: { dateStyle: "medium" },
    },

    socialLinks: [{ icon: "github", link: repo, ariaLabel: "yomimi on GitHub" }],

    footer: {
      message:
        'yomimi hosts no content and is not affiliated with AniList or AniSkip. Released under the <a href="https://github.com/HilthonTT/yomimi/blob/main/LICENSE">MIT License</a>.',
    },

    docFooter: { prev: "Previous", next: "Next" },
    externalLinkIcon: true,
  },
});
