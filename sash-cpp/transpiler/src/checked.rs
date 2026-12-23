use crate::tree::{id, AnyNode, Tree};
use crate::wire::ast::*;
use crate::wire::facts::*;
use crate::wire::{Document, NodeFact};
use std::collections::{BTreeMap, BTreeSet};

mod lowering;
mod references;

/// DD#139 rule 6's `$(exec f)` writes its producer as `exec f ARGS` while the
/// operation fact at that command names the called function, so the refusal
/// must precede operation validation rather than wait for emitter admission.
fn refuse_isolated_captures(tree: &Tree, captures: &[u64]) -> Result<(), String> {
    let mut first = None;
    for node in captures {
        match tree.get(*node)? {
            AnyNode::Expr(expr) if matches!(expr.kind, ExprKind::CommandSubstitution { .. }) => {
                first.get_or_insert(expr);
            }
            _ => {
                return Err(format!(
                    "isolated capture {node} is not a command substitution"
                ))
            }
        }
    }
    match first {
        Some(expr) => Err(crate::tree::locate(
            expr,
            "unsupported: isolated capture $(exec f)".to_owned(),
        )),
        None => Ok(()),
    }
}

/// DD#141's named parameters take leading actuals outside `args`. The consumer
/// validates neither their bindings nor the scalar signature's `parameters`,
/// and it would emit those actuals into `args`; refuse before fact validation.
fn refuse_named_parameters(tree: &Tree) -> Result<(), String> {
    let first = tree.nodes.values().find_map(|node| match node {
        AnyNode::Param(param) => Some(*param),
        _ => None,
    });
    match first {
        Some(param) => Err(crate::tree::locate(
            param,
            "unsupported: named function parameters".to_owned(),
        )),
        None => Ok(()),
    }
}

/// Trial DD#138's `NB` notes write only to the native `--trace` runtime's
/// sink, which C++ does not have. Refuse a note rather than drop it.
fn refuse_trace_notes(tree: &Tree, operations: &[Operation]) -> Result<(), String> {
    let nb = CommandTarget::Builtin {
        builtin: Builtin::Nb,
    };
    let Some(note) = operations.iter().find(|op| op.target == nb) else {
        return Ok(());
    };
    let node = note.source.node.ok_or("trace note without a source node")?;
    match tree.get(node)? {
        AnyNode::Stmt(stmt) if matches!(stmt.kind, StmtKind::Command { .. }) => Err(
            crate::tree::locate(stmt, "unsupported: NB trace notes".to_owned()),
        ),
        _ => Err(format!("trace note {node} is not a command")),
    }
}

pub(crate) fn stage_parts(command: &Stmt) -> (&Stmt, &'static str) {
    match &command.kind {
        StmtKind::Suppressed { statement } => (statement, "Discard"),
        StmtKind::Negated { statement } => (statement, "Negate"),
        _ => (command, "None"),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ValueType {
    pub scalar: Scalar,
    pub collection: Option<CollectionKind>,
}

impl ValueType {
    pub const STRING: Self = Self {
        scalar: Scalar::String,
        collection: None,
    };
    pub const INT: Self = Self {
        scalar: Scalar::Int,
        collection: None,
    };

    pub fn from_collection(value: &CollectionType) -> Self {
        Self {
            scalar: value.element,
            collection: Some(value.kind),
        }
    }

    pub fn storage(self) -> Storage {
        match (self.collection, self.scalar) {
            (Some(_), _) => Storage::Table,
            (None, Scalar::Int) => Storage::Int,
            (None, Scalar::String) => Storage::String,
        }
    }
}

pub(crate) struct Checked<'a> {
    pub document: &'a Document,
    pub tree: Tree<'a>,
    pub scopes: BTreeMap<u64, &'a Scope>,
    pub bindings: BTreeMap<&'a str, &'a Binding>,
    pub types: BTreeMap<&'a str, &'a BindingType>,
    pub node_scopes: BTreeMap<u64, &'a u64>,
    pub references: BTreeMap<u64, &'a BindingUse>,
    pub functions: BTreeMap<&'a str, &'a Function>,
    pub definitions: BTreeMap<&'a str, &'a Stmt>,
    pub operations: BTreeMap<u64, &'a Operation>,
    pub calls: BTreeMap<u64, &'a CollectionCall>,
    pub scalar_words: BTreeMap<u64, &'a Option<Scalar>>,
    pub arithmetic_inputs: BTreeMap<u64, &'a Option<Scalar>>,
    pub assignments: BTreeMap<u64, &'a AssignmentValue>,
    pub integers: BTreeMap<u64, &'a IntegerOperand>,
    pub defaults: BTreeMap<u64, &'a i64>,
    pub for_bindings: BTreeMap<u64, &'a Scalar>,
    pub stage_redirects: BTreeMap<u64, &'a StageRedirects>,
    pub exec_targets: BTreeMap<u64, &'a ExecTarget>,
    pub acquisitions: BTreeMap<u64, &'a Acquisition>,
    pub transfers: BTreeMap<u64, &'a LoopTransfer>,
    pub contexts: BTreeMap<u64, BTreeSet<ResultContext>>,
    pub reader_inputs: BTreeMap<u64, (ReaderInput, &'a BindingRef)>,
    pub global_scope: u64,
}

impl<'a> Checked<'a> {
    pub fn new(document: &'a Document) -> Result<Self, String> {
        let facts = &document.facts;
        let tree = Tree::new(&document.program)?;
        refuse_isolated_captures(&tree, &facts.isolated_captures)?;
        refuse_named_parameters(&tree)?;
        refuse_trace_notes(&tree, &facts.operations)?;
        let scopes = unique(facts.scopes.iter().map(|scope| (scope.id, scope)), "scope")?;
        let globals: Vec<_> = facts
            .scopes
            .iter()
            .filter(|scope| matches!(scope.owner, ScopeKind::Global {}))
            .collect();
        let [global] = globals.as_slice() else {
            return Err("expected exactly one global scope".into());
        };
        let mut definitions = BTreeMap::new();
        for node in tree.nodes.values() {
            if let AnyNode::Stmt(stmt) = node {
                if let StmtKind::Function { name, .. } = &stmt.kind {
                    if definitions.insert(name.as_str(), *stmt).is_some() {
                        return Err(format!("duplicate function definition {name:?}"));
                    }
                }
            }
        }
        let checked = Self {
            document,
            scopes,
            global_scope: global.id,
            bindings: unique(facts.bindings.iter().map(|b| (b.id.as_str(), b)), "binding")?,
            types: unique(
                facts.types.bindings.iter().map(|b| (b.binding.as_str(), b)),
                "binding type",
            )?,
            node_scopes: rows(&facts.node_scopes, &tree, "node scope")?,
            references: rows(&facts.references, &tree, "binding reference")?,
            functions: unique(
                facts.functions.iter().map(|f| (f.name.as_str(), f)),
                "function",
            )?,
            definitions,
            operations: unique(
                facts
                    .operations
                    .iter()
                    .map(|op| source_id(&op.source).map(|id| (id, op)))
                    .collect::<Result<Vec<_>, _>>()?,
                "operation",
            )?,
            calls: unique(
                facts
                    .collection_calls
                    .iter()
                    .map(|call| source_id(&call.source).map(|id| (id, call)))
                    .collect::<Result<Vec<_>, _>>()?,
                "collection call",
            )?,
            scalar_words: rows(&facts.types.scalar_words, &tree, "scalar word type")?,
            arithmetic_inputs: rows(
                &facts.types.arithmetic_inputs,
                &tree,
                "arithmetic input type",
            )?,
            assignments: rows(
                &facts.types.assignment_values,
                &tree,
                "assignment interpretation",
            )?,
            integers: rows(&facts.types.integer_operands, &tree, "integer operand")?,
            defaults: rows(&facts.types.checked_defaults, &tree, "checked default")?,
            for_bindings: rows(&facts.types.for_bindings, &tree, "for binding")?,
            stage_redirects: rows(
                &facts.native_lowering.stage_redirects,
                &tree,
                "stage redirects",
            )?,
            exec_targets: rows(&facts.native_lowering.exec_targets, &tree, "exec target")?,
            acquisitions: rows(&facts.acquisitions, &tree, "acquisition")?,
            transfers: rows(&facts.loop_transfers, &tree, "loop transfer")?,
            tree,
            contexts: BTreeMap::new(),
            reader_inputs: BTreeMap::new(),
        };
        checked.validate()
    }

    fn validate(mut self) -> Result<Self, String> {
        self.validate_scopes()?;
        self.validate_bindings()?;
        self.validate_functions()?;
        self.validate_operations()?;
        self.validate_types()?;
        self.validate_inputs()?;
        self.validate_capture_results()?;
        self.validate_transfers()?;
        self.validate_lowering()?;
        self.validate_stage_redirects()?;
        self.validate_exec_targets()?;
        self.validate_descriptors()?;
        Ok(self)
    }

    pub fn node_scope(&self, node: u64) -> Result<&'a Scope, String> {
        let scope = self
            .node_scopes
            .get(&node)
            .ok_or_else(|| format!("missing scope for source node {node}"))?;
        self.scope(**scope)
    }

    pub fn scope(&self, scope: u64) -> Result<&'a Scope, String> {
        self.scopes
            .get(&scope)
            .copied()
            .ok_or_else(|| format!("dangling scope {scope}"))
    }

    pub fn binding(&self, name: &str) -> Result<&'a Binding, String> {
        self.bindings
            .get(name)
            .copied()
            .ok_or_else(|| format!("dangling binding {name:?}"))
    }

    pub fn binding_type(&self, name: &str) -> Result<ValueType, String> {
        let value = self
            .types
            .get(name)
            .ok_or_else(|| format!("missing checked type for binding {name:?}"))?;
        Ok(ValueType {
            scalar: value.scalar_or_element,
            collection: value.collection,
        })
    }

    pub fn reference(&self, node: u64) -> Result<&'a BindingUse, String> {
        self.references
            .get(&node)
            .copied()
            .ok_or_else(|| format!("missing binding reference at node {node}"))
    }

    pub fn function(&self, name: &str) -> Result<&'a Function, String> {
        self.functions
            .get(name)
            .copied()
            .ok_or_else(|| format!("missing checked function signature for {name:?}"))
    }

    pub fn signature(&self, name: &str) -> Result<&'a CollectionSignature, String> {
        self.function(name)?
            .collections
            .as_ref()
            .ok_or_else(|| format!("unsupported: unknown collection signature for {name:?}"))
    }

    pub fn reference_type(&self, reference: &BindingRef) -> Result<ValueType, String> {
        match reference {
            BindingRef::Ordinary { binding } => self.binding_type(binding),
            BindingRef::Arguments { .. } => Ok(ValueType {
                scalar: Scalar::String,
                collection: Some(CollectionKind::Array),
            }),
            BindingRef::Slot { owner, index } => {
                let ScopeKind::Function { name } = &self.scope(*owner)?.owner else {
                    return Err(format!("slot owner {owner} is not a function"));
                };
                let signature = self.signature(name)?;
                let value = signature
                    .slots
                    .get(*index)
                    .and_then(Option::as_ref)
                    .ok_or_else(|| format!("unsupported: unknown slot {index} type in {name:?}"))?;
                Ok(ValueType::from_collection(value))
            }
        }
    }

    pub fn operation(&self, node: u64) -> Result<&'a Operation, String> {
        self.operations
            .get(&node)
            .copied()
            .ok_or_else(|| format!("missing resolved operation at node {node}"))
    }

    pub fn scalar(&self, expr: &Expr) -> Result<Scalar, String> {
        match self.scalar_words.get(&id(expr)?) {
            Some(Some(scalar)) => Ok(*scalar),
            Some(None) => Err(format!(
                "unsupported: unknown scalar type at node {:?}",
                expr.id
            )),
            None => Err(format!("missing scalar type at node {:?}", expr.id)),
        }
    }

    pub fn capture_kind(&self, expr: &Expr) -> Result<CaptureKind, String> {
        let acquisition = self
            .acquisitions
            .get(&id(expr)?)
            .ok_or("missing checked capture acquisition")?;
        match acquisition.classification {
            AcquisitionKind::Value { .. } => Ok(CaptureKind::Value {
                r#type: self.scalar(expr)?,
            }),
            AcquisitionKind::Output { .. } => {
                ensure(
                    self.scalar(expr)? == Scalar::String,
                    "stdout capture is not string typed",
                )?;
                Ok(CaptureKind::Stdout {})
            }
            AcquisitionKind::FileRead {} | AcquisitionKind::Unresolved {} => {
                Err("capture acquisition is not a value or output".into())
            }
        }
    }

    pub fn reader_pipeline(&self, commands: &[Stmt]) -> Result<Option<bool>, String> {
        let (last, mark) = stage_parts(commands.last().ok_or("empty pipeline")?);
        match &last.kind {
            StmtKind::While { .. } => Ok(Some(false)),
            StmtKind::Command { .. } => Ok(matches!(
                self.operation(id(last)?)?.target,
                CommandTarget::Builtin {
                    builtin: Builtin::Read
                }
            )
            .then_some(mark != "Discard")),
            _ => Ok(None),
        }
    }

    fn validate_scopes(&self) -> Result<(), String> {
        if self.node_scopes.len() != self.tree.nodes.len() {
            return Err("source node/scope inventory is incomplete".into());
        }
        for node in self.tree.nodes.keys() {
            self.node_scope(*node)?;
        }
        let mut carriers = BTreeSet::new();
        for scope in self.scopes.values() {
            let carrier = scope
                .node
                .ok_or_else(|| format!("unidentified scope {}", scope.id))?;
            if !carriers.insert(carrier) {
                return Err(format!("duplicate scope carrier {carrier}"));
            }
            let node = self.tree.get(carrier)?;
            match (&scope.owner, node) {
                (ScopeKind::Global {}, AnyNode::Body(body)) => {
                    ensure(
                        id(body)? == id(&self.document.program.body)?,
                        "wrong global scope body",
                    )?;
                    ensure(scope.inputs.is_none(), "global scope has function inputs")?;
                }
                (ScopeKind::Function { name }, AnyNode::Stmt(stmt)) => {
                    let StmtKind::Function {
                        name: actual, body, ..
                    } = &stmt.kind
                    else {
                        return Err("function scope carrier is not a function".into());
                    };
                    ensure(name == actual, "function scope name disagrees")?;
                    ensure(
                        self.node_scope(id(body)?)?.id == scope.id,
                        "wrong function body scope",
                    )?;
                    ensure(
                        scope.inputs == Some(scope.id),
                        "function does not own its inputs",
                    )?;
                }
                (ScopeKind::Predicate { parent }, _) => {
                    ensure(
                        scope.inputs == self.scope(*parent)?.inputs,
                        "predicate input owner disagrees",
                    )?;
                }
                _ => return Err(format!("wrong carrier for scope {}", scope.id)),
            }
            let mut seen = BTreeSet::new();
            let mut current = Some(scope.id);
            while let Some(id) = current {
                ensure(seen.insert(id), "cyclic scope ownership")?;
                current = self.scope_parent(id)?;
            }
        }
        Ok(())
    }

    pub fn scope_parent(&self, id: u64) -> Result<Option<u64>, String> {
        Ok(match self.scope(id)?.owner {
            ScopeKind::Global {} => None,
            ScopeKind::Function { .. } => Some(self.global_scope),
            ScopeKind::Predicate { parent } => Some(parent),
        })
    }

    fn can_see(&self, mut scope: u64, owner: u64) -> Result<bool, String> {
        loop {
            if scope == owner {
                return Ok(true);
            }
            let Some(parent) = self.scope_parent(scope)? else {
                return Ok(false);
            };
            scope = parent;
        }
    }

    fn validate_bindings(&self) -> Result<(), String> {
        ensure(
            self.types.keys().all(|id| self.bindings.contains_key(id)),
            "binding/type inventories disagree",
        )?;
        let mut names = BTreeSet::new();
        for binding in self.bindings.values() {
            let scope = self.scope(binding.owner)?;
            // Native checked types omit temporary predicate binders.
            ensure(
                self.types.contains_key(binding.id.as_str())
                    || matches!(scope.owner, ScopeKind::Predicate { .. }),
                "binding/type inventories disagree",
            )?;
            ensure(
                !binding.id.is_empty() && !binding.name.is_empty(),
                "empty binding identity",
            )?;
            ensure(
                names.insert((binding.owner, &binding.name)),
                "duplicate owned source name",
            )?;
        }
        for (node, value) in &self.references {
            let scope = self.node_scope(*node)?;
            match &value.reference {
                BindingRef::Ordinary { binding } => {
                    let binding = self.binding(binding)?;
                    ensure(
                        self.can_see(scope.id, binding.owner)?,
                        "reference escapes lexical owner",
                    )?;
                }
                BindingRef::Arguments { owner } | BindingRef::Slot { owner, .. } => {
                    ensure(
                        scope.inputs == Some(*owner),
                        "reference has wrong input owner",
                    )?;
                    ensure(
                        matches!(self.scope(*owner)?.owner, ScopeKind::Function { .. }),
                        "input owner is not a function",
                    )?;
                }
            }
            if let BindingRef::Slot { owner, index } = value.reference {
                ensure(index < 5, "invalid collection slot")?;
                let ScopeKind::Function { name } = &self.scope(owner)?.owner else {
                    unreachable!()
                };
                if let Some(signature) = &self.function(name)?.collections {
                    ensure(index < signature.arity, "slot is outside checked arity")?;
                }
            }
            if let BindingRole::CollectionArgument { slot } = value.role {
                ensure(slot < 5, "invalid collection argument slot")?;
            }
            self.validate_reference_node(*node, value)
                .map_err(|error| {
                    format!(
                        "{error} at {:?}, node {node}",
                        self.tree.nodes[node].origin()
                    )
                })?;
        }
        let properties = &self.document.facts.binding_properties;
        let globals = unique(
            properties
                .global_storage
                .iter()
                .map(|value| (value.binding.as_str(), value)),
            "global storage",
        )?;
        for binding in self.bindings.values() {
            if binding.owner == self.global_scope {
                let storage = globals
                    .get(binding.id.as_str())
                    .ok_or_else(|| format!("missing global storage for {:?}", binding.id))?;
                ensure(
                    storage.storage == self.binding_type(&binding.id)?.storage(),
                    "global storage/type disagreement",
                )?;
            }
        }
        for name in globals.keys() {
            ensure(
                self.binding(name)?.owner == self.global_scope,
                "private binding has global storage",
            )?;
        }
        let mut consts = BTreeSet::new();
        for value in &properties.consts {
            self.binding(&value.binding)?;
            self.tree.source(&value.source)?;
            ensure(consts.insert(&value.binding), "duplicate const fact")?;
        }
        let mut scratch = BTreeSet::new();
        for value in &properties.scratch {
            self.binding(&value.binding)?;
            if let Some(node) = value.node {
                self.tree.get(node)?;
            }
            ensure(scratch.insert(&value.binding), "duplicate scratch fact")?;
        }
        unique(
            properties.immutable.iter().map(|name| (name, ())),
            "immutable binding",
        )?;
        ensure(
            properties.err_imports.is_some() == self.document.program.err.is_some(),
            "ERR import presence disagrees with handler presence",
        )?;
        if let Some(imports) = &properties.err_imports {
            unique(imports.iter().map(|name| (name, ())), "ERR import")?;
            for name in imports {
                ensure(
                    globals.contains_key(name.as_str()),
                    "ERR import is not global storage",
                )?;
            }
        }
        Ok(())
    }

    fn validate_functions(&self) -> Result<(), String> {
        ensure(
            self.functions.keys().eq(self.definitions.keys()),
            "function/signature inventories disagree",
        )?;
        for (name, function) in &self.functions {
            let StmtKind::Function {
                return_annotation, ..
            } = &self.definitions[name].kind
            else {
                unreachable!()
            };
            ensure(
                return_annotation.is_some() == (function.result == ResultKind::Int),
                "function annotation/result disagreement",
            )?;
            match &function.exits {
                Exits::Int {} => ensure(
                    function.result == ResultKind::Int,
                    "integer exit/result disagreement",
                )?,
                Exits::Status {} => ensure(
                    function.result == ResultKind::Status,
                    "status exit/result disagreement",
                )?,
                Exits::Returns { callees } => {
                    unique(callees.iter().map(|name| (name, ())), "exit callee")?;
                    for callee in callees {
                        self.function(callee)?;
                    }
                }
            }
            match function.scalars.arity {
                Arity::Fixed { min, max } => ensure(min <= max, "invalid scalar arity interval")?,
                Arity::Variadic { .. } => {}
            }
            if let Some(signature) = &function.collections {
                ensure(signature.arity <= 5, "collection arity exceeds five slots")?;
                ensure(
                    signature.slots[signature.arity..]
                        .iter()
                        .all(Option::is_none),
                    "typed slots beyond checked arity",
                )?;
            }
        }
        Ok(())
    }

    fn validate_operations(&self) -> Result<(), String> {
        for (node, operation) in &self.operations {
            self.tree.source(&operation.source)?;
            let actual = match self.tree.get(*node)? {
                AnyNode::Stmt(stmt) => match &stmt.kind {
                    StmtKind::Command { name, .. } => literal(name)?,
                    _ => return Err(format!("operation {node} does not identify a command")),
                },
                AnyNode::Arith(arith) => match &arith.kind {
                    ArithKind::ArithCall { name, .. } | ArithKind::ArithVar { name } => name,
                    _ => {
                        return Err(format!(
                            "operation {node} does not identify an arithmetic call"
                        ))
                    }
                },
                _ => return Err(format!("wrong operation carrier at {node}")),
            };
            ensure(
                actual == operation.name,
                "resolved operation name disagrees with source",
            )?;
            match &operation.target {
                CommandTarget::Function {} => {
                    self.function(&operation.name)?;
                }
                CommandTarget::External {} => {
                    ensure(
                        operation.name.starts_with('/') && !operation.name.contains('\0'),
                        "external command is not an absolute NUL-free path",
                    )?;
                }
                CommandTarget::Builtin { .. } | CommandTarget::Intrinsic { .. } => {}
            }
        }
        for node in self.tree.nodes.values() {
            if let AnyNode::Stmt(stmt) = node {
                if matches!(stmt.kind, StmtKind::Command { .. }) {
                    self.operation(id(stmt)?)?;
                }
            }
        }
        for (node, call) in &self.calls {
            self.tree.source(&call.source)?;
            self.tree.source(&call.definition)?;
            let operation = self.operation(*node)?;
            ensure(
                matches!(operation.target, CommandTarget::Function {}),
                "call fact is not a function call",
            )?;
            ensure(
                call.callee == operation.name,
                "collection call names the wrong callee",
            )?;
            let definition = self
                .definitions
                .get(call.callee.as_str())
                .ok_or_else(|| format!("missing definition {:?}", call.callee))?;
            ensure(
                call.definition.node == definition.id,
                "collection call definition disagrees",
            )?;
            let caller = match self.node_scope(*node)?.inputs {
                Some(owner) => match &self.scope(owner)?.owner {
                    ScopeKind::Function { name } => Some(name.as_str()),
                    _ => return Err("call input owner is not a function".into()),
                },
                None => None,
            };
            ensure(
                call.caller.as_deref().filter(|name| !name.is_empty()) == caller,
                "call caller/input owner disagreement",
            )?;
            let mut positions = BTreeSet::new();
            for (slot, argument) in call.arguments.iter().enumerate() {
                self.tree.source(&argument.source)?;
                ensure(
                    positions.insert(argument.position),
                    "duplicate collection argument position",
                )?;
                let reference = self.reference(source_id(&argument.source)?)?;
                let AnyNode::Stmt(Stmt {
                    kind: StmtKind::Command { args, .. },
                    ..
                }) = self.tree.get(*node)?
                else {
                    return Err("collection argument has no command carrier".into());
                };
                ensure(
                    args.get(argument.position).and_then(|arg| arg.id) == argument.source.node,
                    "collection argument position/source disagreement",
                )?;
                // Call facts use bound names; the source carrier keeps its original spelling.
                let argument_name = match &reference.reference {
                    BindingRef::Ordinary { binding } => binding.as_str(),
                    BindingRef::Arguments { .. } | BindingRef::Slot { .. } => {
                        self.reference_name(&reference.reference)?
                    }
                };
                ensure(
                    argument.name == argument_name,
                    "collection argument name/reference disagreement",
                )?;
                ensure(
                    reference.role == BindingRole::CollectionArgument { slot },
                    "collection argument slot disagrees",
                )?;
                let actual = self.reference_type(&reference.reference)?;
                match &argument.binding {
                    Some(SlotBinding::Collection { r#type }) => {
                        ensure(
                            actual == ValueType::from_collection(r#type),
                            "collection argument type disagrees",
                        )?;
                    }
                    Some(SlotBinding::Forwarded { index }) => {
                        ensure(
                            matches!(reference.reference, BindingRef::Slot { index: i, .. } if i == *index),
                            "forwarded slot identity disagrees",
                        )?;
                    }
                    None => return Err("unsupported: unresolved collection argument".into()),
                }
                if let Some(signature) = &self.function(&call.callee)?.collections {
                    let expected = signature
                        .slots
                        .get(slot)
                        .and_then(Option::as_ref)
                        .ok_or_else(|| "unsupported: unknown callee slot type".to_owned())?;
                    ensure(
                        actual == ValueType::from_collection(expected),
                        "callee slot type disagrees",
                    )?;
                }
            }
            if let Some(signature) = &self.function(&call.callee)?.collections {
                ensure(
                    signature.arity == call.arguments.len(),
                    "collection call arity disagrees",
                )?;
            }
        }
        for (node, operation) in &self.operations {
            if matches!(operation.target, CommandTarget::Function {}) {
                ensure(
                    self.calls.contains_key(node),
                    "missing checked collection call",
                )?;
            }
        }
        unique(
            self.document
                .facts
                .external_dependencies
                .iter()
                .map(|name| (name, ())),
            "external dependency",
        )?;
        Ok(())
    }

    fn validate_types(&self) -> Result<(), String> {
        // Arithmetic intrinsic operands retain their IDs when checked as words.
        for node in self.scalar_words.keys() {
            ensure(
                matches!(self.tree.get(*node)?, AnyNode::Expr(_) | AnyNode::Arith(_)),
                "scalar word fact has wrong node kind",
            )?;
        }
        for node in self
            .assignments
            .keys()
            .chain(self.integers.keys())
            .chain(self.defaults.keys())
        {
            ensure(
                matches!(self.tree.get(*node)?, AnyNode::Expr(_)),
                "word fact is not attached to an expression",
            )?;
        }
        for node in self.arithmetic_inputs.keys() {
            ensure(
                matches!(self.tree.get(*node)?, AnyNode::Arith(_)),
                "arithmetic input fact has wrong node kind",
            )?;
        }
        for (node, operand) in &self.integers {
            if let IntegerOperand::Literal { value } = operand {
                let AnyNode::Expr(expr) = self.tree.get(*node)? else {
                    unreachable!()
                };
                ensure(
                    literal(expr)?.parse::<i64>() == Ok(*value),
                    "checked integer operand disagrees with source",
                )?;
            }
        }
        for (node, value) in &self.assignments {
            match value {
                AssignmentValue::Scalar {
                    target,
                    integer_literal,
                } => {
                    if let Some(number) = integer_literal {
                        ensure(
                            *target == Some(Scalar::Int),
                            "integer literal has a non-integer target",
                        )?;
                        let AnyNode::Expr(expr) = self.tree.get(*node)? else {
                            unreachable!()
                        };
                        ensure(
                            literal(expr)?.parse::<i64>() == Ok(*number),
                            "checked integer literal disagrees with source",
                        )?;
                    }
                }
                AssignmentValue::Collection { from_array, .. } => {
                    if let Some(name) = from_array {
                        self.validate_conversion_source(*node, name)?;
                    }
                }
            }
        }
        for node in self.for_bindings.keys() {
            ensure(
                matches!(
                    self.tree.get(*node)?,
                    AnyNode::Stmt(Stmt {
                        kind: StmtKind::For { .. },
                        ..
                    })
                ),
                "loop binding fact has wrong node kind",
            )?;
        }
        Ok(())
    }

    fn validate_capture_results(&self) -> Result<(), String> {
        let captures = rows(
            &self.document.facts.native_lowering.capture_results,
            &self.tree,
            "capture result",
        )?;
        for (node, capture) in captures {
            self.tree.source(&capture.source)?;
            ensure(
                capture.source.node == Some(node),
                "capture result source disagrees",
            )?;
            let AnyNode::Expr(expr) = self.tree.get(node)? else {
                return Err("capture result is not an expression".into());
            };
            let ExprKind::CommandSubstitution { .. } = &expr.kind else {
                return Err("capture result is not a command substitution".into());
            };
            ensure(
                capture.result == self.capture_kind(expr)?,
                "native capture result disagrees with checked source",
            )?;
        }
        Ok(())
    }

    fn validate_inputs(&mut self) -> Result<(), String> {
        for (node, acquisition) in &self.acquisitions {
            self.tree.source(&acquisition.source)?;
            ensure(
                acquisition.source.node == Some(*node),
                "acquisition source disagrees",
            )?;
        }
        let outputs = unique(
            self.document
                .facts
                .function_outputs
                .iter()
                .map(|output| (output.name.as_str(), output)),
            "function output",
        )?;
        ensure(
            outputs.keys().eq(self.functions.keys()),
            "function output inventory is incomplete",
        )?;
        for output in outputs.values() {
            self.output_paths(&output.paths)?;
        }
        unique(
            self.document
                .facts
                .input_observations
                .iter()
                .map(|visits| (visits.node, ())),
            "input observation node",
        )?;
        for visits in &self.document.facts.input_observations {
            self.tree.get(visits.node)?;
            for visit in &visits.observations {
                self.tree.source(&visit.source)?;
                ensure(
                    visit.source.node == Some(visits.node),
                    "input observation source disagrees",
                )?;
                match &visit.observation {
                    InputKind::Output {
                        paths,
                        stdin,
                        origins,
                        ..
                    } => {
                        self.output_paths(paths)?;
                        self.taint_origins(stdin)?;
                        self.taint_origins(origins)?;
                    }
                    InputKind::Reader {
                        input,
                        target,
                        origins,
                    } => {
                        let reference = self.reader_target(visits.node, target)?;
                        self.taint_origins(origins)?;
                        let choice = (*input, reference);
                        if let Some(previous) = self.reader_inputs.insert(visits.node, choice) {
                            ensure(previous == choice, "conflicting reader input observations")?;
                        }
                    }
                }
            }
        }
        Ok(())
    }

    fn output_paths(&self, paths: &OutputPaths) -> Result<(), String> {
        unique(paths.owners.iter().map(|owner| (owner, ())), "output owner")?;
        for name in &paths.owners {
            self.function(name)?;
        }
        Ok(())
    }

    fn taint_origins(&self, origins: &[TaintOrigin]) -> Result<(), String> {
        for origin in origins {
            match origin {
                TaintOrigin::Shared { owner } | TaintOrigin::Abandoned { owner } => {
                    self.function(owner)?;
                }
                TaintOrigin::Unrefreshed {} | TaintOrigin::Incoming {} | TaintOrigin::Stdin {} => {}
            }
        }
        Ok(())
    }

    fn validate_transfers(&self) -> Result<(), String> {
        for (node, transfer) in &self.transfers {
            self.tree.source(&transfer.source)?;
            self.tree.source(&transfer.target)?;
            ensure(
                transfer.source.node == Some(*node),
                "loop transfer source disagrees",
            )?;
            let target = source_id(&transfer.target)?;
            let mut ancestors = self.tree.ancestors(*node);
            let mut found = false;
            for ancestor in &mut ancestors {
                match self.tree.get(ancestor)? {
                    AnyNode::Stmt(Stmt {
                        kind: StmtKind::Function { .. },
                        ..
                    }) => break,
                    AnyNode::Stmt(Stmt {
                        kind: StmtKind::While { .. } | StmtKind::For { .. } | StmtKind::CFor { .. },
                        ..
                    }) if ancestor == target => {
                        found = true;
                        break;
                    }
                    _ => {}
                }
            }
            ensure(
                found,
                "loop transfer target is not an enclosing loop in this body",
            )?;
            let expected = match transfer.kind {
                TransferKind::Break => Builtin::Break,
                TransferKind::Continue => Builtin::Continue,
            };
            ensure(
                matches!(self.operation(*node)?.target, CommandTarget::Builtin { builtin } if builtin == expected),
                "loop transfer kind disagrees with operation",
            )?;
        }
        Ok(())
    }

    fn validate_descriptors(&self) -> Result<(), String> {
        let fds = &self.document.facts.source_fds;
        ensure(fds.iter().all(|fd| *fd >= 0), "negative source descriptor")?;
        unique(fds.iter().map(|fd| (*fd, ())), "source descriptor")?;
        for node in self.tree.nodes.values() {
            if let AnyNode::Stmt(Stmt {
                kind: StmtKind::Redirected { redirects, .. },
                ..
            }) = node
            {
                for redirect in redirects {
                    let output = matches!(
                        redirect.op,
                        RedirectOp::Write | RedirectOp::Append | RedirectOp::DupOutput
                    );
                    let fd = redirect.fd.unwrap_or(u32::from(output));
                    let fd = i32::try_from(fd)
                        .map_err(|_| "source descriptor exceeds i32".to_owned())?;
                    ensure(
                        fds.contains(&fd),
                        "redirect destination is absent from source descriptor inventory",
                    )?;
                    if matches!(redirect.op, RedirectOp::DupInput | RedirectOp::DupOutput) {
                        let text = literal(&redirect.target)?;
                        if text != "-" {
                            let fd = text
                                .parse::<i32>()
                                .map_err(|_| "invalid literal descriptor source".to_owned())?;
                            ensure(
                                fd >= 0 && fds.contains(&fd),
                                "redirect source is absent from source descriptor inventory",
                            )?;
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

pub(crate) fn source_id(source: &Source) -> Result<u64, String> {
    source
        .node
        .ok_or_else(|| "required source identity is unavailable".to_owned())
}

pub(crate) fn literal(expr: &Expr) -> Result<&str, String> {
    match &expr.kind {
        ExprKind::Literal { value } | ExprKind::SingleQuoted { value } => Ok(value),
        _ => Err(format!("expected a literal at node {:?}", expr.id)),
    }
}

pub(crate) fn ensure(condition: bool, message: &str) -> Result<(), String> {
    if condition {
        Ok(())
    } else {
        Err(message.to_owned())
    }
}

fn rows<'a, T>(
    rows: &'a [NodeFact<T>],
    tree: &Tree<'_>,
    what: &str,
) -> Result<BTreeMap<u64, &'a T>, String> {
    for row in rows {
        tree.get(row.node)?;
    }
    unique(rows.iter().map(|row| (row.node, &row.value)), what)
}

fn unique<K: Ord + std::fmt::Debug, V>(
    values: impl IntoIterator<Item = (K, V)>,
    what: &str,
) -> Result<BTreeMap<K, V>, String> {
    let mut result = BTreeMap::new();
    for (key, value) in values {
        if result.contains_key(&key) {
            return Err(format!("duplicate {what} {key:?}"));
        }
        result.insert(key, value);
    }
    Ok(result)
}
