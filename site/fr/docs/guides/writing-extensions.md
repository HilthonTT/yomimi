---
title: Écrire des extensions
description: Le format des extensions yomimi, l'API Lua, les dépôts et comment tester une extension en local.
---

# Écrire des extensions {#writing-extensions}

Une extension est un fichier Lua 5.4 qui renvoie une table. Le plus rapide pour commencer est de copier l'un des modèles du dépôt et de le modifier :

- [`template-manga.lua`](https://github.com/HilthonTT/yomimi/blob/main/extensions/template-manga.lua) : recherche, liste des chapitres et images des pages.
- [`template-novel.lua`](https://github.com/HilthonTT/yomimi/blob/main/extensions/template-novel.lua) : recherche, liste des chapitres et texte des chapitres.
- [`template-anime.lua`](https://github.com/HilthonTT/yomimi/blob/main/extensions/template-anime.lua) : flux candidats pour un épisode.

Installez ensuite votre fichier depuis **Paramètres → Extensions → Depuis un fichier**. Après l'avoir modifié, cliquez sur le bouton de rechargement dans la même section.

N'écrivez d'extensions que pour des sites que vous avez le droit d'utiliser, et respectez leurs conditions et les lois de votre pays.

## Structure du module {#module-shape}

| Champ | Obligatoire | Description |
| --- | --- | --- |
| `id` | oui | Unique. Lettres, chiffres, `-` et `_` uniquement. Installer un autre fichier avec le même id le remplace. |
| `name` | non | Nom affiché. Vaut `id` par défaut. |
| `kind` | oui | `"manga"` ou `"anime"`. |
| `version` | oui | N'importe quelle chaîne. La liste du dépôt propose une mise à jour quand elle change. |
| `headers` | non | En-têtes ajoutés à chaque requête que yomimi fait pour cette source, images des pages et flux compris. |

## Extensions manga {#manga-extensions}

Une extension manga fournit trois fonctions :

| Fonction | Renvoie |
| --- | --- |
| `search(query)` | `{ { id, title, cover? } }` |
| `chapters(entry_id)` | `{ { id, number, title?, volume?, group?, date? } }`, dans n'importe quel ordre |
| `pages(chapter_id)` | Les URL des images dans l'ordre de lecture, ou des tables `{ url, headers }` pour les pages qui ont besoin de leurs propres en-têtes |

Elle peut aussi accepter des liens collés. Listez les sites dans `hosts` et ajoutez `resolve_url(link)`. Quand quelqu'un
colle un lien vers l'un de ces sites (sous-domaines compris) dans **Télécharger des manga**, yomimi appelle
`resolve_url` avec ce lien. Renvoyez `{ id, title, cover?, chapter? }`, où `id` est l'id de série que
prend `chapters`, et `chapter` est défini quand le lien pointe vers un chapitre précis. Renvoyez `nil` pour les liens
qui ne mènent ni à une série ni à un chapitre.

```lua
  hosts = { "example.com" },

  resolve_url = function(link)
    local path = link:match("^https?://[^/]+(/manga/[^/?#]+)")
    if not path then return nil end
    local doc = http.get(url.join(BASE, path))
    return {
      id = path,
      title = doc:select_one("h1"):text(),
      chapter = link:match("(/manga/[^/]+/chapter/[^/?#]+)"),
    }
  end,
```

Un exemple abrégé, tiré du modèle :

```lua
local BASE = "https://example.com"

return {
  id = "my-manga-source",
  name = "My manga source",
  kind = "manga",
  version = "1.0.0",
  headers = { Referer = BASE .. "/" },

  search = function(query)
    local res = http.get(BASE .. "/search?q=" .. url.encode(query))
    if not res.ok then error("search failed: HTTP " .. res.status) end
    local results = {}
    for _, card in ipairs(res:select(".result")) do
      local link = card:select_one("a")
      if link then
        table.insert(results, { id = link:attr("href"), title = link:text() })
      end
    end
    return results
  end,

  chapters = function(entry_id)
    local doc = http.get(url.join(BASE, entry_id))
    local out = {}
    for _, row in ipairs(doc:select(".chapter-list a")) do
      local number = tonumber((row:text()):match("([%d%.]+)"))
      if number then
        table.insert(out, { id = row:attr("href"), number = number })
      end
    end
    return out
  end,

  pages = function(chapter_id)
    local doc = http.get(url.join(BASE, chapter_id))
    local pages = {}
    for _, img in ipairs(doc:select(".reader img")) do
      table.insert(pages, url.join(BASE, img:attr("data-src") or img:attr("src")))
    end
    return pages
  end,
}
```

## Extensions de romans {#novel-extensions}

Une source de romans est une extension manga (`kind = "manga"`) avec une fonction `text(chapter_id)` à la place de `pages`. Ses chapitres s'ouvrent dans la [liseuse de romans](./novels).

| `text` renvoie | Description |
| --- | --- |
| Une chaîne | Le HTML du chapitre. Du texte brut convient aussi, avec un paragraphe par ligne. |
| `{ html, url }` | La même chose, avec l'adresse de la page d'origine, pour que les liens et images relatifs fonctionnent |

```lua
  text = function(chapter_id)
    local page = url.join(BASE, chapter_id)
    local body = http.get(page):select_one(".chapter-text")
    return { html = body and body:inner_html() or "", url = page }
  end,
```

yomimi retire les scripts, les styles et tout ce qui n'est ni du texte ni une image : inutile de nettoyer le HTML. Indiquez `language` sur les chapitres, par exemple `"en"`, pour que la [lecture à voix haute](./novels#reading-aloud) choisisse la bonne voix. Les liens collés fonctionnent comme pour les sources de manga, avec `hosts` et `resolve_url`.

## Extensions anime {#anime-extensions}

Une extension anime fournit une seule fonction, `episode(q)`. La table `q` décrit l'épisode que yomimi veut :

| Champ | Signification |
| --- | --- |
| `anilist_id`, `mal_id` | Les ID de la série |
| `titles` | Romaji, anglais, natif et synonymes |
| `episode` | Numéro de l'épisode dans la saison |
| `absolute_episode` | Numéro de l'épisode compté sur toutes les saisons, quand il est connu |
| `total_episodes` | Nombre d'épisodes de la série |
| `resolution` | La résolution préférée définie dans les paramètres, par exemple `"1080"` |

Elle renvoie une liste de flux candidats :

| Champ | Obligatoire | Description |
| --- | --- | --- |
| `title` | oui | Affiché dans la liste des flux |
| `url` | oui | Le lien magnet, l'URL du `.torrent` ou l'URL de la vidéo |
| `kind` | oui | `"magnet"`, `"torrent"` (une URL de `.torrent`) ou `"direct"` (une URL de vidéo HTTP) |
| `seeders` | non | Nombre de seeders |
| `size` | non | Taille en octets |
| `resolution` | non | Par exemple `"1080"` |
| `file_hint` | non | Aide à choisir le bon fichier dans un torrent groupé. Sans lui, yomimi cherche le numéro de l'épisode dans les noms de fichiers. |
| `headers` | non | En-têtes pour ce flux |

## API Lua {#lua-api}

Le bac à sable fournit les bibliothèques `string`, `table`, `math`, `utf8` et `coroutine`. Il n'y a ni `io`, ni `os`, ni `require`, ni `load`, ni accès aux fichiers. Chaque appel a 60 secondes pour se terminer et le script dispose de 64 Mo de mémoire.

### `http` {#http}

```lua
local res = http.get(url, { headers = { ... } })
local res = http.post(url, body, { headers = { ... }, form = { ... } })
```

`body` est une chaîne, une table (envoyée en JSON) ou `nil`. Seules les URL `http` et `https` sont autorisées. Les requêtes expirent au bout de 20 secondes et les corps sont limités à 16 Mo.

| Membre de la réponse | Description |
| --- | --- |
| `res.status`, `res.ok`, `res.url` | Le code de statut, s'il est en 2xx, et l'URL finale après les redirections |
| `res.body` / `res:text()` | Le corps sous forme de chaîne |
| `res:header(name)` | Un en-tête de la réponse, sans tenir compte de la casse |
| `res:json()` | Le corps décodé en valeurs Lua |
| `res:select(css)` / `res:select_one(css)` | Sélection CSS sur le corps interprété comme HTML |

### `html` {#html}

`html.parse(str)` renvoie un document avec `:select(css)`, `:select_one(css)` et `:text()`. Les éléments ont `:text()`, `:attr(name)`, `:html()`, `:inner_html()`, `:select(css)` et `:select_one(css)`.

### Autres fonctions {#other-functions}

| Fonction | Description |
| --- | --- |
| `json.decode(str)` / `json.encode(value)` | Conversion JSON |
| `url.encode(str)` | Encode un composant de requête en pourcentage |
| `url.join(base, relative)` | Résout une URL relative |
| `log(msg)` / `print(msg)` | Écrit dans le journal de l'application |

Levez des erreurs avec `error("message")`. Le message s'affiche dans l'application.

## Publier un dépôt {#publishing-a-repository}

Un dépôt est n'importe quelle URL qui sert un `index.json` comme celui-ci :

```json
[
  {
    "id": "my-source",
    "name": "My Source",
    "kind": "manga",
    "version": "1.0.0",
    "file": "my-source.lua",
    "nsfw": false
  }
]
```

- `file` est relatif à l'URL de l'index, ou une URL absolue.
- Les entrées avec `"nsfw": true` sont masquées sauf si **Afficher le contenu pour adultes** est activé.
- Augmentez `version` quand vous modifiez une extension pour que la mise à jour soit proposée aux utilisateurs.

N'importe quel hébergement statique convient, par exemple GitHub Pages ou l'URL brute d'un fichier. Les utilisateurs ajoutent l'URL de l'index sous **Paramètres → Extensions → Dépôt**. Voir [`index.example.json`](https://github.com/HilthonTT/yomimi/blob/main/extensions/index.example.json) dans le dépôt.

## Tester sans vraie source {#testing-without-a-real-source}

Le dépôt inclut un serveur de test local et trois extensions pour celui-ci dans [`scripts/demo-source/`](https://github.com/HilthonTT/yomimi/tree/main/scripts/demo-source). Il génère des pages de manga numérotées et des épisodes de test de 2 minutes avec ffmpeg, si bien qu'aucun vrai manga ni anime n'est utilisé.

```sh
python3 scripts/demo-source/serve.py
```

Laissez-le tourner, puis installez `demo-manga.lua`, `demo-novel.lua` et/ou `demo-anime.lua` depuis **Paramètres → Extensions → Depuis un fichier**.

Les extensions ne peuvent joindre que des adresses publiques sur Internet, ni cet ordinateur ni les autres appareils de votre réseau. Il en va de même pour les liens de pages et de flux qu'elles renvoient : ce doivent être des liens `http` ou `https` vers des adresses publiques (ou des liens `magnet` pour `kind = "magnet"`). Une page avec un autre lien fait échouer le chapitre, et les autres flux sont ignorés. Pour qu'elles puissent joindre le serveur de test, lancez yomimi avec `YOMIMI_EXTENSIONS_ALLOW_LOCAL=1`, par exemple `YOMIMI_EXTENSIONS_ALLOW_LOCAL=1 cargo tauri dev`.

- **Manga :** n'importe quel manga liste quatre chapitres de test. Le chapitre 2 contient une double page, et le chapitre 4 utilise des pages hautes pour le mode défilement continu.
- **Roman :** n'importe quel manga ou roman liste cinq chapitres de test, chacun avec une image.
- **Anime :** n'importe quel épisode propose un flux direct. Chaque épisode a deux pistes audio silencieuses et deux pistes de sous-titres (English et Signs), et met quelques secondes à se générer la première fois.

## Débogage {#debugging}

- Si une extension ne se charge pas, l'erreur apparaît sous elle dans **Paramètres → Extensions**.
- Les erreurs levées pendant une recherche ou une recherche de flux s'affichent dans l'application.
- `log()` et `print()` écrivent dans le journal de l'application, que vous pouvez ouvrir depuis **Paramètres → À propos**. Voir [Dépannage](../troubleshooting#getting-logs).
