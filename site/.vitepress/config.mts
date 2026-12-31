import { defineConfig } from "vitepress";

const repo = "https://github.com/HilthonTT/yomimi";
const base = "/yomimi/";
const siteUrl = "https://hilthontt.github.io/yomimi/";

type Labels = Record<string, string>;

const EN: Labels = {
  docs: "Docs",
  download: "Download",
  faq: "FAQ",
  changelog: "Changelog",
  gettingStarted: "Getting started",
  install: "Install and set up",
  tracking: "Tracking",
  readWatch: "Reading and watching",
  yourContent: "Sources and files",
  reference: "Reference",
  library: "Library and AniList sync",
  myanimelist: "MyAnimeList sync",
  kitsu: "Kitsu sync",
  simkl: "Simkl sync",
  reading: "Reading manga",
  novels: "Reading novels",
  watching: "Watching anime",
  extensions: "Extensions",
  writingExtensions: "Writing extensions",
  localFiles: "Local files",
  downloads: "Downloads and storage",
  history: "History",
  remote: "Remote access and OPDS",
  cli: "Command line",
  docker: "Docker",
  settings: "Settings reference",
  shortcuts: "Keyboard shortcuts",
  help: "Help",
  troubleshooting: "Troubleshooting",
  project: "Project",
  disclaimer: "Disclaimer",
};

const FR: Labels = {
  docs: "Documentation",
  download: "Télécharger",
  faq: "FAQ",
  changelog: "Journal des modifications",
  gettingStarted: "Premiers pas",
  install: "Installer et configurer",
  tracking: "Suivi",
  readWatch: "Lire et regarder",
  yourContent: "Sources et fichiers",
  reference: "Référence",
  library: "Bibliothèque et synchronisation AniList",
  myanimelist: "Synchronisation MyAnimeList",
  kitsu: "Synchronisation Kitsu",
  simkl: "Synchronisation Simkl",
  reading: "Lire des mangas",
  novels: "Lire des romans",
  watching: "Regarder des animés",
  extensions: "Extensions",
  writingExtensions: "Écrire des extensions",
  localFiles: "Fichiers locaux",
  downloads: "Téléchargements et stockage",
  history: "Historique",
  remote: "Accès à distance et OPDS",
  cli: "Ligne de commande",
  docker: "Docker",
  settings: "Référence des réglages",
  shortcuts: "Raccourcis clavier",
  help: "Aide",
  troubleshooting: "Dépannage",
  project: "Projet",
  disclaimer: "Avertissement",
};

function nav(prefix: string, l: Labels = EN) {
  return [
    { text: l.docs, link: `${prefix}/docs/getting-started`, activeMatch: `^${prefix}/docs/(getting-started|guides/)` },
    { text: l.download, link: `${prefix}/download` },
    { text: l.faq, link: `${prefix}/docs/faq` },
    { text: l.changelog, link: `${prefix}/changelog` },
  ];
}

function sidebar(prefix: string, l: Labels) {
  const g = (page: string) => `${prefix}/docs/guides/${page}`;
  return [
    {
      text: l.gettingStarted,
      items: [
        { text: l.download, link: `${prefix}/download` },
        { text: l.install, link: `${prefix}/docs/getting-started` },
      ],
    },
    {
      text: l.tracking,
      items: [
        { text: l.library, link: g("library") },
        { text: l.myanimelist, link: g("myanimelist") },
        { text: l.kitsu, link: g("kitsu") },
        { text: l.simkl, link: g("simkl") },
      ],
    },
    {
      text: l.readWatch,
      items: [
        { text: l.reading, link: g("reading") },
        { text: l.novels, link: g("novels") },
        { text: l.watching, link: g("watching") },
        { text: l.history, link: g("history") },
      ],
    },
    {
      text: l.yourContent,
      items: [
        { text: l.extensions, link: g("extensions") },
        { text: l.writingExtensions, link: g("writing-extensions") },
        { text: l.localFiles, link: g("local-files") },
        { text: l.downloads, link: g("downloads") },
        { text: l.remote, link: g("remote") },
        { text: l.cli, link: g("cli") },
        { text: l.docker, link: g("docker") },
      ],
    },
    {
      text: l.reference,
      items: [
        { text: l.settings, link: g("settings") },
        { text: l.shortcuts, link: g("shortcuts") },
      ],
    },
    {
      text: l.help,
      items: [
        { text: l.troubleshooting, link: `${prefix}/docs/troubleshooting` },
        { text: l.faq, link: `${prefix}/docs/faq` },
      ],
    },
    {
      text: l.project,
      items: [
        { text: l.changelog, link: `${prefix}/changelog` },
        { text: l.disclaimer, link: `${prefix}/docs/disclaimer` },
      ],
    },
  ];
}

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
    ["meta", { property: "og:image", content: `${siteUrl}media/brand/social-preview.png` }],
    ["meta", { property: "og:image:width", content: "1280" }],
    ["meta", { property: "og:image:height", content: "640" }],
    ["meta", { property: "og:image:alt", content: "yomimi: read manga and stream anime in one app" }],
    ["meta", { name: "twitter:card", content: "summary_large_image" }],
  ],

  sitemap: { hostname: siteUrl },

  locales: {
    root: {
      label: "English",
      lang: "en",
      themeConfig: {
        nav: nav(""),
        sidebar: { "/": sidebar("", EN) },
        outline: { level: [2, 3], label: "On this page" },
        editLink: { pattern: `${repo}/edit/main/site/:path`, text: "Edit this page on GitHub" },
        lastUpdated: { text: "Last updated", formatOptions: { dateStyle: "medium" } },
        footer: {
          message:
            'yomimi hosts no content and is not affiliated with AniList or AniSkip. Released under the <a href="https://github.com/HilthonTT/yomimi/blob/main/LICENSE">MIT License</a>.',
        },
        docFooter: { prev: "Previous", next: "Next" },
      },
    },
    fr: {
      label: "Français",
      lang: "fr",
      link: "/fr/",
      titleTemplate: ":title · yomimi",
      description:
        "Une application de bureau pour Windows, macOS et Linux pour lire des mangas et regarder des animés, synchronisée avec AniList. MangaDex est intégré via son API officielle, et les autres sites passent par des extensions Lua.",
      themeConfig: {
        nav: nav("/fr", FR),
        sidebar: { "/fr/": sidebar("/fr", FR) },
        outline: { level: [2, 3], label: "Sur cette page" },
        editLink: { pattern: `${repo}/edit/main/site/:path`, text: "Modifier cette page sur GitHub" },
        lastUpdated: { text: "Dernière mise à jour", formatOptions: { dateStyle: "medium" } },
        footer: {
          message:
            'yomimi n’héberge aucun contenu et n’est affilié ni à AniList ni à AniSkip. Publié sous <a href="https://github.com/HilthonTT/yomimi/blob/main/LICENSE">licence MIT</a>.',
        },
        docFooter: { prev: "Précédent", next: "Suivant" },
        darkModeSwitchLabel: "Apparence",
        lightModeSwitchTitle: "Passer en thème clair",
        darkModeSwitchTitle: "Passer en thème sombre",
        sidebarMenuLabel: "Menu",
        returnToTopLabel: "Retour en haut",
        langMenuLabel: "Changer de langue",
        skipToContentLabel: "Aller au contenu",
        notFound: {
          title: "PAGE INTROUVABLE",
          quote: "Cette page n’existe pas ou a été déplacée.",
          linkLabel: "Aller à l’accueil",
          linkText: "Retour à l’accueil",
        },
      },
    },
  },

  themeConfig: {
    logo: { src: "/media/brand/mark-flat.svg", alt: "" },
    siteTitle: "yomimi",

    search: {
      provider: "local",
      options: {
        locales: {
          fr: {
            translations: {
              button: { buttonText: "Rechercher", buttonAriaLabel: "Rechercher" },
              modal: {
                displayDetails: "Afficher la liste détaillée",
                resetButtonTitle: "Effacer la recherche",
                backButtonTitle: "Fermer la recherche",
                noResultsText: "Aucun résultat pour",
                footer: { selectText: "choisir", navigateText: "naviguer", closeText: "fermer" },
              },
            },
          },
        },
      },
    },

    socialLinks: [{ icon: "github", link: repo, ariaLabel: "yomimi on GitHub" }],
    externalLinkIcon: true,
  },
});
