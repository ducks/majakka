//! Offline control for a single pinned public record. No transport.
use ed25519_dalek::VerifyingKey;
use freenet_migrate::pointer::{PointerFloor, PointerOutcome, PointerResolver};
use serde_json::json;
fn main() {
    // Atlas pointer-records.toml and cli/legacy_contracts.toml generation 3.
    let root = VerifyingKey::from_bytes(
        &hex::decode("430b530d2089c82db23df0b6f01e3f7d04069714ad8ee48e3732280f6f31e9f8")
            .unwrap()
            .try_into()
            .unwrap(),
    )
    .unwrap();
    let legacy = bs58::decode("EMp9LZM2awHm7QeG6CsKGDNVfmgHehBTSht6RE2uDvhD")
        .into_vec()
        .unwrap();
    let mut state = hex::decode(include_str!("../fixtures/pointer.hex").trim()).unwrap();
    let observe = |bytes: Option<&[u8]>, floor| {
        let mut reader = PointerResolver::new(&root, b"atlas.index-contract", floor).unwrap();
        let key = reader.pointer_id();
        assert_eq!(
            key.to_string(),
            "BwsKx5iDhjBJGDNAPtZbbC9f6twDAUrnb2Yh1D6Wng2K"
        );
        let _ = reader.next_action();
        assert!(match bytes {
            Some(b) => reader.on_response(key, b),
            None => reader.on_unreachable(key),
        });
        reader.take_outcome().unwrap()
    };
    let initial = PointerFloor::never_resolved();
    let result = observe(Some(&state), initial).unwrap();
    let signed = result.resolved().unwrap();
    assert_eq!(signed.version(), 1);
    assert_ne!(signed.code_hash().as_slice(), legacy);
    let floor = result.next_floor().unwrap();
    assert!(matches!(
        observe(None, floor),
        Ok(PointerOutcome::Unavailable)
    ));
    assert!(matches!(
        observe(Some(&state), floor),
        Ok(PointerOutcome::Unchanged(_))
    ));
    state[99] ^= 1;
    assert!(observe(Some(&state), initial).is_err());
    println!(
        "{}",
        json!({"version":signed.version(),"signed_code":signed.code_hash_b58(),"simulated_old_code":bs58::encode(legacy).into_string(),"outage":"unavailable","tamper":"rejected"})
    );
}
