---
title: Ligne de commande
description: Suivez des mangas, téléchargez les nouveaux chapitres et envoyez-les vers un Kindle avec yomimi-cli, sur un ordinateur ou un serveur.
---

# Ligne de commande {#command-line}

`yomimi-cli` cherche, suit et télécharge des mangas sans l'application de bureau. Sur un ordinateur où l'application est installée, les deux partagent la bibliothèque, les paramètres, les extensions et la file de téléchargement.

## Installation {#install}

Avec [Rust](https://rustup.rs) installé :

```sh
cargo install --locked --git https://github.com/HilthonTT/yomimi yomimi-cli
```

Vous pouvez aussi utiliser l'[image Docker](./docker#command-line-only). Lancez `yomimi-cli` seul pour un menu, ou `yomimi-cli help` pour toutes les commandes. Les messages sont en anglais.

## Suivre un titre {#follow-a-title}

```sh
yomimi-cli search "titre"                      # choisissez un résultat à suivre
yomimi-cli add https://mangadex.org/title/…    # ou utilisez son lien
yomimi-cli list
```

À partir de là, les chapitres qui sortent comptent comme nouveaux. Pour commencer plus tôt, ajoutez `--from 20` ou `--all`. Les titres suivis sont aussi des [favoris](./downloads#bookmarks) dans l'application.

Les commandes qui demandent un titre acceptent son nom, une partie du nom, ou son numéro dans `list` entre guillemets, comme `"#2"`.

## Télécharger {#download}

```sh
yomimi-cli check                    # liste les nouveaux chapitres et demande
yomimi-cli check --download         # les télécharge sans demander
yomimi-cli check --dry-run          # les liste seulement
yomimi-cli download "titre" --chapters 1-10 --format epub
yomimi-cli failed                   # ce qui a échoué ; `failed retry` réessaie
```

`check --download` laisse de côté les titres suivis avec `--manual` et les favoris créés dans l'application, sauf si vous les nommez. Pour les inclure : `yomimi-cli edit "titre" --auto`.

Si l'application de bureau est ouverte, c'est elle qui télécharge.

## Sources de secours {#backup-sources}

Donnez une deuxième source à un titre, pour les chapitres en retard ou qui échouent sur la première :

```sh
yomimi-cli edit "titre" --backup https://… --backup-days 2
```

Un chapitre présent seulement sur la source de secours est téléchargé une fois ce nombre de jours laissé à la source principale. Un chapitre qui échoue sur la source principale est aussitôt essayé sur l'autre. Les chapitres sont associés par leur numéro.

## Vérifier régulièrement {#check-on-a-schedule}

`yomimi-cli watch --every 6h` reste ouvert et télécharge les nouveaux chapitres. Avec cron ou un autre planificateur, lancez plutôt `yomimi-cli check --download`.

## Sources {#sources}

MangaDex est intégré. Les autres sites passent par des [extensions](./extensions) que vous installez vous-même :

```sh
yomimi-cli sources
yomimi-cli sources install ma-source.lua       # ou un lien
yomimi-cli config set extension_repo https://…/index.json
yomimi-cli sources repo                        # puis `sources install <id>`
```

## Paramètres {#settings}

`yomimi-cli config list` affiche les paramètres utiles ici, et `yomimi-cli config set downloads.format epub` en change un. Fermez d'abord l'application de bureau.

Pour l'[envoi vers Kindle](./downloads#send-to-kindle), réglez `kindle.to`, `kindle.from` et `kindle.enabled`, lancez `yomimi-cli kindle password`, puis `yomimi-cli kindle test`. Sur un serveur, le mot de passe peut venir de la variable d'environnement `YOMIMI_SMTP_PASSWORD`.

## Dans des scripts {#in-scripts}

`search`, `list`, `chapters` et `sources list` acceptent `--json`. Sans terminal, rien n'est demandé.

| Code de sortie | Signification |
| --- | --- |
| 0 | Tout a fonctionné |
| 1 | La commande a échoué |
| 2 | La commande est mal écrite |
| 3 | Des titres, sources ou chapitres ont échoué |
| 130 | Arrêt demandé |

`yomimi-cli completion bash` affiche un script qui complète les commandes ; `zsh`, `fish`, `powershell` et `elvish` fonctionnent aussi.
