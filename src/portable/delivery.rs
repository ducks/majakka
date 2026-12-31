//! One explicitly fetched, signed snapshot per subscription. The pending bytes
//! and revision floor share the existing profile lock and atomic state file.
use super::{Checkpoint, Trust, review, segment, signing_key, trust, validate, verify};
use crate::{Error, Result, State, input, invalid, store::Store, summary};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs,
    io::Read,
    process::{Command, Stdio},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const LIMIT: u64 = 1 << 20;
const FILE: &str = "directory.json";

#[derive(Serialize, Deserialize)]
pub(super) struct Subscription {
    contract: String,
    pub(super) enabled: bool,
    pub(super) revoked: bool,
    last_error: Option<String>,
    fetched: Option<u64>,
    pending: Option<Checkpoint>,
    bytes: Option<String>,
    accepted_file: Option<String>,
}

impl Subscription {
    pub(super) fn summary(&self) -> Value {
        json!({"contract":self.contract,"path":format!("/{FILE}"),"enabled":self.enabled,
            "revoked":self.revoked,"last_error":self.last_error,"last_verified_fetch":self.fetched,"pending":self.pending,"accepted_file_blake3":self.accepted_file})
    }
    pub(super) fn clear_pending(&mut self) {
        self.pending = None;
        self.bytes = None;
    }
    pub(super) fn accept(&mut self) {
        self.accepted_file = self
            .bytes
            .as_ref()
            .map(|s| blake3::hash(s.as_bytes()).to_hex().to_string());
        self.pending = None;
    }
}

pub(super) fn progress(last: &Checkpoint, next: &Checkpoint) -> Result<()> {
    if next.revision < last.revision {
        return Err(Error::Rollback);
    }
    if next.revision == last.revision && next != last {
        return Err(Error::RevisionConflict);
    }
    Ok(())
}

fn subscription<'a>(state: &'a mut State, name: &str) -> Result<&'a mut Subscription> {
    state
        .sources
        .get_mut(name)
        .ok_or(Error::NoMatch)?
        .portable
        .as_mut()
        .and_then(|t| t.delivery.as_mut())
        .ok_or(Error::Conflict)
}

pub(super) fn follow(state: &mut State, name: &str, contract: &str, fp: &str) -> Result<Value> {
    if !input::portable_target(contract, "/") {
        return invalid();
    }
    if state.sources.contains_key(name) {
        return Err(Error::Conflict);
    }
    trust(state, name, fp, None)?;
    let s = state.sources.get_mut(name).ok_or(Error::NoMatch)?;
    let t = s.portable.as_mut().ok_or(Error::Conflict)?;
    t.delivery = Some(Subscription {
        contract: contract.into(),
        enabled: true,
        revoked: false,
        last_error: None,
        fetched: None,
        pending: None,
        bytes: None,
        accepted_file: None,
    });
    state.version = 3;
    Ok(json!({"source":name,"directory":t.summary()}))
}

pub(super) fn control(state: &mut State, name: &str, op: &str) -> Result<Value> {
    let d = subscription(state, name)?;
    match op {
        "disable" => d.enabled = false,
        "enable" if !d.revoked => d.enabled = true,
        "revoke" => {
            d.enabled = false;
            d.revoked = true;
            d.clear_pending();
            state.sources.get_mut(name).ok_or(Error::NoMatch)?.status = "trust revoked".into();
        }
        _ => return Err(Error::Conflict),
    }
    Ok(json!({"source":name,"delivery":subscription(state,name)?.summary()}))
}

fn port(value: &str) -> Result<u16> {
    value
        .parse::<u16>()
        .ok()
        .filter(|n| *n != 0)
        .ok_or(Error::Input)
}

fn download(contract: &str, port: u16) -> Result<Vec<u8>> {
    if !input::portable_target(contract, "/") {
        return invalid();
    }
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .proxy(None)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(8)))
        .max_response_header_size(16384)
        .http_status_as_error(false)
        .build()
        .into();
    let base = format!("http://127.0.0.1:{port}/v1/contract/web/{contract}/");
    // Root refreshes the gateway's extracted website. Never follow a redirect.
    for path in ["", FILE] {
        let mut r = agent
            .get(format!("{base}{path}"))
            .call()
            .map_err(|_| Error::Node)?;
        if r.status() != 200 || r.headers().contains_key("content-encoding") {
            return Err(Error::Response);
        }
        let mut buf = vec![];
        r.body_mut()
            .as_reader()
            .take(LIMIT + 1)
            .read_to_end(&mut buf)
            .map_err(|_| Error::Response)?;
        if buf.len() as u64 > LIMIT || buf.is_empty() {
            return Err(Error::Response);
        }
        if path == FILE {
            return Ok(buf);
        }
    }
    Err(Error::Response)
}

fn receive(name: &str, t: &Trust, bytes: &[u8]) -> Result<Checkpoint> {
    let (body, c) = verify(bytes)?;
    if body.source != name {
        return Err(Error::Conflict);
    }
    validate(t, &c)?;
    let d = t.delivery.as_ref().ok_or(Error::Conflict)?;
    if let Some(old) = &d.pending {
        progress(old, &c)?;
        if old == &c && d.bytes.as_ref().is_none_or(|s| s.as_bytes() != bytes) {
            return Err(Error::RevisionConflict);
        }
    }
    if t.accepted.as_ref() == Some(&c)
        && d.accepted_file.as_deref() != Some(blake3::hash(bytes).to_hex().as_str())
    {
        return Err(Error::RevisionConflict);
    }
    Ok(c)
}

pub(super) fn fetch(store: &Store, state: &mut State, name: &str, endpoint: &str) -> Result<Value> {
    let port = port(endpoint)?;
    let s = state.sources.get_mut(name).ok_or(Error::NoMatch)?;
    let t = s.portable.as_mut().ok_or(Error::Conflict)?;
    let d = t.delivery.as_ref().ok_or(Error::Conflict)?;
    if !d.enabled || d.revoked {
        return Err(Error::Conflict);
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| Error::Io)?
        .as_secs();
    s.attempt = Some(now);
    let result = download(&d.contract, port).and_then(|bytes| {
        let c = receive(name, t, &bytes)?;
        let same = t.accepted.as_ref() == Some(&c);
        let d = t.delivery.as_mut().ok_or(Error::Conflict)?;
        let hash = blake3::hash(&bytes).to_hex().to_string();
        d.bytes = Some(String::from_utf8(bytes).map_err(|_| Error::Input)?);
        d.pending = (!same).then_some(c.clone());
        d.fetched = Some(now);
        d.last_error = None;
        Ok(json!({
            "source":name, "snapshot":c, "file_blake3":hash,
            "status":if same {"unchanged"} else {"pending"}, "delivery":d.summary()
        }))
    });
    if let Err(e) = &result {
        subscription(state, name)?.last_error = Some(format!("{e:?}"));
    }
    store.save(state)?;
    result
}

pub(super) fn cached(state: &mut State, name: &str, expected: Option<&str>) -> Result<Value> {
    let d = subscription(state, name)?;
    if d.revoked {
        return Err(Error::UntrustedSigner);
    }
    let (body, check) = verify(d.bytes.as_deref().ok_or(Error::NoMatch)?.as_bytes())?;
    if body.source != name {
        return Err(Error::Conflict);
    }
    review(state, body, check, expected)
}

pub(super) fn resolve(state: &State, name: &str) -> Result<Value> {
    let (source, origin) = name.split_once('/').ok_or(Error::Input)?;
    if !segment(source) || !segment(origin) {
        return invalid();
    }
    let s = state.sources.get(source).ok_or(Error::NoMatch)?;
    let t = s.portable.as_ref().ok_or(Error::Conflict)?;
    let x = s.rows.get(origin).ok_or(Error::NoMatch)?;
    Ok(
        json!({"name":name,"source":source,"contract":x.contract,"path":x.path,
        "snapshot":t.accepted,"evidence":summary(s),"reachability":"unchecked","content_verified":false}),
    )
}

pub(super) fn plan(file: &str, address: &str) -> Result<(Value, Vec<u8>)> {
    if !input::portable_target(address, "/") {
        return invalid();
    }
    let bytes = crate::store::read(std::path::Path::new(file), LIMIT)?;
    let (body, check) = verify(&bytes)?;
    Ok((
        json!({"address":format!("{address}/{FILE}"),"source":body.source,
        "snapshot":check,"bytes":bytes.len(),"file_blake3":blake3::hash(&bytes).to_hex().to_string(),
        "status":"planned"}),
        bytes,
    ))
}

fn fdev(args: &[&str]) -> Result<String> {
    let mut cmd = Command::new("timeout");
    cmd.args(["-k", "2", "40", "fdev"])
        .args(args)
        .stdin(Stdio::null())
        .env_clear();
    for key in [
        "HOME",
        "PATH",
        "XDG_DATA_HOME",
        "XDG_CONFIG_HOME",
        "XDG_CACHE_HOME",
        "TMPDIR",
    ] {
        if let Some(value) = std::env::var_os(key) {
            cmd.env(key, value);
        }
    }
    let out = cmd.output()?;
    if !out.status.success() {
        return Err(Error::Node);
    }
    Ok(format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    ))
}

pub(super) fn publish(store: &Store, args: &[&str]) -> Result<Value> {
    let [
        "publish",
        file,
        "--address",
        address,
        "--key",
        alias,
        "--port",
        endpoint,
        "--private-lab",
        rest @ ..,
    ] = args
    else {
        return invalid();
    };
    let op = match rest {
        [] => "publish",
        ["--update"] => "update",
        _ => return invalid(),
    };
    let port = port(endpoint)?;
    if !segment(alias) || alias.starts_with('-') {
        return invalid();
    }
    let (mut report, bytes) = plan(file, address)?;
    let key = signing_key(store)?;
    if report["snapshot"]["fingerprint"] != super::fingerprint(&key.verifying_key()) {
        return Err(Error::UntrustedSigner);
    }
    // Refuse a normal host network even if the caller supplied a loopback port.
    let interfaces = fs::read_to_string("/proc/net/dev")?;
    if !interfaces
        .lines()
        .skip(2)
        .filter_map(|line| line.split_once(':').map(|x| x.0.trim()))
        .eq(["lo"])
    {
        return Err(Error::Conflict);
    }
    if !fdev(&["website", "list"])?
        .lines()
        .any(|l| l.split_whitespace().eq([*alias, *address]))
    {
        return Err(Error::Conflict);
    }
    let stage = tempfile::tempdir()?;
    fs::write(
        stage.path().join("index.html"),
        "<!doctype html><title>Majakka</title>",
    )?;
    fs::write(stage.path().join(FILE), bytes)?;
    let url = format!("ws://127.0.0.1:{port}/v1/contract/command?encodingProtocol=native");
    let out = fdev(&[
        "--node-url",
        &url,
        "website",
        op,
        stage.path().to_str().ok_or(Error::Input)?,
        "--key",
        alias,
        "--timeout",
        "30",
    ])?;
    if !out.contains(address) {
        return Err(Error::Response);
    }
    report["status"] = json!("submitted");
    Ok(report)
}
