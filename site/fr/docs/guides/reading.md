---
title: Lire des manga
description: Modes de lecture, sens de lecture, zoom, défilement automatique, chapitre suivant automatique, sélection de chapitres et téléchargements dans la liseuse de yomimi.
---

# Lire des manga {#reading-manga}

La liseuse propose trois mises en page, fonctionne de droite à gauche ou de gauche à droite, et retient l'endroit où vous vous êtes arrêté. Cette page présente la liseuse elle-même et la liste des chapitres sur la page de détails d'un manga.

Pour lire quoi que ce soit, il vous faut une source de manga : la source [MangaDex](./downloads#built-in-mangadex) intégrée, une extension manga (voir [Extensions](./extensions)) ou des fichiers de manga dans un [dossier local](./local-files). Pour les romans, voir [Lire des romans](./novels).

![La liseuse en mode page par page avec une page de Pepper&Carrot](/media/screenshots/reader.png)

## Ouvrir un chapitre {#opening-a-chapter}

Sur la page de détails d'un manga :

1. Choisissez une source dans le menu **Source**. Si yomimi demande **Laquelle de ces séries est la bonne ?**, choisissez le résultat qui correspond. **Changer de correspondance** vous permet de corriger ce choix plus tard.
2. Cliquez sur **Commencer la lecture** ou **Continuer · Ch. N** pour reprendre après le dernier chapitre lu, ou cliquez sur n'importe quel chapitre de la liste.

Utilisez **Plus récents d'abord** et **Plus anciens d'abord** pour trier la liste. Les chapitres lus sont grisés.

## La barre d'outils de la liseuse {#the-reader-toolbar}

La barre du haut contient, de gauche à droite : **Retour**, le titre et le chapitre, le menu de mise en page, le menu d'ajustement, le bouton de sens de lecture, **Chapitres**, **Réglages de la liseuse** et **Plein écran**. Une deuxième barre en bas contient les boutons de chapitre précédent et suivant et un curseur de page, ainsi que les commandes de défilement automatique en mode défilement continu.

Les barres se masquent au bout de quelques secondes. Placez la souris en haut de la fenêtre ou cliquez au milieu de la page pour les faire réapparaître, et appuyez sur <kbd>Tab</kbd> pour les afficher ou les masquer durablement.

## Mises en page {#layouts}

Changez de mise en page depuis la barre d'outils ou appuyez sur <kbd>M</kbd> pour passer de l'une à l'autre.

### Page par page {#paged}

Une page à la fois. Cliquez sur le tiers gauche ou droit de la page, ou utilisez les flèches, pour tourner les pages.

### Double page {#double-page}

Deux pages côte à côte, dans l'ordre de lecture, comme dans un volume imprimé. La première page est affichée seule, tout comme les pages larges (plus larges que hautes), pour que les doubles pages ne soient pas coupées.

Certains chapitres n'ont pas de couverture, et les deux moitiés d'une double page se retrouvent sur deux écrans. Activez **Décaler les doubles pages** dans le menu de réglages de la liseuse, ou appuyez sur <kbd>O</kbd>, pour associer la première page à la deuxième. Ce choix est retenu pour chaque titre.

### Défilement continu {#long-strip}

Toutes les pages dans un seul défilement vertical continu, pour les webtoons et autres BD verticales. Faites défiler avec la souris, <kbd>↑</kbd> <kbd>↓</kbd>, <kbd>Space</kbd> ou <kbd>PgUp</kbd> <kbd>PgDn</kbd>. Quand vous revenez à un chapitre, il se rouvre exactement à la même position.

## Ajustement {#fit}

Le menu d'ajustement définit la taille des pages :

- **Ajuster à la hauteur :** la page entière tient à l'écran. C'est le réglage par défaut.
- **Ajuster à la largeur :** la page occupe toute la largeur ; faites défiler pour voir le reste.
- **Taille originale :** l'image à sa propre résolution.

## Sens de lecture {#reading-direction}

Le bouton de sens de lecture bascule entre **De droite à gauche**, utilisé par la plupart des manga, et **De gauche à droite**. Le sens par défaut est de droite à gauche.

En modes page par page et double page, le sens de lecture détermine dans quelle direction vont les flèches, <kbd>A</kbd> <kbd>D</kbd> et les zones de clic sur la page. En mode de droite à gauche, <kbd>←</kbd> passe à la page suivante. <kbd>Space</kbd> et <kbd>PgDn</kbd> avancent toujours, quel que soit le sens.

Le sens de lecture ne s'applique pas au défilement continu, qui défile toujours vers le bas.

## Préférences par titre {#per-title-preferences}

La mise en page, l'ajustement, le sens de lecture, le chapitre suivant automatique et la vitesse de défilement automatique modifiés dans la liseuse sont retenus pour ce titre. Les titres que vous n'avez pas personnalisés utilisent les valeurs par défaut de **Paramètres → Liseuse**.

## Zoom {#zoom}

En modes page par page et double page :

- **Double-clic** sur un point de la page pour zoomer à cet endroit. Double-cliquez à nouveau pour revenir à la normale.
- Maintenez <kbd>Ctrl</kbd> et utilisez la molette pour zoomer autour du pointeur.
- <kbd>+</kbd> et <kbd>−</kbd> zooment et dézooment, <kbd>0</kbd> réinitialise.
- Une fois zoomé, faites glisser la page ou utilisez la molette pour vous déplacer.
- <kbd>Esc</kbd> réinitialise le zoom avant toute autre action.

## Couleurs des pages {#page-colours}

Le menu des réglages de la liseuse propose deux commandes pour lire dans le noir :

- **Luminosité** assombrit les pages, jusqu'à 30 %.
- **Couleurs** affiche les pages en **Normal**, **Sépia**, **Gris** ou **Inverser**. Inverser rend les pages blanches noires et garde les teintes des pages en couleur proches de l'original.

Comme la mise en page, ces réglages sont retenus pour chaque titre.

![Ouverture d'un chapitre et changement de la luminosité et des couleurs des pages](/media/screenshots/howto-reader-fr.gif)

## Défilement automatique {#auto-scroll}

En mode défilement continu, appuyez sur <kbd>P</kbd> ou cliquez sur **Défilement automatique** dans la barre du bas pour que la page défile toute seule. Réglez la vitesse de 1 à 10 avec <kbd>+</kbd> et <kbd>−</kbd> ou les boutons à côté. Le défilement s'arrête si vous utilisez la molette, cliquez sur la page ou utilisez les touches de défilement.

La vitesse par défaut se trouve dans **Paramètres → Liseuse → Vitesse du défilement automatique**.

## Chapitre suivant automatique {#auto-next}

Quand vous arrivez à la fin d'un chapitre, la liseuse affiche **Fin du chapitre** et un bouton **Chapitre suivant**. Avec **Chapitre suivant automatique** activé, le chapitre suivant s'ouvre tout seul après un compte à rebours de 3 secondes. Cliquez sur **Annuler** pour rester.

Le chapitre suivant automatique est activé par défaut. Modifiez-le dans le menu des réglages de la liseuse, ou définissez la valeur par défaut dans **Paramètres → Liseuse**.

Les pages du chapitre suivant commencent à se charger avant que vous n'arriviez à la fin, pour qu'il s'ouvre sans attente.

## Panneau des chapitres {#chapter-panel}

Appuyez sur <kbd>C</kbd> ou cliquez sur **Chapitres** dans la barre d'outils pour ouvrir la liste de tous les chapitres, positionnée sur celui que vous lisez. Les chapitres lus ont une coche. Cliquez sur un chapitre pour y aller. <kbd>[</kbd> et <kbd>]</kbd> passent au chapitre précédent ou suivant sans ouvrir le panneau.

## Progression {#progress}

La liseuse enregistre votre position au fil de la lecture. Un chapitre compte comme lu, et la progression dans votre bibliothèque avance, quand vous atteignez sa dernière page. Si vous êtes connecté à AniList, ce changement est synchronisé. Voir [Bibliothèque et synchronisation AniList](./library).

## Sélectionner des chapitres {#selecting-chapters}

Sur la page de détails d'un manga, vous pouvez agir sur plusieurs chapitres à la fois :

1. Cliquez sur **Sélectionner**, faites un clic droit sur un chapitre, ou <kbd>Shift</kbd>-cliquez sur un chapitre.
2. Cochez les chapitres voulus, ou utilisez **Tout** ou **Non lus** pour les sélectionner d'un coup.
3. Choisissez une action :
   - **Marquer comme lu** règle votre progression sur le chapitre sélectionné le plus élevé.
   - **Marquer comme non lu** ramène votre progression juste avant le chapitre sélectionné le plus bas.
   - **Télécharger** met les chapitres sélectionnés en file d'attente pour les lire hors ligne.
4. Cliquez sur **Terminé** ou appuyez sur <kbd>Esc</kbd> pour quitter le mode sélection.

## Télécharger des chapitres {#downloading-chapters}

Par défaut, les chapitres sont téléchargés en fichiers CBZ contenant un `ComicInfo.xml`, pour que d'autres lecteurs de BD puissent aussi les ouvrir. Changez le format, ou regroupez les chapitres par volume, dans **Paramètres → Téléchargements**, ou utilisez la page [Téléchargeur](./downloads#the-downloader) pour un seul lot.

- **Télécharger les non lus** sur la page de détails met en file d'attente tous les chapitres après votre progression actuelle.
- **Sélectionner**, puis **Télécharger**, met en file d'attente les chapitres choisis.

Quand un chapitre a été téléchargé en CBZ ou en images, la liseuse l'ouvre depuis le disque plutôt que depuis la source. **Paramètres → Données → Mode hors ligne** limite yomimi aux chapitres téléchargés et aux fichiers locaux. Les téléchargements en file d'attente attendent qu'il soit désactivé. Suivez la file d'attente dans la page **Téléchargements**, sous **Chapitres de manga**. Voir [Téléchargements et stockage](./downloads).

Quand la source est injoignable, ou que le mode hors ligne est activé, la page de détails liste les chapitres téléchargés que la liseuse peut ouvrir, avec la raison au-dessus. Cliquez sur **Réessayer** pour recharger la liste complète.

## Cache des pages {#page-cache}

Les pages que vous lisez en ligne sont mises en cache sur le disque pour s'ouvrir plus vite la fois suivante. Réglez la taille du cache dans **Paramètres → Données → Cache des pages** (2 Go par défaut) ou videz-le à cet endroit.

## Raccourcis {#shortcuts}

Voir [Raccourcis clavier](./shortcuts#reader) pour la liste complète.
