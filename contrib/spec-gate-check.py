#!/usr/bin/env python3
"""Exercise the real sweep/gate scripts in disposable, explicitly synthetic fixtures."""

import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile


ROOT = Path(__file__).resolve().parent.parent


def run(root, script, *args, **settings):
    env = {key: value for key, value in os.environ.items()
           if not key.startswith(("SPEC_", "GATE_", "SASH_", "HOOK_", "CONTROL_"))
           and key not in ("NEW", "FLIPS", "RETIRED", "TOTAL", "SKIPS", "SASH")}
    env.update(TMPDIR=str(root / "scratch with spaces"), **settings)
    return subprocess.run(
        ["bash", str(root / script), *args], cwd=root, env=env,
        stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, timeout=30,
    )


def require(condition, message, result=None):
    if not condition:
        raise AssertionError(message + ("\n" + result.stdout if result else ""))


def sql(path, query):
    return subprocess.check_output(["sqlite3", str(path), query], text=True).strip()


def fixture(root, source):
    for name in ("spec", "contrib", "sash/src", "scratch with spaces", "isolated"):
        (root / name).mkdir(parents=True)
    for name in ("spec/run.sh", "spec/schema.sql", "contrib/gate.sh"):
        shutil.copy2(source / name, root / name)
    (root / "spec/clauses.tsv").write_text("gatecontrol.1\t0\tSynthetic gate control\n")
    (root / "sash/src/fixture.rs").write_text('const CODE: &str = "SB5999";\n')
    (root / "spec/checks with spaces.sh").write_text("""#!/bin/bash
plan=1
chk() {
    printf '%s\\t%s\\t%s\\n' "$SASH_MODE:$1" "${CONTROL_STATUS:-passing}" control >> "$SPEC_TSV"
    echo "SB5999 synthetic harness control"
    [[ ${CONTROL_STATUS:-passing} != failing ]]
}
chk gatecontrol.1
""")
    runner = root / "file runner"
    runner.write_text("""#!/usr/bin/env python3
import json, os, subprocess, sys
with open(os.environ["HOOK_LOG"], "a") as stream:
    stream.write(json.dumps(sys.argv[1:]) + "\\n")
if "HOOK_STATUS" in os.environ:
    sys.exit(int(os.environ["HOOK_STATUS"]))
sys.exit(subprocess.call(["bash", sys.argv[2]]))
""")
    runner.chmod(0o755)


def controls(root):
    db = root / "isolated/history with spaces.db"
    state = root / "isolated/gate evidence"
    ordinary = root / "spec.db"
    sql(ordinary, "CREATE TABLE sentinel(value); INSERT INTO sentinel VALUES ('ordinary');")
    before = hashlib.sha256(ordinary.read_bytes()).hexdigest()
    settings = {"SPEC_DB": str(db), "GATE_STATE": str(state), "NEW": "2", "SKIPS": "0"}

    first = run(root, "contrib/gate.sh", **settings)
    require(first.returncode == 0, "fresh all-green history must pass", first)
    require(sql(db, "SELECT COUNT(*) FROM runs") == "2", "isolated history was not used")
    require("historical liveness: 0" in first.stdout, "fixture must really have no past failures")
    require(hashlib.sha256(ordinary.read_bytes()).hexdigest() == before,
            "isolated sweep changed ordinary history")
    require(not (root / "target/gate").exists(), "isolated gate changed ordinary state")

    settings["NEW"] = "0"
    recheck = run(root, "contrib/gate.sh", "--recheck", **settings)
    require(recheck.returncode != 0 and "first-ever ids (NEW): 2, expected 0" in recheck.stdout,
            "a wrong first-ever prediction must fail", recheck)
    settings["NEW"] = "2"
    require(run(root, "contrib/gate.sh", "--recheck", **settings).returncode == 0,
            "the first sweep must be recheckable with an empty previous registry")
    settings["NEW"] = "0"

    failed = run(root, "contrib/gate.sh", CONTROL_STATUS="failing", FLIPS="2", **settings)
    require(failed.returncode != 0 and "failing: 2, expected 0" in failed.stdout
            and "PASS  flips (FLIPS): 2" in failed.stdout,
            "real failed checks must fail and compare against the previous block", failed)
    recovered = run(root, "contrib/gate.sh", FLIPS="2", **settings)
    require(recovered.returncode == 0, "recovery at the same Git hash must pass", recovered)
    require(sql(db, "SELECT COUNT(DISTINCT commit_hash) FROM runs") == "1",
            "control must use one commit for multiple sweeps")
    require(sql(db, "SELECT COUNT(*) FROM runs WHERE test_id LIKE 'control:%'") == "0",
            "comparison controls must never enter measured history")

    expected = root / "expected skips"
    expected.write_text("c:gatecontrol.1\nnative:gatecontrol.1\n")
    settings.update(SKIPS="2", GATE_EXPECTED_SKIPS=str(expected))
    skipped = run(root, "contrib/gate.sh", CONTROL_STATUS="skipped", FLIPS="2", **settings)
    require(skipped.returncode == 0, "explicit expected skips must pass", skipped)
    expected.write_text("c:some_other_id\nnative:gatecontrol.1\n")
    wrong_skips = run(root, "contrib/gate.sh", "--recheck", FLIPS="2", **settings)
    require(wrong_skips.returncode != 0 and "FAIL  exact expected skip ids" in wrong_skips.stdout,
            "the same skip count with a different identity must fail", wrong_skips)

    hook_log = root / "hook.jsonl"
    hook_db = root / "isolated/hook.db"
    hook = {"SPEC_DB": str(hook_db), "SPEC_FILE_RUNNER": str(root / "file runner"),
            "HOOK_LOG": str(hook_log)}
    delegated = run(root, "spec/run.sh", **hook)
    require(delegated.returncode == 0, "file runner must complete", delegated)
    calls = [json.loads(line) for line in hook_log.read_text().splitlines()]
    require(calls == [["native", "checks with spaces.sh"], ["c", "checks with spaces.sh"]],
            "file runner lost a mode or filename boundary")
    require(sql(hook_db, "SELECT COUNT(*) FROM runs") == "2", "delegated rows were not recorded")
    broken = run(root, "spec/run.sh", HOOK_STATUS="125", **hook)
    require(broken.returncode == 125, "infrastructure failure was swallowed", broken)
    require(sql(hook_db, "SELECT COUNT(*) FROM runs") == "2",
            "infrastructure failure fabricated results")
    missing = run(root, "spec/run.sh", SPEC_FILE_RUNNER=str(root / "missing"),
                  SPEC_DB=str(hook_db))
    require(missing.returncode == 2, "missing file runner was ignored", missing)
    unsafe = run(root, "contrib/gate.sh", SPEC_FILE_RUNNER=str(root / "file runner"))
    require(unsafe.returncode == 2, "a file runner may not own ordinary history", unsafe)
    require(hashlib.sha256(ordinary.read_bytes()).hexdigest() == before,
            "runner failures changed ordinary history")

    omitted = run(root, "contrib/gate.sh", HOOK_STATUS="0", **hook,
                  GATE_STATE=str(root / "isolated/omitted"), NEW="0", SKIPS="0")
    require(omitted.returncode != 0 and "rows in the block: 0, expected 2" in omitted.stdout,
            "an omitted check was accepted", omitted)


def main():
    source = Path(sys.argv[1]).resolve() if len(sys.argv) == 2 else ROOT
    (ROOT / "target").mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="spec-gate-control-", dir=ROOT / "target") as tmp:
        root = Path(tmp)
        fixture(root, source)
        controls(root)
    print("spec gate controls: isolated history, bootstrap, flips, skips, runner and omissions pass")


if __name__ == "__main__":
    main()
