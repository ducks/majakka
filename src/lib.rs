#[allow(dead_code, unused_imports, clippy::collapsible_if)]
mod atlas_common;
mod input;
mod native;
mod portable;
mod store;
use input::{Listing, name};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Debug, Clone, Copy)]
#[repr(u8)]
pub enum Error {
    NoMatch = 2,
    MissingPin,
    Ambiguous,
    Conflict,
    Input,
    Io,
    Node,
    Response,
    Proof,
    Withdrawn,
    UntrustedSigner,
    Rollback,
    RevisionConflict,
    StalePreview,
}
type Result<T> = std::result::Result<T, Error>;
impl From<std::io::Error> for Error {
    fn from(_: std::io::Error) -> Self {
        Self::Io
    }
}
impl From<serde_json::Error> for Error {
    fn from(_: serde_json::Error) -> Self {
        Self::Input
    }
}
fn invalid<T>() -> Result<T> {
    Err(Error::Input)
}

#[derive(Default, Serialize, Deserialize)]
struct State {
    version: u8,
    sources: BTreeMap<String, Source>,
    pins: BTreeMap<String, Pin>,
}
#[derive(Default, Serialize, Deserialize)]
struct Source {
    file: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    native: Option<native::Native>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    portable: Option<portable::Trust>,
    format: String,
    observed: Option<u64>,
    attempt: Option<u64>,
    status: String,
    rows: BTreeMap<String, Listing>,
}
#[derive(Serialize, Deserialize, Clone)]
struct Choice {
    source: String,
    listing: Listing,
    observed: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    atlas_index: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    directory: Option<portable::Checkpoint>,
}
#[derive(Serialize, Deserialize)]
struct Pin {
    accepted: Choice,
    history: Vec<Choice>,
}
fn digest(value: impl Serialize) -> String {
    blake3::hash(&serde_json::to_vec(&value).expect("serializable model"))
        .to_hex()
        .to_string()
}
fn id(source: &str, row: &Listing) -> String {
    digest((source, row))
}
fn summary(s: &Source) -> Value {
    let mut out = json!({"format":s.format,"status":s.status,"last_observed":s.observed,
        "last_attempt":s.attempt,"count":s.rows.len(),"freshness":"unknown","assurance":"unverified local file"});
    if let Some(trust) = &s.portable {
        out["directory"] = trust.summary();
        out["assurance"] = json!(if trust.accepted.is_some() {
            "signed directory snapshot"
        } else {
            "no verified snapshot"
        });
    }
    if let Some(n) = &s.native {
        out["atlas"] = n.evidence();
        out["assurance"] = if s.observed.is_some() {
            json!("verified curator records")
        } else {
            json!("no verified snapshot")
        };
    }
    out
}
fn candidate(key: &str, evidence: &Value, x: &Listing) -> Value {
    json!({"id":id(key,x),"source":key,"listing":x,"evidence":evidence})
}
impl State {
    fn select(&self, token: &str) -> Result<Choice> {
        if token.len() != 64 || !token.bytes().all(|b| b.is_ascii_hexdigit()) {
            return invalid();
        }
        let mut found = None;
        for (key, s) in &self.sources {
            for x in s.rows.values() {
                if id(key, x) == token {
                    if found.is_some() {
                        return Err(Error::Ambiguous);
                    }
                    found = Some(Choice {
                        source: key.clone(),
                        listing: x.clone(),
                        observed: s.observed.ok_or(Error::Io)?,
                        directory: s.portable.as_ref().and_then(|t| t.accepted.clone()),
                        atlas_index: s
                            .native
                            .as_ref()
                            .and_then(|n| n.cached_index())
                            .map(str::to_owned),
                    });
                }
            }
        }
        found.ok_or(Error::NoMatch)
    }
    fn report(&self, alias: &str, full: bool) -> Result<Value> {
        if !name(alias) {
            return invalid();
        }
        let p = self.pins.get(alias).ok_or(Error::MissingPin)?;
        let a = &p.accepted;
        let s = self.sources.get(&a.source).ok_or(Error::Io)?;
        let x = &a.listing;
        let latest = s.rows.get(&x.origin);
        let decision = match latest {
            None if s.native.as_ref().is_some_and(|n| n.skipped(&x.origin)) => "unsupported target",
            None => "delisted",
            Some(y) if x != y => "review",
            _ => "unchanged",
        };
        let mut alternatives = vec![];
        for (key, other) in &self.sources {
            for y in other.rows.values() {
                if (key != &a.source || y.origin != x.origin)
                    && (y.origin == x.origin || y.title == x.title)
                    && (x.contract != y.contract || x.path != y.path)
                {
                    alternatives.push(json!({"source":key,"id":id(key,y),"origin":y.origin,
                        "status":other.status,"contract":y.contract,"path":y.path}));
                }
            }
        }
        let mut out = json!({"alias":alias,"contract":x.contract,"path":x.path,"source":a.source,"origin":x.origin,"kind":x.kind,"basis":"reader pin","token":digest((alias,p)),"reachability":"unchecked","evidence":summary(s),"last_snapshot":decision,"alternatives":alternatives});
        if let Some(directory) = &a.directory {
            out["pinned_directory"] = json!(directory);
        }
        if full {
            out["accepted"] = json!(a);
            out["previous"] = json!(p.history);
            out["latest"] = json!(latest.map(|y| candidate(&a.source, &summary(s), y)));
        }
        Ok(out)
    }
    fn sync(&mut self, key: &str) -> Result<Value> {
        let s = self.sources.get_mut(key).ok_or(Error::NoMatch)?;
        if s.portable.is_some() {
            return Err(Error::Conflict);
        }
        s.attempt = Some(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(|_| Error::Io)?
                .as_secs(),
        );
        let result = if let Some(n) = s.native.as_mut() {
            n.refresh()
        } else {
            store::read(&s.file, 8 << 20)
                .and_then(|b| input::parse(&s.format, &b))
                .and_then(|rows| {
                    // A projection can carry a version claim, but no signature.
                    // Refuse a visible fork or rollback between adjacent snapshots.
                    if s.format == "atlas" {
                        for (origin, row) in &rows {
                            if let Some(old) = s.rows.get(origin) {
                                let version = |r: &Listing| {
                                    r.revision
                                        .as_deref()
                                        .and_then(|v| v.parse::<u64>().ok())
                                        .ok_or(Error::Input)
                                };
                                if row != old && version(row)? <= version(old)? {
                                    return Err(Error::Conflict);
                                }
                            }
                        }
                    }
                    Ok(rows)
                })
        };
        match result {
            Ok(rows) => {
                s.status = "imported".into();
                s.observed = s.attempt;
                s.rows = rows;
                Ok(summary(s))
            }
            Err(e) => {
                s.status = match e {
                    Error::Conflict => "conflicting revision",
                    Error::Io | Error::Node => "unavailable",
                    Error::Proof => "invalid signature or index",
                    Error::Response => "invalid response",
                    Error::Withdrawn => "pointer withdrawn",
                    _ => "rejected",
                }
                .into();
                Err(e)
            }
        }
    }
    fn apply(&mut self, args: &[&str]) -> Result<Value> {
        match args {
            ["init"] => Ok(json!("ready")),
            ["source", "add", key, "--file", file] => {
                self.apply(&["source", "add", key, "--file", file, "--format", "local"])
            }
            ["source", "add", key, "--file", file, "--format", format] => {
                if !name(key)
                    || key.contains('/')
                    || file.contains("://")
                    || file.is_empty()
                    || !matches!(*format, "local" | "atlas" | "yhteys")
                {
                    return invalid();
                }
                if self.sources.contains_key(*key) || self.sources.len() >= 32 {
                    return Err(Error::Conflict);
                }
                let file = std::env::current_dir()?.join(file);
                if !file.is_file() || file.is_symlink() {
                    return invalid();
                }
                self.sources.insert(
                    key.to_string(),
                    Source {
                        file,
                        format: format.to_string(),
                        status: "never imported".into(),
                        ..Default::default()
                    },
                );
                Ok(json!({"added":key}))
            }
            ["source", "add", key, "--node", node, "--atlas", invitation] => {
                if !name(key) || key.contains('/') {
                    return invalid();
                }
                if self.sources.contains_key(*key) || self.sources.len() >= 32 {
                    return Err(Error::Conflict);
                }
                let source = Source {
                    native: Some(native::Native::add(node, invitation)?),
                    format: "atlas-native".into(),
                    status: "never imported".into(),
                    ..Default::default()
                };
                let result = json!({"added":key,"evidence":summary(&source)});
                self.sources.insert(key.to_string(), source);
                Ok(result)
            }
            ["sync"] => {
                let mut sources = self.sources.keys();
                let key = sources.next().ok_or(Error::NoMatch)?.clone();
                if sources.next().is_some() {
                    return Err(Error::Ambiguous);
                }
                self.sync(&key)
            }
            ["sync", key] => self.sync(key),
            ["search", q] => {
                if q.len() > 512 {
                    return invalid();
                }
                let q = q.to_lowercase();
                let mut matches = vec![];
                for (key, s) in &self.sources {
                    let evidence = summary(s);
                    for x in s.rows.values() {
                        if [&x.title, &x.description, &x.origin]
                            .iter()
                            .any(|t| t.to_lowercase().contains(&q))
                        {
                            matches.push(candidate(key, &evidence, x))
                        }
                    }
                }
                if matches.is_empty() {
                    return Err(Error::NoMatch);
                }
                Ok(json!(matches))
            }
            ["show", token] => {
                let a = self.select(token)?;
                Ok(candidate(
                    &a.source,
                    &summary(&self.sources[&a.source]),
                    &a.listing,
                ))
            }
            ["pin", token, "--as", alias] | ["pin", token, "--as", alias, "--expect", _] => {
                if !name(alias) {
                    return invalid();
                }
                let accepted = self.select(token)?;
                if self.sources[&accepted.source].status != "imported" {
                    return Err(Error::Conflict);
                }
                let mut history = vec![];
                match (self.pins.get(*alias), args.get(5)) {
                    (None, None) => {}
                    (Some(old), Some(expected)) if digest((alias, old)) == **expected => {
                        history = old.history.clone();
                        history.push(old.accepted.clone());
                    }
                    _ => return Err(Error::Conflict),
                }
                self.pins
                    .insert(alias.to_string(), Pin { accepted, history });
                self.report(alias, false)
            }
            ["resolve", alias] | ["resolve", alias, "--offline"] => self.report(alias, false),
            ["explain", alias] => self.report(alias, true),
            ["changes"] => {
                let mut reports = vec![];
                for key in self.pins.keys() {
                    let v = self.report(key, false)?;
                    if v["last_snapshot"] != "unchanged"
                        || v["evidence"]["status"] != "imported"
                        || v["alternatives"] != json!([])
                    {
                        reports.push(self.report(key, true)?)
                    }
                }
                Ok(json!(reports))
            }
            ["doctor"] => {
                let native = self.sources.values().any(|s| s.native.is_some());
                let follows = self.sources.values().any(|s| {
                    s.portable
                        .as_ref()
                        .is_some_and(portable::Trust::fetch_enabled)
                });
                let network = match (native, follows) {
                    (true, true) => "explicit directory fetch or native sync",
                    (true, false) => "explicit sync only",
                    (false, true) => "explicit directory fetch only",
                    _ => "disabled",
                };
                let sources = self
                    .sources
                    .iter()
                    .map(|(k, v)| (k, summary(v)))
                    .collect::<BTreeMap<_, _>>();
                Ok(json!({"sources":sources,"pins":self.pins.len(),"network":network}))
            }
            ["export"] => Ok(json!(self)),
            _ => invalid(),
        }
    }
}
pub fn run(args: &[&str]) -> Result<Value> {
    if let ["directory", "plan", file, "--address", address] = args {
        return portable::plan(file, address);
    }
    if let ["directory", "inspect", file] = args {
        return portable::inspect(file);
    }
    let (store, mut state) = store::Store::open(args == ["init"])?;
    if let ["directory", rest @ ..] = args {
        return portable::run(&store, &mut state, rest);
    }
    let result = state.apply(args);
    if (args == ["sync"] && state.sources.len() == 1)
        || matches!(args, ["sync", key] if state.sources.contains_key(*key))
        || result.is_ok() && matches!(args, ["init"] | ["source", ..] | ["pin", ..])
    {
        store.save(&state)?
    }
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_names() {
        for bad in ["", "/a", "a/", "a//b", "a/..", "aB", "а", "a\n"] {
            assert!(!name(bad))
        }
        assert!(name("moist/tributary"))
    }
}
