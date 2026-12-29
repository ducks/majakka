"""Generate the Majakka field manual. No network, reader or node required."""
import argparse
import os
import shutil
import tempfile
from html import escape
from pathlib import Path
from zipfile import ZipFile

SITE = Path(__file__).resolve().parent
DIST = SITE.parent / "dist"
ASSETS = SITE / "assets"
BASE = "https://majakka.getmoist.dev"
REPO = "https://github.com/ducks/majakka"
CRATE = "https://crates.io/crates/majakka"
DIRECTORY = "https://freenet.getmoist.dev/"
# Heading, page description, next page. The empty slug is the cover.
PAGES = {
    "": ("Majakka", "Find Freenet sites in directories, save an exact address under your own name and review changes with Majakka.", "guide"),
    "how-it-works": ("How it works", "Follow one Freenet address through search, pinning, offline lookup and a directory change.", "guide"),
    "guide": ("Guide", "Install Majakka with Cargo and try your first offline lookup with a temporary profile and a sample directory.", "sources"),
    "sources": ("Sources", "Compare local lists, Atlas snapshots, verified Atlas reads and Yhteys collections in Majakka.", "commands"),
    "commands": ("Commands", "Look up Majakka commands, JSON output, exit codes and examples for Bash and Nushell.", "research"),
    "research": ("Research", "See how the lighthouse test checks a saved address when a directory changes or disappears.", "how-it-works"),
    "404": ("Lost at sea.", "This page is missing. Return to the Majakka cover or start with the guide.", "guide"),
}
FILES = ("coast-day.webp", "coast-night.webp", "day-grain.png", "night-grain.png",
         "favicon.svg", "theme.js", "site.css")
FONTS = {"vault-alarm-regular": "Vault Alarm", "atkinson-hyperlegible-regular": "Atkinson Hyperlegible",
         "berkeley-mono-regular": "Berkeley Mono", "atkinson-hyperlegible-bold": "Atkinson Hyperlegible"}
ARROW = '<svg aria-hidden="true" viewBox="0 0 20 20" class="arrow"><path d="M2 18 18 2H4M18 2V16"/></svg>'


def font_css(dest):
    folder = os.environ.get("MAJAKKA_FONTS")
    kit = Path(os.environ.get("MAJAKKA_KIT", Path.home() / "Downloads/Majakka-Starter.zip"))
    bold = Path(os.environ.get("ATKINSON_BOLD", Path.home() / "dev/fonts/atkinson/Atkinson-Hyperlegible-Font-Print-and-Web-2020-0514/Web Fonts/WOFF2/Atkinson-Hyperlegible-Bold-102a.woff2"))
    rules = []
    for stem, family in FONTS.items():
        name = stem + ".woff2"
        weight = 700 if stem.endswith("-bold") else 400
        if folder and (weight == 400 or (Path(folder) / name).exists()):
            data = (Path(folder) / name).read_bytes()
        elif weight == 700:
            if not bold.is_file():
                print("No Atkinson bold supplied. Set ATKINSON_BOLD to use a real bold face.")
                continue
            data = bold.read_bytes()
        else:
            with ZipFile(kit) as archive:
                data = archive.read("Majakka/private-fonts/" + name)
        if data[:4] != b"wOF2":
            raise ValueError(f"Invalid webfont {name}")
        (dest / name).write_bytes(data)
        rules.append(f'@font-face{{font-family:"{family}";src:url({name}) format("woff2");font-weight:{weight};font-display:swap}}')
    return "\n".join(rules)


def route(slug):
    return "/404.html" if slug == "404" else f"/{slug}/" if slug else "/"


def render(slug):
    def link(key, label=None, cls=""):
        active = ' aria-current="page"' if slug == key else ""
        return f'<a class="{cls}" href="{route(key)}"{active}>{label or PAGES[key][0]}</a>'

    title, description, following = PAGES[slug]
    mark = (ASSETS / "lighthouse.svg").read_text().replace('fill="#d65d0e"', 'aria-hidden="true"')
    diagram = (ASSETS / "process.svg").read_text().replace('<svg ', '<svg class="process" role="img" aria-label="Search, then pin, then resolve" ')
    body = (SITE / "pages" / ((slug or "home") + ".html")).read_text()
    if slug == "guide":
        for sample in ("coast", "updated"):
            data = (SITE.parent / "fixtures" / (sample + ".json")).read_text().strip()
            body = body.replace("{{" + sample + "}}", escape(data, quote=False))
    if slug:
        chapter = list(PAGES).index(slug)
        folio = "404 / Missing page" if slug == "404" else f"{chapter:02} / Field guide"
        body = f"""<article><small>{folio}</small><h1>{title}</h1>
{body}
<div class="next">{link(following, 'Next · ' + PAGES[following][0])} →</div></article>"""
    else:
        title = "Find your way around Freenet"
        body = body.replace("{{process}}", diagram).replace("{{arrow}}", ARROW)
    values = {
        "title": title, "description": escape(description), "canonical": BASE + route(slug),
        "brand": link("", mark + "Majakka", "brand"),
        "nav": "".join(link(key) for key in ("how-it-works", "guide", "sources")),
        "footer": "".join(link(key) for key in ("commands", "research")),
        "directory": DIRECTORY, "repo": REPO, "arrow": ARROW, "content": body, "crate": CRATE,
    }
    page = (SITE / "layout.html").read_text()
    for key, value in values.items():
        page = page.replace("{{" + key + "}}", value)
    return page


def build(public=False):
    DIST.mkdir(exist_ok=True)
    output = DIST / ("site-public" if public else "site")
    with tempfile.TemporaryDirectory(dir=DIST) as tmp:
        stage = Path(tmp) / "root"
        dest = stage / "assets"
        dest.mkdir(parents=True)
        for name in FILES:
            shutil.copyfile(ASSETS / name, dest / name)
        (dest / "site.css").write_text(font_css(dest) + "\n" + (ASSETS / "site.css").read_text())
        for slug in PAGES:
            path = stage / route(slug).lstrip("/")
            if slug != "404":
                path = path / "index.html"
            path.parent.mkdir(exist_ok=True)
            path.write_text(render(slug))
        if output.exists():
            shutil.rmtree(output)
        stage.rename(output)
    print(f"Built {len(PAGES)} pages in {output.relative_to(SITE.parent)}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--public", action="store_true", help="write to dist/site-public")
    build(parser.parse_args().public)
