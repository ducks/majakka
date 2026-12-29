# 0002 · Read Atlas through an explicitly selected node

The initial file experiment required a curator to run show. The native
reader takes an operator-selected loopback socket and a public invitation
instead. The invitation is a registration input. Refresh never rereads
it. Bare sync works when there is one source. Requiring a name for
multiple sources avoids accidental network fan-out.

Use freenet-stdlib 0.12.4 WebApi for native command encoding and streamed
responses and freenet-migrate 0.8.0 for pointer validation. Open the TCP
stream to a literal address and upgrade it directly to avoid redirects.
The network feature brings dependencies requiring Rust 1.95. Pin
fn-atlas-common from the Git revision in research/landscape.md because
the CLI JSON drops proof material. Both the Atlas library and migration
library are LGPL-3.0-only. Review obligations before distributing builds.
No public release is configured.

Keep the two checks separate. A newer signed pointer can invalidate
confidence in a cached generation even if the new index is unavailable.
Keep its checkpoint alongside the old rows. Accept only fully verified
canonical index state and retain per-record revision hashes including
tombstones. Even a valid signed update needs explicit approval to move a
pin. See docs/trust.md for the limits of these checks.

Tested with the Atlas repository checkpoint, disposable in-memory keys,
scripted native reads and SDK request and response types. No socket was
opened to a node. The WebSocket exchange, active generation, live index
shape and any node authorization requirements still need an explicitly
authorized interoperability test. See docs/reader-probe.md.
