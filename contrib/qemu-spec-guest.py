#!/usr/bin/env python3
"""Run guest-local compiler operations and specs under the actual ARM kernel."""

import importlib.util
import json
import os
from pathlib import Path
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
    definition = importlib.util.spec_from_file_location(
        "qemu_spec", Path(__file__).with_name("qemu-spec.py"))
    module = importlib.util.module_from_spec(definition)
    definition.loader.exec_module(module)
    module.subreaper()
    bridge = None
    try:
        if plan["compiler_location"] == "guest":
            publish(control / "compiler-inputs.json", module.compiler_inputs(work))
            module.check_tools(plan["compiler_tools"], dict(os.environ, PATH=module.SYSTEM_PATH), "guest")
            module.build_target_helpers(plan["server"], work, work / "repo/sash-rt/csrc")
            command_root = Path(plan["command_root"]) if plan["command_root"] is not None else None
            bridge = module.Bridge(
                plan["server"], work.parent, command_root,
                work / "repo/sash-rt/target/release/libsash_rt.a",
            )
        if plan["target"] == "aarch64":
            module.check_tools(
                plan["tools"], module.runtime_environment(work, plan["target_path"]), "guest")
        publish(control / "ready.json", {
            "machine": os.uname().machine,
            "kernel": os.uname().release,
            "uid": os.getuid(),
            "gid": os.getgid(),
            "groups": os.getgroups(),
        })
        while not (control / "stop").exists():
            if bridge is not None:
                bridge.step(None)
            for job in sorted((work / "files").glob("file.*")):
                request = job / "request.json"
                if not request.exists() or (job / "result.json").exists():
                    continue
                args = json.loads(request.read_text())
                if (args["file"] not in {*plan["files"], *module.HOST_FILES}
                        or args["mode"] not in ("native", "c")):
                    raise ValueError("unselected spec file or mode")
                if module.file_context(plan, args["file"])[0] != "guest":
                    raise ValueError("spec file belongs to the host kernel")
                tsv = Path(args["tsv"]).resolve()
                if work not in tsv.parents:
                    raise ValueError("the result TSV is outside shared scratch")
                with (job / "output").open("wb") as output:
                    result = module.run_spec(
                        plan, args["file"], args["mode"], tsv, work, output, bridge)
                publish(job / "result.json", {"status": result})
            time.sleep(0.002)
    finally:
        if bridge is not None:
            publish(control / "bridge-result.json", bridge.report())
        children = module.reap_children()
        publish(control / "owned-children.json", {
            "machine": os.uname().machine, "terminated": children,
            "surviving": [pid for pid in children if Path(f"/proc/{pid}").exists()],
        })
        if children:
            raise ValueError("spec execution left orphaned guest helpers; they were terminated")
    publish(control / "stopped.json", {"status": 0})


if __name__ == "__main__":
    main()
