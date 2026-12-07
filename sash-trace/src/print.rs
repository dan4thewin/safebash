//! Render checked JSON IR as equivalent sash source.
//!
//! Every structural node must be printed or refused; nothing is dropped.
//! Node field sets are checked exactly. With `trace` enabled, stderr echo
//! lines are inserted at function entry, branch arms, loop bodies, handler
//! entry and after scalar global stores. An echo that would precede a
//! status/PID/wait-status read or an attest moves after that statement.

use serde_json::{Map, Value};
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};

type R<T> = Result<T, String>;

/// A rendered line with the source position of the statement it prints.
type Line = (Option<(u64, u64)>, String);

pub struct Options {
    pub trace: bool,
}

#[derive(Clone, Copy)]
struct Node<'a> {
    obj: &'a Map<String, Value>,
    kind: &'a str,
}

fn as_node<'a>(v: &'a Value) -> R<Node<'a>> {
    let obj = v
        .as_object()
        .ok_or_else(|| format!("invalid IR: expected a node, found {v}"))?;
    let kind = obj
        .get("kind")
        .and_then(Value::as_str)
        .ok_or("invalid IR: node without a kind")?;
    for required in ["id", "origin"] {
        if !obj.contains_key(required) {
            return Err(format!("invalid IR: {kind} node without {required}"));
        }
    }
    Ok(Node { obj, kind })
}

impl<'a> Node<'a> {
    /// Require exactly these kind-specific fields (plus id/kind/origin).
    fn fields(self, names: &[&str]) -> R<Self> {
        for key in self.obj.keys() {
            if !matches!(key.as_str(), "id" | "kind" | "origin") && !names.contains(&key.as_str()) {
                return Err(format!(
                    "invalid IR: unknown field {key:?} on {}",
                    self.kind
                ));
            }
        }
        for name in names {
            if !self.obj.contains_key(*name) {
                return Err(format!("invalid IR: {} node without {name}", self.kind));
            }
        }
        Ok(self)
    }
    fn get(self, key: &str) -> &'a Value {
        &self.obj[key]
    }
    fn str(self, key: &str) -> R<&'a str> {
        self.get(key)
            .as_str()
            .ok_or_else(|| format!("invalid IR: {}.{key} is not a string", self.kind))
    }
    fn opt(self, key: &str) -> Option<&'a Value> {
        match self.get(key) {
            Value::Null => None,
            v => Some(v),
        }
    }
    fn arr(self, key: &str) -> R<&'a Vec<Value>> {
        self.get(key)
            .as_array()
            .ok_or_else(|| format!("invalid IR: {}.{key} is not an array", self.kind))
    }
    fn boolean(self, key: &str) -> R<bool> {
        self.get(key)
            .as_bool()
            .ok_or_else(|| format!("invalid IR: {}.{key} is not a boolean", self.kind))
    }
    fn id(self) -> Option<u64> {
        self.obj["id"].as_u64()
    }
    /// The source position (line, column) recorded on this node, if any.
    fn position(self) -> Option<(u64, u64)> {
        position(&self.obj["origin"])
    }
}

fn position(origin: &Value) -> Option<(u64, u64)> {
    let o = origin.as_object()?;
    match o.get("kind")?.as_str()? {
        "exact" => Some((
            o.get("start_line")?.as_u64()?,
            o.get("start_column")?.as_u64()?,
        )),
        "enclosing" => Some((o.get("line")?.as_u64()?, o.get("column")?.as_u64()?)),
        _ => None,
    }
}

fn unsupported(what: &str, node: Node) -> String {
    match node.position() {
        Some((line, col)) => format!("unsupported: {what} at {line}:{col}"),
        None => format!("unsupported: {what}"),
    }
}

/// Facts the trace pass consults. The printer itself needs none.
#[derive(Default)]
struct Facts {
    /// Assignment/declaration-target node -> written binding.
    targets: BTreeMap<u64, String>,
    /// Scalar bindings owned by the global scope -> source spelling.
    scalar_globals: BTreeMap<String, String>,
    /// Captures the producer judged buffer-eligible.
    buffered: BTreeSet<u64>,
    /// Scratch bindings (read only inside their attest arm).
    scratch: BTreeSet<String>,
}

fn node_rows<'a>(facts: &'a Value, key: &str) -> R<Vec<(u64, &'a Value)>> {
    let rows = facts
        .get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| format!("invalid IR: missing facts.{key}"))?;
    rows.iter()
        .map(|row| {
            let node = row.get("node").and_then(Value::as_u64);
            match (node, row.get("value")) {
                (Some(node), Some(value)) => Ok((node, value)),
                _ => Err(format!("invalid IR: malformed facts.{key} row")),
            }
        })
        .collect()
}

impl Facts {
    fn read(doc: &Value) -> R<Self> {
        let facts = doc.get("facts").ok_or("invalid IR: missing facts")?;
        let mut out = Facts::default();
        for (node, value) in node_rows(facts, "references")? {
            let reference = &value["reference"];
            if value["role"]["kind"] == "target" && reference["kind"] == "ordinary" {
                let binding = reference["binding"]
                    .as_str()
                    .ok_or("invalid IR: reference without binding")?;
                out.targets.insert(node, binding.to_string());
            }
        }
        let scopes = facts["scopes"]
            .as_array()
            .ok_or("invalid IR: missing facts.scopes")?;
        let global: Vec<_> = scopes
            .iter()
            .filter(|s| s["owner"]["kind"] == "global")
            .filter_map(|s| s["id"].as_u64())
            .collect();
        let [global] = global.as_slice() else {
            return Err("invalid IR: expected exactly one global scope".into());
        };
        let mut scalar = BTreeSet::new();
        for row in facts["types"]["bindings"]
            .as_array()
            .ok_or("invalid IR: missing facts.types.bindings")?
        {
            if row["collection"].is_null() {
                if let Some(b) = row["binding"].as_str() {
                    scalar.insert(b.to_string());
                }
            }
        }
        for b in facts["bindings"]
            .as_array()
            .ok_or("invalid IR: missing facts.bindings")?
        {
            let (Some(id), Some(name), Some(owner)) =
                (b["id"].as_str(), b["name"].as_str(), b["owner"].as_u64())
            else {
                return Err("invalid IR: malformed binding".into());
            };
            if owner == *global && scalar.contains(id) {
                out.scalar_globals.insert(id.to_string(), name.to_string());
            }
        }
        for (node, value) in node_rows(facts, "acquisitions")? {
            let class = &value["classification"];
            if !matches!(
                class["kind"].as_str(),
                Some("value" | "output" | "file_read" | "unresolved")
            ) {
                return Err("invalid IR: unknown acquisition classification".into());
            }
            if class["kind"] == "output" && class["buffer_eligible"] == Value::Bool(true) {
                out.buffered.insert(node);
            }
        }
        for row in facts["binding_properties"]["scratch"]
            .as_array()
            .ok_or("invalid IR: missing facts.binding_properties.scratch")?
        {
            if let Some(b) = row["binding"].as_str() {
                out.scratch.insert(b.to_string());
            }
        }
        Ok(out)
    }
}

/// How the lexer reads an unquoted word in this position.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ctx {
    Plain,
    /// Assignment values and regex operands: punctuation stays literal.
    Raw,
}

/// A trace record waiting for a safe place to be written.
enum Pending {
    Entry(String),
    Store { binding: String, text: String },
}

impl Pending {
    fn text(&self) -> &str {
        match self {
            Pending::Entry(text) | Pending::Store { text, .. } => text,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pos {
    Statement,
    Condition,
    ListLeft,
}

struct Printer {
    trace: bool,
    facts: Facts,
    /// Functions whose bodies run inside a buffer-eligible capture. A
    /// redirected echo there would make the capture kernel-backed (and its
    /// output tainted), so they are printed without trace lines.
    quiet_functions: BTreeSet<String>,
    /// Nonzero while printing a body that must not receive trace lines.
    quiet: Cell<usize>,
}

const INDENT: &str = "    ";

pub fn render(doc: &Value, options: &Options) -> R<String> {
    let program = doc
        .get("program")
        .and_then(Value::as_object)
        .ok_or("invalid IR: missing program")?;
    for key in program.keys() {
        if !matches!(key.as_str(), "body" | "exit" | "err") {
            return Err(format!("invalid IR: unknown program field {key:?}"));
        }
    }
    let facts = Facts::read(doc)?;
    let mut quiet_functions = buffered_callees(&doc["program"], &facts.buffered);
    quiet_functions.extend(stderr_redirected_callees(&doc["program"]));
    let printer = Printer {
        // Trace lines go to fd 2; a program that rebinds it persistently
        // would receive them in whatever fd 2 now names.
        trace: options.trace && !rebinds_stderr(&doc["program"]),
        facts,
        quiet_functions,
        quiet: Cell::new(0),
    };
    let main = as_node(&program["body"])?.fields(&["statements"])?;
    let mut items: Vec<Line> = Vec::new();
    // Main statements keep their order; handlers are placed at their
    // original source position so reparsing assigns the same node order.
    let mut handlers = Vec::new();
    for (key, label) in [("exit", "EXIT"), ("err", "ERR")] {
        if let Some(body) = program.get(key).filter(|v| !v.is_null()) {
            let body_node = as_node(body)?;
            let entry = Some(format!("+ {label}"));
            let text = format!("{label} {}", printer.block(body, 0, entry)?);
            handlers.push((body_node.position(), text));
        }
    }
    let main_text = printer.statements(main.arr("statements")?, 0)?;
    for (pos, text) in main_text {
        items.push((pos, text));
    }
    for (pos, text) in handlers {
        let at = match pos {
            Some(p) => items
                .iter()
                .position(|(q, _)| q.is_some_and(|q| q > p))
                .unwrap_or(items.len()),
            None => items.len(),
        };
        items.insert(at, (pos, text));
    }
    let mut out = String::new();
    for (_, text) in items {
        out.push_str(&text);
        out.push('\n');
    }
    Ok(out)
}

/// A trace record. `write` of one literal word is a single write call, so
/// fixed records from concurrent processes cannot interleave.
fn trace_echo(text: &str) -> String {
    format!("write \"{text}$\\n\" >&2")
}

fn line_of(node: Node) -> String {
    node.position()
        .map(|(l, _)| format!("L{l}"))
        .unwrap_or_else(|| "L?".into())
}

impl Printer {
    fn tracing(&self) -> bool {
        self.trace && self.quiet.get() == 0
    }

    fn quietly<T>(&self, f: impl FnOnce() -> R<T>) -> R<T> {
        self.quiet.set(self.quiet.get() + 1);
        let out = f();
        self.quiet.set(self.quiet.get() - 1);
        out
    }

    /// Render a body's statements at one indentation, inserting trace echoes.
    /// Each item carries the statement's source position.
    fn statements(&self, stmts: &[Value], ind: usize) -> R<Vec<Line>> {
        self.statements_with(stmts, ind, None)
    }

    fn statements_with(&self, stmts: &[Value], ind: usize, entry: Option<String>) -> R<Vec<Line>> {
        let pad = INDENT.repeat(ind);
        let mut out = Vec::new();
        let mut pending: Vec<Pending> = entry.into_iter().map(Pending::Entry).collect();
        for (i, stmt) in stmts.iter().enumerate() {
            let node = as_node(stmt)?;
            if !pending.is_empty() && !restricted(stmt)? && sets_status(stmt) {
                for record in pending.drain(..) {
                    out.push((None, format!("{pad}{}", trace_echo(record.text()))));
                }
            } else {
                // A store record crossing a compound statement or a rewrite of
                // its binding would report the wrong moment or value.
                let compound = matches!(
                    node.kind,
                    "if" | "while" | "c_for" | "for" | "case" | "group" | "function"
                );
                let written = self.written(stmt);
                pending.retain(|r| match r {
                    Pending::Entry(_) => true,
                    Pending::Store { binding, .. } => !compound && !written.contains(binding),
                });
            }
            let text = self.stmt(stmt, ind, Pos::Statement)?;
            out.push((node.position(), format!("{pad}{text}")));
            if self.tracing() {
                pending.extend(self.store_traces(stmt, stmts.get(i + 1))?);
            }
        }
        // An echo is written only just before a statement that sets status
        // itself, so the status it leaves is never observed. Otherwise
        // (including at the end of a body) it is dropped.
        Ok(out)
    }

    fn block(&self, body: &Value, ind: usize, entry: Option<String>) -> R<String> {
        let node = as_node(body)?.fields(&["statements"])?;
        if node.kind != "body" {
            return Err(format!("invalid IR: expected body, found {}", node.kind));
        }
        let entry = if self.tracing() { entry } else { None };
        let lines = self.statements_with(node.arr("statements")?, ind + 1, entry)?;
        let mut out = String::from("{\n");
        for (_, line) in lines {
            out.push_str(&line);
            out.push('\n');
        }
        out.push_str(&INDENT.repeat(ind));
        out.push('}');
        Ok(out)
    }

    /// Bindings an assignment or declaration statement writes directly.
    fn written(&self, stmt: &Value) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        walk(stmt, &mut |v| {
            if let Some(binding) = v
                .get("id")
                .and_then(Value::as_u64)
                .and_then(|id| self.facts.targets.get(&id))
            {
                out.insert(binding.clone());
            }
        });
        out
    }

    /// Trace records for scalar global stores made by this statement.
    fn store_traces(&self, stmt: &Value, next: Option<&Value>) -> R<Vec<Pending>> {
        let node = as_node(stmt)?;
        let mut writes = Vec::new();
        match node.kind {
            "assignment" => {
                if node.opt("index").is_none() {
                    writes.push((node, node.get("value")));
                }
            }
            "declaration" => {
                for target in node.arr("assignments")? {
                    let t = as_node(target)?;
                    writes.push((t, t.get("value")));
                }
            }
            _ => {}
        }
        let mut out = Vec::new();
        for (target, value) in writes {
            let Some(binding) = target.id().and_then(|id| self.facts.targets.get(&id)) else {
                continue;
            };
            let Some(name) = self.facts.scalar_globals.get(binding) else {
                continue;
            };
            if name == "_" || self.facts.scratch.contains(binding) {
                continue;
            }
            let line = line_of(target);
            let attested_next = next.is_some_and(|n| attests(n, name));
            // The value is read only where it is plainly clean: a constant, or
            // right after its attest. Anything else is the compiler's taint
            // judgement, which the augmentor does not repeat.
            let text = if constant(value) || attested_next {
                format!("+ store {line} {name}=[${{{name}}}]")
            } else {
                format!("+ store {line} {name}")
            };
            out.push(Pending::Store {
                binding: binding.clone(),
                text,
            });
        }
        Ok(out)
    }

    fn stmts_inline(&self, body: &Value, ind: usize, pos: Pos) -> R<String> {
        let node = as_node(body)?.fields(&["statements"])?;
        let parts = node
            .arr("statements")?
            .iter()
            .map(|s| self.stmt(s, ind, pos))
            .collect::<R<Vec<_>>>()?;
        Ok(parts.join("; "))
    }

    fn stmt(&self, v: &Value, ind: usize, pos: Pos) -> R<String> {
        let n = as_node(v)?;
        Ok(match n.kind {
            "assignment" => {
                let n = n.fields(&["name", "op", "index", "value"])?;
                self.assignment(n)?
            }
            "declaration" => {
                let n = n.fields(&["keyword", "type", "flags", "assignments"])?;
                self.declaration(n)?
            }
            "command" => {
                let n = n.fields(&["name", "source_name", "args", "best_effort"])?;
                self.command(n)?
            }
            "pipeline" => {
                let n = n.fields(&["negated", "commands"])?;
                let parts = n
                    .arr("commands")?
                    .iter()
                    .map(|c| self.stmt(c, ind, Pos::Statement))
                    .collect::<R<Vec<_>>>()?;
                let text = parts.join(" | ");
                if n.boolean("negated")? {
                    format!("! {text}")
                } else {
                    text
                }
            }
            "if" => {
                let n = n.fields(&["condition", "then", "elifs", "else"])?;
                let line = line_of(n);
                let mut text = format!(
                    "if {} {}",
                    self.stmts_inline(n.get("condition"), ind, Pos::Condition)?,
                    self.block(n.get("then"), ind, Some(format!("+ if {line} then")))?
                );
                for (i, clause) in n.arr("elifs")?.iter().enumerate() {
                    let c = clause
                        .as_object()
                        .filter(|o| {
                            o.len() == 2 && o.contains_key("condition") && o.contains_key("body")
                        })
                        .ok_or("invalid IR: malformed elif")?;
                    text.push_str(&format!(
                        " elif {} {}",
                        self.stmts_inline(&c["condition"], ind, Pos::Condition)?,
                        self.block(&c["body"], ind, Some(format!("+ if {line} elif {}", i + 1)))?
                    ));
                }
                if let Some(e) = n.opt("else") {
                    text.push_str(&format!(
                        " else {}",
                        self.block(e, ind, Some(format!("+ if {line} else")))?
                    ));
                }
                text
            }
            "while" => {
                let n = n.fields(&["until", "condition", "body"])?;
                let word = if n.boolean("until")? {
                    "until"
                } else {
                    "while"
                };
                format!(
                    "{word} {} {}",
                    self.stmts_inline(n.get("condition"), ind, Pos::Condition)?,
                    self.block(n.get("body"), ind, Some(format!("+ {word} {}", line_of(n))))?
                )
            }
            "c_for" => {
                let n = n.fields(&["init", "condition", "update", "body"])?;
                format!(
                    "for (( {}; {}; {} )) {}",
                    self.arith_section(n.get("init"))?,
                    self.arith_section(n.get("condition"))?,
                    self.arith_section(n.get("update"))?,
                    self.block(n.get("body"), ind, Some(format!("+ for {}", line_of(n))))?
                )
            }
            "for" => {
                let n = n.fields(&["variable", "words", "body"])?;
                let words = self.words(n.arr("words")?)?;
                format!(
                    "for {} in {} {}",
                    n.str("variable")?,
                    words,
                    self.block(n.get("body"), ind, Some(format!("+ for {}", line_of(n))))?
                )
            }
            "case" => {
                let n = n.fields(&["op", "value", "items"])?;
                self.case(n, ind)?
            }
            "function" => {
                let n = n.fields(&["name", "return_annotation", "body"])?;
                let name = n.str("name")?;
                let result = match n.opt("return_annotation") {
                    None => String::new(),
                    Some(Value::String(s)) if s == "int" => " -> int".into(),
                    Some(other) => return Err(format!("invalid IR: return annotation {other}")),
                };
                let body = || self.block(n.get("body"), ind, Some(format!("+ fn {name}")));
                let body = if self.quiet_functions.contains(name) {
                    self.quietly(body)?
                } else {
                    body()?
                };
                format!("fn {name}{result} {body}")
            }
            "redirected" => {
                let n = n.fields(&["statement", "redirects"])?;
                let mut text = self.stmt(n.get("statement"), ind, Pos::Statement)?;
                for r in n.arr("redirects")? {
                    text.push(' ');
                    text.push_str(&self.redirect(r)?);
                }
                text
            }
            "list" => {
                let n = n.fields(&["op", "left", "right"])?;
                let op = n.str("op")?;
                let left = self.stmt(n.get("left"), ind, Pos::ListLeft)?;
                match op {
                    "and" | "or" => {
                        let right = as_node(n.get("right"))?;
                        if right.kind == "list" {
                            return Err(unsupported("right-nested list", n));
                        }
                        let sym = if op == "and" { "&&" } else { "||" };
                        format!(
                            "{left} {sym} {}",
                            self.stmt(n.get("right"), ind, Pos::Statement)?
                        )
                    }
                    "background" => {
                        if !synthesized_true(n.get("right"))? {
                            return Err(unsupported(
                                "background list with an explicit right operand",
                                n,
                            ));
                        }
                        format!("{left} &")
                    }
                    other => return Err(format!("invalid IR: list op {other:?}")),
                }
            }
            "group" => {
                let n = n.fields(&["body"])?;
                let body = as_node(n.get("body"))?.fields(&["statements"])?;
                let comma = if pos == Pos::ListLeft {
                    Err(String::new())
                } else {
                    body.arr("statements")?
                        .iter()
                        .map(|s| self.arith_stmt(s))
                        .collect::<R<Vec<_>>>()
                };
                match comma {
                    Ok(items) if !items.is_empty() => format!("(( {} ))", items.join(", ")),
                    _ if pos == Pos::Condition => {
                        return Err(unsupported("braced group in a condition", n));
                    }
                    _ => self.block(n.get("body"), ind, None)?,
                }
            }
            "suppressed" => {
                let n = n.fields(&["statement"])?;
                format!("- {}", self.stmt(n.get("statement"), ind, pos)?)
            }
            "negated" => {
                let n = n.fields(&["statement"])?;
                format!("! {}", self.stmt(n.get("statement"), ind, pos)?)
            }
            "return_producer" => {
                let n = n.fields(&["statement"])?;
                format!("return {}", self.stmt(n.get("statement"), ind, pos)?)
            }
            "arith_test" => {
                let n = n.fields(&["expression"])?;
                format!("(( {} ))", self.arith(n.get("expression"))?)
            }
            other => return Err(format!("invalid IR: unknown statement kind {other:?}")),
        })
    }

    fn assignment(&self, n: Node) -> R<String> {
        let name = n.str("name")?;
        let op = n.str("op")?;
        let arithmetic = !matches!(op, "set" | "append");
        let target = match n.opt("index") {
            None => name.to_string(),
            Some(index) if arithmetic => format!("{name}[{}]", self.arith_index(index)?),
            Some(index) => format!("{name}[{}]", self.target_index(index)?),
        };
        let value = n.get("value");
        Ok(match op {
            "set" => format!("{target}={}", self.value(value)?),
            "append" => format!("{target}+={}", self.value(value)?),
            op => {
                let sym =
                    arith_symbol(op).ok_or_else(|| format!("invalid IR: assignment op {op:?}"))?;
                format!("(( {target} {sym}= {} ))", self.arith_value(value)?)
            }
        })
    }

    /// The arithmetic text of an assignment RHS used in an arithmetic context.
    fn arith_value(&self, value: &Value) -> R<String> {
        let v = as_node(value)?;
        match v.kind {
            "arithmetic" => self.arith(v.fields(&["expression"])?.get("expression")),
            _ => Err(unsupported(
                "non-arithmetic value in an arithmetic assignment",
                v,
            )),
        }
    }

    /// A subscript written inside `[…]`.
    fn index(&self, index: &Value) -> R<String> {
        self.subscript(index, false)
    }

    fn target_index(&self, index: &Value) -> R<String> {
        self.subscript(index, true)
    }

    fn subscript(&self, index: &Value, target: bool) -> R<String> {
        let n = as_node(index)?;
        if n.kind == "literal" {
            let value = n.fields(&["value"])?.str("value")?;
            if raw_safe(value) && !value.contains(']') {
                return Ok(value.to_string());
            }
            // An expansion's subscript keeps balanced brackets literally; an
            // assignment target's quotes are removed by the parser.
            if !target && raw_safe(value) && balanced(value) {
                return Ok(value.to_string());
            }
            if target && quoted_safe(value) {
                return Ok(format!("\"{value}\""));
            }
            return Err(unsupported(&format!("subscript {value:?}"), n));
        }
        if n.kind == "single_quoted" {
            let value = n.fields(&["value"])?.str("value")?;
            if let [c] = value.chars().collect::<Vec<_>>().as_slice() {
                if let Some(short) = shorthand(*c) {
                    return Ok(short);
                }
            }
        }
        if n.kind == "concat" {
            let parts = n.fields(&["parts"])?.arr("parts")?;
            let text = self.concat(parts, Ctx::Raw)?;
            if !text.contains(']') {
                return Ok(text);
            }
        }
        self.word(index)
    }

    /// A subscript inside arithmetic: its expression without `$(( ))`.
    fn arith_index(&self, index: &Value) -> R<String> {
        let n = as_node(index)?;
        match n.kind {
            "arithmetic" => self.arith(n.fields(&["expression"])?.get("expression")),
            _ => self.index(index),
        }
    }

    fn declaration(&self, n: Node) -> R<String> {
        let flags: Vec<&str> = n
            .arr("flags")?
            .iter()
            .map(|f| {
                f.as_str()
                    .ok_or_else(|| "invalid IR: declaration flag".to_string())
            })
            .collect::<R<_>>()?;
        let keyword = match (n.str("keyword")?, n.str("type")?, flags.as_slice()) {
            ("declare", "string", []) => "str",
            ("declare", "int", []) => "int",
            ("readonly", "string", ["-r"]) => "const",
            ("readonly", "int", ["-r"]) => "const int",
            ("declare", "string", ["-a"]) => "array",
            ("declare", "int", ["-a"]) => "int array",
            ("declare", "string", ["-A"]) => "map",
            ("declare", "int", ["-A"]) => "int map",
            (k, t, f) => return Err(unsupported(&format!("declaration {k} {t} {f:?}"), n)),
        };
        let mut parts = vec![keyword.to_string()];
        for target in n.arr("assignments")? {
            let t = as_node(target)?.fields(&["name", "value"])?;
            if t.kind != "declaration_target" {
                return Err(format!(
                    "invalid IR: expected declaration_target, found {}",
                    t.kind
                ));
            }
            let name = t.str("name")?;
            parts.push(match t.opt("value") {
                None => name.to_string(),
                Some(value) => format!("{name}={}", self.value(value)?),
            });
        }
        Ok(parts.join(" "))
    }

    fn command(&self, n: Node) -> R<String> {
        let name = n.get("name");
        let args = n.arr("args")?;
        let head = as_node(name)?;
        let mut words = Vec::new();
        if n.boolean("best_effort")? {
            words.push(":".to_string());
        }
        if head.kind == "literal" && head.get("value") == "[[" {
            // `[[ … ]]` is a command whose sole argument is the test.
            if let [test] = args.as_slice() {
                if as_node(test)?.kind == "test" {
                    return self.word(test);
                }
            }
            return Err(unsupported("malformed [[ command", n));
        }
        if head.kind == "literal" && head.get("value") == "attest" {
            return self.attest(n, args);
        }
        words.push(self.word(name)?);
        for a in args {
            words.push(self.word(a)?);
        }
        Ok(words.join(" "))
    }

    /// `attest NAME PRED` or `attest BINDER… in COLLECTION PRED`.
    fn attest(&self, n: Node, args: &[Value]) -> R<String> {
        let Some((predicate, names)) = args.split_last() else {
            return Err(unsupported("attest without a predicate", n));
        };
        let names = names.iter().map(|a| self.word(a)).collect::<R<Vec<_>>>()?;
        let pred = as_node(predicate)?;
        let pred = match pred.kind {
            "test" => self.word(predicate)?,
            "arithmetic" => format!(
                "(( {} ))",
                self.arith(pred.fields(&["expression"])?.get("expression"))?
            ),
            _ => return Err(unsupported("attest predicate", pred)),
        };
        Ok(match names.as_slice() {
            [] => return Err(unsupported("attest without a subject", n)),
            [subject] => format!("attest {subject} {pred}"),
            [binders @ .., collection] => {
                format!("attest {} in {collection} {pred}", binders.join(" "))
            }
        })
    }

    fn case(&self, n: Node, ind: usize) -> R<String> {
        let line = line_of(n);
        let op = n.str("op")?;
        let ctx = if op == "=~" { Ctx::Raw } else { Ctx::Plain };
        let mut text = format!("[[ {} {op}", self.word(n.get("value"))?);
        for (i, item) in n.arr("items")?.iter().enumerate() {
            let o = item
                .as_object()
                .filter(|o| o.len() == 3)
                .ok_or("invalid IR: malformed case item")?;
            let default = o
                .get("default")
                .and_then(Value::as_bool)
                .ok_or("invalid IR: case item default")?;
            let patterns = o
                .get("patterns")
                .and_then(Value::as_array)
                .ok_or("invalid IR: case item patterns")?;
            let body = o.get("body").ok_or("invalid IR: case item body")?;
            if default {
                if !patterns.is_empty() {
                    return Err(unsupported("default case item with patterns", n));
                }
                text.push_str(&format!(
                    " || {}",
                    self.block(body, ind, Some(format!("+ case {line} default")))?
                ));
            } else {
                for pattern in patterns {
                    text.push(' ');
                    text.push_str(&self.word_in(pattern, ctx)?);
                }
                text.push_str(&format!(
                    " {}",
                    self.block(body, ind, Some(format!("+ case {line} arm {}", i + 1)))?
                ));
            }
        }
        text.push_str(" ]]");
        Ok(text)
    }

    fn redirect(&self, r: &Value) -> R<String> {
        let o = r
            .as_object()
            .filter(|o| {
                o.len() == 3
                    && o.contains_key("fd")
                    && o.contains_key("op")
                    && o.contains_key("target")
            })
            .ok_or("invalid IR: malformed redirect")?;
        let fd = match &o["fd"] {
            Value::Null => String::new(),
            v => v.as_i64().ok_or("invalid IR: redirect fd")?.to_string(),
        };
        let op = match o["op"].as_str() {
            Some("write") => ">",
            Some("append") => ">>",
            Some("read") => "<",
            Some("dup_output") => ">&",
            Some("dup_input") => "<&",
            Some("read_write") => "<>",
            _ => return Err("invalid IR: redirect op".into()),
        };
        Ok(format!("{fd}{op}{}", self.word(&o["target"])?))
    }

    // ── Arithmetic sections and statements ──────────────────────────

    fn arith_section(&self, body: &Value) -> R<String> {
        let node = as_node(body)?.fields(&["statements"])?;
        let items = node
            .arr("statements")?
            .iter()
            .map(|s| self.arith_stmt(s))
            .collect::<R<Vec<_>>>()?;
        Ok(items.join(", "))
    }

    /// A statement written inside `(( … ))`.
    fn arith_stmt(&self, v: &Value) -> R<String> {
        let n = as_node(v)?;
        match n.kind {
            "arith_test" => self.arith(n.fields(&["expression"])?.get("expression")),
            "assignment" => {
                let n = n.fields(&["name", "op", "index", "value"])?;
                let name = n.str("name")?;
                let target = match n.opt("index") {
                    None => name.to_string(),
                    Some(i) => format!("{name}[{}]", self.arith_index(i)?),
                };
                let value = self.arith_value(n.get("value"))?;
                match n.str("op")? {
                    "set" => Ok(format!("{target} = {value}")),
                    op => {
                        let sym = arith_symbol(op)
                            .ok_or_else(|| unsupported("assignment op in arithmetic", n))?;
                        Ok(format!("{target} {sym}= {value}"))
                    }
                }
            }
            "group" => {
                let body = as_node(n.fields(&["body"])?.get("body"))?.fields(&["statements"])?;
                let items = body
                    .arr("statements")?
                    .iter()
                    .map(|s| self.arith_stmt(s))
                    .collect::<R<Vec<_>>>()?;
                Ok(items.join(", "))
            }
            _ => Err(unsupported(&format!("{} inside arithmetic", n.kind), n)),
        }
    }

    // ── Words ────────────────────────────────────────────────────────

    fn words(&self, items: &[Value]) -> R<String> {
        Ok(items
            .iter()
            .map(|w| self.word(w))
            .collect::<R<Vec<_>>>()?
            .join(" "))
    }

    /// An unquoted word.
    fn word(&self, v: &Value) -> R<String> {
        self.word_in(v, Ctx::Plain)
    }

    /// An assignment or declaration value; an empty literal is `x=`.
    fn value(&self, v: &Value) -> R<String> {
        let n = as_node(v)?;
        if n.kind == "literal" && n.get("value") == "" {
            return Ok(String::new());
        }
        self.word_in(v, Ctx::Raw)
    }

    fn word_in(&self, v: &Value, ctx: Ctx) -> R<String> {
        let n = as_node(v)?;
        Ok(match n.kind {
            "literal" => {
                let value = n.fields(&["value"])?.str("value")?;
                let ok = match ctx {
                    Ctx::Plain => bare_safe(value),
                    Ctx::Raw => raw_safe(value),
                };
                if !ok {
                    return Err(unsupported(&format!("unquotable literal {value:?}"), n));
                }
                value.to_string()
            }
            "single_quoted" => quote_single(n.fields(&["value"])?.str("value")?),
            "simple_expansion" => format!("${}", n.fields(&["name"])?.str("name")?),
            "double_quoted" => {
                let parts = n.fields(&["parts"])?.arr("parts")?;
                format!("\"{}\"", self.quoted_parts(parts)?)
            }
            "concat" => self.concat(n.fields(&["parts"])?.arr("parts")?, ctx)?,
            "array" => format!("({})", self.words(n.fields(&["items"])?.arr("items")?)?),
            "assoc_array" => {
                let items = n.fields(&["items"])?.arr("items")?;
                let mut parts = Vec::new();
                for item in items {
                    let o = item
                        .as_object()
                        .filter(|o| o.len() == 2)
                        .ok_or("invalid IR: malformed assoc entry")?;
                    let key = o
                        .get("key")
                        .and_then(Value::as_str)
                        .ok_or("invalid IR: assoc key")?;
                    if !bare_safe(key) || key.contains(']') {
                        return Err(unsupported(&format!("map key {key:?}"), n));
                    }
                    parts.push(format!(
                        "[{key}]={}",
                        self.word(o.get("value").ok_or("invalid IR: assoc value")?)?
                    ));
                }
                format!("({})", parts.join(" "))
            }
            "parameter_expansion" => self.parameter(
                n.fields(&["name", "operator", "taint_off", "index", "operand"])?,
                false,
            )?,
            "subscript" => {
                let n = n.fields(&["name", "index"])?;
                format!("${{{}[{}]}}", n.str("name")?, self.index(n.get("index"))?)
            }
            "command_substitution" => {
                let body = n.fields(&["body"])?.get("body");
                format!(
                    "$({})",
                    self.quietly(|| self.stmts_inline(body, 0, Pos::Statement))?
                )
            }
            "slurp_file" => format!("$(<{})", self.word(n.fields(&["path"])?.get("path"))?),
            "arithmetic" => format!(
                "$(( {} ))",
                self.arith(n.fields(&["expression"])?.get("expression"))?
            ),
            "test" => format!(
                "[[ {} ]]",
                self.test(n.fields(&["expression"])?.get("expression"))?
            ),
            other => return Err(format!("invalid IR: unknown expression kind {other:?}")),
        })
    }

    /// Adjacent unquoted parts.
    fn concat(&self, parts: &[Value], ctx: Ctx) -> R<String> {
        let mut out = String::new();
        for (i, part) in parts.iter().enumerate() {
            let n = as_node(part)?;
            let text = match n.kind {
                "simple_expansion" => self.expansion(n, parts.get(i + 1))?,
                // `#` only starts a comment at the beginning of a word.
                "literal" if i > 0 && ctx == Ctx::Plain => {
                    let value = n.fields(&["value"])?.str("value")?;
                    if !bare_safe(&format!("x{value}")) {
                        return Err(unsupported(&format!("unquotable literal {value:?}"), n));
                    }
                    value.to_string()
                }
                _ => self.word_in(part, ctx)?,
            };
            out.push_str(&text);
        }
        Ok(out)
    }

    /// The parts inside `"…"`. A literal part needing escapes is written as
    /// one `$'…'` run, which the lexer joins into a single literal part.
    fn quoted_parts(&self, parts: &[Value]) -> R<String> {
        let mut out = String::new();
        let mut previous_literal = false;
        for (i, part) in parts.iter().enumerate() {
            let n = as_node(part)?;
            let literal = n.kind == "literal";
            let text = match n.kind {
                "literal" => {
                    let value = n.fields(&["value"])?.str("value")?;
                    if previous_literal || !quoted_safe(value) {
                        cstring(value)
                    } else {
                        value.to_string()
                    }
                }
                "simple_expansion" => self.expansion(n, parts.get(i + 1))?,
                "single_quoted" => {
                    return Err(unsupported("single-quoted part inside double quotes", n));
                }
                "parameter_expansion" => self.parameter(
                    n.fields(&["name", "operator", "taint_off", "index", "operand"])?,
                    true,
                )?,
                _ => self.word(part)?,
            };
            previous_literal = literal;
            out.push_str(&text);
        }
        Ok(out)
    }

    fn expansion(&self, n: Node, next: Option<&Value>) -> R<String> {
        let name = n.fields(&["name"])?.str("name")?;
        if next.is_some_and(|next| continues_name(next, name)) {
            return Err(unsupported(
                "simple expansion followed by a name character",
                n,
            ));
        }
        Ok(format!("${name}"))
    }

    fn parameter(&self, n: Node, quoted: bool) -> R<String> {
        let name = n.str("name")?;
        let taint = n.boolean("taint_off")?;
        let bang = if taint { "!" } else { "" };
        let base = match n.opt("index") {
            None => name.to_string(),
            Some(i) => format!("{name}[{}]", self.index(i)?),
        };
        let operand = match n.opt("operand") {
            None => None,
            Some(o) => Some(self.operand(o, quoted)?),
        };
        let operator = n
            .opt("operator")
            .map(|o| o.as_str().ok_or("invalid IR: operator"))
            .transpose()?;
        Ok(match (operator, operand) {
            (None, None) if taint => format!("${{{base}:!}}"),
            (None, None) => format!("${{{base}}}"),
            (Some(":-"), o) => format!("${{{base}:{bang}-{}}}", o.unwrap_or_default()),
            (Some(":?"), o) => format!("${{{base}:{bang}?{}}}", o.unwrap_or_default()),
            (Some(":~"), None) => format!("${{{base}:{bang}~}}"),
            (Some("substring"), Some(o)) if !taint => {
                let mut fields = o.splitn(2, ':');
                let offset = fields.next().unwrap_or_default();
                let offset = if offset.starts_with('-') {
                    format!("({offset})")
                } else {
                    offset.to_string()
                };
                match fields.next() {
                    Some(length) => format!("${{{base}:{offset}:{length}}}"),
                    None => format!("${{{base}:{offset}}}"),
                }
            }
            (Some("arrvals"), None) if taint => format!("@{{{name}:!}}"),
            (Some("arrvals"), None) => format!("@{name}"),
            (Some("arrvals_default"), None) => format!("@{{{name}:{bang}~}}"),
            (Some("arrvals_default"), Some(o)) => format!("@{{{name}:{bang}-{o}}}"),
            (Some("arrvals_abort"), o) => format!("@{{{name}:{bang}?{}}}", o.unwrap_or_default()),
            (op, _) => return Err(unsupported(&format!("parameter operator {op:?}"), n)),
        })
    }

    fn operand(&self, v: &Value, quoted: bool) -> R<String> {
        let n = as_node(v)?;
        match n.kind {
            "literal" => {
                let value = n.fields(&["value"])?.str("value")?;
                if quoted {
                    // Inside double quotes the operand is read literally up to
                    // `}`, quote characters included; `$` is rejected (SB4070).
                    if value.contains(['}', '$']) {
                        return Err(unsupported(
                            &format!("quoted parameter operand {value:?}"),
                            n,
                        ));
                    }
                    return Ok(value.to_string());
                }
                if value.contains(['}', '$', '"', '\'', '\\', '`'])
                    || value.chars().any(char::is_whitespace)
                {
                    Ok(quote_single(value))
                } else {
                    Ok(value.to_string())
                }
            }
            _ => Err(unsupported(&format!("{} parameter operand", n.kind), n)),
        }
    }

    // ── Tests and arithmetic ────────────────────────────────────────

    fn test(&self, v: &Value) -> R<String> {
        let n = as_node(v)?;
        Ok(match n.kind {
            "test_unary" => {
                let n = n.fields(&["op", "operand"])?;
                format!("{} {}", n.str("op")?, self.word(n.get("operand"))?)
            }
            "test_binary" => {
                let n = n.fields(&["op", "left", "right"])?;
                let op = n.str("op")?;
                let ctx = if op == "=~" { Ctx::Raw } else { Ctx::Plain };
                format!(
                    "{} {op} {}",
                    self.word(n.get("left"))?,
                    self.word_in(n.get("right"), ctx)?
                )
            }
            "test_not" => {
                let inner = n.fields(&["expression"])?.get("expression");
                format!("! {}", self.test_operand(inner, |_| true)?)
            }
            "test_and" | "test_or" => {
                let n = n.fields(&["left", "right"])?;
                let sym = if n.kind == "test_and" { "&&" } else { "||" };
                let kind = n.kind;
                // Mixing && and || needs explicit grouping, and a right-nested
                // chain must be grouped to keep its shape.
                let left = self.test_operand(n.get("left"), |k| k != kind)?;
                let right = self.test_operand(n.get("right"), |_| true)?;
                format!("{left} {sym} {right}")
            }
            other => return Err(format!("invalid IR: unknown test kind {other:?}")),
        })
    }

    fn test_operand(&self, v: &Value, group: impl Fn(&str) -> bool) -> R<String> {
        let kind = as_node(v)?.kind;
        let text = self.test(v)?;
        Ok(if matches!(kind, "test_and" | "test_or") && group(kind) {
            format!("( {text} )")
        } else {
            text
        })
    }

    fn arith(&self, v: &Value) -> R<String> {
        let n = as_node(v)?;
        Ok(match n.kind {
            "arith_literal" => {
                let value = n.fields(&["value"])?.get("value");
                let value = value.as_i64().ok_or("invalid IR: arithmetic literal")?;
                if value < 0 {
                    format!("0x{:X}", value as u64)
                } else {
                    value.to_string()
                }
            }
            "arith_var" => n.fields(&["name"])?.str("name")?.to_string(),
            "arith_dollar_var" => format!("${}", n.fields(&["name"])?.str("name")?),
            "arith_binary" => {
                let n = n.fields(&["op", "left", "right"])?;
                let op = n.str("op")?;
                let sym =
                    arith_symbol(op).ok_or_else(|| format!("invalid IR: arithmetic op {op:?}"))?;
                format!(
                    "{} {sym} {}",
                    self.arith(n.get("left"))?,
                    self.arith(n.get("right"))?
                )
            }
            "arith_unary" => {
                let n = n.fields(&["op", "operand"])?;
                let sym = match n.str("op")? {
                    "neg" => "-",
                    "pos" => "+",
                    "not" => "!",
                    "bit_not" => "~",
                    other => return Err(format!("invalid IR: unary op {other:?}")),
                };
                format!("{sym}{}", self.arith(n.get("operand"))?)
            }
            "arith_assign" => {
                let n = n.fields(&["name", "value"])?;
                format!("{} = {}", n.str("name")?, self.arith(n.get("value"))?)
            }
            "arith_compound_assign" => {
                let n = n.fields(&["name", "op", "value"])?;
                let op = n.str("op")?;
                let sym =
                    arith_symbol(op).ok_or_else(|| format!("invalid IR: arithmetic op {op:?}"))?;
                format!("{} {sym}= {}", n.str("name")?, self.arith(n.get("value"))?)
            }
            "arith_ternary" => {
                let n = n.fields(&["condition", "then", "else"])?;
                format!(
                    "{} ? {} : {}",
                    self.arith(n.get("condition"))?,
                    self.arith(n.get("then"))?,
                    self.arith(n.get("else"))?
                )
            }
            "arith_comma" => {
                let items = n.fields(&["items"])?.arr("items")?;
                items
                    .iter()
                    .map(|i| self.arith(i))
                    .collect::<R<Vec<_>>>()?
                    .join(", ")
            }
            "arith_call" => {
                let n = n.fields(&["name", "args"])?;
                let mut parts = vec![n.str("name")?.to_string()];
                for a in n.arr("args")? {
                    parts.push(self.arith(a)?);
                }
                format!("({})", parts.join(" "))
            }
            "arith_paren" => format!(
                "({})",
                self.arith(n.fields(&["expression"])?.get("expression"))?
            ),
            "arith_expansion" => self.word(n.fields(&["expression"])?.get("expression"))?,
            "arith_subscript" => {
                let n = n.fields(&["name", "index"])?;
                format!("{}[{}]", n.str("name")?, self.arith(n.get("index"))?)
            }
            other => return Err(format!("invalid IR: unknown arithmetic kind {other:?}")),
        })
    }
}

fn arith_symbol(op: &str) -> Option<&'static str> {
    Some(match op {
        "add" => "+",
        "sub" => "-",
        "mul" => "*",
        "div" => "/",
        "mod" => "%",
        "pow" => "**",
        "eq" => "==",
        "ne" => "!=",
        "lt" => "<",
        "le" => "<=",
        "gt" => ">",
        "ge" => ">=",
        "and" => "&&",
        "or" => "||",
        "shl" => "<<",
        "shr" => ">>",
        "bit_and" => "&",
        "bit_or" => "|",
        "bit_xor" => "^",
        _ => return None,
    })
}

/// Characters that cannot appear in an unquoted literal word. A `$` is
/// literal only where nothing that could start an expansion follows it.
fn bare_safe(value: &str) -> bool {
    let chars: Vec<char> = value.chars().collect();
    !value.is_empty()
        && !value.starts_with('#')
        && !chars
            .iter()
            .any(|c| c.is_whitespace() || "\"'`;&|<>(){}".contains(*c) || c.is_control())
        && chars
            .iter()
            .enumerate()
            .all(|(i, c)| *c != '$' || i + 1 == chars.len())
}

/// The DD115 fixed-width `$\X` spelling of one character, if it has one.
fn shorthand(c: char) -> Option<String> {
    let designator = match c {
        '\0' => '@',
        '\n' => 'n',
        '\t' => 't',
        '\r' => 'r',
        '\\' => '\\',
        '\'' => '\'',
        '"' => '"',
        _ => return None,
    };
    Some(format!("$\\{designator}"))
}

fn balanced(value: &str) -> bool {
    let mut depth = 0i32;
    for c in value.chars() {
        match c {
            '[' => depth += 1,
            ']' => depth -= 1,
            _ => {}
        }
        if depth < 0 {
            return false;
        }
    }
    depth == 0
}

/// Unquoted text in a raw position (assignment value, regex operand).
fn raw_safe(value: &str) -> bool {
    !value.is_empty()
        && !value.starts_with('#')
        && !value
            .chars()
            .any(|c| c.is_whitespace() || "\"';`".contains(c) || c.is_control())
}

/// Text that can appear literally between double quotes.
fn quoted_safe(value: &str) -> bool {
    !value.is_empty()
        && !value
            .chars()
            .any(|c| c == '"' || c == '$' || c.is_control())
}

/// Spell a decoded string as a `$'…'` cstring (DD115).
fn cstring(value: &str) -> String {
    let mut out = String::from("$'");
    for c in value.chars() {
        match c {
            '\0' => out.push_str("\\@"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            '\\' => out.push_str("\\\\"),
            '\'' => out.push_str("\\'"),
            c if (c as u32) < 0x20 || c as u32 == 0x7f => {
                out.push_str(&format!("\\x{:02x}", c as u32))
            }
            c if c.is_control() => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('\'');
    out
}

/// Spell a decoded string as a single-quoted or `$'…'` cstring (DD115).
fn quote_single(value: &str) -> String {
    let plain =
        !value.is_empty() && !value.contains('\'') && !value.chars().any(|c| c.is_control());
    if plain || value.is_empty() {
        return format!("'{value}'");
    }
    cstring(value)
}

/// Whether `next` would be lexed as a continuation of `$name`.
fn continues_name(next: &Value, name: &str) -> bool {
    let Ok(n) = as_node(next) else { return false };
    if n.kind != "literal" {
        return false;
    }
    let Some(c) = n.get("value").as_str().and_then(|s| s.chars().next()) else {
        return false;
    };
    let positional = name.chars().all(|c| c.is_ascii_digit());
    if positional {
        c.is_ascii_digit()
    } else {
        c.is_ascii_alphanumeric() || c == '_'
    }
}

/// The parser's implicit right operand of `CMD &`.
fn synthesized_true(v: &Value) -> R<bool> {
    let n = as_node(v)?;
    if n.kind != "command" {
        return Ok(false);
    }
    let head = as_node(n.get("name"))?;
    let resolved = head.kind == "literal"
        && head
            .get("value")
            .as_str()
            .is_some_and(|s| s == "true" || s.ends_with("/true"));
    Ok(resolved
        && n.get("args").as_array().is_some_and(Vec::is_empty)
        && matches!(n.get("source_name").as_str(), Some("true") | None))
}

/// Whether a statement certainly replaces the current status.
fn sets_status(stmt: &Value) -> bool {
    match stmt.get("kind").and_then(Value::as_str) {
        Some("command") => match stmt["name"]["value"].as_str() {
            Some("break" | "continue") => false,
            Some("return") => stmt["args"].as_array().is_some_and(|a| !a.is_empty()),
            _ => true,
        },
        Some("pipeline" | "arith_test" | "list") => true,
        Some("redirected" | "suppressed" | "negated" | "return_producer") => {
            sets_status(&stmt["statement"])
        }
        // A condition runs first, so one that sets status replaces it.
        Some("if" | "while") => stmt["condition"]["statements"]
            .as_array()
            .and_then(|s| s.first())
            .is_some_and(sets_status),
        // A capture's completion sets status (`int n=$(f)` leaves f's).
        Some("assignment" | "declaration") => {
            let mut capture = false;
            walk(stmt, &mut |v| {
                if v.get("id").is_some()
                    && v.get("kind").and_then(Value::as_str) == Some("command_substitution")
                {
                    capture = true;
                }
            });
            capture
        }
        _ => false,
    }
}

/// Statements that read `$?`/`$!`/wait status or attest: an echo inserted
/// before them would alter what they observe, so it moves after them.
fn restricted(stmt: &Value) -> R<bool> {
    let mut found = false;
    // Attest adjacency also reaches into a following statement's arms
    // (`x=$(…); if c { … } else { attest x … }`), so look everywhere.
    walk(stmt, &mut |v| {
        if v.get("kind").and_then(Value::as_str) == Some("command")
            && v["name"]["value"] == "attest"
        {
            found = true;
        }
    });
    head_walk(stmt, &mut |v| {
        let Some(kind) = v.get("kind").and_then(Value::as_str) else {
            return;
        };
        let name = match kind {
            "command" => v["name"]["value"].as_str(),
            "arith_call" | "arith_var" => v["name"].as_str(),
            _ => None,
        };
        if let Some(name) = name {
            if matches!(name, "status" | "waitstatus" | "getcpid")
                || (kind == "command" && name == "attest")
            {
                found = true;
            }
            // A bare `return` returns the current status.
            if kind == "command"
                && name == "return"
                && v["args"].as_array().is_some_and(Vec::is_empty)
            {
                found = true;
            }
        }
    });
    Ok(found)
}

/// Visit a statement's own evaluation: conditions, words and operands, but
/// not the bodies its branches or loops run later.
fn head_walk(v: &Value, f: &mut dyn FnMut(&Value)) {
    match v {
        Value::Object(o) => {
            f(v);
            let skip: &[&str] = match o.get("kind").and_then(Value::as_str) {
                Some("if") => &["then", "elifs", "else"],
                Some("while") | Some("c_for") | Some("for") => &["body"],
                Some("case") => &["items"],
                Some("function") => &["body"],
                _ => &[],
            };
            for (key, child) in o {
                if !skip.contains(&key.as_str()) {
                    head_walk(child, f);
                }
            }
            if o.get("kind").and_then(Value::as_str) == Some("if") {
                if let Some(elifs) = o.get("elifs").and_then(Value::as_array) {
                    for clause in elifs {
                        head_walk(&clause["condition"], f);
                    }
                }
            }
            if o.get("kind").and_then(Value::as_str) == Some("case") {
                if let Some(items) = o.get("items").and_then(Value::as_array) {
                    for item in items {
                        head_walk(&item["patterns"], f);
                    }
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                head_walk(item, f);
            }
        }
        _ => {}
    }
}

/// A value built only from constants.
fn constant(value: &Value) -> bool {
    let mut clean = true;
    walk(value, &mut |v| {
        // Origins also carry a `kind`; only structural nodes have an `id`.
        if v.get("id").is_none() {
            return;
        }
        match v.get("kind").and_then(Value::as_str) {
            Some(
                "literal" | "single_quoted" | "double_quoted" | "concat" | "arithmetic"
                | "arith_literal" | "arith_binary" | "arith_unary" | "arith_paren",
            ) => {}
            _ => clean = false,
        }
    });
    clean
}

/// Functions reachable by call from a buffer-eligible capture body.
fn buffered_callees(program: &Value, buffered: &BTreeSet<u64>) -> BTreeSet<String> {
    reachable_functions(program, |v| {
        // The acquisition row names the capture or its sole command.
        v.get("origin").is_some()
            && v.get("id")
                .and_then(Value::as_u64)
                .is_some_and(|id| buffered.contains(&id))
    })
}

/// Functions reachable from a statement that redirects fd 2.
fn stderr_redirected_callees(program: &Value) -> BTreeSet<String> {
    reachable_functions(program, redirects_stderr)
}

fn redirects_stderr(v: &Value) -> bool {
    v.get("kind").and_then(Value::as_str) == Some("redirected")
        && v["redirects"]
            .as_array()
            .is_some_and(|rs| rs.iter().any(|r| r["fd"].as_i64() == Some(2)))
}

/// Whether any `exec` persistently redirects fd 2.
fn rebinds_stderr(program: &Value) -> bool {
    let mut found = false;
    walk(program, &mut |v| {
        if redirects_stderr(v)
            && v["statement"]["kind"] == "command"
            && v["statement"]["name"]["value"] == "exec"
        {
            found = true;
        }
    });
    found
}

/// Functions called, transitively, from nodes matching `root`.
fn reachable_functions(program: &Value, root: impl Fn(&Value) -> bool) -> BTreeSet<String> {
    let mut bodies: BTreeMap<String, &Value> = BTreeMap::new();
    collect_functions(program, &mut bodies);
    let mut out = BTreeSet::new();
    let mut work: Vec<&Value> = Vec::new();
    walk_refs(program, &mut |v| {
        if root(v) {
            work.push(v);
        }
    });
    while let Some(body) = work.pop() {
        let mut called = Vec::new();
        walk(body, &mut |v| {
            let name = match v.get("kind").and_then(Value::as_str) {
                Some("command") => v["name"]["value"].as_str(),
                Some("arith_call" | "arith_var") => v["name"].as_str(),
                _ => None,
            };
            if let Some(name) = name {
                called.push(name.to_string());
            }
        });
        for name in called {
            if let Some(body) = bodies.get(&name) {
                if out.insert(name) {
                    work.push(body);
                }
            }
        }
    }
    out
}

fn collect_functions<'a>(v: &'a Value, out: &mut BTreeMap<String, &'a Value>) {
    match v {
        Value::Object(o) => {
            if o.get("kind").and_then(Value::as_str) == Some("function") {
                if let (Some(name), Some(body)) =
                    (o.get("name").and_then(Value::as_str), o.get("body"))
                {
                    out.insert(name.to_string(), body);
                }
            }
            for child in o.values() {
                collect_functions(child, out);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_functions(item, out);
            }
        }
        _ => {}
    }
}

fn walk_refs<'a>(v: &'a Value, f: &mut dyn FnMut(&'a Value)) {
    match v {
        Value::Object(o) => {
            f(v);
            for child in o.values() {
                walk_refs(child, f);
            }
        }
        Value::Array(items) => {
            for item in items {
                walk_refs(item, f);
            }
        }
        _ => {}
    }
}

fn walk(v: &Value, f: &mut dyn FnMut(&Value)) {
    match v {
        Value::Object(o) => {
            f(v);
            for child in o.values() {
                walk(child, f);
            }
        }
        Value::Array(items) => {
            for item in items {
                walk(item, f);
            }
        }
        _ => {}
    }
}

/// Whether `stmt` is (or wraps) an attest whose subject is `name`.
fn attests(stmt: &Value, name: &str) -> bool {
    let mut found = false;
    head_walk(stmt, &mut |v| {
        if v.get("kind").and_then(Value::as_str) == Some("command")
            && v["name"]["value"] == "attest"
            && v["args"][0]["value"] == name
        {
            found = true;
        }
    });
    found
}
