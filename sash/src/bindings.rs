//! DD#86: give each lexical local one identity before typing and lowering.

use crate::ir::*;
use std::collections::{BTreeMap, HashMap, HashSet};

type Scope = HashMap<String, String>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ScopeId(pub(crate) usize);

impl ScopeId {
    const GLOBAL: Self = Self(0);
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ScopeKind {
    Global,
    Function(String),
    Capture { parent: ScopeId, ordinal: usize },
    Predicate { parent: ScopeId },
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Binding {
    pub(crate) name: String,
    pub(crate) owner: ScopeId,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum BindingRef {
    Ordinary(String),
    Arguments(ScopeId),
    Slot { owner: ScopeId, index: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BindingRole {
    Value,
    Target,
    Container,
    CollectionArgument { slot: usize },
    AttestSubject,
    PredicateBinder,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BindingUse {
    pub(crate) binding: BindingRef,
    pub(crate) role: BindingRole,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ScopeOwner {
    pub(crate) kind: ScopeKind,
    pub(crate) node: Option<NodeId>,
    /// Named calls replace `args` and A-E; captures and predicates inherit them.
    pub(crate) inputs: Option<ScopeId>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SourceNames {
    pub(crate) bindings: HashMap<String, Binding>,
    pub(crate) scopes: Vec<ScopeOwner>,
    pub(crate) node_scopes: HashMap<NodeId, ScopeId>,
    pub(crate) references: HashMap<NodeId, BindingUse>,
    /// Occurrences of `A`..`E` or `args` that no function supplies, in source
    /// order — SB5065 / SB5024's evidence. Diagnostic-only: a valid program
    /// has none, and they are not part of the `--emit-ir` reference map.
    pub(crate) unbound_inputs: Vec<UnboundInput>,
}

/// A slot or `args` named where there is no caller to have supplied it: at
/// top level, in a top-level capture or predicate, or in an EXIT/ERR handler.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct UnboundInput {
    pub(crate) name: String,
    pub(crate) role: BindingRole,
    pub(crate) span: Span,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct BindingFacts {
    pub(crate) consts: BTreeMap<String, NodeSource>,
    pub(crate) scratch: crate::scratch::Bindings,
    /// Retained by source preparation; contextual, not universal immutability.
    pub(crate) err_imports: Option<HashSet<String>>,
}

impl Default for SourceNames {
    fn default() -> Self {
        Self {
            bindings: HashMap::new(),
            scopes: vec![ScopeOwner {
                kind: ScopeKind::Global,
                node: None,
                inputs: None,
            }],
            node_scopes: HashMap::new(),
            references: HashMap::new(),
            unbound_inputs: Vec::new(),
        }
    }
}

impl SourceNames {
    pub(crate) fn original<'a>(&'a self, name: &'a str) -> &'a str {
        self.bindings.get(name).map_or(name, |b| b.name.as_str())
    }

    fn binding_reference(&self, name: &str, owner: ScopeId) -> Option<BindingRef> {
        if self.bindings.contains_key(name) {
            return Some(BindingRef::Ordinary(name.to_string()));
        }
        let owner = self.scopes[owner.0].inputs?;
        if matches!(
            name,
            "args" | "#" | "@" | "*" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9"
        ) {
            return Some(BindingRef::Arguments(owner));
        }
        (0..MAX_COLLECTION_SLOTS)
            .find(|&index| collection_slot_name(index) == name)
            .map(|index| BindingRef::Slot { owner, index })
    }

    fn add_scope(&mut self, kind: ScopeKind, node: Option<NodeId>) -> ScopeId {
        let id = ScopeId(self.scopes.len());
        let inputs = match kind {
            ScopeKind::Global => None,
            ScopeKind::Function(_) => Some(id),
            ScopeKind::Capture { parent, .. } | ScopeKind::Predicate { parent } => {
                self.scopes[parent.0].inputs
            }
        };
        self.scopes.push(ScopeOwner { kind, node, inputs });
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
    // A top-level binder of a slot or `args` is rejected (SB5065 / SB5052);
    // binding one as a global would make every function's own input resolve
    // to it, and hide the top-level occurrences the rejection depends on.
    let globals: Scope = global_names(program)
        .into_iter()
        .filter(|n| !is_function_input(n))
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
        span: Span::default(),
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
        resolver.body(body, &globals, ScopeId::GLOBAL);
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

/// The names a function or capture body owns, sorted: those it introduces
/// that are local-eligible and not already visible from its parent. Position
/// plays no part — a capture inherits a name its enclosing body introduces
/// after the capture as surely as one introduced before it (DD#86). This is
/// the resolver's rule, shared with the validator so the two cannot drift.
pub(crate) fn owned_names(body: &[Statement], visible: impl Fn(&str) -> bool) -> Vec<String> {
    let mut introduced = HashSet::new();
    crate::validate::collect_scope_names(body, &mut introduced);
    let mut owned: Vec<_> = introduced
        .into_iter()
        .filter(|name| local_name(name) && !visible(name))
        .collect();
    owned.sort();
    owned
}

/// Where a name occurs: its source identity, and the span a diagnostic
/// about it reports.
#[derive(Clone, Copy)]
struct Site {
    source: NodeSource,
    span: Span,
}

struct Resolver {
    globals: Scope,
    functions: HashSet<String>,
    used: HashSet<String>,
    names: SourceNames,
    next_capture: usize,
    /// The innermost enclosing source span, for a generated node's site.
    span: Span,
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

    /// Where `node` occurs. A generated node has no span of its own — the
    /// parser lowers `(( v++ ))` to `v = v + 1`, and the read of `v` is
    /// generated — so it reports at its nearest enclosing source node's.
    fn site<K>(&self, node: &Node<K>) -> Site {
        let span = if node.span == Span::default() {
            self.span
        } else {
            node.span
        };
        Site {
            source: node.source,
            span,
        }
    }

    fn binder(&mut self, name: &mut String, scope: &Scope, owner: ScopeId, site: Site) {
        if is_discard_binder(name) {
            *name = self.local(owner, "_");
        } else {
            rename(name, scope);
        }
        self.reference(site, name, owner, BindingRole::Target);
    }

    fn reference(&mut self, site: Site, name: &str, owner: ScopeId, role: BindingRole) {
        // Resolution precedes semantic diagnosis; unknown names remain unresolved.
        if let (Some(node), Some(binding)) =
            (site.source.id, self.names.binding_reference(name, owner))
        {
            assert!(
                self.names
                    .references
                    .insert(node, BindingUse { binding, role })
                    .is_none(),
                "each binding occurrence has one reference"
            );
        }
        self.unbound_input(site.span, name, owner, role);
    }

    /// Record a slot or `args` occurrence that no enclosing function supplies.
    /// A subscripted literal operand (`unset A[0]`) names its base.
    fn unbound_input(&mut self, span: Span, name: &str, owner: ScopeId, role: BindingRole) {
        let base = name.split_once('[').map_or(name, |(base, _)| base);
        if is_function_input(base) && self.names.binding_reference(base, owner).is_none() {
            self.names.unbound_inputs.push(UnboundInput {
                name: base.to_string(),
                role,
                span,
            });
        }
    }

    fn rename_reference(
        &mut self,
        name: &mut String,
        scope: &Scope,
        owner: ScopeId,
        site: Site,
        role: BindingRole,
    ) {
        rename(name, scope);
        self.reference(site, name, owner, role);
    }

    fn scope(&mut self, body: &mut Body, parent: &Scope, owner: ScopeId) {
        let mut scope = parent.clone();
        for name in owned_names(body, |name| parent.contains_key(name)) {
            scope.insert(name.clone(), self.local(owner, &name));
        }
        self.body(body, &scope, owner);
    }

    fn own_node(&mut self, source: NodeSource, owner: ScopeId) {
        if let Some(node) = source.id {
            assert!(
                self.names.node_scopes.insert(node, owner).is_none(),
                "each source occurrence has one lexical context"
            );
        }
    }

    fn body(&mut self, body: &mut Body, scope: &Scope, owner: ScopeId) {
        self.own_node(body.source, owner);
        self.statements(body, scope, owner);
    }

    fn statements(&mut self, body: &mut [Statement], scope: &Scope, owner: ScopeId) {
        for stmt in body {
            self.statement(stmt, scope, owner);
        }
    }

    /// Total over `StmtKind`; do not add a wildcard.
    fn statement(&mut self, stmt: &mut Statement, scope: &Scope, owner: ScopeId) {
        self.own_node(stmt.source, owner);
        let site = self.site(stmt);
        let outer = std::mem::replace(&mut self.span, site.span);
        match &mut stmt.kind {
            StmtKind::Function(f) => {
                self.function(f, stmt.source.id);
                self.span = outer;
                return;
            }
            StmtKind::Assignment(a) => {
                self.binder(&mut a.name, scope, owner, site);
                self.optional_expr(a.index.as_mut(), scope, owner);
                self.expr(&mut a.value, scope, owner);
            }
            StmtKind::Declaration(d) => self.declaration(d, scope, owner, site.span),
            StmtKind::Command(c) => self.command(c, scope, owner, stmt.source.id),
            StmtKind::For(f) => {
                self.binder(&mut f.variable, scope, owner, site);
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
        self.structural_children(stmt, scope, owner);
        self.span = outer;
    }

    fn structural_children(&mut self, stmt: &mut Statement, scope: &Scope, owner: ScopeId) {
        for child in stmt.structural_children_mut() {
            match child {
                StructuralChildMut::Body(body) => self.body(body, scope, owner),
                StructuralChildMut::Inline(stmts) => self.statements(stmts, scope, owner),
            }
        }
    }

    fn function(&mut self, f: &mut Function, node: Option<NodeId>) {
        let globals = self.globals.clone();
        let owner = self
            .names
            .add_scope(ScopeKind::Function(f.name.clone()), node);
        self.scope(&mut f.body, &globals, owner);
    }

    /// `span` is the declaration statement's: a declared name has no span of
    /// its own.
    fn declaration(&mut self, d: &mut Declaration, scope: &Scope, owner: ScopeId, span: Span) {
        for a in &mut d.assignments {
            self.own_node(a.source, owner);
            let site = Site {
                source: a.source,
                span,
            };
            self.binder(&mut a.name, scope, owner, site);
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
        let (predicate_scope, predicate_owner) = self.predicate_scope(c, scope, owner, node);
        let scope = &predicate_scope;
        let mut targets = HashSet::new();
        crate::validate::command_bound_names(c, &mut targets);
        let mut target_scope = scope.clone();
        if targets.contains("_") && crate::type_check::expr_to_name(&c.name) != "attest" {
            target_scope.insert("_".to_string(), self.local(owner, "_"));
        }
        let roles = rename_command_operands(c, &target_scope, &self.functions);
        self.expr(&mut c.name, scope, owner);
        for (index, arg) in c.args.iter_mut().enumerate() {
            self.expr_with_role(arg, scope, predicate_owner, operand_role(&roles, index));
        }
    }

    fn predicate_scope(
        &mut self,
        c: &Command,
        scope: &Scope,
        owner: ScopeId,
        node: Option<NodeId>,
    ) -> (Scope, ScopeId) {
        let mut scope = scope.clone();
        let binders = predicate_binders(c);
        let owner = if binders.is_empty() {
            owner
        } else {
            self.names
                .add_scope(ScopeKind::Predicate { parent: owner }, node)
        };
        for binder in binders {
            scope.insert(binder.clone(), self.local(owner, &binder));
        }
        (scope, owner)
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

    fn expr(&mut self, expr: &mut Expr, scope: &Scope, owner: ScopeId) {
        self.expr_with_role(expr, scope, owner, BindingRole::Value);
    }

    fn literal_reference(&mut self, expr: &Expr, owner: ScopeId, role: BindingRole) {
        let name = match role {
            BindingRole::CollectionArgument { .. } => collection_arg_name(expr),
            BindingRole::Value => None,
            BindingRole::Target
            | BindingRole::Container
            | BindingRole::AttestSubject
            | BindingRole::PredicateBinder => match &expr.kind {
                ExprKind::Literal(name) => Some(name.clone()),
                _ => None,
            },
        };
        if let Some(name) = name {
            let site = self.site(expr);
            self.reference(site, &name, owner, role);
        }
    }

    /// Total over `ExprKind`; do not add a wildcard.
    fn expr_with_role(
        &mut self,
        expr: &mut Expr,
        scope: &Scope,
        owner: ScopeId,
        role: BindingRole,
    ) {
        self.own_node(expr.source, owner);
        let site = self.site(expr);
        let outer = std::mem::replace(&mut self.span, site.span);
        self.literal_reference(expr, owner, role);
        match &mut expr.kind {
            ExprKind::SimpleExpansion(name) => {
                self.rename_reference(name, scope, owner, site, role)
            }
            ExprKind::ParameterExpansion(pe) => {
                self.rename_reference(&mut pe.name, scope, owner, site, role);
                self.optional_expr(pe.index.as_deref_mut(), scope, owner);
                self.optional_expr(pe.operand.as_deref_mut(), scope, owner);
            }
            ExprKind::Subscript { name, index } => {
                self.rename_reference(name, scope, owner, site, role);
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
        self.span = outer;
    }

    fn assoc_values(&mut self, pairs: &mut [(String, Expr)], scope: &Scope, owner: ScopeId) {
        for (_, value) in pairs {
            self.expr(value, scope, owner);
        }
    }

    /// Total over `TestExpr`; do not add a wildcard.
    fn test(&mut self, test: &mut TestExpr, scope: &Scope, owner: ScopeId) {
        self.own_node(test.source, owner);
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

    fn arith(&mut self, a: &mut ArithExpr, scope: &Scope, owner: ScopeId) {
        self.arith_with_role(a, scope, owner, Some(BindingRole::Value));
    }

    /// Total over `ArithExpr`; do not add a wildcard.
    fn arith_with_role(
        &mut self,
        a: &mut ArithExpr,
        scope: &Scope,
        owner: ScopeId,
        role: Option<BindingRole>,
    ) {
        self.own_node(a.source, owner);
        let site = self.site(a);
        let outer = std::mem::replace(&mut self.span, site.span);
        match a {
            ArithExpr { kind: ArithExprKind::Var(name), .. }
            | ArithExpr { kind: ArithExprKind::DollarVar(name), .. } => self.arith_reference(name, scope, owner, site, role),
            ArithExpr { kind: ArithExprKind::PostIncDec { var: name, .. }, .. }
            | ArithExpr { kind: ArithExprKind::PreIncDec { var: name, .. }, .. } => self.rename_reference(name, scope, owner, site, BindingRole::Target),
            ArithExpr { kind: ArithExprKind::Assign { var, value }, .. } | ArithExpr { kind: ArithExprKind::CompoundAssign { var, value, .. }, .. } => {
                self.binder(var, scope, owner, site);
                self.arith(value, scope, owner);
            }
            ArithExpr { kind: ArithExprKind::Subscript { name, index }, .. } => {
                self.arith_reference(name, scope, owner, site, role);
                self.arith(index, scope, owner);
            }
            ArithExpr { kind: ArithExprKind::SubscriptAssign { .. }, .. } => unreachable!(
                "arithmetic subscript mutation is lowered to a statement; nested/value mutations are rejected before binding resolution"
            ),
            ArithExpr { kind: ArithExprKind::BinOp { left, right, .. }, .. } => {
                self.arith(left, scope, owner);
                self.arith(right, scope, owner);
            }
            ArithExpr { kind: ArithExprKind::UnaryOp { operand, .. }, .. } => {
                self.arith(operand, scope, owner)
            }
            ArithExpr { kind: ArithExprKind::Paren(operand), .. } => {
                self.arith_with_role(operand, scope, owner, role)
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
            ArithExpr { kind: ArithExprKind::Comma(parts), .. } => {
                self.arith_parts(parts, scope, owner);
            }
            ArithExpr { kind: ArithExprKind::FuncCall { name, args }, .. } => {
                self.arith_call(name, args, scope, owner, site);
            }
            ArithExpr { kind: ArithExprKind::Expansion(e), .. } => self.expr_with_role(e, scope, owner, role.unwrap_or(BindingRole::Value)),
            ArithExpr { kind: ArithExprKind::Literal(_), .. } => {}
        }
        self.span = outer;
    }

    fn arith_reference(
        &mut self,
        name: &mut String,
        scope: &Scope,
        owner: ScopeId,
        site: Site,
        role: Option<BindingRole>,
    ) {
        if let Some(role) = role {
            self.rename_reference(name, scope, owner, site, role);
        }
    }

    fn arith_call(
        &mut self,
        name: &mut String,
        args: &mut [ArithExpr],
        scope: &Scope,
        owner: ScopeId,
        site: Site,
    ) {
        if args.is_empty()
            && !self.functions.contains(name)
            && crate::resolve::arith_denotation(name).is_none()
        {
            self.rename_reference(name, scope, owner, site, BindingRole::Value);
        }
        self.arith_call_args(name, args, scope, owner);
    }

    fn arith_call_args(
        &mut self,
        name: &str,
        args: &mut [ArithExpr],
        scope: &Scope,
        owner: ScopeId,
    ) {
        let roles = name_operand_roles(name, args.len());
        for (index, arg) in args.iter_mut().enumerate() {
            let role = (!crate::validate::sexpr_arg_is_literal_operand(name, arg))
                .then(|| operand_role(&roles, index));
            self.arith_with_role(arg, scope, owner, role);
        }
    }

    fn arith_parts(&mut self, parts: &mut [ArithExpr], scope: &Scope, owner: ScopeId) {
        for part in parts {
            self.arith(part, scope, owner);
        }
    }
}

/// `A`..`E` and `args`: the names a named function's caller supplies.
fn is_function_input(name: &str) -> bool {
    is_collection_slot(name) || name == "args"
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

/// The names an `attest` command's predicate binds (DD#61): an element's
/// binder, or a map entry's key and value. They are in scope for the whole
/// command and shadow an enclosing binding of the same name. Shared with
/// `validate`, which rebuilds this scope before resolution has run.
pub(crate) fn predicate_binders(c: &Command) -> Vec<String> {
    let Some((form, _)) =
        classify_attest(&c.args).filter(|_| crate::type_check::expr_to_name(&c.name) == "attest")
    else {
        return vec![];
    };
    attest_binders(form)
        .into_iter()
        .filter(|binder| local_name(binder))
        .collect()
}

fn attest_binders(form: AttestForm<'_>) -> Vec<String> {
    match form {
        AttestForm::Scalar { .. } => vec![],
        AttestForm::Indexed { binder, .. } => vec![binder.to_string()],
        AttestForm::Map { key, val, .. } => vec![key.to_string(), val.to_string()],
    }
}

fn rename_command_operands(
    c: &mut Command,
    scope: &Scope,
    functions: &HashSet<String>,
) -> Vec<(usize, BindingRole)> {
    let name = crate::type_check::expr_to_name(&c.name);
    let roles = command_name_operands(c, &name);
    if functions.contains(&name) && roles.is_empty() {
        return rename_collection_args(&mut c.args, scope);
    }
    rename_name_operands(&mut c.args, &roles, scope);
    roles
}

fn rename_name_operands(args: &mut [Expr], roles: &[(usize, BindingRole)], scope: &Scope) {
    for &(i, _) in roles {
        if let Some(arg) = args.get_mut(i) {
            rename_name_operand(arg, scope);
        }
    }
}

fn command_name_operands(c: &Command, name: &str) -> Vec<(usize, BindingRole)> {
    if name == "slice" && c.slice_operands().is_none() {
        return vec![];
    }
    name_operand_roles(name, c.args.len())
}

fn name_operand_roles(name: &str, count: usize) -> Vec<(usize, BindingRole)> {
    use BindingRole::*;
    let last = count.checked_sub(1);
    match name {
        "read" | "readline" | "argv" => last.map(|index| (index, Target)).into_iter().collect(),
        "match" | "matchall" if count == 3 => vec![(2, Target)],
        "keys" => keys_operand_roles(count),
        "slice" if matches!(count, 3 | 4) => vec![(0, Container), (count - 1, Target)],
        "glob" | "rglob" => vec![(0, Target)],
        "len" | "join" => vec![(0, Container)],
        "unset" => (0..count).map(|index| (index, Target)).collect(),
        "attest" => attest_operand_roles(count),
        _ => vec![],
    }
}

fn keys_operand_roles(count: usize) -> Vec<(usize, BindingRole)> {
    let mut roles: Vec<_> = (0..count)
        .map(|index| (index, BindingRole::Target))
        .collect();
    if let Some((_, role)) = roles.first_mut() {
        *role = BindingRole::Container;
    }
    roles
}

fn attest_operand_roles(count: usize) -> Vec<(usize, BindingRole)> {
    let Some(subject) = count.checked_sub(2) else {
        return vec![];
    };
    let mut roles: Vec<_> = (0..subject)
        .map(|index| (index, BindingRole::PredicateBinder))
        .collect();
    roles.push((subject, BindingRole::AttestSubject));
    roles
}

fn operand_role(roles: &[(usize, BindingRole)], index: usize) -> BindingRole {
    roles
        .iter()
        .find(|(position, _)| *position == index)
        .map_or(BindingRole::Value, |(_, role)| *role)
}

fn rename_collection_args(args: &mut [Expr], scope: &Scope) -> Vec<(usize, BindingRole)> {
    let mut roles = Vec::new();
    for (index, arg) in args.iter_mut().enumerate() {
        let Some(name) = collection_arg_name(arg) else {
            continue;
        };
        if let Some(qualified) = scope.get(&name) {
            rename_collection_arg(arg, qualified);
        }
        roles.push((index, BindingRole::CollectionArgument { slot: roles.len() }));
    }
    roles
}

fn rename_collection_arg(arg: &mut Expr, name: &str) {
    let replacement = format!("={name}");
    match &mut arg.kind {
        ExprKind::Literal(word) => *word = replacement,
        ExprKind::Concat(parts) => replace_literal_parts(parts, replacement),
        _ => unreachable!("collection_arg_name accepts only literal words"),
    }
}

fn replace_literal_parts(parts: &mut [Expr], replacement: String) {
    // Rewrite the word without discarding its identified source fragments.
    let (first, rest) = parts
        .split_first_mut()
        .expect("a collection argument is nonempty");
    first.kind = ExprKind::Literal(replacement);
    for part in rest {
        let ExprKind::Literal(word) = &mut part.kind else {
            unreachable!("collection_arg_name accepts only literal word parts");
        };
        word.clear();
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
    use crate::ssa::{SourceBody, SsaInst, SsaProgram, VarRef};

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
        checked_source(OWNERS_SOURCE)
    }

    fn checked_source(text: &str) -> (Program, SourceNames, crate::type_check::CheckedTypes) {
        let (source, diagnostics) = crate::parse::parse(text).unwrap();
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let (bound, names) = resolve(&source, text);
        assert_eq!(resolve(&source, text), (bound.clone(), names.clone()));
        let types = crate::type_check::type_check(&bound).unwrap();
        (bound, names, types)
    }

    const CALL_FACTS_SOURCE: &str = r#"fn leaf {
    echo "$1 $(len A) $(len B) $(len C) $(len D) $(len E)"
}
fn relay { leaf "$1" =E =D =C =B =A }
fn number -> int { return 7 }
fn host {
    array words=(one two)
    int array numbers=(3)
    map labels=([key]=value)
    int map codes=([key]=4)
    array extras=(last)
    relay direct =words =numbers =labels =codes =extras
    str captured=$(leaf nested =extras =codes =labels =numbers =words)
    int local=2
    echo "$captured $(( number + (number) )) $(( (local) )) $(( (strlen number) ))"
}
array shared=(global)
host =shared
echo "$(len shared)"
EXIT { echo $(( (number) )) }
ERR { echo $(( number )) }
"#;

    fn assert_call_references(call: &crate::type_check::CollectionCall, names: &SourceNames) {
        let context = names.node_scopes[&call.source.id.unwrap()];
        for (slot, arg) in call.args.iter().enumerate() {
            let reference = &names.references[&arg.source.id.unwrap()];
            assert_eq!(reference.role, BindingRole::CollectionArgument { slot });
            match arg.binding.unwrap() {
                crate::type_check::SlotBinding::Collection(_) => {
                    assert_eq!(reference.binding, BindingRef::Ordinary(arg.name.clone()));
                }
                crate::type_check::SlotBinding::Forwarded(index) => assert_eq!(
                    reference.binding,
                    BindingRef::Slot {
                        owner: names.scopes[context.0].inputs.unwrap(),
                        index,
                    }
                ),
            }
        }
    }

    #[test]
    fn retained_collection_calls_join_sources_owners_and_types() {
        use crate::type_check::{collection_call_types, CollectionType, SlotBinding};

        let (bound, names, types) = checked_source(CALL_FACTS_SOURCE);
        let functions = crate::function_facts::FunctionFacts::new(&bound);
        let definitions: HashMap<_, _> = bound
            .function_def_sites()
            .map(|(f, _, source)| (f.name.as_str(), source))
            .collect();
        let calls = &types.collection_calls;
        assert_eq!(calls.len(), 8);
        let sources: HashSet<_> = calls.iter().map(|call| call.source.id.unwrap()).collect();
        assert_eq!(sources.len(), calls.len());
        for call in calls {
            assert_eq!(call.definition, definitions[call.callee.as_str()]);
            assert!(functions.classes.contains_key(&call.callee));
            assert_call_references(call, &names);
        }

        let forwarded = calls.iter().find(|call| call.caller == "relay").unwrap();
        assert_eq!(forwarded.callee, "leaf");
        for (slot, arg) in forwarded.args.iter().enumerate() {
            assert_eq!(arg.position, slot + 1);
            assert_eq!(arg.binding, Some(SlotBinding::Forwarded(4 - slot)));
        }
        let expected = [
            (false, VarType::String),
            (true, VarType::Int),
            (true, VarType::String),
            (false, VarType::Int),
            (false, VarType::String),
        ]
        .map(|(is_map, element)| Some(CollectionType { is_map, element }));
        assert_eq!(
            collection_call_types(forwarded, &types.slot_signatures),
            expected
        );
        assert_eq!(types.slot_signatures["leaf"].slots, expected);

        let captured = calls
            .iter()
            .find(|call| call.caller == "host" && call.callee == "leaf")
            .unwrap();
        let capture_owner = names.node_scopes[&captured.source.id.unwrap()];
        assert!(matches!(
            names.scopes[capture_owner.0].kind,
            ScopeKind::Capture { .. }
        ));
        assert_eq!(
            collection_call_types(captured, &types.slot_signatures),
            expected
        );
        assert_eq!(
            functions.classes["number"],
            crate::function_facts::FnClass::Int
        );
        assert_eq!(
            calls.iter().filter(|call| call.callee == "number").count(),
            4
        );
        assert!(calls.iter().all(|call| call.callee != "local"));
        assert_eq!(types.slot_signatures["number"].arity, 0);

        let retained = types.clone();
        private_entry_ssa(&bound, &types);
        assert!(types == retained);
    }

    #[test]
    fn retained_calls_preserve_missing_source_ids() {
        let (bound, _, types) = checked_source(CALL_FACTS_SOURCE);
        let mut unidentified = bound.clone();
        unidentified.walk_source_nodes_mut(&mut |_, source| source.id = None);
        let unidentified = crate::type_check::type_check(&unidentified).unwrap();
        assert_eq!(unidentified.slot_signatures, types.slot_signatures);
        assert_eq!(
            unidentified.collection_calls.len(),
            types.collection_calls.len()
        );
        for (original, call) in types
            .collection_calls
            .iter()
            .zip(&unidentified.collection_calls)
        {
            assert_eq!(call.caller, original.caller);
            assert_eq!(call.callee, original.callee);
            assert_eq!(call.source.id, None);
            assert_eq!(call.source.origin, original.source.origin);
            assert_eq!(call.definition.id, None);
            assert!(call.args.iter().all(|arg| arg.source.id.is_none()));
        }
        assert_eq!(unidentified.operations.len(), types.operations.len());
        for (original, operation) in types.operations.iter().zip(&unidentified.operations) {
            assert_eq!(operation.name, original.name);
            assert_eq!(operation.target, original.target);
            assert_eq!(operation.source.id, None);
            assert_eq!(operation.source.origin, original.source.origin);
        }
    }

    fn operation_commands(bound: &Program) -> HashMap<NodeId, (NodeSource, String)> {
        let mut commands = HashMap::new();
        for body in bound.bodies() {
            walk_scoped_stmts(body, "", &mut |stmt, _| {
                if let StmtKind::Command(command) = &stmt.kind {
                    commands.insert(
                        stmt.source.id.unwrap(),
                        (stmt.source, crate::type_check::expr_to_name(&command.name)),
                    );
                }
            });
        }
        commands
    }

    fn assert_operation_target(
        operation: &crate::type_check::ResolvedOperation,
        names: &SourceNames,
        commands: &HashMap<NodeId, (NodeSource, String)>,
        printf: &str,
    ) -> NodeId {
        use crate::resolve::{ArithDenotation, CommandTarget};
        use crate::ssa::BuiltinCmd;

        let node = operation.source.id.unwrap();
        assert!(names.node_scopes.contains_key(&node));
        if let Some((source, name)) = commands.get(&node) {
            assert_eq!(operation.source, *source);
            assert_eq!(operation.name, *name);
        }
        let expected = match operation.name.as_str() {
            "echo" => CommandTarget::Builtin(BuiltinCmd::Echo),
            "return" => CommandTarget::Builtin(BuiltinCmd::Return),
            "len" => CommandTarget::Builtin(BuiltinCmd::Len),
            "strlen" => CommandTarget::Builtin(BuiltinCmd::Strlen),
            "toupper" => CommandTarget::Builtin(BuiltinCmd::Toupper),
            "getpid" => CommandTarget::Intrinsic(ArithDenotation::Int),
            "leaf" | "relay" | "number" | "host" => CommandTarget::Function,
            name if name == printf => CommandTarget::External,
            name => panic!("unexpected operation {name}"),
        };
        assert_eq!(operation.target, expected);
        node
    }

    #[test]
    fn operation_facts_join_calls_words_and_lexical_contexts() {
        use crate::resolve::CommandTarget;

        let text = format!(
            "{CALL_FACTS_SOURCE}\n\
             int process=$(getpid)\n\
             if (( process > 0 && (getpid) > 0 )) {{ printf '%s\\n' \"$(toupper value)\" }}\n"
        );
        let (mut source, diagnostics) = crate::parse::parse(&text).unwrap();
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let (_, diagnostics) = crate::resolve::resolve_commands(&mut source);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let (bound, names) = resolve(&source, &text);
        let types = crate::type_check::type_check(&bound).unwrap();
        let printf = crate::resolve::resolve_command_path("printf").unwrap();
        let commands = operation_commands(&bound);
        let mut nodes = HashSet::new();
        for operation in &types.operations {
            let node = assert_operation_target(operation, &names, &commands, &printf);
            assert!(nodes.insert(node), "duplicate operation {operation:?}");
        }
        assert!(commands.keys().all(|node| nodes.contains(node)));
        assert_eq!(nodes.len(), commands.len() + 6);
        let calls: Vec<_> = types
            .operations
            .iter()
            .filter(|operation| operation.target == CommandTarget::Function)
            .collect();
        assert_eq!(calls.len(), types.collection_calls.len());
        for call in &types.collection_calls {
            let operation = calls
                .iter()
                .find(|operation| operation.source == call.source)
                .unwrap();
            assert_eq!(operation.name, call.callee);
        }
        assert_eq!(calls.iter().filter(|call| call.name == "number").count(), 4);
        assert_eq!(
            types
                .operations
                .iter()
                .filter(|operation| operation.name == "getpid")
                .count(),
            2
        );
        let retained = types.clone();
        private_entry_ssa(&bound, &types);
        assert!(types == retained);
    }

    const PRIVATE_ENTRY_SOURCE: &str = r#"str shared=global
array external_items=(root)
fn visit {
    str word
    int count
    array items
    int array numbers
    map labels
    int map counts
    if [[ $1 == set ]] {
        word=filled
        count=4
        items=(one)
        numbers=(5)
        labels=([key]=value)
        counts=([key]=6)
    }
    str captured=$(
        str inner
        if [[ $1 == set ]] { inner=inside }
        word=changed
        shared=updated
        A[0]=slot
        str nested=$(str deeper=deep; echo "$deeper $inner $word ${A[0]}")
        echo "[$inner] $nested"
    )
    echo "[$word] $count $(len items) $(len numbers) $(len labels) $(len counts) $captured"
}
fn step -> int {
    int once
    if [[ $1 == again ]] { once=9; return step done }
    return $once
}
fn writer { str stage=stage; echo "$stage" }
fn choose { str choice=chosen; echo "$choice"; return 0 }
visit set =external_items
visit empty =external_items
int result=$(step again)
writer | /bin/cat
writer &
- wait
str written=$(writer)
echo "$written"
if selected=$(choose) { echo "$selected" }
echo "$shared ${external_items[0]} $result"
EXIT { str last=$(str local=bye; echo "$local"); echo "$last" }
"#;

    const REWRITTEN_ENTRY_SOURCE: &str = r#"fn number -> int { return 7 }
str rewritten=$(- echo $(number))
echo "$rewritten"
"#;

    fn private_entry_ssa(program: &Program, types: &crate::type_check::CheckedTypes) -> SsaProgram {
        binding_facts_ssa(program, types, &BindingFacts::default())
    }

    fn binding_facts_ssa(
        program: &Program,
        types: &crate::type_check::CheckedTypes,
        facts: &BindingFacts,
    ) -> SsaProgram {
        let mut resolved = program.clone();
        let (commands, errors) = crate::resolve::resolve_commands(&mut resolved);
        assert!(errors.is_empty(), "{errors:?}");
        let program = &resolved;
        let (ssa, errors) = crate::transform::ir_to_ssa_typed(
            program,
            types,
            facts,
            &std::rc::Rc::new(crate::function_facts::FunctionFacts::new(program)),
            &global_names(program),
            &program_referenced_fds(program),
            &std::rc::Rc::new(commands),
            &SourceNames::default(),
        );
        assert!(errors.is_empty(), "{errors:?}");
        ssa
    }

    fn source_body_entries(program: &Program) -> HashMap<NodeId, (SourceBody, NodeSource)> {
        let mut bodies: HashMap<_, _> = program
            .function_defs()
            .map(|f| {
                (
                    f.body.source.id.unwrap(),
                    (SourceBody::Function, f.body.source),
                )
            })
            .collect();
        for stmt in program.bodies().flat_map(|body| body.iter()) {
            walk_all_exprs(stmt, &mut |expr| {
                if let ExprKind::CommandSubstitution(body) = &expr.kind {
                    bodies.insert(body.source.id.unwrap(), (SourceBody::Capture, body.source));
                }
            });
        }
        bodies
    }

    fn assert_initialization_origin(ssa: &SsaProgram, target: &VarRef, origin: usize) {
        let (block, position) = ssa
            .blocks
            .values()
            .find_map(|block| {
                block
                    .insts
                    .iter()
                    .position(
                        |inst| matches!(inst, SsaInst::Assign { target: t, .. } if t == target),
                    )
                    .map(|position| (block, position))
            })
            .unwrap();
        let marker = block.insts[..position]
            .iter()
            .rev()
            .find_map(|inst| match inst {
                SsaInst::SourceOrigin(id, _) => Some(*id),
                _ => None,
            });
        assert_eq!(marker, Some(Some(origin)));
    }

    #[test]
    fn private_entries_join_source_bodies_and_owned_bindings() {
        let (program, names, types) = checked_source(PRIVATE_ENTRY_SOURCE);
        let bodies = source_body_entries(&program);
        let ssa = private_entry_ssa(&program, &types);
        assert_eq!(ssa.private_initializations.len(), 39);
        // The predicate capture also enters an empty body around its callee.
        assert_eq!(
            ssa.origins
                .iter()
                .filter(|origin| origin.body.is_some())
                .count(),
            19
        );
        for (origin, entry) in ssa
            .origins
            .iter()
            .enumerate()
            .filter_map(|(id, origin)| origin.body.map(|entry| (id, entry)))
        {
            let id = entry.source.id.expect("source body lost its identity");
            let (kind, source) = bodies[&id];
            assert_eq!((entry.kind, entry.source), (kind, source));
            let owner = names.node_scopes[&id];
            let expected: HashSet<_> = names
                .bindings
                .iter()
                .filter(|(_, binding)| binding.owner == owner)
                .map(|(name, _)| name.clone())
                .collect();
            let actual: HashSet<_> = ssa
                .private_initializations
                .iter()
                .filter(|(_, entry)| **entry == origin)
                .map(|(target, _)| target.name.clone())
                .collect();
            assert_eq!(actual, expected, "{:?}", names.scopes[owner.0]);
        }
        for (target, origin) in &ssa.private_initializations {
            let body = ssa.origins[*origin].body.unwrap();
            assert_eq!(
                names.bindings[&target.name].owner,
                names.node_scopes[&body.source.id.unwrap()]
            );
            assert_initialization_origin(&ssa, target, *origin);
        }
    }

    #[test]
    fn private_entries_preserve_rewritten_and_unidentified_bodies() {
        let (mut program, _, types) = checked_source(REWRITTEN_ENTRY_SOURCE);
        let StmtKind::Declaration(declaration) = &program.statements[1].kind else {
            panic!("expected capture declaration");
        };
        let ExprKind::CommandSubstitution(body) =
            &declaration.assignments[0].value.as_ref().unwrap().kind
        else {
            panic!("expected capture body");
        };
        let ssa = private_entry_ssa(&program, &types);
        assert!(ssa.private_initializations.is_empty());
        let captures: Vec<_> = ssa
            .origins
            .iter()
            .filter_map(|origin| origin.body)
            .filter(|entry| entry.kind == SourceBody::Capture)
            .map(|entry| entry.source)
            .collect();
        assert_eq!(captures, [body.source]);
        program.walk_source_nodes_mut(&mut |_, source| source.id = None);
        let unidentified = private_entry_ssa(&program, &types);
        let entries: Vec<_> = unidentified
            .origins
            .iter()
            .filter_map(|origin| origin.body)
            .collect();
        assert!(entries.iter().all(|entry| entry.source.id.is_none()));
        assert_eq!(
            entries
                .iter()
                .map(|entry| (entry.kind, entry.source.origin))
                .collect::<Vec<_>>(),
            ssa.origins
                .iter()
                .filter_map(|origin| origin.body)
                .map(|entry| (entry.kind, entry.source.origin))
                .collect::<Vec<_>>()
        );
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

    fn assert_contexts_cover_source(program: &Program, names: &SourceNames) {
        let expected: std::collections::BTreeSet<_> = source_nodes(&mut program.clone())
            .into_iter()
            .map(|(_, source)| source.id.unwrap())
            .collect();
        assert_eq!(
            names
                .node_scopes
                .keys()
                .copied()
                .collect::<std::collections::BTreeSet<_>>(),
            expected
        );
    }

    const CONTEXT_SOURCE: &str = r#"array labels=(red)
int array counts=(7)
fn alpha {
    const marker=alpha
    str first=$(echo "${args[0]} ${A[0]}")
    str nested=$(str again=$(echo "${args[0]} ${A[0]}"); echo "$again")
    attest item in A [[ -n "$item" ]]
    for word in label { echo "$marker $word $first $nested" }
    int i=0
    for ((; i < 1; i += 1)) { echo "${args[0]} ${A[0]} $i" }
}
fn beta { echo "${args[0]} ${A[0]}" }
alpha one =labels
beta two =counts
EXIT { echo done }
ERR { exit 3 }
"#;

    #[test]
    fn retained_contexts_keep_function_inputs_through_captures_and_predicates() {
        let (bound, names, _) = checked_source(CONTEXT_SOURCE);
        assert_contexts_cover_source(&bound, &names);
        assert_eq!(names.scopes[ScopeId::GLOBAL.0].inputs, None);
        for body in [
            &bound.statements,
            bound.exit_block.as_ref().unwrap(),
            bound.err_block.as_ref().unwrap(),
        ] {
            assert_eq!(names.node_scopes[&body.source.id.unwrap()], ScopeId::GLOBAL);
        }
        for f in bound.function_defs() {
            let owner = function_scope(&names, &f.name);
            assert_eq!(names.node_scopes[&f.body.source.id.unwrap()], owner);
            let mut body = Program {
                statements: f.body.clone(),
                exit_block: None,
                err_block: None,
            };
            for (_, node) in source_nodes(&mut body) {
                let context = names.node_scopes[&node.id.unwrap()];
                assert_eq!(names.scopes[context.0].inputs, Some(owner), "{node:?}");
            }
        }
        let alpha = bound.function_defs().find(|f| f.name == "alpha").unwrap();
        let capture = declaration_capture(&alpha.body[1]);
        let ExprKind::CommandSubstitution(body) = &capture.kind else {
            unreachable!()
        };
        let context = names.node_scopes[&body.source.id.unwrap()];
        assert_eq!(names.scopes[context.0].node, capture.source.id);
        assert_eq!(
            capture_parent(&names, context),
            function_scope(&names, "alpha")
        );
        let StmtKind::Command(attest) = &alpha.body[3].kind else {
            unreachable!()
        };
        let predicate = attest.args.last().unwrap().source.id.unwrap();
        let item = bindings_named(&names, "item");
        assert_eq!(names.node_scopes[&predicate], item[0].1.owner);
        assert_eq!(
            names.scopes[item[0].1.owner.0].node,
            alpha.body[3].source.id
        );
    }

    const SCRATCH_SOURCE: &str = r#"str _left=L _right=R
_value=one
for _word in two { echo "$_word" }
str input=three
read "$input" _parts
fn show {
    str plain=ordinary
    str one=$(str _local=first; echo "$_local")
    str two=$(str _local=second; echo "$_local")
    echo "$plain $one $two"
}
show
echo "$_left $_right $_value $(join _parts ,)"
"#;

    #[test]
    fn collection_argument_resolution_retains_source_nodes() {
        let text = format!(
            "{CONTEXT_SOURCE}\nfn gamma {{ array owncells=(green); alpha inside =owncells }}\ngamma\n"
        );
        let (mut original, diagnostics) = crate::parse::parse(&text).unwrap();
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let (mut bound, names) = resolve(&original, &text);
        crate::type_check::type_check(&bound).unwrap();
        assert_eq!(source_nodes(&mut bound), source_nodes(&mut original));
        assert_contexts_cover_source(&original, &names);
    }

    fn assert_reference(
        names: &SourceNames,
        source: NodeSource,
        binding: BindingRef,
        role: BindingRole,
    ) {
        assert_eq!(
            names.references.get(&source.id.unwrap()),
            Some(&BindingUse { binding, role }),
            "{source:?}"
        );
    }

    fn assert_value_reference(expr: &Expr, function: &str, names: &SourceNames) -> bool {
        let name = match &expr.kind {
            ExprKind::SimpleExpansion(name) | ExprKind::Subscript { name, .. } => name,
            ExprKind::ParameterExpansion(pe) => &pe.name,
            _ => return false,
        };
        let binding = match name.as_str() {
            "args" | "1" | "#" | "@" => BindingRef::Arguments(function_scope(names, function)),
            "A" => BindingRef::Slot {
                owner: function_scope(names, function),
                index: 0,
            },
            _ => BindingRef::Ordinary(name.clone()),
        };
        assert_reference(names, expr.source, binding, BindingRole::Value);
        true
    }

    fn assert_statement_targets(stmt: &Statement, names: &SourceNames) {
        let target = |name: &str, source| {
            assert_reference(
                names,
                source,
                BindingRef::Ordinary(name.into()),
                BindingRole::Target,
            );
        };
        match &stmt.kind {
            StmtKind::Declaration(declaration) => {
                for assignment in &declaration.assignments {
                    target(&assignment.name, assignment.source);
                }
            }
            StmtKind::Assignment(assignment) => target(&assignment.name, stmt.source),
            StmtKind::For(loop_) => target(&loop_.variable, stmt.source),
            StmtKind::ArithTest(a) => {
                walk_arith_nodes(a, &mut |a| assert_arithmetic_target(a, names))
            }
            _ => {}
        }
    }

    fn assert_arithmetic_target(a: &ArithExpr, names: &SourceNames) {
        let var = match &a.kind {
            ArithExprKind::Assign { var, .. }
            | ArithExprKind::CompoundAssign { var, .. }
            | ArithExprKind::PreIncDec { var, .. }
            | ArithExprKind::PostIncDec { var, .. } => var,
            _ => return,
        };
        assert_reference(
            names,
            a.source,
            BindingRef::Ordinary(var.clone()),
            BindingRole::Target,
        );
    }

    #[test]
    fn retained_references_join_values_and_inherited_inputs() {
        for text in [OWNERS_SOURCE, CONTEXT_SOURCE] {
            let (bound, names, _) = checked_source(text);
            let mut reads = 0;
            for body in bound.bodies() {
                walk_scoped_stmts(body, "", &mut |stmt, function| {
                    assert_statement_targets(stmt, &names);
                    walk_own_exprs(stmt, &mut |expr| {
                        reads += usize::from(assert_value_reference(expr, function, &names));
                    });
                });
            }
            assert!(reads > 0);
            let source_ids: HashSet<_> = source_nodes(&mut bound.clone())
                .into_iter()
                .map(|(_, source)| source.id.unwrap())
                .collect();
            assert!(names
                .references
                .keys()
                .all(|node| source_ids.contains(node)));
        }
        let (unknown, diagnostics) = crate::parse::parse("echo $unknown").unwrap();
        assert!(diagnostics.is_empty());
        assert!(resolve(&unknown, "echo $unknown").1.references.is_empty());
        let (mut generated, diagnostics) = crate::parse::parse("int n=1; echo $n").unwrap();
        assert!(diagnostics.is_empty());
        generated.walk_source_nodes_mut(&mut |_, source| source.id = None);
        assert!(resolve(&generated, "int n=1; echo $n")
            .1
            .references
            .is_empty());
    }

    const OPERAND_SOURCE: &str = r#"fn sink { echo "${A[0]} ${B[red]} ${C[0]} ${D[red]} ${E[0]} $1" }
fn forwarding { sink "$1" =A =B =C =D =E }
fn operations {
    str text=red
    array data=(red blue)
    map table=([red]=one)
    int array nums=(7)
    int map numap=([red]=8)
    array final=(last)
    read "$text" selected
    argv 1 incoming
    attest item in incoming [[ -n "$item" ]]
    - match "$text" red matched
    - matchall "$text" red matches
    keys table keylist
    slice data 0 1 portion
    glob paths '/safebash-binding-reference-*'
    rglob regexpaths / '^safebash-binding-reference-nothing$'
    if readline line { attest line [[ -n "$line" ]] }
    int cursor=0
    unset data[$cursor] table[red]
    attest key val in table [[ -n "$key" && -n "$val" ]]
    str raw=12
    attest raw (( number = raw ))
    echo "$number $(join selected ,) $(len incoming) $(len matched) $(len matches) $(len keylist) $(len portion) $(len paths) $(len regexpaths) ${line:!}"
    forwarding '=data' =data =table =nums =numap =final
}
operations
"#;

    fn commands(program: &Program) -> Vec<Command> {
        let mut commands = Vec::new();
        for body in program.bodies() {
            walk_stmt_tree(body, &mut |stmt| {
                if let StmtKind::Command(command) = &stmt.kind {
                    commands.push(command.clone());
                }
            });
        }
        commands
    }

    fn operand_name(expr: &Expr) -> Option<String> {
        collection_arg_name(expr)
            .or_else(|| unset_target(expr).map(|target| target.name.to_string()))
    }

    #[test]
    fn retained_operand_roles_distinguish_bindings_from_data() {
        use BindingRole::*;
        let (bound, names, _) = checked_source(OPERAND_SOURCE);
        let commands = commands(&bound);
        for (operation, index, original, role) in [
            ("read", 1, "selected", Target),
            ("argv", 1, "incoming", Target),
            ("readline", 0, "line", Target),
            ("match", 2, "matched", Target),
            ("matchall", 2, "matches", Target),
            ("keys", 0, "table", Container),
            ("keys", 1, "keylist", Target),
            ("slice", 0, "data", Container),
            ("slice", 3, "portion", Target),
            ("glob", 0, "paths", Target),
            ("rglob", 0, "regexpaths", Target),
            ("join", 0, "selected", Container),
            ("len", 0, "incoming", Container),
            ("unset", 0, "data", Target),
            ("unset", 1, "table", Target),
            ("attest", 0, "item", PredicateBinder),
            ("attest", 1, "incoming", AttestSubject),
            ("attest", 0, "key", PredicateBinder),
            ("attest", 1, "val", PredicateBinder),
            ("attest", 2, "table", AttestSubject),
            ("attest", 0, "raw", AttestSubject),
            ("forwarding", 1, "data", CollectionArgument { slot: 0 }),
            ("forwarding", 2, "table", CollectionArgument { slot: 1 }),
            ("forwarding", 3, "nums", CollectionArgument { slot: 2 }),
            ("forwarding", 4, "numap", CollectionArgument { slot: 3 }),
            ("forwarding", 5, "final", CollectionArgument { slot: 4 }),
        ] {
            let command = commands
                .iter()
                .find(|command| {
                    crate::type_check::expr_to_name(&command.name) == operation
                        && command
                            .args
                            .get(index)
                            .and_then(operand_name)
                            .is_some_and(|name| names.original(&name) == original)
                })
                .unwrap_or_else(|| panic!("missing {operation} operand {index}: {original}"));
            let operand = &command.args[index];
            assert_reference(
                &names,
                operand.source,
                BindingRef::Ordinary(operand_name(operand).unwrap()),
                role,
            );
        }
        assert_function_input_operands(&commands, &names);
        let unset = commands
            .iter()
            .find(|command| crate::type_check::expr_to_name(&command.name) == "unset")
            .unwrap();
        let index = unset_target(&unset.args[0]).unwrap().index.unwrap();
        assert_reference(
            &names,
            index.source,
            BindingRef::Ordinary(bindings_named(&names, "cursor")[0].0.into()),
            Value,
        );
        for command in commands {
            assert!(!names
                .references
                .contains_key(&command.name.source.id.unwrap()));
        }
    }

    fn assert_function_input_operands(commands: &[Command], names: &SourceNames) {
        let call = commands
            .iter()
            .find(|command| crate::type_check::expr_to_name(&command.name) == "forwarding")
            .unwrap();
        assert!(matches!(&call.args[0].kind, ExprKind::SingleQuoted(text) if text == "=data"));
        assert!(!names
            .references
            .contains_key(&call.args[0].source.id.unwrap()));
        let forwarded = commands
            .iter()
            .find(|command| crate::type_check::expr_to_name(&command.name) == "sink")
            .unwrap();
        let owner = function_scope(names, "forwarding");
        for (index, slot) in ["A", "B", "C", "D", "E"].into_iter().enumerate() {
            let operand = &forwarded.args[index + 1];
            assert_eq!(collection_arg_name(operand).as_deref(), Some(slot));
            assert_reference(
                names,
                operand.source,
                BindingRef::Slot { owner, index },
                BindingRole::CollectionArgument { slot: index },
            );
        }
    }

    #[test]
    fn retained_arithmetic_references_follow_operand_denotations() {
        let (bound, names, _) = checked_source(
            r#"fn answer -> int { return 3 }
fn show {
    int n=7
    array items=(x)
    str token=abcd
    echo "$(( n )) $(( (n) )) $(( answer )) $(( (answer) )) $(( (len items) )) $(( (strlen token) )) $(( (strlen ($token)) ))"
}
show"#,
        );
        let arithmetic = arithmetic_values(&bound);
        assert_eq!(arithmetic.len(), 7);
        let n = bindings_named(&names, "n")[0].0;
        for a in &arithmetic[..2] {
            assert_reference(
                &names,
                a.source,
                BindingRef::Ordinary(n.into()),
                BindingRole::Value,
            );
        }
        for a in &arithmetic[2..4] {
            assert!(!names.references.contains_key(&a.source.id.unwrap()));
        }
        let items = bindings_named(&names, "items")[0].0;
        let token = bindings_named(&names, "token")[0].0;
        for (index, binding, role) in [
            (4, items, Some(BindingRole::Container)),
            (5, "token", None),
            (6, token, Some(BindingRole::Value)),
        ] {
            let ArithExprKind::FuncCall { args, .. } = &arithmetic[index].kind else {
                unreachable!()
            };
            assert_arithmetic_operand(&args[0], &names, binding, role);
        }
    }

    fn arithmetic_values(bound: &Program) -> Vec<&ArithExpr> {
        let mut arithmetic = Vec::new();
        for stmt in bound.bodies().flatten() {
            walk_all_exprs(stmt, &mut |expr| {
                if let ExprKind::Arithmetic(a) = &expr.kind {
                    arithmetic.push(a.as_ref());
                }
            });
        }
        arithmetic
    }

    fn assert_arithmetic_operand(
        a: &ArithExpr,
        names: &SourceNames,
        binding: &str,
        role: Option<BindingRole>,
    ) {
        let mut leaves = 0;
        walk_arith_nodes(a, &mut |a| {
            let (ArithExprKind::Var(name) | ArithExprKind::DollarVar(name)) = &a.kind else {
                return;
            };
            leaves += 1;
            assert_eq!(name, binding);
            match role {
                Some(role) => {
                    assert_reference(names, a.source, BindingRef::Ordinary(binding.into()), role)
                }
                None => assert!(!names.references.contains_key(&a.source.id.unwrap())),
            }
        });
        assert_eq!(leaves, 1);
    }

    const ASSIGNMENT_VALUES_SOURCE: &str = r#"fn fill {
    A+=(31)
    A[0]=32
    B=([key]=33)
    B[key]=34
    C+=(word)
    C[0]=text
    D=([key]=label)
    D[key]=tail
    echo "${A[0]} ${B[key]} ${C[0]} ${D[key]}"
}
fn relay { fill =A =B =C =D }
fn inspect {
    int count=007
    count=8
    count+=9
    str literal=010
    word=016
    word=kept
    inferred=$count
    inferred=11
    int array numbers=(12 $inferred)
    int map amounts=([key]=13)
    array words=(key value)
    map converted=@{words:?even}
    map labels=([key]=original)
    relay =numbers =amounts =words =labels
    str capture=$(int inner=14; inner=15; echo "$inner")
    echo "$count $literal $word $inferred ${numbers[0]} ${numbers[1]} ${amounts[key]} ${converted[key]} $capture"
}
inspect
early=$late
late=$((22))
echo "$early $late"
int global=18
EXIT { int ending=19; ending=20; echo "$ending $global" }
"#;

    fn assignment_value_roots(
        program: &Program,
        names: &SourceNames,
        types: &crate::type_check::CheckedTypes,
    ) -> std::collections::BTreeMap<String, Vec<crate::type_check::AssignmentValue>> {
        let mut roots = std::collections::BTreeMap::<_, Vec<_>>::new();
        let mut record = |name: &str, value: &Expr| {
            let interpretation = types.assignment_values[&value.source.id.unwrap()].clone();
            roots
                .entry(names.original(name).to_string())
                .or_default()
                .push(interpretation);
        };
        for body in program.bodies() {
            walk_stmt_tree(body, &mut |stmt| match &stmt.kind {
                StmtKind::Assignment(a) => record(&a.name, &a.value),
                StmtKind::Declaration(d) => d
                    .assignments
                    .iter()
                    .filter_map(|a| a.value.as_ref().map(|value| (&a.name, value)))
                    .for_each(|(name, value)| record(name, value)),
                _ => {}
            });
        }
        roots
    }

    fn assignment_value_words(
        program: &Program,
        names: &SourceNames,
        types: &crate::type_check::CheckedTypes,
    ) -> std::collections::BTreeMap<String, (Option<VarType>, crate::type_check::AssignmentValue)>
    {
        let mut words = std::collections::BTreeMap::new();
        for stmt in program.bodies().flatten() {
            walk_all_exprs(stmt, &mut |expr| {
                let id = expr.source.id.unwrap();
                let Some(value) = types.assignment_values.get(&id) else {
                    return;
                };
                let label = match &expr.kind {
                    ExprKind::Literal(text) => text.clone(),
                    ExprKind::SimpleExpansion(name) => format!("${}", names.original(name)),
                    _ => return,
                };
                assert!(words
                    .insert(label, (types.scalar_types[&id], value.clone()))
                    .is_none());
            });
        }
        words
    }

    #[test]
    fn retained_assignment_values_join_destinations_and_source_types() {
        use crate::type_check::{AssignmentValue, CollectionType};
        let (bound, names, types) = checked_source(ASSIGNMENT_VALUES_SOURCE);
        let int = |integer_literal| AssignmentValue::Scalar {
            target: Some(VarType::Int),
            integer_literal,
        };
        let string = AssignmentValue::Scalar {
            target: Some(VarType::String),
            integer_literal: None,
        };
        let collection = |is_map, element| AssignmentValue::Collection {
            target: Some(CollectionType { is_map, element }),
            from_array: None,
        };
        let int_array = collection(false, VarType::Int);
        let int_map = collection(true, VarType::Int);
        let str_array = collection(false, VarType::String);
        let str_map = collection(true, VarType::String);
        let converted = AssignmentValue::Collection {
            target: Some(CollectionType {
                is_map: true,
                element: VarType::String,
            }),
            from_array: Some(bindings_named(&names, "words")[0].0.to_string()),
        };
        let expected = [
            ("A", vec![int_array.clone(), int(Some(32))]),
            ("B", vec![int_map.clone(), int(Some(34))]),
            ("C", vec![str_array.clone(), string.clone()]),
            ("D", vec![str_map.clone(), string.clone()]),
            ("count", vec![int(Some(7)), int(Some(8)), int(Some(9))]),
            ("literal", vec![string.clone()]),
            ("word", vec![string.clone(), string.clone()]),
            ("inferred", vec![int(None), int(Some(11))]),
            ("numbers", vec![int_array]),
            ("amounts", vec![int_map]),
            ("words", vec![str_array]),
            ("converted", vec![converted]),
            ("labels", vec![str_map]),
            ("capture", vec![string.clone()]),
            ("inner", vec![int(Some(14)), int(Some(15))]),
            ("early", vec![int(None)]),
            ("late", vec![int(None)]),
            ("global", vec![int(Some(18))]),
            ("ending", vec![int(Some(19)), int(Some(20))]),
        ]
        .map(|(name, values)| (name.to_string(), values))
        .into_iter()
        .collect();
        assert_eq!(assignment_value_roots(&bound, &names, &types), expected);

        let mut expected = [
            ("007", 7),
            ("8", 8),
            ("9", 9),
            ("11", 11),
            ("12", 12),
            ("13", 13),
            ("14", 14),
            ("15", 15),
            ("18", 18),
            ("19", 19),
            ("20", 20),
            ("31", 31),
            ("32", 32),
            ("33", 33),
            ("34", 34),
        ]
        .map(|(text, number)| (text.to_string(), (Some(VarType::String), int(Some(number)))))
        .into_iter()
        .collect::<std::collections::BTreeMap<_, _>>();
        for text in [
            "010", "016", "kept", "word", "text", "label", "tail", "original", "key", "value",
        ] {
            expected.insert(text.to_string(), (Some(VarType::String), string.clone()));
        }
        for name in ["count", "inferred", "late"] {
            expected.insert(format!("${name}"), (Some(VarType::Int), int(None)));
        }
        assert_eq!(assignment_value_words(&bound, &names, &types), expected);
        assert_eq!(types.assignment_values.len(), 39);

        let mut unidentified = bound;
        unidentified.walk_source_nodes_mut(&mut |_, source| source.id = None);
        assert!(crate::type_check::type_check(&unidentified)
            .unwrap()
            .assignment_values
            .is_empty());
    }

    const NUMERIC_INPUTS_SOURCE: &str = r#"fn number -> int {
    int returned=0
    return ${returned:-0x10}
}
fn converted_status {
    str status_text=0
    return $(( ${status_text:-3} ))
}
fn forward_status { return ${early:?required} }
fn unused_sinks { - wait -0003; fail +0009 }
fn convert {
    int a=$(( ${A[0]:-0xff} ))
    int b=${B[0]:-0b10}
    int c=$(( ${C[key]:-0o10} ))
    int d=${D[key]:-0x20}
    echo "$a $b $c $d"
}
fn relay { convert =A =B =C =D }
array words=(alpha beta)
int array values=(0 6)
int array copied=(@{values:-0b111} 5)
map text=([key]=bad)
int map counts=([key]=0)
relay =words =values =text =counts
int zero=0
int picked=${zero:-0b11}
int boundary=${zero:-9223372036854775807}
int keep=${picked:?0x99}
int result=$(number)
str empty=""
str nested=$(int local_default=0; echo "${local_default:-0o12}")
echo "$keep $boundary $result $nested ${empty:-0o13} $(( copied[0] ))"
echo "$(( (strlen ${empty:-0xff}) ))"
slice words 0000 +0001 selected
slice words $zero $picked typed_selected
echo "$(join selected ,)" "$(join typed_selected ,)"
int loopnum=0
for loopnum in 007 -0002 003 { echo "$loopnum" }
for rendered in 003 010 { echo "$rendered" }
for integer_cell in @values { echo "$integer_cell" }
str seventh=$(arg 0007 absent)
attest seventh [[ $seventh == absent ]]
echo "$seventh"
early=$late
late=$((0))
if converted_status { echo converted-ok }
if forward_status { echo forward-ok }
EXIT { int final=0; echo "${final:-0b100}" }
ERR { exit -0004 }
exit 0
"#;

    type NumericValueFact = (
        Option<VarType>,
        Option<crate::type_check::IntegerOperand>,
        Option<i64>,
    );

    fn numeric_word_label(expr: &Expr, names: &SourceNames) -> String {
        match &expr.kind {
            ExprKind::Literal(text) => text.clone(),
            ExprKind::SimpleExpansion(name) => format!("${}", names.original(name)),
            ExprKind::ParameterExpansion(pe) => format!("${{{}}}", names.original(&pe.name)),
            ExprKind::Arithmetic(_) => "$((...))".to_string(),
            _ => panic!("unexpected numeric fact carrier: {expr:?}"),
        }
    }

    fn numeric_value_facts(
        program: &Program,
        names: &SourceNames,
        types: &crate::type_check::CheckedTypes,
    ) -> std::collections::BTreeMap<String, Vec<NumericValueFact>> {
        let mut words = std::collections::BTreeMap::<_, Vec<_>>::new();
        let mut seen = std::collections::HashSet::new();
        for stmt in program.bodies().flatten() {
            walk_all_exprs(stmt, &mut |expr| {
                let id = expr.source.id.unwrap();
                let integer = types.integer_operands.get(&id).copied();
                let default = types.checked_defaults.get(&id).copied();
                if let (None, None) = (integer, default) {
                    return;
                }
                assert!(seen.insert(id));
                words
                    .entry(numeric_word_label(expr, names))
                    .or_default()
                    .push((types.scalar_types[&id], integer, default));
            });
        }
        assert_eq!(
            seen.len(),
            types.integer_operands.len() + types.checked_defaults.len()
        );
        words
    }

    fn for_binding_facts(
        program: &Program,
        names: &SourceNames,
        types: &crate::type_check::CheckedTypes,
    ) -> std::collections::BTreeMap<String, (VarType, Vec<Option<VarType>>)> {
        let mut bindings = std::collections::BTreeMap::new();
        for body in program.bodies() {
            walk_stmt_tree(body, &mut |stmt| {
                let StmtKind::For(f) = &stmt.kind else {
                    return;
                };
                let binding_type = types.for_bindings[&stmt.source.id.unwrap()];
                assert_eq!(binding_type, types.vars[&f.variable]);
                let word_types = f
                    .words
                    .iter()
                    .map(|word| types.scalar_types[&word.source.id.unwrap()])
                    .collect();
                assert!(bindings
                    .insert(
                        names.original(&f.variable).to_string(),
                        (binding_type, word_types)
                    )
                    .is_none());
            });
        }
        assert_eq!(bindings.len(), types.for_bindings.len());
        bindings
    }

    #[test]
    fn retained_numeric_inputs_preserve_word_types_and_checked_admissions() {
        use crate::type_check::IntegerOperand::{Literal, TypedValue};
        let (bound, names, types) = checked_source(NUMERIC_INPUTS_SOURCE);
        let literal = |value| vec![(Some(VarType::String), Some(Literal(value)), None)];
        let default = |value| vec![(Some(VarType::String), None, Some(value))];
        let integer = vec![(Some(VarType::Int), Some(TypedValue), None)];
        let expected = [
            ("${returned}", integer.clone()),
            ("$((...))", integer.clone()),
            ("3", default(3)),
            ("${early}", integer.clone()),
            ("-0003", literal(-3)),
            ("+0009", literal(9)),
            ("0x10", default(16)),
            ("0xff", vec![(Some(VarType::String), None, Some(255)); 2]),
            ("0b10", default(2)),
            ("0o10", default(8)),
            ("0x20", default(32)),
            ("0b11", default(3)),
            ("9223372036854775807", default(i64::MAX)),
            ("0o12", default(10)),
            ("0000", literal(0)),
            ("+0001", literal(1)),
            ("007", literal(7)),
            ("-0002", literal(-2)),
            ("003", literal(3)),
            ("$zero", integer.clone()),
            ("$picked", integer),
            ("0007", literal(7)),
            ("0b100", default(4)),
            ("0b111", default(7)),
            ("-0004", literal(-4)),
            ("0", literal(0)),
        ]
        .map(|(label, facts)| (label.to_string(), facts))
        .into_iter()
        .collect();
        assert_eq!(numeric_value_facts(&bound, &names, &types), expected);
        assert_eq!(
            for_binding_facts(&bound, &names, &types),
            [
                (
                    "loopnum".to_string(),
                    (
                        VarType::Int,
                        vec![
                            Some(VarType::String),
                            Some(VarType::String),
                            Some(VarType::String)
                        ]
                    )
                ),
                (
                    "rendered".to_string(),
                    (
                        VarType::String,
                        vec![Some(VarType::String), Some(VarType::String)]
                    )
                ),
                (
                    "integer_cell".to_string(),
                    (VarType::String, vec![Some(VarType::String)])
                ),
            ]
            .into_iter()
            .collect()
        );

        let mut unidentified = bound;
        unidentified.walk_source_nodes_mut(&mut |_, source| source.id = None);
        let unidentified = crate::type_check::type_check(&unidentified).unwrap();
        assert!(unidentified.integer_operands.is_empty());
        assert!(unidentified.checked_defaults.is_empty());
        assert!(unidentified.for_bindings.is_empty());

        let (bound, names, types) =
            checked_source("int zero=0; echo \"${zero:--9223372036854775808}\"");
        assert_eq!(
            numeric_value_facts(&bound, &names, &types),
            [("-9223372036854775808".to_string(), default(i64::MIN))]
                .into_iter()
                .collect()
        );
    }

    const UNKNOWN_NUMERIC_INPUTS_SOURCE: &str = r#"fn sink {
    int from_arith=$(( ${A[0]:-0x2a} ))
    echo "$from_arith ${A[0]:-fallback}"
    for cell in @A { echo "$cell" }
    return $(( ${A[0]:-7} ))
}
fn dormant { - sink =A }
echo ready
"#;

    #[test]
    fn retained_numeric_inputs_do_not_type_unconstrained_slots() {
        use crate::type_check::IntegerOperand::TypedValue;
        let (bound, names, types) = checked_source(UNKNOWN_NUMERIC_INPUTS_SOURCE);
        assert_eq!(
            numeric_value_facts(&bound, &names, &types),
            [
                (
                    "0x2a".to_string(),
                    vec![(Some(VarType::String), None, Some(42))]
                ),
                (
                    "$((...))".to_string(),
                    vec![(Some(VarType::Int), Some(TypedValue), None)]
                ),
                (
                    "7".to_string(),
                    vec![(Some(VarType::String), None, Some(7))]
                ),
            ]
            .into_iter()
            .collect()
        );
        assert_eq!(
            for_binding_facts(&bound, &names, &types),
            [(
                "cell".to_string(),
                (VarType::String, vec![Some(VarType::String)])
            )]
            .into_iter()
            .collect()
        );
        assert!(!types.slot_signatures.contains_key("dormant"));
        assert_eq!(
            types.slot_signatures["sink"].slots,
            [None; MAX_COLLECTION_SLOTS]
        );
    }

    const ARITHMETIC_INPUTS_SOURCE: &str = r#"fn unit -> int { return 3 }
fn twice -> int { return $(( ${1:-0} * 2 )) }
fn sum -> int {
    int local=2
    int grouped=$(( (local) + local + $local ))
    int cells=$(( A[0] + B["key"] + B["$((local))"] + ${A[0]} + ${B[key]} + ${C[0]:-7} + ${D[key]:?missing} ))
    int words=$(( (len A) + (strlen local) + (strlen ${C[0]:-9}) + (strlen (${D[key]:-9})) + (strlen ${C[$((local))]:-9}) ))
    return $(( grouped + cells + words + unit + (unit) + (twice local) ))
}
fn relay -> int { return sum =A =B =C =D }
fn early {
    copy=$later
    echo $((copy))
    local_copy=$local_later
    local_later=$((9))
    echo $((local_copy))
}
int array ints=(3)
int map codes=([key]=4 [2]=4)
((codes['key'] += 1))
array texts=(5)
map labels=([key]=6)
str input=10
attest input ((converted=input+1))
echo "$converted $(relay =ints =codes =texts =labels)"
later=$((8))
early
int tick=0
for ((tick=0; tick<2; tick+=1)) { echo $((tick)) }
int selector=-1
int reaped=$(( (wait selector) ))
echo $reaped
EXIT { echo $((converted)) }
"#;

    fn arithmetic_input_label(node: &ArithExpr, names: &SourceNames) -> String {
        match &node.kind {
            ArithExprKind::Var(name) => format!("bare {}", names.original(name)),
            ArithExprKind::DollarVar(name) => format!("dollar {}", names.original(name)),
            ArithExprKind::Subscript { name, .. } => format!("cell {}", names.original(name)),
            ArithExprKind::FuncCall { name, .. } => format!("group {}", names.original(name)),
            ArithExprKind::Expansion(expr) => match &expr.kind {
                ExprKind::ParameterExpansion(pe) => format!("import {}", names.original(&pe.name)),
                ExprKind::Subscript { name, .. } => format!("import {}", names.original(name)),
                _ => panic!("unexpected arithmetic import fact: {expr:?}"),
            },
            _ => panic!("unexpected arithmetic input fact: {node:?}"),
        }
    }

    fn arithmetic_input_facts(
        program: &Program,
        names: &SourceNames,
        types: &crate::type_check::CheckedTypes,
    ) -> std::collections::BTreeMap<String, Vec<Option<VarType>>> {
        let mut inputs = std::collections::BTreeMap::<_, Vec<_>>::new();
        let mut seen = std::collections::HashSet::new();
        let mut visit = |node: &ArithExpr| {
            let id = node.source.id.unwrap();
            let Some(ty) = types.arithmetic_inputs.get(&id) else {
                return;
            };
            assert!(seen.insert(id));
            if let ArithExprKind::Expansion(expr) = &node.kind {
                assert_eq!(types.scalar_types[&expr.source.id.unwrap()], *ty);
            }
            inputs
                .entry(arithmetic_input_label(node, names))
                .or_default()
                .push(*ty);
        };
        for body in program.bodies() {
            walk_stmt_tree(body, &mut |stmt| {
                walk_own_arith_roots(stmt, &mut |a| {
                    walk_arith_nodes(a, &mut visit);
                });
            });
        }
        assert_eq!(seen.len(), types.arithmetic_inputs.len());
        inputs
    }

    #[test]
    fn retained_arithmetic_inputs_preserve_crossings_and_word_boundaries() {
        let (bound, names, types) = checked_source(ARITHMETIC_INPUTS_SOURCE);
        let integer = Some(VarType::Int);
        let string = Some(VarType::String);
        let expected = [
            ("bare local", vec![integer; 4]),
            ("dollar local", vec![integer]),
            ("group local", vec![integer]),
            ("cell A", vec![integer]),
            ("cell B", vec![integer; 2]),
            ("import A", vec![integer]),
            ("import B", vec![integer]),
            ("import C", vec![string]),
            ("import D", vec![string]),
            ("import 1", vec![string]),
            ("bare grouped", vec![integer]),
            ("bare cells", vec![integer]),
            ("bare words", vec![integer]),
            ("bare copy", vec![integer]),
            ("bare local_copy", vec![integer]),
            ("bare input", vec![string]),
            ("bare tick", vec![integer; 3]),
            ("bare selector", vec![integer]),
            ("bare converted", vec![integer]),
        ]
        .map(|(label, inputs)| (label.to_string(), inputs))
        .into_iter()
        .collect();
        assert_eq!(arithmetic_input_facts(&bound, &names, &types), expected);

        let mut unidentified = bound;
        unidentified.walk_source_nodes_mut(&mut |_, source| source.id = None);
        let unidentified = crate::type_check::type_check(&unidentified).unwrap();
        assert!(unidentified.arithmetic_inputs.is_empty());
    }

    const UNKNOWN_ARITHMETIC_INPUTS_SOURCE: &str = r#"fn sink -> int {
    return $(( A[0] + ${A[0]:-7} + (len A) + (strlen ${A[0]:-9}) ))
}
fn dormant { - sink =A }
echo ready
"#;

    #[test]
    fn retained_arithmetic_inputs_preserve_unconstrained_slots() {
        let (bound, names, types) = checked_source(UNKNOWN_ARITHMETIC_INPUTS_SOURCE);
        assert_eq!(
            arithmetic_input_facts(&bound, &names, &types),
            [
                ("cell A".to_string(), vec![None]),
                ("import A".to_string(), vec![None]),
            ]
            .into_iter()
            .collect()
        );
        assert!(!types.slot_signatures.contains_key("dormant"));
        assert_eq!(
            types.slot_signatures["sink"].slots,
            [None; MAX_COLLECTION_SLOTS]
        );
    }

    const UNKNOWN_ASSIGNMENTS_SOURCE: &str = r#"fn sink {
    A=(41)
    A[0]=42
    B=([key]=43)
    B[key]=44
    echo "${A[0]} ${B[key]}"
}
fn dormant { sink =A =B }
echo ready
"#;

    #[test]
    fn retained_assignment_values_preserve_unconstrained_destinations() {
        use crate::type_check::AssignmentValue;
        let (bound, names, types) = checked_source(UNKNOWN_ASSIGNMENTS_SOURCE);
        let unknown_value = AssignmentValue::Scalar {
            target: None,
            integer_literal: None,
        };
        let unknown_collection = AssignmentValue::Collection {
            target: None,
            from_array: None,
        };
        let expected = ["A", "B"]
            .map(|name| {
                (
                    name.to_string(),
                    vec![unknown_collection.clone(), unknown_value.clone()],
                )
            })
            .into_iter()
            .collect();
        assert_eq!(assignment_value_roots(&bound, &names, &types), expected);
        let values = types.assignment_values.values();
        assert_eq!(values.len(), 6);
        assert_eq!(values.filter(|value| **value == unknown_value).count(), 4);
        assert!(!types.slot_signatures.contains_key("dormant"));
        assert_eq!(
            types.slot_signatures["sink"].slots,
            [None; MAX_COLLECTION_SLOTS]
        );
    }

    const TYPES_SOURCE: &str = r#"fn integer -> int { return 7 }
fn inspect {
    int declared=5
    str literal=6
    int first=${A[0]}
    int second=${B[key]}
    str third=${C[0]}
    str fourth=${D[key]}
    int defaulted=${first:-9}
    int produced=$(integer)
    str quoted="$produced"
    str buffered=$(echo "$quoted")
    str nested=$(
        int inside=${A[0]}
        str other=${C[0]}
        echo "$inside $other $# $1 ${args[0]}"
    )
    int computed=$(( (strlen 123) + (strlen ($third)) + (len A) ))
    echo "$declared $literal $first $second $third $fourth $defaulted $produced $quoted $buffered $nested $computed"
}
fn relay { inspect data =A =B =C =D }
int array integers=(8)
int map amounts=([key]=9)
array strings=(red)
map descriptions=([key]=blue)
relay =integers =amounts =strings =descriptions
EXIT { int ending=$(integer); echo "$ending" }
"#;

    fn declaration_types(
        program: &Program,
        names: &SourceNames,
        types: &crate::type_check::CheckedTypes,
    ) -> std::collections::BTreeMap<String, Option<VarType>> {
        let mut initializers = std::collections::BTreeMap::new();
        for body in program.bodies() {
            walk_stmt_tree(body, &mut |stmt| {
                let StmtKind::Declaration(d) = &stmt.kind else {
                    return;
                };
                initializers.extend(d.assignments.iter().filter_map(|target| {
                    let value = target.value.as_ref()?;
                    let ty = types.scalar_types.get(&value.source.id.unwrap())?;
                    Some((names.original(&target.name).to_string(), *ty))
                }));
            });
        }
        initializers
    }

    fn assert_known_scalar_words(
        program: &Program,
        types: &crate::type_check::CheckedTypes,
    ) -> usize {
        let mut words = 0;
        for stmt in program.bodies().flatten() {
            walk_all_exprs(stmt, &mut |expr| {
                let scalar = !matches!(
                    expr.kind,
                    ExprKind::Array(_) | ExprKind::AssocArray(_) | ExprKind::Test(_)
                );
                let ty = types.scalar_types.get(&expr.source.id.unwrap());
                assert_eq!(ty.is_some(), scalar);
                assert!(ty.is_none_or(Option::is_some));
                words += usize::from(scalar);
            });
        }
        words
    }

    fn intrinsic_operand_nodes(program: &Program) -> Vec<NodeId> {
        let mut operands = Vec::new();
        for arith in arithmetic_values(program) {
            walk_arith_funccalls(arith, &mut |name, args| {
                if matches!(name, "strlen" | "len") {
                    operands.extend(args.iter().map(|arg| arg.source.id.unwrap()));
                }
            });
        }
        operands
    }

    #[test]
    fn retained_scalar_types_join_scoped_source_and_intrinsic_operands() {
        let (bound, names, types) = checked_source(TYPES_SOURCE);
        let expected = [
            ("declared", VarType::String),
            ("literal", VarType::String),
            ("first", VarType::Int),
            ("second", VarType::Int),
            ("third", VarType::String),
            ("fourth", VarType::String),
            ("defaulted", VarType::Int),
            ("produced", VarType::Int),
            ("quoted", VarType::String),
            ("buffered", VarType::String),
            ("nested", VarType::String),
            ("inside", VarType::Int),
            ("other", VarType::String),
            ("computed", VarType::Int),
            ("ending", VarType::Int),
        ]
        .map(|(name, ty)| (name.to_string(), Some(ty)))
        .into_iter()
        .collect();
        assert_eq!(declaration_types(&bound, &names, &types), expected);
        let declared = bindings_named(&names, "declared")[0].0;
        assert_eq!(types.vars[declared], VarType::Int);

        let words = assert_known_scalar_words(&bound, &types);
        let intrinsic_operands = intrinsic_operand_nodes(&bound);
        assert_eq!(intrinsic_operands.len(), 3);
        assert!(intrinsic_operands
            .iter()
            .all(|node| types.scalar_types[node] == Some(VarType::String)));
        assert_eq!(types.scalar_types.len(), words + intrinsic_operands.len());
        let source_ids: HashSet<_> = source_nodes(&mut bound.clone())
            .into_iter()
            .map(|(_, source)| source.id.unwrap())
            .collect();
        assert!(types
            .scalar_types
            .keys()
            .all(|node| source_ids.contains(node)));

        let mut unidentified = bound;
        unidentified.walk_source_nodes_mut(&mut |_, source| source.id = None);
        assert!(crate::type_check::type_check(&unidentified)
            .unwrap()
            .scalar_types
            .is_empty());
    }

    #[test]
    fn retained_scalar_types_do_not_constrain_unknown_slots() {
        let (bound, names, types) = checked_source(
            r#"fn sink {
    str element=${A[0]}
    str fallback=${A[0]:-fallback}
    str required=${A[0]:?required}
    str rendered="${A[0]}"
    echo "$element $fallback $required $rendered"
}
fn dormant { sink =A }
fn zero { : }
zero"#,
        );
        assert_eq!(
            declaration_types(&bound, &names, &types),
            [
                ("element".to_string(), None),
                ("fallback".to_string(), None),
                ("required".to_string(), None),
                ("rendered".to_string(), Some(VarType::String)),
            ]
            .into_iter()
            .collect()
        );
        assert!(!types.slot_signatures.contains_key("dormant"));
        assert_eq!(
            types.slot_signatures["sink"].slots,
            [None; MAX_COLLECTION_SLOTS]
        );
        let mut unknowns = 0;
        for (node, reference) in &names.references {
            if matches!(reference.binding, BindingRef::Slot { .. })
                && reference.role == BindingRole::Value
            {
                assert_eq!(types.scalar_types[node], None);
                unknowns += 1;
            }
        }
        assert_eq!(unknowns, 4);
    }

    const BINDING_FACTS_SOURCE: &str = r#"const frozen=outer
const _constant_scratch=both
str shared=main
array ordinary=(one)
fn inspect {
    const item=inner
    array _items=(left right)
    str nested=$(const deep=nested; str _value=word; echo "$deep $_value $1 $(len A)")
    echo "$item $nested $(len _items) $(len A)"
}
fn peer { str item=mutable; item=changed; echo "$item" }
inspect argument =ordinary
peer
shared=changed
echo "$frozen $_constant_scratch $shared"
EXIT { const at_exit=bye; shared=exit; echo "$at_exit $shared" }
ERR { const at_err=err; str work=first; work=second; echo "${frozen:!} $at_err $work" }
"#;

    const ERR_BINDING_FACTS_SOURCE: &str = r#"str shared=main
array ordinary=(one)
fn update { shared=changed }
fn append { A+=(two) }
fn observe { echo "$later" }
fn relay { observe }
update
append =ordinary
relay
EXIT { str departing=bye; echo "$departing $shared" }
ERR {
    str work=local
    work=done
    str later=err
    update
    append =ordinary
    departing=changed
    echo "$work $later"
}
echo "$shared $(len ordinary)"
"#;

    #[test]
    fn retained_binding_facts_join_sources_and_drive_lowering() {
        let (bound, names, types) = checked_source(BINDING_FACTS_SOURCE);
        let (mut facts, diagnostics) = crate::validate::check_binding_facts(&bound, &names);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let inspect = bound.function_defs().find(|f| f.name == "inspect").unwrap();
        let ExprKind::CommandSubstitution(nested) = &declaration_capture(&inspect.body[2]).kind
        else {
            panic!("expected nested capture");
        };
        let declarations = [
            &bound.statements[0],
            &bound.statements[1],
            &inspect.body[0],
            &nested[0],
            &bound.exit_block.as_ref().unwrap()[0],
            &bound.err_block.as_ref().unwrap()[0],
        ];
        let expected = declarations
            .map(|stmt| {
                let StmtKind::Declaration(d) = &stmt.kind else {
                    panic!("expected const declaration");
                };
                let target = &d.assignments[0];
                (target.name.clone(), target.source)
            })
            .into_iter()
            .collect();
        assert_eq!(facts.consts, expected);
        assert_eq!(facts.scratch.sites.len(), 3);
        assert!(facts.scratch.contains("_constant_scratch"));
        let items = bindings_named(&names, "item");
        assert_eq!(items.len(), 2);
        assert_eq!(
            items
                .iter()
                .filter(|(name, _)| facts.consts.contains_key(*name))
                .count(),
            1
        );

        // Contradict the AST: lowering must use the checked classification.
        let source = facts.consts.remove("frozen").unwrap();
        facts.consts.insert("shared".into(), source);
        let ssa = binding_facts_ssa(&bound, &types, &facts);
        assert_eq!(ssa.binding_facts, facts);
        let immutable: HashSet<_> = ssa
            .immutable_bindings
            .intersection(&ssa.source_bindings)
            .cloned()
            .collect();
        assert_eq!(
            immutable,
            facts
                .consts
                .keys()
                .chain(facts.scratch.sites.keys())
                .cloned()
                .collect()
        );

        let mut unidentified = bound;
        unidentified.walk_source_nodes_mut(&mut |_, source| source.id = None);
        let (unidentified, diagnostics) =
            crate::validate::check_binding_facts(&unidentified, &names);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert_eq!(unidentified.consts.len(), 6);
        assert!(unidentified
            .consts
            .values()
            .all(|source| source.id.is_none()));
    }

    #[test]
    fn source_scratch_alias_checks_do_not_require_lowering() {
        let cases = [
            r#"fn mutate { A[0]=new }
array _items=(old)
mutate =_items
echo "$(join _items ,)""#,
            r#"fn mutate { B[0]=new; echo "$(len A)" }
fn forward { mutate =B =A }
array ordinary=(keep)
array _items=(old)
forward =_items =ordinary
echo "$(join _items ,)""#,
            r#"fn mutate { unset A[0] }
array _items=(old)
mutate =_items
echo "$(join _items ,)""#,
            r#"fn mutate {
    str output=$(A[0]=new; echo result)
    echo "$output"
}
array _items=(old)
mutate =_items
echo "$(join _items ,)""#,
        ];
        for text in cases {
            for (name, count) in [("_items", 1), ("items", 0)] {
                let source = text.replace("_items", name);
                let (bound, names, _) = checked_source(&source);
                let (_, errors) = crate::validate::check_binding_facts(&bound, &names);
                assert_eq!(
                    errors.iter().map(|error| error.code).collect::<Vec<_>>(),
                    vec!["SB5103"; count],
                    "{source}\n{errors:?}",
                );
                assert!(errors.iter().all(|error| error.message.contains(name)));
            }
        }

        let (bound, names, _) = checked_source(
            r#"fn inspect { echo "$(join A ,)" }
array _items=(old)
inspect =_items"#,
        );
        let (_, errors) = crate::validate::check_binding_facts(&bound, &names);
        assert!(errors.is_empty(), "{errors:?}");
    }

    #[test]
    fn retained_err_imports_are_contextual_and_authoritative() {
        let (bound, names, types) = checked_source(ERR_BINDING_FACTS_SOURCE);
        let (facts, diagnostics) = crate::validate::check_binding_facts(&bound, &names);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let mut ssa = binding_facts_ssa(&bound, &types, &facts);
        assert!(ssa.binding_facts.err_imports.is_none());
        let imports = crate::validate::err_imports(&bound);
        assert_eq!(
            imports,
            ["shared", "ordinary", "later", "departing"]
                .map(str::to_string)
                .into_iter()
                .collect()
        );
        assert!(imports.is_disjoint(&ssa.immutable_bindings));
        ssa.binding_facts.err_imports = Some(imports);
        let errors = crate::terminal::check_err(&ssa);
        assert_eq!(errors.len(), 4, "{errors:?}");
        assert!(errors.iter().all(|error| error.code == "SB5102"));
        assert!(errors
            .iter()
            .any(|error| error.message.contains("`shared`")));

        ssa.binding_facts
            .err_imports
            .as_mut()
            .unwrap()
            .remove("shared");
        let errors = crate::terminal::check_err(&ssa);
        assert_eq!(errors.len(), 3, "{errors:?}");
        assert!(errors
            .iter()
            .all(|error| !error.message.contains("`shared`")));
        ssa.binding_facts.err_imports.as_mut().unwrap().clear();
        assert!(crate::terminal::check_err(&ssa).is_empty());
    }

    #[test]
    #[should_panic(expected = "ERR checking requires retained import identities")]
    fn err_check_requires_retained_imports() {
        let (bound, _, types) = checked_source(BINDING_FACTS_SOURCE);
        crate::terminal::check_err(&private_entry_ssa(&bound, &types));
    }

    #[test]
    fn retained_scratch_sites_join_exact_targets_and_private_bindings() {
        let (bound, names, _) = checked_source(SCRATCH_SOURCE);
        let (scratch, diagnostics) = crate::scratch::collect(&bound, &names);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert_eq!(scratch, crate::scratch::collect(&bound, &names).0);
        assert_eq!(scratch.sites.len(), 7);
        let StmtKind::Declaration(d) = &bound.statements[0].kind else {
            unreachable!()
        };
        for target in &d.assignments {
            assert_eq!(scratch.sites[&target.name].node, target.source.id);
        }
        assert_ne!(scratch.sites["_left"].node, scratch.sites["_right"].node);
        for (name, statement) in [("_value", 1), ("_word", 2), ("_parts", 4)] {
            assert_eq!(
                scratch.sites[name].node,
                bound.statements[statement].source.id
            );
            assert_eq!(scratch.sites[name].span, bound.statements[statement].span);
        }
        let show = bound.function_defs().find(|f| f.name == "show").unwrap();
        let mut private = Vec::new();
        for statement in &show.body[1..3] {
            let ExprKind::CommandSubstitution(body) = &declaration_capture(statement).kind else {
                unreachable!()
            };
            let StmtKind::Declaration(d) = &body[0].kind else {
                unreachable!()
            };
            let target = &d.assignments[0];
            assert_eq!(names.original(&target.name), "_local");
            let site = scratch.sites[&target.name];
            assert!(site.node.is_some());
            assert_eq!(site.node, target.source.id);
            assert_eq!(
                names.node_scopes[&site.node.unwrap()],
                names.bindings[&target.name].owner
            );
            private.push(site.node);
        }
        assert_ne!(private[0], private[1]);
        let plain = bindings_named(&names, "plain");
        assert!(plain[0].0.starts_with('_'));
        assert!(!scratch.contains(plain[0].0));
    }

    #[test]
    fn source_correspondence_survives_command_and_lexical_resolution() {
        let text = format!("{OWNERS_SOURCE}printf '%s\\n' \"$g\"\n");
        let (mut original, _) = crate::parse::parse(&text).unwrap();
        let before = source_nodes(&mut original);
        let (mut repeated, _) = crate::parse::parse(&text).unwrap();
        assert_eq!(source_nodes(&mut repeated), before);

        let mut resolved = original.clone();
        let (_, diagnostics) = crate::resolve::resolve_commands(&mut resolved);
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
        assert_contexts_cover_source(&bound, &names);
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
