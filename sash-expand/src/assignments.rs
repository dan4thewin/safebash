use std::collections::{HashMap, HashSet};
use tree_sitter::{Node, Parser, Tree};

type Word = Vec<Part>;

enum Part {
    Text(String, bool),
    Variable(String, bool),
    Expansion {
        name: String,
        operator: String,
        operand: Word,
        quoted: bool,
    },
}

#[derive(Clone, Copy)]
struct Character {
    value: char,
    quoted: bool,
}

pub fn load(
    source: &str,
    mut vars: HashMap<String, String>,
    null_terminated: bool,
) -> Result<String, String> {
    let tree = parse(source)?;
    let mut assignments = Vec::new();
    collect(tree.root_node(), source, &mut assignments)?;
    let mut names = Vec::new();
    let mut seen = HashSet::new();
    for (name, word) in assignments {
        let value = text(&evaluate(&word, &vars)?);
        if seen.insert(name.clone()) {
            names.push(name.clone());
        }
        vars.insert(name, value);
    }
    let mut output = String::new();
    for name in names {
        output.push_str(&name);
        output.push('=');
        if null_terminated {
            output.push_str(&vars[&name]);
            output.push('\0');
        } else {
            output.extend(vars[&name].chars().map(|c| if c == '\n' { ' ' } else { c }));
            output.push('\n');
        }
    }
    Ok(output)
}

fn parse(source: &str) -> Result<Tree, String> {
    if source.contains('\0') {
        return Err("1: NUL is not supported in assignment input".into());
    }
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_bash::LANGUAGE.into())
        .map_err(|error| format!("1: Bash parser: {error}"))?;
    let tree = parser
        .parse(source, None)
        .ok_or("1: Bash parser did not return a tree")?;
    if tree.root_node().has_error() {
        return Err("1: malformed Bash syntax (ERROR or missing token)".into());
    }
    Ok(tree)
}

fn fail(node: Node<'_>, message: &str) -> String {
    format!("{}: {message}", node.start_position().row + 1)
}

fn raw<'a>(node: Node<'_>, source: &'a str) -> &'a str {
    &source[node.byte_range()]
}

fn name_valid(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn collect(
    node: Node<'_>,
    source: &str,
    assignments: &mut Vec<(String, Word)>,
) -> Result<(), String> {
    match node.kind() {
        "program" | "variable_assignments" => {
            for child in node.children(&mut node.walk()) {
                match child.kind() {
                    "comment" | ";" => {}
                    _ => collect(child, source, assignments)?,
                }
            }
        }
        "variable_assignment" => {
            let children: Vec<_> = node.children(&mut node.walk()).collect();
            if children.len() < 2
                || children.len() > 3
                || children[0].kind() != "variable_name"
                || children[1].kind() != "="
                || children[0].end_byte() != children[1].start_byte()
                || !name_valid(raw(children[0], source))
            {
                return Err(fail(
                    node,
                    "only simple NAME=value assignments are supported",
                ));
            }
            let word = if let Some(value) = children.get(2) {
                let gap = &source[children[1].end_byte()..value.start_byte()];
                if !gap.replace("\\\n", "").is_empty() {
                    return Err(fail(node, "unsupported gap before assignment value"));
                }
                compile(*value, source, false, false, 0)?
            } else {
                Vec::new()
            };
            assignments.push((raw(children[0], source).into(), word));
        }
        _ => {
            return Err(fail(
                node,
                &format!("unsupported syntax: {}", node.kind().replace('_', " ")),
            ))
        }
    }
    Ok(())
}

fn compile(
    node: Node<'_>,
    source: &str,
    quoted: bool,
    pattern: bool,
    depth: usize,
) -> Result<Word, String> {
    if depth > 64 {
        return Err(fail(node, "expansion nesting exceeds 64 levels"));
    }
    let mut result = Vec::new();
    match node.kind() {
        "concatenation" | "string" => {
            let double = node.kind() == "string";
            let mut end = node.start_byte() + usize::from(double);
            for child in node.named_children(&mut node.walk()) {
                append_gap(&mut result, node, &source[end..child.start_byte()], double)?;
                result.extend(compile(
                    child,
                    source,
                    quoted || double,
                    pattern,
                    depth + 1,
                )?);
                end = child.end_byte();
            }
            let limit = node.end_byte() - usize::from(double);
            append_gap(&mut result, node, &source[end..limit], double)?;
        }
        "raw_string" => {
            let value = raw(node, source);
            // Within a double-quoted default operand, single quotes are data.
            let value = if quoted {
                value
            } else {
                &value[1..value.len() - 1]
            };
            result.push(Part::Text(value.into(), true));
        }
        "word" | "string_content" | "number" => {
            result.extend(literal(node, source, quoted, pattern)?);
        }
        "simple_expansion" => {
            let value = raw(node, source);
            let name = value.strip_prefix('$').unwrap_or("");
            if !name_valid(name) {
                return Err(fail(node, "only named variable expansions are supported"));
            }
            result.push(Part::Variable(name.into(), quoted));
        }
        "expansion" => {
            result.push(parameter(node, source, quoted, pattern, depth + 1)?);
        }
        _ => {
            return Err(fail(
                node,
                &format!("unsupported syntax: {}", node.kind().replace('_', " ")),
            ))
        }
    }
    Ok(result)
}

fn append_gap(
    result: &mut Word,
    node: Node<'_>,
    gap: &str,
    double_quoted: bool,
) -> Result<(), String> {
    let literal = gap.replace("\\\n", "");
    if !literal.is_empty() {
        if !double_quoted || !literal.chars().all(|c| c == '\n') {
            return Err(fail(node, "unsupported gap in assignment word"));
        }
        result.push(Part::Text(literal, true));
    }
    Ok(())
}

fn literal(node: Node<'_>, source: &str, quoted: bool, pattern: bool) -> Result<Word, String> {
    let mut result = Vec::new();
    let mut chars = raw(node, source).chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            let next = chars
                .next()
                .ok_or_else(|| fail(node, "unterminated escape"))?;
            if next == '\n' {
                continue;
            }
            if quoted && !matches!(next, '$' | '`' | '"' | '\\') {
                result.push(Part::Text("\\".into(), true));
            }
            result.push(Part::Text(next.to_string(), true));
        } else {
            if matches!(c, '$' | '`') || (!quoted && matches!(c, '\'' | '"')) {
                return Err(fail(
                    node,
                    "unsupported expansion or quoting in literal text",
                ));
            }
            if !quoted && c == '~' {
                return Err(fail(node, "unquoted tilde is not supported"));
            }
            if pattern && !quoted && matches!(c, '[' | ']') {
                return Err(fail(node, "bracket patterns are not supported"));
            }
            result.push(Part::Text(c.to_string(), quoted));
        }
    }
    Ok(result)
}

fn parameter(
    node: Node<'_>,
    source: &str,
    quoted: bool,
    pattern: bool,
    depth: usize,
) -> Result<Part, String> {
    if depth > 64 {
        return Err(fail(node, "expansion nesting exceeds 64 levels"));
    }
    let children: Vec<_> = node.children(&mut node.walk()).collect();
    if children.len() < 3
        || children[0].kind() != "${"
        || children[1].kind() != "variable_name"
        || !name_valid(raw(children[1], source))
        || children.last().expect("expansion end").kind() != "}"
        || children[0].end_byte() != children[1].start_byte()
    {
        return Err(fail(
            node,
            "unsupported expansion (including indirect expansion)",
        ));
    }
    let name = raw(children[1], source).to_string();
    if children.len() == 3 {
        if raw(node, source) != format!("${{{name}}}") {
            return Err(fail(node, "unsupported spacing in variable expansion"));
        }
        return Ok(Part::Variable(name, quoted));
    }
    let operator = raw(children[2], source);
    if !matches!(operator, ":-" | ":+" | "%" | "%%" | "#" | "##")
        || children[1].end_byte() != children[2].start_byte()
    {
        return Err(fail(node, "unsupported parameter operator"));
    }
    let stripping = matches!(operator, "%" | "%%" | "#" | "##");
    let mut operand = Vec::new();
    let mut end = children[2].end_byte();
    for child in &children[3..children.len() - 1] {
        if child.start_byte() != end {
            return Err(fail(node, "unsupported gap in parameter operand"));
        }
        if child.kind() == "regex" {
            operand.extend(compile_pattern(raw(*child, source), depth)?);
        } else {
            operand.extend(compile(
                *child,
                source,
                quoted && !stripping,
                pattern || stripping,
                depth,
            )?);
        }
        end = child.end_byte();
    }
    if end != children.last().expect("expansion end").start_byte() {
        return Err(fail(node, "unsupported trailing parameter text"));
    }
    Ok(Part::Expansion {
        name,
        operator: operator.into(),
        operand,
        quoted,
    })
}

fn compile_pattern(source: &str, depth: usize) -> Result<Word, String> {
    // Bash's grammar makes stripping operands opaque regex nodes. Reparse in
    // a default operand so nested syntax must pass the same closed evaluator.
    let wrapped = format!("__sash_pattern=${{__sash_pattern:-{source}}}");
    let tree = parse(&wrapped)?;
    let root = tree.root_node();
    let assignment = root.named_child(0).ok_or("1: missing pattern assignment")?;
    let expansion = assignment
        .child_by_field_name("value")
        .ok_or("1: missing pattern expression")?;
    if root.named_child_count() != 1
        || assignment.kind() != "variable_assignment"
        || expansion.kind() != "expansion"
        || expansion.end_byte() != wrapped.len()
    {
        return Err("1: unsupported pattern syntax".into());
    }
    match parameter(expansion, &wrapped, false, true, depth + 1)? {
        Part::Expansion { operand, .. } => Ok(operand),
        _ => Err("1: unsupported pattern expression".into()),
    }
}

fn characters(value: &str, quoted: bool) -> Vec<Character> {
    value
        .chars()
        .map(|value| Character { value, quoted })
        .collect()
}

fn text(value: &[Character]) -> String {
    value.iter().map(|c| c.value).collect()
}

fn evaluate(word: &Word, vars: &HashMap<String, String>) -> Result<Vec<Character>, String> {
    let mut result = Vec::new();
    for part in word {
        match part {
            Part::Text(value, quoted) => result.extend(characters(value, *quoted)),
            Part::Variable(name, quoted) => {
                result.extend(characters(
                    vars.get(name).map_or("", String::as_str),
                    *quoted,
                ));
            }
            Part::Expansion {
                name,
                operator,
                operand,
                quoted,
            } => {
                let value = vars.get(name).map_or("", String::as_str);
                match operator.as_str() {
                    ":-" if value.is_empty() => result.extend(evaluate(operand, vars)?),
                    ":+" if !value.is_empty() => result.extend(evaluate(operand, vars)?),
                    ":+" => {}
                    ":-" => result.extend(characters(value, *quoted)),
                    _ => {
                        let pattern = evaluate(operand, vars)?;
                        if pattern
                            .iter()
                            .any(|c| !c.quoted && matches!(c.value, '[' | ']'))
                        {
                            return Err("1: bracket patterns are not supported".into());
                        }
                        result.extend(characters(&strip(value, operator, &pattern), *quoted));
                    }
                }
            }
        }
    }
    Ok(result)
}

fn strip(value: &str, operator: &str, pattern: &[Character]) -> String {
    let mut boundaries: Vec<_> = value.char_indices().map(|(i, _)| i).collect();
    boundaries.push(value.len());
    let prefix = operator.starts_with('#');
    if matches!(operator, "##" | "%") {
        boundaries.reverse();
    }
    for i in boundaries {
        let candidate = if prefix { &value[..i] } else { &value[i..] };
        if matches_pattern(pattern, candidate) {
            return if prefix { &value[i..] } else { &value[..i] }.into();
        }
    }
    value.into()
}

fn matches_pattern(pattern: &[Character], value: &str) -> bool {
    let value: Vec<_> = value.chars().collect();
    let (mut p, mut v) = (0, 0);
    let mut star = None;
    while v < value.len() {
        if p < pattern.len() && !pattern[p].quoted && pattern[p].value == '*' {
            star = Some((p, v));
            p += 1;
        } else if p < pattern.len()
            && ((!pattern[p].quoted && pattern[p].value == '?') || pattern[p].value == value[v])
        {
            p += 1;
            v += 1;
        } else if let Some((previous, consumed)) = star {
            v = consumed + 1;
            p = previous + 1;
            star = Some((previous, v));
        } else {
            return false;
        }
    }
    while p < pattern.len() && !pattern[p].quoted && pattern[p].value == '*' {
        p += 1;
    }
    p == pattern.len()
}
