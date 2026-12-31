# Follow a signed directory over Freenet

Use the checkout. The installed crates.io build 20261229.0.0 has no
directory subcommands. Back up your profile first. Follow creates v3
state that older binaries reject. The current reader also opens v1
and v2. Use separate temporary profiles for these exercises.

## Clean start and simulated walkthrough

Use Linux x86-64, Rust 1.95+, a C toolchain, Make, Python 3.11+, Bash,
jq and Nushell. The default Nix shell provides the development tools.
Build once with access to crates.io. With cached dependencies you can
set CARGO_NET_OFFLINE=true. Run from the repository root.

    make build
    make portable
    make follow
    make follow-walk

The first proof denies sockets. Follow uses an ephemeral HTTP server on
127.0.0.1 with synthetic signed envelopes and no Freenet processes.
The shell examples below run separately. Each starts with a new temporary
profile and deletes it and the simulation on exit.

    python3 -B scripts/follow.py target/debug/majakka bash
    python3 -B scripts/follow.py target/debug/majakka nu

See scripts/walk.sh and scripts/walk.nu for the exact Bash and Nushell
recipes. MJ_NEXT switches this fixture server from A to B. Both scripts
approve synthetic input only. Expect moist/news to move from a contract
ending in 2 to one ending in 3, map to disappear and alerts to appear.
The private alias bridge keeps the first address. No lookup opens a link.

## Opt-in private peer proof

Use Linux with user and network namespaces enabled, util-linux, iproute2,
GNU timeout, Freenet 1.0.0, fdev 0.3.344 and Python cryptography 40+.
The lab shell pins the two upstream binaries. From the repository root run

    nix develop .#lab --command make follow-smoke follow-live

If these tools are already on PATH, run make follow-smoke follow-live.
Smoke publishes the signed Moist fixture. The live test starts a new
loopback-only network, a bootstrap peer, Alice on peer 2 and Bob on
peer 3. Each has separate storage. Alice publishes separate synthetic
bulletin contracts and a stable directory. Bob compares the full file
digest with the publisher's plan, reviews both revisions and pins A.
The harness stops peer 2 and runs Bob's two lookups under a socket
filter, with a negative control. An empty fourth peer and profile then
try to retrieve the directory and bulletin B via the survivors.

Two initial rapid update trials returned exit 8 at submission. The
harness spaces the second directory write by two seconds. Three fresh
runs then passed. There is no automatic write retry or guarantee about
settling time. See docs/adr/0003-follow.md for transport constraints.

Expect the last line to confirm the empty reader got B. Processes and
temporary keys are removed on exit. The peers share the host filesystem
and run in one isolated network namespace. The lab models independent
fingerprint delivery using the keygen result from Alice. It does not
exercise a real human introduction. The proof compares exact bulletin
bytes and SHA-256 against the local synthetic originals. It never checks
a Yhteys signature. See research/follow.json for a sanitized observation.

## Manual commands inside a disposable lab

Only use these ports with your own isolated peers. Set a fresh HOME,
XDG directories and MAJAKKA_HOME per participant. Keep the same Alice
environment for updates. The publish guard requires only lo in the network
namespace. This is an additional check, not proof of trustworthy routing.
Use the official tools on a trusted PATH and an empty fdev keystore.

After creating Alice's local pins as in docs/portable.md, select only
the two public names. The example uses private/north and private/south.
Keep fdev credentials separate from the Majakka signing seed. If Alice
already has a signing key, use directory fingerprint instead of keygen.

    m="$PWD/target/debug/majakka"
    "$m" directory keygen
    fdev website init directory
    address=$(fdev website list | awk '$1=="directory" {print $2}')
    out=$(mktemp -d)
    "$m" directory export moist 1 "$out/a" news=private/north map=private/south
    "$m" directory plan "$out/a" --address "$address"
    "$m" directory publish "$out/a" --address "$address" --key directory --port 7502 --private-lab

Plan reads only the signed file. It checks the signature but does not
authenticate the owner. It shows CONTRACT/directory.json, byte length,
the envelope BLAKE3 and the signed message digest, revision and signer.
Publish verifies again against Alice's key and checks the fdev alias
against the supplied contract. Only the signed file and a fixed index
enter the archive. Never share plain export. Submitted means fdev
acknowledged the operation. Verify delivery independently before retrying.

Bob obtains the contract, namespace and full fingerprint independently.
Use the bare contract ID as address. Do not copy trust from a download.
In Bob's shell set m, address and fp, then run

    "$m" init
    "$m" directory follow moist "$address" --fingerprint "$fp"
    "$m" directory fetch moist --port 7503
    review=$("$m" directory preview --source moist --json)
    jq .result <<<"$review"

Inspect the signer, pending targets, removals and conflicting IDs.
Only after approval use the token from that same preview.

    "$m" directory apply --source moist --expect "$(jq -er .result.token <<<"$review")"
    "$m" search moist/news --json
    "$m" pin "${ID:?choose the reviewed full candidate ID}" --as bridge

Alice can publish a second full snapshot under the same website contract.

    "$m" directory export moist 2 "$out/b" news=private/south alerts=private/north
    "$m" directory plan "$out/b" --address "$address"
    "$m" directory publish "$out/b" --address "$address" --key directory --port 7502 --private-lab --update

Bob repeats fetch, preview and apply. Compare the two offline results.

    "$m" directory resolve moist/news
    "$m" resolve bridge --offline
    "$m" explain bridge --json
    "$m" doctor --json

The source name and local alias occupy separate namespaces. The pin
keeps its original revision, fingerprint and digest. Evidence reports
the current accepted checkpoint, last fetch, pending candidate and
unknown freshness. Times are local Unix seconds. A stale delivery cannot
move the accepted rows. Resolver output does not authenticate content.

## Control and recovery

- directory disable moist blocks new downloads. Preview and apply of
  already verified bytes remain available. Use directory enable moist
  to resume. No endpoint is saved and no background task runs.
- directory revoke moist disables downloads, clears the pending file
  and blocks new pins from these rows. Historical rows and existing
  pins remain readable with revoked status. For deliberate replacement
  use directory trust moist NEW --replace OLD after an independent
  check. Then enable, fetch and review a strictly higher revision.
  Reauthorizing the same fingerprint after revocation also requires
  --replace OLD. For a changed contract use a fresh namespace.
- Exit 5 covers an occupied namespace, lock contention, disabled source,
  wrong signer, rollback, same-revision disagreement or stale preview.
  Compare doctor, inspect and explain. Repeat a preview after changes.
  File-based apply cannot bypass the registered delivery source.
- Exit 6 means invalid arguments or envelope, 7 local I/O, 8 transport
  or unconfirmed submission, 9 invalid gateway response or missing
  acknowledgement address, 10 failed signature. Keep the previous pins.
  Check storage, alias and peer status. Retry reads explicitly. If an
  update may have crossed the boundary, check Bob's digest first.
  Never automatically republish on timeout. The lab can be rerun from
  scratch. Retire manual lab profiles and website keys only after use.

## Lighthouse handoff

fixtures/placeville/flood.json identifies placeville/flood-1, both
synthetic bulletin files, their SHA-256 hashes, directory snapshots
and exact destinations. A closes the bridge. B reopens it. The existing
Yhteys example described a market, so these fixtures use its Placeville
news layout with a new flood story. The offline vectors use the public
Moist test seed from docs/portable.md. They are never trust anchors.
No sibling checkout is needed. To inspect and verify the fixture files

    cd fixtures/placeville
    jq -r '.revisions[] | .sha256 + "  " + .file' flood.json | sha256sum -c -
    ../../target/debug/majakka directory inspect a.majakka --json
    ../../target/debug/majakka directory inspect b.majakka --json

The directory only signs the public names and destinations. The logical
ID, article revision labels and SHA-256 values are external fixture data.
Live runs create fresh contracts. Use the matching run's actual addresses
in research/follow.json for comparison only. No public availability,
Yhteys authorship, or downstream ingestion is claimed.
