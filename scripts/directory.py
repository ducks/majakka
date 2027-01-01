"""Render a local search result. No browser, scripts or remote links."""
from datetime import datetime, timedelta, timezone
from html import escape
import json
from pathlib import Path
import re
import sys

header = """<!doctype html><html lang="en"><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<meta http-equiv="Content-Security-Policy"
 content="default-src 'none'; style-src 'unsafe-inline'">
<title>Majakka · Saved directory</title>
<style>
:root{color-scheme:light;--paper:#fbf1c7;--ink:#3c3836;--signal:#af3a03;--line:#bdae93}
@media(prefers-color-scheme:dark){
 :root{color-scheme:dark;--paper:#282828;--ink:#ebdbb2;--signal:#fe8019;--line:#665c54}}
body{background:var(--paper);color:var(--ink);max-width:43rem;margin:auto;
 padding:clamp(1rem,5vw,3.5rem) 1.25rem;overflow-wrap:anywhere;
 font:1.1rem/1.45 "Atkinson Hyperlegible",Arial,sans-serif}
header{display:flex;justify-content:space-between;align-items:center;gap:1rem;
 border-bottom:2px solid;padding-bottom:.8rem;margin-bottom:1.75rem}
header,small,dt,textarea{font:.9rem/1.5 "Berkeley Mono",monospace}
strong,dt{font-weight:bold;letter-spacing:.07em;text-transform:uppercase}
strong:before{content:"";display:inline-block;width:.65em;height:.65em;
 margin-right:.65em;background:var(--signal)}
h1{font:700 clamp(2rem,6vw,3.25rem)/1.08 "Vault Alarm",Impact,Arial,sans-serif;
 letter-spacing:-.035em;margin:0 0 .5rem}
a{color:var(--signal);text-underline-offset:.18em}
a:focus-visible,textarea:focus-visible{outline:2px solid var(--signal);outline-offset:4px}
ul,dl{padding:0;list-style:none;border-top:1px solid var(--line);margin:1.5rem 0}
li,dl div{padding:.9rem 0;border-bottom:1px solid var(--line)}
li a{font-size:1.25rem;font-weight:bold}
dt{font-size:.8rem}dd{margin:0}
@media(min-width:36rem){dl div{display:grid;grid-template-columns:10rem 1fr}
 dt{padding-top:.22rem}}
textarea{display:block;box-sizing:border-box;width:100%;background:transparent;
 color:inherit;border:1px solid;padding:.8rem;margin-top:.5rem;user-select:all}
</style><main><header><strong>Majakka</strong>"""
notice = "Offline snapshot. Listings may have changed since export."
footer = "</main></html>"


def observed(seconds):
    # Source observations are Unix seconds. Search provides no export time.
    if type(seconds) is int and seconds >= 0:
        try:
            stamp = datetime(1970, 1, 1, tzinfo=timezone.utc) + timedelta(seconds=seconds)
        except OverflowError:
            return "Observation time unavailable."
        return f"Source observed {stamp:%Y-%m-%d %H:%M:%S} UTC."
    return "Observation time unavailable."


def fingerprint(value):
    return isinstance(value, str) and re.fullmatch("[0-9a-f]{64}", value) is not None


def recorded_trust(directory):
    accepted = directory.get("accepted")
    configured = directory.get("fingerprint")
    has_choice = fingerprint(configured)
    if isinstance(accepted, dict):
        revision = accepted.get("revision")
        signer = accepted.get("fingerprint")
        if type(revision) is int and 0 < revision < 2**64:
            text = f"Accepted directory checkpoint: revision {revision}."
            if has_choice and fingerprint(signer):
                relation = "matched" if signer == configured else "differed from"
                return f"{text} The selected signer {relation} the checkpoint signer at capture."
            return text
    if has_choice:
        return "A signer was selected. No accepted checkpoint shown."
    return "No trust information in this snapshot."


def details(evidence):
    if not isinstance(evidence, dict):
        evidence = {}
    assurance = evidence.get("assurance")
    status = evidence.get("status")
    source = "Source evidence unavailable."
    if assurance == "signed directory snapshot":
        source = "Signed directory snapshot."
    elif assurance == "verified curator records":
        source = "Verified curator records."
    elif status == "imported":
        source = "Imported listing · source evidence unavailable."
    # A failed refresh can leave older rows and their evidence in the cache.
    if status in ("unavailable", "rejected", "conflicting revision",
                  "invalid signature or index", "pointer withdrawn",
                  "awaiting replacement snapshot"):
        source += f" Recorded source status: {status}."
    directory = evidence.get("directory")
    trust = recorded_trust(directory if isinstance(directory, dict) else {})
    return f"""<dl>
    <div><dt>Provenance</dt><dd>{source}</dd></div>
    <div><dt>Freshness</dt><dd>{observed(evidence.get('last_observed'))} Current state unknown.</dd></div>
    <div><dt>Personal trust</dt><dd>{trust}</dd></div>
    </dl>"""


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
        links.append(f'<li><a href="{filename}">{title}</a><br><small>{origin}</small></li>')
        body = f"""<a href="index.html">All listings</a></header>
        <h1>{title}</h1><small>{origin}</small>
        <p>{escape(row['description'])}</p>
        <p>{notice}</p>
        {details(hit.get('evidence'))}
        <label>Select and copy the contract and path
        <textarea readonly rows="3">{address}</textarea></label>"""
        (folder / filename).write_text(header + body + footer, encoding="utf-8")
    count = len(links)
    summary = f"{count} listing{'s' if count != 1 else ''}</header>"
    index = f"<h1>Saved directory</h1>{notice}<ul>{''.join(links)}</ul>"
    (folder / "index.html").write_text(header + summary + index + footer, encoding="utf-8")


if __name__ == "__main__":
    render(json.load(sys.stdin), Path(sys.argv[1]))
