"""Render a local search result. No browser, scripts or remote links."""
from html import escape
import json
from pathlib import Path
import sys

header = """<!doctype html><html lang="en"><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<meta http-equiv="Content-Security-Policy"
 content="default-src 'none'; style-src 'unsafe-inline'">
<title>Majakka · Cached directory</title>
<style>
body{background:#101922;color:#f1ebd6;font:1.1rem/1.55 system-ui;
margin:4rem auto;max-width:42rem;padding:0 1rem;overflow-wrap:anywhere}
a{color:#81ded4} li{margin-bottom:1rem} small{color:#c9bfa3}
textarea{box-sizing:border-box;width:100%;background:#1e303f;color:inherit;
padding:.8rem;font:1rem monospace;user-select:all}
</style><main><small>MAJAKKA · Cached listings · Unverified</small>"""
footer = "</main></html>"


def render(doc, folder):
    if doc.get("schema") != 1 or not isinstance(doc.get("result"), list):
        raise ValueError("expected majakka search --json output")
    folder.mkdir(mode=0o700)
    links = []
    for n, hit in enumerate(doc["result"]):
        row = hit["listing"]
        title = escape(row["title"])
        origin = escape(hit["source"] + " / " + row["origin"])
        filename = f"listing-{n}.html"
        address = escape(row["contract"] + row["path"])
        links.append(f'<li><a href="{filename}">{title}</a><br>{origin}</li>')
        body = f"""<p><a href="index.html">All listings</a></p>
        <h1>{title}</h1><p>{origin} · {escape(hit['evidence']['status'])}</p>
        <p>{escape(row['description'])}</p>
        <label>Select and copy the contract and path
        <textarea readonly rows="3">{address}</textarea></label>"""
        (folder / filename).write_text(header + body + footer, encoding="utf-8")
    (folder / "index.html").write_text(
        header + "<h1>Directory</h1><ul>" + "".join(links) + "</ul>" + footer,
        encoding="utf-8")


if __name__ == "__main__":
    render(json.load(sys.stdin), Path(sys.argv[1]))
