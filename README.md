# Majakka

A local address book for Freenet. Find a site in a directory snapshot,
give its exact contract and path a private name, then see what changed
when the directory moves on. Native Atlas sync, directory fetch and private-lab
publication are explicit network operations. All lookups stay offline.

## Install

On x86-64 Linux with Rust 1.95 or newer and a C toolchain, run

    cargo install majakka --locked
    majakka --help

Make sure Cargo's bin directory (normally ~/.cargo/bin) is on PATH.
The examples below use files from https://github.com/ducks/majakka.
Run them from the repository root.

## Signed directories

Run make portable from the checkout for an offline, two-profile example.
See docs/portable.md for the signed format, key recovery and copyable
Bash and Nushell walkthroughs. The verified crates.io binary 20261229.0.0
has Atlas, file source and pin commands. It lacks the directory command
group. Use make build and run target/debug/majakka from this checkout.

See docs/follow.md to follow a signed directory over Freenet. Run make
follow for the simulated gateway or make follow-walk for the two shell
examples. The separate make follow-live target starts disposable peers
inside an isolated Linux network namespace. It requires the lab tools.

Use directory export with explicit public names to share a signed snapshot.
Plain export dumps private profile data. Keep it local. Back up an existing
profile before directory trust upgrades v1 to v2 or follow upgrades to v3.

## Read Atlas directly

Use a fresh profile and a loopback IP and port you have explicitly
confirmed for Freenet's native command API. Read docs/reader-probe.md
before connecting. A node can contact peers and change its cache.
The supplied invitation pins a public root and pointer. It contains no
listings. The first node test and offline replay are documented in
docs/reader-probe.md. Refresh an older cache with an explicit sync to
include newly supported app routes and trailing-slash addresses.

    export MAJAKKA_HOME=$(mktemp -d)
    majakka init
    majakka source add atlas --node "${NODE:?set IP:PORT}" \
      --atlas config/atlas.json
    majakka doctor

Only run the next block when you intend to make the two read requests.

    majakka sync
    majakka search chat

Choose an exact ID from search. Inspect the address before pinning.

    majakka show "${ID:?set the candidate ID}"
    majakka pin "$ID" --as chat
    majakka resolve chat --offline
    majakka changes

Repeat majakka sync and majakka explain chat to review a change. With
multiple sources specify majakka sync atlas. Bare sync requires exactly
one configured source. No curator credentials, exports or atlasctl needed.

## Run the lighthouse test

From this directory on x86-64 Linux with stable Rust, Make and Python 3.11+,
run the following. A cold build needs crates.io. A temporary build directory helps on machines with
little disk space. The SDK dependency tree requires Rust 1.95 or later.

    export CARGO_TARGET_DIR=$(mktemp -d)
    make check
    make release-build
    make demo
    make bench

Without CARGO_TARGET_DIR builds go to target. See research/demo.json for
recorded evidence. make demo creates a new temporary profile each time
and writes demo.json under the build directory. The reader links the
Freenet SDK and Atlas verification code. No separate SDK installation or Yhteys is required.
For cached dependencies set CARGO_NET_OFFLINE=true.

## Try it in Bash

After make build, run from the repo root with jq installed. This example
deliberately starts with a populated file. The demo starts empty.

    set -eu
    export MAJAKKA_HOME=$(mktemp -d)
    m="${CARGO_TARGET_DIR:-target}/debug/majakka"
    "$m" init
    cp fixtures/coast.json "$MAJAKKA_HOME/list.json"
    "$m" source add coast --file "$MAJAKKA_HOME/list.json"
    "$m" sync coast
    "$m" search 'terminal chat'
    id=$("$m" search 'terminal chat' --json |
      jq -er '.result[] | select(.listing.origin=="north") | .id')
    "$m" show "$id"
    "$m" pin "$id" --as moist/tributary
    "$m" resolve moist/tributary --offline
    cp fixtures/updated.json "$MAJAKKA_HOME/list.json"
    "$m" sync coast
    "$m" changes
    review=$("$m" explain moist/tributary --json)
    echo "$review" | jq .result
    "$m" doctor

After reviewing the change, accept that exact proposal once.

    "$m" pin "$(jq -r .result.latest.id <<<"$review")" \
      --as moist/tributary --expect "$(jq -r .result.token <<<"$review")"
    "$m" resolve moist/tributary --json
    "$m" export > "$MAJAKKA_HOME/backup.json"

Try both upstream specimens or render a private, script-free directory
into a fresh folder. Keep the whole folder private. It contains addresses,
listing titles, descriptions and origins, plus available source evidence,
observation times and personal trust details such as accepted checkpoints.
The pages work offline. They do not save the linked sites or refresh when
listings change.

    "$m" source add atlas --file fixtures/atlas.json --format atlas
    "$m" source add notes --file fixtures/collection.json --format yhteys
    "$m" sync atlas
    "$m" sync notes
    "$m" search '' --json |
      python3 scripts/directory.py "$MAJAKKA_HOME/pages"

Open the generated index.html locally. Do not publish the examples.

## Nushell

Run after make build with the binary on PATH, from this directory.

    $env.MAJAKKA_HOME = (mktemp -d)
    majakka init
    majakka source add coast --file fixtures/coast.json
    majakka sync coast
    let hits = (majakka search chat --json | from json).result
    let rows = ($hits | where listing.origin == "north")
    if ($rows | length) != 1 { error make {msg: "Review matches"} }
    let id = $rows.0.id
    majakka show $id
    majakka pin $id --as moist/tributary
    majakka resolve moist/tributary --json | from json | get result

## Contract

Profile order is absolute MAJAKKA_HOME, XDG_DATA_HOME/majakka,
then ~/.local/share/majakka. init is idempotent. Source names use one
segment. Aliases use slash-separated segments of 1–40 lowercase ASCII
letters, digits or hyphens, 80 bytes total. Search is a case-insensitive
substring of title, description or origin. Only full candidate IDs
select rows. No popularity ranking or fuzzy alias resolution.

Place --json last for one schema 1 object with result or error and
diagnostics on stderr. Search returns an array, show a single candidate,
resolve a pin report, explain the report with accepted, previous and
latest, changes an array including possible competing recommendations.
Doctor hides paths and endpoints. Plain export is the private state as JSON.
No URL generation. See docs/trust.md for format, validation and limits.

|Exit|Meaning|
|---|---|
|0|Success, including multiple search hits|
|2|No match, unknown source or stale candidate|
|3|Missing local pin|
|4|Multiple sources for bare sync or candidate ID collision|
|5|Blocked replacement, untrusted signer, stale preview, disputed revision, busy profile or source conflict|
|6|Unsupported input, schema or arguments|
|7|Operational error including missing profile or file|
|8|Node connection, read or timeout failure|
|9|Unexpected, empty or incompatible response|
|10|Directory signature, pointer or index verification failed|
|11|Signed pointer withdrawal|

## Other builds

    nix develop -c make check
    docker build -t majakka-local .
    docker run --rm --network none majakka-local

The locked flake supplies the development tools. Docker uses mutable
build and runtime tags and runs the demo as UID 65534. No release target
publishes anything. See research/landscape.md, research/baseline.md,
research/specimens.md, docs/adr/0001-reader-boundary.md and
docs/reader-probe.md. The initial verdict and measurements are in research/review.md. See
docs/adr/0002-native-atlas.md for subsequent integration work.

## Website

Use make site-preview for the local field manual. The supplied fonts
stay outside Git. Use make site-public for a standalone webfont
build. See site/README.md for the kit, routes, screenshots and checks.

## License

Majakka is MIT licensed. The bundled Atlas common module in
src/atlas_common is LGPL-3.0-only. See its NOTICE for the upstream
revision and local adaptations. The Yhteys fixture retains its MIT
notice in fixtures/collection.NOTICE. Site artwork and fonts are
outside the crate and excluded from the code license.
