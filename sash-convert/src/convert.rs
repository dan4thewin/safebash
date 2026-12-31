/// sash-convert conversion engine.
///
/// Walks the tree-sitter CST, collects source patches (mechanical conversions,
/// MANUAL annotations, CHECK hints, ATTEST hints), and applies them to produce
/// sash-native source.
use crate::known_externals;
use crate::ScFinding;
use environment::Prefix;
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

mod arith_conditions;
mod cases;
mod environment;
mod modifiers;

/// A source-level patch: insert or replace text.
#[derive(Debug, Clone)]
struct Patch {
    start: usize,
    end: usize,
    before_code: bool,
    replacement: String,
    /// If set, insert this line *before* the line containing start.
    prefix_line: Option<String>,
    /// Original text, for --annotate.
    original: Option<String>,
}

impl Patch {
    /// A zero-width insertion at `at`. Patches nested inside the same
    /// construct still apply, because this consumes none of the source.
    fn insert_at(at: usize, replacement: &str) -> Self {
        Patch {
            start: at,
            end: at,
            before_code: false,
            replacement: replacement.to_string(),
            prefix_line: None,
            original: None,
        }
    }

    /// Replace `node`'s source span with `replacement`. `original` is
    /// captured for --annotate; pass None when the original isn't
    /// already in hand. The span starts at [`own_start`], so a blank the
    /// grammar folded into the node survives the replacement.
    fn replace_node(
        node: tree_sitter::Node,
        replacement: String,
        original: Option<String>,
    ) -> Self {
        Patch::replace_span(own_start(node), node.end_byte(), replacement, original)
    }

    /// Replace an explicit byte range. Needed when the span to replace is
    /// not exactly a node: a command carrying a here-string must stop
    /// short of the `<<<`, which another patch is moving.
    fn replace_span(
        start: usize,
        end: usize,
        replacement: String,
        original: Option<String>,
    ) -> Self {
        Patch {
            start,
            end,
            before_code: false,
            replacement,
            prefix_line: None,
            original,
        }
    }
}

/// The source to convert and its tree, plus where a `;` went in to separate
/// statements stock tree-sitter-bash ran together (see [`merged_statement_ends`]).
/// [`convert`] deletes each `;` again, so the output keeps the input's spelling.
fn parse_conversion_source(
    source: &str,
) -> (std::borrow::Cow<'_, str>, tree_sitter::Tree, Vec<usize>) {
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_bash::LANGUAGE.into())
        .expect("Error loading Bash grammar");
    let mut source = std::borrow::Cow::Borrowed(source);
    let mut tree = parser
        .parse(source.as_bytes(), None)
        .expect("Failed to parse");
    let mut separators: Vec<usize> = Vec::new();
    loop {
        let mut tokens = Vec::new();
        collect_bash_tokens(tree.root_node(), &mut tokens);
        let literals: Vec<_> = tokens
            .iter()
            .filter_map(|&node| native_escape_collision(node, &source))
            .collect();
        if literals.is_empty() {
            let mut ends = Vec::new();
            merged_statement_ends(tree.root_node(), source.as_bytes(), &mut ends);
            if !ends.is_empty() {
                ends.sort_unstable();
                ends.dedup();
                for at in ends.into_iter().rev() {
                    for separator in separators.iter_mut().filter(|s| **s >= at) {
                        *separator += 1;
                    }
                    source.to_mut().insert(at, ';');
                    separators.push(at);
                }
            } else {
                if !tree.root_node().has_error() {
                    return (source, tree, separators);
                }
                let insertions: Vec<_> = tokens
                    .windows(3)
                    .filter_map(|t| implicit_for_separator(t[0], t[1], t[2]))
                    .collect();
                if insertions.is_empty() {
                    return (source, tree, separators);
                }
                for at in insertions.into_iter().rev() {
                    for separator in separators.iter_mut().filter(|s| **s >= at) {
                        *separator += 1;
                    }
                    source.to_mut().insert(at, ';');
                }
            }
        } else {
            for patch in literals.into_iter().rev() {
                let growth = patch.replacement.len() as isize - (patch.end - patch.start) as isize;
                for separator in separators.iter_mut().filter(|s| **s >= patch.end) {
                    *separator = separator.saturating_add_signed(growth);
                }
                source
                    .to_mut()
                    .replace_range(patch.start..patch.end, &patch.replacement);
            }
        }
        tree = parser
            .parse(source.as_bytes(), None)
            .expect("Failed to parse");
    }
}

/// Where stock tree-sitter-bash 0.25 runs two statements together. Two or
/// more bindings, then a newline, read as the environment prefix of the
/// command that follows, even across blank lines and comments, and then a
/// `[[` or `export` there is only that command's name. Only blanks and line
/// continuations separate a command's own words, so a newline or a comment
/// between them ends a statement. Each offset ends the statement before one,
/// where a `;` makes the grammar see it.
fn merged_statement_ends(node: Node, source: &[u8], ends: &mut Vec<usize>) {
    if let Some(name) = node
        .child_by_field_name("name")
        .filter(|_| node.kind() == "command")
    {
        let mut cursor = node.walk();
        let words: Vec<Node> = node
            .children(&mut cursor)
            .take_while(|c| c.start_byte() < name.start_byte())
            .filter(|c| c.kind() != "comment")
            .chain(std::iter::once(name))
            .collect();
        for pair in words.windows(2) {
            let (end, next) = (pair[0].end_byte(), pair[1].start_byte());
            if end <= next && source[end] != b';' && separates_statements(&source[end..next]) {
                ends.push(end);
            }
        }
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        merged_statement_ends(child, source, ends);
    }
}

/// A comment runs to the end of its line, whatever ends it; any other newline
/// ends a statement unless a backslash escapes it.
fn separates_statements(gap: &[u8]) -> bool {
    gap.contains(&b'#')
        || gap
            .iter()
            .enumerate()
            .any(|(i, &b)| b == b'\n' && (i == 0 || gap[i - 1] != b'\\'))
}

// Normalize before walking: stock tree-sitter can misparse bare `$\n` and
// absorb the next dollar into an expansion. Preserve Bash's literal meanings.
fn native_escape_collision(node: Node, source: &str) -> Option<Patch> {
    let text = &source[node.byte_range()];
    match node.kind() {
        "ansi_c_string" => {
            preserve_bash_cstring(text).map(|literal| Patch::replace_node(node, literal, None))
        }
        "$" if source.as_bytes().get(node.end_byte()) == Some(&b'\\') => {
            preserve_bash_dollar_escape(node, source)
        }
        _ => None,
    }
}

fn preserve_bash_cstring(text: &str) -> Option<String> {
    let mut literal = String::new();
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        literal.push(ch);
        if ch == '\\' {
            if let Some(escaped) = chars.next() {
                if escaped == '@' {
                    literal.push('\\');
                }
                literal.push(escaped);
            }
        }
    }
    (literal != text).then_some(literal)
}

fn preserve_bash_dollar_escape(node: Node, source: &str) -> Option<Patch> {
    let escaped = source.get(node.end_byte() + 1..)?.chars().next()?;
    let quoted = node.parent().is_some_and(|p| p.kind() == "string");
    if escaped == '\n' {
        return Some(continued_dollar(node, source, quoted));
    }
    let slash = if quoted && !matches!(escaped, '\\' | '"' | '$' | '`') {
        "\\x5c"
    } else {
        ""
    };
    let character = if escaped.is_ascii() {
        format!("\\x{:02x}", u32::from(escaped))
    } else {
        format!("\\U{:08x}", u32::from(escaped))
    };
    Some(Patch::replace_span(
        own_start(node),
        node.end_byte() + 1 + escaped.len_utf8(),
        format!("$'\\x24{slash}{character}'"),
        None,
    ))
}

fn continued_dollar(node: Node, source: &str, quoted: bool) -> Patch {
    let bytes = source.as_bytes();
    let mut at = node.end_byte();
    let mut continuations = String::new();
    while bytes.get(at..at + 2) == Some(b"\\\n") {
        continuations.push_str("\\\n");
        at += 2;
    }
    let mut expansion = String::from("$");
    match bytes.get(at) {
        Some(ch) if ch.is_ascii_alphanumeric() || *ch == b'_' => loop {
            match bytes.get(at) {
                Some(ch) if ch.is_ascii_alphanumeric() || *ch == b'_' => {
                    expansion.push(char::from(*ch));
                    at += 1;
                }
                Some(b'\\') if bytes.get(at + 1) == Some(&b'\n') => {
                    continuations.push_str("\\\n");
                    at += 2;
                }
                _ => break,
            }
        },
        Some(b'{' | b'(' | b'[') => {}
        Some(b'\'') if !quoted => {}
        Some(ch @ (b'?' | b'$' | b'!' | b'@' | b'*' | b'#' | b'-')) => {
            expansion.push(char::from(*ch));
            at += 1;
        }
        _ => {
            return Patch::replace_span(own_start(node), node.end_byte(), "$'\\x24'".into(), None);
        }
    }
    // Move zero-width splices, not their newlines, out of the expansion token.
    Patch::replace_span(
        own_start(node),
        at,
        format!("{continuations}{expansion}"),
        None,
    )
}

// Stock tree-sitter-bash misparses Bash's `for x do`. Add its optional
// separator before conversion so nested loops retain their real body/scope.
// A recovered header can straddle an ERROR node and the following do_group.
fn collect_bash_tokens<'a>(node: Node<'a>, tokens: &mut Vec<Node<'a>>) {
    if node.child_count() == 0 {
        tokens.push(node);
        return;
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_bash_tokens(child, tokens);
    }
}

fn implicit_for_separator(head: Node, variable: Node, body: Node) -> Option<usize> {
    (head.kind() == "for"
        && head.parent().is_some_and(|p| p.is_error())
        && variable.kind() == "variable_name"
        && body.kind() == "do")
        .then_some(variable.end_byte())
}

pub fn convert(source: &str, sc_findings: &[ScFinding], annotate: bool) -> String {
    let (source, tree, separators) = parse_conversion_source(source);
    let source = source.as_ref();

    let src = source.as_bytes();
    let mut patches: Vec<Patch> = separators
        .into_iter()
        .map(|at| Patch::replace_span(at, at + 1, String::new(), None))
        .collect();
    let mut prefix_lines: Vec<(usize, String)> = Vec::new(); // (line_number, text)

    // After-hints precede before-hints when they share an insertion point.
    inject_attest_hints(tree.root_node(), src, &mut prefix_lines);

    // Two things have to be settled before any expansion is rewritten: which
    // names are collections (`${#a}` means something different if `a` is one
    // — see `length_expansion`), and where bash declared one implicitly so a
    // DD#97 keyword has to be introduced.
    let mut pass = CollectionPass::new(tree.root_node());
    pass.walk(tree.root_node(), src);
    let mut collections = pass.finish(&mut patches, &mut prefix_lines);
    collections.ints = collect_int_names(tree.root_node(), src);
    collections.int_typed = collect_int_typed(tree.root_node(), src, &collections.ints);
    collections.functions = environment::function_names(tree.root_node(), src);
    add_sc2086_hints(sc_findings, &mut prefix_lines);
    let guidance = take_prefix_patches(
        tree.root_node(),
        source,
        &mut prefix_lines,
        0..source.len() + 1,
    );
    collections.source_patches = patches.iter().chain(&guidance).cloned().collect();
    patches.extend(guidance);

    // Walk the CST
    walk_node(
        tree.root_node(),
        src,
        &mut patches,
        &mut prefix_lines,
        annotate,
        &collections,
    );

    // Collect prefix lines from patches (e.g., env var getenv+attest)
    for patch in &patches {
        if let Some(ref pl) = patch.prefix_line {
            // Insert before the line where the patch starts
            let line = source[..patch.start].matches('\n').count();
            prefix_lines.push((line, pl.clone()));
        }
    }

    // Two reads of the same source on one line (`echo "$1 $1"`, `echo "$HOME"
    // "$HOME"`) each request the same hoist. Emitting it twice is valid but is
    // pure noise, and the noise scales with how often the script reads the
    // value. Identical text on the same target line is one line.
    {
        let mut seen = std::collections::HashSet::new();
        prefix_lines.retain(|(line, text)| seen.insert((*line, text.clone())));
    }

    // Apply patches to source
    apply_patches(source, tree.root_node(), &patches, &prefix_lines, annotate)
}

fn walk_node(
    node: Node,
    source: &[u8],
    patches: &mut Vec<Patch>,
    prefix_lines: &mut Vec<(usize, String)>,
    annotate: bool,
    collections: &Names,
) {
    if convert_option_flags(node, source, prefix_lines) {
        return;
    }
    add_conditional_capture_hint(node, source, prefix_lines);
    quote_integer_operand(node, source, patches, collections);
    if convert_node(node, source, patches, prefix_lines, annotate, collections) {
        return;
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        walk_node(child, source, patches, prefix_lines, annotate, collections);
    }
}

fn convert_option_flags(
    node: Node,
    source: &[u8],
    prefix_lines: &mut Vec<(usize, String)>,
) -> bool {
    if matches!(node.kind(), "simple_expansion" | "expansion")
        && node.named_child(0).is_some_and(|name| {
            name.kind() == "special_variable_name" && node_text(name, source) == "-"
        })
    {
        prefix_lines.push((
            hint_line(node),
            "# MANUAL: Bash option-flags expansion has no sash equivalent; \
             review this use rather than treating it as literal text"
                .into(),
        ));
        return true;
    }
    false
}

fn quote_integer_operand(node: Node, source: &[u8], patches: &mut Vec<Patch>, collections: &Names) {
    // DD#30/DD#76: string tests and string-collection elements require strings.
    // Bash draws no such line, so an operand the converted script
    // holds as an int is quoted, which is sash's int→string conversion. The
    // patches are zero-width, so the operand's own rewrite (`$?` →
    // `$(status)`) still applies between them.
    if is_int_expansion(node, source, &collections.int_typed)
        && (is_string_test_operand(node, source)
            || is_string_collection_element(node, source, collections))
    {
        patches.push(Patch::insert_at(own_start(node), "\""));
        patches.push(Patch::insert_at(node.end_byte(), "\""));
    }
}

/// True means the handler already owns recursion over this source span.
fn convert_node(
    node: Node,
    source: &[u8],
    patches: &mut Vec<Patch>,
    prefix_lines: &mut Vec<(usize, String)>,
    annotate: bool,
    collections: &Names,
) -> bool {
    match node.kind() {
        "function_definition" => add_function_name_hint(node, source, prefix_lines),
        "declaration_command" => {
            return convert_declaration(node, source, patches, prefix_lines, annotate, collections);
        }
        "command" => {
            return convert_command(node, source, patches, prefix_lines, annotate, collections);
        }
        "unset_command" => {
            return convert_unset_command(node, source, patches);
        }
        "test_command" => {
            return convert_test_command(
                node,
                source,
                patches,
                prefix_lines,
                annotate,
                collections,
            );
        }
        "subshell" => {
            // Subshell: mark as MANUAL for now (mechanical conversion is complex)
            let line = node.start_position().row;
            prefix_lines.push((
                line,
                "# MANUAL: subshell ( ... ) — convert to function with local vars, or remove"
                    .to_string(),
            ));
        }
        // A read in arithmetic needs an explicit string→int disposition
        // (SB4030). These three arms are the three spellings of one read:
        // `$i`, `${i}` and bare `i`. Each returns without recursing, because
        // the patch already covers the whole span.
        "simple_expansion" => {
            return convert_simple_read(node, source, patches, prefix_lines, collections);
        }
        "variable_name" => {
            if names_enclosing_read(node) {
                return false;
            }
            return patch_arithmetic_read(node, node, source, patches, collections);
        }
        "expansion" => {
            return convert_braced_read(node, source, patches, prefix_lines, collections);
        }
        // Never claims the recursion: a positional in the index still has to
        // request its hoist, though its own patch lies inside this one.
        "subscript" => convert_arith_cell(node, source, patches, collections),
        // Bash's deprecated `$[ … ]` is `$(( … ))` under an older spelling;
        // sash has only the second, and leaves the first as literal text.
        // Only the delimiters are replaced, so the recursion below still
        // converts what is inside.
        "arithmetic_expansion" => convert_dollar_bracket(node, patches),
        "for_statement" if node.child(0).is_some_and(|c| c.kind() == "select") => {
            let line = node.start_position().row;
            prefix_lines.push((
                line,
                "# MANUAL: select — not supported in sash, rewrite as while+read menu".into(),
            ));
        }
        "for_statement" => convert_implicit_for(node, source, patches, prefix_lines),
        "process_substitution" => {
            let line = node.start_position().row;
            prefix_lines.push((
                line,
                "# MANUAL: process substitution <()/>() not supported in sash".into(),
            ));
        }
        "command_substitution" => {
            if has_ancestor_kind(node, "heredoc_body") {
                let line = node.start_position().row;
                prefix_lines.push((line, "# MANUAL: command substitution $(…) inside heredoc — extract before heredoc or rewrite".into()));
            }
            convert_backtick_substitution(node, source, patches);
        }
        "unary_expression" => {
            convert_prefix_incdec(node, source, patches, prefix_lines);
        }
        "variable_assignment" => {
            convert_arith_side_effect(node, source, patches, prefix_lines);
        }
        "case_statement" => {
            cases::convert(node, source, patches, prefix_lines, annotate, collections);
            return true;
        }
        "word" => {
            convert_tilde_word(node, source, patches, prefix_lines);
        }
        // DD#83 removed here-strings. `<<<` is exactly a pipe in sash (no
        // subshell on either side, so a binding the consumer makes still
        // survives), and the word moves to the front of the statement.
        // Returning early skips the recursion into that word: its patches
        // were already applied to the copy being moved, and applying them
        // again here would collide with the deletion below.
        "herestring_redirect" => {
            convert_herestring(node, source, patches, prefix_lines, annotate, collections);
            return true;
        }
        // tree-sitter-bash 0.25 cannot parse a nested subscript — `${a[a[0]]}`
        // yields an ERROR node spanning the whole expansion instead of an
        // `expansion`. Its own text is still the expansion's, so the DD#80
        // rewrite applies unchanged. That rewrite skips the recursion, which
        // would otherwise patch the malformed children underneath this span.
        "ERROR" => {
            return convert_error_node(node, source, patches, prefix_lines, annotate, collections);
        }
        // DD#31: a condition is a comparison, never a bare integer. Only
        // insertions, so the reads inside still take their dispositions.
        "compound_statement" => arith_conditions::convert_compound(node, source, patches),
        "c_style_for_statement" => arith_conditions::convert_c_for(node, source, patches),
        _ => {}
    }

    false
}

fn patch_arithmetic_read(
    name: Node,
    node: Node,
    source: &[u8],
    patches: &mut Vec<Patch>,
    collections: &Names,
) -> bool {
    let Some(disposition) = arith_disposition(name, node, source, collections) else {
        return false;
    };
    let original = if node.kind() == "variable_name" {
        node_text(node, source)
    } else {
        own_text(node, source)
    };
    patches.push(Patch::replace_node(
        node,
        disposition,
        Some(original.to_string()),
    ));
    true
}

fn convert_simple_read(
    node: Node,
    source: &[u8],
    patches: &mut Vec<Patch>,
    prefix_lines: &mut Vec<(usize, String)>,
    collections: &Names,
) -> bool {
    if node
        .child_by_field_name("name")
        .or_else(|| node.child(1))
        .is_some_and(|name| {
            name.kind() == "variable_name"
                && patch_arithmetic_read(name, node, source, patches, collections)
        })
    {
        return true;
    }
    convert_simple_expansion(node, source, patches, prefix_lines, collections);
    false
}

fn convert_braced_read(
    node: Node,
    source: &[u8],
    patches: &mut Vec<Patch>,
    prefix_lines: &mut Vec<(usize, String)>,
    collections: &Names,
) -> bool {
    // Like `convert_arith_cell`, this leaves the recursion to the walk.
    if convert_braced_cell(node, source, patches, collections) {
        return false;
    }
    if modifiers::convert(node, source, patches, prefix_lines, collections) {
        return true;
    }
    // `${#s}` has the same child shape as `${s}`, but is a length, not a read.
    if is_bare_braced_read(node, source)
        && node.named_child(0).is_some_and(|name| {
            name.kind() == "variable_name"
                && patch_arithmetic_read(name, node, source, patches, collections)
        })
    {
        return true;
    }
    convert_expansion(node, source, patches, prefix_lines, collections);
    false
}

fn convert_error_node(
    node: Node,
    source: &[u8],
    patches: &mut Vec<Patch>,
    prefix_lines: &mut Vec<(usize, String)>,
    annotate: bool,
    collections: &Names,
) -> bool {
    let text = own_text(node, source);
    if let Some(inner) = text.strip_prefix("${").and_then(|t| t.strip_suffix('}')) {
        let in_function = has_ancestor_kind(node, "function_definition");
        if let Some(replacement) = subscript_expansion(inner, collections, in_function) {
            // Nothing under this span is walked, so no positional read in it
            // requests its own hoist; a top-level one the rewrite now reads
            // by its hoisted name has to be requested here.
            if !in_function {
                let row = source[..own_start(node)]
                    .iter()
                    .filter(|&&b| b == b'\n')
                    .count();
                for digit in 1..=9 {
                    let hoisted = format!("${{arg{digit}");
                    let reads = replacement.match_indices(&hoisted).any(|(at, _)| {
                        matches!(
                            replacement.as_bytes().get(at + hoisted.len()),
                            Some(b'}' | b':')
                        )
                    });
                    if let Some(line) = reads
                        .then(|| positional_hoist(0, 0, &digit.to_string()).prefix_line)
                        .flatten()
                    {
                        prefix_lines.push((row, line));
                    }
                }
            }
            patches.push(Patch::replace_node(
                node,
                replacement,
                Some(text.to_string()),
            ));
            return true;
        }
    }
    // An unparsed region can otherwise silently downgrade to an external
    // command (`[ a=b ]`, for example). Report only the outermost ERROR:
    // nested errors can be artifacts of the same failed parse. Recursion
    // continues so recognizable inner constructs still get converted, and
    // the note says whether any did, since the line under it then differs
    // from the span it quotes.
    if has_ancestor_kind(node, "ERROR") {
        return false;
    }
    let at = prefix_lines.len();
    let before = patches.len();
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        walk_node(child, source, patches, prefix_lines, annotate, collections);
    }
    let outcome = if patches.len() > before {
        "passed through; the parts inside it that did parse were converted"
    } else {
        "passed through unconverted"
    };
    prefix_lines.insert(
        at,
        (
            node.start_position().row,
            format!(
                "# MANUAL: could not parse `{}` — {outcome}",
                summarize_span(text)
            ),
        ),
    );
    true
}

fn add_function_name_hint(node: Node, source: &[u8], prefix_lines: &mut Vec<(usize, String)>) {
    let Some(name) = node.child_by_field_name("name") else {
        return;
    };
    let text = node_text(name, source);
    let mut bytes = text.bytes();
    let valid = matches!(bytes.next(), Some(c) if c.is_ascii_alphabetic() || c == b'_')
        && bytes.all(|c| c.is_ascii_alphanumeric() || c == b'_');
    if !valid {
        prefix_lines.push((
            node.start_position().row,
            format!(
                "# MANUAL: function name `{}` is not a sash identifier ([A-Za-z_][A-Za-z0-9_]*); rename the definition and every call consistently",
                summarize_span(text)
            ),
        ));
    }
}

/// One-line, bounded rendering of an unparsed span for a `# MANUAL:` note.
///
/// The span can be long or multi-line, and the note has to stay a single
/// comment line. Collapsing to the first line keeps it readable while still
/// naming the construct the user has to look at.
fn summarize_span(text: &str) -> String {
    const MAX: usize = 48;
    let first = text.lines().next().unwrap_or("").trim();
    if first.chars().count() <= MAX {
        return first.to_string();
    }
    let head: String = first.chars().take(MAX).collect();
    format!("{}…", head)
}

// ── Declaration conversions ───────────────────────────────────

/// Returns true when the whole node was replaced — the caller must then
/// not recurse into the children (see `convert_test_command`).
fn convert_declaration(
    node: Node,
    source: &[u8],
    patches: &mut Vec<Patch>,
    prefix_lines: &mut Vec<(usize, String)>,
    annotate: bool,
    collections: &Names,
) -> bool {
    let mut cursor = node.walk();
    let children: Vec<Node> = node.children(&mut cursor).collect();
    if children.is_empty() {
        return false;
    }

    let keyword_node = children[0];
    let keyword_text = node_text(keyword_node, source);

    // Detect flags
    let mut flags: Vec<String> = Vec::new();
    for child in &children[1..] {
        let t = node_text(*child, source);
        if t.starts_with('-') && child.kind() == "word" {
            // Expand combined flags: -ri → -r, -i
            for c in t[1..].chars() {
                flags.push(format!("-{}", c));
            }
        }
    }

    // Check for MANUAL cases
    if flags.contains(&"-n".to_string()) {
        // nameref — unconvertible
        let line = node.start_position().row;
        prefix_lines.push((
            line,
            "# MANUAL: declare -n (nameref) not supported in sash".into(),
        ));
        return false;
    }

    // export → MANUAL
    if keyword_text == "export" {
        let line = node.start_position().row;
        prefix_lines.push((line, "# MANUAL: export — env isolation in sash (DD#53), use /usr/bin/env for per-command env".into()));
        return false;
    }

    // Determine target keywords
    let mut parts: Vec<&str> = Vec::new();
    let is_local = keyword_text == "local";
    let is_declare = keyword_text == "declare" || keyword_text == "typeset";
    let is_readonly = keyword_text == "readonly";

    // DD#86: `local` is removed from sash — scope is structural (a name first
    // assigned in a function is auto-local). Drop the keyword; the type
    // keywords (int/array/map/const) from the flags stay.

    if is_readonly || flags.contains(&"-r".to_string()) {
        parts.push("const");
    }

    if flags.contains(&"-i".to_string()) {
        parts.push("int");
    }
    let collection = collections.declarations.get(&node.start_byte()).copied();
    if let Some(Some(keyword)) = collection {
        parts.push(keyword);
    }
    // A repeated `declare -a a` changes nothing in bash, and sash has no
    // second declaration to write (SB5049): the bare name would be a command.
    let redundant = collection == Some(None)
        && parts.is_empty()
        && !children.iter().any(|c| c.kind() == "variable_assignment");

    // For bare `declare x=5` / `typeset x=5` / `local x=5` (no flags) → a bare
    // assignment (DD#86: `local` stripped, the keyword-less form is auto-local).
    let needs_conversion = is_declare || is_readonly || is_local;

    if !needs_conversion {
        return false;
    }

    // Find the assignment part (everything after keyword + flags)
    let mut assign_start = None;
    for child in &children[1..] {
        let t = node_text(*child, source);
        if t.starts_with('-') && child.kind() == "word" {
            continue; // skip flags
        }
        assign_start = Some(child.start_byte());
        break;
    }

    // The value side can hold anything the converter rewrites — a known env
    // var, a positional, `$?` — so it has to be the converted text.
    let mut sub_prefix = Vec::new();
    let assign_text = assign_start.filter(|_| !redundant).map(|start| {
        render_range(
            node,
            source,
            start,
            node.end_byte(),
            &mut sub_prefix,
            annotate,
            collections,
        )
    });
    if let Some(ref text) = assign_text {
        let text = text.trim();
        if !text.is_empty() {
            parts.push(text);
        }
    }

    let replacement = parts.join(" ");
    let original = node_text(node, source).to_string();

    if replacement != original {
        if let Some(&before) = collections.declaration_hoists.get(&node.start_byte()) {
            if !replacement.is_empty() {
                patches.push(Patch::insert_at(before, &format!("{replacement}; ")));
            }
            patches.push(Patch::replace_node(node, String::new(), Some(original)));
        } else {
            patches.push(Patch::replace_node(node, replacement, Some(original)));
        }
        prefix_lines.append(&mut sub_prefix);
        return true;
    }
    false
}

// ── Command conversions ───────────────────────────────────────

/// Returns true when the whole node was replaced. `unset` takes bare
/// names, so there is nothing inside it for the converter to rewrite —
/// but the caller must still skip the children, since any patch under a
/// replaced node corrupts the output.
fn convert_unset_command(node: Node, source: &[u8], patches: &mut Vec<Patch>) -> bool {
    // unset var → var=""
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.kind() == "variable_name" {
            let var_name = node_text(child, source);
            let original = node_text(node, source).to_string();
            let replacement = format!("{}=\"\"", var_name);
            patches.push(Patch::replace_node(node, replacement, Some(original)));
            return true;
        }
    }
    false
}

/// Returns true when the whole node was replaced, or its children already
/// walked — the caller must then not recurse into them.
fn convert_command(
    node: Node,
    source: &[u8],
    patches: &mut Vec<Patch>,
    prefix_lines: &mut Vec<(usize, String)>,
    annotate: bool,
    collections: &Names,
) -> bool {
    let name_node = match node.child_by_field_name("name") {
        Some(n) => n,
        None => return false,
    };
    let name = node_text(name_node, source);
    let line = node.start_position().row;
    let prefix = environment::convert_prefix(node, name_node, source, prefix_lines, collections);

    if matches!(name, "true" | "false") {
        add_true_false_hint(node, name, hint_line(node), prefix_lines);
    }

    match name {
        ":" => {
            return convert_noop(node, source, patches, prefix_lines, annotate, collections);
        }
        // Mechanical: let → (( ))
        "let" if prefix != Prefix::Manual => {
            let original = node_text(node, source).to_string();
            let mut exprs = Vec::new();
            let mut sub_prefix = Vec::new();
            let mut cursor = node.walk();
            for child in node.children(&mut cursor) {
                if child.is_named() && child != name_node {
                    // The expression is arithmetic (`in_arithmetic` knows
                    // `let`), so `$?` becomes `(status)` and `${#s}`
                    // becomes `(strlen $s)` — the sexpr spellings.
                    let t = render_subtree(child, source, &mut sub_prefix, annotate, collections);
                    let t = t.trim_matches('"').trim_matches('\'');
                    exprs.push(t.to_string());
                }
            }
            let replacement = format!("(( {} ))", exprs.join(", "));
            patches.push(Patch::replace_node(node, replacement, Some(original)));
            prefix_lines.append(&mut sub_prefix);
            return true;
        }

        // MANUAL annotations for unconvertible commands
        "eval" => {
            prefix_lines.push((
                line,
                "# MANUAL: eval — dynamic execution not supported in sash".into(),
            ));
        }
        "source" | "." => {
            prefix_lines.push((
                line,
                "# MANUAL: source/. — use sash-expand pipeline instead (DD#54)".into(),
            ));
        }
        "export" => {
            prefix_lines.push((line, "# MANUAL: export — env isolation in sash (DD#53), use /usr/bin/env for per-command env".into()));
        }
        "alias" => {
            prefix_lines.push((
                line,
                "# MANUAL: alias — not supported in sash, convert to a function".into(),
            ));
        }
        "set" => {
            prefix_lines.push((
                line,
                "# MANUAL: set — shell options not configurable in sash".into(),
            ));
        }
        "shopt" => {
            prefix_lines.push((
                line,
                "# MANUAL: shopt — shell options not configurable in sash".into(),
            ));
        }
        "select" => {
            prefix_lines.push((
                line,
                "# MANUAL: select — not supported in sash, rewrite as while+read menu".into(),
            ));
        }
        "coproc" => {
            prefix_lines.push((line, "# MANUAL: coproc — not supported in sash".into()));
        }

        // DD#99: the read family. `read [-r] VAR` is the one mechanical
        // rewrite; every other spelling gets a MANUAL note rather than a
        // guess.
        "read" => convert_read(node, name_node, source, patches, prefix_lines),
        "mapfile" | "readarray" => convert_mapfile(
            node,
            name_node,
            source,
            patches,
            prefix_lines,
            annotate,
            collections,
        ),

        // Mechanical: trap → signal N DISPOSITION
        "trap" if prefix != Prefix::Manual => {
            let mut cursor = node.walk();
            let args: Vec<Node> = node
                .children(&mut cursor)
                .filter(|c| c.is_named() && *c != name_node)
                .collect();
            if let Some(first_arg) = args.first() {
                let arg_text = node_text(*first_arg, source);
                if arg_text == "\"\"" || arg_text == "''" {
                    // trap "" SIG → signal N IGN
                    let sigs: Vec<&str> = args[1..].iter().map(|a| node_text(*a, source)).collect();
                    let original = node_text(node, source).to_string();
                    let lines: Vec<String> = sigs
                        .iter()
                        .filter_map(|s| sig_to_num(s).map(|n| format!("signal {} IGN", n)))
                        .collect();
                    if !lines.is_empty() {
                        patches.push(Patch::replace_node(node, lines.join("\n"), Some(original)));
                        return true;
                    }
                } else if arg_text == "-" {
                    // trap - SIG → signal N DFL
                    let sigs: Vec<&str> = args[1..].iter().map(|a| node_text(*a, source)).collect();
                    let original = node_text(node, source).to_string();
                    let lines: Vec<String> = sigs
                        .iter()
                        .filter_map(|s| sig_to_num(s).map(|n| format!("signal {} DFL", n)))
                        .collect();
                    if !lines.is_empty() {
                        patches.push(Patch::replace_node(node, lines.join("\n"), Some(original)));
                        return true;
                    }
                } else if arg_text == ":" {
                    // trap : SIG → signal N FLAG
                    let sigs: Vec<&str> = args[1..].iter().map(|a| node_text(*a, source)).collect();
                    let original = node_text(node, source).to_string();
                    let lines: Vec<String> = sigs
                        .iter()
                        .filter_map(|s| sig_to_num(s).map(|n| format!("signal {} FLAG", n)))
                        .collect();
                    if !lines.is_empty() {
                        patches.push(Patch::replace_node(node, lines.join("\n"), Some(original)));
                        return true;
                    }
                } else {
                    // trap 'handler' SIG → MANUAL
                    prefix_lines.push((
                        line,
                        "# MANUAL: trap body — choose checked EXIT { ... } for orderly \
                         termination or ERR { ... } with explicit failure handling"
                            .into(),
                    ));
                }
            }
        }

        _ => {}
    }
    if prefix == Prefix::Env {
        environment::delegate(node, source, patches, prefix_lines, annotate, collections);
        return true;
    }
    false
}

fn convert_noop(
    node: Node,
    source: &[u8],
    patches: &mut Vec<Patch>,
    prefix_lines: &mut Vec<(usize, String)>,
    annotate: bool,
    collections: &Names,
) -> bool {
    let mut cursor = node.walk();
    let args: Vec<_> = node
        .children_by_field_name("argument", &mut cursor)
        .collect();
    if args.is_empty() {
        return false;
    }
    let redirected = node
        .parent()
        .is_some_and(|p| p.kind() == "redirected_statement");
    let background = node.next_sibling().is_some_and(|n| n.kind() == "&");
    let environment = node
        .named_children(&mut cursor)
        .any(|n| n.kind() == "variable_assignment");
    let compound_position = [
        "list",
        "pipeline",
        "command_substitution",
        "process_substitution",
    ]
    .iter()
    .any(|kind| has_ancestor_kind(node, kind));
    if status_is_consumed(node) || compound_position || redirected || background || environment {
        prefix_lines.push((
            node.start_position().row,
            "# MANUAL: ':' operands are value disposal, not ERR attempts; use `_=` \
             or `array _=(...)` inside the original control/process boundary"
                .into(),
        ));
        return false;
    }
    let mut parts = Vec::new();
    for arg in args {
        let value = render_subtree(arg, source, prefix_lines, annotate, collections);
        let value = if is_int_expansion(arg, source, &collections.int_typed) {
            format!("\"{value}\"")
        } else {
            value
        };
        // Separate sinks retain argument order and splat arity.
        parts.push(format!("array _=({value})"));
    }
    parts.push(":".into());
    patches.push(Patch::replace_node(
        node,
        parts.join("; "),
        Some(node_text(node, source).to_string()),
    ));
    true
}

// ── DD#99: the read family ────────────────────────────────────

/// One `read`/`mapfile` argument, classified.
enum ReadArg {
    Flag(String),
    Name(String),
    Other,
}

fn classify_read_arg(text: &str) -> ReadArg {
    if text.starts_with('-') && text.len() > 1 {
        return ReadArg::Flag(text.to_string());
    }
    if !text.is_empty()
        && text.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !text.starts_with(|c: char| c.is_ascii_digit())
    {
        return ReadArg::Name(text.to_string());
    }
    ReadArg::Other
}

/// Split a command's arguments into flags and bare target names. `other`
/// is set when an argument is neither — a quoted string, an expansion, a
/// flag's own operand — which always forces a MANUAL note.
fn read_args(node: Node, name_node: Node, source: &[u8]) -> (Vec<String>, Vec<String>, bool) {
    let mut flags = Vec::new();
    let mut names = Vec::new();
    let mut other = false;
    let mut cursor = node.walk();
    let args = node
        .children(&mut cursor)
        .filter(|c| c.is_named() && *c != name_node && c.kind() != "variable_assignment")
        // A here-string is a redirect, not an argument — tree-sitter just
        // files it under `command` (see `herestring_child`). Counting it
        // made `read v <<< "$x"` look like a computed target.
        .filter(|c| c.kind() != "herestring_redirect");
    for child in args {
        match classify_read_arg(node_text(child, source)) {
            ReadArg::Flag(f) => flags.push(f),
            ReadArg::Name(n) => names.push(n),
            ReadArg::Other => other = true,
        }
    }
    (flags, names, other)
}

/// `IFS= read -r x` is the spelling `readline` matches exactly; every
/// other spelling of `read` trims leading/trailing IFS whitespace, which
/// `readline` does not.
fn has_empty_ifs_prefix(node: Node, source: &[u8]) -> bool {
    let mut cursor = node.walk();
    let found = node
        .children(&mut cursor)
        .filter(|c| c.kind() == "variable_assignment")
        .any(|c| node_text(c, source) == "IFS=");
    found
}

/// Why this `read` cannot be rewritten, or None if it can.
fn read_manual_reason(flags: &[String], names: &[String], other: bool) -> Option<String> {
    if let Some(f) = flags.iter().find(|f| f.as_str() != "-r") {
        return Some(read_flag_reason(f));
    }
    if other {
        return Some("# MANUAL: read target is not a plain name — sash binds a declared name, not a computed one (DD#99)".into());
    }
    match names.len() {
        1 => None,
        0 => Some(
            "# MANUAL: bare `read` fills $REPLY — sash has no REPLY, name a target: `readline VAR` (DD#99)"
                .into(),
        ),
        _ => Some(
            "# MANUAL: multi-target `read a b c` — no sash equivalent; use `readline ln` then `matchall $ln \"[^ ]+\" arr` (DD#99)"
                .into(),
        ),
    }
}

fn read_flag_reason(flag: &str) -> String {
    if flag.contains('a') {
        return "# MANUAL: `read -a` splits one line on IFS; sash `read` slurps all of stdin on NUL — use `readline ln` then `matchall $ln \"[^ ]+\" arr` (DD#99)".to_string();
    }
    format!(
        "# MANUAL: `read {}` — DD#99 retires every read flag; sash has only `readline VAR` and `read ARR`",
        flag
    )
}

fn convert_read(
    node: Node,
    name_node: Node,
    source: &[u8],
    patches: &mut Vec<Patch>,
    prefix_lines: &mut Vec<(usize, String)>,
) {
    let line = node.start_position().row;
    let (flags, names, other) = read_args(node, name_node, source);
    if let Some(reason) = read_manual_reason(&flags, &names, other) {
        prefix_lines.push((line, reason));
        return;
    }
    let end = span_end_before_herestring(node, source);
    let original = node_text(node, source)[..end - node.start_byte()].to_string();
    let replacement = format!("readline {}", names[0]);
    patches.push(Patch::replace_span(
        node.start_byte(),
        end,
        replacement,
        Some(original),
    ));
    if !has_empty_ifs_prefix(node, source) {
        prefix_lines.push((line, "# CHECK: bash `read` strips leading/trailing IFS whitespace; `readline` keeps the line verbatim (`IFS= read -r` was the exact equivalent)".into()));
    }
}

/// The node a `mapfile` rewrite must replace, plus the redirect text to
/// carry onto `tr`. `mapfile -t a < f` is a `redirected_statement`, and
/// replacing only the command would re-bind `< f` to `read`. None means
/// the redirect shape is not one we can move.
fn mapfile_target<'a>(node: Node<'a>, source: &[u8]) -> Option<(Node<'a>, Option<Node<'a>>)> {
    let Some(parent) = node.parent() else {
        return Some((node, None));
    };
    if parent.kind() != "redirected_statement" {
        return Some((node, None));
    }
    let mut cursor = parent.walk();
    let redirects: Vec<Node> = parent
        .children_by_field_name("redirect", &mut cursor)
        .collect();
    let [redirect] = redirects[..] else {
        return None;
    };
    node_text(redirect, source)
        .starts_with('<')
        .then_some((parent, Some(redirect)))
}

fn convert_mapfile(
    node: Node,
    name_node: Node,
    source: &[u8],
    patches: &mut Vec<Patch>,
    prefix_lines: &mut Vec<(usize, String)>,
    annotate: bool,
    collections: &Names,
) {
    let line = node.start_position().row;
    let cmd = node_text(name_node, source);
    let (flags, names, other) = read_args(node, name_node, source);
    let convertible = flags == ["-t"] && names.len() == 1 && !other;
    let target = mapfile_target(node, source).filter(|_| convertible);
    let Some((span, redirect)) = target else {
        prefix_lines.push((line, mapfile_manual_reason(cmd, &flags)));
        return;
    };
    // A here-string on the mapfile itself is being moved to the front of
    // the statement, so stop short of it rather than swallowing it:
    // `mapfile -t a <<< "$x"` becomes `echo $x | tr … | read a`.
    let end = span_end_before_herestring(span, source);
    let original = node_text(span, source)[..end - span.start_byte()].to_string();
    // `mapfile -t a < "$HOME"` — the redirect word is carried onto `tr`,
    // so it must be carried in its converted form.
    let redirect = match redirect {
        Some(r) => format!(
            " {}",
            render_subtree(r, source, prefix_lines, annotate, collections)
        ),
        None => String::new(),
    };
    let replacement = format!(
        "/usr/bin/tr \"\\n\" \"\\0\"{} | read {}",
        redirect, names[0]
    );
    patches.push(Patch::replace_span(
        span.start_byte(),
        end,
        replacement,
        Some(original),
    ));
}

// ── Here-strings: `consumer <<< WORD` → `producer | consumer` (DD#83) ──

/// The `<<<` child of a command, if any.
///
/// tree-sitter-bash puts a here-string redirect *inside* the `command`
/// node, unlike `<` and `>`, which wrap the command in a
/// `redirected_statement`. Every pass that walks a command's children
/// therefore sees `<<<` as an argument unless it looks for it.
fn herestring_child<'a>(node: Node<'a>) -> Option<Node<'a>> {
    let mut cursor = node.walk();
    let found = node
        .children(&mut cursor)
        .find(|c| c.kind() == "herestring_redirect");
    found
}

/// The end of `node`'s span with any trailing here-string (and the blanks
/// in front of it) excluded. A rewrite that replaces a whole command must
/// stop here, or it swallows the `<<<` that the here-string rewrite is
/// separately moving to the front.
fn span_end_before_herestring(node: Node, source: &[u8]) -> usize {
    match herestring_child(node) {
        Some(hs) => leading_blank_start(hs, source),
        None => node.end_byte(),
    }
}

/// Byte offset at which the blanks preceding `node` begin.
fn leading_blank_start(node: Node, source: &[u8]) -> usize {
    let mut at = node.start_byte();
    while at > 0 && (source[at - 1] == b' ' || source[at - 1] == b'\t') {
        at -= 1;
    }
    at
}

/// Render `node`'s text with the converter's own rewrites applied to a
/// copy of it.
///
/// A here-string word moves to the front of the statement, so it cannot be
/// patched where it sits — the patches have to be applied to the text
/// being moved. `prefix_lines` is shared with the caller because the
/// rewrite never changes which line a statement starts on.
fn render_subtree(
    node: Node,
    source: &[u8],
    prefix_lines: &mut Vec<(usize, String)>,
    annotate: bool,
    collections: &Names,
) -> String {
    let mut sub = source_patches(node, collections);
    walk_node(node, source, &mut sub, prefix_lines, annotate, collections);
    splice_patches(
        node_text(node, source),
        node.start_byte(),
        &mut sub,
        source,
        prefix_lines,
        root_node(node),
        annotate,
    )
}

/// Like `render_subtree`, but walks only `node`'s children — for a caller
/// that is itself the handler for `node`'s kind and would otherwise
/// recurse into itself.
fn render_children(
    node: Node,
    source: &[u8],
    prefix_lines: &mut Vec<(usize, String)>,
    annotate: bool,
    collections: &Names,
) -> String {
    let mut sub = source_patches(node, collections);
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        walk_node(child, source, &mut sub, prefix_lines, annotate, collections);
    }
    splice_patches(
        node_text(node, source),
        node.start_byte(),
        &mut sub,
        source,
        prefix_lines,
        root_node(node),
        annotate,
    )
}

/// Render the byte range `[from, to)` of `node`'s subtree with the
/// converter's own rewrites applied to a copy.
///
/// For a handler that replaces its whole node but builds the replacement
/// out of part of the source text: that text has to be the *converted*
/// text, or the inner rewrites are either lost or — worse — emitted
/// alongside the outer one and duplicate the source.
fn render_range(
    node: Node,
    source: &[u8],
    from: usize,
    to: usize,
    prefix_lines: &mut Vec<(usize, String)>,
    annotate: bool,
    collections: &Names,
) -> String {
    let mut sub = source_patches(node, collections);
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        walk_node(child, source, &mut sub, prefix_lines, annotate, collections);
    }
    sub.retain(|p| p.start >= from && p.end <= to);
    let text = std::str::from_utf8(&source[from..to]).unwrap_or("");
    splice_patches(
        text,
        from,
        &mut sub,
        source,
        prefix_lines,
        root_node(node),
        annotate,
    )
}

fn source_patches(node: Node, collections: &Names) -> Vec<Patch> {
    collections
        .source_patches
        .iter()
        .filter(|p| p.start > node.start_byte() && p.end < node.end_byte())
        .cloned()
        .collect()
}

fn root_node(mut node: Node) -> Node {
    while let Some(parent) = node.parent() {
        node = parent;
    }
    node
}

/// Apply `patches` (absolute byte offsets) to `text`, which starts at
/// `base`. Patches that overlap an earlier one are skipped — they cannot
/// be expressed in the output, and emitting them anyway duplicates source.
fn splice_patches(
    text: &str,
    base: usize,
    patches: &mut Vec<Patch>,
    source: &[u8],
    prefix_lines: &mut Vec<(usize, String)>,
    root: Node,
    annotate: bool,
) -> String {
    // A spliced patch never reaches `convert`'s hoist loop, so carry its
    // own prefix line across here — `$HOME` inside a `[ … ]` still needs
    // its `getenv`+`attest` pair emitted above the statement.
    for patch in patches.iter() {
        if let Some(ref pl) = patch.prefix_line {
            let line = source[..patch.start]
                .iter()
                .filter(|b| **b == b'\n')
                .count();
            prefix_lines.push((line, pl.clone()));
        }
        if annotate {
            if let Some(original) = &patch.original {
                let line = source[..patch.start]
                    .iter()
                    .filter(|&&b| b == b'\n')
                    .count();
                prefix_lines.push((line, format!("# was: {}", original.replace('\n', "\\n"))));
            }
        }
    }
    let hints = take_prefix_patches(
        root,
        std::str::from_utf8(source).expect("conversion source is UTF-8"),
        prefix_lines,
        base + 1..base + text.len(),
    );
    patches.extend(hints);
    patches.sort_by_key(|p| (p.start, p.end, !p.before_code));
    let mut out = String::with_capacity(text.len());
    let mut pos = base;
    for patch in patches.iter() {
        if patch.start < pos {
            continue;
        }
        out.push_str(&text[pos - base..patch.start - base]);
        out.push_str(&patch.replacement);
        pos = patch.end;
    }
    out.push_str(&text[pos - base..]);
    out
}

/// The sash command that produces what bash's `<<< WORD` feeds in.
///
/// `<<<` expands the word and appends a newline, without word-splitting.
/// sash `echo` does exactly that — it never word-splits, so the bash
/// quoting carries over unchanged rather than having to be interpreted.
///
/// Two cases are not `echo`:
///
/// * A `$(…)` word. `echo $(cmd)` does not compile — a tainted command
///   substitution cannot be used inline (SB5020) — so the substituted
///   command becomes the producer directly. That also matches the taint
///   model, which tracks the pipe rather than a capture.
/// * The literal word `-n`. Both bash's and sash's `echo` read that as the
///   retired no-newline flag (SB5059 for the bare spelling, silence for
///   the quoted one), so neither spelling prints `-n`.
fn herestring_producer(
    word: Node,
    source: &[u8],
    prefix_lines: &mut Vec<(usize, String)>,
    annotate: bool,
    collections: &Names,
) -> String {
    if let Some(inner) = sole_command_substitution(word, source) {
        return render_subtree(inner, source, prefix_lines, annotate, collections);
    }
    let text = render_subtree(word, source, prefix_lines, annotate, collections);
    if matches!(text.as_str(), "-n" | "\"-n\"" | "'-n'") {
        return "printf \"%s\\n\" -n".to_string();
    }
    format!("echo {}", text)
}

/// The command inside a here-string word that is nothing but a command
/// substitution — `$(ls)` or `"$(ls)"`. Returns the substituted command,
/// which becomes the pipeline's producer. `" $(ls)"` is not one: the
/// grammar folds its blank into the substitution, and the blank is data.
fn sole_command_substitution<'a>(word: Node<'a>, source: &[u8]) -> Option<Node<'a>> {
    let sub = match word.kind() {
        "command_substitution" => word,
        "string" if word.named_child_count() == 1 => {
            let only = word.named_child(0)?;
            (only.kind() == "command_substitution"
                && own_start(only) == word.start_byte() + 1
                && only.end_byte() + 1 == word.end_byte())
            .then_some(only)?
        }
        _ => return None,
    };
    let text = own_text(sub, source);
    let inner = text.strip_prefix("$(")?.strip_suffix(')')?;
    (!inner.trim().is_empty()).then_some(())?;
    // The substituted command is every named child between `$(` and `)`;
    // one child is the overwhelmingly common case and the only one whose
    // text can be lifted verbatim.
    (sub.named_child_count() == 1).then(|| sub.named_child(0))?
}

fn convert_herestring(
    node: Node,
    source: &[u8],
    patches: &mut Vec<Patch>,
    prefix_lines: &mut Vec<(usize, String)>,
    annotate: bool,
    collections: &Names,
) {
    let line = node.start_position().row;
    let Some(word) = node.named_child(0) else {
        return;
    };
    let Some(statement) = node.parent() else {
        return;
    };
    let produces_capture = sole_command_substitution(word, source).is_some();
    let producer = herestring_producer(word, source, prefix_lines, annotate, collections);
    patches.push(Patch::insert_at(
        statement.start_byte(),
        &format!("{} | ", producer),
    ));
    patches.push(Patch::replace_span(
        leading_blank_start(node, source),
        node.end_byte(),
        String::new(),
        Some(node_text(node, source).to_string()),
    ));
    if produces_capture {
        prefix_lines.push((line, "# CHECK: `<<< \"$(cmd)\"` collapsed cmd's trailing newlines to one; the pipe passes them through".into()));
    }
}

fn mapfile_manual_reason(cmd: &str, flags: &[String]) -> String {
    if !flags.iter().any(|f| f.contains('t')) {
        return format!(
            "# MANUAL: `{}` without -t keeps each trailing newline — sash `read` splits on NUL and cannot retain the separator (DD#99)",
            cmd
        );
    }
    format!(
        "# MANUAL: `{}` — the convertible form is `{} -t ARR [< file]`, which becomes `/usr/bin/tr \"\\n\" \"\\0\" [< file] | read ARR` (DD#99)",
        cmd, cmd
    )
}

// ── Test command conversion: [ ] → [[ ]] ─────────────────────

/// Strip unnecessary double-quotes around `$var` / `${var}` in test expressions.
/// In `[[ ]]`, word splitting doesn't apply, so quoting simple variable
/// references is unnecessary.  This produces idiomatic `[[ $var ... ]]`.
///
/// Except for a name in `int_typed`: there the quotes are the int→string
/// conversion sash requires (DD#30), and stripping them is SB4030.
fn strip_unnecessary_quotes(inner: &str, int_typed: &HashSet<String>) -> String {
    let mut result = inner.to_string();
    for token in test_tokens(inner).into_iter().rev() {
        let text = &inner[token.clone()];
        if let Some(quoted) = text.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
            if let Some(name) = quoted.strip_prefix('$') {
                let name = name
                    .strip_prefix('{')
                    .and_then(|s| s.strip_suffix('}'))
                    .unwrap_or(name);
                if is_clean_ident(name) && !int_typed.contains(name) {
                    result.replace_range(token, quoted);
                }
            }
        }
    }
    result
}

/// Rewrite a `[ … ]` / `[[ … ]]` test. Returns true when it replaced the
/// whole node, in which case the caller must **not** recurse into the
/// children: their patches are already spliced into the replacement.
///
/// A whole-node replacement and a patch inside that node cannot both be
/// applied — the inner one re-emits source the outer one already consumed,
/// and the output is silently corrupt. `if [ "$1" = x ]` used to convert
/// to `if [[ $1 = x ]]$arg1" = x ]`, and every `[ … ]` holding a known env
/// var, a positional or a `${#s}` had the same shape.
fn convert_test_command(
    node: Node,
    source: &[u8],
    patches: &mut Vec<Patch>,
    prefix_lines: &mut Vec<(usize, String)>,
    annotate: bool,
    collections: &Names,
) -> bool {
    let raw = node_text(node, source);
    let single = node.child(0).is_some_and(|open| open.kind() == "[");
    let width = if single { 1 } else { 2 };
    let literal = (!node.has_error() && raw.len() >= width * 2)
        .then(|| literal_test_result(&raw[width..raw.len() - width], single))
        .flatten();
    if let Some(answer) = literal {
        let replacement = if answer { ":" } else { "! :" };
        prefix_lines.push((
            hint_line(node),
            format!(
                "# CHECK: folded literal test `{}` -> `{replacement}` (always {}); \
                 original may be an unintended error - review",
                raw.replace('\n', "\\n"),
                if answer { "true" } else { "false" },
            ),
        ));
        patches.push(Patch::replace_node(
            node,
            replacement.into(),
            Some(raw.into()),
        ));
        return true;
    }
    // Rendering the children has to happen before the decisions, because
    // they read the text — but its prefix lines are only correct if the
    // replacement is actually emitted, so they are held aside until then.
    let mut sub_prefix = Vec::new();
    let rendered = render_children(node, source, &mut sub_prefix, annotate, collections);
    let text = rendered.as_str();

    // Check for numeric comparisons — in either [ ] or [[ ]] form
    let (is_double, is_single) = (
        text.starts_with("[[ ") && text.ends_with(" ]]"),
        text.starts_with("[ ") && text.ends_with(" ]") && !text.starts_with("[[ "),
    );
    if is_double || is_single {
        let (start_trim, end_trim) = if is_double { (3, 3) } else { (2, 2) };
        let inner = text[start_trim..text.len() - end_trim].trim();
        match try_numeric_comparison(
            inner,
            collections,
            has_ancestor_kind(node, "function_definition"),
        ) {
            NumericResult::Converted(replacement) => {
                patches.push(Patch::replace_node(
                    node,
                    replacement,
                    Some(raw.to_string()),
                ));
                prefix_lines.append(&mut sub_prefix);
                return true;
            }
            NumericResult::TooComplex => {
                let line = node.start_position().row;
                prefix_lines.push((line, "# MANUAL: numeric comparison needs conversion to (( )) — operands too complex for auto-convert".to_string()));
                // Still convert [ ] → [[ ]] below if single bracket
                if is_double {
                    return false;
                }
            }
            NumericResult::NotNumeric => {}
        }
    }

    if is_single || is_double {
        let width = if is_single { 1 } else { 2 };
        let inner = text[width..text.len() - width].trim();
        let quoted = if is_single {
            strip_unnecessary_quotes(inner, &collections.int_typed)
        } else {
            inner.to_string()
        };
        let mut fixed = fix_test_operators(&quoted);
        let tokens = test_tokens(&fixed);
        for pair in tokens.windows(2).rev() {
            if &fixed[pair[0].clone()] == "=~" {
                let pattern = &fixed[pair[1].clone()];
                let replacement = fix_regex_dashes(pattern);
                fixed.replace_range(pair[1].clone(), &replacement);
            }
        }
        if is_single || fixed != inner {
            patches.push(Patch::replace_node(
                node,
                format!("[[ {} ]]", fixed),
                Some(raw.to_string()),
            ));
            prefix_lines.append(&mut sub_prefix);
            return true;
        }
    }

    false
}

/// Rewrite POSIX-style character class dashes to Plan 9 escaped form.
/// [-abc] → [\-abc], [abc-] → [abc\-], [a-z-] → [a-z\-]
fn fix_regex_dashes(pattern: &str) -> String {
    let bytes = pattern.as_bytes();
    let mut result = Vec::with_capacity(bytes.len() + 4);
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'[' {
            result.push(b'[');
            i += 1;
            // handle optional ^
            if i < bytes.len() && bytes[i] == b'^' {
                result.push(b'^');
                i += 1;
            }
            // dash at start of class → \-
            if i < bytes.len() && bytes[i] == b'-' {
                result.push(b'\\');
                result.push(b'-');
                i += 1;
            }
            // rest of class
            while i < bytes.len() && bytes[i] != b']' {
                // dash before ] → \-
                if bytes[i] == b'-' && i + 1 < bytes.len() && bytes[i + 1] == b']' {
                    result.push(b'\\');
                    result.push(b'-');
                    i += 1;
                } else {
                    result.push(bytes[i]);
                    i += 1;
                }
            }
            if i < bytes.len() {
                result.push(b']'); // the ]
                i += 1;
            }
        } else {
            result.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(result).unwrap_or_else(|_| pattern.to_string())
}

/// DD#118: sash rejects both of bash's loose test spellings — a single `=`
/// (which always assigns) and the implicit `-n` of a bare word. Rewrite them
/// to the explicit forms so converted output actually compiles.
fn fix_test_operators(inner: &str) -> String {
    let tokens = test_tokens(inner);
    let mut edits = Vec::new();
    let mut start = 0;
    for (i, token) in tokens.iter().enumerate() {
        if matches!(&inner[token.clone()], "&&" | "||" | "(" | ")") {
            fix_test_segment(inner, &tokens[start..i], &mut edits);
            start = i + 1;
        }
    }
    fix_test_segment(inner, &tokens[start..], &mut edits);
    let mut result = inner.to_string();
    for edit in edits.into_iter().rev() {
        result.replace_range(edit.start..edit.end, &edit.replacement);
    }
    result
}

/// One conjunct of a test. A leading `!` is held aside so the operand rules
/// below see the same shape either way.
fn fix_test_segment(inner: &str, mut body: &[std::ops::Range<usize>], edits: &mut Vec<Patch>) {
    while body
        .first()
        .is_some_and(|token| &inner[token.clone()] == "!")
    {
        body = &body[1..];
    }
    if body.len() == 1 {
        edits.push(Patch::insert_at(body[0].start, "-n "));
    } else if body.len() == 3 && &inner[body[1].clone()] == "=" {
        edits.push(Patch::replace_span(
            body[1].start,
            body[1].end,
            "==".into(),
            None,
        ));
    }
}

/// Let Bash's parser delimit complete words: quoted operators and nested
/// expansions are operands, not whitespace-separated test syntax.
fn test_tokens(inner: &str) -> Vec<std::ops::Range<usize>> {
    let text = format!("[[ {inner} ]]");
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_bash::LANGUAGE.into())
        .expect("Error loading Bash grammar");
    let tree = parser.parse(&text, None).expect("Failed to parse");
    let mut tokens = Vec::new();
    if !tree.root_node().has_error() {
        collect_test_tokens(tree.root_node(), text.as_bytes(), inner.len(), &mut tokens);
    }
    tokens
}

fn collect_test_tokens(
    node: Node,
    source: &[u8],
    len: usize,
    tokens: &mut Vec<std::ops::Range<usize>>,
) {
    if matches!(
        node.kind(),
        "program"
            | "test_command"
            | "binary_expression"
            | "unary_expression"
            | "parenthesized_expression"
    ) {
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            collect_test_tokens(child, source, len, tokens);
        }
    } else {
        let start = own_start(node);
        if start >= 3 && node.end_byte() <= len + 3 && !node_text(node, source).trim().is_empty() {
            tokens.push(start - 3..node.end_byte() - 3);
        }
    }
}

fn literal_test_result(inner: &str, single: bool) -> Option<bool> {
    let tokens = test_tokens(inner);
    let words: Vec<_> = tokens.iter().map(|range| &inner[range.clone()]).collect();
    literal_test_words(&words, single)
}

fn literal_test_words(words: &[&str], single: bool) -> Option<bool> {
    for operator in ["||", "&&"] {
        let mut depth = 0usize;
        for (i, &word) in words.iter().enumerate() {
            match word {
                "(" => depth += 1,
                ")" => depth = depth.checked_sub(1)?,
                _ if depth == 0 && word == operator => {
                    let left = literal_test_words(&words[..i], single)?;
                    let right = literal_test_words(&words[i + 1..], single)?;
                    return Some(if operator == "||" {
                        left || right
                    } else {
                        left && right
                    });
                }
                _ => {}
            }
        }
    }
    if words.first() == Some(&"(") && words.last() == Some(&")") {
        return literal_test_words(&words[1..words.len() - 1], single);
    }
    if words.first() == Some(&"!") {
        return literal_test_words(&words[1..], single).map(|answer| !answer);
    }
    let literal = |word| {
        let (value, glob) = test_literal(word)?;
        (!single || !glob).then_some((value, glob))
    };
    let answer = match words {
        [word] => !literal(word)?.0.is_empty(),
        ["-n", word] => !literal(word)?.0.is_empty(),
        ["-z", word] => literal(word)?.0.is_empty(),
        [left, "=" | "==" | "!=", right] => {
            let (left, _) = literal(left)?;
            let (right, glob) = literal(right)?;
            if glob {
                return None;
            }
            (left == right) != (words[1] == "!=")
        }
        _ => return None,
    };
    Some(answer)
}

/// Decode only literal shell words. Never evaluate an expansion or a command;
/// an unquoted glob is tracked separately for [ ] and pattern comparisons.
fn test_literal(word: &str) -> Option<(String, bool)> {
    let mut result = String::new();
    let mut quote = None;
    let mut glob = false;
    let mut chars = word.chars();
    while let Some(ch) = chars.next() {
        match (quote, ch) {
            (Some('\''), '\'') | (Some('"'), '"') => quote = None,
            (Some('\''), _) => result.push(ch),
            (None, '\'' | '"') => quote = Some(ch),
            (_, '\\') => {
                let next = chars.next()?;
                if next != '\n' {
                    if quote == Some('"') && !matches!(next, '$' | '`' | '"' | '\\') {
                        result.push('\\');
                    }
                    result.push(next);
                }
            }
            (_, '$' | '`') | (None, '~') => return None,
            (None, '*' | '?' | '[') => {
                glob = true;
                result.push(ch);
            }
            _ => result.push(ch),
        }
    }
    quote.is_none().then_some((result, glob))
}

fn native_string(value: &str) -> String {
    if !value.contains(['\'', '\n', '\r']) {
        return format!("'{value}'");
    }
    let escaped = value
        .replace('\\', "\\\\")
        .replace('\'', "\\'")
        .replace('\n', "\\n")
        .replace('\r', "\\r");
    format!("$'{escaped}'")
}

enum NumericResult {
    Converted(String),
    TooComplex,
    NotNumeric,
}

/// Try to convert a numeric comparison like `$x -gt 5` to `(( x > 5 ))`.
/// Only converts when both operands are integer literals or plain reads;
/// see [`numeric_operand`].
fn try_numeric_comparison(inner: &str, collections: &Names, in_function: bool) -> NumericResult {
    let tokens = test_tokens(inner);
    let parts: Vec<&str> = tokens.iter().map(|range| &inner[range.clone()]).collect();
    if parts.len() != 3 {
        return NumericResult::NotNumeric;
    }
    let op = match parts[1] {
        "-eq" => "==",
        "-ne" => "!=",
        "-lt" => "<",
        "-le" => "<=",
        "-gt" => ">",
        "-ge" => ">=",
        _ => return NumericResult::NotNumeric,
    };
    let operand = |text| numeric_operand(text, collections, in_function);
    let (Some(lhs), Some(rhs)) = (operand(parts[0]), operand(parts[2])) else {
        return NumericResult::TooComplex;
    };
    NumericResult::Converted(format!("(( {} {} {} ))", lhs, op, rhs))
}

/// A numeric test's operand, as the arithmetic operand it becomes: an
/// integer literal as written, an int read bare, and a string read — a
/// positional included — with the disposition DD#30 requires. `None` for
/// anything else. At top level a positional has already been rendered as
/// its hoisted variable, so it is a string read like any other.
fn numeric_operand(text: &str, collections: &Names, in_function: bool) -> Option<String> {
    if is_int_literal(text) {
        return Some(text.to_string());
    }
    if let Some((digit, _)) = positional_at(text).filter(|&(_, len)| len == text.len()) {
        return in_function.then(|| positional_disposition(digit, in_function));
    }
    let read = text.strip_prefix('$')?;
    let name = read
        .strip_prefix('{')
        .and_then(|r| r.strip_suffix('}'))
        .unwrap_or(read);
    if !is_clean_ident(name) {
        return None;
    }
    Some(if collections.ints.contains(name) {
        name.to_string()
    } else {
        abort_disposition(name)
    })
}

// ── Expansion conversions ─────────────────────────────────────

/// DD#53: bash tilde expansion. `~` and `~/path` expand to `$HOME`, which the
/// sash compiler rejects (SB4036, expr.rs). Rewrite the safe home forms to a
/// hoisted `$(getenv HOME)` + attest — mirroring the `$HOME` env-var conversion
/// — and leave the forms we cannot mechanically resolve unchanged with a
/// MANUAL note, so the SB4036 compile error forces a human to review them:
///   - `~user` / `~user/…`  (needs a passwd lookup sash does not do; the
///     compiler treats it as a literal, so behaviour silently differs)
///   - multi-tilde words like `~/bin:~/lib` (a partial rewrite of only the
///     leading `~` would silently drop the second one)
///   - a tilde in command-name position (`~/bin/prog`), which would become a
///     dynamic command path that DD#23 rejects.
///
/// `~/$x` parses as `concatenation(word "~/", simple_expansion)`, so the `~/`
/// arrives here as its own word: rewriting it to `$home/` and letting the
/// recursion handle `$x` composes correctly.
fn convert_tilde_word(
    node: Node,
    source: &[u8],
    patches: &mut Vec<Patch>,
    prefix_lines: &mut Vec<(usize, String)>,
) {
    let w = node_text(node, source);
    if !w.starts_with('~') {
        return;
    }
    let line = node.start_position().row;

    if node.parent().is_some_and(|p| p.kind() == "command_name") {
        prefix_lines.push((
            line,
            "# MANUAL: tilde in command position — use an explicit path".into(),
        ));
        return;
    }

    // Only the home forms `~` and `~/…` are mechanically resolvable, and only
    // when the tail holds no further tilde (`~/bin:~/lib` and friends must not
    // be partially rewritten).
    let resolvable = w == "~" || (w.starts_with("~/") && !w[2..].contains('~'));
    if !resolvable {
        prefix_lines.push((
            line,
            "# MANUAL: tilde form (~user / multi-tilde) not mechanically \
             resolvable — rewrite to an explicit $(- getenv …) + attest"
                .into(),
        ));
        return;
    }

    // Mirror the $HOME value read: discard presence, then attest the text.
    let env = known_externals::lookup_env_var("HOME").expect("HOME is a known env var");
    patches.push(Patch {
        start: node.start_byte(),
        end: node.end_byte(),
        before_code: false,
        replacement: format!("$home{}", &w[1..]),
        prefix_line: Some(format!(
            "home=$(- getenv HOME); attest home [[ $home =~ {} ]]",
            env.pattern
        )),
        original: None,
    });
}

/// The DD#75 canonical keyword spelling of a punctuation special, or None
/// if the name is not one of the three.
///
/// The spelling depends on where the expansion sits. In command position
/// the keyword is a command substitution, `$(status)`; as an arithmetic
/// operand it is the DD#58 sexpr, `(status)`. They are not
/// interchangeable — `$(( $(status) + 0 ))` is SB4020, the same trap `$#`
/// hit (see the `(argc)` note in `convert_simple_expansion`).
///
/// `$?`/`$$`/`$!` are process-wide, so unlike the positional specials they
/// mean the same thing inside a function body as outside it.
fn canonical_special(name: &str, arith: bool) -> Option<&'static str> {
    let keyword = match name {
        "?" => "status",
        "$" => "getpid",
        "!" => "getcpid",
        _ => return None,
    };
    Some(match (keyword, arith) {
        ("status", false) => "$(status)",
        ("status", true) => "(status)",
        ("getpid", false) => "$(getpid)",
        ("getpid", true) => "(getpid)",
        ("getcpid", false) => "$(getcpid)",
        _ => "(getcpid)",
    })
}

// ── DD#67 / SB4030: string→int disposition (DG, 2026-09-14) ───
//
// Bash has one scalar type, so `i=1` is a string that arithmetic silently
// coerces. Sash makes the coercion explicit: a bare string in arithmetic is
// SB4030 and must carry `${i:-N}` (default) or `${i:?msg}` (abort).
//
// The converter cannot derive the right answer from bash source — the source
// does not contain it. DG chose **abort**: emit `${i:?msg}`. It preserves the
// "bad input is an error" reading rather than inventing a zero, at the cost of
// diverging from bash on non-numeric input, where bash would have used 0. That
// divergence is deliberate and is the point: a script that silently computed
// with a garbage operand now says so.
//
// Names declared `declare -i` convert to sash `int` and need nothing.

/// The message the converter attaches to every disposition it introduces. It
/// names the variable so a failure at runtime is self-explaining, and it is
/// recognisable as machine-written so a reader knows to revisit it.
fn abort_disposition(name: &str) -> String {
    format!("${{{}:?{} is not an integer}}", name, name)
}

/// Pre-pass: every name a `declare -i` / `local -i` / `typeset -i` covers.
/// These become sash `int`, so arithmetic on them is already well-typed.
fn collect_int_names(node: Node, source: &[u8]) -> HashSet<String> {
    let mut ints = HashSet::new();
    collect_int_names_into(node, source, &mut ints);
    ints
}

fn collect_int_names_into(node: Node, source: &[u8], ints: &mut HashSet<String>) {
    if node.kind() == "declaration_command" {
        let mut cursor = node.walk();
        let children: Vec<Node> = node.children(&mut cursor).collect();
        let has_i = children.iter().skip(1).any(|c| {
            let t = node_text(*c, source);
            c.kind() == "word" && t.starts_with('-') && t[1..].contains('i')
        });
        if has_i {
            for child in children.iter().skip(1) {
                match child.kind() {
                    "variable_name" => {
                        ints.insert(node_text(*child, source).to_string());
                    }
                    "variable_assignment" => {
                        if let Some(n) = child.child_by_field_name("name") {
                            ints.insert(node_text(n, source).to_string());
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_int_names_into(child, source, ints);
    }
}

/// Pre-pass: every name the converted script may hold as a sash `int` — the
/// `-i` names, every arithmetic write target (`(( k = 3 ))`, `let j=4`,
/// `k++`, a C-style `for` variable) and, to a fixpoint, every copy of an
/// int-valued expansion (`rc=$?`, `n=$(( … ))`, `q=$p` for an int `p`).
///
/// A superset is safe: the set only decides which `[[ ]]` operands get
/// quoted (see [`is_int_expansion`]), and quoting a whole operand never
/// changes what a sash test means. A name it misses is SB4030 at compile
/// time, never a silent change.
fn collect_int_typed(root: Node, source: &[u8], ints: &HashSet<String>) -> HashSet<String> {
    let mut typed = ints.clone();
    collect_arith_writes(root, source, &mut typed);
    while collect_int_copies(root, source, &mut typed) {}
    typed
}

/// The assignment and `++`/`--` targets of every arithmetic context.
fn collect_arith_writes(node: Node, source: &[u8], typed: &mut HashSet<String>) {
    let written = match node.kind() {
        "binary_expression" if in_arithmetic(node, source) => node
            .child_by_field_name("operator")
            .filter(|op| is_assign_operator(node_text(*op, source)))
            .and_then(|_| node.child_by_field_name("left"))
            .and_then(|left| written_name(left, source)),
        "postfix_expression" | "unary_expression" if in_arithmetic(node, source) => node
            .child_by_field_name("operator")
            .filter(|op| matches!(node_text(*op, source), "++" | "--"))
            .and_then(|_| prefix_incdec_operand(node, source)),
        "variable_assignment"
            if node
                .parent()
                .is_some_and(|p| p.kind() == "c_style_for_statement") =>
        {
            node.child_by_field_name("name")
                .and_then(|name| written_name(name, source))
        }
        "command" => {
            collect_let_writes(node, source, typed);
            None
        }
        _ => None,
    };
    typed.extend(written);
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_arith_writes(child, source, typed);
    }
}

/// The names a `let` command writes. tree-sitter parses its arguments as
/// words and strings rather than arithmetic, so they are scanned as text.
fn collect_let_writes(node: Node, source: &[u8], typed: &mut HashSet<String>) {
    let Some(name_node) = node.child_by_field_name("name") else {
        return;
    };
    if node_text(name_node, source) != "let" {
        return;
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.is_named() && child != name_node {
            let text = node_text(child, source).trim_matches(['"', '\'']);
            typed.extend(let_written_names(text));
        }
    }
}

/// The identifiers an arithmetic expression assigns or steps: those followed
/// by an assignment operator or `++`/`--`, or preceded by `++`/`--`. A false
/// positive only over-quotes; see [`collect_int_typed`].
fn let_written_names(text: &str) -> Vec<String> {
    let b = text.as_bytes();
    let ident = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    let mut names = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if !ident(b[i]) {
            i += 1;
            continue;
        }
        let start = i;
        while i < b.len() && ident(b[i]) {
            i += 1;
        }
        // A number (`10`, `0x1f`), or a read through `$x` / `${x}`.
        if b[start].is_ascii_digit() || (start > 0 && matches!(b[start - 1], b'$' | b'{')) {
            continue;
        }
        let mut j = i;
        while b.get(j).is_some_and(|c| c.is_ascii_whitespace()) {
            j += 1;
        }
        let after = &b[j..];
        let assigns = [
            "<<=", ">>=", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "++", "--",
        ]
        .iter()
        .any(|op| after.starts_with(op.as_bytes()))
            || (after.starts_with(b"=") && !after.starts_with(b"=="));
        let before = text[..start].trim_end();
        if assigns || before.ends_with("++") || before.ends_with("--") {
            names.push(text[start..i].to_string());
        }
    }
    names
}

/// One round of the copy fixpoint: a name assigned an int-valued expansion
/// holds an int. Returns whether the set grew.
fn collect_int_copies(node: Node, source: &[u8], typed: &mut HashSet<String>) -> bool {
    let mut grew = false;
    if node.kind() == "variable_assignment" {
        let copies = node
            .child_by_field_name("value")
            .is_some_and(|value| is_int_expansion(value, source, typed));
        let name = node
            .child_by_field_name("name")
            .and_then(|name| written_name(name, source));
        if let (true, Some(name)) = (copies, name) {
            grew |= typed.insert(name);
        }
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        grew |= collect_int_copies(child, source, typed);
    }
    grew
}

/// The name a scalar write target names. A cell write `a[i]` is not one: an
/// int collection is already in the set by its `-i` declaration, and any
/// other collection cannot take the int (SB4030), so no compilable program
/// needs it.
fn written_name(node: Node, source: &[u8]) -> Option<String> {
    if !matches!(node.kind(), "variable_name" | "word") {
        return None;
    }
    let text = node_text(node, source);
    is_clean_ident(text).then(|| text.to_string())
}

/// Whether `node` is an expansion the converted script evaluates as a sash
/// `int` (DD#30): `$(( … ))`; `$?`, `$$`, `$!` and `$#`, which convert to
/// `$(status)`, `$(getpid)`, `$(getcpid)` and an arithmetic count; a length
/// `${#…}`; or a read of a name in `int_typed`.
fn is_int_expansion(node: Node, source: &[u8], int_typed: &HashSet<String>) -> bool {
    match node.kind() {
        "arithmetic_expansion" => true,
        "simple_expansion" => node.named_child(0).is_some_and(|name| {
            let text = node_text(name, source);
            match name.kind() {
                "special_variable_name" => matches!(text, "?" | "$" | "!" | "#"),
                "variable_name" => int_typed.contains(text),
                _ => false,
            }
        }),
        "expansion" => {
            let text = own_text(node, source);
            let inner = text
                .strip_prefix("${")
                .and_then(|t| t.strip_suffix('}'))
                .unwrap_or("");
            if let Some(rest) = inner.strip_prefix('#') {
                return rest.is_empty() || length_operand(rest).is_some();
            }
            if bracket_splat(inner).is_some() {
                return false;
            }
            let end = inner
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .unwrap_or(inner.len());
            matches!(inner, "?" | "$" | "!") || (end > 0 && int_typed.contains(&inner[..end]))
        }
        _ => false,
    }
}

fn is_string_collection_element(node: Node, source: &[u8], collections: &Names) -> bool {
    let Some(array) = collection_element_array(node, source) else {
        return false;
    };
    let Some(name) = array
        .parent()
        .and_then(|assignment| child_variable_name(assignment, source))
    else {
        return false;
    };
    !collections.int_typed.contains(&name)
}

fn collection_element_array<'tree>(node: Node<'tree>, source: &[u8]) -> Option<Node<'tree>> {
    let parent = node.parent()?;
    if parent.kind() == "array" {
        return Some(parent);
    }
    // Bash map entries are concatenations: `[key]=` followed by the value.
    if parent.kind() != "concatenation" || node.end_byte() != parent.end_byte() {
        return None;
    }
    let prefix = &source[parent.start_byte()..node.start_byte()];
    if !prefix.starts_with(b"[") || !prefix.ends_with(b"]=") {
        return None;
    }
    parent.parent().filter(|array| array.kind() == "array")
}

/// Whether `node` is a whole operand of a `[ ]` / `[[ ]]` test that compares
/// strings: not part of a word or string, and not an operand of the
/// `-eq` family, which the converter rewrites to `(( ))`.
fn is_string_test_operand(node: Node, source: &[u8]) -> bool {
    let mut cur = node.parent();
    while let Some(n) = cur {
        match n.kind() {
            "test_command" => return true,
            "parenthesized_expression" | "unary_expression" => {}
            "binary_expression" => {
                let numeric = n.child_by_field_name("operator").is_some_and(|op| {
                    matches!(
                        node_text(op, source),
                        "-eq" | "-ne" | "-lt" | "-le" | "-gt" | "-ge"
                    )
                });
                if numeric {
                    return false;
                }
            }
            _ => return false,
        }
        cur = n.parent();
    }
    false
}

/// Whether an `expansion` is exactly `${name}` — one child, no operator, no
/// subscript, nothing before the name. `${#s}`, `${s:-x}` and `${a[i]}` are
/// all excluded: each does something the bare read does not.
fn is_bare_braced_read(node: Node, source: &[u8]) -> bool {
    if node.named_child_count() != 1 {
        return false;
    }
    let text = own_text(node, source);
    let Some(inner) = text.strip_prefix("${").and_then(|t| t.strip_suffix('}')) else {
        return false;
    };
    is_clean_ident(inner)
}

/// The disposition to emit for a `variable_name` read in arithmetic, or `None`
/// when the read needs none. `node` is the `variable_name`; `outer` is the node
/// the patch replaces (the `simple_expansion` for `$i`, else the name itself).
fn arith_disposition(
    node: Node,
    outer: Node,
    source: &[u8],
    collections: &Names,
) -> Option<String> {
    let name = node_text(node, source);
    if !is_clean_ident(name) || collections.ints.contains(name) {
        return None;
    }
    // A known env var is rewritten to a `$(getenv …)` + attest pair by
    // `convert_simple_expansion`; two patches over one span would collide.
    if known_externals::lookup_env_var(name).is_some() {
        return None;
    }
    if !in_arithmetic(outer, source)
        || is_arith_assign_target(outer)
        || in_map_key(outer, source, collections)
    {
        return None;
    }
    Some(abort_disposition(name))
}

/// Whether `node` is written rather than read: the left side of `=`/`+=`/…,
/// the operand of `++`/`--`, or a c-style-for initialiser target. Wrapping a
/// write in `${…:?}` would be both wrong and unparseable.
fn is_arith_assign_target(node: Node) -> bool {
    let Some(parent) = node.parent() else {
        return false;
    };
    match parent.kind() {
        // tree-sitter models `c = a + 1` as a binary_expression whose operator
        // happens to be an assignment, so the operator text is the only tell.
        "binary_expression" => {
            parent.child_by_field_name("left") == Some(node)
                && parent
                    .child(1)
                    .is_some_and(|op| is_assign_operator(op.kind()))
        }
        // `k++` / `--k`. A `unary_expression` is also `-k`, `!k` and `~k`,
        // which read their operand.
        "postfix_expression" => true,
        "unary_expression" => parent
            .child_by_field_name("operator")
            .is_some_and(|op| matches!(op.kind(), "++" | "--")),
        "variable_assignment" => parent.child_by_field_name("name") == Some(node),
        _ => false,
    }
}

/// An arithmetic operator that writes its left operand. `==`, `!=`, `<=` and
/// `>=` end in `=` but do not write, so the set is listed rather than tested.
fn is_assign_operator(op: &str) -> bool {
    matches!(
        op,
        "=" | "+=" | "-=" | "*=" | "/=" | "%=" | "<<=" | ">>=" | "&=" | "|=" | "^="
    )
}

/// Rewrite an arithmetic expression given as **text** rather than as CST
/// nodes: a subscript bash parses as one opaque `word` (`${a[i+1]}`'s
/// index), or one a cell rewrite moves into a new position. There are no
/// operand nodes to patch, so every read gets its disposition here, the
/// same one its node would get: a positional, a `$x`, a bare `x` and a cell
/// `a[k]` alike (see [`cell_read`]).
fn arith_text_dispositions(expr: &str, collections: &Names, in_function: bool) -> String {
    let bytes = expr.as_bytes();
    let mut out = String::with_capacity(expr.len());
    let mut i = 0;
    while i < bytes.len() {
        let rest = &expr[i..];
        if let Some((digit, len)) = positional_at(rest) {
            out.push_str(&positional_disposition(digit, in_function));
            i += len;
            continue;
        }
        if bytes[i] == b'$' {
            let read = &rest[..dollar_read_len(rest)];
            let name = read[1..]
                .strip_prefix('{')
                .and_then(|r| r.strip_suffix('}'))
                .unwrap_or(&read[1..]);
            // A known env var is SB5018 until it is hoisted, which this
            // cannot do from inside a subscript; it is left to say so.
            if is_clean_ident(name)
                && !collections.ints.contains(name)
                && known_externals::lookup_env_var(name).is_none()
            {
                out.push_str(&abort_disposition(name));
            } else {
                out.push_str(read);
            }
            i += read.len();
            continue;
        }
        // A numeric literal, including `0x1f` and `16#ff`, is never a read.
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < bytes.len()
                && (bytes[i].is_ascii_alphanumeric() || matches!(bytes[i], b'_' | b'#' | b'@'))
            {
                i += 1;
            }
            out.push_str(&expr[start..i]);
            continue;
        }
        if !(bytes[i].is_ascii_alphabetic() || bytes[i] == b'_') {
            let ch = rest.chars().next().expect("non-empty");
            out.push(ch);
            i += ch.len_utf8();
            continue;
        }
        let start = i;
        while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
            i += 1;
        }
        let ident = &expr[start..i];
        if bytes.get(i) == Some(&b'[') {
            if let Some(close) = matching_close(expr, i) {
                out.push_str(&cell_read(
                    ident,
                    &expr[i + 1..close],
                    collections,
                    in_function,
                    false,
                ));
                i = close + 1;
                continue;
            }
        }
        if bytes.get(i) == Some(&b'#') || collections.ints.contains(ident) {
            out.push_str(ident);
        } else {
            out.push_str(&abort_disposition(ident));
        }
    }
    out
}

/// The length of the `$…` read at the start of `text`: `${…}`, `$(…)` and
/// `$((…))` through their matching close, `$name`, `$` and its digits, or
/// `$` and one special character. A lone `$` is length 1.
fn dollar_read_len(text: &str) -> usize {
    let bytes = text.as_bytes();
    match bytes.get(1) {
        Some(b'{' | b'(') => matching_close(text, 1).map_or(text.len(), |close| close + 1),
        Some(c) if c.is_ascii_alphabetic() || *c == b'_' => {
            1 + bytes[1..]
                .iter()
                .take_while(|b| b.is_ascii_alphanumeric() || **b == b'_')
                .count()
        }
        Some(c) if c.is_ascii_digit() => {
            1 + bytes[1..].iter().take_while(|b| b.is_ascii_digit()).count()
        }
        Some(b'?' | b'#' | b'$' | b'!' | b'@' | b'*' | b'-') => 2,
        _ => 1,
    }
}

/// Whether `key` is exactly one `$…` read, with nothing around it.
fn is_single_expansion(key: &str) -> bool {
    key.starts_with('$') && dollar_read_len(key) == key.len()
}

/// The byte offset of the bracket that closes the one at `open` (`[`, `{`
/// or `(`), counting only that bracket's own kind.
fn matching_close(text: &str, open: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let (left, right) = match bytes.get(open)? {
        b'[' => (b'[', b']'),
        b'{' => (b'{', b'}'),
        b'(' => (b'(', b')'),
        _ => return None,
    };
    let mut depth = 0usize;
    for (at, &b) in bytes.iter().enumerate().skip(open) {
        if b == left {
            depth += 1;
        } else if b == right {
            depth -= 1;
            if depth == 0 {
                return Some(at);
            }
        }
    }
    None
}

/// Whether `node` is in a map key: the index of a map's cell, or inside one,
/// up to the nearest enclosing arithmetic or command substitution. A map key
/// is a string (DD#80) — bash does not evaluate it arithmetically either —
/// so a read there needs no integer disposition.
fn in_map_key(node: Node, source: &[u8], collections: &Names) -> bool {
    let mut prev = node;
    let mut cur = node.parent();
    while let Some(n) = cur {
        match n.kind() {
            "subscript" if n.child_by_field_name("index") == Some(prev) => {
                return n
                    .child_by_field_name("name")
                    .is_some_and(|name| collections.maps.contains(node_text(name, source)));
            }
            "arithmetic_expansion" | "command_substitution" => return false,
            _ => {}
        }
        prev = n;
        cur = n.parent();
    }
    false
}

/// Whether a `variable_name` only names what an enclosing read reads: the
/// subject of `$x` or `${x…}`, or the collection of a cell `a[k]`. The
/// enclosing node owns the rewrite; wrapping the name itself would nest one
/// expansion inside another (`${${x:?…}:-7}`, `${a:?…}[0]`).
fn names_enclosing_read(node: Node) -> bool {
    node.parent().is_some_and(|p| match p.kind() {
        "expansion" | "simple_expansion" => true,
        "subscript" => p.child_by_field_name("name") == Some(node),
        _ => false,
    })
}

/// A cell's collection name and its key's text, from the `subscript` node.
fn cell_parts<'a>(cell: Node, source: &'a [u8]) -> Option<(&'a str, &'a str)> {
    let name = node_text(cell.child_by_field_name("name")?, source);
    let key = node_text(cell, source)
        .strip_prefix(name)?
        .strip_prefix('[')?
        .strip_suffix(']')?;
    is_clean_ident(name).then_some((name, key))
}

/// DD#30 (SB4030): a cell read in arithmetic, `a[k]` or `m[k]`, needs the
/// same explicit disposition as a scalar read, and its index the direct
/// form DD#80 requires of any subscript. The text is rewritten whole by
/// [`cell_read`], so a patch nested in it is dropped by `apply_patches`.
fn convert_arith_cell(node: Node, source: &[u8], patches: &mut Vec<Patch>, collections: &Names) {
    if node.parent().is_some_and(|p| p.kind() == "expansion")
        || !in_arithmetic(node, source)
        || is_arith_assign_target(node)
    {
        return;
    }
    let Some((name, key)) = cell_parts(node, source) else {
        return;
    };
    let in_function = has_ancestor_kind(node, "function_definition");
    let text = node_text(node, source);
    let replacement = cell_read(name, key, collections, in_function, false);
    if replacement != text {
        patches.push(Patch::replace_node(
            node,
            replacement,
            Some(text.to_string()),
        ));
    }
}

/// [`convert_arith_cell`] for the braced spelling, `${a[k]}` in arithmetic.
/// Only the plain read: `${#a[k]}`, `${a[k]:-x}` and the splats are other
/// constructs. True when it patched.
fn convert_braced_cell(
    node: Node,
    source: &[u8],
    patches: &mut Vec<Patch>,
    collections: &Names,
) -> bool {
    let Some(cell) = node
        .named_child(0)
        .filter(|c| c.kind() == "subscript" && node.named_child_count() == 1)
    else {
        return false;
    };
    let text = own_text(node, source);
    if text.strip_prefix("${").and_then(|t| t.strip_suffix('}')) != Some(node_text(cell, source))
        || !in_arithmetic(node, source)
        || is_arith_assign_target(node)
    {
        return false;
    }
    let Some((name, key)) = cell_parts(cell, source).filter(|(_, key)| !matches!(*key, "@" | "*"))
    else {
        return false;
    };
    let in_function = has_ancestor_kind(node, "function_definition");
    let replacement = cell_read(name, key, collections, in_function, true);
    if replacement == text {
        return false;
    }
    patches.push(Patch::replace_node(
        node,
        replacement,
        Some(text.to_string()),
    ));
    true
}

/// The arithmetic read of one cell, written so it compiles. An int
/// collection's cell is already an int; a string collection's takes the
/// abort disposition, like a string scalar (DD#30). An array index becomes
/// a direct key (DD#80); a map key stays the string bash used. `braced` is
/// the `${a[k]}` spelling rather than the bare `a[k]`.
///
/// | collection   | `a[k]`              | `${a[k]}`          |
/// |--------------|---------------------|--------------------|
/// | string map   | `${m[k]:?m is not an integer}` | the same |
/// | int map      | `m["k"]`            | `${m[k]}`          |
/// | string array | `${a[i]:?a is not an integer}` | the same |
/// | int array    | `a[i]`, `i` with dispositions | `${a[i]}`, `i` direct |
fn cell_read(
    name: &str,
    key: &str,
    collections: &Names,
    in_function: bool,
    braced: bool,
) -> String {
    let int = collections.ints.contains(name);
    if collections.maps.contains(name) {
        let key = map_key(key, in_function);
        return if !int {
            format!("${{{name}[{key}]:?{name} is not an integer}}")
        } else if braced {
            format!("${{{name}[{key}]}}")
        } else if key.starts_with(['"', '\'']) {
            // A bare word in a bare cell would be an arithmetic read.
            format!("{name}[{key}]")
        } else {
            format!("{name}[\"{key}\"]")
        };
    }
    if int && !braced {
        return format!(
            "{name}[{}]",
            arith_text_dispositions(key, collections, in_function)
        );
    }
    let index = array_index(key, collections, in_function);
    if int {
        format!("${{{name}[{index}]}}")
    } else {
        format!("${{{name}[{index}]:?{name} is not an integer}}")
    }
}

/// A map key as bash wrote it, except that a top-level positional reads the
/// variable [`positional_hoist`] gives it. Single quotes and a backslash
/// keep a `$` literal.
fn map_key(key: &str, in_function: bool) -> String {
    if in_function {
        return key.to_string();
    }
    let mut out = String::with_capacity(key.len() + 8);
    let mut i = 0;
    while i < key.len() {
        let rest = &key[i..];
        let len = if let Some((digit, len)) = positional_at(rest) {
            out.push_str(&format!("${{arg{digit}}}"));
            len
        } else if let Some(quoted) = rest.strip_prefix('\'') {
            let len = quoted.find('\'').map_or(rest.len(), |close| close + 2);
            out.push_str(&rest[..len]);
            len
        } else {
            let len = rest
                .chars()
                .take(if rest.starts_with('\\') { 2 } else { 1 })
                .map(char::len_utf8)
                .sum();
            out.push_str(&rest[..len]);
            len
        };
        i += len;
    }
    out
}

/// An array index as a direct key (DD#80): an integer literal or an int read
/// as it stands, anything else as explicit arithmetic with dispositions.
fn array_index(key: &str, collections: &Names, in_function: bool) -> String {
    let read = key.strip_prefix('$').map(|r| {
        r.strip_prefix('{')
            .and_then(|r| r.strip_suffix('}'))
            .unwrap_or(r)
    });
    if is_int_literal(key) || read.is_some_and(|name| collections.ints.contains(name)) {
        key.to_string()
    } else if is_clean_ident(key) && collections.ints.contains(key) {
        format!("${key}")
    } else {
        format!(
            "$(( {} ))",
            arith_text_dispositions(key, collections, in_function)
        )
    }
}

/// Whether `node` sits inside an arithmetic context — `$(( … ))`, a bare
/// `(( … ))` statement, or a C-style `for (( … ))` header.
///
/// Only the `for`'s header: its body holds ordinary statements, so a
/// `[[ $? == 0 ]]` there needs `$(status)`, not the DD#58 sexpr, and a
/// string read there needs no integer disposition. Nor is anything inside a
/// command substitution arithmetic, wherever the substitution sits — its
/// body is statements.
fn in_arithmetic(node: Node, source: &[u8]) -> bool {
    let mut prev = node;
    let mut cur = node.parent();
    while let Some(n) = cur {
        match n.kind() {
            "arithmetic_expansion" => return true,
            "c_style_for_statement" => return n.child_by_field_name("body") != Some(prev),
            "compound_statement" if n.child(0).is_some_and(|c| c.kind() == "((") => return true,
            "command_substitution" => return false,
            // `let "x = $?"` is arithmetic too, but tree-sitter sees a
            // plain command whose arguments happen to be strings.
            "command" => {
                return n
                    .child_by_field_name("name")
                    .is_some_and(|c| node_text(c, source) == "let");
            }
            _ => {}
        }
        prev = n;
        cur = n.parent();
    }
    false
}

/// DD#75 §5 / DD#81: in-function `$@` / `$*` / `$#` are the caller's
/// arguments, which sash exposes as the implicit `args` array.
///
/// | bash | sash |
/// |---|---|
/// | `$#` | `$(len args)`, or `(len args)` in arithmetic |
/// | `$*` / `"$*"` | `$(join args)` |
/// | `"$@"` as a for-in source or command argument | `@args` |
/// | `"$@"` to `echo` / `write` | `$(join args)` (SB5030 forbids a splat) |
/// | `"$@"` anywhere else | `$(join args)` |
///
/// `${#args}` is **not** a target: DD#75 §4 retired the length sugar and it is
/// SB4038. The splat has to be unquoted (DD#22) — sash reads `"@args"` as the
/// plain five-character literal, so a `$@` embedded in a larger string has no
/// mechanical answer and gets a MANUAL rather than a silent literal.
fn convert_function_args(
    node: Node,
    name: &str,
    start: usize,
    end: usize,
    source: &[u8],
    patches: &mut Vec<Patch>,
    prefix_lines: &mut Vec<(usize, String)>,
) {
    let join = |patches: &mut Vec<Patch>| {
        patches.push(Patch::replace_span(
            start,
            end,
            "$(join args)".to_string(),
            Some(own_text(node, source).to_string()),
        ));
    };
    match name {
        // DD#46: `$#` is genuinely function-local and *is* sash-native — it is
        // scalar, so its `$` sigil is consistent and nothing needs rewriting.
        // Only the braced spelling has to move: `${#}` is SB4034, since `#` in
        // `${…}` reads as the (absent) length operator.
        "#" => {
            if end - start > 2 {
                patches.push(Patch::replace_span(
                    start,
                    end,
                    "$#".to_string(),
                    Some(own_text(node, source).to_string()),
                ));
            }
        }
        "*" => join(patches),
        "@" if args_splat_context(node, source) => {
            let target = splat_replace_node(node, start);
            if target.id() == node.id() && node.parent().is_some_and(|p| p.kind() == "string") {
                prefix_lines.push((
                    node.start_position().row,
                    "# MANUAL: `$@` inside a larger string — bash word-splits it \
                     into several words there, and sash has no such form (a \
                     quoted `\"@args\"` is the plain literal). Rewrite as a loop \
                     over `@args`, or use `$(join args)` if one joined word was \
                     what you meant"
                        .into(),
                ));
                return;
            }
            let from = if target.id() == node.id() {
                start
            } else {
                target.start_byte()
            };
            // An *unquoted* bash `$@` re-splits each argument on IFS; `@args`
            // does not, so `f "a b"` reaching `g $@` passes two arguments in
            // bash and one here. sash catches the shape that matters (SB5042,
            // wrong arity) rather than diverging silently, but say so.
            if target.id() == node.id() {
                prefix_lines.push((
                    node.start_position().row,
                    "# CHECK: unquoted `$@` — bash re-splits each argument on \
                     IFS, `@args` passes them as they are. Equivalent unless an \
                     argument contains whitespace; `\"$@\"` was the exact form"
                        .into(),
                ));
            }
            patches.push(Patch::replace_span(
                from,
                target.end_byte(),
                "@args".to_string(),
                None,
            ));
        }
        "@" => join(patches),
        _ => {}
    }
}

/// Whether a `$@` here takes the splat (`@args`) rather than the joined form.
///
/// A for-in source and a command argument both take a list. `echo`/`write` are
/// the exception: they join their arguments into one stream, so a splat there
/// is SB5030 and the joined form is both legal and what bash prints anyway.
fn args_splat_context(node: Node, source: &[u8]) -> bool {
    if for_in_header_loop(node).is_some() {
        return true;
    }
    match argument_command_name(node, source).as_deref() {
        Some("echo") | Some("write") | None => false,
        Some(_) => true,
    }
}

/// The name of the command this node is an *argument* of, looking through the
/// quoting wrappers only. `None` when the node is the command name itself, or
/// is not in command-argument position at all.
///
/// Only the quoting wrappers are looked through, not any ancestor: a `$@` on
/// an assignment right-hand side has a `command` ancestor in tree-sitter-bash,
/// and treating that as an argument slot would emit a splat where a joined
/// string is meant.
fn argument_command_name(node: Node, source: &[u8]) -> Option<String> {
    let mut cur = node;
    while let Some(p) = cur.parent() {
        if p.kind() == "command" {
            let name_node = p.child_by_field_name("name")?;
            if name_node.id() == cur.id() {
                return None;
            }
            return Some(node_text(name_node, source).to_string());
        }
        if matches!(p.kind(), "string" | "concatenation" | "raw_string") {
            cur = p;
            continue;
        }
        return None;
    }
    None
}

fn convert_simple_expansion(
    node: Node,
    source: &[u8],
    patches: &mut Vec<Patch>,
    prefix_lines: &mut Vec<(usize, String)>,
    collections: &Names,
) {
    // DD#46/DD#60: positionals are function-local. Inside a function body
    // they are the caller's args (clean) and pass through unchanged; only
    // top-level positionals are rewritten to the argv/arg/argc builtins.
    let in_function = has_ancestor_kind(node, "function_definition");
    let start = own_start(node);
    let end = node.end_byte();
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        match child.kind() {
            "variable_name" => {
                let name = node_text(child, source);
                // Bash's unbraced positional consumes one digit, not the whole
                // variable_name span supplied by tree-sitter (`$10`, `$1x`).
                if name.as_bytes().first().is_some_and(u8::is_ascii_digit) {
                    if name.len() == 1 && name != "0" {
                        patches.extend(positional_read(
                            node,
                            name,
                            start,
                            end,
                            source,
                            collections,
                        ));
                    } else if !in_function {
                        let mut patch = positional_hoist(start, end, &name[..1]);
                        if name.len() > 1 {
                            patch.replacement = format!("${{arg{}}}{}", &name[..1], &name[1..]);
                        }
                        patches.push(patch);
                    }
                } else if let Some(patch) = environment_hoist(start, end, name) {
                    patches.push(patch);
                }
            }
            "special_variable_name" => {
                let name = node_text(child, source);
                // DD#75 §1: the keyword forms are canonical and the
                // punctuation is input sugar. These three are process-wide,
                // not positional, so they convert inside a function body too
                // — unlike $@/$*/$# below, which are the caller's args.
                if let Some(keyword) = canonical_special(name, in_arithmetic(node, source)) {
                    patches.push(Patch::replace_span(
                        start,
                        end,
                        keyword.to_string(),
                        Some(own_text(node, source).to_string()),
                    ));
                    continue;
                }
                if in_function {
                    convert_function_args(node, name, start, end, source, patches, prefix_lines);
                    continue;
                }
                // DD#60: $@/$* → $(argv 1) (array splat); $# → user-arg count
                // ($(argc) is C argc, so subtract the program-name slot).
                // A splat is unquoted in sash-native (DD#22), so when the
                // splat sits inside a double-quoted string ("$@") replace
                // the whole string to drop the quotes.
                match name {
                    "@" | "*" => convert_splat(node, start, source, patches, prefix_lines),
                    "#" => {
                        // `(argc)` is the DD#58 arithmetic sexpr call. The
                        // command-substitution spelling `$(argc)` is not an
                        // arithmetic operand: it used to parse as literal 0,
                        // so a converted `$#` printed **-1**, and it is now a
                        // hard SB4020.
                        patches.push(Patch {
                            start,
                            end,
                            before_code: false,
                            replacement: "$(( (argc) - 1 ))".to_string(),
                            prefix_line: None,
                            original: None,
                        });
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

fn environment_hoist(start: usize, end: usize, name: &str) -> Option<Patch> {
    let env = crate::known_externals::lookup_env_var(name)?;
    let var = name.to_lowercase();
    Some(Patch {
        start,
        end,
        before_code: false,
        replacement: format!("${var}"),
        prefix_line: Some(format!(
            "{var}=$(- getenv {name}); attest {var} [[ ${var} =~ {} ]]",
            env.pattern
        )),
        original: None,
    })
}

/// The placeholder attest predicate. Permissive enough that the converted
/// script builds, weak enough that leaving it in place is visibly wrong.
const PLACEHOLDER_PREDICATE: &str = "-n";

/// A top-level `$N` read, hoisted to a named variable with a placeholder
/// attest — the `$HOME` model above.
///
/// `$(arg N)` is tainted (DD#60), so the inline substitution the converter
/// used to emit could never compile: every use raised SB5020. Emitting a
/// scaffold that builds, plus a MANUAL marker, beats emitting output whose
/// only feedback is a diagnostic the reader has to reverse-engineer.
fn positional_hoist(start: usize, end: usize, index: &str) -> Patch {
    let var = format!("arg{index}");
    Patch {
        start,
        end,
        before_code: false,
        replacement: format!("${var}"),
        prefix_line: Some(format!(
            "{var}=$(- arg {index}); attest {var} [[ {PLACEHOLDER_PREDICATE} ${var} ]]  \
             # MANUAL: tighten this predicate — sash-convert cannot know what ${index} must look like"
        )),
        original: None,
    }
}

/// The disposition a single-digit positional read takes where an integer is
/// required: the abort form every other string read takes (DD#30), named
/// for the argument inside a function and for its hoisted variable at top
/// level, which is where the value lives there (see [`positional_hoist`]).
fn positional_disposition(digit: impl std::fmt::Display, in_function: bool) -> String {
    if in_function {
        format!("${{{digit}:?argument {digit} is not an integer}}")
    } else {
        abort_disposition(&format!("arg{digit}"))
    }
}

/// How a `$N` / `${N}` read (N 1-9) is used, which decides its rewrite.
enum PositionalUse {
    /// A string, as anywhere else: no disposition.
    Plain,
    /// An arithmetic operand.
    Arith,
    /// The index of an array cell outside arithmetic, which DD#80 takes
    /// as a direct key: it has to be an explicit arithmetic value.
    Index,
}

fn positional_use(node: Node, source: &[u8], collections: &Names) -> PositionalUse {
    if let Some(cell) = node
        .parent()
        .filter(|p| p.kind() == "subscript" && p.child_by_field_name("index") == Some(node))
    {
        // A map key is a string, which is what bash used too.
        if cell
            .child_by_field_name("name")
            .is_some_and(|name| collections.maps.contains(node_text(name, source)))
        {
            return PositionalUse::Plain;
        }
        let braced = cell.parent().is_some_and(|p| p.kind() == "expansion");
        return if !braced && in_arithmetic(cell, source) {
            PositionalUse::Arith
        } else {
            PositionalUse::Index
        };
    }
    if in_arithmetic(node, source)
        && !is_arith_assign_target(node)
        && !in_map_key(node, source, collections)
    {
        PositionalUse::Arith
    } else {
        PositionalUse::Plain
    }
}

/// The rewrite of a single-digit positional read at `start..end`: the hoist
/// at top level, and a disposition wherever it is used as an integer.
fn positional_read(
    node: Node,
    digit: &str,
    start: usize,
    end: usize,
    source: &[u8],
    collections: &Names,
) -> Option<Patch> {
    let in_function = has_ancestor_kind(node, "function_definition");
    let disposition = || positional_disposition(digit, in_function);
    let replacement = match positional_use(node, source, collections) {
        PositionalUse::Plain => None,
        PositionalUse::Arith => Some(disposition()),
        PositionalUse::Index => Some(format!("$(( {} ))", disposition())),
    };
    let original = Some(own_text(node, source).to_string());
    if in_function {
        return replacement.map(|r| Patch::replace_span(start, end, r, original));
    }
    let mut patch = positional_hoist(start, end, digit);
    if let Some(replacement) = replacement {
        patch.replacement = replacement;
        patch.original = original;
    }
    Some(patch)
}

/// A single-digit positional read, `$1`-`$9` or `${1}`-`${9}`, at the start
/// of `text`: its digit and its length. `$10` is `$1` followed by `0` in
/// bash, but whether to read it that way is not settled, so it is not one.
fn positional_at(text: &str) -> Option<(char, usize)> {
    let bytes = text.as_bytes();
    if bytes.first() != Some(&b'$') {
        return None;
    }
    match (bytes.get(1), bytes.get(2), bytes.get(3)) {
        (Some(d @ b'1'..=b'9'), next, _) if !next.is_some_and(u8::is_ascii_digit) => {
            Some((*d as char, 2))
        }
        (Some(b'{'), Some(d @ b'1'..=b'9'), Some(b'}')) => Some((*d as char, 4)),
        _ => None,
    }
}

fn convert_implicit_for(
    node: Node,
    source: &[u8],
    patches: &mut Vec<Patch>,
    prefix_lines: &mut Vec<(usize, String)>,
) {
    let mut cursor = node.walk();
    if node
        .children(&mut cursor)
        .any(|c| matches!(c.kind(), "in" | "ERROR"))
    {
        return;
    }
    let Some(variable) = node.child_by_field_name("variable") else {
        return;
    };
    let in_function = has_ancestor_kind(node, "function_definition");
    let list = if in_function { "@args" } else { "$(argv 1)" };
    patches.push(Patch::insert_at(
        variable.end_byte(),
        &format!(" in {list}"),
    ));
    if !in_function {
        add_argument_loop_attest(node, source, patches, prefix_lines);
    }
}

/// `$@` / `$*`. In a for-in header this is the iterate-the-arguments idiom and
/// converts mechanically; command arguments need a reviewed snapshot, attest
/// and explicit empty-list disposition.
fn convert_splat(
    node: Node,
    start: usize,
    source: &[u8],
    patches: &mut Vec<Patch>,
    prefix_lines: &mut Vec<(usize, String)>,
) {
    let target = splat_replace_node(node, start);
    let Some(loop_node) = for_in_header_loop(node) else {
        prefix_lines.push((
            node.start_position().row,
            "# MANUAL: `\"$@\"` as a command argument — snapshot it (`argv 1 a`; \
             `attest e in a [[ -n $e ]]`) and choose the empty case: `@{a:~}` \
             passes zero arguments, `@{a:-}` passes one empty argument, \
             `@{a:-WORD}` passes one fallback argument, and `@{a:?WORD}` aborts \
             (SB5032). Review the attest predicate; no policy is chosen for you"
                .into(),
        ));
        return;
    };

    // DD#60: `$(argv)` includes argv[0], the program name. Bash's `"$@"` is
    // argv[1:], so the slice form is the faithful one — `$(argv)` iterated one
    // extra time, with the program's own path as the first value.
    patches.push(Patch {
        start: if target.id() == node.id() {
            start
        } else {
            target.start_byte()
        },
        end: target.end_byte(),
        before_code: false,
        replacement: "$(argv 1)".to_string(),
        prefix_line: None,
        original: None,
    });

    add_argument_loop_attest(loop_node, source, patches, prefix_lines);
}

fn add_argument_loop_attest(
    loop_node: Node,
    source: &[u8],
    patches: &mut Vec<Patch>,
    prefix_lines: &mut Vec<(usize, String)>,
) {
    // The loop variable is tainted per-iteration (DD#60 Q5), so the body needs
    // a leading attest. Insert it after `do` rather than as a prefix line: a
    // one-line `for …; do …; done` has no line of its own to prefix, and a
    // trailing `#` comment there would swallow the rest of the loop.
    let (Some(var), Some(body)) = (
        loop_node.child_by_field_name("variable"),
        loop_node.child_by_field_name("body"),
    ) else {
        return;
    };
    let Some(do_tok) = body.child(0) else {
        return;
    };
    let name = node_text(var, source);
    patches.push(Patch::insert_at(
        do_tok.end_byte(),
        &format!(" attest {name} [[ {PLACEHOLDER_PREDICATE} ${name} ]];"),
    ));
    prefix_lines.push((
        loop_node.start_position().row,
        format!(
            "# MANUAL: tighten the attest predicate on `{name}` — sash-convert \
             cannot know what an argument must look like"
        ),
    ));
}

/// The `for_statement` this node is the word-list of, if any. A node inside the
/// loop *body* is not in the header and returns `None`.
fn for_in_header_loop(node: Node) -> Option<Node> {
    let mut current = node.parent();
    while let Some(p) = current {
        if p.kind() == "for_statement" {
            let body = p.child_by_field_name("body")?;
            return (node.start_byte() < body.start_byte()).then_some(p);
        }
        current = p.parent();
    }
    None
}

fn convert_expansion(
    node: Node,
    source: &[u8],
    patches: &mut Vec<Patch>,
    prefix_lines: &mut Vec<(usize, String)>,
    collections: &Names,
) {
    let text = own_text(node, source);
    let start = own_start(node);

    // ${1}, ${2}, etc. → $(- arg N); ${@} → $(argv); ${#} → user-arg count.
    // Function-local positionals (inside a function body) pass through.
    if text.starts_with("${") && text.ends_with('}') {
        let inner = &text[2..text.len() - 1];
        let in_function = has_ancestor_kind(node, "function_definition");
        // Working-directory variables have a separately owned conversion decision.
        if !matches!(inner, "PWD" | "OLDPWD") {
            if let Some(patch) = environment_hoist(start, node.end_byte(), inner) {
                patches.push(patch);
                return;
            }
        }
        // The braced spellings are the same positionals as the bare ones, so
        // they take the same treatment — hoist + placeholder attest, the
        // argv[1:] slice, and the `(argc)` sexpr. Every span starts at
        // `own_start`, never `node.start_byte()`: in `"$1 ${1}"` the second
        // node begins on the blank, and replacing from there deletes it.
        if inner.chars().all(|c| c.is_ascii_digit()) {
            if inner.len() == 1 && inner != "0" {
                patches.extend(positional_read(
                    node,
                    inner,
                    start,
                    node.end_byte(),
                    source,
                    collections,
                ));
            } else if !in_function {
                patches.push(positional_hoist(start, node.end_byte(), inner));
            }
            return;
        }
        if inner == "@" || inner == "*" {
            if in_function {
                convert_function_args(
                    node,
                    inner,
                    start,
                    node.end_byte(),
                    source,
                    patches,
                    prefix_lines,
                );
            } else {
                convert_splat(node, start, source, patches, prefix_lines);
            }
            return;
        }
        if inner == "#" {
            if in_function {
                convert_function_args(
                    node,
                    inner,
                    start,
                    node.end_byte(),
                    source,
                    patches,
                    prefix_lines,
                );
            } else {
                patches.push(Patch::replace_node(
                    node,
                    "$(( (argc) - 1 ))".to_string(),
                    None,
                ));
            }
            return;
        }
        // DD#75 §4: the bash `${#x}` length sugar is retired in sash-native.
        // `${#}` (empty) is the arg count, handled above.
        if let Some(rest) = inner.strip_prefix('#') {
            if let Some(replacement) =
                length_expansion(rest, collections, in_arithmetic(node, source))
            {
                patches.push(Patch::replace_node(node, replacement, None));
                return;
            }
        }
        if let Some((name, kind)) = bracket_splat(inner) {
            convert_bracket_splat(node, name, kind, source, patches, prefix_lines, collections);
            return;
        }
        if let Some(replacement) = subscript_expansion(inner, collections, in_function) {
            patches.push(Patch::replace_node(
                node,
                replacement,
                Some(text.to_string()),
            ));
            return;
        }
    }

    // ${var-x} → ${var:-x}  (but not ${var:-x} which already has the colon)
    // The expansion node text includes ${ and }
    // Look for pattern: ${NAME-default} where there's no : before the -
    if text.contains('-') && !text.contains(":-") && !text.contains(":+") && !text.contains(":?") {
        // Check it's a simple default: ${var-value}
        if let Some(dash_pos) = text.find('-') {
            // Make sure it's not ${var:offset:length} arithmetic
            let before_dash = &text[2..dash_pos]; // skip ${
            if !before_dash.contains(':')
                && before_dash.chars().all(|c| c.is_alphanumeric() || c == '_')
            {
                let replacement = format!("${{{}:-{}", before_dash, &text[dash_pos + 1..]);
                patches.push(Patch::replace_node(
                    node,
                    replacement,
                    Some(text.to_string()),
                ));
            }
        }
    }

    // ${!var} → MANUAL
    if text.starts_with("${!") {
        let line = node.start_position().row;
        prefix_lines.push((
            line,
            "# MANUAL: ${!var} indirect expansion not supported in sash".into(),
        ));
    }

    // ${var@X} → MANUAL
    if text.contains('@') && text.starts_with("${") && text.ends_with('}') {
        let inner = &text[2..text.len() - 1];
        if is_param_transform(inner) {
            let line = node.start_position().row;
            prefix_lines.push((line, "# MANUAL: ${var@X} parameter transformation not supported in sash — use toupper/tolower for case".into()));
        }
    }
}

// ── Arithmetic side-effect extraction (DD#57) ─────────────────

/// DD#75 retired the `[@]`/`[*]` bracket forms (SB4038). Recognises
/// `${a[@]}`, `${a[*]}`, `${!a[@]}` and `${!a[*]}`, returning the collection
/// name and which form it was: `@` splat, `*` join, `!` keys.
///
/// `${#a[@]}` is *not* handled here — it reaches [`length_expansion`] first,
/// which already answers `$(len a)`.
fn bracket_splat(inner: &str) -> Option<(&str, char)> {
    let (body, keys) = match inner.strip_prefix('!') {
        Some(rest) => (rest, true),
        None => (inner, false),
    };
    let open = body.find('[')?;
    let name = &body[..open];
    if !is_clean_ident(name) {
        return None;
    }
    let sub = &body[open + 1..body.strip_suffix(']')?.len()];
    if sub != "@" && sub != "*" {
        return None;
    }
    Some((name, if keys { '!' } else { sub.chars().next()? }))
}

/// What replaces a retired bracket form depends on where it sits, because the
/// sash spellings are not interchangeable: `@a` is a splat, legal as a for-in
/// source or an array-literal element, `$(join a)` is a scalar, and
/// `$(keys m)` is a splat that cannot be joined at all (SB5025).
///
/// Bash's `"${a[@]}"` and the unquoted `${a[@]}` / `${a[*]}` make one word per
/// element; only a quoted `"${a[*]}"` is one joined word. In a list — a for-in
/// source, an array literal, a command's arguments — a form that is a whole
/// word converts to the splat. Spliced into a larger word (`"x ${a[@]}"`,
/// `x${a[@]}y`) it joins the surrounding text to the first and last elements,
/// which sash cannot express, so it stays unconverted behind a MANUAL: a join
/// there would silently change how many words the list holds.
fn convert_bracket_splat(
    node: Node,
    name: &str,
    kind: char,
    source: &[u8],
    patches: &mut Vec<Patch>,
    prefix_lines: &mut Vec<(usize, String)>,
    collections: &Names,
) {
    let spelling = own_text(node, source);
    let line = hint_line(node);
    // A form that is a whole quoted string carries its quotes into the
    // rewrite — `"@a"` is rejected (SB5026) and `"$(join a)"` would be
    // redundant. A form spliced into a larger string (`"pre${a[@]}"`, or
    // `" ${a[@]}"`, whose blank the grammar folds into the expansion) is not,
    // and only the expansion itself is replaced.
    let quoted = node.parent().filter(|p| p.kind() == "string");
    let target = match quoted {
        Some(p) if p.child_count() == 3 && own_start(node) == p.start_byte() + 1 => p,
        _ => node,
    };

    if kind == '!' {
        if for_in_header_loop(node).is_none() {
            prefix_lines.push((
                line,
                format!(
                    "# MANUAL: `${{!{name}[@]}}` outside a for-in header — `$(keys {name})` is a \
                 splat and cannot be joined or passed as an argument (SB5025). Iterate it, \
                 or build the string you need in the loop"
                ),
            ));
            return;
        }
        if collections.maps.contains(name) {
            patches.push(Patch::replace_node(target, format!("$(keys {name})"), None));
        } else {
            // An indexed array's "keys" are its indices 0..len-1, and sash has
            // no index-range sugar. Guessing a C-style loop would change the
            // program's shape, so say what the author has to write.
            prefix_lines.push((
                line,
                format!(
                    "# MANUAL: `${{!{name}[@]}}` on an indexed array yields the indices 0..len-1; \
                 sash has no index-range sugar. Use `for (( i = 0; i < $(len {name}); i++ ))`, \
                 or iterate the values with `for v in @{name}`"
                ),
            ));
        }
        return;
    }

    let join = format!("$(join {name})");
    // `"${a[*]}"` is one joined word wherever it sits; in a for-in header the
    // loop runs once.
    if kind == '*' && quoted.is_some() {
        patches.push(Patch::replace_node(target, join, None));
        return;
    }
    let (word, list) = splat_word_context(target, source);
    let whole = word.id() == target.id();
    match list {
        // `echo` joins its arguments anyway, and rejects a splat (SB5030).
        SplatList::Command(c) if c == "echo" => {
            patches.push(Patch::replace_node(target, join, None));
        }
        // `:` discards its arguments, so any legal spelling will do.
        SplatList::Command(c) if c == ":" => {
            let rewrite = if whole { format!("@{name}") } else { join };
            patches.push(Patch::replace_node(target, rewrite, None));
        }
        // A command splat needs an explicit empty case (SB5032).
        SplatList::Command(_) if whole => prefix_lines.push((
            line,
            format!(
                "# MANUAL: `{spelling}` as a command argument — an empty array would run the \
             command with zero arguments. Choose explicitly: `@{{{name}:~}}` passes zero arguments, \
             `@{{{name}:-}}` passes one empty argument, `@{{{name}:-WORD}}` passes one fallback \
             argument, and `@{{{name}:?WORD}}` aborts (SB5032). Use `$(join {name})` if one joined \
             argument was meant"
            ),
        )),
        // DD#69: a splat is a for-in header's sole source.
        SplatList::ForIn { sole: false } if whole => prefix_lines.push((
            line,
            format!(
                "# MANUAL: `{spelling}` beside other words in a for-in list — a sash splat \
             must be the header's sole source (DD#69). Build the list as an array first \
             (`array all=(… @{name} …)`) and iterate `@all`"
            ),
        )),
        SplatList::ForIn { sole: true } | SplatList::Array if whole => {
            // Like an unquoted `$@` (see `convert_function_args`): bash goes on
            // to split and glob each element, and the splat does neither.
            if quoted.is_none() {
                prefix_lines.push((
                    line,
                    format!(
                        "# CHECK: unquoted `{spelling}` — bash re-splits each element on IFS \
                     and expands any glob in it, `@{name}` passes the elements as they are. \
                     Equivalent unless an element contains whitespace or a glob character; \
                     `\"${{{name}[@]}}\"` was the exact form"
                    ),
                ));
            }
            patches.push(Patch::replace_node(target, format!("@{name}"), None));
        }
        SplatList::ForIn { .. } | SplatList::Array | SplatList::Command(_) => prefix_lines.push((
            line,
            format!(
                "# MANUAL: `{spelling}` inside a larger word — bash makes one word per element \
             there, joining the surrounding text to the first and last, and sash has no such \
             form. Rewrite as a loop over `@{name}`, or use `$(join {name})` if one joined word \
             was what you meant"
            ),
        )),
        SplatList::Other => patches.push(Patch::replace_node(target, join, None)),
    }
}

/// The list a retired bracket form's word belongs to, if any.
enum SplatList {
    /// A for-in (or `select`) word list; `sole` when the word is its only
    /// element.
    ForIn { sole: bool },
    /// An array literal's elements. A `[key]=value` entry is not one: its
    /// value is a single word, like an assignment's right-hand side.
    Array,
    /// The arguments of the named command.
    Command(String),
    /// A slot that takes one word: an assignment, a test operand, a
    /// here-string, a redirect target, a `case` subject.
    Other,
}

/// The word `target` is part of — climbing out through quotes and
/// concatenation — and the list that word is an element of.
fn splat_word_context<'tree>(target: Node<'tree>, source: &[u8]) -> (Node<'tree>, SplatList) {
    let mut word = target;
    while let Some(p) = word
        .parent()
        .filter(|p| matches!(p.kind(), "string" | "concatenation"))
    {
        word = p;
    }
    let Some(parent) = word.parent() else {
        return (word, SplatList::Other);
    };
    let list = match parent.kind() {
        "for_statement" => {
            let mut cursor = parent.walk();
            let sole = parent.children_by_field_name("value", &mut cursor).count() == 1;
            SplatList::ForIn { sole }
        }
        "array" => {
            let prefix = &source[word.start_byte()..own_start(target).max(word.start_byte())];
            if prefix.starts_with(b"[") && prefix.windows(2).any(|w| w == b"]=") {
                SplatList::Other
            } else {
                SplatList::Array
            }
        }
        "command" => {
            argument_command_name(word, source).map_or(SplatList::Other, SplatList::Command)
        }
        _ => SplatList::Other,
    };
    (word, list)
}

/// DD#80: `${a[K]}` takes a **direct** key — an integer literal, `$var`, an
/// expansion, a quoted string, or (maps only) a clean-identifier bareword.
/// Bash evaluates every subscript arithmetically instead, so the idioms it
/// accepts convert to sash that does not compile: `${a[i]}` is SB4030 (bare
/// string in arithmetic) and `${a[i+1]}` / `${a[a[0]]}` are SB4041 (ambiguous
/// braced index).
///
/// Returns the rewritten `${…}` text, or `None` to leave the expansion alone.
///
/// `inner` is the text between `${` and `}`. The subscript must be the whole
/// rest of it, its `[` closing at the final `]`: an unparsed span can run on
/// through a second expansion (`${a[b[i]]} ${a[b[j]]}` is one ERROR node), and
/// an operator can end in `]` (`${a[0]%]}`).
fn subscript_expansion(inner: &str, collections: &Names, in_function: bool) -> Option<String> {
    let open = inner.find('[')?;
    if matching_close(inner, open) != Some(inner.len() - 1) {
        return None;
    }
    let name = &inner[..open];
    if name.is_empty() || !is_clean_ident(name) {
        return None;
    }
    let key = &inner[open + 1..inner.len() - 1];
    let rewritten = subscript_key(
        key,
        collections.maps.contains(name),
        collections,
        in_function,
    )?;
    Some(format!("${{{}[{}]}}", name, rewritten))
}

/// The key half of [`subscript_expansion`]. `None` means "already direct,
/// leave it".
fn subscript_key(
    key: &str,
    is_map: bool,
    collections: &Names,
    in_function: bool,
) -> Option<String> {
    // A map key is the string bash used: bash does not evaluate it
    // arithmetically, so a bareword or an expression there is not a read.
    if is_map {
        return None;
    }
    // Already direct: one expansion, a quoted literal, or a splat. An integer
    // literal is direct too, and is by far the common case.
    if key.is_empty()
        || is_single_expansion(key)
        || key.starts_with('"')
        || key.starts_with('\'')
        || key == "@"
        || key == "*"
        || is_int_literal(key)
    {
        return None;
    }
    // On an array a bareword is a variable read in bash, so it has to become
    // one here.
    if is_clean_ident(key) {
        return Some(format!("${}", key));
    }
    // Anything else is an expression and gets explicit arithmetic. Per DD#66
    // the arithmetic form is the safe default for an ambiguous name, since an
    // int-indexed array is what bash meant. A nested cell `b[…]` is one too:
    // as an expansion, `${b[0]}` of a string array would be a string index
    // (SB4030), so it takes its disposition in arithmetic like any other read:
    // `${a[$(( ${b[0]:?b is not an integer} ))]}`.
    Some(format!(
        "$(( {} ))",
        arith_text_dispositions(key, collections, in_function)
    ))
}

/// `${var@X}` — the parameter-transformation form, which sash does not have.
/// `@` also appears as a splat subscript (`${a[@]}`, `${a[@]:1}`), which is a
/// different construct entirely and must not draw the MANUAL note.
fn is_param_transform(inner: &str) -> bool {
    let Some((base, op)) = inner.rsplit_once('@') else {
        return false;
    };
    if op.len() != 1 || !op.starts_with(|c: char| c.is_ascii_alphabetic()) {
        return false;
    }
    let base = base.split_once('[').map_or(base, |(name, _)| name);
    is_clean_ident(base)
}

/// A bash/sash identifier: leading letter or `_`, then alphanumerics or `_`.
fn is_clean_ident(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// A decimal integer literal, optionally signed.
fn is_int_literal(s: &str) -> bool {
    let digits = s.strip_prefix('-').unwrap_or(s);
    !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit())
}

/// If a variable_assignment has an arithmetic_expansion whose inner expression
/// contains an assignment (e.g. `y=$((x=10))`), extract the side-effect as a
/// separate `(( x=10 ))` statement on the preceding line and leave the variable
/// assigned to the result.
/// bash's `${#…}` sugar collapses four different questions into one
/// spelling family, and the old converter collapsed them further by stripping
/// the subscript — so `${#a}` (bash: 1) and `${#a[@]}` (bash: 3) both became
/// `$(len a)`. After DD#75 split `len` from `strlen`, each row is expressible:
///
/// | bash             | meaning                  | sash                |
/// |------------------|--------------------------|---------------------|
/// | `${#s}`          | byte length of a scalar  | `$(strlen $s)`      |
/// | `${#a}`          | byte length of element 0 | `$(strlen ${a[0]})` |
/// | `${#a[@]}`/`[*]` | element count            | `$(len a)`          |
/// | `${#a[i]}`       | byte length of element i | `$(strlen ${a[i]})` |
///
/// The subscript decides every row but the bare one, which depends on whether
/// the name is a collection — hence `collections`. A wrong guess there cannot
/// pass silently: `$a` on a collection is SB5064 and `s[0]` on a scalar is
/// SB5068, both naming the fix.
///
/// `None` leaves the expansion alone: `${##…}` is a prefix strip, not a
/// length, and a non-identifier base is some other form entirely.
fn length_expansion(rest: &str, collections: &Names, arith: bool) -> Option<String> {
    let (base, subscript) = length_operand(rest)?;
    // In arithmetic the DD#58 sexpr is the only spelling that parses: a
    // command substitution is not an arithmetic operand (SB4020).
    let (open, close) = if arith { ("(", ")") } else { ("$(", ")") };
    Some(match subscript {
        Some("@") | Some("*") => format!("{}len {}{}", open, base, close),
        Some(index) => format!("{}strlen ${{{}[{}]}}{}", open, base, index, close),
        None if collections.all.contains(base) => {
            format!("{}strlen ${{{}[0]}}{}", open, base, close)
        }
        None => format!("{}strlen ${}{}", open, base, close),
    })
}

/// The base name and optional subscript of a `${#…}` length form, given the
/// text after the `#`. `None` is the same verdict [`length_expansion`]
/// gives, which [`is_int_expansion`] relies on.
fn length_operand(rest: &str) -> Option<(&str, Option<&str>)> {
    if rest.is_empty() || rest.starts_with('#') {
        return None;
    }
    let (base, subscript) = match rest.split_once('[') {
        Some((b, sub)) => (b, Some(sub.strip_suffix(']')?)),
        None => (rest, None),
    };
    if base.is_empty() || !base.chars().all(|c| c.is_alphanumeric() || c == '_') {
        return None;
    }
    Some((base, subscript))
}

/// What the pre-pass learned about names, threaded through the rewrite walk.
pub(crate) struct Names {
    source_patches: Vec<Patch>,
    /// Every name used as a collection anywhere in the script.
    all: HashSet<String>,
    /// The subset declared `declare -A` / `local -A`, i.e. maps. A map
    /// subscript is a key, not an arithmetic index (DD#80).
    maps: HashSet<String>,
    /// Each collection declaration, by its start byte: the keyword it
    /// converts with, or `None` when its scope already declared every name it
    /// lists — see [`CollectionPass::finish`].
    declarations: HashMap<usize, Option<&'static str>>,
    declaration_hoists: HashMap<usize, usize>,
    /// Names declared `declare -i` / `local -i` / `typeset -i`, which convert
    /// to sash `int`. Arithmetic on these needs no disposition — see
    /// [`arith_disposition`].
    ints: HashSet<String>,
    /// Every name the converted script may hold as a sash `int` — a
    /// superset of `ints`. See [`collect_int_typed`].
    int_typed: HashSet<String>,
    /// Every function the script defines, which an environment prefix cannot
    /// reach through `/usr/bin/env` (DD#53).
    functions: HashSet<String>,
}

/// How a construct introduces a collection, which decides where its DD#97
/// keyword goes.
enum Introduction {
    /// `a=(x y z)` takes the keyword inline, at this byte.
    Inline(usize),
    /// `a[0]=x`, `a+=(x)`, `mapfile -t a` and `read -a a` cannot carry it —
    /// an append has no previous value to extend in a declaration (SB4065) —
    /// so `array a` goes in front of a statement (see [`Write`]): on a line
    /// of its own before `row`, indented like it, when nothing precedes the
    /// statement there…
    Line { row: usize, indent: String },
    /// …and otherwise as a statement of its own, inserted at this byte.
    Statement(usize),
    /// `declare -a a` and `local a=(x y)` are declarations already:
    /// [`convert_declaration`] writes the keyword, unless the declaration
    /// starting at `at` repeats one.
    Declaration {
        at: usize,
        keyword: &'static str,
        before: Option<usize>,
    },
}

/// What a write that cannot carry the keyword does to the array, which
/// decides how far in front of it the keyword goes.
#[derive(Clone, Copy)]
enum Write {
    /// `a[0]=x` and `a+=(x)` keep what the array already holds, so the
    /// keyword goes once, before the outermost statement in the scope. One
    /// inside a loop, a list or a conditional would empty the array on every
    /// pass, or split the list.
    Accumulate,
    /// `mapfile -t a` and `read -a a` replace it in bash, but an ordinary
    /// sash fill appends (DD#131). The keyword stays with the statement, so
    /// the declaration resets the array each time the fill runs — except
    /// out of a condition, which takes no declaration (SB4025).
    Fill,
}

/// What a construct does to the collection it names, which decides whether
/// it can introduce one — see [`CollectionPass::carry`].
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// `a=(x y z)` replaces the whole value.
    Replace,
    /// `a[0]=x` writes one element.
    Element,
    /// `a+=(x)` extends the value.
    Append,
    /// `mapfile -t a` and `read -a a`, which replace the value in bash.
    Fill,
    /// `declare -a a`, or with `valued`, `declare -a a=(x)` and
    /// `local a=(x)`.
    Declare { valued: bool },
}

/// One construct that writes or declares `name`.
struct Mention {
    name: String,
    kind: Kind,
    /// The scope the construct sits in.
    lexical: usize,
    /// The scope its keyword would land in — `lexical`, unless a one-line
    /// function passes it out (see [`CollectionPass::place`]) — and how.
    scope: usize,
    how: Introduction,
    /// The construct's first byte, where an append's keyword goes when it
    /// has to carry it inline after all (see [`Carry::Rejected`]).
    start: usize,
}

impl Mention {
    /// Whether it replaces the whole value: the only write a keyword can
    /// introduce after a function may already have stored to the name.
    fn replaces(&self) -> bool {
        matches!(self.kind, Kind::Replace | Kind::Declare { valued: true })
    }
}

/// Whether a mention carries its name's keyword.
#[derive(Clone, Copy, PartialEq)]
enum Carry {
    /// It writes the name bare.
    No,
    /// It is introduced as [`Mention::how`] says.
    Yes,
    /// `array a+=(x)`, which sash rejects (SB4065): the honest conversion
    /// of an append where `array a` in front of it would change what the
    /// program computes.
    Rejected,
}

/// A DD#86 scope: the main program (always index 0), a function body or a
/// capture.
struct Scope<'t> {
    parent: usize,
    /// A function sees globals but not its caller's locals; a capture also
    /// sees the live bindings around it (DD#86 rule 1).
    function: bool,
    /// The program, function definition or command substitution.
    node: Node<'t>,
    /// The id of the node whose children are the scope's statements.
    container: usize,
}

/// The pre-pass state: what names are collections, and which constructs need
/// a DD#97 keyword introduced.
struct CollectionPass<'t> {
    scopes: Vec<Scope<'t>>,
    /// The scopes enclosing the node being walked, innermost last.
    open: Vec<usize>,
    mentions: Vec<Mention>,
    /// See [`Names::maps`].
    maps: HashSet<String>,
}

impl<'t> CollectionPass<'t> {
    fn new(root: Node<'t>) -> Self {
        CollectionPass {
            scopes: vec![Scope {
                parent: 0,
                function: false,
                node: root,
                container: root.id(),
            }],
            open: vec![0],
            mentions: Vec::new(),
            maps: HashSet::new(),
        }
    }

    /// DD#97: a collection is introduced by the `array`/`map` keyword, but
    /// bash declares implicitly — `a=(x y z)`, `a[0]=x`, `mapfile -t a` and
    /// `read -a a` all create an array with no declaration to convert. Left
    /// alone they convert to a program that does not compile: SB5055 for the
    /// literal, SB5068 for the subscript.
    ///
    /// The keyword is owed once per DD#86 scope, so this records each
    /// construct that writes or declares a collection, with the scope it
    /// sits in and where its keyword would go, and [`finish`](Self::finish)
    /// decides which carry one. Pre-order recursion is source order, which
    /// is what "first" means there.
    fn walk(&mut self, node: Node<'t>, source: &[u8]) {
        let opens = matches!(node.kind(), "function_definition" | "command_substitution");
        if opens {
            let function = node.kind() == "function_definition";
            let container = match function {
                true => node.child_by_field_name("body").unwrap_or(node),
                false => node,
            };
            self.scopes.push(Scope {
                parent: self.current(),
                function,
                node,
                container: container.id(),
            });
            self.open.push(self.scopes.len() - 1);
        }
        match node.kind() {
            "variable_assignment" => self.assignment(node, source),
            "declaration_command" => self.declaration(node, source),
            "command" => self.command(node, source),
            _ => {}
        }
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            self.walk(child, source);
        }
        if opens {
            self.open.pop();
        }
    }

    fn current(&self) -> usize {
        *self.open.last().expect("the main scope never closes")
    }

    fn mention(&mut self, name: String, kind: Kind, start: usize, place: (usize, Introduction)) {
        let (scope, how) = place;
        self.mentions.push(Mention {
            name,
            kind,
            lexical: self.current(),
            scope,
            how,
            start,
        });
    }

    /// Where the keyword for `node`, a write that cannot carry it, would go:
    /// see [`Write`] for which statement it goes in front of.
    ///
    /// A function that opens on that statement's row passes it out to the
    /// enclosing scope, in front of the definition, which makes the name a
    /// global: a one-line `f() { a[0]=x; }` has always converted that way,
    /// its keyword line landing in front of the whole row, and a multi-line
    /// function's stays in its body (see
    /// `notes/tasks/q-converter-implicit-function-globals.md`). A capture
    /// keeps its own — bash ran it in a subshell.
    fn place(&self, node: Node<'t>, write: Write, source: &[u8]) -> (usize, Introduction) {
        let (mut node, mut scope, mut write) = (node, self.current(), write);
        loop {
            let anchor = self.anchor(node, scope, write);
            let at = anchor.start_byte();
            let start = anchor.start_position();
            let indent = &source[at - start.column..at];
            if indent.iter().all(|b| matches!(b, b' ' | b'\t')) {
                let indent = String::from_utf8_lossy(indent).into_owned();
                let how = Introduction::Line {
                    row: start.row,
                    indent,
                };
                return (scope, how);
            }
            let enclosing = &self.scopes[scope];
            if !enclosing.function || enclosing.node.start_position().row != start.row {
                return (scope, Introduction::Statement(at));
            }
            (node, scope, write) = (enclosing.node, enclosing.parent, Write::Accumulate);
        }
    }

    /// The statement in `scope` that `node`'s keyword goes in front of. An
    /// accumulating write climbs to the scope's own statement; a fill climbs
    /// only out of the statement it is part of (a redirect, a list, a
    /// pipeline, a negation) and out of an `if`, `elif`, `while` or `until`
    /// condition, which cannot hold a declaration (SB4025). An `elif`
    /// condition's goes in front of the whole `if`.
    fn anchor(&self, node: Node<'t>, scope: usize, write: Write) -> Node<'t> {
        let container = self.scopes[scope].container;
        let mut anchor = node;
        while let Some(parent) = anchor.parent() {
            if parent.id() == container {
                break;
            }
            anchor = match (write, parent.kind()) {
                (Write::Accumulate, _) => parent,
                (Write::Fill, "redirected_statement" | "list" | "pipeline" | "negated_command") => {
                    parent
                }
                (Write::Fill, "if_statement" | "while_statement")
                    if in_condition(parent, anchor) =>
                {
                    parent
                }
                (Write::Fill, "elif_clause") if in_condition(parent, anchor) => {
                    match parent.parent() {
                        Some(statement) => statement,
                        None => break,
                    }
                }
                (Write::Fill, _) => break,
            };
        }
        anchor
    }

    /// `a=(x y z)` takes the keyword inline; `a[0]=x` and `a+=(x)` need their
    /// own statement.
    fn assignment(&mut self, node: Node<'t>, source: &[u8]) {
        let mut cursor = node.walk();
        let children: Vec<Node> = node.children(&mut cursor).collect();
        let Some(target) = children.first() else {
            return;
        };
        let start = node.start_byte();
        if target.kind() == "subscript" {
            if let Some(name) = child_variable_name(*target, source) {
                let place = self.place(node, Write::Accumulate, source);
                self.mention(name, Kind::Element, start, place);
            }
            return;
        }
        if target.kind() != "variable_name" || !assigns_array(node) {
            return;
        }
        let name = node_text(*target, source).to_string();
        if children.iter().any(|c| c.kind() == "+=") {
            let place = self.place(node, Write::Accumulate, source);
            self.mention(name, Kind::Append, start, place);
        } else {
            // A zero-width insert, so patches on words *inside* the literal
            // (tilde expansion, say) still apply.
            let place = (self.current(), Introduction::Inline(start));
            self.mention(name, Kind::Replace, start, place);
        }
    }

    /// `declare -a`/`-A` (combined flags like `-ra` included), `local
    /// a=(x y)`, and the `declare -a a=(x y)` form that nests the name in an
    /// assignment.
    fn declaration(&mut self, node: Node<'t>, source: &[u8]) {
        let Some(keyword) = declared_collection(node, source) else {
            return;
        };
        let at = node.start_byte();
        let mut cursor = node.walk();
        let children: Vec<Node> = node.children(&mut cursor).collect();
        let before = if children.iter().any(|c| c.kind() == "variable_assignment") {
            None
        } else {
            self.outermost_loop(node)
                .map(|outer| self.anchor(outer, self.current(), Write::Fill).start_byte())
        };
        for child in children {
            let (name, valued) = match child.kind() {
                "variable_name" => (Some(node_text(child, source).to_string()), false),
                "variable_assignment" => (child_variable_name(child, source), assigns_array(child)),
                _ => (None, false),
            };
            if let Some(name) = name {
                if keyword == "map" {
                    self.maps.insert(name.clone());
                }
                let place = (
                    self.current(),
                    Introduction::Declaration {
                        at,
                        keyword,
                        before,
                    },
                );
                self.mention(name, Kind::Declare { valued }, at, place);
            }
        }
    }

    fn outermost_loop(&self, mut node: Node<'t>) -> Option<Node<'t>> {
        let container = self.scopes[self.current()].container;
        let mut outer = None;
        while let Some(parent) = node.parent() {
            if parent.id() == container {
                break;
            }
            if matches!(
                parent.kind(),
                "for_statement" | "c_style_for_statement" | "while_statement" | "until_statement"
            ) {
                outer = Some(parent);
            }
            node = parent;
        }
        outer
    }

    /// `mapfile`/`readarray` fill an array, and so does `read -a`.
    fn command(&mut self, node: Node<'t>, source: &[u8]) {
        let mut cursor = node.walk();
        let children: Vec<Node> = node.children(&mut cursor).collect();
        let Some(name_node) = children.iter().find(|c| c.kind() == "command_name") else {
            return;
        };
        let words: Vec<&Node> = children.iter().filter(|c| c.kind() == "word").collect();
        let has_a_flag = words.iter().any(|w| {
            let t = node_text(**w, source);
            t.starts_with('-') && t.contains('a')
        });
        let fills_array = match node_text(*name_node, source) {
            "mapfile" | "readarray" => true,
            "read" => has_a_flag,
            _ => return,
        };
        if !fills_array {
            return;
        }
        for word in words {
            let t = node_text(*word, source).to_string();
            if !t.starts_with('-') && t.chars().all(|c| c.is_alphanumeric() || c == '_') {
                let place = self.place(node, Write::Fill, source);
                self.mention(t, Kind::Fill, node.start_byte(), place);
            }
        }
    }

    /// Place the keywords [`carry`](Self::carry) chooses, in source order.
    /// A declaration keeps its own, except that a second in one scope is
    /// SB5049, so it converts as an assignment. One that only an enclosing
    /// scope made keeps its keyword: that was a bash `local` shadowing the
    /// name, which sash rejects (SB5049) rather than letting it write the
    /// outer variable.
    fn finish(self, patches: &mut Vec<Patch>, prefix_lines: &mut Vec<(usize, String)>) -> Names {
        let carry = self.carry();
        let mut declared: Vec<HashSet<&str>> = vec![HashSet::new(); self.scopes.len()];
        let mut declarations = HashMap::new();
        let mut declaration_hoists = HashMap::new();
        // `b=(x) && a+=(y)` can want both inserts at one byte; `array a; `
        // has to come first, and patches at one byte keep their push order.
        let mut statements = Vec::new();
        let mut keywords = Vec::new();
        for (m, carry) in self.mentions.iter().zip(carry) {
            let name = m.name.as_str();
            match (&m.how, carry) {
                (
                    Introduction::Declaration {
                        at,
                        keyword,
                        before,
                    },
                    _,
                ) => {
                    let fresh = declared[m.scope].insert(name);
                    let entry = declarations.entry(*at).or_insert(None);
                    if fresh {
                        *entry = Some(*keyword);
                    }
                    if let Some(before) = before {
                        declaration_hoists.insert(*at, *before);
                    }
                }
                (_, Carry::No) => {}
                (_, Carry::Rejected) => {
                    declared[m.lexical].insert(name);
                    keywords.push(Patch::insert_at(m.start, "array "));
                }
                (Introduction::Inline(at), Carry::Yes) => {
                    declared[m.scope].insert(name);
                    keywords.push(Patch::insert_at(*at, "array "));
                }
                (Introduction::Line { row, indent }, Carry::Yes) => {
                    declared[m.scope].insert(name);
                    prefix_lines.push((*row, format!("{indent}array {name}")));
                }
                (Introduction::Statement(at), Carry::Yes) => {
                    declared[m.scope].insert(name);
                    statements.push(Patch::insert_at(*at, &format!("array {name}; ")));
                }
            }
        }
        patches.extend(statements);
        patches.extend(keywords);
        Names {
            source_patches: Vec::new(),
            all: self.mentions.iter().map(|m| m.name.clone()).collect(),
            maps: self.maps,
            declarations,
            declaration_hoists,
            ints: HashSet::new(),
            int_typed: HashSet::new(),
            functions: HashSet::new(),
        }
    }

    /// Which mentions introduce their name, by index. bash makes an array
    /// global unless a function declares it `local`, and runs a capture in
    /// a subshell; a sash keyword makes it local to the scope it sits in,
    /// and a capture shares its enclosing bindings, writes included
    /// (DD#86). No one placement serves every script, so each name is
    /// decided over all its mentions — wherever they sit, as sash resolves
    /// them — and where no placement keeps what the program computes, the
    /// conversion is left to fail loudly:
    ///
    /// 1. A name only captures write is each one's own, as bash's subshell
    ///    copy was: every capture that does not inherit it introduces it at
    ///    its first mention.
    /// 2. When the main program's first mention replaces the whole value,
    ///    it introduces the global and functions write it bare — but not
    ///    beside a fill or a capture write, which would then quietly append
    ///    (DD#131) or persist (DD#86 rule 8) where bash's did not.
    /// 3. Otherwise the first mention carries it, as it always has. For an
    ///    append that means `array a` in front of it, which is right only
    ///    for a global with no fill or capture write beside it: in a
    ///    multi-line function it would empty the array on every call, where
    ///    bash's accumulates. Anywhere else the append carries it inline,
    ///    and is rejected (SB4065).
    /// 4. A function or capture whose first mention replaces a name it
    ///    cannot see from outside introduces its own, as `local` would.
    ///
    /// A keyword the compiler then finds shadowing a binding — a function's
    /// on a global, a capture's on an inherited name — is SB5049, loud too.
    fn carry(&self) -> Vec<Carry> {
        let mut names: HashMap<&str, Vec<usize>> = HashMap::new();
        for (i, m) in self.mentions.iter().enumerate() {
            names.entry(m.name.as_str()).or_default().push(i);
        }
        let mut carry = vec![Carry::No; self.mentions.len()];
        for ids in names.values() {
            self.carry_name(ids, &mut carry);
        }
        carry
    }

    /// [`carry`](Self::carry) for the mentions of one name, `ids`, which
    /// are in source order.
    fn carry_name(&self, ids: &[usize], carry: &mut [Carry]) {
        let at = |i: usize| &self.mentions[i];
        let mentioned: HashSet<usize> = ids.iter().map(|&i| at(i).lexical).collect();
        let mut seen = HashSet::new();
        let firsts: Vec<usize> = ids
            .iter()
            .copied()
            .filter(|&i| seen.insert(at(i).lexical))
            .collect();
        let captured = ids
            .iter()
            .filter(|&&i| self.captured(at(i).lexical))
            .count();
        if captured == ids.len() {
            for i in firsts {
                if !self.inherits(at(i).lexical, &mentioned) {
                    carry[i] = Carry::Yes;
                }
            }
            return;
        }
        let filled = ids.iter().any(|&i| at(i).kind == Kind::Fill);
        let captured = captured > 0;
        let main = ids.iter().copied().find(|&i| at(i).lexical == 0);
        if let Some(i) = main.filter(|&i| at(i).replaces() && !filled && !captured) {
            carry[i] = Carry::Yes;
            return;
        }
        let first = ids[0];
        carry[first] = match at(first).kind {
            Kind::Append if at(first).scope != 0 || filled || captured => Carry::Rejected,
            _ => Carry::Yes,
        };
        let global = main.is_some() || (carry[first] == Carry::Yes && at(first).scope == 0);
        for &i in &firsts[1..] {
            if at(i).kind == Kind::Replace && !global && !self.inherits(at(i).lexical, &mentioned) {
                carry[i] = Carry::Yes;
            }
        }
    }

    /// Whether `scope`, a capture, inherits the name from a scope around it
    /// that `mentioned` says binds it — through any captures between, but
    /// not past a function, which sees globals only (DD#86 rule 1).
    fn inherits(&self, mut scope: usize, mentioned: &HashSet<usize>) -> bool {
        while scope != 0 && !self.scopes[scope].function {
            scope = self.scopes[scope].parent;
            if mentioned.contains(&scope) {
                return true;
            }
        }
        false
    }

    /// Whether `scope` runs inside a capture — in bash, a subshell.
    fn captured(&self, mut scope: usize) -> bool {
        while scope != 0 {
            if !self.scopes[scope].function {
                return true;
            }
            scope = self.scopes[scope].parent;
        }
        false
    }
}

/// Whether `child` sits in the condition of `parent`, an `if`, `elif`,
/// `while` or `until`: everything before its `then` or its `do` body.
fn in_condition(parent: Node, child: Node) -> bool {
    let mut cursor = parent.walk();
    let body = parent
        .children(&mut cursor)
        .find(|c| matches!(c.kind(), "then" | "do_group"));
    body.is_some_and(|b| child.start_byte() < b.start_byte())
}

/// The collection keyword a bash declaration converts with, if it declares a
/// collection: `-A` makes a map and `-a` an array, and so does an array value
/// with neither — bash's `local a=(x y)` creates exactly the array `local -a`
/// would. `export` declares nothing here: it converts to a MANUAL note
/// (DD#53).
fn declared_collection(node: Node, source: &[u8]) -> Option<&'static str> {
    let mut cursor = node.walk();
    let children: Vec<Node> = node.children(&mut cursor).collect();
    if children
        .first()
        .is_some_and(|keyword| node_text(*keyword, source) == "export")
    {
        return None;
    }
    let flags: String = children
        .iter()
        .filter(|c| c.kind() == "word")
        .map(|c| node_text(*c, source))
        .filter(|t| t.starts_with('-'))
        .collect();
    if flags.contains('A') {
        Some("map")
    } else if flags.contains('a') || children.iter().any(|c| assigns_array(*c)) {
        Some("array")
    } else {
        None
    }
}

/// Whether `node` is an assignment of an array literal, `a=(x)` or
/// `a+=(x)`.
fn assigns_array(node: Node) -> bool {
    let mut cursor = node.walk();
    node.kind() == "variable_assignment" && node.children(&mut cursor).any(|v| v.kind() == "array")
}

/// The `variable_name` a node holds directly, as an owned string — the cursor
/// a tree-sitter child search needs cannot outlive the borrow otherwise.
fn child_variable_name(node: Node, source: &[u8]) -> Option<String> {
    let mut cursor = node.walk();
    let found = node
        .children(&mut cursor)
        .find(|n| n.kind() == "variable_name")?;
    Some(node_text(found, source).to_string())
}

/// DD#31: *"Only postfix `x++` and `x--`. No prefix forms."* Bash has both,
/// so every prefix form the converter sees must go somewhere.
///
/// Rewrite where the rewrite is **sound**, annotate where it is not. The two
/// are distinguished by one question: is the expression's value used?
///
/// - Value discarded — a whole `(( ++i ))` statement, or the initializer or
///   update slot of a C-style `for` header. `++i` and `i++` differ only in
///   what they evaluate to, and nothing reads it, so `i++` is exact. DD#31
///   calls both "syntactic sugar for `x = x + 1`".
/// - Value used — `$(( ++i ))`, `(( y = ++i ))`, `for (( ; ++i < 3; ))`,
///   `if (( ++i ))`. Here `i++` would yield the value from *before* the
///   increment, so a rewrite would silently change the result. There is no
///   postfix spelling with the same meaning — and sash rejects mutation in a
///   read context outright — so the honest output is a `CHECK:` for a human.
fn convert_prefix_incdec(
    node: Node,
    source: &[u8],
    patches: &mut Vec<Patch>,
    prefix_lines: &mut Vec<(usize, String)>,
) {
    let Some(op) = node.child_by_field_name("operator") else {
        return;
    };
    let op_text = node_text(op, source);
    // `unary_expression` is also `-j` and `!j`; only ++/-- are in scope.
    if op_text != "++" && op_text != "--" {
        return;
    }
    let line = node.start_position().row;
    let Some(var) = prefix_incdec_operand(node, source) else {
        prefix_lines.push((
            line,
            format!(
                "# MANUAL: prefix `{}` on a non-scalar operand — sash has no prefix form (DD#31)",
                op_text
            ),
        ));
        return;
    };
    if prefix_incdec_value_discarded(node) {
        patches.push(Patch::replace_node(
            node,
            format!("{}{}", var, op_text),
            Some(node_text(node, source).to_string()),
        ));
    } else {
        let verb = if op_text == "++" {
            "increment"
        } else {
            "decrement"
        };
        prefix_lines.push((
            line,
            format!(
                "# CHECK: prefix `{}{}` yields the value AFTER the {}; sash has no prefix form (DD#31) \
                 and rejects mutation in a read context. Hoist it: `(( {}{} ))` on its own line, then use `{}`",
                op_text, var, verb, var, op_text, var
            ),
        ));
    }
}

/// The scalar a prefix `++`/`--` mutates.
///
/// The operand's CST kind depends on where the expression sits: inside a
/// `(( … ))` statement it is a `variable_name`, but in a C-style `for`
/// header tree-sitter-bash hands back a bare `word`. Accept either, and
/// only when the word is identifier-shaped — `++a[i]` yields a `subscript`
/// and has no scalar to name.
fn prefix_incdec_operand(node: Node, source: &[u8]) -> Option<String> {
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        match child.kind() {
            "variable_name" => return Some(node_text(child, source).to_string()),
            "word" => {
                let t = node_text(child, source);
                let mut bytes = t.bytes();
                let ok = bytes
                    .next()
                    .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
                    && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_');
                return ok.then(|| t.to_string());
            }
            _ => {}
        }
    }
    None
}

/// Whether a prefix `++`/`--` sits where nothing reads its value.
fn prefix_incdec_value_discarded(node: Node) -> bool {
    let Some(parent) = node.parent() else {
        return false;
    };
    let field = field_name_of(node, parent);
    match parent.kind() {
        // `for (( ++i; …; ++i ))` — but NOT the condition, which is read.
        "c_style_for_statement" => matches!(field, Some("initializer") | Some("update")),
        // A bare `(( … ))` statement, including a comma element of one. The
        // same node under `if`/`while` is that statement's `condition` field,
        // where the value IS read.
        "compound_statement" => {
            parent.child(0).is_some_and(|c| c.kind() == "((")
                && parent
                    .parent()
                    .is_none_or(|gp| field_name_of(parent, gp) != Some("condition"))
        }
        _ => false,
    }
}

/// The field name `child` occupies within `parent`, if any.
fn field_name_of<'a>(child: Node, parent: Node) -> Option<&'a str> {
    (0..parent.child_count())
        .find(|i| parent.child(*i) == Some(child))
        .and_then(|i| parent.field_name_for_child(i as u32))
}

fn convert_arith_side_effect(
    node: Node,
    source: &[u8],
    _patches: &mut Vec<Patch>,
    prefix_lines: &mut Vec<(usize, String)>,
) {
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.kind() == "arithmetic_expansion" {
            // Get the inner text between $(( and ))
            let full = node_text(child, source);
            if let Some(inner) = full.strip_prefix("$((").and_then(|s| s.strip_suffix("))")) {
                let inner = inner.trim();
                // Check if it contains an assignment (= but not == or != or <= or >=)
                if contains_arith_assignment(inner) {
                    let line = node.start_position().row;
                    prefix_lines.push((line, format!("(( {} ))", inner)));
                }
            }
        }
    }
}

/// Check if an arithmetic expression contains an assignment operator.
/// Must distinguish `=` from `==`, `!=`, `<=`, `>=`.
fn contains_arith_assignment(expr: &str) -> bool {
    let bytes = expr.as_bytes();
    for i in 0..bytes.len() {
        if bytes[i] == b'=' {
            // Check it's not ==, !=, <=, >=
            let prev = if i > 0 { bytes[i - 1] } else { 0 };
            let next = if i + 1 < bytes.len() { bytes[i + 1] } else { 0 };
            if next == b'=' {
                continue;
            } // ==
            if prev == b'!' || prev == b'<' || prev == b'>' || prev == b'=' {
                continue;
            } // !=, <=, >=, and the second byte of ==
              // Also skip +=, -=, *=, /=, %=, &=, |=, ^=, <<=, >>=
            if prev == b'+'
                || prev == b'-'
                || prev == b'*'
                || prev == b'/'
                || prev == b'%'
                || prev == b'&'
                || prev == b'|'
                || prev == b'^'
            {
                // These are compound assignments — still side effects, include them
                return true;
            }
            return true;
        }
    }
    false
}

// ── Attest injection ───────────────────────────────────────────

/// Scan for variable assignments from command substitution and inject attest hints.
/// Called after the main walk — examines assignment nodes.
fn inject_attest_hints(node: Node, source: &[u8], prefix_lines: &mut Vec<(usize, String)>) {
    // A command's prefix binds no variable to attest: it converts to an
    // `/usr/bin/env` entry or stays under a MANUAL note (DD#53).
    let prefix = node.parent().is_some_and(|p| p.kind() == "command");
    if node.kind() == "variable_assignment" && !prefix {
        let mut cursor = node.walk();
        let children: Vec<Node> = node.children(&mut cursor).collect();

        // Look for var=$(cmd) pattern
        let var_name = children
            .first()
            .filter(|c| c.kind() == "variable_name")
            .map(|c| node_text(*c, source));

        let has_cmdsub = children.iter().any(|c| {
            c.kind() == "command_substitution" || has_descendant_kind(*c, "command_substitution")
        });

        if let (Some(var), true) = (var_name, has_cmdsub) {
            // DD#121: an attest must follow its own binding, which only the
            // last binding of a list can have. The converter does not reorder
            // the list to manufacture that; it says what to change instead.
            let list = node
                .parent()
                .filter(|p| matches!(p.kind(), "variable_assignments" | "declaration_command"));
            let line = after_hint_line(list.unwrap_or(node));
            let later =
                std::iter::successors(node.next_named_sibling(), |n| n.next_named_sibling())
                    .any(|n| matches!(n.kind(), "variable_assignment" | "variable_name"));
            if let (Some(list), true) = (list, later) {
                prefix_lines.push((
                    hint_line(list),
                    format!(
                        "# MANUAL: `{var}=…` is not the last binding of its list, so no attest \
                         can follow it (DD#121) — end the list after it and attest `{var}` there"
                    ),
                ));
            }
            // Try to identify the command
            for child in &children {
                if let Some(cmd_name) = extract_command_name(*child, source) {
                    let args = extract_command_args(*child, source);
                    let arg_refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
                    if let Some(known) = known_externals::lookup_command(&cmd_name, &arg_refs) {
                        // Known external → real attest line
                        prefix_lines.push((
                            line,
                            format!(
                                "attest {} [[ ${} =~ {} ]]  # auto: {}",
                                var, var, known.pattern, known.description
                            ),
                        ));
                    } else {
                        // Unknown external → hint
                        prefix_lines.push((line, format!(
                            "# ATTEST: {} is assigned from '{}' — add a attest with appropriate pattern",
                            var, cmd_name
                        )));
                    }
                    return;
                }
            }
        }
    }

    // Check for read-family commands. The converted target is tainted
    // either way; only the attest *form* differs (DD#99: `readline` binds
    // a scalar, `read`/`mapfile` bind a collection).
    if node.kind() == "command" {
        if let Some(name_node) = node.child_by_field_name("name") {
            let name = node_text(name_node, source);
            if matches!(name, "read" | "mapfile" | "readarray") {
                push_read_attest_hints(node, name_node, source, prefix_lines);
            }
        }
    }

    // Recurse
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        inject_attest_hints(child, source, prefix_lines);
    }
}

/// A collection target needs `attest x in NAME [[ … ]]`; a scalar needs
/// `attest NAME [[ … ]]`. Naming the wrong one would send the reader at a
/// diagnostic they cannot satisfy.
fn push_read_attest_hints(
    node: Node,
    name_node: Node,
    source: &[u8],
    prefix_lines: &mut Vec<(usize, String)>,
) {
    let line = after_hint_line(node);
    let cmd = node_text(name_node, source);
    let (flags, names, _) = read_args(node, name_node, source);
    let collection = cmd != "read" || flags.iter().any(|f| f.contains('a'));
    let form = if collection {
        "attest x in {} [[ … ]]"
    } else {
        "attest {} [[ … ]]"
    };
    for target in names {
        prefix_lines.push((
            line,
            format!(
                "# ATTEST: {} is read from input — add `{}`",
                target,
                form.replace("{}", &target)
            ),
        ));
    }
}

// ── DD#69 addendum / DD#23: `true` and `false` are externalized ───────────
//
// They resolve to `/usr/bin/true` / `/usr/bin/false`, not to inline
// non-forking builtins, and that changes two things a bash author will not
// expect. Which one matters depends entirely on whether the status is
// consumed, so the hint says one thing or the other rather than both:
//
//   - status DISCARDED — a bare `false` **aborts the program** (DD#55),
//     where bash merely sets `$?`. This is a semantic change and the more
//     serious of the two.
//   - status CONSUMED (a condition, a `&&`/`||` list, a negation) — the
//     meaning is bash's, but each evaluation now forks and execs. Measured
//     at ~0.55 ms per iteration, so a `while true` busy-loop that was free
//     in bash is not free here.
fn add_true_false_hint(
    node: Node,
    name: &str,
    line: usize,
    prefix_lines: &mut Vec<(usize, String)>,
) {
    // Only `false` can abort, and only where nothing reads its status. A bare
    // `true` is still a no-op — it just costs a fork now — so it takes the
    // second message, not a warning about a program exit that cannot happen.
    let msg = if name == "false" && !status_is_consumed(node) {
        "# CHECK: sash runs `false` as /usr/bin/false (externalized, DD#23) and \
         nothing reads its status here — so this ABORTS the program (DD#55), \
         where bash only sets `$?`. For an internal always-fail use `! :` or a \
         function that returns 1"
            .to_string()
    } else {
        format!(
            "# CHECK: sash runs `{name}` as /usr/bin/{name} (externalized, \
             DD#23), so the status matches bash but each evaluation forks and \
             execs — a `while true` loop is no longer free"
        )
    };
    prefix_lines.push((line, msg));
}

/// Does something read this command's exit status?
///
/// Walks out through the wrappers that consume a status. Anything else means
/// the status is discarded, which for `false` is the abort case.
fn status_is_consumed(node: Node) -> bool {
    let mut child = node;
    let mut current = node.parent();
    while let Some(p) = current {
        match p.kind() {
            "negated_command" => return true,
            "list" if p.named_child(0) == Some(child) => return true,
            "command_substitution" => {
                let mut cursor = p.walk();
                let direct_producer = matches!(
                    child.kind(),
                    "command" | "pipeline" | "redirected_statement" | "file_redirect"
                ) && p
                    .named_children(&mut cursor)
                    .filter(|c| c.kind() != "comment")
                    .count()
                    == 1;
                return p.parent().is_some_and(|assignment| {
                    direct_producer
                        && assignment.kind() == "variable_assignment"
                        && assignment.child_by_field_name("value") == Some(p)
                        && status_is_consumed(assignment)
                });
            }
            // Only the CONDITION of a loop/branch consumes it; a command in the
            // body is in discarded-status position like any other statement.
            "if_statement" | "while_statement" | "until_statement" => {
                let mut cursor = p.walk();
                return p
                    .children_by_field_name("condition", &mut cursor)
                    .filter(|c| c.is_named() && c.kind() != "comment")
                    .last()
                    .is_some_and(|c| contains_node(c, child));
            }
            "elif_clause" => {
                let mut cursor = p.walk();
                return p
                    .children(&mut cursor)
                    .take_while(|c| c.kind() != "then")
                    .filter(|c| c.is_named() && c.kind() != "comment")
                    .last()
                    .is_some_and(|c| contains_node(c, child));
            }
            "command"
            | "test_command"
            | "variable_assignment"
            | "function_definition"
            | "do_group"
            | "compound_statement"
            | "subshell"
            | "process_substitution" => {
                return false;
            }
            _ => {}
        }
        child = p;
        current = p.parent();
    }
    false
}

fn add_conditional_capture_hint(
    node: Node,
    source: &[u8],
    prefix_lines: &mut Vec<(usize, String)>,
) {
    let is_test = node.kind() == "test_command"
        || (node.kind() == "compound_statement" && node_text(node, source).starts_with("(("))
        || (node.kind() == "command"
            && node
                .child_by_field_name("name")
                .is_some_and(|name| node_text(name, source) == "test"));
    if is_test && status_is_consumed(node) && has_unhandled_capture(node, source) {
        prefix_lines.push((
            hint_line(node),
            "# CHECK: conditional test does not handle failures in capture operands; \
             an uncaught capture failure can abort in sash before the text is tested. \
             Review handling or legal explicit discard inside each capture; \
             neither reaches nested operand or called-body failures, and taint is independent"
                .into(),
        ));
    }
}

fn has_unhandled_capture(node: Node, source: &[u8]) -> bool {
    if node.kind() == "command_substitution" {
        return has_unhandled_command(node, source);
    }
    let mut cursor = node.walk();
    let found = node
        .named_children(&mut cursor)
        .any(|child| has_unhandled_capture(child, source));
    found
}

fn has_unhandled_command(node: Node, source: &[u8]) -> bool {
    if node.kind() == "function_definition" {
        return false;
    }
    let operation = node.kind() == "file_redirect"
        || (node.kind() == "command"
            && !node
                .child_by_field_name("name")
                .is_some_and(|name| node_text(name, source) == ":"));
    if operation && !status_is_consumed(node) {
        return true;
    }
    let mut cursor = node.walk();
    let found = node
        .named_children(&mut cursor)
        .any(|child| has_unhandled_command(child, source));
    found
}

fn hint_line(node: Node) -> usize {
    let mut line = node.start_position().row;
    let mut current = node.parent();
    while let Some(parent) = current {
        // A prefix inside a multiline quoted word or heredoc becomes data.
        if matches!(parent.kind(), "string" | "heredoc_redirect") {
            line = parent.start_position().row;
        }
        current = parent.parent();
    }
    line
}

fn after_hint_line(mut node: Node) -> usize {
    let mut current = node.parent();
    while let Some(parent) = current {
        if matches!(parent.kind(), "string" | "heredoc_redirect") {
            node = parent;
        }
        current = parent.parent();
    }
    node.end_position().row + 1
}

/// A comment/hoist cannot split a literal, heredoc or continued source line.
fn prefix_offset(root: Node, source: &str, mut at: usize) -> usize {
    if at == source.len() {
        return at;
    }
    loop {
        let previous = at;
        if let Some(mut node) = root.descendant_for_byte_range(at, at) {
            loop {
                if matches!(node.kind(), "string" | "raw_string" | "heredoc_redirect") {
                    at = at.min(node.start_byte());
                }
                match node.parent() {
                    Some(parent) => node = parent,
                    None => break,
                }
            }
            if let Some(mut node) = root.descendant_for_byte_range(at, at) {
                while let Some(parent) = node.parent() {
                    if matches!(
                        parent.kind(),
                        "program"
                            | "compound_statement"
                            | "do_group"
                            | "command_substitution"
                            | "if_statement"
                            | "elif_clause"
                            | "else_clause"
                    ) {
                        break;
                    }
                    if matches!(parent.kind(), "pipeline" | "list" | "test_command") {
                        at = at.min(parent.start_byte());
                    }
                    node = parent;
                }
            }
        }
        loop {
            at = source[..at].rfind('\n').map_or(0, |i| i + 1);
            if at < 2 || source.as_bytes()[at - 2] != b'\\' {
                break;
            }
            at -= 1;
        }
        // A physical-line start can itself be inside an earlier multiline word.
        if at == previous {
            return at;
        }
    }
}

fn contains_node(haystack: Node, needle: Node) -> bool {
    haystack.start_byte() <= needle.start_byte() && needle.end_byte() <= haystack.end_byte()
}

// ── SC2086 CHECK hints ────────────────────────────────────────
fn add_sc2086_hints(findings: &[ScFinding], prefix_lines: &mut Vec<(usize, String)>) {
    for f in findings {
        // SC2086: double quote to prevent globbing/word splitting
        // SC2248: prefer double quoting (optional check, supersedes SC2086 for simple cases)
        if f.code == 2086 || f.code == 2248 {
            prefix_lines.push((f.line.saturating_sub(1), "# CHECK: unquoted variable (SC2086) — word splitting won't occur in sash. Was splitting intended?".to_string()));
        }
    }
}

// ── Patch application ─────────────────────────────────────────

fn take_prefix_patches(
    root: Node,
    source: &str,
    prefix_lines: &mut Vec<(usize, String)>,
    range: std::ops::Range<usize>,
) -> Vec<Patch> {
    let line_starts: Vec<_> = std::iter::once(0)
        .chain(source.match_indices('\n').map(|(i, _)| i + 1))
        .collect();
    let mut hints = Vec::new();
    let mut seen = HashSet::new();
    prefix_lines.retain(|(line, text)| {
        let at = prefix_offset(
            root,
            source,
            line_starts.get(*line).copied().unwrap_or(source.len()),
        );
        if !range.contains(&at) {
            return true;
        }
        if seen.insert((at, text.clone())) {
            let separator = if at == source.len() && !source.ends_with('\n') {
                "\n"
            } else {
                ""
            };
            let mut hint = Patch::insert_at(at, &format!("{separator}{text}\n"));
            hint.before_code = true;
            hints.push(hint);
        }
        false
    });
    hints
}

fn apply_patches(
    source: &str,
    root: Node,
    patches: &[Patch],
    prefix_lines: &[(usize, String)],
    annotate: bool,
) -> String {
    let mut prefix_lines = prefix_lines.to_vec();
    if annotate {
        for patch in patches {
            if let Some(original) = &patch.original {
                prefix_lines.push((
                    source[..patch.start].matches('\n').count(),
                    format!("# was: {}", original.replace('\n', "\\n")),
                ));
            }
        }
    }
    let hints = take_prefix_patches(root, source, &mut prefix_lines, 0..source.len() + 1);
    // Hints precede code insertions at the same source position.
    let mut sorted: Vec<&Patch> = patches.iter().chain(&hints).collect();
    // Tie-break on `end` so a zero-width insertion at X is emitted before
    // a replacement that starts at X and consumes forward. Without it the
    // here-string rewrite (insert the producer at the statement start,
    // rewrite the consumer in place) depends on push order.
    sorted.sort_by_key(|p| (p.start, p.end, !p.before_code));
    // Backstop: a patch inside an earlier patch's span cannot be expressed
    // in the output. Emitting it anyway re-emits source the outer patch
    // already consumed — which is silent corruption, not an error, and is
    // how `if [ "$1" = x ]` once converted to `if [[ $1 = x ]]$arg1" = x ]`.
    // Every handler that replaces a whole node now splices its children's
    // patches in itself; this keeps a future one from corrupting output.
    {
        let mut reach = 0usize;
        sorted.retain(|p| {
            if p.start < reach {
                return false;
            }
            reach = reach.max(p.end);
            true
        });
    }

    let mut result = String::with_capacity(source.len() + patches.len() * 32);
    let mut pos = 0;
    for patch in &sorted {
        if patch.start > pos {
            result.push_str(&source[pos..patch.start]);
        }
        result.push_str(&patch.replacement);
        pos = patch.end;
    }
    result.push_str(&source[pos..]);
    result
}

// ── Helpers ───────────────────────────────────────────────────

fn node_text<'a>(node: Node, source: &'a [u8]) -> &'a str {
    node.utf8_text(source).unwrap_or("")
}

/// The byte offset where `node`'s own text begins.
///
/// Not always `node.start_byte()`. Stock tree-sitter-bash 0.25 starts an
/// expansion inside a double-quoted string on the blank before it, whenever
/// that blank follows the opening quote or another expansion: in `" ${x}"` the
/// `expansion` spans ` ${x}`, and in `"$1 $1"` the second `simple_expansion`
/// spans ` $1`. Spaces, tabs and a backslash-newline all fold, into every
/// expansion family — `$x`, `${…}`, `$(…)`, backticks, `$((…))`, `$[…]`, a bare
/// `$`, and the ERROR node a nested subscript yields. Replacing the folded span
/// deletes the separator, and testing its text misses the construct, which
/// then passes through unconverted (journals 289 and 699).
///
/// The opening token folds with its node, but the token's end is exact and an
/// anonymous token's kind is its text, so the real start is the token's end
/// less its length. For a node that did not fold, that is its start.
fn own_start(node: Node) -> usize {
    let opener = if is_expansion_opener(node) {
        Some(node)
    } else {
        node.child(0).filter(|c| is_expansion_opener(*c))
    };
    opener.map_or(node.start_byte(), |t| {
        t.end_byte()
            .saturating_sub(t.kind().len())
            .max(node.start_byte())
    })
}

fn is_expansion_opener(node: Node) -> bool {
    !node.is_named()
        && !node.is_missing()
        && matches!(node.kind(), "$" | "${" | "$(" | "`" | "$((" | "$[")
}

/// `node`'s text from [`own_start`], without a folded leading blank.
fn own_text<'a>(node: Node, source: &'a [u8]) -> &'a str {
    std::str::from_utf8(&source[own_start(node)..node.end_byte()]).unwrap_or("")
}

fn sig_to_num(name: &str) -> Option<u8> {
    let s = name.strip_prefix("SIG").unwrap_or(name);
    match s {
        "HUP" => Some(1),
        "INT" => Some(2),
        "QUIT" => Some(3),
        "ABRT" => Some(6),
        "KILL" => Some(9),
        "USR1" => Some(10),
        "USR2" => Some(12),
        "PIPE" => Some(13),
        "ALRM" => Some(14),
        "TERM" => Some(15),
        _ => s.parse().ok(),
    }
}

/// For a `$@`/`$*`/`${@}` splat that sits inside a double-quoted string
/// that contains nothing else (`"$@"`), return the enclosing string node so
/// the replacement drops the quotes — sash-native splats are bare (DD#22).
/// Otherwise return the node itself.
fn splat_replace_node(node: Node, start: usize) -> Node {
    if let Some(parent) = node.parent() {
        if parent.kind() == "string"
            && parent.start_byte() + 1 == start
            && parent.end_byte() == node.end_byte() + 1
        {
            return parent;
        }
    }
    node
}

fn has_ancestor_kind(node: Node, kind: &str) -> bool {
    let mut current = node.parent();
    while let Some(p) = current {
        if p.kind() == kind {
            return true;
        }
        current = p.parent();
    }
    false
}

fn has_descendant_kind(node: Node, kind: &str) -> bool {
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.kind() == kind || has_descendant_kind(child, kind) {
            return true;
        }
    }
    false
}

fn convert_backtick_substitution(node: Node, source: &[u8], patches: &mut Vec<Patch>) {
    // Only convert backtick-style command substitutions, not $() ones
    let text = own_text(node, source);
    if text.starts_with('`') && text.ends_with('`') {
        let start = own_start(node);
        let end = node.end_byte();
        // Replace opening backtick with $(
        patches.push(Patch {
            start,
            end: start + 1,
            before_code: false,
            replacement: "$(".to_string(),
            prefix_line: None,
            original: None,
        });
        patches.push(Patch {
            start: end - 1,
            end,
            before_code: false,
            replacement: ")".to_string(),
            prefix_line: None,
            original: None,
        });
    }
}

/// `$[ … ]` → `$(( … ))`. Only the delimiters are replaced.
fn convert_dollar_bracket(node: Node, patches: &mut Vec<Patch>) {
    let (Some(open), Some(close)) = (
        node.child(0),
        node.child_count()
            .checked_sub(1)
            .and_then(|i| node.child(i)),
    ) else {
        return;
    };
    if open.kind() != "$[" || close.kind() != "]" || close.is_missing() {
        return;
    }
    patches.push(Patch::replace_span(
        own_start(open),
        open.end_byte(),
        "$((".to_string(),
        None,
    ));
    patches.push(Patch::replace_node(close, "))".to_string(), None));
}

fn extract_command_name(node: Node, source: &[u8]) -> Option<String> {
    if node.kind() == "command_substitution" {
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if child.kind() == "command" {
                if let Some(name) = child.child_by_field_name("name") {
                    return Some(node_text(name, source).to_string());
                }
            }
        }
    }
    // Recurse into string/concatenation nodes
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if let Some(name) = extract_command_name(child, source) {
            return Some(name);
        }
    }
    None
}

fn extract_command_args(node: Node, source: &[u8]) -> Vec<String> {
    if node.kind() == "command_substitution" {
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if child.kind() == "command" {
                // The argument field, so neither an environment prefix nor
                // a here-string reads as an operand.
                let mut inner = child.walk();
                return child
                    .children_by_field_name("argument", &mut inner)
                    .filter(|arg| arg.is_named())
                    .map(|arg| node_text(arg, source).to_string())
                    .collect();
            }
        }
    }
    Vec::new()
}
