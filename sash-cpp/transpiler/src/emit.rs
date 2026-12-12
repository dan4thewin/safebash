use crate::checked::{ensure, literal, stage_parts, Checked, ValueType};
use crate::tree::{id, AnyNode};
use crate::wire::ast::*;
use crate::wire::facts::*;
use crate::wire::TaintPolicy;
use std::collections::BTreeMap;

mod attests;
mod collections;
mod control;
mod expressions;
mod filesystem;
mod names;
mod readers;
mod regex;
mod statements;
mod values;

use control::{LoopFrame, PendingTransfers};
use values::Value;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Use {
    Statement,
    Condition,
    Discard,
    Forward,
}

pub(crate) struct Emitter<'a> {
    checked: Checked<'a>,
    names: names::Names<'a>,
    predicate_types: BTreeMap<String, ValueType>,
    converted_integer: Option<(String, String)>,
    output: String,
    indent: usize,
    next_temp: usize,
    function: Option<&'a str>,
    anonymous_body: bool,
    loops: Vec<LoopFrame>,
    loop_labels: Vec<(u64, TransferKind)>,
    pending: PendingTransfers,
    needs_pending: bool,
    reader: Option<String>,
    reader_depth: usize,
    job: bool,
    regex: crate::regex::Validator,
}

impl<'a> Emitter<'a> {
    pub fn new(checked: Checked<'a>, validator: &std::ffi::OsStr) -> Result<Self, String> {
        let names = names::Names::new(&checked)?;
        Ok(Self {
            checked,
            names,
            predicate_types: BTreeMap::new(),
            converted_integer: None,
            output: String::new(),
            indent: 0,
            next_temp: 0,
            function: None,
            anonymous_body: false,
            loops: Vec::new(),
            loop_labels: Vec::new(),
            pending: PendingTransfers::default(),
            needs_pending: false,
            reader: None,
            reader_depth: 0,
            job: false,
            regex: crate::regex::Validator::new(validator),
        })
    }

    pub fn render(mut self) -> Result<String, String> {
        self.admit()?;
        self.line("// Generated from checked sash JSON IR version 9.");
        self.line("#include \"sash/source.hpp\"");
        self.line("");
        let source_names: Vec<_> = self.names.source_names().into_iter().cloned().collect();
        if !source_names.is_empty() {
            self.line("// Header macros must not rewrite source identifiers.");
            for name in source_names {
                self.line(&format!("#undef {name}"));
            }
            self.line("");
        }
        self.open("namespace sash_generated");
        for binding in self.checked.bindings.values().copied().collect::<Vec<_>>() {
            if binding.owner == self.checked.global_scope {
                self.line(&format!(
                    "[[maybe_unused]] static {} {}{{}};",
                    cpp_type(self.checked.binding_type(&binding.id)?),
                    self.names.bindings[binding.id.as_str()]
                ));
            }
        }
        self.line("");
        for name in self.checked.functions.keys().copied().collect::<Vec<_>>() {
            self.line(&format!("{};", self.function_signature(name)?));
        }
        for (name, definition) in &self.checked.definitions.clone() {
            let StmtKind::Function { body, .. } = &definition.kind else {
                unreachable!()
            };
            self.function = Some(name);
            self.line("");
            self.open(&self.function_signature(name)?);
            self.transfer_scope(|this| {
                this.prepare_argument_collection(body)?;
                this.private_entry(body)?;
                this.body(body)
            })?;
            if self.checked.function(name)?.result != ResultKind::Void {
                self.line("throw std::logic_error(\"checked non-void function fell through\");");
            }
            self.close("");
        }
        self.function = None;
        for (name, body, error_handler) in [
            (
                "script_exit_handler",
                self.checked.document.program.exit.as_ref(),
                false,
            ),
            (
                "script_error_handler",
                self.checked.document.program.err.as_ref(),
                true,
            ),
        ] {
            if let Some(body) = body {
                self.line("");
                self.open(&format!(
                    "static void {name}(const sash::Shutdown& shutdown)"
                ));
                self.line("last_status = shutdown.status;");
                if error_handler {
                    self.open("source_error_handler([&]()");
                }
                self.transfer_scope(|this| this.body(body))?;
                if error_handler {
                    self.close(");");
                }
                self.close("");
            }
        }
        self.line("");
        self.open("int script_main(int argc, char** argv)");
        self.line("program_argc = argc;");
        self.line("program_argv = argv;");
        let fds = self
            .checked
            .document
            .facts
            .source_fds
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        self.line(&format!(
            "return sash::run(argc > 0 ? argv[0] : \"sash-generated\", {{{fds}}},"
        ));
        self.indent += 1;
        self.open("[]() -> std::int64_t");
        self.transfer_scope(|this| this.body(&this.checked.document.program.body))?;
        self.line("return last_status;");
        self.close(",");
        self.line(&format!(
            "{}, {});",
            if self.checked.document.program.exit.is_some() {
                "script_exit_handler"
            } else {
                "nullptr"
            },
            if self.checked.document.program.err.is_some() {
                "script_error_handler"
            } else {
                "nullptr"
            }
        ));
        self.indent -= 1;
        self.close("");
        self.close(" // namespace sash_generated");
        self.line("");
        self.open("int main(int argc, char** argv)");
        self.line("return sash_generated::script_main(argc, argv);");
        self.close("");
        Ok(self.output)
    }

    fn admit(&self) -> Result<(), String> {
        let document = self.checked.document;
        ensure(
            document.validation.source_taint == TaintPolicy::Enforced
                && document.validation.ssa_taint == TaintPolicy::Enforced,
            "unsupported: bypassed taint admission",
        )?;
        for function in self.checked.functions.values() {
            ensure(
                function.scalars.defects.is_empty(),
                "contradictory checked scalar signature",
            )?;
            self.checked.signature(&function.name).map_err(|error| {
                self.locate(self.checked.definitions[function.name.as_str()], error)
            })?;
        }
        for call in self.checked.calls.values() {
            ensure(
                call.caller.as_deref() != Some(call.callee.as_str()),
                "unsupported: self-tail calls",
            )?;
        }
        for node in self.checked.tree.nodes.values() {
            match node {
                AnyNode::Stmt(stmt) => self
                    .admit_statement(stmt)
                    .map_err(|error| self.locate(stmt, error))?,
                AnyNode::Expr(expr) => match &expr.kind {
                    ExprKind::ParameterExpansion {
                        operator: Some(operator),
                        ..
                    } if !matches!(
                        operator.as_str(),
                        ":-" | ":?"
                            | ":~"
                            | "substring"
                            | "arrvals"
                            | "arrvals_default"
                            | "arrvals_abort"
                    ) =>
                    {
                        return self.unsupported(expr, "parameter operator")
                    }
                    _ => {}
                },
                AnyNode::Test(test) => match &test.kind {
                    TestKind::TestUnary { op, .. }
                        if !matches!(
                            op.as_str(),
                            "-n" | "-z" | "r?" | "i?" | "p?" | "g?" | "0?" | "cpath?"
                        ) && filesystem::file_test(op).is_none() =>
                    {
                        return self.unsupported(test, "test operator")
                    }
                    TestKind::TestBinary { op, .. }
                        if !matches!(
                            op.as_str(),
                            "==" | "!=" | "=" | "<" | ">" | "=~" | "-nt" | "-ot" | "-ef"
                        ) =>
                    {
                        return self.unsupported(test, "test operator")
                    }
                    _ => {}
                },
                AnyNode::Arith(arith) => {
                    if let Some(operation) = self.checked.operations.get(&id(arith)?) {
                        self.admit_state_operation(arith, operation)?;
                    }
                    if matches!(
                        arith.kind,
                        ArithKind::ArithAssign { .. } | ArithKind::ArithCompoundAssign { .. }
                    ) {
                        self.admit_write(arith)?;
                    }
                }
                AnyNode::Body(_) | AnyNode::Target(_) => {}
            }
        }
        ensure(
            document.facts.native_lowering.exiting_signals.is_empty(),
            "unsupported: signal handling needs a shared checkpoint plan",
        )?;
        for observation in &document.facts.native_lowering.observations {
            ensure(
                !matches!(
                    observation.fact,
                    ObservationKind::AttemptStart { .. } | ObservationKind::AttemptEnd { .. }
                ),
                "unsupported: ERR recovery attempts",
            )?;
        }
        Ok(())
    }

    fn admit_statement(&self, stmt: &Stmt) -> Result<(), String> {
        match &stmt.kind {
            StmtKind::Group { .. } => self.admit_header_group(stmt),
            StmtKind::Command {
                best_effort: true, ..
            } => self.unsupported(stmt, "ERR recovery attempts"),
            StmtKind::Declaration {
                keyword: DeclKeyword::Export,
                ..
            } => self.unsupported(stmt, "environment export"),
            StmtKind::Command { name, args, .. } => {
                let operation = self.checked.operation(id(stmt)?)?;
                match &operation.target {
                    CommandTarget::Builtin { builtin } => {
                        let spelling = match builtin {
                            Builtin::Echo => "echo",
                            Builtin::Write => "write",
                            Builtin::Noop => ":",
                            Builtin::Exit => "exit",
                            Builtin::Fail => "fail",
                            Builtin::Return => "return",
                            Builtin::Break => "break",
                            Builtin::Continue => "continue",
                            Builtin::Wait => "wait",
                            Builtin::Exec => "exec",
                            Builtin::Close => "close",
                            Builtin::Test => "[[",
                            Builtin::Attest => "attest",
                            Builtin::Unset => "unset",
                            Builtin::Len => "len",
                            Builtin::Strlen => "strlen",
                            Builtin::Keys => "keys",
                            Builtin::Join => "join",
                            Builtin::Toupper => "toupper",
                            Builtin::Tolower => "tolower",
                            Builtin::Basename => "basename",
                            Builtin::Dirname => "dirname",
                            Builtin::Cd => "cd",
                            Builtin::Argv => "argv",
                            Builtin::Slice => "slice",
                            Builtin::Glob => "glob",
                            Builtin::Rglob => "rglob",
                            Builtin::Match => "match",
                            Builtin::MatchAll => "matchall",
                            Builtin::Read => match operation.name.as_str() {
                                "read" => "read",
                                "readline" => "readline",
                                _ => return Err("reader identity/spelling disagreement".into()),
                            },
                            Builtin::Sub => "sub",
                            Builtin::Gsub => "gsub",
                            _ => return self.unsupported(stmt, &format!("builtin {:?}", builtin)),
                        };
                        ensure(
                            operation.name == spelling,
                            "builtin identity/spelling disagreement",
                        )
                    }
                    CommandTarget::Intrinsic { denotation } => {
                        let (expected, verdict) = match literal(name)? {
                            "arg" | "getenv" => (
                                Denotation::String,
                                (args.len() == 1).then_some(IntrinsicVerdict::Presence),
                            ),
                            "argc" | "status" | "getcpid" | "waitstatus" => (Denotation::Int, None),
                            "getcwd" => (Denotation::String, None),
                            "mkdtemp" => (Denotation::String, Some(IntrinsicVerdict::Creation)),
                            other => {
                                return self.unsupported(stmt, &format!("intrinsic {other:?}"))
                            }
                        };
                        ensure(
                            *denotation == expected && operation.intrinsic_verdict == verdict,
                            "intrinsic denotation/result disagreement",
                        )
                    }
                    CommandTarget::Function {} | CommandTarget::External {} => Ok(()),
                }
            }
            _ => Ok(()),
        }
    }

    fn function_signature(&self, name: &str) -> Result<String, String> {
        let function = self.checked.function(name)?;
        let result = match function.result {
            ResultKind::Void => "void",
            ResultKind::Status => "SourceStatus",
            ResultKind::Int => "std::int64_t",
        };
        let mut arguments = Vec::new();
        if self.function_needs_arguments(name)? {
            arguments.push("const std::vector<std::string>& arguments".to_owned());
        }
        for (index, slot) in self
            .checked
            .signature(name)?
            .slots
            .iter()
            .take(self.checked.signature(name)?.arity)
            .enumerate()
        {
            let ty = slot
                .as_ref()
                .ok_or_else(|| format!("unknown slot type in {name:?}"))?;
            arguments.push(format!(
                "[[maybe_unused]] {}& slot{index}",
                cpp_type(ValueType::from_collection(ty))
            ));
        }
        Ok(format!(
            "[[maybe_unused]] static {result} {}({})",
            self.function_name(name)?,
            arguments.join(", ")
        ))
    }

    fn function_name(&self, name: &str) -> Result<String, String> {
        self.names
            .functions
            .get(name)
            .cloned()
            .ok_or_else(|| format!("unknown function {name:?}"))
    }

    fn function_needs_arguments(&self, name: &str) -> Result<bool, String> {
        Ok(!matches!(
            self.checked.function(name)?.scalars.arity,
            Arity::Fixed { min: 0, max: 0 }
        ))
    }

    fn private_entry(&mut self, body: &Body) -> Result<(), String> {
        let scope = self.checked.node_scope(id(body)?)?.id;
        for binding in self
            .checked
            .bindings
            .values()
            .copied()
            .filter(|binding| binding.owner == scope)
            .collect::<Vec<_>>()
        {
            self.line(&format!(
                "[[maybe_unused]] {} {}{{}};",
                cpp_type(self.checked.binding_type(&binding.id)?),
                self.names.bindings[binding.id.as_str()]
            ));
        }
        Ok(())
    }

    fn reference(&self, node: u64) -> Result<(String, ValueType), String> {
        let reference = &self.checked.reference(node)?.reference;
        let ty = match reference {
            BindingRef::Ordinary { binding } if self.predicate_types.contains_key(binding) => {
                self.predicate_types[binding]
            }
            _ => self.checked.reference_type(reference)?,
        };
        let name = match reference {
            BindingRef::Ordinary { binding } => self.names.bindings[binding.as_str()].clone(),
            BindingRef::Slot { index, .. } => format!("slot{index}"),
            BindingRef::Arguments { owner } => {
                ensure(
                    matches!(&self.checked.scope(*owner)?.owner,
                        ScopeKind::Function { name } if Some(name.as_str()) == self.function),
                    "argument collection owner disagreement",
                )?;
                "source_arguments".to_owned()
            }
        };
        Ok((name, ty))
    }

    fn body(&mut self, body: &Body) -> Result<(), String> {
        for stmt in body.statements() {
            self.statement(stmt, Use::Statement)?;
        }
        Ok(())
    }

    fn return_kind(&self) -> Result<ResultKind, String> {
        if self.anonymous_body {
            Ok(ResultKind::Void)
        } else {
            Ok(self
                .checked
                .function(self.function.ok_or("return outside a function")?)?
                .result)
        }
    }

    fn line(&mut self, text: &str) {
        for line in text.lines() {
            self.output.push_str(&"    ".repeat(self.indent));
            self.output.push_str(line);
            self.output.push('\n');
        }
        if text.is_empty() {
            self.output.push('\n');
        }
    }

    fn open(&mut self, head: &str) {
        self.line(&format!("{head} {{"));
        self.indent += 1;
    }
    fn close(&mut self, suffix: &str) {
        self.indent -= 1;
        self.line(&format!("}}{suffix}"));
    }

    fn temp_name(&mut self) -> String {
        loop {
            let name = format!("temp{}", self.next_temp);
            self.next_temp += 1;
            if self.names.reserve(&name) {
                return name;
            }
        }
    }

    fn temp(&mut self, expression: &str) -> String {
        let name = self.temp_name();
        self.line(&format!("[[maybe_unused]] auto {name} = {expression};"));
        name
    }

    fn expression_block<F>(&mut self, result: &str, body: F) -> Result<String, String>
    where
        F: FnOnce(&mut Self) -> Result<String, String>,
    {
        let parent = std::mem::take(&mut self.output);
        let indent = self.indent;
        self.indent = 1;
        let value = body(self);
        if self.output.is_empty() || value.is_err() {
            self.output = parent;
            self.indent = indent;
            return value;
        }
        let value = value?;
        self.line(&format!("return {value};"));
        let inner = std::mem::replace(&mut self.output, parent);
        self.indent = indent;
        Ok(format!("[&]() -> {result} {{\n{inner}}}()"))
    }

    fn unsupported<K, T>(&self, node: &crate::wire::Node<K>, feature: &str) -> Result<T, String> {
        Err(self.locate(node, format!("unsupported: {feature}")))
    }

    fn locate<K>(&self, node: &crate::wire::Node<K>, error: String) -> String {
        if error.contains(", node ") {
            return error;
        }
        let location = match &node.origin {
            Origin::Exact {
                start_line,
                start_column,
                ..
            } => format!("{start_line}:{start_column}"),
            Origin::Enclosing { line, column } => format!("{line}:{column} (enclosing)"),
            Origin::Generated {} => "generated".to_owned(),
        };
        format!("{error} at {location}, node {:?}", node.id)
    }

    fn admit_write(&self, arith: &Arith) -> Result<(), String> {
        for parent in self.checked.tree.ancestors(id(arith)?) {
            match self.checked.tree.get(parent)? {
                AnyNode::Arith(Arith {
                    kind: ArithKind::ArithParen { .. } | ArithKind::ArithComma { .. },
                    ..
                }) => {}
                AnyNode::Stmt(Stmt {
                    kind: StmtKind::ArithTest { .. },
                    ..
                }) => return Ok(()),
                AnyNode::Expr(Expr {
                    kind: ExprKind::Arithmetic { expression },
                    ..
                }) if expression.id == arith.id => {
                    let owner = self.checked.tree.ancestors(parent).next();
                    if owner
                        .and_then(|owner| self.checked.operations.get(&owner))
                        .is_some_and(|operation| {
                            matches!(
                                operation.target,
                                CommandTarget::Builtin {
                                    builtin: Builtin::Attest
                                }
                            )
                        })
                    {
                        return Ok(());
                    }
                    break;
                }
                _ => break,
            }
        }
        self.unsupported(arith, "arithmetic mutation used as a value")
    }
}

fn cpp_type(ty: ValueType) -> String {
    let element = match ty.scalar {
        Scalar::String => "std::string",
        Scalar::Int => "std::int64_t",
    };
    match ty.collection {
        None => element.into(),
        Some(CollectionKind::Array) => format!("sash::Array<{element}>"),
        Some(CollectionKind::Map) => format!("sash::Map<{element}>"),
    }
}

fn number(value: i64) -> String {
    if value == i64::MIN {
        "(-INT64_C(9223372036854775807) - INT64_C(1))".into()
    } else {
        format!("INT64_C({value})")
    }
}

fn string(value: &str) -> String {
    let mut escaped = String::new();
    for byte in value.bytes() {
        match byte {
            b'\\' => escaped.push_str("\\\\"),
            b'"' => escaped.push_str("\\\""),
            b' '..=b'~' => escaped.push(char::from(byte)),
            _ => escaped.push_str(&format!("\\{byte:03o}")),
        }
    }
    format!("std::string(\"{escaped}\", {})", value.len())
}

fn text(value: &str, scalar: Scalar) -> String {
    match scalar {
        Scalar::String => value.to_owned(),
        Scalar::Int => format!("std::to_string({value})"),
    }
}
