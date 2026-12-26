---
title: Docker
description: Faites tourner yomimi sur un serveur ou un NAS avec Docker et utilisez-le depuis n'importe quel navigateur, ou seulement la ligne de commande.
---

# Docker {#docker}

L'image Docker fait tourner yomimi sur un serveur ou un NAS, et vous l'utilisez depuis un navigateur grâce à l'[accès à distance](./remote). Une image bien plus petite contient [seulement la ligne de commande](#command-line-only). Les deux sont faites pour les processeurs x86-64.

## Démarrer {#start-it}

1. Enregistrez [compose.yaml](https://github.com/HilthonTT/yomimi/blob/main/compose.yaml) dans un nouveau dossier et retirez ses lignes `build`.
2. À côté, créez un fichier `.env` avec un mot de passe d'au moins 6 caractères :

   ```sh
   YOMIMI_REMOTE_PASSWORD=choisissez-un-mot-de-passe
   ```

3. Lancez `docker compose up -d`, puis ouvrez `http://<serveur>:43210` et connectez-vous.

Pour ajouter vos mangas et animés, décommentez les lignes `/manga` et `/anime` et indiquez vos dossiers.

::: warning Restez sur votre propre réseau
L'accès à distance est prévu pour un réseau domestique. N'exposez pas le port 43210 sur Internet.
:::

## La fenêtre de l'application {#the-desktop-window}

Se connecter à des comptes, installer des extensions et changer de dossiers [ne fonctionne que dans l'application de bureau](./remote#in-a-browser). Avec `YOMIMI_DESKTOP=1`, déjà présent dans le fichier compose, sa fenêtre est à l'adresse `http://localhost:6080/vnc.html` sur le serveur lui-même. Elle demande le même mot de passe, mais ne vérifie que les 8 premiers caractères.

Cette connexion n'est pas chiffrée, donc le fichier compose la réserve au serveur. Depuis un autre ordinateur, passez par un tunnel SSH puis ouvrez la même adresse :

```sh
ssh -L 6080:localhost:6080 utilisateur@serveur
```

Le conteneur n'a pas de navigateur web. Pour vous connecter à AniList, ouvrez sa page de connexion sur votre ordinateur et collez le jeton dans **Jeton d'accès**, comme décrit dans [Connecter AniList](../getting-started#connect-anilist). Le presse-papiers se trouve dans le panneau au bord gauche de la fenêtre.

## Options {#options}

| Variable | Rôle |
| --- | --- |
| `YOMIMI_REMOTE_PASSWORD` | Le mot de passe pour le navigateur. Obligatoire. Il remplace celui choisi dans l'application à chaque démarrage. |
| `YOMIMI_REMOTE_PASSWORD_FILE` | Un fichier contenant le mot de passe, pour les secrets Docker |
| `YOMIMI_DESKTOP` | `1` pour afficher la fenêtre de l'application sur le port 6080 |
| `PUID`, `PGID` | L'utilisateur et le groupe propriétaires des fichiers, 1000 par défaut |
| `TZ` | Le fuseau horaire, comme `Europe/Brussels` |
| `YOMIMI_SMTP_PASSWORD` | Le mot de passe e-mail pour l'[envoi vers Kindle](./downloads#send-to-kindle) |

| Dossier | Contenu |
| --- | --- |
| `/config` | Bibliothèque, paramètres, extensions et cache |
| `/downloads` | Tout ce que yomimi télécharge |
| `/manga`, `/anime` | Vos propres fichiers, éventuellement en lecture seule |

Les comptes et mots de passe sont gardés dans des fichiers privés dans `/config`, car un conteneur n'a pas de trousseau. Toute personne qui peut lire ce dossier peut les utiliser.

## Mettre à jour {#update}

```sh
docker compose pull
docker compose up -d
```

Les mises à jour depuis l'application ne fonctionnent pas dans un conteneur.

## Seulement la ligne de commande {#command-line-only}

L'image `cli` contient seulement [`yomimi-cli`](./cli), avec sa propre bibliothèque. Avec le même fichier compose :

```sh
docker compose run --rm cli search "titre"
docker compose --profile cli up -d cli      # vérifie toutes les 6 heures
```

Elle tourne avec l'utilisateur 1000 : les dossiers utilisés à la place des volumes doivent lui être accessibles en écriture.

L'image de l'application contient aussi la commande, pour la bibliothèque de ce conteneur :

```sh
docker compose exec -u 1000 yomimi yomimi-cli list
```

## Construire l'image {#build-it-yourself}

```sh
git clone https://github.com/HilthonTT/yomimi
cd yomimi
docker build -t yomimi .
docker build -t yomimi-cli --target cli .
```
