# Contributing to yomimi

Thanks for helping out. Bug reports, fixes, translations, docs and extensions are all welcome.

## Before you start

- **Bugs:** open an issue with your OS, the yomimi version (Settings → About) and steps to reproduce.
  Logs and screenshots help.
- **Features:** open an issue first for anything larger than a small fix, so we can agree on the
  approach before you spend time on it.
- **Scope:** yomimi does not ship, host or link to any media. Pull requests that add built-in
  sources for sites other than MangaDex's official API, or that bundle links to unlicensed content,
  won't be merged. Sources for other sites belong in [extensions](extensions/README.md) that users
  install themselves. See the [disclaimer](DISCLAIMER.md).

## Setting up

Follow [Building](README.md#building) in the README to install Rust, Trunk, the Tauri CLI and your
platform's dependencies, then:

```bash
./scripts/fetch-ffmpeg.sh   # once
cargo tauri dev
```

You'll need your own AniList API client to log in; see [AniList login](README.md#anilist-login).

To try the reader and player without real sources, run the demo server and install the demo
extensions from `scripts/demo-source/` in **Settings → Extensions**:

```bash
python3 scripts/demo-source/serve.py
YOMIMI_EXTENSIONS_ALLOW_LOCAL=1 cargo tauri dev   # extensions can't reach localhost otherwise
```

The [project layout](README.md#project-layout) table explains what lives where.

## Before opening a pull request

CI runs these on every pull request; please run them locally first:

```bash
cargo test --workspace --exclude yomimi-ui
cargo test -p yomimi-media --test pipeline -- --ignored
cargo clippy --workspace --exclude yomimi-ui --all-targets -- -D warnings
cargo clippy -p yomimi-ui --target wasm32-unknown-unknown -- -D warnings
cargo deny check   # cargo install cargo-deny
cargo test -p yomimi-ui
trunk build --release --cargo-profile ui-release
```

Also check that:

- **New Tauri commands** are reflected in the remote-access dispatcher: run
  `python3 scripts/gen-remote-dispatch.py` (a test fails if you forget).
- **Database changes** go in a new numbered file in `crates/store/migrations/`. Never edit a
  migration that has already been released.
- **UI text** goes through `t("key")` / `tf("key", &[..])` from `src/i18n/`, never hard-coded.
  Add the English string to `src/i18n/en.rs`; French (`fr.rs`) and Japanese (`ja.rs`) entries are
  welcome but optional, since missing keys fall back to English. `cargo test -p yomimi-ui` fails if a
  key used in the interface has no English text.
- **User-facing changes** are reflected in the docs under `site/docs/` and, if relevant, the README.

## Commits and pull requests

Commit messages follow [Conventional Commits](https://www.conventionalcommits.org/), with the area
in parentheses:

```
feat(downloader): bookmarks for series from any source
fix(i18n): use the chosen language in async code
docs(readme): add important notice about media content
```

Common types are `feat`, `fix`, `docs`, `ci`, `refactor` and `test`. Keep each pull request focused
on one change, describe what it does and how you tested it, and add screenshots for UI changes.

## Translations

The interface is available in English, French and Japanese. To improve a translation, edit
`src/i18n/fr.rs` or `src/i18n/ja.rs`. To add a language, add a file with its table, a match arm in
`table` in `src/i18n/mod.rs` and an entry in `LANGUAGES`. Keep `{0}`, `{1}`… placeholders intact;
`cargo test -p yomimi-ui` checks them.

## Extensions

Extensions are written in Lua and documented in [extensions/README.md](extensions/README.md). They
are distributed by their authors, not in this repository.

## License

By contributing, you agree that your contributions are licensed under the [MIT License](LICENSE).
