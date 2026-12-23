#!/usr/bin/env python3
"""Run original, printed and augmented programs and compare behaviour.

Each variant is compiled with the real CLI and run in a fresh directory with
empty stdin. The augmented program is compiled with `--trace` and run with
fd 99 on a log file (trial DD#138). A program with hand-written notes needs
`--trace` in every variant, so all three are compiled and run that way, and
its notes must survive: the printed program writes exactly the original's
note records, and the augmented one writes them among its own. Records are
compared as multisets, since forked writers may interleave. Stdout, stderr
and status must all match the original exactly. Programs whose original
output or note records differ between two runs are reported as
nondeterministic, not compared.

Every program sees a private /tmp: an empty tmpfs, mounted for the whole
campaign in new user and mount namespaces that map only our own ids, and
discarded with them. `$(mkdtemp)` without DIR always uses /tmp (DD#135), and
some corpus programs leave the directory they made there. Some also test
/tmp's own attributes; mounting it noatime keeps reads from changing `-N /tmp`.
"""
import argparse, collections, concurrent.futures as cf, ctypes, json, os, re, shutil, subprocess, sys, tempfile
from pathlib import Path

CLONE_NEWNS, CLONE_NEWUSER = 0x00020000, 0x10000000
MS_NOSUID, MS_NODEV, MS_NOATIME, MS_REC, MS_PRIVATE = 0x2, 0x4, 0x400, 0x4000, 0x40000

def fail(message):
    print(f'execute: cannot give the programs a private /tmp: {message}', file=sys.stderr)
    sys.exit(2)

def mount_private_tmp():
    """Enter new user and mount namespaces, mapping only our own ids, and mount an empty tmpfs on /tmp."""
    libc = ctypes.CDLL(None, use_errno=True)
    libc.mount.argtypes = [ctypes.c_char_p, ctypes.c_char_p, ctypes.c_char_p, ctypes.c_ulong, ctypes.c_void_p]
    def call(what, result):
        if result:
            err = ctypes.get_errno()
            raise OSError(err, f'{what}: {os.strerror(err)}')
    uid, gid, outer = os.getuid(), os.getgid(), os.stat('/tmp').st_dev
    call('unshare', libc.unshare(CLONE_NEWUSER | CLONE_NEWNS))
    for name, line in (('setgroups', 'deny'), ('uid_map', f'{uid} {uid} 1'), ('gid_map', f'{gid} {gid} 1')):
        Path('/proc/self', name).write_text(line)
    # Keep the mount out of the namespace we came from.
    call('make / private', libc.mount(None, b'/', None, MS_REC | MS_PRIVATE, None))
    call('mount /tmp', libc.mount(b'tmpfs', b'/tmp', b'tmpfs', MS_NOSUID | MS_NODEV | MS_NOATIME, b'mode=1777'))
    if os.stat('/tmp').st_dev == outer or os.listdir('/tmp') or not os.statvfs('/tmp').f_flag & os.ST_NOATIME:
        raise OSError('/tmp is not a fresh noatime mount')

def private_tmp(a):
    """Give this process and every child a private /tmp, discarded when the last of them exits.

    A threaded process cannot enter a new user namespace, so this runs before
    the pool starts. Every path the campaign uses must lie outside /tmp, which
    the mount hides.
    """
    for path in (os.getcwd(), a.work, a.src, a.augment, a.sash, *([a.allow] if a.allow else []), *a.ir):
        real = os.path.realpath(path)
        if real == '/tmp' or real.startswith('/tmp/'):
            fail(f'{path} is under /tmp, which the private /tmp would hide')
    try:
        mount_private_tmp()
    except OSError as e:
        fail(e)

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

def notes(ir):
    """Whether the program has hand-written notes, which the IR carries as builtin nb."""
    operations = json.loads(ir.read_bytes())['facts']['operations']
    return any(op['target'] == {'kind': 'builtin', 'builtin': 'nb'} for op in operations)

def note_records(log):
    """The words of each NB record in a trace log, as a multiset."""
    if log is None:
        return collections.Counter()
    fields = (line.split(b' ', 3) for line in log.read_bytes().splitlines())
    return collections.Counter(f[3] if len(f) > 3 else b'' for f in fields if f[2:3] == [b'NB'])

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
    noted = notes(ir)
    bins, logs = {}, {}
    for name, src in (('original', original), *variants.items()):
        traced = noted or name == 'augmented'
        ok, err = build(a.sash, src, work / name, trace=traced)
        if not ok:
            return ir.stem, f'{name}-build', err.splitlines()[0] if err else ''
        bins[name] = work / name
        logs[name] = (work / f'{name}.log').resolve() if traced else None
    first = run(bins['original'], a.timeout, logs['original'])
    written = note_records(logs['original'])
    second = run(bins['original'], a.timeout, logs['original'])
    if first != second or first[0] == 'timeout' or note_records(logs['original']) != written:
        return ir.stem, 'nondeterministic', ''
    for name in ('printed', 'augmented'):
        got = run(bins[name], a.timeout, logs[name])
        if got[0] != first[0] or got[1] != first[1]:
            return ir.stem, f'{name}-differs', f'status {first[0]}->{got[0]} stdout {first[1][:60]!r}->{got[1][:60]!r}'
        if got[2] != first[2]:
            return ir.stem, f'{name}-stderr', f'{first[2][:80]!r} -> {got[2][:80]!r}'
        kept = note_records(logs[name])
        lost = written - kept
        extra = kept - written if name == 'printed' else collections.Counter()
        if lost or extra:
            return ir.stem, f'{name}-notes', f'lost {sorted(lost)[:3]!r} extra {sorted(extra)[:3]!r}'
    traces = sum(note_records(logs['augmented']).values())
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
    private_tmp(a)
    try:
        return campaign(a)
    finally:
        print('left in the private /tmp and discarded:', len(os.listdir('/tmp')))

def campaign(a):
    with cf.ThreadPoolExecutor(a.jobs) as ex:
        results = list(ex.map(lambda f: check(f, a), a.ir))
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
