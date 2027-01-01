//! SB5118 and SB5119: what a function a capture reaches may not do.
//!
//! `exec PROGRAM` replaces the running process. Run in process for a capture,
//! it would end the process collecting the capture (DD#139 rule 7); run for an
//! integer function, the integer could never be returned (DD#58). The rule
//! guards against that footgun structurally rather than by proving flow (DG,
//! 2027-01-01): an `exec` in any function that a capture or an integer
//! function reaches is refused (SB5118). A call counts wherever it is written,
//! a pipeline stage and a background job included, though those fork and their
//! `exec` would replace only a child. So the diagnostic names what reaches the
//! `exec`, not what it would replace.
//!
//! A background job is the same kind of footgun for a capture (DD#139 rule 8).
//! An in-process capture reads its text when its producer finishes, without
//! waiting for a job the producer started, so what the job writes to the
//! capture after that is lost. A job in a function a capture reaches is
//! refused (SB5119) unless its redirects leave it no descriptor that holds the
//! capture, judged as SB4075 judges a producer. An integer function counts
//! only where a capture reaches it: its body runs where its value call stands,
//! so a job in one called for `n=$(g)` writes where the program does.
//!
//! The one exempt edge is `$(exec f …)`'s call (rule 6): its forked child may
//! replace itself, and so may whatever it calls, and its pipe stays open until
//! a job's copy of it closes. The value calls in that call's words run in the
//! child too; any other `$( … )` there is a capture of its own. An `exec`
//! without a program only rearranges descriptors and is not refused.

use super::{expr_literal_str, stmt_can_write_capture};
use crate::diagnostic::Diagnostic;
use crate::ir::{
    walk_own_exprs, walk_scoped_stmts, walk_stmt_tree, Capture, Command, ExprKind, List, ListOp,
    Program, Span, Statement, StmtKind, VarType,
};
use crate::resolve::{in_place_command, walk_arith_value_calls};
use crate::ssa::BuiltinCmd;
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

/// SB5118: reject each process-replacing `exec` in a function that a capture
/// or an integer function reaches. SB5119: reject each background job that
/// still holds the capture in a function a capture reaches.
pub(super) fn check(program: &Program) -> Vec<Diagnostic> {
    let calls = Calls::take(program);
    let execs = calls.reach(calls.exec_roots());
    let jobs = calls.reach(calls.capture_roots());
    calls
        .faults
        .iter()
        .filter_map(|(owner, span, fault)| match fault {
            Fault::Exec => Some(exec_diag(*span, execs.get(owner.as_str())?)),
            Fault::Job => Some(job_diag(*span, jobs.get(owner.as_str())?)),
        })
        .collect()
}

/// What a reached function may not hold.
#[derive(Clone, Copy)]
enum Fault {
    /// A process-replacing `exec` (SB5118).
    Exec,
    /// A background job that still holds the capture (SB5119).
    Job,
}

/// A capture that calls a function in process. `isolate` is set when the
/// call is the capture's whole producer, so `$(exec …)` could isolate it, and
/// holds the producer's own `-` or `!` (or nothing) for that to keep.
#[derive(Clone, Copy)]
struct Captured {
    site: Span,
    isolate: Option<&'static str>,
}

impl Captured {
    /// `callee`'s call isolated as `$(exec …)`, if it can be.
    fn isolated(self, callee: &str) -> Option<String> {
        self.isolate
            .map(|mark| format!("`$({}exec {callee} …)`", spaced(mark)))
    }
}

/// What forbids a reached function to replace its process.
#[derive(Clone, Copy)]
enum Root {
    /// An integer function reaches it, or it is one.
    Int,
    /// A capture reaches it.
    Capture(Captured),
}

/// How a function is reached: the root, and the calls from it, in order.
struct Reach<'a, R> {
    root: R,
    chain: Vec<&'a str>,
}

/// Where a statement inside a capture's producer runs.
#[derive(Clone, Copy)]
enum Mark {
    /// In process, for the capture at `site`. `whole` is the capture's
    /// producer command, if its producer is one, and the producer's `-` or
    /// `!` (or nothing).
    Capture {
        site: Span,
        whole: Option<(*const Command, &'static str)>,
    },
    /// In the forked child of `$(exec f …)`.
    Isolated,
}

#[derive(Default)]
struct Calls {
    /// Every function, and whether it returns an integer.
    fns: BTreeMap<String, bool>,
    /// The functions each function calls where it runs itself.
    callees: BTreeMap<String, BTreeSet<String>>,
    /// The functions captures call in process, in source order.
    captured: Vec<(String, Captured)>,
    /// Each fault, with the function it stands in, in source order.
    faults: Vec<(String, Span, Fault)>,
    /// Every statement inside a capture's producer, marked for its innermost
    /// capture.
    in_capture: HashMap<*const Statement, Mark>,
}

impl Calls {
    fn take(program: &Program) -> Self {
        let mut calls = Self::default();
        for f in program.function_defs() {
            let int = matches!(f.return_type, VarType::Int);
            calls.fns.insert(f.name.clone(), int);
        }
        for block in program.bodies() {
            walk_scoped_stmts(block, "", &mut |stmt, owner| calls.visit(stmt, owner));
        }
        calls
    }

    fn is_int(&self, name: &str) -> bool {
        self.fns.get(name) == Some(&true)
    }

    /// The walk is pre-order, so a statement's captures are marked before
    /// their producers are visited, and an inner capture's mark replaces the
    /// enclosing one's.
    fn visit(&mut self, stmt: &Statement, owner: &str) {
        self.mark_captures(stmt);
        self.value_calls(stmt, owner);
        if let StmtKind::Command(c) = &stmt.kind {
            self.command(stmt, c, owner);
        } else if let StmtKind::List(l) = &stmt.kind {
            self.job(stmt, l, owner);
        }
    }

    /// Mark the producers of the captures `stmt` itself holds.
    fn mark_captures(&mut self, stmt: &Statement) {
        walk_own_exprs(stmt, &mut |e| {
            if let ExprKind::CommandSubstitution(capture) = &e.kind {
                self.mark(stmt, capture, e.span);
            }
        });
    }

    /// `stmt`'s arithmetic value calls of integer functions.
    fn value_calls(&mut self, stmt: &Statement, owner: &str) {
        let mut names = Vec::new();
        walk_arith_value_calls(stmt, &|name| self.is_int(name), &mut |name| {
            names.push(name.to_string());
        });
        for name in names {
            self.call(stmt, None, owner, &name);
        }
    }

    /// A background job that can still write to the capture, judged as
    /// SB4075 judges a producer, from the capture's fd 1.
    fn job(&mut self, stmt: &Statement, list: &List, owner: &str) {
        if list.op == ListOp::Background && stmt_can_write_capture(&list.left, Vec::new()) {
            self.faults.push((owner.to_string(), stmt.span, Fault::Job));
        }
    }

    /// Mark the statements of `capture`'s producer with where they run. A
    /// value call or a value intrinsic, `$(g …)` or `$(strlen …)`, runs where
    /// `stmt` runs, and so takes `stmt`'s mark, if it has one.
    fn mark(&mut self, stmt: &Statement, capture: &Capture, site: Span) {
        let producer = capture.producer();
        let mark = if producer.is_isolated() {
            Mark::Isolated
        } else if in_place_command(producer, &|name| self.is_int(name)).is_some() {
            let Some(&mark) = self.in_capture.get(&std::ptr::from_ref(stmt)) else {
                return;
            };
            mark
        } else {
            let statement = producer.statement();
            let status = statement.producer_status_mark().unwrap_or_default();
            let whole = statement
                .producer_command()
                .map(|c| (std::ptr::from_ref(c), status));
            Mark::Capture { site, whole }
        };
        walk_stmt_tree(capture.statements(), &mut |s| {
            self.in_capture.insert(std::ptr::from_ref(s), mark);
        });
    }

    fn command(&mut self, stmt: &Statement, c: &Command, owner: &str) {
        let name = expr_literal_str(&c.name);
        if replaces_process(name, c) {
            self.faults
                .push((owner.to_string(), stmt.span, Fault::Exec));
        } else if self.fns.contains_key(name) {
            self.call(stmt, Some(c), owner, name);
        }
    }

    /// `owner` calls `name` from `stmt`, by `callee`, or by an arithmetic
    /// value call if `None`: a root where `stmt` runs in process for a
    /// capture, nothing where it runs in `$(exec f …)`'s child, and otherwise
    /// an edge.
    fn call(&mut self, stmt: &Statement, callee: Option<&Command>, owner: &str, name: &str) {
        match self.in_capture.get(&std::ptr::from_ref(stmt)).copied() {
            Some(Mark::Capture { site, whole }) => {
                let isolate = whole
                    .filter(|(command, _)| callee.is_some_and(|c| std::ptr::eq(*command, c)))
                    .map(|(_, mark)| mark);
                self.captured
                    .push((name.to_string(), Captured { site, isolate }));
            }
            Some(Mark::Isolated) => {}
            None => {
                let called = self.callees.entry(owner.to_string()).or_default();
                called.insert(name.to_string());
            }
        }
    }

    /// SB5118's roots: integer functions first, in name order, then captures
    /// in source order, so a tie always resolves the same way.
    fn exec_roots(&self) -> impl Iterator<Item = (&str, Root)> {
        let ints = self.fns.iter().filter(|(_, int)| **int);
        ints.map(|(name, _)| (name.as_str(), Root::Int)).chain(
            self.capture_roots()
                .map(|(name, c)| (name, Root::Capture(c))),
        )
    }

    /// SB5119's roots: captures, in source order.
    fn capture_roots(&self) -> impl Iterator<Item = (&str, Captured)> {
        self.captured.iter().map(|(name, c)| (name.as_str(), *c))
    }

    /// Each function `roots` reach, by a shortest chain.
    fn reach<'a, R: Copy>(
        &'a self,
        roots: impl IntoIterator<Item = (&'a str, R)>,
    ) -> HashMap<&'a str, Reach<'a, R>> {
        let mut search = Search {
            reached: HashMap::new(),
            queue: VecDeque::new(),
        };
        for (name, root) in roots {
            search.enter(name, root, Vec::new());
        }
        while let Some(name) = search.queue.pop_front() {
            search.step(name, self.callees.get(name));
        }
        search.reached
    }
}

/// A breadth-first search over the call edges, so each chain is a shortest.
struct Search<'a, R> {
    reached: HashMap<&'a str, Reach<'a, R>>,
    queue: VecDeque<&'a str>,
}

impl<'a, R: Copy> Search<'a, R> {
    fn enter(&mut self, name: &'a str, root: R, mut chain: Vec<&'a str>) {
        if self.reached.contains_key(name) {
            return;
        }
        chain.push(name);
        self.reached.insert(name, Reach { root, chain });
        self.queue.push_back(name);
    }

    fn step(&mut self, name: &'a str, callees: Option<&'a BTreeSet<String>>) {
        let from = &self.reached[name];
        let (root, chain) = (from.root, from.chain.clone());
        for callee in callees.into_iter().flatten() {
            self.enter(callee, root, chain.clone());
        }
    }
}

/// `exec` with a program to run, as opposed to `exec` with only redirects.
fn replaces_process(name: &str, c: &Command) -> bool {
    BuiltinCmd::from_name(name) == BuiltinCmd::Exec && !c.args.is_empty()
}

fn exec_diag(span: Span, reach: &Reach<Root>) -> Diagnostic {
    let message = match reach.root {
        Root::Int => int_message(&reach.chain),
        Root::Capture(root) => capture_message(root, &reach.chain),
    };
    Diagnostic::error_span(span, "SB5118", message)
}

const WITHOUT_EXEC: &str = "Remove `exec` to run the command as a child";

fn int_message(chain: &[&str]) -> String {
    let relation = if chain.len() < 2 {
        "is in"
    } else {
        "is reached from"
    };
    format!(
        "this `exec` {relation} integer function `{}`{} — neither an integer function nor any \
         function it reaches may replace its process (DD#58). {WITHOUT_EXEC}",
        chain[0],
        via(chain)
    )
}

fn capture_message(root: Captured, chain: &[&str]) -> String {
    let isolate = root.isolated(chain[0]).map_or(String::new(), |call| {
        format!(", or isolate the call as {call}")
    });
    format!(
        "this `exec` is reached from the capture at {}:{}{} — no function a capture reaches \
         may replace its process (DD#139). {WITHOUT_EXEC}{isolate}",
        root.site.line,
        root.site.col,
        via(chain)
    )
}

fn job_diag(span: Span, reach: &Reach<Captured>) -> Diagnostic {
    let root = reach.root;
    let isolate = root.isolated(reach.chain[0]).map_or(String::new(), |call| {
        format!(", or isolate the call as {call}, which collects it")
    });
    let message = format!(
        "this background job is reached from the capture at {}:{}{} — a capture reads its text \
         when its producer finishes, without waiting for the job, so what the job writes after \
         that is lost (DD#139). Redirect the job's output away from the capture (`>FILE`, \
         `>&2`){isolate}",
        root.site.line,
        root.site.col,
        via(&reach.chain)
    );
    Diagnostic::error_span(span, "SB5119", message)
}

/// A producer's `-` or `!` as written before `exec`.
fn spaced(mark: &str) -> String {
    if mark.is_empty() {
        String::new()
    } else {
        format!("{mark} ")
    }
}

/// The calls that reach the fault, when there is more than one.
fn via(chain: &[&str]) -> String {
    if chain.len() < 2 {
        return String::new();
    }
    let calls: Vec<String> = chain.iter().map(|name| format!("`{name}`")).collect();
    format!(" ({})", calls.join(" → "))
}
