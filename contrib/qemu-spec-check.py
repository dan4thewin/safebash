#!/usr/bin/env python3
"""Opt-in controls of the actual QEMU spec bridge, outside measured spec history."""

import datetime
import hashlib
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
    "malformed-report": "malformed compiler bridge completion",
    "resident-input": "guest-resident compiler inputs do not match the selected artifacts",
    "resident-trace-input": "guest-resident compiler inputs do not match the selected artifacts",
    "resident-target-trace-input": "guest-resident compiler inputs do not match the selected artifacts",
    "runtime-defaults": None,
    "closed-output": "unacknowledged=",
    "missing-tool": "tools: sash-spec-missing-control",
    "missing-compiler-tool": "tools: sash-spec-missing-compiler-control",
    "file-timeout": "Command '['bash', 'trace.sh']' timed out after 0.5 seconds",
    "omitted-check": "0/1 distinct checks",
    "omitted-cohort": "spec cohort completion mismatch",
    "failed-program": "spec driver exited 1",
}
OUT1, OUT2 = b"O1\0\xff\n", b"O2\n"
ERR1, ERR2 = b"E1\0\xfe\n", b"E2\n"
TARGETS = {"x86_64": (62, "dup2", "open"), "aarch64": (183, "dup3", "openat")}
RESIDENT_INPUTS = {
    "resident-input": ("compiler_runtime", "compiler/sash-rt/target/release"),
    "resident-trace-input": ("compiler_trace_runtime", "compiler/sash-rt/target/trace/release"),
    "resident-target-trace-input": ("trace_runtime", "repo/sash-rt/target/trace/release"),
}


def adapter(path=None):
    spec = importlib.util.spec_from_file_location("qemu_spec", path or ROOT / "contrib/qemu-spec.py")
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


def trace_runtime_arguments(module, work):
    runtime = work / "repo/sash-rt/target/release/libsash_rt.a"
    trace = work / "repo/sash-rt/target/trace/release/libsash_rt.a"
    for target in TARGETS:
        for flags, output, selected in (
            ([], "out", runtime),
            (["--trace"], "out", trace),
            ([], "--trace", runtime),
        ):
            arguments, _, _ = module.sash_arguments(
                [*flags, "-c", ":", "-o", output], work, work, None, runtime, "ld", target)
            assert f"--runtime-lib={selected}" in arguments, (target, arguments, selected)


def sash_operand_arguments(module, work):
    """Journal 737: the bridge names a native binary by sash's rule, takes an
    operand before `--extract` as its section, and refuses `-` and `--` by
    name, since the client forwards no standard input for them."""
    cwd = work / "operands"
    cwd.mkdir()

    def sash(argv):
        return module.sash_arguments(argv, cwd, work, None, work / "runtime.a", "ld", "x86_64")

    def convert(argv):
        return module.converter_arguments(argv, cwd, work, "x86_64")

    for name, binary in (
        ("p.sh", "p"), ("p.bash", "p"), ("p", "p.out"), (".sh", ".sh.out"),
        ("..sh", "..sh.out"), ("...sh", "...sh.out"), (".bash", ".bash.out"),
    ):
        (cwd / name).write_text(":\n")
        _, output, mode = sash([name])
        assert (output, mode) == (cwd / binary, "native"), (name, output, mode)
    (cwd / "image").write_bytes(b"")
    for argv in (["source", "--extract", "image"], ["--extract", "image", "ir"]):
        assert sash(argv) == (argv, None, "extract"), (argv, sash(argv))
    for parse, argv in (
        (sash, ["-"]), (sash, ["--extract", "-", "source"]), (sash, ["--", "p.sh"]),
        (convert, ["-"]), (convert, ["--", "p.sh"]),
    ):
        try:
            parse(argv)
        except ValueError as error:
            assert "is not transported through the bridge" in str(error), (argv, str(error))
        else:
            raise AssertionError(f"bridge transported {argv}")


def trace_runtime_artifacts(module, root):
    from unittest.mock import patch

    root.mkdir()
    repo = root / "repo"
    (repo / "spec").mkdir(parents=True)
    paths = ["spec/common.sh", "spec/trace.sh", *(f"spec/{name}" for name in module.HOST_FILES)]
    for name in paths:
        (repo / name).write_text("plan=1\n")
    (repo / "contrib").mkdir()
    shutil.copy2(ROOT / "contrib/qemu-spec-init.sh", repo / "contrib/qemu-spec-init.sh")
    config = {}
    for key in ("compiler", "converter", "expand", "runtime", "trace_runtime",
                "compiler_runtime", "compiler_trace_runtime", "kernel", "initrd", "modules", "qemu"):
        path = root / key
        path.write_text(key + "\n")
        path.chmod(0o700)
        config[key] = str(path)
    image = root / "image"
    (image / "bin").mkdir(parents=True)
    for name in ("cc", "ld"):
        (image / "bin" / name).write_text(name + "\n")
        (image / "bin" / name).chmod(0o700)
    config.update(
        compiler_location="guest", compiler_machine="aarch64", target="aarch64",
        compiler_root="/compiler-build", guest_root=str(image), target_root=str(image),
        cc="/bin/cc", linker="/bin/ld", host_path=module.SYSTEM_PATH,
        target_path=module.SYSTEM_PATH, spec_timeout=10, spec_compile_timeout=10,
        expected_skips=[])
    run = root / "run"; run.mkdir()
    with patch.object(module, "ROOT", repo), \
            patch.object(module.subprocess, "check_output", return_value="\0".join(paths).encode()), \
            patch.object(module, "elf"):
        work, _, runtime, _, _ = module.stage(config, run)
        assert runtime == work / "repo/sash-rt/target/release/libsash_rt.a"
        identities = module.compiler_inputs(work)
        manifest = module.snapshot(config)["artifacts"]
        for location, prefix in (("repo", ""), ("compiler", "compiler_")):
            for key, variant in (("runtime", "release"), ("trace_runtime", "trace/release")):
                name = f"{location}/sash-rt/target/{variant}/libsash_rt.a"
                data = (prefix + key + "\n").encode()
                assert (work / name).is_file(), f"runtime archive was not staged: {name}"
                assert (work / name).read_bytes() == data, name
                expected = hashlib.sha256(data).hexdigest()
                assert identities.get(name) == expected, f"resident identity omitted {name}"
                assert manifest.get(prefix + key, {}).get("sha256") == expected, (
                    f"input provenance omitted {prefix + key}")
    profile = root / "profile.json"
    for key in ("trace_runtime", "compiler_trace_runtime"):
        for value in (None, str(root / "absent")):
            profile.write_text(json.dumps(dict(config, **{key: value})))
            with patch.object(module.shutil, "which", return_value=sys.executable):
                try:
                    module.load_config(profile)
                except ValueError as error:
                    assert key in str(error), str(error)
                else:
                    raise AssertionError(f"accepted absent {key}: {value!r}")


def host_controls():
    from unittest.mock import patch

    module = adapter()
    config = {"compiler_machine": os.uname().machine, "target": "aarch64"}
    script = ROOT / "contrib/qemu-spec.py"
    with tempfile.TemporaryDirectory(prefix="sash-qemu-controls-", dir="/tmp") as directory:
        root = Path(directory)
        run = root / "run"
        run.mkdir()
        ordinary = root / "spec.db"
        ordinary.write_bytes(b"ordinary history sentinel\n")

        def refuses(path, message):
            with patch.dict(os.environ, {"SPEC_DB": str(path)}):
                try:
                    _, lock = module.history(run, config)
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
                db, lock = module.history(run, config)
                try:
                    assert db == database
                    context = json.loads(db.with_suffix(".db.context.json").read_text())
                    assert context["host"] == f"linux-{os.uname().machine}"
                    assert context["target"] == "linux-aarch64"
                    refuses(db, "already in use")
                finally:
                    lock.close()
                db.write_bytes(b"isolated history sentinel\n")
                _, lock = module.history(run, config)
                lock.close()
                context["target"] = "linux-x86_64"
                db.with_suffix(".db.context.json").write_text(json.dumps(context))
                refuses(db, "different execution context")
                assert db.read_bytes() == b"isolated history sentinel\n"
            unlabeled = root / "unlabeled.db"
            unlabeled.touch()
            refuses(unlabeled, "missing its context")
            assert ordinary.read_bytes() == b"ordinary history sentinel\n"
            for target in ("aarch64", "x86_64"):
                selected = {"compiler_machine": "aarch64", "target": target}
                path = root / f"arm-{target}/spec.db"
                with patch.dict(os.environ, {"SPEC_DB": str(path)}):
                    db, lock = module.history(run, selected)
                    try:
                        context = json.loads(db.with_suffix(".db.context.json").read_text())
                        assert context["host"] == "linux-aarch64"
                        assert context["target"] == f"linux-{target}"
                    finally:
                        lock.close()

        control = run / "shared/control"
        control.mkdir(parents=True)
        work = control.parent
        (work / "tmp").mkdir()
        selected_tools = root / "selected tools"
        selected_tools.mkdir()
        release = work / "repo/target/release"
        release.mkdir(parents=True)
        for path, text in (
            (selected_tools / "sash", "wrong compiler"),
            (selected_tools / "spec-path-probe", "selected runtime tool"),
            (release / "sash", "staged compiler bridge"),
        ):
            path.write_text(f"#!/bin/sh\nprintf '%s\\n' '{text}'\n")
            path.chmod(0o700)
        specs = work / "repo/spec"
        specs.mkdir()
        (specs / "path-control.sh").write_text("sash\nspec-path-probe\n")
        plan = {
            "compiler_location": "guest", "target": os.uname().machine,
            "target_path": str(selected_tools) + os.pathsep + module.SYSTEM_PATH,
            "spec_timeout": 1, "spec_compile_timeout": 1, "timeout": 10,
        }
        output = control / "selected-path.out"
        with output.open("wb") as stream:
            assert module.run_spec(
                plan, "path-control.sh", "native", work / "path.tsv", work, stream) == 0
        assert output.read_bytes() == b"staged compiler bridge\nselected runtime tool\n"
        profile = {
            key: sys.executable for key in
            ("compiler", "converter", "expand", "runtime", "trace_runtime",
             "kernel", "initrd", "modules", "cc", "linker")
        }
        profile.update(guest_root=str(root), expected_skips=[])
        profile_path = root / "path-profile.json"
        for target_path in ("relative:/bin", "/bin:", ["/bin"]):
            profile_path.write_text(json.dumps(dict(profile, target_path=target_path)))
            with patch.object(module.shutil, "which", return_value=sys.executable):
                try:
                    module.load_config(profile_path)
                except ValueError as error:
                    assert "target_path" in str(error), str(error)
                else:
                    raise AssertionError(f"accepted invalid target_path: {target_path!r}")
        outside = root / "outside-output"
        translated = work / "tmp" / outside.relative_to("/tmp")
        translated.parent.mkdir(parents=True)
        translated.write_text("not the controller's file\n")
        arguments = ["-c", ":", "-o", str(outside)]
        try:
            module.sash_arguments(arguments, work, work, None, work / "runtime.a", "ld", "x86_64")
        except ValueError as error:
            assert "path outside shared scratch" in str(error), str(error)
        else:
            raise AssertionError("reverse bridge redirected a controller /tmp path into scratch")
        _, output, _ = module.sash_arguments(
            arguments, work, work, None, work / "runtime.a", "ld", "aarch64")
        assert output == translated
        trace_runtime_arguments(module, work)
        sash_operand_arguments(module, work)
        trace_runtime_artifacts(module, root / "trace-artifacts")
        target_root = root / "target-root"
        target_root.mkdir()
        command_root = module.stage_command_root(
            {"target": "x86_64", "compiler_location": "guest", "target_root": str(target_root)},
            run, work)
        assert not (command_root / outside.relative_to("/")).exists()
        assert (command_root / translated.relative_to("/")).read_text() == translated.read_text()
        (control / "plan.json").write_text("{}\n")
        result = subprocess.run(
            [sys.executable, "-B", str(script), "native", "trace.sh"],
            env=dict(os.environ, SASH_QEMU_RUN=str(run)),
            capture_output=True, timeout=10)
        assert result.returncode == 125, result
        assert b"unexpected controller error" in result.stderr and b"KeyError" in result.stderr
        job = run / "shared/bridge/job.abcdef"
        job.mkdir(parents=True)
        (job / "done").touch()
        (job / "cancel").touch()
        report = {"compiler_machine": "aarch64", "requests": 1,
                  "seen": [job.name], "faults": [], "pending": False}
        assert module.verify_bridge(run / "shared", report, "aarch64") == 1
        for invalid in (
            dict(report, compiler_machine="x86_64"),
            dict(report, seen=[job.name, "job.forged"], requests=2),
        ):
            try:
                module.verify_bridge(run / "shared", invalid, "aarch64")
            except ValueError:
                pass
            else:
                raise AssertionError("bridge accepted a wrong host or fabricated request")
        (job / "done").unlink()
        try:
            module.verify_bridge(run / "shared", report, "aarch64")
        except ValueError as error:
            assert "unacknowledged=" in str(error)
        else:
            raise AssertionError("bridge accepted an unacknowledged guest request")
        client_status_controls(root / "client-status")
    print("QEMU bridge history, pathname, trace-runtime, exception and client-status controls passed", flush=True)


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
    target = json.loads((work / "control/plan.json").read_text())["target"]
    assert struct.unpack_from("<H", output.read_bytes(), 18)[0] == TARGETS[target][0]
    return execute([str(output)])


def transport(work):
    target = json.loads((work / "control/plan.json").read_text())["target"]
    machine, dup, opendir = TARGETS[target]
    assert os.uname().machine == target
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
    old_mask = os.umask(0o077)
    try:
        compile_program(work, "echo private", path)
    finally:
        os.umask(old_mask)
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
    check(struct.unpack_from("<H", expand.read_bytes(), 18)[0] == machine
          and execute([str(expand), str(config)]).stdout == b"", f"actual {target} sash-expand")
    program = Path.cwd() / "duplication"
    compile_program(work, 'str text=$(/bin/echo captured)\necho "${text:!}"', program)
    trace = Path.cwd() / "duplication-ok.trace"
    args = ["strace", "-f", "-qq", "-e", "trace=execve,dup2,dup3"]
    result = execute([*args, "-o", str(trace), str(program)])
    text = trace.read_text()
    check(result.stdout == b"captured\n" and not result.stderr
          and text.count(dup + "(") == 1
          and ("dup2(" if dup == "dup3" else "dup3(") not in text,
          f"actual {target} stdout duplication uses {dup}")
    trace = Path.cwd() / "duplication-fail.trace"
    result = subprocess.run([*args, "-o", str(trace),
                             "-e", f"inject={dup}:error=EIO:when=1", str(program)],
                           capture_output=True, timeout=150)
    text = trace.read_text()
    check(result.returncode == 1 and not result.stdout and b": dup2: " in result.stderr
          and re.search(dup + r"\(.*EIO.*INJECTED", text) is not None
          and re.search(r'execve\("/(?:bin|usr/bin)/', text) is None,
          f"{target} duplication injection prevents external execution")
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
          and text.count(opendir + "(") == 1
          and ("open(" if opendir == "openat" else "openat(") not in text,
          f"actual {target} directory open uses {opendir}")
    trace = Path.cwd() / "open-fail.trace"
    result = execute([*args, "-o", str(trace),
                      "-e", f"inject={opendir}:error=EACCES:when=1", str(program)])
    text = trace.read_text()
    check(result.stdout == b"old\n" and not result.stderr
          and re.search(opendir + r'\(.*"entries".*EACCES.*INJECTED', text) is not None
          and "getdents64(" not in text,
          f"{target} directory-open injection prevents enumeration")


def runtime_defaults(work):
    module = adapter(work / "repo/contrib/qemu-spec.py")
    config = json.loads((work / "control/control-tools.json").read_text())
    assert os.uname().machine == config["compiler_machine"] == "aarch64"
    mounts = {}
    for line in Path("/proc/self/mountinfo").read_text().splitlines():
        fields, filesystem = line.split(" - ", 1)
        fields = fields.split()
        path = re.sub(r"\\([0-7]{3})", lambda match: chr(int(match[1], 8)), fields[4])
        mounts[path] = (fields[3], fields[5].split(","), filesystem.split()[0])
    resident = {}
    for root in ("compiler", "repo"):
        for directory in ("target/release", "target/trace/release"):
            relative = f"{root}/sash-rt/{directory}"
            mount = mounts[str(work / relative)]
            assert mount[0] == "/sash-spec-inputs/" + relative, (relative, mount)
            assert "ro" in mount[1] and mount[2] != "9p", (relative, mount)
            resident[relative] = mount
    results = []
    for traced in (False, True):
        name = "trace" if traced else "ordinary"
        program = Path.cwd() / name
        log = Path.cwd() / f"{name}.opens"
        sink = Path.cwd() / f"{name}.trace"
        source = ("NB default-runtime\n" if traced else "") + "echo default-runtime\n"
        command = [config["compiler"], *(["--trace"] if traced else []),
                   "-c", source, "-o", str(program)]
        execute(["strace", "-f", "-e", "trace=open,openat", "-o", str(log), *command])
        relative = "sash-rt/target/" + ("trace/" if traced else "") + "release/libsash_rt.a"
        opened = re.findall(r'(?:open|openat)\([^\n]*"([^"]*libsash_rt\.a)"[^=\n]*=\s*\d+',
                            log.read_text())
        assert opened and all(Path(path).resolve() == (work / "compiler" / relative).resolve()
                              for path in opened), (name, opened)
        module.elf(program, TARGETS["aarch64"][0])
        result = execute(["bash", "-c", 'exec 99>"$1"; exec "$2"', "_", str(sink), str(program)])
        assert result.stdout == b"default-runtime\n" and not result.stderr, result
        records = sink.read_text()
        if traced:
            assert " NB default-runtime\n" in records, "default trace runtime produced no NB record"
        else:
            assert not records, "ordinary default unexpectedly recorded a trace"
        results.append({"command": command, "opened": opened, "trace": records,
                        "runtime_sha256": module.digest(work / "compiler" / relative)})
    (work / "control/runtime-defaults.json").write_text(json.dumps({
        "resident": resident, "runs": results,
    }, indent=2) + "\n")
    check(True, "guest-local read-only runtimes and actual omitted-option runtime selection")


def guest_case(case):
    work = Path(os.environ["SASH_QEMU_WORK"])
    cwd = work / "tmp" / f"bridge-control-{os.environ['SASH_MODE']}"
    cwd.mkdir()
    os.chdir(cwd)
    Path(os.environ["SPEC_TSV"]).touch()
    if case == "transport":
        transport(work)
        return
    if case == "runtime-defaults":
        runtime_defaults(work)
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
            child.wait(timeout=255)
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
            deadline = time.monotonic() + 30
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
    elif case not in ("malformed-response", "malformed-report", "missing-tool",
                     "missing-compiler-tool", "omitted-cohort"):
        subprocess.run(["sash", "-c", f"echo bridge-{case}", "-o", "fault"],
                       capture_output=True, timeout=150)
    # Completed, passing assertions cannot excuse an infrastructure failure.
    check(True, f"negative-spec masking control: {case}")


def prepare_control(work):
    control = work / "control"
    config = json.loads((control / "control-tools.json").read_text())
    assert os.uname().machine == config["compiler_machine"]
    module = adapter(work / "repo/contrib/qemu-spec.py")
    (control / "help").write_bytes(execute([config["compiler"], "--help"]).stdout)
    (control / "converted").write_bytes(execute(
        [config["converter"]], input=b'echo "conversion input"\n').stdout)
    wrong = control / "wrong-isa"
    execute([config["compiler"], "-c", "exit 0", "-o", str(wrong)])
    machine = TARGETS[config["compiler_machine"]][0]
    module.elf(wrong, machine)
    changed = config["compiler_machine"] == config["target"]
    if changed:
        machine = 62 if machine == 183 else 183
        with wrong.open("r+b") as stream:
            stream.seek(18)
            stream.write(struct.pack("<H", machine))
    module.elf(wrong, machine)
    module.publish(control / "preparation.json", json.dumps({
        "machine": os.uname().machine, "wrong_artifact_machine": machine,
        "header_mutation": changed, "wrong_artifact_sha256": module.digest(wrong),
    }) + "\n")


def stage_control_compiler(work, plan):
    control = work / "control"
    (control / "control-tools.json").write_text(json.dumps(plan["server"]) + "\n")
    wrapper = control / "sash-control"
    wrapper.write_text(
        "#!/usr/bin/env python3\n"
        "import json, os, pathlib, shutil, signal, subprocess, sys, time\n"
        "args = sys.argv[1:]\n"
        "root = pathlib.Path(__file__).parent\n"
        "compiler = json.loads((root / 'control-tools.json').read_text())['compiler']\n"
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
        "    (root / 'helper-started').touch()\n"
        "    time.sleep(180)\n"
        "if '--help' in args:\n"
        f"    os.write(1, {OUT1!r}); os.write(2, {ERR1!r})\n"
        f"    os.write(1, {OUT2!r}); os.write(2, {ERR2!r})\n"
        "os.execv(compiler, [compiler, *args])\n")
    wrapper.chmod(0o700)
    plan["server"]["compiler"] = str(wrapper)


def replace_control(path, old, new):
    text = path.read_text()
    assert text.count(old) == 1, (path, old)
    path.write_text(text.replace(old, new))


def control_case(case, profile):
    module = adapter()
    original_stage = module.stage
    selected = ["harness.sh" if case == "transport" else "trace.sh"]
    config = module.load_config(profile)
    if case == "malformed-response" and module.file_context(config, selected[0])[0] != "guest":
        selected = ["cli.sh"]
    if case in RESIDENT_INPUTS:
        assert config["compiler_location"] == "guest"
        key, resident_path = RESIDENT_INPUTS[case]
        with Path(config[key]).open("rb") as stream:
            header = stream.read(68)
        assert header[:8] == b"!<arch>\n" and header[36:42] == b"0     ", header
        original_cpio = module.cpio

        def cpio(destination, entries):
            changed = []
            for name, mode, data in entries:
                if name == "sash-spec-init":
                    old = b'        mount --bind "/sash-spec-inputs/$path" "$work/$path"\n'
                    assert data.count(old) == 1
                    # Change only archive ownership metadata, leaving the linker inputs usable.
                    data = data.replace(old, (
                        f'        if [[ $path == {resident_path} ]]; then\n'.encode() +
                        b'            printf 1 | dd of="/sash-spec-inputs/$path/libsash_rt.a" '
                        b'bs=1 seek=36 count=1 conv=notrunc status=none\n'
                        b'        fi\n' + old))
                changed.append((name, mode, data))
            original_cpio(destination, changed)

        module.cpio = cpio

    def stage(config, run):
        result = original_stage(config, run)
        work = result[0]
        control = work / "control"
        (run / "control-kind.json").write_text(json.dumps({
            "synthetic": case, "check_sha256": module.digest(Path(__file__)),
        }) + "\n")
        shutil.copy2(__file__, control / "check.py")
        plan = json.loads((control / "plan.json").read_text())
        filename = selected[0]
        text = (
            f'plan={20 if case == "transport" else 1}\n'
            f'python3 -B "$SASH_QEMU_WORK/control/check.py" --guest {case}\n')
        (work / "repo/spec" / filename).write_text(text)
        if filename in module.HOST_FILES and plan["compiler_location"] == "guest":
            (work / "compiler/spec" / filename).write_text(text)
        stage_control_compiler(work, plan)
        if case == "missing-tool":
            plan["tools"].append("sash-spec-missing-control")
        if case == "missing-compiler-tool":
            plan["compiler_tools"].append("sash-spec-missing-compiler-control")
        if case == "file-timeout":
            plan["timeout"] = 0.5
        (control / "plan.json").write_text(json.dumps(plan) + "\n")
        guest = work / "repo/contrib/qemu-spec-guest.py"
        if plan["compiler_location"] == "guest":
            old = '        if plan["compiler_location"] == "guest":\n'
            replace_control(guest, old, (
                "        module.subprocess.run([module.sys.executable, '-B', "
                "str(control / 'check.py'), '--prepare'], check=True, timeout=150)\n" + old))
        else:
            prepare_control(work)
        if case == "malformed-response":
            replace_control(guest, 'publish(job / "result.json", {"status": result})',
                            'publish(job / "result.json", {"status": "0"})')
        if case == "malformed-status" and plan["compiler_location"] == "guest":
            replace_control(work / "repo/contrib/qemu-spec.py",
                            "def publish(path, text):\n",
                            'def publish(path, text):\n'
                            '    if path.name == "result":\n'
                            '        text = "0\\n\\0junk"\n')
        if case == "malformed-report" and plan["compiler_location"] == "guest":
            replace_control(guest,
                            'publish(control / "bridge-result.json", bridge.report())',
                            'publish(control / "bridge-result.json", {"requests": 0})')
        return result

    module.stage = stage
    if case == "malformed-status":
        original_publish = module.publish

        def publish(path, text):
            if path.name == "result":
                text = "0\n\0junk"
            original_publish(path, text)

        module.publish = publish
    if case == "malformed-report":
        module.Bridge.report = lambda _bridge: {"requests": 0}
    if case == "omitted-cohort":
        original_verify = module.verify_cohorts

        def verify(run, filenames):
            (run / "cohorts.jsonl").write_text("")
            original_verify(run, filenames)

        module.verify_cohorts = verify
    if case == "server-timeout":
        module.COMPILE_TIMEOUT = 30
    module.subreaper()
    signal.signal(signal.SIGTERM, module.interrupt)
    signal.signal(signal.SIGINT, module.interrupt)
    status = 125
    try:
        status = module.sweep(profile, selected)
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
    if not selected:
        selected = [case for case in CASES
                    if (case not in RESIDENT_INPUTS or config["compiler_location"] == "guest")
                    and (case != "runtime-defaults" or
                         (config["compiler_location"] == "guest" and config["target"] == "aarch64"))]
    if any(case in RESIDENT_INPUTS for case in selected) and config["compiler_location"] != "guest":
        raise ValueError("resident-input controls require a guest compiler")
    if "runtime-defaults" in selected and (config["compiler_location"] != "guest"
                                         or config["target"] != "aarch64"):
        raise ValueError("runtime-defaults requires an AArch64 guest compiler and target")
    parent = ROOT / "target/qemu-spec"
    parent.mkdir(parents=True, exist_ok=True)
    root = Path(tempfile.mkdtemp(prefix="controls-", dir=parent))
    print(f"QEMU bridge control evidence: {root}", flush=True)
    selected_profile = root / "profile.json"
    selected_profile.write_text(json.dumps(config, indent=2) + "\n")
    module.subreaper()
    for case in selected:
        with (root / f"{case}.log").open("wb") as log:
            try:
                result = subprocess.run(
                    [sys.executable, "-B", __file__, "--case", case, str(selected_profile)],
                    stdout=log, stderr=subprocess.STDOUT,
                    timeout={"transport": 900, "client-timeout": 600}.get(case, 420))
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
        helpers = run / "shared/control/helpers"
        if case in ("cancel", "server-timeout"):
            assert helpers.is_file(), f"{case}: compiler helper was never started"
        if helpers.exists():
            if config["compiler_location"] == "guest":
                cleanup = json.loads((run / "shared/control/owned-children.json").read_text())
                assert cleanup["machine"] == config["compiler_machine"] and not cleanup["surviving"]
                assert set(map(int, helpers.read_text().splitlines())) <= set(cleanup["terminated"])
            else:
                for pid in helpers.read_text().splitlines():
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
    elif sys.argv[1:] == ["--prepare"]:
        prepare_control(Path(os.environ["SASH_QEMU_WORK"]))
    else:
        if len(sys.argv) < 2 or any(case not in CASES for case in sys.argv[2:]):
            sys.exit("usage: qemu-spec-check.py CONFIG.json [CASE ...]")
        controls(Path(sys.argv[1]), sys.argv[2:])
