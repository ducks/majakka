import json
import os
from pathlib import Path
from statistics import median
import subprocess
import sys
import tempfile
from time import perf_counter_ns


def run(*args):
    return json.loads(subprocess.check_output(
        [sys.argv[1], *args, "--json"], env=env))["result"]


for n in (100, 10000):
    with tempfile.TemporaryDirectory() as tmp:
        env = dict(os.environ, MAJAKKA_HOME=tmp)
        feed = Path(tmp) / "feed"
        rows = [dict(title=f"Site {i:05}", origin=f"id{i}", kind="website",
                     description="test", contract="1"*32, path=f"/{i}", basis="curated")
                for i in range(n)]
        feed.write_text(json.dumps(dict(version=1, entries=rows)))
        run("init")
        run("source", "add", "bench", "--file", feed)
        run("sync", "bench")
        query = ("search", rows[-1]["title"])
        hit, = run(*query)
        run("pin", hit["id"], "--as", "last")
        assert run("resolve", "last")["path"] == rows[-1]["path"]
        for args in [query, ("resolve", "last")]:
            samples = []
            for _ in range(21):
                start = perf_counter_ns()
                run(*args)
                samples.append((perf_counter_ns() - start) / 1e6)
            print(n, args[0], f"median {median(samples):.3f} ms")
