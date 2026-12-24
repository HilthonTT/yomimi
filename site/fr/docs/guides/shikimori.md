---
title: Synchronisation Shikimori
description: Envoyez votre progression, vos statuts et vos notes yomimi vers une liste Shikimori.
---

# Synchronisation Shikimori {#shikimori-sync}

yomimi peut tenir votre liste [Shikimori](https://shikimori.io) à jour. Quand vous changez le statut, la note ou la progression d'un anime ou d'un manga dans yomimi, le changement est aussi envoyé à Shikimori. Cela fonctionne en plus d'AniList et des autres services, ou seul.

Shikimori utilise les ID de MyAnimeList, et AniList connaît l'ID MyAnimeList de ses titres : rien n'est à associer à la main. Vous n'avez pas besoin d'un compte MyAnimeList.

## 1. Créer une application Shikimori {#_1-create-a-shikimori-app}

Shikimori ne permet de se connecter qu'à travers une application enregistrée sur le site. Vous créez la vôtre une seule fois.

1. Connectez-vous à Shikimori dans votre navigateur et ouvrez [shikimori.io/oauth/applications](https://shikimori.io/oauth/applications). Le bouton **Ouvrir Shikimori** dans yomimi ouvre la même page.
2. Créez une application. Le nom est libre, mais l'URL de redirection doit être exactement :

   ```
   yomimi://shikimori
   ```

3. Si vous pouvez choisir ce que l'application a le droit de faire, autorisez `user_rates`. C'est votre liste, et tout ce que yomimi demande.
4. Copiez l'ID client, et le secret client si vous en recevez un.

## 2. Se connecter {#_2-log-in}

1. Dans yomimi, ouvrez **Paramètres → AniList** et faites défiler jusqu'à **Shikimori**.
2. Collez l'ID client dans le champ **ID client**. Si vous avez un secret client, collez-le en dessous et cliquez sur **Enregistrer**.
3. Cliquez sur **Se connecter avec Shikimori**. Votre navigateur ouvre la page d'autorisation de Shikimori.
4. Autorisez l'application. Le navigateur renvoie la connexion à yomimi et votre nom Shikimori apparaît dans la carte.

Si le navigateur ne revient pas à yomimi, il affiche une erreur à propos d'une adresse `yomimi://shikimori?code=…` qu'il n'a pas pu ouvrir. Copiez cette adresse en entier dans le champ sous le bouton de connexion et cliquez sur **Connecter**.

La connexion et le secret client sont stockés dans le trousseau de votre système, et yomimi renouvelle la connexion tout seul.

Se connecter ne change encore rien sur Shikimori. Seuls les changements que vous faites ensuite sont envoyés. Pour envoyer toute votre bibliothèque une fois, utilisez **Copier** à côté de **Copier votre bibliothèque vers Shikimori**. Cela remplace le statut, la progression et la note que Shikimori a pour ces titres, donc yomimi vous demande de confirmer.

## Fonctionnement de la synchronisation {#how-syncing-works}

- Les changements sont envoyés en arrière-plan avec votre synchronisation AniList, selon l'**Intervalle de synchronisation**, et quand vous fermez yomimi. **Synchroniser** les envoie immédiatement.
- Shikimori limite le nombre de requêtes d'une application : copier une grande bibliothèque prend plusieurs minutes.
- Les épisodes et les chapitres sont envoyés en nombres entiers. Les volumes ne sont pas envoyés.
- Les notes sont arrondies à un nombre entier de 1 à 10. Un titre sans note dans yomimi garde celle qu'il a sur Shikimori, sauf si c'est yomimi qui l'avait envoyée.
- Les titres absents de Shikimori sont ignorés.

| Statut yomimi | Statut Shikimori |
| --- | --- |
| En cours de visionnage / En cours de lecture | Watching |
| À voir / à lire | Planned |
| Terminé | Completed |
| En pause | On hold |
| Abandonné | Dropped |
| En revisionnage / En relecture | Rewatching |

Shikimori marque lui-même un titre comme terminé quand votre progression atteint son dernier épisode ou chapitre.

yomimi ne fait qu'envoyer des changements à Shikimori. Il n'importe pas votre liste, et retirer un titre de yomimi le laisse sur Shikimori.

## Se déconnecter {#log-out}

Cliquez sur **Se déconnecter** dans la carte Shikimori. yomimi oublie la connexion. Votre liste reste telle quelle. Les changements faits entre-temps sont envoyés quand vous vous reconnectez au même compte.
