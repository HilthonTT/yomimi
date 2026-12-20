## What this changes

<!-- A short description of the change and why it's needed. -->

Closes #<!-- issue number, if any -->

## How I tested it

<!-- OS, steps you followed, and what you checked. For UI changes, add before/after screenshots. -->

## Checklist

- [ ] I read [CONTRIBUTING.md](https://github.com/HilthonTT/yomimi/blob/main/CONTRIBUTING.md)
- [ ] `cargo test --workspace --exclude yomimi-ui` passes
- [ ] Both clippy commands from CONTRIBUTING.md pass with no warnings
- [ ] New UI text uses `t()` / `tf()` and has an English entry in `src/i18n/en.rs`
- [ ] New Tauri commands: I ran `python3 scripts/gen-remote-dispatch.py`
- [ ] Database changes are in a new migration in `crates/store/migrations/`
- [ ] User-facing changes are documented in `site/docs/` or the README
- [ ] This PR doesn't add built-in sources or links to media (see the [disclaimer](https://github.com/HilthonTT/yomimi/blob/main/DISCLAIMER.md))

<!-- Tick the boxes that apply. If one doesn't apply to your change, tick it or remove it. -->
