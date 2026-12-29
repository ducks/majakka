"""Cold reader proof. Each operation spawns a new process."""
import ctypes as c
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys
import tempfile

if not __debug__:
    raise RuntimeError("assertions required")
binary = Path(sys.argv[1]).resolve()
fixtures = Path(__file__).resolve().parents[1] / "fixtures"
alias = "moist/tributary"
old, rival, new = ("1" * 31 + digit for digit in "245")
events = []


def isolate():
    # Classic BPF on Linux x86_64. Kill on socket/connect/send (including x32).
    class Op(c.Structure):
        _fields_ = [('code', c.c_ushort), ('jt', c.c_ubyte),
                    ('jf', c.c_ubyte), ('k', c.c_uint)]

    class Program(c.Structure):
        _fields_ = [('length', c.c_ushort), ('ops', c.POINTER(Op))]

    ops = [Op(32, 0, 0, 0), Op(84, 0, 0, 0x3fffffff)]
    for number in (41, 42, 44, 46, 53, 307, 425):
        ops.extend([Op(21, 0, 1, number), Op(6, 0, 0, 0x80000000)])
    ops.append(Op(6, 0, 0, 0x7fff0000))
    program = Program(len(ops), (Op * len(ops))(*ops))
    prctl = c.CDLL(None).prctl
    assert prctl(38, 1, 0, 0, 0) == 0
    assert prctl(22, 2, c.byref(program), 0, 0) == 0


def call(*args, code=0):
    r = subprocess.run([binary, *args, '--json'], capture_output=True,
                       timeout=10, env={'MAJAKKA_HOME': str(home), 'PATH': ''})
    assert r.returncode == code, (args, r.returncode, r.stderr)
    doc = json.loads(r.stdout)
    assert doc['schema'] == 1
    return doc.get('result', doc.get('error'))


def step(message, **proof):
    events.append(dict(step=len(events)+1, observation=message, **proof))
    print(f"{len(events):2}. {message}")


def refresh(name):
    shutil.copyfile(fixtures / (name + '.json'), feed)
    call('sync', 'coast')


def cold():
    call('init')
    shutil.copyfile(fixtures / 'empty.json', feed)
    call('source', 'add', 'coast', '--file', feed)
    call('sync', 'coast')
    assert call('search', 'terminal chat', code=2) == 'NoMatch'
    refresh('coast')
    hits = call('search', 'terminal chat')
    assert len(hits) == 2 and {h['listing']['origin'] for h in hits} == {'north', 'south'}
    assert all(h['source'] == 'coast' and h['listing']['title'] == 'Terminal Chat' for h in hits)
    assert len({h['id'] for h in hits}) == 2
    return hits


def resolve(target, path):
    r = call('resolve', alias, '--offline')
    assert (r['contract'], r['path'], r['reachability']) == (target, path, 'unchecked')
    return r


def inspect_pin(hits):
    key = next(h['id'] for h in hits if h['listing']['origin'] == 'north')
    shown = call('show', key)
    assert shown['listing']['contract'] == old
    call('pin', key, '--as', alias)
    return resolve(old, '/guide')


def simulation(generation, pointer):
    # An external oracle supplies the trusted generation, no signature claim.
    if pointer is None:
        return 'unknown'
    if pointer == 'outage':
        return 'unavailable'
    return 'mismatch' if pointer != generation else 'matches observation'


with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    home, feed = root / 'first', root / 'invitation'
    enforced = platform.system() == 'Linux' and platform.machine() == 'x86_64'
    if enforced:
        import resource
        import signal
        resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
        isolate()
        control = subprocess.run([sys.executable, '-c', 'import socket; socket.socket()'])
        assert control.returncode == -signal.SIGSYS
    hits = cold()
    step('Empty invitation returned no match.', matches=0)
    step('One refresh found two Terminal Chat publishers.',
         hits=[(h['listing']['origin'], h['id']) for h in hits])
    pin = inspect_pin(hits)
    step('Inspected north and pinned /guide.', contract=pin['contract'])
    feed.unlink()
    resolve(old, '/guide')
    call('sync', 'coast', code=7)
    assert resolve(old, '/guide')['evidence']['status'] == 'unavailable'
    step('Restarted without the file. Reachability unchecked.', seccomp=enforced)
    call('source', 'add', 'inland', '--file', fixtures / 'inland.json')
    call('sync', 'inland')
    refs = resolve(old, '/guide')['alternatives']
    other = next(r for r in refs if r['source'] == 'inland')
    assert call('show', other['id'])['listing']['contract'] == rival
    assert len(call('search', 'terminal chat')) == 3
    step('Inland disagreed. Original address retained.', rival=rival)
    refresh('updated')
    diff, = call('changes')
    assert diff == call('explain', alias)
    before, after = diff['accepted']['listing'], diff['latest']['listing']
    assert before['contract'] == old and after['contract'] == new
    assert before['description'] != after['description'] == 'New edition'
    assert after['path'] == '/new'
    resolve(old, '/guide')
    step('Review shows /guide → /new and a revised description.', before=before, after=after)
    decision = ('pin', diff['latest']['id'], '--as', alias, '--expect', pin['token'])
    call(*decision)
    call(*decision, code=5)
    resolve(new, '/new')
    step('Accepted once. Replay blocked.', replay_exit=5)
    refresh('empty')
    feed.write_text('{"version":1,')
    call('sync', 'coast', code=6)
    r = resolve(new, '/new')
    assert r['last_snapshot'] == 'delisted' and r['evidence']['status'] == 'rejected'
    assert call('explain', alias)['previous'][0]['listing'] == before
    step('Delisting survived truncation. Pin and history intact.', status='rejected')
    proof = json.loads(subprocess.check_output([sys.argv[2]], timeout=10))
    controls = []
    for i, pointer in enumerate([None, proof['signed_code'], 'outage']):
        home = root / f'control{i}'
        call('init')
        call('source', 'add', 'old', '--file', fixtures / 'atlas.json', '--format', 'atlas')
        call('sync', 'old')
        hit, = call('search', 'Light')
        assert hit['evidence']['freshness'] == 'unknown'
        controls.append(simulation(proof['simulated_old_code'], pointer))
    assert controls == ['unknown', 'mismatch', 'unavailable']
    step('Signed pointer differs from simulated old index. Outage distinct.', controls=controls, pointer=proof)
    home = root / 'ordinary'
    inspect_pin(cold())
    step('Repeated from scratch with empty PATH and no Yhteys input.')
    # A registered native source must not make any local command connect.
    call('source', 'add', 'atlas', '--node', '127.0.0.1:1',
         '--atlas', fixtures.parent / 'config' / 'atlas.json')
    call('sync', code=4)
    assert call('doctor')['sources']['atlas']['status'] == 'never imported'
    assert len(call('search', 'terminal chat')) == 2
    resolve(old, '/guide')
    call('changes')
    call('explain', alias)
if len(sys.argv) > 3:
    Path(sys.argv[3]).write_text(json.dumps(events, indent=2) + '\n')
