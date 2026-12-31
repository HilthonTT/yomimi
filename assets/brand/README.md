# Brand

Sticker-style bubble lettering in the app's indigo accent.

| File | Use |
|---|---|
| `logo.svg` / `logo.png` | Wordmark with the よみみ subtitle (README, website, banner) |
| `mark.svg` / `mark.png` | App icon, with the white sticker edge |
| `mark-flat.svg` | Small sizes (favicon, sidebar), no sticker edge |
| `banner.svg` / `banner.png` | README and website header |
| `social-preview.png` | Link previews, 1280 × 640: GitHub (Settings → General → Social preview) and the website |

`scripts/brand-png.sh` draws all of these again: the SVGs with `scripts/brand.py`, the PNGs with Chrome.
Change the social preview in `scripts/social-preview.html`. It uses
`home.png` and `search.png` from `docs/screenshots`, so render it again when those change.

The app icons in `src-tauri/icons` are generated from `src-tauri/app-icon.png` with `cargo tauri icon`, by the same script.

The よみみ subtitle is drawn from M PLUS Rounded 1c Bold (SIL Open Font License), converted to paths in `scripts/brand.py`.
