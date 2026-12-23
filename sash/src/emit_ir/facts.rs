use std::collections::{BTreeSet, HashMap, HashSet};

use serde_json::{json, Value};

use crate::bindings::{BindingRef, BindingRole, BindingUse, ScopeKind, ScopeOwner};
use crate::function_facts::{Arity, ArityDefect, ExitSummary, FnClass, ScalarSignature};
use crate::ir::{walk_all_exprs, Expr, ExprKind, NodeId, Program, Span};
use crate::output_taint::{Acquisition, AcquisitionKind, OutputPaths};
use crate::resolve::{ArithDenotation, CommandTarget};
use crate::ssa::{self, BuiltinCmd, CaptureResultKind, IntrinsicVerdict, ResultContext, VarRef};
use crate::type_check::{
    AssignmentValue, CheckedTypes, CollectionArgument, CollectionCall, CollectionSignature,
    CollectionType, IntegerOperand, ResolvedOperation, SlotBinding,
};
use crate::validate::{
    InputObservation, InputObservationKind, LoopTransfer, LoopTransferKind, Origins,
    OutputQuerySite, ReaderInput, TaintOrigin,
};
use crate::{CheckedSource, PreparedProgram};

use super::{sequence, source, var_type};

mod lowering;

pub(super) fn emit(prepared: &PreparedProgram) -> Value {
    let ssa = &prepared.ssa;
    let names = &prepared.source.names;
    let taint = &prepared.source.semantics.taint;
    json!({
        "scopes": names.scopes.iter().enumerate().map(|(id, owner)| scope(id, owner)).collect::<Vec<_>>(),
        "bindings": named_rows(&names.bindings, |id, binding| json!({
            "id": id, "name": binding.name, "owner": binding.owner.0,
        })),
        "node_scopes": node_rows(&names.node_scopes, |scope| json!(scope.0)),
        "references": node_rows(&names.references, binding_use),
        "types": checked_types(&prepared.source.types),
        "functions": functions(prepared),
        "operations": sequence(&prepared.source.types.operations, operation),
        "collection_calls": sequence(&prepared.source.types.collection_calls, collection_call),
        "binding_properties": binding_properties(&prepared.source, ssa),
        "acquisitions": node_rows(&taint.output.acquisitions.borrow(), acquisition),
        "function_outputs": named_rows(&taint.function_summaries, |name, summary| json!({
            "name": name, "paths": output_paths(&summary.stdout),
        })),
        "input_observations": taint.input_observations.borrow().iter().map(|(id, visits)| json!({
            "node": id.0, "observations": observations(visits),
        })).collect::<Vec<_>>(),
        "loop_transfers": node_rows(&prepared.source.semantics.loop_controls.transfers, loop_transfer),
        "isolated_captures": isolated_captures(&prepared.source.readable),
        "source_fds": prepared.source.source_fds,
        "external_dependencies": prepared.source.commands.external_deps,
        "native_lowering": lowering::emit(ssa, &prepared.source.commands),
    })
}

fn named_rows<T>(map: &HashMap<String, T>, render: impl Fn(&str, &T) -> Value) -> Value {
    let mut entries: Vec<_> = map.iter().collect();
    entries.sort_unstable_by_key(|(name, _)| *name);
    Value::Array(
        entries
            .into_iter()
            .map(|(name, value)| render(name, value))
            .collect(),
    )
}

fn node_rows<T>(map: &HashMap<NodeId, T>, render: impl Fn(&T) -> Value) -> Value {
    let mut entries: Vec<_> = map.iter().collect();
    entries.sort_unstable_by_key(|(id, _)| id.0);
    Value::Array(
        entries
            .into_iter()
            .map(|(id, value)| {
                json!({
                    "node": id.0, "value": render(value),
                })
            })
            .collect(),
    )
}

/// DD#139 rule 6: the `$(exec f …)` captures, by expression, in numeric
/// order. The program renders each producer as written, so this is what says
/// its `exec` head runs the call in a forked child rather than replacing the
/// process. A site left out would be read as that replacement, so a missing
/// identity is an ICE rather than an omission.
fn isolated_captures(program: &Program) -> Vec<usize> {
    let mut nodes = Vec::new();
    for stmt in program.bodies().flatten() {
        walk_all_exprs(stmt, &mut |expr| nodes.extend(isolated_capture(expr)));
    }
    nodes.sort_unstable();
    nodes
}

fn isolated_capture(expr: &Expr) -> Option<usize> {
    let ExprKind::CommandSubstitution(capture) = &expr.kind else {
        return None;
    };
    if !capture.producer().is_isolated() {
        return None;
    }
    let id = expr
        .source
        .id
        .expect("ICE: an isolated capture is parsed source and keeps its identity");
    Some(id.0)
}

fn names(set: &HashSet<String>) -> BTreeSet<&str> {
    set.iter().map(String::as_str).collect()
}

fn scope(id: usize, owner: &ScopeOwner) -> Value {
    let kind = match &owner.kind {
        ScopeKind::Global => json!({"kind": "global"}),
        ScopeKind::Function(name) => json!({"kind": "function", "name": name}),
        ScopeKind::Predicate { parent } => json!({"kind": "predicate", "parent": parent.0}),
    };
    json!({
        "id": id, "owner": kind, "node": owner.node.map(|node| node.0),
        "inputs": owner.inputs.map(|scope| scope.0),
    })
}

fn binding_use(value: &BindingUse) -> Value {
    json!({"reference": binding_ref(&value.binding), "role": binding_role(value.role)})
}

fn binding_ref(value: &BindingRef) -> Value {
    match value {
        BindingRef::Ordinary(id) => json!({"kind": "ordinary", "binding": id}),
        BindingRef::Arguments(owner) => json!({"kind": "arguments", "owner": owner.0}),
        BindingRef::Slot { owner, index } => {
            json!({"kind": "slot", "owner": owner.0, "index": index})
        }
    }
}

fn binding_role(value: BindingRole) -> Value {
    match value {
        BindingRole::Value => json!({"kind": "value"}),
        BindingRole::Target => json!({"kind": "target"}),
        BindingRole::Container => json!({"kind": "container"}),
        BindingRole::CollectionArgument { slot } => {
            json!({"kind": "collection_argument", "slot": slot})
        }
        BindingRole::AttestSubject => json!({"kind": "attest_subject"}),
        BindingRole::PredicateBinder => json!({"kind": "predicate_binder"}),
    }
}

fn checked_types(types: &CheckedTypes) -> Value {
    json!({
        "bindings": named_rows(&types.vars, |name, ty| json!({
            "binding": name, "scalar_or_element": var_type(*ty),
            "collection": types.collections.get(name).map(|is_map| collection_kind(*is_map)),
        })),
        "scalar_words": node_rows(&types.scalar_types, |ty| json!(ty.map(var_type))),
        "arithmetic_inputs": node_rows(&types.arithmetic_inputs, |ty| json!(ty.map(var_type))),
        "assignment_values": node_rows(&types.assignment_values, assignment_value),
        "integer_operands": node_rows(&types.integer_operands, integer_operand),
        "checked_defaults": node_rows(&types.checked_defaults, |n| json!(n)),
        "for_bindings": node_rows(&types.for_bindings, |ty| json!(var_type(*ty))),
    })
}

fn collection_kind(is_map: bool) -> &'static str {
    if is_map {
        "map"
    } else {
        "array"
    }
}

fn collection_type(value: &CollectionType) -> Value {
    json!({"kind": collection_kind(value.is_map), "element": var_type(value.element)})
}

fn assignment_value(value: &AssignmentValue) -> Value {
    match value {
        AssignmentValue::Scalar {
            target,
            integer_literal,
        } => json!({
            "kind": "scalar", "target": target.map(var_type), "integer_literal": integer_literal,
        }),
        AssignmentValue::Collection { target, from_array } => json!({
            "kind": "collection", "target": target.as_ref().map(collection_type),
            "from_array": from_array,
        }),
    }
}

fn integer_operand(value: &IntegerOperand) -> Value {
    match value {
        IntegerOperand::Literal(n) => json!({"kind": "literal", "value": n}),
        IntegerOperand::TypedValue => json!({"kind": "typed_value"}),
    }
}

fn functions(prepared: &PreparedProgram) -> Value {
    let facts = &prepared.source.functions;
    named_rows(&facts.classes, |name, class| {
        json!({
            "name": name,
            "result": function_class(*class),
            "exits": function_exits(facts.exits.get(name).expect("classified function has exit facts")),
            "scalars": scalar_signature(facts.scalars.get(name).expect("classified function has scalar facts")),
            "collections": prepared.source.types.slot_signatures.get(name).map(collection_signature),
        })
    })
}

fn function_class(value: FnClass) -> &'static str {
    match value {
        FnClass::Void => "void",
        FnClass::Status => "status",
        FnClass::Int => "int",
    }
}

fn function_exits(value: &ExitSummary) -> Value {
    match value {
        ExitSummary::Int => json!({"kind": "int"}),
        ExitSummary::Status => json!({"kind": "status"}),
        ExitSummary::Returns(callees) => json!({"kind": "returns", "callees": callees}),
    }
}

fn scalar_signature(value: &ScalarSignature) -> Value {
    let arity = match value.arity {
        Arity::Fixed { min, max } => json!({"kind": "fixed", "min": min, "max": max}),
        Arity::Variadic { floor } => json!({"kind": "variadic", "floor": floor}),
    };
    json!({
        "parameters": value.params, "arity": arity,
        "defects": sequence(&value.defects, arity_defect),
    })
}

fn arity_defect(value: &ArityDefect) -> Value {
    match value {
        ArityDefect::Hole(index) => json!({"kind": "hole", "index": index}),
        ArityDefect::Mixed(index) => json!({"kind": "mixed", "index": index}),
        ArityDefect::RequiredAfterOptional(index) => {
            json!({"kind": "required_after_optional", "index": index})
        }
    }
}

fn collection_signature(value: &CollectionSignature) -> Value {
    json!({
        "arity": value.arity,
        "slots": value.slots.iter().map(|slot| slot.as_ref().map(collection_type)).collect::<Vec<_>>(),
    })
}

fn collection_call(value: &CollectionCall) -> Value {
    json!({
        "caller": value.caller, "callee": value.callee,
        "source": source(value.source), "definition": source(value.definition),
        "arguments": sequence(&value.args, collection_argument),
    })
}

fn collection_argument(value: &CollectionArgument) -> Value {
    json!({
        "name": value.name, "source": source(value.source), "position": value.position,
        "binding": value.binding.as_ref().map(slot_binding),
    })
}

fn slot_binding(value: &SlotBinding) -> Value {
    match value {
        SlotBinding::Collection(ty) => json!({"kind": "collection", "type": collection_type(ty)}),
        SlotBinding::Forwarded(index) => json!({"kind": "forwarded", "index": index}),
    }
}

fn operation(value: &ResolvedOperation) -> Value {
    json!({
        "source": source(value.source), "name": value.name,
        "target": command_target(&value.target),
        "intrinsic_verdict": value.intrinsic_verdict.map(intrinsic_verdict),
    })
}

fn command_target(value: &CommandTarget) -> Value {
    match value {
        CommandTarget::Builtin(kind) => json!({"kind": "builtin", "builtin": builtin(*kind)}),
        CommandTarget::Intrinsic(denotation) => json!({
            "kind": "intrinsic", "denotation": arith_denotation(*denotation),
        }),
        CommandTarget::Function => json!({"kind": "function"}),
        CommandTarget::External => json!({"kind": "external"}),
    }
}

fn arith_denotation(value: ArithDenotation) -> &'static str {
    match value {
        ArithDenotation::Int => "int",
        ArithDenotation::Str => "string",
        ArithDenotation::Statement => "statement",
    }
}

fn intrinsic_verdict(value: IntrinsicVerdict) -> &'static str {
    match value {
        IntrinsicVerdict::Presence => "presence",
        IntrinsicVerdict::Match => "match",
        IntrinsicVerdict::Creation => "creation",
    }
}

fn binding_properties(checked: &CheckedSource, ssa: &ssa::SsaProgram) -> Value {
    let facts = &checked.binding_facts;
    json!({
        "consts": facts.consts.iter().map(|(binding, site)| json!({
            "binding": binding, "source": source(*site),
        })).collect::<Vec<_>>(),
        "scratch": facts.scratch.sites.iter().map(|(binding, site)| json!({
            "binding": binding, "node": site.node.map(|id| id.0), "diagnostic": span(site.span),
        })).collect::<Vec<_>>(),
        "err_imports": facts.err_imports.as_ref().map(names),
        "immutable": names(&ssa.immutable_bindings),
        "global_storage": names(&checked.globals).iter().map(|binding| json!({
            "binding": binding, "storage": global_type(binding, &checked.types),
        })).collect::<Vec<_>>(),
    })
}

fn global_type(binding: &str, types: &CheckedTypes) -> &'static str {
    if types.collections.contains_key(binding) {
        "table"
    } else {
        var_type(
            *types
                .vars
                .get(binding)
                .expect("every source global has a checked type"),
        )
    }
}

fn span(value: Span) -> Value {
    json!({"line": value.line, "column": value.col})
}

fn acquisition(value: &Acquisition) -> Value {
    let kind = match value.kind {
        AcquisitionKind::Value { introduces_taint } => json!({
            "kind": "value", "introduces_taint": introduces_taint,
        }),
        AcquisitionKind::Output { buffer_eligible } => json!({
            "kind": "output", "buffer_eligible": buffer_eligible,
        }),
        AcquisitionKind::FileRead => json!({"kind": "file_read"}),
        AcquisitionKind::Unresolved => json!({"kind": "unresolved"}),
    };
    json!({"source": source(value.source), "classification": kind})
}

fn output_paths(value: &OutputPaths) -> Value {
    json!({"direct": value.direct, "owners": value.owners, "stdin": value.stdin})
}

fn observations(visits: &[InputObservation]) -> Value {
    let mut values: Vec<_> = visits.iter().map(input_observation).collect();
    values.sort_by_cached_key(|value| serde_json::to_string(value).expect("JSON observation"));
    Value::Array(values)
}

fn input_observation(value: &InputObservation) -> Value {
    let observation = match &value.kind {
        InputObservationKind::Output {
            site,
            paths,
            stdin,
            origins,
        } => json!({
            "kind": "output", "site": output_site(*site), "paths": output_paths(paths),
            "stdin": taint_origins(stdin), "origins": taint_origins(origins),
        }),
        InputObservationKind::Reader {
            input,
            target,
            origins,
        } => json!({
            "kind": "reader", "input": reader_input(*input), "target": target,
            "origins": taint_origins(origins),
        }),
    };
    json!({"source": source(value.source), "observation": observation})
}

fn output_site(value: OutputQuerySite) -> &'static str {
    match value {
        OutputQuerySite::Capture => "capture",
        OutputQuerySite::PipelineStage => "pipeline_stage",
    }
}

fn reader_input(value: ReaderInput) -> &'static str {
    match value {
        ReaderInput::Arguments => "arguments",
        ReaderInput::Stdin => "stdin",
        ReaderInput::Pipeline => "pipeline",
    }
}

fn taint_origins(origins: &Origins) -> Value {
    Value::Array(origins.iter().map(taint_origin).collect())
}

fn taint_origin(value: &TaintOrigin) -> Value {
    match value {
        TaintOrigin::Shared(owner) => json!({"kind": "shared", "owner": owner}),
        TaintOrigin::Abandoned(owner) => json!({"kind": "abandoned", "owner": owner}),
        TaintOrigin::Unrefreshed => json!({"kind": "unrefreshed"}),
        TaintOrigin::Incoming => json!({"kind": "incoming"}),
        TaintOrigin::Stdin => json!({"kind": "stdin"}),
    }
}

fn loop_transfer(value: &LoopTransfer) -> Value {
    let kind = match value.kind {
        LoopTransferKind::Break => "break",
        LoopTransferKind::Continue => "continue",
    };
    json!({"source": source(value.source), "target": source(value.target), "kind": kind})
}

fn var_ref(value: &VarRef) -> Value {
    json!({"name": value.name, "version": value.version, "type": var_type(value.var_type)})
}

fn lowering_origin(id: usize, value: &ssa::SourceOrigin) -> Value {
    json!({
        "id": id, "source": value.node.map(source), "diagnostic": span(value.span),
        "parent": value.parent, "attest": value.attest.map(span),
        "for_binding": value.for_binding, "nonempty_test": value.nonempty_test,
        "body": value.body.as_ref().map(|body| json!({"source": source(body.source)})),
        "result_context": value.result_context.map(result_context),
    })
}

fn result_context(value: ResultContext) -> &'static str {
    match value {
        ResultContext::Statement => "statement",
        ResultContext::Condition => "condition",
        ResultContext::LogicalGuard => "logical_guard",
        ResultContext::Negation => "negation",
        ResultContext::Return => "return",
    }
}

fn capture_result(value: CaptureResultKind) -> Value {
    match value {
        CaptureResultKind::Value(ty) => json!({"kind": "value", "type": var_type(ty)}),
        CaptureResultKind::Stdout => json!({"kind": "stdout"}),
    }
}

/// Total over BuiltinCmd; do not add a wildcard.
fn builtin(value: BuiltinCmd) -> &'static str {
    match value {
        BuiltinCmd::Write => "write",
        BuiltinCmd::NegateTestResult => "negate_test_result",
        BuiltinCmd::SetTestFromStatus => "set_test_from_status",
        BuiltinCmd::SetTestFromPipe => "set_test_from_pipe",
        BuiltinCmd::LetExit => "let_exit",
        BuiltinCmd::TestValue => "test_value",
        BuiltinCmd::StoreBgPid => "store_bg_pid",
        BuiltinCmd::TrapSignal => "trap_signal",
        BuiltinCmd::SignalFlag => "signal_flag",
        BuiltinCmd::SignalCheckpoint => "signal_checkpoint",
        BuiltinCmd::TableDelete => "table_delete",
        BuiltinCmd::TableDeleteIdx => "table_delete_idx",
        BuiltinCmd::Echo => "echo",
        BuiltinCmd::Test => "test",
        BuiltinCmd::Noop => "noop",
        BuiltinCmd::Nb => {
            unreachable!("exported IR is prepared without NB (SB5110, trial DD#138)")
        }
        BuiltinCmd::Exit => "exit",
        BuiltinCmd::Fail => "fail",
        BuiltinCmd::Exec => "exec",
        BuiltinCmd::Cd => "cd",
        BuiltinCmd::Wait => "wait",
        BuiltinCmd::Close => "close",
        BuiltinCmd::Attest => "attest",
        BuiltinCmd::Read => "read",
        BuiltinCmd::Mapfile => "mapfile",
        BuiltinCmd::Argv => "argv",
        BuiltinCmd::Glob => "glob",
        BuiltinCmd::Rglob => "rglob",
        BuiltinCmd::Break => "break",
        BuiltinCmd::Continue => "continue",
        BuiltinCmd::Return => "return",
        BuiltinCmd::Signal => "signal",
        BuiltinCmd::Unset => "unset",
        BuiltinCmd::Len => "len",
        BuiltinCmd::Strlen => "strlen",
        BuiltinCmd::Keys => "keys",
        BuiltinCmd::Slice => "slice",
        BuiltinCmd::Join => "join",
        BuiltinCmd::Sub => "sub",
        BuiltinCmd::Gsub => "gsub",
        BuiltinCmd::Match => "match",
        BuiltinCmd::MatchAll => "match_all",
        BuiltinCmd::Toupper => "toupper",
        BuiltinCmd::Tolower => "tolower",
        BuiltinCmd::Basename => "basename",
        BuiltinCmd::Dirname => "dirname",
        BuiltinCmd::Other => "other",
    }
}

#[cfg(test)]
mod invariant_tests {
    use super::*;

    /// Trial DD#138: `--emit-ir` refuses a note (SB5110), so no IR carries one.
    #[test]
    #[should_panic(expected = "prepared without NB")]
    fn a_trace_note_never_reaches_the_wire() {
        builtin(BuiltinCmd::Nb);
    }
}
