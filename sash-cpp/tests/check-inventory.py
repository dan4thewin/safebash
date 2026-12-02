#!/usr/bin/env python3
"""Check the tracked source inventory against the refreshed native code index."""

import argparse
import copy
import json
import re
import subprocess
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
DEFAULT = ROOT / "notes-exp/tasks/cpp-current-main-inventory.json"
ENUMS = {
    "stmt": "StmtKind",
    "expr": "ExprKind",
    "arith": "ArithExprKind",
    "arith-op": "IrArithOp",
    "unary-arith-op": "IrUnaryArithOp",
    "assign-op": "AssignOp",
    "var-type": "VarType",
    "decl-keyword": "DeclKeyword",
    "redirect": "RedirectOp",
    "list-op": "ListOp",
    "group-origin": "GroupOrigin",
    "attest-form": "AttestForm",
    "attest-predicate": "AttestPredicate",
    "test-expr": "TestExprKind",
}
FACTS = {
    "location", "binding", "type", "signature", "target", "operand", "result",
    "control", "capture", "fd", "validation", "publication", "regex", "signal",
}
POSITIONS = {
    "roots", "structural-bodies", "capture-bodies", "word-parts", "defaults",
    "subscripts", "arithmetic-imports", "test-patterns", "binding-operands",
    "redirect-targets", "collection-literals", "c-for-clauses",
}
SURFACE_FORMS = {
    "trusted-read", "splats", "substring-and-normalized-sugar", "self-tail",
    "word-and-value-for", "external-command", "external-stdout-capture",
    "general-stdout-capture", "scratch-and-bulk-publication", "err-attempts",
}


def source_vocabulary():
    if not (ROOT / ".indexnudge-rust.db").is_file():
        raise ValueError("the integration worktree's native source index is required")
    authorities = [
        (prefix, "sash/src/ir.rs", name, "", "enum")
        for prefix, name in ENUMS.items()
    ] + [
        ("builtin", "sash/src/ssa.rs", "from_name", "BuiltinCmd", "method"),
        ("intrinsic", "sash/src/resolve.rs", "INTRINSICS", "", "const"),
        ("unary-test", "sash/src/parse/parser.rs", "is_unary_test_op", "", "function"),
        ("binary-test", "sash/src/parse/parser.rs", "is_binary_test_op", "", "function"),
    ]
    values = ",".join(
        "(" + ",".join("'" + part.replace("'", "''") + "'" for part in row) + ")"
        for row in authorities
    )
    query = f"""
        WITH wanted(prefix,file,name,parent,kind) AS (VALUES {values})
        SELECT w.prefix, s.start_line, s.end_line, l.content
        FROM wanted w JOIN symbols s
          ON s.file=w.file AND s.name=w.name AND s.kind=w.kind
          AND COALESCE(s.parent,'')=w.parent
        JOIN lines l ON l.file=s.file
          AND l.line_num BETWEEN s.start_line AND s.end_line
        ORDER BY w.prefix,l.line_num;
    """
    result = subprocess.run(
        ["sqlite3", "-json", ".indexnudge-rust.db", query],
        cwd=ROOT, capture_output=True, text=True, timeout=120, check=True,
    )
    sites = {}
    tokens = set()
    for row in json.loads(result.stdout):
        prefix = row["prefix"]
        sites.setdefault(prefix, set()).add((row["start_line"], row["end_line"]))
        line = row["content"]
        if prefix in ENUMS:
            names = re.findall(r"^    ([A-Z]\w*)\s*[,({]", line)
        else:
            if line.lstrip().startswith("//"):
                continue
            names = re.findall(r'"([^"\\]*)"', line)
        tokens.update(f"{prefix}:{name}" for name in names)
    for prefix, *_ in authorities:
        if len(sites.get(prefix, set())) != 1:
            raise ValueError(f"{prefix}: expected one indexed authority, got {sites.get(prefix)}")
        if not any(token.startswith(prefix + ":") for token in tokens):
            raise ValueError(f"{prefix}: indexed authority yielded no vocabulary")
    return tokens


def validate(document, vocabulary):
    errors = []
    if document.get("format") != 1:
        errors.append("unsupported inventory format")
    facts = document.get("facts", {})
    if set(facts) != FACTS:
        errors.append(f"required facts differ: {sorted(set(facts) ^ FACTS)}")

    def fields(row, label, required):
        for key in required:
            value = row.get(key)
            if not isinstance(value, str) or not value.strip():
                errors.append(f"{label}: missing {key}")

    def references(row, label, needs_facts=True):
        owner = row.get("owner", "")
        if not re.fullmatch(r"notes-exp/tasks/[a-z0-9-]+\.md", owner):
            errors.append(f"{label}: missing/invalid owner")
        elif not (ROOT / owner).is_file():
            errors.append(f"{label}: nonexistent owner {owner}")
        evidence = row.get("evidence")
        if not isinstance(evidence, list) or not evidence:
            errors.append(f"{label}: missing evidence")
        else:
            for citation in evidence:
                path = Path(citation.split("#")[0])
                if path.is_absolute() or ".." in path.parts or not (ROOT / path).is_file():
                    errors.append(f"{label}: nonexistent/locality-invalid evidence {citation}")
        if needs_facts:
            used = row.get("facts")
            if not isinstance(used, list) or not used:
                errors.append(f"{label}: missing fact references")
            else:
                for fact in used:
                    if fact not in facts:
                        errors.append(f"{label}: missing required fact {fact}")

    for name, row in facts.items():
        fields(row, f"fact {name}", ("available", "missing"))
        references(row, f"fact {name}", needs_facts=False)
    for row in document.get("pending_native", []):
        fields(row, "pending native rule", ("rule",))
        references(row, "pending native rule", needs_facts=False)

    positions = document.get("positions", [])
    ids = [row.get("id") for row in positions]
    if len(set(ids)) != len(ids) or set(ids) != POSITIONS:
        errors.append("required positions missing, unexpected or duplicated")
    for row in positions:
        label = f"position {row.get('id')}"
        fields(row, label, ("id", "rule", "acceptance"))
        references(row, label)

    operations = document.get("operations", [])
    ids = [row.get("id") for row in operations]
    if not ids or len(set(ids)) != len(ids):
        errors.append("operations absent or duplicated")
    for name in sorted(SURFACE_FORMS - set(ids)):
        errors.append(f"missing semantic form {name}")
    covered = set()
    for row in operations:
        label = f"operation {row.get('id')}"
        fields(row, label, ("id", "rule", "cpp", "gap", "acceptance"))
        references(row, label)
        if row.get("first_slice") not in {"required", "refuse", "internal"}:
            errors.append(f"{label}: missing first-slice disposition")
        covers = row.get("covers")
        if not isinstance(covers, list):
            errors.append(f"{label}: missing coverage tokens")
        else:
            covered.update(covers)
    for token in sorted(vocabulary - covered):
        errors.append(f"uncovered source operation {token}")
    for token in sorted(covered - vocabulary):
        errors.append(f"stale source operation {token}")
    return errors


def omission_controls(document, vocabulary):
    cases = []
    changed = copy.deepcopy(document)
    changed["operations"] = [
        row for row in changed["operations"] if row["id"] != "if-and-while"
    ]
    cases.append(("operation", changed, "uncovered source operation stmt:If"))
    changed = copy.deepcopy(document)
    del changed["facts"]["signature"]
    cases.append(("fact", changed, "operation calls-and-functions: missing required fact signature"))
    changed = copy.deepcopy(document)
    del changed["operations"][0]["owner"]
    cases.append(("owner", changed, "operation literal-words: missing/invalid owner"))
    for label, changed, expected in cases:
        errors = validate(changed, vocabulary)
        if expected not in errors:
            raise ValueError(f"{label} omission did not produce its expected failure: {errors}")
        print(f"PASS {label} omission: {expected}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--inventory", type=Path, default=DEFAULT)
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()
    try:
        document = json.loads(args.inventory.read_text())
        vocabulary = source_vocabulary()
        errors = validate(document, vocabulary)
        if errors:
            raise ValueError("\n".join(errors))
        print(
            f"PASS inventory: {len(document['operations'])} operation families, "
            f"{len(vocabulary)} source tokens, {len(FACTS)} required facts, "
            f"{len(POSITIONS)} positions"
        )
        if args.self_test:
            omission_controls(document, vocabulary)
    except subprocess.CalledProcessError as error:
        parser.exit(1, f"inventory: source-index query failed:\n{error.stderr}")
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        parser.exit(1, f"inventory: {error}\n")


if __name__ == "__main__":
    main()
