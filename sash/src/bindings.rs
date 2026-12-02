//! DD#86: give each lexical local one identity before typing and lowering.

use crate::ir::*;
use std::collections::{HashMap, HashSet};

type Scope = HashMap<String, String>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ScopeId(usize);

impl ScopeId {
    const GLOBAL: Self = Self(0);
}

#[derive(Debug, Clone, PartialEq)]
enum ScopeKind {
    Global,
    Function(String),
    Capture { parent: ScopeId, ordinal: usize },
    Predicate { parent: ScopeId },
}

#[derive(Debug, Clone, PartialEq)]
struct Binding {
    name: String,
    owner: ScopeId,
}

#[derive(Debug, Clone, PartialEq)]
struct ScopeOwner {
    kind: ScopeKind,
    node: Option<NodeId>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SourceNames {
    bindings: HashMap<String, Binding>,
    scopes: Vec<ScopeOwner>,
}

impl Default for SourceNames {
    fn default() -> Self {
        Self {
            bindings: HashMap::new(),
            scopes: vec![ScopeOwner {
                kind: ScopeKind::Global,
                node: None,
            }],
        }
    }
}

impl SourceNames {
    pub(crate) fn original<'a>(&'a self, name: &'a str) -> &'a str {
        self.bindings.get(name).map_or(name, |b| b.name.as_str())
    }

    fn add_scope(&mut self, kind: ScopeKind, node: Option<NodeId>) -> ScopeId {
        let id = ScopeId(self.scopes.len());
        self.scopes.push(ScopeOwner { kind, node });
        id
    }

    fn owner_prefix(&self, owner: ScopeId) -> String {
        match &self.scopes[owner.0].kind {
            ScopeKind::Global => "top".to_string(),
            ScopeKind::Function(name) => name.replace(|c: char| !c.is_ascii_alphanumeric(), "_"),
            ScopeKind::Capture { parent, ordinal } => {
                format!("{}_capture{ordinal}", self.owner_prefix(*parent))
            }
            ScopeKind::Predicate { parent } => self.owner_prefix(*parent),
        }
    }

    pub(crate) fn restore(&self, message: &str) -> String {
        let mut out = String::with_capacity(message.len());
        let mut start = 0;
        for (i, ch) in message.char_indices() {
            if !ch.is_ascii_alphanumeric() && ch != '_' {
                out.push_str(self.original(&message[start..i]));
                out.push(ch);
                start = i + ch.len_utf8();
            }
        }
        out.push_str(self.original(&message[start..]));
        out
    }
}

pub(crate) fn resolve(program: &Program, source: &str) -> (Program, SourceNames) {
    let globals: Scope = global_names(program)
        .into_iter()
        .map(|n| (n.clone(), n))
        .collect();
    let mut resolver = Resolver {
        globals: globals.clone(),
        functions: program.function_defs().map(|f| f.name.clone()).collect(),
        used: source
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .map(str::to_string)
            .collect(),
        names: SourceNames::default(),
        next_capture: 0,
    };
    resolver.names.scopes[ScopeId::GLOBAL.0].node = program.statements.source.id;
    for name in globals.keys().filter(|name| !is_discard_binder(name)) {
        resolver.names.bindings.insert(
            name.clone(),
            Binding {
                name: name.clone(),
                owner: ScopeId::GLOBAL,
            },
        );
    }
    let mut program = program.clone();
    for body in program.bodies_mut() {
        resolver.statements(body, &globals, ScopeId::GLOBAL);
    }
    (program, resolver.names)
}

pub(crate) fn global_names(program: &Program) -> HashSet<String> {
    let mut globals = HashSet::new();
    for body in program.bodies() {
        crate::validate::collect_scope_names(body, &mut globals);
    }
    globals
}

struct Resolver {
    globals: Scope,
    functions: HashSet<String>,
    used: HashSet<String>,
    names: SourceNames,
    next_capture: usize,
}

impl Resolver {
    fn local(&mut self, owner: ScopeId, name: &str) -> String {
        let binding = Binding {
            name: name.to_string(),
            owner,
        };
        let base = format!(
            "__{}_{}",
            self.names.owner_prefix(binding.owner),
            binding.name
        );
        let mut qualified = base.clone();
        let mut suffix = 0;
        while !self.used.insert(qualified.clone()) {
            suffix += 1;
            qualified = format!("{base}_{suffix}");
        }
        self.names.bindings.insert(qualified.clone(), binding);
        qualified
    }

    fn child_owner(&mut self, parent: ScopeId, node: Option<NodeId>) -> ScopeId {
        let ordinal = self.next_capture;
        self.next_capture += 1;
        self.names
            .add_scope(ScopeKind::Capture { parent, ordinal }, node)
    }

    fn binder(&mut self, name: &mut String, scope: &Scope, owner: ScopeId) {
        if is_discard_binder(name) {
            *name = self.local(owner, "_");
        } else {
            rename(name, scope);
        }
    }

    fn scope(&mut self, body: &mut [Statement], parent: &Scope, owner: ScopeId) {
        let mut introduced = HashSet::new();
        crate::validate::collect_scope_names(body, &mut introduced);
        let mut introduced: Vec<_> = introduced.into_iter().collect();
        introduced.sort();
        let mut scope = parent.clone();
        for name in introduced {
            if local_name(&name) && !scope.contains_key(&name) {
                scope.insert(name.clone(), self.local(owner, &name));
            }
        }
        self.statements(body, &scope, owner);
    }

    fn statements(&mut self, body: &mut [Statement], scope: &Scope, owner: ScopeId) {
        for stmt in body {
            self.statement(stmt, scope, owner);
        }
    }

    /// Total over `StmtKind`; do not add a wildcard.
    fn statement(&mut self, stmt: &mut Statement, scope: &Scope, owner: ScopeId) {
        match &mut stmt.kind {
            StmtKind::Function(f) => {
                self.function(f, stmt.source.id);
                return;
            }
            StmtKind::Assignment(a) => {
                self.binder(&mut a.name, scope, owner);
                self.optional_expr(a.index.as_mut(), scope, owner);
                self.expr(&mut a.value, scope, owner);
            }
            StmtKind::Declaration(d) => self.declaration(d, scope, owner),
            StmtKind::Command(c) => self.command(c, scope, owner, stmt.source.id),
            StmtKind::For(f) => {
                self.binder(&mut f.variable, scope, owner);
                self.exprs(&mut f.words, scope, owner);
            }
            StmtKind::Case(c) => {
                self.expr(&mut c.value, scope, owner);
                self.case_patterns(&mut c.items, scope, owner);
            }
            StmtKind::Redirected(r) => self.redirects(&mut r.redirects, scope, owner),
            StmtKind::ArithTest(a) => self.arith(a, scope, owner),
            StmtKind::Pipeline(_)
            | StmtKind::If(_)
            | StmtKind::While(_)
            | StmtKind::CFor(_)
            | StmtKind::List(_)
            | StmtKind::Group(_)
            | StmtKind::Suppressed(_)
            | StmtKind::Negated(_)
            | StmtKind::ReturnProducer(_) => {}
        }
        for body in stmt.structural_bodies_mut() {
            self.statements(body, scope, owner);
        }
    }

    fn function(&mut self, f: &mut Function, node: Option<NodeId>) {
        let globals = self.globals.clone();
        let owner = self
            .names
            .add_scope(ScopeKind::Function(f.name.clone()), node);
        self.scope(&mut f.body, &globals, owner);
    }

    fn declaration(&mut self, d: &mut Declaration, scope: &Scope, owner: ScopeId) {
        for a in &mut d.assignments {
            self.binder(&mut a.name, scope, owner);
            self.optional_expr(a.value.as_mut(), scope, owner);
        }
    }

    fn case_patterns(&mut self, items: &mut [CaseItem], scope: &Scope, owner: ScopeId) {
        for item in items {
            self.exprs(&mut item.patterns, scope, owner);
        }
    }

    fn redirects(&mut self, redirects: &mut [Redirect], scope: &Scope, owner: ScopeId) {
        for redirect in redirects {
            self.expr(&mut redirect.target, scope, owner);
        }
    }

    fn command(&mut self, c: &mut Command, scope: &Scope, owner: ScopeId, node: Option<NodeId>) {
        let predicate_scope = self.predicate_scope(c, scope, owner, node);
        let scope = &predicate_scope;
        let mut targets = HashSet::new();
        crate::validate::command_bound_names(c, &mut targets);
        let mut target_scope = scope.clone();
        if targets.contains("_") && crate::type_check::expr_to_name(&c.name) != "attest" {
            target_scope.insert("_".to_string(), self.local(owner, "_"));
        }
        rename_command_operands(c, &target_scope, &self.functions);
        self.expr(&mut c.name, scope, owner);
        self.exprs(&mut c.args, scope, owner);
    }

    fn predicate_scope(
        &mut self,
        c: &Command,
        scope: &Scope,
        owner: ScopeId,
        node: Option<NodeId>,
    ) -> Scope {
        let mut scope = scope.clone();
        let Some((form, _)) = classify_attest(&c.args)
            .filter(|_| crate::type_check::expr_to_name(&c.name) == "attest")
        else {
            return scope;
        };
        let binders: Vec<_> = attest_binders(form)
            .into_iter()
            .filter(|binder| local_name(binder))
            .collect();
        let owner = if binders.is_empty() {
            owner
        } else {
            self.names
                .add_scope(ScopeKind::Predicate { parent: owner }, node)
        };
        for binder in binders {
            scope.insert(binder.clone(), self.local(owner, &binder));
        }
        scope
    }

    fn optional_expr(&mut self, expr: Option<&mut Expr>, scope: &Scope, owner: ScopeId) {
        if let Some(expr) = expr {
            self.expr(expr, scope, owner);
        }
    }

    fn exprs(&mut self, exprs: &mut [Expr], scope: &Scope, owner: ScopeId) {
        for expr in exprs {
            self.expr(expr, scope, owner);
        }
    }

    /// Total over `ExprKind`; do not add a wildcard.
    fn expr(&mut self, expr: &mut Expr, scope: &Scope, owner: ScopeId) {
        match &mut expr.kind {
            ExprKind::SimpleExpansion(name) => rename(name, scope),
            ExprKind::ParameterExpansion(pe) => {
                rename(&mut pe.name, scope);
                self.optional_expr(pe.index.as_deref_mut(), scope, owner);
                self.optional_expr(pe.operand.as_deref_mut(), scope, owner);
            }
            ExprKind::Subscript { name, index } => {
                rename(name, scope);
                self.expr(index, scope, owner);
            }
            ExprKind::CommandSubstitution(body) => {
                let child = self.child_owner(owner, expr.source.id);
                self.scope(body, scope, child);
            }
            ExprKind::DoubleQuoted(parts) | ExprKind::Concat(parts) | ExprKind::Array(parts) => {
                self.exprs(parts, scope, owner);
            }
            ExprKind::AssocArray(pairs) => self.assoc_values(pairs, scope, owner),
            ExprKind::SlurpFile(path) => self.expr(path, scope, owner),
            ExprKind::Arithmetic(a) => self.arith(a, scope, owner),
            ExprKind::Test(t) => self.test(t, scope, owner),
            ExprKind::Literal(_) | ExprKind::SingleQuoted(_) => {}
        }
    }

    fn assoc_values(&mut self, pairs: &mut [(String, Expr)], scope: &Scope, owner: ScopeId) {
        for (_, value) in pairs {
            self.expr(value, scope, owner);
        }
    }

    /// Total over `TestExpr`; do not add a wildcard.
    fn test(&mut self, test: &mut TestExpr, scope: &Scope, owner: ScopeId) {
        match test {
            TestExpr {
                kind: TestExprKind::Unary { operand, .. },
                ..
            } => self.expr(operand, scope, owner),
            TestExpr {
                kind: TestExprKind::Binary { left, right, .. },
                ..
            } => {
                self.expr(left, scope, owner);
                self.expr(right, scope, owner);
            }
            TestExpr {
                kind: TestExprKind::Not(t),
                ..
            } => self.test(t, scope, owner),
            TestExpr {
                kind: TestExprKind::And(a, b),
                ..
            }
            | TestExpr {
                kind: TestExprKind::Or(a, b),
                ..
            } => {
                self.test(a, scope, owner);
                self.test(b, scope, owner);
            }
        }
    }

    /// Total over `ArithExpr`; do not add a wildcard.
    fn arith(&mut self, a: &mut ArithExpr, scope: &Scope, owner: ScopeId) {
        match a {
            ArithExpr { kind: ArithExprKind::Var(name), .. }
            | ArithExpr { kind: ArithExprKind::DollarVar(name), .. }
            | ArithExpr { kind: ArithExprKind::PostIncDec { var: name, .. }, .. }
            | ArithExpr { kind: ArithExprKind::PreIncDec { var: name, .. }, .. } => rename(name, scope),
            ArithExpr { kind: ArithExprKind::Assign { var, value }, .. } | ArithExpr { kind: ArithExprKind::CompoundAssign { var, value, .. }, .. } => {
                self.binder(var, scope, owner);
                self.arith(value, scope, owner);
            }
            ArithExpr { kind: ArithExprKind::Subscript { name, index }, .. } => {
                rename(name, scope);
                self.arith(index, scope, owner);
            }
            ArithExpr { kind: ArithExprKind::SubscriptAssign { .. }, .. } => unreachable!(
                "arithmetic subscript mutation is lowered to a statement; nested/value mutations are rejected before binding resolution"
            ),
            ArithExpr { kind: ArithExprKind::BinOp { left, right, .. }, .. } => {
                self.arith(left, scope, owner);
                self.arith(right, scope, owner);
            }
            ArithExpr { kind: ArithExprKind::UnaryOp { operand, .. }, .. } | ArithExpr { kind: ArithExprKind::Paren(operand), .. } => {
                self.arith(operand, scope, owner)
            }
            ArithExpr { kind: ArithExprKind::Ternary {
                cond,
                true_val,
                false_val,
            }, .. } => {
                self.arith(cond, scope, owner);
                self.arith(true_val, scope, owner);
                self.arith(false_val, scope, owner);
            }
            ArithExpr { kind: ArithExprKind::Comma(parts), .. } | ArithExpr { kind: ArithExprKind::FuncCall { args: parts, .. }, .. } => {
                self.arith_parts(parts, scope, owner);
            }
            ArithExpr { kind: ArithExprKind::Expansion(e), .. } => self.expr(e, scope, owner),
            ArithExpr { kind: ArithExprKind::Literal(_), .. } => {}
        }
    }

    fn arith_parts(&mut self, parts: &mut [ArithExpr], scope: &Scope, owner: ScopeId) {
        for part in parts {
            self.arith(part, scope, owner);
        }
    }
}

pub(crate) fn local_name(name: &str) -> bool {
    is_plain_identifier(name)
        && !is_discard_binder(name)
        && !is_collection_slot(name)
        && name != "args"
        && !crate::resolve::is_reserved_name(name)
}

fn rename(name: &mut String, scope: &Scope) {
    if let Some(qualified) = scope.get(name) {
        *name = qualified.clone();
    }
}

fn attest_binders(form: AttestForm<'_>) -> Vec<String> {
    match form {
        AttestForm::Scalar { .. } => vec![],
        AttestForm::Indexed { binder, .. } => vec![binder.to_string()],
        AttestForm::Map { key, val, .. } => vec![key.to_string(), val.to_string()],
    }
}

fn rename_command_operands(c: &mut Command, scope: &Scope, functions: &HashSet<String>) {
    let name = crate::type_check::expr_to_name(&c.name);
    let indices = command_name_operands(c, &name);
    if functions.contains(&name) && indices.is_empty() {
        rename_collection_args(&mut c.args, scope);
    }
    rename_name_operands(&mut c.args, indices, scope);
}

fn rename_name_operands(args: &mut [Expr], indices: Vec<usize>, scope: &Scope) {
    for i in indices {
        if let Some(arg) = args.get_mut(i) {
            rename_name_operand(arg, scope);
        }
    }
}

fn command_name_operands(c: &Command, name: &str) -> Vec<usize> {
    let last = c.args.len().checked_sub(1);
    match name {
        "read" | "readline" | "argv" => last.into_iter().collect(),
        "match" | "matchall" if c.args.len() == 3 => vec![2],
        "keys" => (0..c.args.len()).collect(),
        "slice" => c
            .slice_operands()
            .map_or_else(Vec::new, |_| vec![0, c.args.len() - 1]),
        "glob" | "rglob" => vec![0],
        "len" | "join" => vec![0],
        "unset" => (0..c.args.len()).collect(),
        "attest" => (0..c.args.len().saturating_sub(1)).collect(),
        _ => vec![],
    }
}

fn rename_collection_args(args: &mut [Expr], scope: &Scope) {
    for arg in args {
        if let Some(name) = collection_arg_name(arg).and_then(|n| scope.get(&n)) {
            arg.kind = ExprKind::Literal(format!("={name}"));
        }
    }
}

fn rename_name_operand(arg: &mut Expr, scope: &Scope) {
    if let ExprKind::Literal(name) = &mut arg.kind {
        rename_literal_operand(name, scope);
    }
}

fn rename_literal_operand(name: &mut String, scope: &Scope) {
    if let Some((base, suffix)) = name.split_once('[') {
        if let Some(qualified) = scope.get(base) {
            *name = format!("{qualified}[{suffix}");
        }
    } else {
        rename(name, scope);
    }
}

#[cfg(test)]
mod invariant_tests {
    use super::*;

    const OWNERS_SOURCE: &str = r#"str g=shared
str __alpha_item=reserved
_=discarded
fn alpha {
    str item=alpha
    array cells=(ok)
    for word in one { echo "$item $word" }
    str first=$(
        str hidden=first
        str nested=$(str deeper=inside; echo "$deeper $hidden")
        echo "$hidden $item $g $nested"
    )
    str second=$(str hidden=second; echo "$hidden $item")
    attest value in cells [[ $value == ok ]]
    map table=([key]=ok)
    attest key value in table [[ $key == key && $value == ok ]]
    _=discarded
    str _=discarded
    argv _
    echo "$first $second"
}
fn beta { int item=7; echo "$item $g" }
alpha
beta
echo "$__alpha_item"
EXIT { str final=$(str ending=done; echo "$ending"); echo "$g $final" }
ERR { if [[ $g == shared ]] { exit 3 } }
"#;

    fn checked_owners() -> (Program, SourceNames, crate::type_check::CheckedTypes) {
        let (source, diagnostics) = crate::parse::parse(OWNERS_SOURCE).unwrap();
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let (bound, names) = resolve(&source, OWNERS_SOURCE);
        assert_eq!(
            resolve(&source, OWNERS_SOURCE),
            (bound.clone(), names.clone())
        );
        let types = crate::type_check::type_check(&bound).unwrap();
        (bound, names, types)
    }

    fn function_scope(names: &SourceNames, name: &str) -> ScopeId {
        ScopeId(
            names
                .scopes
                .iter()
                .position(|scope| scope.kind == ScopeKind::Function(name.to_string()))
                .unwrap(),
        )
    }

    fn bindings_named<'a>(names: &'a SourceNames, name: &str) -> Vec<(&'a str, &'a Binding)> {
        names
            .bindings
            .iter()
            .filter(|(_, binding)| binding.name == name)
            .map(|(resolved, binding)| (resolved.as_str(), binding))
            .collect()
    }

    fn capture_parent(names: &SourceNames, owner: ScopeId) -> ScopeId {
        let ScopeKind::Capture { parent, .. } = names.scopes[owner.0].kind else {
            panic!("expected capture owner");
        };
        parent
    }

    #[test]
    fn retained_owners_join_checked_bindings() {
        let (bound, names, types) = checked_owners();
        assert_eq!(
            names.scopes[ScopeId::GLOBAL.0].node,
            bound.statements.source.id
        );
        for (function, expected) in [("alpha", VarType::String), ("beta", VarType::Int)] {
            let owner = function_scope(&names, function);
            let definition = bound
                .statements
                .iter()
                .find(|stmt| matches!(&stmt.kind, StmtKind::Function(f) if f.name == function))
                .unwrap();
            assert_eq!(names.scopes[owner.0].node, definition.source.id);
            assert!(definition.source.id.is_some());
            let f = bound.function_defs().find(|f| f.name == function).unwrap();
            let StmtKind::Declaration(d) = &f.body[0].kind else {
                panic!("expected local declaration");
            };
            let resolved = &d.assignments[0].name;
            assert_eq!(names.bindings[resolved].owner, owner);
            assert_eq!(names.original(resolved), "item");
            assert_eq!(types.vars[resolved], expected);
            assert_ne!(resolved, "__alpha_item");
        }
        let word = bindings_named(&names, "word");
        assert_eq!(word.len(), 1);
        assert_eq!(word[0].1.owner, function_scope(&names, "alpha"));
        for name in ["g", "__alpha_item", "final"] {
            assert_eq!(names.bindings[name].owner, ScopeId::GLOBAL);
            assert_eq!(names.original(name), name);
            assert_eq!(types.vars[name], VarType::String);
        }
        assert!(!names.bindings.contains_key("_"));
    }

    #[test]
    fn retained_owners_separate_captures_predicates_and_discards() {
        let (_, names, _) = checked_owners();
        let alpha = function_scope(&names, "alpha");
        let hidden = bindings_named(&names, "hidden");
        assert_eq!(hidden.len(), 2);
        assert_ne!(hidden[0].1.owner, hidden[1].1.owner);
        for (_, binding) in &hidden {
            assert_eq!(capture_parent(&names, binding.owner), alpha);
        }
        let deeper = bindings_named(&names, "deeper");
        let parent = capture_parent(&names, deeper[0].1.owner);
        assert!(hidden.iter().any(|(_, binding)| binding.owner == parent));
        let ending = bindings_named(&names, "ending");
        assert_eq!(capture_parent(&names, ending[0].1.owner), ScopeId::GLOBAL);

        let values = bindings_named(&names, "value");
        assert_eq!(values.len(), 2);
        assert_ne!(values[0].1.owner, values[1].1.owner);
        for (_, binding) in &values {
            assert_eq!(
                names.scopes[binding.owner.0].kind,
                ScopeKind::Predicate { parent: alpha }
            );
        }
        let key = bindings_named(&names, "key");
        assert!(values
            .iter()
            .any(|(_, value)| value.owner == key[0].1.owner));
        let discards = bindings_named(&names, "_");
        assert_eq!(discards.len(), 4);
        let owners: Vec<_> = discards.iter().map(|(_, binding)| binding.owner).collect();
        assert_eq!(owners.iter().filter(|&&owner| owner == alpha).count(), 3);
        assert_eq!(
            owners
                .iter()
                .filter(|&&owner| owner == ScopeId::GLOBAL)
                .count(),
            1
        );
        assert_eq!(names.scopes.len(), 9);
    }

    fn declaration_capture(stmt: &Statement) -> &Expr {
        let StmtKind::Declaration(declaration) = &stmt.kind else {
            panic!("expected declaration");
        };
        let expr = declaration.assignments[0].value.as_ref().unwrap();
        assert!(matches!(expr.kind, ExprKind::CommandSubstitution(_)));
        expr
    }

    fn source_nodes(program: &mut Program) -> Vec<(SourceNodeKind, NodeSource)> {
        let mut nodes = Vec::new();
        program.walk_source_nodes_mut(&mut |kind, source| nodes.push((kind, *source)));
        nodes
    }

    #[test]
    fn source_correspondence_survives_command_and_lexical_resolution() {
        let text = format!("{OWNERS_SOURCE}printf '%s\\n' \"$g\"\n");
        let (mut original, _) = crate::parse::parse(&text).unwrap();
        let before = source_nodes(&mut original);
        let (mut repeated, _) = crate::parse::parse(&text).unwrap();
        assert_eq!(source_nodes(&mut repeated), before);

        let mut resolved = original.clone();
        let diagnostics = crate::resolve::resolve_commands(&mut resolved);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let StmtKind::Command(command) = &resolved.statements.last().unwrap().kind else {
            panic!("expected external command");
        };
        assert_eq!(command.source_name.as_deref(), Some("printf"));
        assert_eq!(
            command.name.kind,
            ExprKind::Literal(crate::resolve::resolve_command_path("printf").unwrap())
        );
        let head_source = command.name.source;
        let (mut bound, names) = resolve(&resolved, &text);
        crate::type_check::type_check(&bound).unwrap();
        assert_eq!(source_nodes(&mut resolved), before);
        assert_eq!(source_nodes(&mut bound), before);
        let StmtKind::Command(command) = &bound.statements.last().unwrap().kind else {
            panic!("expected bound external command");
        };
        assert_eq!(command.source_name.as_deref(), Some("printf"));
        assert_eq!(command.name.source, head_source);
        let StmtKind::Command(command) = &original.statements.last().unwrap().kind else {
            panic!("expected original external command");
        };
        assert_eq!(command.name.kind, ExprKind::Literal("printf".into()));

        let alpha = original
            .function_defs()
            .find(|f| f.name == "alpha")
            .unwrap();
        let first = declaration_capture(&alpha.body[3]);
        let ExprKind::CommandSubstitution(first_body) = &first.kind else {
            unreachable!();
        };
        let expected: std::collections::BTreeSet<_> = [
            first,
            declaration_capture(&first_body[1]),
            declaration_capture(&alpha.body[4]),
            declaration_capture(&original.exit_block.as_ref().unwrap()[0]),
        ]
        .into_iter()
        .map(|expr| expr.source.id.unwrap())
        .collect();
        let actual: std::collections::BTreeSet<_> = names
            .scopes
            .iter()
            .filter(|scope| matches!(scope.kind, ScopeKind::Capture { .. }))
            .map(|scope| scope.node.unwrap())
            .collect();
        assert_eq!(actual, expected);
        let predicates: std::collections::BTreeSet<_> = names
            .scopes
            .iter()
            .filter(|scope| matches!(scope.kind, ScopeKind::Predicate { .. }))
            .map(|scope| scope.node.unwrap())
            .collect();
        assert_eq!(
            predicates,
            [
                alpha.body[5].source.id.unwrap(),
                alpha.body[7].source.id.unwrap()
            ]
            .into_iter()
            .collect()
        );
    }

    #[test]
    #[should_panic(expected = "arithmetic subscript mutation is lowered to a statement")]
    fn binding_resolution_refuses_unlowered_subscript_mutation() {
        let program = Program {
            statements: (vec![Statement::new(
                StmtKind::ArithTest(Box::new(ArithExpr::generated(
                    ArithExprKind::SubscriptAssign {
                        name: "items".to_string(),
                        index: Box::new(ArithExpr::generated(ArithExprKind::Literal(0))),
                        op: None,
                        value: Box::new(ArithExpr::generated(ArithExprKind::Literal(7))),
                    },
                ))),
                Span::new(1, 1),
            )])
            .into(),
            exit_block: None,
            err_block: None,
        };
        resolve(&program, "");
    }
}
