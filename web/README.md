# ChromaChord website

Static landing page for ChromaChord, styled after [localsend.org](https://localsend.org/).
No build step, no framework, no external requests: fonts, icons, and mockups are
all bundled in this folder.

## Preview

Open `index.html` directly, or serve the folder locally:

```sh
python -m http.server 8080 --directory web
# then open http://localhost:8080
```

## What is included

- Responsive light/dark landing page with the same section flow and motion as
  LocalSend: hero with an Android phone mockup, stats, features, a dedicated
  chromatic tuner section with a tuner mockup, animated "How It Works" steps,
  "Built With", community links, live chord preview, FAQ, and footer. The logo
  and app icon come from the Android APK's wordmark.
- Every download button points to
  <https://github.com/ArmaRizki/ChromaChord/releases/latest>, which redirects
  to the latest GitHub Release (currently `v1.3.0`).
- English and Indonesian copy with a searchable language switcher. The first
  visit follows the browser language (`id` → Indonesian); a manual choice is
  remembered in `localStorage`.
- Theme toggle that follows `prefers-color-scheme` until the visitor picks a
  theme, also remembered in `localStorage`.
- Interactive Web Audio chord preview (C, G, Am, F) generated in the browser,
  with SVG guitar diagrams that redraw for each chord. No audio is sent
  anywhere.
- `prefers-reduced-motion` support and keyboard/Escape handling for menus.

## Files

| Path | Purpose |
| --- | --- |
| `index.html` | Page markup and inline SVG icons |
| `css/style.css` | Theme tokens, layout, animations, responsive rules |
| `js/main.js` | Translations, theme/language/menu logic, chord preview synth |
| `assets/logo.png` | Transparent ChromaChord wordmark (from the APK logo) used in the navbar and footer |
| `assets/icon.png` | ChromaChord app icon (from the APK/store icon) used in the install step and as touch icon |
| `favicon.png` | Browser tab icon made from the wordmark |
| `assets/hero-mobile.png` | Android phone mockup shown in the hero |
| `assets/fonts/` | Self-hosted Inter (latin + latin-ext), copied from LocalSend |

The wordmark is derived from `chromachord/design/wordmark.png`, flattened to the
brand blue `#03A0D3` (Chroma) and grey `#6B6A78` (Chord) with a transparent
background. The app icon is `chromachord/store/play-icon-512.png`.

## Editing

- **Colors:** edit the CSS custom properties in `:root` (light) and `.dark`
  at the top of `css/style.css`. Brand blue is `#03A0D3`; the site uses
  `#027EA6` / `#7FD3F0` for accessible text contrast.
- **Copy / translations:** each translatable element has a `data-i18n` key in
  `index.html`; both English (`en`) and Indonesian (`id`) strings live in the
  `I18N` object in `js/main.js`.
- **Download links:** all download CTAs use the `/releases/latest` URL, so new
  GitHub Releases are picked up automatically. If the repository or owner
  changes, update the links in `index.html`.
- **Release version on the stats card:** the hero stats card shows `1.3.0` as
  static text; update it with each release if desired.
- **Tuner/demo chord data:** `CHORDS` in `js/main.js` holds the frequencies and
  guitar fret shapes used by the live preview.

## Deploying

The folder is ready for any static host:

- **GitHub Pages:** publish the `web/` directory (for example with a Pages
  workflow or a `gh-pages` branch).
- **Cloudflare Pages / Netlify / Vercel:** point the project at `web/` with no
  build command and no output directory override.
