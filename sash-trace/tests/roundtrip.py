#!/usr/bin/env python3
"""Print each IR document as sash, re-export it, and compare.

Equivalence here means: the printed source compiles with the real CLI and
its exported program tree and checked facts equal the original's, ignoring
only source locations and the authored spelling of resolved command names.
Printing the re-exported document again must reproduce the same text.

With --trace, the augmented source is only required to compile with
`sash --trace`; its behaviour is checked by execute.py.
"""
import argparse, collections, concurrent.futures as cf, json, subprocess, sys
from pathlib import Path

def normalize(v):
    if isinstance(v, dict):
        if set(v) == {'line', 'column'}:
            return None
        out = {}
        for k, x in v.items():
            if k == 'origin':
                continue
            if k == 'source_name':
                x = None
            out[k] = normalize(x)
        return out
    if isinstance(v, list):
        return [normalize(x) for x in v]
    return v

def first_diff(a, b, path='$'):
    if type(a) is not type(b):
        return path, a, b
    if isinstance(a, dict):
        for k in sorted(set(a) | set(b)):
            if k not in a or k not in b:
                return f'{path}.{k}', a.get(k, '<missing>'), b.get(k, '<missing>')
            d = first_diff(a[k], b[k], f'{path}.{k}')
            if d: return d
        return None
    if isinstance(a, list):
        if len(a) != len(b):
            for i, (x, y) in enumerate(zip(a, b)):
                d = first_diff(x, y, f'{path}[{i}]')
                if d: return d
            return f'{path}.length', len(a), len(b)
        for i, (x, y) in enumerate(zip(a, b)):
            d = first_diff(x, y, f'{path}[{i}]')
            if d: return d
        return None
    return None if a == b else (path, a, b)

def check(ir, args):
    out = args.work / ir.stem
    if args.trace:
        augmented = subprocess.run([args.augment, str(ir)], capture_output=True, timeout=30)
        if augmented.returncode:
            return ir.stem, 'refused', augmented.stderr.decode(errors='replace').strip()
        src = out.with_suffix('.sb'); src.write_bytes(augmented.stdout)
        built = subprocess.run([args.sash, '--trace', str(src), '-o', str(out.with_suffix('.bin'))],
                               capture_output=True, timeout=60)
        if built.returncode:
            return ir.stem, 'rejected', built.stderr.decode(errors='replace').strip().splitlines()[0]
        return ir.stem, 'ok', ''
    printed = subprocess.run([args.augment, '--print', str(ir)], capture_output=True, timeout=30)
    if printed.returncode:
        return ir.stem, 'refused', printed.stderr.decode(errors='replace').strip()
    src = out.with_suffix('.sb'); src.write_bytes(printed.stdout)
    exported = subprocess.run([args.sash, '--emit-ir', str(src)], capture_output=True, timeout=30)
    if exported.returncode:
        return ir.stem, 'rejected', exported.stderr.decode(errors='replace').strip().splitlines()[0]
    out.with_suffix('.json').write_bytes(exported.stdout)
    a = normalize(json.loads(ir.read_bytes())); b = normalize(json.loads(exported.stdout))
    for part in ('program', 'facts'):
        d = first_diff(a[part], b[part], part)
        if d:
            return ir.stem, 'differs', f'{d[0]}: {json.dumps(d[1])[:160]} != {json.dumps(d[2])[:160]}'
    reprinted = subprocess.run([args.augment, '--print', str(out.with_suffix('.json'))], capture_output=True, timeout=30)
    if reprinted.stdout != printed.stdout:
        return ir.stem, 'unstable', 'second print differs'
    return ir.stem, 'ok', ''

def main():
    p = argparse.ArgumentParser()
    p.add_argument('--augment', required=True)
    p.add_argument('--sash', required=True)
    p.add_argument('--work', type=Path, required=True)
    p.add_argument('--jobs', type=int, default=8)
    p.add_argument('--show', type=int, default=3)
    p.add_argument('--trace', action='store_true', help='check that augmented output compiles')
    p.add_argument('--allow', type=Path, help='file listing known, documented exceptions')
    p.add_argument('ir', nargs='+', type=Path)
    args = p.parse_args()
    args.work.mkdir(parents=True, exist_ok=True)
    with cf.ThreadPoolExecutor(args.jobs) as ex:
        results = list(ex.map(lambda f: check(f, args), args.ir))
    (args.work / 'results.json').write_text(json.dumps(results, indent=1))
    counts = collections.Counter(r[1] for r in results)
    print(dict(counts))
    groups = collections.defaultdict(list)
    for stem, status, detail in results:
        if status != 'ok':
            key = detail.split(' at ')[0] if status == 'refused' else (detail.split('error ', 1)[-1][:90] if status == 'rejected' else detail[:90])
            groups[(status, key)].append(stem)
    for (status, key), stems in sorted(groups.items(), key=lambda kv: -len(kv[1]))[:40]:
        print(f'{len(stems):5} {status}: {key}  e.g. {" ".join(stems[:args.show])}')
    allowed = {l.strip() for l in args.allow.read_text().splitlines() if l.strip() and not l.startswith('#')} if args.allow else set()
    unexpected = [r for r in results if r[1] != 'ok' and r[0] not in allowed]
    if allowed:
        print('allowed exceptions:', sorted(r[0] for r in results if r[1] != 'ok' and r[0] in allowed))
    return 1 if unexpected else 0

if __name__ == '__main__':
    sys.exit(main())
