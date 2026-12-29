# Majakka

A local address book for Freenet. Find a site in a directory snapshot,
give its exact contract and path a private name, then see what changed
when the directory moves on. The reader never contacts a node.

## Run the lighthouse test

From this directory on x86-64 Linux with stable Rust, Make and Python 3.11+,
run the following. An empty Cargo cache needs registry access. A temporary
build directory helps on machines with little disk space.

    export CARGO_TARGET_DIR=$(mktemp -d)
    make check
    make release-build
    make demo
    make bench

Without CARGO_TARGET_DIR builds go to target. See research/demo.json for
recorded evidence. make demo creates a new temporary profile each time
and writes demo.json under the build directory. The dev-only pointer
control uses freenet-migrate. The reader itself needs no SDK or Yhteys.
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
into a fresh folder. Only the address is saved. Content can change.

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
Doctor hides paths. Plain export is the private state as JSON.
No URL generation. See docs/trust.md for format, validation and limits.

|Exit|Meaning|
|---|---|
|0|Success, including multiple search hits|
|2|No match, unknown source or stale candidate|
|3|Missing local pin|
|4|Ambiguous candidate ID collision|
|5|Blocked replacement, disputed revision, busy profile or source conflict|
|6|Unsupported input, schema or arguments|
|7|Operational error including missing profile or file|

## Other builds

    nix develop -c make check
    docker build -t majakka-local .
    docker run --rm --network none majakka-local

The locked flake supplies the development tools. Docker uses mutable
build and runtime tags and runs the demo as UID 65534. No release target
publishes anything. See research/landscape.md, research/baseline.md,
research/specimens.md, docs/adr/0001-reader-boundary.md and
docs/reader-probe.md. The verdict and measurements are in research/review.md.
