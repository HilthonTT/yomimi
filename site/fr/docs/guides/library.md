---
title: Bibliothèque et synchronisation AniList
description: Fonctionnement de la bibliothèque yomimi, suivi de la progression et synchronisation avec AniList.
---

# Bibliothèque et synchronisation AniList {#library-and-anilist-sync}

La bibliothèque est votre liste d'animés et de mangas, avec un statut et une progression pour chaque titre. Elle est stockée dans une base de données locale, donc elle fonctionne avec ou sans compte AniList. Quand vous êtes connecté, elle reste synchronisée avec vos listes AniList.

## Ajouter et retirer des titres {#adding-and-removing-titles}

- Sur la page de détails d'un titre, cliquez sur **Ajouter à la bibliothèque**. Le titre est ajouté avec le statut **À voir / à lire**.
- Commencer à lire ou à regarder un titre l'ajoute aussi à la bibliothèque.
- Pour retirer un titre, ouvrez le menu de statut sur sa page de détails et choisissez **Retirer de la bibliothèque**, puis confirmez. Si vous êtes connecté à AniList, le titre est aussi supprimé de votre compte AniList, avec sa progression, sa note et vos commentaires. MyAnimeList, Kitsu, Simkl, MangaUpdates et Shikimori gardent leur copie.

![Recherche d'un titre avec Ctrl K, ajout à la bibliothèque, choix du statut et de la progression](/media/screenshots/howto-add-fr.gif)

## Statut et progression {#status-and-progress}

Une fois un titre dans votre bibliothèque, sa page de détails affiche un menu de statut et un compteur de progression.

| Statut | Signification |
| --- | --- |
| En cours de visionnage / En cours de lecture | Vous êtes en train de le suivre |
| À voir / à lire | Vous voulez le commencer |
| Terminé | Vous l'avez fini |
| En pause | Mis de côté |
| Abandonné | Vous avez arrêté |
| En revisionnage / En relecture | Vous le reprenez depuis le début |

Utilisez les boutons **−** et **+** à côté du statut pour changer la progression d'un épisode ou d'un chapitre. Le compteur affiche le total quand il est connu, par exemple `Ep 5 / 12`.

La progression avance aussi toute seule :

- **Mangas :** un chapitre compte comme lu quand vous atteignez sa dernière page.
- **Animés :** un épisode compte comme vu une fois que vous en avez regardé 85 %.

La progression ne fait qu'avancer de cette façon. Relire un chapitre plus ancien ne la fait pas baisser. Pour revenir en arrière, utilisez **−**, ou sélectionnez des chapitres et choisissez **Marquer comme non lu** (voir [Sélectionner des chapitres](./reading#selecting-chapters)).

Quand vous passez un titre terminé en **En revisionnage** ou **En relecture**, sa progression revient à 0, pour compter ce nouveau passage depuis le début. Une fois fini, il redevient **Terminé**.

## Notes {#notes}

Cliquez sur **Ajouter une note** sur la page de détails d'un titre pour écrire quelque chose à son sujet, par exemple où vous en étiez ou qui vous l'a conseillé. La note s'enregistre au fil de la saisie. Pour la supprimer, effacez son texte.

Les notes restent dans yomimi. Elles ne sont pas envoyées à AniList ni à vos autres listes, et vos notes AniList ne sont pas affichées ici. Une note est conservée si vous retirez le titre de votre bibliothèque, et elle est incluse dans les [sauvegardes](#backups).

## Couvertures personnalisées {#custom-covers}

Dans l'application de bureau, survolez la couverture sur la page de détails d'un titre et cliquez sur **Changer la couverture** pour utiliser votre propre image : PNG, JPEG, WebP, GIF ou AVIF, jusqu'à 20 Mo. Elle apparaît partout où le titre est affiché, y compris dans les navigateurs qui utilisent l'[accès à distance](./remote). **Remettre l'originale** rétablit la couverture d'AniList.

yomimi garde sa propre copie : vous pouvez déplacer ou supprimer l'image choisie. Les couvertures se trouvent dans le dossier `covers` du dossier de données de yomimi et ne sont pas incluses dans les sauvegardes. Copiez aussi ce dossier si vous changez d'ordinateur.

## La page Bibliothèque {#the-library-page}

**Bibliothèque** dans la barre latérale affiche tous les titres de votre bibliothèque. Utilisez les onglets **Tout**, **Anime** et **Manga** pour filtrer par type, et les pastilles en dessous pour filtrer par statut. Chaque pastille indique combien de titres ont ce statut.

Tapez dans le champ de recherche pour trouver un titre par son nom anglais, romaji ou original. Le menu à côté trie la liste par dernière modification, titre, note, année, ou nombre d'épisodes ou de chapitres restants, du plus petit au plus grand.

**Au hasard** ouvre un titre tiré au sort dans la liste affichée, par exemple vos anime prévus.

![La page Bibliothèque avec les pastilles de statut et les couvertures qui montrent la progression](../../../docs/guides/images/library.jpg)

Chaque couverture affiche votre progression sous le titre, comme `Ep 9 / 24`, et une barre le long de son bord inférieur.

![Filtrage de la Bibliothèque par statut et par liste personnalisée, puis ouverture des Statistiques](/media/screenshots/howto-library-fr.gif)

### Listes personnalisées {#custom-lists}

Quand vous êtes connecté à AniList, vos listes personnalisées AniList apparaissent sous les pastilles de statut, avec le nombre de titres de chacune. Cliquez sur une liste pour n'afficher que ses titres, et cliquez à nouveau dessus pour tout afficher.

Pour mettre un titre dans une liste personnalisée, ouvrez sa page de détails et cliquez sur **Listes** à côté du menu de statut, puis cochez les listes voulues. Le bouton apparaît une fois que le titre est dans votre liste AniList, et le changement part directement vers AniList.

### Statistiques {#stats}

Cliquez sur **Statistiques** en haut de la page Bibliothèque pour voir :

- combien de titres vous avez, combien d'épisodes vous avez regardés et de chapitres vous avez lus,
- à peu près combien de temps vous avez passé à regarder, d'après la durée des épisodes de chaque série,
- votre note moyenne et la répartition de vos notes de 1 à 10,
- la répartition de vos titres par statut, et vos genres et formats les plus fréquents.

Les statistiques proviennent de votre bibliothèque dans yomimi, donc elles fonctionnent sans compte AniList.

## Synchroniser avec AniList {#syncing-with-anilist}

Pour connecter votre compte, suivez [Connecter AniList](../getting-started#connect-anilist).

Quand vous êtes connecté :

- Vos listes AniList sont récupérées à la connexion, à chaque démarrage de yomimi et selon l'**Intervalle de synchronisation**. Un titre supprimé sur AniList est aussi retiré de yomimi, sauf s'il a des changements pas encore envoyés.
- Les changements faits dans yomimi sont d'abord enregistrés localement, puis envoyés à AniList en arrière-plan selon l'**Intervalle de synchronisation** (1, 5, 15, 30 ou 60 minutes ; 5 par défaut) et quand vous fermez l'application.
- Les changements faits hors ligne attendent la prochaine synchronisation réussie.
- Un titre nouveau dans yomimi, ou modifié pendant que vous étiez déconnecté, est d'abord comparé à AniList. Le plus avancé des deux est gardé, ou le plus récent s'ils sont au même point.
- Un titre dont les changements ne sont pas encore arrivés sur AniList affiche **● pas encore synchronisé** sur sa page de détails.

**Paramètres → AniList** affiche votre compte, le nombre de changements en attente de synchronisation, quand la dernière synchronisation a réussi ou pourquoi elle a échoué, un bouton **Synchroniser** qui envoie et récupère immédiatement, et **Se déconnecter**.

## Synchroniser avec MyAnimeList {#syncing-with-myanimelist}

yomimi peut envoyer les mêmes changements à MyAnimeList, en plus d'AniList ou seul. Il peut aussi importer votre liste MyAnimeList. Voir [Synchronisation MyAnimeList](./myanimelist).

## Synchroniser avec Kitsu {#syncing-with-kitsu}

yomimi peut aussi envoyer vos changements à [Kitsu](./kitsu).

## Synchroniser avec MangaUpdates {#syncing-with-mangaupdates}

Les changements sur les manga peuvent aussi aller vers [MangaUpdates](./mangaupdates).

## Synchroniser avec Shikimori {#syncing-with-shikimori}

yomimi peut aussi envoyer vos changements à [Shikimori](./shikimori).

## Sauvegardes {#backups}

**Paramètres → Données → Sauvegarde** exporte votre bibliothèque, votre progression, votre historique, vos notes, vos playlists, vos favoris, vos règles de téléchargement automatique, les liens vers les sources, vos options de lecture et vos paramètres dans un fichier JSON, et permet de les réimporter. Les mots de passe, les clés API et les connexions aux comptes ne sont pas inclus : reconnectez-vous après une restauration sur un autre ordinateur. Voir la [référence des paramètres](./settings#data).

yomimi enregistre aussi une sauvegarde par jour tant qu'il est ouvert, et garde les 7 dernières. Pour en restaurer une, cliquez sur **Importer** et choisissez un fichier `yomimi-auto-….json` dans le dossier des sauvegardes indiqué dans **Paramètres → Données**. La date et l'heure du nom sont en UTC. Vous pouvez changer leur fréquence, leur nombre et leur emplacement, ou les désactiver.
