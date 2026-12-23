#!/usr/bin/env python3
"""Reversion controls: disable one mechanism in a private copy of the crate
and require the corresponding harness to fail.

Each control edits a copy under WORK, builds it with its own target
directory, and runs the named harness. A control passes when the harness
reports failures; a harness that stays green under a reversion proves
nothing.
"""
import argparse, json, shutil, subprocess, sys
from pathlib import Path

CONTROLS = {
    'quote-escape': ('roundtrip', "'\\'' => out.push_str(\"\\\\'\")", "'\\'' => out.push('\\'')"),
    'bare-words': ('cli', 'fn bare_safe(value: &str) -> bool {', 'fn bare_safe(value: &str) -> bool {\n    return true;'),
    'restricted': ('compile', 'fn restricted(stmt: &Value) -> bool {', 'fn restricted(stmt: &Value) -> bool {\n    if true { return false; }'),
    'value-rule': ('compile', '    fn acquires(&self, v: &Value) -> bool {', '    fn acquires(&self, v: &Value) -> bool {\n        if true { return false; }'),
    'hand-notes': ('execute', '        words.push(self.word(name)?);\n',
                   '        if head.kind == "literal" && head.get("value") == "NB" {\n'
                   '            return Ok(":".to_string());\n        }\n        words.push(self.word(name)?);\n'),
}

def noted(doc):
    """Whether the document has hand-written notes (trial DD#138)."""
    return any(op['target'] == {'kind': 'builtin', 'builtin': 'nb'} for op in doc['facts']['operations'])

# A control whose reversion only some documents can reach runs on those alone.
CORPUS = {'hand-notes': noted}

def main():
    p = argparse.ArgumentParser()
    p.add_argument('--crate', type=Path, required=True)
    p.add_argument('--sash', required=True)
    p.add_argument('--src', type=Path, required=True)
    p.add_argument('--ir', type=Path, required=True, help='directory of corpus IR documents')
    p.add_argument('--work', type=Path, required=True)
    p.add_argument('names', nargs='*')
    a = p.parse_args()
    for field in ('crate', 'src', 'ir', 'work'):
        setattr(a, field, getattr(a, field).resolve())
    a.sash = str(Path(a.sash).resolve())
    tests = Path(__file__).resolve().parent
    irs = sorted(str(f) for f in a.ir.glob('*.json'))
    outcome = {}
    for name in a.names or CONTROLS:
        harness, old, new = CONTROLS[name]
        copy = a.work / name / 'crate'
        shutil.rmtree(copy, ignore_errors=True)
        shutil.copytree(a.crate, copy, ignore=shutil.ignore_patterns('target'))
        src = copy / 'src' / 'print.rs'
        text = src.read_text()
        if text.count(old) != 1:
            print(f'{name}: stub anchor not found exactly once'); return 2
        src.write_text(text.replace(old, new))
        build = subprocess.run(['cargo', 'build', '--release', '--offline', '--quiet'], cwd=copy,
                               env={**__import__('os').environ, 'CARGO_TARGET_DIR': str(a.work / name / 'target')},
                               capture_output=True)
        if build.returncode:
            print(f'{name}: stub did not build\n{build.stderr.decode()[-2000:]}'); return 2
        augment = str(a.work / name / 'target' / 'release' / 'sash-trace-augment')
        out = a.work / name / 'run'
        select = CORPUS.get(name)
        docs = [f for f in irs if select is None or select(json.loads(Path(f).read_bytes()))]
        shutil.rmtree(out, ignore_errors=True)
        if harness == 'cli':
            cmd = [sys.executable, tests / 'cli.py', '--augment', augment, '--sash', a.sash]
        elif harness == 'roundtrip':
            cmd = [sys.executable, tests / 'roundtrip.py', '--augment', augment, '--sash', a.sash, '--work', out, *docs]
        elif harness == 'compile':
            cmd = [sys.executable, tests / 'roundtrip.py', '--trace', '--augment', augment, '--sash', a.sash, '--work', out, *docs]
        else:
            cmd = [sys.executable, tests / 'execute.py', '--augment', augment, '--sash', a.sash, '--src', a.src, '--work', out, *docs]
        # Known exceptions are allowed, so red means this reversion was caught.
        if harness != 'cli':
            cmd[2:2] = ['--allow', tests / 'known-exceptions.list']
        run = subprocess.run([str(c) for c in cmd], capture_output=True, text=True)
        # Red only counts when the harness ran and reported a summary.
        summaries = [line for line in run.stdout.splitlines() if line.startswith('{')]
        ran = bool(summaries)
        summary = summaries[-1] if ran else run.stderr[-300:]
        red = ran and run.returncode == 1
        outcome[name] = {'harness': harness, 'red': red, 'summary': summary}
        print(f'{name:15} {harness:9} {"RED (control works)" if red else "GREEN (control FAILED)"}  {summary}')
    (a.work / 'controls.json').write_text(json.dumps(outcome, indent=1))
    return 0 if all(o['red'] for o in outcome.values()) else 1

if __name__ == '__main__':
    sys.exit(main())
