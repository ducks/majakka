use serde_json::{Value, json};
use std::{fs, process::Command};
struct Reader(tempfile::TempDir);
impl Reader {
    fn call(&self, args: &[&str], status: i32) -> Value {
        let out = Command::new(env!("CARGO_BIN_EXE_majakka"))
            .env_clear()
            .env("MAJAKKA_HOME", self.0.path())
            .args(args)
            .arg("--json")
            .output()
            .unwrap();
        assert_eq!(
            out.status.code(),
            Some(status),
            "{args:?} {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let doc: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(doc["schema"], 1);
        doc["result"].clone()
    }
    fn new() -> Self {
        let r = Self(tempfile::tempdir().unwrap());
        r.call(&["init"], 0);
        r
    }
    fn local(&self) -> Value {
        let file = self.0.path().join("feed");
        let bytes = include_bytes!("../fixtures/coast.json");
        fs::write(&file, bytes).unwrap();
        self.call(&["source", "add", "a", "--file", file.to_str().unwrap()], 0);
        self.call(&["sync", "a"], 0);
        serde_json::from_slice(bytes).unwrap()
    }
    fn update(&self, list: &Value, status: i32) {
        fs::write(self.0.path().join("feed"), list.to_string()).unwrap();
        self.call(&["sync", "a"], status);
    }
}
#[test]
fn adapters() {
    let r = Reader::new();
    for (fmt, file, q, n) in [
        ("atlas", "fixtures/atlas.json", "light", 1),
        ("yhteys", "fixtures/collection.json", "", 2),
    ] {
        r.call(&["source", "add", fmt, "--file", file, "--format", fmt], 0);
        assert_eq!(r.call(&["sync", fmt], 0)["count"], n);
        let hits = r.call(&["search", q], 0);
        let x = hits
            .as_array()
            .unwrap()
            .iter()
            .find(|h| h["source"] == fmt)
            .unwrap();
        assert_eq!(x["evidence"]["assurance"], "unverified local file");
        assert_eq!(
            x["listing"]["path"],
            if fmt == "atlas" {
                "/light"
            } else {
                "/index.html"
            }
        );
    }
}
#[test]
fn reject_entire_bad_batch() {
    let r = Reader::new();
    let good = r.local();
    let baseline = r.call(&["export"], 0)["sources"]["a"]["rows"].clone();
    let mut bad = good.clone();
    bad["version"] = json!(2);
    r.update(&bad, 6);
    bad = good.clone();
    bad["entries"][1] = bad["entries"][0].clone();
    r.update(&bad, 6);
    for (field, value) in [
        ("contract", ""),
        ("contract", "bad"),
        ("origin", ""),
        ("title", "\x1b[2J"),
        ("title", "a\u{202e}"),
        ("path", "/../a"),
        ("path", "//x"),
        ("path", "/%2e"),
        ("path", "/a?b"),
        ("path", "/a#x"),
        ("path", "/a\\b"),
    ] {
        let mut bad = good.clone();
        bad["entries"][0]["title"] = json!("partial");
        bad["entries"][1][field] = json!(value);
        r.update(&bad, 6);
        assert_eq!(r.call(&["export"], 0)["sources"]["a"]["rows"], baseline);
    }
    let mut bad = good.clone();
    bad["entries"][1].as_object_mut().unwrap().remove("origin");
    r.update(&bad, 6);
    r.call(&["source", "add", "net", "--file", "https://localhost/"], 6);
    r.call(&["source", "add", "a", "--file", "fixtures/empty.json"], 5);
}
#[test]
fn selection_and_concurrency() {
    let r = Reader::new();
    let mut feed = r.local();
    let hits = r.call(&["search", "chat"], 0);
    let id = hits[0]["id"].as_str().unwrap();
    r.call(&["pin", id, "--as", "a"], 0);
    r.call(&["pin", id, "--as", "a"], 5);
    r.call(&["pin", id, "--as", "а"], 6);
    r.call(&["resolve", "b"], 3);
    r.call(&["resolve", "A"], 6);
    r.update(&feed, 0);
    assert_eq!(r.call(&["changes"], 0).as_array().unwrap().len(), 1); // twin
    assert_eq!(r.call(&["show", id], 0)["listing"], hits[0]["listing"]);
    for row in feed["entries"].as_array_mut().unwrap() {
        row["mapping"] = json!("container-v2");
        row["publisher"] = json!("rotation");
        row["title"] = json!("Lumière");
    }
    r.update(&feed, 0);
    r.call(&["pin", id, "--as", "other"], 2);
    assert_eq!(r.call(&["explain", "a"], 0)["last_snapshot"], "review");
    let lock = fs::File::open(r.0.path().join("lock")).unwrap();
    lock.lock().unwrap();
    r.call(&["sync", "a"], 5);
    lock.unlock().unwrap();
    drop(lock);
    fs::write(r.0.path().join(".tmp-orphan"), b"{").unwrap();
    r.call(&["resolve", "a"], 0);
    fs::remove_file(r.0.path().join("state.json")).unwrap();
    r.call(&["resolve", "a"], 7);
}
#[test]
fn disputed_projection_and_parser_bounds() {
    let r = Reader::new();
    let file = r.0.path().join("feed");
    let mut atlas: Value = serde_json::from_str(include_str!("../fixtures/atlas.json")).unwrap();
    fs::write(&file, atlas.to_string()).unwrap();
    r.call(
        &[
            "source",
            "add",
            "a",
            "--file",
            file.to_str().unwrap(),
            "--format",
            "atlas",
        ],
        0,
    );
    r.call(&["sync", "a"], 0);
    let hits = r.call(&["search", "Light"], 0);
    let id = hits[0]["id"].as_str().unwrap();
    atlas[0]["title"] = json!("fork");
    r.update(&atlas, 5);
    r.call(&["pin", id, "--as", "x"], 5);
    atlas[0]["version"] = json!(2);
    r.update(&atlas, 0);
    atlas[0]["version"] = json!(1);
    r.update(&atlas, 5);
    atlas[0]["version"] = json!(3);
    atlas[0]["ext"] =
        serde_json::from_str(&format!("{}0{}", "[".repeat(20), "]".repeat(20))).unwrap();
    r.update(&atlas, 6);
    atlas[0]["ext"] = Value::Null;
    atlas[0]["locator"] = json!("app:foo/bar");
    r.update(&atlas, 6);
    fs::File::create(&file)
        .unwrap()
        .set_len((8 << 20) + 1)
        .unwrap();
    r.call(&["sync", "a"], 6);
    assert_eq!(
        r.call(&["search", "fork"], 0)[0]["listing"]["revision"],
        "2"
    );
}

#[test]
fn replay_after_another_choice_and_failed_write() {
    let r = Reader::new();
    r.local();
    let hits = r.call(&["search", "chat"], 0);
    let a = hits[0]["id"].as_str().unwrap();
    let b = hits[1]["id"].as_str().unwrap();
    let first = r.call(&["pin", a, "--as", "local"], 0);
    let replace = [
        "pin",
        b,
        "--as",
        "local",
        "--expect",
        first["token"].as_str().unwrap(),
    ];
    let second = r.call(&replace, 0);
    let back = [
        "pin",
        a,
        "--as",
        "local",
        "--expect",
        second["token"].as_str().unwrap(),
    ];
    r.call(&back, 0);
    r.call(&replace, 5);
    let state = r.0.path().join("state.json");
    let saved = fs::read(&state).unwrap();

    // Interrupt a temporary write before persist. Limit only the child's files.
    let status = Command::new("bash")
        .env("MAJAKKA_HOME", r.0.path())
        .args([
            "-c",
            r#"ulimit -c 0; ulimit -f 1; exec "$1" pin "$2" --as additional"#,
            "test",
            env!("CARGO_BIN_EXE_majakka"),
            b,
        ])
        .status()
        .unwrap();
    assert!(!status.success());
    assert_eq!(fs::read(state).unwrap(), saved);
    assert_eq!(
        r.call(&["resolve", "local"], 0)["contract"],
        first["contract"]
    );
    r.call(&["resolve", "additional"], 3);
}

#[test]
fn explicit_native_invitation_and_no_implicit_fanout() {
    let r = Reader::new();
    r.call(&["sync"], 2);
    for bad in [
        "example.com:7509",
        "10.1.2.3:1234",
        "127.0.0.1:0",
        "127.0.0.1:1/other",
        "ws://127.0.0.1:1",
    ] {
        r.call(
            &[
                "source",
                "add",
                "native",
                "--node",
                bad,
                "--atlas",
                "config/atlas.json",
            ],
            6,
        );
    }
    let path = r.0.path().join("invite.json");
    let mut invitation: Value = serde_json::from_str(include_str!("../config/atlas.json")).unwrap();
    invitation["pointer"] = json!("wrong");
    fs::write(&path, invitation.to_string()).unwrap();
    r.call(
        &[
            "source",
            "add",
            "native",
            "--node",
            "127.0.0.1:1",
            "--atlas",
            path.to_str().unwrap(),
        ],
        6,
    );
    r.local();
    r.call(&["sync"], 0);
    r.call(
        &[
            "source",
            "add",
            "native",
            "--node",
            "127.0.0.1:1",
            "--atlas",
            "config/atlas.json",
        ],
        0,
    );
    r.call(&["sync"], 4);
    let doctor = r.call(&["doctor"], 0);
    assert!(!doctor.to_string().contains("127.0.0.1"));
    assert_eq!(doctor["sources"]["native"]["status"], "never imported");
    assert_eq!(doctor["sources"]["native"]["atlas"]["floor"], 1);
    r.call(&["search", "chat"], 0);
}

#[test]
fn trailing_slash_is_part_of_the_pin() {
    let r = Reader::new();
    let mut feed = r.local();
    feed["entries"][1]["path"] = json!("/guide/");
    r.update(&feed, 0);
    let hit = r.call(&["search", "north"], 0);
    let id = hit[0]["id"].as_str().unwrap();
    r.call(&["pin", id, "--as", "guide"], 0);
    for path in ["//", "/guide//", "/guide//page/", "/guide/../", "/./"] {
        feed["entries"][1]["path"] = json!(path);
        r.update(&feed, 6);
    }
    feed["entries"][1]["path"] = json!("/guide");
    r.update(&feed, 0);
    let report = r.call(&["explain", "guide"], 0);
    assert_eq!(report["path"], "/guide/");
    assert_eq!(report["latest"]["listing"]["path"], "/guide");
    assert_ne!(report["latest"]["id"], id);
    assert_eq!(report["last_snapshot"], "review");
}
