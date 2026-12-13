---
title: Fichiers locaux
description: Regardez et lisez des anime et des manga depuis des dossiers de votre ordinateur, et enchaînez des épisodes dans des playlists.
---

# Fichiers locaux {#local-files}

yomimi peut lire les fichiers vidéo et les manga déjà présents sur votre ordinateur. Aucune extension n'est nécessaire. Les fichiers locaux sont associés à AniList : ils apparaissent donc sur les bonnes pages de détails et comptent dans votre progression.

Ouvrez **Fichiers locaux** dans la barre latérale et utilisez les onglets **Anime** et **Manga**.

## Ajouter des dossiers {#adding-folders}

1. Cliquez sur **Ajouter un dossier** sous **Dossiers d'anime** ou **Dossiers de manga** et choisissez un dossier.
2. Cliquez sur **Analyser**. yomimi parcourt le dossier et associe ce qu'il trouve à AniList d'après le nom.
   - **Anime :** les fichiers vidéo situés n'importe où dans le dossier.
   - **Manga :** les fichiers CBZ, ZIP et EPUB, et les dossiers d'images.
3. Les titres associés apparaissent sous forme de grille de couvertures.

![Fichiers locaux dans l'onglet Manga, avec un dossier et deux titres pas encore associés](../../../docs/guides/images/local-manga.jpg)

Pour ne plus utiliser un dossier, cliquez sur le bouton de retrait à côté.

Deux options se trouvent sous la liste des dossiers :

- **Analyser au démarrage de yomimi :** activée par défaut.
- **Privilégier les fichiers locaux pour la lecture :** activée par défaut. Quand un épisode ou un chapitre se trouve dans votre bibliothèque locale, yomimi utilise le fichier au lieu d'interroger une source.

## Corriger les associations {#fixing-matches}

Les fichiers qui n'ont pas pu être associés automatiquement sont listés sous **Non associés**. Cliquez sur **Associer…**, cherchez sur AniList et choisissez le bon titre, ou cliquez sur **Lire** pour ouvrir un manga ou un livre sans l'associer. Les titres absents d'AniList, comme la plupart des BD occidentales et des romans classiques, peuvent rester non associés.

Pour les anime, **Épisodes manquants** liste, pour chaque série associée, les numéros d'épisodes que vous n'avez pas sur le disque. Cliquez sur l'un d'eux pour ouvrir sa page de détails.

## Regarder et lire {#playing-and-reading}

Cliquez sur une couverture pour ouvrir sa page de détails. Les épisodes et les chapitres que vous avez en local peuvent être lus depuis cette page, et le lecteur et la liseuse fonctionnent comme d'habitude. Les livres EPUB s'ouvrent dans la [liseuse de romans](./novels).

Pour lire un fichier isolé qui n'est pas dans un dossier de la bibliothèque, ouvrez la page de détails d'un anime et cliquez sur **Fichier local**.

## Playlists {#playlists}

Dans l'onglet **Anime**, **Playlists** vous permet de mettre en file des épisodes de vos fichiers locaux et de les lire à la suite.

1. Cliquez sur **Nouvelle playlist** et donnez-lui un nom.
2. Choisissez une série, puis utilisez **Tout ajouter** ou **Ajouter les non vus** pour ajouter ses épisodes. Recommencez pour d'autres séries.
3. Réorganisez avec **Monter** et **Descendre**, puis cliquez sur **Enregistrer la playlist**.

Pendant la lecture d'une playlist, yomimi passe à l'élément suivant à la fin de chaque épisode, quel que soit le réglage de lecture automatique.

## Lire sur d'autres appareils {#reading-on-other-devices}

Avec l'[accès à distance](./remote) activé, des applications de lecture comme KOReader peuvent parcourir et télécharger vos manga et livres locaux via le [catalogue OPDS](./remote#opds-catalog) de yomimi.

## Téléchargements du client torrent {#torrent-client-downloads}

Si vous envoyez des torrents à qBittorrent ou Transmission, réglez **Enregistrer dans** dans les paramètres du client torrent sur l'un de vos dossiers d'anime locaux, et activez **Réanalyser la bibliothèque locale à la fin d'un téléchargement**. Les épisodes terminés apparaissent alors ici d'eux-mêmes. Voir [Clients torrent et debrid](./watching#torrent-clients-and-debrid).
