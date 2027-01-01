from pathlib import Path
from tempfile import TemporaryDirectory
from directory import render

with TemporaryDirectory() as tmp:
    out = Path(tmp) / 'pages'
    hit = dict(source='coast', evidence=dict(status='imported'),
               listing=dict(origin='sea', title='<script>', description='</p>',
                            contract='abc', path='/x'))
    render(dict(schema=1, result=[hit]), out)
    assert 'href="listing-0.html"' in (out / 'index.html').read_text()
    page = (out / 'listing-0.html').read_text()
    assert '<script>' not in page and '&lt;script&gt;' in page
    assert 'href="index.html"' in page and 'abc/x' in page
    assert 'Imported listing · source evidence unavailable.' in page
    assert 'Observation time unavailable.' in page
    assert 'No trust information in this snapshot.' in page
    assert out.stat().st_mode & 0o077 == 0

    empty = Path(tmp) / 'empty'
    render(dict(schema=1, result=[]), empty)
    index = (empty / 'index.html').read_text()
    assert 'Saved directory' in index and '0 listings' in index

    signer = 'a' * 64
    old = 'b' * 64
    checkpoint = dict(revision=7, fingerprint=old, digest='c' * 64)
    signed = dict(assurance='signed directory snapshot', last_observed=1704067200,
                  directory=dict(fingerprint=signer, accepted=checkpoint,
                                 delivery=dict(contract='PRIVATE-DELIVERY')),
                  status='awaiting replacement snapshot')
    unsafe = '</textarea><script>PRIVATE</script>'
    sample = [
        dict(hit, evidence=signed),
        dict(hit, evidence=dict(directory=dict(fingerprint=signer, accepted=None))),
        dict(hit, evidence=dict(assurance='verified curator records', last_observed=True)),
        dict(hit, evidence=dict(last_attempt=1, last_observed=2**64, status='PRIVATE-STATUS')),
        dict(hit, source='<img>', listing=dict(hit['listing'], contract=unsafe),
             alias='PRIVATE-ALIAS', evidence=None),
        dict(hit, evidence=dict(signed, status='imported',
                                directory=dict(fingerprint=old, accepted=checkpoint))),
    ]
    for name in ('first', 'again'):
        folder = Path(tmp) / name
        render(dict(schema=1, result=sample), folder)
    first = Path(tmp) / 'first'
    for item in first.iterdir():
        assert item.read_bytes() == (folder / item.name).read_bytes()
        html = item.read_text()
        assert html.count('Offline snapshot. Listings may have changed since export.') == 1
        assert 'Unverified' not in html and 'Exported' not in html
        assert not any(secret in html for secret in
                       (signer, old, checkpoint['digest'], 'PRIVATE-', '<img>', '<script>'))
        assert "default-src 'none'; style-src 'unsafe-inline'" in html
        assert "url(" not in html and "@import" not in html and "<script" not in html
        assert 'class="brand"' in html and "<article>" in html
        assert 'http-equiv="refresh"' not in html and 'href="http' not in html
    index = (first / 'index.html').read_text()
    assert 'Personal trust' not in index and 'revision 7' not in index
    pages = [(first / f'listing-{i}.html').read_text() for i in range(len(sample))]
    assert 'Signed directory snapshot' in pages[0] and 'revision 7' in pages[0]
    assert 'differed from' in pages[0] and 'awaiting replacement snapshot' in pages[0]
    assert '2024-01-01 00:00:00 UTC' in pages[0] and 'Current state unknown' in pages[0]
    assert 'No accepted checkpoint shown' in pages[1]
    assert 'Verified curator records' in pages[2]
    assert all('Observation time unavailable' in page for page in pages[1:5])
    assert '&lt;/textarea&gt;&lt;script&gt;' in pages[4]
    assert 'No trust information' in pages[4]
    assert 'matched the checkpoint signer' in pages[5]

    for schema in (True, False):
        invalid = Path(tmp) / 'invalid'
        try:
            render(dict(schema=schema, result=[hit]), invalid)
        except ValueError:
            assert not invalid.exists()
        else:
            raise AssertionError(f'accepted boolean schema {schema}')

    numeric = Path(tmp) / 'numeric'
    render(dict(schema=1.0, result=[hit]), numeric)
    assert (numeric / 'listing-0.html').read_text() == page
