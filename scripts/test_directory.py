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
