# Portable directories

Alice can share a signed list of destinations without sharing her local
address book. Bob decides which key to trust and which addresses to keep.
A signed revision establishes what the key recommended. It says nothing
about publisher identity, reachability, withheld updates or site contents.

## Start clean

Use the repository checkout on Linux x86-64 with Rust 1.95+, a C toolchain,
Make and Python 3.11+. Run from the repository root. Run make build once
to fetch dependencies. With a populated cache, CARGO_NET_OFFLINE=true make
portable runs the two-profile proof. Its child processes run under a Linux
socket filter and the control must die on socket creation. Expect four
numbered successes, including a move, removal, addition and interrupted
write. Temporary profiles disappear at exit. No sibling repo or node is used.

### Bash with jq

Paste this block after make build. Alice uses two pins from a fictional
directory. The variable fp simulates a separately authenticated conversation
with Alice. In real use compare all 64 hex digits and the source name over
an independent channel. Never obtain trust from the file being inspected.
Review each preview before running apply on real data.

```bash
(
  set -euo pipefail
  work=$(mktemp -d)
  trap 'rm -rf -- "$work"' EXIT
  m="${CARGO_TARGET_DIR:-target}/debug/majakka"
  export MAJAKKA_HOME="$work/alice"
  "$m" init
  "$m" directory keygen
  fp=$("$m" directory fingerprint --json | jq -er .result.fingerprint)
  "$m" source add coast --file fixtures/coast.json
  "$m" sync coast
  for side in north south; do
    id=$("$m" search chat --json | jq -er --arg s "$side" '.result[] | select(.listing.origin==$s) | .id')
    "$m" pin "$id" --as "private/$side"
  done
  "$m" directory export alice 1 "$work/one" chat=private/north old=private/south
  "$m" directory export alice 2 "$work/two" chat=private/south new=private/north

  export MAJAKKA_HOME="$work/bob"
  "$m" directory inspect "$work/one"
  "$m" init
  "$m" directory trust alice "$fp"
  accept_directory() {
    local review token
    review=$("$m" directory preview "$1" --json)
    jq .result <<<"$review"
    token=$(jq -er .result.token <<<"$review")
    "$m" directory apply "$1" --expect "$token"
  }
  accept_directory "$work/one"
  id=$("$m" search alice/chat --json | jq -er '.result[0].id')
  "$m" pin "$id" --as home/chat
  accept_directory "$work/two"
  "$m" explain home/chat
  "$m" resolve home/chat --offline
  accept_directory "$work/two"
)
```

Expect alice/chat to move from a contract ending in 2 to one ending in 3.
The local home/chat pin still ends in 2/guide. Explain shows review and
the final apply reports unchanged. The subshell cleans up both profiles.

### Nushell

Run this independent example with the debug binary on PATH. In Bash,
start Nushell with PATH="${CARGO_TARGET_DIR:-target}/debug:$PATH" nu
--no-config-file on one line. The fingerprint below is for the public
test vector only. Expect /?room=abc. The block removes the test directory
on success and leaves the caller's environment unchanged.

```nu
do {
  let temp = (mktemp -d)
  $env.MAJAKKA_HOME = $temp
  let file = 'fixtures/moist.majakka'
  ^majakka directory inspect $file
  ^majakka init
  ^majakka directory trust moist 83561adb398fd87f8e7ed8331bff2fcb945733cc3012879cb9fab07928667062
  let review = (^majakka directory preview $file --json | from json | get result)
  print $review.changes
  ^majakka directory apply $file --expect $review.token
  let hit = (^majakka search moist/river --json | from json | get result.0)
  ^majakka pin $hit.id --as home/river
  ^majakka resolve home/river --offline
  rm -r $temp
}
```

## Publishing a file

Run directory keygen once per publisher profile. It creates directory.key
with a fresh 32-byte Ed25519 seed from the OS, mode 0600, without replacing
existing files. Keep the profile directory private (0700) and back up the
seed securely and separately. Never pass a seed as an argument. Only the
public fingerprint is printed. directory fingerprint recovers it later.
A profile has one signing key. Use separate profiles for unrelated identities.

Use directory export SOURCE REV FILE PUBLIC=ALIAS ... with a fresh file
and a strictly increasing positive revision. Each right-hand side selects
an exact local pin, even when its source has moved. Only the public name,
contract and literal suffix enter the signed entries. Check those values
for sensitive data. Local alias arguments may appear in shell history.
An explicit --empty instead of mappings publishes a full removal. Export
never overwrites a file. Keep a publisher revision log to avoid forks
across devices. The reader enforces the revision floor. Never share plain
majakka export, which includes profile paths, aliases and historical choices.

If the key is lost or compromised, stop publishing with it. Generate a new
key in a fresh profile, communicate its fingerprint independently and issue
a higher revision. Each reader must run directory trust SOURCE NEW --replace
OLD with both fingerprints. Existing rows remain visible with their previous
signer until apply. New pins from them are blocked during replacement.
The old signer cannot update the source. If a safe floor cannot be exceeded,
choose a new source identifier. No automatic rollover or global revocation.

## Wire format v1

The two examples in fixtures/moist.majakka and fixtures/inland.majakka
are exact byte vectors with no terminal newline. Use compact serde_json
serialization of the following ordered structures. All keys and values are
ASCII. Only the suffix can contain percent escapes. No alternate JSON escapes,
whitespace, duplicate keys, unknown fields or reordered fields are accepted.

- Envelope fields in order are body and signature.
- Body fields in order are version (integer 1), source, revision (positive
  decimal u64), signer (32-byte Ed25519 public key in lowercase hex) and
  entries (object sorted by public name in ascending ASCII order).
- Each entry value has contract then path. Names and source identifiers
  use 1–40 lowercase ASCII letters, digits or hyphens. A contract is base58
  decoding to 32 bytes. The envelope limit is 8 MiB with up to 10,000 names.
- The message is ASCII majakka-directory-v1 followed by one zero byte and
  the compact body bytes. The signature is 64 bytes in lowercase hex using
  Ed25519 over this message. Verification uses ed25519-dalek verify_strict.
  The fingerprint is full BLAKE3 of raw public key bytes in lowercase hex.
  The checkpoint digest is BLAKE3 of the signed message.
- The suffix is at most 512 bytes. Ordinary slash-separated paths follow
  docs/trust.md. One trailing slash is significant. Also accepted are
  /?room=BASE58 and percent escapes in path segments. Validation decodes
  each segment once as UTF-8 and rejects control characters, unsafe invisible
  text, dot segments, nested escapes, encoded separators, colon, query and
  fragment delimiters. Never normalize the stored spelling. Other query
  forms, fragments and templates are outside v1.

The public_vectors test reproduces both synthetic files from disposable
32-byte seeds filled with 0x01 (Moist) and 0x02 (Inland). Anyone can sign
with these keys. Inland's test fingerprint is
1eed29b1654fbca94617004d7969dfc4652b1f30a7a8b771c34800155483380b.
The real Yhteys v0 export in fixtures/collection.json is described in
research/specimens.md. The proof pins its first record's exact destination
and exports it as news. The directory signer vouches for the selection.
Yhteys publisher proof does not transfer. Atlas file replay and the existing
scripted native regression suite remain separate from directory verification.

## Reader guarantees

Inspect verifies syntax and signature without opening a profile. Trust records
a source and independently obtained fingerprint. The first trust upgrades
state.json to v2 so older writers refuse to discard trust data. Back up v1
first. All other commands can still read v1. Source names share the existing
32-source limit. A file or native source cannot be converted by trust.

Preview requires the pinned fingerprint. A lower revision or a different
message at the same revision is a conflict. The review token binds the last
accepted checkpoint, incoming checkpoint and competing candidate IDs. Apply
rereads the file under the profile lock and requires this token for a change.
An already accepted snapshot is a no-op. The atomic state replacement keeps
the rows and checkpoint together. Keep the original files for independent
reverification. A local writer or restoration of an older profile can undo
the revision floor.

Search SOURCE/NAME selects by substring. Inspect the full candidate before
pinning. Conflicts list other sources' candidate IDs for show. Changes and
explain show previous decisions, competing destinations and the latest row.
A private pin retains its original checkpoint and target until explicit
replacement with pin --expect. Lookups never open a destination. The
file commands here work offline. See docs/follow.md for the separate
directory fetch and private-lab publish operations. Native Atlas sync
also uses a node. Following a contract requires a new source namespace.

Use --json last for schema 1. Exit 5 covers lock, trust and review conflicts.
The reason field distinguishes UntrustedSigner, Rollback, RevisionConflict
and StalePreview. Malformed or oversized input returns 6, local I/O 7 and
a failed signature 10. Existing lookup and native exit codes are unchanged.
