//! SB5012 and SB5094's flow: where a compiler-managed result may be read.
//!
//! DD#55 rule 4, as narrowed (DG, journal 751): `$(status)` is readable only
//! as the first thing evaluated in a branch entered because a command failed
//! — an `else` body, an `elif` condition, the right side of `||` or an `until`
//! body — and at a terminal handler's entry. Status never carries from one
//! statement to the next, and the failure must be one that reports a status
//! of its own ([`Failure`]).
//!
//! DD#126 rule 4: a latch, `$(getcpid)` or `$(waitstatus)`, is readable only
//! in the statement after the one that wrote it.
//!
//! One rule invalidates both, and it is monotone: a read is clobbered by any
//! capture or call that may run before it. Words and expressions are walked
//! in evaluation order (DD#86, journal 580): an indexed assignment's index
//! before its value, arithmetic operands left to right with the operation
//! after them, and each ternary alternative from the state after its
//! condition.

use super::expr_literal_str;
use crate::diagnostic::Diagnostic;
use crate::ir::{
    intrinsic_call_name, walk_arith_expansion_roots, walk_expr_tree_pruned, ArithExpr,
    ArithExprKind, Assignment, Capture, Case, CaseItem, Command, Expr, ExprKind, For, Function, If,
    List, ListOp, LoopParts, Pipeline, Producer, Span, Statement, StmtKind,
};
use crate::resolve::{arith_operation_target, command_target, CommandTarget};
use crate::ssa::capture_value_only;
use crate::trace_notes::is_note;
use std::collections::HashSet;
use std::ops::{BitOr, BitOrAssign};

/// Whether `$(status)` may be read, and if not, why not.
#[derive(Clone, Copy, PartialEq, Eq)]
enum StatusState {
    /// Nothing has run: the start of the main body or of a function.
    Undefined,
    /// The first position of a branch entered on an informative failure.
    Available,
    /// After `- cmd`, or a pipeline whose every stage is `-`.
    Discarded,
    /// After an `if`, a loop, a dispatch or a `&&` / `||` list.
    ScopeEnded,
    /// After any other statement.
    Sequential,
    /// A branch entered because its condition succeeded.
    SuccessOnly,
    /// A branch entered on a failure that may report no status of its own.
    Uninformative,
    /// A position a loop repeats.
    LoopRepeats,
    /// Available, until a capture or call that may run first.
    Clobbered,
}

impl StatusState {
    /// Total over `StatusState` on purpose — do not add a wildcard.
    fn unavailable_reason(self) -> Option<&'static str> {
        match self {
            Self::Undefined => Some("no preceding command"),
            Self::Available => None,
            Self::Discarded => Some("the preceding result was explicitly discarded"),
            Self::ScopeEnded => Some("the preceding handling scope has ended"),
            Self::Sequential => Some(
                "status does not carry past the statement that set it; read it first in a \
                 branch that handles the failure: else, an elif condition, the right side of \
                 `||` or an until body",
            ),
            Self::SuccessOnly => Some(
                "this branch runs only when its condition succeeds, so there is no failure \
                 status to read (under `!`, the condition succeeds when the command fails)",
            ),
            Self::Uninformative => Some(
                "the failure this branch handles may report no status of its own — only a \
                 function call or an external command does, so every command here that can \
                 fail (each pipeline stage, each side of `&&`) must be one, and not negated \
                 with `!`",
            ),
            Self::LoopRepeats => {
                Some("a loop repeats this position, so later iterations would read another status")
            }
            Self::Clobbered => {
                Some("a capture or call that may run before this read can replace it")
            }
        }
    }

    /// A loop runs this position again after its own statements.
    fn loop_entry(self) -> Self {
        if self == Self::Available {
            Self::LoopRepeats
        } else {
            self
        }
    }

    fn after(self, fx: Effects) -> Self {
        if self == Self::Available && fx.status {
            Self::Clobbered
        } else {
            self
        }
    }
}

/// What a failing condition leaves for the branch it enters, ordered so the
/// least informative of several commands that may fail decides.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Failure {
    /// It cannot fail: `- cmd` discards its result.
    Never,
    /// It can fail without a status of its own: a builtin, `(( ))`, a
    /// lookup, `!`, a compound. readline at end of input leaves `$?` stale.
    Uninformative,
    /// A function call or an external command, whose failure is its status.
    Informative,
}

impl Failure {
    fn seed(self) -> StatusState {
        match self {
            Self::Never => StatusState::Discarded,
            Self::Uninformative => StatusState::Uninformative,
            Self::Informative => StatusState::Available,
        }
    }

    /// `a && b` fails when either side does, and a pipeline reports its
    /// first failing stage, so every part that can fail must be informative.
    fn every(self, other: Self) -> Self {
        match (self, other) {
            (Self::Never, failure) | (failure, Self::Never) => failure,
            (a, b) => a.min(b),
        }
    }

    /// `a || b` fails when `b` does, and runs `b` only if `a` can fail.
    fn then(self, next: Self) -> Self {
        if self == Self::Never {
            Self::Never
        } else {
            next
        }
    }
}

/// DD#126: a compiler-managed value a statement produces beside its status.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Latch {
    /// The pid of a job the statement backgrounded — `$(getcpid)` / `$!`.
    ChildPid,
    /// The status of the child the statement reaped — `$(waitstatus)`.
    WaitStatus,
}

impl Latch {
    /// A function call may background a job or reap a child; `wait` reaps.
    fn clobbered_by(self, fx: Effects) -> bool {
        match self {
            Self::ChildPid => fx.call,
            Self::WaitStatus => fx.call || fx.reap,
        }
    }

    /// Total over `Latch` on purpose — do not add a wildcard.
    fn unavailable(self) -> &'static str {
        match self {
            Self::ChildPid => {
                "$(getcpid) is not available here — it reads the pid of a job backgrounded by \
                 the immediately preceding statement (the punctuation sugar $! reads the same \
                 value)"
            }
            Self::WaitStatus => {
                "$(waitstatus) is not available here — it reads the status of the child reaped \
                 by the immediately preceding statement"
            }
        }
    }

    /// Total over `Latch` on purpose — do not add a wildcard.
    fn clobbered(self) -> &'static str {
        match self {
            Self::ChildPid => {
                "$(getcpid) is not available here — a function call in this statement may run \
                 before this read and background another job (the punctuation sugar $! reads \
                 the same value)"
            }
            Self::WaitStatus => {
                "$(waitstatus) is not available here — a `wait` or function call in this \
                 statement may run before this read and reap another child"
            }
        }
    }
}

/// Both latches are single-slot, and no statement both backgrounds a job and
/// reaps one, so at most one is fresh.
#[derive(Clone, Copy, PartialEq, Eq)]
enum LatchState {
    Stale,
    Fresh(Latch),
}

impl LatchState {
    fn after(self, fx: Effects) -> Self {
        match self {
            Self::Fresh(latch) if latch.clobbered_by(fx) => Self::Stale,
            Self::Fresh(_) | Self::Stale => self,
        }
    }
}

/// What the next read may see: status and latch, walked together so the two
/// cannot drift (`notes/journal/456-the-copy-that-never-got-the-fix.md`).
#[derive(Clone, Copy)]
struct FlowState {
    status: StatusState,
    latch: LatchState,
}

impl FlowState {
    fn new(status: StatusState) -> Self {
        Self {
            status,
            latch: LatchState::Stale,
        }
    }

    fn with(self, status: StatusState) -> Self {
        Self { status, ..self }
    }

    fn after(self, fx: Effects) -> Self {
        Self {
            status: self.status.after(fx),
            latch: self.latch.after(fx),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Read {
    Status,
    Latch(Latch),
}

fn read_of(name: &str) -> Option<Read> {
    match name {
        "status" => Some(Read::Status),
        "getcpid" => Some(Read::Latch(Latch::ChildPid)),
        "waitstatus" => Some(Read::Latch(Latch::WaitStatus)),
        _ => None,
    }
}

fn arith_read_of(a: &ArithExpr) -> Option<Read> {
    let ArithExprKind::FuncCall { name, .. } = &a.kind else {
        return None;
    };
    read_of(name)
}

/// What may already have run in a statement, and so replaced a read.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Effects {
    /// Sets `$(status)`: every capture or call but a value-only one.
    status: bool,
    /// A function call, which may background a job or reap a child.
    call: bool,
    /// `wait`, which reaps a child.
    reap: bool,
}

impl Effects {
    const ALL: Self = Self {
        status: true,
        call: true,
        reap: true,
    };

    fn of(name: &str, status: bool, target: CommandTarget) -> Self {
        Self {
            status,
            call: target == CommandTarget::Function,
            reap: name == "wait",
        }
    }
}

impl BitOr for Effects {
    type Output = Self;

    fn bitor(self, other: Self) -> Self {
        Self {
            status: self.status || other.status,
            call: self.call || other.call,
            reap: self.reap || other.reap,
        }
    }
}

impl BitOrAssign for Effects {
    fn bitor_assign(&mut self, other: Self) {
        *self = *self | other;
    }
}

/// SB5012 and SB5094 over one top-level body. A terminal handler is entered
/// because of a triggering status, so `$(status)` is available as its first
/// action; the main body starts with none.
pub(super) fn check(
    block: &[Statement],
    handler: bool,
    funcs: &HashSet<String>,
    diags: &mut Vec<Diagnostic>,
) {
    let seed = if handler {
        StatusState::Available
    } else {
        StatusState::Undefined
    };
    let mut dq = Dq { funcs, diags };
    dq.body(block, FlowState::new(seed));
}

struct Dq<'a> {
    funcs: &'a HashSet<String>,
    diags: &'a mut Vec<Diagnostic>,
}

impl<'a> Dq<'a> {
    fn body(&mut self, stmts: &[Statement], mut flow: FlowState) -> FlowState {
        for s in stmts {
            self.stmt(s, &mut flow);
        }
        flow
    }

    fn stmt(&mut self, s: &Statement, flow: &mut FlowState) {
        let mut scan = Scan {
            dq: self,
            flow: *flow,
            fx: Effects::default(),
        };
        scan.stmt(s);
        let fx = scan.fx;
        let now = flow.after(fx);
        *flow = FlowState {
            status: status_after(s, now.status),
            latch: latch_after(s, now.latch, fx),
        };
    }

    /// A function body starts with no status: the caller's does not flow in.
    fn function(&mut self, f: &Function) {
        self.body(&f.body, FlowState::new(StatusState::Undefined));
    }

    fn if_stmt(&mut self, i: &If, flow: FlowState) {
        let mut cond = self.body(&i.condition, flow);
        let mut seed = self.failure_seed(&i.condition);
        self.body(&i.then_body, cond.with(StatusState::SuccessOnly));
        for elif in &i.elif_clauses {
            cond = self.body(&elif.condition, cond.with(seed));
            seed = self.failure_seed(&elif.condition);
            self.body(&elif.body, cond.with(StatusState::SuccessOnly));
        }
        if let Some(else_body) = &i.else_body {
            self.body(else_body, cond.with(seed));
        }
    }

    /// The condition and the body repeat, so neither inherits a latch; an
    /// `until` body is entered on the condition's failure each time.
    fn loop_stmt(&mut self, parts: LoopParts<'_>, flow: FlowState) {
        let init = self.body(parts.init, flow);
        let cond = self.body(&parts.condition, FlowState::new(init.status.loop_entry()));
        let entry = if parts.until {
            self.failure_seed(&parts.condition)
        } else {
            StatusState::SuccessOnly
        };
        let end = self.body(parts.body, cond.with(entry));
        self.body(parts.update, FlowState::new(end.status));
    }

    fn and_or(&mut self, l: &List, mut flow: FlowState, right: StatusState) {
        self.stmt(&l.left, &mut flow);
        self.stmt(&l.right, &mut flow.with(right));
    }

    /// A condition is one producer (DD#143, SB4083), so its failure is its
    /// last statement's.
    fn failure_seed(&self, condition: &[Statement]) -> StatusState {
        condition
            .last()
            .map_or(Failure::Uninformative, |s| self.failure(s))
            .seed()
    }

    /// Total over `StmtKind` on purpose — do not add a wildcard.
    fn failure(&self, s: &Statement) -> Failure {
        match &s.kind {
            StmtKind::Command(c) => self.command_failure(c),
            StmtKind::Pipeline(p) => self.pipeline_failure(p),
            StmtKind::List(l) => self.list_failure(l),
            StmtKind::Assignment(a) => self.assignment_failure(a),
            StmtKind::Redirected(r) => self.failure(&r.body),
            StmtKind::ReturnProducer(inner) => self.failure(inner),
            StmtKind::Suppressed(_) => Failure::Never,
            StmtKind::Negated(_)
            | StmtKind::Declaration(_)
            | StmtKind::ArithTest(_)
            | StmtKind::Group(_)
            | StmtKind::If(_)
            | StmtKind::While(_)
            | StmtKind::CFor(_)
            | StmtKind::For(_)
            | StmtKind::Case(_)
            | StmtKind::Function(_) => Failure::Uninformative,
        }
    }

    /// Total over `CommandTarget` on purpose — do not add a wildcard.
    fn command_failure(&self, c: &Command) -> Failure {
        match self.target(expr_literal_str(&c.name)) {
            CommandTarget::Function | CommandTarget::External => Failure::Informative,
            CommandTarget::Builtin(_) | CommandTarget::Intrinsic(_) => Failure::Uninformative,
        }
    }

    /// Any stage that is not `-` may be the one the aggregate reports: a
    /// readline stage at end of input fails the pipeline and leaves `$?` as
    /// it was.
    fn pipeline_failure(&self, p: &Pipeline) -> Failure {
        if p.negated {
            return Failure::Uninformative;
        }
        p.commands
            .iter()
            .map(|stage| self.stage_failure(stage))
            .fold(Failure::Never, Failure::every)
    }

    fn stage_failure(&self, stage: &Statement) -> Failure {
        let (body, suppressed, negated) = stage.stage_marks();
        if suppressed {
            Failure::Never
        } else if negated {
            Failure::Uninformative
        } else {
            self.failure(body)
        }
    }

    /// Total over `ListOp` on purpose — do not add a wildcard.
    fn list_failure(&self, l: &List) -> Failure {
        match l.op {
            ListOp::And => self.failure(&l.left).every(self.failure(&l.right)),
            ListOp::Or => self.failure(&l.left).then(self.failure(&l.right)),
            ListOp::Background => Failure::Uninformative,
        }
    }

    /// A capture-condition fails as its producer does.
    fn assignment_failure(&self, a: &Assignment) -> Failure {
        if let ExprKind::CommandSubstitution(c) = &a.value.kind {
            self.failure(c.producer().statement())
        } else {
            Failure::Uninformative
        }
    }

    fn target(&self, name: &str) -> CommandTarget {
        let funcs = self.funcs;
        command_target(name, &|n| funcs.contains(n))
    }

    /// What a capture runs when it completes: an isolated call or a pipeline
    /// leaves the parent's latches alone, and a value-only builtin sets no
    /// status.
    fn producer_effects(&self, p: &Producer) -> Effects {
        let head = match p.statement().producer_command() {
            Some(c) if !p.is_isolated() => expr_literal_str(&c.name),
            Some(_) | None => "",
        };
        let status = !p
            .value_command()
            .is_some_and(|c| capture_value_only(expr_literal_str(&c.name), c.args.len()));
        Effects::of(head, status, self.target(head))
    }
}

fn arith_argc(node: &ArithExpr) -> usize {
    if let ArithExprKind::FuncCall { args, .. } = &node.kind {
        args.len()
    } else {
        0
    }
}

fn arm_status(item: &CaseItem) -> StatusState {
    if item.is_default {
        StatusState::Uninformative
    } else {
        StatusState::SuccessOnly
    }
}

/// One statement's reads, in evaluation order, against what it has already
/// run.
struct Scan<'s, 'a> {
    dq: &'s mut Dq<'a>,
    /// The state the statement starts in.
    flow: FlowState,
    fx: Effects,
}

impl<'a> Scan<'_, 'a> {
    fn effective(&self) -> FlowState {
        self.flow.after(self.fx)
    }

    /// A compound walks its own bodies, after which nothing can be assumed.
    fn hand_off(&mut self, walk: impl FnOnce(&mut Dq<'a>, FlowState)) {
        let flow = self.effective();
        walk(self.dq, flow);
        self.fx = Effects::ALL;
    }

    /// Total over `StmtKind` on purpose — do not add a wildcard.
    fn stmt(&mut self, s: &Statement) {
        match &s.kind {
            StmtKind::Command(_) | StmtKind::Declaration(_) => self.direct(s),
            StmtKind::Assignment(a) => self.assignment(a),
            StmtKind::ArithTest(a) => self.arith(a, s.span),
            StmtKind::Pipeline(p) => self.pipeline(p),
            StmtKind::Redirected(r) => self.redirected(&r.body, s),
            StmtKind::Suppressed(inner)
            | StmtKind::Negated(inner)
            | StmtKind::ReturnProducer(inner) => self.stmt(inner),
            StmtKind::Group(g) => g.body.iter().for_each(|part| self.stmt(part)),
            StmtKind::List(l) => self.list(l),
            StmtKind::Function(f) => self.dq.function(f),
            StmtKind::If(i) => self.hand_off(|dq, flow| dq.if_stmt(i, flow)),
            StmtKind::While(w) => self.hand_off(|dq, flow| dq.loop_stmt(w.loop_parts(), flow)),
            StmtKind::CFor(c) => self.hand_off(|dq, flow| dq.loop_stmt(c.loop_parts(s.span), flow)),
            StmtKind::For(f) => self.for_loop(f),
            StmtKind::Case(c) => self.dispatch(s, c),
        }
    }

    fn direct(&mut self, s: &Statement) {
        s.direct_exprs(&mut |e| self.expr(e));
    }

    /// The body's words are evaluated before its redirect targets.
    fn redirected(&mut self, body: &Statement, s: &Statement) {
        self.stmt(body);
        self.direct(s);
    }

    /// Stages run side by side, so none sees another's effects.
    fn pipeline(&mut self, p: &Pipeline) {
        let start = self.fx;
        let mut all = start;
        for stage in &p.commands {
            self.fx = start;
            self.stmt(stage);
            all |= self.fx;
        }
        self.fx = all;
    }

    /// Total over `ListOp` on purpose — do not add a wildcard.
    fn list(&mut self, l: &List) {
        match l.op {
            ListOp::Background => self.stmt(&l.left),
            ListOp::And => self.hand_off(|dq, flow| dq.and_or(l, flow, StatusState::SuccessOnly)),
            ListOp::Or => {
                let seed = self.dq.failure(&l.left).seed();
                self.hand_off(|dq, flow| dq.and_or(l, flow, seed));
            }
        }
    }

    fn for_loop(&mut self, f: &For) {
        for word in &f.words {
            self.expr(word);
        }
        let entry = self.effective().status.loop_entry();
        self.dq.body(&f.body, FlowState::new(entry));
        self.fx = Effects::ALL;
    }

    /// Dispatch matches no command, so no arm has a failure to read.
    fn dispatch(&mut self, s: &Statement, c: &Case) {
        self.direct(s);
        let latch = self.effective().latch;
        for item in &c.items {
            let flow = FlowState {
                status: arm_status(item),
                latch,
            };
            self.dq.body(&item.body, flow);
        }
        self.fx = Effects::ALL;
    }

    /// An indexed assignment evaluates its index, then its value.
    fn assignment(&mut self, a: &Assignment) {
        if let Some(index) = &a.index {
            self.expr(index);
        }
        self.expr(&a.value);
    }

    fn expr(&mut self, e: &Expr) {
        walk_expr_tree_pruned(e, &mut |node| self.node(node));
    }

    /// Whether the walk descends below `n`: an arithmetic expansion walks its
    /// own embedded words, in evaluation order.
    ///
    /// Total over `ExprKind` on purpose — do not add a wildcard.
    fn node(&mut self, n: &Expr) -> bool {
        match &n.kind {
            ExprKind::CommandSubstitution(c) => self.capture(n, c),
            ExprKind::Arithmetic(a) => {
                self.arith(a, n.span);
                return false;
            }
            ExprKind::Literal(_)
            | ExprKind::DoubleQuoted(_)
            | ExprKind::SingleQuoted(_)
            | ExprKind::SimpleExpansion(_)
            | ExprKind::ParameterExpansion(_)
            | ExprKind::Subscript { .. }
            | ExprKind::SlurpFile(_)
            | ExprKind::Concat(_)
            | ExprKind::Array(_)
            | ExprKind::AssocArray(_)
            | ExprKind::Test(_) => {}
        }
        true
    }

    /// A read is the capture of a nullary intrinsic (DD#111); any other
    /// capture runs its producer's words, then the producer.
    fn capture(&mut self, n: &Expr, c: &Capture) {
        if let Some(read) = intrinsic_call_name(n).and_then(read_of) {
            self.read(read, n.span);
            return;
        }
        let producer = c.producer();
        self.stmt(producer.statement());
        self.fx |= self.dq.producer_effects(producer);
    }

    /// One arithmetic expression. Its nodes carry no position of their own,
    /// so each kind of read is reported once, at the expression.
    fn arith(&mut self, a: &ArithExpr, span: Span) {
        let mut reported = Vec::new();
        self.arith_node(a, span, &mut reported);
    }

    /// Total over `ArithExprKind` on purpose — do not add a wildcard.
    fn arith_node(&mut self, a: &ArithExpr, span: Span, reported: &mut Vec<Read>) {
        match &a.kind {
            ArithExprKind::Expansion(e) => self.expr(e),
            ArithExprKind::Ternary {
                cond,
                true_val,
                false_val,
            } => {
                self.arith_node(cond, span, reported);
                let start = self.fx;
                self.arith_node(true_val, span, reported);
                let after_true = std::mem::replace(&mut self.fx, start);
                self.arith_node(false_val, span, reported);
                self.fx |= after_true;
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
            | ArithExprKind::Comma(_)
            | ArithExprKind::FuncCall { .. }
            | ArithExprKind::Paren(_)
            | ArithExprKind::Subscript { .. }
            | ArithExprKind::SubscriptAssign { .. } => {
                self.operands(a, span, reported);
                self.operation(a, span, reported);
            }
        }
    }

    /// A node's operands, in evaluation order. An operand that is not
    /// arithmetic-valued evaluates only its embedded expansions.
    fn operands(&mut self, a: &ArithExpr, span: Span, reported: &mut Vec<Read>) {
        for (child, valued) in a.evaluated_children() {
            if valued {
                self.arith_node(child, span, reported);
            } else {
                walk_arith_expansion_roots(child, &mut |root| self.expr(root));
            }
        }
    }

    /// A node's own operation, after its operands: a read, or a call whose
    /// effects every later read sees.
    fn operation(&mut self, a: &ArithExpr, span: Span, reported: &mut Vec<Read>) {
        if let Some(read) = arith_read_of(a) {
            self.arith_read(read, span, reported);
            return;
        }
        let funcs = self.dq.funcs;
        if let Some((name, target)) = arith_operation_target(a, &|n| funcs.contains(n)) {
            self.fx |= Effects::of(name, !capture_value_only(name, arith_argc(a)), target);
        }
    }

    fn arith_read(&mut self, read: Read, span: Span, reported: &mut Vec<Read>) {
        if reported.contains(&read) {
            return;
        }
        if let Some(diagnostic) = self.read_diagnostic(read, span) {
            reported.push(read);
            self.dq.diags.push(diagnostic);
        }
    }

    fn read(&mut self, read: Read, span: Span) {
        if let Some(diagnostic) = self.read_diagnostic(read, span) {
            self.dq.diags.push(diagnostic);
        }
    }

    /// Total over `Read` on purpose — do not add a wildcard.
    fn read_diagnostic(&self, read: Read, span: Span) -> Option<Diagnostic> {
        match read {
            Read::Status => self.status_diagnostic(span),
            Read::Latch(want) => self.latch_diagnostic(want, span),
        }
    }

    fn status_diagnostic(&self, span: Span) -> Option<Diagnostic> {
        let reason = self.effective().status.unavailable_reason()?;
        Some(Diagnostic::error_span(
            span,
            "SB5012",
            format!(
                "$(status) is not available here — {reason} \
                 (the punctuation sugar $? reads the same value)"
            ),
        ))
    }

    fn latch_diagnostic(&self, want: Latch, span: Span) -> Option<Diagnostic> {
        let message = match self.flow.latch {
            LatchState::Fresh(latch) if latch == want && !want.clobbered_by(self.fx) => {
                return None
            }
            LatchState::Fresh(latch) if latch == want => want.clobbered(),
            LatchState::Fresh(_) | LatchState::Stale => want.unavailable(),
        };
        Some(Diagnostic::error_span(span, "SB5094", message.to_string()))
    }
}

/// What a statement leaves `$(status)` as. Status never carries to the next
/// statement (DD#55 rule 4); the state records why, for the diagnostic. A
/// trace note (trial DD#138) and a definition run nothing, so they leave it
/// as it was.
///
/// Total over `StmtKind` on purpose — do not add a wildcard.
fn status_after(s: &Statement, incoming: StatusState) -> StatusState {
    match &s.kind {
        StmtKind::Command(_) if is_note(s) => incoming,
        StmtKind::Function(_) => incoming,
        StmtKind::Suppressed(_) => StatusState::Discarded,
        StmtKind::Pipeline(p) if !p.has_unsuppressed_stage() => StatusState::Discarded,
        StmtKind::Redirected(r) => status_after(&r.body, incoming),
        StmtKind::List(l) if l.op != ListOp::Background => StatusState::ScopeEnded,
        StmtKind::If(_)
        | StmtKind::While(_)
        | StmtKind::CFor(_)
        | StmtKind::For(_)
        | StmtKind::Case(_) => StatusState::ScopeEnded,
        StmtKind::Command(_)
        | StmtKind::Pipeline(_)
        | StmtKind::List(_)
        | StmtKind::Assignment(_)
        | StmtKind::Declaration(_)
        | StmtKind::ArithTest(_)
        | StmtKind::Group(_)
        | StmtKind::Negated(_)
        | StmtKind::ReturnProducer(_) => StatusState::Sequential,
    }
}

/// What a statement leaves the latch as — **the single authority**, so that
/// `- cmd &`, a suppression wrapping the whole background list, is not
/// answered in two places. A trace note leaves it as it was.
fn latch_after(s: &Statement, incoming: LatchState, fx: Effects) -> LatchState {
    if is_note(s) {
        return incoming;
    }
    latch_written(s, fx).map_or(LatchState::Stale, LatchState::Fresh)
}

/// The latch a statement writes last. `wait` returns a pid and latches the
/// reaped child's status, in any spelling: a command, a capture
/// (`int p=$(wait)`) or arithmetic (`(( wait > 0 ))`), provided no call
/// in the statement may reap another.
///
/// Total over `StmtKind` on purpose — do not add a wildcard.
fn latch_written(s: &Statement, fx: Effects) -> Option<Latch> {
    match &s.kind {
        StmtKind::Suppressed(inner) => latch_written(inner, fx),
        StmtKind::Redirected(r) => latch_written(&r.body, fx),
        StmtKind::List(l) if l.op == ListOp::Background => Some(Latch::ChildPid),
        StmtKind::Command(c) if expr_literal_str(&c.name) == "wait" => Some(Latch::WaitStatus),
        StmtKind::Assignment(_)
        | StmtKind::Declaration(_)
        | StmtKind::ArithTest(_)
        | StmtKind::Group(_) => (fx.reap && !fx.call).then_some(Latch::WaitStatus),
        StmtKind::Command(_)
        | StmtKind::List(_)
        | StmtKind::Pipeline(_)
        | StmtKind::Negated(_)
        | StmtKind::ReturnProducer(_)
        | StmtKind::If(_)
        | StmtKind::While(_)
        | StmtKind::CFor(_)
        | StmtKind::For(_)
        | StmtKind::Case(_)
        | StmtKind::Function(_) => None,
    }
}
