---
title: Référence des paramètres
description: Toutes les options de la page Paramètres de yomimi, onglet par onglet, avec leurs valeurs par défaut.
---

# Référence des paramètres {#settings-reference}

**Paramètres** se trouve en bas de la barre latérale. La page a dix onglets : AniList, Apparence, Lecture vidéo, Liseuse, Raccourcis, Téléchargements, Extensions, Accès à distance, Données et À propos. Les modifications sont enregistrées dès que vous les faites.

## AniList {#anilist}

### Compte {#account}

Quand vous êtes déconnecté, cette carte propose **Se connecter avec AniList** et un champ **Jeton d'accès** pour coller le jeton si le navigateur ne renvoie pas la connexion. Quand vous êtes connecté, elle affiche votre nom et votre avatar, le nombre de modifications en attente de synchronisation, **Synchroniser** et **Se déconnecter**. Voir [Connecter AniList](../getting-started#connect-anilist).

### Client API {#api-client}

| Option | Par défaut | Description |
| --- | --- | --- |
| ID client | Vide, sauf si la version en inclut un | L'ID de votre client API AniList. Son URL de redirection doit être `yomimi://auth`. **Ouvrir AniList** ouvre les paramètres développeur. |
| Intervalle de synchronisation | 5 min | La fréquence à laquelle les modifications locales sont envoyées à vos listes connectées et vos listes AniList récupérées : 1, 5, 15, 30 ou 60 minutes. |

### MyAnimeList {#myanimelist}

Envoie les modifications faites dans yomimi vers une liste MyAnimeList. Voir [Synchronisation MyAnimeList](./myanimelist).

| Option | Par défaut | Description |
| --- | --- | --- |
| ID client | Vide | L'ID de votre client API MyAnimeList, avec le type d'application `other` et l'URL de redirection `yomimi://mal`. **Ouvrir MyAnimeList** ouvre les paramètres de l'API. |

Quand vous êtes déconnecté, la carte propose **Se connecter avec MyAnimeList** et un champ pour coller l'adresse `yomimi://mal?code=…` si le navigateur ne renvoie pas la connexion. Quand vous êtes connecté, elle affiche votre nom, le nombre de modifications en attente, **Synchroniser**, **Se déconnecter**, **Importer depuis MyAnimeList** et **Copier la bibliothèque sur MyAnimeList**.

### Kitsu {#kitsu}

Envoie les modifications faites dans yomimi vers Kitsu. Connectez-vous avec l'e-mail et le mot de passe de votre compte Kitsu. Quand vous êtes connecté, la carte affiche votre nom, le nombre de modifications en attente, **Synchroniser**, **Se déconnecter** et **Copier votre bibliothèque vers Kitsu**. Voir [Synchronisation Kitsu](./kitsu).

### Simkl {#simkl}

Envoie les modifications faites sur vos animés dans yomimi vers Simkl. Voir [Synchronisation Simkl](./simkl).

| Option | Par défaut | Description |
| --- | --- | --- |
| ID client | Vide, sauf si la version en inclut un | L'ID de votre application Simkl, enregistrée pour AUTH V2. **Ouvrir Simkl** ouvre les paramètres développeur. |

Quand vous êtes déconnecté, la carte propose **Se connecter avec Simkl**. Pendant qu'une connexion attend votre autorisation, elle affiche le code à saisir sur Simkl, **Ouvrir Simkl** et **Annuler**. Quand vous êtes connecté, elle affiche votre nom, le nombre d'animés en attente, **Synchroniser**, **Se déconnecter** et **Copier vos anime vers Simkl**.

### MangaUpdates {#mangaupdates}

Envoie les modifications faites sur vos manga dans yomimi vers MangaUpdates. Connectez-vous avec votre nom d'utilisateur et votre mot de passe MangaUpdates. Quand vous êtes connecté, la carte affiche votre nom, le nombre de manga en attente, **Synchroniser**, **Se déconnecter**, **Copier vos manga vers MangaUpdates** et les manga introuvables. Voir [Synchronisation MangaUpdates](./mangaupdates).

### Shikimori {#shikimori}

Envoie les modifications faites dans yomimi vers Shikimori. Voir [Synchronisation Shikimori](./shikimori).

| Option | Par défaut | Description |
| --- | --- | --- |
| ID client | Vide | L'ID de votre application Shikimori, avec l'URL de redirection `yomimi://shikimori`. **Ouvrir Shikimori** ouvre la page où la créer. |
| Secret client | Vide | Le secret de l'application, si elle en a un. Il est gardé dans le trousseau de votre système. |

Quand vous êtes déconnecté, la carte propose **Se connecter avec Shikimori** et un champ pour coller l'adresse `yomimi://shikimori?code=…` si le navigateur ne renvoie pas la connexion. Quand vous êtes connecté, elle affiche votre nom, le nombre de modifications en attente, **Synchroniser**, **Se déconnecter** et **Copier votre bibliothèque vers Shikimori**.

## Apparence {#appearance}

| Option | Par défaut | Description |
| --- | --- | --- |
| Couleur d'accent | Indigo | Utilisée pour les boutons, les éléments mis en avant et les barres de progression. Au choix : indigo, violet, prune, cramoisi, rouge, orange, herbe, bleu canard et cyan. |
| Image de fond | Aucune | Une image affichée en transparence derrière l'application. Elle est copiée dans le dossier de données de yomimi. **Retirer** l'enlève. |
| Visibilité | 25 % | L'intensité avec laquelle l'image de fond transparaît, de 5 % à 80 %. |
| Flou | Activé | Floute l'image de fond. |

## Lecture vidéo {#playback}

### Lecture vidéo {#playback-1}

| Option | Par défaut | Description |
| --- | --- | --- |
| Résolution préférée | 1080p | Sert à classer les flux et pour la lecture automatique : 2160p, 1080p, 720p ou 480p. |
| Lire automatiquement l'épisode suivant | Activé | Lance l'épisode suivant quand un épisode se termine. |
| Passer les épisodes filler | Désactivé | **Épisode suivant** saute les épisodes marqués comme filler. Voir [Épisodes filler](./watching#filler). |
| Passer les intros automatiquement | Désactivé | Passe les génériques d'ouverture grâce aux horodatages AniSkip quand ils existent. |
| Encodeur vidéo | Auto | Utilisé seulement quand une vidéo doit être convertie pour être lue. **Détecter** trouve le meilleur encodeur qui fonctionne sur cet ordinateur. Voir [Conversion vidéo](./watching#video-conversion). |

### Sites de torrents {#torrent-sites}

Là où yomimi cherche des sorties. Voir [Sites de torrents](./watching#torrent-sites).

| Option | Par défaut | Description |
| --- | --- | --- |
| Sites | Aucun | Chaque site a un type de flux (style Nyaa ou style Tokyo Toshokan), une adresse, un interrupteur, **Tester** et un bouton de suppression. |
| Groupes préférés | Vide | Les groupes de release à classer en premier, séparés par des virgules. |
| Groupes évités | Vide | Les groupes de release dont les sorties ne sont jamais affichées, séparés par des virgules. |

### Lecteur externe {#external-player}

| Option | Par défaut | Description |
| --- | --- | --- |
| Lecteur | Intégré | Intégré, mpv, VLC ou MPC-HC / MPC-BE. |
| Programme | Détection automatique | Chemin du lecteur. Laissez vide pour chercher dans les emplacements d'installation habituels et dans votre PATH. |
| Port de l'interface web | 13579 | MPC-HC uniquement. Activez **Options → Player → Web Interface** dans MPC-HC pour que yomimi puisse lire votre progression. |

### Client torrent {#torrent-client}

Envoie les torrents à qBittorrent ou Transmission au lieu de les télécharger dans yomimi.

| Option | Par défaut | Description |
| --- | --- | --- |
| Client | Aucun | Aucun, qBittorrent ou Transmission. |
| Adresse | `http://127.0.0.1:8080` (qBittorrent), `http://127.0.0.1:9091` (Transmission) | L'adresse où écoute l'interface web du client. |
| Nom d'utilisateur, Mot de passe | Vide | Laissez le nom d'utilisateur vide si le client n'en demande pas. |
| Catégorie | `yomimi` | yomimi n'affiche que les torrents de cette catégorie (étiquette dans Transmission). |
| Enregistrer dans | Valeur par défaut du client | Un dossier tel que le client le voit. Choisissez l'un des dossiers de votre [bibliothèque locale](./local-files) pour que les épisodes y apparaissent. |
| Utiliser pour les téléchargements automatiques | Activé | Envoie les [téléchargements automatiques](./downloads#schedule-and-auto-download) au client. |
| Réanalyser la bibliothèque locale à la fin d'un téléchargement | Activé | |

**Tester la connexion** vérifie l'adresse et les identifiants.

### Debrid {#debrid}

Un service de debrid télécharge les torrents sur ses propres serveurs et donne à yomimi un lien direct, si bien que rien n'est partagé depuis votre connexion. Il faut un compte payant.

| Option | Par défaut | Description |
| --- | --- | --- |
| Service | Aucun | Aucun, Real-Debrid, TorBox, AllDebrid, Premiumize ou Debrid-Link. |
| Clé API | | À récupérer sur la page de compte de votre service. Elle est conservée dans le trousseau de votre système. **Supprimer la clé** l'oublie. |
| Lire les torrents via ce service | Activé | Lit les liens magnet depuis le service au lieu de les télécharger en pair-à-pair. |
| Utiliser pour les téléchargements automatiques | Désactivé | Envoie les téléchargements automatiques au service. |
| Attente des torrents non mis en cache | 1,5 minute | Le temps d'attente avant d'abandonner quand vous lancez la lecture : 30 secondes, 1,5, 5 ou 15 minutes. |

### Jimaku {#jimaku}

| Option | Par défaut | Description |
| --- | --- | --- |
| Clé API | | Votre clé de jimaku.cc, utilisée pour **Chercher sur Jimaku…** dans le menu des sous-titres du lecteur. Elle est conservée dans le trousseau de votre système. **Supprimer la clé** l'oublie. Voir [Sous-titres japonais de Jimaku](./watching#jimaku). |

### Discord {#discord}

Affiche ce que vous regardez ou lisez sur votre profil Discord. Discord doit être lancé sur le même ordinateur.

| Option | Par défaut | Description |
| --- | --- | --- |
| Rich Presence | Désactivé | Active la fonction. |
| Afficher aussi les manga | Activé | Affiche aussi ce que vous lisez. |
| ID d'application | Vide | Celui d'une application que vous créez sur discord.com/developers. Son nom est ce qu'affiche votre profil. |

### Torrents {#torrents}

Le partage (seed) renvoie les épisodes terminés aux autres pairs tant que yomimi est ouvert.

| Option | Par défaut | Description |
| --- | --- | --- |
| Partager après le téléchargement | Activé | Désactivez pour arrêter l'envoi dès qu'un téléchargement se termine. |
| Garder les fichiers après visionnage | Activé | Désactivé, les fichiers d'un torrent sont supprimés quand vous finissez l'épisode. |
| Limite de téléchargement | Illimité | En Ko/s. |
| Limite d'envoi | Illimité | En Ko/s. |
| Dossier de téléchargement | Dans le dossier de données de l'application | L'endroit où sont enregistrés les torrents et les chapitres de manga. Pris en compte après un redémarrage. |

## Liseuse {#reader}

Les valeurs par défaut pour les titres que vous n'avez pas personnalisés. Les modifications faites dans la liseuse sont mémorisées pour chaque titre. Voir [Lire des manga](./reading).

La liseuse de romans a ses propres réglages de texte, accessibles depuis son menu **Aa**. Voir [Lire des romans](./novels#text-and-colours).

| Option | Par défaut | Description |
| --- | --- | --- |
| Mise en page | Page par page | Page par page, Double page ou Défilement continu. |
| Ajustement | Ajuster à la hauteur | Ajuster à la hauteur, Ajuster à la largeur ou Taille originale. |
| Sens de lecture | De droite à gauche | De droite à gauche ou De gauche à droite. |
| Chapitre suivant automatique | Activé | À la fin d'un chapitre, ouvre le suivant après un compte à rebours de 3 secondes. |
| Vitesse du défilement automatique | 4 / 10 | Défilement continu uniquement. Appuyez sur <kbd>P</kbd> dans la liseuse pour le lancer ou l'arrêter. |

La luminosité et les couleurs des pages se règlent depuis le menu des réglages de la liseuse et sont conservées pour chaque titre. Voir [Couleurs des pages](./reading#page-colours).

## Raccourcis {#shortcuts}

Les raccourcis clavier du lecteur et de la liseuse de mangas, une liste pour chacun. Cliquez sur **+** à côté d'une action et appuyez sur une touche pour l'ajouter, ou sur **×** sur une touche pour la retirer. Une touche ne lance qu'une action : la donner à une autre action la retire de la première, et yomimi vous indique laquelle. **Rétablir les touches par défaut** remet une liste. Voir [Raccourcis clavier](./shortcuts).

## Téléchargements {#downloads}

### Sources intégrées {#built-in-sources}

| Option | Par défaut | Description |
| --- | --- | --- |
| MangaDex | Activé | La source MangaDex intégrée, qui utilise l'API officielle de MangaDex. Désactivez-la pour la masquer de tous les menus de sources. |
| Langues MangaDex | `en` | Les codes de langue dans lesquels lister les chapitres, séparés par des virgules, comme `en, es-la`. Vide, toutes les langues sont listées. |
| Économiseur de données MangaDex | Désactivé | Télécharge et affiche des pages plus légères, compressées. |

### Valeurs par défaut {#defaults}

Utilisées par **Télécharger** sur la page d'un titre et comme point de départ sur la page du téléchargeur. Voir [Le téléchargeur](./downloads#the-downloader).

| Option | Par défaut | Description |
| --- | --- | --- |
| Format | CBZ | CBZ, EPUB, PDF ou Images (un dossier de fichiers image). |
| Fichiers | Un par chapitre | Un par chapitre, un seul lot pour toute la sélection, ou un par volume. |
| Sens de lecture | De droite à gauche | L'ordre des pages dans les fichiers EPUB et PDF, et le champ Manga de `ComicInfo.xml`. |
| Nom de fichier des chapitres | `{series} - Ch {number}` | Modèle pour les chapitres seuls. Voir [Noms de fichiers](./downloads#file-names). |
| Nom de fichier des lots | `{series} - {range}` | Modèle pour les lots. |
| Nom de fichier des volumes | `{series} Vol. {volume}` | Modèle pour les volumes. |
| Ignorer les fichiers déjà présents | Activé | Marque un téléchargement comme terminé sans rien télécharger quand son fichier existe déjà. |
| Un dossier par série | Activé | Enregistre dans `manga/<series>/` au lieu de directement dans `manga/`. |

### Vitesse {#speed}

| Option | Par défaut | Description |
| --- | --- | --- |
| Fichiers simultanés | 3 | Le nombre de téléchargements menés en même temps, de 1 à 5. |
| Pages simultanées | 6 | Le nombre de pages d'un même fichier téléchargées en même temps, de 1 à 10. |
| Tentatives par page | 3 | Le nombre de nouvelles tentatives pour une page en échec, de 0 à 10, avec une pause qui double à chaque fois. |

Les requêtes MangaDex restent toujours sous les limites de débit de MangaDex, quelles que soient ces valeurs.

## Extensions {#extensions}

| Section | Description |
| --- | --- |
| Installées | La source MangaDex intégrée et vos extensions, avec un interrupteur pour activer ou désactiver chacune. Les extensions ont aussi un bouton pour les désinstaller. Installez depuis une URL ou **Depuis un fichier**, et rechargez après avoir modifié des fichiers. |
| Dépôt | L'URL du fichier `index.json` d'un dépôt. Ses extensions sont listées avec **Installer**, **Mettre à jour** ou **Installée**. |

Voir [Extensions](./extensions).

## Accès à distance {#remote-access}

Utilisez yomimi depuis un téléphone, une tablette ou un autre ordinateur du même réseau, dans n'importe quel navigateur. Tout continue de tourner sur cet ordinateur, qui doit rester allumé.

| Option | Par défaut | Description |
| --- | --- | --- |
| Mot de passe | Non défini | Nécessaire pour se connecter depuis un autre appareil. Au moins 6 caractères. Le changer déconnecte tout le monde. |
| Autoriser l'accès à distance | Désactivé | Démarre le serveur une fois le mot de passe défini. |
| Utiliser HTTPS | Désactivé | Chiffre la connexion avec un certificat créé par yomimi. Voir [HTTPS](./remote#https). |
| Port | 43210 | Changez-le si quelque chose d'autre l'utilise déjà sur cet ordinateur. |

Quand le serveur tourne, la carte liste les adresses à ouvrir sur l'autre appareil, ainsi que l'adresse du **Catalogue OPDS pour les applis de lecture**. Seuls les appareils de votre réseau peuvent y accéder, et votre pare-feu peut vous demander s'il faut autoriser yomimi. Voir [Accès à distance et OPDS](./remote).

Les **Visionnages en groupe** se lancent depuis le menu du lecteur. Toutes les personnes connectées à l'accès à distance voient un bouton **Rejoindre** et restent synchronisées avec votre lecture. Les invités ne peuvent pas mettre en pause ni se déplacer dans la vidéo pour tout le monde. Ils fonctionnent uniquement avec le lecteur intégré.

## Données {#data}

### Général {#general}

| Option | Par défaut | Description |
| --- | --- | --- |
| Langue | English | English, Français ou 日本語. L'interface se recharge pour l'appliquer. |
| Afficher le contenu pour adultes | Désactivé | Affiche les titres pour adultes et les entrées de dépôt marquées comme pour adultes. |
| Mode hors ligne | Désactivé | Uniquement ce qui est sur cet ordinateur. Voir [Mode hors ligne](#offline-mode). |
| Mode incognito | Désactivé | Lire et regarder sans rien enregistrer. Voir [Mode incognito](./history#incognito-mode). |
| Réduire dans la zone de notification | Désactivé | Application de bureau uniquement. Fermer la fenêtre laisse yomimi tourner dans la zone de notification, si bien que les téléchargements et la recherche de nouveaux épisodes continuent. Cliquez sur l'icône pour faire revenir la fenêtre, ou choisissez **Quitter** dans son menu. |

### Mode hors ligne {#offline-mode}

Quand le mode hors ligne est activé, yomimi ne fait aucune recherche, synchronisation, connexion à un compte ou recherche de mise à jour, et ne démarre aucun téléchargement. Ce qui a besoin d'Internet indique que le mode hors ligne est activé. Les chapitres téléchargés, les fichiers locaux et les listes enregistrées restent utilisables, et les changements de votre bibliothèque sont synchronisés une fois le mode désactivé.

Certaines choses utilisent encore le réseau :

- Les chapitres et vidéos déjà ouverts, et les téléchargements déjà en cours. Les chapitres en file d'attente attendent, tout comme les téléchargements debrid entre deux fichiers.
- Un épisode que vous regardez depuis un torrent, jusqu'à sa fermeture. Tous les autres torrents sont mis en pause, et ceux qui étaient en cours reprennent quand vous désactivez le mode hors ligne. Les épisodes entièrement téléchargés restent lisibles.
- Le moteur de torrents lui-même. Il échange de petits messages avec le réseau BitTorrent (DHT) tant que yomimi est ouvert, même quand tous les torrents sont en pause.
- Les couvertures qui ne sont pas encore enregistrées.
- L'accès à distance, la diffusion sur un téléviseur, le statut Discord et votre propre client torrent, si vous les avez configurés.

### Verrouillage de l'application {#app-lock}

Application de bureau uniquement. Choisissez un mot de passe d'au moins 4 caractères : yomimi le demande au démarrage, après un moment d'inactivité et quand vous le rouvrez depuis la zone de notification. Le bouton **Verrouiller** de la barre latérale le verrouille tout de suite.

| Option | Par défaut | Description |
| --- | --- | --- |
| Verrouiller après | 15 min | Jamais, ou 1, 5, 15, 30 ou 60 minutes sans souris ni clavier. La lecture d'une vidéo ou d'un roman à voix haute compte comme une activité. |

Le verrouillage empêche les autres utilisateurs de votre ordinateur d'ouvrir l'application. Il ne chiffre ni votre bibliothèque ni vos téléchargements, qui restent accessibles depuis le gestionnaire de fichiers. Les téléchargements, la recherche de nouveaux épisodes et leurs notifications continuent pendant le verrouillage, et l'[accès à distance](./remote) garde son propre mot de passe.

Si vous oubliez le mot de passe, supprimez le fichier `app-lock` dans le dossier de données de yomimi, puis relancez yomimi. Rien d'autre n'est perdu. Le dossier est :

- Windows : `%APPDATA%\app.yomimi.desktop`
- macOS : `~/Library/Application Support/app.yomimi.desktop`
- Linux : `~/.local/share/app.yomimi.desktop`

### Données {#data-1}

| Option | Par défaut | Description |
| --- | --- | --- |
| Sauvegarde | | **Exporter** enregistre votre bibliothèque, votre progression, votre historique, vos notes, vos playlists, vos favoris, vos règles de téléchargement automatique, les liens vers les sources, vos options de lecture et vos paramètres au format JSON. **Importer** charge un tel fichier. Les mots de passe, les clés API et les connexions aux comptes ne sont pas inclus. |
| Sauvegardes automatiques | Activé | Enregistre le même fichier qu'**Exporter** tant que yomimi est ouvert : toutes les 12 heures, tous les jours, tous les 3 jours ou toutes les semaines. |
| Sauvegardes à conserver | 7 | 3, 7, 14 ou 30. Les sauvegardes automatiques plus anciennes sont supprimées. |
| Dossier des sauvegardes | `backups` dans le dossier de données | L'emplacement des sauvegardes automatiques. **Sauvegarder maintenant** en crée une tout de suite. Choisissez un dossier synchronisé ou un autre disque pour être à l'abri si celui-ci tombe en panne. |
| Cache des pages | 2 Go | Les pages de manga gardées sur le disque pour les relire plus vite : 512 Mo, 1, 2, 4 ou 8 Go. **Vider** le vide. |

### Stockage {#storage}

Ce que yomimi conserve sur cet ordinateur : chapitres enregistrés, cache des pages, autres téléchargements et base de données. **Vider le cache**, **Nettoyer** pour les téléchargements dont les fichiers ont disparu, et suppression des chapitres enregistrés série par série. Voir [Gestionnaire de stockage](./downloads#storage-manager).

### Réseau {#network}

| Option | Par défaut | Description |
| --- | --- | --- |
| DNS-over-HTTPS | Résolveur du système | Résolveur du système, Cloudflare (1.1.1.1), Google, AdGuard ou Personnalisé. Résout les adresses des sources et d'AniList via une connexion chiffrée, ce qui contourne le blocage DNS de certains réseaux. En cas d'échec, yomimi revient au résolveur du système. Les torrents ne sont pas concernés. Redémarrez yomimi après l'avoir changé. |
| Serveur | | Personnalisé uniquement. Un point d'accès DNS-over-HTTPS JSON commençant par `https://`, comme `https://dns.example/resolve`. |

**Tester** résout un nom avec le choix actuel et indique quel résolveur a répondu, le temps que ça a pris et les adresses obtenues.

## À propos {#about}

Affiche la version, **Rechercher des mises à jour**, et les chemins utilisés par yomimi : **Données**, **Téléchargements**, **Journaux**, **ffmpeg** et l'**Encodeur** vidéo. **Ouvrir les journaux** ouvre le dossier des [journaux](../troubleshooting#getting-logs) des 7 derniers jours. Quand une mise à jour est trouvée, **Installer … et redémarrer** la télécharge avec une barre de progression, et **Nouveautés** liste ses changements.

| Option | Par défaut | Description |
| --- | --- | --- |
| Rechercher les mises à jour au démarrage | Activé | Cherche une nouvelle version à chaque démarrage de yomimi et affiche un avis avec **Installer … et redémarrer** quand il y en a une. Rien n'est installé sans votre accord. Désactivé en mode hors ligne. |
