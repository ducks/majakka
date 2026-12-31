"""Disposable Freenet peers for the opt-in Linux integration test."""

import http.client
import os
import re
import socket
import subprocess as sp
import tempfile
import time
from contextlib import contextmanager
from pathlib import Path

from cryptography.hazmat.primitives.asymmetric.x25519 import X25519PrivateKey

ROOT = Path(__file__).resolve().parents[1]
HOST = "127.0.0.1"


def require(ok, message):
    if not ok:
        raise RuntimeError(message)


def environment(home):
    return {
        "PATH": os.environ["PATH"],
        "HOME": str(home),
        "TMPDIR": str(home),
        "XDG_CONFIG_HOME": str(home / "config"),
        "XDG_CACHE_HOME": str(home / "cache"),
        "XDG_DATA_HOME": str(home / "data"),
        "MAJAKKA_HOME": str(home / "profile"),
    }


def run(home, *args, timeout=45):
    r = sp.run(
        args,
        check=False,
        cwd=home,
        env=environment(home),
        capture_output=True,
        text=True,
        timeout=timeout,
    )
    # fdev diagnostics can contain credentials. Never forward them.
    require(not r.returncode, f"{Path(args[0]).name} {args[1]} exited {r.returncode}")
    return r.stdout.strip()


def gateway(port, contract, path=""):
    conn = http.client.HTTPConnection(HOST, port, timeout=8)
    try:
        conn.request("GET", f"/v1/contract/web/{contract}/{path}")
        response = conn.getresponse()
        require(response.status == 200, f"GET status {response.status}")
        data = response.read(1048577)
        require(len(data) <= 1048576, "oversized response")
        return data
    finally:
        conn.close()


def website(home, alias):
    run(home, "fdev", "website", "init", alias)
    return dict(line.split() for line in run(home, "fdev", "website", "list").splitlines())[alias]


def publish(home, alias, directory, update=False):
    run(
        home,
        "fdev",
        "--node-url",
        f"ws://{HOST}:7502/v1/contract/command?encodingProtocol=native",
        "website",
        "update" if update else "publish",
        directory,
        "--key",
        alias,
        "--timeout",
        "30",
    )


class Peers:
    def __init__(self, root):
        self.root = root
        self.nodes = {}

    def start(self, n):
        home = self.root / f"node-{n}"
        home.mkdir()
        args = [
            "freenet",
            "network",
            "--network-address",
            HOST,
            "--public-network-address",
            HOST,
            "--ws-api-address",
            HOST,
            "--skip-load-from-network",
            "--disable-auto-update",
            "--telemetry-enabled=false",
            "--otel-telemetry-enabled=false",
            "--shutdown-drain-secs",
            "1",
            "--transport-quic",
            "off",
            "--network-port",
            str(31000 + n),
            "--public-network-port",
            str(31000 + n),
            "--ws-api-port",
            str(7500 + n),
        ]
        for folder in ("config", "data", "log"):
            (home / folder).mkdir()
            args.extend([f"--{folder}-dir", str(home / folder)])
        if n in (1, 4):
            args.append("--is-gateway")
        if n != 1:
            args.extend(["--gateway", self.bootstrap])
        self.nodes[n] = sp.Popen(
            args, cwd=home, env=environment(home), stdout=sp.DEVNULL, stderr=sp.DEVNULL
        )
        until = time.monotonic() + 30
        while time.monotonic() < until:
            require(self.nodes[n].poll() is None, f"peer {n} stopped")
            try:
                status = run(home, "fdev", "-p", str(7500 + n), "network", "diagnostics", timeout=3)
                if n == 1:
                    seed = (home / "data/secrets/transport_keypair").read_text().strip()
                    pub = X25519PrivateKey.from_private_bytes(bytes.fromhex(seed)).public_key()
                    self.bootstrap = f"{HOST}:31001,{pub.public_bytes_raw().hex()}"
                    return
                if re.search(r"Active connections: [1-9]", status):
                    return
            except (RuntimeError, sp.TimeoutExpired):
                pass
            time.sleep(0.25)
        raise RuntimeError(f"peer {n} join deadline")

    def stop(self, n):
        proc = self.nodes.pop(n)
        proc.kill()
        proc.wait(timeout=5)
        with socket.socket() as s:
            require(s.connect_ex((HOST, 7500 + n)) != 0, "peer still listening")


@contextmanager
def network():
    os.umask(0o077)
    require(socket.if_nameindex() == [(1, "lo")], "requires unshare -Urn")
    sp.run(["ip", "link", "set", "lo", "up"], check=True)
    with tempfile.TemporaryDirectory(prefix="majakka-") as tmp:
        peers = Peers(Path(tmp))
        try:
            for n in (1, 2, 3):
                peers.start(n)
            yield peers
        finally:
            for n in list(peers.nodes):
                peers.stop(n)


if __name__ == "__main__":
    with network() as peers:
        home = peers.root / "smoke"
        stage = home / "site"
        stage.mkdir(parents=True)
        address = website(home, "directory")
        (stage / "index.html").write_text("Majakka")
        snapshot = (ROOT / "fixtures/moist.majakka").read_bytes()
        (stage / "directory.json").write_bytes(snapshot)
        publish(home, "directory", stage)
        gateway(7503, address)
        require(gateway(7503, address, "directory.json") == snapshot, "snapshot mismatch")
        print("Peer 2 to 3", address, len(snapshot), "bytes matched")
