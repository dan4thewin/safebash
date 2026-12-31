//! DD#53: bash's `NAME=VALUE cmd` gives `cmd` a temporary environment. Sash
//! has no prefix assignment, since a binding before a command is a statement
//! of its own and needs a separator (DD#71, SB4085). It delegates a
//! per-command environment to `/usr/bin/env`, which takes the assignments as
//! ordinary words, so a prefixed program gets `/usr/bin/env` in front of it.
//! Any other target has no such spelling. It gets a MANUAL note and stays as
//! written, where SB4085 keeps it from compiling unreviewed.

use super::{
    has_descendant_kind, hint_line, node_text, own_start, summarize_span, walk_node, Names, Node,
    Patch,
};
use std::collections::HashSet;

/// Bash builtins that act on the shell itself, which `/usr/bin/env` cannot
/// run. `echo`, `printf`, `test`, `[`, `true`, `false`, `kill` and `pwd` are
/// absent: each is also a standard utility, which env runs instead.
const SHELL_BUILTINS: &[&str] = &[
    ".", ":", "alias", "bg", "bind", "break", "builtin", "caller", "cd", "command", "compgen",
    "complete", "compopt", "continue", "declare", "dirs", "disown", "enable", "eval", "exec",
    "exit", "export", "fc", "fg", "getopts", "hash", "help", "history", "jobs", "let", "local",
    "logout", "popd", "pushd", "readonly", "return", "set", "shift", "shopt", "source", "suspend",
    "times", "trap", "type", "typeset", "ulimit", "umask", "unalias", "unset", "wait",
];

const EXPANSIONS: &[&str] = &[
    "simple_expansion",
    "expansion",
    "command_substitution",
    "arithmetic_expansion",
    "process_substitution",
];

/// Every function the script defines, wherever the definition sits: bash
/// resolves a call when it runs, so a call can precede its definition.
pub(super) fn function_names(node: Node, source: &[u8]) -> HashSet<String> {
    let mut names = HashSet::new();
    collect_function_names(node, source, &mut names);
    names
}

fn collect_function_names(node: Node, source: &[u8], names: &mut HashSet<String>) {
    if node.kind() == "function_definition" {
        if let Some(name) = node.child_by_field_name("name") {
            names.insert(node_text(name, source).to_string());
        }
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_function_names(child, source, names);
    }
}

/// What a command's environment prefix converts to.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Prefix {
    /// None, or one that another conversion of the command accounts for.
    Absent,
    /// Left as written, under a MANUAL note. The caller must not rewrite the
    /// command: `let` would fold the prefix into its arithmetic, and `trap`
    /// would take it for the handler.
    Manual,
    /// `/usr/bin/env` goes in front: see [`delegate`].
    Env,
}

/// Classifies `command`'s environment prefix, adding the MANUAL note when it
/// has no `/usr/bin/env` spelling.
pub(super) fn convert_prefix(
    command: Node,
    name_node: Node,
    source: &[u8],
    prefix_lines: &mut Vec<(usize, String)>,
    names: &Names,
) -> Prefix {
    let mut cursor = command.walk();
    let prefix: Vec<Node> = command
        .children(&mut cursor)
        .take_while(|c| c.start_byte() < name_node.start_byte())
        .filter(|c| c.kind() == "variable_assignment")
        .collect();
    if prefix.is_empty() || owned_elsewhere(command, node_text(name_node, source)) {
        return Prefix::Absent;
    }
    match manual_reason(&prefix, name_node, source, names) {
        Some(note) => {
            prefix_lines.push((hint_line(command), note));
            Prefix::Manual
        }
        None => Prefix::Env,
    }
}

/// Converts the command's words, then puts `/usr/bin/env` in front of it.
/// The order matters: whatever those conversions move to the command's
/// start, such as a here-string's producer, must precede env rather than
/// become its first argument. At the command's start, too, so a leading
/// redirect becomes one of env's words rather than a command sash cannot
/// place first.
pub(super) fn delegate(
    command: Node,
    source: &[u8],
    patches: &mut Vec<Patch>,
    prefix_lines: &mut Vec<(usize, String)>,
    annotate: bool,
    names: &Names,
) {
    let mut cursor = command.walk();
    for child in command.children(&mut cursor) {
        walk_node(child, source, patches, prefix_lines, annotate, names);
    }
    patches.push(Patch::insert_at(own_start(command), "/usr/bin/env "));
}

/// The read family's own conversions account for the prefix, and so does
/// `convert_noop` for a `:` with operands.
fn owned_elsewhere(command: Node, target: &str) -> bool {
    match target {
        "read" | "mapfile" | "readarray" => true,
        ":" => command.child_by_field_name("argument").is_some(),
        _ => false,
    }
}

/// Why the prefix has no `/usr/bin/env` spelling, or None if it has one.
fn manual_reason(prefix: &[Node], name_node: Node, source: &[u8], names: &Names) -> Option<String> {
    if let Some(entry) = prefix.iter().find(|a| !is_plain_entry(**a)) {
        return Some(format!(
            "# MANUAL: `{}` is not a plain NAME=VALUE entry, so it has no `/usr/bin/env` \
             spelling (DD#53) — compute the value first, then write \
             `/usr/bin/env NAME=VALUE CMD`",
            summarize_span(node_text(*entry, source))
        ));
    }
    let target = node_text(name_node, source);
    let shown = prefix
        .iter()
        .filter_map(|a| a.child_by_field_name("name"))
        .map(|n| format!("{}=… ", node_text(n, source)))
        .collect::<String>()
        + &summarize_span(target);
    if EXPANSIONS
        .iter()
        .any(|kind| has_descendant_kind(name_node, kind))
    {
        Some(format!(
            "# MANUAL: `{shown}` gives a computed command a temporary environment — sash \
             runs only a command it can resolve (DD#23); name the program and write \
             `/usr/bin/env NAME=VALUE CMD` (DD#53)"
        ))
    } else if names.functions.contains(target) {
        Some(format!(
            "# MANUAL: `{shown}` gives function `{target}` a temporary environment — sash \
             has no per-call environment (DD#53); pass the value as an argument, or write \
             `/usr/bin/env NAME=VALUE CMD` for each command in `{target}` that needs it"
        ))
    } else if SHELL_BUILTINS.contains(&target) {
        Some(format!(
            "# MANUAL: `{shown}` gives the bash builtin `{target}` a temporary environment \
             — `/usr/bin/env` runs only programs, and sash builtins read no environment \
             (DD#53); drop the prefix, or move it onto the program that needs it"
        ))
    } else {
        None
    }
}

/// `NAME=VALUE`, which env takes as is. Not `NAME+=VALUE`, a subscript
/// target or an array value: bash computes the first from the shell's own
/// value, refuses the second, and exports the third's literal text.
fn is_plain_entry(assignment: Node) -> bool {
    let mut cursor = assignment.walk();
    let appends = assignment.children(&mut cursor).any(|c| c.kind() == "+=");
    !appends
        && assignment
            .child_by_field_name("name")
            .is_some_and(|n| n.kind() == "variable_name")
        && assignment
            .child_by_field_name("value")
            .is_none_or(|v| v.kind() != "array")
}
