---
title: Accès à distance et OPDS
description: Utilisez yomimi depuis un téléphone, une tablette ou un autre ordinateur, lancez des séances de visionnage, et lisez votre bibliothèque dans des applis OPDS comme KOReader.
---

# Accès à distance et OPDS {#remote-access-and-opds}

L'accès à distance permet aux autres appareils de votre réseau d'utiliser yomimi. Tout continue de tourner sur l'ordinateur où yomimi est installé, qui doit rester allumé. Un autre appareil peut s'en servir de trois façons :

- **Dans un navigateur :** l'interface complète de yomimi, sur un téléphone, une tablette ou un autre ordinateur.
- **Dans une séance de visionnage :** toutes les personnes connectées regardent en même temps que votre lecteur.
- **Dans une appli de lecture :** les applis compatibles OPDS, comme KOReader, listent vos manga, comics et livres locaux, et les téléchargent ou les lisent en streaming.

## L'activer {#turning-it-on}

1. Ouvrez **Paramètres → Accès à distance**.
2. Saisissez un **Mot de passe** d'au moins 6 caractères et cliquez sur **Enregistrer**. Chaque appareil en a besoin pour se connecter.
3. Activez **Autoriser l'accès à distance**.

La carte liste alors les adresses à utiliser sur les autres appareils.

![Paramètres d'accès à distance avec l'adresse pour le navigateur et celle du catalogue OPDS](../../../docs/guides/images/remote-opds.jpg)

Seuls les appareils du même réseau peuvent accéder à yomimi. La première fois, votre pare-feu peut vous demander s'il faut autoriser yomimi ; autorisez-le sur les réseaux privés. Si quelque chose d'autre utilise déjà le port 43210 sur l'ordinateur, choisissez un autre **Port**.

Changer le mot de passe déconnecte tous les appareils. **Déconnecter tous les appareils** fait de même sans le changer ; les applis de lecture qui envoient le mot de passe continuent de fonctionner.

## HTTPS {#https}

Activez **Utiliser HTTPS** pour chiffrer la connexion. yomimi crée son propre certificat pour cela, donc les navigateurs affichent un avertissement la première fois que vous ouvrez l'adresse. Vérifiez que l'**Empreinte du certificat** affichée dans les paramètres correspond à celle que montre votre navigateur dans les détails du certificat, puis continuez. Un nouveau certificat (avec une nouvelle empreinte) est créé quand l'adresse réseau de l'ordinateur change.

Certaines applis de lecture n'acceptent pas ce type de certificat. Laissez HTTPS désactivé si votre appli ne parvient pas à se connecter.

::: warning Restez sur votre propre réseau
L'accès à distance est prévu pour votre réseau domestique. Ne redirigez pas son port sur votre routeur et ne l'exposez pas sur Internet. Sans [HTTPS](#https), la connexion n'est pas chiffrée : n'importe qui sur le même réseau pourrait voir le mot de passe, donc ne l'utilisez pas ainsi sur un Wi-Fi public ou partagé.
:::

## Dans un navigateur {#in-a-browser}

Ouvrez l'une des adresses listées, comme `http://192.168.1.20:43210`, dans n'importe quel navigateur de l'autre appareil et connectez-vous avec le mot de passe. Vous obtenez la même interface que sur l'ordinateur : la navigation, votre bibliothèque, la liseuse et le lecteur fonctionnent, et la progression est enregistrée sur l'ordinateur.

Quelques actions ne fonctionnent que sur l'ordinateur lui-même, comme choisir des dossiers, installer des mises à jour et des extensions, se connecter à des comptes, saisir des clés API, ou modifier les paramètres d'accès à distance, de réseau et de client torrent.

## Séances de visionnage {#watch-parties}

Lancez une séance de visionnage depuis le menu du lecteur. Toutes les personnes connectées à l'accès à distance voient un bouton **Rejoindre** et suivent votre lecture. Les invités ne peuvent pas mettre en pause ni se déplacer dans la vidéo pour tout le monde. Les séances de visionnage fonctionnent uniquement avec le lecteur intégré.

## Catalogue OPDS {#opds-catalog}

[OPDS](https://opds.io) est le standard qu'utilisent les applis de lecture pour parcourir des bibliothèques en ligne. Le catalogue de yomimi liste vos [fichiers locaux](./local-files) et les chapitres que vous avez téléchargés, pour qu'une appli de lecture puisse les télécharger ou en afficher les pages en streaming.

### Contenu du catalogue {#what-s-in-the-catalog}

| Section | Ce qu'elle liste |
| --- | --- |
| Bibliothèque locale | Chaque série de manga, de comics ou de livres de vos dossiers de manga, avec sa couverture AniList quand elle est associée. Ouvrez une série pour voir ses fichiers. |
| Chapitres téléchargés | Les chapitres enregistrés par le téléchargeur de manga. |

Chaque fichier peut être téléchargé tel quel : CBZ, ZIP, EPUB ou PDF. Les fichiers CBZ et ZIP peuvent aussi être lus page par page sans télécharger le fichier entier, dans les applis qui prennent en charge le streaming de pages (OPDS-PSE), comme Chunky, Panels et KOReader.

### L'ajouter à une appli de lecture {#adding-it-to-a-reading-app}

Utilisez l'adresse affichée sous **Catalogue OPDS pour les applis de lecture** : l'adresse de l'accès à distance suivie de `/opds`, comme `http://192.168.1.20:43210/opds`.

Quand l'appli demande des identifiants, utilisez **n'importe quel nom d'utilisateur** et votre **mot de passe d'accès à distance**.

::: details KOReader
1. Ouvrez le menu du haut, puis **Recherche** (la loupe) → **Catalogue OPDS**.
2. Touchez le **+** dans le coin supérieur gauche.
3. Saisissez un nom comme `yomimi`, l'adresse du catalogue, n'importe quel nom d'utilisateur et votre mot de passe d'accès à distance.
4. Touchez **Enregistrer**, puis ouvrez le catalogue. Touchez un fichier pour le télécharger ; pour les fichiers CBZ, KOReader propose aussi **Stream**.
:::

::: details Autres applis
Panels et Chunky sur iPad et iPhone, Moon+ Reader sur Android et la plupart des autres lecteurs de BD et de livres numériques ont une option pour ajouter un catalogue ou un serveur OPDS, souvent appelée **Add server**, **Net library** ou **Online catalogs**. Saisissez l'adresse du catalogue, puis n'importe quel nom d'utilisateur et votre mot de passe d'accès à distance quand ils sont demandés.
:::

### Remarques {#notes}

- Le catalogue ne partage que les fichiers de vos dossiers de bibliothèque et du téléchargeur, jamais rien d'autre sur votre ordinateur.
- Lire dans une appli OPDS ne met pas à jour votre progression dans yomimi.
- Trop de mots de passe erronés à la suite bloquent les connexions depuis cet appareil pendant une minute. Les autres appareils peuvent toujours se connecter.
- Le mot de passe est enregistré sous forme de hachage, pas en clair.

## Dépannage {#troubleshooting}

**L'autre appareil n'arrive pas à se connecter.** Vérifiez que les deux appareils sont sur le même réseau, que l'adresse correspond à celle de la carte et que votre pare-feu autorise yomimi. Les réseaux Wi-Fi invités ou publics isolent souvent les appareils les uns des autres.

**L'appli de lecture indique que la connexion a échoué.** Utilisez le mot de passe d'accès à distance, pas celui d'AniList ou de MyAnimeList. Le nom d'utilisateur peut être n'importe quoi, mais certaines applis refusent qu'il soit vide.

**Une série manque dans le catalogue.** Elle n'est pas encore dans un dossier de manga, ou le dossier n'a pas été analysé. Ouvrez **Fichiers locaux** et cliquez sur **Analyser**.
