# Specimen provenance · 2026-12-29

See landscape.md for exact commits. All source builds were in disposable
clones, with no node client, signing commands or private data. No upstream
source vendored. The project has no assigned license.

* fixtures/empty.json, coast.json, inland.json and updated.json are authored
  test data. The repeating base58 strings encode synthetic 32-byte values.
  There is no claim of deployment for Tributary or any other test site.
* Atlas LGPL-3.0-only. fixtures/atlas.json is generated output. In a scratch
  Cargo package depend on the pinned common directory as atlas-common
  (package fn-atlas-common), ciborium 0.2, bs58 0.5, ed25519-dalek 2 and
  serde_json 1. Start IndexState::default(), insert one SignedRecord under
  SubjectId::parse("111111112").unwrap(). Use VerifyingKey::default() and a
  zeroed 64-byte signature placeholder, no KeyAuth. Body is RecordBody::Live
  with matching subject, version and added_at 1, Kind::SITE, Light, Hidden
  snippet, empty tags, featured false, no optional fields. Locator::Freenet
  has base58 of [17u8; 32] and /light. Ran canonical(&state), decoded via
  ciborium::de::from_reader and asserted equality. Applied the unchanged
  local JSON branch of cli/src/main.rs show from let mut entries through
  the JSON return with json=true. The snippet disappeared as expected.
  This exercises real serialization and projection of an intentionally
  unauthenticated state. It cannot pass contract verification.
* fixtures/pointer.hex contains the public state field of Atlas
  pointer-records.toml. examples/pointer_control.rs uses the published
  freenet-migrate 0.8.0 (crate VCS d5152e254adf93561db74a5b04d271910ffc321a)
  PointerResolver with that file's pinned public author. It rederives the
  pointer ID, verifies version 1, reuses next_floor, simulates timeout and
  tests a flipped signature byte. The older comparison hash comes from
  cli/legacy_contracts.toml generation 3. Associating a readable synthetic
  row with that generation is simulated. Pointer versions and registry
  generation numbers are independent. No authenticated binding connects
  show JSON to a code hash. The CLI accordingly reports unknown.
* Yhteys MIT, notice retained for the fixture in fixtures/collection.NOTICE.
  In the temporary src/snapshot.rs tests module added a test using existing
  Mock with kiln and notes mapped to deserialized specs/v0/examples/art.json
  and research.json. Loaded examples/aggregator/yhteys.toml unchanged as
  Config. Ran Cache::default(), asserted sync(&cfg,&net,||1) returned
  Ok(true), wrote json(&cache.render(&cfg,false)?["collections/everything.json"])
  to fixtures/collection.json. Ran only that test with cargo test --offline
  --locked export_public_examples. Upstream checked both public manifests.
  The collection itself lacks those signatures. Majakka accepts one
  Freenet location equal to display per item and treats it as unverified.

The checked-in outputs suffice for every normal test. Runtime requires no
upstream checkout. A genuine public index read and full mixed-locator
import remain outside the tested compatibility boundary.
