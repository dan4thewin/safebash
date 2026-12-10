use serde_json::{json, Value};

use crate::ir::HandlerKind;
use crate::ssa::{
    BasicBlock, CaptureSource, PipelineCapture, RedirectClose, SsaInst, SsaProgram,
    StageRedirectTiming, Terminator,
};

use super::{builtin, capture_result, lowering_origin, names, node_rows, source, var_ref};

pub(super) fn emit(ssa: &SsaProgram, commands: &crate::resolve::ResolvedCommands) -> Value {
    json!({
        "origins": ssa.origins.iter().enumerate().map(|(id, origin)| lowering_origin(id, origin)).collect::<Vec<_>>(),
        "private_initializations": private_initializations(ssa),
        "scratch_constructions": scratch_constructions(ssa),
        "capture_results": node_rows(&ssa.capture_results, |result| json!({
            "source": source(result.source), "result": capture_result(result.kind),
        })),
        "stage_redirects": node_rows(&ssa.stage_redirects, |redirects| json!({
            "source": source(redirects.source),
            "timing": match redirects.timing {
                StageRedirectTiming::BeforeArguments => "before_arguments",
                StageRedirectTiming::AfterArguments => "after_arguments",
            },
            "parent_targets": redirects.parent_targets,
        })),
        "exec_targets": node_rows(&commands.exec_targets, |target| json!({
            "source": source(target.source), "path": target.path,
        })),
        "handler_inputs": ssa.handlers.iter().map(|(kind, entry)| json!({
            "handler": handler(*kind),
            "inputs": entry.inputs.iter().map(|(name, value)| json!({
                "binding": name, "value": var_ref(value),
            })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "observations": observations(ssa),
        "exiting_signals": ssa.exiting_signals.iter().copied().collect::<std::collections::BTreeSet<_>>(),
    })
}

fn handler(kind: HandlerKind) -> &'static str {
    match kind {
        HandlerKind::Exit => "exit",
        HandlerKind::Err => "err",
    }
}

fn private_initializations(ssa: &SsaProgram) -> Value {
    let mut entries: Vec<_> = ssa.private_initializations.iter().collect();
    entries.sort_unstable_by_key(|(var, _)| (&var.name, var.version));
    Value::Array(
        entries
            .into_iter()
            .map(|(var, origin)| {
                json!({
                    "target": var_ref(var), "body_origin": origin,
                })
            })
            .collect(),
    )
}

fn scratch_constructions(ssa: &SsaProgram) -> Value {
    let mut entries: Vec<_> = ssa.scratch_constructions.iter().collect();
    entries.sort_unstable_by_key(|(origin, _)| **origin);
    Value::Array(
        entries
            .into_iter()
            .map(|(origin, bindings)| {
                json!({
                    "origin": origin, "bindings": names(bindings),
                })
            })
            .collect(),
    )
}

fn observations(ssa: &SsaProgram) -> Vec<Value> {
    let mut result = Vec::new();
    for block in ssa.blocks.values() {
        collect_block_observations(block, &mut result);
    }
    result
}

fn collect_block_observations(block: &BasicBlock, result: &mut Vec<Value>) {
    let mut origin = block.origin;
    for (index, inst) in block.insts.iter().enumerate() {
        if let SsaInst::SourceOrigin(next, _) = inst {
            origin = *next;
        }
        let Some(fact) = instruction(inst) else {
            continue;
        };
        result.push(json!({
            "block": block.id, "instruction": index, "origin": origin, "fact": fact,
        }));
    }
    if let Some(fact) = terminator(&block.terminator) {
        result.push(json!({
            "block": block.id, "instruction": null, "origin": origin, "fact": fact,
        }));
    }
}

/// Total over SsaInst; these are observations, not an executable SSA export.
fn instruction(inst: &SsaInst) -> Option<Value> {
    let fact = match inst {
        SsaInst::Command {
            name,
            kind,
            checked,
            ..
        } => json!({
            "kind": "command", "name": name, "builtin": builtin(*kind), "checked": checked,
        }),
        SsaInst::CaptureStart {
            site,
            buffered,
            source,
        } => json!({
            "kind": "capture_start", "site": site,
            "transport": capture_transport(*buffered), "source": capture_source(source),
        }),
        SsaInst::CaptureEnd {
            site,
            buffered,
            target,
        } => json!({
            "kind": "capture_end", "site": site,
            "transport": capture_transport(*buffered), "target": var_ref(target),
        }),
        SsaInst::Pipeline {
            capture,
            checked,
            suppressed,
            negated,
            ..
        } => json!({
            "kind": "pipeline", "capture": pipeline_capture(capture), "checked": checked,
            "suppressed": suppressed, "negated": negated,
        }),
        SsaInst::PipelineFinish {
            site,
            checked,
            preserve_status,
            verdict_joins,
        } => json!({
            "kind": "pipeline_finish", "site": site, "checked": checked,
            "preserve_status": preserve_status, "verdict_joins": verdict_joins,
        }),
        SsaInst::RedirectPush { site, checked, .. } => json!({
            "kind": "redirect_push", "site": site, "checked": checked,
        }),
        SsaInst::RedirectPop { site, fds, close } => json!({
            "kind": "redirect_pop", "site": site, "fds": fds, "close": redirect_close(*close),
        }),
        SsaInst::ReadLine { target, fd, .. } => json!({
            "kind": "read_line", "target": var_ref(target), "fd": fd,
        }),
        SsaInst::ReadArray { target, fd, .. } => json!({
            "kind": "read_array", "target": var_ref(target), "fd": fd,
        }),
        SsaInst::SplitValue { target, .. } => json!({
            "kind": "split_value", "target": var_ref(target),
        }),
        SsaInst::ArgvFill { target, start } => json!({
            "kind": "argv_fill", "target": var_ref(target), "start": start,
        }),
        SsaInst::KeysFill { source, target } => json!({
            "kind": "keys_fill", "source": var_ref(source), "target": var_ref(target),
        }),
        SsaInst::SliceFill { source, target, .. } => json!({
            "kind": "slice_fill", "source": var_ref(source), "target": var_ref(target),
        }),
        SsaInst::MatchInto { array, all, .. } => json!({
            "kind": "match_into", "target": array, "all": all,
        }),
        SsaInst::MapFromArray {
            source,
            target,
            mode,
            taint_off,
            ..
        } => json!({
            "kind": "map_from_array", "source": var_ref(source), "target": var_ref(target),
            "mode": mode, "taint_off": taint_off,
        }),
        SsaInst::GlobFill {
            target, checked, ..
        } => json!({
            "kind": "glob_fill", "target": var_ref(target), "checked": checked,
        }),
        SsaInst::LifetimeStart { target, collection } => json!({
            "kind": "lifetime_start", "target": var_ref(target), "collection": collection,
        }),
        SsaInst::CollectionPublish {
            target,
            source,
            append_to,
        } => json!({
            "kind": "collection_publish", "target": var_ref(target),
            "source": var_ref(source), "append_to": append_to.as_ref().map(var_ref),
        }),
        SsaInst::Attest { target, source, .. } => json!({
            "kind": "attest", "target": var_ref(target), "source": var_ref(source),
        }),
        SsaInst::AttestAll {
            source,
            binders,
            is_map,
            if_form,
            ..
        } => json!({
            "kind": "attest_all", "source": var_ref(source),
            "binders": binders.iter().map(var_ref).collect::<Vec<_>>(),
            "is_map": is_map, "if_form": if_form,
        }),
        SsaInst::AttestRetag { target, source } => json!({
            "kind": "attest_retag", "target": var_ref(target), "source": var_ref(source),
        }),
        SsaInst::AttemptStart { inputs, .. } => json!({
            "kind": "attempt_start", "inputs": inputs.iter().map(var_ref).collect::<Vec<_>>(),
        }),
        SsaInst::AttemptEnd { failed } => json!({"kind": "attempt_end", "failed": failed}),
        SsaInst::RecoverGlobal { target, sources } => json!({
            "kind": "recover_global", "target": var_ref(target),
            "sources": sources.iter().map(var_ref).collect::<Vec<_>>(),
        }),
        SsaInst::SourceOrigin(..)
        | SsaInst::Assign { .. }
        | SsaInst::Test(..)
        | SsaInst::SubscriptAssign { .. }
        | SsaInst::ArrayAppend { .. } => return None,
    };
    Some(fact)
}

fn capture_transport(buffered: bool) -> &'static str {
    if buffered {
        "buffer"
    } else {
        "memfd"
    }
}

fn capture_source(value: &CaptureSource) -> Value {
    json!({"source": value.node.map(source), "origin": value.origin})
}

fn pipeline_capture(value: &PipelineCapture) -> Value {
    match value {
        PipelineCapture::None => json!({"kind": "none"}),
        PipelineCapture::ReadFd(site) => json!({"kind": "reader", "site": site}),
        PipelineCapture::Value { target, source } => json!({
            "kind": "value", "transport": "pipe", "target": var_ref(target),
            "source": capture_source(source),
        }),
    }
}

fn redirect_close(value: RedirectClose) -> &'static str {
    match value {
        RedirectClose::Restore => "restore",
        RedirectClose::KeepOnSuccess => "keep_on_success",
        RedirectClose::KeepAndBindOnSuccess => "keep_and_bind_on_success",
    }
}

/// Total over Terminator; control flow stays in the source tree, not here.
fn terminator(value: &Terminator) -> Option<Value> {
    match value {
        Terminator::Checked { check_status, .. } => Some(json!({
            "kind": "checked_completion", "check_status": check_status,
        })),
        Terminator::Fork { .. } => Some(json!({"kind": "fork"})),
        Terminator::ChildExit => Some(json!({"kind": "child_exit"})),
        Terminator::Goto(_)
        | Terminator::Branch { .. }
        | Terminator::Loop { .. }
        | Terminator::Return => None,
    }
}
