#!/usr/bin/env python3
"""Consumer boundary controls using real compiler-produced JSON."""

import argparse
import copy
import json
import os
from pathlib import Path
import re
import subprocess
import sys

from generated import digest, require, run, save_json, succeeded


REMOVE = object()
MUTATIONS = [
    ("future-version", "functions", ("ir_version",), 7, "unsupported: ir_version"),
    ("missing-version", "functions", ("ir_version",), REMOVE, "invalid IR:"),
    ("missing-nullable-handler", "functions", ("program", "err"), REMOVE, "invalid IR:"),
    ("unknown-profile", "functions", ("qualifications", "regex_dialect"), "future", "invalid IR:"),
    ("bypassed-source", "functions", ("validation", "source_taint"), "bypassed", "unsupported:"),
    ("bypassed-ssa", "functions", ("validation", "ssa_taint"), "bypassed", "unsupported:"),
    ("unidentified-node", "functions", ("program", "body", "id"), None, "invalid IR:"),
    ("duplicate-node", "functions", ("program", "body", "id"), 2, "invalid IR:"),
    ("unknown-node", "functions", ("program", "body", "statements", 0, "kind"), "future", "invalid IR:"),
    ("float-id", "functions", ("program", "body", "id"), 1.0, "invalid IR:"),
    ("oversized-id", "functions", ("program", "body", "id"), 2**64, "invalid IR:"),
    ("dangling-scope-node", "functions", ("facts", "node_scopes", 0, "node"), 999999, "invalid IR:"),
    ("dangling-scope", "functions", ("facts", "node_scopes", 0, "value"), 999999, "invalid IR:"),
    ("dangling-binding", "functions", ("facts", "references", 0, "value", "reference", "binding"), "absent", "invalid IR:"),
    ("wrong-reference-role", "functions", ("facts", "references", 0, "value", "role", "kind"), "value", "invalid IR:"),
    ("missing-binding-type", "functions", ("facts", "types", "bindings", 0), REMOVE, "invalid IR:"),
    ("missing-word-type", "functions", ("facts", "types", "scalar_words", 0), REMOVE, "invalid IR:"),
    ("missing-arithmetic-type", "exact", ("facts", "types", "arithmetic_inputs", 0), REMOVE, "invalid IR:"),
    ("wrong-integer-literal", "descriptors", ("facts", "types", "integer_operands", 0, "value", "value"), 9, "invalid IR:"),
    ("overflowing-integer", "descriptors", ("facts", "types", "integer_operands", 0, "value", "value"), 2**63, "invalid IR:"),
    ("underflowing-integer", "descriptors", ("facts", "types", "integer_operands", 0, "value", "value"), -(2**63) - 1, "invalid IR:"),
    ("missing-function-result", "functions", ("facts", "functions", 0, "result"), REMOVE, "invalid IR:"),
    ("missing-operation", "functions", ("facts", "operations", 0), REMOVE, "invalid IR:"),
    ("wrong-operation-name", "functions", ("facts", "operations", 0, "name"), "write", "invalid IR:"),
    ("wrong-builtin-target", "functions", ("facts", "operations", 0, "target", "builtin"), "write", "invalid IR:"),
    ("missing-source-fds", "descriptors", ("facts", "source_fds"), REMOVE, "invalid IR:"),
    ("omitted-source-fd", "descriptors", ("facts", "source_fds"), [1], "invalid IR:"),
    ("missing-capture-result", "captures", ("facts", "native_lowering", "capture_results", 0), REMOVE, "invalid IR:"),
    ("wrong-capture-result", "captures", ("facts", "native_lowering", "capture_results", 0, "value", "result"), {"kind": "value", "type": "int"}, "invalid IR:"),
    ("missing-private-entry", "inputs", ("facts", "native_lowering", "private_initializations"), [], "invalid IR:"),
    ("wrong-call-caller", "inputs", ("facts", "collection_calls", 0, "caller"), "inputs", "invalid IR:"),
    ("wrong-call-position", "inputs", ("facts", "collection_calls", 0, "arguments", 0, "position"), 9, "invalid IR:"),
    ("source-not-bound-name", "inputs", ("facts", "collection_calls", 0, "arguments", 0, "name"), "local_values", "invalid IR:"),
    ("wrong-call-type", "inputs", ("facts", "collection_calls", 0, "arguments", 0, "binding", "type", "element"), "int", "invalid IR:"),
    ("missing-loop-transfer", "control", ("facts", "loop_transfers", 0), REMOVE, "invalid IR:"),
]

UNSUPPORTED = {
    "unused-pipeline": "fn unused { /bin/echo x | /bin/cat }\n"
                       "if /bin/false { unused }\necho safe\n",
    "handler-pipeline": "EXIT { /bin/echo x | /bin/cat }\necho safe\n",
    "nested-body": "str text=$(echo inside; /bin/echo outside)\n"
                   "attest text [[ -n $text ]]\necho \"$text\"\n",
    "unused-default": "fn unused { str text=x; echo \"${text:-fallback}\" }\n"
                      "if /bin/false { unused }\necho safe\n",
    "redirect-operand": "str path=output\necho safe >\"${path:-fallback}\"\n",
    "function-operand": "fn number -> int { return 9 }\necho \"$(number)\"\n",
    "buffer-capture": "fn text { echo x }\nstr value=$(text)\necho \"$value\"\n",
    "regex": "str text=x\nif [[ $text =~ x ]] { echo yes }\n",
    "arithmetic-call": "echo \"$(( (strlen x) ))\"\n",
    "slurp": "str text=$(<missing)\nattest text [[ -n $text ]]\necho \"$text\"\n",
    "jobs": "/bin/true &\n",
    "signals": "signal 2 EXIT\necho safe\n",
    "err-attempt": "fn attempt { /bin/false }\nERR { : attempt }\nfail\n",
    "unknown-signature": "fn unused { echo safe }\necho ready\n",
}


class Suite:
    def __init__(self, options):
        self.options = options
        self.build = options.build.resolve()
        self.build.mkdir(parents=True, exist_ok=True)
        self.results = []

    def case(self, name, action):
        try:
            action()
            self.results.append({"case": name, "result": "pass"})
        except ValueError as error:
            self.results.append({"case": name, "result": "fail", "error": str(error)})

    def refuse(self, name, data, message, located=False):
        errors = []
        for check in (False, True):
            command = [self.options.consumer, *(["--check"] if check else []), "-"]
            result = run(command, self.build / (name + ("-check" if check else "")), data=data)
            require(result.returncode == 1, f"{name}: refusal status {result.returncode}")
            require(not result.stdout, f"{name}: published partial output")
            require(result.stderr.startswith(("sash-to-cpp: " + message).encode()),
                    f"{name}: wrong refusal: {result.stderr!r}")
            if located:
                require(re.search(rb" at [1-9][0-9]*:[1-9][0-9]*", result.stderr),
                        f"{name}: missing source location: {result.stderr!r}")
            errors.append(result.stderr)
        require(errors[0] == errors[1], f"{name}: --check has different admission")

    def source_refusal(self, name, source):
        path = self.build / (name + ".sb")
        path.write_text(source)
        result = run([self.options.sash, path, "--emit-ir"], self.build / (name + "-producer"))
        succeeded(result, name + ": real producer")
        (self.build / (name + ".json")).write_bytes(result.stdout)
        self.refuse(name, result.stdout, "unsupported:", located=True)

    def finish(self):
        save_json(self.build / "results.json", {
            "consumer_sha256": digest(self.options.consumer),
            "producer_sha256": digest(self.options.sash),
            "cases": self.results,
        })
        failures = [item for item in self.results if item["result"] == "fail"]
        require(not failures, "\n".join(item["error"] for item in failures))
        print(f"consumer boundary: {len(self.results)} cases")


def mutated(document, path, value):
    result = copy.deepcopy(document)
    target = result
    for key in path[:-1]:
        target = target[key]
    target[path[-1]]  # A stale test path must not silently add an unrelated field.
    if value is REMOVE:
        del target[path[-1]]
    else:
        target[path[-1]] = value
    return json.dumps(result).encode()


def positive(suite, name, path):
    expected = path.with_suffix(".cpp").read_bytes()
    result = run([suite.options.consumer, path], suite.build / (name + "-path"))
    succeeded(result, name)
    require(result.stdout == expected and not result.stderr, name + ": translation changed")
    result = run([suite.options.consumer, "--check", "-"], suite.build / (name + "-stdin"),
                 data=path.read_bytes())
    succeeded(result, name + ": --check")
    require(not result.stdout and not result.stderr, name + ": --check output")


def cli_controls(suite, data):
    binary = suite.options.consumer
    source = suite.build / "input with spaces.json"
    source.write_bytes(data)
    translated = run([binary, source], suite.build / "file-spaces")
    succeeded(translated, "path with spaces")
    non_utf8 = os.fsencode(suite.build) + b"/input-\xff.json"
    with open(non_utf8, "wb") as stream:
        stream.write(data)
    result = subprocess.run([os.fsencode(binary), non_utf8], capture_output=True, timeout=10)
    require(result.returncode == 0 and result.stdout == translated.stdout and not result.stderr,
            "non-UTF-8 input pathname")
    for index, args in enumerate(([], ["--unknown"], ["--check"], [source, source])):
        result = run([binary, *args], suite.build / f"usage-{index}")
        require(result.returncode == 1 and not result.stdout
                and result.stderr.startswith(b"sash-to-cpp: usage:"), "usage refusal")
    result = run([binary, "--help"], suite.build / "help")
    require(result.returncode == 0 and result.stdout.startswith(b"usage:")
            and not result.stderr, "help output")
    result = run([binary, suite.build / "does-not-exist.json"], suite.build / "missing-file")
    require(result.returncode == 1 and not result.stdout
            and b"does-not-exist.json" in result.stderr, "input error")

    read_fd, write_fd = os.pipe()
    os.close(read_fd)
    try:
        result = subprocess.run([binary, source], stdout=write_fd, stderr=subprocess.PIPE,
                                timeout=10)
        require(result.returncode == 1 and result.stderr == b"", "quiet EPIPE")
    finally:
        os.close(write_fd)
    with open("/dev/full", "wb") as full:
        result = subprocess.run([binary, source], stdout=full, stderr=subprocess.PIPE,
                                timeout=10)
    require(result.returncode == 1 and result.stderr.startswith(b"sash-to-cpp: stdout:")
            and b"panicked" not in result.stderr, "non-panicking failed stdout delivery")
    result = subprocess.run([binary, source], stderr=subprocess.PIPE, timeout=10,
                            preexec_fn=lambda: os.close(1))
    require(result.returncode == 0 and not result.stderr, "closed stdout discard")


def objects(value):
    if isinstance(value, dict):
        yield value
        for child in value.values():
            yield from objects(child)
    elif isinstance(value, list):
        for child in value:
            yield from objects(child)


def related_controls(suite, documents):
    document = copy.deepcopy(documents["tail-write"])
    nodes = list(objects(document["program"]))
    variable = next(node for node in nodes if node.get("kind") == "arith_var")
    fresh_id = max(node.get("id", 0) for node in nodes) + 1
    variable.update(kind="arith_assign", value={
        "id": fresh_id, "kind": "arith_literal", "value": 2, "origin": {"kind": "generated"},
    })
    facts = document["facts"]
    scope = next(row["value"] for row in facts["node_scopes"] if row["node"] == variable["id"])
    facts["node_scopes"].append({"node": fresh_id, "value": scope})
    reference = next(row for row in facts["references"] if row["node"] == variable["id"])
    reference["value"]["role"] = {"kind": "target"}
    suite.refuse("mutation-used-as-value", json.dumps(document).encode(),
                 "unsupported: arithmetic mutation used as a value")

    document = copy.deepcopy(documents["inputs"])
    intrinsic = next(op for op in document["facts"]["operations"] if op["name"] == "arg")
    require(intrinsic["target"]["denotation"] == "string", "arg result control shape changed")
    intrinsic["target"]["denotation"] = "int"
    suite.refuse("wrong-intrinsic-result", json.dumps(document).encode(), "invalid IR:")

    document = copy.deepcopy(documents["functions"])
    document["facts"]["references"].append(copy.deepcopy(document["facts"]["references"][0]))
    suite.refuse("duplicate-reference-fact", json.dumps(document).encode(), "invalid IR:")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--corpus", type=Path, required=True)
    parser.add_argument("--build", type=Path, required=True)
    parser.add_argument("--sash", type=Path, required=True)
    parser.add_argument("--consumer", type=Path, required=True)
    options = parser.parse_args()
    options.sash = options.sash.resolve()
    options.consumer = options.consumer.resolve()
    suite = Suite(options)
    manifest = json.loads((options.corpus / "manifest.json").read_text())
    require(manifest["state"] == "complete", "positive corpus is incomplete")
    documents = {}
    for name in manifest["fixtures"]:
        path = options.corpus / (name + ".json")
        require(digest(path) == manifest["fixtures"][name]["json"], name + ": changed JSON")
        documents[name] = json.loads(path.read_bytes())
        suite.case("positive-" + name, lambda: positive(suite, name, path))
    for name, fixture, path, value, message in MUTATIONS:
        data = mutated(documents[fixture], path, value)
        suite.case(name, lambda: suite.refuse(name, data, message))
    data = json.dumps(documents["functions"]).encode()
    for name, bad in (
        ("invalid-json", b"{"),
        ("trailing-json", data + b"{}"),
        ("duplicate-root-field", data.replace(b'"ir_version": 6', b'"ir_version": 6, "ir_version": 6', 1)),
        ("duplicate-nested-field", data.replace(b'"id": 1', b'"id": 1, "id": 1', 1)),
        ("unknown-field", data[:-1] + b', "future": true}'),
    ):
        require(bad != data, name + ": mutation did not apply")
        suite.case(name, lambda: suite.refuse(name, bad, "invalid IR:"))
    for name, source in UNSUPPORTED.items():
        suite.case(name, lambda: suite.source_refusal(name, source))
    suite.case("related-facts", lambda: related_controls(suite, documents))
    suite.case("cli-delivery", lambda: cli_controls(suite, data))
    suite.finish()


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, subprocess.TimeoutExpired) as error:
        print(f"consumer boundary: {error}", file=sys.stderr)
        sys.exit(1)
