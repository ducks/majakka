"""Local HTTP fixture only. No Freenet service or publisher credentials."""

import hashlib
import json
import os
import signal
import subprocess as sp
import sys
import tempfile
import threading
from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path

from portable import binary, directory, fixtures, inland, moist, pin, request

folder = fixtures / "placeville"
case = json.loads((folder / "flood.json").read_text())
contract = case["directory_contract"]
base = f"/v1/contract/web/{contract}/"
a, b = [(folder / item["snapshot"]).read_bytes() for item in case["revisions"]]


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        server = self.server
        server.paths.append(self.path)
        if self.path == base:
            data = b"root"
        elif self.path == base + "directory.json":
            server.entered.set()
            server.resume.wait(5)
            data = b if server.switch and server.switch.exists() else server.snapshot
        else:
            self.send_error(404)
            return
        if not data:
            self.send_response(302)
            self.send_header("Location", "/redirect")
        else:
            self.send_response(200)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)


@contextmanager
def simulation():
    with HTTPServer(("127.0.0.1", 0), Handler) as server:
        server.paths = []
        server.switch = None
        server.snapshot = a
        server.entered = threading.Event()
        server.resume = threading.Event()
        server.resume.set()
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            yield server
        finally:
            server.resume.set()
            server.shutdown()
            thread.join()


def test(home, server):
    port = str(server.server_port)

    def cmd(*args, **kw):
        return directory(home, *args, **kw)

    def fetch(**kw):
        return cmd("fetch", "moist", "--port", port, **kw)

    def resolve(name="news"):
        return cmd("resolve", "moist/" + name)

    def preview():
        return cmd("preview", "--source", "moist")

    def apply(review):
        return cmd("apply", "--source", "moist", "--expect", review["token"])

    for rev in case["revisions"]:
        assert hashlib.sha256((folder / rev["file"]).read_bytes()).hexdigest() == rev["sha256"]
        plan = cmd("plan", folder / rev["snapshot"], "--address", contract)
        assert (
            plan["snapshot"]["revision"] == rev["sequence"]
            and plan["snapshot"]["fingerprint"] == moist
        )
    request(home, "init")
    cmd("plan", home / "state.json", "--address", contract, code=6)
    cmd("follow", "moist", "https://example.invalid", "--fingerprint", moist, code=6)
    cmd("follow", "moist", contract, "--fingerprint", moist)
    cmd("follow", "moist", contract, "--fingerprint", inland, code=5)
    request(home, "source", "add", "moist", "--file", fixtures / "coast.json", code=5)
    request(home, "sync", "moist", code=5)
    cmd("preview", folder / "a.majakka", code=5)
    cmd("fetch", "moist", "--port", "0", code=6)
    assert not server.paths
    assert fetch()["status"] == "pending"
    assert server.paths == [base, base + "directory.json"]
    cmd("resolve", "moist/news", code=2)
    first = preview()
    apply(first)
    assert resolve("map")["path"] == "/map%20index/"
    assert fetch()["status"] == "unchanged"
    assert apply(preview())["status"] == "unchanged"
    original = pin(home, "moist/news", "home/bridge")
    assert original["contract"] == case["revisions"][0]["contract"]
    assert request(home, "export")["version"] == 3

    # Same signer, source and revision as A, different signed body.
    server.snapshot = (fixtures / "moist.majakka").read_bytes()
    fetch(code=5, reason="RevisionConflict")
    assert resolve()["contract"] == original["contract"]
    assert preview()["status"] == "unchanged"

    server.snapshot = b
    # Interrupt the atomic cache write before rename.
    path = home / "state.json"
    saved = path.read_bytes()
    args = [binary, "directory", "fetch", "moist", "--port", port]
    env = {"MAJAKKA_HOME": str(home)}
    interrupted = sp.run(
        ["bash", "-c", 'ulimit -c 0; ulimit -f 0; exec "$@"', "test", *args],
        check=False,
        env=env,
        timeout=10,
    )
    assert interrupted.returncode == -signal.SIGXFSZ and path.read_bytes() == saved
    # Hold the first real HTTP request while a second process tries to sync.
    server.entered.clear()
    server.resume.clear()
    with sp.Popen(args, env=env, stdout=sp.PIPE) as child:
        try:
            assert server.entered.wait(4)
            fetch(code=5)
            request(home, "sync", "moist", code=5)
        finally:
            server.resume.set()
        assert child.wait(timeout=10) == 0
    review = preview()
    assert sorted(c["action"] for c in review["changes"]) == ["add", "move", "remove"]
    assert resolve()["snapshot"]["revision"] == 1
    assert resolve()["evidence"]["directory"]["delivery"]["pending"]["revision"] == 2
    cmd("apply", "--source", "moist", "--expect", first["token"], code=5, reason="StalePreview")
    for data, code in [
        (b.replace(b"alerts", b"alertz"), 10),
        (b"x" * (1048576 + 1), 9),
        (b"", 9),
        (b"{", 6),
        ((fixtures / "inland.majakka").read_bytes(), 5),
        (a, 5),
    ]:
        server.snapshot = data
        fetch(code=code)
        assert preview()["token"] == review["token"] and resolve()["snapshot"]["revision"] == 1
    assert "/redirect" not in server.paths
    apply(review)
    assert resolve()["contract"] == case["revisions"][1]["contract"]
    assert resolve("alerts")["path"] == "/?room=abc"
    cmd("resolve", "moist/map", code=2)
    fetch(code=5, reason="Rollback")
    assert resolve()["snapshot"]["revision"] == 2
    assert resolve()["evidence"]["directory"]["delivery"]["last_error"] == "Rollback"
    cmd("disable", "moist")
    assert request(home, "doctor")["network"] == "disabled"
    fetch(code=5)
    cmd("enable", "moist")
    cmd("revoke", "moist")
    cmd("preview", "--source", "moist", code=5, reason="UntrustedSigner")
    cmd("enable", "moist", code=5)
    assert resolve()["evidence"]["directory"]["delivery"]["revoked"]
    other = cmd("keygen")["fingerprint"]
    cmd("trust", "moist", other, code=5)
    cmd("trust", "moist", other, "--replace", moist)
    cmd("enable", "moist")
    server.snapshot = b
    fetch(code=5, reason="UntrustedSigner")
    for rev, reason in [(1, "Rollback"), (2, "RevisionConflict"), (3, None)]:
        file = home / str(rev)
        cmd("export", "moist", str(rev), file, "--empty")
        server.snapshot = file.read_bytes()
        if reason:
            fetch(code=5, reason=reason)
        else:
            fetch()
            apply(preview())
    assert request(home, "resolve", "home/bridge", "--offline")["token"] == original["token"]


def main():
    if not __debug__:
        raise SystemExit("assertions required")
    with tempfile.TemporaryDirectory() as tmp:
        home = Path(tmp) / "reader"
        with simulation() as server:
            port = str(server.server_port)
            if len(sys.argv) > 2:
                interpreter = sys.argv[2]
                suffix = {"bash": "sh", "nu": "nu"}[interpreter]
                script = fixtures.parent / "scripts" / f"walk.{suffix}"
                server.switch = Path(tmp) / "next"
                sp.run(
                    [interpreter, *(["--no-config-file"] if interpreter == "nu" else []), script],
                    check=True,
                    timeout=30,
                    env={
                        **os.environ,
                        "MAJAKKA_HOME": str(home),
                        "MJ_PORT": port,
                        "MJ_NEXT": str(server.switch),
                        "MJ_BIN": str(binary),
                    },
                )
                assert (
                    request(home, "resolve", "bridge")["contract"]
                    == case["revisions"][0]["contract"]
                )
                assert (
                    directory(home, "resolve", "moist/news")["contract"]
                    == case["revisions"][1]["contract"]
                )
                return
            test(home, server)
        directory(home, "fetch", "moist", "--port", port, code=8)
        assert (
            request(home, "doctor")["sources"]["moist"]["directory"]["delivery"]["last_error"]
            == "Node"
        )
        assert (
            request(home, "resolve", "home/bridge")["contract"] == case["revisions"][0]["contract"]
        )
        print("Simulated gateway passed. Placeville A/B, conflicts, recovery and key replacement.")


if __name__ == "__main__":
    main()
