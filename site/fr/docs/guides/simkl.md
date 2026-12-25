---
title: Synchronisation Simkl
description: Envoyez les statuts, les épisodes vus et les notes de vos animés yomimi vers une liste Simkl.
---

# Synchronisation Simkl {#simkl-sync}

yomimi peut tenir votre liste d'animés [Simkl](https://simkl.com) à jour. Quand vous changez le statut, la note ou la progression d'un animé dans yomimi, le changement est aussi envoyé à Simkl. Cela fonctionne en plus d'AniList, de MyAnimeList et de Kitsu, ou seul. Simkl ne suit pas les mangas, donc les changements sur les mangas ne sont pas envoyés.

## Créer une application Simkl {#set-up-a-simkl-app}

Simkl n'accepte que les applications enregistrées par leur propriétaire : yomimi a donc besoin d'un ID client de votre part, comme pour MyAnimeList. Les versions qui en incluent un passent cette étape.

1. Ouvrez les [paramètres développeur de Simkl](https://simkl.com/settings/developer/) et créez une application.
2. Enregistrez-la pour **AUTH V2**. Les applications enregistrées pour l'ancien AUTH V1 ne peuvent pas se connecter depuis yomimi.
3. Copiez l'**ID client** de l'application.
4. Ouvrez **Paramètres → AniList**, trouvez la carte **Simkl** et collez l'ID dans le champ **ID client**.

yomimi n'a jamais besoin du secret client de l'application.

## Se connecter {#log-in}

1. Cliquez sur **Se connecter avec Simkl** dans la carte Simkl.
2. yomimi affiche un code comme `BDWP-HQPK` et ouvre la page de Simkl dans votre navigateur, en général avec le code déjà rempli. Si la page ne s'ouvre pas, cliquez sur **Ouvrir Simkl**.
3. Sur Simkl, autorisez yomimi et laissez-le modifier votre liste. La carte affiche votre compte quelques secondes plus tard.

Le code est valable 15 minutes. **Annuler** arrête l'attente. Si vous n'autorisez yomimi qu'à lire votre liste, la connexion est refusée, car yomimi ne pourrait rien envoyer.

yomimi garde le jeton de connexion dans le trousseau de votre système et le renouvelle avant son expiration. Une connexion reste valable tant que yomimi synchronise au moins une fois tous les six mois.

Se connecter ne change encore rien sur Simkl. Seuls les changements que vous faites ensuite sont envoyés. Pour envoyer tous vos animés une fois, utilisez **Copier** à côté de **Copier vos anime vers Simkl**. Cela remplace ce que Simkl a pour ces titres, donc yomimi vous demande de confirmer.

## Fonctionnement de la synchronisation {#how-syncing-works}

- Les changements sont envoyés en arrière-plan avec votre synchronisation AniList, selon l'**Intervalle de synchronisation**, et quand vous fermez yomimi. **Synchroniser** les envoie immédiatement.
- La carte indique combien d'animés sont encore en attente.
- Les titres sont trouvés sur Simkl grâce à leur ID AniList et leur ID MyAnimeList. Les titres absents de Simkl sont ignorés.
- La progression est envoyée sous forme d'épisodes vus : passer de l'épisode 3 au 5 marque les épisodes 4 et 5. Baisser la progression retire les épisodes suivants. La première fois que vous modifiez un animé que vous aviez avant de vous connecter, tous les épisodes vus sont marqués. Revoir un animé ne retire pas les marques sur Simkl.
- Les notes sont arrondies sur l'échelle de 1 à 10 de Simkl. Effacer une note retire la note sur Simkl. **En revisionnage** est envoyé comme **Watching**, et **En pause** comme **On hold**.
- Simkl accepte environ une demande de modification par seconde, donc yomimi envoie les changements par lots de 100 animés au plus.

yomimi ne fait qu'envoyer des changements à Simkl. Il n'importe pas votre liste Simkl.

## Se déconnecter {#log-out}

Cliquez sur **Se déconnecter** dans la carte Simkl. yomimi oublie le jeton. Votre liste Simkl reste telle quelle. Les changements faits entre-temps sont envoyés quand vous vous reconnectez au même compte. Pour retirer complètement l'accès de yomimi, révoquez-le dans les applications connectées de Simkl.
