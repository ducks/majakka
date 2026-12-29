"""Check exactly what the static host will see and exercise the printed examples."""
import os
import re
import subprocess
import sys
import tempfile
from html.parser import HTMLParser
from pathlib import Path

from build import BASE, CRATE, DIRECTORY, DIST, FILES, FONTS, PAGES, REPO, route


class Page(HTMLParser):
    def __init__(self, path):
        super().__init__()
        self.tags = {}
        self.code = []
        self.record = False
        self.text = path.read_text()
        self.feed(self.text)
        self.close()

    def handle_starttag(self, name, attrs):
        self.tags.setdefault(name, []).append(dict(attrs))
        if name == "pre":
            self.record = True
            self.code.append("")

    def handle_endtag(self, name):
        if name == "pre":
            self.record = False

    def handle_data(self, data):
        if self.record:
            self.code[-1] += data


def check(public):
    root = DIST / ("site-public" if public else "site")
    assets = {"assets/" + n for n in FILES}
    for stem in FONTS:
        name = "assets/" + stem + ".woff2"
        if not stem.endswith("-bold") or (root / name).exists():
            assets.add(name)
    docs = {route(s): "404.html" if s == "404" else (s + "/" if s else "") + "index.html" for s in PAGES}
    files = list(root.rglob("*"))
    assert not any(p.is_symlink() for p in files)
    actual = {str(p.relative_to(root)) for p in files if p.is_file()}
    expected = assets | set(docs.values())
    assert actual == expected, actual ^ expected
    css_urls = re.findall(r'url\(([^)]+)\)', (root / "assets/site.css").read_text())
    assert all("assets/" + url in assets for url in css_urls), css_urls
    titles, descriptions, linked = set(), set(), set()
    pages = {}
    for url, name in docs.items():
        page = pages[url] = Page(root / name)
        tags = page.tags
        assert len(tags["h1"]) == len(tags["title"]) == 1, name
        title = re.search(r"<title>(.+?)</title>", page.text)[1]
        assert title.strip() and title not in titles, title
        titles.add(title)
        desc, = [m["content"] for m in tags["meta"] if m.get("name") == "description"]
        assert desc.strip() and desc not in descriptions
        descriptions.add(desc)
        assert [t["href"] for t in tags["link"] if t.get("rel") == "canonical"] == [BASE + url]
        assert "{{" not in page.text
        assert any(a.get("href") == DIRECTORY for a in tags["a"])
        for tag, entries in tags.items():
            for attrs in entries:
                for attr in ("href", "src"):
                    if attr not in attrs:
                        continue
                    link = attrs[attr]
                    assert link and "#" not in link, (name, link)
                    if tag == "link" and attrs.get("rel") == "canonical":
                        continue
                    if tag == "a":
                        assert link in docs or link in (DIRECTORY, REPO, CRATE), (name, link)
                        linked.add(link)
                        if "aria-current" in attrs:
                            assert link == url and attrs["aria-current"] == "page"
                    else:
                        assert link.startswith("/") and link[1:] in assets, link
    assert set(docs) - linked == {"/404.html"}
    print(f"{root.name} passed checks for {len(docs)} documents and {len(assets)} assets")
    return pages


def examples(pages):
    with tempfile.TemporaryDirectory() as tmp:
        env = dict(os.environ, TMPDIR=tmp, CARGO_NET_OFFLINE="true")
        release = Path(env.get("CARGO_TARGET_DIR", "target")).absolute() / "release"
        env["PATH"] = str(os.environ.get("MAJAKKA_BIN_DIR", release)) + os.pathsep + env["PATH"]
        bash, nu = pages["/commands/"].code
        install, *steps = pages["/guide/"].code
        assert install == "cargo install majakka --locked"
        script = "\n".join(steps + [bash])
        out = subprocess.check_output(["bash", "-euo", "pipefail", "-c", script], cwd=tmp, env=env, text=True)
        assert "/guide" in out and "/new" in out and "review" in out
        profile, = [p for p in Path(tmp).iterdir() if (p / "state.json").is_file()]
        env["MAJAKKA_HOME"] = str(profile)
        subprocess.run(["nu", "--no-config-file", "-c", nu], env=env, check=True, stdout=subprocess.DEVNULL)
        subprocess.run(["bash", "-ec", pages["/research/"].code[0]], env=env, check=True)
        print("Bash, Nushell and lighthouse examples passed")


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Assertions required")
    pages = check("--public" in sys.argv)
    if "--examples" in sys.argv:
        examples(pages)
