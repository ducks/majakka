"""Run two cold profiles with no sockets, using only packaged fixtures."""
import fcntl
import json
from pathlib import Path
import platform
import resource
import signal
import subprocess
import sys
import tempfile

from offline import isolate

binary = Path(sys.argv[1]).resolve()
fixtures = Path(__file__).resolve().parents[1] / "fixtures"
moist = "83561adb398fd87f8e7ed8331bff2fcb945733cc3012879cb9fab07928667062"
inland = "1eed29b1654fbca94617004d7969dfc4652b1f30a7a8b771c34800155483380b"


def request(home, *args, code=0, reason=None):
    result = subprocess.run([binary, *args, "--json"], timeout=10, capture_output=True,
                            env={"MAJAKKA_HOME": str(home), "PATH": ""})
    assert result.returncode == code, (args, result.returncode, result.stderr)
    doc = json.loads(result.stdout)
    assert doc["schema"] == 1
    if code:
        assert "error" in doc and "result" not in doc
    if reason:
        assert doc["reason"] == reason
    return doc.get("result")


def directory(home, *args, **kwargs):
    return request(home, "directory", *args, **kwargs)


def apply(home, file):
    preview = directory(home, "preview", file)
    return directory(home, "apply", file, "--expect", preview["token"])


def pin(home, query, alias):
    hit, = request(home, "search", query)
    return request(home, "pin", hit["id"], "--as", alias)


def exercise(root):
    alice, bob = root / "alice", root / "bob"
    one, two, fork = root / "one", root / "two", root / "fork"
    request(alice, "init")
    fp = directory(alice, "keygen")["fingerprint"]
    directory(alice, "keygen", code=5)
    assert directory(alice, "fingerprint")["fingerprint"] == fp
    key = alice / "directory.key"
    assert key.stat().st_mode & 0o077 == 0
    directory(alice, "trust", "moist", moist)
    apply(alice, fixtures / "moist.majakka")
    pin(alice, "moist/river", "private/room")
    pin(alice, "moist/notes", "private/notes")
    request(alice, "source", "add", "notes", "--file", fixtures / "collection.json",
            "--format", "yhteys")
    request(alice, "sync", "notes")
    pin(alice, "quiet interval", "private/new")
    pin(alice, "low tide", "never-publish")
    directory(alice, "export", "alice", "1", one, code=6)
    directory(alice, "export", "alice", "1", one, "river=private/room", "river=private/new", code=6)
    directory(alice, "export", "alice", "1", one, "river=private/room", "notes=private/notes")
    directory(alice, "export", "alice", "1", one, "--empty", code=5)
    raw = one.read_bytes()
    for secret in (b"private", b"never-publish", b"yhteys", str(root).encode(),
                   key.read_bytes(), key.read_bytes().hex().encode()):
        assert secret not in raw
    assert set(json.loads(raw)["body"]["entries"]) == {"river", "notes"}
    assert directory(bob, "inspect", one)["trust"] == "not checked"
    assert not bob.exists()
    request(bob, "init")
    directory(bob, "preview", one, code=5, reason="UntrustedSigner")
    assert request(bob, "export")["version"] == 1
    directory(bob, "trust", "alice", fp)
    assert request(bob, "export")["version"] == 2
    first = apply(bob, one)
    original = pin(bob, "alice/river", "home/chat")
    removed = pin(bob, "alice/notes", "home/notes")
    assert original["path"] == "/?room=abc"
    assert removed["path"] == "/caf%C3%A9%20guide/"
    print("1. Alice shared two selected destinations. Bob verified and pinned both.")

    directory(alice, "export", "alice", "2", two, "river=private/notes", "news=private/new")
    directory(alice, "export", "alice", "2", fork, "--empty")
    state = bob / "state.json"
    before = state.read_bytes()
    preview = directory(bob, "preview", two)
    assert {x["action"] for x in preview["changes"]} == {"add", "move", "remove"}
    for item in preview["changes"]:
        print("  ", item["action"], item["name"], item["from"], "->", item["to"])
    token = preview["token"]
    directory(bob, "apply", fork, "--expect", token, code=5, reason="StalePreview")
    directory(bob, "apply", two, "--expect", first["token"], code=5, reason="StalePreview")
    with (bob / "lock").open() as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        directory(bob, "apply", two, "--expect", token, code=5)
    # Kill the writer at its first nonempty file write, before atomic rename.
    result = subprocess.run([binary, "directory", "apply", two, "--expect", token],
                            env={"MAJAKKA_HOME": str(bob)}, timeout=10,
                            preexec_fn=lambda: resource.setrlimit(resource.RLIMIT_FSIZE, (0, 0)))
    assert result.returncode == -signal.SIGXFSZ, result.returncode
    assert state.read_bytes() == before
    assert request(bob, "resolve", "home/chat") == original
    print("2. Stale previews, lock contention and interrupted writes preserved prior state.")

    assert directory(bob, "apply", two, "--expect", token)["status"] == "applied"
    saved = state.read_bytes()
    assert directory(bob, "apply", two, "--expect", token)["status"] == "unchanged"
    directory(bob, "apply", one, "--expect", first["token"], code=5, reason="Rollback")
    directory(bob, "apply", fork, "--expect", token, code=5, reason="RevisionConflict")
    request(bob, "sync", "alice", code=5)
    directory(bob, "trust", "alice", moist, code=5)
    bad = root / "bad"
    entry = raw.split(b'"entries":{')[1].split(b'},')[0] + b'},'
    for data, code in [(raw + b"\n", 6), (raw[:-1], 6), (raw.replace(entry, entry * 2), 6),
                       (raw.replace(b'"version":1', b'"version":2'), 6),
                       (raw.replace(b"/?room=abc", b"/?room=xyz"), 10),
                       (raw.replace(b"/?room=abc", b"/%2e%2e/"), 6), (b"x" * (8*1024*1024+1), 6)]:
        bad.write_bytes(data)
        directory(bob, "apply", bad, "--expect", token, code=code)
        assert state.read_bytes() == saved
    assert request(bob, "resolve", "home/chat", "--offline")["token"] == original["token"]
    report = request(bob, "explain", "home/chat")
    assert report["last_snapshot"] == "review" and report["path"] == "/?room=abc"
    assert report["latest"]["listing"]["path"] == removed["path"]
    assert report["pinned_directory"]["revision"] == 1
    assert report["evidence"]["directory"]["accepted"]["revision"] == 2
    assert request(bob, "resolve", "home/notes")["last_snapshot"] == "delisted"
    print("3. Revision two applied once. Replays, forks and bad input left both pins intact.")

    directory(bob, "trust", "inland", inland)
    overlap = apply(bob, fixtures / "inland.majakka")
    assert request(bob, "show", overlap["conflicts"]["river"]["alice"])["source"] == "alice"
    assert len(request(bob, "search", "river")) == 2
    assert request(bob, "explain", "home/chat")["alternatives"][0]["source"] == "inland"
    request(bob, "source", "add", "atlas", "--file", fixtures / "atlas.json", "--format", "atlas")
    request(bob, "sync", "atlas")
    directory(bob, "trust", "atlas", inland, code=5)
    assert request(bob, "search", "light")[0]["listing"]["path"] == "/light"
    # Disposable stand-in for a new signer. No key material is transferred.
    other = directory(bob, "keygen")["fingerprint"]
    replacement = root / "replacement"
    directory(bob, "export", "alice", "3", replacement, "--empty")
    directory(bob, "preview", replacement, code=5, reason="UntrustedSigner")
    directory(bob, "trust", "alice", other, "--replace", inland, code=5)
    directory(bob, "trust", "alice", other, "--replace", fp)
    directory(bob, "preview", two, code=5, reason="UntrustedSigner")
    old = root / "replacement-old"
    directory(bob, "export", "alice", "1", old, "--empty")
    directory(bob, "preview", old, code=5, reason="Rollback")
    stale, = request(bob, "search", "alice/river")
    request(bob, "pin", stale["id"], "--as", "stale", code=5)
    assert request(bob, "resolve", "home/chat")["token"] == original["token"]
    apply(bob, replacement)
    assert request(bob, "resolve", "home/chat")["token"] == original["token"]
    print("4. Overlapping names, Atlas replay and explicit signer replacement passed.")


if __name__ == "__main__":
    if not __debug__ or (platform.system(), platform.machine()) != ("Linux", "x86_64"):
        raise SystemExit("Requires Linux x86-64 and Python assertions")
    with tempfile.TemporaryDirectory() as tmp:
        resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
        isolate()
        probe = subprocess.run([sys.executable, "-c", "import socket; socket.socket()"])
        assert probe.returncode == -signal.SIGSYS
        exercise(Path(tmp))
