use super::{ensure, source_id, unique, Checked};
use crate::tree::{id, AnyNode};
use crate::wire::ast::{ExprKind, Scalar, Source, Stmt, StmtKind};
use crate::wire::facts::*;
use std::collections::{BTreeMap, BTreeSet};

impl<'a> Checked<'a> {
    fn validate_stage_redirect(
        &self,
        node: u64,
        source: &Source,
        target_count: usize,
    ) -> Result<(), String> {
        self.tree.source(source)?;
        ensure(
            source_id(source)? == node,
            "stage redirect source disagrees",
        )?;
        let AnyNode::Stmt(stmt) = self.tree.get(node)? else {
            return Err("stage redirect source is not a statement".into());
        };
        let StmtKind::Redirected { redirects, .. } = &stmt.kind else {
            return Err("stage redirect source is not redirected".into());
        };
        ensure(
            target_count == redirects.len() && !redirects.is_empty(),
            "stage redirect target count disagrees",
        )
    }

    pub(super) fn validate_stage_redirects(&self) -> Result<(), String> {
        for (&node, plan) in &self.stage_redirects {
            self.validate_stage_redirect(node, &plan.source, plan.parent_targets.len())?;
            ensure(
                plan.timing != StageRedirectTiming::AfterArguments
                    || !plan.parent_targets.iter().any(|parent| *parent),
                "after-argument stage redirect has a parent target",
            )?;
        }
        Ok(())
    }

    pub(super) fn validate_exec_targets(&self) -> Result<(), String> {
        for (&node, target) in &self.exec_targets {
            self.tree.source(&target.source)?;
            ensure(
                source_id(&target.source)? == node,
                "exec target source disagrees",
            )?;
            let AnyNode::Stmt(stmt) = self.tree.get(node)? else {
                return Err("exec target source is not a statement".into());
            };
            let StmtKind::Command { args, .. } = &stmt.kind else {
                return Err("exec target source is not a command".into());
            };
            ensure(
                matches!(
                    self.operation(node)?.target,
                    CommandTarget::Builtin {
                        builtin: Builtin::Exec
                    }
                ) && args
                    .first()
                    .is_some_and(|arg| matches!(arg.kind, ExprKind::Literal { .. })),
                "exec target source is not replacing exec",
            )?;
            ensure(
                !target.path.is_empty() && !target.path.contains('\0'),
                "invalid retained exec target",
            )?;
        }
        Ok(())
    }

    pub(super) fn validate_lowering(&mut self) -> Result<(), String> {
        let lowering = &self.document.facts.native_lowering;
        let origins = unique(
            lowering.origins.iter().map(|origin| (origin.id, origin)),
            "lowering origin",
        )?;
        for origin in origins.values() {
            if let Some(source) = &origin.source {
                self.tree.source(source)?;
                if let (Some(node), Some(context)) = (source.node, origin.result_context) {
                    self.contexts.entry(node).or_default().insert(context);
                }
            }
            let mut seen = BTreeSet::new();
            let mut parent = origin.parent;
            while let Some(id) = parent {
                ensure(
                    id != origin.id && seen.insert(id),
                    "cyclic lowering origins",
                )?;
                parent = lowering_origin(&origins, id)?.parent;
            }
            if let Some(body) = &origin.body {
                self.tree.source(&body.source)?;
                ensure(
                    matches!(self.tree.get(source_id(&body.source)?)?, AnyNode::Body(_)),
                    "lowering body origin is not a body",
                )?;
            }
        }
        let mut initializations = BTreeSet::new();
        for initialization in &lowering.private_initializations {
            let origin = lowering_origin(&origins, initialization.body_origin)?;
            let body = origin
                .body
                .as_ref()
                .ok_or_else(|| "private initialization has no body origin".to_owned())?;
            let node = source_id(&body.source)?;
            let binding = self.binding(&initialization.target.name)?;
            ensure(
                binding.owner == self.node_scope(node)?.id,
                "private initialization belongs to another lexical owner",
            )?;
            ensure(
                binding.owner != self.global_scope,
                "private initialization resets a global",
            )?;
            self.checked_var(&initialization.target)?;
            ensure(
                initializations.insert((
                    &initialization.target.name,
                    initialization.target.version,
                    origin.id,
                )),
                "duplicate private initialization",
            )?;
            self.entries
                .entry(node)
                .or_default()
                .insert(&initialization.target.name);
        }
        for scope in self.scopes.values() {
            let body = match &scope.owner {
                ScopeKind::Function { name } => {
                    let StmtKind::Function { body, .. } = &self.definitions[name.as_str()].kind
                    else {
                        unreachable!()
                    };
                    Some(body)
                }
                ScopeKind::Capture { .. } => {
                    let carrier = scope
                        .node
                        .ok_or_else(|| "capture carrier missing".to_owned())?;
                    let AnyNode::Expr(expr) = self.tree.get(carrier)? else {
                        unreachable!()
                    };
                    let ExprKind::CommandSubstitution { body } = &expr.kind else {
                        unreachable!()
                    };
                    Some(body)
                }
                ScopeKind::Global {} | ScopeKind::Predicate { .. } => None,
            };
            if let Some(body) = body {
                for binding in self
                    .bindings
                    .values()
                    .filter(|binding| binding.owner == scope.id)
                {
                    ensure(
                        self.entries
                            .get(&id(body)?)
                            .is_some_and(|entry| entry.contains(binding.id.as_str())),
                        "missing actual private-entry initialization",
                    )?;
                }
            }
        }
        for construction in &lowering.scratch_constructions {
            lowering_origin(&origins, construction.origin)?;
            unique(
                construction.bindings.iter().map(|name| (name, ())),
                "scratch construction binding",
            )?;
            for binding in &construction.bindings {
                self.binding(binding)?;
            }
        }
        let handlers = unique(
            lowering
                .handler_inputs
                .iter()
                .map(|handler| (handler.handler, handler)),
            "handler input",
        )?;
        ensure(
            handlers.contains_key(&Handler::Exit) == self.document.program.exit.is_some(),
            "EXIT input presence disagrees with handler presence",
        )?;
        ensure(
            handlers.contains_key(&Handler::Err) == self.document.program.err.is_some(),
            "ERR input presence disagrees with handler presence",
        )?;
        for handler in handlers.values() {
            unique(
                handler.inputs.iter().map(|input| (&input.binding, ())),
                "handler binding",
            )?;
            for input in &handler.inputs {
                ensure(
                    self.binding(&input.binding)?.owner == self.global_scope,
                    "handler input is not global",
                )?;
                self.checked_var(&input.value)?;
            }
        }
        let mut positions = BTreeSet::new();
        for observation in &lowering.observations {
            ensure(
                positions.insert((observation.block, observation.instruction)),
                "duplicate lowering observation position",
            )?;
            if let Some(origin) = observation.origin {
                lowering_origin(&origins, origin)?;
            }
            self.validate_observation(&observation.fact, &origins)?;
        }
        self.index_reader_pipelines(&origins)?;
        unique(
            lowering.exiting_signals.iter().map(|signal| (signal, ())),
            "exiting signal",
        )?;
        ensure(
            lowering.exiting_signals.iter().all(|signal| *signal > 0),
            "invalid exiting signal",
        )?;
        Ok(())
    }

    fn index_reader_pipelines(
        &mut self,
        origins: &BTreeMap<u64, &'a LoweringOrigin>,
    ) -> Result<(), String> {
        let mut sites = BTreeMap::new();
        for observation in &self.document.facts.native_lowering.observations {
            let ObservationKind::Pipeline {
                capture: PipelineCapture::Reader { site },
                ..
            } = &observation.fact
            else {
                continue;
            };
            let origin =
                lowering_origin(origins, observation.origin.ok_or("reader has no origin")?)?;
            let source = origin.source.as_ref().ok_or("reader has no source")?;
            let node = source_id(source)?;
            ensure(
                matches!(
                    self.tree.get(node)?,
                    AnyNode::Stmt(Stmt {
                        kind: StmtKind::Pipeline { .. },
                        ..
                    })
                ),
                "reader origin is not a source pipeline",
            )?;
            ensure(sites.insert(*site, node).is_none(), "duplicate reader site")?;
        }
        let mut completed = BTreeSet::new();
        for observation in &self.document.facts.native_lowering.observations {
            if let ObservationKind::PipelineFinish {
                site,
                verdict_joins,
                preserve_status: false,
                ..
            } = &observation.fact
            {
                // Discarded loop probes can retain completions without their launch.
                let Some(node) = sites.get(site) else {
                    continue;
                };
                completed.insert(*site);
                if let Some(previous) = self.reader_pipelines.insert(*node, *verdict_joins) {
                    ensure(
                        previous == *verdict_joins,
                        "conflicting reader verdict joins",
                    )?;
                }
            }
        }
        ensure(
            sites.keys().all(|site| completed.contains(site)),
            "reader has no completion",
        )
    }

    fn checked_var(&self, value: &VarRef) -> Result<(), String> {
        ensure(!value.name.is_empty(), "empty lowered variable name")?;
        if self.types.contains_key(value.name.as_str()) {
            let storage = self.binding_type(&value.name)?.storage();
            let expected = if storage == Storage::Int {
                Scalar::Int
            } else {
                Scalar::String
            };
            ensure(
                value.r#type == expected,
                "lowered storage/checked type disagreement",
            )?;
        }
        Ok(())
    }

    fn capture_source(
        &self,
        source: &CaptureSource,
        origins: &BTreeMap<u64, &'a LoweringOrigin>,
    ) -> Result<(), String> {
        if let Some(source) = &source.source {
            self.tree.source(source)?;
        }
        if let Some(origin) = source.origin {
            lowering_origin(origins, origin)?;
        }
        Ok(())
    }

    fn validate_observation(
        &self,
        fact: &ObservationKind,
        origins: &BTreeMap<u64, &'a LoweringOrigin>,
    ) -> Result<(), String> {
        match fact {
            ObservationKind::Command { .. }
            | ObservationKind::PipelineFinish { .. }
            | ObservationKind::RedirectPush { .. }
            | ObservationKind::AttemptEnd { .. }
            | ObservationKind::CheckedCompletion { .. }
            | ObservationKind::Fork {}
            | ObservationKind::ChildExit {} => {}
            ObservationKind::CaptureStart { source, .. } => self.capture_source(source, origins)?,
            ObservationKind::CaptureEnd { target, .. }
            | ObservationKind::SplitValue { target }
            | ObservationKind::ArgvFill { target, .. }
            | ObservationKind::GlobFill { target, .. }
            | ObservationKind::LifetimeStart { target, .. } => self.checked_var(target)?,
            ObservationKind::Pipeline { capture, .. } => match capture {
                PipelineCapture::None {} | PipelineCapture::Reader { .. } => {}
                PipelineCapture::Value { target, source, .. } => {
                    self.checked_var(target)?;
                    self.capture_source(source, origins)?;
                }
            },
            ObservationKind::RedirectPop { fds, .. } => {
                ensure(
                    fds.iter().all(|fd| *fd >= 0),
                    "negative restored descriptor",
                )?;
                unique(fds.iter().map(|fd| (fd, ())), "restored descriptor")?;
            }
            ObservationKind::ReadLine { target, fd }
            | ObservationKind::ReadArray { target, fd } => {
                self.checked_var(target)?;
                // Negative native handles encode a u32 reader site as -1 - site.
                ensure(
                    (-1 - i64::from(u32::MAX)..=i64::from(i32::MAX)).contains(fd),
                    "invalid reader descriptor",
                )?;
            }
            ObservationKind::KeysFill { source, target }
            | ObservationKind::SliceFill { source, target }
            | ObservationKind::Attest { source, target }
            | ObservationKind::AttestRetag { source, target } => {
                self.checked_var(source)?;
                self.checked_var(target)?;
            }
            ObservationKind::MatchInto { target, .. } => {
                ensure(!target.is_empty(), "empty match target")?;
            }
            ObservationKind::MapFromArray {
                source,
                target,
                mode,
                ..
            } => {
                self.checked_var(source)?;
                self.checked_var(target)?;
                ensure((0..=2).contains(mode), "unknown map construction mode")?;
            }
            ObservationKind::CollectionPublish {
                source,
                target,
                append_to,
            } => {
                self.checked_var(source)?;
                self.checked_var(target)?;
                if let Some(append_to) = append_to {
                    self.checked_var(append_to)?;
                }
            }
            ObservationKind::AttestAll {
                source, binders, ..
            } => {
                self.checked_var(source)?;
                for binder in binders {
                    self.checked_var(binder)?;
                }
            }
            ObservationKind::AttemptStart { inputs } => {
                for input in inputs {
                    self.checked_var(input)?;
                }
            }
            ObservationKind::RecoverGlobal { target, sources } => {
                self.checked_var(target)?;
                for source in sources {
                    self.checked_var(source)?;
                }
            }
        }
        Ok(())
    }
}

fn lowering_origin<'a>(
    origins: &BTreeMap<u64, &'a LoweringOrigin>,
    id: u64,
) -> Result<&'a LoweringOrigin, String> {
    origins
        .get(&id)
        .copied()
        .ok_or_else(|| format!("dangling lowering origin {id}"))
}
