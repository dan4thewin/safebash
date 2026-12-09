#!/usr/bin/env python3
"""Refusal fixtures for the augmentor CLI.

A real IR document is produced by the compiler, then mutated. Each mutation
must be refused with status 1, the expected message, and no stdout: the
augmentor publishes nothing until the whole document has been rendered.
"""
import argparse, copy, json, subprocess, sys, tempfile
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
    yield 'duplicate key', text.replace('"ir_version": 9,', '"ir_version": 9, "ir_version": 9,', 1).encode(), 'duplicate JSON field'
    yield 'float', text.replace('"ir_version": 9,', '"ir_version": 9.0,', 1).encode(), 'invalid IR'
    yield 'version', edit(lambda d: d.update(ir_version=8)), 'unsupported: ir_version 8'
    yield 'taint bypass', edit(lambda d: d['validation'].update(source_taint='bypassed')), 'unsupported: validation source_taint'
    yield 'unknown kind', edit(lambda d: in_unused(d)[0].update(kind='mystery')), 'unknown statement kind'
    yield 'unknown field', edit(lambda d: in_unused(d)[0].update(extra=1)), 'unknown field "extra"'
    yield 'missing field', edit(lambda d: in_unused(d)[0].pop('best_effort')), 'without best_effort'
    yield 'unquotable word', edit(lambda d: in_unused(d)[0]['args'][0].update(value='a b')), 'unquotable literal "a b"'
    yield 'explicit background right', edit(lambda d: in_unused(d)[1]['right']['name'].update(value='/bin/false')),\
        'background list with an explicit right operand'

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
    print({'ok': total - failures, 'failed': failures})
    return 1 if failures else 0

if __name__ == '__main__':
    sys.exit(main())
