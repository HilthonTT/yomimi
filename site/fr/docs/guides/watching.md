---
title: Regarder des anime
description: Streams, torrents, partage, sous-titres, pistes audio, conversion vidéo, saut des génériques et autres fonctions du lecteur.
---

# Regarder des anime {#watching-anime}

yomimi lit les torrents pendant leur téléchargement, les liens vidéo directs et les fichiers présents sur votre disque. Cette page explique comment trouver un stream, comment fonctionne le lecteur intégré et ce qui se passe en coulisses.

Pour trouver des streams, il vous faut un site de torrents (voir [Sites de torrents](#torrent-sites)), une extension anime (voir [Extensions](./extensions)) ou des fichiers vidéo dans un [dossier local](./local-files).

## Trouver un stream {#finding-a-stream}

1. Ouvrez la page de détails d'un anime et choisissez une source dans le menu **Source**.
2. Cliquez sur un épisode. yomimi cherche dans vos sites de torrents et interroge vos extensions pour cet épisode, puis affiche ce qu'il a trouvé : liens magnet, fichiers `.torrent` ou liens directs, avec les seeders, la taille et la résolution quand la source les fournit.
3. Cliquez sur **Lire la meilleure version** pour lancer le premier résultat, ou sur **Lire** à côté de n'importe quel résultat.

![Ouverture d'un épisode, recherche de streams et lecture de la meilleure version](/media/screenshots/howto-watch-fr.gif)

Les résultats sont classés dans cet ordre :

1. Les versions sans seeders passent en dernier.
2. Les versions dans votre **Résolution préférée** (1080p par défaut) passent en premier.
3. Les versions de vos **Groupes préférés** passent avant celles des autres groupes.
4. Les épisodes seuls passent avant les packs qui contiennent une saison entière.
5. Plus il y a de seeders, mieux la version est classée.

Les versions de vos **Groupes évités** sont masquées. La lecture automatique et les téléchargements automatiques utilisent le même classement. À côté de chaque résultat, vous pouvez aussi :

- **Télécharger** la version sans la lire, pour la regarder plus tard.
- **Envoyer à** votre client torrent, si vous en avez configuré un (voir [Clients torrent](#torrent-clients-and-debrid)).
- **Télécharger avec** votre service debrid, si vous en avez configuré un.

Si l'épisode se trouve dans votre [bibliothèque locale](./local-files), vous pouvez lire le fichier depuis le disque à la place. **Fichier local** lit n'importe quel fichier vidéo que vous choisissez.

Si TorBox ou Premiumize est configuré comme [service debrid](#torrent-clients-and-debrid), les résultats que le service possède déjà sont marqués **En cache**. Ils démarrent tout de suite, sans attendre que le service les télécharge.

### Épisodes filler {#filler}

Les épisodes que MyAnimeList marque comme filler ou récapitulatif portent une étiquette **Filler** ou **Récap** dans la liste des épisodes. Activez **Paramètres → Lecture vidéo → Passer les épisodes filler** et **Épisode suivant** saute les fillers, avec un court message indiquant combien d'épisodes ont été sautés.

## Sites de torrents {#torrent-sites}

yomimi peut chercher lui-même sur des sites de torrents, vous n'avez donc pas besoin d'extension pour regarder. Il n'inclut aucun site. Ajoutez les sites que vous avez le droit d'utiliser dans **Paramètres → Lecture vidéo → Sites de torrents** :

1. Choisissez le type de flux que fournit le site : **Nyaa-style** ou **Tokyo Toshokan-style**.
2. Collez l'adresse du site, par exemple `https://example.org`, et cliquez sur **Ajouter**.
3. Cliquez sur **Tester** pour vérifier que yomimi arrive à lire le flux du site.

yomimi cherche sur chaque site activé, avec le titre en romaji et en anglais, avec et sans le numéro d'épisode. Il garde ensuite les versions de cet épisode, ainsi que les packs qui le contiennent. Les résultats de chaque site sont listés sous son nom.

## Torrents {#torrents}

Quand vous lisez un torrent, yomimi le télécharge dans l'application et lance la lecture dès qu'une partie suffisante du fichier est arrivée. Pour les packs qui contiennent une saison entière, yomimi choisit le fichier de votre épisode d'après les noms de fichiers.

Les torrents et leur progression sont listés dans la page **Téléchargements**, sous **Torrents**.

### Partage {#seeding}

Tant qu'un torrent est actif et que le partage est activé, yomimi envoie aux autres pairs les morceaux que vous avez. Le partage est **activé par défaut** et n'a lieu que lorsque yomimi est ouvert. La page Téléchargements indique quand il est actif.

Modifiez ce comportement dans **Paramètres → Lecture vidéo → Torrents** :

- **Partager après le téléchargement :** désactivez-le pour arrêter l'envoi une fois un téléchargement terminé.
- **Limite d'envoi** et **Limite de téléchargement :** en Ko/s. Laissez vide pour ne pas limiter.
- **Garder les fichiers après visionnage :** activé par défaut. Désactivez-le pour supprimer les fichiers d'un torrent une fois que vous avez regardé au moins 85 % de l'épisode. Un torrent de plusieurs épisodes est supprimé quand vous avez regardé tous ceux que vous y avez choisis.
- **Dossier de téléchargement :** l'endroit où les torrents sont enregistrés. Le nouveau dossier est utilisé après un redémarrage.

Les règles sur le droit d'auteur et le partage de fichiers varient selon les pays. Lisez l'[avertissement](../disclaimer).

## Liens directs {#direct-links}

Les extensions peuvent aussi renvoyer de simples liens vidéo HTTP. Ils se lisent immédiatement, avec les en-têtes que demande l'extension.

## Le lecteur {#the-player}

![Le lecteur avec ses commandes affichées](/media/screenshots/player.png)

Bougez la souris pour afficher les commandes. Cliquez sur la vidéo pour la lire ou la mettre en pause, et double-cliquez dessus pour passer en plein écran ou en sortir.

Votre position est enregistrée toutes les quelques secondes, et l'épisode reprend à cet endroit la fois suivante. Un épisode compte comme vu, et votre progression avance, dès que vous en avez regardé 85 %.

### Sous-titres et audio {#subtitles-and-audio}

- Le menu **Sous-titres** liste les pistes de sous-titres du fichier, **Désactivés**, et **Charger un fichier…** pour ajouter votre propre fichier `.ass`, `.ssa`, `.srt` ou `.vtt`. Appuyez sur <kbd>S</kbd> pour passer d'une piste à l'autre.
- **Décalage**, dans le même menu, avance ou retarde les sous-titres par pas de 0,1 seconde, pour les sous-titres qui ne sont pas calés sur la vidéo. <kbd>Z</kbd> et <kbd>X</kbd> font la même chose au clavier. Cliquez sur la valeur pour la remettre à zéro.
- **Seconds sous-titres…** affiche une autre piste en même temps, en haut de la vidéo, par exemple le japonais en bas et l'anglais en haut. C'est du texte simple, sans le style de la piste ni les traductions de panneaux. Elle a son propre décalage. yomimi garde les deux pistes pour les épisodes suivants quand ils ont les mêmes langues, jusqu'à ce que vous quittiez le lecteur. Pour avoir un fichier comme piste principale, chargez-le, puis choisissez l'autre piste ici.
- Les sous-titres ASS et SSA sont affichés avec leur style d'origine et les polices intégrées à la vidéo, grâce à JASSUB.
- Le menu **Audio** permet de changer de piste audio dans le fichier, par exemple entre le japonais et l'anglais.

![Changement de piste de sous-titres, du décalage des sous-titres et de la vitesse de lecture](/media/screenshots/howto-player-fr.gif)

### Sous-titres japonais avec Jimaku {#jimaku}

[Jimaku](https://jimaku.cc) rassemble des sous-titres japonais pour les anime. Pour y chercher depuis le lecteur :

1. Créez un compte gratuit sur jimaku.cc et copiez la clé API depuis la page de votre compte.
2. Collez-la dans **Paramètres → Lecture vidéo → Jimaku** et cliquez sur **Enregistrer**.
3. Dans le lecteur, ouvrez le menu **Sous-titres** et choisissez **Chercher sur Jimaku…**. yomimi liste les fichiers de sous-titres de cet épisode. Cliquez sur l'un d'eux pour le charger.

### Vitesse, captures d'écran et image dans l'image {#speed-screenshots-and-picture-in-picture}

- Le bouton de vitesse (**1×**) règle la vitesse de lecture de 0,25× à 2×. <kbd>&lt;</kbd> et <kbd>&gt;</kbd> passent d'une vitesse à l'autre.
- Le bouton appareil photo, ou <kbd>C</kbd>, enregistre l'image en cours au format PNG dans le dossier **Screenshots** de votre dossier de téléchargement.
- Le bouton image dans l'image, ou <kbd>P</kbd>, continue la lecture dans une petite fenêtre au-dessus des autres applications. Il n'apparaît que si votre système le permet.

Le volume est retenu d'un épisode à l'autre, et la vitesse aussi jusqu'à la fermeture de yomimi.

### Répéter un passage {#repeat}

Pour revoir un moment en boucle, appuyez sur <kbd>R</kbd> au début du passage, puis de nouveau sur <kbd>R</kbd> à la fin. Les temps s'affichent à côté du bouton de vitesse. Cliquez dessus, ou appuyez encore une fois sur <kbd>R</kbd>, pour continuer la lecture.

<kbd>,</kbd> et <kbd>.</kbd> reculent ou avancent d'une image. Les vidéos converties par yomimi ne peuvent avancer image par image que là où elles sont déjà chargées.

### Amélioration de l'image {#upscaling}

Le bouton aux étincelles, ou <kbd>U</kbd>, affine les traits et agrandit la vidéo à la taille de votre écran avec [Anime4K](https://github.com/bloc97/Anime4K), des shaders conçus pour les animes. C'est surtout utile pour les épisodes en 480p et 720p sur un écran plus grand. Quand la vidéo est déjà à peu près aussi grande que le lecteur, les traits sont seulement affinés.

- **Légère**, **Moyenne** et **Forte** utilisent des réseaux de neurones de plus en plus grands. Si la vidéo saccade, choisissez plus léger.
- Le calcul se fait sur votre carte graphique, qui consomme donc davantage. Il s'arrête quand la vidéo est en pause.
- Le choix est gardé sur cet appareil pour les épisodes suivants. Si c'est trop lent, ou si la carte graphique ne peut pas l'exécuter, yomimi le signale, désactive l'amélioration et lit la vidéo normalement.
- Sous WSL, yomimi affiche l'image sans la carte graphique : l'amélioration y est donc généralement trop lente.
- L'image dans l'image, les captures d'écran et les lecteurs externes montrent la vidéo d'origine.
- Les couleurs peuvent paraître un peu plus saturées dans les vidéos en définition standard.

### Manette {#gamepad}

Une manette connectée contrôle le lecteur : **A** ou **Start** lit et met en pause, **B** revient en arrière, **X** change de sous-titres, **Y** passe en plein écran ou en sort, les gâchettes hautes avancent ou reculent de 30 secondes, la croix directionnelle avance ou recule de 5 secondes et règle le volume, et la gâchette droite lance l'épisode suivant.

### Passer l'intro et le générique de fin {#skip-intro-and-outro}

Quand [AniSkip](https://aniskip.com) a les horodatages d'un épisode, un bouton **Passer l'intro** ou **Passer le générique** apparaît pendant l'ouverture ou la fin. Activez **Paramètres → Lecture vidéo → Passer les intros automatiquement** pour sauter les ouvertures sans cliquer.

### Épisode suivant {#next-episode}

Appuyez sur <kbd>N</kbd> ou cliquez sur **Épisode suivant** pour continuer. Avec **Paramètres → Lecture vidéo → Lire automatiquement l'épisode suivant** activé (par défaut), l'épisode suivant démarre à la fin de l'épisode en cours.

### Minuterie de sommeil {#sleep-timer}

Le bouton en forme de lune met la lecture en pause pour vous, pour ne pas vous réveiller trois épisodes plus tard. Choisissez **Fin de cet épisode**, ou 15, 30, 45, 60 ou 90 minutes. <kbd>T</kbd> passe par les mêmes choix.

- Pendant que la minuterie tourne, le bouton affiche le temps restant, ou **Fin**.
- La minuterie continue sur l'épisode suivant et s'arrête quand vous quittez le lecteur.
- Avec **Fin de cet épisode**, l'épisode suivant ne démarre pas, même avec la lecture automatique.
- Quand la minuterie arrête la lecture, **Continuer à regarder** la reprend, ou lance l'épisode suivant.

## Conversion vidéo {#video-conversion}

La webview du système ne sait pas lire tous les formats vidéo. HEVC (H.265) et H.264 10 bits en sont des exemples courants dans les versions d'anime. yomimi analyse chaque vidéo avec ffprobe et, quand la webview ne peut pas la décoder, la convertit à la volée avec un ffmpeg fourni. Pendant le démarrage, le lecteur affiche **Conversion de la vidéo pour la lecture** et l'encodeur utilisé.

yomimi essaie les encodeurs dans cet ordre et utilise le premier qui fonctionne : VideoToolbox (macOS), NVENC (NVIDIA), Quick Sync (Intel), AMF (AMD, Windows), VA-API (Linux), puis les encodeurs logiciels libx264 ou OpenH264. L'encodage logiciel fonctionne partout mais utilise davantage le processeur.

**Paramètres → Lecture vidéo → Encodeur vidéo → Détecter** vérifie quel encodeur fonctionne sur votre ordinateur. **Paramètres → À propos → Chemins** affiche le ffmpeg utilisé et l'encodeur détecté.

## Lire sur une TV {#casting}

Le bouton de diffusion du lecteur lit l'épisode sur un Chromecast, une Google TV ou une TV avec Google Cast intégré. Choisissez la TV dans la liste. La lecture continue là où vous en êtes, avec le même son et les mêmes sous-titres, et le lecteur devient une télécommande : pause, avance, volume, sous-titres, son et épisode suivant.

- La TV et l'ordinateur doivent être sur le même réseau, et yomimi doit rester ouvert, car c'est lui qui envoie la vidéo à la TV. Vous pouvez utiliser le reste de yomimi pendant ce temps. Un bouton dans le coin ramène aux commandes.
- Votre progression est enregistrée pendant la lecture. L'épisode suivant démarre aussi sur la TV si la lecture automatique est activée et que les commandes sont ouvertes.
- Les sous-titres s'affichent en texte simple, dans le style de la TV. Les polices, les couleurs, les positions et les traductions de panneaux ne sont pas reprises.
- Avancer ou reculer prend quelques secondes, car la vidéo est préparée à nouveau à partir de la nouvelle position.
- **Regarder ici** arrête la TV et continue sur l'ordinateur.
- Les anciens Chromecast peuvent ne pas lire les vidéos au-delà de 1080p.

Si aucune TV n'apparaît, vérifiez qu'un pare-feu ne bloque pas yomimi sur les réseaux privés (Windows peut poser la question la première fois) et qu'aucun VPN n'est actif. Sur macOS, autorisez yomimi dans **Réglages Système → Confidentialité et sécurité → Réseau local**. Les réseaux Wi-Fi invités empêchent souvent les appareils de se voir.

Pendant la diffusion, yomimi ouvre sur votre réseau un port qui ne répond qu'à cette TV et ne contient que la vidéo et les sous-titres en cours. La diffusion fonctionne depuis l'application de bureau, pas depuis un navigateur en [accès à distance](./remote).

## Lecteurs externes {#external-players}

Pour utiliser mpv, VLC ou MPC-HC / MPC-BE à la place du lecteur intégré, choisissez-en un dans **Paramètres → Lecture vidéo → Lecteur externe**. yomimi cherche aux emplacements d'installation habituels et dans votre PATH, ou vous pouvez lui indiquer le programme. Il suit votre progression et marque les épisodes comme vus quand vous les terminez.

Pour MPC-HC, activez **Options → Player → Web Interface** dans MPC-HC et saisissez son port (13579 par défaut) pour que yomimi puisse lire votre progression.

## Clients torrent et debrid {#torrent-clients-and-debrid}

Vous n'êtes pas obligé de télécharger les torrents dans yomimi.

- **Client torrent :** dans **Paramètres → Lecture vidéo → Client torrent**, choisissez qBittorrent ou Transmission et saisissez l'adresse de son interface web et vos identifiants. Activez d'abord la Web UI dans qBittorrent, ou l'accès à distance dans Transmission. yomimi n'affiche que les torrents de sa **Catégorie** (`yomimi` par défaut). **Tester la connexion** vérifie les réglages.
- **Debrid :** un service debrid (Real-Debrid, TorBox, AllDebrid, Premiumize ou Debrid-Link) télécharge les torrents sur ses propres serveurs et donne à yomimi un lien direct, si bien que rien n'est envoyé depuis votre connexion. Il faut un compte payant. Collez votre clé API dans **Paramètres → Lecture vidéo → Debrid** ; elle est conservée dans le trousseau de votre système. Avec **Lire les torrents via ce service** activé, les liens magnet sont lus via le service.

Chacun a son propre onglet dans la page **Téléchargements**. Dans l'onglet debrid, les torrents terminés ont un bouton **Lire**. Un torrent qui contient plusieurs épisodes ouvre sa liste de fichiers pour que vous en choisissiez un. Consultez la [référence des paramètres](./settings#playback) pour toutes les options.

![Connexion d'un service debrid et lecture d'un torrent terminé depuis la page Téléchargements](/media/screenshots/howto-debrid-fr.gif)

## Séances de visionnage {#watch-parties}

Avec l'[accès à distance](./remote) activé, vous pouvez lancer une séance de visionnage depuis le lecteur. Toute personne connectée à l'accès à distance voit un bouton **Rejoindre** et suit votre lecture. Les invités ne peuvent pas mettre en pause ni se déplacer dans la vidéo pour tout le monde. Les séances de visionnage ne fonctionnent qu'avec le lecteur intégré.

## Raccourcis {#shortcuts}

Voir [Raccourcis clavier](./shortcuts#player).
