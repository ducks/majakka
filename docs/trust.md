# Whose recommendation is this?

Suppose you chose coast by copying one curator file. Its north row
recommends /guide. Inland later claims the same origin belongs elsewhere.
Origin strings belong to a source. Matching strings or titles are clues,
never proof that two publishers are the same person. Search keeps both.
Resolve returns only the address you accepted. Alternatives are IDs for
inspection with show. The twin title in coast also counts as a possible
alternative. A changed title and changed origin together may look like a
removal and an unrelated new row. There is no cross-directory identity join.

The local v1 format is the object in fixtures/coast.json. Each full
snapshot must have unique origins. Use a stable origin separate from the
optional publisher key label. Required strings are origin, title, kind,
contract, path, description and basis. The curator declares basis as
curated, publisher, machine or unknown. An automated summary could get
the subject wrong. Optional publisher, revision, changed (source-reported
time text) and mapping (app name, resource and template description) are
unverified strings. For an app supply a reviewed expanded contract and
path. Changing any of these fields triggers review. Only native sync expands signed app templates. Unsupported paths and links fail the entire import.

A candidate ID is BLAKE3 of the JSON pair of local source name and
normalized row. The selection survives a reorder, but any retained field
change requires another inspection. The token hashes alias, accepted
choice and full prior choices. Under one profile lock, pin requires the
current candidate plus that token for replacement. Returning to the same
address still changes history. Neither digest signs anything. A local
writer who controls the profile or restores an older backup can defeat
these checks. Protect that directory and any export (includes file paths).
A mutable website can change its bytes beneath the same pin.

For file sources only sync reads the selected snapshot. Local seconds since
Unix epoch record attempts and successful observations. A vanished file
stays undetected until sync. Then unavailable or rejected accompanies the
last good snapshot. Delisted means absent there, even if an export was
incomplete. Rejected bytes are discarded. A failed source cannot supply
new pins until successfully refreshed. Existing pins remain inspectable
via explain, including previous choices after replacement. There is no
current endorsement, reachability or freshness guarantee. No automatic
merge, link traversal, website caching or remote access.

The atlas file adapter imports a subset of the JSON projection. Same-version disagreement
or regression for a continuously present subject blocks refresh. The
check cannot survive omission and reinsertion, prove order or detect
withheld changes. Unversioned local lists and Yhteys collections have no
authenticated order here. A rollback can become the latest observation,
never an automatic resolution. Even a genuine signed directory would
authenticate curator statements only. The separate pointer control
verifies a public record over the upstream domain, root, app ID, version
and code hash. It authenticates neither export rows nor today's head.

For file imports the limits are 32 sources, 8 MiB per file, 10,000 rows per file, JSON depth
16 for imports, 512 bytes per retained field and 160 for origin. Contracts
decode to 32 bytes of base58. Paths are / or slash-separated nonempty
ASCII alphanumeric or -._~ segments excluding dot and dot-dot. One
trailing slash is preserved. /guide and /guide/ are distinct. No percent,
query, fragment or backslash. Reject terminal and directional controls.
Titles may still look alike. Compare addresses. Local profile cap is
64 MiB. Each command tries an exclusive lock without waiting. Writes
use a same-directory temporary file, fsync, rename and directory fsync.
A crash before rename leaves the previous state. Recheck after I/O errors.
Use trusted local storage. Nonblocking open and regular-file checks
exclude pipes and final symlinks. They cannot time-bound stalled disks or
protect against hostile mounts. The demo bounds each child to ten seconds.

## Native Atlas

The local invitation and profile are trust inputs. Registration verifies
the checkpoint against the selected root, app ID and pointer ID and saves
that configuration. Editing the original file cannot redirect sync.
On refresh, freenet-migrate verifies the returned pointer against the
saved floor. A successful resolution derives an index instance from the
signed code hash and configured root and slug. The latest verified
checkpoint is saved even if the second GET fails. A withdrawal advances
the floor and stops the read. Replays below the floor and unresolved
competing records block refresh. Pointer ties follow upstream ordering.

The pinned atlas-common library verifies the root's authorization,
individual signed records, tombstones and optional root-signed registry.
Majakka rejects trailing bytes and noncanonical state, missing known
records, regressing versions and different bodies at the same revision.
A missing prior registry also blocks refresh. This conservative rule can
reject a legitimate migration that dropped history. The authorization
must stay fixed within a generation. Across generations the root can
authorize different online keys.

A signature covers the curator's recommendation. The description's
authorship is unknown. The listing's curator_key is separate from
publisher. Neither target contents nor completeness of a first observation
are authenticated. Individual record signatures do not bind an index
slug. The node's association of those bytes with the requested instance
is still an assumption. The reader retains normalized rows, hashes,
revision floors and the signed pointer. It does not archive raw index
proofs for independent verification from an export.

All records must verify before selecting supported rows. Direct Freenet
locators and registry-expanded app routes must pass local validation.
Native app routes additionally allow /#resource/path with the same
segment rules. A signed app template may also expand to /?key=resource,
where the key uses ASCII letters, digits, hyphens or underscores and
the value exactly matches the verified base58 resource. Extra parameters
and fragments are rejected. File imports and direct locators cannot use
queries. External links, unsupported paths, unavailable mappings
and unsafe text are counted as skipped. No referrals are followed.
A newly unsupported pinned row is distinct from a signed tombstone.
The accepted choice records its Atlas index and the resolved address.
A new mapping changes the candidate ID even if the entry version stays
fixed. An unchanged pin can still serve different content.

## Portable directories

The path limits above describe file adapters. The separate signed format in
docs/portable.md also supports literal River room queries and checked percent
escapes. Directory trust binds a source name to a reader-selected fingerprint.
Only directory apply updates these rows. Source sync cannot refresh them.
The current trust choice, last accepted checkpoint and checkpoint at pin
time are separate evidence. Plain export contains this metadata and private
names. The signing seed lives separately in directory.key.

## Freenet delivery

Following upgrades the profile to v3. The registered website contract
identifies a delivery location. A separately supplied fingerprint pins
the directory signer. Neither a gateway response nor a website update
can select a new signer. Download verifies a candidate and saves it
separately from accepted rows. Only explicit apply promotes it.
Authenticated addresses do not establish Yhteys authorship or even
the existence of the linked bytes. Resolution reports unknown freshness
even after a successful fetch. See docs/follow.md for controls and recovery.
