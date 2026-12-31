"""Only invoked inside a fresh loopback namespace. No real user profiles."""

import hashlib
import json
import signal
import subprocess as sp
import sys
import time
from functools import partial

from lab import ROOT, environment, gateway, network, publish, require, run, website
from offline import isolate

cli = str((ROOT / sys.argv[1]).resolve())
fixture = ROOT / "fixtures/placeville"
case = json.loads((fixture / "flood.json").read_text())


def call(home, *args):
    return json.loads(run(home, cli, *args, "--json"))["result"]


def directory(home, *args):
    return call(home, "directory", *args)


def retry(operation, seconds=45):
    until = time.monotonic() + seconds
    while True:
        try:
            return operation()
        except (OSError, RuntimeError, sp.TimeoutExpired):
            if time.monotonic() >= until:
                raise
            time.sleep(0.7)


def offline(home, *args):
    data = sp.check_output(
        [cli, *args, "--json"], cwd=home, env=environment(home), timeout=5, preexec_fn=isolate
    )
    return json.loads(data)["result"]


def main():
    with network() as lab:
        alice, bob, cold = [lab.root / s for s in ("alice", "bob", "cold")]
        for home in (alice, bob):
            home.mkdir()
            call(home, "init")
        fp = directory(alice, "keygen")["fingerprint"]
        address = website(alice, "directory")

        # Model the independent introduction with Alice's local keygen output.
        def follow(home):
            directory(home, "follow", "moist", address, "--fingerprint", fp)

        follow(bob)
        print("Directory", address, "independent fingerprint", fp, flush=True)

        def fetch(home, port, plan):
            result = directory(home, "fetch", "moist", "--port", str(port))
            require(
                result["snapshot"] == plan["snapshot"]
                and result["file_blake3"] == plan["file_blake3"],
                "different signed snapshot",
            )
            return result

        def bulletin(port, contract, content):
            gateway(port, contract)
            data = gateway(port, contract, case["path"][1:])
            require(data == content, "article bytes differ")
            return hashlib.sha256(data).hexdigest()

        def accept(home):
            review = directory(home, "preview", "--source", "moist")
            print("Review", json.dumps(review["changes"]), flush=True)
            if review["incoming"]["revision"] == 2 and home == bob:
                require(
                    {c["action"] for c in review["changes"]} == {"move", "remove", "add"},
                    "bad diff",
                )
                require(
                    directory(bob, "resolve", "moist/news")["contract"] == first, "fetch applied"
                )
            return directory(home, "apply", "--source", "moist", "--expect", review["token"])

        for step in case["revisions"]:
            rev, seq = step["revision"], str(step["sequence"])
            alias = "edition" + rev.lower()
            contract = website(alice, alias)
            stage = alice / alias
            (stage / "news").mkdir(parents=True)
            content = (fixture / step["file"]).read_bytes()
            (stage / "index.html").write_text("<!doctype html><title>Placeville exercise</title>")
            (stage / case["path"][1:]).write_bytes(content)
            publish(alice, alias, stage)
            # Confirm article availability before recommending it.
            retry(partial(bulletin, 7503, contract, content))
            feed = alice / "input.json"
            feed.write_text(
                json.dumps(
                    {
                        "version": 1,
                        "entries": [
                            {
                                "origin": "news",
                                "title": "Placeville",
                                "kind": "bulletin",
                                "contract": contract,
                                "path": case["path"],
                                "description": case["logical_id"],
                                "basis": "curated",
                            }
                        ],
                    }
                )
            )
            if seq == "1":
                first = contract
                call(alice, "source", "add", "local", "--file", feed)
            call(alice, "sync", "local")
            (hit,) = call(alice, "search", "Placeville")
            call(alice, "pin", hit["id"], "--as", alias)
            file = alice / ("revision" + seq)
            extra = "map=editiona" if seq == "1" else "alerts=editionb"
            directory(alice, "export", "moist", seq, file, "news=" + alias, extra)
            args = [file, "--address", address]
            plan = directory(alice, "plan", *args)
            if seq == "2":
                # Give the previous website write time to settle before update.
                time.sleep(2)
            receipt = directory(
                alice,
                "publish",
                *args,
                "--key",
                "directory",
                "--port",
                "7502",
                "--private-lab",
                *(["--update"] if seq == "2" else []),
            )
            require(receipt == dict(plan, status="submitted"), "plan mismatch")
            print("Submitted", json.dumps(receipt), flush=True)
            retry(partial(fetch, bob, 7503, plan))
            accept(bob)
            require(fetch(bob, 7503, plan)["status"] == "unchanged", "duplicate delivery")
            current = directory(bob, "resolve", "moist/news")
            require(
                current["contract"] == contract and current["path"] == case["path"], "destination"
            )
            if seq == "1":
                (hit,) = call(bob, "search", "moist/news")
                call(bob, "pin", hit["id"], "--as", "private/bridge")
            digest = retry(partial(bulletin, 7503, contract, content))
            print(case["logical_id"], rev, contract + case["path"], "sha256", digest, flush=True)

        lab.stop(2)
        # A socket control proves the child filter is active. The remaining peers
        # still need their private connection for the separate cold-read test.
        probe = sp.run(
            [sys.executable, "-c", "import socket; socket.socket()"],
            check=False,
            cwd=bob,
            env=environment(bob),
            preexec_fn=isolate,
        )
        require(probe.returncode == -signal.SIGSYS, "socket filter inactive")
        pin = offline(bob, "resolve", "private/bridge", "--offline")
        current = offline(bob, "directory", "resolve", "moist/news")
        require(
            (pin["contract"], current["contract"]) == (first, contract)
            and first != contract
            and pin["path"] == current["path"] == case["path"],
            "offline mismatch",
        )
        print("Alice stopped. Socket-denied Bob resolved private A and directory B.", flush=True)
        lab.start(4)
        cold.mkdir()
        call(cold, "init")
        follow(cold)
        retry(lambda: fetch(cold, 7504, plan))
        accept(cold)
        dest = directory(cold, "resolve", "moist/news")
        require(dest["contract"] == contract and dest["path"] == case["path"], "cold destination")
        require(retry(lambda: bulletin(7504, dest["contract"], content)) == digest, "cold article")
        print(
            "Empty peer and profile received B and exact bulletin bytes after Alice stopped.",
            flush=True,
        )


if __name__ == "__main__":
    main()
