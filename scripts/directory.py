"""Render a local search result. No browser, scripts or remote links."""
from datetime import datetime, timedelta, timezone
from html import escape
import json
from pathlib import Path
import re
import sys

# Share the field manual's design at generation time. Exports must stand alone.
assets = Path(__file__).resolve().parents[1] / "site" / "assets"
styles = (assets / "site.css").read_text(encoding="utf-8")
# No image requests or private webfonts in an offline snapshot.
styles = re.sub(r"url\([^)]+\)", "none", styles)
mark = (assets / "lighthouse.svg").read_text(encoding="utf-8").replace(
    'fill="#d65d0e"', 'aria-hidden="true"')

header = """<!doctype html><html lang="en"><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<meta http-equiv="Content-Security-Policy"
 content="default-src 'none'; style-src 'unsafe-inline'">
<title>Majakka · Saved directory</title>
<style>""" + styles + """
.brand,h1,li a,header a{text-transform:uppercase;font-weight:700;font-synthesis:weight}
header{height:auto;min-height:5.6cqw}
header a{font:700 clamp(1.125rem,1.9vw,2rem)/1 var(--display);
 display:flex;align-items:center;min-height:44px}
article h1{text-wrap:balance}
article small.origin{text-transform:none}
@media(max-width:570px){
 .brand{font-size:clamp(28px,9vw,40px)}
 article h1{font-size:clamp(1.75rem,8.6vw,2.8rem)}}
ul{padding:0;list-style:none;margin:2rem 0;border-bottom:1px solid}
li{position:relative;padding:.9rem 2rem .9rem 0;border-top:1px solid}
li a{display:block;font:700 clamp(1.5rem,3vw,2rem)/1 var(--display);text-decoration:none;margin-bottom:.4rem}
li:focus-within{outline:3px solid var(--signal);outline-offset:3px}
li a:focus-visible{outline:none}
li a:after{content:"";position:absolute;inset:0}
li a:before{content:"";position:absolute;right:.35rem;top:calc(50% - .35rem);
 width:.65rem;height:.65rem;border:solid currentColor;border-width:3px 3px 0 0;transform:rotate(45deg)}
li small{font-size:.9rem;margin:0}
label{display:block;border-top:1px solid;padding-top:1rem;margin-top:2rem}
textarea{display:block;width:100%;font:1rem/1.5 var(--mono);margin-top:.6rem;
 border:0;border-left:3px solid var(--signal);padding:.85rem 1rem;color:inherit;
 background:color-mix(in srgb,var(--ink) 6%,transparent);user-select:all;resize:vertical}
</style><body><div class="sheet"><header><span class="brand">""" + mark + "Majakka</span>"
notice = "Offline snapshot. Listings may have changed since export."
footer = "</article></main></div></body></html>"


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
    schema = doc.get("schema")
    if (isinstance(schema, bool) or schema != 1
            or not isinstance(doc.get("result"), list)):
        raise ValueError("expected majakka search --json output")
    folder.mkdir(mode=0o700)
    links = []
    for n, hit in enumerate(doc["result"]):
        row = hit["listing"]
        title = escape(row["title"])
        origin = escape(hit["source"] + " / " + row["origin"])
        filename = f"listing-{n}.html"
        address = escape(row["contract"] + row["path"])
        links.append(f'<li><a href="{filename}">{title}</a><small class="origin">{origin}</small></li>')
        body = f"""<a href="index.html">All listings</a></header>
        <main><article><small class="origin">{origin}</small><h1>{title}</h1>
        <p>{escape(row['description'])}</p>
        <p>{notice}</p>
        {details(hit.get('evidence'))}
        <label>Select and copy the contract and path
        <textarea readonly rows="2">{address}</textarea></label>"""
        (folder / filename).write_text(header + body + footer, encoding="utf-8")
    count = len(links)
    summary = f"</header><main><article><small>{count} listing{'s' if count != 1 else ''}</small>"
    index = f"<h1>Saved directory</h1><p>{notice}</p><ul>{''.join(links)}</ul>"
    (folder / "index.html").write_text(header + summary + index + footer, encoding="utf-8")


if __name__ == "__main__":
    render(json.load(sys.stdin), Path(sys.argv[1]))
