---
title: Téléchargements et stockage
description: La page Téléchargeur, la source MangaDex intégrée, les plages de chapitres, la sortie en CBZ, EPUB, PDF et images, les lots et volumes, la page Téléchargements, les règles de téléchargement automatique et comment libérer de l'espace.
---

# Téléchargements et stockage {#downloads-and-storage}

Cette page explique ce que yomimi télécharge, où ces fichiers sont enregistrés et comment libérer de l'espace.

## La page Téléchargements {#the-downloads-page}

**Téléchargements** dans la barre latérale a un onglet pour chaque type de téléchargement :

- **Torrents :** les épisodes en cours de téléchargement ou de partage dans yomimi. Mettez chacun en pause, reprenez-le ou supprimez-le, et choisissez de garder ou de supprimer ses fichiers quand vous le supprimez. Un avis en haut indique quand yomimi envoie des données à d'autres pairs.
- **Chapitres de manga :** les téléchargements de manga en file d'attente, en cours, en pause, terminés et en échec. Chaque ligne affiche la série, les chapitres qu'elle contient (`Ch 12`, `Ch 1-10` ou `Vol. 03`), le format, s'il s'agit d'un chapitre seul, d'un lot ou d'un volume, et sa progression. Mettez en pause un téléchargement en attente ou en cours pour le reprendre plus tard, relancez un téléchargement en échec, ou supprimez-le. Supprimer un téléchargement terminé supprime aussi son fichier ou son dossier.
- **qBittorrent** ou **Transmission :** affiché quand vous avez configuré un [client torrent](./watching#torrent-clients-and-debrid). Liste les torrents de la catégorie de yomimi.
- **Real-Debrid**, **TorBox** ou **AllDebrid :** affiché quand vous avez configuré un service debrid. Liste les torrents de votre compte, avec **Télécharger sur cet ordinateur**. Les dossiers à l'intérieur d'un torrent sont conservés.

**Ouvrir le dossier** ouvre le dossier de téléchargement dans votre gestionnaire de fichiers.

## Le Téléchargeur {#the-downloader}

**Téléchargeur** dans la barre latérale enregistre des manga dans des fichiers que vous pouvez garder, copier sur une liseuse ou ouvrir dans d'autres applications.

1. **Trouvez la série.** Collez un lien MangaDex, ou un lien vers n'importe quel site pris en charge par l'une de vos extensions, dans **Coller un lien** et cliquez sur **Ouvrir**. Un lien de série (`https://mangadex.org/title/…`) ouvre la série ; un lien de chapitre (`https://mangadex.org/chapter/…`) ouvre sa série avec ce chapitre déjà sélectionné. Vous pouvez aussi choisir une source sous **ou rechercher dans une source**, taper un titre et cliquer sur un résultat. Toute source de manga activée fonctionne ici, intégrée ou extension.
2. **Vérifiez la série.** yomimi affiche la couverture, le titre, la source d'où elle vient et les équipes de scantrad. **Enregistrer sous** est le nom de série utilisé pour les noms de dossiers et de fichiers ; modifiez-le si vous le souhaitez.
3. **Filtrez les chapitres.** **Langue** limite la liste à une seule langue. **Équipe de scantrad** décide de ce qui se passe quand plusieurs équipes ont publié le même chapitre : **Toutes les versions** les liste toutes, **Un par chapitre** en garde une de chaque, et **Préférer *équipe*** garde la version de cette équipe quand elle existe et comble les manques avec les autres.
4. **Choisissez les chapitres.** Tapez une plage dans **Chapitres**, cochez des chapitres dans la liste, ou utilisez **Tout sélectionner** et **Désélectionner**. Le nombre se met à jour pendant la saisie, et une erreur dans la plage s'affiche en rouge.
5. **Choisissez la sortie.** Choisissez un format, la façon dont les chapitres sont répartis en fichiers, le sens de lecture et le nom du fichier. La ligne sous **Nom du fichier** affiche le premier fichier qui sera créé.
6. Cliquez sur **Télécharger**. Les fichiers sont mis en file d'attente, et **Ouvrir les téléchargements** vous mène à la file.

### Plages de chapitres {#chapter-ranges}

| Vous tapez | Vous obtenez |
| --- | --- |
| `all` | Tous les chapitres de la liste |
| `5` | Le chapitre 5 seulement |
| `1,3,5-10` | Les chapitres 1, 3 et 5 à 10 |
| `1000-` | Le chapitre 1000 et tous les suivants |
| `2.5-4` | Les chapitres 2.5 à 4 |

Les espaces n'ont pas d'importance. Les plages incluent leurs deux bornes et les chapitres intermédiaires entre elles, donc `10-11` inclut 10.5, mais `1-10` n'inclut pas 10.5. Les chapitres sont comparés à la liste après les filtres de langue et d'équipe. Ce qui n'est pas un nombre, une plage qui se termine avant de commencer ou un élément vide entre deux virgules est refusé avec un message qui explique le problème.

### Formats {#formats}

| Format | Ce que vous obtenez |
| --- | --- |
| CBZ | Un zip des images des pages avec un `ComicInfo.xml` à l'intérieur, pour les lecteurs de BD comme Kavita, Komga, les forks de Tachiyomi et CDisplayEx. Le format par défaut. |
| EPUB | Un livre EPUB 3 à mise en page fixe : une page par image, chacune à la taille de son image, avec une table des matières qui liste chaque chapitre. Pour les liseuses et les applications de lecture. |
| PDF | Une page par image, chacune à la taille de son image, avec un signet par chapitre. |
| Images | Un simple dossier d'images nommées `000.jpg`, `001.jpg` et ainsi de suite. |

Le **sens de lecture** définit l'ordre des pages des livres EPUB et la préférence de la visionneuse PDF (de droite à gauche par défaut), ainsi que le champ **Manga** de `ComicInfo.xml`.

`ComicInfo.xml` contient la série, le numéro du chapitre, le titre, le volume, le nombre de pages, l'équipe de scantrad (dans **Translator** et **ScanInformation**) et, pour les titres ouverts depuis leur page de détails, le résumé, les genres et l'année d'AniList.

Le PDF ne peut pas contenir d'images AVIF. Si une source fournit des pages en AVIF, ce téléchargement échoue avec un message qui suggère le CBZ ; choisissez plutôt CBZ, EPUB ou Images.

Les chapitres d'une [source de romans](./novels#online-novels) sont du texte : ils sont toujours enregistrés en EPUB, avec un texte qui s'adapte à l'écran au lieu de pages fixes. Le Téléchargeur propose un seul lot pour eux. Une image qui ne peut pas être récupérée est laissée de côté.

### Lots et volumes {#bundles-and-volumes}

**Fichiers** décide de la façon dont les chapitres sélectionnés sont répartis :

- **Un par chapitre** crée un fichier par chapitre. Le réglage par défaut.
- **Un seul lot** met tous les chapitres sélectionnés dans un seul fichier. Dans un CBZ ou un dossier d'images, chaque chapitre a son propre sous-dossier, comme `001 - Chapter 1` ; dans un EPUB ou un PDF, chaque chapitre est une entrée de la table des matières.
- **Un par volume** crée un fichier par volume. Laissez **Volumes** vide pour utiliser les volumes indiqués par la source ; les chapitres que la source n'a pas encore rangés dans un volume sont enregistrés un par chapitre. Ou tapez les chapitres de chaque volume, séparés par `/` : `1-7/8-16` crée le volume 1 avec les chapitres 1 à 7 et le volume 2 avec les chapitres 8 à 16. Les chapitres qui ne font partie d'aucun groupe sont laissés de côté.

### Noms de fichiers {#file-names}

Les noms de fichiers viennent d'un modèle avec ces variables :

| Variable | Devient |
| --- | --- |
| `{series}` | Le nom de la série indiqué dans **Enregistrer sous** |
| `{number}` | Le numéro du premier chapitre, complété à quatre chiffres : `0012`, `0010.5` |
| `{title}` | Le titre du chapitre, pour les chapitres seuls |
| `{group}` | L'équipe de scantrad, quand il n'y en a qu'une |
| `{volume}` | Le volume, complété à deux chiffres : `03` |
| `{range}` | Les chapitres contenus dans le fichier, comme `1-10` |

Les modèles par défaut sont `{series} - Ch {number}` pour les chapitres, `{series} - {range}` pour les lots et `{series} Vol. {volume}` pour les volumes : un chapitre est donc enregistré sous `Series - Ch 0012.cbz`. Les variables sans valeur sont supprimées avec les séparateurs restants et les parenthèses vides, et les caractères interdits dans les noms de fichiers sont remplacés par `_`.

Les fichiers vont dans un dossier par série à l'intérieur du dossier `manga` de votre dossier de téléchargement. Désactivez **Un dossier par série** dans **Paramètres → Téléchargements** pour enregistrer directement dans `manga`.

### Vitesse et file d'attente {#speed-and-the-queue}

La file traite plusieurs fichiers à la fois et récupère plusieurs pages de chacun en même temps, en gardant les pages dans l'ordre. Une page qui échoue est retentée après une courte pause qui double à chaque fois. Si une page échoue encore, le téléchargement est marqué en échec et peut être relancé. Les pages sont gardées dans un dossier caché `.unfinished` de votre dossier de téléchargement jusqu'à l'écriture du fichier, si bien qu'un téléchargement en échec, en pause ou interrompu reprend après son dernier chapitre complet. Les fichiers sont écrits sous un nom temporaire et ne sont renommés qu'une fois complets, si bien qu'un téléchargement à moitié fini ne ressemble jamais à un téléchargement terminé.

| Option | Par défaut | Plage |
| --- | --- | --- |
| Fichiers simultanés | 3 | 1 à 5 |
| Pages simultanées | 6 par fichier | 1 à 10 |
| Tentatives par page | 3 | 0 à 10 |

Définissez les valeurs par défaut dans **Paramètres → Téléchargements**. Sous **Plus d'options**, la page Téléchargeur permet de changer les pages simultanées, les tentatives, **Ignorer les fichiers déjà présents** et **Placer les fichiers dans un dossier au nom de la série** pour un seul lot ; le nombre de fichiers simultanés est toujours celui du réglage.

Avec **Ignorer les fichiers déjà présents** activé (par défaut), un téléchargement dont le fichier existe déjà est marqué comme terminé sans rien télécharger. Un fichier qui attend déjà dans la file n'y est pas ajouté deux fois. Quand un fichier du même nom contient d'autres chapitres, le nouveau est enregistré à côté sous `Nom (2)`.

### Favoris {#bookmarks}

Cliquez sur **Ajouter aux favoris** à côté d'une série dans la page Téléchargeur pour la garder, quelle que soit sa source et qu'elle soit sur AniList ou non. Les favoris apparaissent sous forme de couvertures dans la page Téléchargeur ; cliquez sur l'une d'elles pour ouvrir ses chapitres, ou sur le **×** de sa couverture pour la retirer. **Rechercher de nouveaux chapitres** demande à chaque source son chapitre le plus récent et marque d'un **Nouveau** les séries qui ont avancé depuis la dernière fois que vous les avez ouvertes. Ouvrir la série retire la marque. Les favoris sont inclus dans les sauvegardes.

### Après un téléchargement {#after-a-download}

**Paramètres → Téléchargements → Après un téléchargement** accepte une commande qui s'exécute chaque fois qu'un fichier est terminé, par exemple pour le copier sur une liseuse. Elle s'exécute dans le shell de votre système (`sh` sous macOS et Linux, `cmd` sous Windows) avec ces variables d'environnement :

| Variable | Valeur |
| --- | --- |
| `YOMIMI_FILE` | Le fichier, ou le dossier pour Images |
| `YOMIMI_FOLDER` | Le dossier dans lequel il a été enregistré |
| `YOMIMI_SERIES` | Le nom de la série |
| `YOMIMI_CHAPTERS` | Les numéros de chapitres, comme `1,2,3` |
| `YOMIMI_FORMAT` | `cbz`, `epub`, `pdf` ou `raw` |
| `YOMIMI_SOURCE` | L'identifiant de la source |

```sh
cp "$YOMIMI_FILE" /media/kobo/manga/
```

Sous Windows, écrivez les variables sous la forme `%YOMIMI_FILE%`. La commande ne s'exécute pas pour les fichiers ignorés parce qu'ils existaient déjà. Si elle échoue ou dure plus de 10 minutes, yomimi affiche un message. La commande ne peut être définie que dans l'application de bureau, pas via l'[accès à distance](./remote).

### Envoyer vers Kindle {#send-to-kindle}

yomimi peut envoyer chaque téléchargement terminé par e-mail à un Kindle. Dans **Paramètres → Téléchargements → Envoyer vers Kindle** :

1. Saisissez votre **Adresse Kindle**, qui se termine par `@kindle.com`, et l'adresse **Envoyer depuis**. Autorisez cette deuxième adresse chez Amazon, dans les paramètres des documents personnels.
2. Enregistrez le mot de passe du compte d'envoi. Gmail demande un [mot de passe d'application](https://support.google.com/mail/answer/185833). Pour un autre fournisseur, changez le **Serveur de messagerie**.
3. Cliquez sur **Tester la connexion**, puis activez **Envoyer chaque téléchargement**.

Amazon accepte les PDF et EPUB : choisissez l'un des deux comme format. Les fichiers de plus de 18 Mo ne sont pas envoyés, car la plupart des serveurs de messagerie les refusent ; yomimi affiche un message et garde le fichier.

### Depuis la page d'un titre {#from-a-titles-page}

Sur la page de détails d'un manga :

- **Télécharger les non lus** met en file d'attente tous les chapitres après votre progression actuelle.
- **Sélectionner**, puis **Télécharger**, met en file d'attente les chapitres choisis. Voir [Sélectionner des chapitres](./reading#selecting-chapters).

Ces téléchargements utilisent les valeurs par défaut de **Paramètres → Téléchargements**. La liseuse ouvre les chapitres téléchargés depuis le disque plutôt que depuis la source quand ce sont des fichiers CBZ ou des dossiers d'images, y compris les chapitres à l'intérieur des lots et des volumes. Les fichiers EPUB et PDF sont destinés à d'autres applications ; la liseuse récupère ces chapitres en ligne. Les romans font exception : leurs chapitres sont enregistrés ensemble dans un seul EPUB, sauf si le réglage est d'un fichier par volume, et la [liseuse de romans](./novels) les ouvre depuis ce fichier.

## MangaDex intégré {#built-in-mangadex}

yomimi inclut une source MangaDex qui utilise l'[API publique officielle de MangaDex](https://api.mangadex.org/docs/). Elle apparaît sous le nom **MangaDex** dans chaque menu de sources, et elle est activée dès le départ.

- **Recherche** trouve des séries par titre. Coller un lien de série dans un champ de recherche fonctionne aussi.
- Les **chapitres** sont listés dans les langues définies dans **Paramètres → Téléchargements → Langues MangaDex** (`en` par défaut ; séparées par des virgules, comme `en, es-la` ; vide pour toutes les langues). Les chapitres hébergés sur d'autres sites et les chapitres sans pages sont laissés de côté.
- Les **pages** viennent des serveurs d'images de MangaDex. **Économiseur de données MangaDex** télécharge à la place des pages plus petites et compressées.
- **Crédits.** Le Téléchargeur affiche MangaDex et les équipes de scantrad, la page de détails indique que les chapitres viennent de MangaDex, et les téléchargements enregistrent l'équipe dans `ComicInfo.xml`.
- **Limites de requêtes.** yomimi espace ses requêtes pour rester sous les limites de MangaDex et attend aussi longtemps que MangaDex le demande quand on lui demande de ralentir. Les grandes séries peuvent mettre un moment à s'afficher.
- Les titres pour adultes ne sont inclus que si **Paramètres → Données → Afficher le contenu pour adultes** est activé.

Désactivez MangaDex avec son interrupteur dans **Paramètres → Téléchargements** ou **Paramètres → Extensions**. yomimi n'est pas affilié à MangaDex ; voir l'[avertissement](../disclaimer).

## Épisodes {#episodes}

Cliquez sur **Télécharger** à côté d'un stream pour télécharger un épisode sans le lire. Les torrents que vous lisez sont aussi téléchargés pendant le visionnage. Ce qu'il advient des fichiers une fois l'épisode terminé dépend de **Garder les fichiers après visionnage** ; voir [Partage](./watching#seeding).

## Calendrier et téléchargement automatique {#schedule-and-auto-download}

**Calendrier** dans la barre latérale propose trois vues.

**Calendrier** montre ce qui est diffusé cette semaine, avec une liste **À rattraper** des épisodes diffusés depuis votre dernier visionnage. **Seulement ma liste** la limite aux séries de votre bibliothèque. **Ajouter au calendrier** enregistre les prochains épisodes de ces séries dans un fichier `.ics`, que les applications comme Google Agenda, Calendrier d'Apple et Outlook peuvent importer. L'enregistrer et l'importer de nouveau met à jour les épisodes déplacés.

**Nouveaux chapitres** liste les nouveaux chapitres des manga que vous lisez ou relisez, et ceux de vos [favoris](#bookmarks). Cliquez sur **Lire** pour ouvrir le premier que vous n'avez pas lu. Les chapitres lus sont grisés, et ils restent listés pendant 60 jours.

yomimi les recherche toutes les 12 heures tant qu'il est ouvert, sur la source où vous lisez chaque titre. Changez cet intervalle à côté de **Vérifier**, de toutes les 3 heures à jamais, ou cliquez sur **Vérifier maintenant**. Pour qu'un manga soit vérifié, choisissez une fois sa série sur une source depuis sa page de détails. La première vérification d'un titre note seulement où il en est : les nouveaux chapitres apparaissent à partir de la suivante.

**Téléchargement auto** télécharge les nouveaux épisodes des séries que vous suivez au fil de leur diffusion. yomimi consulte AniList toutes les 15 minutes. Quand un nouvel épisode d'une série dotée d'une règle est diffusé, il le cherche dans vos extensions anime et télécharge la meilleure version qui passe les filtres de la règle.

Pour ajouter une règle, cliquez sur **Téléchargement automatique** sur la page de détails d'une série en cours de diffusion, ou sur **Ajouter une règle** dans la vue Téléchargement auto. Une règle comporte :

| Option | Description |
| --- | --- |
| Extension | **Toutes les extensions anime**, ou une en particulier |
| Qualité | **Toute qualité**, ou une résolution |
| Doit contenir | Les mots que le nom de la version doit contenir, séparés par des virgules, par exemple un groupe de release |
| Ne doit pas contenir | Les mots qui excluent une version |
| Commencer à l'épisode | Le premier épisode à télécharger |
| Délai après diffusion (minutes) | Le temps d'attente après la diffusion d'un épisode avant de lancer la recherche |

Trois interrupteurs en haut s'appliquent à toutes les règles : **Télécharger automatiquement**, **M'avertir des nouveaux épisodes** et **M'avertir quand un téléchargement commence**. **Vérifier maintenant** lance une vérification tout de suite, et **Activité récente** liste ce qui a été téléchargé ou a échoué.

Pour envoyer plutôt les téléchargements automatiques à votre client torrent ou à votre service debrid, activez **Utiliser pour les téléchargements automatiques** dans ses paramètres.

## Où sont stockés les fichiers {#where-files-are-stored}

**Paramètres → À propos → Chemins** affiche :

- **Données :** la base de données (votre bibliothèque, votre historique et vos paramètres), les extensions installées et les autres données de l'application.
- **Téléchargements :** les torrents et les chapitres de manga enregistrés. Par défaut, il s'agit d'un dossier `downloads` dans le dossier des données. Changez-le dans **Paramètres → Lecture vidéo → Torrents → Dossier de téléchargement** ; le nouveau dossier est utilisé après un redémarrage. Les torrents que vous avez déjà restent dans le dossier où ils ont été enregistrés.
- **ffmpeg** et **Encodeur :** le convertisseur vidéo utilisé.

## Gestionnaire de stockage {#storage-manager}

**Paramètres → Données → Stockage** montre ce que yomimi conserve sur cet ordinateur, sous forme d'une barre divisée entre chapitres enregistrés, cache des pages, autres téléchargements et base de données.

- **Vider le cache** vide le cache des pages.
- **Nettoyer** oublie les téléchargements terminés dont les fichiers ont été déplacés ou supprimés.
- **Chapitres enregistrés par série** liste chaque série qui a des chapitres téléchargés, avec son nombre de fichiers et sa taille. Cliquez sur l'icône de corbeille à côté d'une série, puis sur **Supprimer**, pour retirer ses téléchargements.

Votre bibliothèque et votre historique se trouvent dans la base de données et ne sont jamais supprimés ici.

## Cache des pages {#page-cache}

Les pages de manga que vous lisez en ligne sont conservées sur le disque pour s'ouvrir plus vite la fois suivante. Choisissez la taille maximale dans **Paramètres → Données → Cache des pages** (de 512 Mo à 8 Go, 2 Go par défaut) et videz-le avec **Vider**.
