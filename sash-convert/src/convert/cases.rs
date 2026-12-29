use super::{
    hint_line, is_int_expansion, native_string, node_text, own_text, render_range, render_subtree,
    status_is_consumed, test_literal, Names, Node, Patch,
};

struct Arm<'t> {
    node: Node<'t>,
    patterns: Vec<String>,
    exact: Option<Vec<String>>,
    default: bool,
    fallthrough: bool,
    body: std::ops::Range<usize>,
}

pub(super) fn convert(
    node: Node,
    source: &[u8],
    patches: &mut Vec<Patch>,
    prefix: &mut Vec<(usize, String)>,
    annotate: bool,
    names: &Names,
) {
    let mut cursor = node.walk();
    let subject = node
        .named_children(&mut cursor)
        .find(|child| !matches!(child.kind(), "comment" | "case_item"));
    let arms: Option<Vec<_>> = node
        .named_children(&mut cursor)
        .filter(|child| child.kind() == "case_item")
        .map(|child| arm(child, source))
        .collect();
    let (Some(subject), Some(arms)) = (subject, arms) else {
        prefix.push((
            hint_line(node),
            "# MANUAL: could not parse case arms".into(),
        ));
        return;
    };
    if node.has_error() {
        prefix.push((
            hint_line(node),
            "# MANUAL: could not parse case arms".into(),
        ));
        return;
    }
    let context = status_is_consumed(node)
        || node.parent().is_some_and(|parent| {
            matches!(
                parent.kind(),
                "list" | "pipeline" | "redirected_statement" | "negated_command"
            )
        });
    let review = context
        || arms
            .iter()
            .any(|arm| arm.exact.is_none() || arm.fallthrough);
    let subject_text = if review {
        own_text(subject, source).to_string()
    } else {
        let text = render_subtree(subject, source, prefix, annotate, names);
        if let Some((literal, _)) = test_literal(own_text(subject, source)) {
            native_string(&literal)
        } else if is_int_expansion(subject, source, &names.int_typed) {
            format!("\"{text}\"")
        } else {
            text
        }
    };
    let mut output = format!("[[ {subject_text} {} ", if review { "=~" } else { "==" });
    let mut has_arm = false;
    for arm in &arms {
        let body = if review {
            std::str::from_utf8(&source[arm.body.clone()])
                .expect("conversion source is UTF-8")
                .to_string()
        } else {
            render_range(
                arm.node,
                source,
                arm.body.start,
                arm.body.end,
                prefix,
                annotate,
                names,
            )
        };
        if arm.default && !has_arm {
            // Dispatch needs a first pattern. Evaluate the subject once, then
            // run the sole reachable default's body as the statements after
            // it — sash has no `{ }` group to wrap it in (SB4082).
            output.push_str("'' { :; } ]]\n");
            output.push_str(&body);
            break;
        }
        let patterns = if arm.default {
            "||".to_string()
        } else if review {
            let alternatives: Vec<_> = arm.patterns.iter().map(|p| glob_regex(p)).collect();
            let inner = alternatives.join("|");
            native_string(&if alternatives.len() > 1 {
                format!("^({inner})$")
            } else {
                format!("^{inner}$")
            })
        } else {
            arm.exact
                .as_ref()
                .expect("exact arms were checked")
                .join(" ")
        };
        output.push_str(&format!("{patterns} {{\n{body}\n}} "));
        has_arm = true;
        if arm.default {
            break;
        }
    }
    if !has_arm && arms.is_empty() {
        output.push_str("'' { :; } ");
    }
    if !arms.first().is_some_and(|arm| arm.default) {
        output.push_str("]]");
    }
    if review {
        let reasons = [
            (context, "statement/status context"),
            (arms.iter().any(|arm| arm.fallthrough), "fall-through"),
            (
                arms.iter().any(|arm| arm.exact.is_none()),
                "glob or expanded pattern",
            ),
        ]
        .into_iter()
        .filter_map(|(present, reason)| present.then_some(reason))
        .collect::<Vec<_>>()
        .join(", ");
        prefix.push((
            hint_line(node),
            format!("# sash-convert: review {reasons}; suggestion only, original case retained"),
        ));
        let suggestion = output
            .lines()
            .map(|line| format!("# sash-convert: {line}"))
            .collect::<Vec<_>>()
            .join("\n");
        prefix.push((hint_line(node), suggestion));
    } else {
        prefix.push((
            hint_line(node),
            "# sash-convert: mechanically converted literal case to exact dispatch".into(),
        ));
        patches.push(Patch::replace_node(
            node,
            output,
            Some(node_text(node, source).to_string()),
        ));
    }
}

fn arm<'t>(node: Node<'t>, source: &[u8]) -> Option<Arm<'t>> {
    let mut cursor = node.walk();
    let children: Vec<_> = node.children(&mut cursor).collect();
    let close = children.iter().position(|child| child.kind() == ")")?;
    let patterns: Vec<_> = children[..close]
        .iter()
        .filter(|child| child.is_named() && child.kind() != "comment")
        .map(|child| own_text(*child, source).to_string())
        .collect();
    if patterns.is_empty() {
        return None;
    }
    let default = patterns.iter().any(|pattern| pattern == "*");
    let exact = children[..close]
        .iter()
        .filter(|child| {
            child.is_named() && child.kind() != "comment" && own_text(**child, source) != "*"
        })
        .map(|child| {
            let pattern = own_text(*child, source);
            if child.kind() == "ansi_c_string" {
                return Some(pattern.to_string());
            }
            if child.kind() == "extglob_pattern" && pattern.contains('(') {
                return None;
            }
            let (literal, glob) = test_literal(pattern)?;
            (!glob).then(|| native_string(&literal))
        })
        .collect();
    let last = children.last()?;
    let terminated = matches!(last.kind(), ";;" | ";&" | ";;&");
    Some(Arm {
        node,
        patterns,
        exact,
        default,
        fallthrough: matches!(last.kind(), ";&" | ";;&"),
        body: children[close].end_byte()..if terminated {
            last.start_byte()
        } else {
            node.end_byte()
        },
    })
}

fn glob_regex(pattern: &str) -> String {
    let mut result = String::new();
    let mut quote = None;
    let mut chars = pattern.chars().peekable();
    while let Some(ch) = chars.next() {
        match (quote, ch) {
            (Some('\''), '\'') | (Some('"'), '"') => quote = None,
            (Some('\''), ch) => regex_character(ch, &mut result),
            (None, '\'' | '"') => quote = Some(ch),
            (_, '\\') => {
                if let Some(next) = chars.next() {
                    if next != '\n' {
                        if quote == Some('"') && !matches!(next, '$' | '`' | '"' | '\\') {
                            regex_character('\\', &mut result);
                        }
                        regex_character(next, &mut result);
                    }
                }
            }
            (None, '*') => result.push_str(".*"),
            (None, '?') => result.push('.'),
            (None, '[') => {
                result.push('[');
                if chars.peek() == Some(&'!') {
                    chars.next();
                    result.push('^');
                }
                for next in chars.by_ref() {
                    result.push(next);
                    if next == ']' {
                        break;
                    }
                }
            }
            (_, ch) => regex_character(ch, &mut result),
        }
    }
    super::fix_regex_dashes(&result)
}

fn regex_character(ch: char, output: &mut String) {
    if ".+*?[](){}|^$\\".contains(ch) {
        output.push('\\');
    }
    output.push(ch);
}
