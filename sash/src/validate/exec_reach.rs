//! SB5118: where a process-replacing `exec` may stand.
//!
//! `exec PROGRAM` replaces the running process. Run in process for a capture,
//! it would end the process collecting the capture (DD#139 rule 7); run for an
//! integer function, the integer could never be returned (DD#58). The rule
//! guards against that footgun structurally rather than by proving flow (DG,
//! 2027-01-01): an `exec` in any function that a capture or an integer
//! function reaches is refused. A call counts wherever it is written, a
//! pipeline stage and a background job included, though those fork and their
//! `exec` would replace only a child. So the diagnostic names what reaches the
//! `exec`, not what it would replace.
//!
//! The one exempt edge is `$(exec f …)`'s call (rule 6): its forked child may
//! replace itself, and so may whatever it calls. A `$( … )` in that call's
//! words is a capture of its own. An `exec` without a program only rearranges
//! descriptors and is not refused.

use super::expr_literal_str;
use crate::diagnostic::Diagnostic;
use crate::ir::{
    walk_own_exprs, walk_scoped_stmts, walk_stmt_tree, Capture, Command, ExprKind, Program, Span,
    Statement, StmtKind, VarType,
};
use crate::ssa::BuiltinCmd;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

/// SB5118: reject each process-replacing `exec` in a function that a capture
/// or an integer function reaches.
pub(super) fn check(program: &Program) -> Vec<Diagnostic> {
    let calls = Calls::take(program);
    let reached = calls.reach();
    calls
        .execs
        .iter()
        .filter_map(|(owner, span)| Some(exec_diag(*span, reached.get(owner.as_str())?)))
        .collect()
}

/// What forbids a reached function to replace its process.
#[derive(Clone, Copy)]
enum Root {
    /// An integer function reaches it, or it is one.
    Int,
    /// The capture at `site` reaches it. `isolate` is set when the captured
    /// call is the capture's whole producer, so `$(exec …)` could isolate it,
    /// and holds the producer's own `-` or `!` (or nothing) for that to keep.
    Capture {
        site: Span,
        isolate: Option<&'static str>,
    },
}

/// How a function is reached: the root, and the calls from it, in order.
struct Reach<'a> {
    root: Root,
    chain: Vec<&'a str>,
}

/// A capture's site and, if its producer is a command, that command and the
/// producer's `-` or `!` (or nothing).
type CaptureMark = (Span, Option<(*const Command, &'static str)>);

#[derive(Default)]
struct Calls {
    /// Every function, and whether it returns an integer.
    fns: BTreeMap<String, bool>,
    /// The functions each function calls outside a capture.
    callees: BTreeMap<String, BTreeSet<String>>,
    /// The functions non-isolated captures call, in source order.
    captured: Vec<(String, Root)>,
    /// Each process-replacing `exec`, with the function it stands in.
    execs: Vec<(String, Span)>,
    /// Every statement of a non-isolated capture's producer, with its
    /// innermost capture.
    in_capture: HashMap<*const Statement, CaptureMark>,
    /// The calls `$(exec f …)` runs in a forked child.
    isolated: HashSet<*const Command>,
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

    /// The walk is pre-order, so a statement's captures are marked before
    /// their producers are visited, and an inner capture's mark replaces the
    /// enclosing one's.
    fn visit(&mut self, stmt: &Statement, owner: &str) {
        walk_own_exprs(stmt, &mut |e| {
            if let ExprKind::CommandSubstitution(capture) = &e.kind {
                self.mark(capture, e.span);
            }
        });
        if let StmtKind::Command(c) = &stmt.kind {
            self.command(stmt, c, owner);
        }
    }

    fn mark(&mut self, capture: &Capture, site: Span) {
        let producer = capture.producer();
        if let Some(call) = producer.isolated_call() {
            self.isolated.insert(std::ptr::from_ref(call));
            return;
        }
        let statement = producer.statement();
        let mark = statement.producer_status_mark().unwrap_or_default();
        let whole = statement
            .producer_command()
            .map(|c| (std::ptr::from_ref(c), mark));
        walk_stmt_tree(capture.statements(), &mut |s| {
            self.in_capture.insert(std::ptr::from_ref(s), (site, whole));
        });
    }

    fn command(&mut self, stmt: &Statement, c: &Command, owner: &str) {
        if self.isolated.contains(&std::ptr::from_ref(c)) {
            return;
        }
        let name = expr_literal_str(&c.name);
        if replaces_process(name, c) {
            self.execs.push((owner.to_string(), stmt.span));
        } else if self.fns.contains_key(name) {
            self.call(stmt, c, owner, name);
        }
    }

    fn call(&mut self, stmt: &Statement, c: &Command, owner: &str, name: &str) {
        if let Some(&(site, whole)) = self.in_capture.get(&std::ptr::from_ref(stmt)) {
            let isolate = whole
                .filter(|(command, _)| *command == std::ptr::from_ref(c))
                .map(|(_, mark)| mark);
            self.captured
                .push((name.to_string(), Root::Capture { site, isolate }));
        } else {
            let called = self.callees.entry(owner.to_string()).or_default();
            called.insert(name.to_string());
        }
    }

    /// Each function an integer function or a capture reaches, by a shortest
    /// chain. Integer roots come first, in name order, then captures in
    /// source order, so a tie always resolves the same way.
    fn reach(&self) -> HashMap<&str, Reach<'_>> {
        let ints = self.fns.iter().filter(|(_, int)| **int);
        let mut search = Search::default();
        for (name, _) in ints {
            search.enter(name, Root::Int, Vec::new());
        }
        for (name, root) in &self.captured {
            search.enter(name, *root, Vec::new());
        }
        while let Some(name) = search.queue.pop_front() {
            search.step(name, self.callees.get(name));
        }
        search.reached
    }
}

/// A breadth-first search over the call edges, so each chain is a shortest.
#[derive(Default)]
struct Search<'a> {
    reached: HashMap<&'a str, Reach<'a>>,
    queue: VecDeque<&'a str>,
}

impl<'a> Search<'a> {
    fn enter(&mut self, name: &'a str, root: Root, mut chain: Vec<&'a str>) {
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

fn exec_diag(span: Span, reach: &Reach) -> Diagnostic {
    let message = match reach.root {
        Root::Int => int_message(&reach.chain),
        Root::Capture { site, isolate } => capture_message(site, isolate, &reach.chain),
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

fn capture_message(site: Span, isolate: Option<&str>, chain: &[&str]) -> String {
    let isolate = isolate.map_or(String::new(), |mark| {
        format!(
            ", or isolate the call as `$({}exec {} …)`",
            spaced(mark),
            chain[0]
        )
    });
    format!(
        "this `exec` is reached from the capture at {}:{}{} — no function a capture reaches \
         may replace its process (DD#139). {WITHOUT_EXEC}{isolate}",
        site.line,
        site.col,
        via(chain)
    )
}

/// A producer's `-` or `!` as written before `exec`.
fn spaced(mark: &str) -> String {
    if mark.is_empty() {
        String::new()
    } else {
        format!("{mark} ")
    }
}

/// The calls that reach the `exec`, when there is more than one.
fn via(chain: &[&str]) -> String {
    if chain.len() < 2 {
        return String::new();
    }
    let calls: Vec<String> = chain.iter().map(|name| format!("`{name}`")).collect();
    format!(" ({})", calls.join(" → "))
}
