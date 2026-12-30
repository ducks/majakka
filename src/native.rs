//! Verify pointer and index separately. A newer pointer remains evidence even
//! when the corresponding index cannot be read.
mod transport;

use crate::atlas_common::{IndexParams, IndexState, Locator, RecordBody, canonical};
use crate::{
    Error, Result,
    input::{self, Listing},
    invalid, store,
};
use ed25519_dalek::VerifyingKey;
use freenet_migrate::{
    contract_id_from_code_hash,
    pointer::{PointerFloor, PointerOutcome, PointerResolver},
};
use freenet_stdlib::prelude::Parameters;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, net::SocketAddr, path::Path, time::Duration};
use transport::ReadOnly;

type Rows = BTreeMap<String, Listing>;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Invitation {
    root: String,
    pointer: String,
    app_id: String,
    slug: String,
    checkpoint: String,
}

#[derive(Serialize, Deserialize)]
pub struct Native {
    node: SocketAddr,
    invitation: Invitation,
    snapshot: Option<Snapshot>,
}
#[derive(Serialize, Deserialize)]
struct Snapshot {
    index: String,
    version: u32,
    authorization: String,
    registry: Option<Revision>,
    records: BTreeMap<String, Revision>,
    skipped: Vec<String>,
    tombstones: usize,
}
#[derive(Serialize, Deserialize)]
struct Revision {
    version: u64,
    hash: String,
}
impl Revision {
    fn new(version: u64, body: &impl Serialize) -> Self {
        Self {
            version,
            hash: hash(body),
        }
    }
    fn check(&self, next: Option<&Self>) -> Result<()> {
        match next {
            Some(n)
                if n.version > self.version
                    || (n.version == self.version && n.hash == self.hash) =>
            {
                Ok(())
            }
            _ => Err(Error::Conflict),
        }
    }
}
fn hash(body: &impl Serialize) -> String {
    blake3::hash(&canonical(body)).to_hex().to_string()
}

impl Invitation {
    fn params(&self) -> Result<IndexParams> {
        let root = hex::decode(&self.root).map_err(|_| Error::Input)?;
        let root_vk = VerifyingKey::try_from(root.as_slice()).map_err(|_| Error::Input)?;
        if !input::name(&self.slug) || self.slug.contains('/') {
            return invalid();
        }
        Ok(IndexParams {
            root_vk,
            slug: self.slug.clone(),
        })
    }
    fn resolver(&self, floor: PointerFloor) -> Result<PointerResolver> {
        let resolver = PointerResolver::new(&self.params()?.root_vk, self.app_id.as_bytes(), floor)
            .map_err(|_| Error::Input)?;
        if resolver.pointer_id().to_string() != self.pointer {
            return invalid();
        }
        Ok(resolver)
    }
    fn floor(&self) -> Result<PointerFloor> {
        let bytes = hex::decode(&self.checkpoint).map_err(|_| Error::Input)?;
        verify_pointer(self.resolver(PointerFloor::never_resolved())?, &bytes)?
            .next_floor()
            .ok_or(Error::Proof)
    }
}

fn verify_pointer(mut resolver: PointerResolver, bytes: &[u8]) -> Result<PointerOutcome> {
    let _ = resolver.next_action();
    if !resolver.on_response(resolver.pointer_id(), bytes) {
        return Err(Error::Response);
    }
    resolver
        .take_outcome()
        .ok_or(Error::Response)?
        .map_err(|_| Error::Proof)
}

impl Native {
    pub fn add(node: &str, path: &str) -> Result<Self> {
        let node: SocketAddr = node.parse().map_err(|_| Error::Input)?;
        if !node.ip().is_loopback() || node.port() == 0 {
            return invalid();
        }
        let invitation: Invitation = serde_json::from_slice(&store::read(Path::new(path), 4096)?)?;
        invitation.floor()?;
        Ok(Self {
            node,
            invitation,
            snapshot: None,
        })
    }
    pub fn skipped(&self, origin: &str) -> bool {
        self.snapshot
            .as_ref()
            .is_some_and(|s| s.skipped.iter().any(|id| id == origin))
    }
    pub fn cached_index(&self) -> Option<&str> {
        self.snapshot.as_ref().map(|s| s.index.as_str())
    }
    pub fn evidence(&self) -> Value {
        let floor = self.invitation.floor().ok();
        let expected = floor.filter(|f| !f.is_withdrawn()).and_then(|f| {
            let params = Parameters::from(self.invitation.params().ok()?.to_bytes());
            Some(contract_id_from_code_hash(&f.code_hash()?, &params).to_string())
        });
        let cached = self.snapshot.as_ref().map(|s| {
            json!({
                "index":s.index,"matches_checkpoint":expected.as_ref()==Some(&s.index),"pointer_version":s.version,"skipped":s.skipped.len(),
                "tombstones":s.tombstones,"records":s.records.len()
            })
        });
        json!({"pointer":self.invitation.pointer,"root":self.invitation.root,
            "slug":self.invitation.slug,"checkpoint_index":expected,"floor":floor.map(|f|f.version()),
            "withdrawn":floor.map(|f|f.is_withdrawn()),"cached":cached})
    }
    pub fn refresh(&mut self) -> Result<Rows> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(20), async {
                let mut node = transport::connect(self.node).await?;
                self.read(&mut node).await
            })
            .await
            .map_err(|_| Error::Node)?
        })
    }
    async fn read(&mut self, node: &mut impl ReadOnly) -> Result<Rows> {
        let floor = self.invitation.floor()?;
        let resolver = self.invitation.resolver(floor)?;
        let bytes = node.get(resolver.pointer_id()).await?;
        let outcome = verify_pointer(resolver, &bytes)?;
        if outcome.next_floor().is_some() {
            self.invitation.checkpoint = hex::encode(&bytes);
        }
        let pointer = match outcome {
            PointerOutcome::Resolved(p) | PointerOutcome::Unchanged(p) => p,
            PointerOutcome::Withdrawn { .. } => return Err(Error::Withdrawn),
            PointerOutcome::Unavailable | PointerOutcome::NeverPublished => {
                return Err(Error::Node);
            }
            _ => return Err(Error::Conflict),
        };
        let params = self.invitation.params()?;
        let id = pointer.contract_id(&Parameters::from(params.to_bytes()));
        let raw = node.get(id).await?;
        if raw.len() > transport::LIMIT {
            return invalid();
        }
        let mut bytes = raw.as_slice();
        let state: IndexState = ciborium::de::from_reader_with_recursion_limit(&mut bytes, 32)
            .map_err(|_| Error::Response)?;
        if !bytes.is_empty() || canonical(&state) != raw {
            return Err(Error::Response);
        }
        state.verify(&params).map_err(|_| Error::Proof)?;
        let (snapshot, rows) = Snapshot::project(id.to_string(), pointer.version(), &state)?;
        if let Some(old) = &self.snapshot {
            old.check(&snapshot)?;
        }
        self.snapshot = Some(snapshot);
        Ok(rows)
    }
}

impl Snapshot {
    fn check(&self, next: &Self) -> Result<()> {
        if self.index == next.index && self.authorization != next.authorization {
            return Err(Error::Conflict);
        }
        if let Some(registry) = &self.registry {
            registry.check(next.registry.as_ref())?;
        }
        for (origin, revision) in &self.records {
            revision.check(next.records.get(origin))?;
        }
        Ok(())
    }
    fn project(index: String, version: u32, state: &IndexState) -> Result<(Self, Rows)> {
        let mut snapshot = Self {
            index,
            version,
            authorization: hash(&state.key_auth),
            registry: state
                .apps
                .as_ref()
                .map(|a| Revision::new(a.body.version, a)),
            records: BTreeMap::new(),
            skipped: vec![],
            tombstones: 0,
        };
        let mut rows = Rows::new();
        for (subject, record) in &state.records {
            let origin = subject.as_str().to_owned();
            snapshot
                .records
                .insert(origin.clone(), Revision::new(record.body.version(), record));
            let RecordBody::Live(e) = &record.body else {
                snapshot.tombstones += 1;
                continue;
            };
            let target = match &e.locator {
                Locator::Freenet { contract_id, path } => {
                    Some((contract_id.clone(), path.clone(), None, None))
                }
                Locator::AppResource {
                    app,
                    resource,
                    path,
                } => state.apps.as_ref().and_then(|a| a.get(app)).map(|a| {
                    (
                        a.contract_id.clone(),
                        a.resolve(resource, path),
                        Some(format!("{app}/{resource} {}", a.link_template)),
                        Some(resource.as_str()),
                    )
                }),
                Locator::External { .. } => None,
            };
            let Some((contract, path, mapping, resource)) = target else {
                snapshot.skipped.push(origin);
                continue;
            };
            let row = Listing {
                origin: origin.clone(),
                kind: e.kind.as_str().into(),
                title: e.title.clone(),
                contract,
                path: if path.is_empty() { "/".into() } else { path },
                description: if e.snippet.trim().is_empty() {
                    "(no description)".into()
                } else {
                    e.snippet.clone()
                },
                basis: "unknown".into(),
                publisher: None,
                mapping,
                changed: None,
                revision: Some(e.version.to_string()),
                curator_key: Some(hex::encode(record.by.as_bytes())),
            };
            if !input::valid(&row, resource) {
                snapshot.skipped.push(origin);
                continue;
            }
            rows.insert(origin, row);
        }
        if rows.len() > 10000 {
            return invalid();
        }
        Ok((snapshot, rows))
    }
}

#[cfg(test)]
mod tests;
