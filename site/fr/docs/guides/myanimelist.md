---
title: Synchronisation MyAnimeList
description: Tenez une liste MyAnimeList à jour depuis yomimi, importez vos titres MyAnimeList et copiez-y votre bibliothèque.
---

# Synchronisation MyAnimeList {#myanimelist-sync}

yomimi peut tenir votre liste [MyAnimeList](https://myanimelist.net) à jour. Quand vous changez un statut, une note ou votre progression dans yomimi, le changement est aussi envoyé à MyAnimeList. Cela fonctionne avec ou sans compte AniList : vous pouvez utiliser AniList, MyAnimeList ou les deux.

Le catalogue de yomimi provient toujours d'AniList. Les titres sont reliés à MyAnimeList grâce à l'ID MyAnimeList qu'AniList conserve pour chaque titre, donc rien n'est à associer à la main.

## 1. Créer un client API MyAnimeList {#_1-create-a-myanimelist-api-client}

MyAnimeList ne permet aux applications de se connecter qu'à travers un client API. Vous créez le vôtre une seule fois ; cela prend une minute.

1. Connectez-vous à MyAnimeList dans votre navigateur et ouvrez [myanimelist.net/apiconfig](https://myanimelist.net/apiconfig). Le bouton **Ouvrir MyAnimeList** dans yomimi ouvre la même page.
2. Cliquez sur **Create ID** et remplissez le formulaire :
   - **App Type :** `other`
   - **App Redirect URL :** exactement

     ```
     yomimi://mal
     ```

   - Les autres champs peuvent contenir n'importe quoi, par exemple `yomimi` pour le nom et la description.
3. Envoyez le formulaire, puis copiez le **Client ID**. Vous n'avez pas besoin du client secret.

## 2. Se connecter {#_2-log-in}

1. Dans yomimi, ouvrez **Paramètres → AniList** et faites défiler jusqu'à **MyAnimeList**.
2. Collez l'ID client dans le champ **ID client** en bas de la carte.
3. Cliquez sur **Se connecter avec MyAnimeList**. Votre navigateur ouvre la page d'autorisation de MyAnimeList.
4. Cliquez sur **Allow**. Le navigateur renvoie la connexion à yomimi et votre nom MyAnimeList apparaît dans la carte.

![La carte MyAnimeList avant la connexion, avec le bouton de connexion, le champ du code et le champ de l'ID client](../../../docs/guides/images/mal-login.jpg)

Si le navigateur ne revient pas à yomimi, il affiche une erreur à propos d'une adresse `yomimi://mal?code=…` qu'il n'a pas pu ouvrir. Copiez cette adresse en entier dans le champ sous le bouton de connexion et cliquez sur **Connecter**.

La connexion est stockée dans le trousseau de votre système, comme le jeton AniList, et yomimi la renouvelle tout seul.

## Ce qui est synchronisé {#what-gets-synced}

Une fois connecté :

- Changer le **statut**, la **progression** ou la **note** d'un titre dans yomimi l'envoie à MyAnimeList. Cela inclut la progression qui avance toute seule quand vous finissez un chapitre ou un épisode.
- Les changements sont envoyés en arrière-plan selon le même **Intervalle de synchronisation** qu'AniList (5 minutes par défaut), quand vous fermez yomimi, et quand vous cliquez sur **Synchroniser**.
- Les changements faits hors ligne attendent la prochaine synchronisation.
- La carte indique combien de changements sont encore en attente.

![La carte MyAnimeList une fois connecté, avec Synchroniser, Importer et Copier](../../../docs/guides/images/mal-connected.jpg)

Les statuts correspondent ainsi :

| yomimi | MyAnimeList |
| --- | --- |
| En cours de visionnage / En cours de lecture | Watching / Reading |
| À voir / à lire | Plan to Watch / Plan to Read |
| Terminé | Completed |
| En pause | On-Hold |
| Abandonné | Dropped |
| En revisionnage / En relecture | Watching / Reading, marqué comme rewatching ou rereading |

Les notes sont arrondies sur l'échelle de 1 à 10 de MyAnimeList. Un titre sans note garde la note qu'il a déjà sur MyAnimeList, sauf si yomimi l'avait envoyée et que vous l'avez retirée depuis.

Se connecter ne change rien sur MyAnimeList en soi : seuls les titres que vous modifiez ensuite dans yomimi sont envoyés. Retirer un titre de votre bibliothèque yomimi ne le retire pas de MyAnimeList.

Certains titres existent sur AniList mais pas sur MyAnimeList, comme quelques sorties web récentes. Les changements sur ces titres restent dans yomimi.

## Importer depuis MyAnimeList {#importing-from-myanimelist}

**Importer depuis MyAnimeList** ajoute chaque titre de vos listes d'animés et de mangas MyAnimeList qui n'est pas encore dans yomimi, avec son statut, sa progression et sa note. Les titres déjà dans votre bibliothèque yomimi ne sont pas modifiés.

Si vous êtes aussi connecté à AniList, les titres importés sont envoyés à AniList à la prochaine synchronisation.

## Copier votre bibliothèque vers MyAnimeList {#copying-your-library-to-myanimelist}

**Copier la bibliothèque sur MyAnimeList** envoie chaque titre de votre bibliothèque yomimi à MyAnimeList, et y remplace le statut, la progression et la note par ceux de yomimi. Utilisez-le une fois si vous quittez AniList, ou pour réparer une liste MyAnimeList qui s'est désynchronisée. yomimi vous demande d'abord de confirmer.

## Se déconnecter {#logging-out}

**Se déconnecter** dans la carte MyAnimeList supprime la connexion de cet ordinateur. Votre liste MyAnimeList n'est pas modifiée. Les changements faits entre-temps sont envoyés quand vous vous reconnectez au même compte. Pour retirer complètement l'accès de yomimi, supprimez le client API sur [myanimelist.net/apiconfig](https://myanimelist.net/apiconfig).

## Dépannage {#troubleshooting}

**Se connecter avec MyAnimeList est grisé.** Collez d'abord votre ID client dans le champ **ID client**.

**MyAnimeList affiche une page d'erreur au lieu de la connexion.** Vérifiez que l'**App Redirect URL** du client est exactement `yomimi://mal` et que vous avez copié le client ID, pas le secret.

**« MyAnimeList a refusé la connexion. »** La connexion a expiré ou a été révoquée. Déconnectez-vous dans la carte MyAnimeList et reconnectez-vous.

**Un titre n'arrive jamais sur MyAnimeList.** Il n'a probablement pas d'entrée sur MyAnimeList. Cherchez-le sur MyAnimeList pour vérifier.
