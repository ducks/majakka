use majakka::Error;
use serde_json::{Value, json};
use std::io::{self, Write};
const HELP: &str = "majakka COMMAND [--json]
  init | doctor | changes | export
  source add NAME --file FILE [--format local|atlas|yhteys]
  source add NAME --node IP:PORT --atlas INVITATION.json
  sync [NAME] | search QUERY | show ID
  pin ID --as NAME [--expect TOKEN]
  resolve NAME [--offline] | explain NAME
  directory keygen | directory fingerprint
  directory export SOURCE REV FILE PUBLIC=ALIAS... | directory export SOURCE REV FILE --empty
  directory inspect FILE
  directory trust SOURCE FINGERPRINT [--replace OLD_FINGERPRINT]
  directory plan FILE --address CONTRACT
  directory publish FILE --address CONTRACT --key ALIAS --port PORT --private-lab [--update]
  directory follow SOURCE CONTRACT --fingerprint HEX
  directory fetch SOURCE --port PORT
  directory preview FILE | directory preview --source SOURCE
  directory apply (FILE | --source SOURCE) --expect TOKEN
  directory resolve SOURCE/NAME
  directory disable SOURCE | directory enable SOURCE | directory revoke SOURCE";

fn review(v: &Value) -> String {
    let address = |target: &Value| match (target["contract"].as_str(), target["path"].as_str()) {
        (Some(contract), Some(path)) => format!("{contract}{path}"),
        _ => "—".to_string(),
    };
    let mut lines = vec![
        format!(
            "{} · {} · revision {}",
            v["source"].as_str().unwrap(),
            v["status"].as_str().unwrap(),
            v["incoming"]["revision"]
        ),
        format!("Signer  {}", v["incoming"]["fingerprint"].as_str().unwrap()),
    ];
    for item in v["changes"].as_array().unwrap() {
        lines.push(format!(
            "{} {}  {} → {}",
            item["action"].as_str().unwrap(),
            item["name"].as_str().unwrap(),
            address(&item["from"]),
            address(&item["to"])
        ));
    }
    for (name, others) in v["conflicts"].as_object().unwrap() {
        for (source, id) in others.as_object().unwrap() {
            lines.push(format!(
                "Conflict with {source}/{name} · inspect with majakka show {}",
                id.as_str().unwrap()
            ));
        }
    }
    if v["status"] == "preview" {
        lines.push(format!("Apply token  {}", v["token"].as_str().unwrap()));
    }
    lines.join("\n")
}

fn provenance(evidence: &Value, snapshot: &Value) -> String {
    let Some(fp) = snapshot["fingerprint"].as_str() else {
        return String::new();
    };
    let mut line = format!(
        "\nDirectory revision {} · signer {fp} · digest {}",
        snapshot["revision"],
        snapshot["digest"].as_str().unwrap_or("?")
    );
    let delivery = &evidence["directory"]["delivery"];
    if let Some(address) = delivery["contract"].as_str() {
        line.push_str(&format!(
            "\n{address}/directory.json · last verified fetch {} · enabled {} · revoked {}",
            delivery["last_verified_fetch"], delivery["enabled"], delivery["revoked"]
        ));
        if let Some(error) = delivery["last_error"].as_str() {
            line.push_str(&format!(" · last fetch failed ({error})"));
        }
        if let Some(next) = delivery["pending"]["revision"].as_u64() {
            line.push_str(&format!(" · pending revision {next}"));
        }
    }
    line
}

fn human(command: &str, v: &Value) -> String {
    let text = |x: &Value| x.as_str().unwrap_or("?").to_string();
    match command {
        "search" => v
            .as_array()
            .unwrap()
            .iter()
            .map(|h| {
                let x = &h["listing"];
                format!(
                    "{}  [{} / {}]\n  {}{}\n  {}\n  {} · {}",
                    text(&x["title"]),
                    text(&h["source"]),
                    text(&x["origin"]),
                    text(&x["contract"]),
                    text(&x["path"]),
                    text(&h["id"]),
                    text(&h["evidence"]["status"]),
                    text(&h["evidence"]["assurance"])
                )
            })
            .collect::<Vec<_>>()
            .join("\n\n"),
        "resolve" | "pin" => {
            format!(
                "{}{}\n{}  ·  reader pin from {} / {}\nLast snapshot {} · source {} · {} alternative(s)\nReachability unchecked · freshness unknown\nToken  {}",
                text(&v["contract"]),
                text(&v["path"]),
                text(&v["alias"]),
                text(&v["source"]),
                text(&v["origin"]),
                text(&v["last_snapshot"]),
                text(&v["evidence"]["status"]),
                v["alternatives"].as_array().unwrap().len(),
                text(&v["token"])
            ) + &provenance(&v["evidence"], &v["pinned_directory"])
        }
        "directory" if v.get("content_verified").is_some() => format!(
            "{}{}\n{} · {}{}\nFreshness unknown · content unverified",
            text(&v["contract"]),
            text(&v["path"]),
            text(&v["name"]),
            text(&v["evidence"]["status"]),
            provenance(&v["evidence"], &v["snapshot"])
        ),
        "directory" if v.get("changes").is_some() => review(v),
        "init" => text(v),
        _ => serde_json::to_string_pretty(v).unwrap(),
    }
}
fn main() {
    let mut args: Vec<_> = std::env::args_os().skip(1).collect();
    let machine = args.last().is_some_and(|a| a == "--json");
    if machine {
        args.pop();
    }
    let words = args.iter().map(|a| a.to_str()).collect::<Option<Vec<_>>>();
    let (doc, code) = match words.as_deref() {
        Some([] | ["--help"]) if !machine => {
            println!("{HELP}");
            return;
        }
        Some([] | ["--help"]) => (json!({"schema":1,"result":HELP}), 0),
        words => match words.ok_or(Error::Input).and_then(majakka::run) {
            Ok(v) => (json!({"schema":1,"result":v}), 0),
            Err(e) => {
                let hint = match e {
                    Error::UntrustedSigner => {
                        "verify the source and fingerprint independently before trusting it"
                    }
                    Error::Rollback => "revision is older than the accepted snapshot",
                    Error::RevisionConflict => "different content at the accepted revision",
                    Error::StalePreview => "review the directory again before applying",
                    Error::Conflict => {
                        "check the review token, source, lab isolation or profile lock"
                    }
                    Error::Input => "check arguments, schema, identifiers and paths",
                    Error::Io => "check init, local permissions and source availability",
                    Error::MissingPin => "no exact local alias",
                    Error::NoMatch => "no matching source or listing, inspect the current snapshot",
                    Error::Ambiguous => "specify a single source or unique candidate",
                    Error::Node => "node read failed or timed out",
                    Error::Proof => "directory signature or Atlas verification failed",
                    Error::Withdrawn => "Atlas pointer withdrawn",
                    Error::Response => "unexpected, empty or unsupported node response",
                };
                eprintln!("majakka {e:?} — {hint}");
                match e {
                    Error::UntrustedSigner
                    | Error::Rollback
                    | Error::RevisionConflict
                    | Error::StalePreview => (
                        json!({"schema":1,"error":"Conflict","reason":format!("{e:?}")}),
                        Error::Conflict as i32,
                    ),
                    _ => (json!({"schema":1,"error":format!("{e:?}")}), e as i32),
                }
            }
        },
    };
    let output = if machine {
        doc.to_string()
    } else if code != 0 {
        std::process::exit(code)
    } else {
        human(words.unwrap()[0], &doc["result"])
    };
    if writeln!(io::stdout().lock(), "{output}").is_err() {
        std::process::exit(7)
    }
    std::process::exit(code)
}
