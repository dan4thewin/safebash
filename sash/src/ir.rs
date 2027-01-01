//! safebash intermediate representation.
//!
//! The parser builds this source-shaped AST before validation and SSA.
//!
//! Design principles:
//!   - Every accepted source construct has a corresponding node.
//!   - The IR is a tree, not a graph (SSA adds edges later).
//!   - String data is owned — the IR is independent of the source text.
//!   - Spans are preserved for error reporting.

/// Source location for error reporting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Span {
    pub line: usize, // 1-based
    pub col: usize,  // 1-based
}

impl Span {
    pub fn new(line: usize, col: usize) -> Self {
        Self { line, col }
    }
}

/// Identity within one parsed program, independent of spelling or location.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(pub usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceOrigin {
    /// Half-open source extent; columns count bytes, as diagnostic spans do.
    Exact {
        start: Span,
        end: Span,
    },
    Enclosing(Span),
    Generated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NodeSource {
    pub id: Option<NodeId>,
    pub origin: SourceOrigin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SourceNodeKind {
    Body,
    Statement,
    Expression,
    Arithmetic,
    Test,
    DeclarationTarget,
    Parameter,
}

#[derive(Debug, Clone)]
pub struct Node<K> {
    pub kind: K,
    pub span: Span,
    pub source: NodeSource,
}

// Source metadata does not participate in the carriers' structural equality.
impl<K> Node<K> {
    pub fn new(kind: K, span: Span) -> Self {
        Self {
            kind,
            span,
            source: NodeSource {
                id: None,
                origin: SourceOrigin::Enclosing(span),
            },
        }
    }

    pub fn generated(kind: K) -> Self {
        Self {
            kind,
            span: Span::default(),
            source: NodeSource {
                id: None,
                origin: SourceOrigin::Generated,
            },
        }
    }

    pub fn with_origin(mut self, origin: SourceOrigin) -> Self {
        self.source.origin = origin;
        self
    }
}

impl Expr {
    pub(crate) fn literal_glob(&self) -> Option<&str> {
        match &self.kind {
            ExprKind::Literal(s) if s.contains('*') => Some(s),
            _ => None,
        }
    }

    /// Shorthand: literal string expression.
    pub fn literal(s: impl Into<String>, span: Span) -> Self {
        Expr::new(ExprKind::Literal(s.into()), span)
    }

    /// Shorthand: parameter expansion with operator.
    pub fn param(
        name: impl Into<String>,
        operator: Option<&str>,
        operand: Option<Box<Expr>>,
        span: Span,
    ) -> Self {
        Expr::new(
            ExprKind::ParameterExpansion(ParameterExpansion {
                name: name.into(),
                operator: operator.map(|s| s.to_string()),
                operand,
                index: None,
                taint_off: false,
            }),
            span,
        )
    }

    /// The command-substitution bodies this expression owns directly: the
    /// per-expression half of [`Statement::cmdsub_bodies`], for a statement
    /// whose expressions do not all run at one time — a declaration evaluates
    /// and binds each initializer before it evaluates the next.
    pub fn cmdsub_bodies(&self) -> Vec<&[Statement]> {
        self.captures()
            .into_iter()
            .map(Capture::statements)
            .collect()
    }

    /// The `$( … )` captures behind [`Self::cmdsub_bodies`], for an analysis
    /// that reads a capture's one producer rather than walking its statements.
    pub(crate) fn captures(&self) -> Vec<&Capture> {
        let mut captures = Vec::new();
        walk_expr_tree(self, &mut |e| push_capture(e, &mut captures));
        captures
    }
}

/// The collection behind a whole splat operand, including dispositions.
/// Quoted `@a` is literal text; retired quoted bracket splats reject at parse.
pub(crate) fn splat_collection_name(kind: &ExprKind) -> Option<&str> {
    let ExprKind::ParameterExpansion(pe) = kind else {
        return None;
    };
    pe.operator
        .as_deref()
        .is_some_and(|op| op.starts_with("arrvals"))
        .then_some(pe.name.as_str())
}

/// Which wrappers [`Statement::peel_wrappers`] looks through. Each view is
/// the shape one family of classifiers asks about, and all three share that
/// one loop, so no classifier needs a private peel:
///
/// - `Value` looks through `-` only: what a capture binds (DD#55 —
///   suppression changes checking, not what runs or what it yields).
///   [`value_command`] says why a redirect stays.
/// - `Predicate` looks through `!` and a redirect: the call whose status a
///   condition tests. A `-` stays, because what a suppressed call means where
///   its status is consumed is for the suppression rules to say (SB4076).
/// - `Stage` looks through all three: what a pipeline stage, or a capture's
///   producer, runs.
#[derive(Clone, Copy)]
enum WrapperView {
    Value,
    Predicate,
    Stage,
}

/// The last statement of a condition supplies its truth value (DD#74), so
/// that is the operand [`Statement::for_each_introduced_predicate_call`]
/// visits.
fn visit_condition_calls<'a>(
    cond: &'a [Statement],
    visit: &mut impl FnMut(&'a Statement, &'a Command),
) {
    if let Some(last) = cond.last() {
        last.for_each_predicate_call(visit);
    }
}

impl Statement {
    /// Shorthand: a simple command with name and args.
    pub fn command(name: Expr, args: Vec<Expr>, span: Span) -> Self {
        Statement::new(
            StmtKind::Command(Command {
                source_name: None,
                name,
                args,
                best_effort: false,
            }),
            span,
        )
    }

    /// In-process success for synthetic conditions and list placeholders.
    pub fn true_cmd(span: Span) -> Self {
        Self::command(Expr::literal(":", span), vec![], span)
    }

    /// Return all nested statement bodies (for generic recursion).
    ///
    /// This returns slices of child statements — NOT the statement itself.
    /// Use this as a default recursion mechanism in analyses that only need
    /// custom handling for specific StmtKind variants.
    ///
    /// **A capture's producer is one of these**, as a one-statement slice: it
    /// is a statement (DD#139), and every statement rule applies to it.
    /// Capture contents were once reachable only from the *expression* side
    /// ([`walk_expr_tree`] descended through `CommandSubstitution`), which
    /// left 42 of the 45 statement walkers in `validate.rs` blind to them:
    /// `$(unset zz)` and `$(break)` and `$(for args in …)` were accepted in
    /// silence, `$(mapfile -m q)` slipped past its DD#99 retirement, and
    /// `$(signal INT ignore)` reached a transform that had been promised a
    /// validated signal number and panicked on it. SB5113 now refuses all of
    /// those but the retired `mapfile`, which meets its rule here.
    ///
    /// The two sides are exclusive on purpose. `walk_expr_tree` stops at the
    /// substitution node, so a producer's expressions are reached exactly once
    /// — through this recursion — and a diagnostic raised from an expression
    /// callback is emitted once, not depth+1 times (journal 308).
    pub fn child_bodies(&self) -> Vec<&[Statement]> {
        let mut bodies = self.structural_bodies();
        bodies.extend(self.cmdsub_bodies());
        bodies
    }

    /// The producers of the captures this statement owns directly, each as a
    /// one-statement slice.
    ///
    /// Split out of [`Self::child_bodies`] for the analyses that must tell the
    /// two apart: a value intrinsic is legal as a capture's producer and as no
    /// statement, so `validate` needs to know where a statement came from.
    /// Everything else wants `child_bodies`.
    ///
    /// A `$( … $( … ) … )` yields only the outer producer: the inner capture
    /// belongs to the outer producer's own words, and is reached when the
    /// recursion gets there.
    pub fn cmdsub_bodies(&self) -> Vec<&[Statement]> {
        self.captures()
            .into_iter()
            .map(Capture::statements)
            .collect()
    }

    /// The `$( … )` captures behind [`Self::cmdsub_bodies`], for an analysis
    /// that reads a capture's one producer rather than walking its statements.
    pub(crate) fn captures(&self) -> Vec<&Capture> {
        let mut captures = Vec::new();
        walk_own_exprs(self, &mut |e| push_capture(e, &mut captures));
        captures
    }

    /// The bodies named by this statement's own syntax — an `if` arm, a loop
    /// body, a function body. The other half of [`Self::child_bodies`].
    pub fn structural_bodies(&self) -> Vec<&[Statement]> {
        match &self.kind {
            StmtKind::If(i) => Self::if_child_bodies(i),
            StmtKind::While(w) => vec![&w.condition, &w.body],
            StmtKind::CFor(f) => vec![&f.init, &f.condition, &f.body, &f.update],
            StmtKind::For(f) => vec![&f.body],
            StmtKind::Case(c) => c.items.iter().map(|item| item.body.as_slice()).collect(),
            StmtKind::Function(f) => vec![&f.body],
            StmtKind::Pipeline(p) => vec![&p.commands],
            StmtKind::Redirected(r) => vec![std::slice::from_ref(r.body.as_ref())],
            StmtKind::List(l) => vec![
                std::slice::from_ref(l.left.as_ref()),
                std::slice::from_ref(l.right.as_ref()),
            ],
            StmtKind::Group(g) => vec![&g.body],
            StmtKind::Suppressed(inner)
            | StmtKind::ReturnProducer(inner)
            | StmtKind::Negated(inner) => {
                vec![std::slice::from_ref(inner.as_ref())]
            }
            StmtKind::Assignment(_)
            | StmtKind::Declaration(_)
            | StmtKind::Command(_)
            | StmtKind::ArithTest(_) => vec![],
        }
    }

    /// DD#122: does this pipeline final stage contain a reader the pipe binds
    /// to?
    ///
    /// A pipeline delivers its data to the final stage one of two ways: a
    /// *forked* stage inherits the pipe as fd 0, or a reader running in the
    /// *parent* is pointed at the pipe's read end. A `while` final stage runs
    /// in the parent on purpose — `cmd | while readline v; do (( n = n + 1 ));
    /// done` leaves `n` set where bash loses it — so the pipe reaches such a
    /// stage only through a `readline` or a `read` in its
    /// [reader scope](Self::find_in_reader_scope).
    pub fn binds_a_pipe_reader(&self) -> bool {
        self.find_in_reader_scope(&|s| s.is_pipe_reader().then_some(()))
            .is_some()
    }

    /// DD#122: a redirected reader in this final stage's reader scope, as its
    /// span and its name. Lowering suspends the loop's binding across every
    /// redirect, whatever its descriptor, so such a reader reads its own stdin,
    /// or what the redirect names, rather than the pipe: the redirect takes
    /// the pipe's place. The parser refuses it (SB4077).
    pub(crate) fn redirected_pipe_reader(&self) -> Option<(Span, &str)> {
        self.find_in_reader_scope(&|s| match &s.kind {
            StmtKind::Redirected(r) => r.body.pipe_reader_name().map(|name| (s.span, name)),
            _ => None,
        })
    }

    /// The first answer `visit` gives in this final stage's reader scope: the
    /// statements whose `readline` or `read` the pipe binds to.
    ///
    /// The scope does NOT extend into a nested multi-stage `Pipeline`, a
    /// `Function` definition, or a `Redirected` body: a reader in any of those
    /// binds to something else (that pipeline's own pipe, a later call, the
    /// redirect). `visit` sees each boundary itself before the walk stops
    /// there, so a redirected reader is found without entering its redirect.
    ///
    /// A one-command pipeline is no boundary. It is `parse_negated`'s `!`
    /// sugar, which lowering runs in place (`lower_pipeline_body`), so
    /// `until ! readline x` reads the pipe. Neither is a background job, which
    /// cannot hold a reader at all (SB4024). Lowering's lexical reader binding
    /// follows these same scope boundaries; it is suspended across calls,
    /// captures, redirects and forked children.
    fn find_in_reader_scope<'a, T>(
        &'a self,
        visit: &dyn Fn(&'a Statement) -> Option<T>,
    ) -> Option<T> {
        if let Some(found) = visit(self) {
            return Some(found);
        }
        match &self.kind {
            StmtKind::Pipeline(p) if p.commands.len() > 1 => None,
            StmtKind::Function(_) | StmtKind::Redirected(_) => None,
            _ => self
                .structural_bodies()
                .into_iter()
                .flatten()
                .find_map(|s| s.find_in_reader_scope(visit)),
        }
    }

    /// The two DD#99 readers that consume a pipe in the parent process:
    /// `readline NAME` (one line → scalar) and `read ARRAY` (NUL-split).
    /// `read SRC ARRAY` is not one: it splits a value and reads nothing
    /// ([`Command::is_value_split`]).
    pub(crate) fn is_pipe_reader(&self) -> bool {
        self.pipe_reader_name().is_some()
    }

    /// [`Self::is_pipe_reader`]'s command name, `readline` or `read`.
    pub(crate) fn pipe_reader_name(&self) -> Option<&str> {
        let StmtKind::Command(c) = &self.kind else {
            return None;
        };
        match &c.name.kind {
            ExprKind::Literal(n) if n == "readline" => Some(n),
            ExprKind::Literal(n) if n == "read" && !c.is_value_split() => Some(n),
            _ => None,
        }
    }

    /// A pipeline stage's `-` (DD#55) and `!` (DD#70) marks, peeled: the
    /// statement beneath them, whether the stage is suppressed, and whether it
    /// is negated. A stage carries at most one of them — the parser refuses
    /// `- !` and `! -` alike (SB4019) — but the peel does not rely on that.
    pub fn stage_marks(&self) -> (&Statement, bool, bool) {
        let (mut cur, mut suppressed, mut negated) = (self, false, false);
        loop {
            match &cur.kind {
                StmtKind::Suppressed(inner) => {
                    suppressed = true;
                    cur = inner;
                }
                StmtKind::Negated(inner) => {
                    negated = true;
                    cur = inner;
                }
                _ => return (cur, suppressed, negated),
            }
        }
    }

    /// The statement a pipeline stage actually runs, beneath its `-` / `!`
    /// marks and its redirect. **Every stage classifier peels through this**,
    /// and so does every classifier of what a capture's producer runs.
    /// Private copies of this loop once hid suppressed external producers
    /// from both taint passes, and let `$(a | ! b >f)` abandon its capture
    /// without SB4075. DD#127 now taints every pipe read, but stage
    /// resolution and grammar checks still need the same underlying command.
    pub fn stage_body(&self) -> &Statement {
        self.peel_wrappers(WrapperView::Stage).0
    }

    /// [`Self::stage_body`] with the redirects it looks through, for a
    /// classifier that judges those as well as the command beneath them.
    pub(crate) fn stage_body_and_redirects(&self) -> (&Statement, Vec<&Redirect>) {
        self.peel_wrappers(WrapperView::Stage)
    }

    /// The command a capture's producer runs, beneath its `-` or `!`, a `!`'s
    /// one-stage pipeline and its redirect, for DD#139 rule 6's rewrite of
    /// `exec f …` to `f …` and for undoing it.
    pub(crate) fn producer_command_mut(&mut self) -> Option<&mut Command> {
        match &mut self.kind {
            StmtKind::Suppressed(inner) | StmtKind::Negated(inner) => inner.producer_command_mut(),
            StmtKind::Redirected(r) => r.body.producer_command_mut(),
            StmtKind::Pipeline(p) if p.commands.len() == 1 => p.commands[0].producer_command_mut(),
            StmtKind::Command(c) => Some(c),
            _ => None,
        }
    }

    /// Immutable mirror of [`Self::producer_command_mut`].
    pub(crate) fn producer_command(&self) -> Option<&Command> {
        match &self.kind {
            StmtKind::Suppressed(inner) | StmtKind::Negated(inner) => inner.producer_command(),
            StmtKind::Redirected(r) => r.body.producer_command(),
            StmtKind::Pipeline(p) if p.commands.len() == 1 => p.commands[0].producer_command(),
            StmtKind::Command(c) => Some(c),
            _ => None,
        }
    }

    /// Whether a capture producer's own `-` or `!` consumes the status it
    /// returns ([`Self::producer_status_mark`]).
    pub(crate) fn producer_status_consumed(&self) -> bool {
        self.producer_status_mark().is_some()
    }

    /// The `-` or `!` with which a capture producer consumes the status it
    /// returns, beneath the wrappers [`Self::producer_command_mut`] looks
    /// through. SB4019 refuses `-` and `!` on one stage, so at most one is
    /// present.
    pub(crate) fn producer_status_mark(&self) -> Option<&'static str> {
        match &self.kind {
            StmtKind::Suppressed(_) => Some("-"),
            StmtKind::Negated(_) => Some("!"),
            StmtKind::Pipeline(p) if p.negated => Some("!"),
            StmtKind::Pipeline(p) if p.commands.len() == 1 => p.commands[0].producer_status_mark(),
            StmtKind::Redirected(r) => r.body.producer_status_mark(),
            _ => None,
        }
    }

    /// The call a condition tests, beneath its `!` and its redirect
    /// ([`WrapperView`]'s `Predicate`).
    pub(crate) fn predicate_body(&self) -> &Statement {
        self.peel_wrappers(WrapperView::Predicate).0
    }

    /// DD#74: each call whose status a boolean context consumes when this
    /// statement is one of its operands — beneath `!` and a redirect
    /// ([`Self::predicate_body`]) and through both operands of `&&`/`||`.
    /// `visit` also gets the call's own statement, for its span.
    pub(crate) fn for_each_predicate_call<'a>(
        &'a self,
        visit: &mut impl FnMut(&'a Statement, &'a Command),
    ) {
        let body = self.predicate_body();
        match &body.kind {
            StmtKind::Command(c) => visit(body, c),
            StmtKind::Pipeline(p) if p.negated && p.commands.len() == 1 => {
                p.commands[0].for_each_predicate_call(visit);
            }
            StmtKind::List(l) if matches!(l.op, ListOp::And | ListOp::Or) => {
                l.left.for_each_predicate_call(visit);
                l.right.for_each_predicate_call(visit);
            }
            _ => {}
        }
    }

    /// [`Self::for_each_predicate_call`] over the boolean contexts this
    /// statement introduces (DD#74): the last statement of each `if`, `elif`,
    /// `while`, `until` and C-`for` condition, a `!` operand, and the left
    /// operand of an `&&`/`||` statement. Inside a condition the whole list
    /// is consumed, last clause included; a statement's own tail is not,
    /// since nothing branches on it (DG 2026-09-07), and a middle clause is
    /// reached through the left operand's list.
    ///
    /// Callers visit every statement (`walk_stmt_tree`) and must tolerate
    /// repeats: the call in `if ! f` is reached through the `if` and again
    /// through the `!` statement the descent finds in its condition.
    /// SB4037's predicate marking (`validate`) and SB4030's int-function check
    /// (`type_check`) both do. Each used to keep a private copy of this
    /// traversal; B121's fix taught validate's to look through a redirect,
    /// and type_check's went on letting `if f >/dev/null` on an `-> int`
    /// function past SB4030 (journal 720).
    pub(crate) fn for_each_introduced_predicate_call<'a>(
        &'a self,
        visit: &mut impl FnMut(&'a Statement, &'a Command),
    ) {
        match &self.kind {
            StmtKind::If(i) => {
                let elifs = i.elif_clauses.iter().map(|e| &e.condition);
                for cond in std::iter::once(&i.condition).chain(elifs) {
                    visit_condition_calls(cond, visit);
                }
            }
            // Covers `until` too — it is a `While` with `until: true`.
            StmtKind::While(w) => visit_condition_calls(&w.condition, visit),
            StmtKind::CFor(f) => visit_condition_calls(&f.condition, visit),
            StmtKind::List(l) if matches!(l.op, ListOp::And | ListOp::Or) => {
                l.left.for_each_predicate_call(visit);
            }
            StmtKind::Pipeline(p) if p.negated => self.for_each_predicate_call(visit),
            _ => {}
        }
    }

    /// The one peel behind every [`WrapperView`], with the redirects it looked
    /// through. The parser builds at most one redirect layer, directly around
    /// a command (`parse_command`), and lowering carries no more, so the order
    /// across layers is never observed; they are listed outermost first.
    fn peel_wrappers(&self, view: WrapperView) -> (&Statement, Vec<&Redirect>) {
        let mut cur = self;
        let mut redirects = Vec::new();
        loop {
            match (&cur.kind, view) {
                (StmtKind::Suppressed(inner), WrapperView::Value | WrapperView::Stage)
                | (StmtKind::Negated(inner), WrapperView::Predicate | WrapperView::Stage) => {
                    cur = inner;
                }
                (StmtKind::Redirected(r), WrapperView::Predicate | WrapperView::Stage) => {
                    redirects.extend(&r.redirects);
                    cur = &r.body;
                }
                _ => return (cur, redirects),
            }
        }
    }

    /// Mutable mirror of [`Self::structural_bodies`] — deliberately not of
    /// [`Self::child_bodies`], which also yields `$( … )` bodies. A rewriting
    /// pass that wants those has to say so, because a substitution body is a
    /// *value* and rewriting it in place is not the same operation as
    /// rewriting a loop body.
    pub fn structural_bodies_mut(&mut self) -> Vec<&mut [Statement]> {
        self.structural_children_mut()
            .into_iter()
            .map(|child| match child {
                StructuralChildMut::Body(body) => body.as_mut_slice(),
                StructuralChildMut::Inline(stmts) => stmts,
            })
            .collect()
    }

    pub(crate) fn structural_children_mut(&mut self) -> Vec<StructuralChildMut<'_>> {
        use StructuralChildMut::{Body, Inline};
        match &mut self.kind {
            StmtKind::If(i) => Self::if_child_bodies_mut(i).into_iter().map(Body).collect(),
            StmtKind::While(w) => vec![Body(&mut w.condition), Body(&mut w.body)],
            StmtKind::CFor(f) => vec![
                Body(&mut f.init),
                Body(&mut f.condition),
                Body(&mut f.body),
                Body(&mut f.update),
            ],
            StmtKind::For(f) => vec![Body(&mut f.body)],
            StmtKind::Case(c) => c
                .items
                .iter_mut()
                .map(|item| Body(&mut item.body))
                .collect(),
            StmtKind::Function(f) => vec![Body(&mut f.body)],
            StmtKind::Pipeline(p) => vec![Inline(&mut p.commands)],
            StmtKind::Redirected(r) => vec![Inline(std::slice::from_mut(r.body.as_mut()))],
            StmtKind::List(l) => vec![
                Inline(std::slice::from_mut(l.left.as_mut())),
                Inline(std::slice::from_mut(l.right.as_mut())),
            ],
            StmtKind::Group(g) => vec![Body(&mut g.body)],
            StmtKind::Suppressed(inner)
            | StmtKind::ReturnProducer(inner)
            | StmtKind::Negated(inner) => {
                vec![Inline(std::slice::from_mut(inner.as_mut()))]
            }
            StmtKind::Assignment(_)
            | StmtKind::Declaration(_)
            | StmtKind::Command(_)
            | StmtKind::ArithTest(_) => vec![],
        }
    }

    /// Mutable mirror of [`Self::cmdsub_bodies`]: the `$( … )` bodies this
    /// statement owns directly, in the same order. This is how a rewriting
    /// pass says it wants them (see [`Self::structural_bodies_mut`]).
    ///
    /// A rewriting pass must reach exactly the bodies the checkers reach.
    /// DD#23's command resolution once kept a private copy of this walk, and
    /// the copy never learned that a body can sit in a parameter-expansion
    /// index (`${a[$(cat f)]:-x}`), under `$(( … ))`, or in a `(( … ))`
    /// condition. The canonical walk was fixed for each; the copy was not.
    /// Those heads stayed bare, the taint pass judges a bare head by its
    /// spelling, and an external program's output was bound clean. Pinned
    /// against [`Self::cmdsub_bodies`] by
    /// `cmdsub_twin_tests::cmdsub_bodies_mut_mirrors_cmdsub_bodies`.
    pub fn cmdsub_bodies_mut(&mut self) -> Vec<&mut [Statement]> {
        self.captures_mut()
            .into_iter()
            .map(Capture::statements_mut)
            .collect()
    }

    /// The `$( … )` captures behind [`Self::cmdsub_bodies_mut`], for a pass
    /// that replaces a capture's representation rather than rewriting its
    /// statements in place (`capture::convert`).
    pub(crate) fn captures_mut(&mut self) -> Vec<&mut Capture> {
        let mut captures = Vec::new();
        for root in self.own_expr_roots_mut() {
            push_cmdsub_bodies_mut(root, &mut captures);
        }
        captures
    }

    /// The roots of the expressions this statement owns itself, mutably: the
    /// [`Self::direct_exprs`] set in its order, plus the `${…}` expansions of a
    /// `(( … ))` statement, which [`walk_own_exprs`] adds on the immutable
    /// side.
    ///
    /// **Total over `StmtKind` on purpose — do not add a wildcard**, for the
    /// reason `direct_exprs` gives: a kind that gains an `Expr` must be a
    /// compile error here, not a body this walk silently skips.
    fn own_expr_roots_mut(&mut self) -> Vec<&mut Expr> {
        match &mut self.kind {
            StmtKind::Assignment(a) => std::iter::once(&mut a.value)
                .chain(a.index.as_mut())
                .collect(),
            StmtKind::Declaration(d) => d
                .assignments
                .iter_mut()
                .filter_map(|a| a.value.as_mut())
                .collect(),
            StmtKind::Command(c) => std::iter::once(&mut c.name).chain(&mut c.args).collect(),
            StmtKind::For(fo) => fo.words.iter_mut().collect(),
            StmtKind::Case(c) => std::iter::once(&mut c.value)
                .chain(c.items.iter_mut().flat_map(|item| &mut item.patterns))
                .collect(),
            StmtKind::Redirected(r) => r.redirects.iter_mut().map(|r| &mut r.target).collect(),
            StmtKind::ArithTest(arith) => {
                let mut roots = Vec::new();
                walk_arith_expansion_roots_mut(arith, &mut |e| roots.push(e));
                roots
            }
            StmtKind::Pipeline(_)
            | StmtKind::If(_)
            | StmtKind::While(_)
            | StmtKind::CFor(_)
            | StmtKind::Function(_)
            | StmtKind::List(_)
            | StmtKind::Group(_)
            | StmtKind::Suppressed(_)
            | StmtKind::Negated(_)
            | StmtKind::ReturnProducer(_) => Vec::new(),
        }
    }

    /// The child statement bodies of an `if` (condition, then, each elif's
    /// condition + body, and else). Factored out of
    /// [`Self::structural_bodies`] to keep that dispatcher simple.
    fn if_child_bodies(i: &If) -> Vec<&[Statement]> {
        let mut bodies: Vec<&[Statement]> = vec![&i.condition, &i.then_body];
        for elif in &i.elif_clauses {
            bodies.push(&elif.condition);
            bodies.push(&elif.body);
        }
        if let Some(ref eb) = i.else_body {
            bodies.push(eb);
        }
        bodies
    }

    fn if_child_bodies_mut(i: &mut If) -> Vec<&mut Body> {
        let mut bodies = vec![&mut i.condition, &mut i.then_body];
        for elif in &mut i.elif_clauses {
            bodies.push(&mut elif.condition);
            bodies.push(&mut elif.body);
        }
        if let Some(ref mut eb) = i.else_body {
            bodies.push(eb);
        }
        bodies
    }

    /// Visit all expressions directly owned by this statement (non-recursive).
    ///
    /// Does NOT descend into child statements — use `child_bodies()` for that.
    /// Visits: command names/args, assignment values/indices, declaration values,
    /// for-loop words, case value/patterns, redirect targets.
    ///
    /// **Total over `StmtKind` on purpose — do not add a wildcard.** The point
    /// of this getter is that adding a statement kind which owns an `Expr` is a
    /// compile error here rather than a check that silently stops running. A
    /// wildcard put ten variants beyond anyone's notice; the nine that own only
    /// `Statement`s are spelled out below so that fact is asserted, not assumed.
    ///
    /// `ArithTest` is the one variant that owns `Expr`s and still yields
    /// nothing. Its children hang off an `ArithExpr`, reachable only through
    /// `ArithExpr::Expansion`, and the passes that want them also want
    /// `ArithExpr` nodes that are not `Expr`s at all (`DollarVar`), so they walk
    /// the arith tree themselves via `walk_arith_expansion_roots`. Surfacing the
    /// `Expansion` payloads here would double-report for those callers. That is
    /// a deliberate seam, not an oversight — see
    /// `notes/tasks/getters-still-ending-in-a-wildcard.md`.
    pub fn direct_exprs<'a>(&'a self, f: &mut impl FnMut(&'a Expr)) {
        match &self.kind {
            StmtKind::Assignment(a) => assignment_exprs(a, f),
            StmtKind::Declaration(d) => decl_exprs(d, f),
            StmtKind::Command(c) => command_exprs(c, f),
            StmtKind::For(fo) => visit_each(&fo.words, f),
            StmtKind::Case(c) => case_exprs(c, f),
            StmtKind::Redirected(r) => redirect_target_exprs(&r.redirects, f),
            // Own only `Statement`s — their exprs belong to `child_bodies()`.
            StmtKind::Pipeline(_)
            | StmtKind::If(_)
            | StmtKind::While(_)
            | StmtKind::CFor(_)
            | StmtKind::Function(_)
            | StmtKind::List(_)
            | StmtKind::Group(_)
            | StmtKind::Suppressed(_)
            | StmtKind::Negated(_)
            | StmtKind::ReturnProducer(_) => {}
            // Owns `Expr`s under an `ArithExpr`; see the note above.
            StmtKind::ArithTest(_) => {}
        }
    }
}

/// Collect `e`'s body if it is a `$( … )`: the test
/// [`Statement::cmdsub_bodies`] applies at each node [`walk_own_exprs`]
/// visits, named so that [`push_cmdsub_bodies_mut`] can say which test it
/// mirrors.
fn push_capture<'a>(e: &'a Expr, captures: &mut Vec<&'a Capture>) {
    if let ExprKind::CommandSubstitution(capture) = &e.kind {
        captures.push(capture);
    }
}

/// Collect, mutably, every `$( … )` capture under `e` that
/// [`push_capture`] collects through [`walk_expr_tree`]: the same nodes,
/// in the same order, stopping at each substitution as that walk does.
///
/// A mutable walk cannot hand a callback a node and then descend into it, so
/// this is the recursion itself rather than a callback on a
/// `walk_expr_tree_mut`. **Total over `ExprKind`, as that walk is — do not add
/// a wildcard.**
fn push_cmdsub_bodies_mut<'a>(e: &'a mut Expr, captures: &mut Vec<&'a mut Capture>) {
    walk_expr_children_mut(e, &mut |child| match child {
        ExprChildMut::Capture(capture) => captures.push(capture),
        ExprChildMut::Expression(expr) => push_cmdsub_bodies_mut(expr, captures),
        ExprChildMut::Arithmetic(arith) => walk_arith_expansion_roots_mut(arith, &mut |root| {
            push_cmdsub_bodies_mut(root, captures)
        }),
        ExprChildMut::Test(test) => {
            walk_test_operands_mut(test, &mut |root| push_cmdsub_bodies_mut(root, captures))
        }
    });
}

pub(crate) enum StructuralChildMut<'a> {
    Body(&'a mut Body),
    Inline(&'a mut [Statement]),
}

enum ExprChildMut<'a> {
    Expression(&'a mut Expr),
    Arithmetic(&'a mut ArithExpr),
    Test(&'a mut TestExpr),
    Capture(&'a mut Capture),
}

/// Immediate children, including non-word nodes. Total; do not add a wildcard.
fn walk_expr_children_mut<'a>(e: &'a mut Expr, visit: &mut impl FnMut(ExprChildMut<'a>)) {
    match &mut e.kind {
        ExprKind::CommandSubstitution(capture) => visit(ExprChildMut::Capture(capture)),
        ExprKind::DoubleQuoted(parts) | ExprKind::Concat(parts) | ExprKind::Array(parts) => {
            parts
                .iter_mut()
                .for_each(|part| visit(ExprChildMut::Expression(part)));
        }
        ExprKind::AssocArray(pairs) => {
            pairs
                .iter_mut()
                .for_each(|(_, value)| visit(ExprChildMut::Expression(value)));
        }
        ExprKind::ParameterExpansion(pe) => {
            pe.index
                .as_deref_mut()
                .into_iter()
                .chain(pe.operand.as_deref_mut())
                .for_each(|expr| visit(ExprChildMut::Expression(expr)));
        }
        ExprKind::Test(t) => visit(ExprChildMut::Test(t)),
        ExprKind::Subscript { index, .. } | ExprKind::SlurpFile(index) => {
            visit(ExprChildMut::Expression(index))
        }
        ExprKind::Arithmetic(arith) => visit(ExprChildMut::Arithmetic(arith)),
        ExprKind::Literal(_) | ExprKind::SingleQuoted(_) | ExprKind::SimpleExpansion(_) => {}
    }
}

/// Call `f` on each expression in turn.
///
/// Not [`walk_each`], which recurses through [`walk_expr_tree`]. Everything
/// reached from [`Statement::direct_exprs`] is deliberately one level deep —
/// combining the two visits each nested expression once per enclosing level
/// (journal 308).
fn visit_each<'a>(items: &'a [Expr], f: &mut impl FnMut(&'a Expr)) {
    for it in items {
        f(it);
    }
}

fn assignment_exprs<'a>(a: &'a Assignment, f: &mut impl FnMut(&'a Expr)) {
    f(&a.value);
    if let Some(idx) = &a.index {
        f(idx);
    }
}

fn command_exprs<'a>(c: &'a Command, f: &mut impl FnMut(&'a Expr)) {
    f(&c.name);
    for arg in c.value_args() {
        f(arg);
    }
}

fn case_exprs<'a>(c: &'a Case, f: &mut impl FnMut(&'a Expr)) {
    f(&c.value);
    for item in &c.items {
        visit_each(&item.patterns, f);
    }
}

fn redirect_target_exprs<'a>(redirects: &'a [Redirect], f: &mut impl FnMut(&'a Expr)) {
    for r in redirects {
        f(&r.target);
    }
}

/// Visit the expressions a statement owns *itself*: its [`Statement::direct_exprs`]
/// each expanded through [`walk_expr_tree`], plus the `${…}` expansions inside a
/// `(( … ))` statement's `ArithExpr` tree. Does **not** descend into child
/// statements.
///
/// An analysis that already recurses over `child_bodies()` must use this rather
/// than [`walk_all_exprs`]. Combining the two visits every nested expression
/// once per enclosing level, so a diagnostic raised from the callback is emitted
/// depth+1 times (journal 308).
pub fn walk_own_exprs<'a>(stmt: &'a Statement, f: &mut impl FnMut(&'a Expr)) {
    stmt.direct_exprs(&mut |expr| walk_expr_tree(expr, f));
    // `(( … ))` statement / `if`/`while` condition — its `${…}` expansions live
    // in an `ArithExpr` tree, not a direct `Expr`, so surface them here (mirrors
    // the `ExprKind::Arithmetic` arm in walk_expr_tree for `$(( … ))`).
    if let StmtKind::ArithTest(arith) = &stmt.kind {
        walk_arith_expansions(arith, f);
    }
}

/// Recursively walk all expressions in a statement tree.
///
/// Visits every `Expr` node in the statement and all nested statements.
/// The callback receives each expression (including sub-expressions
/// inside DoubleQuoted, Concat, CommandSubstitution, etc.).
pub fn walk_all_exprs<'a>(stmt: &'a Statement, f: &mut impl FnMut(&'a Expr)) {
    walk_own_exprs(stmt, f);
    for body in stmt.child_bodies() {
        for s in body {
            walk_all_exprs(s, f);
        }
    }
}

/// The command one statement runs, looking through any suppression prefix:
/// `- argv 1` runs `argv 1` (DD#55 — suppression changes checking, not what
/// is run or what it yields).
///
/// The shared peel for a capture-shape recogniser: [`Producer::value_command`]
/// and the signature scan's `cmdsub_reads_whole_args` go through it, so
/// `$(- join args)` reads the whole argument list just as `$(join args)` does.
/// A recogniser that matches `StmtKind::Command` itself forgets `Suppressed`.
///
/// A `Redirected` statement is not peeled. Most callers look for an
/// intrinsic, and every intrinsic refuses a redirect at parse time (SB4046),
/// so a redirected producer is never one of the commands they look for. Type
/// checking's `command_substitution_type` and resolution's
/// `substitution_value_calls` also read a function call through it, and so
/// treat a redirected call as an ordinary capture of its output;
/// `notes/tasks/bug-int-capture-redirect-switches-kind.md` owns that
/// boundary. A classifier of what a producer runs, redirect or not, uses
/// [`Statement::stage_body`].
pub(crate) fn value_command(stmt: &Statement) -> Option<&Command> {
    match &stmt.peel_wrappers(WrapperView::Value).0.kind {
        StmtKind::Command(c) => Some(c),
        _ => None,
    }
}

/// Recognise a nullary intrinsic call — the `$(name)` shape that
/// `parse::expr::intrinsic_expansion` builds, once converted to one producer
/// (DD#139), including a suppression prefix
/// which does not change which intrinsic is read. Returns the intrinsic's name.
///
/// **This is the inverse of `parse::expr::intrinsic_expansion` and the two
/// must change together**; `parse::tests::intrinsic_expansion_round_trips`
/// fails if they drift. That pairing is the point: DD#111 makes the intrinsic
/// the real thing and the punctuation (`$?`, `$$`, `$!`) mere sugar, so every
/// pass that used to look for `SimpleExpansion("?")` now has to recognise this
/// shape instead. A recogniser that silently stopped matching would not fail a
/// spec — it would just make its caller see nothing, which is exactly how
/// SB5012's availability state machine could have gone vacuous.
///
/// Requires no arguments: `$(status 5)` is a different thing (SB4045 rejects
/// it — `status` is a value intrinsic of arity 0), not a status read.
pub fn intrinsic_call_name(expr: &Expr) -> Option<&str> {
    let ExprKind::CommandSubstitution(capture) = &expr.kind else {
        return None;
    };
    let c = capture.producer().value_command()?;
    if !c.args.is_empty() {
        return None;
    }
    match &c.name.kind {
        ExprKind::Literal(n) => Some(n),
        _ => None,
    }
}

/// The literal text of a word, or `None` when the word is not a compile-time
/// literal.
///
/// A bare, single-quoted or double-quoted literal yields its **value** (not
/// its source form), and `''`/`""` yield the empty string. Anything richer —
/// an expansion, a concatenation, a command substitution — yields `None`.
///
/// `None` is the whole point. The predecessor of this function fell back to
/// rendering the expression's *source text*, so `$(join a "$sep")` silently
/// joined with the four characters `"$sep"`. A slot that requires a
/// compile-time constant must be able to say "this is not one" rather than
/// invent a plausible string. Callers that need a constant pair this with a
/// validator rejection, so the `None` case never reaches lowering.
pub fn literal_word_text(expr: &Expr) -> Option<String> {
    match &expr.kind {
        ExprKind::Literal(s) | ExprKind::SingleQuoted(s) => Some(s.clone()),
        ExprKind::DoubleQuoted(parts) => match parts.as_slice() {
            [] => Some(String::new()),
            [p] => match &p.kind {
                ExprKind::Literal(s) => Some(s.clone()),
                _ => None,
            },
            _ => None,
        },
        _ => None,
    }
}

/// The one definition of a for-head `$( … )` that iterates a collection:
/// exactly `$(keys NAME)`. Yields the map argument, or `None` for every other
/// producer.
///
/// This exists so the transform **reads** the shape instead of re-deriving it.
/// It used to re-derive it, as four `let … else { unreachable!() }` guards that
/// re-asked SB5009's own question about the very same `ExprKind` SB5009 had
/// already inspected — a second copy of one assertion, which is not a backstop
/// (DG, 2026-10-05: a backstop earns its place only when it catches the problem
/// *orthogonally*; one that re-asks the gate's question on unchanged data is no
/// more trustworthy than the gate). The duplicate predicate was also free to
/// drift from the rule it quoted.
///
/// `None` is an ordinary answer, not a silent wrong one: it is the same `None`
/// every non-collection for-in word yields, and it routes to the word-list path
/// that SB5009 has already vetted. The producers this rejects do not reach
/// here — `$(keys)` is SB4045 (probed 2026-10-05), and `$(cat f; keys m)` is
/// SB5113 and has no carrier (DD#139) — and if one ever did, it would be
/// iterated as words rather than mis-lowered as a collection.
pub fn for_head_keys(producer: &Producer) -> Option<&Expr> {
    let c = producer.value_command()?;
    let ExprKind::Literal(name) = &c.name.kind else {
        return None;
    };
    if name != "keys" {
        return None;
    }
    c.args.first()
}

/// Walk an expression tree, visiting the node and all sub-expressions.
///
/// **Stops at a `$( … )`**: the node is visited, its producer is not. The
/// producer is a statement (DD#139), so it belongs to the statement recursion
/// — [`Statement::child_bodies`] yields it, and that is where its expressions
/// are reached. Descending here as well would visit every expression in a
/// producer once per enclosing level and emit each diagnostic depth+1 times
/// (journal 308).
pub fn walk_expr_tree<'a>(expr: &'a Expr, f: &mut impl FnMut(&'a Expr)) {
    walk_expr_tree_pruned(expr, &mut |e| {
        f(e);
        true
    });
}

/// [`walk_expr_tree`] for a caller that walks some subtrees itself: `f`
/// answers whether to descend below the node it was handed. The status
/// walker stops at `$(( … ))` to visit its parts in evaluation order.
///
/// Total over `ExprKind` on purpose — do not add a wildcard.
pub(crate) fn walk_expr_tree_pruned<'a>(expr: &'a Expr, f: &mut impl FnMut(&'a Expr) -> bool) {
    if !f(expr) {
        return;
    }
    match &expr.kind {
        ExprKind::DoubleQuoted(parts) | ExprKind::Concat(parts) => walk_each(parts, f),
        ExprKind::Array(elems) => walk_each(elems, f),
        ExprKind::AssocArray(pairs) => walk_each_pair(pairs, f),
        ExprKind::ParameterExpansion(pe) => {
            walk_opt(pe.index.as_deref(), f);
            walk_opt(pe.operand.as_deref(), f);
        }
        ExprKind::Test(t) => walk_test_operands(t, &mut |e| walk_expr_tree_pruned(e, f)),
        ExprKind::Subscript { index, .. } => walk_expr_tree_pruned(index, f),
        // `$(( … ))` — descend into any `${…}` expansions embedded in the arith
        // tree (`ArithExpr::Expansion`), so expr-level checks (e.g. the DD#65
        // pruned-operator SB4034 reject) apply inside arithmetic too. Without
        // this, `$(( ${s:?…} ))` bypassed the reject and ICE'd in codegen.
        ExprKind::Arithmetic(arith) => {
            walk_arith_expansion_roots(arith, &mut |e| walk_expr_tree_pruned(e, f))
        }
        // `$(<file)` — the path is an ordinary expression and may itself be an
        // expansion (`$(<$f)`), so expr-level checks must reach it. Omitting
        // this arm used to be silent behind a wildcard, leaving the subtree
        // unvisited. The match is now exhaustive.
        ExprKind::SlurpFile(path) => walk_expr_tree_pruned(path, f),
        ExprKind::Literal(_)
        | ExprKind::SingleQuoted(_)
        | ExprKind::SimpleExpansion(_)
        | ExprKind::CommandSubstitution(_) => {}
    }
}

/// Walk each expr in a slice via `walk_expr_tree_pruned`.
fn walk_each<'a>(items: &'a [Expr], f: &mut impl FnMut(&'a Expr) -> bool) {
    for it in items {
        walk_expr_tree_pruned(it, f);
    }
}

/// Walk the value of each `(key, value)` pair (assoc-array literal).
fn walk_each_pair<'a>(pairs: &'a [(String, Expr)], f: &mut impl FnMut(&'a Expr) -> bool) {
    for (_, v) in pairs {
        walk_expr_tree_pruned(v, f);
    }
}

/// Walk an optional operand expr.
fn walk_opt<'a>(operand: Option<&'a Expr>, f: &mut impl FnMut(&'a Expr) -> bool) {
    if let Some(e) = operand {
        walk_expr_tree_pruned(e, f);
    }
}

/// Visit every statement in a tree, including those in nested bodies.
pub fn walk_stmt_tree(stmts: &[Statement], f: &mut impl FnMut(&Statement)) {
    walk_scoped_stmts(stmts, "", &mut |stmt, _| f(stmt));
}

/// Visit every statement in a tree, tracking the name of the enclosing
/// function — `""` at the top level.
///
/// Function bodies are reached through `child_bodies` like any other nested
/// body, so a nested function simply rebinds the name for its own subtree. A
/// visitor that cares only about top-level statements tests `in_fn.is_empty()`
/// rather than skipping `StmtKind::Function` itself.
pub fn walk_scoped_stmts<F: FnMut(&Statement, &str)>(stmts: &[Statement], in_fn: &str, f: &mut F) {
    for stmt in stmts {
        f(stmt, in_fn);
        let inner = match &stmt.kind {
            StmtKind::Function(fun) => fun.name.as_str(),
            _ => in_fn,
        };
        for body in stmt.child_bodies() {
            walk_scoped_stmts(body, inner, f);
        }
    }
}

/// [`walk_scoped_stmts`] restricted to [`Statement::structural_bodies`] — it
/// does **not** enter a capture's producer.
///
/// For a visitor that only reads, entering one is right: a producer runs in
/// the enclosing function, so `${args[0]}` inside `$( … )` in `fn g` is `g`'s
/// first argument, and `in_fn` naming `g` is the true answer.
///
/// A visitor that builds the set of names *in scope* once had to stay out: a
/// capture body owned the names it introduced (DD#86), so collecting them as
/// the enclosing scope's names invented bindings. A producer introduces no
/// name now (SB5113, DD#139); such a visitor reaches producers it needs
/// explicitly, through [`Statement::cmdsub_bodies`].
pub fn walk_scoped_structural_stmts<F: FnMut(&Statement, &str)>(
    stmts: &[Statement],
    in_fn: &str,
    f: &mut F,
) {
    for stmt in stmts {
        f(stmt, in_fn);
        let inner = match &stmt.kind {
            StmtKind::Function(fun) => fun.name.as_str(),
            _ => in_fn,
        };
        for body in stmt.structural_bodies() {
            walk_scoped_structural_stmts(body, inner, f);
        }
    }
}

/// DD#98: `_` is the don't-care binder. In any binding position (assignment
/// LHS, declaration, `for` variable, `read`/`mapfile`/`argv` target, attest
/// binder) it means "bind this and discard it": exempt from the DD#86
/// dead-variable gate, and taint-safe because its value can never be observed
/// — every read of `_` is SB5056. It still *binds*, so `read _ b` consumes a
/// field and `b` gets the next one.
pub(crate) fn is_discard_binder(name: &str) -> bool {
    name == "_"
}

/// DD#100: the number of collection-parameter slots a function may receive.
pub(crate) const MAX_COLLECTION_SLOTS: usize = 5;

/// DD#100: `A`..`E` are the reserved collection-parameter slots. A call passes
/// a collection with `=name`; the callee sees it as `A`..`E` in call order.
/// Reserved on the `args` precedent (DD#75 §5) — they can't be declared as
/// user variables, and outside a function they name nothing at all.
pub(crate) fn is_collection_slot(name: &str) -> bool {
    name.len() == 1 && matches!(name.as_bytes()[0], b'A'..=b'E')
}

/// The slot name for the `i`th collection argument (`0` → `"A"`).
pub(crate) fn collection_slot_name(i: usize) -> String {
    ((b'A' + i as u8) as char).to_string()
}

/// DD#100: the collection named by a `=name` call argument, or `None` if this
/// argument is not the sigil form.
///
/// Only a **bare** `Literal` counts. `f '=foo'` and `f "=foo"` are
/// `SingleQuoted`/`DoubleQuoted` and pass the literal string `=foo` — that is
/// the escape hatch. The sigil is a position marker, not a value, so it does
/// not compose: the tail must be a plain identifier, which rejects `==a`,
/// `=a[0]`, `=@a` and `=` alone.
pub(crate) fn collection_arg_name(e: &Expr) -> Option<String> {
    let text = match &e.kind {
        ExprKind::Literal(s) => s.clone(),
        // The scanner emits `=` as its own token, so a bare `=name` argument
        // reaches the AST as a Concat of literal pieces, not one Literal.
        ExprKind::Concat(parts) => {
            let mut out = String::new();
            for p in parts {
                let ExprKind::Literal(s) = &p.kind else {
                    return None; // `=$x`, `=@a` — a value crept in, so not a sigil
                };
                out.push_str(s);
            }
            out
        }
        _ => return None,
    };
    let name = text.strip_prefix('=')?;
    is_plain_identifier(name).then(|| name.to_string())
}

/// The `=name` arguments of a call, in order.
pub(crate) fn collection_args(args: &[Expr]) -> Vec<String> {
    args.iter().filter_map(collection_arg_name).collect()
}

/// DD#100: split a call's arguments into the scalar ones (DD#141: a named
/// callee's parameters, then its `args`) and the collection ones (`=name` →
/// `A`..`E`). Part C puts the scalars first, but the split is by form, not
/// position, so a misordered call still lowers coherently while the validator
/// reports it.
pub(crate) fn split_call_args(args: &[Expr]) -> (Vec<&Expr>, Vec<String>) {
    let mut scalars = Vec::new();
    let mut colls = Vec::new();
    for a in args {
        match collection_arg_name(a) {
            Some(n) => colls.push(n),
            None => scalars.push(a),
        }
    }
    (scalars, colls)
}

/// A plausible user identifier — excludes punctuation specials (`$?`, `$$`,
/// `$!`, `$#`, `$@`, `$*`, `$-`) and positionals (`$1`…) by construction.
pub(crate) fn is_plain_identifier(s: &str) -> bool {
    let mut bytes = s.bytes();
    match bytes.next() {
        Some(c) if c.is_ascii_alphabetic() || c == b'_' => {}
        _ => return false,
    }
    bytes.all(|c| c.is_ascii_alphanumeric() || c == b'_')
}

/// The read's definition of a positional: a single digit `"1".."9"` → its
/// 0-based `args` index (DD#75 §5, `$1..$9` → `${args[0]}..${args[8]}`).
/// `$0` is the program name, not a positional. The arity scan and SB5024 still
/// classify by their own rules; `bug-multi-digit-positionals` owns making them
/// agree with this one.
pub(crate) fn positional_arg_index(name: &str) -> Option<usize> {
    let b = name.as_bytes();
    if b.len() == 1 && (b'1'..=b'9').contains(&b[0]) {
        Some((b[0] - b'1') as usize)
    } else {
        None
    }
}

/// Walk the `${…}` expansions embedded in an `ArithExpr` tree, applying `f` to
/// each imported `Expr` (via `walk_expr_tree`).
pub(crate) fn walk_arith_expansions<'a>(arith: &'a ArithExpr, f: &mut impl FnMut(&'a Expr)) {
    walk_arith_expansion_roots(arith, &mut |e| walk_expr_tree(e, f));
}

/// The same traversal as [`walk_arith_expansions`], but visiting each embedded
/// `${…}` **once at its root** instead of descending into it.
///
/// For a caller that recurses itself — `validate::check_expr_taint` does —
/// the descending form visits every node twice and reports each nested read
/// twice (`$(( ${a[$x]} ))` would name `$x` once from the callback's own
/// recursion and again from `walk_expr_tree`'s). Two entry points into one
/// traversal, rather than a second copy of the structure that can drift.
pub(crate) fn walk_arith_expansion_roots<'a>(arith: &'a ArithExpr, f: &mut impl FnMut(&'a Expr)) {
    match &arith.kind {
        ArithExprKind::Expansion(inner) => f(inner),
        ArithExprKind::BinOp { left, right, .. } => {
            walk_arith_expansion_roots(left, f);
            walk_arith_expansion_roots(right, f);
        }
        ArithExprKind::UnaryOp { operand, .. } | ArithExprKind::Paren(operand) => {
            walk_arith_expansion_roots(operand, f)
        }
        ArithExprKind::Assign { value, .. } | ArithExprKind::CompoundAssign { value, .. } => {
            walk_arith_expansion_roots(value, f)
        }
        ArithExprKind::Ternary {
            cond,
            true_val,
            false_val,
        } => {
            walk_arith_expansion_roots(cond, f);
            walk_arith_expansion_roots(true_val, f);
            walk_arith_expansion_roots(false_val, f);
        }
        ArithExprKind::Comma(items) | ArithExprKind::FuncCall { args: items, .. } => {
            items
                .iter()
                .for_each(|item| walk_arith_expansion_roots(item, f));
        }
        // A subscript's index (and an assignment's value) are arithmetic
        // subtrees too — skipping them let every expr-level check inside
        // `a[…]` go unrun, e.g. `(( y = a[${x:~}] ))`.
        ArithExprKind::Subscript { index, .. } => walk_arith_expansion_roots(index, f),
        ArithExprKind::SubscriptAssign { index, value, .. } => {
            walk_arith_expansion_roots(index, f);
            walk_arith_expansion_roots(value, f);
        }
        // Total on purpose — these five are spelled out rather than left to a
        // wildcard. Every one carries a `String` or an `i64`, never an `Expr`,
        // so this walker (whose whole contract is "hand `f` each embedded
        // `Expr`") has nothing to give. Checked against `ArithExpr::children()`
        // below, which is total and is the ground truth for this enum.
        //
        // The original taint callers now use `walk_arith_nodes_pruned` to
        // include scalar-intrinsic word operands, not just expansion roots.
        // This helper retains its expansion-only contract; a new Expr-bearing
        // variant must still be classified for every remaining caller.
        //
        // `PreIncDec` cannot arrive at all — `reject_prefix_incdec` raises
        // SB4020 in the *parser* (PREFIX_INCDEC_INVARIANT). It stays a no-op
        // rather than an ICE because the assertion belongs where the invariant
        // is load-bearing, and that is `children()`, which already has it.
        ArithExprKind::Literal(_)
        | ArithExprKind::Var(_)
        | ArithExprKind::DollarVar(_)
        | ArithExprKind::PostIncDec { .. }
        | ArithExprKind::PreIncDec { .. } => {}
    }
}

/// Visit every node of an `ArithExpr` tree, outermost first. Does not descend
/// into embedded `${…}` expansions: those hold `Expr`s, and an `Expr` walk
/// reaches any `$(( … ))` inside them.
///
/// **The one arithmetic node walker.** Descent is delegated to
/// [`ArithExpr::children`], which is total over the enum, so a caller only
/// names the variants it cares about.
pub(crate) fn walk_arith_nodes<'a>(a: &'a ArithExpr, f: &mut impl FnMut(&'a ArithExpr)) {
    walk_arith_nodes_pruned(a, &mut |n| {
        f(n);
        true
    });
}

/// [`walk_arith_nodes`] for a caller that does not want every subtree: `f`
/// answers whether to descend below the node it was handed. The operands of
/// `(len …)` / `(strlen …)` are rebuilt as command words, not arithmetic, so a
/// caller asking what a tree *evaluates* stops there.
pub(crate) fn walk_arith_nodes_pruned<'a>(
    a: &'a ArithExpr,
    f: &mut impl FnMut(&'a ArithExpr) -> bool,
) {
    if f(a) {
        for child in a.children() {
            walk_arith_nodes_pruned(child, f);
        }
    }
}

/// Arithmetic evaluation excludes intrinsic word operands and quoted map keys.
/// Embedded word expressions are reached separately by the expression walker.
pub(crate) fn walk_arith_value_nodes<'a>(a: &'a ArithExpr, f: &mut impl FnMut(&'a ArithExpr)) {
    f(a);
    for child in a.value_children() {
        walk_arith_value_nodes(child, f);
    }
}

pub(crate) fn walk_own_arith_values<'a>(stmt: &'a Statement, f: &mut impl FnMut(&'a ArithExpr)) {
    walk_own_arith_roots(stmt, &mut |a| walk_arith_value_nodes(a, f));
}

pub(crate) fn walk_own_arith_roots<'a>(stmt: &'a Statement, f: &mut impl FnMut(&'a ArithExpr)) {
    walk_own_exprs(stmt, &mut |expr| {
        if let ExprKind::Arithmetic(a) = &expr.kind {
            f(a);
        }
    });
    if let StmtKind::ArithTest(a) = &stmt.kind {
        f(a);
    }
}

/// Invoke `f(name, args)` for each sexpr `FuncCall` in an `ArithExpr` tree,
/// outermost first, through [`walk_arith_nodes`].
///
/// **The one arithmetic call walker.** It replaces three private copies.
/// type_check's spelled out its own recursion behind a `_ => {}` that
/// swallowed `Subscript`/`SubscriptAssign`, whose indices are arithmetic, so
/// `$(( a[(toupper x)] ))` passed every string-callee rule and printed `1`,
/// and a slot-using function called under a subscript escaped the signature
/// check and reached a native codegen ICE (B73). validate's two copies
/// already delegated to `children`.
pub(crate) fn walk_arith_funccalls(a: &ArithExpr, f: &mut impl FnMut(&str, &[ArithExpr])) {
    walk_arith_nodes(a, &mut |n| {
        if let ArithExpr {
            kind: ArithExprKind::FuncCall { name, args },
            ..
        } = n
        {
            f(name, args);
        }
    });
}

/// Mutable mirror of [`walk_arith_expansion_roots`]: the same arms in the same
/// order, for a rewriting pass. Total for the same reason — do not add a
/// wildcard.
fn walk_arith_expansion_roots_mut<'a>(arith: &'a mut ArithExpr, f: &mut impl FnMut(&'a mut Expr)) {
    walk_arith_parts_mut(arith, &mut |part| {
        if let ValuePartMut::Expression(expr) = part {
            f(expr);
        }
    });
}

enum ValuePartMut<'a> {
    Source(SourceNodeKind, &'a mut NodeSource),
    Expression(&'a mut Expr),
}

/// Arithmetic nodes and imported word roots. Total; do not add a wildcard.
fn walk_arith_parts_mut<'a>(arith: &'a mut ArithExpr, f: &mut impl FnMut(ValuePartMut<'a>)) {
    f(ValuePartMut::Source(
        SourceNodeKind::Arithmetic,
        &mut arith.source,
    ));
    match &mut arith.kind {
        ArithExprKind::Expansion(inner) => f(ValuePartMut::Expression(inner)),
        ArithExprKind::BinOp { left, right, .. } => {
            walk_arith_parts_mut(left, f);
            walk_arith_parts_mut(right, f);
        }
        ArithExprKind::UnaryOp { operand, .. } | ArithExprKind::Paren(operand) => {
            walk_arith_parts_mut(operand, f)
        }
        ArithExprKind::Assign { value, .. } | ArithExprKind::CompoundAssign { value, .. } => {
            walk_arith_parts_mut(value, f)
        }
        ArithExprKind::Ternary {
            cond,
            true_val,
            false_val,
        } => {
            walk_arith_parts_mut(cond, f);
            walk_arith_parts_mut(true_val, f);
            walk_arith_parts_mut(false_val, f);
        }
        ArithExprKind::Comma(items) | ArithExprKind::FuncCall { args: items, .. } => {
            items.iter_mut().for_each(|it| walk_arith_parts_mut(it, f))
        }
        ArithExprKind::Subscript { index, .. } => walk_arith_parts_mut(index, f),
        ArithExprKind::SubscriptAssign { index, value, .. } => {
            walk_arith_parts_mut(index, f);
            walk_arith_parts_mut(value, f);
        }
        ArithExprKind::Literal(_)
        | ArithExprKind::Var(_)
        | ArithExprKind::DollarVar(_)
        | ArithExprKind::PostIncDec { .. }
        | ArithExprKind::PreIncDec { .. } => {}
    }
}

/// Visit every operand expression of a test tree, without descending into the
/// operands themselves. The single shared shape of the `TestExpr` recursion:
/// callers supply what an operand *means* (a read position, a name to resolve,
/// a subtree to walk). It was hand-written four separate times before this.
pub(crate) fn walk_test_operands<'a>(t: &'a TestExpr, f: &mut impl FnMut(&'a Expr)) {
    match t {
        TestExpr {
            kind: TestExprKind::Unary { operand, .. },
            ..
        } => f(operand),
        TestExpr {
            kind: TestExprKind::Binary { left, right, .. },
            ..
        } => {
            f(left);
            f(right);
        }
        TestExpr {
            kind: TestExprKind::Not(inner),
            ..
        } => walk_test_operands(inner, f),
        TestExpr {
            kind: TestExprKind::And(l, r),
            ..
        }
        | TestExpr {
            kind: TestExprKind::Or(l, r),
            ..
        } => {
            walk_test_operands(l, f);
            walk_test_operands(r, f);
        }
    }
}

/// Mutable mirror of [`walk_test_operands`].
fn walk_test_operands_mut<'a>(t: &'a mut TestExpr, f: &mut impl FnMut(&'a mut Expr)) {
    walk_test_parts_mut(t, &mut |part| {
        if let ValuePartMut::Expression(expr) = part {
            f(expr);
        }
    });
}

/// Test nodes and operand roots. Total; do not add a wildcard.
fn walk_test_parts_mut<'a>(t: &'a mut TestExpr, f: &mut impl FnMut(ValuePartMut<'a>)) {
    f(ValuePartMut::Source(SourceNodeKind::Test, &mut t.source));
    match &mut t.kind {
        TestExprKind::Unary { operand, .. } => f(ValuePartMut::Expression(operand)),
        TestExprKind::Binary { left, right, .. } => {
            f(ValuePartMut::Expression(left));
            f(ValuePartMut::Expression(right));
        }
        TestExprKind::Not(inner) => walk_test_parts_mut(inner, f),
        TestExprKind::And(l, r) | TestExprKind::Or(l, r) => {
            walk_test_parts_mut(l, f);
            walk_test_parts_mut(r, f);
        }
    }
}

/// A complete script — a sequence of statements.
#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    pub statements: Body,
    pub exit_block: Option<Body>,
    pub err_block: Option<Body>,
}

pub type Body = Node<Vec<Statement>>;

impl PartialEq for Body {
    fn eq(&self, other: &Self) -> bool {
        self.kind == other.kind
    }
}

impl Default for Body {
    fn default() -> Self {
        Self::generated(Vec::new())
    }
}

impl From<Vec<Statement>> for Body {
    fn from(statements: Vec<Statement>) -> Self {
        Self::generated(statements)
    }
}

impl std::ops::Deref for Body {
    type Target = Vec<Statement>;

    fn deref(&self) -> &Self::Target {
        &self.kind
    }
}

impl std::ops::DerefMut for Body {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.kind
    }
}

impl IntoIterator for Body {
    type Item = Statement;
    type IntoIter = std::vec::IntoIter<Statement>;

    fn into_iter(self) -> Self::IntoIter {
        self.kind.into_iter()
    }
}

impl<'a> IntoIterator for &'a Body {
    type Item = &'a Statement;
    type IntoIter = std::slice::Iter<'a, Statement>;

    fn into_iter(self) -> Self::IntoIter {
        self.kind.iter()
    }
}

impl<'a> IntoIterator for &'a mut Body {
    type Item = &'a mut Statement;
    type IntoIter = std::slice::IterMut<'a, Statement>;

    fn into_iter(self) -> Self::IntoIter {
        self.kind.iter_mut()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum HandlerKind {
    Exit,
    Err,
}

impl HandlerKind {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Exit => "EXIT",
            Self::Err => "ERR",
        }
    }

    pub(crate) fn callback_symbol(self) -> &'static str {
        match self {
            Self::Exit => "sash_on_exit",
            Self::Err => "sash_on_error",
        }
    }
}

impl Program {
    /// Assign once, before command and lexical resolution. Cloning preserves IDs;
    /// later lowering-generated nodes deliberately have no source identity.
    pub(crate) fn identify_source_nodes(&mut self) {
        let mut next = 1;
        self.walk_source_nodes_mut(&mut |_, source| {
            assert!(
                source.id.is_none(),
                "source node identities are assigned once"
            );
            source.id = Some(NodeId(next));
            next += 1;
        });
    }

    pub(crate) fn walk_source_nodes_mut(
        &mut self,
        visit: &mut impl FnMut(SourceNodeKind, &mut NodeSource),
    ) {
        for body in self.bodies_mut() {
            walk_body_sources(body, visit);
        }
    }

    pub(crate) fn bodies(&self) -> impl Iterator<Item = &[Statement]> {
        std::iter::once(self.statements.as_slice())
            .chain(self.exit_block.iter().map(|body| body.as_slice()))
            .chain(self.err_block.iter().map(|body| body.as_slice()))
    }

    pub(crate) fn bodies_mut(&mut self) -> impl Iterator<Item = &mut Body> {
        std::iter::once(&mut self.statements)
            .chain(&mut self.exit_block)
            .chain(&mut self.err_block)
    }

    pub(crate) fn handler_mut(&mut self, kind: HandlerKind) -> &mut Option<Body> {
        match kind {
            HandlerKind::Exit => &mut self.exit_block,
            HandlerKind::Err => &mut self.err_block,
        }
    }

    pub(crate) fn handlers(&self) -> impl Iterator<Item = (HandlerKind, &[Statement])> {
        self.exit_block
            .as_ref()
            .map(|body| (HandlerKind::Exit, body.as_slice()))
            .into_iter()
            .chain(
                self.err_block
                    .as_ref()
                    .map(|body| (HandlerKind::Err, body.as_slice())),
            )
    }

    /// Program-level function definitions. SB5071 rejects every other placement.
    pub(crate) fn function_defs(&self) -> impl Iterator<Item = &Function> {
        self.function_def_sites().map(|(f, _, _)| f)
    }

    pub(crate) fn function_def_sites(&self) -> impl Iterator<Item = (&Function, Span, NodeSource)> {
        self.statements.iter().filter_map(|stmt| match &stmt.kind {
            StmtKind::Function(f) => Some((f, stmt.span, stmt.source)),
            _ => None,
        })
    }
}

fn walk_body_sources(body: &mut Body, visit: &mut impl FnMut(SourceNodeKind, &mut NodeSource)) {
    visit(SourceNodeKind::Body, &mut body.source);
    for stmt in body {
        walk_statement_sources(stmt, visit);
    }
}

fn walk_statement_sources(
    stmt: &mut Statement,
    visit: &mut impl FnMut(SourceNodeKind, &mut NodeSource),
) {
    visit(SourceNodeKind::Statement, &mut stmt.source);
    walk_statement_binder_sources(stmt, visit);
    walk_statement_value_sources(stmt, visit);
    for child in stmt.structural_children_mut() {
        match child {
            StructuralChildMut::Body(body) => walk_body_sources(body, visit),
            StructuralChildMut::Inline(stmts) => {
                stmts
                    .iter_mut()
                    .for_each(|stmt| walk_statement_sources(stmt, visit));
            }
        }
    }
}

/// The names a statement binds have source identities of their own.
fn walk_statement_binder_sources(
    stmt: &mut Statement,
    visit: &mut impl FnMut(SourceNodeKind, &mut NodeSource),
) {
    if let StmtKind::Declaration(decl) = &mut stmt.kind {
        decl.assignments.iter_mut().for_each(|target| {
            visit(SourceNodeKind::DeclarationTarget, &mut target.source);
        });
    }
    if let StmtKind::Function(function) = &mut stmt.kind {
        function.params.iter_mut().for_each(|param| {
            visit(SourceNodeKind::Parameter, &mut param.source);
        });
    }
}

fn walk_statement_value_sources(
    stmt: &mut Statement,
    visit: &mut impl FnMut(SourceNodeKind, &mut NodeSource),
) {
    if let StmtKind::ArithTest(arith) = &mut stmt.kind {
        walk_arith_parts_mut(arith, &mut |part| walk_value_source_part(part, visit));
    } else {
        for expr in stmt.own_expr_roots_mut() {
            walk_expression_sources(expr, visit);
        }
    }
}

fn walk_expression_sources(
    expr: &mut Expr,
    visit: &mut impl FnMut(SourceNodeKind, &mut NodeSource),
) {
    visit(SourceNodeKind::Expression, &mut expr.source);
    walk_expr_children_mut(expr, &mut |child| match child {
        ExprChildMut::Capture(Capture::Parsed(body)) => walk_body_sources(body, visit),
        ExprChildMut::Capture(Capture::Producer(producer)) => {
            walk_producer_sources(producer, visit)
        }
        ExprChildMut::Expression(expr) => walk_expression_sources(expr, visit),
        ExprChildMut::Arithmetic(arith) => {
            walk_arith_parts_mut(arith, &mut |part| walk_value_source_part(part, visit));
        }
        ExprChildMut::Test(test) => {
            walk_test_parts_mut(test, &mut |part| walk_value_source_part(part, visit));
        }
    });
}

/// An isolating `exec` word (DD#139 rule 6) is parsed source of its own, so
/// it is identified beside the call it isolates.
fn walk_producer_sources(
    producer: &mut Producer,
    visit: &mut impl FnMut(SourceNodeKind, &mut NodeSource),
) {
    if let Some(exec) = &mut producer.isolation {
        walk_expression_sources(exec, visit);
    }
    walk_statement_sources(&mut producer.statement, visit)
}

fn walk_value_source_part(
    part: ValuePartMut<'_>,
    visit: &mut impl FnMut(SourceNodeKind, &mut NodeSource),
) {
    match part {
        ValuePartMut::Source(kind, source) => visit(kind, source),
        ValuePartMut::Expression(expr) => walk_expression_sources(expr, visit),
    }
}

/// A statement in the script.
pub type Statement = Node<StmtKind>;

impl PartialEq for Statement {
    fn eq(&self, other: &Self) -> bool {
        self.kind == other.kind && self.span == other.span
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum StmtKind {
    /// x=value or x=(a b c)
    Assignment(Assignment),

    /// declare/local/export/readonly with optional assignment
    Declaration(Declaration),

    /// A simple command: name + arguments
    Command(Command),

    /// cmd1 | cmd2 | cmd3
    Pipeline(Pipeline),

    /// if/elif/else/fi
    If(If),

    /// while condition; do body; done
    While(While),

    /// for (( init; condition; update )) { body }
    CFor(CFor),

    /// for var in words; do body; done
    For(For),

    /// case value in pattern) body;; esac
    Case(Case),

    /// fname() { body; }
    Function(Function),

    /// Any statement with redirections attached
    Redirected(Redirected),

    /// cmd1 && cmd2, cmd1 || cmd2
    List(List),

    /// { statements; }
    Group(Group),

    /// DD#55: `- cmd` — suppressed command (no implicit exit check)
    Suppressed(Box<Statement>),

    /// DD#70: `! cmd` as a *pipeline stage* (`a | ! b`) — a per-segment
    /// negation of the (terminal) stage's status, symmetric with `Suppressed`.
    /// The stage still runs; its status is inverted (0↔nonzero) before the
    /// DD#55 worst-of aggregate. Only ever appears inside a multi-stage
    /// pipeline's `commands`; the standalone `! cmd` uses `Pipeline.negated`.
    Negated(Box<Statement>),

    /// (( expr )) used as a condition — arithmetic test.
    /// Distinct from [[ ]] which is string/file tests only.
    ArithTest(Box<ArithExpr>),

    /// DD#74: `return <producer>` — a predicate return whose status is a
    /// producer (a command, `[[ … ]]`, or `(( … ))`), not a literal code.
    /// The producer is evaluated (consumed — it never aborts), and the
    /// function returns its exit status. `return N` stays a `Command`.
    ReturnProducer(Box<Statement>),
}

// ── Individual statement types ────────────────────────────────

/// Variable type in safebash's type system (DD#16).
/// String is the default (untyped bash). Int requires explicit annotation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VarType {
    String,
    Int,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Assignment {
    pub name: String,
    pub index: Option<Expr>, // arr[i]=val or map[key]=val
    pub op: AssignOp,
    pub value: Expr,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AssignOp {
    Set,              // =
    Append,           // +=
    Arith(IrArithOp), // arithmetic cell read-modify-write
}

#[derive(Debug, Clone, PartialEq)]
pub struct Declaration {
    pub keyword: DeclKeyword,
    pub var_type: VarType,
    pub flags: Vec<String>,
    pub assignments: Vec<DeclAssignment>,
}

/// Every initializer a declaration owns. A bare declaration contributes none.
fn decl_exprs<'a>(d: &'a Declaration, f: &mut impl FnMut(&'a Expr)) {
    for a in &d.assignments {
        if let Some(v) = &a.value {
            f(v);
        }
    }
}

/// One `name` or `name=value` within a declaration list.
///
/// Deliberately *not* an [`Assignment`]. A declaration creates a binding, so
/// three of `Assignment`'s shapes are meaningless here and are made
/// unrepresentable rather than merely unused:
///
/// * **no initializer** is `value: None`, not an in-band `Literal("")`. The
///   sentinel made `array a` (bare, works) and `array a=""` (a scalar into a
///   collection, segfaulted) indistinguishable to every reader that did not
///   also know the trick.
/// * **`+=`** is rejected by the parser (SB4065): a declaration creates, it
///   cannot append.
/// * **an index** (`array a[0]=x`) never parsed in the first place.
#[derive(Debug, Clone)]
pub struct DeclAssignment {
    pub source: NodeSource,
    pub name: String,
    /// `None` for a bare declaration (`int x`), which has no initializer at
    /// all — as distinct from `Some(Literal(""))`, an explicit empty string.
    pub value: Option<Expr>,
}

impl PartialEq for DeclAssignment {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name && self.value == other.value
    }
}

impl DeclAssignment {
    /// View a declaration's initializer as the equivalent plain `Set`
    /// assignment, for the passes that treat `int x=1` and `x=1` identically
    /// (taint, slot rebinding). `None` for a bare declaration, which assigns
    /// nothing and so has nothing for those passes to look at.
    ///
    /// One adapter rather than a parallel code path per pass: the equivalence
    /// is stated once here instead of being re-derived at each call site,
    /// where the two could drift apart silently.
    pub fn as_assignment(&self) -> Option<Assignment> {
        self.value.as_ref().map(|v| Assignment {
            name: self.name.clone(),
            index: None,
            op: AssignOp::Set,
            value: v.clone(),
        })
    }

    /// Where this declarator begins, or `statement` when it has no exact
    /// source of its own. A list's declarators are separate acquisitions, so
    /// lowering origins and adjacency sites both locate one here.
    pub fn start(&self, statement: Span) -> Span {
        match self.source.origin {
            SourceOrigin::Exact { start, .. } => start,
            SourceOrigin::Enclosing(_) | SourceOrigin::Generated => statement,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum DeclKeyword {
    Declare,
    Export,
    Readonly,
}

#[derive(Debug, Clone)]
pub struct Command {
    pub name: Expr,
    pub args: Vec<Expr>,
    pub best_effort: bool,
    /// Original literal head when PATH resolution replaces its spelling.
    pub source_name: Option<String>,
}

impl PartialEq for Command {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name && self.args == other.args && self.best_effort == other.best_effort
    }
}

impl Command {
    pub(crate) fn slice_operands(&self) -> Option<(&Expr, &[Expr], &Expr)> {
        if !matches!(&self.name.kind, ExprKind::Literal(name) if name == "slice")
            || !matches!(self.args.len(), 3 | 4)
        {
            return None;
        }
        let (source, rest) = self.args.split_first()?;
        let (destination, bounds) = rest.split_last()?;
        Some((source, bounds, destination))
    }

    /// An unset target denotes storage; only its index is evaluated.
    pub(crate) fn value_args(&self) -> impl Iterator<Item = &Expr> {
        let unset = matches!(&self.name.kind, ExprKind::Literal(name) if name == "unset");
        self.args.iter().map(move |arg| match &arg.kind {
            ExprKind::Subscript { index, .. } if unset => index.as_ref(),
            _ => arg,
        })
    }

    /// DD#99: `read SRC ARRAY` splits a value the program already holds,
    /// where `read ARRAY` reads one in from stdin or a pipe. A split reads
    /// no input at all, so it is not a reader a pipe can bind to.
    ///
    /// Its source is a value. A two-word `read` led by a flag or a bare name
    /// (`read -a f`, `read f g`) is a malformed reader rather than a split,
    /// and SB5057 says why — the same words it singles out.
    pub(crate) fn is_value_split(&self) -> bool {
        let [source, _] = self.args.as_slice() else {
            return false;
        };
        let bare = match &source.kind {
            ExprKind::Literal(word) => word.starts_with('-') || is_plain_identifier(word),
            _ => false,
        };
        matches!(&self.name.kind, ExprKind::Literal(name) if name == "read") && !bare
    }
}

pub(crate) struct UnsetTarget<'a> {
    pub name: &'a str,
    pub index: Option<&'a Expr>,
}

pub(crate) fn unset_target(arg: &Expr) -> Option<UnsetTarget<'_>> {
    let (name, index) = match &arg.kind {
        ExprKind::Literal(name) => (name.as_str(), None),
        ExprKind::Subscript { name, index } => (name.as_str(), Some(index.as_ref())),
        _ => return None,
    };
    is_plain_identifier(name).then_some(UnsetTarget { name, index })
}

/// Early analyses precede SB5063 reporting; checked passes require valid targets.
pub(crate) fn unset_targets(c: &Command) -> Option<Vec<UnsetTarget<'_>>> {
    c.args.iter().map(unset_target).collect()
}

/// SB5097 guarantees a positive decimal count. Overflow still clamps outward;
/// an empty stack is valid during discarded lowering and taint probes.
pub(crate) fn loop_jump_index(levels: Option<&str>, depth: usize) -> Option<usize> {
    if depth == 0 {
        return None;
    }
    let n = levels
        .map(|n| n.parse::<usize>().unwrap_or(usize::MAX))
        .unwrap_or(1);
    Some(depth - n.min(depth))
}

/// DD#61: the parsed form of a `attest` command. The parser encodes the
/// form positionally in `Command::args`; `classify_attest` decodes it.
///
/// | args (excluding trailing Test) | form                          |
/// |--------------------------------|-------------------------------|
/// | `[var]`                        | `Scalar` — `attest v [[…]]`    |
/// | `[binder, array]`              | `Indexed` — `attest x in a …` |
/// | `[key, val, map]`              | `Map` — `attest k v in m …`   |
#[derive(Debug, Clone, PartialEq)]
pub enum AttestForm<'a> {
    Scalar {
        var: &'a str,
    },
    Indexed {
        binder: &'a str,
        array: &'a str,
    },
    Map {
        key: &'a str,
        val: &'a str,
        map: &'a str,
    },
}

fn attest_lit(e: &Expr) -> Option<&str> {
    match &e.kind {
        ExprKind::Literal(s) => Some(s.as_str()),
        _ => None,
    }
}

/// An operand position in an arithmetic tree that is **evaluated as an
/// integer** — the positions DD#77 D1 governs.
pub(crate) enum ArithOperand<'a> {
    /// A bare name read: `x` / `$x`.
    Bare(&'a str),
    /// A `${…}` value-import: `${a[i]}`, `${m[k]}`, `${s:-5}`.
    Imported(&'a Expr),
}

/// What [`walk_arith_int_operands`] does at a single node: either this node
/// **is** an int operand, or these are the sub-expressions that hold its int
/// operands (empty for the nodes that have none).
enum ArithStep<'a> {
    Leaf(ArithOperand<'a>),
    Children(Vec<&'a ArithExpr>),
}

/// Classify one `ArithExpr` node for [`walk_arith_int_operands`].
///
/// Every variant is listed here exactly once, which is the point: the question
/// "is this position evaluated as an integer?" has one answer site, and adding
/// a variant forces an answer rather than inheriting a default.
///
/// **Total over `ArithExpr` on purpose — do not add a wildcard.**
fn arith_int_operand_step(a: &ArithExpr) -> ArithStep<'_> {
    match a {
        ArithExpr {
            kind: ArithExprKind::Var(name),
            ..
        }
        | ArithExpr {
            kind: ArithExprKind::DollarVar(name),
            ..
        } => ArithStep::Leaf(ArithOperand::Bare(name)),
        ArithExpr {
            kind: ArithExprKind::Expansion(inner),
            ..
        } => ArithStep::Leaf(ArithOperand::Imported(inner)),
        ArithExpr {
            kind: ArithExprKind::BinOp { left, right, .. },
            ..
        } => ArithStep::Children(vec![left, right]),
        ArithExpr {
            kind: ArithExprKind::UnaryOp { operand, .. },
            ..
        }
        | ArithExpr {
            kind: ArithExprKind::Paren(operand),
            ..
        } => ArithStep::Children(vec![operand]),
        ArithExpr {
            kind: ArithExprKind::Assign { value, .. },
            ..
        }
        | ArithExpr {
            kind: ArithExprKind::CompoundAssign { value, .. },
            ..
        } => ArithStep::Children(vec![value]),
        ArithExpr {
            kind:
                ArithExprKind::Ternary {
                    cond,
                    true_val,
                    false_val,
                },
            ..
        } => ArithStep::Children(vec![cond, true_val, false_val]),
        ArithExpr {
            kind: ArithExprKind::Comma(exprs),
            ..
        } => ArithStep::Children(exprs.iter().collect()),
        // A bare subscript's *index* is itself an arithmetic operand, so a bare
        // string used there (`a[s]`) is the same string→int crossing (DD#77 D1).
        // The array *name* is handled by the bare-subscript cell check, not here.
        ArithExpr {
            kind: ArithExprKind::Subscript { index, .. },
            ..
        } => ArithStep::Children(vec![index]),
        ArithExpr {
            kind: ArithExprKind::SubscriptAssign { index, value, .. },
            ..
        } => ArithStep::Children(vec![index, value]),
        ArithExpr {
            kind: ArithExprKind::FuncCall { name, args },
            ..
        } => sexpr_operand_step(name, args),
        // Nothing to report for a literal (no name) or an inc/dec target (a
        // mutation lvalue, tracked as an arith-native int).
        ArithExpr {
            kind: ArithExprKind::Literal(_),
            ..
        }
        | ArithExpr {
            kind: ArithExprKind::PostIncDec { .. },
            ..
        }
        | ArithExpr {
            kind: ArithExprKind::PreIncDec { .. },
            ..
        } => ArithStep::Children(Vec::new()),
    }
}

/// [`arith_int_operand_step`] for a DD#58 sexpr `(name args…)`. Which of its
/// parts are int operands is lowering's answer (`funccall_to_ssa`), stated by
/// a predicate kept beside that lowering, in step by hand, not restated here:
///
/// - `(x)` with no arguments, naming no compiler intrinsic, is arithmetic
///   *grouping* around a read of `x` (`resolve_nullary_sexpr`), so it is the
///   bare operand `x`. A nullary user function `(f)` lands here too: telling
///   the two apart needs the function table, and nothing needs it told —
///   every consumer is keyed on a *variable* name, and SB4019 forbids a
///   variable and a function sharing one, so visiting `f` is inert.
/// - `wait` and a user function lower each argument as an arithmetic value
///   ([`sexpr_args_are_int_operands`]), so each argument is an int operand:
///   `(g s)` is the same string→int crossing as `s` (DD#77 D1), and `(g q)`
///   the same collection-as-number fault as `q`. Not descending here let
///   both compile in silence, `(wait q)` and `(wait s)` included.
/// - Every other compiler name is not descended. `len`/`strlen` take a name
///   or a *string* operand that the intrinsic's own signature types —
///   `(len q)`, `(strlen ${a[1]})` — so visiting it would be a false
///   positive (specs `sx.26`/`sx.28`/`sx.35`, the shape that regressed when
///   the imported view first descended here); the rest are rejected with
///   arguments before any consumer could care.
///
/// [`sexpr_args_are_int_operands`]: crate::transform::expr_handlers::sexpr_args_are_int_operands
fn sexpr_operand_step<'a>(name: &'a str, args: &'a [ArithExpr]) -> ArithStep<'a> {
    if args.is_empty() && !crate::resolve::is_intrinsic(name) {
        return ArithStep::Leaf(ArithOperand::Bare(name));
    }
    if crate::transform::expr_handlers::sexpr_args_are_int_operands(name) {
        return ArithStep::Children(args.iter().collect());
    }
    ArithStep::Children(Vec::new())
}

/// The one traversal of the int-operand positions of an `ArithExpr`.
///
/// [`walk_arith_var_reads`] and [`walk_arith_imported_operands`] are two views
/// of this, in the same "two entry points into one traversal, rather than a
/// second copy of the structure that can drift" shape as
/// [`walk_arith_expansions`] / [`walk_arith_expansion_roots`]. The two views
/// must agree about *which positions are int operands* — they are halves of
/// one rule (a bare string and an imported string cell are the same crossing),
/// so a position reached by one and not the other is a hole by construction.
/// That is not hypothetical: `${s[0]}` evaded DD#77 D1 for six weeks because
/// the imported half had no walker at all.
///
/// The per-variant decisions live in [`arith_int_operand_step`]; this is only
/// the driver.
fn walk_arith_int_operands<'a>(a: &'a ArithExpr, f: &mut impl FnMut(ArithOperand<'a>)) {
    match arith_int_operand_step(a) {
        ArithStep::Leaf(op) => f(op),
        ArithStep::Children(kids) => {
            for kid in kids {
                walk_arith_int_operands(kid, f);
            }
        }
    }
}

/// DD#77 D1: invoke `f(name)` for each bare variable *read* (`x` / `$x` /
/// the grouping `(x)`) in an int-operand position of an `ArithExpr` tree,
/// including the arguments of `wait` and of a user-function sexpr. Does NOT
/// descend into `Expansion` (a `${…}` disposition or subscript is not a bare
/// operand) or into an intrinsic's name operand (`(len q)`), and does NOT
/// visit assignment/inc-dec targets (those are mutation lvalues, tracked as
/// arith-native ints).
pub fn walk_arith_var_reads(a: &ArithExpr, f: &mut impl FnMut(&str)) {
    walk_arith_int_operands(a, &mut |op| {
        if let ArithOperand::Bare(name) = op {
            f(name);
        }
    });
}

/// The companion view of [`walk_arith_var_reads`]: invoke `f` on each `${…}`
/// **value-import sitting in an int-operand position**, at its root.
///
/// Distinct from [`walk_arith_expansion_roots`], which visits every embedded
/// `${…}` anywhere in the tree *including* every sexpr argument. The
/// difference is the whole point: `(strlen ${a[1]})` contains an expansion
/// but not an integer operand, where `(g ${a[1]})` and `(wait ${p[0]})` hold
/// one each.
pub(crate) fn walk_arith_imported_operands<'a>(a: &'a ArithExpr, f: &mut impl FnMut(&'a Expr)) {
    walk_arith_int_operands(a, &mut |op| {
        if let ArithOperand::Imported(e) = op {
            f(e);
        }
    });
}

/// Invoke `f(name)` for every bare subscript (`ArithExpr::Subscript` /
/// `SubscriptAssign`) *subject* name in an arith tree, descending into every
/// sub-expr. The complement of [`walk_arith_var_reads`], which descends into a
/// subscript's index but deliberately skips its subject.
/// Visit the **bare** subscript cells (`a[i]`) in an arithmetic tree, handing
/// `f` each collection name and index.
///
/// Deliberately does **not** descend into [`ArithExpr::Expansion`]: a `${a[i]}`
/// is the braced value-import, and its callers (the bare-key and string-cell
/// checks) are about the *bare* spelling specifically. The
/// imported spelling is checked by `type_check::check_arith_expansion_string_cell`.
///
/// Descent uses the canonical total arithmetic walker; imports and the
/// parser-eliminated prefix-mutation form remain explicit leaves.
pub fn walk_arith_subscripts(a: &ArithExpr, f: &mut impl FnMut(&str, &ArithExpr)) {
    walk_arith_nodes_pruned(a, &mut |node| {
        if let ArithExpr {
            kind: ArithExprKind::Subscript { name, index },
            ..
        }
        | ArithExpr {
            kind: ArithExprKind::SubscriptAssign { name, index, .. },
            ..
        } = node
        {
            f(name, index);
        }
        !matches!(
            node,
            ArithExpr {
                kind: ArithExprKind::Expansion(_),
                ..
            } | ArithExpr {
                kind: ArithExprKind::PreIncDec { .. },
                ..
            }
        )
    });
}

/// What justifies an `attest` — the thing the author offers as evidence.
///
/// Normally a `[[ ]]` predicate. DD#93 Part D adds a second kind: an
/// int-assignment whose success *is* the validation, `attest numstr
/// (( myint = numstr ))` — the conversion can only succeed on a valid,
/// representable i64, so performing it proves the property.
#[derive(Debug, Clone, PartialEq)]
pub enum AttestPredicate<'a> {
    Test(&'a TestExpr),
    /// `target` is the int name bound clean to `value`'s result. `value` may be
    /// any expression that **references** the attested name (DG 2026-09-07):
    /// a wider RHS still requires the conversion to succeed, so the `i?` gate
    /// proves exactly as much as it does for the plain `(( t = s ))`.
    ArithConvert {
        target: &'a str,
        value: &'a ArithExpr,
    },
}

/// DD#93 Part D: decode `(( TARGET = EXPR ))` as an attest predicate. `EXPR`
/// must **reference** the attested name — computing it requires converting that
/// name, so the `i?` gate proves the same thing whether the RHS is the bare
/// source (`(( t = s ))`) or a wider expression (`(( t = s * 2 ))`).
///
/// An RHS that never mentions the attested name proves nothing about it, and is
/// not this form; `validate` reports those (SB5054).
fn attest_arith_convert<'a>(a: &'a ArithExpr, attested: &str) -> Option<(&'a str, &'a ArithExpr)> {
    let ArithExpr {
        kind: ArithExprKind::Assign { var, value },
        ..
    } = a
    else {
        return None;
    };
    arith_references_var(value, attested).then(|| (var.as_str(), value.as_ref()))
}

/// True if `a` reads `name` (`name` or `$name`) anywhere.
/// The variables an arithmetic expression **writes**: `x=…`, `x op= …`, `x++`,
/// `++x`. The companion to [`walk_arith_var_reads`], which collects reads.
///
/// Subscript writes (`a[i]=…`) are excluded on purpose — they write an element
/// of a collection that must already exist, so they introduce no new name.
pub fn walk_arith_var_writes(e: &ArithExpr, f: &mut impl FnMut(&str)) {
    match &e.kind {
        ArithExprKind::Assign { var, value } | ArithExprKind::CompoundAssign { var, value, .. } => {
            f(var);
            walk_arith_var_writes(value, f);
        }
        ArithExprKind::PostIncDec { var, .. } | ArithExprKind::PreIncDec { var, .. } => f(var),
        ArithExprKind::BinOp { left, right, .. } => {
            walk_arith_var_writes(left, f);
            walk_arith_var_writes(right, f);
        }
        ArithExprKind::UnaryOp { operand, .. } | ArithExprKind::Paren(operand) => {
            walk_arith_var_writes(operand, f)
        }
        ArithExprKind::Ternary {
            cond,
            true_val,
            false_val,
        } => {
            walk_arith_var_writes(cond, f);
            walk_arith_var_writes(true_val, f);
            walk_arith_var_writes(false_val, f);
        }
        ArithExprKind::Comma(parts) | ArithExprKind::FuncCall { args: parts, .. } => {
            parts.iter().for_each(|part| walk_arith_var_writes(part, f));
        }
        ArithExprKind::SubscriptAssign { index, value, .. } => {
            walk_arith_var_writes(index, f);
            walk_arith_var_writes(value, f);
        }
        ArithExprKind::Subscript { index, .. } => walk_arith_var_writes(index, f),
        ArithExprKind::Literal(_)
        | ArithExprKind::Var(_)
        | ArithExprKind::DollarVar(_)
        | ArithExprKind::Expansion(_) => {}
    }
}

pub fn arith_references_var(a: &ArithExpr, name: &str) -> bool {
    let mut found = false;
    walk_arith_var_reads(a, &mut |n| {
        if n == name {
            found = true;
        }
    });
    found
}

/// The target name of a `readline` command — the SINGLE source of truth,
/// shared by the transform (SSA lowering), validation (target collection +
/// taint) and type checking.
///
/// DD#99 retired the whole flag surface (`-a`, `-d`, `-f`, `-r`) and the
/// multi-target form; SB5057 rejects every one of them at validation, so by
/// the time a program reaches lowering a `readline` is exactly ONE bare
/// target name. The return type says so.
///
/// It used to be a `ReadTarget { var_names: Vec<String> }` — the shape of the
/// retired multi-target form — fed by a private `read_arg_value` that was a
/// copy of [`literal_word_text`] with `None` collapsed to `""`. That cost
/// three things: the quote-unwrapping arms were unreachable (SB5057 admits
/// only `ExprKind::Literal`, because it gates on `expr_literal_str`, which is
/// non-empty for no other variant); a non-constant word would have been
/// *invented* as the empty name, the exact failure [`literal_word_text`]'s
/// doc comment exists to forbid; and because the vec could hold any count,
/// both call sites carried a `let [name] = … else { return }` that silently
/// dropped a `readline` no input can produce.
///
/// # Panics
/// If SB5057 did not run, or stopped rejecting a shape it rejects today.
/// That is the intent: the alternative is emitting no `ReadLine` at all, so
/// the program would read nothing and say nothing about why.
pub fn readline_target(args: &[Expr]) -> String {
    let [target] = args else {
        panic!("SB5057 validated `readline` takes exactly one target");
    };
    literal_word_text(target).expect("SB5057 validated the target is a bare name")
}

/// Decode the args of a `attest` command into a [`AttestForm`] plus the
/// predicate that justifies it. Returns `None` if the args don't match any
/// attest shape (e.g. missing predicate, unexpected arity).
pub fn classify_attest(args: &[Expr]) -> Option<(AttestForm<'_>, AttestPredicate<'_>)> {
    let (last, lead) = args.split_last()?;
    match &last.kind {
        // DD#93 Part D: `attest SOURCE (( TARGET = SOURCE ))`.
        ExprKind::Arithmetic(a) => classify_attest_convert(lead, a),
        ExprKind::Test(t) => Some((attest_form_from_lead(lead)?, AttestPredicate::Test(t))),
        _ => None,
    }
}

/// DD#93 Part D: the scalar-only conversion form. The lead is a single name,
/// and the assignment's source must be that same name.
fn classify_attest_convert<'a>(
    lead: &'a [Expr],
    a: &'a ArithExpr,
) -> Option<(AttestForm<'a>, AttestPredicate<'a>)> {
    let [only] = lead else {
        return None;
    };
    let var = attest_lit(only)?;
    let (target, value) = attest_arith_convert(a, var)?;
    Some((
        AttestForm::Scalar { var },
        AttestPredicate::ArithConvert { target, value },
    ))
}

/// The attest form implied by the names before the predicate: one is a scalar,
/// two an indexed array, three a map (DD#61).
fn attest_form_from_lead(lead: &[Expr]) -> Option<AttestForm<'_>> {
    Some(match lead.len() {
        1 => AttestForm::Scalar {
            var: attest_lit(&lead[0])?,
        },
        2 => AttestForm::Indexed {
            binder: attest_lit(&lead[0])?,
            array: attest_lit(&lead[1])?,
        },
        3 => AttestForm::Map {
            key: attest_lit(&lead[0])?,
            val: attest_lit(&lead[1])?,
            map: attest_lit(&lead[2])?,
        },
        _ => return None,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pipeline {
    pub commands: Vec<Statement>,
    pub negated: bool,
}

impl Pipeline {
    /// DD#55: does any stage keep its status? The aggregate is the worst
    /// status over the stages not marked `-`, so a pipeline whose every stage
    /// is suppressed has no status left to consume. It is still a legal
    /// statement. Peels with [`Statement::stage_marks`], as lowering's
    /// per-stage suppression mask does, so the two cannot disagree.
    pub(crate) fn has_unsuppressed_stage(&self) -> bool {
        self.commands.iter().any(|stage| !stage.stage_marks().1)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct If {
    pub condition: Body,
    pub then_body: Body,
    pub elif_clauses: Vec<ElifClause>,
    pub else_body: Option<Body>,
}

/// How a diagnostic names an `if` it refuses. The conditional shorthand
/// `cmd && { … }` / `cmd || { … }` parses to one (DD#68), and a user who wrote
/// the shorthand would not recognise a bare "an `if`".
pub(crate) const IF_NOUN: &str = "an `if` (including a `cmd && { … }` / `cmd || { … }` block)";

#[derive(Debug, Clone, PartialEq)]
pub struct ElifClause {
    pub condition: Body,
    pub body: Body,
    /// The position of the `elif` keyword. An error about the clause reports
    /// it, and the `If` each clause becomes when the chain is nested carries it.
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct While {
    pub condition: Body,
    pub body: Body,
    pub until: bool, // true for `until` loops
}

impl While {
    pub(crate) fn loop_parts(&self) -> LoopParts<'_> {
        LoopParts {
            init: &[],
            condition: std::borrow::Cow::Borrowed(&self.condition),
            update: &[],
            body: &self.body,
            until: self.until,
        }
    }

    /// The keyword the user wrote, for a diagnostic that names the loop.
    pub fn keyword(&self) -> &'static str {
        if self.until {
            "until"
        } else {
            "while"
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CFor {
    /// An empty clause records omission, not a synthesized command.
    pub init: Body,
    pub condition: Body,
    pub update: Body,
    pub body: Body,
}

impl CFor {
    pub(crate) fn loop_parts(&self, span: Span) -> LoopParts<'_> {
        let condition = if self.condition.is_empty() {
            std::borrow::Cow::Owned(vec![Statement::true_cmd(span)])
        } else {
            std::borrow::Cow::Borrowed(self.condition.as_slice())
        };
        LoopParts {
            init: &self.init,
            condition,
            update: &self.update,
            body: &self.body,
            until: false,
        }
    }
}

/// Shared executable view; the source tree keeps omitted C-for clauses empty.
pub(crate) struct LoopParts<'a> {
    pub init: &'a [Statement],
    pub condition: std::borrow::Cow<'a, [Statement]>,
    pub update: &'a [Statement],
    pub body: &'a [Statement],
    pub until: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct For {
    pub variable: String,
    pub words: Vec<Expr>,
    pub body: Body,
}

/// The **DD#66 dispatch form** `[[ value { pat) … } ]]` — *not* bash
/// `case`/`esac`, which is not in the subset and has no parser production.
/// The name is a holdover from when it was lowered from bash `case`; the sole
/// producer today is `parse::parser::parse_dispatch`, and the parser's
/// `dispatch_in` treats every `StmtKind::Case` as a dispatch. Do not read a
/// surviving `case` statement into it.
#[derive(Debug, Clone, PartialEq)]
pub struct Case {
    pub value: Expr,
    pub items: Vec<CaseItem>,
    /// DD#66: the dispatch match operator — `"=="` (exact) or `"=~"` (regex).
    pub op: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CaseItem {
    pub patterns: Vec<Expr>,
    pub body: Body,
    /// DD#66/#71: the `|| { … }` default arm. `*` is an ordinary literal
    /// pattern (dispatch has no wildcards), so the default is flagged, not
    /// a synthetic `*` pattern.
    pub is_default: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Function {
    pub name: String,
    /// DD#141: the named parameters, in order. Empty for a positional
    /// function, including one written with an empty `()`.
    pub params: Vec<Param>,
    pub return_type: VarType,
    pub body: Body,
}

impl Function {
    /// DD#141: a function that names its parameters binds its leading scalar
    /// actuals to them, and reaches only the rest through `args`.
    pub fn is_named(&self) -> bool {
        !self.params.is_empty()
    }
}

/// DD#141: one named parameter. Binding resolution renames `name` in place to
/// the bound local, as it renames every other binder.
#[derive(Debug, Clone)]
pub struct Param {
    pub source: NodeSource,
    pub span: Span,
    pub name: String,
    /// The written `int`/`str`; `None` when the calls decide the type. A
    /// definition annotates every parameter or none (rule 2).
    pub annotation: Option<VarType>,
}

impl PartialEq for Param {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name && self.annotation == other.annotation && self.span == other.span
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Redirected {
    pub body: Box<Statement>,
    pub redirects: Vec<Redirect>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Redirect {
    pub fd: Option<u32>,
    pub op: RedirectOp,
    pub target: Expr,
}

impl Redirect {
    /// The fd this redirect actually affects: the explicit one when written
    /// (`2> f`), else bash's default for the operator — stdout for the
    /// write-ish ops, stdin for the read-ish ones (`<>` is a `<` form, so it
    /// defaults to stdin, not stdout).
    ///
    /// Shared by the transform and both backends.
    pub fn resolved_fd(&self) -> i64 {
        i64::from(self.fd.unwrap_or(self.op.default_fd()))
    }
}

/// DD#88: does this redirect list leave the capture pipe with a writer?
///
/// Inside `$( … )` the command starts with fd 1 attached to the capture pipe.
/// A redirect list can move that pipe around, and the capture-condition form
/// (`if x=$(cmd …)`) is only meaningful while *some* fd still holds it — DG's
/// rule, 2026-10-12. Simulated left-to-right, exactly as the kernel applies
/// them:
///
/// - `cmd 2>/dev/null` — fd 1 untouched. The capture reads stdout. **Legal.**
/// - `cmd 2>&1 >f` — fd 2 takes the pipe, then fd 1 goes to the file. The
///   capture reads *stderr*, which is the whole point of the idiom. **Legal.**
/// - `cmd >f` — the pipe is abandoned, so `x` is unconditionally empty.
///   **Rejected**, as is the other order `cmd >f 2>&1` (fd 2 dups the file,
///   not the pipe) and `&>f`, which the parser desugars to a plain `>f`.
///
/// Totally decidable: a dup target is a literal fd number or the parser
/// already rejected it (SB4048), so there is no dynamic case to be
/// conservative about. An invalid target is a broken compiler invariant,
/// not evidence that a descriptor no longer holds the pipe.
pub fn redirects_preserve_capture<'a>(redirects: impl IntoIterator<Item = &'a Redirect>) -> bool {
    // The fds still pointing at the capture pipe. Starts as just stdout.
    let mut holding: Vec<i64> = vec![1];
    for r in redirects {
        let fd = r.resolved_fd();
        let now_holds = redirect_inherits_capture(r, &holding);
        holding.retain(|&held| held != fd);
        if now_holds {
            holding.push(fd);
        }
    }
    !holding.is_empty()
}

/// **Total over `RedirectOp` on purpose — do not add a wildcard.** A new
/// operator must say whether its destination inherits the capture pipe.
fn redirect_inherits_capture(r: &Redirect, holding: &[i64]) -> bool {
    match r.op {
        RedirectOp::Write | RedirectOp::Append | RedirectOp::Read | RedirectOp::ReadWrite => false,
        RedirectOp::DupOutput | RedirectOp::DupInput => {
            holding.contains(&validated_fd_number(&r.target))
        }
    }
}

/// The literal fd named by `>&`/`<&` (SB4048) or `close` (SB4052): decimal
/// digits in the nonnegative i32 range. A broken invariant must not silently
/// remove a capture writer or omit a descriptor from the private-fd exclusion set.
pub(crate) fn validated_fd_number(target: &Expr) -> i64 {
    let parsed = match &target.kind {
        ExprKind::Literal(s) if !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) => {
            s.parse::<i32>().ok()
        }
        _ => None,
    };
    i64::from(parsed.expect("SB4048/SB4052 validated a literal descriptor in 0..2147483647"))
}

/// Numeral shape for value/producer parsing; integer admission checks the range.
pub(crate) fn is_decimal_numeral(text: &str) -> bool {
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
}

/// An unquoted decimal word admitted by an integer sink.
pub(crate) fn int_sink_literal_value(text: &str) -> Option<i64> {
    text.parse().ok()
}

/// The first invalid substring field in its original spelling. Decimal
/// validation retains the existing parenthesis normalization.
pub(crate) fn bad_substring_part(text: &str) -> Option<String> {
    let parts: Vec<&str> = text.split(':').collect();
    match parts.as_slice() {
        [offset] | [offset, ""] => not_an_int(offset),
        [offset, length] => not_an_int(offset).or_else(|| not_an_int(length)),
        _ => Some(text.to_string()),
    }
}

fn not_an_int(part: &str) -> Option<String> {
    part.replace(['(', ')'], "")
        .parse::<i64>()
        .err()
        .map(|_| part.to_string())
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RedirectOp {
    Write,     // >
    Append,    // >>
    Read,      // <
    DupOutput, // >&
    DupInput,  // <&
    ReadWrite, // <>
}

impl RedirectOp {
    pub(crate) fn default_fd(self) -> u32 {
        match self {
            Self::Write | Self::Append | Self::DupOutput => 1,
            Self::Read | Self::DupInput | Self::ReadWrite => 0,
        }
    }

    /// Runtime redirect modes, not platform open(2) flags.
    pub(crate) fn open_flags(self) -> Option<i64> {
        match self {
            Self::Write => Some(1),
            Self::Append => Some(2),
            Self::Read => Some(0),
            Self::ReadWrite => Some(3),
            Self::DupOutput | Self::DupInput => None,
        }
    }
}

/// Private backups must not occupy a named target or a closed dup source.
pub(crate) fn redirect_referenced_fds(redirects: &[Redirect]) -> Vec<i64> {
    let mut fds = Vec::with_capacity(redirects.len() * 2);
    for redir in redirects {
        fds.push(i64::from(redir.fd.unwrap_or(redir.op.default_fd())));
        if matches!(redir.op, RedirectOp::DupOutput | RedirectOp::DupInput) {
            fds.push(validated_fd_number(&redir.target));
        }
    }
    fds.sort_unstable();
    fds.dedup();
    fds
}

/// Keep runtime bookkeeping clear of source fds in every scope, including
/// captures, functions and handlers. Ordinary numeric operands are not fd names.
pub(crate) fn program_referenced_fds(program: &Program) -> Vec<i64> {
    let mut fds = std::collections::BTreeSet::new();
    for body in program.bodies() {
        walk_stmt_tree(body, &mut |stmt| collect_stmt_fds(stmt, &mut fds));
    }
    fds.into_iter().collect()
}

/// The descriptor numbers one statement names itself (not its children).
pub(crate) fn statement_referenced_fds(stmt: &Statement) -> std::collections::BTreeSet<i64> {
    let mut fds = std::collections::BTreeSet::new();
    collect_stmt_fds(stmt, &mut fds);
    fds
}

/// Total over statement metadata; do not add a wildcard.
fn collect_stmt_fds(stmt: &Statement, fds: &mut std::collections::BTreeSet<i64>) {
    match &stmt.kind {
        StmtKind::Redirected(r) => fds.extend(redirect_referenced_fds(&r.redirects)),
        StmtKind::Command(c) => {
            if matches!(&c.name.kind, ExprKind::Literal(name) if name == "close") {
                let fd = c
                    .args
                    .first()
                    .map(validated_fd_number)
                    .expect("SB4052 requires a literal descriptor number");
                fds.insert(fd);
            }
        }
        StmtKind::Assignment(_)
        | StmtKind::Declaration(_)
        | StmtKind::Pipeline(_)
        | StmtKind::If(_)
        | StmtKind::While(_)
        | StmtKind::CFor(_)
        | StmtKind::For(_)
        | StmtKind::Case(_)
        | StmtKind::Function(_)
        | StmtKind::List(_)
        | StmtKind::Group(_)
        | StmtKind::Suppressed(_)
        | StmtKind::Negated(_)
        | StmtKind::ArithTest(_)
        | StmtKind::ReturnProducer(_) => {}
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct List {
    pub op: ListOp,
    pub left: Box<Statement>,
    pub right: Box<Statement>,
}

pub(crate) struct CaughtAttest<'a> {
    pub statement: &'a Statement,
    pub command: &'a Command,
    pub negated: bool,
}

pub(crate) fn caught_attest(stmt: &Statement) -> Option<CaughtAttest<'_>> {
    let (statement, negated) = match &stmt.kind {
        StmtKind::Pipeline(p) if p.negated && p.commands.len() == 1 => (&p.commands[0], true),
        _ => (stmt, false),
    };
    let StmtKind::Command(command) = &statement.kind else {
        return None;
    };
    matches!(&command.name.kind, ExprKind::Literal(name) if name == "attest").then_some(
        CaughtAttest {
            statement,
            command,
            negated,
        },
    )
}

impl List {
    pub(crate) fn caught_attest_if(&self) -> Option<(If, bool)> {
        if self.op == ListOp::Background {
            return None;
        }
        let caught = caught_attest(&self.left)?;
        let right_on_success = (self.op == ListOp::And) != caught.negated;
        let right = vec![self.right.as_ref().clone()];
        let (then_body, else_body) = if right_on_success {
            (right, None)
        } else {
            (vec![], Some(right))
        };
        Some((
            If {
                condition: (vec![caught.statement.clone()]).into(),
                then_body: (then_body).into(),
                elif_clauses: vec![],
                else_body: (else_body).map(Into::into),
            },
            caught.negated,
        ))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ListOp {
    And,        // &&
    Or,         // ||
    Background, // &
}

#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub body: Body,
    /// The spelling the group stands for. Arithmetic commas are parser-built,
    /// so a check that judges what the user wrote must ask this
    /// rather than read every group as a `{ }`.
    pub origin: GroupOrigin,
}

/// Which source spelling a [`Group`] stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupOrigin {
    /// `{ … }`, written as such. Parsed only to be refused: braces delimit a
    /// body, and a group is no sash command (SB4082, DD#68), so none survives
    /// the parse.
    Braced,
    /// One `(( a, b ))` whose comma carries a mutation, split so each part is
    /// its own statement (DD#31). It is still the single arithmetic command
    /// the user wrote.
    ArithComma,
}

/// A `$( … )` capture: a string assignment from exactly one producer, not a
/// body or a subshell (DD139).
///
/// The parser builds [`Capture::Parsed`] whatever the parentheses hold, so a
/// refused shape draws a located diagnostic naming its repair rather than a
/// parse error. `capture::check` refuses every shape DD139 does not allow
/// (SB5113), and `capture::convert` then turns each capture into a
/// [`Capture::Producer`]. Every pass after that holds one producer.
#[derive(Debug, Clone, PartialEq)]
pub enum Capture {
    /// As parsed, before `capture::check` has judged it.
    Parsed(Body),
    /// After `capture::convert`: the one producer DD139 allows.
    Producer(Producer),
}

/// The one producer a converted capture holds: one statement, which is never
/// a body. The capture's identity is its `CommandSubstitution` expression's.
///
/// Only [`Producer::new`] and [`Producer::isolated`] build one, and both ICE
/// on a shape `capture::check` refuses, so no pass after the conversion can
/// hold one.
#[derive(Debug, Clone, PartialEq)]
pub struct Producer {
    statement: Box<Statement>,
    /// DD#139 rule 6: the `exec` word of `$(exec f …)`. `capture::convert`
    /// removes it, leaving the ordinary call `f …` beneath the producer's
    /// marks and redirect, so every pass sees that call; its presence is
    /// what says the call runs in a forked child.
    isolation: Option<Box<Expr>>,
}

impl Producer {
    pub(crate) fn new(statement: Statement) -> Self {
        crate::capture::assert_producer(&statement);
        Self {
            statement: Box::new(statement),
            isolation: None,
        }
    }

    /// `$(exec f …)` (DD#139 rule 6), already rewritten to the call `f …`;
    /// `exec` is the word the rewrite removed.
    pub(crate) fn isolated(statement: Statement, exec: Expr) -> Self {
        crate::capture::assert_producer(&statement);
        Self {
            statement: Box::new(statement),
            isolation: Some(Box::new(exec)),
        }
    }

    /// Whether the call runs in a forked child (`$(exec f …)`): only its
    /// output and its status come back.
    pub fn is_isolated(&self) -> bool {
        self.isolation.is_some()
    }

    /// The `exec` word of an isolated producer, which keeps its own source
    /// identity.
    pub fn isolation(&self) -> Option<&Expr> {
        self.isolation.as_deref()
    }

    /// The statement as written: an isolated call with its `exec` word put
    /// back, for an artifact that renders the source.
    pub(crate) fn written(&self) -> Statement {
        let mut statement = (*self.statement).clone();
        if let Some(exec) = &self.isolation {
            let c = statement
                .producer_command_mut()
                .expect("an isolated producer is a call");
            let call = std::mem::replace(&mut c.name, (**exec).clone());
            c.args.insert(0, call);
        }
        statement
    }

    /// The call an isolated producer runs in its child, beneath its marks and
    /// its redirect; `None` for a producer that is not isolated.
    pub(crate) fn isolated_call(&self) -> Option<&Command> {
        self.isolation.as_ref()?;
        Some(
            self.statement
                .producer_command()
                .expect("an isolated producer is a call"),
        )
    }

    /// Whether the producer's own `-` or `!` consumes its status
    /// ([`Statement::producer_status_consumed`]).
    pub(crate) fn status_consumed(&self) -> bool {
        self.statement.producer_status_consumed()
    }

    /// The one statement.
    pub fn statement(&self) -> &Statement {
        &self.statement
    }

    /// Mutable [`Self::statement`], for a source-preserving rewrite (command
    /// resolution, binding resolution), which keeps the producer's shape.
    pub fn statement_mut(&mut self) -> &mut Statement {
        &mut self.statement
    }

    /// The command whose value this producer resolves, through a leading `-`
    /// ([`value_command`]). Suppression changes checking, not the value or its
    /// type; a pipeline, a redirected command or an isolated call has no value
    /// command, because its output is what the capture reads.
    pub(crate) fn value_command(&self) -> Option<&Command> {
        if self.is_isolated() {
            return None;
        }
        value_command(&self.statement)
    }
}

const UNCONVERTED: &str = "ICE: a capture was read as one producer before `capture::convert`";

impl Capture {
    /// The statements this capture holds: everything parsed, or its one
    /// producer.
    pub fn statements(&self) -> &[Statement] {
        match self {
            Self::Parsed(body) => body,
            Self::Producer(producer) => std::slice::from_ref(&*producer.statement),
        }
    }

    /// Mutable [`Self::statements`]. A slice, so no pass can add a second
    /// statement to a producer or take its only one away.
    pub fn statements_mut(&mut self) -> &mut [Statement] {
        match self {
            Self::Parsed(body) => body,
            Self::Producer(producer) => std::slice::from_mut(&mut *producer.statement),
        }
    }

    /// The one producer. Every pass after `capture::convert` may ask.
    pub fn producer(&self) -> &Producer {
        match self {
            Self::Producer(producer) => producer,
            Self::Parsed(_) => unreachable!("{UNCONVERTED}"),
        }
    }

    /// Mutable [`Self::producer`].
    pub fn producer_mut(&mut self) -> &mut Producer {
        match self {
            Self::Producer(producer) => producer,
            Self::Parsed(_) => unreachable!("{UNCONVERTED}"),
        }
    }
}

// ── Expression types ──────────────────────────────────────────

/// An expression — anything that produces a value (word, string,
/// variable expansion, command substitution, arithmetic, array).
pub type Expr = Node<ExprKind>;

impl PartialEq for Expr {
    fn eq(&self, other: &Self) -> bool {
        self.kind == other.kind && self.span == other.span
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExprKind {
    /// A literal word: hello, *.txt, -f
    Literal(String),

    /// A double-quoted string with interpolated parts
    DoubleQuoted(Vec<Expr>),

    /// A single-quoted (raw) string
    SingleQuoted(String),

    /// $var or $1 or $@ etc.
    SimpleExpansion(String),

    /// ${var}, ${var:-default}, ${var%%pattern}, etc.
    ParameterExpansion(ParameterExpansion),
    /// Associative array subscript: ${MAP[$KEY]}
    Subscript { name: String, index: Box<Expr> },

    /// `$(producer)` — a string assignment from one producer (DD139).
    CommandSubstitution(Capture),

    /// `$(<file)` — the slurp form. A first-class node, NOT a desugar.
    ///
    /// It used to be rewritten at parse time into `$(cat file)`, which forked
    /// a process and embedded `/usr/bin/cat` in a supposedly self-contained
    /// static binary. The entire point of the spelling in bash is that it does
    /// not fork, so the syntax was promising an optimization the
    /// implementation inverted.
    SlurpFile(Box<Expr>),

    /// $((expr)) — structured arithmetic expression
    Arithmetic(Box<ArithExpr>),

    /// Concatenation of adjacent expressions: "$var"/path
    Concat(Vec<Expr>),

    /// Array literal: ("a" "b" "c")
    Array(Vec<Expr>),
    /// Associative array literal: ([key1]=val1 [key2]=val2)
    AssocArray(Vec<(String, Expr)>),

    /// Test expression inside [[ ]] or [ ]
    Test(TestExpr),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterExpansion {
    pub name: String,
    pub operator: Option<String>, // :-, :=, :+, %, %%, #, ##, etc.
    pub operand: Option<Box<Expr>>,
    /// `${a[i]:OP}` — an array/map cell subject. `None` for a plain scalar
    /// `${name:OP}`; `Some(index)` when the disposition applies to a cell
    /// (DG: a string cell behaves like a string variable). Only the `:-`/`:?`
    /// dispositions carry a cell subject; other operators reject upstream.
    pub index: Option<Box<Expr>>,
    /// DD#91 (2026-09-09 addendum): the `!` in `${x:!}` / `${x:!~}` / `@{a:!-W}`.
    ///
    /// A **modifier**, not a disposition: `-`/`?`/`~` say what to do when the
    /// value is absent, `!` forces the subject read past its taint guard.
    /// This does not validate the data. A separate flag ensures that the
    /// two cannot be conflated again — the retired `arrvals_trust` operator
    /// combined elision and a forced read, making the override inherit elision's
    /// position restriction.
    pub taint_off: bool,
}

/// Test expression inside [[ ]] conditionals.
pub type TestExpr = Node<TestExprKind>;

impl PartialEq for TestExpr {
    fn eq(&self, other: &Self) -> bool {
        self.kind == other.kind
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum TestExprKind {
    /// -f file, -n str, -z str, etc.
    Unary { op: String, operand: Box<Expr> },
    /// str = str, num -eq num, etc.
    Binary {
        left: Box<Expr>,
        op: String,
        right: Box<Expr>,
    },
    /// ! expr
    Not(Box<TestExpr>),
    /// expr && expr
    And(Box<TestExpr>, Box<TestExpr>),
    /// expr || expr
    Or(Box<TestExpr>, Box<TestExpr>),
}

// ── Arithmetic expressions ─────────────────────────────────────────────

/// Structured arithmetic expression produced by the Pratt parser.
pub type ArithExpr = Node<ArithExprKind>;

impl PartialEq for ArithExpr {
    fn eq(&self, other: &Self) -> bool {
        self.kind == other.kind
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ArithExprKind {
    /// Integer literal: 0, 42, 0xFF, 0o17, 2#101
    Literal(i64),
    /// Variable reference: x, count (bare name in arithmetic context)
    Var(String),
    /// $var or $1 — explicit dollar-prefixed variable
    DollarVar(String),
    /// Binary operation: left op right
    BinOp {
        left: Box<ArithExpr>,
        op: IrArithOp,
        right: Box<ArithExpr>,
    },
    /// Unary prefix: -x, +x, !x, ~x
    UnaryOp {
        op: IrUnaryArithOp,
        operand: Box<ArithExpr>,
    },
    /// Post-increment/decrement: x++, x--
    PostIncDec {
        var: String,
        inc: bool, // true = ++, false = --
    },
    /// Pre-increment/decrement: ++x, --x
    PreIncDec { var: String, inc: bool },
    /// Assignment: var = expr
    Assign { var: String, value: Box<ArithExpr> },
    /// Compound assignment: var += expr, var -= expr, etc.
    CompoundAssign {
        var: String,
        op: IrArithOp,
        value: Box<ArithExpr>,
    },
    /// Ternary: cond ? true_val : false_val
    Ternary {
        cond: Box<ArithExpr>,
        true_val: Box<ArithExpr>,
        false_val: Box<ArithExpr>,
    },
    /// Comma operator: expr, expr, ...
    Comma(Vec<ArithExpr>),
    /// Function call (DD#58 sexpr): (name arg1 arg2 ...)
    FuncCall { name: String, args: Vec<ArithExpr> },
    /// Parenthesized grouping
    Paren(Box<ArithExpr>),
    /// A `${…}` normal-expansion rvalue imported into arithmetic — e.g.
    /// `${a[i]}` / `${m[k]}` (a subscript cell read). The inner `Expr` is
    /// parsed by NORMAL expansion rules (so a map's string key works) and
    /// lowered by the ordinary `expr_to_value` path; it is rvalue-only (never
    /// an assignment target). Also carries a bare map cell's wholly quoted key.
    Expansion(Box<Expr>),
    /// Bare cell in arithmetic (DD#79): arrays take an arithmetic index; maps
    /// take a wholly quoted string word carried by `Expansion`. Lvalue forms
    /// are `SubscriptAssign`; dollar-prefixed cells remain value imports.
    Subscript { name: String, index: Box<ArithExpr> },
    /// DD#79: a bare cell as an
    /// assignment target — `a[i] = v` (`op` None), `a[i] op= v` (`op` Some),
    /// and `a[i]++`/`a[i]--` (lowered to `op = Add/Sub`, `value = 1`). `index`
    /// uses the read's key grammar; `value` is an arithmetic expression.
    SubscriptAssign {
        name: String,
        index: Box<ArithExpr>,
        op: Option<IrArithOp>,
        value: Box<ArithExpr>,
    },
}

/// Why every downstream `PreIncDec` arm is an ICE. The node exists only
/// between `parse_pre_incdec`, which builds it so the diagnostic can name the
/// variable, and `reject_prefix_incdec`, which raises SB4020 at both arith
/// entry points (`parse_arith_expansion`, `parse_arith_slot` — the latter
/// covering all three C-style `for` slots) and at both `parse_arith_str`
/// bypass callers. No pass after the parser can receive one.
///
/// That last sentence was **false for ten shapes** until 2026-09-19.
/// `reject_prefix_incdec` walked the tree by hand and ended in `_ => Ok(())`,
/// so it never entered a ternary branch, a unary operand, or the value of a
/// subscript assignment — `(( 1 ? ++x : 0 ))`, `(( y = -(++x) ))` and
/// `(( a[0] = ++i ))` all reached a downstream arm and crashed the compiler.
/// It now delegates to `ArithExpr::children()`, which is total, so a new
/// variant cannot silently reopen the hole. Specs `31.107`-`31.116`.
///
/// An invariant asserted in a doc comment and enforced by a partial walk is
/// not an invariant. If you add a `PreIncDec` arm anywhere, keep it an ICE —
/// but know that what makes it unreachable is one function, and check it.
///
/// It gets its own arm rather than riding along with `PostIncDec` because
/// `x++` is ALLOWED and `++x` is REJECTED: merging them makes a regression in
/// the parse-time rejection silently *succeed*, lowering `++x` into
/// `x = x + 1` and emitting working code for a form the language forbids.
pub(crate) const PREFIX_INCDEC_INVARIANT: &str =
    "prefix ++/-- never survives the parser: reject_prefix_incdec raises \
     SB4020 at both arith entry points";

/// Why `emit_ir` never serialises an arithmetic `++`/`--`, compound assignment
/// or `a[i]` mutation, and serialises `=` only as an attest predicate.
///
/// `emit_ir` renders the post-validate AST, so every such node has already
/// been lowered away or rejected:
///
///   - a top-level `(( a++ ))`, `(( a[i] += 5 ))` or `(( (a=1) ))` was
///     rewritten into a `Statement::Assignment` by `parse::lower_arith_command`,
///     and a C-style `for` header was desugared the same way, so no `ArithExpr`
///     survives;
///   - a write used as an operand is rejected, whole-tree, wherever it stands:
///     in an assignment's value or index by `parse::reject_nested_mutation`
///     (SB4020), in a `(( … ))` statement by `validate_arith_as_statement`
///     (SB4020), in a condition by `validate_arith_in_condition` (SB5007), and
///     in a `$(( … ))` value by `validate::check_arith_value_mutation` (SB4020);
///   - an attest predicate that is not exactly `(( TARGET = SOURCE ))` is
///     SB5054. That top-level `=` is the one write `emit_ir` sees: DD#93 keeps
///     it as the attest's conversion, so `Assign` has an arm and these do not.
///
/// A `(( … ))` statement's operands used to be the exception: the transform
/// hoisted a plain or compound assignment out of them, so `Assign` and
/// `CompoundAssign` reached the serialiser from any statement (journal 729).
/// The attest route once bypassed every rule as well, closed in journal 344 by
/// completing `parse::reject_nested_mutation`.
pub(crate) const ARITH_IR_MUTATION_INVARIANT: &str =
    "`++`/`--`, compound and `a[i]` mutations are lowered away at parse time or \
     rejected (SB4020, SB5007, SB5054) before emit_ir renders the AST";

impl ArithExpr {
    pub(crate) fn quoted_subscript_key(&self) -> Option<&Expr> {
        match self {
            ArithExpr {
                kind: ArithExprKind::Expansion(expr),
                ..
            } if matches!(
                expr.kind,
                ExprKind::SingleQuoted(_) | ExprKind::DoubleQuoted(_)
            ) =>
            {
                Some(expr)
            }
            _ => None,
        }
    }

    /// The arithmetic-valued view of `children`, using lowering's word boundaries.
    /// Total over `ArithExprKind`; do not add a wildcard.
    fn value_children(&self) -> Vec<&ArithExpr> {
        match &self.kind {
            ArithExprKind::FuncCall { name, .. }
                if crate::transform::expr_handlers::is_arith_int_intrinsic(name) =>
            {
                Vec::new()
            }
            ArithExprKind::Subscript { index, .. } if index.quoted_subscript_key().is_some() => {
                Vec::new()
            }
            ArithExprKind::SubscriptAssign { index, value, .. }
                if index.quoted_subscript_key().is_some() =>
            {
                vec![value]
            }
            ArithExprKind::Literal(_)
            | ArithExprKind::Var(_)
            | ArithExprKind::DollarVar(_)
            | ArithExprKind::BinOp { .. }
            | ArithExprKind::UnaryOp { .. }
            | ArithExprKind::PostIncDec { .. }
            | ArithExprKind::PreIncDec { .. }
            | ArithExprKind::Assign { .. }
            | ArithExprKind::CompoundAssign { .. }
            | ArithExprKind::Ternary { .. }
            | ArithExprKind::Comma(_)
            | ArithExprKind::FuncCall { .. }
            | ArithExprKind::Paren(_)
            | ArithExprKind::Expansion(_)
            | ArithExprKind::Subscript { .. }
            | ArithExprKind::SubscriptAssign { .. } => self.children(),
        }
    }

    /// [`children`](Self::children), each paired with whether it is
    /// arithmetic-valued: an intrinsic's word operand or a quoted map key is
    /// not, and only the expansions embedded in it are evaluated.
    pub(crate) fn evaluated_children(&self) -> Vec<(&ArithExpr, bool)> {
        let values = self.value_children();
        self.children()
            .into_iter()
            .map(|child| (child, values.iter().any(|v| std::ptr::eq(*v, child))))
            .collect()
    }

    /// The immediate sub-expressions of this node, in source order.
    ///
    /// Naming the children in one place rather than re-deriving the shape in
    /// every walker keeps each walker a single loop: a traversal only has to
    /// spell out the variants it treats *specially* and can delegate the rest.
    /// `Expansion` holds an `Expr`, not an `ArithExpr`, so it has no children
    /// here — a walker that needs to descend into it must say so itself.
    ///
    /// **Total over `ArithExpr` on purpose — do not add a wildcard.**
    /// `reject_prefix_incdec` and [`walk_arith_nodes`] both
    /// delegate their own totality claim to this function, so the no-wildcard
    /// rule has to be enforced *here* or it is enforced nowhere.
    pub(crate) fn children(&self) -> Vec<&ArithExpr> {
        match self {
            ArithExpr {
                kind: ArithExprKind::PreIncDec { .. },
                ..
            } => unreachable!("{}", PREFIX_INCDEC_INVARIANT),
            ArithExpr {
                kind: ArithExprKind::BinOp { left, right, .. },
                ..
            } => vec![&**left, &**right],
            ArithExpr {
                kind: ArithExprKind::SubscriptAssign { index, value, .. },
                ..
            } => vec![&**index, &**value],
            ArithExpr {
                kind:
                    ArithExprKind::Ternary {
                        cond,
                        true_val,
                        false_val,
                    },
                ..
            } => vec![&**cond, &**true_val, &**false_val],
            ArithExpr {
                kind: ArithExprKind::UnaryOp { operand: e, .. },
                ..
            }
            | ArithExpr {
                kind: ArithExprKind::Paren(e),
                ..
            }
            | ArithExpr {
                kind: ArithExprKind::Subscript { index: e, .. },
                ..
            }
            | ArithExpr {
                kind: ArithExprKind::Assign { value: e, .. },
                ..
            }
            | ArithExpr {
                kind: ArithExprKind::CompoundAssign { value: e, .. },
                ..
            } => vec![&**e],
            ArithExpr {
                kind: ArithExprKind::Comma(es),
                ..
            }
            | ArithExpr {
                kind: ArithExprKind::FuncCall { args: es, .. },
                ..
            } => es.iter().collect(),
            ArithExpr {
                kind: ArithExprKind::Literal(_),
                ..
            }
            | ArithExpr {
                kind: ArithExprKind::Var(_),
                ..
            }
            | ArithExpr {
                kind: ArithExprKind::DollarVar(_),
                ..
            }
            | ArithExpr {
                kind: ArithExprKind::Expansion(_),
                ..
            }
            | ArithExpr {
                kind: ArithExprKind::PostIncDec { .. },
                ..
            } => Vec::new(),
        }
    }
}

/// True if `a` contains an arithmetic mutation (`x = …`, `x += …`, `x++`/`x--`,
/// `a[i] = …`) anywhere in its tree. `validate` uses it to reject a mutation
/// that can't take effect where it sits (SB4020). A mutation node
/// short-circuits to `true` without recursing into its rvalue.
pub(crate) fn arith_has_mutation(a: &ArithExpr) -> bool {
    mutation_target_in(a).is_some()
}

/// Binary arithmetic operators (IR level).
/// Mirrors ssa::ArithOp but lives in the IR for clean layering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IrArithOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Pow,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
    Shl,
    Shr,
    BitAnd,
    BitOr,
    BitXor,
}

/// The **source spelling** of an arithmetic operator — `Add` → `"+"`.
///
/// Total over `IrArithOp` on purpose. The renderers that quote an expression
/// back to the user used to cover a handful of operators and fall to `"?"`
/// for the rest, so `(( y + (x *= 2) ))` was reported as `y ? ...` — an
/// operator the author never wrote. A brief is read as a quotation; showing
/// a different operator than the source is worse than showing less.
///
/// `emit_ir::arith_op` is **not** a rival (DD#116): it renders Janet keywords
/// (`:add`) for the DD#104 IR seam, which is a different output language.
///
/// **Total over `IrArithOp` on purpose — do not add a wildcard.**
pub fn arith_op_str(op: IrArithOp) -> &'static str {
    match op {
        IrArithOp::Add => "+",
        IrArithOp::Sub => "-",
        IrArithOp::Mul => "*",
        IrArithOp::Div => "/",
        IrArithOp::Mod => "%",
        IrArithOp::Pow => "**",
        IrArithOp::Eq => "==",
        IrArithOp::Ne => "!=",
        IrArithOp::Lt => "<",
        IrArithOp::Le => "<=",
        IrArithOp::Gt => ">",
        IrArithOp::Ge => ">=",
        IrArithOp::And => "&&",
        IrArithOp::Or => "||",
        IrArithOp::Shl => "<<",
        IrArithOp::Shr => ">>",
        IrArithOp::BitAnd => "&",
        IrArithOp::BitOr => "|",
        IrArithOp::BitXor => "^",
    }
}

/// How an assignment is quoted in a diagnostic: `x = ...`.
///
/// The RHS is deliberately elided — the brief names the *shape*, not the
/// value. This is the **only** place that string is built. It was previously
/// written out at four independent sites, which is why `if (( x = 5 ))` and
/// the arm that looked like it produced that message were indistinguishable
/// from the output alone; telling them apart took instrumentation.
pub fn assign_brief(var: &str) -> String {
    format!("{var} = ...")
}

/// How a compound assignment is quoted in a diagnostic: `x *= ...`.
///
/// Derived from [`arith_op_str`], so a new operator cannot be spelled `?=`
/// here by omission. (Comparison variants cannot reach this — `x === ...`
/// is not a thing a parser can build — but the mapping is total anyway.)
pub fn compound_assign_brief(var: &str, op: IrArithOp) -> String {
    format!("{var} {}= ...", arith_op_str(op))
}

/// How a post-increment is quoted in a diagnostic: `x++`.
pub fn incdec_brief(var: &str, inc: bool) -> String {
    format!("{var}{}", if inc { "++" } else { "--" })
}

/// The *target* of a mutation, named without claiming how it was spelled.
///
/// For sites that see a lowered assignment rather than its source spelling.
/// Scalar compound mutations become ordinary assignments; cell mutations
/// retain their arithmetic operator, but not the distinction between `++`
/// and `+= 1`. Neither form can reconstruct the original spelling.
///
/// That site used to call [`assign_brief`] regardless, so SB5007 reported
/// `mutation x = ...` for `if (( x++ ))` — which is not an assignment at all —
/// and `mutation a = ...` for `if (( a[0] -= 2 ))`, naming the whole array
/// rather than the element. A brief is read as a quotation, and showing a
/// different operator than the source is worse than showing less
/// (see [`arith_op_str`]), so this names the target and claims no operator.
///
/// Reconstructing the spelling from the decomposed `BinOp` is deliberately
/// *not* done: `(( x = x - 2 ))` decomposes identically to `(( x -= 2 ))`, so
/// any such guess misquotes one of the two.
///
/// The index is elided as `a[…]` rather than rendered, matching how every
/// other diagnostic names a cell (`bare_string_cell_error`,
/// `scalar_subscript_diag`, `reject_scalar_rhs_read`, SB5006). Since it is
/// never printed, `subscripted` carries only its *presence* — which lets the
/// two callers pass indices of different types (an `Expr` on the decomposed
/// path, an `ArithExpr` on the nested one) without a second renderer.
pub fn mutation_target_brief(name: &str, subscripted: bool) -> String {
    if subscripted {
        format!("{name}[…]")
    } else {
        name.to_string()
    }
}

/// The target of the first mutation inside `a`, or `None` if it holds none.
///
/// **The *whether* and the *which* are one traversal.** DG's rule is that a
/// mutation diagnostic names its target (`mutation of x`) rather than quoting
/// the surrounding expression, so every such site needs both answers; deriving
/// them separately is how a predicate and its renderer drift apart, which is
/// the defect this whole family already had three times over. `arith_has_mutation`
/// is therefore defined as `is_some()` on this, not as a parallel match.
///
/// Order is "first found, depth-first". An expression with two mutations is
/// rejected on either name — the diagnostic says *that* a mutation is here,
/// and one target is enough to point at it.
pub(crate) fn mutation_target_in(a: &ArithExpr) -> Option<String> {
    match a {
        ArithExpr {
            kind: ArithExprKind::PreIncDec { .. },
            ..
        } => unreachable!("{}", PREFIX_INCDEC_INVARIANT),
        ArithExpr {
            kind: ArithExprKind::Assign { var, .. },
            ..
        }
        | ArithExpr {
            kind: ArithExprKind::CompoundAssign { var, .. },
            ..
        }
        | ArithExpr {
            kind: ArithExprKind::PostIncDec { var, .. },
            ..
        } => Some(mutation_target_brief(var, false)),
        ArithExpr {
            kind: ArithExprKind::SubscriptAssign { name, .. },
            ..
        } => Some(mutation_target_brief(name, true)),
        _ => a.children().into_iter().find_map(mutation_target_in),
    }
}

/// Quote an arithmetic expression back to the user inside a diagnostic.
///
/// **The only renderer.** There were three — `validate::arith_brief`,
/// `parse::arith::brief_arith`, and the dispatch half of
/// `expansion_mutation_brief` — all built on the same four primitives above
/// and all dispatching separately, so each knew a different subset of
/// `ArithExpr`. The same defect was then found and fixed *twice*,
/// independently, in two of them: `expansion_mutation_brief` once printed
/// `x = ...` for a compound assign (its own doc records the fix), and this
/// function once rendered fourteen of nineteen operators as `?` (spec 31.63).
/// Neither fix reached `brief_arith`, which still had no `CompoundAssign` arm
/// years later. A shared vocabulary with duplicated dispatch gets repaired one
/// copy per bug report, forever.
///
/// **This does not report mutations.** Every site that rejects a *mutation*
/// names its target instead ([`mutation_target_in`], DG 2026-09-23), because a
/// quotation invites the reader to compare it with their source and four of
/// the five sites could not produce one that matched. What is left here are
/// the two sites that quote a **non**-mutation: a bare statement's comparison
/// or value, and a non-final comma part that was required to be a mutation and
/// is not. For those the expression *is* the complaint, so quoting it is the
/// message.
///
/// **Total over `ArithExpr` on purpose — do not add a wildcard.** A new variant must decide how it is
/// quoted instead of inheriting `...` from a `_` arm — that is how the `?`
/// regression above happened. The variants that do render `...` are listed
/// explicitly: eliding is honest here, because it says *less* rather than
/// something *else*, and the elided sub-expression is no longer ever the thing
/// being rejected — that was the `Paren` complaint, and naming the target
/// answered it.
///
/// **Which mutation arms are live is not obvious, and has been mis-measured
/// three times.** They are reached only as an operand of the non-mutation
/// being quoted, and only via the **unparenthesised right operand** of a
/// binary operator — a parenthesised one arrives wrapped in `Paren` and elides:
///
/// ```text
/// if (( 1 > x = 2,  x > 0 ))   → Assign
/// if (( 1 > x += 2, x > 0 ))   → CompoundAssign
/// if (( x++ > 0,    x > 0 ))   → PostIncDec
/// ```
///
/// Nobody writes those, because bash binds `=` loosest and rejects them as an
/// assignment to a non-variable; sash's parser groups them as `1 > (x = 2)`
/// instead. Every context still refuses the program (SB5007/SB4020/SB4041), so
/// the precedence difference is not observable — but the arms run, and specs
/// `31.69`-`31.72` keep them honest. The two earlier measurements used a plain
/// `if (( … ))`, which stopped reaching them the moment that site began naming
/// its target: a shape that reaches a cold arm today is not a property of the
/// arm, it is a property of its callers.
pub fn arith_brief(expr: &ArithExpr) -> String {
    match expr {
        // Rendered faithfully.
        ArithExpr {
            kind: ArithExprKind::Literal(n),
            ..
        } => n.to_string(),
        ArithExpr {
            kind: ArithExprKind::Var(name),
            ..
        } => name.clone(),
        ArithExpr {
            kind: ArithExprKind::Assign { var, .. },
            ..
        } => assign_brief(var),
        ArithExpr {
            kind: ArithExprKind::CompoundAssign { var, op, .. },
            ..
        } => compound_assign_brief(var, *op),
        ArithExpr {
            kind: ArithExprKind::PostIncDec { var, inc },
            ..
        } => incdec_brief(var, *inc),
        ArithExpr {
            kind: ArithExprKind::BinOp { left, op, right },
            ..
        } => format!(
            "{} {} {}",
            arith_brief(left),
            arith_op_str(*op),
            arith_brief(right)
        ),

        // `++x` never survives the parser; see `PREFIX_INCDEC_INVARIANT`. The
        // two other renderers already ICEd here and this one alone fell
        // through to `...`; the invariant says every downstream arm is an ICE,
        // so the disagreement resolves that way rather than by softening it.
        ArithExpr {
            kind: ArithExprKind::PreIncDec { .. },
            ..
        } => unreachable!("{}", PREFIX_INCDEC_INVARIANT),

        // Elided on purpose: a parenthesized non-mutation is quoted as `...`
        // by both statement and non-final comma diagnostics (irbrief.1–2).
        ArithExpr {
            kind: ArithExprKind::DollarVar(_),
            ..
        }
        | ArithExpr {
            kind: ArithExprKind::UnaryOp { .. },
            ..
        }
        | ArithExpr {
            kind: ArithExprKind::Ternary { .. },
            ..
        }
        | ArithExpr {
            kind: ArithExprKind::Comma(_),
            ..
        }
        | ArithExpr {
            kind: ArithExprKind::FuncCall { .. },
            ..
        }
        | ArithExpr {
            kind: ArithExprKind::Paren(_),
            ..
        }
        | ArithExpr {
            kind: ArithExprKind::Expansion(_),
            ..
        }
        | ArithExpr {
            kind: ArithExprKind::Subscript { .. },
            ..
        }
        | ArithExpr {
            kind: ArithExprKind::SubscriptAssign { .. },
            ..
        } => "...".to_string(),
    }
}

/// Unary arithmetic operators.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IrUnaryArithOp {
    Neg,    // -
    Pos,    // +
    Not,    // !
    BitNot, // ~
}

/// The should-never-run assertions in this file guard shapes that an earlier
/// pass makes unreachable: SB5057 for [`readline_target`]'s two, and the
/// parser's `reject_prefix_incdec` for every `ArithExpr::PreIncDec` arm. DG's
/// rule for the coverage campaign: an unreachable should-never-run assertion
/// earns a unit test proving it catches what it claims. These call each
/// accessor directly with the arguments the earlier pass would never let
/// through. A test that stops panicking means that pass has a hole.
#[cfg(test)]
mod invariant_tests {
    use super::{
        arith_brief, mutation_target_in, readline_target, validated_fd_number, ArithExpr,
        ArithExprKind, Expr, ExprKind, Span,
    };

    fn word(kind: ExprKind) -> Expr {
        Expr::new(kind, Span::new(1, 1))
    }

    /// `++x`. The parser raises SB4020 at both arith entry points, so no
    /// walker can meet one — which is the claim each test below asserts.
    fn prefix_incdec() -> ArithExpr {
        ArithExpr::generated(ArithExprKind::PreIncDec {
            var: "x".into(),
            inc: true,
        })
    }

    #[test]
    #[should_panic(expected = "prefix ++/-- never survives the parser")]
    fn children_rejects_prefix_incdec() {
        let _ = prefix_incdec().children();
    }

    #[test]
    #[should_panic(expected = "prefix ++/-- never survives the parser")]
    fn mutation_target_in_rejects_prefix_incdec() {
        let _ = mutation_target_in(&prefix_incdec());
    }

    #[test]
    #[should_panic(expected = "prefix ++/-- never survives the parser")]
    fn arith_brief_rejects_prefix_incdec() {
        let _ = arith_brief(&prefix_incdec());
    }

    #[test]
    #[should_panic(expected = "exactly one target")]
    fn readline_target_rejects_the_retired_multi_target_form() {
        // `readline a b` — the DD#99-retired multi-target form. SB5057's
        // arity check rejects it; reaching past that, the arity is 2.
        let args = [
            word(ExprKind::Literal("a".into())),
            word(ExprKind::Literal("b".into())),
        ];
        let _ = readline_target(&args);
    }

    #[test]
    #[should_panic(expected = "a bare name")]
    fn readline_target_rejects_a_non_constant_target() {
        // `readline $x` — a value, not a binding. SB5057's sigil check
        // rejects it because `expr_literal_str` is empty for every variant
        // but `Literal`. Reaching past that, there is no name to define,
        // and inventing `""` is what this replaced.
        let args = [word(ExprKind::SimpleExpansion("x".into()))];
        let _ = readline_target(&args);
    }

    #[test]
    fn duplicate_descriptors_cannot_have_unvalidated_targets() {
        for kind in [
            ExprKind::SimpleExpansion("fd".into()),
            ExprKind::DoubleQuoted(vec![word(ExprKind::Literal("1".into()))]),
            ExprKind::Literal(String::new()),
            ExprKind::Literal("not-a-descriptor".into()),
            ExprKind::Literal("-1".into()),
            ExprKind::Literal("-0".into()),
            ExprKind::Literal("+1".into()),
            ExprKind::Literal("2147483648".into()),
            ExprKind::Literal("9223372036854775808".into()),
        ] {
            let target = word(kind);
            let payload = std::panic::catch_unwind(|| validated_fd_number(&target))
                .expect_err("an invalid dup target must not become an optional descriptor");
            let message = payload
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| payload.downcast_ref::<&str>().map(|s| s.to_string()))
                .expect("invariant text");
            assert!(
                message.contains("SB4048/SB4052 validated a literal descriptor in 0..2147483647"),
                "{message}"
            );
        }
    }
}

/// Totality arms that no *program* reaches, because an earlier pass rejects
/// every spelling that would build them. Under DG's coverage rule these are
/// the unit-test half rather than exempt work: "no spec can warm it" is a
/// statement about the spec suite, not a licence to leave it unexecuted.
///
/// Unlike [`invariant_tests`] above, these arms are not ICEs — they do real
/// work, and the test asserts the work is *right*. That matters more than it
/// sounds: an unexecuted correct-looking arm is the shape that let
/// `SsaInst::Test` escape the SSA taint pass for its whole life.
#[cfg(test)]
mod shadowed_arm_tests {
    use super::*;

    #[test]
    fn malformed_attest_shapes_are_not_recognized() {
        let word = |kind| Expr::new(kind, Span::new(1, 1));
        let name = || word(ExprKind::Literal("x".into()));
        let predicate = word(ExprKind::Test(TestExpr::generated(TestExprKind::Unary {
            op: "-n".into(),
            operand: Box::new(name()),
        })));
        for args in [
            vec![name(), name()],
            vec![
                word(ExprKind::SimpleExpansion("x".into())),
                predicate.clone(),
            ],
            vec![predicate.clone()],
            vec![name(), name(), name(), name(), predicate],
        ] {
            assert!(classify_attest(&args).is_none(), "{args:?}");
        }
    }

    /// `walk_arith_subscripts`' `SubscriptAssign` arm — `a[i] = v` as an
    /// arithmetic assignment target. Cold because both callers
    /// (`type_check::check_arith_bare_map_subscript`,
    /// `validate::push_arith_subjects`) sit behind rules that reject the
    /// spellings which build one: measured 2026-10-11 by replacing the arm
    /// with a panic, where `(( m[k] = 5 ))` raised SB4030 from a different
    /// walker and a full native sweep never fired the probe.
    ///
    /// The arm's whole distinction from the `Subscript` arm is that it
    /// descends into `value` as well as `index`. That third line is the one
    /// a reader would most plausibly drop, and it is what this pins.
    #[test]
    fn subscript_assign_yields_its_subject_and_descends_both_sides() {
        // (( outer[inner[0]] = other[1] ))
        let tree = ArithExpr::generated(ArithExprKind::SubscriptAssign {
            name: "outer".into(),
            index: Box::new(ArithExpr::generated(ArithExprKind::Subscript {
                name: "inner".into(),
                index: Box::new(ArithExpr::generated(ArithExprKind::Literal(0))),
            })),
            op: None,
            value: Box::new(ArithExpr::generated(ArithExprKind::Subscript {
                name: "other".into(),
                index: Box::new(ArithExpr::generated(ArithExprKind::Literal(1))),
            })),
        });
        let mut seen = Vec::new();
        walk_arith_subscripts(&tree, &mut |n, _| seen.push(n.to_string()));
        assert_eq!(
            seen,
            vec!["outer", "inner", "other"],
            "the subject, then the index subtree, then the value subtree — \
             a missing `other` means the walk into `value` was dropped"
        );
    }
}

/// [`Statement::cmdsub_bodies_mut`] must reach exactly the bodies
/// [`Statement::cmdsub_bodies`] reaches, in the same order — the same
/// allocations, compared by address. Each case also states its count, so a
/// position that BOTH walks miss still fails.
#[cfg(test)]
mod cmdsub_twin_tests {
    use super::{
        ArithExpr, ArithExprKind, Command, Expr, ExprKind, ParameterExpansion, Span, Statement,
        StmtKind,
    };

    fn body_addresses(stmt: &mut Statement) -> (Vec<*const Statement>, Vec<*const Statement>) {
        let shared = stmt.cmdsub_bodies().iter().map(|b| b.as_ptr()).collect();
        let unique = stmt
            .cmdsub_bodies_mut()
            .iter()
            .map(|b| b.as_ptr())
            .collect();
        (shared, unique)
    }

    /// Arithmetic cases reach their captures through `${…}` because a capture
    /// is never an arithmetic operand (DD#80) — a bare `$( … )` there does not
    /// parse.
    #[test]
    fn cmdsub_bodies_mut_mirrors_cmdsub_bodies() {
        let cases: &[(&str, usize)] = &[
            ("echo $(a) \"x$(b)\" y$(c)", 3),
            ("echo $(a $(b))", 1),
            ("$(a) b", 1),
            ("echo ${v[$(a)]:-d}", 1),
            ("echo ${v[$(a)]}", 1),
            ("echo $(( ${w[$(a)]:-0} + w[${v[$(b)]:-0}] ))", 2),
            ("echo $(( ${v[$(a)]:-0} ))", 1),
            ("[[ -n $(a) && $(b) == c ]]", 2),
            ("[[ $(a) == $(b) { echo } || { echo } ]]", 2),
            ("x[$(a)]=$(b)", 2),
            ("str y=$(a) z=$(b)", 2),
            ("int n=$(( ${w[$(a)]:-0} + 1 ))", 1),
            ("for z in $(a) $(b) { echo }", 2),
            ("echo hi >${x[$(a)]:-f}", 1),
            ("(( ${w[$(a)]:-0} > 0 ))", 1),
            ("(( n = w[${v[$(a)]:-0}] ? ${w[$(b)]:-0} : 0 ))", 2),
            ("(( w[${v[$(a)]:-0}] = ${w[$(b)]:-0} ))", 2),
            ("array q=($(a) $(b))", 2),
            ("map m=([x]=$(a))", 1),
            ("y=$(<$(a))", 1),
        ];
        for &(src, want) in cases {
            let (mut program, _) =
                crate::parse::parse(src).unwrap_or_else(|d| panic!("{src}: {d:?}"));
            let stmt = &mut program.statements[0];
            let (shared, unique) = body_addresses(stmt);
            assert_eq!(shared.len(), want, "{src}: cmdsub_bodies count");
            assert_eq!(shared, unique, "{src}: cmdsub_bodies_mut diverges");
        }
    }

    #[test]
    fn c_for_body_walks_share_sections_and_capture_order() {
        let src = "for (( i=${v[$(a)]:-0}; ${v[$(b)]:-0}; i=${v[$(d)]:-0} )) {
            echo $(c)
        }";
        let (mut program, _) = crate::parse::parse(src).unwrap();
        let stmt = &mut program.statements[0];
        let shared: Vec<_> = stmt
            .structural_bodies()
            .iter()
            .map(|b| b.as_ptr())
            .collect();
        let unique: Vec<_> = stmt
            .structural_bodies_mut()
            .iter()
            .map(|b| b.as_ptr())
            .collect();
        assert_eq!(shared.len(), 4);
        assert_eq!(shared, unique);
        let names: Vec<_> = stmt
            .structural_bodies()
            .into_iter()
            .flatten()
            .flat_map(Statement::cmdsub_bodies)
            .flatten()
            .map(|s| {
                let StmtKind::Command(c) = &s.kind else {
                    panic!("expected a captured command");
                };
                let ExprKind::Literal(name) = &c.name.kind else {
                    panic!("expected a literal command name");
                };
                name.as_str()
            })
            .collect();
        assert_eq!(names, ["a", "b", "c", "d"]);
        for clause in stmt.structural_bodies_mut().into_iter().flatten() {
            let (shared, unique) = body_addresses(clause);
            assert_eq!(shared.len(), 1);
            assert_eq!(shared, unique);
        }
    }

    fn word(kind: ExprKind) -> Expr {
        Expr::new(kind, Span::new(1, 1))
    }

    fn command(name: &str, args: Vec<Expr>) -> Statement {
        Statement::new(
            StmtKind::Command(Command {
                source_name: None,
                name: word(ExprKind::Literal(name.into())),
                args,
                best_effort: false,
            }),
            Span::new(1, 1),
        )
    }

    fn capture(name: &str) -> Box<Expr> {
        Box::new(word(ExprKind::CommandSubstitution(super::Capture::Parsed(
            (vec![command(name, vec![])]).into(),
        ))))
    }

    /// No parse puts a `$( … )` in a parameter expansion's operand: every
    /// operand the parser builds is literal text. `:-` and `:?` take a literal
    /// (a `$` there is SB4070), substring offsets and a retired operator's
    /// text (SB4034) are kept verbatim, and `:s/…/` desugars to a nested
    /// `$(sub …)` in place of the expansion. The arm is still part of the
    /// shape both walks mirror, so it is pinned here, operand after index.
    #[test]
    fn cmdsub_bodies_mut_mirrors_a_parameter_operand() {
        let pe = ParameterExpansion {
            name: "v".into(),
            operator: Some(":-".into()),
            operand: Some(capture("b")),
            index: Some(capture("a")),
            taint_off: false,
        };
        let mut stmt = command("echo", vec![word(ExprKind::ParameterExpansion(pe))]);
        let (shared, unique) = body_addresses(&mut stmt);
        assert_eq!(shared.len(), 2, "cmdsub_bodies count");
        assert_eq!(shared, unique, "cmdsub_bodies_mut diverges");
    }

    /// `${v[$( name )]:-0}` as an arithmetic leaf — the shape a parsed capture
    /// takes there (see the table above).
    fn defaulted_capture(name: &str) -> Box<ArithExpr> {
        let pe = ParameterExpansion {
            name: "v".into(),
            operator: Some(":-".into()),
            operand: Some(Box::new(word(ExprKind::Literal("0".into())))),
            index: Some(capture(name)),
            taint_off: false,
        };
        Box::new(ArithExpr::generated(ArithExprKind::Expansion(Box::new(
            word(ExprKind::ParameterExpansion(pe)),
        ))))
    }

    /// No program reaches the `SubscriptAssign` arm of either walk. The parser
    /// lowers a statement `(( w[i] = v ))` or `w[i]++` to an assignment (the
    /// `(( w[…] = … ))` row above), and every mutation nested in a larger
    /// expression is SB4020/SB5007 in `validate`, before resolution runs;
    /// bindings ICEs on one that survives. The arm is the canonical walk's
    /// shape, which descends into both sides, so that is what is pinned: a
    /// capture in each.
    #[test]
    fn cmdsub_bodies_mut_mirrors_a_subscript_assignment() {
        let arith = ArithExpr::generated(ArithExprKind::SubscriptAssign {
            name: "w".into(),
            index: defaulted_capture("a"),
            op: None,
            value: defaulted_capture("b"),
        });
        let mut stmt = command("echo", vec![word(ExprKind::Arithmetic(Box::new(arith)))]);
        let (shared, unique) = body_addresses(&mut stmt);
        assert_eq!(shared.len(), 2, "cmdsub_bodies count");
        assert_eq!(shared, unique, "cmdsub_bodies_mut diverges");
    }
}
