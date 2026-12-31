# 0003 · Follow a Freenet website contract

Use the built-in website contract shipped with fdev 0.3.344 and Freenet
1.0.0. The same fdev website key and contract address accept subsequent
website updates. Each archive has a fixed index.html and directory.json
containing the exact portable v1 envelope. The reader refreshes the
gateway root and reads that file again to discover a new revision. The
website version is independent of the signed directory revision.
A first isolated write from peer 2 to peer 3 preserved all 444 bytes
of fixtures/moist.majakka. No new Wasm or public naming service is needed.

Use separate disposable node transport identities, the fdev alias key
for website updates and the Majakka Ed25519 key for recommendations.
Losing the alias can require a new contract and explicit new subscription.
A changed signing key requires a separate fingerprint decision. A compromised
gateway can omit, replay or delay material. The first accepted revision
does not prove the latest head. The website has no guaranteed retention.

Cap the file and each HTTP body at 1 MiB, headers at 16 KiB and each
request at eight seconds. These are reader policy limits. Portable files
alone allow 8 MiB. Retain the 64 MiB profile bound, including JSON escaping
of cached bytes. Requests go to a literal IPv4 loopback address, without
proxies, redirects, decompression or user-selected URLs. Use ureq without
default features. The Atlas wire client continues to read only Atlas.

Hold the existing nonblocking profile lock during a fetch. A concurrent
writer gets conflict rather than racing a trust change. Commit received
bytes and their pending checkpoint together using the existing atomic
state writer. A failed download records an attempt and error and keeps
the last accepted rows and pending review intact. A failed write leaves
the prior file in place before rename. A failure after rename may need
a local status check. There is no polling, automatic application or
implicit fallback to file import for a subscription.
