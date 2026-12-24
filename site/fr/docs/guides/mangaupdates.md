---
title: Synchronisation MangaUpdates
description: Envoyez votre progression, vos statuts et vos notes de manga yomimi vers vos listes MangaUpdates.
---

# Synchronisation MangaUpdates {#mangaupdates-sync}

yomimi peut tenir vos listes [MangaUpdates](https://www.mangaupdates.com) à jour. Quand vous changez le statut, la note ou la progression d'un manga dans yomimi, le changement est aussi envoyé à MangaUpdates. Cela fonctionne en plus d'AniList et des autres services, ou seul. MangaUpdates ne suit pas les anime, donc les changements sur les anime ne sont pas envoyés.

## Se connecter {#log-in}

1. Ouvrez **Paramètres → AniList** et trouvez la carte **MangaUpdates**.
2. Saisissez votre nom d'utilisateur et votre mot de passe MangaUpdates, puis cliquez sur **Se connecter avec MangaUpdates**.

Votre mot de passe est envoyé directement à MangaUpdates et n'est pas enregistré. yomimi garde le jeton de connexion que MangaUpdates renvoie, dans le trousseau de votre système. Quand il expire, la carte vous demande de vous reconnecter.

Se connecter ne change encore rien sur MangaUpdates. Seuls les changements que vous faites ensuite sont envoyés. Pour envoyer tous vos manga une fois, utilisez **Copier** à côté de **Copier vos manga vers MangaUpdates**. Cela remplace ce que MangaUpdates a pour eux, donc yomimi vous demande de confirmer.

## Fonctionnement de la synchronisation {#how-syncing-works}

- Les changements sont envoyés en arrière-plan avec votre synchronisation AniList, selon l'**Intervalle de synchronisation**, et quand vous fermez yomimi. **Synchroniser** les envoie immédiatement.
- MangaUpdates limite la fréquence des changements de listes : l'envoi prend quelques secondes, et la copie d'une grande bibliothèque plusieurs minutes.
- Les chapitres sont envoyés en nombres entiers. Les volumes ne sont pas envoyés.
- Les notes sont envoyées comme votre note MangaUpdates, de 1 à 10.

| Statut yomimi | Liste MangaUpdates |
| --- | --- |
| En cours de lecture, En relecture | Reading |
| À lire | Wish |
| Terminé | Complete |
| En pause | On Hold |
| Abandonné | Unfinished |

Une série déjà présente dans une de vos propres listes du même type y reste.

yomimi ne fait qu'envoyer des changements à MangaUpdates. Il n'importe pas vos listes.

## Manga introuvables {#manga-that-arent-found}

yomimi trouve chaque manga sur MangaUpdates grâce à son titre, son type et son année, et n'accepte qu'un titre exact. Ceux dont il n'est pas sûr sont listés dans la carte. Cliquez sur **Chercher**, ouvrez la bonne série, puis collez son adresse et cliquez sur **Associer**.

## Se déconnecter {#log-out}

Cliquez sur **Se déconnecter** dans la carte MangaUpdates. yomimi oublie le jeton. Vos listes restent telles quelles. Les changements faits entre-temps sont envoyés quand vous vous reconnectez au même compte.
