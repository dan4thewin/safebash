//! SB5017/SB5018's flow (DG, journal 745): a bash name is the program's own
//! variable only at a read every path to which has assigned it first.
//! `str PATH=/foo/bar:$PATH` reads PATH before it sets it.
//!
//! Only the bash and environment names behind those two rules are tracked.
//! Every other name keeps DD#62's scope rule (SB5031), because an unassigned
//! sash variable reads as its meaningful zero; a read of a bash name the
//! program has not yet assigned is a bash script reading bash's value.
//!
//! This is a must-analysis with one bit per tracked name. A state is the set
//! of names assigned on every path to a point; [`UNREACHED`], every bit set,
//! is the meet's identity and stands for a point no path reaches.
//!
//! - A function's entry is the meet of its call sites, and what it has
//!   assigned when it returns is the meet of its `return`s and its end.
//! - EXIT starts from the meet of the points where the main process leaves
//!   for it (DD#128): the end of the program, `exit`, a top-level `return`,
//!   and `signal N EXIT`.
//! - ERR starts from nothing, as a failure can reach it from anywhere.
//!
//! Rounds narrow those summaries to the greatest fixpoint, and one more round
//! reports. Code no path reaches, such as an uncalled function, keeps the
//! scope rule, which is what [`UNREACHED`] gives it.

use super::{
    check_expr_reads, check_stmt_reads_here, collect_scope_names, command_bound_names,
    dedup_identical, expr_literal_str, function_returns, ReadSink, RejectedReads, SinkMode,
    BASH_VARS, ENV_VARS,
};
use crate::diagnostic::Diagnostic;
use crate::ir::{
    Assignment, CFor, Capture, Case, Command, Declaration, Expr, ExprKind, For, Function,
    HandlerKind, If, List, ListOp, Pipeline, Producer, Program, Statement, StmtKind, VarType,
    While,
};
use crate::output_taint::stage_runs_in_parent;
use crate::resolve::{command_target, walk_arith_value_calls, CommandTarget};
use crate::ssa::BuiltinCmd;
use std::collections::{HashMap, HashSet};

/// One bit per tracked name, in [`names`] order.
pub(super) type Names = u64;

/// A point no path reaches: the identity of `&`, the meet.
const UNREACHED: Names = Names::MAX;

const ONE: Names = 1;

// Strictly less, so a spare high bit keeps every reachable state distinct
// from `UNREACHED`.
const _: () = assert!(BASH_VARS.len() + ENV_VARS.len() < Names::BITS as usize);

fn names() -> impl Iterator<Item = &'static str> {
    BASH_VARS
        .iter()
        .map(|&(name, ..)| name)
        .chain(ENV_VARS.iter().map(|&(name, _)| name))
}

/// The bit tracking `name`; none for a name bash gives no meaning.
pub(super) fn bit_of(name: &str) -> Names {
    names().position(|n| n == name).map_or(0, |i| ONE << i)
}

fn bits_of(set: &HashSet<String>) -> Names {
    set.iter().fold(0, |bits, name| bits | bit_of(name))
}

fn known_of(bits: Names) -> HashSet<String> {
    names()
        .enumerate()
        .filter(|&(i, _)| bits & (ONE << i) != 0)
        .map(|(_, name)| name.to_string())
        .collect()
}

/// The tracked names a scope's region assigns anywhere.
fn region_bits(body: &[Statement]) -> Names {
    let mut set = HashSet::new();
    collect_scope_names(body, &mut set);
    bits_of(&set)
}

/// Narrow a summary to what `state` holds within `mask`, unless no path
/// reaches the point; whether the summary changed.
fn narrow(slot: &mut Names, state: Names, mask: Names) -> bool {
    if state == UNREACHED {
        return false;
    }
    let narrowed = *slot & state & mask;
    let changed = narrowed != *slot;
    *slot = narrowed;
    changed
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Ctx {
    Main,
    Exit,
    Err,
    Function,
}

/// Where the walk is: the body's scope, and what leaving it means.
#[derive(Clone, Copy)]
struct Frame {
    ctx: Ctx,
    /// The tracked names the scope assigns anywhere, which decides how a
    /// refusal reads.
    scope: Names,
    /// A function's named parameters, each shadowing a global of its name.
    params: Names,
    /// In a forked child, nothing done reaches the parent or its handlers.
    forked: bool,
    /// In a capture's producer, whose reads its capture's statement checks.
    quiet: bool,
    /// The meet of a function's `return`s so far.
    returns: Names,
}

impl Frame {
    fn root(ctx: Ctx, global: Names) -> Self {
        Self {
            ctx,
            scope: global,
            params: 0,
            forked: false,
            quiet: false,
            returns: UNREACHED,
        }
    }
}

struct Flow {
    funcs: HashMap<String, VarType>,
    /// Each function's entry state: the meet of its call sites.
    entries: HashMap<String, Names>,
    /// What each function has assigned when it returns.
    gens: HashMap<String, Names>,
    /// EXIT's entry state.
    exits: Names,
    /// The tracked names the program's own scope assigns: main, EXIT, ERR.
    global: Names,
    changed: bool,
    reporting: bool,
    diags: Vec<Diagnostic>,
    frame: Frame,
}

/// SB5017/SB5018 for every read of a bash name, each against the names
/// assigned on every path reaching it.
pub(super) fn check(program: &Program) -> Vec<Diagnostic> {
    let global = bits_of(&crate::bindings::global_names(program));
    let mut flow = Flow {
        funcs: function_returns(program),
        entries: HashMap::new(),
        gens: HashMap::new(),
        exits: UNREACHED,
        global,
        changed: false,
        reporting: false,
        diags: Vec::new(),
        frame: Frame::root(Ctx::Main, global),
    };
    while flow.round(program) {}
    flow.reporting = true;
    flow.round(program);
    dedup_identical(flow.diags)
}

impl Flow {
    /// One walk of the program; whether any summary narrowed.
    fn round(&mut self, program: &Program) -> bool {
        self.changed = false;
        let end = self.root(Ctx::Main, &program.statements, 0);
        self.exit(end);
        for (kind, body) in program.handlers() {
            let (ctx, start) = self.handler_start(kind);
            self.root(ctx, body, start);
        }
        self.changed
    }

    fn handler_start(&self, kind: HandlerKind) -> (Ctx, Names) {
        match kind {
            HandlerKind::Exit => (Ctx::Exit, self.exits),
            HandlerKind::Err => (Ctx::Err, 0),
        }
    }

    fn root(&mut self, ctx: Ctx, body: &[Statement], start: Names) -> Names {
        self.frame = Frame::root(ctx, self.global);
        self.body(body, start)
    }

    fn body(&mut self, stmts: &[Statement], s: Names) -> Names {
        stmts.iter().fold(s, |s, stmt| self.stmt(stmt, s))
    }

    /// The state after `stmt`, from the state `s` before it.
    ///
    /// Total over `StmtKind`; do not add a wildcard.
    fn stmt(&mut self, stmt: &Statement, s: Names) -> Names {
        match &stmt.kind {
            StmtKind::Assignment(a) => self.assignment(stmt, a, s),
            StmtKind::Declaration(d) => self.declaration(stmt, d, s),
            StmtKind::Command(c) => self.command(stmt, c, s),
            StmtKind::Pipeline(p) => self.pipeline(p, s),
            StmtKind::If(i) => self.if_else(i, s),
            StmtKind::While(w) => self.while_loop(w, s),
            StmtKind::CFor(f) => self.c_for(f, s),
            StmtKind::For(f) => self.for_loop(stmt, f, s),
            StmtKind::Case(c) => self.dispatch(stmt, c, s),
            StmtKind::Function(f) => self.function(f, s),
            StmtKind::Redirected(r) => {
                let s = self.own_exprs(stmt, &[], s);
                self.stmt(&r.body, s)
            }
            StmtKind::List(l) => self.list(l, s),
            StmtKind::Group(g) => self.body(&g.body, s),
            StmtKind::Suppressed(inner) | StmtKind::Negated(inner) => self.stmt(inner, s),
            StmtKind::ReturnProducer(inner) => {
                let end = self.stmt(inner, s);
                self.leave(end)
            }
            StmtKind::ArithTest(_) => self.own_exprs(stmt, &[], s),
        }
    }

    fn assignment(&mut self, stmt: &Statement, a: &Assignment, s: Names) -> Names {
        let lasting: Vec<&Expr> = std::iter::once(&a.value).chain(&a.index).collect();
        self.own_exprs(stmt, &lasting, s) | bit_of(&a.name)
    }

    /// A declaration assigns its names in order, so `str PATH=/bin X=$PATH`
    /// reads the PATH it has just assigned. A bare name is declared with its
    /// meaningful zero, which assigns it too.
    fn declaration(&mut self, stmt: &Statement, d: &Declaration, s: Names) -> Names {
        self.arith_calls(stmt, s);
        d.assignments.iter().fold(s, |s, a| {
            let s = a
                .value
                .as_ref()
                .map_or(s, |value| self.initializer(value, s));
            s | bit_of(&a.name)
        })
    }

    fn initializer(&mut self, value: &Expr, s: Names) -> Names {
        self.reads(s, |known, sink| check_expr_reads(value, known, sink));
        let mut lasting = Vec::new();
        lasting_captures(value, &mut lasting);
        self.run_captures(&value.captures(), &lasting, s)
    }

    fn command(&mut self, stmt: &Statement, c: &Command, s: Names) -> Names {
        let lasting: Vec<&Expr> = std::iter::once(&c.name).chain(c.value_args()).collect();
        let s = self.own_exprs(stmt, &lasting, s);
        let mut bound = HashSet::new();
        command_bound_names(c, &mut bound);
        self.call(c, s) | bits_of(&bound)
    }

    fn call(&mut self, c: &Command, s: Names) -> Names {
        let name = expr_literal_str(&c.name);
        let target = command_target(name, &|n| self.funcs.contains_key(n));
        match target {
            CommandTarget::Function => self.function_call(name, s),
            CommandTarget::Builtin(builtin) => self.builtin(builtin, c, s),
            CommandTarget::Intrinsic(_) | CommandTarget::External => s,
        }
    }

    /// A call enters `name` with `s` and returns with what the function
    /// assigns, except in ERR, where a failure can abandon the call chain
    /// part way (DD#136).
    fn function_call(&mut self, name: &str, s: Names) -> Names {
        self.enter(name, s);
        if self.frame.ctx == Ctx::Err {
            return s;
        }
        s | self.gens_of(name)
    }

    /// Total over `BuiltinCmd`; do not add a wildcard.
    fn builtin(&mut self, builtin: BuiltinCmd, c: &Command, s: Names) -> Names {
        match builtin {
            BuiltinCmd::Exit => {
                self.exit(s);
                UNREACHED
            }
            BuiltinCmd::Return => self.leave(s),
            // A loop's exit state is its first test's, which a `break` or
            // `continue` in its body already holds.
            BuiltinCmd::Fail | BuiltinCmd::Break | BuiltinCmd::Continue => UNREACHED,
            BuiltinCmd::Signal => self.signal(c, s),
            BuiltinCmd::Write
            | BuiltinCmd::NegateTestResult
            | BuiltinCmd::InvertBranch
            | BuiltinCmd::SetTestFromStatus
            | BuiltinCmd::SetTestFromPipe
            | BuiltinCmd::LetExit
            | BuiltinCmd::TestValue
            | BuiltinCmd::StoreBgPid
            | BuiltinCmd::TrapSignal
            | BuiltinCmd::SignalFlag
            | BuiltinCmd::SignalCheckpoint
            | BuiltinCmd::TableDelete
            | BuiltinCmd::TableDeleteIdx
            | BuiltinCmd::Echo
            | BuiltinCmd::Test
            | BuiltinCmd::Noop
            | BuiltinCmd::Nb
            | BuiltinCmd::Exec
            | BuiltinCmd::Cd
            | BuiltinCmd::Wait
            | BuiltinCmd::Close
            | BuiltinCmd::Attest
            | BuiltinCmd::Read
            | BuiltinCmd::Mapfile
            | BuiltinCmd::Argv
            | BuiltinCmd::Glob
            | BuiltinCmd::Rglob
            | BuiltinCmd::Unset
            | BuiltinCmd::Len
            | BuiltinCmd::Strlen
            | BuiltinCmd::Keys
            | BuiltinCmd::Slice
            | BuiltinCmd::Join
            | BuiltinCmd::Sub
            | BuiltinCmd::Gsub
            | BuiltinCmd::Match
            | BuiltinCmd::MatchAll
            | BuiltinCmd::Toupper
            | BuiltinCmd::Tolower
            | BuiltinCmd::Basename
            | BuiltinCmd::Dirname
            | BuiltinCmd::Other => s,
        }
    }

    /// `signal N EXIT` can leave for EXIT at any later point, and each has
    /// assigned at least what this one has.
    fn signal(&mut self, c: &Command, s: Names) -> Names {
        if c.args.get(1).map(expr_literal_str) == Some("EXIT") {
            self.exit(s);
        }
        s
    }

    /// Stages run side by side from `s`. Only a final stage that runs in the
    /// parent (DD#122), or a lone command, leaves its assignments behind.
    fn pipeline(&mut self, p: &Pipeline, s: Names) -> Names {
        (0..p.commands.len()).fold(s, |after, i| self.stage(&p.commands, i, s).unwrap_or(after))
    }

    fn stage(&mut self, stages: &[Statement], i: usize, s: Names) -> Option<Names> {
        if stages.len() == 1 || stage_runs_in_parent(stages, i) {
            return Some(self.stmt(&stages[i], s));
        }
        self.forked(&stages[i], s);
        None
    }

    fn forked(&mut self, stmt: &Statement, s: Names) {
        let forked = self.frame.forked;
        self.frame.forked = true;
        self.stmt(stmt, s);
        self.frame.forked = forked;
    }

    fn if_else(&mut self, i: &If, s: Names) -> Names {
        let mut tested = self.body(&i.condition, s);
        let mut out = self.body(&i.then_body, tested);
        for elif in &i.elif_clauses {
            tested = self.body(&elif.condition, tested);
            out &= self.body(&elif.body, tested);
        }
        out & self.otherwise(i.else_body.as_deref(), tested)
    }

    fn otherwise(&mut self, else_body: Option<&Vec<Statement>>, tested: Names) -> Names {
        match else_body {
            Some(body) => self.body(body, tested),
            None => tested,
        }
    }

    /// A loop leaves when a test fails or at a `break`, each after its first
    /// test, so with at least what that test leaves. Its body is walked once
    /// from there: every later iteration starts with more.
    fn while_loop(&mut self, w: &While, s: Names) -> Names {
        let tested = self.body(&w.condition, s);
        self.body(&w.body, tested);
        tested
    }

    fn c_for(&mut self, f: &CFor, s: Names) -> Names {
        let init = self.body(&f.init, s);
        let tested = self.body(&f.condition, init);
        self.body(&f.body, tested);
        self.body(&f.update, tested);
        tested
    }

    /// A loop that runs no iteration leaves its variable unassigned.
    fn for_loop(&mut self, stmt: &Statement, f: &For, s: Names) -> Names {
        let words: Vec<&Expr> = f.words.iter().collect();
        let s = self.own_exprs(stmt, &words, s);
        self.body(&f.body, s | bit_of(&f.variable));
        s
    }

    /// DD#66's dispatch runs one arm, or none when no pattern matches and
    /// there is no default.
    fn dispatch(&mut self, stmt: &Statement, c: &Case, s: Names) -> Names {
        let s = self.own_exprs(stmt, &[&c.value], s);
        let unmatched = if c.items.iter().any(|item| item.is_default) {
            UNREACHED
        } else {
            s
        };
        c.items
            .iter()
            .fold(unmatched, |out, item| out & self.body(&item.body, s))
    }

    /// A definition is where its body is walked, from the meet of its call
    /// sites and in its own scope (DD#86).
    fn function(&mut self, f: &Function, s: Names) -> Names {
        let params = f.params.iter().fold(0, |bits, p| bits | bit_of(&p.name));
        let caller = self.frame;
        self.frame = Frame {
            ctx: Ctx::Function,
            scope: self.global | params | region_bits(&f.body),
            params,
            forked: false,
            quiet: false,
            returns: UNREACHED,
        };
        let entry = self.entries.get(&f.name).map_or(UNREACHED, |e| e | params);
        let end = self.body(&f.body, entry);
        let done = self.frame.returns & end;
        self.frame = caller;
        let mask = self.global & !params;
        let slot = self.gens.entry(f.name.clone()).or_insert(UNREACHED);
        self.changed |= narrow(slot, done, mask);
        s
    }

    fn list(&mut self, l: &List, s: Names) -> Names {
        match l.op {
            ListOp::And | ListOp::Or => {
                let left = self.stmt(&l.left, s);
                left & self.stmt(&l.right, left)
            }
            ListOp::Background => {
                self.forked(&l.left, s);
                self.stmt(&l.right, s)
            }
        }
    }

    /// The state after `stmt`'s own expressions: its reads checked against
    /// `s`, its arithmetic calls entered, and its captures run, of which
    /// those under `lasting` certainly run.
    fn own_exprs(&mut self, stmt: &Statement, lasting: &[&Expr], s: Names) -> Names {
        self.reads(s, |known, sink| check_stmt_reads_here(stmt, known, sink));
        self.arith_calls(stmt, s);
        let mut kept = Vec::new();
        for expr in lasting {
            lasting_captures(expr, &mut kept);
        }
        self.run_captures(&stmt.captures(), &kept, s)
    }

    /// Check reads against the tracked names `s` holds: in the reporting
    /// round, and outside a producer, whose capture's statement checks it.
    fn reads(&mut self, s: Names, check: impl FnOnce(&HashSet<String>, &mut ReadSink)) {
        if !self.reporting || self.frame.quiet {
            return;
        }
        let known = known_of(s & self.frame.scope);
        let mut sink = ReadSink {
            mode: SinkMode::Rejected(RejectedReads {
                diags: &mut self.diags,
                scope: self.frame.scope,
            }),
            funcs: &self.funcs,
        };
        check(&known, &mut sink);
    }

    /// An arithmetic call enters its function. What the function assigns is
    /// not counted after the statement.
    fn arith_calls(&mut self, stmt: &Statement, s: Names) {
        let mut called = Vec::new();
        walk_arith_value_calls(stmt, &|n| self.funcs.contains_key(n), &mut |n| {
            called.push(n.to_string())
        });
        for name in called {
            self.enter(&name, s);
        }
    }

    /// Each capture's producer runs from `s`. What the `lasting` ones assign
    /// holds after them; the rest may not run.
    fn run_captures(&mut self, all: &[&Capture], lasting: &[&Capture], s: Names) -> Names {
        let mut after = s;
        for &capture in all {
            let end = self.producer(capture.producer(), s);
            after |= lasting_end(lasting, capture, end);
        }
        after
    }

    /// A producer runs in the parent unless `$(exec f)` forks it (DD#139).
    fn producer(&mut self, producer: &Producer, s: Names) -> Names {
        let (quiet, forked) = (self.frame.quiet, self.frame.forked);
        self.frame.quiet = true;
        self.frame.forked |= producer.is_isolated();
        let end = self.stmt(producer.statement(), s);
        self.frame.quiet = quiet;
        self.frame.forked = forked;
        end
    }

    /// The main process leaves for EXIT from here (DD#128). A child never
    /// runs a handler, and `exit` in a handler ends the program.
    fn exit(&mut self, s: Names) {
        if self.frame.forked || matches!(self.frame.ctx, Ctx::Exit | Ctx::Err) {
            return;
        }
        let mask = self.global & !self.frame.params;
        self.changed |= narrow(&mut self.exits, s, mask);
    }

    fn enter(&mut self, name: &str, s: Names) {
        let mask = self.global & !self.frame.params;
        let slot = self.entries.entry(name.to_string()).or_insert(UNREACHED);
        self.changed |= narrow(slot, s, mask);
    }

    /// `return` leaves a function with `s`, or, at the top of the program,
    /// leaves for EXIT (DD#128). Nothing follows it.
    fn leave(&mut self, s: Names) -> Names {
        if !self.frame.forked {
            self.returned(s);
        }
        UNREACHED
    }

    fn returned(&mut self, s: Names) {
        match self.frame.ctx {
            Ctx::Function => self.frame.returns &= s,
            Ctx::Main => self.exit(s),
            Ctx::Exit | Ctx::Err => {}
        }
    }

    fn gens_of(&self, name: &str) -> Names {
        self.gens.get(name).copied().unwrap_or(UNREACHED)
    }
}

/// `end` if `capture` is one of the `lasting` ones, else nothing.
fn lasting_end(lasting: &[&Capture], capture: &Capture, end: Names) -> Names {
    if lasting.iter().any(|kept| std::ptr::eq(*kept, capture)) {
        end
    } else {
        0
    }
}

/// The captures under `expr` that run whenever it is evaluated: not one an
/// operator may skip (`${x:-$(f)}`, a `[[ ]]` or `$(( ))` operand), nor
/// `$(exec f)`, whose child keeps what it assigns. This is not a fork of
/// `walk_expr_tree`, which visits every capture: it answers which certainly
/// run, and one it misses costs only precision.
///
/// Total over `ExprKind`; do not add a wildcard.
fn lasting_captures<'e>(expr: &'e Expr, out: &mut Vec<&'e Capture>) {
    match &expr.kind {
        ExprKind::CommandSubstitution(capture) if !capture.producer().is_isolated() => {
            out.push(capture)
        }
        ExprKind::DoubleQuoted(parts) | ExprKind::Concat(parts) | ExprKind::Array(parts) => {
            parts.iter().for_each(|part| lasting_captures(part, out))
        }
        ExprKind::AssocArray(pairs) => pairs
            .iter()
            .for_each(|(_, value)| lasting_captures(value, out)),
        ExprKind::ParameterExpansion(pe) => pe
            .index
            .iter()
            .for_each(|index| lasting_captures(index, out)),
        ExprKind::Subscript { index, .. } => lasting_captures(index, out),
        ExprKind::SlurpFile(path) => lasting_captures(path, out),
        ExprKind::CommandSubstitution(_)
        | ExprKind::Literal(_)
        | ExprKind::SingleQuoted(_)
        | ExprKind::SimpleExpansion(_)
        | ExprKind::Arithmetic(_)
        | ExprKind::Test(_) => {}
    }
}
