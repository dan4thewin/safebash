#!/usr/bin/env python3
"""Opt-in controls of the actual QEMU spec bridge, outside measured spec history."""

import datetime
import importlib.util
import json
import os
from pathlib import Path
import re
import shutil
import signal
import stat
import struct
import subprocess
import sys
import tempfile
import time


ROOT = Path(__file__).resolve().parent.parent
CASES = {
    "transport": None,
    "wrong-isa": "wrong ELF target/type",
    "compiler-crash": "crashed with status -15",
    "cancel": "compiler request cancelled",
    "server-timeout": "compiler request timed out",
    "client-timeout": "unacknowledged=",
    "malformed-request": "unknown compiler request protocol",
    "malformed-response": "malformed guest spec result",
    "malformed-status": "unacknowledged=",
    "closed-output": "unacknowledged=",
    "missing-tool": "missing guest tools: sash-spec-missing-control",
    "file-timeout": "TimeoutExpired",
    "omitted-check": "0/1 distinct checks",
    "omitted-cohort": "spec cohort completion mismatch",
    "failed-program": "spec driver exited 1",
}
OUT1, OUT2 = b"O1\0\xff\n", b"O2\n"
ERR1, ERR2 = b"E1\0\xfe\n", b"E2\n"


def adapter():
    spec = importlib.util.spec_from_file_location("qemu_spec", ROOT / "contrib/qemu-spec.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def client_status_controls(root):
    root.mkdir()
    bridge = root / "bridge"
    bridge.mkdir()
    ready = bridge / "ready"
    ready.touch()
    client = root / "sash"
    execute([
        "cc", "-std=c11", "-Wall", "-Wextra", "-Werror", "-O2",
        "-DSASH_SPEC_BRIDGE=" + json.dumps(str(bridge)),
        str(ROOT / "contrib/qemu-spec-client.c"), "-o", str(client),
    ])
    for frame, expected in (
        (b"0\n", 0), (b"255\n", 255),
        (b"0\n\0junk", None), (b"0\n" + b"\0" * 32, None),
        (b"256\n", None), (b"0\nx", None), (b"", None), (b"0", None),
    ):
        offset = ready.stat().st_size
        child = subprocess.Popen([str(client), "--help"], cwd=root,
                                 env={"PATH": os.defpath}, stdin=subprocess.DEVNULL,
                                 stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        try:
            deadline = time.monotonic() + 10
            while ready.stat().st_size == offset:
                if child.poll() is not None or time.monotonic() > deadline:
                    raise AssertionError("client did not publish its request")
                time.sleep(0.01)
            notice = ready.read_bytes()[offset:]
            assert re.fullmatch(rb"job\.[A-Za-z0-9]+\0", notice), notice
            job = bridge / notice[:-1].decode()
            (job / "stdout").touch()
            (job / "stderr").touch()
            (job / "pending-result").write_bytes(frame)
            (job / "pending-result").rename(job / "result")
            output, error = child.communicate(timeout=10)
            assert not output, (frame, output)
            if expected is None:
                assert child.returncode == 125 and b"invalid status" in error, (
                    frame, child.returncode, error)
                assert not (job / "done").exists(), frame
                assert (job / "cancel").read_bytes().startswith(b"!"), frame
            else:
                assert child.returncode == expected and not error, (
                    frame, child.returncode, error)
                assert (job / "done").exists() and not (job / "cancel").read_bytes(), frame
        finally:
            if child.poll() is None:
                child.kill()
                child.wait()
            child.stdout.close()
            child.stderr.close()


def host_controls():
    from unittest.mock import patch

    module = adapter()
    script = ROOT / "contrib/qemu-spec.py"
    with tempfile.TemporaryDirectory(prefix="sash-qemu-controls-") as directory:
        root = Path(directory)
        run = root / "run"
        run.mkdir()
        ordinary = root / "spec.db"
        ordinary.write_bytes(b"ordinary history sentinel\n")

        def refuses(path, message):
            with patch.dict(os.environ, {"SPEC_DB": str(path)}):
                try:
                    _, lock = module.history(run)
                except (OSError, ValueError) as error:
                    assert message in str(error), str(error)
                else:
                    lock.close()
                    raise AssertionError(f"history accepted {path}")

        with patch.object(module, "ROOT", root):
            refuses(ordinary, "cannot use ordinary spec.db")
            alias = root / "ordinary-alias.db"
            alias.symlink_to(ordinary)
            refuses(alias, "cannot use ordinary spec.db")
            hardlink = root / "ordinary-hardlink.db"
            os.link(ordinary, hardlink)
            refuses(hardlink, "cannot use ordinary spec.db")
            database = root / "isolated/spec.db"
            with patch.dict(os.environ, {"SPEC_DB": str(database)}):
                db, lock = module.history(run)
                try:
                    assert db == database
                    context = json.loads(db.with_suffix(".db.context.json").read_text())
                    assert context["host"] == f"linux-{os.uname().machine}"
                    assert context["target"] == "linux-aarch64"
                    refuses(db, "already in use")
                finally:
                    lock.close()
                db.write_bytes(b"isolated history sentinel\n")
                _, lock = module.history(run)
                lock.close()
                context["target"] = "linux-x86_64"
                db.with_suffix(".db.context.json").write_text(json.dumps(context))
                refuses(db, "different execution context")
                assert db.read_bytes() == b"isolated history sentinel\n"
            unlabeled = root / "unlabeled.db"
            unlabeled.touch()
            refuses(unlabeled, "missing its context")
            assert ordinary.read_bytes() == b"ordinary history sentinel\n"

        control = run / "shared/control"
        control.mkdir(parents=True)
        (control / "plan.json").write_text("{}\n")
        result = subprocess.run(
            [sys.executable, "-B", str(script), "native", "trace.sh"],
            env=dict(os.environ, SASH_QEMU_RUN=str(run)),
            capture_output=True, timeout=10)
        assert result.returncode == 125, result
        assert b"unexpected controller error" in result.stderr and b"KeyError" in result.stderr
        client_status_controls(root / "client-status")
    print("QEMU bridge history, exception and client-status controls passed", flush=True)


def execute(args, **kwargs):
    result = subprocess.run(args, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                            timeout=150, **kwargs)
    assert result.returncode == 0, (args, result.returncode, result.stdout, result.stderr)
    return result


def check(ok, label):
    mode = os.environ["SASH_MODE"]
    check.count += 1
    now = datetime.datetime.now(datetime.timezone.utc).isoformat()
    with Path(os.environ["SPEC_TSV"]).open("a") as stream:
        status = "passing" if ok else "failing"
        stream.write(f"{mode}:bridgecontrol.{check.count}\t{status}\t{now}\n")
    print(f"{'ok' if ok else 'not ok'} {check.count}: {label}", flush=True)
    if not ok:
        raise AssertionError(label)


check.count = 0


def compile_program(work, source, output, **kwargs):
    if os.environ["SASH_MODE"] == "native":
        execute(["sash", "-c", source, "-o", str(output)], **kwargs)
    else:
        text = output.with_name(output.name + ".c")
        with text.open("wb") as stream:
            subprocess.run(["sash", "--emit-c", "-c", source], stdout=stream,
                           check=True, timeout=150, **kwargs)
        runtime = work / "repo/sash-rt/target/release/libsash_rt.a"
        execute(["gcc", "-nostartfiles", "-static", "-fno-stack-protector",
                 "-o", str(output), str(text), str(runtime)], **kwargs)
    assert struct.unpack_from("<H", output.read_bytes(), 18)[0] == 183
    return execute([str(output)])


def transport(work):
    help_text = (work / "control/help").read_bytes()
    output, error = OUT1 + OUT2 + help_text, ERR1 + ERR2
    merged = OUT1 + ERR1 + OUT2 + ERR2 + help_text
    result = execute(["sash", "--help"])
    check(result.stdout == output and result.stderr == error, "separate binary output")
    result = subprocess.run(["sash", "--help"], stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, check=True, timeout=150)
    check(result.stdout == merged, "combined pipe preserves write order")
    path = Path.cwd() / "regular output"
    with path.open("wb") as stream:
        subprocess.run(["sash", "--help"], stdout=stream, stderr=subprocess.STDOUT,
                       check=True, timeout=150)
    check(path.read_bytes() == merged, "shared regular open description")
    with path.open("wb") as stdout, path.open("r+b") as stderr:
        subprocess.run(["sash", "--help"], stdout=stdout, stderr=stderr,
                       check=True, timeout=150)
        offsets = stdout.tell(), stderr.tell()
    check(path.read_bytes() == error + output[len(error):]
          and offsets == (len(output), len(error)), "separate regular open descriptions")
    read_fd, write_fd = os.pipe()
    try:
        os.write(write_fd, b"retained stdin\n")
        os.close(write_fd)
        execute(["sash", "--help"], stdin=read_fd)
        check(os.read(read_fd, 32) == b"retained stdin\n", "compiler does not consume stdin")
    finally:
        os.close(read_fd)
    source = b'echo "conversion input"\n'
    expected = (work / "control/converted").read_bytes()
    check(execute(["sash-convert"], input=source).stdout == expected, "converter stdin")
    bash_file = Path("input with spaces\nand newline.bash")
    bash_file.write_bytes(source)
    read_fd, write_fd = os.pipe()
    try:
        os.write(write_fd, b"not converter input\n")
        os.close(write_fd)
        result = execute(["sash-convert", str(bash_file)], stdin=read_fd)
        check(result.stdout == expected and os.read(read_fd, 32) == b"not converter input\n",
              "converter filename does not consume inherited stdin")
    finally:
        os.close(read_fd)
    check(compile_program(work, "", Path.cwd() / "empty source").stdout == b"",
          "empty argument and executable source")
    source = 'echo $\'A\\x00B\' "line 1\n\u03bb"\n'
    result = compile_program(work, source, Path.cwd() / "output with spaces\nand newline")
    check(result.stdout == b"A\0B line 1\n" + "\u03bb\n".encode() and not result.stderr,
          "newline arguments, binary bytes, UTF-8 and target execution")
    check(compile_program(work, "echo /tmp", Path.cwd() / "literal").stdout == b"/tmp\n",
          "inline source path is not rewritten")
    path = Path.cwd() / "private executable"
    compile_program(work, "echo private", path, umask=0o077)
    check(stat.S_IMODE(path.stat().st_mode) == 0o700, "compiler umask crosses the bridge")
    result = subprocess.run(["sash", "-c", "if {"], capture_output=True, timeout=150)
    check(result.returncode == 1 and b"error [" in result.stderr
          and b"spec bridge:" not in result.stderr, "ordinary compiler failure is not infrastructure")
    for flag in ("--emit-source", "--annotate", "--nolint"):
        result = subprocess.run(["sash", flag, "-c", "echo hello"],
                               capture_output=True, timeout=150)
        check(result.returncode == 1 and not result.stdout
             and f"'{flag}' is not a valid flag".encode() in result.stderr
             and b"use sash-convert for source transformations" in result.stderr,
             f"compiler owns the {flag} refusal")
    config = Path("empty config")
    config.touch()
    expand = work / "repo/target/release/sash-expand"
    check(struct.unpack_from("<H", expand.read_bytes(), 18)[0] == 183
          and execute([str(expand), str(config)]).stdout == b"", "actual ARM sash-expand")
    program = Path.cwd() / "duplication"
    compile_program(work, 'str text=$(/bin/echo captured)\necho "${text:!}"', program)
    trace = Path.cwd() / "duplication-ok.trace"
    args = ["strace", "-f", "-qq", "-e", "trace=execve,dup2,dup3"]
    result = execute([*args, "-o", str(trace), str(program)])
    text = trace.read_text()
    check(result.stdout == b"captured\n" and not result.stderr
          and text.count("dup3(") == 1 and "dup2(" not in text,
          "actual ARM stdout duplication uses dup3")
    trace = Path.cwd() / "duplication-fail.trace"
    result = subprocess.run([*args, "-o", str(trace),
                             "-e", "inject=dup3:error=EIO:when=1", str(program)],
                           capture_output=True, timeout=150)
    text = trace.read_text()
    check(result.returncode == 1 and not result.stdout and b": dup2: " in result.stderr
          and re.search(r"dup3\(.*EIO.*INJECTED", text) is not None
          and re.search(r'execve\("/(?:bin|usr/bin)/', text) is None,
          "ARM duplication injection prevents external execution")
    Path("entries").mkdir()
    Path("entries/a").touch()
    program = Path.cwd() / "directory-open"
    compile_program(work, 'array a=(old)\n'
                    'if glob a "entries/*" { echo "$(len a)" } else { echo "$(join a)" }',
                    program)
    args = ["strace", "-qq", "-e", "trace=open,openat,getdents64,close"]
    trace = Path.cwd() / "open-ok.trace"
    result = execute([*args, "-o", str(trace), str(program)])
    text = trace.read_text()
    check(result.stdout == b"2\n" and not result.stderr
          and text.count("openat(") == 1 and "open(" not in text,
          "actual ARM directory open uses openat")
    trace = Path.cwd() / "open-fail.trace"
    result = execute([*args, "-o", str(trace),
                      "-e", "inject=openat:error=EACCES:when=1", str(program)])
    text = trace.read_text()
    check(result.stdout == b"old\n" and not result.stderr
          and re.search(r'openat\(.*"entries".*EACCES.*INJECTED', text) is not None
          and "getdents64(" not in text,
          "ARM directory-open injection prevents enumeration")


def guest_case(case):
    work = Path(os.environ["SASH_QEMU_WORK"])
    cwd = Path("/tmp") / f"bridge-control-{os.environ['SASH_MODE']}"
    cwd.mkdir()
    os.chdir(cwd)
    Path(os.environ["SPEC_TSV"]).touch()
    if case == "transport":
        transport(work)
        return
    if case == "omitted-check":
        return
    if case == "file-timeout":
        time.sleep(60)
        raise AssertionError("file deadline did not fire")
    if case == "failed-program":
        execute(["sash", "-c", "exit 7", "-o", "failure"])
        result = subprocess.run(["./failure"], capture_output=True, timeout=10)
        check(result.returncode == 0, "deliberately wrong runtime status")
    elif case == "malformed-request":
        job = work / "bridge/job.bad000"
        job.mkdir()
        (job / "stdin").touch()
        (job / "cancel").touch()
        (job / "request").write_bytes(b"not-the-protocol\0")
        with (work / "bridge/ready").open("ab") as stream:
            stream.write(b"job.bad000\0")
        deadline = time.monotonic() + 15
        while not (job / "result").exists():
            if time.monotonic() > deadline:
                raise AssertionError("no malformed-request response")
            time.sleep(0.01)
        (job / "done").touch()
    elif case == "closed-output":
        subprocess.run(["bash", "-c", "exec sash --help 1>&-"],
                       capture_output=True, timeout=150)
    elif case == "malformed-status":
        result = subprocess.run(["sash", "-c", "echo bridge-status", "-o", "fault"],
                                capture_output=True, timeout=150)
        (work / "control/client-status.json").write_text(json.dumps({
            "status": result.returncode, "stderr": result.stderr.decode(),
        }) + "\n")
        assert result.returncode == 125 and b"invalid status" in result.stderr, result
    elif case == "client-timeout":
        child = subprocess.Popen(["sash-convert"], stdin=subprocess.PIPE,
                                 stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        try:
            child.wait(timeout=135)
            error = child.stderr.read()
            assert child.returncode == 128 + signal.SIGALRM and b"request timed out" in error
        finally:
            child.stdin.close()
            child.stdout.close()
            child.stderr.close()
            if child.poll() is None:
                child.kill()
                child.wait()
    elif case == "cancel":
        child = subprocess.Popen(["sash", "-c", "echo bridge-cancel", "-o", "cancelled"],
                                 stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        try:
            deadline = time.monotonic() + 15
            while not (work / "control/helper-started").exists():
                if time.monotonic() > deadline:
                    raise AssertionError("compiler helper did not start")
                time.sleep(0.01)
            child.terminate()
            assert child.wait(timeout=10) == 128 + signal.SIGTERM
        finally:
            if child.poll() is None:
                child.kill()
                child.wait()
    elif case not in ("malformed-response", "missing-tool", "omitted-cohort"):
        subprocess.run(["sash", "-c", f"echo bridge-{case}", "-o", "fault"],
                       capture_output=True, timeout=150)
    # Completed, passing assertions cannot excuse an infrastructure failure.
    check(True, f"negative-spec masking control: {case}")


def control_case(case, profile):
    module = adapter()
    original_stage = module.stage

    def stage(config, run):
        result = original_stage(config, run)
        work = result[0]
        control = work / "control"
        (run / "control-kind.json").write_text(json.dumps({
            "synthetic": case, "check_sha256": module.digest(Path(__file__)),
        }) + "\n")
        shutil.copy2(__file__, control / "check.py")
        filename = "harness.sh" if case == "transport" else "trace.sh"
        (work / "repo/spec" / filename).write_text(
            f'plan={20 if case == "transport" else 1}\n'
            f'python3 "$SASH_QEMU_WORK/control/check.py" --guest {case}\n')
        for name in ("help", "converted"):
            shutil.copy2(profile.parent / name, control / name)
        plan = json.loads((control / "plan.json").read_text())
        if case == "missing-tool":
            plan["tools"].append("sash-spec-missing-control")
        if case == "file-timeout":
            plan["timeout"] = 0.5
        (control / "plan.json").write_text(json.dumps(plan) + "\n")
        if case == "malformed-response":
            guest = work / "repo/contrib/qemu-spec-guest.py"
            text = guest.read_text()
            old = 'publish(job / "result.json", {"status": result.returncode})'
            assert text.count(old) == 1
            guest.write_text(text.replace(old, 'publish(job / "result.json", {"status": "0"})'))
        return result

    module.stage = stage
    if case == "malformed-status":
        original_publish = module.publish

        def publish(path, text):
            if path.name == "result":
                text = "0\n\0junk"
            original_publish(path, text)

        module.publish = publish
    if case == "omitted-cohort":
        original_step = module.Bridge.step

        def step(bridge, guest):
            original_step(bridge, guest)
            path = bridge.run / "cohorts.jsonl"
            if path.exists():
                path.write_text("")

        module.Bridge.step = step
    if case == "server-timeout":
        module.COMPILE_TIMEOUT = 0.25
    module.subreaper()
    signal.signal(signal.SIGTERM, module.interrupt)
    signal.signal(signal.SIGINT, module.interrupt)
    status = 125
    try:
        status = module.sweep(profile, ["harness.sh" if case == "transport" else "trace.sh"])
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        print(f"QEMU control: {error}", file=sys.stderr)
    finally:
        if module.reap_children():
            print("QEMU control: terminated orphaned helpers", file=sys.stderr)
            status = 125
    return status


def controls(profile, selected):
    module = adapter()
    config = module.load_config(profile)
    parent = ROOT / "target/qemu-spec"
    parent.mkdir(parents=True, exist_ok=True)
    root = Path(tempfile.mkdtemp(prefix="controls-", dir=parent))
    print(f"QEMU bridge control evidence: {root}", flush=True)
    (root / "help").write_bytes(execute([config["compiler"], "--help"]).stdout)
    (root / "converted").write_bytes(execute(
        [config["converter"]], input=b'echo "conversion input"\n').stdout)
    wrong = root / "wrong-isa"
    execute([config["compiler"], "-c", "exit 0", "-o", str(wrong)])
    module.elf(wrong, 62)
    wrapper = root / "sash-control"
    wrapper.write_text(
        f"#!{sys.executable}\n"
        "import json, os, pathlib, shutil, signal, subprocess, sys, time\n"
        "args = sys.argv[1:]\n"
        f"root = pathlib.Path({str(root)!r})\n"
        "with (root / 'arguments.jsonl').open('a') as log:\n"
        "    log.write(json.dumps(args) + '\\n')\n"
        "source = args[args.index('-c') + 1] if '-c' in args else None\n"
        "if source == 'echo bridge-wrong-isa':\n"
        "    shutil.copy2(root / 'wrong-isa', args[args.index('-o') + 1])\n"
        "    sys.exit(0)\n"
        "if source == 'echo bridge-compiler-crash':\n"
        "    os.kill(os.getpid(), signal.SIGTERM)\n"
        "if source in ('echo bridge-cancel', 'echo bridge-server-timeout'):\n"
        "    helper = subprocess.Popen([sys.executable, '-c', 'import time; time.sleep(180)'],\n"
        "        stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,\n"
        "        start_new_session=True)\n"
        "    with (root / 'helpers').open('a') as log:\n"
        "        log.write(str(helper.pid) + '\\n')\n"
        "    (pathlib.Path(os.environ['TMPDIR']).parent / 'control/helper-started').touch()\n"
        "    time.sleep(180)\n"
        "if '--help' in args:\n"
        f"    os.write(1, {OUT1!r}); os.write(2, {ERR1!r})\n"
        f"    os.write(1, {OUT2!r}); os.write(2, {ERR2!r})\n"
        f"os.execv({config['compiler']!r}, [{config['compiler']!r}, *args])\n")
    wrapper.chmod(0o700)
    config["compiler"] = str(wrapper)
    selected_profile = root / "profile.json"
    selected_profile.write_text(json.dumps(config, indent=2) + "\n")
    module.subreaper()
    for case in selected:
        with (root / f"{case}.log").open("wb") as log:
            try:
                result = subprocess.run(
                    [sys.executable, "-B", __file__, "--case", case, str(selected_profile)],
                    stdout=log, stderr=subprocess.STDOUT, timeout=240)
            finally:
                leftovers = module.reap_children()
        text = (root / f"{case}.log").read_text()
        match = re.search(r"^QEMU spec evidence: (.+)$", text, re.M)
        assert match is not None, text
        run = Path(match[1])
        evidence = text
        for name in ("guest.log", "bridge-errors.jsonl"):
            if (run / name).exists():
                evidence += (run / name).read_text()
        expected = CASES[case]
        accepted = run / "result.jsonl"
        assert not leftovers, (case, leftovers)
        if expected is None:
            assert result.returncode == 0 and accepted.exists(), evidence
            assert json.loads(accepted.read_text())["status"] == 0
            assert json.loads((run / "shared/control/stopped.json").read_text()) == {"status": 0}
        else:
            assert result.returncode == 125 and not accepted.exists() and expected in evidence, evidence
        if (root / "helpers").exists():
            for pid in (root / "helpers").read_text().splitlines():
                assert not Path(f"/proc/{pid}").exists(), f"owned helper {pid} survived"
        module.record(root / "results.jsonl", {
            "case": case, "status": result.returncode, "expected": expected, "run": str(run),
        })
        print(f"QEMU bridge control: {case} passed", flush=True)


if __name__ == "__main__":
    if sys.argv[1:] == ["--host"]:
        host_controls()
    elif sys.argv[1:2] == ["--guest"]:
        guest_case(sys.argv[2])
    elif sys.argv[1:2] == ["--case"]:
        sys.exit(control_case(sys.argv[2], Path(sys.argv[3])))
    else:
        if len(sys.argv) < 2 or any(case not in CASES for case in sys.argv[2:]):
            sys.exit("usage: qemu-spec-check.py CONFIG.json [CASE ...]")
        controls(Path(sys.argv[1]), sys.argv[2:] or CASES)
