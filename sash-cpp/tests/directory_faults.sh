#!/usr/bin/env bash
set -euo pipefail

build=$1
test "$(uname -s)" = Linux
LC_ALL=C python3 -E - "$build" <<'PY'
import collections
import pathlib
import re
import subprocess
import sys

build = pathlib.Path(sys.argv[1]).resolve()
root = build / "directory-faults"
root.mkdir(exist_ok=True)
runner = build / "runtime-tests"
markers = b"__DIRECTORY_READY__\n__DIRECTORY_FINISHED__\n"


def run(name, injection=None):
    directory = root / name
    directory.mkdir(exist_ok=True)
    for folder, leaf in (("first", "a"), ("second", "b")):
        (directory / folder).mkdir(exist_ok=True)
        (directory / folder / leaf).write_bytes(b"")
    trace = directory / "trace"
    command = ["timeout", "10", "strace", "-qq",
               "-e", "trace=openat,fcntl,fstat,newfstatat,getcwd,getdents64,close,write",
               "-o", str(trace)]
    if injection:
        syscall, ordinal, error = injection
        command += ["-e", f"inject={syscall}:error={error}:when={ordinal}"]
    command += [str(runner), "--directory-probe", str(directory)]
    with (directory / "stdout").open("wb") as out, (directory / "stderr").open("wb") as err:
        status = subprocess.run(command, stdout=out, stderr=err, check=False).returncode
    return status, (directory / "stdout").read_bytes(), (directory / "stderr").read_bytes(), trace.read_text()


def check_ownership(trace):
    active = False
    owned = set()
    seen = set()
    for line in trace.splitlines():
        if "__DIRECTORY_READY__" in line:
            active = True
            continue
        if "__DIRECTORY_FINISHED__" in line:
            break
        if not active:
            continue
        result = re.search(r" = (\d+)(?: |$)", line)
        duplicate = re.match(r"fcntl\((\d+), F_DUPFD_CLOEXEC,", line)
        if result and ((line.startswith("openat(") and "O_DIRECTORY" in line) or duplicate):
            if duplicate:
                assert int(duplicate.group(1)) in owned, line
            fd = int(result.group(1))
            assert fd not in owned, ("unclosed descriptor reused", line)
            owned.add(fd)
            seen.add(fd)
        close = re.match(r"close\((\d+)\)", line)
        if close and int(close.group(1)) in seen:
            fd = int(close.group(1))
            assert fd in owned, ("repeated close", line)
            owned.remove(fd)
    assert active and not owned, ("unclosed directory descriptors", owned)


status, out, err, baseline = run("baseline")
assert (status, out, err) == (0, b"ok\n", markers), (status, out, err)
check_ownership(baseline)
counts = collections.Counter()
sites = collections.defaultdict(list)
active = False
private_fd = None
stream_fd = None
for line in baseline.splitlines():
    call = re.match(r"(\w+)\(", line)
    if not call:
        continue
    syscall = call.group(1)
    counts[syscall] += 1
    if "__DIRECTORY_READY__" in line:
        active = True
    elif "__DIRECTORY_FINISHED__" in line:
        active = False
    if not active:
        continue
    key = None
    if syscall == "openat" and "O_DIRECTORY" in line:
        key = "open"
    elif syscall == "fcntl" and "F_DUPFD_CLOEXEC" in line:
        if len(sites["relocate"]) < len(sites["open"]):
            key = "relocate"
        private_fd = int(line.rsplit(" = ", 1)[1])
    elif syscall in ("fstat", "newfstatat") and line.startswith(f"{syscall}({private_fd},"):
        assert private_fd > 9, line
        stream_fd = private_fd
        key = "adopt"
    elif syscall in ("getcwd", "getdents64"):
        key = syscall
    elif syscall == "close" and line.startswith(f"close({stream_fd})"):
        stream_fd = None
        key = "close"
    if key:
        sites[key].append((syscall, counts[syscall]))
assert {key: len(rows) for key, rows in sites.items()} == {
    "open": 2, "relocate": 2, "adopt": 2, "getcwd": 2, "getdents64": 4, "close": 2,
}, dict(sites)

cases = [
    ("open-interrupted", "open", 0, "EINTR", 0, b"ok\n", None),
    ("read-interrupted", "getdents64", 0, "EINTR", 0, b"ok\n", None),
    ("late-open-denied", "open", 1, "EACCES", 0, b"failed\n", None),
    ("late-read-failed", "getdents64", 3, "EIO", 0, b"failed\n", None),
    ("late-cwd-missing", "getcwd", 1, "ENOENT", 0, b"failed\n", None),
    ("adoption-failed", "adopt", 0, "EIO", 0, b"failed\n", None),
    ("open-exhausted", "open", 0, "EMFILE", 1, b"", b"glob: open first"),
    ("relocation-exhausted", "relocate", 0, "EMFILE", 2, b"", b"save descriptor"),
    ("read-exhausted", "getdents64", 3, "ENOMEM", 1, b"", b"glob: read second"),
    ("close-failed", "close", 0, "EIO", 2, b"", b"close directory"),
]
for name, key, index, error, expected_status, expected_out, diagnostic in cases:
    syscall, ordinal = sites[key][index]
    status, out, err, trace = run(name, (syscall, ordinal, error))
    injected = [line for line in trace.splitlines() if "(INJECTED)" in line]
    assert len(injected) == 1 and injected[0].startswith(syscall + "("), (name, injected)
    assert f"= -1 {error} " in injected[0], (name, injected)
    assert "__DIRECTORY_READY__" in trace.split(injected[0])[0], (name, injected)
    assert (status, out) == (expected_status, expected_out), (name, status, out, err)
    if diagnostic is None:
        assert err == markers, (name, err)
    else:
        assert err.startswith(b"__DIRECTORY_READY__\n"), (name, err)
        assert diagnostic in err and b"__DIRECTORY_FINISHED__" not in err, (name, err)
    check_ownership(trace)
    print("ok directory fault " + name)

# Prove that both a missing release and a repeated release fail the ownership check.
close = next(line for line in reversed(baseline.splitlines())
             if line.startswith(f"close({private_fd})")) + "\n"
before, separator, after = baseline.rpartition(close)
assert separator
for name, trace in (("missing close", before + after),
                    ("repeated close", before + close + close + after)):
    try:
        check_ownership(trace)
    except AssertionError:
        pass
    else:
        raise AssertionError("ownership check accepted " + name)
print("ok directory ownership canaries")

# A missed injection is not evidence that the retry/error path worked.
syscall, ordinal = sites["open"][0]
status, out, err, trace = run("injection-canary", (syscall, ordinal + 10000, "EACCES"))
assert (status, out, err) == (0, b"ok\n", markers)
assert "(INJECTED)" not in trace
check_ownership(trace)
print("ok directory fault injection canary")
PY
