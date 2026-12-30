#!/usr/bin/env python3
"""Refusal fixtures for the augmentor CLI, and checks on the harnesses themselves.

A real IR document is produced by the compiler, then mutated. Each mutation
must be refused with status 1, the expected message, and no stdout: the
augmentor publishes nothing until the whole document has been rendered.
harvest.sh and execute.py's private /tmp are checked after the mutations.
"""
import argparse, copy, json, os, shutil, subprocess, sys, tempfile
from pathlib import Path

SOURCE = '''fn work {
    echo one
    /bin/true &
}
str g=start
echo "$g"
work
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

def in_work(doc):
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
    yield 'unknown kind', edit(lambda d: in_work(d)[0].update(kind='mystery')), 'unknown statement kind'
    yield 'unknown field', edit(lambda d: in_work(d)[0].update(extra=1)), 'unknown field "extra"'
    yield 'missing field', edit(lambda d: in_work(d)[0].pop('best_effort')), 'without best_effort'
    yield 'unquotable word', edit(lambda d: in_work(d)[0]['args'][0].update(value='a b')), 'unquotable literal "a b"'
    yield 'explicit background right', edit(lambda d: in_work(d)[1]['right']['name'].update(value='/bin/false')),\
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

def execute_isolation(sash, augment):
    """execute.py runs every program with a private /tmp and refuses a work tree the mount would hide."""
    tests = Path(__file__).resolve().parent
    scratch = tests.parent / 'target'; scratch.mkdir(exist_ok=True)
    marker = Path('/tmp', f'sash-trace-isolation.{os.getpid()}.{os.urandom(4).hex()}')
    with tempfile.TemporaryDirectory(prefix='isolation-', dir=scratch) as directory:
        root = Path(directory); (root / 'src').mkdir(); (root / 'ir').mkdir()
        src = root / 'src' / 'probe.sb'; src.write_text(f'echo contained > {marker}\n')
        with open(root / 'ir' / 'probe.json', 'wb') as ir:
            subprocess.run([sash, '--emit-ir', str(src)], stdout=ir, check=True)
        command = [sys.executable, str(tests / 'execute.py'), '--augment', augment, '--sash', sash,
                   '--src', str(root / 'src'), '--work', str(root / 'work'), str(root / 'ir' / 'probe.json')]
        result = subprocess.run(command, capture_output=True, text=True, timeout=120)
        leaked = marker.exists()
        marker.unlink(missing_ok=True)
        assert not leaked and result.returncode == 0, (leaked, result.returncode, result.stdout, result.stderr)
        # Each of the four runs wrote the marker, and every write landed in the private /tmp.
        assert "{'ok': 1}" in result.stdout and 'left in the private /tmp and discarded: 1\n' in result.stdout, result.stdout
        hidden = Path('/tmp', marker.name + '.work')
        command[command.index('--work') + 1] = str(hidden)
        refused = subprocess.run(command, capture_output=True, text=True, timeout=60)
        created = hidden.exists()
        shutil.rmtree(hidden, ignore_errors=True)
        assert refused.returncode == 2 and 'under /tmp' in refused.stderr and not created, (
            refused.returncode, refused.stderr)
    print('Execute isolation passed: program writes to /tmp stay private; a work tree under /tmp is refused.')

def unseen_controls(sash, augment):
    """A character SB4081 refuses in source text (DD142) reaches the IR only
    through a `$'…'` escape, so the print must spell it as one: in a
    single-quoted string, in a double-quoted run and beyond the Basic
    Multilingual Plane. The printed program compiles and prints the same bytes."""
    sash, augment = (str(Path(shutil.which(p) or p).resolve()) for p in (sash, augment))
    source = "echo $'\\u200b' $'a\\u2028b' \"c$'\\ufeff'd\" $'\\U000e0001'\n"
    with tempfile.TemporaryDirectory(prefix='sash-trace-unseen-') as directory:
        root = Path(directory)
        def ok(args, data=None):
            r = subprocess.run(args, cwd=root, input=data, capture_output=True, timeout=60)
            assert r.returncode == 0, (args, r.stderr.decode(errors='replace'))
            return r.stdout
        (root / 'a.sb').write_text(source)
        printed = ok([augment, '--print', '-'], ok([sash, '--emit-ir', 'a.sb']))
        (root / 'b.sb').write_bytes(printed)
        outputs = []
        for name in ('a', 'b'):
            ok([sash, f'{name}.sb', '-o', name])
            outputs.append(ok([f'./{name}']))
        assert outputs == ['\u200b a\u2028b c\ufeffd \U000e0001\n'.encode()] * 2, (printed, outputs)
    print('Unseen-character controls passed: refused characters print as their escapes.')

def stream_controls(augment, text):
    """Arguments and standard streams (journals 737, 738): the command line
    follows sash's grammar, so help wins and goes to stdout, a malformed line
    exits 1 with the usage, and an option may be given once; `--` ends options
    and a path need not be UTF-8; a closed stdin reads as /dev/null would; a
    stream the augmentor cannot use is reported; a closed pipe is quiet."""
    with tempfile.TemporaryDirectory(prefix='sash-trace-cli-') as directory:
        root = Path(directory)
        augment = str(Path(augment).resolve())
        for name in ('fixture.json', '-dash.json', os.fsdecode(b'\xff.json')):
            (root / name).write_text(text)
        def run(args, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE):
            r = subprocess.run([augment, *args], cwd=root, stdin=stdin, stdout=stdout,
                               stderr=stderr, timeout=30)
            return r.returncode, r.stdout or b'', r.stderr or b''
        usage = run(['--help'])[1]
        assert usage.startswith(b'Usage: sash-trace-augment '), usage
        traced = b'NB "fn work"'
        for args, status, out, lines, with_usage in (
            (['-h'], 0, usage, [], False),
            (['--bogus', 'a', 'b', '--print', '--print', '--help'], 0, usage, [], False),
            (['--bogus'], 1, b'', ["unrecognized option '--bogus'"], True),
            (['--print=yes', 'fixture.json'], 1, b'',
             ["unrecognized option '--print=yes'", '--print takes no value'], True),
            (['--print', 'fixture.json', '--print'], 1, b'', ['--print may only be supplied once'], False),
            (['fixture.json', 'fixture.json'], 1, b'', ["unexpected operand 'fixture.json'"], True),
            ([], 1, b'', ['no input file'], True),
            ([''], 1, b'', ['the input file name is empty'], False),
            (['--', '--help'], 1, b'', ['--help: No such file or directory (os error 2)'], False),
        ):
            err = b''.join(b'sash-trace-augment: ' + line.encode() + b'\n' for line in lines)
            assert run(args) == (status, out, err + (usage if with_usage else b'')), (args, run(args))
        for args in (['--', '-dash.json'], [b'\xff.json'], ['--print', '-'], ['-']):
            stdin = open(root / 'fixture.json', 'rb') if args[-1] == '-' else subprocess.DEVNULL
            try:
                got = run(args, stdin=stdin)
            finally:
                if stdin != subprocess.DEVNULL:
                    stdin.close()
            assert got[0] == 0 and got[2] == b'' and (traced in got[1]) == ('--print' not in args), (args, got)
        empty = run(['-'])
        assert empty[0] == 1 and b'invalid IR: EOF' in empty[2], empty
        closed = subprocess.run(['bash', '-c', 'exec "$@" <&-', 'closed', augment, '-'],
                                cwd=root, capture_output=True, timeout=30)
        assert (closed.returncode, closed.stdout, closed.stderr) == empty, (closed, empty)
        writer = os.open(root / 'fixture.json', os.O_WRONLY)
        try:
            got = run(['-'], stdin=writer)
        finally:
            os.close(writer)
        assert got == (1, b'', b'sash-trace-augment: standard input: Bad file descriptor (os error 9)\n'), got
        for args in (['fixture.json'], ['--help']):
            with open('/dev/full', 'wb') as full:
                got = run(args, stdout=full)
            assert got[0] == 1 and b'standard output: No space left' in got[2], (args, got)
            with open('/dev/null', 'rb') as read_only:
                got = run(args, stdout=read_only)
            assert got[0] == 1 and b'standard output: Bad file descriptor' in got[2], (args, got)
            reader, writer = os.pipe()
            os.close(reader)
            try:
                got = run(args, stdout=writer)
            finally:
                os.close(writer)
            assert got[:3:2] == (1, b''), (args, got)
            closed = subprocess.run(['bash', '-c', 'exec "$@" >&-', 'closed', augment, *args],
                                    cwd=root, capture_output=True, timeout=30)
            assert (closed.returncode, closed.stderr) == (0, b''), (args, closed)
        with open('/dev/full', 'wb') as full:
            got = run(['missing.json'], stderr=full)
        assert got[0] == 1, got
    print('Stream controls passed: help precedence, usage errors, `--`, non-UTF-8 paths, closed stdin, unusable streams, quiet closed pipes.')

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
    if base.returncode or b'NB "fn work"' not in base.stdout:
        print('base document: expected success with an entry trace'); failures += 1
    for name, data, expect in mutations(doc, text):
        r = subprocess.run([a.augment, '-'], input=data, capture_output=True)
        err = r.stderr.decode(errors='replace')
        if r.returncode != 1 or r.stdout or expect not in err:
            print(f'{name}: expected refusal containing {expect!r}; got status {r.returncode}, stdout {len(r.stdout)} bytes, stderr {err.strip()!r}')
            failures += 1
    total = 1 + sum(1 for _ in mutations(doc, text))
    stream_controls(a.augment, text)
    unseen_controls(a.sash, a.augment)
    harvest_controls(a.sash, Path(__file__).with_name('harvest.sh'))
    execute_isolation(a.sash, a.augment)
    print({'ok': total - failures, 'failed': failures})
    return 1 if failures else 0

if __name__ == '__main__':
    sys.exit(main())
