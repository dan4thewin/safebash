#!/usr/bin/env python3
"""Keep specs in the output kernel and compiler operations in the compiler kernel."""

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
MACHINES = {"x86_64": 62, "aarch64": 183}
RUNTIME_PATHS = {
    "runtime": "sash-rt/target/release/libsash_rt.a",
    "trace_runtime": "sash-rt/target/trace/release/libsash_rt.a",
}
SYSTEM_PATH = "/usr/bin:/bin:/usr/sbin:/sbin"
FILE_TIMEOUT = 2400
COMPILE_TIMEOUT = 180
CC_FLAGS = {
    "-c", "-std=c11", "-Wall", "-nostartfiles", "-static",
    "-fno-stack-protector", "-lpthread",
}
SASH_FLAGS = {
    "--no-taint", "--no-taint-cst", "--trace",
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
    if path == work or work in path.parents:
        return path
    if path == Path("/tmp") or Path("/tmp") in path.parents:
        return work / "tmp" / path.relative_to("/tmp")
    return path


def path_argument(value, work, target):
    path = guest_path(Path(value), work) if target == "aarch64" else Path(value)
    return str(path) if path != Path(value) else value


def owned(path, work):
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


def request_data(job, work, target):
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
    return tool, owned(Path(path_argument(cwd, work, target)), work), mask, bool(merged), argv, env


def untransported(arg):
    """Refuse `-` and `--` by name (journal 737). The client never forwards
    standard input to sash, nor to a converter request naming `-`; `--` would
    need sash's operand rule mirrored here and in the client's stdin rule."""
    what = "standard input ('-')" if arg == "-" else f"'{arg}'"
    return ValueError(f"{what} is not transported through the bridge")


def default_output(source):
    """sash's `native_output_path`: the script's name without `.sh` or
    `.bash`, or the whole name plus `.out` where stripping would leave only
    "", `.` or `..` (journal 737)."""
    name = source.name
    stem = next((name[:-len(s)] for s in (".sh", ".bash") if name.endswith(s)), None)
    return source.with_name(name + ".out" if stem in (None, "", ".", "..") else stem)


def sash_arguments(argv, cwd, work, root, runtime, linker, target):
    argv = list(argv)
    mode, source, output = "native", None, None
    inline = extracting = False
    operands = []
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
                argv[index] = path_argument(value, work, target)
                output = cwd / argv[index]
                owned(output, work)
            else:
                if value == "-":
                    raise untransported(value)
                argv[index] = path_argument(value, work, target)
                regular(cwd / argv[index], work)
                mode, extracting = "extract", True
        elif arg in SASH_FLAGS:
            if arg == "--trace":
                runtime = work / "repo" / RUNTIME_PATHS["trace_runtime"]
            if arg in ("--emit-c", "--emit-ir", "--manifest", "-h", "--help"):
                mode = arg
        elif arg.startswith("--heap-size="):
            pass
        elif arg in ("-", "--"):
            raise untransported(arg)
        elif arg.startswith("-"):
            raise ValueError(f"compiler option is not permitted through the bridge: {arg}")
        else:
            operands.append(index)
        index += 1
    # As in sash, an operand may come before `--extract`. There it is the
    # section, passed as written: binaries no longer embed IR, but `ir` must
    # reach the compiler, which refuses it with its recipe (cli.sh 109.14).
    if not extracting:
        for index in operands:
            argv[index] = path_argument(argv[index], work, target)
            source = cwd / argv[index]
            regular(source, work)
    if mode == "native":
        if output is None:
            if inline:
                output = cwd / "a.out"
            elif source is not None:
                output = default_output(source)
            else:
                raise ValueError("native bridge request has no source")
        selected = [
            f"--target={target}", f"--runtime-lib={runtime}", f"--linker={linker}",
        ]
    else:
        selected = []
    if root is not None and mode not in ("extract", "-h", "--help"):
        selected.append(f"--sysroot={root}")
    return selected + argv, output if mode == "native" else None, mode


def converter_arguments(argv, cwd, work, target):
    argv = list(argv)
    index = 0
    while index < len(argv):
        arg = argv[index]
        if arg == "-o":
            index += 1
            if index == len(argv):
                raise ValueError("missing converter output operand")
            argv[index] = path_argument(argv[index], work, target)
            owned(cwd / argv[index], work)
        elif arg in ("--annotate", "--help", "-h"):
            pass
        elif arg in ("-", "--"):
            raise untransported(arg)
        elif arg.startswith("-"):
            raise ValueError(f"converter option is not permitted through the bridge: {arg}")
        else:
            argv[index] = path_argument(arg, work, target)
            regular(cwd / argv[index], work)
        index += 1
    return argv


def cc_arguments(argv, cwd, work, runtime, generated, target):
    argv = list(argv)
    source, output = None, None
    index = 0
    while index < len(argv):
        arg = argv[index]
        if arg == "-o":
            index += 1
            if index == len(argv):
                raise ValueError("missing C output operand")
            argv[index] = path_argument(argv[index], work, target)
            output = cwd / argv[index]
            owned(output, work)
        elif arg in CC_FLAGS:
            pass
        elif arg.startswith("-"):
            raise ValueError(f"C option is not permitted through the bridge: {arg}")
        else:
            argv[index] = path_argument(arg, work, target)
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
        if os.uname().machine != config["compiler_machine"]:
            raise ValueError("compiler bridge is running in the wrong kernel")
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

    def report(self):
        return {
            "compiler_machine": os.uname().machine,
            "requests": self.count, "seen": sorted(self.seen),
            "faults": self.faults, "pending": bool(self.pending),
        }

    def serve(self, job, guest):
        output = None
        mode = ""
        target = self.config["target"]
        tool, cwd, mask, merged, argv, requested_env = request_data(job, self.work, target)
        env = {
            key: value for key, value in requested_env.items()
            if key in ("PATH", "HOME", "USER", "LOGNAME", "SHELL", "TMPDIR", "LANG")
            or key.startswith("LC_")
        }
        if "TMPDIR" in env:
            env["TMPDIR"] = str(owned(Path(path_argument(env["TMPDIR"], self.work, target)), self.work))
        executable = True
        if tool == "sash":
            args, output, mode = sash_arguments(
                argv, cwd, self.work, self.command_root, self.runtime,
                self.config["linker"], target)
            command = [self.config["compiler"], *args]
        elif tool == "sash-convert":
            command = [self.config["converter"], *converter_arguments(argv, cwd, self.work, target)]
            env["PATH"] = self.config["host_path"]
        elif tool == "gcc":
            args, output, executable = cc_arguments(
                argv, cwd, self.work, self.runtime, self.generated, target)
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
                    if guest is not None and guest.poll() is not None:
                        raise ValueError("guest exited during compilation")
                    if (self.work / "control/stop").exists():
                        raise ValueError("spec runner stopped during compilation")
                    if time.monotonic() - started > self.config["compile_timeout"]:
                        raise ValueError(f"compiler request timed out: {job.name}")
                    time.sleep(0.002)
            finally:
                if child.poll() is None:
                    os.killpg(child.pid, signal.SIGKILL)
                    child.wait()
        code = child.returncode
        if code < 0 or code == 101:
            raise ValueError(f"{tool} crashed with status {code}")
        artifact = elf(output, MACHINES[self.config["target"]], executable) if code == 0 and output else None
        if artifact is not None:
            artifact["sha256"] = digest(output)
        if code == 0 and mode == "--emit-c":
            self.generated.add(digest(job / "stdout"))
        record(self.work / "control/compiler.jsonl", {
            "job": job.name, "tool": tool, "cwd": str(cwd), "argv": argv,
            "compiler_machine": os.uname().machine,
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
                record(self.work / "control/bridge-errors.jsonl", {"job": job.name, "error": str(error)})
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


def verify_bridge(work, report, compiler_machine):
    if (not isinstance(report, dict) or report.get("compiler_machine") != compiler_machine
            or type(report.get("requests")) is not int
            or not isinstance(report.get("seen"), list)
            or any(not isinstance(name, str) for name in report["seen"])
            or not isinstance(report.get("faults"), list)
            or type(report.get("pending")) is not bool):
        raise ValueError("malformed compiler bridge completion")
    seen = set(report["seen"])
    jobs = list((work / "bridge").glob("job.*"))
    unfinished = [
        job.name for job in jobs
        if job.name not in seen or not (job / "done").exists()
        or regular(job / "cancel", work).stat().st_size
    ]
    if (report["faults"] or unfinished or report["pending"]
            or len(seen) != len(report["seen"]) or report["requests"] != len(seen)
            or seen != {job.name for job in jobs}):
        raise ValueError(
            f"bridge failures={len(report['faults'])}, unacknowledged={unfinished}, "
            f"requests={report['requests']}/{len(seen)}")
    return report["requests"]


def runtime_environment(work, target_path):
    return {
        "HOME": str(work / "home"), "USER": "spec", "LOGNAME": "spec",
        "SHELL": "/bin/bash", "LC_ALL": "C",
        "PATH": str(work / "repo/target/release") + os.pathsep + target_path,
        "TMPDIR": str(work / "tmp"), "SASH": str(work / "repo/target/release/sash"),
        "SASH_QEMU_WORK": str(work),
    }


def file_context(plan, filename):
    if filename in HOST_FILES:
        return plan["compiler_location"], plan["compiler_machine"], "compiler-host"
    location = "guest" if plan["target"] == "aarch64" else "host"
    return location, plan["target"], f"{plan['target']}-{location}"


def run_spec(plan, filename, mode, tsv, work, output=None, bridge=None):
    _, machine, _ = file_context(plan, filename)
    if os.uname().machine != machine:
        raise ValueError("spec file is running in the wrong kernel")
    if filename in HOST_FILES and plan["compiler_location"] == "host":
        cwd = ROOT / "spec"
        env = dict(os.environ, SASH=plan["compiler"])
        env["PATH"] = str(Path(plan["compiler"]).parent) + os.pathsep + plan["host_path"]
        env.pop("SASH_RT_LIB", None)
    else:
        env = runtime_environment(work, plan["target_path"])
        cwd = work / "repo/spec"
        if filename in HOST_FILES:
            cwd = work / "compiler/spec"
            release = work / "compiler/target/release"
            env["SASH"] = str(release / "sash")
            env["PATH"] = str(release) + os.pathsep + SYSTEM_PATH
    env.update(
        SASH_MODE=mode, SPEC_TSV=str(tsv), SPEC_TIMEOUT=str(plan["spec_timeout"]),
        SPEC_COMPILE_TIMEOUT=str(plan["spec_compile_timeout"]),
    )
    command = ["bash", filename]
    child = subprocess.Popen(
        command, cwd=cwd, env=env, stdin=subprocess.DEVNULL,
        stdout=output, stderr=subprocess.STDOUT if output is not None else None,
        start_new_session=True,
    )
    started = time.monotonic()
    try:
        while child.poll() is None:
            if bridge is not None:
                bridge.step(None)
            if (work / "control/stop").exists():
                raise ValueError("spec runner stopped during a file")
            if time.monotonic() - started > plan["timeout"]:
                raise subprocess.TimeoutExpired(command, plan["timeout"])
            time.sleep(0.002)
        return child.returncode
    finally:
        terminate(child)


def check_tools(tools, env, location):
    missing = [
        tool for tool in tools
        if subprocess.run(
            ["/bin/sh", "-c", 'command -v "$1" >/dev/null', "sh", tool],
            env=env, stdin=subprocess.DEVNULL,
        ).returncode
    ]
    if missing:
        raise ValueError(f"missing {location} tools: {', '.join(missing)}")


def build_target_helpers(config, work, csrc):
    release = work / "repo/target/release"
    client = release / "sash"
    subprocess.run([
        config["cc"], "-std=c11", "-Wall", "-Wextra", "-Werror", "-O2", "-static",
        "-DSASH_SPEC_BRIDGE=" + json.dumps(str(work / "bridge")),
        str(csrc.parent.parent / "contrib/qemu-spec-client.c"), "-o", str(client),
    ], check=True, timeout=60)
    elf(client, MACHINES[config["target"]])
    for name in ("gcc", "sash-convert"):
        (release / name).symlink_to("sash")
    regex = release / "sash-regex"
    subprocess.run([
        config["cc"], "-O2", "-static", "-I", str(csrc), "-o", str(regex),
        *(str(csrc / name) for name in ("sash-regex.c", "regcomp.c", "regexec.c", "regaux.c")),
    ], check=True, timeout=60)
    elf(regex, MACHINES[config["target"]])
    publish(work / "control/target-helpers.json", json.dumps({
        "compiler_machine": os.uname().machine, "target": config["target"],
        "sha256": {name: digest(release / name) for name in ("sash", "sash-regex")},
    }) + "\n")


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


def stage_compiler(config, work):
    server = {key: config[key] for key in (
        "compiler", "converter", "cc", "linker", "host_path", "target", "compiler_machine",
    )}
    server["compile_timeout"] = COMPILE_TIMEOUT
    if config["compiler_location"] == "guest":
        root = work / "compiler"
        release = root / "target/release"
        release.mkdir(parents=True)
        for key, name in (("compiler", "sash"), ("converter", "sash-convert")):
            destination = release / name
            shutil.copy2(config[key], destination)
            server[key] = str(destination)
        for key, relative in RUNTIME_PATHS.items():
            runtime = root / relative
            runtime.parent.mkdir(parents=True)
            shutil.copy2(config["compiler_" + key], runtime)
        (root / "spec").mkdir()
        for name in ("common.sh", *HOST_FILES):
            shutil.copy2(ROOT / "spec" / name, root / "spec" / name)
        server["host_path"] = str(release) + os.pathsep + SYSTEM_PATH
    return server


def compiler_inputs(work):
    return {name: digest(work / name) for name in (
        "compiler/target/release/sash", "compiler/target/release/sash-convert",
        *(f"{root}/{relative}" for root in ("compiler", "repo")
          for relative in RUNTIME_PATHS.values()),
    )}


def stage_command_root(config, run, work):
    target_location = "guest" if config["target"] == "aarch64" else "host"
    if target_location == config["compiler_location"]:
        return None
    parent = work if config["compiler_location"] == "guest" else run
    command_root = parent / "command-root"
    shutil.copytree(config["target_root"], command_root, symlinks=True)
    for directory, subdirs, filenames in os.walk(command_root):
        for name in [*subdirs, *filenames]:
            link = Path(directory) / name
            if link.is_symlink() and os.readlink(link).startswith("/"):
                target = command_root / os.readlink(link).lstrip("/")
                link.unlink()
                link.symlink_to(target)
    mappings = [(str(work), work)]
    if target_location == "guest":
        mappings.insert(0, ("/tmp", work / "tmp"))
    for guest_name, host_path in mappings:
        target = command_root / guest_name.lstrip("/")
        if target.is_dir() and not target.is_symlink():
            target.rmdir()
        elif target.is_symlink():
            target.unlink()
        target.parent.mkdir(parents=True, exist_ok=True)
        target.symlink_to(host_path)
    return command_root


def stage(config, run):
    work = run / "shared"
    work.mkdir(mode=0o700)
    for name in ("tmp", "home", "bridge", "files", "control"):
        (work / name).mkdir()
    (work / "bridge/ready").touch(mode=0o600)
    for name in ("compiler.jsonl", "bridge-errors.jsonl"):
        (run / name).symlink_to(work / "control" / name)
    paths = subprocess.check_output(
        ["git", "ls-files", "-z", "--", "spec", "docs/tour", "sash-rt/csrc",
         "contrib/qemu-spec.py", "contrib/qemu-spec-guest.py", "contrib/qemu-spec-client.c"],
        cwd=ROOT,
    ).decode().split("\0")
    for relative in filter(None, paths):
        source, target = ROOT / relative, work / "repo" / relative
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(source, target)
    release = work / "repo/target/release"
    release.mkdir(parents=True)
    shutil.copy2(config["expand"], release / "sash-expand")
    elf(release / "sash-expand", MACHINES[config["target"]])
    if config["compiler_location"] == "host":
        build_target_helpers(config, work, ROOT / "sash-rt/csrc")
    for key, relative in RUNTIME_PATHS.items():
        archive = work / "repo" / relative
        archive.parent.mkdir(parents=True)
        shutil.copy2(config[key], archive)
    runtime = work / "repo" / RUNTIME_PATHS["runtime"]
    files = sorted(path.name for path in (work / "repo/spec").glob("*.sh")
                   if path.name not in {"run.sh", "common.sh", *HOST_FILES})
    server = stage_compiler(config, work)
    command_root = stage_command_root(config, run, work)
    plan = {
        "files": files, "uid": os.getuid(), "gid": os.getgid(), "groups": os.getgroups(),
        "timeout": FILE_TIMEOUT,
        "spec_timeout": config["spec_timeout"],
        "spec_compile_timeout": config["spec_compile_timeout"],
        "compiler": config["compiler"], "host_path": config["host_path"],
        "target_path": config["target_path"],
        "compiler_location": config["compiler_location"],
        "compiler_machine": config["compiler_machine"], "target": config["target"],
        "server": server, "command_root": str(command_root) if command_root is not None else None,
        "expected_skips": config["expected_skips"],
        "tools": ["bash", "awk", "cat", "chmod", "cmp", "date", "dd", "find",
                  "grep", "head", "id", "mkfifo", "mktemp", "objdump", "od",
                  "perl", "prlimit", "ps", "python3", "readlink", "realpath",
                  "sash-expand", "sash-regex", "sed", "seq", "sort", "stat", "strace", "timeout", "tr",
                  "uniq", "wc", "which"],
        "compiler_tools": [
            server["compiler"], server["converter"], server["cc"], server["linker"],
            "gcc", "ld", "ar", "mksquashfs", "unsquashfs", "strace", "prlimit", "shellcheck",
        ],
    }
    (work / "control/plan.json").write_text(json.dumps(plan) + "\n")
    overlay = run / "overlay.gz"
    root_config = "\0".join([
        str(work), str(os.getuid()), str(os.getgid()),
        ",".join(map(str, os.getgroups())), config.get("compiler_root", ""), "",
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
            "machine": None, "status": 0, "skipped": [],
        })
        return 0
    tsv = owned(Path(os.environ["SPEC_TSV"]), work)
    before = tsv.stat().st_size if tsv.exists() else 0
    location, machine, kernel = file_context(plan, filename)
    if location == "guest":
        result = guest_file(run, work, plan, mode, filename, tsv)
    else:
        result = run_spec(plan, filename, mode, tsv, work)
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
        "kernel": kernel, "machine": machine,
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
    plan = json.loads((run / "shared/control/plan.json").read_text())
    expected = []
    for mode in ("native", "c"):
        for filename in filenames:
            count = spec_count(run / "shared/repo/spec" / filename)
            _, machine, kernel = file_context(plan, filename)
            if mode == "c" and filename in NATIVE_ONLY:
                count, kernel, machine = 0, "native-only", None
            expected.append((mode, filename, kernel, machine, count, 0))
    path = run / "cohorts.jsonl"
    rows = [json.loads(line) for line in path.read_text().splitlines()] if path.exists() else []
    if any(not isinstance(row, dict) or type(row.get("checks")) is not int
           or type(row.get("status")) is not int for row in rows):
        raise ValueError("malformed spec cohort record")
    actual = [tuple(row.get(key) for key in ("mode", "file", "kernel", "machine", "checks", "status"))
              for row in rows]
    if actual != expected:
        raise ValueError(f"spec cohort completion mismatch: {actual}, expected {expected}")


def image_tool(config, key):
    root = Path(config["guest_root"]).resolve()
    parts = list(Path(config[key]).parts[1:])
    current = root
    links = 0
    while parts:
        part = parts.pop(0)
        if part == "..":
            current = current.parent if current != root else root
            continue
        current = current / part
        if current.is_symlink():
            links += 1
            if links > 40:
                raise ValueError(f"guest tool symlink loop: {key}")
            target = Path(os.readlink(current))
            parts = list(target.parts[1:] if target.is_absolute() else target.parts) + parts
            current = root if target.is_absolute() else current.parent
    return current


def tool_input(config, key):
    if config["compiler_location"] == "guest" and key in ("cc", "linker"):
        return image_tool(config, key)
    return Path(config[key])


def load_config(path):
    config = json.loads(path.read_text())
    if not isinstance(config, dict):
        raise ValueError("profile must be a JSON object")
    if os.uname().sysname != "Linux" or os.uname().machine not in MACHINES:
        raise ValueError("the controller must run on x86_64 or AArch64 Linux")
    config["compiler_location"] = config.get("compiler_location", "host")
    config["target"] = config.get("target", "aarch64")
    if (not isinstance(config["compiler_location"], str)
            or config["compiler_location"] not in ("host", "guest")
            or not isinstance(config["target"], str) or config["target"] not in MACHINES):
        raise ValueError("profile must select a host/guest compiler and x86_64/aarch64 target")
    if config["target"] == "x86_64" and os.uname().machine != "x86_64":
        raise ValueError("x86_64 program execution requires an x86_64 controller")
    config["compiler_machine"] = (
        "aarch64" if config["compiler_location"] == "guest" else os.uname().machine)
    for key in ("compiler", "converter", "expand", "runtime", "trace_runtime",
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
    for key in ("cc", "linker"):
        if not isinstance(config.get(key), str):
            raise ValueError(f"profile must select a pathname for {key}")
        if config["compiler_location"] == "guest":
            if not Path(config[key]).is_absolute():
                raise ValueError(f"guest {key} must name an absolute guest pathname")
        else:
            config[key] = str(Path(config[key]).absolute())
        if not tool_input(config, key).is_file():
            raise ValueError(f"not a file in the compiler environment: {key}")
    for key in ("compiler", "converter", "cc", "linker", "expand"):
        if not os.access(tool_input(config, key), os.X_OK):
            raise ValueError(f"not executable: {key}")
    if config["compiler_location"] == "guest":
        for key in ("compiler_runtime", "compiler_trace_runtime", "compiler_root"):
            if not isinstance(config.get(key), str) or not Path(config[key]).is_absolute():
                raise ValueError(f"a guest compiler requires an absolute {key}")
        for key in ("compiler_runtime", "compiler_trace_runtime"):
            if not Path(config[key]).is_file():
                raise ValueError(f"not a file: {key}")
        if Path(config["compiler_root"]) == Path("/") or ".." in Path(config["compiler_root"]).parts:
            raise ValueError("compiler_root must name the compiler's build checkout")
    elif any(key in config for key in ("compiler_root", "compiler_runtime", "compiler_trace_runtime")):
        raise ValueError("compiler_root, compiler_runtime and compiler_trace_runtime are guest-compiler inputs")
    config["target_root"] = config.get(
        "target_root", config["guest_root"] if config["target"] == "aarch64" else None)
    if config["target_root"] is not None:
        if not isinstance(config["target_root"], str) or not Path(config["target_root"]).is_dir():
            raise ValueError("target_root must be a matching command-resolution directory")
        config["target_root"] = str(Path(config["target_root"]).absolute())
    elif config["compiler_location"] == "guest":
        raise ValueError("reverse cross-compilation requires an explicit target_root")
    config["target_path"] = config.get("target_path", SYSTEM_PATH)
    if not isinstance(config["target_path"], str) or any(
            not Path(part).is_absolute() for part in config["target_path"].split(os.pathsep)):
        raise ValueError("target_path must contain only absolute, nonempty directories")
    if os.getuid() == 0:
        raise ValueError("run the guest gate as the ordinary test user, not root")
    config["host_path"] = os.environ["PATH"]
    config["cpu"] = config.get("cpu", "cortex-a57")
    if not isinstance(config["cpu"], str) or not config["cpu"]:
        raise ValueError("profile cpu must name a QEMU CPU")
    config["memory"] = config.get("memory", "1G")
    if not isinstance(config["memory"], str) or not re.fullmatch(r"[1-9][0-9]*[MG]", config["memory"]):
        raise ValueError("profile memory must be a positive quantity in M or G")
    skipped = config.get("expected_skips")
    if not isinstance(skipped, list) or any(
            not isinstance(value, str) or not re.fullmatch(r"(native|c):[A-Za-z0-9._]+", value)
            for value in skipped) or len(skipped) != len(set(skipped)):
        raise ValueError("profile must list the exact expected_skips (an empty list is valid)")
    qemu = shutil.which(os.environ.get("QEMU_AARCH64", "qemu-system-aarch64"))
    if qemu is None:
        raise ValueError("qemu-system-aarch64 is not available")
    config["qemu"] = qemu
    config["spec_timeout"] = int(os.environ.get("SPEC_TIMEOUT", "10"))
    config["spec_compile_timeout"] = int(os.environ.get(
        "SPEC_COMPILE_TIMEOUT", str(config["spec_timeout"])))
    if config["spec_timeout"] <= 0 or config["spec_compile_timeout"] <= 0:
        raise ValueError("spec execution and compilation deadlines must be positive seconds")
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
    artifacts = {key: {"path": config[key], "sha256": digest(tool_input(config, key))}
                 for key in ("compiler", "converter", "cc", "linker", "expand", "runtime", "trace_runtime",
                             "kernel", "initrd", "modules", "qemu")}
    if config["compiler_location"] == "guest":
        for key in ("compiler_runtime", "compiler_trace_runtime"):
            artifacts[key] = {"path": config[key], "sha256": digest(Path(config[key]))}
    return {"source": source, "artifacts": artifacts,
            "userspace": tree_digest(Path(config["guest_root"])),
            "target_commands": tree_digest(Path(config["target_root"]))
            if config["target_root"] is not None else None}


def history(run, config):
    host, target = config["compiler_machine"], config["target"]
    db = Path(os.environ.get("SPEC_DB", ROOT / f"target/qemu-spec/{host}-{target}/spec.db")).resolve()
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
        context = {"format": 1, "host": f"linux-{host}", "target": f"linux-{target}",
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
    sweep_timeout = int(os.environ.get("GATE_SWEEP_TIMEOUT", "13800"))
    guest_timeout = int(os.environ.get("QEMU_GUEST_TIMEOUT", str(sweep_timeout + 600)))
    if sweep_timeout <= 0 or guest_timeout <= 0:
        raise ValueError("sweep and guest deadlines must be positive seconds")
    parent = ROOT / "target/qemu-spec"
    parent.mkdir(parents=True, exist_ok=True)
    run = Path(tempfile.mkdtemp(prefix="aarch64-", dir=parent))
    print(f"QEMU spec evidence: {run}", flush=True)
    identity = snapshot(config)
    publish(run / "manifest.json", json.dumps({
        "inputs": identity, "cpu": config["cpu"], "controller": list(os.uname()),
        "compiler_location": config["compiler_location"],
        "compiler_machine": config["compiler_machine"], "target": config["target"],
        "target_path": config["target_path"],
        "memory": config["memory"],
        "timeouts": {"sweep": sweep_timeout, "guest": guest_timeout,
                     "file": FILE_TIMEOUT, "compiler": COMPILE_TIMEOUT,
                     "spec": config["spec_timeout"],
                     "spec_compile": config["spec_compile_timeout"]},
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
        "compiler": tree_digest(work / "compiler") if (work / "compiler").exists() else None,
        "initrd": digest(initrd),
    }, sort_keys=True) + "\n")
    plan = json.loads((work / "control/plan.json").read_text())
    bridge = (Bridge(plan["server"], run, command_root, runtime)
              if config["compiler_location"] == "host" else None)
    env = dict(os.environ, SASH_QEMU_RUN=str(run), TMPDIR=str(work / "tmp"))
    env["SASH"] = config["compiler"]
    env["PATH"] = str(Path(config["compiler"]).parent) + os.pathsep + config["host_path"]
    env["SPEC_FILE_RUNNER"] = str(Path(__file__).resolve())
    env["QEMU_AARCH64"] = config["qemu"]
    env["QEMU_GUEST_TIMEOUT"] = str(guest_timeout)
    env["QEMU_GUEST_MEMORY"] = config["memory"]
    env["GATE_SWEEP_TIMEOUT"] = str(sweep_timeout)
    env["GATE_STATE"] = str(run / "gate")
    env["SKIPS"] = str(len(config["expected_skips"]))
    expected_skips = run / "expected-skips"
    publish(expected_skips, "".join(value + "\n" for value in sorted(config["expected_skips"])))
    env["GATE_EXPECTED_SKIPS"] = str(expected_skips)
    if config["compiler_location"] == "host":
        check_tools(plan["compiler_tools"], env, "compiler host")
    lock = None
    if not selected:
        db, lock = history(run, config)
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
            ready = json.loads((work / "control/ready.json").read_text())
            if ready.get("machine") != "aarch64":
                raise ValueError("the guest readiness record has the wrong machine")
            if config["compiler_location"] == "guest":
                resident = json.loads((work / "control/compiler-inputs.json").read_text())
                if resident != compiler_inputs(work):
                    raise ValueError("guest-resident compiler inputs do not match the selected artifacts")
            for name in ("sash", "sash-expand", "sash-regex"):
                elf(work / "repo/target/release" / name, MACHINES[config["target"]])
            if config["target"] == "x86_64":
                check_tools(plan["tools"], runtime_environment(work, plan["target_path"]), "host")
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
                if bridge is not None:
                    bridge.step(guest)
                time.sleep(0.002)
            if child.returncode != 0:
                raise ValueError(f"spec driver exited {child.returncode}")
            if bridge is not None:
                bridge.step(guest)
                verify_bridge(work, bridge.report(), config["compiler_machine"])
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
        if json.loads((work / "control/owned-children.json").read_text()) != {
                "machine": "aarch64", "terminated": [], "surviving": []}:
            raise ValueError("guest reported leftover owned helpers")
        report = (bridge.report() if bridge is not None else
                  json.loads((work / "control/bridge-result.json").read_text()))
        requests = verify_bridge(work, report, config["compiler_machine"])
        if reap_children():
            raise ValueError("spec execution left orphaned host helpers; they were terminated")
        if snapshot(config) != identity:
            raise ValueError("compiler, runtime, harness or environment changed during the sweep")
        record(run / "result.jsonl", {
            "requests": requests, "status": 0,
            "compiler_machine": config["compiler_machine"], "target": config["target"],
        })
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
