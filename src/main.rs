use serde_json::{Value, json};
use std::io::{self, Write};
const HELP: &str = "majakka COMMAND [--json]
  init | doctor | changes | export
  source add NAME --file FILE [--format local|atlas|yhteys]
  source add NAME --node IP:PORT --atlas INVITATION.json
  sync [NAME] | search QUERY | show ID
  pin ID --as NAME [--expect TOKEN]
  resolve NAME [--offline] | explain NAME";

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
        "resolve" | "pin" => format!(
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
        ),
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
        words => match words.ok_or(majakka::Error::Input).and_then(majakka::run) {
            Ok(v) => (json!({"schema":1,"result":v}), 0),
            Err(e) => {
                let hint = match e {
                    majakka::Error::Conflict => {
                        "check the pin token, source status or profile lock"
                    }
                    majakka::Error::Input => "check arguments, schema, identifiers and paths",
                    majakka::Error::Io => "check init, local permissions and source availability",
                    majakka::Error::MissingPin => "no exact local alias",
                    majakka::Error::NoMatch => {
                        "no matching source or listing, inspect the current snapshot"
                    }
                    majakka::Error::Ambiguous => "specify a single source or unique candidate",
                    majakka::Error::Node => "node read failed or timed out",
                    majakka::Error::Proof => "Atlas pointer or index verification failed",
                    majakka::Error::Withdrawn => "Atlas pointer withdrawn",
                    majakka::Error::Response => "unexpected, empty or unsupported node response",
                };
                eprintln!("majakka {e:?} — {hint}");
                (json!({"schema":1,"error":format!("{e:?}")}), e as i32)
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
