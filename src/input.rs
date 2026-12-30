use crate::{Error, Result, invalid};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Listing {
    pub origin: String,
    pub title: String,
    pub kind: String,
    pub contract: String,
    pub path: String,
    pub description: String,
    pub basis: String,
    #[serde(default)]
    pub publisher: Option<String>,
    #[serde(default)]
    pub mapping: Option<String>,
    #[serde(default)]
    pub revision: Option<String>,
    #[serde(default)]
    pub changed: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub curator_key: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct List {
    version: u32,
    entries: Vec<Listing>,
}

pub fn name(s: &str) -> bool {
    s.len() <= 80
        && s.split('/').all(|p| {
            !p.is_empty()
                && p.len() <= 40
                && p.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
}
fn base(s: &str, n: usize) -> bool {
    s.len() <= 64 && bs58::decode(s).into_vec().is_ok_and(|v| v.len() == n)
}
fn safe(s: &str) -> bool {
    !s.trim().is_empty() && s.len() <= 512 && !s.chars().any(|c| {
        c.is_control() || matches!(c,'\u{061c}'|'\u{200b}'..='\u{200f}'|'\u{2028}'..='\u{202e}'|'\u{2060}'..='\u{206f}'|'\u{feff}')
    })
}
// Only a verified registry entry supplies a resource. Never infer that
// authority from the user-visible mapping label or a file's metadata.
fn valid_path(path: &str, app_resource: Option<&str>) -> bool {
    let Some(route) = path.strip_prefix('/') else {
        return false;
    };
    if let (Some(resource), Some(query)) = (app_resource, route.strip_prefix('?')) {
        let Some((key, value)) = query.split_once('=') else {
            return false;
        };
        // Atlas checks the resource is nonempty base58. Require its exact
        // spelling, so the listing suffix cannot add or override parameters.
        return !key.is_empty()
            && key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
            && value == resource;
    }
    let route = if app_resource.is_some() {
        route.strip_prefix('#').unwrap_or(route)
    } else {
        route
    };
    // A single trailing slash belongs to the address. Keep it for pinning.
    route.split_terminator('/').all(|s| {
        !matches!(s, "" | "." | "..")
            && s.bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"-._~".contains(&c))
    })
}

pub fn valid(x: &Listing, app_resource: Option<&str>) -> bool {
    base(&x.contract, 32)
        && x.path.len() <= 512
        && valid_path(&x.path, app_resource)
        && x.origin.len() <= 160
        && x.origin
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-._:".contains(&c))
        && [&x.origin, &x.title, &x.kind, &x.description]
            .into_iter()
            .all(|v| safe(v))
        && [&x.publisher, &x.mapping, &x.revision, &x.changed]
            .into_iter()
            .flatten()
            .all(|v| safe(v))
        && matches!(
            x.basis.as_str(),
            "curated" | "machine" | "publisher" | "unknown"
        )
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Atlas {
    subject_id: String,
    version: u64,
    kind: String,
    title: String,
    locator: String,
    #[serde(rename = "featured")]
    _featured: bool,
    #[serde(rename = "added_at")]
    _added: u64,
    #[serde(rename = "class")]
    _class: serde::de::IgnoredAny,
    #[serde(rename = "verified")]
    _verified: serde::de::IgnoredAny,
    #[serde(rename = "ext")]
    _ext: serde::de::IgnoredAny,
}
fn atlas(a: Atlas) -> Result<Listing> {
    if a.version == 0 || !base(&a.subject_id, 9) {
        return invalid();
    }
    let target = a.locator.strip_prefix("freenet:").ok_or(Error::Input)?;
    let (contract, path) = target.split_at(target.find('/').unwrap_or(target.len()));
    Ok(Listing {
        origin: a.subject_id,
        title: a.title,
        contract: contract.into(),
        path: if path.is_empty() {
            "/".into()
        } else {
            path.into()
        },
        kind: a.kind,
        revision: Some(a.version.to_string()),
        basis: "unknown".into(),
        description: "omitted by atlasctl".into(),
        publisher: None,
        mapping: None,
        changed: None,
        curator_key: None,
    })
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Collection {
    version: u32,
    items: Vec<Item>,
}
#[derive(Deserialize)]
struct Item {
    origin: Origin,
    display: Location,
    locations: Vec<Location>,
    payload: Payload,
    revision: String,
}
#[derive(Deserialize)]
struct Origin {
    publisher: String,
    publication: String,
}
#[derive(Deserialize, PartialEq)]
struct Location {
    transport: String,
    contract: String,
    path: String,
}
#[derive(Deserialize)]
struct Payload {
    id: String,
    kind: String,
    title: String,
    abstract_text: String,
}
fn yhteys(i: Item) -> Result<Listing> {
    let p = i.payload;
    let d = i.display;
    if d.transport != "freenet"
        || i.locations.as_slice() != std::slice::from_ref(&d)
        || !i
            .origin
            .publisher
            .strip_prefix("did:key:z")
            .is_some_and(|s| base(s, 34))
        || [&p.id, &i.origin.publication]
            .iter()
            .any(|s| s.is_empty() || s.contains(':'))
        || i.revision.len() != 64
        || !i.revision.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return invalid();
    }
    Ok(Listing {
        origin: format!("{}:{}:{}", i.origin.publisher, i.origin.publication, p.id),
        publisher: Some(i.origin.publisher),
        title: p.title,
        description: p.abstract_text,
        kind: p.kind,
        contract: d.contract,
        path: format!("/{}", d.path),
        basis: "publisher".into(),
        revision: Some(i.revision),
        mapping: None,
        changed: None,
        curator_key: None,
    })
}
pub fn parse(format: &str, bytes: &[u8]) -> Result<BTreeMap<String, Listing>> {
    // Bound even ignored extension values before allocating typed rows.
    let (mut depth, mut string, mut escape) = (0usize, false, false);
    for &b in bytes {
        if escape {
            escape = false;
            continue;
        }
        match b {
            b'\\' if string => escape = true,
            b'"' => string = !string,
            b'{' | b'[' if !string => {
                depth += 1;
                if depth > 16 {
                    return invalid();
                }
            }
            b'}' | b']' if !string => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    let rows = match format {
        "local" => {
            let l: List = serde_json::from_slice(bytes)?;
            if l.version != 1 {
                return invalid();
            }
            l.entries
        }
        "atlas" => serde_json::from_slice::<Vec<Atlas>>(bytes)?
            .into_iter()
            .map(atlas)
            .collect::<Result<Vec<_>>>()?,
        "yhteys" => {
            let c: Collection = serde_json::from_slice(bytes)?;
            if c.version != 0 {
                return invalid();
            }
            c.items
                .into_iter()
                .map(yhteys)
                .collect::<Result<Vec<_>>>()?
        }
        _ => return invalid(),
    };
    if rows.len() > 10000 {
        return invalid();
    }
    let mut map = BTreeMap::new();
    for x in rows {
        if x.curator_key.is_some() || !valid(&x, None) || map.insert(x.origin.clone(), x).is_some()
        {
            return invalid();
        }
    }
    Ok(map)
}

/// Signed directories carry literal destinations, never app templates.
/// Decode segments only for validation. Keep the original spelling in the pin.
pub fn portable_target(contract: &str, path: &str) -> bool {
    if !base(contract, 32) || path.len() > 512 {
        return false;
    }
    if valid_path(path, None) {
        return true;
    }
    if let Some(resource) = path.strip_prefix("/?room=") {
        return !resource.is_empty()
            && bs58::decode(resource).into_vec().is_ok()
            && valid_path(path, Some(resource));
    }
    let Some(route) = path.strip_prefix('/') else {
        return false;
    };
    route.split_terminator('/').all(|part| {
        let mut decoded = Vec::new();
        let mut bytes = part.as_bytes();
        while let Some((&b, tail)) = bytes.split_first() {
            if b == b'%' {
                let Some(pair) = tail.get(..2) else {
                    return false;
                };
                let mut octet = [0];
                if hex::decode_to_slice(pair, &mut octet).is_err() {
                    return false;
                }
                decoded.push(octet[0]);
                bytes = &tail[2..];
            } else if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                decoded.push(b);
                bytes = tail;
            } else {
                return false;
            }
        }
        std::str::from_utf8(&decoded).is_ok_and(|s| {
            safe(s) && !matches!(s, "." | "..") && !s.contains(['/', '\\', '%', '?', '#', ':'])
        })
    })
}

#[cfg(test)]
mod tests {
    use super::valid_path;

    #[test]
    fn query_requires_a_single_exact_app_resource() {
        assert!(!valid_path("/?room=abc", None));
        for bad in [
            "/?=abc",
            "/?room=other",
            "/?room=abc&room=abc",
            "/?room=abc#x",
            "/?room=abc/",
            "/?room=abc%20",
            "/?room=abc?x=y",
            "/guide?room=abc",
        ] {
            assert!(!valid_path(bad, Some("abc")), "{bad}");
        }
    }
}
