---
title: Télécharger
description: Téléchargez yomimi pour Windows, macOS ou Linux.
---

# Télécharger {#download}

yomimi est une application de bureau pour lire des mangas et regarder des animés, avec synchronisation AniList. Elle inclut une source MangaDex intégrée qui utilise l'API officielle de MangaDex ; les autres sites passent par des extensions Lua que vous ajoutez vous-même. Lisez d'abord l'[avertissement](./docs/disclaimer).

Le bouton correspondant à votre système est mis en avant. Chaque fichier provient de la dernière version publiée sur GitHub.

<DownloadPicker />

## Après le téléchargement {#after-downloading}

Les builds ne sont pas encore signés, donc Windows et macOS affichent un avertissement la première fois que vous ouvrez yomimi. [Installation et configuration](./docs/getting-started#install) explique comment le passer sur chaque système, puis comment connecter AniList et ajouter des sources.

## Vérifier un téléchargement {#verify-a-download}

Quand une version inclut des sommes de contrôle SHA-256, elles sont liées dans le tableau ci-dessus. Comparez-en une avec la somme de contrôle de votre fichier :

::: code-group

```sh [Linux]
sha256sum yomimi-linux-x86_64.AppImage
```

```sh [macOS]
shasum -a 256 yomimi-macos-*.dmg
```

```powershell [Windows]
Get-FileHash .\yomimi-windows-x64-setup.exe -Algorithm SHA256
```

:::

## Compiler depuis les sources {#build-from-source}

Pour compiler yomimi vous-même, consultez [Building](https://github.com/HilthonTT/yomimi#building) dans le README. Il vous faut Rust, Trunk et la CLI Tauri.

## Nouveautés {#what-s-new}

Les notes de chaque version se trouvent dans le [journal des modifications](./changelog).
