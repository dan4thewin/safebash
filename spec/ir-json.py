"""Source-driven assertions for the versioned IR artifact, not a second compiler."""

import json
import pathlib
import sys


def objects(value):
    if isinstance(value, dict):
        yield value
        for child in value.values():
            yield from objects(child)
    elif isinstance(value, list):
        for child in value:
            yield from objects(child)


def nodes(data, kind):
    return [node for node in objects(data["program"]) if node.get("kind") == kind]


def load(path):
    raw = pathlib.Path(path).read_bytes()
    assert raw.endswith(b"\n")
    data = json.loads(raw)
    assert data["ir_version"] == 12
    assert data["producer"]["name"] == "sash"
    assert data["capabilities"] == {
        "signal_plan": {"status": "unavailable"},
    }
    assert data["qualifications"] == {
        "command_resolution": "producer_filesystem",
        "lowering_observations": "native_linux",
    }
    tree = [node for node in objects(data["program"]) if "id" in node]
    ids = {node["id"] for node in tree if node["id"] is not None}
    assert len(ids) == sum(node["id"] is not None for node in tree)
    assert all(type(identity) is int for identity in ids)
    for node in tree:
        origin = node["origin"]
        assert origin["kind"] in {"exact", "enclosing", "generated"}
        if origin["kind"] == "exact":
            start = origin["start_line"], origin["start_column"]
            end = origin["end_line"], origin["end_column"]
            assert min(*start, *end) > 0 and start <= end
    facts = data["facts"]
    for row in objects(facts):
        if "node" in row and row["node"] is not None:
            assert row["node"] in ids, ("dangling source node", row)
    scopes = {row["id"]: row for row in facts["scopes"]}
    bindings = {row["id"]: row for row in facts["bindings"]}
    assert len(scopes) == len(facts["scopes"])
    assert len(bindings) == len(facts["bindings"])
    for row in scopes.values():
        if row["inputs"] is not None:
            assert row["inputs"] in scopes
        if "parent" in row["owner"]:
            assert row["owner"]["parent"] in scopes
    for row in bindings.values():
        assert row["owner"] in scopes
    assert {row["node"] for row in facts["node_scopes"]} == ids
    for row in facts["node_scopes"]:
        assert row["value"] in scopes
    for row in facts["references"]:
        reference = row["value"]["reference"]
        if reference["kind"] == "ordinary":
            assert reference["binding"] in bindings
        else:
            assert reference["kind"] in {"arguments", "slot"}
            assert reference["owner"] in scopes
    lowering = facts["native_lowering"]
    origins = {row["id"] for row in lowering["origins"]}
    assert len(origins) == len(lowering["origins"])
    for row in objects(lowering):
        for key in ("parent", "body_origin", "origin"):
            if type(row.get(key)) is int:
                assert row[key] in origins, ("dangling lowering origin", row)
    return data


def envelope(data):
    assert data["program"]["exit"] is None
    assert data["program"]["err"] is None
    assert data["validation"]["source_taint"] == "enforced"
    assert data["validation"]["ssa_taint"] == "enforced"


def command(data):
    commands = nodes(data, "command")
    assert len(commands) == 1
    assert commands[0]["name"]["value"] == "echo"
    assert commands[0]["args"][0]["value"] == "hello"
    assert commands[0]["best_effort"] is False
    operation = data["facts"]["operations"][0]
    assert operation["source"]["node"] == commands[0]["id"]
    assert operation["target"] == {"kind": "builtin", "builtin": "echo"}


def arithmetic_loop(data):
    assert len(nodes(data, "while")) == 1
    assert {node["op"] for node in nodes(data, "arith_binary")} == {"gt", "sub"}


def handlers(data):
    program = data["program"]
    assert program["exit"]["statements"][0]["name"]["value"] == "echo"
    assert program["err"]["statements"][0]["kind"] == "suppressed"
    attempt = program["err"]["statements"][1]
    assert attempt["name"]["value"] == "cleanup" and attempt["best_effort"] is True
    assert {row["handler"] for row in data["facts"]["native_lowering"]["handler_inputs"]} == {
        "exit", "err"
    }
    assert len(nodes(data, "function")) == 1


def increment(data):
    assignment = nodes(data, "assignment")[0]
    assert assignment["name"] == "a"
    assert assignment["value"]["expression"]["kind"] == "arith_binary"
    assert assignment["value"]["expression"]["op"] == "add"
    assert assignment["value"]["expression"]["right"]["value"] == 1


def cell(data):
    assignment = nodes(data, "assignment")[0]
    assert assignment["name"] == "v" and assignment["op"] == "add"
    assert assignment["value"]["expression"]["value"] == 5
    assert len(nodes(data, "arith_call")) == 1
    assert not nodes(data, "arith_subscript")


def c_for(data):
    full = load(sys.argv[3])
    loop = nodes(full, "c_for")[0]
    for key, kind in (("init", "assignment"), ("condition", "arith_test"),
                      ("update", "assignment")):
        assert loop[key]["statements"][0]["kind"] == kind
    assert loop["body"]["statements"][0]["kind"] == "command"
    assert not nodes(full, "while")
    empty = nodes(data, "c_for")[0]
    assert all(empty[key]["statements"] == [] for key in ("init", "condition", "update"))
    assert empty["body"]["statements"][0]["args"][0]["value"] == "hi"
    transfer = data["facts"]["loop_transfers"][0]["value"]
    assert transfer["kind"] == "break"
    assert transfer["target"]["node"] == empty["id"]


def escaping(data):
    assert nodes(data, "single_quoted")[0]["value"] == 'a\\"b'


def embedded(data):
    assert len(nodes(data, "if")) == 1
    assert data["validation"]["ssa_taint"] == "enforced"


def empty(data):
    envelope(data)
    assert data["program"]["body"]["statements"] == []


def source_names(data):
    declaration = nodes(data, "declaration_target")[0]
    assert declaration["name"] == "items"
    assert nodes(data, "subscript")[0]["name"] == "items"
    binding = next(row for row in data["facts"]["bindings"] if row["name"] == "items")
    owner = data["facts"]["scopes"][binding["owner"]]
    assert owner["owner"] == {"kind": "function", "name": "first"}
    references = {row["node"]: row["value"] for row in data["facts"]["references"]}
    assert references[declaration["id"]]["reference"]["binding"] == binding["id"]
    typed = next(row for row in data["facts"]["types"]["bindings"]
                 if row["binding"] == binding["id"])
    assert typed["collection"] == "array" and typed["scalar_or_element"] == "string"


def exact_values(data):
    assert {node["value"] for node in nodes(data, "arith_literal")} == {
        9007199254740993, -9223372036854775808
    }
    values = {node["name"]: node["value"]["value"]
              for node in nodes(data, "declaration_target")
              if node["name"] in {"empty", "nul", "unicode", "digits"}}
    assert values == {"empty": "", "nul": "\0", "unicode": "\u00e9", "digits": "00042"}


def collections(data):
    facts = data["facts"]
    functions = {row["name"]: row for row in facts["functions"]}
    assert functions["relay"]["scalars"]["arity"] == {"kind": "fixed", "min": 1, "max": 1}
    assert functions["optional"]["scalars"]["arity"] == {"kind": "fixed", "min": 1, "max": 2}
    assert functions["variadic"]["scalars"]["arity"] == {"kind": "variadic", "floor": 1}
    expected = [
        {"kind": "array", "element": "string"}, {"kind": "array", "element": "int"},
        {"kind": "map", "element": "string"}, {"kind": "map", "element": "int"}, None,
    ]
    assert functions["sizes"]["collections"] == {"arity": 4, "slots": expected}
    # A forwarding relay's own call decides the forwarded slot's type.
    for name in ("head", "relay_head"):
        assert functions[name]["collections"] == {"arity": 1, "slots": [expected[1]] + [None] * 4}
    # Every function is reached (SB5116), so every one has a signature, even
    # one only arithmetic calls, and every scalar word has a type. The
    # undecided forms occur only in --trace's note-free IR (trace.sh nb.22).
    assert functions["three"]["collections"] == {"arity": 0, "slots": [None] * 5}
    assert all(row["collections"] is not None for row in facts["functions"])
    calls = facts["collection_calls"]
    forwarding = next(row for row in calls if row["caller"] == "relay")
    assert forwarding["callee"] == "fill"
    assert forwarding["arguments"][0]["position"] == 1
    assert forwarding["arguments"][0]["binding"] == {"kind": "forwarded", "index": 0}
    concrete = next(row for row in calls if row["callee"] == "relay")
    assert concrete["arguments"][0]["binding"] == {"kind": "collection", "type": expected[0]}
    assert all(row["value"] is not None for row in facts["types"]["scalar_words"])


def capture_results(data):
    facts = data["facts"]
    functions = {row["name"]: row["result"] for row in facts["functions"]}
    assert functions == {"number": "int", "predicate": "status", "write_text": "void"}
    rows = facts["native_lowering"]["capture_results"]
    results = [row["value"]["result"] for row in rows]
    # Version 10 keys a capture's facts by its own expression; it has no body.
    captures = {node["id"] for node in nodes(data, "command_substitution")}
    assert {row["node"] for row in rows} == captures
    assert {row["node"] for row in facts["acquisitions"]
            if row["value"]["classification"]["kind"] != "file_read"} == captures
    assert {"kind": "value", "type": "int"} in results
    assert {"kind": "value", "type": "string"} in results
    assert {"kind": "stdout"} in results
    operations = facts["operations"]
    assert any(row["name"] == "number" and row["target"]["kind"] == "function"
               for row in operations)
    getters = [row for row in operations if row["name"] == "getenv"]
    assert {row["intrinsic_verdict"] for row in getters} == {None, "presence"}
    assert all(row["target"] == {"kind": "intrinsic", "denotation": "string"}
               for row in getters)


def isolated(data):
    facts = data["facts"]
    captures = {node["id"]: node for node in nodes(data, "command_substitution")}
    # DD#139 rule 6: the producer is written as authored, `exec f ARGS`, and
    # the fact names which captures mean the forked call rather than `exec`.
    assert facts["isolated_captures"] == sorted(facts["isolated_captures"])
    [isolated] = facts["isolated_captures"]
    [buffered] = set(captures) - {isolated}
    producer = captures[isolated]["producer"]
    assert producer["kind"] == "command" and producer["name"]["value"] == "exec"
    assert [arg["value"] for arg in producer["args"][:2]] == ["f", "one"]
    # Facts keyed by that command describe the call `f one =xs`.
    [call] = [row for row in facts["operations"] if row["source"]["node"] == producer["id"]]
    assert call["name"] == "f" and call["target"] == {"kind": "function"}
    [slots] = [row for row in facts["collection_calls"] if row["callee"] == "f"]
    assert slots["source"]["node"] == producer["id"]
    assert [(row["name"], row["position"]) for row in slots["arguments"]] == [("xs", 1)]
    # Only output returns, on a pipe and never through a buffer.
    kinds = {row["node"]: row["value"]["classification"] for row in facts["acquisitions"]}
    assert kinds[isolated] == {"kind": "output", "buffer_eligible": False}
    assert kinds[buffered] == {"kind": "output", "buffer_eligible": True}
    lower = [row["fact"] for row in facts["native_lowering"]["observations"]]
    assert any(row["kind"] == "pipeline" and row["capture"]["transport"] == "pipe"
               and row["capture"]["source"]["source"]["node"] == isolated for row in lower)
    assert not any(row["kind"] == "capture_start" and row["source"]["source"]["node"] == isolated
                   for row in lower)


def observations(data):
    facts = data["facts"]
    acquisitions = [row["value"]["classification"] for row in facts["acquisitions"]]
    assert {"kind": "output", "buffer_eligible": True} in acquisitions
    assert {"kind": "output", "buffer_eligible": False} in acquisitions
    lower = [row["fact"] for row in facts["native_lowering"]["observations"]]
    assert any(row["kind"] == "capture_start" and row["transport"] == "buffer" for row in lower)
    assert any(row["kind"] == "pipeline" and row["capture"]["kind"] == "value"
               and row["capture"]["transport"] == "pipe" for row in lower)
    visits = [visit["observation"] for row in facts["input_observations"]
              for visit in row["observations"]]
    assert any(row["kind"] == "reader" and row["input"] == "stdin" for row in visits)
    assert facts["external_dependencies"] == ["/bin/echo"]


def provenance(data):
    assert [data["validation"][key] for key in ("source_taint", "ssa_taint")] == sys.argv[3:]


def storage(data):
    facts = data["facts"]
    assert set(facts["source_fds"]) >= {7, 9}
    assert facts["binding_properties"]["consts"]
    assert facts["binding_properties"]["scratch"]
    assert facts["binding_properties"]["err_imports"] == ["_fresh", "captured", "fixed"]
    lower = facts["native_lowering"]
    assert lower["private_initializations"] and lower["scratch_constructions"]
    bindings = [row for row in facts["bindings"] if row["name"] == "item"]
    assert len(bindings) == len({row["owner"] for row in bindings}) == 3
    types = {row["binding"]: row for row in facts["types"]["bindings"]}
    owners = [facts["scopes"][row["owner"]]["owner"] for row in bindings]
    assert {"kind": "function", "name": "private"} in owners
    assert {"kind": "function", "name": "second"} in owners
    assert {"kind": "function", "name": "third"} in owners
    assert {row["owner"]["kind"] for row in facts["scopes"]} == {"global", "function"}
    captures = nodes(data, "command_substitution")
    assert len(captures) == 2
    for capture in captures:
        assert set(capture) == {"id", "origin", "kind", "producer"}
        assert capture["producer"]["kind"] == "command"
    assert sorted(types[row["id"]]["scalar_or_element"] for row in bindings) == [
        "int", "string", "string"
    ]
    tree = {row["id"]: row for row in objects(data["program"]) if "id" in row}
    for binding in bindings:
        initialization = next(row for row in lower["private_initializations"]
                              if row["target"]["name"] == binding["id"])
        origin = lower["origins"][initialization["body_origin"]]
        assert set(origin["body"]) == {"source"}
        scope = facts["scopes"][binding["owner"]]
        assert origin["body"]["source"]["node"] == tree[scope["node"]]["body"]["id"]
    global_binding = next(row for row in facts["bindings"] if row["name"] == "fixed")
    assert global_binding["owner"] == 0
    contexts = {row["node"]: row["value"] for row in facts["node_scopes"]}
    reads = [row for row in facts["references"]
             if row["value"]["reference"] == {"kind": "ordinary", "binding": global_binding["id"]}
             and row["value"]["role"] == {"kind": "value"}]
    assert len({contexts[row["node"]] for row in reads}) == 4
    assert any(row["fact"]["kind"] == "lifetime_start" for row in lower["observations"])
    assert data["program"]["exit"]["statements"] == []
    assert data["program"]["err"]["statements"] == []


def modifiers(data):
    expansions = nodes(data, "parameter_expansion")
    forms = {(row["name"], row["operator"], row["taint_off"],
              None if row["operand"] is None else row["operand"]["value"])
             for row in expansions}
    assert forms == {
        ("empty", ":-", False, None), ("text", ":?", False, "needed"),
        ("text", "substring", False, "1:2"), ("text", None, True, None),
        ("empty", ":~", False, None),
        ("letters", "arrvals_default", False, ""),
        ("letters", "arrvals_default", False, None),
        ("letters", "arrvals_abort", False, None),
        ("letters", "arrvals_default", True, None),
    }, forms


def parameters(data):
    facts = data["facts"]
    functions = {node["name"]: node for node in nodes(data, "function")}
    written = {name: [(row["name"], row["annotation"]) for row in node["parameters"]]
               for name, node in functions.items()}
    assert written == {
        "add": [("x", None), ("y", None)],
        "greet": [("who", "string"), ("n", "int")],
        "literal": [("p", None)],
        "pos": [],
    }, written
    bindings = {row["id"]: row for row in facts["bindings"]}
    scopes = {row["id"]: row for row in facts["scopes"]}
    references = {row["node"]: row["value"] for row in facts["references"]}
    signatures = {row["name"]: row["scalars"] for row in facts["functions"]}
    immutable = set(facts["binding_properties"]["immutable"])
    for name, node in functions.items():
        listed = signatures[name]["parameters"]
        assert len(listed) == len(node["parameters"])
        for row, binding in zip(node["parameters"], listed):
            assert set(row) == {"id", "kind", "name", "annotation", "origin"}
            assert row["origin"]["kind"] == "exact"
            # The written parameter is the target of the binding its
            # signature lists, in order.
            assert references[row["id"]] == {
                "reference": {"kind": "ordinary", "binding": binding},
                "role": {"kind": "target"},
            }
            assert bindings[binding]["name"] == row["name"]
            owner = scopes[bindings[binding]["owner"]]["owner"]
            assert owner == {"kind": "function", "name": name}
            assert binding in immutable
    # Arity counts only the rest, which `args` holds.
    assert signatures["add"]["arity"] == {"kind": "fixed", "min": 0, "max": 0}
    assert signatures["greet"]["arity"] == {"kind": "fixed", "min": 0, "max": 1}
    assert signatures["pos"]["arity"] == {"kind": "fixed", "min": 1, "max": 1}
    # The calls decide an unannotated parameter's type. `literal word` passes
    # a nonnumeric word, which makes `p` a string (DD#141 rule 5).
    types = {row["binding"]: row for row in facts["types"]["bindings"]}
    decided = {bindings[binding]["name"]: types.get(binding)
               for signature in signatures.values() for binding in signature["parameters"]}
    assert {name: row and (row["scalar_or_element"], row["collection"])
            for name, row in decided.items()} == {
        "x": ("int", None), "y": ("int", None),
        "who": ("string", None), "n": ("int", None), "p": ("string", None),
    }, decided


def undecided(data):
    # --trace embeds the program without its notes (DD#138 rule 8), so a
    # function only a note calls appears there with no call: no signature,
    # unresolved slots and an untyped parameter.
    facts = data["facts"]
    functions = {row["name"]: row for row in facts["functions"]}
    assert functions["relay_head"]["collections"] is None
    assert functions["greet"]["collections"] is None
    assert functions["head"]["collections"] == {"arity": 1, "slots": [None] * 5}
    bindings = {row["id"]: row["name"] for row in facts["bindings"]}
    typed = {row["binding"] for row in facts["types"]["bindings"]}
    who = functions["greet"]["scalars"]["parameters"]
    assert [bindings[binding] for binding in who] == ["who"] and who[0] not in typed
    assert any(row["value"] is None for row in facts["types"]["scalar_words"])


CHECKS = {
    "envelope": envelope, "command": command, "arithmetic_loop": arithmetic_loop,
    "handlers": handlers, "increment": increment, "cell": cell, "c_for": c_for,
    "escaping": escaping, "embedded": embedded, "empty": empty,
    "source_names": source_names, "exact_values": exact_values,
    "collections": collections, "capture_results": capture_results,
    "observations": observations, "isolated": isolated, "provenance": provenance,
    "storage": storage,
    "modifiers": modifiers, "parameters": parameters, "undecided": undecided,
}

CHECKS[sys.argv[1]](load(sys.argv[2]))
