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

from generated import WIRE_VERSION, digest, require, run, save_json, succeeded


REMOVE = object()
MUTATIONS = [
    ("future-version", "functions", ("ir_version",), WIRE_VERSION + 1, "unsupported: ir_version"),
    ("previous-version", "functions", ("ir_version",), WIRE_VERSION - 1, "unsupported: ir_version"),
    ("missing-version", "functions", ("ir_version",), REMOVE, "invalid IR:"),
    ("missing-nullable-handler", "functions", ("program", "err"), REMOVE, "invalid IR:"),
    ("unknown-profile", "functions", ("qualifications", "lowering_observations"), "future", "invalid IR:"),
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
    ("missing-capture-result-field", "captures", ("facts", "native_lowering", "capture_results"), REMOVE, "invalid IR:"),
    ("wrong-capture-result", "captures", ("facts", "native_lowering", "capture_results", 0, "value", "result"), {"kind": "value", "type": "int"}, "invalid IR:"),
    ("wrong-capture-value-type", "captures", ("facts", "native_lowering", "capture_results", 2, "value", "result", "type"), "string", "invalid IR: native capture result disagrees with checked source"),
    ("missing-private-entry-field", "inputs", ("facts", "native_lowering", "private_initializations"), REMOVE, "invalid IR:"),
    ("dangling-private-entry-origin", "inputs", ("facts", "native_lowering", "private_initializations", 0, "body_origin"), 999999, "invalid IR:"),
    ("missing-handler-input-field", "terminal", ("facts", "native_lowering", "handler_inputs"), REMOVE, "invalid IR:"),
    ("unexpected-exit-inputs", "absent-handlers", ("facts", "native_lowering", "handler_inputs"), [{"handler": "exit", "inputs": []}], "invalid IR: EXIT input presence disagrees with handler presence"),
    ("unexpected-err-inputs", "absent-handlers", ("facts", "native_lowering", "handler_inputs"), [{"handler": "err", "inputs": []}], "invalid IR: ERR input presence disagrees with handler presence"),
    ("wrong-call-caller", "inputs", ("facts", "collection_calls", 0, "caller"), "inputs", "invalid IR:"),
    ("wrong-call-position", "inputs", ("facts", "collection_calls", 0, "arguments", 0, "position"), 9, "invalid IR:"),
    ("source-not-bound-name", "inputs", ("facts", "collection_calls", 0, "arguments", 0, "name"), "local_values", "invalid IR:"),
    ("wrong-call-type", "inputs", ("facts", "collection_calls", 0, "arguments", 0, "binding", "type", "element"), "int", "invalid IR:"),
    ("missing-loop-transfer", "control", ("facts", "loop_transfers", 0), REMOVE, "invalid IR:"),
    ("missing-isolated-captures", "functions", ("facts", "isolated_captures"), REMOVE, "invalid IR:"),
    ("dangling-isolated-capture", "functions", ("facts", "isolated_captures"), [999999], "invalid IR:"),
    ("missing-parameters", "functions", ("program", "body", "statements", 1, "parameters"), REMOVE, "invalid IR:"),
    ("missing-scalar-parameters", "functions", ("facts", "functions", 0, "scalars", "parameters"), REMOVE, "invalid IR:"),
    ("missing-stage-redirects", "pipeline-redirects", ("facts", "native_lowering", "stage_redirects"), REMOVE, "invalid IR:"),
    ("dangling-stage-redirect", "pipeline-redirects", ("facts", "native_lowering", "stage_redirects", 0, "node"), 999999, "invalid IR:"),
    ("wrong-stage-redirect-source", "pipeline-redirects", ("facts", "native_lowering", "stage_redirects", 0, "value", "source", "node"), 999999, "invalid IR:"),
    ("wrong-stage-redirect-origin", "pipeline-redirects", ("facts", "native_lowering", "stage_redirects", 0, "value", "source", "origin", "start_column"), 999999, "invalid IR:"),
    ("wrong-stage-redirect-count", "pipeline-redirects", ("facts", "native_lowering", "stage_redirects", 0, "value", "parent_targets"), [], "invalid IR:"),
    ("unknown-stage-redirect-timing", "pipeline-redirects", ("facts", "native_lowering", "stage_redirects", 0, "value", "timing"), "later", "invalid IR:"),
    ("nonboolean-stage-redirect-target", "pipeline-redirects", ("facts", "native_lowering", "stage_redirects", 0, "value", "parent_targets"), ["yes"], "invalid IR:"),
    ("late-stage-parent-target", "pipeline-redirect-executing-target", ("facts", "native_lowering", "stage_redirects", 0, "value", "parent_targets"), [True, False], "invalid IR:"),
    ("missing-exec-targets", "job-resolved-exec", ("facts", "native_lowering", "exec_targets"), REMOVE, "invalid IR:"),
    ("missing-exec-target", "job-resolved-exec", ("facts", "native_lowering", "exec_targets", 0), REMOVE, "invalid IR:"),
    ("wrong-exec-target-source", "job-resolved-exec", ("facts", "native_lowering", "exec_targets", 0, "value", "source", "node"), 999999, "invalid IR:"),
    ("empty-exec-target", "job-resolved-exec", ("facts", "native_lowering", "exec_targets", 0, "value", "path"), "", "invalid IR:"),
    ("nul-exec-target", "job-resolved-exec", ("facts", "native_lowering", "exec_targets", 0, "value", "path"), "/bin/true\0ignored", "invalid IR:"),
    ("omitted-close-fd", "persistent-descriptors", ("facts", "source_fds"), [0, 1, 2, 3, 9], "invalid IR:"),
    ("retired-capture-scope", "functions", ("facts", "scopes", 1, "owner"), {"kind": "capture"}, "invalid IR:"),
]

REFUSALS = {
    "arithmetic-call-in-capture": "unsupported: arithmetic function/intrinsic call",
    "named-parameters": "unsupported: named function parameters",
    "trace-notes": "unsupported: NB trace notes",
    "command-group": "unsupported: command groups",
    "cfor-body-group": "unsupported: command groups",
}

UNSUPPORTED = {
    "arithmetic-call-in-capture": "fn number -> int { /bin/echo inside; return 7 }\n"
                                  "str text=\"prefix$(echo $(( (number) )))\"\n"
                                  "attest text [[ -n $text ]]\necho \"$text\"\n",
    "arithmetic-call": "echo \"$(( (strlen x) ))\"\n",
    "arithmetic-default": "str value=\"\"\necho \"$(( ${value:-3} + 1 ))\"\n",
    "signals": "signal 2 EXIT\necho safe\n",
    "err-attempt": "fn attempt { /bin/false }\nERR { : attempt }\nfail\n",
    # Source { … } groups are retired (SB4082); an arithmetic comma statement
    # is the remaining producer of a group node.
    "command-group": "int a=0\n(( a=1, a+=1 ))\n",
    "isolated-capture": "fn child { echo isolated }\nstr text=$(exec child)\n"
                        "attest text [[ -n $text ]]\necho \"$text\"\n",
    "named-parameters": "fn greet(who) { echo \"hello $who\" }\ngreet world\n",
    "trace-notes": "NB note\necho hi\n",
    "cfor-body-group": "int a=0\nint index=0\nfor (( index=0; index<1; index+=1 )) {\n"
                       "    (( a=1, a+=1 ))\n}\n",
}


class Suite:
    def __init__(self, options):
        self.options = options
        self.build = options.build.resolve()
        self.build.mkdir(parents=True, exist_ok=True)
        self.results = []
        self.consumer = [options.consumer, "--regex-validator", options.regex_validator]

    def case(self, name, action):
        try:
            action()
            self.results.append({"case": name, "result": "pass"})
        except ValueError as error:
            self.results.append({"case": name, "result": "fail", "error": str(error)})

    def refuse(self, name, data, message, located=False, validator=None):
        errors = []
        validator = self.options.regex_validator if validator is None else validator
        for check in (False, True):
            command = [self.options.consumer, "--regex-validator", validator,
                       *(["--check"] if check else []), "-"]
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

    def source_ir(self, name, source):
        path = self.build / (name + ".sb")
        path.write_text(source)
        result = run([self.options.sash, path, "--emit-ir", "--skip-regex-validation"],
                     self.build / (name + "-producer"))
        succeeded(result, name + ": real producer")
        (self.build / (name + ".json")).write_bytes(result.stdout)
        return result.stdout

    def source_refusal(self, name, source, message="unsupported:"):
        self.refuse(name, self.source_ir(name, source), message, located=True)

    def finish(self):
        save_json(self.build / "results.json", {
            "consumer_sha256": digest(self.options.consumer),
            "producer_sha256": digest(self.options.sash),
            "regex_validator_sha256": digest(self.options.regex_validator),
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


def capture_schema_controls(suite, original):
    for name in ("missing-capture-producer", "retired-capture-body"):
        document = copy.deepcopy(original)
        capture = next(node for node in objects(document["program"])
                       if node.get("kind") == "command_substitution")
        producer = capture.pop("producer")
        if name == "retired-capture-body":
            capture["body"] = {
                "id": producer["id"],
                "statements": [producer],
                "origin": producer["origin"],
            }
        data = json.dumps(document).encode()
        suite.case(name, lambda: suite.refuse(name, data, "invalid IR:"))


def conversion_controls(suite, documents):
    for kind, fixture in (
        ("ordinary", "collection-pairs"),
        ("slot", "collection-pairs-contexts"),
        ("arguments", "collection-pairs-contexts"),
    ):
        document = copy.deepcopy(documents[fixture])
        references = {row["node"]: row["value"]["reference"]
                      for row in document["facts"]["references"]}
        values = document["facts"]["types"]["assignment_values"]
        row = next(row for row in values
                   if row["value"]["kind"] == "collection"
                   and row["value"]["from_array"] is not None
                   and references[row["node"]]["kind"] == kind)
        row["value"]["from_array"] = "empty" if kind == "ordinary" else "A"
        name = "conversion-source-" + kind
        data = json.dumps(document).encode()
        suite.case(name, lambda: suite.refuse(
            name, data, "invalid IR: conversion source/reference disagreement"))
    for field, value in (("collection", "map"), ("scalar_or_element", "int")):
        document = copy.deepcopy(documents["collection-pairs"])
        binding = next(row for row in document["facts"]["types"]["bindings"]
                       if row["binding"] == "pairs")
        binding[field] = value
        name = "conversion-source-type-" + field
        data = json.dumps(document).encode()
        suite.case(name, lambda: suite.refuse(
            name, data, "invalid IR: map conversion source is not a string array"))


def positive(suite, name, path, data=None):
    expected = path.with_suffix(".cpp").read_bytes()
    result = run([*suite.consumer, path if data is None else "-"],
                 suite.build / (name + "-path"), data=data)
    succeeded(result, name)
    require(result.stdout == expected and not result.stderr, name + ": translation changed")
    result = run([*suite.consumer, "--check", "-"], suite.build / (name + "-stdin"),
                 data=path.read_bytes() if data is None else data)
    succeeded(result, name + ": --check")
    require(not result.stdout and not result.stderr, name + ": --check output")


def shared_source_support(suite, document):
    result = run([*suite.consumer, "-"], suite.build / "shared-source-support",
                 data=json.dumps(document).encode())
    succeeded(result, "shared source support")
    require(b'#include "sash/source.hpp"\n' in result.stdout,
            "generated program does not include shared source support")
    require(not re.search(rb"^(?:template <|struct Source|enum class TransferKind\b)",
                          result.stdout, re.MULTILINE),
            "generated program still embeds generic source support definitions")


def source_name_controls(suite, documents):
    outputs = {}
    for name in ("functions", "source-names", "source-name-scopes"):
        result = run([*suite.consumer, "-"], suite.build / ("names-" + name),
                     data=json.dumps(documents[name]).encode())
        succeeded(result, name + ": readable source names")
        require(not result.stderr, name + ": naming diagnostics")
        outputs[name] = result.stdout

    functions = outputs["functions"]
    require(b"std::string shared{};" in functions,
            "ordinary global name is not preserved")
    require(b"static void forward_void(" in functions,
            "ordinary underscore-containing function name is not preserved")
    require(functions.count(b"std::string same{};") == 2,
            "independent function scopes cannot reuse their source local name")

    names = outputs["source-names"]
    for name in ("display_name", "remove", "EOF", "errno", "class_", "temp0", "_lower"):
        require(("std::string " + name + "{};").encode() in names,
                name + ": ordinary source spelling was unnecessarily changed")
    for name in ("show_name", "same_name", "begin", "main", "NULL"):
        require(("static void " + name + "(").encode() in names,
                name + ": source function spelling was unnecessarily changed")
    require(b"auto temp0 " not in names, "temporary shadows the source global temp0")

    scopes = outputs["source-name-scopes"]
    require(scopes.count(b"std::string local_value{};") == 2,
            "function-local source names were not reused")
    require(scopes.count(b"std::string capture_local{};") == 2,
            "sibling captures cannot reuse their private source name")
    for name in ("temp1", "temp2", "temp3"):
        require(("auto " + name + " ").encode() not in scopes,
                name + ": temporary shadows a function/capture/predicate binding")
    for name in ("array_element", "attest_element"):
        require(("for (const auto& " + name + " :").encode() not in scopes,
                name + ": generated traversal shadows a source binding")
    require(b"auto reader_result =" not in scopes,
            "reader result shadows a source binding")
    require(b"sash::LineReader& reader)" not in scopes,
            "reader callback parameter shadows its source target")


def expression_controls(suite, document):
    result = run([*suite.consumer, "-"], suite.build / "readable-expressions",
                 data=json.dumps(document).encode())
    succeeded(result, "readable expressions")
    require(not result.stderr, "expression translation emitted diagnostics")
    code = result.stdout
    for assignment in (
            b'user = std::string("reader", 6);',
            b'log = (std::string("/home/", 6) + user + std::string("/.log/", 6)'
            b' + host + std::string("-tnl", 4));',
            b"copy = log;",
            b"next = sash::add(count, INT64_C(4));",
            b"doubled = sash::mul(sash::add(count, INT64_C(4)), INT64_C(2));"):
        require(assignment in code, "unnecessarily materialized expression: " +
                assignment.decode())
    require(b"std::vector<std::string>{log, copy, std::to_string(next), bytes}" in code,
            "fixed output arguments were not rendered as an ordered initializer list")
    require(b"::sash_generated::show(std::vector<std::string>{user, host})" in code,
            "ordinary function arguments were unnecessarily materialized")
    require(b'std::string("A\\000B", 3)' in code,
            "direct literal lost counted NUL bytes")
    for name in (b"lazy", b"shorted"):
        assignment = re.search(rb"^\s*" + name + rb" = (.+);$", code, re.MULTILINE)
        require(assignment is not None and b"sash::div(" in assignment[1]
                and b"[&]" not in assignment[1],
                "simple lazy expression acquired a statement lambda")
    require(b".push_back(" not in code and b" += " not in code,
            "simple words still use incremental construction")


def control_translation(suite, name, document):
    result = run([*suite.consumer, "-"], suite.build / ("shape-" + name),
                 data=json.dumps(document).encode())
    succeeded(result, name + ": readable control flow")
    require(not result.stderr, name + ": control translation emitted diagnostics")
    return result.stdout


def ordinary_control(suite, document):
    code = control_translation(suite, "readable-control", document)
    for signature in (
            b"static void walk()",
            b"static std::int64_t number()",
            b"static SourceStatus verdict()",
            b"static void count_items([[maybe_unused]] sash::Array<std::string>& slot0)"):
        require(signature in code, "unnecessary scalar arguments: " + signature.decode())
    for call in (b"::sash_generated::walk()", b"::sash_generated::number()",
                 b"::sash_generated::verdict()", b"::sash_generated::count_items(values)"):
        require(call in code, "call does not match the source-shaped signature")
    require(re.search(rb"for \(index = [^\n;]+; [^\n;]*index < [^\n;]+;"
                      rb" index = sash::add\(index, [^\n]+\)\) \{", code),
            "ordinary C-for sections moved out of their header")
    require(re.search(rb"while \(source_test\([^\n]*remaining > [^\n]+\) \{", code),
            "ordinary while condition moved out of its header")
    require(re.search(rb"while \(!\([^\n]*remaining >= [^\n]+\) \{", code),
            "until condition is not a recognizable negated while header")
    require(not re.search(rb"while \(source_test\(!", code),
            "until condition projects a negated status over its own")
    require(b"continue;" in code and b"break;" in code,
            "ordinary loop transfers are not structured")
    require(b"std::int64_t index{};" in code, "fresh function-local initialization lost")
    for scaffolding in (b"SourceTransfer", b"TransferKind::", b"goto loop_",
                        b"while (true)", b"for (;;)", b"& arguments"):
        require(scaffolding not in code,
                "ordinary functions carry unnecessary machinery: " + scaffolding.decode())


def report_control(suite, document):
    code = control_translation(suite, "readable-report", document)
    require(b"static void emit_report()" in code and
            b"::sash_generated::emit_report();" in code,
            "report function/call lost its natural signature")
    require(b'report_file = (report_dir + std::string("/daily.txt", 10));' in code,
            "report path acquired unnecessary construction steps")
    require(re.search(rb"for \(item = [^\n;]+; [^\n;]*item <= [^\n;]+;"
                      rb" item = sash::add\(item, [^\n]+\)\) \{", code),
            "report traversal lost its structured header")
    require(b"if (source_test(" in code and b"continue;" in code and
            b"total = sash::add(total, item);" in code,
            "report selection or checked accumulation lost its source shape")
    require(b'std::vector<std::string>{(report_file + std::string(":", 1)),'
            b' std::to_string(total)}' in code,
            "report output arguments were unnecessarily staged")
    for scaffolding in (b"SourceTransfer", b"TransferKind::", b"goto loop_",
                        b"while (true)", b"for (;;)", b".push_back("):
        require(scaffolding not in code,
                "simple report carries unnecessary machinery: " + scaffolding.decode())


def reader_header_control(suite, documents):
    pipeline = control_translation(suite, "readers", documents["readers"])
    require(b"if (sash::readline(local_line)) {" in pipeline,
            "stdin reader condition was unnecessarily materialized")
    headers = re.findall(rb"while \([A-Za-z_][A-Za-z_0-9]*\.readline\((\w+)\)\) \{",
                         pipeline)
    require(set(headers) == {b"outer", b"head"},
            "pipeline readers lost direct lexical loop headers")
    stdin = control_translation(suite, "reader-stdin", documents["reader-stdin"])
    require(b"if (sash::readline(blank)) {" in stdin,
            "standalone reader condition acquired a statement lambda")
    require(b"(void)(sash::readline(first));" in stdin,
            "unused reader verdict acquired temporary storage or lost execution")


def effectful_control(suite, document):
    code = control_translation(suite, "control-header-effects", document)
    # DD143: a condition holds one producer, so a header effect is the call
    # itself, and a transfer can only be in the body.
    require(re.search(rb"while \(\[&\]\(\) -> bool \{\s*"
                      rb"[^\n]*::sash_generated::advance_attempts\(\);", code),
            "condition call effects are not kept inside the repeated header")
    require(b"while (true)" not in code and
            re.search(rb"while \(\[&\]\(\) -> bool \{\s*"
                      rb"[^\n]*::sash_generated::advance_step\(\);", code),
            "a body transfer moved its condition out of the natural header")
    require(re.search(rb"while \(source_test\([^\n]*hits[^\n]*&& \(\[&\]", code),
            "lazy condition work moved out of the reached operand")
    require(re.search(rb"for \(index = [^\n;]+, sum = [^\n;]+;"
                      rb"[^\n;]+; index = sash::add\([^\n]+, sum = sash::add\(", code),
            "ordered multi-write C-for sections lost their header")
    require(b"SourceTransfer" not in code and b"goto loop_" not in code,
            "header effects introduced unnecessary transfer machinery")


def counted_control(suite, documents):
    code = control_translation(suite, "control-counted", documents["control-counted"])
    for kind in (b"Break", b"Continue"):
        targets = re.findall(rb"goto loop_" + kind + rb"_(\d+);", code)
        require(targets, "counted transfer lost its lexical destination")
        for target in targets:
            require(code.count(b"loop_" + kind + b"_" + target + b":;") == 1,
                    "counted transfer does not have one matching destination")
    require(b"continue;" in code and b"SourceTransfer" not in code,
            "same-scope counted transfers unnecessarily use pending callback state")
    reader = control_translation(suite, "reader-transfers", documents["reader-transfers"])
    require(reader.count(b"SourceTransfer pending;") == 2,
            "pending state is not confined to bodies crossing reader callbacks")
    require(b"pending = {TransferKind::Return" in reader and
            b"pending = {TransferKind::Continue" in reader and
            b"pending = {TransferKind::Break" in reader,
            "reader callback transfers were replaced by direct C++ transfers")


def source_entry_control(suite, name, document):
    require(document["facts"]["native_lowering"]["private_initializations"],
            name + ": private-entry control has no native initializations")
    data = mutated(document, ("facts", "native_lowering", "private_initializations"), [])
    expected = (suite.options.corpus / (name + ".cpp")).read_bytes()
    result = run([*suite.consumer, "-"], suite.build / (name + "-source-entry"), data=data)
    succeeded(result, name + ": source-owned private entry")
    require(result.stdout == expected and not result.stderr,
            name + ": native initializations changed generated C++")
    result = run([*suite.consumer, "--check", "-"],
                 suite.build / (name + "-source-entry-check"), data=data)
    succeeded(result, name + ": source-owned private-entry check")
    require(not result.stdout and not result.stderr, name + ": private-entry check output")


def source_capture_control(suite, name, document):
    require(document["facts"]["native_lowering"]["capture_results"],
            name + ": capture control has no native results")
    data = mutated(document, ("facts", "native_lowering", "capture_results"), [])
    positive(suite, name + "-source-capture", suite.options.corpus / (name + ".json"), data)


def source_reader_control(suite, name, document):
    require(any(item["fact"]["kind"] == "pipeline"
                and item["fact"]["capture"]["kind"] == "reader"
                for item in document["facts"]["native_lowering"]["observations"]),
            name + ": reader control has no native launch")
    data = mutated(document, ("facts", "native_lowering", "observations"), [])
    positive(suite, name + "-source-reader", suite.options.corpus / (name + ".json"), data)


def source_reader_refusal(suite, document):
    changed = copy.deepcopy(document)
    completions = [item["fact"] for item in changed["facts"]["native_lowering"]["observations"]
                   if item["fact"]["kind"] == "pipeline_finish"
                   and not item["fact"]["preserve_status"]]
    require(completions, "reader verdict control has no normal completion")
    for completion in completions:
        completion["verdict_joins"] = not completion["verdict_joins"]
    suite.refuse("reader-source-verdicts", json.dumps(changed).encode(),
                 "invalid IR: reader completion disagrees with source")


def source_handler_control(suite, name, document):
    require(document["facts"]["native_lowering"]["handler_inputs"],
            name + ": handler control has no native inputs")
    data = mutated(document, ("facts", "native_lowering", "handler_inputs"), [])
    positive(suite, name + "-source-handler", suite.options.corpus / (name + ".json"), data)


def source_handler_imports(suite, document):
    require(document["facts"]["binding_properties"]["err_imports"],
            "handler import control has no ERR imports")
    changed = copy.deepcopy(document)
    changed["facts"]["native_lowering"]["handler_inputs"] = []
    changed["facts"]["binding_properties"]["err_imports"] = None
    suite.refuse("source-handler-imports", json.dumps(changed).encode(),
                 "invalid IR: ERR import presence disagrees with handler presence")


def source_capture_refusals(suite, document):
    capture = document["facts"]["native_lowering"]["capture_results"][0]["node"]
    index = next(i for i, row in enumerate(document["facts"]["acquisitions"])
                 if row["node"] == capture)
    document = copy.deepcopy(document)
    document["facts"]["native_lowering"]["capture_results"] = []
    path = ("facts", "acquisitions", index)
    for name, target, value, message in (
        ("missing-source-capture-acquisition", path, REMOVE,
         "invalid IR: missing checked capture acquisition"),
        ("unresolved-source-capture-acquisition", (*path, "value", "classification"),
         {"kind": "unresolved"}, "invalid IR: capture acquisition is not a value or output"),
    ):
        data = mutated(document, target, value)
        suite.case(name, lambda: suite.refuse(name, data, message))


def build_helper_controls(suite):
    directory = suite.build / "mk-helper-selection"
    tools = directory / "tools"
    tools.mkdir(parents=True, exist_ok=True)
    (directory / "mkfile").write_bytes(Path("mkfile").read_bytes())
    for name in ("cargo", "noop", "python3"):
        path = tools / name
        path.write_text("#!/bin/sh\n" + (
            "printf '%s\\n' \"$@\"\n" if name == "python3" else "exit 0\n"
        ))
        path.chmod(0o755)
    environment = dict(os.environ, PATH=str(tools) + os.pathsep + os.environ["PATH"])

    def selected(override):
        command = ["mk", "-p", "1", "-q", "BUILD=selected",
                   "CXX=./tools/noop", "AR=./tools/noop"]
        if override is not None:
            command.append("REGEX_VALIDATOR=" + override)
        name = "explicit" if override is not None else "default"
        result = run([*command, "generate", "consumer-test"], directory / name,
                     cwd=directory, env=environment)
        succeeded(result, "mk helper selection")
        words = result.stdout.decode().splitlines()
        helpers = [words[i + 1] for i, word in enumerate(words)
                   if word == "--regex-validator"]
        expected = override if override is not None else "selected/sash-regex-check"
        require(helpers == [expected, expected],
                f"mk {name} validator: expected both recipes to use {expected!r}, got {helpers!r}")

    suite.case("mk-selected-validator", lambda: selected(None))
    suite.case("mk-explicit-validator", lambda: selected("target helper"))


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


def scalar_attest_controls(suite, documents):
    document = documents["attest-convert-values"]
    facts = document["facts"]
    nodes = {node["id"]: node for node in objects(document["program"]) if "id" in node}
    references = facts["references"]
    subject = next(i for i, row in enumerate(references)
                   if row["value"]["reference"].get("binding") == "source"
                   and row["value"]["role"]["kind"] == "attest_subject")
    assignment = next(node for node in nodes.values() if node["kind"] == "arith_assign")
    target = next(i for i, row in enumerate(references) if row["node"] == assignment["id"])
    read = next(i for i, row in enumerate(facts["types"]["arithmetic_inputs"])
                if nodes[row["node"]].get("name") == "source")
    for name, path, value, message in (
        ("subject-role", ("facts", "references", subject, "value", "role", "kind"), "value",
         "literal binding operand has a value role"),
        ("missing-subject", ("facts", "references", subject), REMOVE,
         "missing binding reference"),
        ("missing-target", ("facts", "references", target), REMOVE,
         "missing binding reference"),
        ("missing-read-type", ("facts", "types", "arithmetic_inputs", read), REMOVE,
         "missing or contradictory arithmetic input type"),
        ("unknown-read-type", ("facts", "types", "arithmetic_inputs", read, "value"), None,
         "missing or contradictory arithmetic input type"),
        ("conflicting-read-type", ("facts", "types", "arithmetic_inputs", read, "value"), "int",
         "missing or contradictory arithmetic input type"),
    ):
        data = mutated(document, path, value)
        name = "scalar-attest-" + name
        suite.case(name, lambda: suite.refuse(name, data, "invalid IR: " + message))


def predicate_controls(suite, documents):
    document = documents["collection-attests"]
    facts = document["facts"]
    binding = next(row for row in facts["bindings"] if row["name"] == "number")
    owner = next(i for i, row in enumerate(facts["scopes"]) if row["id"] == binding["owner"])
    references = [(i, row) for i, row in enumerate(facts["references"])
                  if row["value"]["reference"].get("binding") == binding["id"]]
    binder = next(i for i, row in references if row["value"]["role"]["kind"] == "predicate_binder")
    reads = {row["node"] for _, row in references if row["value"]["role"]["kind"] == "value"}
    words = [i for i, row in enumerate(facts["types"]["scalar_words"]) if row["node"] in reads]
    require(len(words) == 2 and
            all(facts["types"]["scalar_words"][i]["value"] == "string" for i in words),
            "integer collection fixture must retain two string-typed predicate reads")
    types = facts["types"]["bindings"]
    require(not any(row["binding"] == binding["id"] for row in types),
            "fixture unexpectedly supplies the predicate binding type")
    other = next(i for i, row in enumerate(facts["scopes"])
                 if row["owner"]["kind"] == "predicate" and row["id"] != binding["owner"])
    owners = copy.deepcopy(facts["scopes"])
    owners[owner]["node"], owners[other]["node"] = owners[other]["node"], owners[owner]["node"]
    supplied = {"binding": binding["id"], "scalar_or_element": "string", "collection": None}
    path = suite.options.corpus / "collection-attests.json"
    data = mutated(document, ("facts", "types", "bindings"), types + [supplied])
    suite.case("predicate-supplied-type", lambda: positive(suite, "predicate-supplied-type", path, data))
    for name, path, value, message in (
        ("role", ("facts", "references", binder, "value", "role", "kind"), "attest_subject",
         "attest binder has wrong predicate owner or role"),
        ("owner", ("facts", "scopes"), owners,
         "attest binder has wrong predicate owner or role"),
        ("missing-read-type", ("facts", "types", "scalar_words", words[0]), REMOVE,
         "missing predicate read scalar type"),
        ("unknown-read-type", ("facts", "types", "scalar_words", words[0], "value"), None,
         "missing predicate read scalar type"),
        ("conflicting-reads", ("facts", "types", "scalar_words", words[0], "value"), "int",
         "predicate read scalar types disagree"),
    ):
        name = "predicate-" + name
        data = mutated(document, path, value)
        suite.case(name, lambda: suite.refuse(name, data, "invalid IR: " + message))
    conflicting = copy.deepcopy(document)
    conflicting["facts"]["types"]["bindings"].append(dict(supplied, scalar_or_element="int"))
    observations = [row for row in objects(conflicting["facts"]["native_lowering"])
                    if row.get("name") == binding["id"] and "version" in row and "type" in row]
    require(observations, "predicate fixture must carry native binder observations")
    for row in observations:
        row["type"] = "int"
    data = json.dumps(conflicting).encode()
    suite.case("predicate-conflicting-binding", lambda: suite.refuse(
        "predicate-conflicting-binding", data, "invalid IR: attest binder/checked type disagreement"))


def lowered_storage_controls(suite, documents):
    for tag in ("int", "string"):
        name = "lowered-int-collection-" + tag
        document = copy.deepcopy(documents["collection-slices"])
        bindings = {row["binding"] for row in document["facts"]["types"]["bindings"]
                    if row["collection"] is not None and row["scalar_or_element"] == "int"}
        references = [row for row in objects(document["facts"]["native_lowering"])
                      if row.get("name") in bindings and "version" in row and "type" in row]
        require(references, name + ": actual producer has no integer collection evidence")
        for row in references:
            row["type"] = tag
        data = json.dumps(document).encode()
        path = suite.options.corpus / "collection-slices.json"
        suite.case(name, lambda: positive(suite, name, path, data))
    for name, fixture, binding, tag in (
        ("lowered-string-collection-int", "collection-slices", "source", "int"),
        ("lowered-scalar-type", "core-boundaries", "phase", "string"),
    ):
        document = copy.deepcopy(documents[fixture])
        references = [row for row in objects(document["facts"]["native_lowering"])
                      if row.get("name") == binding and "version" in row and "type" in row]
        require(references and all(row["type"] != tag for row in references),
                name + ": actual producer has no matching evidence to change")
        for row in references:
            row["type"] = tag
        data = json.dumps(document).encode()
        suite.case(name, lambda: suite.refuse(
            name, data, "invalid IR: lowered storage/checked type disagreement"))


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


def stage_redirect_controls(suite, documents):
    original = documents["pipeline-redirects"]
    expected = run([*suite.consumer, "-"], suite.build / "stage-observations-original",
                   data=json.dumps(original).encode())
    succeeded(expected, "original stage observations")
    for mode in ("absent", "changed"):
        document = copy.deepcopy(original)
        plans = document["facts"]["native_lowering"]["stage_redirects"]
        if mode == "absent":
            plans.clear()
        else:
            for plan in plans:
                plan["value"]["timing"] = "after_arguments"
                plan["value"]["parent_targets"] = [False] * len(plan["value"]["parent_targets"])
        data = json.dumps(document).encode()
        result = run([*suite.consumer, "-"], suite.build / ("stage-observations-" + mode),
                     data=data)
        succeeded(result, "native stage observations do not select C++ ordering")
        require(result.stdout == expected.stdout, "native timing changed generated C++")
        succeeded(run([*suite.consumer, "--check", "-"],
                      suite.build / ("stage-observations-" + mode + "-check"), data=data),
                  "stage observation check admission")

    document = copy.deepcopy(documents["pipeline-redirects"])
    plans = document["facts"]["native_lowering"]["stage_redirects"]
    plans.append(copy.deepcopy(plans[0]))
    suite.refuse("duplicate-stage-redirect-plan", json.dumps(document).encode(), "invalid IR:")

    for kind in ("literal", "command"):
        document = copy.deepcopy(documents["pipeline-redirects"])
        node = next(node for node in objects(document["program"]) if node.get("kind") == kind)
        plan = document["facts"]["native_lowering"]["stage_redirects"][0]
        plan["node"] = node["id"]
        plan["value"]["source"] = {"node": node["id"], "origin": node["origin"]}
        suite.refuse("stage-redirect-source-" + kind, json.dumps(document).encode(), "invalid IR:")

    document = copy.deepcopy(documents["pipeline-redirect-parent-targets"])
    parameter = next(node for node in objects(document["program"])
                     if node.get("kind") == "parameter_expansion" and node.get("operator") == ":-")
    operand = parameter["operand"]
    require(operand["kind"] == "literal", "default operand control shape changed")
    del operand["value"]
    operand.update(kind="double_quoted", parts=[])
    suite.refuse("nonliteral-default-operand", json.dumps(document).encode(), "invalid IR:")


def regex_controls(suite, documents):
    invalid = {
        "test": 'str x=x; if [[ $x =~ "[" ]] { echo yes }',
        "lazy-test": 'str x=x; if [[ $x =~ x || $x =~ "[" ]] { echo yes }',
        "dispatch": 'str x=x; [[ $x =~ "[" { echo yes } ]]',
        "match": 'if match x "[" { echo yes }',
        "match-array": 'if match x "[" _hits { echo "$(len _hits)" }',
        "matchall": 'if matchall x "[" _hits { echo "$(len _hits)" }',
        "sub": 'if text=$(sub x "[" y) { echo "$text" }',
        "gsub": 'if text=$(gsub x "[" y) { echo "$text" }',
        "sugar": 'str x=x; x =~ s/[/y/; echo "$x"',
        "chain": 'str x=x; echo "${x:s/x/y/,s/[/z/}"',
        "concat": """str x=x; if [[ $x =~ "["'' ]] { echo yes }""",
        "nul": r"""str x=x; if [[ $x =~ $'\@' ]] { echo yes }""",
    }
    for name, source in invalid.items():
        name = "regex-invalid-" + name
        suite.case(name, lambda: suite.source_refusal(name, source, "invalid target regex"))

    source = 'str x=x; if [[ $x =~ x ]] { echo yes }'
    data = suite.source_ir("regex-valid", source)
    missing = suite.build / "absent-regex-validator"
    require(not missing.exists(), "missing-validator control already exists")
    suite.case("regex-missing-validator",
               lambda: suite.refuse("regex-missing-validator", data, "regex validator",
                                    located=True, validator=missing))
    for name, body in (
        ("failure", 'sys.stdin.buffer.read(); sys.stderr.write("resource failure\\n"); sys.exit(2)'),
        ("silent-invalid", 'sys.stdin.buffer.read(); sys.exit(1)'),
        ("noisy-success", 'sys.stdin.buffer.read(); sys.stderr.write("warning\\n")'),
    ):
        helper = suite.build / ("validator " + name)
        helper.write_text("#!/usr/bin/env python3\nimport sys\n" + body + "\n")
        helper.chmod(0o755)
        suite.case("regex-validator-" + name,
                   lambda: suite.refuse("regex-validator-" + name, data, "regex validator failed",
                                        located=True, validator=helper))

    large = suite.source_ir("regex-incomplete-input",
                            'str x=x; if [[ $x =~ "' + "a" * 200000 + '" ]] { echo yes }')
    helper = suite.build / "validator closes input"
    helper.write_text('#!/usr/bin/env python3\nimport sys\n'
                      'sys.stderr.write("invalid\\n")\nsys.exit(1)\n')
    helper.chmod(0o755)
    suite.case("regex-validator-incomplete-input",
               lambda: suite.refuse("regex-validator-incomplete-input", large,
                                    "regex validator input:", located=True, validator=helper))

    ordinary = suite.source_ir("regex-ordinary-data", """
fn f {
    if [[ r? $1 ]] { if [[ abc =~ $1 ]] { echo yes } }
    else { echo invalid }
}
f "["
if [[ r? "[" ]] { echo unexpected }
fn print { echo "$1" }; print "["
""")
    result = run([suite.options.consumer, "--regex-validator", missing, "--check", "-"],
                 suite.build / "regex-no-literal-patterns", data=ordinary)
    succeeded(result, "ordinary strings and r? candidates need no static validator")
    require(not result.stdout and not result.stderr, "ordinary regex data produced diagnostics")

    counter = suite.build / "validator-calls"
    counter.write_bytes(b"")
    helper = suite.build / "validator counts calls"
    helper.write_text("#!/usr/bin/env python3\nimport os\n"
                      f"with open({str(counter)!r}, 'ab') as out: out.write(b'x')\n"
                      f"os.execv({str(suite.options.regex_validator)!r}, "
                      f"[{str(suite.options.regex_validator)!r}])\n")
    helper.chmod(0o755)
    repeated = suite.source_ir("regex-repeated-pattern", """
str x=x
if [[ $x =~ x ]] { echo test }
if match "$x" x { echo match }
if text=$(sub "$x" x y) { echo "$text" }
""")
    for mode in ([], ["--check"]):
        result = run([suite.options.consumer, "--regex-validator", helper, *mode, "-"],
                     suite.build / ("regex-dedup-check" if mode else "regex-dedup"),
                     data=repeated)
        succeeded(result, "repeated regex validation")
        require(not result.stderr, "repeated regex validation produced diagnostics")
    require(counter.read_bytes() == b"xx", "literal regexes were not deduplicated per translation")

    for field, value in (("regex_dialect", "plan9"), ("target_regex_proofs", {"status": "unavailable"})):
        document = copy.deepcopy(documents["functions"])
        parent = document["qualifications" if field == "regex_dialect" else "capabilities"]
        require(field not in parent, "obsolete regex field is still produced")
        parent[field] = value
        suite.refuse("obsolete-" + field, json.dumps(document).encode(), "invalid IR:")
    document = copy.deepcopy(documents["regex-templates"])
    operations = document["facts"]["operations"]
    operation = next(item for item in operations if item["name"] == "sub")
    require(operation["intrinsic_verdict"] == "match", "missing substitution fixture verdict")
    operation["intrinsic_verdict"] = None
    suite.refuse("regex-missing-result", json.dumps(document).encode(), "invalid IR:", located=True)


def reader_observation_controls(suite, documents):
    data = suite.source_ir("reader-observations", """\
/bin/echo x | readline text
echo "${text:!}"
/bin/echo y | read values
echo "${values[0]:!}"
""")
    document = json.loads(data)
    observations = document["facts"]["native_lowering"]["observations"]
    readers = [(i, item["fact"]) for i, item in enumerate(observations)
               if item["fact"]["kind"] in ("read_line", "read_array")]
    require(len(readers) == 2 and {fact["fd"] for _, fact in readers} == {-1, -2},
            "reader fixture did not retain both native reader sites")
    translated = run([*suite.consumer, "-"], suite.build / "reader-observations", data=data)
    succeeded(translated, "reader observations")
    require(translated.stdout and not translated.stderr, "reader observations were not emitted")
    checked = run([*suite.consumer, "--check", "-"], suite.build / "reader-observations-check",
                  data=data)
    succeeded(checked, "reader observations check")
    require(not checked.stdout and not checked.stderr, "reader check published output")
    path = suite.build / "reader-observations.json"
    path.with_suffix(".cpp").write_bytes(translated.stdout)
    positive(suite, "source-reader-commands", path,
             mutated(document, ("facts", "native_lowering", "observations"), []))
    for index, fact in readers:
        for label, fd in (("handle-underflow", -(2**32) - 1), ("fd-overflow", 2**31)):
            changed = copy.deepcopy(document)
            changed["facts"]["native_lowering"]["observations"][index]["fact"]["fd"] = fd
            suite.refuse(f'{fact["kind"]}-{label}', json.dumps(changed).encode(),
                         "invalid IR: invalid reader descriptor")
    inputs = document["facts"]["input_observations"]
    reader_input = next(i for i, item in enumerate(inputs)
                        if item["observations"][0]["observation"]["kind"] == "reader")
    changed = copy.deepcopy(document)
    del changed["facts"]["input_observations"][reader_input]
    suite.refuse("reader-missing-input", json.dumps(changed).encode(),
                 "invalid IR: missing reader input observation", located=True)
    changed = copy.deepcopy(document)
    conflict = copy.deepcopy(inputs[reader_input]["observations"][0])
    require(conflict["observation"]["input"] == "pipeline", "reader input is not a pipeline")
    conflict["observation"]["input"] = "stdin"
    changed["facts"]["input_observations"][reader_input]["observations"].append(conflict)
    suite.refuse("reader-conflicting-input", json.dumps(changed).encode(),
                 "invalid IR: conflicting reader input observations")
    changed = copy.deepcopy(document)
    changed["facts"]["input_observations"][reader_input]["observations"][0][
        "observation"]["target"] = "values"
    suite.refuse("reader-mismatched-target", json.dumps(changed).encode(),
                 "invalid IR: reader target/reference disagreement")
    changed = copy.deepcopy(documents["readers"])
    slot = next(observation["observation"]
                for item in changed["facts"]["input_observations"]
                for observation in item["observations"]
                if observation["observation"].get("target") == "A")
    slot["target"] = "B"
    suite.refuse("reader-mismatched-slot", json.dumps(changed).encode(),
                 "invalid IR: reader target/reference disagreement")
    head = inputs[reader_input]["node"]
    command = next(item for item in document["program"]["body"]["statements"][0]["commands"]
                   if item["kind"] == "command" and item["name"]["id"] == head)
    target = command["args"][0]["id"]
    changed = copy.deepcopy(document)
    changed["facts"]["references"] = [
        item for item in changed["facts"]["references"] if item["node"] != target]
    suite.refuse("reader-missing-target", json.dumps(changed).encode(),
                 "invalid IR: reader has no target reference")
    finish = next(item for item in observations if item["fact"]["kind"] == "pipeline_finish")
    site = finish["fact"]["site"]
    changed = copy.deepcopy(document)
    changed["facts"]["native_lowering"]["observations"] = [
        item for item in observations
        if not (item["fact"]["kind"] == "pipeline_finish" and item["fact"]["site"] == site)]
    suite.refuse("reader-missing-completion", json.dumps(changed).encode(),
                 "invalid IR: reader has no completion")
    changed = copy.deepcopy(document)
    conflict = copy.deepcopy(finish)
    conflict["instruction"] += len(observations)
    conflict["fact"]["verdict_joins"] = not conflict["fact"]["verdict_joins"]
    changed["facts"]["native_lowering"]["observations"].append(conflict)
    suite.refuse("reader-conflicting-completion", json.dumps(changed).encode(),
                 "invalid IR: conflicting reader verdict joins")
    changed = copy.deepcopy(documents["reader-transfers"])
    lowering = changed["facts"]["native_lowering"]
    origins = {item["id"]: item for item in lowering["origins"]}
    sites = {}
    for item in lowering["observations"]:
        fact = item["fact"]
        if fact["kind"] == "pipeline" and fact["capture"]["kind"] == "reader":
            node = origins[item["origin"]]["source"]["node"]
            sites.setdefault(node, []).append(fact["capture"]["site"])
    retained = {site for group in sites.values() for site in group}
    require(any(item["fact"]["kind"] == "pipeline_finish" and item["fact"]["site"] not in retained
                for item in lowering["observations"]),
            "reader transfer fixture lost discarded-probe completions")
    repeated = next(group for group in sites.values() if len(group) > 1)
    site = repeated[0]
    lowering["observations"] = [
        item for item in lowering["observations"]
        if not (item["fact"]["kind"] == "pipeline_finish" and item["fact"]["site"] == site
                and not item["fact"]["preserve_status"])]
    suite.refuse("reader-missing-repeated-site-completion", json.dumps(changed).encode(),
                 "invalid IR: reader has no completion")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--corpus", type=Path, required=True)
    parser.add_argument("--build", type=Path, required=True)
    parser.add_argument("--sash", type=Path, required=True)
    parser.add_argument("--consumer", type=Path, required=True)
    parser.add_argument("--regex-validator", type=Path, required=True)
    options = parser.parse_args()
    options.sash = options.sash.resolve()
    options.consumer = options.consumer.resolve()
    options.regex_validator = options.regex_validator.resolve()
    suite = Suite(options)
    manifest = json.loads((options.corpus / "manifest.json").read_text())
    require(manifest["state"] == "complete", "positive corpus is incomplete")
    documents = {}
    for name in manifest["fixtures"]:
        path = options.corpus / (name + ".json")
        require(digest(path) == manifest["fixtures"][name]["json"], name + ": changed JSON")
        documents[name] = json.loads(path.read_bytes())
        suite.case("positive-" + name, lambda: positive(suite, name, path))
    suite.case("shared-source-support",
               lambda: shared_source_support(suite, documents["functions"]))
    suite.case("readable-source-names", lambda: source_name_controls(suite, documents))
    suite.case("readable-expressions",
               lambda: expression_controls(suite, documents["readable-expressions"]))
    suite.case("readable-control",
               lambda: ordinary_control(suite, documents["readable-control"]))
    suite.case("readable-report",
               lambda: report_control(suite, documents["readable-report"]))
    suite.case("readable-reader-headers", lambda: reader_header_control(suite, documents))
    suite.case("control-header-effects",
               lambda: effectful_control(suite, documents["control-header-effects"]))
    suite.case("control-counted", lambda: counted_control(suite, documents))
    for name, fixture, path, value, message in MUTATIONS:
        data = mutated(documents[fixture], path, value)
        suite.case(name, lambda: suite.refuse(name, data, message))
    # No accepted source has an uncalled function (SB5116), but the wire still
    # allows a null collection signature.
    unknown = mutated(documents["functions"], ("facts", "functions", 0, "collections"), None)
    suite.case("unknown-signature", lambda: suite.refuse(
        "unknown-signature", unknown, "unsupported: unknown collection signature", located=True))
    for name in ("functions", "inputs", "capture-scopes", "buffer-scopes"):
        suite.case("source-private-entry-" + name,
                   lambda: source_entry_control(suite, name, documents[name]))
    for name in ("captures", "buffer-scopes", "regex-templates", "inputs"):
        suite.case("source-capture-" + name,
                   lambda: source_capture_control(suite, name, documents[name]))
    for name in ("readers", "reader-forward", "reader-transfers", "capture-reader-pipelines"):
        suite.case("source-reader-" + name,
                   lambda: source_reader_control(suite, name, documents[name]))
    suite.case("reader-source-verdicts", lambda: source_reader_refusal(suite, documents["readers"]))
    for name in ("empty-handlers", "terminal", "job-handler", "err-operation", "reader-terminal"):
        suite.case("source-handler-" + name,
                   lambda: source_handler_control(suite, name, documents[name]))
    suite.case("source-handler-imports", lambda: source_handler_imports(suite, documents["terminal"]))
    lowered_storage_controls(suite, documents)
    conversion_controls(suite, documents)
    predicate_controls(suite, documents)
    scalar_attest_controls(suite, documents)
    capture_schema_controls(suite, documents["captures"])
    source_capture_refusals(suite, documents["captures"])
    data = json.dumps(documents["functions"]).encode()
    version = f'"ir_version": {WIRE_VERSION}'.encode()
    for name, bad in (
        ("invalid-json", b"{"),
        ("trailing-json", data + b"{}"),
        ("duplicate-root-field", data.replace(version, version + b", " + version, 1)),
        ("duplicate-nested-field", data.replace(b'"id": 1', b'"id": 1, "id": 1', 1)),
        ("unknown-field", data[:-1] + b', "future": true}'),
    ):
        require(bad != data, name + ": mutation did not apply")
        suite.case(name, lambda: suite.refuse(name, bad, "invalid IR:"))
    for name, source in UNSUPPORTED.items():
        message = REFUSALS.get(name, "unsupported:")
        suite.case(name, lambda: suite.source_refusal(name, source, message))
    suite.case("related-facts", lambda: related_controls(suite, documents))
    suite.case("stage-redirect-facts", lambda: stage_redirect_controls(suite, documents))
    suite.case("reader-observations", lambda: reader_observation_controls(suite, documents))
    suite.case("regex-boundary", lambda: regex_controls(suite, documents))
    suite.case("cli-delivery", lambda: cli_controls(suite, data))
    build_helper_controls(suite)
    suite.finish()


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, subprocess.TimeoutExpired) as error:
        print(f"consumer boundary: {error}", file=sys.stderr)
        sys.exit(1)
