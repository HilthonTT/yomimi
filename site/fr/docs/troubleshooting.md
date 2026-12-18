---
title: Dépannage
description: Solutions aux problèmes courants lors de l'installation de yomimi, de la connexion à AniList, de l'utilisation des extensions, de la lecture vidéo et de la lecture.
---

# Dépannage {#troubleshooting}

Trouvez votre problème ci-dessous. S'il n'y figure pas, consultez la [FAQ](./faq) ou [ouvrez une issue](https://github.com/HilthonTT/yomimi/issues) en indiquant votre système, la version de yomimi et les étapes pour reproduire le problème. Les [journaux](#getting-logs) aident beaucoup.

## Installation et démarrage {#installing-and-starting}

### Windows affiche « Windows a protégé votre ordinateur » {#windows-says-windows-protected-your-pc}

Les builds ne sont pas encore signés, donc Microsoft Defender SmartScreen ne les reconnaît pas. Cliquez sur **Informations complémentaires**, puis sur **Exécuter quand même**.

### macOS indique que yomimi ne peut pas être ouvert {#macos-says-yomimi-can-t-be-opened}

L'application n'est pas notarisée par Apple. Après la première tentative d'ouverture, allez dans **Réglages Système → Confidentialité et sécurité**, trouvez le message concernant yomimi et cliquez sur **Ouvrir quand même**.

Si macOS indique que l'application **est endommagée et ne peut pas être ouverte**, le téléchargement est en quarantaine. Retirez l'attribut et ouvrez-la à nouveau :

```sh
xattr -dr com.apple.quarantine /Applications/yomimi.app
```

### L'AppImage ne démarre pas {#the-appimage-doesn-t-start}

- Vérifiez qu'elle est exécutable : `chmod +x yomimi-linux-x86_64.AppImage`.
- Les AppImages ont besoin de FUSE 2. Si vous voyez une erreur à propos de `libfuse.so.2`, installez-le : `sudo apt install libfuse2` sur Ubuntu 22.04 et Debian, ou `libfuse2t64` sur Ubuntu 24.04 et ultérieur.
- Ou installez plutôt le paquet `.deb` ou `.rpm`.

### La fenêtre est vide ou clignote sous Linux {#the-window-is-blank-or-flickers-on-linux}

C'est généralement un problème entre WebKitGTK et le pilote graphique. Lancez yomimi depuis un terminal avec ces variables définies :

```sh
WEBKIT_DISABLE_DMABUF_RENDERER=1 WEBKIT_DISABLE_COMPOSITING_MODE=1 yomimi
```

yomimi les définit déjà, en plus du rendu logiciel, quand il tourne sous WSL.

## AniList {#anilist}

### « Se connecter avec AniList » est grisé {#log-in-with-anilist-is-greyed-out}

yomimi a d'abord besoin d'un ID client d'API AniList. Créez un client sur [anilist.co/settings/developer](https://anilist.co/settings/developer) avec l'URL de redirection `yomimi://auth`, puis collez son ID dans **Paramètres → AniList → Client API**. Voir [Connecter AniList](./getting-started#connect-anilist).

### Le navigateur ne revient pas à yomimi après la connexion {#the-browser-doesn-t-return-to-yomimi-after-logging-in}

Le lien `yomimi://` n'est peut-être pas enregistré sur votre système, ou le navigateur l'a bloqué. Copiez le jeton d'accès, ou l'adresse complète sur laquelle le navigateur a abouti, et collez-le dans le champ **Jeton d'accès** de **Paramètres → AniList**, puis cliquez sur **Enregistrer**.

Si AniList affiche plutôt une erreur à propos de la redirection, vérifiez que l'URL de redirection du client est exactement `yomimi://auth`.

### Mes changements n'apparaissent pas sur AniList {#my-changes-don-t-show-up-on-anilist}

- **Paramètres → AniList** indique combien de changements sont en attente. Cliquez sur **Synchroniser** pour les envoyer immédiatement.
- Les titres dont les changements n'ont pas été envoyés affichent **● pas encore synchronisé** sur leur page de détails.
- Les changements faits hors ligne, ou avec le **Mode hors ligne** activé, sont envoyés à la prochaine synchronisation une fois de nouveau en ligne.

## Extensions et sources {#extensions-and-sources}

### Le menu Source est vide {#the-source-menu-is-empty}

Aucune extension activée de ce type n'est installée. Les extensions de mangas n'apparaissent que sur les mangas, et les extensions d'animés sur les animés. Vérifiez **Paramètres → Extensions** et assurez-vous que l'interrupteur de l'extension est activé.

### Une extension affiche une erreur {#an-extension-shows-an-error}

L'erreur sous l'extension dans **Paramètres → Extensions** vient du script. Si vous l'avez écrit, corrigez le fichier et cliquez sur le bouton de rechargement. Si vous l'avez installée, contactez la personne qui la publie, ou installez une version mise à jour. Les erreurs pendant une recherche ou une recherche de flux s'affichent sous forme de messages dans l'application.

### « Aucun résultat sur cette source » {#no-results-on-this-source}

L'extension n'a pas trouvé le titre. La correspondance est peut-être mauvaise : utilisez **Changer de correspondance** sur la page de détails et choisissez un autre résultat.

### Le dépôt ne se charge pas {#the-repository-doesn-t-load}

- L'URL doit pointer vers le fichier `index.json` lui-même, pas vers un dossier ou une page web qui le présente.
- Vérifiez que l'adresse s'ouvre dans un navigateur.
- Si le site est bloqué sur votre réseau, essayez **Paramètres → Données → Réseau → DNS-over-HTTPS**, puis redémarrez yomimi.

## Lecture vidéo {#playback}

### « Recherche de flux… » se termine sans aucun flux {#finding-streams-ends-with-no-streams}

L'extension n'a rien renvoyé pour cet épisode. Essayez une autre source, ou consultez l'erreur de l'extension dans **Paramètres → Extensions**.

### Un torrent reste sur « Chargement… » {#a-torrent-stays-on-loading}

Un torrent ne peut démarrer que s'il y a des pairs qui le partagent. Choisissez un résultat avec plus de seeders, ou patientez un peu. Suivez sa progression sur la page **Téléchargements**.

### « La lecture a échoué. Le flux n'est peut-être pas encore prêt » {#playback-failed-the-stream-may-not-be-ready-yet}

Le lecteur a essayé de lire une partie du fichier qui n'est pas encore disponible. Déplacez-vous un peu dans la vidéo, ou fermez le lecteur et relancez l'épisode.

### La vidéo ne se lit pas sous Linux {#video-doesn-t-play-on-linux}

WebKitGTK utilise GStreamer pour décoder la vidéo. Si vous avez installé le `.rpm`, ou compilé yomimi vous-même, installez les plugins GStreamer good, bad et libav de votre distribution. Le `.deb` les installe, et l'AppImage les embarque.

### La lecture saccade pendant « Conversion de la vidéo pour la lecture » {#playback-stutters-while-converting-video-for-playback}

La vidéo utilise un format que la webview ne sait pas lire, donc yomimi la convertit à la volée. Allez dans **Paramètres → Lecture vidéo → Encodeur vidéo** et cliquez sur **Détecter** pour que yomimi trouve un encodeur matériel. **Paramètres → À propos → Chemins** indique l'encodeur utilisé. Sans encodeur matériel, la conversion s'effectue sur le processeur. Voir [Conversion vidéo](./guides/watching#video-conversion).

### Il manque les sous-titres {#subtitles-are-missing}

Ouvrez le menu **Sous-titres** dans le lecteur : le fichier a peut-être plusieurs pistes, ou les sous-titres sont désactivés. Si la version n'a pas de sous-titres, utilisez **Charger un fichier…** pour ajouter un fichier `.ass`, `.ssa`, `.srt` ou `.vtt`.

### yomimi n'arrête pas d'envoyer des données {#yomimi-keeps-uploading}

C'est le partage, activé par défaut tant que des torrents sont actifs. Désactivez **Partager après le téléchargement** ou définissez une **Limite d'envoi** dans **Paramètres → Lecture vidéo → Torrents**. Voir [Partage](./guides/watching#seeding).

## Lecture {#reading}

### « Ce chapitre n'est pas téléchargé et le mode hors ligne est activé » {#this-chapter-isn-t-downloaded-and-offline-mode-is-on}

**Paramètres → Données → Mode hors ligne** limite yomimi aux chapitres téléchargés et aux fichiers locaux. Désactivez-le pour lire en ligne.

### Les pages se chargent lentement {#pages-load-slowly}

Les pages sont mises en cache sur le disque après la première lecture. Vérifiez que **Paramètres → Données → Cache des pages** est assez grand, et téléchargez les chapitres que vous comptez relire. Voir [Téléchargements et stockage](./guides/downloads).

## Stockage {#storage}

### yomimi utilise beaucoup d'espace disque {#yomimi-uses-a-lot-of-disk-space}

Ouvrez **Paramètres → Données → Stockage** pour voir ce qui occupe l'espace. Videz le cache des pages, supprimez les chapitres enregistrés série par série, et désactivez **Garder les fichiers après visionnage** pour que les torrents soient supprimés une fois l'épisode terminé.

## Obtenir les journaux {#getting-logs}

Ouvrez **Paramètres → À propos** et cliquez sur **Ouvrir les journaux**. Le dossier contient un fichier par jour pour les 7 derniers jours, nommé par exemple `yomimi.2026-12-18.log` ; joignez le plus récent à votre signalement. Il contient aussi les messages des extensions.

yomimi masque les clés API et les jetons qu'il reconnaît, mais parcourez rapidement le fichier avant de le publier : il peut contenir des titres, des noms de fichiers et des adresses de sites.

Pour plus de détails, lancez yomimi depuis un terminal avec `RUST_LOG=debug`, par exemple `RUST_LOG=debug yomimi`. Le journal s'y affiche aussi, sauf sous Windows.
