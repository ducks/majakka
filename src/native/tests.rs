use super::*;
use crate::atlas_common::{
    IndexEntry, KeyAuth, KeyAuthBody, Kind, SignedRecord, SubjectId, Tombstone,
};
use crate::{Source, State};
use ed25519_dalek::{Signer, SigningKey};
use freenet_migrate::pointer::{pointer_contract_id, pointer_params, pointer_signing_message};
use freenet_stdlib::prelude::ContractInstanceId;
use std::collections::VecDeque;

struct Script {
    replies: VecDeque<Vec<u8>>,
    requested: Vec<String>,
}
impl ReadOnly for Script {
    async fn get(&mut self, id: ContractInstanceId) -> Result<Vec<u8>> {
        self.requested.push(id.to_string());
        self.replies.pop_front().ok_or(Error::Node)
    }
}
fn run(native: &mut Native, replies: Vec<Vec<u8>>) -> (Result<Rows>, Vec<String>) {
    let mut script = Script {
        replies: replies.into(),
        requested: vec![],
    };
    let result = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(native.read(&mut script));
    assert!(script.replies.is_empty());
    (result, script.requested)
}
#[test]
fn published_pointer_selects_exact_index() {
    let mut source = Native::add("127.0.0.1:1", "config/atlas.json").unwrap();
    let mut record = hex::decode(include_str!("../../fixtures/pointer.hex").trim()).unwrap();
    let (result, ids) = run(&mut source, vec![record.clone()]);
    assert!(matches!(result, Err(Error::Node)));
    assert_eq!(
        ids,
        [
            "BwsKx5iDhjBJGDNAPtZbbC9f6twDAUrnb2Yh1D6Wng2K",
            "2fX8DTqY59Gi4DhUNUF5WuoKwk9vDQStM4ibaP5wqqCt"
        ]
    );
    record[39] ^= 1;
    let (result, ids) = run(&mut source, vec![record]);
    assert!(matches!(result, Err(Error::Proof)));
    assert_eq!(ids.len(), 1);
}

// Deterministic disposable keys for in-memory responses only.
fn root() -> SigningKey {
    SigningKey::from_bytes(&[7; 32])
}
fn pointer(version: u32, code: u8) -> Vec<u8> {
    let params = pointer_params(&root().verifying_key(), b"test").unwrap();
    let msg = pointer_signing_message(&params, version, &[code; 32]);
    let sig = root().sign(&msg);
    [&version.to_be_bytes()[..], &[code; 32], &sig.to_bytes()].concat()
}
fn reader() -> Native {
    let vk = root().verifying_key();
    Native {
        node: "127.0.0.1:1".parse().unwrap(),
        snapshot: None,
        invitation: Invitation {
            root: hex::encode(vk.as_bytes()),
            pointer: pointer_contract_id(&vk, b"test").unwrap().to_string(),
            app_id: "test".into(),
            slug: "default".into(),
            checkpoint: hex::encode(pointer(1, 1)),
        },
    }
}
fn index(version: u64, target: u8) -> IndexState {
    let online = SigningKey::from_bytes(&[8; 32]);
    let body = KeyAuthBody {
        version: 1,
        authorized: vec![online.verifying_key()],
    };
    let mut index = IndexState::initialized(KeyAuth {
        sig: root().sign(&canonical(&body)),
        body,
    });
    for n in [1, 2] {
        let id = SubjectId::parse(&bs58::encode([n; 9]).into_string()).unwrap();
        let locator = if n == 1 {
            Locator::Freenet {
                contract_id: bs58::encode([target; 32]).into_string(),
                path: "/guide".into(),
            }
        } else {
            Locator::External {
                url: "https://example.invalid/".into(),
            }
        };
        let body = if target == 0 {
            RecordBody::Tomb(Tombstone {
                subject_id: id.clone(),
                version,
            })
        } else {
            RecordBody::Live(IndexEntry {
                subject_id: id.clone(),
                version,
                kind: Kind::new(Kind::SITE),
                title: "Chat".into(),
                snippet: "A directory recommendation".into(),
                tags: vec![],
                locator,
                featured: false,
                added_at: 1,
                class: None,
                verified: None,
                ext: None,
            })
        };
        index.records.insert(
            id,
            SignedRecord {
                sig: online.sign(&canonical(&body)),
                by: online.verifying_key(),
                body,
            },
        );
    }
    index
}
#[test]
fn signed_index_to_offline_pin() {
    let mut native = reader();
    let (rows, ids) = run(&mut native, vec![pointer(1, 1), canonical(&index(1, 17))]);
    assert_eq!(ids.len(), 2);
    let mut db = State::default();
    db.sources.insert(
        "coast".into(),
        Source {
            native: Some(native),
            format: "atlas-native".into(),
            status: "imported".into(),
            observed: Some(1),
            rows: rows.unwrap(),
            ..Default::default()
        },
    );
    let hits = db.apply(&["search", "chat"]).unwrap();
    assert_eq!(hits.as_array().unwrap().len(), 1);
    assert_eq!(hits[0]["evidence"]["atlas"]["cached"]["skipped"], 1);
    assert_eq!(hits[0]["evidence"]["assurance"], "verified curator records");
    let id = hits[0]["id"].as_str().unwrap();
    db.apply(&["pin", id, "--as", "chat"]).unwrap();
    let mut db: State = serde_json::from_slice(&serde_json::to_vec(&db).unwrap()).unwrap();
    let s = db.sources.get_mut("coast").unwrap();
    s.rows = run(
        s.native.as_mut().unwrap(),
        vec![pointer(2, 2), canonical(&index(2, 18))],
    )
    .0
    .unwrap();
    let report = db.apply(&["explain", "chat"]).unwrap();
    assert_eq!(report["contract"], bs58::encode([17; 32]).into_string());
    assert_eq!(
        report["latest"]["listing"]["contract"],
        bs58::encode([18; 32]).into_string()
    );
    assert_eq!(report["last_snapshot"], "review");
    assert!(matches!(db.select(id), Err(Error::NoMatch)));
}
#[test]
fn rollback_withdrawal_and_outage() {
    let mut n = reader();
    assert!(matches!(
        run(&mut n, vec![pointer(2, 2)]).0,
        Err(Error::Node)
    ));
    let mut n: Native = serde_json::from_slice(&serde_json::to_vec(&n).unwrap()).unwrap();
    let (r, ids) = run(&mut n, vec![pointer(1, 1)]);
    assert!(matches!(r, Err(Error::Conflict)));
    assert_eq!(ids.len(), 1);
    assert!(matches!(
        run(&mut n, vec![pointer(3, 0)]).0,
        Err(Error::Withdrawn)
    ));
    assert!(matches!(
        run(&mut n, vec![pointer(2, 2)]).0,
        Err(Error::Conflict)
    ));
    assert_eq!(n.evidence()["withdrawn"], true);
}
#[test]
fn reject_missing_tampered_and_replayed_records() {
    let mut n = reader();
    let p = pointer(1, 1);
    let mut state = index(2, 17);
    let import = |n: &mut Native, s: &IndexState| run(n, vec![p.clone(), canonical(s)]).0;
    import(&mut n, &state).unwrap();
    if let RecordBody::Live(e) = &mut state.records.values_mut().next().unwrap().body {
        e.title = "Tampered".into();
    }
    assert!(matches!(import(&mut n, &state), Err(Error::Proof)));
    state.records.clear();
    assert!(matches!(import(&mut n, &state), Err(Error::Conflict)));
    assert!(matches!(
        import(&mut n, &index(2, 18)),
        Err(Error::Conflict)
    ));
    assert!(matches!(
        import(&mut n, &index(1, 17)),
        Err(Error::Conflict)
    ));
    assert!(import(&mut n, &index(3, 0)).unwrap().is_empty());
    assert!(matches!(
        import(&mut n, &index(2, 17)),
        Err(Error::Conflict)
    ));
    assert_eq!(n.evidence()["cached"]["tombstones"], 2);
}

fn app_index(template: &str, path: &str, version: u64, container: u8) -> IndexState {
    use crate::atlas_common::{AppRecord, AppRegistry, AppRegistryBody};
    let mut state = index(1, 17);
    let record = state
        .records
        .values_mut()
        .find(|r| {
            matches!(&r.body,
        RecordBody::Live(e) if matches!(e.locator,Locator::Freenet{..}))
        })
        .unwrap();
    let RecordBody::Live(e) = &mut record.body else {
        unreachable!()
    };
    e.locator = Locator::AppResource {
        app: "delta".into(),
        resource: "abc".into(),
        path: path.into(),
    };
    record.sig = SigningKey::from_bytes(&[8; 32]).sign(&canonical(&record.body));

    let body = AppRegistryBody {
        version,
        index_slug: "default".into(),
        apps: BTreeMap::from([(
            "delta".into(),
            AppRecord {
                contract_id: bs58::encode([container; 32]).into_string(),
                name: "Delta".into(),
                link_template: template.into(),
            },
        )]),
    };
    state.apps = Some(AppRegistry {
        sig: root().sign(&canonical(&body)),
        body,
    });
    state
}

#[test]
fn registry_change_requires_review_even_with_identical_record() {
    let mut source = reader();
    let registry =
        |version, container| app_index("/#{resource}{path}", "/guide", version, container);
    let read = |n: &mut Native, state: &IndexState| run(n, vec![pointer(1, 1), canonical(state)]).0;
    let state = registry(1, 17);
    let first = read(&mut source, &state).unwrap();
    let row = first.values().next().unwrap();
    assert_eq!(row.path, "/#abc/guide");
    let state = registry(2, 18);
    let next = read(&mut source, &state).unwrap();
    assert_ne!(
        crate::id("source", row),
        crate::id("source", &next[&row.origin])
    );
    let state = registry(1, 17);
    assert!(matches!(read(&mut source, &state), Err(Error::Conflict)));
    assert!(matches!(
        run(&mut source, vec![pointer(2, 2)]).0,
        Err(Error::Node)
    ));
    assert_eq!(source.evidence()["cached"]["matches_checkpoint"], false);
}

#[test]
fn signed_query_route_survives_restart_and_requires_review() {
    let mut native = reader();
    let read = |n: &mut Native, template, version| {
        run(
            n,
            vec![
                pointer(1, 1),
                canonical(&app_index(template, "", version, 17)),
            ],
        )
        .0
        .unwrap()
    };
    let rows = read(&mut native, "/?room={resource}{path}", 1);
    let mut db = State::default();
    db.sources.insert(
        "atlas".into(),
        Source {
            native: Some(native),
            format: "atlas-native".into(),
            status: "imported".into(),
            observed: Some(1),
            rows,
            ..Default::default()
        },
    );
    let hits = db.apply(&["search", "chat"]).unwrap();
    let id = hits[0]["id"].as_str().unwrap();
    db.apply(&["pin", id, "--as", "room"]).unwrap();
    let mut db: State = serde_json::from_slice(&serde_json::to_vec(&db).unwrap()).unwrap();
    let source = db.sources.get_mut("atlas").unwrap();
    source.rows = read(
        source.native.as_mut().unwrap(),
        "/?channel={resource}{path}",
        2,
    );
    assert_eq!(
        db.apply(&["resolve", "room", "--offline"]).unwrap()["path"],
        "/?room=abc"
    );
    let report = db.apply(&["explain", "room"]).unwrap();
    assert_eq!(report["last_snapshot"], "review");
    assert_eq!(report["latest"]["listing"]["path"], "/?channel=abc");
    assert!(matches!(db.select(id), Err(Error::NoMatch)));
}
