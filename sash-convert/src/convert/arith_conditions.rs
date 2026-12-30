//! DD#31: an arithmetic condition is a truth value — a comparison, or `&&`,
//! `||` or `!` over truth values, with a ternary's three parts and a comma
//! list's last element held to the same rule. Bash tests any integer against
//! zero, so a condition that is not already boolean gets the comparison bash
//! leaves implicit. [`is_boolean`] mirrors sash's `is_arith_boolean`.

use super::{node_text, own_start, status_is_consumed, Node, Patch};

/// A `(( … ))` whose status something reads: an `if`/`elif`/`while`/`until`
/// condition, or an `&&`/`||` operand in a consuming position.
pub(super) fn convert_compound(node: Node, source: &[u8], patches: &mut Vec<Patch>) {
    if node.child(0).is_none_or(|c| c.kind() != "((") || !status_is_consumed(node) {
        return;
    }
    let mut cursor = node.walk();
    let elements: Vec<Node> = node
        .named_children(&mut cursor)
        .filter(|c| c.kind() != "comment")
        .collect();
    let Some(&last) = elements.last() else {
        return;
    };
    // sash's own advice for a constant condition: the in-process `:`, not
    // `true`/`false`, which fork and exec.
    if let ([_], Some(constant)) = (elements.as_slice(), constant_condition(last, source)) {
        patches.push(Patch::replace_node(
            node,
            constant.to_string(),
            Some(node_text(node, source).to_string()),
        ));
        return;
    }
    booleanize(last, source, patches);
}

/// The test of a C-style `for (( init; test; update ))` header.
pub(super) fn convert_c_for(node: Node, source: &[u8], patches: &mut Vec<Patch>) {
    let mut cursor = node.walk();
    let last = node
        .children_by_field_name("condition", &mut cursor)
        .filter(|c| c.is_named() && c.kind() != "comment")
        .last();
    if let Some(last) = last {
        booleanize(last, source, patches);
    }
}

fn constant_condition(node: Node, source: &[u8]) -> Option<&'static str> {
    let text = node_text(node, source);
    if node.kind() != "number" || text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some(if text.bytes().all(|b| b == b'0') {
        "! :"
    } else {
        ":"
    })
}

fn operator<'a>(node: Node, source: &'a [u8]) -> &'a str {
    node.child_by_field_name("operator")
        .map_or("", |op| node_text(op, source))
}

fn is_logical(node: Node, source: &[u8]) -> bool {
    node.kind() == "binary_expression" && matches!(operator(node, source), "&&" | "||")
}

fn is_negation(node: Node, source: &[u8]) -> bool {
    node.kind() == "unary_expression" && operator(node, source) == "!"
}

fn last_named(node: Node) -> Option<Node> {
    let mut cursor = node.walk();
    let last = node
        .named_children(&mut cursor)
        .filter(|c| c.kind() != "comment")
        .last();
    last
}

fn is_boolean(node: Node, source: &[u8]) -> bool {
    let all = |fields: &[&str]| {
        fields.iter().all(|f| {
            node.child_by_field_name(f)
                .is_some_and(|n| is_boolean(n, source))
        })
    };
    match node.kind() {
        "binary_expression" => match operator(node, source) {
            "==" | "!=" | "<" | ">" | "<=" | ">=" => true,
            "&&" | "||" => all(&["left", "right"]),
            _ => false,
        },
        "unary_expression" => {
            is_negation(node, source) && node.named_child(0).is_some_and(|n| is_boolean(n, source))
        }
        "ternary_expression" => all(&["condition", "consequence", "alternative"]),
        "parenthesized_expression" => last_named(node).is_some_and(|n| is_boolean(n, source)),
        _ => false,
    }
}

/// Make `node` a truth value with the least change to its text: `&&`/`||`
/// and parentheses pass the rule down to their parts, `!x` becomes
/// `x == 0`, and anything else is compared with zero.
fn booleanize(node: Node, source: &[u8], patches: &mut Vec<Patch>) {
    if is_boolean(node, source) {
        return;
    }
    if is_logical(node, source) {
        for side in ["left", "right"] {
            if let Some(operand) = node.child_by_field_name(side) {
                booleanize(operand, source, patches);
            }
        }
    } else if let (true, Some(operand)) = (is_negation(node, source), node.named_child(0)) {
        // `!` binds tighter than `==`, so its operand needs no parentheses.
        patches.push(Patch::replace_span(
            own_start(node),
            own_start(operand),
            String::new(),
            None,
        ));
        patches.push(Patch::insert_at(operand.end_byte(), " == 0"));
    } else if let Some(inner) = last_named(node).filter(|inner| {
        node.kind() == "parenthesized_expression"
            && (is_logical(*inner, source)
                || is_negation(*inner, source)
                || inner.kind() == "parenthesized_expression")
    }) {
        booleanize(inner, source, patches);
    } else if binds_looser_than_equality(node, source) {
        patches.push(Patch::insert_at(own_start(node), "("));
        patches.push(Patch::insert_at(node.end_byte(), ") != 0"));
    } else {
        patches.push(Patch::insert_at(node.end_byte(), " != 0"));
    }
}

/// Whether `node != 0` would bind `!=` to a part of `node` rather than to
/// all of it.
fn binds_looser_than_equality(node: Node, source: &[u8]) -> bool {
    match node.kind() {
        "ternary_expression" | "variable_assignment" => true,
        "binary_expression" => !matches!(
            operator(node, source),
            "<<" | ">>" | "+" | "-" | "*" | "/" | "%" | "**"
        ),
        _ => false,
    }
}
