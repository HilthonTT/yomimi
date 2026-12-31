---
title: Synchronisation Kitsu
description: Envoyez votre progression, vos statuts et vos notes yomimi vers une liste Kitsu.
---

# Synchronisation Kitsu {#kitsu-sync}

yomimi peut tenir votre liste [Kitsu](https://kitsu.app) à jour. Quand vous changez un statut, une note ou votre progression dans yomimi, le changement est aussi envoyé à Kitsu. Cela fonctionne en plus d'AniList et de MyAnimeList, ou seul.

## Se connecter {#log-in}

1. Ouvrez **Paramètres → AniList** et trouvez la carte **Kitsu**.
2. Saisissez l'e-mail et le mot de passe de votre compte Kitsu, puis cliquez sur **Se connecter avec Kitsu**.

Votre mot de passe est envoyé directement à Kitsu et n'est pas enregistré. yomimi garde le jeton de connexion que Kitsu renvoie, dans le trousseau de votre système, et le renouvelle avant son expiration.

Se connecter ne change encore rien sur Kitsu. Seuls les changements que vous faites ensuite sont envoyés. Pour envoyer toute votre bibliothèque une fois, utilisez **Copier** à côté de **Copier votre bibliothèque vers Kitsu**. Cela remplace ce que Kitsu a pour ces titres, donc yomimi vous demande de confirmer.

## Fonctionnement de la synchronisation {#how-syncing-works}

- Les changements sont envoyés en arrière-plan avec votre synchronisation AniList, selon l'**Intervalle de synchronisation**, et quand vous fermez yomimi. **Synchroniser** les envoie immédiatement.
- La carte indique combien de changements sont encore en attente.
- Les titres sont trouvés sur Kitsu grâce à leur ID AniList, ou leur ID MyAnimeList quand Kitsu ne connaît pas l'ID AniList. Les titres absents de Kitsu sont ignorés.
- Les notes sont converties sur l'échelle de 1 à 10 de Kitsu, par demi-points. Un titre sans note garde celle qu'il a sur Kitsu, sauf si yomimi l'avait envoyée et que vous l'avez retirée depuis. **En revisionnage** et **En relecture** sont envoyés comme **Currently watching** ou **Currently reading**, avec l'indicateur de revisionnage activé.

yomimi ne fait qu'envoyer des changements à Kitsu. Il n'importe pas votre liste Kitsu.

## Se déconnecter {#log-out}

Cliquez sur **Se déconnecter** dans la carte Kitsu. yomimi oublie le jeton. Votre liste Kitsu reste telle quelle. Les changements faits entre-temps sont envoyés quand vous vous reconnectez au même compte.
