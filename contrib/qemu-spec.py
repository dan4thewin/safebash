#!/usr/bin/env python3
"""A serialized system-guest adapter for the existing spec runner.

Only compiler operations cross the bridge. It is deliberately not a remote
shell or a descriptor-transparent exec service: cli.sh runs on the compiler
host, where its default-tool, stdout, signal and resource-fault checks belong.
"""

import ctypes
from contextlib import nullcontext
import fcntl
import gzip
import hashlib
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
import traceback


ROOT = Path(__file__).resolve().parent.parent
HOST_FILES = {"cli.sh"}
NATIVE_ONLY = {"convert.sh", "trace.sh"}
FILE_TIMEOUT = 2400
COMPILE_TIMEOUT = 60
CC_FLAGS = {
    "-c", "-std=c11", "-Wall", "-nostartfiles", "-static",
    "-fno-stack-protector", "-lpthread",
}
SASH_FLAGS = {
    "--no-taint", "--no-taint-cst", "--no-taint-ssa", "--trace",
    "--emit-c", "--emit-ir", "--manifest", "-h", "--help",
    # compiler.sh must exercise the compiler's refusals, not bridge refusals.
    "--emit-source", "--annotate", "--nolint",
}


def publish(path, text):
    fd, name = tempfile.mkstemp(prefix=f".{path.name}.", dir=path.parent)
    pending = Path(name)
    try:
        with os.fdopen(fd, "w") as stream:
            stream.write(text)
        pending.replace(path)
    finally:
        pending.unlink(missing_ok=True)


def record(path, value):
    with path.open("a") as stream:
        stream.write(json.dumps(value, ensure_ascii=True) + "\n")


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def guest_path(path, work):
    if path == Path("/tmp") or Path("/tmp") in path.parents:
        return work / "tmp" / path.relative_to("/tmp")
    return path


def path_argument(value, work):
    path = guest_path(Path(value), work)
    return str(path) if path != Path(value) else value


def owned(path, work):
    path = guest_path(path, work)
    result = path.resolve()
    if result != work and work not in result.parents:
        raise ValueError(f"path outside shared scratch: {path}")
    return result


def regular(path, work):
    result = owned(path, work)
    if not stat.S_ISREG(result.stat().st_mode):
        raise ValueError(f"not a regular input file: {path}")
    return result


def elf(path, machine, executable=True):
    with path.open("rb") as stream:
        header = stream.read(64)
        if len(header) != 64 or header[:7] != b"\x7fELF\x02\x01\x01":
            raise ValueError(f"not a little-endian ELF64 artifact: {path}")
        kind, actual = struct.unpack_from("<HH", header, 16)
        if actual != machine or kind != (2 if executable else 1):
            raise ValueError(f"wrong ELF target/type: {path}: machine={actual}, type={kind}")
        if executable:
            entry, phoff = struct.unpack_from("<QQ", header, 24)
            phsize, count = struct.unpack_from("<HH", header, 54)
            size = os.fstat(stream.fileno()).st_size
            if not entry or phsize < 56 or phoff + phsize * count > size:
                raise ValueError(f"missing ELF entry/program headers: {path}")
            mapped = False
            for index in range(count):
                stream.seek(phoff + index * phsize)
                segment = stream.read(56)
                if len(segment) != 56 or struct.unpack_from("<I", segment)[0] in (2, 3):
                    raise ValueError(f"invalid or dynamic ELF artifact: {path}")
                segment_kind, flags, offset, address, _, filesz, memsz, _ = struct.unpack("<IIQQQQQQ", segment)
                if offset + filesz > size or memsz < filesz:
                    raise ValueError(f"invalid ELF segment: {path}")
                if segment_kind == 1 and flags & 1 and address <= entry < address + filesz:
                    mapped = True
            if not mapped:
                raise ValueError(f"ELF entry is not in a file-backed executable segment: {path}")
    return {"machine": actual, "type": kind}


def request_data(job, work):
    with regular(job / "request", work).open("rb") as stream:
        data = stream.read(8 * 1024 * 1024 + 1)
    if len(data) > 8 * 1024 * 1024 or not data.endswith(b"\0"):
        raise ValueError("invalid compiler request framing")
    fields = [os.fsdecode(value) for value in data[:-1].split(b"\0")]
    if len(fields) < 7 or fields[0] != "sash-spec-1":
        raise ValueError("unknown compiler request protocol")
    tool, cwd = fields[1:3]
    mask, merged, argc = map(int, fields[3:6])
    if not 0 <= mask <= 0o777 or merged not in (0, 1) or not 0 <= argc < len(fields) - 6:
        raise ValueError("invalid compiler request header")
    argv = fields[6:6 + argc]
    envc = int(fields[6 + argc])
    pairs = fields[7 + argc:]
    if envc != len(pairs) or any("=" not in value for value in pairs):
        raise ValueError("invalid compiler request environment")
    env = dict(value.split("=", 1) for value in pairs)
    return tool, owned(Path(cwd), work), mask, bool(merged), argv, env


def sash_arguments(argv, cwd, work, root, runtime, linker):
    argv = list(argv)
    mode, source, output = "native", None, None
    inline = False
    index = 0
    while index < len(argv):
        arg = argv[index]
        if arg in ("-c", "-o", "--extract"):
            index += 1
            if index == len(argv):
                raise ValueError(f"missing bridge operand after {arg}")
            value = argv[index]
            if arg == "-c":
                inline = True
            elif arg == "-o":
                argv[index] = path_argument(value, work)
                output = cwd / argv[index]
                owned(output, work)
            else:
                argv[index] = path_argument(value, work)
                regular(cwd / argv[index], work)
                mode = "extract"
        elif mode == "extract" and arg in ("source", "ir", "manifest"):
            pass
        elif arg in SASH_FLAGS:
            if arg in ("--emit-c", "--emit-ir", "--manifest", "-h", "--help"):
                mode = arg
        elif arg.startswith("--heap-size="):
            pass
        elif arg.startswith("-"):
            raise ValueError(f"compiler option is not permitted through the bridge: {arg}")
        else:
            argv[index] = path_argument(arg, work)
            source = cwd / argv[index]
            regular(source, work)
        index += 1
    if mode == "native":
        if output is None:
            if inline:
                output = cwd / "a.out"
            elif source is not None:
                name = source.name
                name = name[:-5] if name.endswith(".bash") else (
                    name[:-3] if name.endswith(".sh") else name + ".out")
                output = source.with_name(name)
            else:
                raise ValueError("native bridge request has no source")
        selected = [
            "--target=aarch64", f"--runtime-lib={runtime}", f"--linker={linker}",
        ]
    else:
        selected = []
    if mode not in ("extract", "-h", "--help"):
        selected.append(f"--sysroot={root}")
    return selected + argv, output if mode == "native" else None, mode


def converter_arguments(argv, cwd, work):
    argv = list(argv)
    index = 0
    while index < len(argv):
        arg = argv[index]
        if arg == "-o":
            index += 1
            if index == len(argv):
                raise ValueError("missing converter output operand")
            argv[index] = path_argument(argv[index], work)
            owned(cwd / argv[index], work)
        elif arg in ("--annotate", "--help", "-h"):
            pass
        elif arg.startswith("-"):
            raise ValueError(f"converter option is not permitted through the bridge: {arg}")
        else:
            argv[index] = path_argument(arg, work)
            regular(cwd / argv[index], work)
        index += 1
    return argv


def cc_arguments(argv, cwd, work, runtime, generated):
    argv = list(argv)
    source, output = None, None
    index = 0
    while index < len(argv):
        arg = argv[index]
        if arg == "-o":
            index += 1
            if index == len(argv):
                raise ValueError("missing C output operand")
            argv[index] = path_argument(argv[index], work)
            output = cwd / argv[index]
            owned(output, work)
        elif arg in CC_FLAGS:
            pass
        elif arg.startswith("-"):
            raise ValueError(f"C option is not permitted through the bridge: {arg}")
        else:
            argv[index] = path_argument(arg, work)
            path = regular(cwd / argv[index], work)
            if path == runtime:
                pass
            elif path.suffix == ".c" and source is None:
                source = path
            else:
                raise ValueError(f"unselected C input: {arg}")
        index += 1
    if source is None or output is None or digest(source) not in generated:
        raise ValueError("C compilation requires an unchanged compiler-emitted source and explicit output")
    return argv, output, "-c" not in argv


class Bridge:
    def __init__(self, config, run, command_root, runtime):
        self.config = config
        self.run = run
        self.work = run / "shared"
        self.command_root = command_root
        self.runtime = runtime
        self.generated = set()
        self.seen = set()
        self.faults = []
        self.count = 0
        self.offset = 0
        self.pending = b""

    def serve(self, job, guest):
        output = None
        mode = ""
        tool, cwd, mask, merged, argv, requested_env = request_data(job, self.work)
        env = {
            key: value for key, value in requested_env.items()
            if key in ("PATH", "HOME", "USER", "LOGNAME", "SHELL", "TMPDIR", "LANG")
            or key.startswith("LC_")
        }
        if "TMPDIR" in env:
            env["TMPDIR"] = str(owned(Path(env["TMPDIR"]), self.work))
        executable = True
        if tool == "sash":
            args, output, mode = sash_arguments(
                argv, cwd, self.work, self.command_root, self.runtime, self.config["linker"])
            command = [self.config["compiler"], *args]
        elif tool == "sash-convert":
            command = [self.config["converter"], *converter_arguments(argv, cwd, self.work)]
            env["PATH"] = self.config["host_path"]
        elif tool == "gcc":
            args, output, executable = cc_arguments(
                argv, cwd, self.work, self.runtime, self.generated)
            command = [self.config["cc"], *args]
        else:
            raise ValueError(f"unselected compiler operation: {tool}")
        started = time.monotonic()
        input_path = regular(job / "stdin", self.work)
        with input_path.open("rb") as stdin, (job / "stdout").open("xb") as stdout, \
                (job / "stderr").open("xb") as stderr:
            child = subprocess.Popen(
                command, cwd=cwd, env=env, stdin=stdin, stdout=stdout,
                stderr=subprocess.STDOUT if merged else stderr,
                start_new_session=True, umask=mask,
            )
            try:
                while child.poll() is None:
                    if (job / "cancel").stat().st_size:
                        raise ValueError(f"compiler request cancelled: {job.name}")
                    if guest.poll() is not None:
                        raise ValueError("guest exited during compilation")
                    if time.monotonic() - started > COMPILE_TIMEOUT:
                        raise ValueError(f"compiler request timed out: {job.name}")
                    time.sleep(0.002)
            finally:
                if child.poll() is None:
                    os.killpg(child.pid, signal.SIGKILL)
                    child.wait()
        code = child.returncode
        if code < 0 or code == 101:
            raise ValueError(f"{tool} crashed with status {code}")
        artifact = elf(output, 183, executable) if code == 0 and output else None
        if artifact is not None:
            artifact["sha256"] = digest(output)
        if code == 0 and mode == "--emit-c":
            self.generated.add(digest(job / "stdout"))
        record(self.run / "compiler.jsonl", {
            "job": job.name, "tool": tool, "cwd": str(cwd), "argv": argv,
            "status": code, "artifact": artifact, "seconds": time.monotonic() - started,
        })
        publish(job / "result", f"{code}\n")
        self.count += 1

    def step(self, guest):
        with (self.work / "bridge/ready").open("rb") as stream:
            stream.seek(self.offset)
            data = stream.read()
        self.offset += len(data)
        names = (self.pending + data).split(b"\0")
        self.pending = names.pop()
        for raw_name in names:
            name = raw_name.decode("ascii")
            if not re.fullmatch(r"job\.[A-Za-z0-9]{6}", name) or name in self.seen:
                raise ValueError(f"invalid or duplicate compiler notification: {name}")
            job = self.work / "bridge" / name
            self.seen.add(job.name)
            try:
                if job.is_symlink() or owned(job, self.work) != job:
                    raise ValueError("compiler request directory is a symlink")
                self.serve(job, guest)
            except (OSError, ValueError) as error:
                message = f"sash: spec bridge: {error}\n"
                self.faults.append(message)
                record(self.run / "bridge-errors.jsonl", {"job": job.name, "error": str(error)})
                if not job.is_symlink() and owned(job, self.work) == job:
                    for name in ("stdout", "stderr"):
                        fd = os.open(job / name, os.O_WRONLY | os.O_CREAT | os.O_APPEND |
                                     os.O_NOFOLLOW | os.O_NONBLOCK, 0o600)
                        with os.fdopen(fd, "ab") as stream:
                            if not stat.S_ISREG(os.fstat(stream.fileno()).st_mode):
                                raise ValueError("compiler response is not a regular file")
                            if name == "stderr":
                                stream.write(message.encode())
                    publish(job / "result", "125\n")


def cpio(destination, entries):
    with gzip.open(destination, "wb") as archive:
        for ino, (name, mode, data) in enumerate(
                [*entries, ("TRAILER!!!", 0, b"")], start=1):
            filename = name.encode() + b"\0"
            fields = (ino, mode, 0, 0, 1, 0, len(data), 0, 0, 0, 0, len(filename), 0)
            header = b"070701" + b"".join(f"{value:08x}".encode() for value in fields)
            archive.write(header + filename)
            archive.write(b"\0" * (-(len(header) + len(filename)) % 4))
            archive.write(data)
            archive.write(b"\0" * (-len(data) % 4))


def stage(config, run):
    work = run / "shared"
    work.mkdir(mode=0o700)
    for name in ("tmp", "home", "bridge", "files", "control"):
        (work / name).mkdir()
    (work / "bridge/ready").touch(mode=0o600)
    paths = subprocess.check_output(
        ["git", "ls-files", "-z", "--", "spec", "docs/tour"], cwd=ROOT
    ).decode().split("\0")
    for relative in filter(None, paths):
        source, target = ROOT / relative, work / "repo" / relative
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(source, target)
    destination = work / "repo/contrib/qemu-spec-guest.py"
    destination.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(ROOT / "contrib/qemu-spec-guest.py", destination)
    release = work / "repo/target/release"
    release.mkdir(parents=True)
    client = release / "sash"
    subprocess.run([
        config["cc"], "-std=c11", "-Wall", "-Wextra", "-Werror", "-O2", "-static",
        "-DSASH_SPEC_BRIDGE=" + json.dumps(str(work / "bridge")),
        str(ROOT / "contrib/qemu-spec-client.c"), "-o", str(client),
    ], check=True, timeout=60)
    elf(client, 183)
    for name in ("gcc", "sash-convert"):
        (release / name).symlink_to("sash")
    shutil.copy2(config["expand"], release / "sash-expand")
    elf(release / "sash-expand", 183)
    csrc = ROOT / "sash-rt/csrc"
    regex = release / "sash-regex"
    subprocess.run([
        config["cc"], "-O2", "-static", "-I", str(csrc), "-o", str(regex),
        *(str(csrc / name) for name in ("sash-regex.c", "regcomp.c", "regexec.c", "regaux.c")),
    ], check=True, timeout=60)
    elf(regex, 183)
    runtime = work / "repo/sash-rt/target/release/libsash_rt.a"
    runtime.parent.mkdir(parents=True)
    shutil.copy2(config["runtime"], runtime)
    files = sorted(path.name for path in (work / "repo/spec").glob("*.sh")
                   if path.name not in {"run.sh", "common.sh", *HOST_FILES})
    plan = {
        "files": files, "uid": os.getuid(), "gid": os.getgid(), "groups": os.getgroups(),
        "timeout": FILE_TIMEOUT,
        "compiler": config["compiler"], "host_path": config["host_path"],
        "expected_skips": config["expected_skips"],
        "tools": ["bash", "awk", "cat", "chmod", "cmp", "date", "dd", "find",
                  "grep", "head", "id", "mkfifo", "mktemp", "objdump", "od",
                  "perl", "prlimit", "ps", "python3", "readlink", "realpath",
                  "sash-expand", "sash-regex", "sed", "seq", "sort", "stat", "strace", "timeout", "tr",
                  "uniq", "wc", "which"],
    }
    (work / "control/plan.json").write_text(json.dumps(plan) + "\n")
    command_root = run / "command-root"
    shutil.copytree(config["guest_root"], command_root, symlinks=True)
    for directory, subdirs, filenames in os.walk(command_root):
        for name in [*subdirs, *filenames]:
            link = Path(directory) / name
            if link.is_symlink() and os.readlink(link).startswith("/"):
                target = command_root / os.readlink(link).lstrip("/")
                link.unlink()
                link.symlink_to(target)
    for guest_path, host_path in (("/tmp", work / "tmp"), (str(work), work)):
        target = command_root / guest_path.lstrip("/")
        if target.is_dir() and not target.is_symlink():
            target.rmdir()
        elif target.is_symlink():
            target.unlink()
        target.parent.mkdir(parents=True, exist_ok=True)
        target.symlink_to(host_path)
    overlay = run / "overlay.gz"
    root_config = "\0".join([
        str(work), str(os.getuid()), str(os.getgid()),
        ",".join(map(str, os.getgroups())), "",
    ]).encode()
    cpio(overlay, [
        ("sash-spec-init", 0o100755, (ROOT / "contrib/qemu-spec-init.sh").read_bytes()),
        ("sash-spec-config", 0o100600, root_config),
        ("sash-spec-modules", 0o100600, Path(config["modules"]).read_bytes()),
    ])
    initrd = run / "initrd.gz"
    with initrd.open("xb") as stream:
        for path in (Path(config["initrd"]), overlay):
            with path.open("rb") as source:
                shutil.copyfileobj(source, stream)
    return work, command_root, runtime, initrd, files


def file_run(mode, filename):
    run = Path(os.environ["SASH_QEMU_RUN"]).resolve()
    work = run / "shared"
    plan = json.loads((work / "control/plan.json").read_text())
    if mode not in ("native", "c") or filename not in {*plan["files"], *HOST_FILES}:
        raise ValueError("unselected spec file or mode")
    if mode == "c" and filename in NATIVE_ONLY:
        record(run / "cohorts.jsonl", {
            "file": filename, "mode": mode, "checks": 0, "kernel": "native-only",
            "status": 0, "skipped": [],
        })
        return 0
    tsv = owned(Path(os.environ["SPEC_TSV"]), work)
    before = tsv.stat().st_size if tsv.exists() else 0
    if filename in HOST_FILES:
        env = dict(os.environ, SASH=plan["compiler"], SASH_MODE=mode)
        env["PATH"] = str(Path(plan["compiler"]).parent) + os.pathsep + plan["host_path"]
        env.pop("SASH_RT_LIB", None)
        result = subprocess.run(
            ["bash", filename], cwd=ROOT / "spec", env=env, timeout=plan["timeout"],
        ).returncode
    else:
        result = guest_file(run, work, plan, mode, filename, tsv)
    if result not in (0, 1):
        raise ValueError(f"{mode}:{filename}: spec process exited {result}")
    with tsv.open("rb") as stream:
        stream.seek(before)
        rows = [line.decode().rstrip("\n").split("\t") for line in stream]
    expected = spec_count(work / "repo/spec" / filename)
    if len(rows) != expected or len({row[0] for row in rows}) != expected:
        raise ValueError(f"{mode}:{filename}: {len(rows)}/{expected} distinct checks")
    if any(len(row) != 3 or not row[0].startswith(mode + ":")
           or row[1] not in ("passing", "failing", "skipped") for row in rows):
        raise ValueError(f"{mode}:{filename}: malformed spec results")
    skipped = sorted(row[0] for row in rows if row[1] == "skipped")
    predicted = sorted(test_id for test_id in plan["expected_skips"]
                       if test_id in {row[0] for row in rows})
    if skipped != predicted:
        raise ValueError(f"{mode}:{filename}: skipped {skipped}, expected {predicted}")
    record(run / "cohorts.jsonl", {
        "file": filename, "mode": mode,
        "kernel": "compiler-host" if filename in HOST_FILES else "aarch64-guest",
        "checks": len(rows), "skipped": skipped, "status": result,
    })
    return result


def guest_file(run, work, plan, mode, filename, tsv):
    job = Path(tempfile.mkdtemp(prefix="file.", dir=work / "files"))
    publish(job / "request.json", json.dumps({"file": filename, "mode": mode, "tsv": str(tsv)}))
    offset = 0
    deadline = time.monotonic() + plan["timeout"] + 30
    while True:
        output = job / "output"
        if output.exists():
            with output.open("rb") as stream:
                stream.seek(offset)
                data = stream.read()
            sys.stdout.buffer.write(data)
            sys.stdout.buffer.flush()
            offset += len(data)
        result = job / "result.json"
        if result.exists():
            if output.stat().st_size != offset:
                continue
            value = json.loads(result.read_text())
            if not isinstance(value, dict) or type(value.get("status")) is not int:
                raise ValueError("malformed guest spec result")
            return value["status"]
        if (work / "control/dead").exists():
            raise ValueError("guest stopped before completing the spec file")
        if time.monotonic() > deadline:
            raise ValueError(f"guest spec file timed out: {mode}:{filename}")
        time.sleep(0.01)


def spec_count(path):
    match = re.search(r"^plan=(\d+)$", path.read_text(), re.M)
    if match is None:
        raise ValueError(f"missing spec plan: {path.name}")
    return int(match[1])


def verify_cohorts(run, filenames):
    expected = []
    for mode in ("native", "c"):
        for filename in filenames:
            count = spec_count(run / "shared/repo/spec" / filename)
            kernel = "compiler-host" if filename in HOST_FILES else "aarch64-guest"
            if mode == "c" and filename in NATIVE_ONLY:
                count, kernel = 0, "native-only"
            expected.append((mode, filename, kernel, count, 0))
    path = run / "cohorts.jsonl"
    rows = [json.loads(line) for line in path.read_text().splitlines()] if path.exists() else []
    if any(not isinstance(row, dict) or type(row.get("checks")) is not int
           or type(row.get("status")) is not int for row in rows):
        raise ValueError("malformed spec cohort record")
    actual = [tuple(row.get(key) for key in ("mode", "file", "kernel", "checks", "status"))
              for row in rows]
    if actual != expected:
        raise ValueError(f"spec cohort completion mismatch: {actual}, expected {expected}")


def load_config(path):
    config = json.loads(path.read_text())
    if not isinstance(config, dict):
        raise ValueError("profile must be a JSON object")
    for key in ("compiler", "converter", "cc", "linker", "expand", "runtime",
                "kernel", "initrd", "modules", "guest_root"):
        if not isinstance(config.get(key), str):
            raise ValueError(f"profile must select a pathname for {key}")
        # Keep tool symlink names: LLD selects its driver from argv[0].
        value = Path(config[key]).absolute()
        if key == "guest_root":
            if not value.is_dir():
                raise ValueError("guest_root must be a matching userspace directory")
        elif not value.is_file():
            raise ValueError(f"not a file: {key}")
        config[key] = str(value)
    for key in ("compiler", "converter", "cc", "linker", "expand"):
        if not os.access(config[key], os.X_OK):
            raise ValueError(f"not executable: {key}")
    if os.uname().sysname != "Linux" or os.uname().machine not in ("x86_64", "aarch64"):
        raise ValueError("the compiler host must be x86_64 or AArch64 Linux")
    if os.getuid() == 0:
        raise ValueError("run the guest gate as the ordinary test user, not root")
    config["host_path"] = os.environ["PATH"]
    config["cpu"] = config.get("cpu", "cortex-a57")
    if not isinstance(config["cpu"], str) or not config["cpu"]:
        raise ValueError("profile cpu must name a QEMU CPU")
    skipped = config.get("expected_skips")
    if not isinstance(skipped, list) or any(
            not isinstance(value, str) or not re.fullmatch(r"(native|c):[A-Za-z0-9._]+", value)
            for value in skipped) or len(skipped) != len(set(skipped)):
        raise ValueError("profile must list the exact expected_skips (an empty list is valid)")
    qemu = shutil.which(os.environ.get("QEMU_AARCH64", "qemu-system-aarch64"))
    if qemu is None:
        raise ValueError("qemu-system-aarch64 is not available")
    config["qemu"] = qemu
    return config


def interrupt(signum, _frame):
    raise InterruptedError(f"interrupted by signal {signum}")


def terminate(process):
    if process.poll() is not None:
        return
    os.killpg(process.pid, signal.SIGTERM)
    try:
        process.wait(timeout=10)
    except subprocess.TimeoutExpired:
        os.killpg(process.pid, signal.SIGKILL)
        process.wait(timeout=10)


def subreaper():
    libc = ctypes.CDLL(None, use_errno=True)
    libc.prctl.argtypes = [ctypes.c_int, *([ctypes.c_ulong] * 4)]
    if libc.prctl(36, 1, 0, 0, 0) != 0:  # PR_SET_CHILD_SUBREAPER
        error = ctypes.get_errno()
        raise OSError(error, os.strerror(error))


def reap_children():
    """Reap only this controller's children, including orphaned helper descendants."""
    signalled = set()
    found = set()
    started = time.monotonic()
    while True:
        try:
            while True:
                pid, _ = os.waitpid(-1, os.WNOHANG)
                if not pid:
                    break
                signalled.discard(pid)
        except ChildProcessError:
            return sorted(found)
        children = [int(pid) for pid in
                    Path(f"/proc/self/task/{os.getpid()}/children").read_text().split()]
        found.update(children)
        elapsed = time.monotonic() - started
        if elapsed > 10:
            raise ValueError(f"owned child processes survived cleanup: {children}")
        for pid in children:
            if pid not in signalled or elapsed > 5:
                try:
                    os.kill(pid, signal.SIGKILL if elapsed > 5 else signal.SIGTERM)
                except ProcessLookupError:
                    pass
                signalled.add(pid)
        time.sleep(0.02)


def tree_digest(root):
    result = hashlib.sha256()
    for directory, subdirs, filenames in os.walk(root):
        subdirs.sort()
        for name in sorted([*subdirs, *filenames]):
            path = Path(directory) / name
            value = {"path": str(path.relative_to(root)), "mode": path.lstat().st_mode}
            if path.is_symlink():
                value["link"] = os.readlink(path)
            elif path.is_file():
                value["sha256"] = digest(path)
            result.update(json.dumps(value, sort_keys=True).encode() + b"\n")
    return result.hexdigest()


def snapshot(config):
    files = subprocess.check_output(
        ["git", "ls-files", "-z", "--", "sash", "sash-rt", "sash-convert",
         "sash-expand", "spec", "docs/tour"], cwd=ROOT,
    ).decode().split("\0")
    files = sorted(set(filter(None, files)) | {
        "contrib/qemu-spec.py", "contrib/qemu-spec-client.c", "contrib/qemu-spec-guest.py",
        "contrib/qemu-spec-init.sh", "contrib/qemu-aarch64-guest.sh", "contrib/gate.sh",
        "contrib/qemu-spec-check.py", "contrib/spec-gate-check.py", "mkfile",
        "Cargo.toml", "Cargo.lock", "sash-rt/Cargo.lock",
    })
    source = {name: digest(ROOT / name) for name in files if (ROOT / name).is_file()}
    artifacts = {key: {"path": config[key], "sha256": digest(Path(config[key]))}
                 for key in ("compiler", "converter", "cc", "linker", "expand", "runtime",
                             "kernel", "initrd", "modules", "qemu")}
    return {"source": source, "artifacts": artifacts,
            "userspace": tree_digest(Path(config["guest_root"]))}


def history(run):
    host = os.uname().machine
    db = Path(os.environ.get("SPEC_DB", ROOT / f"target/qemu-spec/{host}-aarch64/spec.db")).resolve()
    ordinary = ROOT / "spec.db"
    if db == ordinary or (db.exists() and ordinary.exists() and db.samefile(ordinary)):
        raise ValueError("the target gate cannot use ordinary spec.db")
    db.parent.mkdir(parents=True, exist_ok=True)
    lock = db.with_suffix(db.suffix + ".lock").open("a")
    try:
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError as error:
            raise ValueError("target history is already in use") from error
        path = db.with_suffix(db.suffix + ".context.json")
        context = {"format": 1, "host": f"linux-{host}", "target": "linux-aarch64",
                   "host_files": sorted(HOST_FILES), "backends": ["native", "c"]}
        if path.exists():
            if json.loads(path.read_text()) != context:
                raise ValueError("target history has a different execution context")
        elif db.exists():
            raise ValueError("target history is missing its context; choose a new SPEC_DB")
        else:
            publish(path, json.dumps(context, sort_keys=True) + "\n")
        publish(run / "history.json", json.dumps(dict(context, database=str(db))) + "\n")
        return db, lock
    except (OSError, ValueError):
        lock.close()
        raise


def sweep(config_path, selected):
    config = load_config(config_path)
    parent = ROOT / "target/qemu-spec"
    parent.mkdir(parents=True, exist_ok=True)
    run = Path(tempfile.mkdtemp(prefix="aarch64-", dir=parent))
    print(f"QEMU spec evidence: {run}", flush=True)
    identity = snapshot(config)
    publish(run / "manifest.json", json.dumps({
        "inputs": identity, "cpu": config["cpu"], "host": list(os.uname()),
        "selected": selected, "host_files": sorted(HOST_FILES),
        "expected_skips": config["expected_skips"],
        "commit": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT).decode().strip(),
        "predictions": {key: os.environ.get(key, "0") for key in ("NEW", "FLIPS", "RETIRED")},
        "total_prediction": os.environ.get("TOTAL", "plan"),
    }, sort_keys=True, indent=2) + "\n")
    work, command_root, runtime, initrd, files = stage(config, run)
    if any(name not in {*files, *HOST_FILES} for name in selected):
        raise ValueError("unknown focused spec file")
    publish(run / "staged-inputs.json", json.dumps({
        "repo": tree_digest(work / "repo"), "control": tree_digest(work / "control"),
        "initrd": digest(initrd),
    }, sort_keys=True) + "\n")
    bridge = Bridge(config, run, command_root, runtime)
    env = dict(os.environ, SASH_QEMU_RUN=str(run), TMPDIR=str(work / "tmp"))
    env["SASH"] = config["compiler"]
    env["PATH"] = str(Path(config["compiler"]).parent) + os.pathsep + config["host_path"]
    env["SPEC_FILE_RUNNER"] = str(Path(__file__).resolve())
    env["QEMU_AARCH64"] = config["qemu"]
    env["QEMU_GUEST_TIMEOUT"] = "14400"
    env["QEMU_GUEST_MEMORY"] = "1G"
    env["GATE_SWEEP_TIMEOUT"] = "13800"
    env["GATE_STATE"] = str(run / "gate")
    env["SKIPS"] = str(len(config["expected_skips"]))
    expected_skips = run / "expected-skips"
    publish(expected_skips, "".join(value + "\n" for value in sorted(config["expected_skips"])))
    env["GATE_EXPECTED_SKIPS"] = str(expected_skips)
    lock = None
    if not selected:
        db, lock = history(run)
        env["SPEC_DB"] = str(db)
    command = [
        str(ROOT / "contrib/qemu-aarch64-guest.sh"), config["kernel"], str(initrd),
        "console=ttyAMA0 rdinit=/sash-spec-init panic=-1", config["cpu"],
        str(run / "guest.log"), str(work),
    ]
    with lock if lock is not None else nullcontext():
        guest = subprocess.Popen(command, env=env, stdin=subprocess.DEVNULL, start_new_session=True)
        child = None
        finished = False
        try:
            deadline = time.monotonic() + 180
            while not (work / "control/ready.json").exists():
                if guest.poll() is not None or time.monotonic() > deadline:
                    raise ValueError(f"guest did not become ready; see {run / 'guest.log'}")
                time.sleep(0.05)
            if selected:
                env["SPEC_TSV"] = str(work / "focused.tsv")
                child = subprocess.Popen([
                    sys.executable, __file__, "--focused", str(run), *selected,
                ], env=env, start_new_session=True)
            else:
                child = subprocess.Popen(
                    ["bash", str(ROOT / "contrib/gate.sh")], cwd=ROOT, env=env,
                    start_new_session=True,
                )
            while child.poll() is None:
                if guest.poll() is not None:
                    raise ValueError(f"guest exited during the sweep; see {run / 'guest.log'}")
                bridge.step(guest)
                time.sleep(0.002)
            if child.returncode != 0:
                raise ValueError(f"spec driver exited {child.returncode}")
            bridge.step(guest)
            unfinished = [
                job.name for job in (work / "bridge").glob("job.*")
                if job.name not in bridge.seen or not (job / "done").exists()
                or regular(job / "cancel", work).stat().st_size
            ]
            if bridge.faults or unfinished or bridge.pending:
                raise ValueError(f"bridge failures={len(bridge.faults)}, unacknowledged={unfinished}")
            verify_cohorts(run, selected or sorted([*files, *HOST_FILES]))
            finished = True
        finally:
            (work / "control/dead").touch()
            (work / "control/stop").touch()
            if child is not None:
                terminate(child)
            if not finished:
                terminate(guest)
            else:
                try:
                    guest.wait(timeout=30)
                except subprocess.TimeoutExpired:
                    terminate(guest)
        if guest.returncode != 0 or not (work / "control/stopped.json").exists():
            raise ValueError(f"guest did not shut down cleanly; see {run / 'guest.log'}")
        if json.loads((work / "control/stopped.json").read_text()) != {"status": 0}:
            raise ValueError("guest reported an unsuccessful shutdown")
        if reap_children():
            raise ValueError("spec execution left orphaned host helpers; they were terminated")
        if snapshot(config) != identity:
            raise ValueError("compiler, runtime, harness or environment changed during the sweep")
        record(run / "result.jsonl", {"requests": bridge.count, "status": 0})
        return 0


def main():
    args = sys.argv[1:]
    if len(args) == 2 and args[0] in ("native", "c"):
        return file_run(*args)
    if args and args[0] == "--focused":
        os.environ["SASH_QEMU_RUN"] = args[1]
        for mode in ("native", "c"):
            for filename in args[2:]:
                os.environ["SASH_MODE"] = mode
                status = file_run(mode, filename)
                if status:
                    return status
        rows = [line.split("\t") for line in Path(os.environ["SPEC_TSV"]).read_text().splitlines()]
        expected = 0
        for filename in args[2:]:
            path = Path(args[1]) / "shared/repo/spec" / filename
            expected += spec_count(path) * (1 if filename in NATIVE_ONLY else 2)
        bad = [row[0] for row in rows if len(row) != 3 or row[1] not in ("passing", "skipped")]
        if bad or len(rows) != expected or len({row[0] for row in rows}) != expected:
            raise ValueError(f"focused specs: {len(rows)}/{expected} checks; failing={bad}")
        print(f"focused specs: {expected} checks, no failures", flush=True)
        return 0
    if len(args) == 1 and Path(args[0]).resolve() == ROOT / "spec/run.sh":
        return sweep(Path(os.environ["SASH_QEMU_CONFIG"]), [])
    if not args:
        raise ValueError("usage: qemu-spec.py CONFIG.json [SPEC_FILE ...]")
    return sweep(Path(args[0]), args[1:])


if __name__ == "__main__":
    signal.signal(signal.SIGTERM, interrupt)
    signal.signal(signal.SIGINT, interrupt)
    status = 125
    try:
        try:
            subreaper()
            status = main()
        except (OSError, ValueError, subprocess.SubprocessError) as failure:
            print(f"QEMU spec: {failure}", file=sys.stderr)
        except (LookupError, TypeError, AttributeError):
            print("QEMU spec: unexpected controller error", file=sys.stderr)
            traceback.print_exc()
    finally:
        try:
            remaining = reap_children()
            if remaining:
                print(f"QEMU spec: terminated orphaned helpers: {remaining}", file=sys.stderr)
                status = 125
        except (OSError, ValueError) as failure:
            print(f"QEMU spec cleanup: {failure}", file=sys.stderr)
            status = 125
    sys.exit(status)
