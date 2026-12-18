#!/usr/bin/env python3
"""Refusal fixtures for the augmentor CLI.

A real IR document is produced by the compiler, then mutated. Each mutation
must be refused with status 1, the expected message, and no stdout: the
augmentor publishes nothing until the whole document has been rendered.
"""
import argparse, copy, json, os, shutil, subprocess, sys, tempfile
from pathlib import Path

SOURCE = '''fn unused {
    echo one
    /bin/true &
}
str g=start
echo "$g"
'''

def find(doc, pred):
    stack = [doc]
    while stack:
        v = stack.pop()
        if isinstance(v, dict):
            if pred(v):
                return v
            stack.extend(v.values())
        elif isinstance(v, list):
            stack.extend(v)
    raise SystemExit('fixture node not found')

def in_unused(doc):
    return doc['program']['body']['statements'][0]['body']['statements']

def mutations(doc, text):
    def edit(f):
        d = copy.deepcopy(doc); f(d); return json.dumps(d).encode()
    version = f'"ir_version": {doc["ir_version"]},'
    assert version in text, version
    yield 'duplicate key', text.replace(version, version + ' ' + version, 1).encode(), 'duplicate JSON field'
    yield 'float', text.replace(version, version[:-1] + '.0,', 1).encode(), 'invalid IR'
    yield 'version', edit(lambda d: d.update(ir_version=9)), 'unsupported: ir_version 9'
    yield 'taint bypass', edit(lambda d: d['validation'].update(source_taint='bypassed')), 'unsupported: validation source_taint'
    yield 'unknown kind', edit(lambda d: in_unused(d)[0].update(kind='mystery')), 'unknown statement kind'
    yield 'unknown field', edit(lambda d: in_unused(d)[0].update(extra=1)), 'unknown field "extra"'
    yield 'missing field', edit(lambda d: in_unused(d)[0].pop('best_effort')), 'without best_effort'
    yield 'unquotable word', edit(lambda d: in_unused(d)[0]['args'][0].update(value='a b')), 'unquotable literal "a b"'
    yield 'explicit background right', edit(lambda d: in_unused(d)[1]['right']['name'].update(value='/bin/false')),\
        'background list with an explicit right operand'

def harvest_controls(sash, script):
    with tempfile.TemporaryDirectory(prefix='sash-harvest-') as directory:
        for name, cpp, tour, succeeds, stale in (
            ('native-only', None, True, True, False),
            ('with-cpp', True, True, True, False),
            ('empty-cpp', False, True, False, False),
            ('missing-tour', True, False, False, False),
            ('reharvest', None, True, True, True),
        ):
            root = Path(directory) / name
            tests = root / 'sash-trace/tests'; tests.mkdir(parents=True)
            shutil.copy2(script, tests / 'harvest.sh')
            specs = root / 'spec'; specs.mkdir()
            scratch = root / 'tmp'; scratch.mkdir()
            (specs / 'fixture.sh').write_text(
                '"$SASH" -c "echo harvested" -o "$TMPDIR/harvested"\n')
            tours = root / 'docs/tour'; tours.mkdir(parents=True)
            expected = {'echo harvested'}
            if tour:
                (tours / 'tour.sb').write_text('echo tour\n')
                expected.add('echo tour\n')
            if cpp is not None:
                generated = root / 'sash-cpp/tests/generated'
                generated.mkdir(parents=True)
                if cpp:
                    (generated / 'cpp.sb').write_text('echo supplement\n')
                    expected.add('echo supplement\n')
            corpus = root / 'corpus'
            if stale:
                # An earlier harvest's program, which the suite no longer compiles.
                (corpus / 'src').mkdir(parents=True); (corpus / 'src/stale.sb').write_text('echo stale\n')
                (corpus / 'ir').mkdir(); (corpus / 'ir/stale.json').write_text('{}')
            result = subprocess.run(
                ['bash', str(tests / 'harvest.sh'), str(Path(sash).resolve()), str(corpus)],
                env=dict(os.environ, TMPDIR=str(scratch)), capture_output=True, timeout=30)
            assert (result.returncode == 0) == succeeds, (
                name, result.returncode, result.stdout, result.stderr)
            if succeeds:
                assert {p.read_text() for p in (corpus / 'src').glob('*.sb')} == expected, name
                documents = list((corpus / 'ir').glob('*.json'))
                assert len(documents) == len(expected), (name, documents)
                for document in documents:
                    json.loads(document.read_text())
            else:
                missing = 'sash-cpp/tests/generated' if not cpp else 'docs/tour'
                assert missing.encode() in result.stderr, (name, result.stderr)
    print('Trace corpus controls passed: optional C++ fixtures, required tour inputs, earlier harvests replaced.')

def main():
    p = argparse.ArgumentParser()
    p.add_argument('--augment', required=True); p.add_argument('--sash', required=True)
    a = p.parse_args()
    with tempfile.TemporaryDirectory() as d:
        src = Path(d) / 'fixture.sb'; src.write_text(SOURCE)
        text = subprocess.run([a.sash, '--emit-ir', str(src)], capture_output=True, check=True).stdout.decode()
    doc = json.loads(text)
    failures = 0
    base = subprocess.run([a.augment, '-'], input=text.encode(), capture_output=True)
    if base.returncode or b'NB "fn unused"' not in base.stdout:
        print('base document: expected success with an entry trace'); failures += 1
    for name, data, expect in mutations(doc, text):
        r = subprocess.run([a.augment, '-'], input=data, capture_output=True)
        err = r.stderr.decode(errors='replace')
        if r.returncode != 1 or r.stdout or expect not in err:
            print(f'{name}: expected refusal containing {expect!r}; got status {r.returncode}, stdout {len(r.stdout)} bytes, stderr {err.strip()!r}')
            failures += 1
    total = 1 + sum(1 for _ in mutations(doc, text))
    harvest_controls(a.sash, Path(__file__).with_name('harvest.sh'))
    print({'ok': total - failures, 'failed': failures})
    return 1 if failures else 0

if __name__ == '__main__':
    sys.exit(main())
