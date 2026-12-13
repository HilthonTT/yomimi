import { computed } from "vue";
import { useData, withBase } from "vitepress";
import type { Os } from "./releases";

export type Lang = "en" | "fr";

const NBSP = " ";

const en = {
  download: {
    label: "Download",
    forOs: (os: string) => `Download for ${os}`,
  },
  hero: {
    eyebrow: "Desktop app for Windows, macOS and Linux",
    title: "Read manga and watch anime",
    titleAccent: "in one app.",
    lead:
      "yomimi is an open-source client with AniList sync, a manga reader with three layouts and a player that streams torrents while they download. It hosts no content. MangaDex is built in through its official API, and other sites come through Lua extensions you add yourself.",
    docs: "Read the docs",
    license: "MIT licensed",
    source: "Source on GitHub",
    homeAlt: "yomimi home screen with trending anime and Continue watching",
    dotsLabel: "Hero image",
    showBanner: "Show the yomimi banner",
    showApp: "Show the app",
  },
  how: {
    title: "How it works",
    sub: "Three parts, each with a clear job.",
  },
  pillars: [
    {
      title: "AniList is the catalogue",
      text: "Titles, covers, seasons and your lists come from AniList. Browse and search without an account, or log in to keep statuses and progress in sync.",
      link: "/docs/guides/library",
    },
    {
      title: "MangaDex built in, the rest is yours",
      text: "yomimi includes a MangaDex source that uses its official API. Every other site comes through small Lua extensions that you write or install from a repository you choose.",
      link: "/docs/guides/extensions",
    },
    {
      title: "Everything stays on your computer",
      text: "Your library, history, downloads and page cache live locally. Offline changes are queued and pushed to AniList when you're back online.",
      link: "/docs/guides/downloads",
    },
  ],
  featuresSection: {
    title: "What you get",
    sub: "Your lists, your shows and your manga, without juggling a browser, a torrent client, a video player and a reader.",
    moreLabel: "More features",
  },
  features: [
    {
      title: "A reader built for manga",
      text: "Paged, double-page and long-strip layouts, right-to-left or left-to-right, with auto-scroll, auto-next and a chapter panel.",
      link: "/docs/guides/reading",
    },
    {
      title: "Torrents that play while they download",
      text: "Episodes start as soon as enough is downloaded. Direct links and local files work too, and seeding can be turned off.",
      link: "/docs/guides/watching",
    },
    {
      title: "Styled subtitles",
      text: "ASS/SSA subtitles keep their fonts and styling. Switch audio tracks, load your own subtitle file and skip intros with AniSkip.",
      link: "/docs/guides/watching#subtitles-and-audio",
    },
    {
      title: "Plays what the webview can't",
      text: "Videos the system can't decode are converted on the fly by a bundled ffmpeg, using a hardware encoder when one is available.",
      link: "/docs/guides/watching#video-conversion",
    },
    {
      title: "Offline reading",
      text: "Select chapters and download them as CBZ files with ComicInfo.xml. A storage manager shows what each series takes up.",
      link: "/docs/guides/downloads",
    },
    {
      title: "History and resume",
      text: "Recently read and watched titles grouped by day. Long strips reopen at the exact scroll position you left.",
      link: "/docs/guides/history",
    },
  ],
  more: [
    ["Local files", "Play and read folders on your own disk."],
    ["Airing schedule", "A calendar of what airs from your list."],
    ["Auto-download", "Rules that fetch new episodes as they air."],
    ["External players", "Hand episodes to mpv, VLC or MPC-HC."],
    ["Torrent clients", "Send torrents to qBittorrent or Transmission."],
    ["Debrid services", "Real-Debrid, TorBox, AllDebrid, Premiumize or Debrid-Link."],
    ["Remote access", "Use yomimi from a browser on your network."],
    ["MyAnimeList sync", "Send your progress to MyAnimeList too."],
    ["Novel reader", "EPUBs with themes, fonts and contents."],
    ["OPDS catalog", "Read your library in KOReader and others."],
    ["Watch parties", "Watch in sync with others on your network."],
    ["DNS-over-HTTPS", "For sources and AniList on filtered networks."],
  ] as [string, string][],
  modesSection: {
    title: "Reading modes",
    sub: "Pick the layout that suits the series. Try them here: click the arrows or use the arrow keys.",
  },
  lookSection: {
    title: "Take a look",
    sub: "Screenshots of the app with live AniList data.",
  },
  startSection: {
    title: "Getting started",
    sub: "From download to your first chapter in a few minutes.",
    allDownloads: "All downloads",
    disclaimer: "Disclaimer",
  },
  steps: [
    {
      title: "Install yomimi",
      text: "Pick the installer for your system. Builds are not code-signed yet, so the first launch needs one extra click.",
      link: "/docs/getting-started#install",
    },
    {
      title: "Connect AniList",
      text: "Optional. Logging in syncs your lists and progress both ways.",
      link: "/docs/getting-started#connect-anilist",
    },
    {
      title: "Add your sources",
      text: "Install Lua extensions from a file, a URL or a repository index.",
      link: "/docs/getting-started#add-sources",
    },
    {
      title: "Read and watch",
      text: "Open any title, pick a source and start. Progress is saved as you go.",
      link: "/docs/guides/reading",
    },
  ],
  modes: {
    tablistLabel: "Reading modes",
    paged: {
      label: "Paged",
      title: "One page at a time",
      points: [
        "Right-to-left or left-to-right, and the arrow keys follow the direction.",
        "Double-click to zoom, then drag to pan. Ctrl and the mouse wheel zoom too.",
        "Fit to height, fit to width or original size.",
      ],
    },
    double: {
      label: "Double page",
      title: "Two pages side by side",
      points: [
        "Pages are paired in reading order, like a printed volume.",
        "Wide pages are detected and shown on their own as a spread.",
        "Works in both reading directions.",
      ],
    },
    strip: {
      label: "Long strip",
      title: "One continuous scroll",
      points: [
        "Made for webtoons and vertical comics.",
        "Auto-scroll with P, and adjust its speed with + and −.",
        "Reopen a chapter and land on the exact scroll position.",
      ],
    },
    pageCount: (total: number) => `${total} pages`,
    pagePosition: (range: string, total: number, _multiple: boolean) => `Page ${range} of ${total}`,
    preview: (label: string, position: string) => `${label} preview. ${position}.`,
    rtl: "Right to left",
    ltr: "Left to right",
    scrolling: "Scrolling",
    autoScroll: "Auto-scroll",
    turnLeft: "Turn page left",
    turnRight: "Turn page right",
    hintRtl: "Reading right to left: the left arrow moves forward.",
    hintLtr: "Reading left to right: the right arrow moves forward.",
    hintStrip: "Press P or the button to start and stop auto-scroll.",
    switchBefore: "Switch layouts with ",
    switchAfter: " while reading. Each title remembers its own layout and direction.",
  },
  shots: {
    label: "Screenshots",
    items: {
      home: { label: "Home", alt: "yomimi home screen with trending anime and Continue watching" },
      player: { label: "Player", alt: "The built-in player showing an episode with styled subtitles" },
      details: { label: "Anime details", alt: "An anime details page with the episode list" },
      "manga-details": { label: "Manga details", alt: "A manga details page with the chapter list" },
      reader: { label: "Reader", alt: "The manga reader in paged mode" },
      novel: { label: "Novels", alt: "The novel reader showing a chapter of an EPUB book" },
      search: { label: "Search", alt: "The search palette with anime and manga results" },
      library: { label: "Library", alt: "The library filtered by list status" },
      settings: { label: "Settings", alt: "The Settings page" },
    } as Record<string, { label: string; alt: string }>,
  },
  picker: {
    requirements: {
      windows: "Windows 10 or 11, 64-bit",
      mac: "macOS 11 or later, Apple Silicon or Intel",
      linux: "x86_64. AppImage, Debian/Ubuntu or Fedora/openSUSE",
    } as Record<Os, string>,
    packages: {
      "windows-exe": "Installer (.exe)",
      "windows-msi": ".msi package",
      "mac-arm": "Apple Silicon (.dmg)",
      "mac-intel": "Intel (.dmg)",
      "linux-appimage": "AppImage",
      "linux-deb": ".deb (Debian, Ubuntu)",
      "linux-rpm": ".rpm (Fedora, openSUSE)",
    } as Record<string, string>,
    empty: "The first release isn't out yet. Until then you can build yomimi from source.",
    error: "GitHub couldn't be reached just now. The links below open the latest release page instead.",
    latest: "Latest release",
    published: (date: string) => `, published ${date}`,
    looking: "Looking up the latest release…",
    yourSystem: "Your system",
    caption: "All files in the latest release",
    platform: "Platform",
    package: "Package",
    file: "File",
    size: "Size",
    sha: "SHA-256",
    notInRelease: "Not in this release",
    latestLink: "Latest release",
    checksumFor: (name: string) => `SHA-256 checksum for ${name}`,
    fineBefore: "Older versions and the source code are on the ",
    fineLink: "GitHub releases page",
    fineAfter: ".",
  },
  notes: {
    none: "No notes for this release.",
    loading: "Loading release notes…",
    errorBefore: "Release notes couldn't be loaded right now. You can read them on ",
    errorLink: "GitHub",
    errorAfter: ".",
    empty: "No releases yet.",
    prerelease: "Pre-release",
    view: (tag: string) => `View ${tag} on GitHub`,
  },
};

export type Messages = typeof en;

const fr: Messages = {
  download: {
    label: "Télécharger",
    forOs: (os: string) => `Télécharger pour ${os}`,
  },
  hero: {
    eyebrow: "Application de bureau pour Windows, macOS et Linux",
    title: "Lisez des manga et regardez des anime",
    titleAccent: "dans une seule appli.",
    lead:
      "yomimi est un client open source avec synchronisation AniList, une liseuse de manga à trois modes d'affichage et un lecteur qui diffuse les torrents pendant leur téléchargement. Il n'héberge aucun contenu. MangaDex est intégré via son API officielle, et les autres sites passent par des extensions Lua que vous ajoutez vous-même.",
    docs: "Lire la documentation",
    license: "Licence MIT",
    source: "Code source sur GitHub",
    homeAlt: "Écran d'accueil de yomimi avec les anime tendance et Reprendre le visionnage",
    dotsLabel: "Image principale",
    showBanner: "Afficher la bannière yomimi",
    showApp: "Afficher l'application",
  },
  how: {
    title: "Comment ça marche",
    sub: "Trois parties, chacune avec un rôle précis.",
  },
  pillars: [
    {
      title: "AniList sert de catalogue",
      text: "Les titres, couvertures, saisons et vos listes viennent d'AniList. Parcourez et recherchez sans compte, ou connectez-vous pour synchroniser vos statuts et votre progression.",
      link: "/docs/guides/library",
    },
    {
      title: "MangaDex intégré, le reste à votre choix",
      text: "yomimi inclut une source MangaDex qui utilise son API officielle. Tous les autres sites passent par de petites extensions Lua que vous écrivez ou installez depuis le dépôt de votre choix.",
      link: "/docs/guides/extensions",
    },
    {
      title: "Tout reste sur votre ordinateur",
      text: "Votre bibliothèque, votre historique, vos téléchargements et le cache des pages sont stockés localement. Les modifications faites hors ligne sont mises en attente et envoyées à AniList dès que vous êtes de nouveau en ligne.",
      link: "/docs/guides/downloads",
    },
  ],
  featuresSection: {
    title: "Ce que vous y trouvez",
    sub: "Vos listes, vos séries et vos manga, sans jongler entre un navigateur, un client torrent, un lecteur vidéo et une liseuse.",
    moreLabel: "Autres fonctionnalités",
  },
  features: [
    {
      title: "Une liseuse pensée pour le manga",
      text: "Page par page, double page ou défilement continu, de droite à gauche ou de gauche à droite, avec défilement automatique, passage automatique au chapitre suivant et panneau des chapitres.",
      link: "/docs/guides/reading",
    },
    {
      title: "Des torrents lus pendant le téléchargement",
      text: "Les épisodes démarrent dès que suffisamment de données sont téléchargées. Les liens directs et les fichiers locaux fonctionnent aussi, et le partage peut être désactivé.",
      link: "/docs/guides/watching",
    },
    {
      title: "Sous-titres stylisés",
      text: "Les sous-titres ASS/SSA conservent leurs polices et leur mise en forme. Changez de piste audio, chargez votre propre fichier de sous-titres et passez les intros avec AniSkip.",
      link: "/docs/guides/watching#subtitles-and-audio",
    },
    {
      title: "Lit ce que la webview ne sait pas lire",
      text: "Les vidéos que le système ne sait pas décoder sont converties à la volée par un ffmpeg intégré, avec un encodeur matériel quand il y en a un.",
      link: "/docs/guides/watching#video-conversion",
    },
    {
      title: "Lecture hors ligne",
      text: "Sélectionnez des chapitres et téléchargez-les en fichiers CBZ avec ComicInfo.xml. Un gestionnaire de stockage indique la place occupée par chaque série.",
      link: "/docs/guides/downloads",
    },
    {
      title: "Historique et reprise",
      text: "Les titres lus et regardés récemment, regroupés par jour. Les chapitres en défilement continu rouvrent à la position exacte où vous les avez laissés.",
      link: "/docs/guides/history",
    },
  ],
  more: [
    ["Fichiers locaux", "Lisez et regardez les dossiers de votre propre disque."],
    ["Calendrier des diffusions", "Un calendrier de ce qui est diffusé dans votre liste."],
    ["Téléchargement auto", "Des règles qui récupèrent les nouveaux épisodes dès leur diffusion."],
    ["Lecteurs externes", "Confiez les épisodes à mpv, VLC ou MPC-HC."],
    ["Clients torrent", "Envoyez les torrents à qBittorrent ou Transmission."],
    ["Services debrid", "Real-Debrid, TorBox, AllDebrid, Premiumize ou Debrid-Link."],
    ["Accès à distance", "Utilisez yomimi depuis un navigateur de votre réseau."],
    ["Synchro MyAnimeList", "Envoyez aussi votre progression à MyAnimeList."],
    ["Liseuse de romans", "Des EPUB avec thèmes, polices et sommaire."],
    ["Catalogue OPDS", "Lisez votre bibliothèque dans KOReader et d'autres applis."],
    ["Visionnages en groupe", "Regardez en même temps que d'autres personnes de votre réseau."],
    ["DNS-over-HTTPS", "Pour les sources et AniList sur les réseaux filtrés."],
  ],
  modesSection: {
    title: "Modes de lecture",
    sub: `Choisissez l'affichage qui convient à la série. Essayez-les ici${NBSP}: cliquez sur les flèches ou utilisez les touches fléchées.`,
  },
  lookSection: {
    title: "Aperçu",
    sub: "Captures d'écran de l'application avec de vraies données AniList.",
  },
  startSection: {
    title: "Bien démarrer",
    sub: "Du téléchargement à votre premier chapitre en quelques minutes.",
    allDownloads: "Tous les téléchargements",
    disclaimer: "Avertissement",
  },
  steps: [
    {
      title: "Installer yomimi",
      text: "Choisissez l'installateur de votre système. Les versions ne sont pas encore signées, le premier lancement demande donc un clic de plus.",
      link: "/docs/getting-started#install",
    },
    {
      title: "Connecter AniList",
      text: "Facultatif. La connexion synchronise vos listes et votre progression dans les deux sens.",
      link: "/docs/getting-started#connect-anilist",
    },
    {
      title: "Ajouter vos sources",
      text: "Installez des extensions Lua depuis un fichier, une URL ou l'index d'un dépôt.",
      link: "/docs/getting-started#add-sources",
    },
    {
      title: "Lire et regarder",
      text: "Ouvrez n'importe quel titre, choisissez une source et lancez-vous. La progression est enregistrée au fur et à mesure.",
      link: "/docs/guides/reading",
    },
  ],
  modes: {
    tablistLabel: "Modes de lecture",
    paged: {
      label: "Page par page",
      title: "Une page à la fois",
      points: [
        "De droite à gauche ou de gauche à droite, et les touches fléchées suivent le sens de lecture.",
        "Double-cliquez pour zoomer, puis faites glisser pour vous déplacer. Ctrl et la molette de la souris zooment aussi.",
        "Ajuster à la hauteur, à la largeur ou taille originale.",
      ],
    },
    double: {
      label: "Double page",
      title: "Deux pages côte à côte",
      points: [
        "Les pages sont associées dans l'ordre de lecture, comme dans un volume imprimé.",
        "Les pages larges sont détectées et affichées seules, comme une double page imprimée.",
        "Fonctionne dans les deux sens de lecture.",
      ],
    },
    strip: {
      label: "Défilement continu",
      title: "Un seul long défilement",
      points: [
        "Conçu pour les webtoons et les comics verticaux.",
        "Défilement automatique avec P, et réglage de sa vitesse avec + et −.",
        "Rouvrez un chapitre et retrouvez la position de défilement exacte.",
      ],
    },
    pageCount: (total: number) => `${total} pages`,
    pagePosition: (range: string, total: number, multiple: boolean) =>
      `${multiple ? "Pages" : "Page"} ${range} sur ${total}`,
    preview: (label: string, position: string) => `Aperçu du mode ${label}. ${position}.`,
    rtl: "De droite à gauche",
    ltr: "De gauche à droite",
    scrolling: "Défilement…",
    autoScroll: "Défilement auto",
    turnLeft: "Tourner la page vers la gauche",
    turnRight: "Tourner la page vers la droite",
    hintRtl: `Lecture de droite à gauche${NBSP}: la flèche gauche fait avancer.`,
    hintLtr: `Lecture de gauche à droite${NBSP}: la flèche droite fait avancer.`,
    hintStrip: "Appuyez sur P ou sur le bouton pour démarrer ou arrêter le défilement automatique.",
    switchBefore: "Changez d'affichage avec ",
    switchAfter: " pendant la lecture. Chaque titre garde en mémoire son affichage et son sens de lecture.",
  },
  shots: {
    label: "Captures d'écran",
    items: {
      home: { label: "Accueil", alt: "Écran d'accueil de yomimi avec les anime tendance et Reprendre le visionnage" },
      player: { label: "Lecteur", alt: "Le lecteur intégré affichant un épisode avec des sous-titres stylisés" },
      details: { label: "Détails d'un anime", alt: "La page de détails d'un anime avec la liste des épisodes" },
      "manga-details": { label: "Détails d'un manga", alt: "La page de détails d'un manga avec la liste des chapitres" },
      reader: { label: "Liseuse", alt: "La liseuse de manga en mode page par page" },
      novel: { label: "Romans", alt: "La liseuse de romans affichant un chapitre d'un livre EPUB" },
      search: { label: "Recherche", alt: "La palette de recherche avec des résultats d'anime et de manga" },
      library: { label: "Bibliothèque", alt: "La bibliothèque filtrée par statut de liste" },
      settings: { label: "Paramètres", alt: "La page Paramètres" },
    },
  },
  picker: {
    requirements: {
      windows: "Windows 10 ou 11, 64 bits",
      mac: "macOS 11 ou version ultérieure, Apple Silicon ou Intel",
      linux: "x86_64. AppImage, Debian/Ubuntu ou Fedora/openSUSE",
    },
    packages: {
      "windows-exe": "Installateur (.exe)",
      "windows-msi": "Paquet .msi",
      "mac-arm": "Apple Silicon (.dmg)",
      "mac-intel": "Intel (.dmg)",
      "linux-appimage": "AppImage",
      "linux-deb": ".deb (Debian, Ubuntu)",
      "linux-rpm": ".rpm (Fedora, openSUSE)",
    },
    empty: "La première version n'est pas encore sortie. En attendant, vous pouvez compiler yomimi à partir des sources.",
    error: "GitHub est injoignable pour le moment. Les liens ci-dessous ouvrent plutôt la page de la dernière version.",
    latest: "Dernière version",
    published: (date: string) => `, publiée le ${date}`,
    looking: "Recherche de la dernière version…",
    yourSystem: "Votre système",
    caption: "Tous les fichiers de la dernière version",
    platform: "Plateforme",
    package: "Paquet",
    file: "Fichier",
    size: "Taille",
    sha: "SHA-256",
    notInRelease: "Absent de cette version",
    latestLink: "Dernière version",
    checksumFor: (name: string) => `Somme de contrôle SHA-256 de ${name}`,
    fineBefore: "Les versions précédentes et le code source se trouvent sur la ",
    fineLink: "page des versions GitHub",
    fineAfter: ".",
  },
  notes: {
    none: "Aucune note pour cette version.",
    loading: "Chargement des notes de version…",
    errorBefore: "Impossible de charger les notes de version pour le moment. Vous pouvez les lire sur ",
    errorLink: "GitHub",
    errorAfter: ".",
    empty: "Aucune version pour l'instant.",
    prerelease: "Préversion",
    view: (tag: string) => `Voir ${tag} sur GitHub`,
  },
};

const messages: Record<Lang, Messages> = { en, fr };

export function toLang(lang: string | undefined | null): Lang {
  return (lang || "").toLowerCase().startsWith("fr") ? "fr" : "en";
}

export function localePath(path: string, lang: Lang): string {
  if (lang !== "fr" || !path.startsWith("/") || path === "/fr" || path.startsWith("/fr/")) return path;
  return `/fr${path}`;
}

export function useI18n() {
  const { lang } = useData();
  const locale = computed<Lang>(() => toLang(lang.value));
  const t = computed<Messages>(() => messages[locale.value]);
  const link = (path: string) => localePath(path, locale.value);
  const href = (path: string) => withBase(link(path));
  return { locale, t, link, href };
}
