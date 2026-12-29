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
path. Changing any of these fields triggers review. No code resolves an
app template. Unsupported paths and links fail the entire import.

A candidate ID is BLAKE3 of the JSON pair of local source name and
normalized row. The selection survives a reorder, but any retained field
change requires another inspection. The token hashes alias, accepted
choice and full prior choices. Under one profile lock, pin requires the
current candidate plus that token for replacement. Returning to the same
address still changes history. Neither digest signs anything. A local
writer who controls the profile or restores an older backup can defeat
these checks. Protect that directory and any export (includes file paths).
A mutable website can change its bytes beneath the same pin.

Only explicit sync reads the selected regular file. Local seconds since
Unix epoch record attempts and successful observations. A vanished file
stays undetected until sync. Then unavailable or rejected accompanies the
last good snapshot. Delisted means absent there, even if an export was
incomplete. Rejected bytes are discarded. A failed source cannot supply
new pins until successfully refreshed. Existing pins remain inspectable
via explain, including previous choices after replacement. There is no
current endorsement, reachability or freshness guarantee. No automatic
merge, link traversal, website caching or remote access.

Atlas imports a subset of the JSON projection. Same-version disagreement
or regression for a continuously present subject blocks refresh. The
check cannot survive omission and reinsertion, prove order or detect
withheld changes. Unversioned local lists and Yhteys collections have no
authenticated order here. A rollback can become the latest observation,
never an automatic resolution. Even a genuine signed directory would
authenticate curator statements only. The separate pointer control
verifies a public record over the upstream domain, root, app ID, version
and code hash. It authenticates neither export rows nor today's head.

Limits are 32 sources, 8 MiB per file, 10,000 rows per file, JSON depth
16 for imports, 512 bytes per retained field and 160 for origin. Contracts
decode to 32 bytes of base58. Paths are / or slash-separated nonempty
ASCII alphanumeric or -._~ segments excluding dot and dot-dot. No percent,
query, fragment or backslash. Reject terminal and directional controls.
Titles may still look alike. Compare addresses. Local profile cap is
64 MiB. Each command tries an exclusive lock without waiting. Writes
use a same-directory temporary file, fsync, rename and directory fsync.
A crash before rename leaves the previous state. Recheck after I/O errors.
Use trusted local storage. Nonblocking open and regular-file checks
exclude pipes and final symlinks. They cannot time-bound stalled disks or
protect against hostile mounts. The demo bounds each child to ten seconds.
