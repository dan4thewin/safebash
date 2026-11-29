#!/usr/bin/env python3
"""Run the ordinary spec files in the target kernel, not through user emulation."""

import json
import os
from pathlib import Path
import subprocess
import time


def publish(path, value):
    pending = path.with_suffix(".pending")
    pending.write_text(json.dumps(value) + "\n")
    pending.rename(path)


def main():
    work = Path(os.environ["SASH_QEMU_WORK"])
    control = work / "control"
    plan = json.loads((control / "plan.json").read_text())
    if os.uname().machine != "aarch64":
        raise ValueError("the spec guest is not AArch64")
    if os.getuid() != plan["uid"] or os.getgid() != plan["gid"]:
        raise ValueError("the guest test identity does not match its host")
    if sorted(os.getgroups()) != sorted(plan["groups"]):
        raise ValueError("the guest supplementary groups do not match")
    missing = []
    for tool in plan["tools"]:
        if subprocess.run(["/bin/sh", "-c", 'command -v "$1" >/dev/null', "sh", tool]).returncode:
            missing.append(tool)
    if missing:
        raise ValueError(f"missing guest tools: {', '.join(missing)}")
    publish(control / "ready.json", {
        "machine": os.uname().machine,
        "kernel": os.uname().release,
        "uid": os.getuid(),
        "gid": os.getgid(),
        "groups": os.getgroups(),
    })
    while not (control / "stop").exists():
        for job in sorted((work / "files").glob("file.*")):
            request = job / "request.json"
            if not request.exists() or (job / "result.json").exists():
                continue
            args = json.loads(request.read_text())
            if args["file"] not in plan["files"] or args["mode"] not in ("native", "c"):
                raise ValueError("unselected spec file or mode")
            tsv = Path(args["tsv"]).resolve()
            if work not in tsv.parents:
                raise ValueError("the result TSV is outside shared scratch")
            env = dict(os.environ, SASH_MODE=args["mode"], SPEC_TSV=str(tsv))
            with (job / "output").open("wb") as output:
                result = subprocess.run(
                    ["bash", args["file"]], cwd=work / "repo/spec",
                    env=env, stdin=subprocess.DEVNULL,
                    stdout=output, stderr=subprocess.STDOUT,
                    timeout=plan["timeout"],
                )
            publish(job / "result.json", {"status": result.returncode})
        time.sleep(0.01)
    publish(control / "stopped.json", {"status": 0})


if __name__ == "__main__":
    main()
