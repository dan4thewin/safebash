#!/usr/bin/env python3
"""Run original, printed and augmented programs and compare behaviour.

Each variant is compiled with the real CLI and run in a fresh directory with
empty stdin. The augmented program is compiled with `--trace` and run with
fd 99 on a log file (trial DD#138). Stdout, stderr and status must all match
the original exactly. Programs whose original output differs between two
runs are reported as nondeterministic, not compared.
"""
import argparse, collections, concurrent.futures as cf, json, os, re, shutil, subprocess, sys, tempfile
from pathlib import Path


def run(binary, timeout, log=None):
    d = tempfile.mkdtemp(prefix='sta-', dir=os.path.dirname(os.path.abspath(binary)))
    try:
        # A link opens no write descriptor another thread's fork could inherit.
        os.link(binary, os.path.join(d, 'prog'))
        # The trace sink: fd 99 on a log, opened in the child only.
        command = ['./prog'] if log is None else ['/bin/bash', '-c', 'exec ./prog 99>"$0"', str(log)]
        p = subprocess.run(command, cwd=d, stdin=subprocess.DEVNULL, capture_output=True,
                           timeout=timeout, env={'PATH': '/usr/bin:/bin', 'HOME': d})
        return p.returncode, p.stdout, p.stderr
    except subprocess.TimeoutExpired:
        return 'timeout', b'', b''
    finally:
        shutil.rmtree(d, ignore_errors=True)

def build(sash, src, out, trace=False):
    flags = ['--trace'] if trace else []
    p = subprocess.run([sash, *flags, str(src), '-o', str(out)], capture_output=True, timeout=60)
    return p.returncode == 0, p.stderr.decode(errors='replace')

def check(ir, a):
    work = a.work / ir.stem; work.mkdir(parents=True, exist_ok=True)
    original = a.src / (ir.stem + '.sb')
    variants = {}
    for name, flags in (('printed', ['--print']), ('augmented', [])):
        p = subprocess.run([a.augment, *flags, str(ir)], capture_output=True, timeout=30)
        if p.returncode:
            return ir.stem, 'refused', p.stderr.decode().strip()
        (work / f'{name}.sb').write_bytes(p.stdout)
        variants[name] = work / f'{name}.sb'
    bins = {}
    for name, src in (('original', original), *variants.items()):
        ok, err = build(a.sash, src, work / name, trace=(name == 'augmented'))
        if not ok:
            return ir.stem, f'{name}-build', err.splitlines()[0] if err else ''
        bins[name] = work / name
    first = run(bins['original'], a.timeout); second = run(bins['original'], a.timeout)
    if first != second or first[0] == 'timeout':
        return ir.stem, 'nondeterministic', ''
    log = (work / 'trace.log').resolve()
    for name in ('printed', 'augmented'):
        got = run(bins[name], a.timeout, log if name == 'augmented' else None)
        if got[0] != first[0] or got[1] != first[1]:
            return ir.stem, f'{name}-differs', f'status {first[0]}->{got[0]} stdout {first[1][:60]!r}->{got[1][:60]!r}'
        if got[2] != first[2]:
            return ir.stem, f'{name}-stderr', f'{first[2][:80]!r} -> {got[2][:80]!r}'
    traces = sum(1 for line in log.read_bytes().splitlines() if line.split(b' ')[2:3] == [b'NB'])
    shutil.rmtree(work, ignore_errors=True)
    return ir.stem, 'ok', traces

def main():
    p = argparse.ArgumentParser()
    p.add_argument('--augment', required=True); p.add_argument('--sash', required=True)
    p.add_argument('--src', type=Path, required=True); p.add_argument('--work', type=Path, required=True)
    p.add_argument('--timeout', type=float, default=10); p.add_argument('--jobs', type=int, default=8)
    p.add_argument('--allow', type=Path, help='file listing known, documented exceptions')
    p.add_argument('ir', nargs='+', type=Path)
    a = p.parse_args()
    with cf.ThreadPoolExecutor(a.jobs) as ex:
        results = list(ex.map(lambda f: check(f, a), a.ir))
    a.work.mkdir(parents=True, exist_ok=True)
    (a.work / 'results.json').write_text(json.dumps(results, indent=1))
    counts = collections.Counter(r[1] for r in results)
    print(dict(counts))
    print('programs with at least one trace line:', sum(1 for r in results if r[1] == 'ok' and r[2]))
    groups = collections.defaultdict(list)
    for stem, status, detail in results:
        if status not in ('ok', 'nondeterministic'):
            groups[(status, str(detail)[:100])].append(stem)
    for (status, d), stems in sorted(groups.items(), key=lambda kv: -len(kv[1]))[:30]:
        print(f'{len(stems):5} {status}: {d}  e.g. {" ".join(stems[:3])}')
    allowed = {l.strip() for l in a.allow.read_text().splitlines() if l.strip() and not l.startswith('#')} if a.allow else set()
    bad = [r for r in results if r[1] not in ('ok', 'nondeterministic') and r[0] not in allowed]
    return 1 if bad else 0

if __name__ == '__main__':
    sys.exit(main())
