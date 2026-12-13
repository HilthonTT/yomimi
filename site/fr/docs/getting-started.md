---
title: Installation et configuration
description: Installez yomimi sur Windows, macOS ou Linux, connectez AniList et ajoutez vos premières sources.
---

# Installation et configuration {#install-and-set-up}

Cette page vous emmène d'un téléchargement tout neuf à la lecture de votre premier chapitre. Elle couvre l'installation de yomimi sur chaque système, le premier lancement, la connexion à AniList et l'ajout de sources.

::: info D'où vient le contenu
yomimi est un client. Il n'héberge aucun animé ni manga. Il inclut une source MangaDex intégrée qui utilise l'API officielle de MangaDex ; les autres chapitres et tous les flux proviennent d'extensions Lua que vous installez vous-même. Lisez l'[avertissement](./disclaimer) avant d'en ajouter.
:::

## Installation {#install}

Récupérez le fichier pour votre système sur la [page de téléchargement](/fr/download). Les versions sont publiées sur [GitHub](https://github.com/HilthonTT/yomimi/releases).

| Système | Fichiers | Configuration requise |
| --- | --- | --- |
| Windows | `yomimi-windows-x64-setup.exe` (ou `yomimi-windows-x64.msi`) | Windows 10 ou 11, 64 bits |
| macOS | `yomimi-macos-apple-silicon.dmg` ou `yomimi-macos-intel.dmg` | macOS 11 ou ultérieur |
| Linux | `yomimi-linux-x86_64.AppImage`, `yomimi-linux-amd64.deb` ou `yomimi-linux-x86_64.rpm` | x86_64 |

Les builds ne sont pas encore signés, donc Windows et macOS vous avertissent la première fois que vous ouvrez yomimi. Les étapes ci-dessous permettent de passer cet avertissement. Le code et le [workflow de publication](https://github.com/HilthonTT/yomimi/blob/main/.github/workflows/release.yml) qui produit les builds sont publics.

### Windows {#windows}

1. Lancez `yomimi-windows-x64-setup.exe`, ou le `.msi` si vous préférez les paquets Windows Installer.
2. Si Microsoft Defender SmartScreen affiche **Windows a protégé votre ordinateur**, cliquez sur **Informations complémentaires**, puis sur **Exécuter quand même**.
3. Lancez yomimi depuis le menu Démarrer.

yomimi utilise le runtime Microsoft Edge WebView2, qui fait déjà partie de Windows 10 et 11.

### macOS {#macos}

1. Ouvrez le `.dmg` qui correspond à votre Mac : `apple-silicon` pour les puces M1 et ultérieures, `intel` pour les Mac plus anciens. **Menu Pomme → À propos de ce Mac** indique quelle puce vous avez.
2. Faites glisser **yomimi** dans **Applications**.
3. Ouvrez yomimi. macOS refuse la première fois, car l'application n'est pas notarisée.
4. Ouvrez **Réglages Système → Confidentialité et sécurité**, faites défiler jusqu'au message concernant yomimi et cliquez sur **Ouvrir quand même**. Confirmez avec votre mot de passe.

Si macOS indique que l'application **est endommagée et ne peut pas être ouverte**, retirez l'attribut de quarantaine que le navigateur a ajouté au téléchargement, puis ouvrez-la à nouveau :

```sh
xattr -dr com.apple.quarantine /Applications/yomimi.app
```

### Linux {#linux}

Choisissez un paquet :

::: code-group

```sh [AppImage]
chmod +x yomimi-linux-x86_64.AppImage
./yomimi-linux-x86_64.AppImage
```

```sh [Debian, Ubuntu]
sudo apt install ./yomimi-linux-amd64.deb
```

```sh [Fedora, openSUSE]
sudo dnf install ./yomimi-linux-x86_64.rpm
```

:::

- L'**AppImage** embarque le framework multimédia GStreamer dont la lecture vidéo a besoin. Les AppImages ont besoin de FUSE 2 ; voir [Dépannage](./troubleshooting#the-appimage-doesn-t-start) si elle ne démarre pas.
- Le paquet **.deb** installe les plugins GStreamer nécessaires (`gstreamer1.0-plugins-good`, `-bad` et `-libav`).
- Avec le **.rpm**, installez les plugins GStreamer good, bad et libav de votre distribution si les vidéos ne se lisent pas. WebKitGTK en a besoin pour le H.264 et l'AAC.

### Compiler depuis les sources {#build-from-source}

S'il n'existe pas de build pour votre système, ou si vous préférez le compiler vous-même, suivez [Building](https://github.com/HilthonTT/yomimi#building) dans le README.

## Premier lancement {#first-launch}

yomimi s'ouvre sur **Accueil**. La barre latérale à gauche contient Accueil, Anime, Manga, Bibliothèque, Calendrier, Historique, Fichiers locaux, Téléchargeur, Téléchargements et Paramètres. Elle s'élargit quand vous la survolez.

![La page Accueil de yomimi avec les animés tendance et la barre latérale à gauche](../../docs/guides/images/first-launch.jpg)

Vous n'avez besoin ni de compte ni d'extension pour faire un tour :

- **Anime** et **Manga** listent les titres tendance, populaires, de la saison et les mieux notés d'AniList.
- Appuyez sur <kbd>Ctrl</kbd> <kbd>K</kbd> (<kbd>⌘</kbd> <kbd>K</kbd> sur macOS) n'importe où pour chercher des animés, des mangas et dans votre bibliothèque.
- Ouvrez un titre pour voir ses détails, ses épisodes ou chapitres, et les titres liés.

![La palette de recherche avec des résultats de la bibliothèque](../../docs/guides/images/search.jpg)

Pour changer la langue de l'interface (anglais, français ou japonais), allez dans **Paramètres → Données → Langue**.

## Connecter AniList {#connect-anilist}

La connexion à AniList est facultative. Sans elle, votre bibliothèque et votre progression restent sur cet ordinateur. Avec elle, les statuts et la progression se synchronisent dans les deux sens.

### 1. Obtenir un ID client {#_1-get-a-client-id}

yomimi communique avec AniList via un client API. Certains builds en ont déjà un ; si **Se connecter avec AniList** dans **Paramètres → AniList** est grisé, créez le vôtre :

1. Ouvrez [anilist.co/settings/developer](https://anilist.co/settings/developer) (ou cliquez sur **Ouvrir AniList** à côté du champ ID client).
2. Créez un nouveau client. Donnez-lui n'importe quel nom, et réglez la **Redirect URL** sur exactement :

   ```
   yomimi://auth
   ```

3. Copiez l'**ID** du client (un nombre) dans **Paramètres → AniList → Client API → ID client**.

![Les cartes AniList et Client API dans les Paramètres, avant la connexion](../../docs/guides/images/settings-anilist.jpg)

### 2. Se connecter {#_2-log-in}

1. Cliquez sur **Se connecter avec AniList**. Votre navigateur ouvre la page d'autorisation d'AniList.
2. Acceptez la demande. Le navigateur renvoie la connexion à yomimi via le lien `yomimi://` et votre avatar apparaît dans les Paramètres.

Si le navigateur ne revient pas à yomimi, copiez le jeton d'accès, ou l'adresse complète sur laquelle le navigateur a abouti, dans le champ **Jeton d'accès** sous le bouton de connexion et cliquez sur **Enregistrer**.

Le jeton est stocké dans le trousseau de votre système. Sur les sessions Linux sans service de secrets, yomimi le garde dans un fichier que seul votre utilisateur peut lire.

### 3. Synchroniser {#_3-sync}

Vos listes AniList sont récupérées à la connexion et à chaque démarrage de yomimi. Les changements faits dans yomimi sont envoyés en arrière-plan selon l'**Intervalle de synchronisation** choisi (5 minutes par défaut) et quand vous fermez l'application. **Synchroniser** envoie et récupère immédiatement. Voir [Bibliothèque et synchronisation AniList](./guides/library) pour les détails.

::: tip Utiliser aussi MyAnimeList
yomimi peut aussi tenir une liste MyAnimeList à jour, avec ou sans AniList. Voir [Synchronisation MyAnimeList](./guides/myanimelist).
:::

## Ajouter des sources {#add-sources}

MangaDex est intégré et activé dès le départ, donc vous pouvez lire et télécharger depuis cette source tout de suite. Elle utilise l'API officielle de MangaDex et n'affiche que les chapitres en anglais, sauf si vous changez **Langues MangaDex** dans **Paramètres → Téléchargements**, où vous pouvez aussi la désactiver.

Toutes les autres sources sont des extensions Lua. Il y a trois façons de les installer, toutes dans **Paramètres → Extensions** :

- **Depuis un dépôt.** Collez l'URL du fichier `index.json` d'un dépôt dans le champ **Dépôt**. Ses extensions sont listées avec un bouton **Installer**, et un bouton **Mettre à jour** apparaît quand une version plus récente est publiée.
- **Depuis une URL.** Collez un lien vers un fichier `.lua` dans le champ sous **Installées** et cliquez sur **Installer**.
- **Depuis un fichier.** Cliquez sur **Depuis un fichier** et choisissez un fichier `.lua` sur votre ordinateur.

![Paramètres → Extensions avec les sources intégrées et une extension installée](../../docs/guides/images/settings-extensions.jpg)

N'installez que des extensions de confiance, et n'utilisez que des sites que vous avez le droit d'utiliser. Le projet yomimi ne fournit ni ne vérifie les extensions ou les dépôts. Pour écrire les vôtres, commencez par [Écrire des extensions](./guides/writing-extensions).

::: tip Essayer sans vraie source
Le dépôt contient un serveur de démonstration local qui génère des pages de test numérotées et de courts épisodes de test. Voir [Tester sans vraie source](./guides/writing-extensions#testing-without-a-real-source).
:::

## Lire ou regarder quelque chose {#read-or-watch-something}

1. Ouvrez un manga ou un animé depuis Accueil, Parcourir ou la recherche.
2. Choisissez une source dans le menu **Source** de la page de détails, comme **MangaDex** pour les mangas. La première fois, yomimi peut demander **Laquelle de ces séries est la bonne ?** Choisissez le résultat qui correspond. Vous pourrez le changer plus tard avec **Changer de correspondance**.
3. Pour un manga, cliquez sur **Commencer la lecture** ou **Continuer**, ou sur n'importe quel chapitre. Pour un animé, cliquez sur un épisode, puis sur **Lire** à côté de l'un des flux trouvés par la source.

Votre progression est enregistrée au fur et à mesure. Ensuite, lisez les guides pour [lire des mangas](./guides/reading) et [regarder des animés](./guides/watching).

## Vous avez déjà des fichiers ? {#already-have-files}

Vous n'avez pas besoin de source pour ce qui est déjà sur votre disque. Ajoutez vos dossiers d'animés, de mangas, de comics et d'EPUB dans **Fichiers locaux** pour les lire, avec une progression suivie comme pour le reste. Voir [Fichiers locaux](./guides/local-files) et [Lire des romans](./guides/novels).
