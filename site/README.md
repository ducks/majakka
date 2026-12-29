# Majakka field manual

The source lives in site/. The generator uses Python 3.11+ and only
standard library modules. Run these commands from the repository root.

    make site-build
    make site-preview

Open http://127.0.0.1:8176/ and stop the server with Ctrl+C. To use
another port, set SITE_PORT=8180. Rebuild to see edits. The site and
site-dev aliases follow the same conventions as Everyware and Yhteys.

## Output and fonts

- make site builds dist/site/ for review.
- make site-public builds the same files in dist/site-public/ with
  self-hosted Vault Alarm, Atkinson Hyperlegible and Berkeley Mono.
  Preview it with python3 site/serve.py 8177 --public.
- dist/site-proofs/ holds review captures outside both web roots.

Builds replace only the selected generated web root. Serve from a domain
root with directory indexes and a custom /404.html error document that
retains HTTP status 404. All internal paths start with a slash. No API,
reader, node, external font request or indexing service is required.

The default font input is ~/Downloads/Majakka-Starter.zip. Override
MAJAKKA_KIT for another archive or set MAJAKKA_FONTS to an external
folder containing the three regular WOFF2 files. Their basenames are
vault-alarm-regular, atkinson-hyperlegible-regular and berkeley-mono-regular.
Add atkinson-hyperlegible-bold.woff2 there or set ATKINSON_BOLD to a
separate bold file. The default bold path uses the owner's extracted
Atkinson Hyperlegible Web Fonts package under ~/dev/fonts/atkinson.
The build fails on missing regular faces and warns if bold is unavailable.
Use the browser check after replacing fonts.

Keep the archives, private files, generated output and reference captures out of
Git. Never serve the checkout or starter kit.

## Deployment

GitHub Pages serves https://majakka.getmoist.dev/ from ducks/majakka.
Name.com points the majakka CNAME at ducks.github.io. The Pages workflow
builds on main when site files, the two guide fixtures or the workflow
change. It also supports manual dispatch. Only the checked dist/site-public/
directory is deployed.

The workflow decodes four base64 repository secrets into a temporary
font directory. VAULT_ALARM_WOFF2, ATKINSON_HYPERLEGIBLE_WOFF2,
ATKINSON_BOLD_WOFF2 and BERKELEY_MONO_WOFF2 each hold one webfont.
Check the live fonts and guide after changing them.

## Editing

The page bodies in pages/ are HTML partials. build.py supplies common
navigation, the article heading, folio, description, canonical URL and
next link via layout.html. Routes are ordinary documents.

- / uses home.html and the two coastal plates.
- /how-it-works/ follows a fictional address through a change.
- /guide/ starts a temporary address book using the repository fixtures.
- /sources/ explains the limits of each type of evidence.
- /commands/ covers CLI arguments, results and errors.
- /research/ covers the lighthouse test and separate node observation.
- /404.html links back to the cover and guide.

To add an article, create pages/slug.html, add an ordered PAGES entry
in build.py, link it from an existing page and add its route to
browser.cjs. Give it a unique description and a next page. Avoid manual
H1s, fragment links and remote embeds. Keep the cover separate.

Wrap a command in pre and code elements and escape HTML characters.
Preserve shell newlines. Copy controls appear when the clipboard API is
available. The checker validates the install command and runs the remaining guide
blocks outside the checkout, followed by the Bash and
Nushell reference examples and the lighthouse demo. Extend examples()
in check.py for additional blocks. Use trusted offline fixtures only.
Set MAJAKKA_BIN_DIR to test an installed binary instead of the local
release build. Keep CLI documentation aligned
with the binary's --help and the evidence under research/ and docs/.

Edit the mark in assets/lighthouse.svg and check the cropped sibling
favicon.svg at 16px and 32px. The generator inlines the logo and
assets/process.svg. Both inherit the page palette. The supplied WebP
plates and grain tiles are unchanged. Update the day and night variables
in assets/site.css together with the script-free dark media rule. Edit
assets/theme.js for preference storage and reset behavior.

## Verification

Use stable Rust with the locked dependency cache, jq, Bash and Nushell
for make site-check. Browser tests also use Node 24, npm and Chromium.

    npm ci --prefix site
    site/node_modules/.bin/playwright install chromium
    make site-test

Set CHROMIUM to a compatible executable to use a local browser. Checks
run on temporary loopback ports, refuse automatic external requests and
exercise direct routes, history, reload, keyboard focus, storage denial,
theme persistence, clipboard, script-free navigation and nested 404s.
The test checks computed font families and loaded faces, responsive
widths, active plate requests and SVG caption bounds. Axe checks WCAG
2.0 and 2.1 A and AA rules at 320 and 1536 in both kit themes. Automated
checks do not certify accessibility.

Inspect dist/site-proofs/home-day-1536.png, home-night-390.png,
guide-day-320.png and favicon.png. The full kit matrix covers both
themes at 320, 390, 768, 1024, 1280, 1536, 1920 and 2560 CSS pixels. A
768 × 512 viewport checks reflow equivalent to 200% zoom on 1536 × 1024.
Browser checks run against the public build. At desktop size the live
Vault Alarm title has rounder corners than the generated reference.
The real Atkinson bold actions are wider than synthetic proof type.
The guide is longer because it contains executable steps and copy controls.
