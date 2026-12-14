//! DD#127: kernel reads introduce taint; compiler-owned copies do not.

use crate::capture_purity::capture_body_is_pure;
use crate::ir::*;
use crate::ssa::BuiltinCmd;
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};

/// Output paths not yet owned by a shared function, and the innermost shared
/// owners of the other paths. This never changes the buffer/read classifier.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct OutputPaths {
    pub(crate) direct: bool,
    pub owners: BTreeSet<String>,
    pub stdin: bool,
}

impl OutputPaths {
    pub fn extend(&mut self, other: Self) {
        self.direct |= other.direct;
        self.owners.extend(other.owners);
        self.stdin |= other.stdin;
    }

    pub fn owned_by(&mut self, name: &str) {
        if self.direct {
            self.owners.insert(name.to_string());
            self.direct = false;
        }
    }

    /// A forked stage reads `upstream` as its stdin, so what it passes on from
    /// its stdin is `upstream`'s output.
    fn read_from(&mut self, upstream: Self) {
        if std::mem::take(&mut self.stdin) {
            self.extend(upstream);
        }
    }
}

/// Frontend source classification, not a lowered capture's actual transport
/// or the complete taint of a value assembled from other operands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AcquisitionKind {
    Value { introduces_taint: bool },
    Output { buffer_eligible: bool },
    FileRead,
    Unresolved,
}

impl AcquisitionKind {
    pub(crate) fn introduces_taint(self) -> bool {
        match self {
            Self::Value { introduces_taint } => introduces_taint,
            Self::Output { buffer_eligible } => !buffer_eligible,
            Self::FileRead | Self::Unresolved => true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Acquisition {
    pub(crate) source: NodeSource,
    pub(crate) kind: AcquisitionKind,
}

#[derive(Default)]
pub(crate) struct OutputTaint {
    bodies: HashMap<String, Body>,
    value_fns: HashSet<String>,
    int_returns: HashSet<String>,
    pub(crate) acquisitions: RefCell<HashMap<NodeId, Acquisition>>,
}

impl OutputTaint {
    pub fn new(program: &Program) -> Self {
        let mut output = Self::default();
        let mut string_returns = HashSet::new();
        for f in program.function_defs() {
            output
                .bodies
                .entry(f.name.clone())
                .or_default()
                .extend(f.body.iter().cloned());
            if f.return_type == VarType::Int {
                output.value_fns.insert(f.name.clone());
            } else {
                string_returns.insert(f.name.clone());
            }
        }
        // All definitions contribute, as they do to the independent name
        // summaries. One integer definition cannot hide another's stdout.
        output.int_returns = output
            .value_fns
            .difference(&string_returns)
            .cloned()
            .collect();
        output
    }

    /// Classify and record the capture whose substitution is `source` and
    /// whose one producer is `producer` (DD#139).
    pub fn capture(&self, source: NodeSource, producer: &Statement) -> bool {
        self.record(source, self.classify(producer))
    }

    pub(crate) fn classify(&self, producer: &Statement) -> AcquisitionKind {
        value_command(producer)
            .and_then(|c| self.value_source(c))
            .unwrap_or_else(|| AcquisitionKind::Output {
                buffer_eligible: capture_body_is_pure(
                    std::slice::from_ref(producer),
                    &self.bodies,
                    &self.value_fns,
                ),
            })
    }

    pub fn file_read(&self, source: NodeSource) -> bool {
        self.record(source, AcquisitionKind::FileRead)
    }

    fn record(&self, source: NodeSource, kind: AcquisitionKind) -> bool {
        let acquisition = Acquisition { source, kind };
        if let Some(id) = acquisition.source.id {
            self.acquisitions.borrow_mut().insert(id, acquisition);
        }
        acquisition.kind.introduces_taint()
    }

    pub fn paths(
        &self,
        body: &[Statement],
        summary: &impl Fn(&str) -> Option<OutputPaths>,
    ) -> OutputPaths {
        let mut paths = OutputPaths::default();
        for stmt in body {
            paths.extend(self.stmt_paths(stmt, summary));
        }
        paths
    }

    fn stmt_paths(
        &self,
        stmt: &Statement,
        summary: &impl Fn(&str) -> Option<OutputPaths>,
    ) -> OutputPaths {
        if matches!(stmt.kind, StmtKind::Function(_)) {
            return OutputPaths::default();
        }
        let mut paths = self.shape_paths(stmt, summary);
        crate::resolve::walk_value_calls(
            stmt,
            &|name| self.value_fns.contains(name),
            &mut |name| {
                if let Some(output) = summary(name) {
                    paths.extend(output);
                }
            },
        );
        paths
    }

    fn shape_paths(
        &self,
        stmt: &Statement,
        summary: &impl Fn(&str) -> Option<OutputPaths>,
    ) -> OutputPaths {
        match &stmt.kind {
            StmtKind::Command(c) => command_paths(c, summary),
            StmtKind::Pipeline(p) => self.pipeline_paths(p, summary),
            StmtKind::Redirected(r) => {
                let mut paths = self.stmt_paths(&r.body, summary);
                paths.direct = true;
                paths.stdin &= !redirect_reads_new_input(r);
                paths
            }
            _ => self.child_paths(stmt, summary),
        }
    }

    fn child_paths(
        &self,
        stmt: &Statement,
        summary: &impl Fn(&str) -> Option<OutputPaths>,
    ) -> OutputPaths {
        let mut paths = OutputPaths::default();
        for body in stmt.structural_bodies() {
            paths.extend(self.paths(body, summary));
        }
        paths
    }

    /// A pipeline writes what its final stage writes. A stage forked in a
    /// child reads its upstream as stdin, so it passes that output on only if
    /// it passes its stdin; output it reads into a variable is checked as that
    /// variable. A final stage running in the parent keeps the enclosing
    /// stdin, and reaches the pipe only through its readers.
    fn pipeline_paths(
        &self,
        p: &Pipeline,
        summary: &impl Fn(&str) -> Option<OutputPaths>,
    ) -> OutputPaths {
        // The first stage's upstream is the enclosing stdin.
        let mut paths = OutputPaths {
            stdin: true,
            ..OutputPaths::default()
        };
        for (index, stmt) in p.commands.iter().enumerate() {
            let upstream = std::mem::replace(&mut paths, self.stmt_paths(stmt, summary));
            if !stage_runs_in_parent(&p.commands, index) {
                paths.read_from(upstream);
            }
        }
        paths.direct = true;
        paths
    }

    fn value_source(&self, c: &Command) -> Option<AcquisitionKind> {
        let name = match &c.name.kind {
            ExprKind::Literal(name) => name.as_str(),
            _ => return Some(AcquisitionKind::Unresolved),
        };
        if matches!(name, "getenv" | "arg" | "argv") {
            return Some(AcquisitionKind::Value {
                introduces_taint: true,
            });
        }
        // Value calls return a value, not their stdout. Any input they use
        // is checked separately; stdout effects belong to the outer capture.
        crate::resolve::evaluates_args_in_place(name, &|n| self.int_returns.contains(n)).then_some(
            AcquisitionKind::Value {
                introduces_taint: false,
            },
        )
    }

    /// DD#127 output ownership: for each function, the acquisition [`Site`]s
    /// its own output can reach. A function whose output reaches two or more
    /// is shared — an attest at each could judge the same output differently
    /// — so it must attest its own acquisition. How often it is called does
    /// not matter: a wrapper's capture reaches the function it wraps, and one
    /// reader fed by several pipelines is one site.
    ///
    /// Every site counts, including those in an uncalled function or an
    /// illegal context; over-counting can only refuse an attest, while
    /// under-counting would accept two.
    pub(crate) fn output_sites(&self, program: &Program) -> HashMap<String, BTreeSet<Site>> {
        let mut census = SiteCensus {
            output: self,
            paths: RefCell::default(),
            inputs: HashMap::new(),
            reached: HashMap::new(),
        };
        // A call reaches the sites its callee's own input reaches, which may
        // still be growing, so repeat until none of those sets changes.
        loop {
            let before = census.inputs.clone();
            census.pass(program);
            if census.inputs == before {
                return census.reached;
            }
        }
    }
}

/// One syntactic acquisition: a tainted capture, or a reader taking a
/// variable from its input. Identity is the parsed node's, so a clone of a
/// statement is the same site.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Site {
    pub(crate) line: usize,
    pub(crate) col: usize,
    id: Option<NodeId>,
}

impl Site {
    fn new(span: Span, source: NodeSource) -> Self {
        Self {
            line: span.line,
            col: span.col,
            id: source.id,
        }
    }
}

impl std::fmt::Display for Site {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}", self.line, self.col)
    }
}

/// The enclosing function's own stdin, whatever each of its callers supplies.
/// No function has an empty name.
const OWN_INPUT: &str = "";

/// The functions whose own output can arrive on a statement's stdin and, for
/// a reader bound to an in-parent final pipeline stage, on that pipe (DD#122).
/// The same contexts the taint walk gives stdin and its pipe reader.
#[derive(Clone, Default)]
struct Feed {
    stdin: BTreeSet<String>,
    pipe: Option<BTreeSet<String>>,
}

impl Feed {
    fn own() -> Self {
        Self::stdin(BTreeSet::from([OWN_INPUT.to_string()]))
    }

    fn stdin(stdin: BTreeSet<String>) -> Self {
        Self { stdin, pipe: None }
    }

    /// The same stdin, without the pipe.
    fn unpiped(&self) -> Self {
        Self::stdin(self.stdin.clone())
    }

    /// A forked pipeline stage reads its upstream's output as stdin. A final
    /// stage running in the parent keeps this stdin, and its readers take the
    /// pipe.
    fn stage(&self, in_parent: bool, upstream: BTreeSet<String>) -> Self {
        if in_parent {
            Self {
                stdin: self.stdin.clone(),
                pipe: Some(upstream),
            }
        } else {
            Self::stdin(upstream)
        }
    }

    /// An explicit input open is a new source; other redirects keep the
    /// stdin. Neither keeps the pipe, as in the taint walk.
    fn redirected(&self, r: &Redirected) -> Self {
        if redirect_reads_new_input(r) {
            Self::default()
        } else {
            self.unpiped()
        }
    }
}

struct SiteCensus<'a> {
    output: &'a OutputTaint,
    /// Each function's output paths, owned by the function itself whether or
    /// not it is shared, so that `owners` names every function whose own
    /// output arrives. `None` while in progress.
    paths: RefCell<HashMap<String, Option<OutputPaths>>>,
    /// The sites a function's own stdin reaches, for each of its calls.
    inputs: HashMap<String, BTreeSet<Site>>,
    reached: HashMap<String, BTreeSet<Site>>,
}

impl SiteCensus<'_> {
    /// A call still in progress is a function's direct self-tail call, the
    /// one cycle DD#27 accepts; it writes nothing its first pass has not.
    fn fn_paths(&self, name: &str) -> Option<OutputPaths> {
        if let Some(paths) = self.paths.borrow().get(name) {
            return paths.clone();
        }
        let body = self.output.bodies.get(name)?;
        self.paths.borrow_mut().insert(name.to_string(), None);
        let mut paths = self.output.paths(body, &|n| self.fn_paths(n));
        paths.owned_by(name);
        self.paths
            .borrow_mut()
            .insert(name.to_string(), Some(paths.clone()));
        Some(paths)
    }

    /// The functions whose own output `stmt` writes, given its stdin.
    fn arrivals(&self, stmt: &Statement, stdin: &BTreeSet<String>) -> BTreeSet<String> {
        let paths = self
            .output
            .paths(std::slice::from_ref(stmt), &|n| self.fn_paths(n));
        let mut arrivals = paths.owners;
        if paths.stdin {
            arrivals.extend(stdin.iter().cloned());
        }
        arrivals
    }

    fn reach(&mut self, site: Site, from: &BTreeSet<String>, owner: &str) {
        for name in from {
            let sites = if name == OWN_INPUT {
                self.inputs.entry(owner.to_string())
            } else {
                self.reached.entry(name.clone())
            };
            sites.or_default().insert(site);
        }
    }

    /// A call runs its callee's readers on the caller's stdin.
    fn call(&mut self, name: &str, stdin: &BTreeSet<String>, owner: &str) {
        let sites: Vec<Site> = self
            .inputs
            .get(name)
            .into_iter()
            .flatten()
            .copied()
            .collect();
        for site in sites {
            self.reach(site, stdin, owner);
        }
    }

    fn walk(&mut self, body: &[Statement], feed: &Feed, owner: &str) {
        for stmt in body {
            self.walk_stmt(stmt, feed, owner);
        }
    }

    /// One pass over every body: each function's on its own input, and the
    /// program's on none.
    fn pass(&mut self, program: &Program) {
        for f in program.function_defs() {
            self.walk(&f.body, &Feed::own(), &f.name);
        }
        for body in program.bodies() {
            self.walk(body, &Feed::default(), OWN_INPUT);
        }
    }

    /// **Total over `StmtKind` on purpose — do not add a wildcard.** A new
    /// statement shape must say where its input comes from.
    fn walk_stmt(&mut self, stmt: &Statement, feed: &Feed, owner: &str) {
        self.walk_captures(stmt, feed, owner);
        self.walk_value_calls(stmt, &feed.stdin, owner);
        match &stmt.kind {
            StmtKind::Function(_)
            | StmtKind::Assignment(_)
            | StmtKind::Declaration(_)
            | StmtKind::ArithTest(_) => {}
            StmtKind::Command(c) => self.walk_command(stmt, c, feed, owner),
            StmtKind::Pipeline(p) if p.commands.len() > 1 => {
                self.walk_pipeline(&p.commands, feed, owner);
            }
            StmtKind::Redirected(r) => self.walk_stmt(&r.body, &feed.redirected(r), owner),
            StmtKind::List(l) if l.op == ListOp::Background => {
                self.walk_stmt(&l.left, &feed.unpiped(), owner);
                self.walk_stmt(&l.right, feed, owner);
            }
            StmtKind::Pipeline(_)
            | StmtKind::List(_)
            | StmtKind::If(_)
            | StmtKind::While(_)
            | StmtKind::CFor(_)
            | StmtKind::For(_)
            | StmtKind::Case(_)
            | StmtKind::Group(_)
            | StmtKind::Suppressed(_)
            | StmtKind::Negated(_)
            | StmtKind::ReturnProducer(_) => self.walk_children(stmt, feed, owner),
        }
    }

    /// A tainted capture is a site its producer's output reaches. The producer
    /// runs on this stdin, without the pipe.
    fn walk_captures(&mut self, stmt: &Statement, feed: &Feed, owner: &str) {
        for (site, producer) in own_captures(stmt) {
            if self.output.classify(producer).introduces_taint() {
                let from = self.arrivals(producer, &feed.stdin);
                self.reach(site, &from, owner);
            }
            self.walk_stmt(producer, &feed.unpiped(), owner);
        }
    }

    /// The arithmetic value calls (DD#58) in `stmt`'s own expressions.
    fn walk_value_calls(&mut self, stmt: &Statement, stdin: &BTreeSet<String>, owner: &str) {
        let mut calls = Vec::new();
        crate::resolve::walk_arith_value_calls(
            stmt,
            &|name| self.output.value_fns.contains(name),
            &mut |name| calls.push(name.to_string()),
        );
        for name in calls {
            self.call(&name, stdin, owner);
        }
    }

    /// A reader takes its variable from the pipe bound to it, if any, and
    /// otherwise from its stdin.
    fn walk_command(&mut self, stmt: &Statement, c: &Command, feed: &Feed, owner: &str) {
        if crate::validate::input_read_target(c).is_some() {
            let from = feed.pipe.as_ref().unwrap_or(&feed.stdin).clone();
            self.reach(Site::new(stmt.span, stmt.source), &from, owner);
        }
        if let Some(name) = self.callee(c) {
            self.call(name, &feed.stdin, owner);
        }
    }

    /// The function `c` calls, when its name is a literal naming one.
    fn callee<'c>(&self, c: &'c Command) -> Option<&'c str> {
        let ExprKind::Literal(name) = &c.name.kind else {
            return None;
        };
        self.output
            .bodies
            .contains_key(name)
            .then_some(name.as_str())
    }

    fn walk_children(&mut self, stmt: &Statement, feed: &Feed, owner: &str) {
        for body in stmt.structural_bodies() {
            self.walk(body, feed, owner);
        }
    }

    /// A forked stage reads its upstream's output; a final stage running in
    /// the parent keeps the enclosing stdin, and its readers take the pipe.
    fn walk_pipeline(&mut self, stages: &[Statement], feed: &Feed, owner: &str) {
        let mut upstream = feed.stdin.clone();
        for (index, stage) in stages.iter().enumerate() {
            let stage_feed = feed.stage(stage_runs_in_parent(stages, index), upstream);
            self.walk_stmt(stage, &stage_feed, owner);
            upstream = self.arrivals(stage, &stage_feed.stdin);
        }
    }
}

/// The captures in `stmt`'s own expressions, not in its child statements.
fn own_captures(stmt: &Statement) -> Vec<(Site, &Statement)> {
    let mut captures = Vec::new();
    crate::ir::walk_own_exprs(stmt, &mut |e| {
        if let ExprKind::CommandSubstitution(capture) = &e.kind {
            captures.push((Site::new(e.span, e.source), capture.producer().statement()));
        }
    });
    captures
}

fn command_paths(c: &Command, summary: &impl Fn(&str) -> Option<OutputPaths>) -> OutputPaths {
    let ExprKind::Literal(name) = &c.name.kind else {
        return OutputPaths {
            direct: true,
            ..OutputPaths::default()
        };
    };
    summary(name).unwrap_or_else(|| OutputPaths {
        direct: name.contains('/')
            || matches!(
                BuiltinCmd::from_name(name),
                BuiltinCmd::Echo | BuiltinCmd::Write | BuiltinCmd::Exec
            ),
        stdin: name.contains('/') || BuiltinCmd::from_name(name) == BuiltinCmd::Exec,
        ..OutputPaths::default()
    })
}

/// Only a pipeline's final stage can run in the parent, and only an unnegated
/// `while` loop or a pipe reader does (DD#122).
pub(crate) fn stage_runs_in_parent(stages: &[Statement], index: usize) -> bool {
    let (body, _, negated) = stages[index].stage_marks();
    let parent_form =
        (matches!(body.kind, StmtKind::While(_)) && !negated) || body.is_pipe_reader();
    index + 1 == stages.len() && parent_form
}

/// An explicit input open is a new read source, still tainted. Dups retain
/// inherited-input obligations; this is not a descriptor-isolation proof.
pub(crate) fn redirect_reads_new_input(r: &Redirected) -> bool {
    r.redirects
        .iter()
        .rev()
        .find(|redirect| redirect.resolved_fd() == 0)
        .is_some_and(|redirect| redirect.op.open_flags().is_some())
}
