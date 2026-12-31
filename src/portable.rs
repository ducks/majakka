//! Offline signed directories. Trust is set by the reader, never by the envelope.
mod delivery;
use crate::{Error, Listing, Result, Source, State, digest, input, invalid, name, store};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs::File,
    io::Read,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

const LIMIT: u64 = 8 << 20;
const DOMAIN: &[u8] = b"majakka-directory-v1\0";

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Target {
    contract: String,
    path: String,
}
type Entries = BTreeMap<String, Target>;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Body {
    version: u8,
    source: String,
    revision: u64,
    signer: String,
    entries: Entries,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    body: Body,
    signature: String,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq)]
pub(super) struct Checkpoint {
    fingerprint: String,
    revision: u64,
    digest: String,
}
#[derive(Serialize, Deserialize)]
pub(super) struct Trust {
    fingerprint: String,
    pub(super) accepted: Option<Checkpoint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    delivery: Option<delivery::Subscription>,
}

fn segment(s: &str) -> bool {
    name(s) && !s.contains('/')
}
fn fingerprint(key: &VerifyingKey) -> String {
    blake3::hash(key.as_bytes()).to_hex().to_string()
}
fn decode<const N: usize>(s: &str) -> Result<[u8; N]> {
    let mut bytes = [0; N];
    hex::decode_to_slice(s, &mut bytes).map_err(|_| Error::Input)?;
    if hex::encode(bytes) != s {
        return invalid();
    }
    Ok(bytes)
}
impl Body {
    fn message(&self) -> Result<Vec<u8>> {
        if self.version != 1
            || !segment(&self.source)
            || self.revision == 0
            || self.entries.len() > 10000
            || self
                .entries
                .iter()
                .any(|(k, v)| !segment(k) || !input::portable_target(&v.contract, &v.path))
        {
            return invalid();
        }
        let mut msg = DOMAIN.to_vec();
        serde_json::to_writer(&mut msg, self)?;
        Ok(msg)
    }
    fn sign(self, key: &SigningKey) -> Result<Vec<u8>> {
        let signature = hex::encode(key.sign(&self.message()?).to_bytes());
        let bytes = serde_json::to_vec(&Envelope {
            body: self,
            signature,
        })?;
        if bytes.len() as u64 > LIMIT {
            return invalid();
        }
        Ok(bytes)
    }
}

fn verify(bytes: &[u8]) -> Result<(Body, Checkpoint)> {
    let env: Envelope = serde_json::from_slice(bytes)?;
    // Includes key order, duplicate map keys, escapes and trailing whitespace.
    if serde_json::to_vec(&env)? != bytes {
        return invalid();
    }
    let body = env.body;
    let msg = body.message()?;
    let key = VerifyingKey::from_bytes(&decode(&body.signer)?).map_err(|_| Error::Proof)?;
    let sig = Signature::from_bytes(&decode(&env.signature)?);
    key.verify_strict(&msg, &sig).map_err(|_| Error::Proof)?;
    let checkpoint = Checkpoint {
        fingerprint: fingerprint(&key),
        revision: body.revision,
        digest: blake3::hash(&msg).to_hex().to_string(),
    };
    Ok((body, checkpoint))
}
fn load(file: &str) -> Result<(Body, Checkpoint)> {
    verify(&store::read(Path::new(file), LIMIT)?)
}
pub(super) fn inspect(file: &str) -> Result<Value> {
    let (body, check) = load(file)?;
    Ok(
        json!({"signature":"valid","trust":"not checked","fingerprint":check.fingerprint,"directory":body}),
    )
}

fn signing_key(store: &store::Store) -> Result<SigningKey> {
    use std::os::unix::fs::PermissionsExt;
    let path = store.signing_path();
    if path.symlink_metadata()?.permissions().mode() & 0o077 != 0 {
        return Err(Error::Io);
    }
    let seed = store::read(&path, 32)?;
    Ok(SigningKey::from_bytes(
        seed.as_slice().try_into().map_err(|_| Error::Input)?,
    ))
}

fn export(
    store: &store::Store,
    state: &State,
    source: &str,
    revision: &str,
    file: &str,
    fields: &[&str],
) -> Result<Value> {
    let key = signing_key(store)?;
    let mut entries = Entries::new();
    if fields.is_empty() {
        return invalid();
    }
    if fields != ["--empty"] {
        for pair in fields {
            let (public, alias) = pair.split_once('=').ok_or(Error::Input)?;
            if !name(alias) || !segment(public) || entries.contains_key(public) {
                return invalid();
            }
            let x = &state
                .pins
                .get(alias)
                .ok_or(Error::MissingPin)?
                .accepted
                .listing;
            entries.insert(
                public.into(),
                Target {
                    contract: x.contract.clone(),
                    path: x.path.clone(),
                },
            );
        }
    }
    let body = Body {
        version: 1,
        source: source.into(),
        revision: revision.parse().map_err(|_| Error::Input)?,
        signer: hex::encode(key.verifying_key().as_bytes()),
        entries,
    };
    let result = json!({"source":source,"revision":body.revision,"count":body.entries.len(),
        "fingerprint":fingerprint(&key.verifying_key())});
    store::create(Path::new(file), &body.sign(&key)?)?;
    Ok(result)
}

fn trust(state: &mut State, source: &str, fp: &str, replace: Option<&str>) -> Result<Value> {
    if !segment(source) {
        return invalid();
    }
    decode::<32>(fp)?;
    if let Some(s) = state.sources.get_mut(source) {
        let t = s.portable.as_mut().ok_or(Error::Conflict)?;
        let revoked = t.delivery.as_ref().is_some_and(|d| d.revoked);
        if t.fingerprint != fp || revoked {
            if replace != Some(t.fingerprint.as_str()) {
                return Err(Error::Conflict);
            }
            if let Some(d) = &mut t.delivery {
                d.clear_pending();
                d.revoked = false;
            }
            t.fingerprint = fp.into();
            // Keep the previous evidence and revision floor until a new apply.
            s.status = if t.accepted.as_ref().is_some_and(|c| c.fingerprint == fp) {
                "imported"
            } else {
                "awaiting replacement snapshot"
            }
            .into();
        } else if replace.is_some() {
            return Err(Error::Conflict);
        }
    } else {
        if replace.is_some() || state.sources.len() >= 32 {
            return Err(Error::Conflict);
        }
        state.sources.insert(
            source.into(),
            Source {
                format: "portable".into(),
                status: "never imported".into(),
                portable: Some(Trust {
                    fingerprint: fp.into(),
                    accepted: None,
                    delivery: None,
                }),
                ..Default::default()
            },
        );
    }
    // A v1 writer would silently discard the trust binding on its next save.
    state.version = state.version.max(2);
    Ok(json!({"source":source,"trusted":fp}))
}

fn target(x: &Listing) -> Target {
    Target {
        contract: x.contract.clone(),
        path: x.path.clone(),
    }
}

fn update(state: &mut State, file: &str, expected: Option<&str>) -> Result<Value> {
    let (body, check) = load(file)?;
    let source = &body.source;
    if state
        .sources
        .get(source)
        .and_then(|s| s.portable.as_ref())
        .is_some_and(|t| t.delivery.is_some())
    {
        return Err(Error::Conflict);
    }
    review(state, body, check, expected)
}

fn validate(t: &Trust, check: &Checkpoint) -> Result<()> {
    if t.fingerprint != check.fingerprint || t.delivery.as_ref().is_some_and(|d| d.revoked) {
        return Err(Error::UntrustedSigner);
    }
    if let Some(last) = &t.accepted {
        delivery::progress(last, check)?;
    }
    Ok(())
}

fn review(
    state: &mut State,
    body: Body,
    check: Checkpoint,
    expected: Option<&str>,
) -> Result<Value> {
    let source = &body.source;
    let s = state.sources.get(source).ok_or(Error::UntrustedSigner)?;
    let t = s.portable.as_ref().ok_or(Error::Conflict)?;
    validate(t, &check)?;
    let same = t.accepted.as_ref() == Some(&check);
    let mut changes = Vec::new();
    let mut conflicts = BTreeMap::<&str, BTreeMap<&str, String>>::new();
    for (key, to) in &body.entries {
        let from = s.rows.get(key).map(target);
        for (other, directory) in &state.sources {
            if other != source
                && let Some(row) = directory.rows.get(key)
                && (row.contract != to.contract || row.path != to.path)
            {
                conflicts
                    .entry(key)
                    .or_default()
                    .insert(other, crate::id(other, row));
            }
        }
        if from.as_ref() != Some(to) {
            changes.push(json!({"name":format!("{source}/{key}"),"action":if from.is_some(){"move"}else{"add"},"from":from,"to":to}));
        }
    }
    for (key, x) in &s.rows {
        if !body.entries.contains_key(key) {
            changes.push(json!({"name":format!("{source}/{key}"),"action":"remove","from":target(x),"to":null}));
        }
    }
    let token = digest((&t.accepted, &check, &conflicts));
    let mut report = json!({"source":source,"previous":t.accepted,"incoming":check,"changes":changes,"conflicts":conflicts,
        "status":if same {"unchanged"} else {"preview"},"token":token});
    if let Some(d) = &t.delivery {
        report["delivery"] = d.summary();
    }
    if let Some(expected) = expected
        && !same
    {
        if expected != token {
            return Err(Error::StalePreview);
        }
        let s = state.sources.get_mut(source).ok_or(Error::Conflict)?;
        let t = s.portable.as_mut().ok_or(Error::Conflict)?;
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| Error::Io)?
            .as_secs();
        s.rows = body
            .entries
            .into_iter()
            .map(|(origin, d)| {
                let row = Listing {
                    title: format!("{source}/{origin}"),
                    origin: origin.clone(),
                    kind: "destination".into(),
                    description: "Signed directory entry".into(),
                    basis: "curated".into(),
                    contract: d.contract,
                    path: d.path,
                    curator_key: Some(body.signer.clone()),
                    publisher: None,
                    mapping: None,
                    revision: None,
                    changed: None,
                };
                (origin, row)
            })
            .collect();
        if let Some(d) = &mut t.delivery {
            d.accept();
            report["delivery"] = d.summary();
        }
        t.accepted = Some(check);
        if t.delivery.is_none() {
            s.attempt = Some(now);
        }
        s.observed = Some(now);
        s.status = "imported".into();
        report["status"] = json!("applied");
    }
    Ok(report)
}

pub(super) fn plan(file: &str, address: &str) -> Result<Value> {
    delivery::plan(file, address).map(|(report, _)| report)
}

impl Trust {
    pub(super) fn summary(&self) -> Value {
        let mut info = json!({"fingerprint":self.fingerprint,"accepted":self.accepted});
        if let Some(d) = &self.delivery {
            info["delivery"] = d.summary();
        }
        info
    }
    pub(super) fn fetch_enabled(&self) -> bool {
        self.delivery
            .as_ref()
            .is_some_and(|d| d.enabled && !d.revoked)
    }
}

pub(super) fn run(store: &store::Store, state: &mut State, args: &[&str]) -> Result<Value> {
    let result = match args {
        ["follow", source, address, "--fingerprint", fp] => {
            delivery::follow(state, source, address, fp)?
        }
        ["fetch", source, "--port", port] => return delivery::fetch(store, state, source, port),
        ["disable" | "enable" | "revoke", source] => delivery::control(state, source, args[0])?,
        ["preview", "--source", name] => return delivery::cached(state, name, None),
        ["apply", "--source", name, "--expect", token] => {
            delivery::cached(state, name, Some(token))?
        }
        ["resolve", name] => return delivery::resolve(state, name),
        ["publish", ..] => return delivery::publish(store, args),
        ["keygen"] => {
            let mut seed = [0; 32];
            File::open("/dev/urandom")?.read_exact(&mut seed)?;
            store::create(&store.signing_path(), &seed)?;
            return Ok(
                json!({"fingerprint":fingerprint(&SigningKey::from_bytes(&seed).verifying_key())}),
            );
        }
        ["fingerprint"] => {
            return Ok(json!({"fingerprint":fingerprint(&signing_key(store)?.verifying_key())}));
        }
        ["export", source, rev, file, fields @ ..] => {
            return export(store, state, source, rev, file, fields);
        }
        ["trust", source, fp] => trust(state, source, fp, None)?,
        ["trust", source, fp, "--replace", old] => trust(state, source, fp, Some(old))?,
        ["preview", file] => return update(state, file, None),
        ["apply", file, "--expect", token] => {
            let result = update(state, file, Some(token))?;
            if result["status"] == "unchanged" {
                return Ok(result);
            }
            result
        }
        _ => return invalid(),
    };
    store.save(state)?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn public_vectors() {
        for (source, seed, records) in [
            (
                "moist",
                1,
                vec![
                    ("river", "2", "/?room=abc"),
                    ("notes", "3", "/caf%C3%A9%20guide/"),
                ],
            ),
            ("inland", 2, vec![("river", "4", "/other/")]),
        ] {
            let key = SigningKey::from_bytes(&[seed; 32]);
            let body = Body {
                version: 1,
                source: source.into(),
                revision: 1,
                signer: hex::encode(key.verifying_key().as_bytes()),
                entries: records
                    .into_iter()
                    .map(|(k, last, path)| {
                        (
                            k.into(),
                            Target {
                                contract: format!("{}{last}", "1".repeat(31)),
                                path: path.into(),
                            },
                        )
                    })
                    .collect(),
            };
            let bytes = body.sign(&key).unwrap();
            let path = format!("fixtures/{source}.majakka");
            assert_eq!(std::fs::read(path).unwrap(), bytes);
            let (parsed, checkpoint) = verify(&bytes).unwrap();
            assert_eq!(checkpoint.fingerprint, fingerprint(&key.verifying_key()));
            assert_eq!(parsed.source, source);
        }
    }

    #[test]
    fn rejects_malformed_targets() {
        for path in [
            "//",
            "/a//",
            "a",
            "/..",
            "/%",
            "/%2",
            "/%GG",
            "/%00",
            "/%2e",
            "/a/%2E./",
            "/%252e",
            "/%5c",
            "/%2F",
            "/%C0%AE",
            "/?room=",
            "/?room=0",
            "/?room=abc&x=y",
            "/a?room=abc",
            "/a#x",
            "/\\",
            "/%e2%80%ae",
        ] {
            assert!(!input::portable_target(&"1".repeat(32), path), "{path}");
        }
    }
}
