use super::{
    hint_line, is_clean_ident, native_string, node_text, own_text, test_literal, Names, Patch,
};
use tree_sitter::Node;

pub(super) fn convert(
    node: Node,
    source: &[u8],
    patches: &mut Vec<Patch>,
    prefixes: &mut Vec<(usize, String)>,
    names: &Names,
) -> bool {
    let Some(subject) = node.named_child(0) else {
        return false;
    };
    let Some(operator) = subject.next_sibling() else {
        return false;
    };
    let op = operator.kind();
    if !matches!(
        op,
        "^^" | ",,"
            | "^"
            | ","
            | "#"
            | "##"
            | "%"
            | "%%"
            | "/"
            | "//"
            | "/#"
            | "/%"
            | ":="
            | ":+"
            | ":-"
            | ":?"
    ) {
        return false;
    }
    let operand = &source[operator.end_byte()..node.end_byte() - 1];
    let operand = std::str::from_utf8(operand).expect("source is UTF-8");
    if matches!(op, ":-" | ":?") {
        if test_literal(operand).is_some() {
            return false;
        }
        manual(node, prefixes, "dynamic default/message needs explicit control flow; native dispositions are literal-only");
        return true;
    }
    let name = node_text(subject, source);
    if subject.kind() != "variable_name"
        || !is_clean_ident(name)
        || names.all.contains(name)
        || crate::known_externals::lookup_env_var(name).is_some()
    {
        manual(node, prefixes, "collection, cell, environment or special subject needs an explicit value/element rewrite");
        return true;
    }
    let replacement = match op {
        "^^" | ",," if operand.is_empty() => {
            let builtin = if op == "^^" { "toupper" } else { "tolower" };
            Some(format!("$({builtin} \"${name}\")"))
        }
        "#" | "##" | "%" | "%%" => literal(operand).map(|pattern| {
            let pattern = regex_literal(&pattern);
            let pattern = if op.starts_with('#') {
                format!("^{pattern}")
            } else {
                format!("{pattern}$")
            };
            substitution(name, "sub", &pattern, "")
        }),
        "/" | "//" | "/#" | "/%" => replacement(node, operator, source, name),
        ":=" if !names.int_typed.contains(name) && same_assignment(node, source, name) => {
            literal(operand).map(|default| format!("${{{name}:-{}}}", native_string(&default)))
        }
        _ => None,
    };
    if let Some(replacement) = replacement {
        patches.push(Patch::replace_node(
            node,
            replacement,
            Some(own_text(node, source).to_string()),
        ));
    } else {
        let reason = match op {
            ":=" => "assign-default mutates a read; write an explicit same-position assignment with a literal default",
            ":+" => "alternate-value expansion needs explicit conditional control flow",
            "^" | "," | "^^" | ",," => "first-character/pattern case conversion needs an explicit character rewrite",
            _ => "glob/dynamic pattern or replacement needs reviewed sub/gsub regex and replacement semantics",
        };
        manual(node, prefixes, reason);
    }
    true
}

fn manual(node: Node, prefixes: &mut Vec<(usize, String)>, reason: &str) {
    prefixes.push((
        hint_line(node),
        format!("# MANUAL: parameter modifier: {reason}"),
    ));
}

fn literal(word: &str) -> Option<String> {
    let (value, glob) = test_literal(word)?;
    (!glob).then_some(value)
}

fn regex_literal(value: &str) -> String {
    let mut regex = String::new();
    for ch in value.chars() {
        if matches!(
            ch,
            '\\' | '.' | '[' | ']' | '^' | '$' | '*' | '+' | '?' | '{' | '}' | '|' | '(' | ')'
        ) {
            regex.push('\\');
        }
        regex.push(ch);
    }
    regex
}

fn substitution(name: &str, builtin: &str, pattern: &str, replacement: &str) -> String {
    format!(
        "$(- {builtin} \"${name}\" {} {})",
        native_string(pattern),
        native_string(&replacement.replace('\\', "\\\\"))
    )
}

fn replacement(node: Node, operator: Node, source: &[u8], name: &str) -> Option<String> {
    let mut cursor = node.walk();
    let separator = node
        .children(&mut cursor)
        .find(|child| child.start_byte() >= operator.end_byte() && child.kind() == "/");
    let pattern_end = separator.map_or(node.end_byte() - 1, |s| s.start_byte());
    let pattern = std::str::from_utf8(&source[operator.end_byte()..pattern_end]).ok()?;
    let pattern = literal(pattern)?;
    // Bash's empty pattern is a no-op, not an empty regex match.
    if pattern.is_empty() {
        return None;
    }
    let replacement_start = separator.map_or(node.end_byte() - 1, |s| s.end_byte());
    let replacement = std::str::from_utf8(&source[replacement_start..node.end_byte() - 1]).ok()?;
    let replacement = literal(replacement)?;
    if replacement.contains('&') {
        return None;
    }
    let pattern = regex_literal(&pattern);
    let pattern = match operator.kind() {
        "/#" => format!("^{pattern}"),
        "/%" => format!("{pattern}$"),
        _ => pattern,
    };
    let builtin = if operator.kind() == "//" {
        "gsub"
    } else {
        "sub"
    };
    Some(substitution(name, builtin, &pattern, &replacement))
}

fn same_assignment(node: Node, source: &[u8], name: &str) -> bool {
    node.parent().is_some_and(|parent| {
        parent.kind() == "variable_assignment"
            && parent.child_by_field_name("value") == Some(node)
            && parent
                .child_by_field_name("name")
                .is_some_and(|target| node_text(target, source) == name)
    })
}
