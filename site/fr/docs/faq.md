---
title: FAQ
description: Questions fréquentes sur yomimi.
---

# Questions fréquentes {#frequently-asked-questions}

Des réponses courtes, avec des liens vers les guides pour en savoir plus. Pour les problèmes, voir [Dépannage](./troubleshooting).

## Général {#general}

### Qu'est-ce que yomimi ? {#what-is-yomimi}

Une application de bureau pour Windows, macOS et Linux qui permet de lire des mangas et de regarder des animés au même endroit, avec synchronisation AniList. Elle est développée avec Rust, [Tauri](https://tauri.app) et [Leptos](https://leptos.dev).

### Est-ce gratuit ? {#is-it-free}

Oui. yomimi est open source sous [licence MIT](https://github.com/HilthonTT/yomimi/blob/main/LICENSE), sans publicité ni compte propre.

### D'où viennent les animés et les mangas ? {#where-does-the-anime-and-manga-come-from}

yomimi n'héberge aucun contenu. Il inclut une seule source de mangas intégrée, MangaDex, à laquelle il accède via l'API publique officielle de MangaDex, et qu'il crédite avec le groupe de scantrad de chaque chapitre. Pour tout le reste, vous pouvez lire des fichiers de votre propre ordinateur, ou installer des extensions Lua qui se connectent aux sites de votre choix. Les extensions sont écrites et publiées par des tiers, et vous êtes responsable de celles que vous installez et de l'usage que vous en faites. Voir l'[avertissement](./disclaimer).

### Pourquoi MangaDex est-il la seule source intégrée ? {#why-is-mangadex-the-only-built-in-source}

MangaDex propose une API publique officielle prévue pour des applications comme celle-ci, donc yomimi peut l'utiliser sans scraping et en respectant ses limites de requêtes. Les autres sites passent par des extensions : ce que vous consultez au-delà relève de votre choix, selon les règles qui s'appliquent à vous. Vous pouvez désactiver MangaDex dans **Paramètres → Téléchargements**. yomimi est un client : le lecteur, le lecteur vidéo, la bibliothèque et la synchronisation sont les mêmes quelle que soit la source.

### Puis-je télécharger des mangas pour les lire ailleurs ? {#can-i-download-manga-to-read-elsewhere}

Oui. La page **Téléchargeur** accepte un lien MangaDex ou une recherche sur n'importe quelle source de mangas, et enregistre les chapitres en CBZ, EPUB, PDF ou en simples images, un fichier par chapitre, regroupés, ou par volume. Voir [Téléchargements et stockage](./guides/downloads#the-downloader).

### Existe-t-il une version mobile ? {#is-there-a-mobile-version}

Non, yomimi est une application de bureau. Avec l'[accès à distance](./guides/remote) activé, vous pouvez l'utiliser depuis le navigateur d'un téléphone ou d'une tablette sur le même réseau pendant que votre ordinateur le fait tourner, et des applications de lecture comme KOReader peuvent télécharger vos mangas et livres via son [catalogue OPDS](./guides/remote#opds-catalog).

### Quelles langues l'interface prend-elle en charge ? {#which-languages-does-the-interface-support}

L'anglais, le français et le japonais. Changez-la dans **Paramètres → Données → Langue**.

### Comment mettre à jour yomimi ? {#how-do-i-update-yomimi}

yomimi cherche une nouvelle version au démarrage et affiche un avis quand il y en a une. Cliquez sur **Installer … et redémarrer** : yomimi télécharge la mise à jour, l'installe et se rouvre. **Paramètres → À propos → Rechercher des mises à jour** vérifie à la main, et **Paramètres → À propos → Rechercher les mises à jour au démarrage** désactive la vérification automatique. Après une mise à jour, une fenêtre **Nouveautés** liste les changements une fois.

Vous pouvez aussi télécharger la dernière version depuis la [page de téléchargement](/fr/download) et l'installer par-dessus l'ancienne, sans désinstaller d'abord. Votre bibliothèque et vos réglages sont conservés dans le dossier de données.

### Pourquoi Windows ou macOS m'avertit-il à l'ouverture ? {#why-does-windows-or-macos-warn-me-when-i-open-it}

Les builds ne sont pas encore signés ni notarisés. Voir [Installation](./getting-started#install) pour les étapes à faire une seule fois.

### Comment vérifier qu'un téléchargement est authentique ? {#how-do-i-check-that-a-download-is-genuine}

Quand une version inclut des sommes de contrôle SHA-256, elles sont liées dans le tableau des fichiers de la [page de téléchargement](/fr/download). Comparez-les avec le résultat de `sha256sum` sur Linux, `shasum -a 256` sur macOS ou `Get-FileHash` dans PowerShell sur Windows.

## AniList et la bibliothèque {#anilist-and-the-library}

### Ai-je besoin d'un compte AniList ? {#do-i-need-an-anilist-account}

Non. La navigation, la recherche, la lecture, le visionnage et votre bibliothèque locale fonctionnent tous sans compte. Se connecter synchronise vos statuts et votre progression avec AniList.

### Est-ce que ça fonctionne avec MyAnimeList ? {#does-it-work-with-myanimelist}

Oui. yomimi peut envoyer vos changements vers une liste MyAnimeList, en importer des titres et y copier votre bibliothèque, avec ou sans AniList. Il vous faut votre propre client API MyAnimeList, qui se crée en une minute. Voir [Synchronisation MyAnimeList](./guides/myanimelist).

### Pourquoi ai-je besoin de mon propre ID client AniList ? {#why-do-i-need-my-own-anilist-client-id}

AniList exige que chaque application qui se connecte ait un client API. Certains builds en incluent un ; si le vôtre n'en a pas, en créer un prend une minute. Voir [Connecter AniList](./getting-started#connect-anilist).

### Où est stocké mon jeton AniList ? {#where-is-my-anilist-token-stored}

Dans le trousseau de votre système. Sur les sessions Linux sans service de secrets, il est gardé dans un fichier que seul votre utilisateur peut lire. Il n'est pas inclus dans les sauvegardes.

### Est-ce que ça fonctionne hors ligne ? {#does-it-work-offline}

Oui. Votre bibliothèque, votre historique, vos chapitres téléchargés et vos fichiers locaux sont sur votre ordinateur, et les changements sont synchronisés avec AniList quand vous êtes de nouveau en ligne. L'accueil et les pages Anime et Manga affichent les dernières listes chargées. **Paramètres → Données → Mode hors ligne** arrête les nouvelles recherches, synchronisations et téléchargements. Voir [ce qui utilise encore le réseau](./guides/settings#offline-mode).

### Puis-je sauvegarder ma bibliothèque ? {#can-i-back-up-my-library}

Oui. **Paramètres → Données → Sauvegarde → Exporter** enregistre votre bibliothèque, votre progression, votre historique, vos notes, vos playlists, vos favoris, vos règles de téléchargement automatique, les liens vers les sources, vos options de lecture et vos paramètres dans un fichier JSON, et **Importer** les restaure.

## Sources et extensions {#sources-and-extensions}

### Comment ajouter une source ? {#how-do-i-add-a-source}

Installez une extension dans **Paramètres → Extensions**, depuis un dépôt, une URL ou un fichier. Voir [Extensions](./guides/extensions).

### Les extensions sont-elles sûres ? {#are-extensions-safe}

Elles s'exécutent dans un bac à sable : elles peuvent faire des requêtes web et analyser des pages, mais ne peuvent ni lire vos fichiers, ni lancer de programmes, ni charger d'autre code. Elles peuvent tout de même envoyer des requêtes à n'importe quel site, donc n'installez que des extensions de personnes de confiance.

### Puis-je écrire les miennes ? {#can-i-write-my-own}

Oui. Les extensions sont de courts scripts Lua. Partez des modèles et de l'API décrits dans [Écrire des extensions](./guides/writing-extensions).

### Puis-je essayer yomimi sans vraie source ? {#can-i-try-yomimi-without-any-real-source}

Oui. Le dépôt contient un serveur de démonstration qui génère des pages de test numérotées et de courts épisodes de test. Voir [Tester sans vraie source](./guides/writing-extensions#testing-without-a-real-source).

## Lecture {#reading}

### Quels modes de lecture existent ? {#which-reading-modes-are-there}

Page par page, double page et défilement continu, de droite à gauche ou de gauche à droite. Voir [Lire des mangas](./guides/reading).

### Puis-je lire hors ligne ? {#can-i-read-offline}

Oui. Téléchargez des chapitres en fichiers CBZ depuis la page de détails d'un manga, et ils s'ouvrent depuis le disque. Voir [Télécharger des chapitres](./guides/reading#downloading-chapters).

### Puis-je lire des mangas que j'ai déjà ? {#can-i-read-manga-i-already-have}

Oui. Ajoutez le dossier dans **Fichiers locaux**. Les fichiers CBZ, ZIP et EPUB et les dossiers d'images sont associés à AniList par leur nom. Voir [Fichiers locaux](./guides/local-files).

### Puis-je lire des romans et des light novels ? {#can-i-read-novels-and-light-novels}

Oui. Les fichiers EPUB de vos dossiers de mangas s'ouvrent dans un lecteur conçu pour le texte, avec une table des matières, une taille de texte, un espacement et une largeur réglables, et des thèmes sombre, noir, sépia et clair. Voir [Lire des romans](./guides/novels).

### Puis-je lire ma bibliothèque sur une liseuse ou une tablette ? {#can-i-read-my-library-on-an-e-reader-or-tablet}

Oui, via OPDS. Activez l'accès à distance et ajoutez le catalogue de yomimi à KOReader, Panels, Chunky ou une autre application OPDS. Voir [Catalogue OPDS](./guides/remote#opds-catalog).

## Visionnage {#watching}

### yomimi envoie-t-il des données pendant que je regarde des torrents ? {#does-yomimi-upload-while-i-watch-torrents}

Oui, par défaut. Tant qu'un torrent est actif et que le partage est activé, yomimi partage les morceaux que vous avez téléchargés avec d'autres pairs, uniquement pendant que l'application est ouverte. Désactivez-le ou limitez-le dans **Paramètres → Lecture vidéo → Torrents**. Voir [Partage](./guides/watching#seeding).

### Puis-je éviter les torrents ? {#can-i-avoid-torrents}

Les extensions peuvent renvoyer des liens vidéo directs à la place. Vous pouvez aussi lire des fichiers locaux, ou utiliser un service de debrid pour que les torrents soient téléchargés sur ses serveurs. Voir [Clients torrent et debrid](./guides/watching#torrent-clients-and-debrid).

### Puis-je utiliser mpv ou VLC ? {#can-i-use-mpv-or-vlc}

Oui, ainsi que MPC-HC ou MPC-BE. Choisissez-le dans **Paramètres → Lecture vidéo → Lecteur externe**. yomimi suit toujours votre progression.

### Pourquoi affiche-t-il « Conversion de la vidéo pour la lecture » ? {#why-does-it-say-converting-video-for-playback}

La vidéo utilise un format que la webview du système ne sait pas lire, comme le HEVC. yomimi la convertit à la volée avec un ffmpeg intégré. Voir [Conversion vidéo](./guides/watching#video-conversion).

### D'où viennent les horaires de saut ? {#where-do-skip-times-come-from}

D'[AniSkip](https://aniskip.com), quand il a des horodatages pour l'épisode.

## Aide {#help}

### J'ai trouvé un bug. Où le signaler ? {#i-found-a-bug-where-do-i-report-it}

Ouvrez une issue sur [GitHub](https://github.com/HilthonTT/yomimi/issues). Indiquez votre système, la version de yomimi et les étapes pour reproduire le problème, et joignez les [journaux](./troubleshooting#getting-logs) si possible.
