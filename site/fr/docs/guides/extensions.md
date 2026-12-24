---
title: Extensions
description: Installer, mettre à jour, activer et supprimer des extensions Lua, et utiliser des dépôts d'extensions.
---

# Extensions {#extensions}

yomimi inclut une source de manga intégrée, MangaDex, via l'API officielle de MangaDex (voir [MangaDex intégré](./downloads#built-in-mangadex)). Les extensions servent à le connecter à n'importe quel autre site : une extension manga cherche sur un site et renvoie les chapitres et les images des pages, une [extension de romans](./novels#online-novels) renvoie les chapitres sous forme de texte, et une extension anime renvoie les flux d'un épisode. Chacune est un petit script Lua 5.4 qui tourne dans un bac à sable.

::: warning N'installez que des extensions de confiance
Le projet yomimi ne fournit, ne recommande ni ne vérifie aucune extension ni aucun dépôt tiers, et n'est pas affilié aux sites qu'ils consultent. N'utilisez que des sources que vous avez le droit d'utiliser, et respectez leurs conditions et les lois de votre pays. Voir l'[avertissement](../disclaimer).
:::

Tout ce qui est décrit sur cette page se passe dans **Paramètres → Extensions**.

![Paramètres → Extensions avec les sources intégrées, une extension installée et le champ de dépôt](../../../docs/guides/images/settings-extensions.jpg)

## Installation {#installing}

Il y a trois façons d'installer une extension.

### Depuis un dépôt {#from-a-repository}

Un dépôt est une URL qui sert un fichier `index.json` listant des extensions.

1. Collez l'URL de l'index, par exemple `https://example.com/yomimi/index.json`, dans le champ **Dépôt**.
2. Ses extensions apparaissent en dessous, chacune avec son type, son nom et sa version.
3. Cliquez sur **Installer** à côté de celles que vous voulez.

Quand le dépôt publie une nouvelle version d'une extension que vous avez, son bouton devient **Mettre à jour**. Les extensions que vous avez déjà dans la version listée affichent **Installée**. Cliquez sur le bouton d'actualisation à côté du champ pour recharger l'index.

Les entrées marquées comme contenu pour adultes (affichées avec **18+**) sont masquées sauf si **Paramètres → Données → Afficher le contenu pour adultes** est activé.

### Depuis une URL {#from-a-url}

Collez un lien vers un fichier `.lua` dans le champ sous **Installées** et appuyez sur <kbd>Enter</kbd> ou cliquez sur **Installer**.

### Depuis un fichier {#from-a-file}

Cliquez sur **Depuis un fichier** et choisissez un fichier `.lua` sur votre ordinateur. C'est le moyen le plus rapide d'essayer une extension que vous êtes en train d'écrire.

Installer une extension qui a le même `id` qu'une extension que vous avez déjà la remplace.

## Gérer les extensions installées {#managing-installed-extensions}

La liste **Installées** affiche le type, le nom, l'id et la version de chaque extension.

- **Désactivez** une extension avec son interrupteur pour ne plus l'utiliser sans la supprimer.
- **Désinstallez**-la avec l'icône de corbeille, puis confirmez.
- **Rechargez** avec le bouton d'actualisation à côté de **Depuis un fichier**, après avoir modifié le fichier d'une extension sur le disque.

Si une extension ne se charge pas, son erreur s'affiche en rouge sous son nom.

Les extensions installées sont stockées dans le dossier `extensions`, à l'intérieur du dossier de données de yomimi. **Paramètres → À propos → Chemins** indique où il se trouve.

## Utiliser les extensions {#using-extensions}

Une fois installée, une extension apparaît dans le menu **Source** des pages de détails de son type : les extensions manga sur les manga, les extensions anime sur les anime. Si aucune extension de ce type n'est installée, la page de détails l'indique.

La première fois que vous ouvrez un manga avec une source, yomimi y cherche le titre et peut vous demander **Laquelle de ces séries est la bonne ?** Votre choix est mémorisé. Utilisez **Changer de correspondance** pour choisir un autre résultat.

## Déplacer des titres vers une autre source {#moving-titles}

Quand un site ferme ou qu'une extension ne marche plus, **Paramètres → Extensions → Déplacer des titres vers une autre source** bascule vos manga en une fois :

1. Choisissez la source de départ. Elle peut être déjà désactivée ou désinstallée. Le nombre indique combien de titres de la bibliothèque et de [favoris](./downloads#bookmarks) y sont associés.
2. Choisissez la source d'arrivée et cliquez sur **Chercher les correspondances**. yomimi y cherche chaque titre.
3. Vérifiez la liste. Les titres portant exactement le même nom sont cochés ; pour les autres, choisissez la bonne série dans le menu. La ligne en dessous indique jusqu'où va la nouvelle source, en rouge si elle est en retard sur vous.
4. Cliquez sur **Déplacer**. Les titres non cochés restent où ils sont.

Votre progression, votre historique et vos chapitres téléchargés ne changent pas.

## Ce que peuvent faire les extensions {#what-extensions-can-do}

Le bac à sable limite les extensions :

- Elles peuvent faire des requêtes HTTP et HTTPS, analyser du HTML et du JSON, et écrire des messages dans le journal.
- Elles n'ont pas accès à vos fichiers, ne peuvent pas lancer de programmes et ne peuvent pas charger d'autre code.
- Chaque appel a 60 secondes pour se terminer, et chaque script peut utiliser jusqu'à 64 Mo de mémoire.

Pour écrire la vôtre, voir [Écrire des extensions](./writing-extensions).
