# Native Atlas read

These commands are optional. A WebSocket on the
loopback interface can reach a public Freenet node. GET may contact
peers and populate caches. Confirm node ownership, policy, port and
protocol out of band. Do not scan ports, change configuration or use
an existing identity. If uncertain, use make check instead.

## Before any connection

Review config/atlas.json against Atlas pointer-records.toml at
d32989248692b65666329be40984b4257ccfb061. Confirm the root independently.
The invitation selects atlas.index-contract and the default slug.
The web UI beginning 771D is a different contract. The stable pointer is
BwsKx5iDhjBJGDNAPtZbbC9f6twDAUrnb2Yh1D6Wng2K.
The signed v1 checkpoint derives index
2fX8DTqY59Gi4DhUNUF5WuoKwk9vDQStM4ibaP5wqqCt.
A newer signed pointer can select a different index at sync time.

From the repo root use Bash and set NODE to the approved literal
loopback IP and port. Hostnames, arbitrary URLs, remote addresses and
port zero are rejected. The native path is fixed at
/v1/contract/command?encodingProtocol=native. No authentication material
is loaded. Nodes requiring a grant may refuse the request.

    make release-build
    export PATH="${CARGO_TARGET_DIR:-target}/release:$PATH"
    export MAJAKKA_HOME=$(mktemp -d)
    majakka init
    majakka source add atlas --node "${NODE:?set IP:PORT}" \
      --atlas config/atlas.json
    majakka doctor --json

Registration is local. Keep this profile for later comparisons. Use a binary that understands
the profile version (see docs/follow.md). Older builds do not understand native
source state.

## Explicit network step

Only proceed if authorized to read both the pointer and its verified
index. A one-GET allowance is insufficient for native sync.

    majakka sync atlas --json

One connection, at most two non-subscribing GETs, no contract code,
writes, fallback IDs or redirects. The network timeout is 20 seconds
for the operation. CPU work verifying a received index can take longer.
The profile lock stays held. Responses must match the requested IDs.
Majakka accepts up to 8 MiB of state per GET, canonical CBOR at depth
32 for the index, upstream record limits and at most 10,000 supported
live rows. SDK stream buffering occurs before the state size check.
Use only a trusted local command endpoint.

## Review locally

    majakka doctor --json
    majakka search chat
    majakka changes

Record only revision, outcome, count, skipped count, pointer floor,
withdrawal status and whether cached.matches_checkpoint holds. Never
share raw exports with paths, endpoints or private aliases. Exit 8 means
transport failure or node error. Exit 9 includes empty state, wrong ID
and unsupported CBOR. Exit 10 means proof or structural checks failed.
Exit 11 means withdrawal. Exit 5 includes stale evidence or lock contention.
A successful index with zero matching rows is different from an empty
response. An unavailable pointer gives no new freshness evidence.
If the checkpoint advances but index fetch fails, doctor shows the old
cache and its mismatch. Prior pins remain available. No result proves
the network's latest state.

## Offline evidence

Run cargo test --locked native for the real public pointer, SDK request
shape, response checks and signed synthetic index tests. These use the
same verifier as sync with scripted GET results. No node or network
listener is involved. make demo also runs the local commands after
registering a native source under Linux x86-64 socket denial.

## Observed compatibility · 2026-12-29

A temporary diagnostic build made two separate read-only requests through
the operator's node. The signed v1 pointer matched the invitation. The
index read used that same verified checkpoint. The returned index had
344 records including 102 tombstones. The original projection accepted
213 of the 242 live entries. Offline replay after the routing fixes
accepted all 242, recovering eight trailing-slash addresses and 21
River query routes. Each contract and suffix matched the pinned Atlas
library's resolve_href output. No snapshot or private profile is bundled.
This tests the captured generation. The combined one-connection sync
still needs live confirmation.
