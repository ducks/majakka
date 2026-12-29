# Reader landscape · inspected 2026-12-29

Public source inspection, no live contracts. Paths relative to
https://github.com/ plus the repository below at the indicated commit.

|Repository|Commit and date|Interface and compatibility|
|---|---|---|
|freenet/atlas|d32989248692b65666329be40984b4257ccfb061 Dec 28|0.1.0, stdlib 0.8.5 locked, direct show JSON subset tested|
|freenet/freenet-core|1b5d97936cbb68094667c70c258913d08041b0a4 Dec 29|crates/core 1.0.0 Rust 1.95, workspace stdlib 0.12.4, no SDK coupling|
|freenet/freenet-migrate|d25adec7c07a21226401a6c020ebc0f072c7a2d3 Dec 11|pointer source inspected, no resolver linked|
|ducks/yhteys|93c7bf0ffb8cddf54809d009622c884da924fabd Dec 27|20261227.0.0 v0 mock collection tested|
|free-network/clover-search|209be8e0ed5f0046e1d7f51eccf660ab14672976 Dec 11|search UI and local query documented, no import|
|scobru/freenames|8a5e425ddccabcc028773c8ffc759d97ca388fb5 Dec 27|persona resolution, no delegate integration|

## What a stranger can read

https://freenet.org/apps/#atlas links the UI. README.md and FREENET.md
identify the web container as
771DvtPMwt2PumPyrFvsz7fpvU1gogcmb5qtS1yYEEH9.
Its state can change. ui/src/main.rs INDEX_ID instead fixes the **index**
at build time, requests Get with subscription and decodes CBOR IndexState.
I saw no independent IndexState::verify there. No web frontend or curator
secret is required for a node GET by instance (cli/src/api.rs get_instance).
cli/src/main.rs Cmd and run_cli separate Keygen, Init, migration and PUT
from raw-get (writes bytes locally). Even show --json calls params_bytes
and index_params which loads root.key. It neither creates that key nor
submits an update in the inspected path. Its output lacks snippet, tags,
signature, source id, registry and tombstones. Empty bytes also produce [].
Never infer removal from a failed transport.

pointer-records.toml supplies a public bootstrap, independently authenticate
author 430b530d2089c82db23df0b6f01e3f7d04069714ad8ee48e3732280f6f31e9f8.
Frozen pointer code and author plus atlas.index-contract derive
BwsKx5iDhjBJGDNAPtZbbC9f6twDAUrnb2Yh1D6Wng2K.
Record v1 code hash ee6713f87a43f870f8c697f1749b4e367cb3dd2d5affb9d7a51cd27dce12647b
plus author bytes and default slug (common/src/types.rs IndexParams)
gave BLAKE3 base58 2fX8DTqY59Gi4DhUNUF5WuoKwk9vDQStM4ibaP5wqqCt
locally. This is a repository prediction only. A node supplies state.
Rebuilds can change the index while the pointer identity stays fixed.
The file reports a retired GET still returning 17209 bytes. Size cannot
determine freshness. freenet-migrate/src/pointer.rs verifies the bound
version and hash against author and parameters. Persist next_floor per
author/app across reads. A first read can replay, outages prove nothing,
withdrawal and stale outcomes need separate handling. Only NeverPublished
allows documented fallback. Migration of entries remains separate.

contracts/index-contract/src/lib.rs and common/src/state.rs verify
root KeyAuth, authorized individual signed bodies including tombstones,
subject consistency and root registry. Merge orders records per subject.
common/src/types.rs AppRegistry::verify_for binds registry to params.
A crawler's LLM snippet (README) or classifier is curator evidence even
when signed. No such signature authenticates destination content.
resolve_href needs registry container and template plus app, resource
and suffix. Freeze the expanded destination as well as logical identity.
This reader rejects app: and external Atlas rows, including mixed exports,
until a reviewed mapping is supplied in local format.

Core crates/core/src/server/path_handlers.rs uses subscribing Get for
web state. crates/core/src/bin/commands/open_link.rs guards suffix escapes.
Use /v1/contract/web/<instance>/<path> with mutable container state.
See crates/website-contract and apps/freenet-ping. SDK versions differ,
wire interoperability untested. This is current contract Freenet, distinct
from historical Freenet/Hyphanet.

## Alternatives and limits

Yhteys specs/v0/README.md and src/lib.rs Manifest::verify bind pinned
did:key and publication to domain-separated release JSON including paths,
sequence and entries. Payload revision hashes cover payload separately.
src/config.rs names transport peers. src/snapshot.rs sync tracks verified
heads and blocks equivocation. resolve needs a matching fresh observation
and resource ID within that origin. render selects mirrors, build --locked
compares manifest and output digests. examples/aggregator/render.py consumes
a collection. Display locations come from configuration. Rows lack signed
release bytes. Offline replay proves neither reachability nor latest state.

https://freenet.org/about/news/freenet-1-0/ names clover-search in plain
text. GitHub search located a separate project whose README, DESIGN.md
and docs/search.md describe crawling Atlas itself and querying several
indexes. No verified link from the announcement to that exact repository.
FreeNames README and docs/integration.md describe local delegate petnames
for personas, then mutable zone lookup. External apps lack those labels.
That is closer than a search box, but following a persona can move a site.

Borrow local scope from petnames and delegated zones from GNS
(https://www.rfc-editor.org/rfc/rfc9498), distinguish DNS TXT indirection
from signed mutable IPNS records (https://docs.ipfs.tech/concepts/dnslink/
and https://docs.ipfs.tech/concepts/ipns/). ENS separates global ownership
and resolver selection (https://docs.ens.domains/registry/ens/).
No global label allocation needed here.

GitHub API sample of 100 recent issues including PRs per repo, release
and branch first pages, Atlas branch names and targeted title searches
(alias, export, pointer, offline, aggregation, petname) found core open
#208 and #5194, Atlas #46, #48, #109–110 and open #81 SDK bump,
feat/room-index and pointer CI branches. Core release v1.0.0, empty
Atlas and Yhteys releases pages. No complete reader spotted. Branch
contents and older issues not exhaustively audited. GitHub name search
found majakka/majakka and others. PATH lookup missed majakka, sparse
crates index ma/ja/majakka returned NoSuchKey. Keep a local binary only.
