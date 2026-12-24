---
title: Lire des romans
description: Lisez des romans et light novels EPUB dans yomimi, avec une table des matières, un texte et des thèmes réglables, et des positions enregistrées.
---

# Lire des romans {#reading-novels}

yomimi lit les livres EPUB, comme les light novels, les web novels que vous avez enregistrés et les classiques du domaine public, ainsi que des romans en ligne grâce aux extensions. Ils ont leur propre liseuse, conçue pour le texte : les mots s'adaptent à la fenêtre, et vous choisissez la taille, l'interligne, la largeur, la police et les couleurs.

![La liseuse de romans affichant un chapitre d'Orgueil et Préjugés avec le thème sombre](../../../docs/guides/images/novel.jpg)

## Ajouter des livres {#adding-books}

Les livres proviennent de vos [fichiers locaux](./local-files), dans les mêmes dossiers que vos manga.

1. Ouvrez **Fichiers locaux** dans la barre latérale et choisissez l'onglet **Manga**.
2. Cliquez sur **Ajouter un dossier** et choisissez le dossier qui contient vos fichiers `.epub`, ou placez-les dans un dossier de manga que vous utilisez déjà.
3. Cliquez sur **Analyser**.

Comme pour les manga, chaque livre est associé à AniList d'après son nom. Les light novels correspondent en général à leur fiche AniList. Les livres qui ne sont pas associés, comme la plupart des romans qui ne sont pas japonais, sont listés sous **Non associés**, avec un bouton **Lire** qui les ouvre directement. **Associer…** lie un livre à un titre AniList à la main.

Placez les volumes d'une série dans un même dossier, nommés avec leur numéro, comme `Volume 03.epub`. yomimi les regroupe en une seule série et les liste dans l'ordre.

::: tip Des livres gratuits pour essayer
[Project Gutenberg](https://www.gutenberg.org) et [Standard Ebooks](https://standardebooks.org) proposent des milliers de romans du domaine public au format EPUB.
:::

## Romans en ligne {#online-novels}

Une [extension de romans](./writing-extensions#novel-extensions) ajoute un site au menu **Source** des pages de détails, comme une extension manga. Les romans proposent d'abord les sources de romans. Choisissez un chapitre dans la liste pour l'ouvrir dans la liseuse de romans.

Le sommaire liste tous les chapitres, et le suivant s'ouvre quand vous dépassez la fin. La barre du bas indique où vous en êtes dans le chapitre. Arriver à la fin marque le chapitre comme lu, et yomimi retient où vous vous êtes arrêté dans le chapitre en cours.

Pour lire sur une liseuse ou sans connexion, téléchargez des chapitres avec **Télécharger les non lus**, ou **Sélectionner** puis **Télécharger**. Ils sont enregistrés ensemble dans un seul EPUB, avec une table des matières et les images des chapitres. La liseuse de yomimi utilise ensuite la copie téléchargée. La liste des chapitres de la page de détails vient toujours du site : pour lire sans connexion, ajoutez le dossier `manga` de votre dossier de téléchargement à vos [fichiers locaux](#adding-books) et ouvrez le livre depuis là. Pour choisir les chapitres, le nom du fichier ou un fichier par chapitre, passez par le [Téléchargeur](./downloads#the-downloader).

## Ouvrir un livre {#opening-a-book}

- **Livres associés :** ouvrez la page de détails du titre et choisissez un volume dans la liste, ou cliquez sur **Commencer la lecture** ou **Continuer**.
- **Livres non associés :** cliquez sur **Lire** à côté du livre dans **Fichiers locaux**.

Le livre s'ouvre là où vous vous êtes arrêté la dernière fois, au paragraphe près.

Certains fichiers EPUB sont faits de pages fixes plutôt que de texte, comme les EPUB de BD et les EPUB que le [téléchargeur](./downloads#the-downloader) de yomimi crée à partir de manga. Ceux-là s'ouvrent dans la [liseuse de manga](./reading).

## Se déplacer {#moving-around}

- Faites défiler avec la molette de la souris ou le pavé tactile.
- <kbd>→</kbd>, <kbd>PgDn</kbd> ou <kbd>Space</kbd> descendent d'un écran. À la fin d'un chapitre, ils ouvrent le suivant.
- <kbd>←</kbd>, <kbd>PgUp</kbd> ou <kbd>Shift</kbd> <kbd>Space</kbd> remontent. En haut d'un chapitre, ils reviennent à la fin du précédent.
- <kbd>[</kbd> et <kbd>]</kbd> passent au chapitre précédent ou suivant.
- En bas de chaque chapitre, les boutons **Précédent** et **Chapitre suivant** font la même chose. Le dernier chapitre d'un volume propose **Volume suivant** quand la série en a un.

Les liens dans le livre fonctionnent : une note de bas de page ou un lien vers un autre chapitre y mène directement, et les liens vers des sites web s'ouvrent dans votre navigateur.

La fine barre en bas de la fenêtre et le pourcentage à côté indiquent où vous en êtes dans le livre.

## Sommaire {#contents}

Cliquez sur le bouton de liste dans la barre d'outils, ou appuyez sur <kbd>T</kbd> ou <kbd>C</kbd>, pour ouvrir la table des matières du livre. La section que vous lisez est mise en évidence, et le panneau s'ouvre positionné sur elle. Cliquez sur une entrée pour y aller.

![Le panneau du sommaire ouvert à côté du texte](../../../docs/guides/images/novel-contents.jpg)

Le nom de la section en cours s'affiche aussi sous le titre du livre dans la barre d'outils. Quand un livre n'a pas de table des matières, le panneau liste ses sections par numéro.

## Texte et couleurs {#text-and-colours}

Cliquez sur **Aa** dans la barre d'outils pour changer l'apparence du texte.

![Le menu des réglages du texte avec le thème sépia](../../../docs/guides/images/novel-text.jpg)

| Réglage | Plage | Par défaut |
| --- | --- | --- |
| Taille du texte | 12 à 34 | 19 |
| Interligne | 1,2 à 2,4 | 1,7 |
| Largeur | 480 à 1200 pixels | 720 |
| Police | Serif ou Sans | Serif |
| Thème | Sombre, Noir, Sépia ou Clair | Sombre |

Les changements s'appliquent immédiatement et valent pour tous les livres. **Noir** utilise un fond entièrement noir, ce qui économise de l'énergie sur les écrans OLED.

## Plein écran {#fullscreen}

Cliquez sur le bouton plein écran ou appuyez sur <kbd>F</kbd>. <kbd>Esc</kbd> ferme le sommaire ou le menu du texte s'il est ouvert, puis arrête la [lecture à voix haute](#reading-aloud), et sinon revient en arrière.

## Lecture à voix haute {#reading-aloud}

Cliquez sur le bouton haut-parleur dans la barre d'outils ou appuyez sur <kbd>R</kbd> pour que le livre vous soit lu, à partir du haut de l'écran. La phrase lue est surlignée, la page la suit et le chapitre suivant commence tout seul. Si vous faites défiler ailleurs, la page reste où vous l'avez mise.

La barre du bas met en pause, avance ou recule d'un paragraphe, et change la vitesse et la voix. <kbd>R</kbd> met en pause et reprend, et <kbd>Esc</kbd> arrête. La voix choisie est retenue pour chaque langue sur cet appareil.

yomimi utilise les voix fournies par votre système ou votre navigateur, et en choisit une dans la langue du livre qui fonctionne sur votre appareil. Les voix marquées **(en ligne)** envoient le texte à l'entreprise qui les fournit. Pour avoir plus de voix, ou une voix dans une autre langue, ajoutez-les dans les paramètres de synthèse vocale de votre système.

Sous Linux, les voix dépendent de la façon dont votre distribution compile WebKitGTK, et il peut n'y en avoir aucune. Dans ce cas, ouvrez yomimi dans un navigateur avec l'[accès à distance](./remote).

## Progression {#progress}

Votre position est enregistrée peu après que vous arrêtez de faire défiler, vous pouvez donc fermer yomimi à tout moment.

Pour un livre associé à AniList, atteindre la fin du dernier chapitre marque ce volume comme lu et fait avancer la progression dans votre bibliothèque, comme quand vous terminez un chapitre de manga. Avec AniList ou [MyAnimeList](./myanimelist) connecté, le changement est synchronisé.

## Lire sur d'autres appareils {#reading-on-other-devices}

Pour lire vos livres sur un téléphone, une tablette ou une liseuse, activez l'[accès à distance](./remote) et ajoutez le [catalogue OPDS](./remote#opds-catalog) de yomimi à une application de lecture comme KOReader.
