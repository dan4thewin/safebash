//! DD#127: kernel reads introduce taint; compiler-owned copies do not.

use crate::capture_purity::capture_body_is_pure;
use crate::diagnostic::Diagnostic;
use crate::ir::*;
use crate::ssa::BuiltinCmd;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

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
    pub fn capture(&self, source: NodeSource, producer: &Producer) -> bool {
        self.record(source, self.classify(producer))
    }

    /// An isolated call's text is its forked child's pipe, never a buffer
    /// (DD#139 rule 6).
    pub(crate) fn classify(&self, producer: &Producer) -> AcquisitionKind {
        producer
            .value_command()
            .and_then(|c| self.value_source(c))
            .unwrap_or_else(|| AcquisitionKind::Output {
                buffer_eligible: !producer.is_isolated()
                    && capture_body_is_pure(
                        std::slice::from_ref(producer.statement()),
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
                paths.stdin &= !redirect_reads_new_input(&r.redirects);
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
    ///
    /// A read through a redirect of fd 0 reads what the redirect names: an
    /// explicit open is a new source whatever path it names, `/dev/stdin`
    /// included, since the author chose it (DG 2026-12-16). DD#122's pipe
    /// rule rides on the same walk: each forked stage after the first must
    /// read the pipe into it without such a redirect (SB4079), and a redirect
    /// of fd 0 on the stage itself, a bare `exec`'s, or a `close 0` takes the
    /// pipe's place (SB4078). Those faults are returned beside the sites.
    pub(crate) fn output_sites(
        &self,
        program: &Program,
    ) -> (HashMap<String, BTreeSet<Site>>, Vec<Diagnostic>) {
        let mut census = SiteCensus {
            output: self,
            paths: RefCell::default(),
            calls: CallSummaries::default(),
            reached: HashMap::new(),
            pipes: StagePipes::default(),
        };
        // A call takes from its callee's body what may still be growing, so
        // repeat until none of it changes.
        loop {
            let before = census.calls.clone();
            census.pass(program);
            if census.calls == before {
                let faults = census.pipe_faults();
                return (census.reached, faults);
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
/// The same contexts the taint walk gives stdin and its pipe reader. `fd0`
/// says whether that stdin is a pipe into a stage, which must be read.
#[derive(Clone, Default)]
struct Feed {
    stdin: BTreeSet<String>,
    pipe: Option<BTreeSet<String>>,
    fd0: Fd0,
}

impl Feed {
    fn own() -> Self {
        Self {
            stdin: BTreeSet::from([OWN_INPUT.to_string()]),
            pipe: None,
            fd0: Fd0::Own,
        }
    }

    /// The same stdin, without the pipe.
    fn unpiped(&self) -> Self {
        Self {
            stdin: self.stdin.clone(),
            pipe: None,
            fd0: self.fd0,
        }
    }

    /// Beneath `redirects`: an explicit input open is a new source, and other
    /// redirects keep the stdin. Neither keeps the pipe, as in the taint
    /// walk, and a read of fd 0 reads what a redirect of it names.
    fn beneath(&self, redirects: &[Redirect]) -> Self {
        let stdin = if redirect_reads_new_input(redirects) {
            BTreeSet::new()
        } else {
            self.stdin.clone()
        };
        let fd0 = match fd0_redirect(redirects) {
            Some(redirect) => self.fd0.redirected_at(target_site(redirect)),
            None => self.fd0,
        };
        Self {
            stdin,
            pipe: None,
            fd0,
        }
    }
}

/// When a redirected command's arguments run, relative to its redirects.
#[derive(Clone, Copy)]
enum Evaluation {
    /// First, as DG ruled for every command (DD#86, 2026-11-07): the
    /// arguments, then each target with the redirects before it applied,
    /// then the command beneath them all.
    Statement,
    /// A pipeline stage's, which native lowering still runs beneath the
    /// stage's redirects when no target runs anything
    /// (`notes/tasks/q-stage-capture-redirect-order.md`). Each effect comes
    /// from the order that refuses more: a read there reads through the
    /// redirects, as native has it, and the stdin given reaches a reader
    /// there, as the ruling has it. Once native follows the ruling, a stage's
    /// arguments run as a statement's do.
    Stage,
}

/// Where a statement's fd 0 comes from, for DD#122's rule that the pipe into
/// a forked pipeline stage after the first is read there.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Fd0 {
    /// Nothing a stage must read: the program's own stdin, what a redirect
    /// puts in its place, or what a bare `exec` leaves.
    #[default]
    Other,
    /// The enclosing function's own stdin, whatever each caller supplies.
    Own,
    /// The pipe into the forked pipeline stage at this site.
    Stage(Site),
    /// What the redirect of fd 0 at `at` names, read in place of the pipe
    /// into the stage `over`, or in place of the enclosing function's own
    /// stdin when `None`.
    Redirected { at: Site, over: Option<Site> },
}

impl Fd0 {
    /// Beneath a redirect of fd 0 at `at`. A read there reads the innermost
    /// redirect's target, in place of the same pipe or stdin.
    fn redirected_at(self, at: Site) -> Self {
        match self {
            Self::Stage(stage) => Self::Redirected {
                at,
                over: Some(stage),
            },
            Self::Own => Self::Redirected { at, over: None },
            Self::Redirected { over, .. } => Self::Redirected { at, over },
            Self::Other => Self::Other,
        }
    }
}

/// What takes the place of a pipe into a pipeline stage (DD#122).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Displacer {
    /// A redirect of fd 0 on the stage itself.
    Stage,
    /// A bare `exec`'s redirect of fd 0, which holds for the rest of the
    /// stage.
    Exec,
    /// `close 0`.
    Close,
}

/// A displacement of fd 0, with the calls through which a statement reaches
/// it: none when the statement holds it, and otherwise the statement's callee
/// first and the function whose body holds it last.
#[derive(Clone, PartialEq, Eq)]
struct Displaced {
    by: Displacer,
    chain: Vec<String>,
}

/// A displacement of the pipe into one or more pipeline stages, with each
/// stage's [`Displaced::chain`].
struct Fault {
    by: Displacer,
    stages: BTreeMap<Site, Vec<String>>,
}

impl Fault {
    /// SB4078, at the displacement.
    fn diagnostic(&self, site: Site) -> Diagnostic {
        let (what, why, advice) = match self.by {
            Displacer::Stage => (
                "this redirect takes the place of",
                "nothing beneath this redirect can",
                "drop the redirect, or read the file outside the pipeline",
            ),
            Displacer::Exec => (
                "this redirect takes the place of",
                "an `exec` keeps its redirect for the rest of the stage",
                "put the redirect on the commands that need it instead",
            ),
            Displacer::Close => (
                "this `close 0` closes",
                "the next descriptor opened would take the pipe's place",
                "drop the `close 0`",
            ),
        };
        Diagnostic::error_at(
            site.line,
            site.col,
            "SB4078",
            format!(
                "{what} {} — every pipeline stage after the first must read its pipe \
                 (DD#122), and {why}; {advice}",
                self.target()
            ),
        )
    }

    /// The pipe displaced: the one into the stage holding the displacement,
    /// or the stdin of the function holding it, which is the pipe into each
    /// stage that reaches it. A displacement sits in one body, so every
    /// chain ends at the same function.
    fn target(&self) -> String {
        let Some(holder) = self.stages.values().find_map(|chain| chain.last()) else {
            return "the pipe into its pipeline stage".to_string();
        };
        let stages: Vec<String> = self
            .stages
            .iter()
            .map(|(stage, chain)| via(*stage, chain))
            .collect();
        let noun = if stages.len() == 1 { "stage" } else { "stages" };
        format!(
            "`{holder}`'s stdin, which is the pipe into the pipeline {noun} at {}",
            stages.join(", ")
        )
    }
}

/// What a call takes from its callee's body, by the callee's name. Any of it
/// may still be growing while the census runs.
#[derive(Clone, Default, PartialEq, Eq)]
struct CallSummaries {
    /// The sites a function's own stdin reaches, for each of its calls.
    inputs: HashMap<String, BTreeSet<Site>>,
    /// The functions that read their own stdin.
    reads: BTreeSet<String>,
    /// Where each function's own stdin is displaced.
    displaced: HashMap<String, BTreeMap<Site, Displaced>>,
    /// The redirects each function reads through in place of its own stdin,
    /// each with its [`Displaced::chain`].
    redirected: HashMap<String, BTreeMap<Site, Vec<String>>>,
}

/// One pass's pipes into forked pipeline stages after the first (DD#122):
/// each stage with its name for a message, the stages something reads, the
/// redirects each stage reads through instead, with their chains, and each
/// displacement with the stages whose pipe it takes the place of.
#[derive(Default)]
struct StagePipes {
    stages: BTreeMap<Site, String>,
    read: BTreeSet<Site>,
    redirected: BTreeMap<Site, BTreeMap<Site, Vec<String>>>,
    faults: BTreeMap<Site, Fault>,
}

struct SiteCensus<'a> {
    output: &'a OutputTaint,
    /// Each function's output paths, owned by the function itself whether or
    /// not it is shared, so that `owners` names every function whose own
    /// output arrives. `None` while in progress.
    paths: RefCell<HashMap<String, Option<OutputPaths>>>,
    calls: CallSummaries,
    reached: HashMap<String, BTreeSet<Site>>,
    pipes: StagePipes,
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
                self.calls.inputs.entry(owner.to_string())
            } else {
                self.reached.entry(name.clone())
            };
            sites.or_default().insert(site);
        }
    }

    /// A call runs its callee's readers on the caller's stdin, and reads,
    /// reads through a redirect, or displaces the caller's fd 0 wherever the
    /// callee does its own.
    fn call(&mut self, name: &str, feed: &Feed, owner: &str) {
        let sites: Vec<Site> = self
            .calls
            .inputs
            .get(name)
            .into_iter()
            .flatten()
            .copied()
            .collect();
        for site in sites {
            self.reach(site, &feed.stdin, owner);
        }
        if self.calls.reads.contains(name) {
            self.read(feed.fd0, owner);
        }
        self.call_redirected(name, feed.fd0, owner);
        let displaced = self.calls.displaced.get(name).cloned().unwrap_or_default();
        for (site, displaced) in displaced {
            self.displace(site, feed.fd0, owner, displaced);
        }
    }

    /// A callee's read through its own redirect of fd 0 reads none of the
    /// caller's fd 0 either. It is kept at the callee's redirect, in place
    /// of whatever pipe or stdin the caller's fd 0 is.
    fn call_redirected(&mut self, name: &str, fd0: Fd0, owner: &str) {
        let redirected = self.calls.redirected.get(name).cloned().unwrap_or_default();
        for (site, chain) in redirected {
            if let Fd0::Redirected { at, over } = fd0.redirected_at(site) {
                self.read_instead(at, over, owner, chain);
            }
        }
    }

    /// A read of fd 0 reads the pipe into a stage, or the enclosing
    /// function's own stdin, which each of its callers supplies. Beneath a
    /// redirect it reads what the redirect names instead.
    fn read(&mut self, fd0: Fd0, owner: &str) {
        match fd0 {
            Fd0::Stage(stage) => {
                self.pipes.read.insert(stage);
            }
            Fd0::Own => {
                self.calls.reads.insert(owner.to_string());
            }
            Fd0::Redirected { at, over } => self.read_instead(at, over, owner, Vec::new()),
            Fd0::Other => {}
        }
    }

    /// A read through the redirect at `at` reads none of the pipe into the
    /// stage `over`, or of the enclosing function's own stdin when `None`;
    /// it is kept only to say where the stage's reads went (SB4079). `chain`
    /// is the calls through which the statement reached it.
    fn read_instead(&mut self, at: Site, over: Option<Site>, owner: &str, chain: Vec<String>) {
        match over {
            Some(stage) => {
                let sites = self.pipes.redirected.entry(stage).or_default();
                sites.entry(at).or_insert(chain);
            }
            None => {
                let chain = std::iter::once(owner.to_string()).chain(chain).collect();
                let sites = self.calls.redirected.entry(owner.to_string()).or_default();
                sites.entry(at).or_insert(chain);
            }
        }
    }

    /// A displacement of fd 0 at `site` takes the place of the pipe into a
    /// stage, or of the enclosing function's own stdin. Beneath a redirect it
    /// displaces only what the redirect named, which the redirect's restore
    /// puts back.
    fn displace(&mut self, site: Site, fd0: Fd0, owner: &str, displaced: Displaced) {
        match fd0 {
            Fd0::Stage(stage) => {
                let fault = self.pipes.faults.entry(site).or_insert_with(|| Fault {
                    by: displaced.by,
                    stages: BTreeMap::new(),
                });
                fault.stages.entry(stage).or_insert(displaced.chain);
            }
            Fd0::Own => {
                let chain = std::iter::once(owner.to_string())
                    .chain(displaced.chain)
                    .collect();
                self.calls
                    .displaced
                    .entry(owner.to_string())
                    .or_default()
                    .entry(site)
                    .or_insert(Displaced {
                        by: displaced.by,
                        chain,
                    });
            }
            Fd0::Redirected { .. } | Fd0::Other => {}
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
        self.pipes = StagePipes::default();
        for f in program.function_defs() {
            self.walk(&f.body, &Feed::own(), &f.name);
        }
        for body in program.bodies() {
            self.walk(body, &Feed::default(), OWN_INPUT);
        }
    }

    fn walk_stmt(&mut self, stmt: &Statement, feed: &Feed, owner: &str) {
        self.walk_operands(stmt, feed, owner);
        self.walk_run(stmt, feed, owner);
    }

    /// **Total over `StmtKind` on purpose — do not add a wildcard.** A new
    /// statement shape must say where its input comes from.
    fn walk_run(&mut self, stmt: &Statement, feed: &Feed, owner: &str) {
        match &stmt.kind {
            StmtKind::Function(_)
            | StmtKind::Assignment(_)
            | StmtKind::Declaration(_)
            | StmtKind::ArithTest(_) => {}
            StmtKind::Command(c) => self.walk_command(stmt, c, feed, owner),
            StmtKind::Pipeline(p) if p.commands.len() > 1 => {
                self.walk_pipeline(&p.commands, feed, owner);
            }
            StmtKind::Redirected(r) => {
                self.walk_redirected(r, feed, owner, Evaluation::Statement);
            }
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

    /// What `stmt`'s own expressions run: their captures and arithmetic value
    /// calls (DD#58). A redirected command's targets run after its arguments,
    /// with the redirects before each applied ([`Self::walk_redirected`]).
    fn walk_operands(&mut self, stmt: &Statement, feed: &Feed, owner: &str) {
        if matches!(stmt.kind, StmtKind::Redirected(_)) {
            return;
        }
        let mut calls = Vec::new();
        crate::resolve::walk_arith_value_calls(
            stmt,
            &|name| self.output.value_fns.contains(name),
            &mut |name| calls.push(name.to_string()),
        );
        self.evaluate(own_captures(stmt), calls, feed, owner);
    }

    /// A redirect target's captures and arithmetic value calls.
    fn walk_target(&mut self, target: &Expr, feed: &Feed, owner: &str) {
        let mut calls = Vec::new();
        crate::resolve::walk_expr_arith_value_calls(
            target,
            &|name| self.output.value_fns.contains(name),
            &mut |name| calls.push(name.to_string()),
        );
        self.evaluate(expr_captures(target), calls, feed, owner);
    }

    /// Run captures and value calls on `feed`. A tainted capture is a site
    /// its producer's output reaches. The producer runs on this stdin,
    /// without the pipe.
    fn evaluate(
        &mut self,
        captures: Vec<(Site, &Producer)>,
        calls: Vec<String>,
        feed: &Feed,
        owner: &str,
    ) {
        for (site, producer) in captures {
            let stmt = producer.statement();
            if self.output.classify(producer).introduces_taint() {
                let from = self.arrivals(stmt, &feed.stdin);
                self.reach(site, &from, owner);
            }
            self.walk_stmt(stmt, &feed.unpiped(), owner);
        }
        for name in calls {
            self.call(&name, feed, owner);
        }
    }

    /// A reader takes its variable from the pipe bound to it, if any, and
    /// otherwise from its stdin.
    fn walk_command(&mut self, stmt: &Statement, c: &Command, feed: &Feed, owner: &str) {
        if crate::validate::input_read_target(c).is_some() {
            let from = feed.pipe.as_ref().unwrap_or(&feed.stdin).clone();
            self.reach(Site::new(stmt.span, stmt.source), &from, owner);
        }
        match self.callee(c) {
            Some(name) => self.call(name, feed, owner),
            None => self.walk_fd0_use(stmt, c, feed, owner),
        }
    }

    /// What a command that calls no function does with fd 0: read it, close
    /// it, or neither.
    fn walk_fd0_use(&mut self, stmt: &Statement, c: &Command, feed: &Feed, owner: &str) {
        if reads_stdin(c, feed) {
            self.read(feed.fd0, owner);
        } else if closes_stdin(c) {
            let displaced = Displaced {
                by: Displacer::Close,
                chain: Vec::new(),
            };
            self.displace(
                Site::new(stmt.span, stmt.source),
                feed.fd0,
                owner,
                displaced,
            );
        }
    }

    /// A redirected command runs its arguments, then each target with the
    /// redirects before it applied, then itself beneath them all, so a read
    /// of fd 0 there reads what a redirect of it names rather than the stdin
    /// given. A bare `exec`'s redirect holds for the rest of the shell, taking
    /// that stdin's place.
    fn walk_redirected(&mut self, r: &Redirected, feed: &Feed, owner: &str, order: Evaluation) {
        match order {
            Evaluation::Statement => self.walk_operands(&r.body, feed, owner),
            Evaluation::Stage => {
                let arguments = Feed {
                    stdin: feed.stdin.clone(),
                    ..feed.beneath(&r.redirects)
                };
                self.walk_operands(&r.body, &arguments, owner);
            }
        }
        for (index, redirect) in r.redirects.iter().enumerate() {
            let before = feed.beneath(&r.redirects[..index]);
            self.walk_target(&redirect.target, &before, owner);
        }
        if let Some(redirect) = fd0_redirect(&r.redirects).filter(|_| is_bare_exec(&r.body)) {
            let displaced = Displaced {
                by: Displacer::Exec,
                chain: Vec::new(),
            };
            self.displace(target_site(redirect), feed.fd0, owner, displaced);
        }
        self.walk_run(&r.body, &feed.beneath(&r.redirects), owner);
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
            let stage_feed = self.stage_feed(stages, index, feed, upstream, owner);
            self.walk_stage(stage, &stage_feed, owner);
            upstream = self.arrivals(stage, &stage_feed.stdin);
        }
    }

    /// A stage beneath its `-` or `!` mark. Its redirect is the one stage
    /// lowering applies ([`Evaluation::Stage`]).
    fn walk_stage(&mut self, stage: &Statement, feed: &Feed, owner: &str) {
        if let StmtKind::Redirected(r) = &stage.stage_marks().0.kind {
            return self.walk_redirected(r, feed, owner, Evaluation::Stage);
        }
        self.walk_stmt(stage, feed, owner);
    }

    /// A forked stage after the first has the pipe into it as fd 0; the
    /// first has the enclosing one. A final stage running in the parent keeps
    /// the enclosing stdin, and its readers take the pipe.
    fn stage_feed(
        &mut self,
        stages: &[Statement],
        index: usize,
        feed: &Feed,
        upstream: BTreeSet<String>,
        owner: &str,
    ) -> Feed {
        if stage_runs_in_parent(stages, index) {
            return Feed {
                stdin: feed.stdin.clone(),
                pipe: Some(upstream),
                fd0: feed.fd0,
            };
        }
        let fd0 = if index == 0 {
            feed.fd0
        } else {
            self.pipe_fed(&stages[index], owner)
        };
        Feed {
            stdin: upstream,
            pipe: None,
            fd0,
        }
    }

    /// The pipe into a forked stage after the first, which something in the
    /// stage must read (SB4079). A redirect of fd 0 on the stage itself
    /// takes its place for the whole stage (SB4078). This runs before the
    /// stage's walk, so that fault is the one a bare `exec` stage reports.
    fn pipe_fed(&mut self, stage: &Statement, owner: &str) -> Fd0 {
        let (body, redirects) = stage.stage_body_and_redirects();
        let site = Site::new(body.span, body.source);
        self.pipes.stages.insert(site, stage_label(body));
        if let Some(redirect) = fd0_redirect(redirects) {
            let at = target_site(redirect);
            let displaced = Displaced {
                by: Displacer::Stage,
                chain: Vec::new(),
            };
            self.displace(at, Fd0::Stage(site), owner, displaced);
        }
        Fd0::Stage(site)
    }

    /// SB4078 for each displacement of a pipe into a stage, then SB4079 for
    /// each stage that nothing reads and nothing displaces (DD#122).
    fn pipe_faults(&self) -> Vec<Diagnostic> {
        let displaced: BTreeSet<Site> = self
            .pipes
            .faults
            .values()
            .flat_map(|fault| fault.stages.keys().copied())
            .collect();
        let mut faults: Vec<Diagnostic> = self
            .pipes
            .faults
            .iter()
            .map(|(site, fault)| fault.diagnostic(*site))
            .collect();
        let unread =
            self.pipes.stages.iter().filter(|(stage, _)| {
                !self.pipes.read.contains(stage) && !displaced.contains(stage)
            });
        for (stage, label) in unread {
            faults.push(unread_stage(
                *stage,
                label,
                self.pipes.redirected.get(stage),
            ));
        }
        faults
    }
}

/// The captures in `stmt`'s own expressions, not in its child statements.
fn own_captures(stmt: &Statement) -> Vec<(Site, &Producer)> {
    let mut captures = Vec::new();
    crate::ir::walk_own_exprs(stmt, &mut |e| push_capture(e, &mut captures));
    captures
}

/// The captures in one expression.
fn expr_captures(expr: &Expr) -> Vec<(Site, &Producer)> {
    let mut captures = Vec::new();
    crate::ir::walk_expr_tree(expr, &mut |e| push_capture(e, &mut captures));
    captures
}

/// An isolated call's child runs on this stdin as an in-place producer does,
/// and as a background job does, so the census walks it the same way.
fn push_capture<'a>(e: &'a Expr, captures: &mut Vec<(Site, &'a Producer)>) {
    if let ExprKind::CommandSubstitution(capture) = &e.kind {
        captures.push((Site::new(e.span, e.source), capture.producer()));
    }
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
pub(crate) fn redirect_reads_new_input(redirects: &[Redirect]) -> bool {
    redirects
        .iter()
        .rev()
        .find(|redirect| redirect.resolved_fd() == 0)
        .is_some_and(|redirect| redirect.op.open_flags().is_some())
}

/// The first redirect that moves fd 0, which takes the place of the stdin
/// the redirected command is given, whatever it opens or duplicates.
fn fd0_redirect<'r>(redirects: impl IntoIterator<Item = &'r Redirect>) -> Option<&'r Redirect> {
    redirects
        .into_iter()
        .find(|redirect| redirect.resolved_fd() == 0 && !keeps_fd0(redirect))
}

/// Where a redirect stands in the source: its target's position.
fn target_site(redirect: &Redirect) -> Site {
    Site::new(redirect.target.span, redirect.target.source)
}

/// A redirect of fd 0 onto itself (`<&0`, `0>&0`), which moves nothing.
///
/// **Total over `RedirectOp` on purpose — do not add a wildcard.**
fn keeps_fd0(redirect: &Redirect) -> bool {
    match redirect.op {
        RedirectOp::DupInput | RedirectOp::DupOutput => validated_fd_number(&redirect.target) == 0,
        RedirectOp::Write | RedirectOp::Append | RedirectOp::Read | RedirectOp::ReadWrite => false,
    }
}

/// A bare `exec`, whose redirects hold for the rest of its shell.
fn is_bare_exec(body: &Statement) -> bool {
    let StmtKind::Command(c) = &body.kind else {
        return false;
    };
    let ExprKind::Literal(name) = &c.name.kind else {
        return false;
    };
    BuiltinCmd::from_name(name) == BuiltinCmd::Exec && c.args.is_empty()
}

/// Whether a command that calls no function may read fd 0. An external
/// inherits it, so it may; a reader bound to a pipe reads that instead, and
/// a value split reads nothing.
fn reads_stdin(c: &Command, feed: &Feed) -> bool {
    let ExprKind::Literal(name) = &c.name.kind else {
        return true;
    };
    match BuiltinCmd::from_name(name) {
        BuiltinCmd::Read | BuiltinCmd::Mapfile => feed.pipe.is_none() && !c.is_value_split(),
        BuiltinCmd::Exec => !c.args.is_empty(),
        _ => !crate::resolve::is_intrinsic(name),
    }
}

/// `close 0`, which leaves fd 0 to the next descriptor opened.
fn closes_stdin(c: &Command) -> bool {
    matches!(&c.name.kind, ExprKind::Literal(name) if name == "close")
        && c.args.first().map(validated_fd_number) == Some(0)
}

/// A stage's name in a message: its command's, as written.
fn stage_label(body: &Statement) -> String {
    if let StmtKind::Command(c) = &body.kind {
        if let ExprKind::Literal(name) = &c.name.kind {
            return format!("`{}`", c.source_name.as_deref().unwrap_or(name));
        }
    }
    "this stage".to_string()
}

/// SB4079, at a stage nothing reads the pipe into, naming the redirects its
/// reads went through instead, if any.
fn unread_stage(
    stage: Site,
    label: &str,
    redirected: Option<&BTreeMap<Site, Vec<String>>>,
) -> Diagnostic {
    let sites: Vec<String> = redirected
        .into_iter()
        .flatten()
        .map(|(site, chain)| via(*site, chain))
        .collect();
    let (reads, advice) = match sites.len() {
        0 => ("never reads its stdin".to_string(), ""),
        1 => (
            format!("reads its stdin only through a redirect, at {}", sites[0]),
            "drop the redirect to read the pipe, or ",
        ),
        _ => (
            format!(
                "reads its stdin only through redirects, at {}",
                sites.join(", ")
            ),
            "drop a redirect to read the pipe, or ",
        ),
    };
    Diagnostic::error_at(
        stage.line,
        stage.col,
        "SB4079",
        format!(
            "{label} {reads}, so nothing reads the pipe into it — every pipeline stage after \
             the first must read its pipe (DD#122); {advice}run {label} as a statement of its \
             own"
        ),
    )
}

/// A position, with the calls through which a stage reaches it when there is
/// more than one.
fn via(site: Site, chain: &[String]) -> String {
    if chain.len() < 2 {
        return site.to_string();
    }
    let calls: Vec<String> = chain.iter().map(|name| format!("`{name}`")).collect();
    format!("{site} ({})", calls.join(" → "))
}
