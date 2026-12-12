use super::*;
use std::collections::BTreeSet;

fn redirect_fd(redirect: &Redirect) -> u32 {
    redirect.fd.unwrap_or(match redirect.op {
        RedirectOp::Read | RedirectOp::DupInput | RedirectOp::ReadWrite => 0,
        RedirectOp::Write | RedirectOp::Append | RedirectOp::DupOutput => 1,
    })
}

impl Emitter<'_> {
    pub(super) fn statement(&mut self, stmt: &Stmt, usage: Use) -> Result<Option<String>, String> {
        if matches!(stmt.kind, StmtKind::Command { .. }) {
            self.begin_construction(id(stmt)?)?;
        }
        let result = if usage == Use::Forward && self.return_kind()? == ResultKind::Status {
            self.forward_status(stmt)
        } else {
            self.statement_inner(stmt, usage)
        };
        result.map_err(|error| self.locate(stmt, error))
    }

    fn forward_status(&mut self, stmt: &Stmt) -> Result<Option<String>, String> {
        let truth = self
            .statement_inner(stmt, Use::Condition)?
            .ok_or("forwarded status has no condition")?;
        Ok(Some(
            self.temp(&format!("SourceStatus{{last_status, {truth}}}")),
        ))
    }

    fn statement_inner(&mut self, stmt: &Stmt, usage: Use) -> Result<Option<String>, String> {
        match &stmt.kind {
            StmtKind::Assignment {
                op, index, value, ..
            } => self.assign(id(stmt)?, *op, index.as_ref(), value, usage),
            StmtKind::Declaration {
                keyword,
                r#type,
                flags,
                assignments,
            } => {
                ensure(
                    usage == Use::Statement
                        && matches!(keyword, DeclKeyword::Declare | DeclKeyword::Readonly),
                    "unsupported: declaration context or modifier",
                )?;
                ensure(
                    flags
                        .iter()
                        .all(|flag| matches!(flag.as_str(), "-a" | "-A" | "-r")),
                    "unsupported: declaration flags",
                )?;
                for target in assignments {
                    let (_, ty) = self.reference(id(target)?)?;
                    let expected = match flags.as_slice() {
                        [] => None,
                        [flag] if flag == "-r" && *keyword == DeclKeyword::Readonly => None,
                        [flag] if flag == "-a" => Some(CollectionKind::Array),
                        [flag] if flag == "-A" => Some(CollectionKind::Map),
                        _ => return Err("declaration has contradictory flags".into()),
                    };
                    ensure(
                        ty.scalar == *r#type && ty.collection == expected,
                        "declaration/type disagreement",
                    )?;
                    let DeclTargetKind::DeclarationTarget { value, .. } = &target.kind;
                    if let Some(value) = value {
                        self.assign(id(target)?, AssignOp::Set, None, value, Use::Statement)?;
                    }
                }
                Ok(None)
            }
            StmtKind::Command { args, .. } => self.command(stmt, args, usage),
            StmtKind::If {
                condition,
                then,
                elifs,
                r#else,
            } => {
                ensure(
                    usage == Use::Statement,
                    "unsupported: consumed compound statement",
                )?;
                let condition = self.if_condition(condition)?;
                self.open(&format!("if ({condition})"));
                self.body(then)?;
                self.close("");
                for clause in elifs {
                    self.open("else");
                    let condition = self.if_condition(&clause.condition)?;
                    self.open(&format!("if ({condition})"));
                    self.body(&clause.body)?;
                    self.close("");
                }
                if let Some(body) = r#else {
                    self.open("else");
                    self.body(body)?;
                    self.close("");
                }
                for _ in elifs {
                    self.close("");
                }
                self.line("last_status = 0;");
                Ok(None)
            }
            StmtKind::While {
                until,
                condition,
                body,
            } => {
                ensure(usage == Use::Statement, "unsupported: consumed loop")?;
                self.while_loop(id(stmt)?, *until, condition, body)?;
                Ok(None)
            }
            StmtKind::CFor {
                init,
                condition,
                update,
                body,
            } => {
                ensure(
                    usage == Use::Statement,
                    "unsupported: consumed C-style loop",
                )?;
                self.c_for_loop(id(stmt)?, init, condition, update, body)?;
                Ok(None)
            }
            StmtKind::For { words, body, .. } => {
                ensure(usage == Use::Statement, "unsupported: consumed word loop")?;
                self.for_loop(stmt, words, body)?;
                Ok(None)
            }
            StmtKind::Case { op, value, items } => {
                ensure(usage == Use::Statement, "consumed dispatch")?;
                self.dispatch(op, value, items)?;
                Ok(None)
            }
            StmtKind::Suppressed { statement } => {
                ensure(usage == Use::Statement, "discarded result has a consumer")?;
                self.statement(statement, Use::Discard)?;
                Ok(None)
            }
            StmtKind::Negated { statement } => self.negated(statement, usage),
            StmtKind::Pipeline {
                negated: true,
                commands,
            } if commands.len() == 1 => self.negated(&commands[0], usage),
            StmtKind::Pipeline { negated, commands } => {
                ensure(!negated, "unsupported: whole-pipeline negation")?;
                ensure(commands.len() >= 2, "unsupported: degenerate pipeline")?;
                if let Some(verdict_joins) = self.checked.reader_pipeline(commands)? {
                    return self.reader_pipeline(commands, verdict_joins, usage);
                }
                let stages = self.pipeline_stages(commands)?;
                let result = self.temp(&format!("sash::try_run_stages({stages})"));
                self.process_result(&result, usage)
            }
            StmtKind::ReturnProducer { statement } => {
                ensure(
                    !self.job,
                    "unsupported: return across a background boundary",
                )?;
                ensure(
                    usage == Use::Statement,
                    "return forwarding in a consumed context",
                )?;
                let expected = self.return_kind()?;
                let value = self.statement(statement, Use::Forward)?;
                if self.anonymous_body && value.is_some() {
                    return self.unsupported(stmt, "result-bearing anonymous return");
                }
                ensure(
                    value.is_some() == (expected != ResultKind::Void),
                    "return forwarding result disagrees",
                )?;
                self.source_return(value.as_deref());
                Ok(None)
            }
            StmtKind::ArithTest { expression } => {
                let value = self.arithmetic(expression)?;
                if usage == Use::Condition {
                    let result = self.temp(&format!("{value} != 0"));
                    self.line(&format!("last_status = {result} ? 0 : 1;"));
                    Ok(Some(result))
                } else {
                    ensure(
                        usage == Use::Statement,
                        "unsupported: arithmetic result context",
                    )?;
                    self.discard_arithmetic(value);
                    Ok(None)
                }
            }
            StmtKind::Redirected {
                statement,
                redirects,
            } => self.redirected(stmt, statement, redirects, usage),
            StmtKind::Function { .. } => {
                ensure(usage == Use::Statement, "consumed function definition")?;
                Ok(None)
            }
            StmtKind::List { op, left, right } => {
                if *op == ListOp::Background {
                    return self.background(left, usage);
                }
                ensure(
                    usage != Use::Forward,
                    "unsupported: logical forwarding outside a status function",
                )?;
                let left = self
                    .statement(left, Use::Condition)?
                    .ok_or("logical guard has no result")?;
                let result = self.temp(&left);
                let condition = if *op == ListOp::And {
                    left
                } else {
                    format!("!({left})")
                };
                self.open(&format!("if ({condition})"));
                let right = self.statement(right, usage)?;
                if usage == Use::Condition {
                    self.line(&format!(
                        "{result} = {};",
                        right.ok_or("logical tail has no result")?
                    ));
                }
                self.close("");
                Ok((usage == Use::Condition).then_some(result))
            }
            StmtKind::Group { .. } => self.unsupported(stmt, "statement"),
        }
    }

    fn negated(&mut self, statement: &Stmt, usage: Use) -> Result<Option<String>, String> {
        ensure(usage == Use::Condition, "unsupported: unconsumed negation")?;
        let condition = self
            .statement(statement, Use::Condition)?
            .ok_or("negated statement has no result")?;
        Ok(Some(self.negate_condition(&condition)))
    }

    pub(super) fn negate_condition(&mut self, condition: &str) -> String {
        let negated = self.temp(&format!("!({condition})"));
        self.line(&format!("last_status = {negated} ? 0 : 1;"));
        negated
    }

    fn assign(
        &mut self,
        node: u64,
        op: AssignOp,
        index: Option<&Expr>,
        value: &Expr,
        usage: Use,
    ) -> Result<Option<String>, String> {
        self.begin_construction(node)?;
        let (target, ty) = self.reference(node)?;
        if usage == Use::Condition {
            ensure(
                op == AssignOp::Set && index.is_none() && ty == ValueType::STRING,
                "unsupported: capture-condition target",
            )?;
            let ExprKind::CommandSubstitution { body } = &value.kind else {
                return self.unsupported(value, "non-capture condition binding");
            };
            let captured = self.capture(value, body, Use::Condition)?;
            ensure(
                captured.scalar == Scalar::String,
                "capture condition is not a stdout value",
            )?;
            let condition = captured
                .condition
                .ok_or("capture has no condition result")?;
            self.line(&format!("{target} = std::move({});", captured.value));
            return Ok(Some(condition));
        }
        ensure(usage == Use::Statement, "assignment is resultless")?;
        if let Some(index) = index {
            let mut index = self.index(index, ty.collection.ok_or("indexed scalar assignment")?)?;
            if op != AssignOp::Set {
                self.retain(&mut index, "cell_index");
            }
            let current = Value::ordered(format!("sash::cell({target}, {index})"));
            let value = self.next_value(std::slice::from_mut(&mut index), |this| {
                this.updated_value(op, current, value, ty.scalar)
            })?;
            let mut operands = [index, value];
            self.sequence_operands(&mut operands);
            self.line(&format!(
                "sash::set_cell({target}, {}, {});",
                operands[0], operands[1]
            ));
        } else if ty.collection.is_some() {
            ensure(
                op == AssignOp::Set
                    || (op == AssignOp::Append && ty.collection == Some(CollectionKind::Array)),
                "unsupported: whole-collection compound assignment",
            )?;
            let batch = self.collection_value(value, ty)?;
            if op == AssignOp::Append {
                self.line(&format!(
                    "sash::append_batch({target}, std::move({batch}));"
                ));
            } else {
                self.line(&format!("{target}.swap({batch});"));
            }
        } else {
            let expression = self.scalar_assignment(&target, op, value, ty.scalar)?;
            self.line(&format!("{expression};"));
        }
        Ok(None)
    }

    pub(super) fn scalar_assignment(
        &mut self,
        target: &str,
        op: AssignOp,
        value: &Expr,
        scalar: Scalar,
    ) -> Result<String, String> {
        let value = self.updated_value(op, Value::read(target.to_owned()), value, scalar)?;
        Ok(format!("{target} = {value}"))
    }

    fn updated_value(
        &mut self,
        op: AssignOp,
        mut current: Value,
        value: &Expr,
        scalar: Scalar,
    ) -> Result<Value, String> {
        let operator = match op {
            AssignOp::Set => return self.assignment_value(value, scalar),
            AssignOp::Append if scalar == Scalar::String => None,
            AssignOp::Append | AssignOp::Add => Some(BinaryOp::Add),
            AssignOp::Sub => Some(BinaryOp::Sub),
            AssignOp::Mul => Some(BinaryOp::Mul),
            AssignOp::Div => Some(BinaryOp::Div),
            AssignOp::Mod => Some(BinaryOp::Mod),
            AssignOp::Pow => Some(BinaryOp::Pow),
            AssignOp::Shl => Some(BinaryOp::Shl),
            AssignOp::Shr => Some(BinaryOp::Shr),
            AssignOp::BitAnd => Some(BinaryOp::BitAnd),
            AssignOp::BitOr => Some(BinaryOp::BitOr),
            AssignOp::BitXor => Some(BinaryOp::BitXor),
        };
        ensure(
            operator.is_none() || scalar == Scalar::Int,
            "arithmetic assignment target is not integer typed",
        )?;
        let right = self.next_value(std::slice::from_mut(&mut current), |this| {
            this.assignment_value(value, scalar)
        })?;
        let mut operands = [current, right];
        self.sequence_operands(&mut operands);
        let [left, right] = &operands;
        let expression = match operator {
            Some(operator) => expressions::binary(operator, left, right),
            None => format!("({left} + {right})"),
        };
        Ok(Value::ordered(expression))
    }

    fn for_loop(&mut self, stmt: &Stmt, words: &[Expr], body: &Body) -> Result<(), String> {
        let (target, ty) = self.reference(id(stmt)?)?;
        let checked = self
            .checked
            .for_bindings
            .get(&id(stmt)?)
            .ok_or("missing checked loop binding")?;
        ensure(
            ty.collection.is_none() && ty.scalar == **checked,
            "loop binding/type disagreement",
        )?;
        let (values, scalar) = if let Some((collection, collection_type)) = self.key_loop(words)? {
            if collection_type.collection != Some(CollectionKind::Map) {
                return self.unsupported(stmt, "non-map keys loop");
            }
            let snapshot = self.temp(&format!("sash::snapshot_keys({collection})"));
            (format!("sash::values({snapshot})"), Scalar::String)
        } else {
            self.for_values(words)?
        };
        let entry = self.names.generated("loop_value");
        self.open(&format!("for (const auto& {entry} : {values})"));
        let value = if ty.scalar == Scalar::String {
            text(&entry, scalar)
        } else {
            ensure(scalar == Scalar::Int, "integer binder for string values")?;
            entry
        };
        self.line(&format!("{target} = {value};"));
        self.loop_body(id(stmt)?, body)?;
        self.close("");
        self.finish_loop(id(stmt)?);
        Ok(())
    }

    fn key_loop(&self, words: &[Expr]) -> Result<Option<(String, ValueType)>, String> {
        let [Expr {
            kind: ExprKind::CommandSubstitution { body },
            ..
        }] = words
        else {
            return Ok(None);
        };
        let [command] = body.statements() else {
            return Ok(None);
        };
        let StmtKind::Command { args, .. } = &command.kind else {
            return Ok(None);
        };
        if self.checked.operation(id(command)?)?.name != "keys" {
            return Ok(None);
        }
        let [collection] = args.as_slice() else {
            return Err("key loop has invalid arity".into());
        };
        Ok(Some(self.reference(id(collection)?)?))
    }

    fn command(
        &mut self,
        node: &Stmt,
        args: &[Expr],
        usage: Use,
    ) -> Result<Option<String>, String> {
        let operation = self.checked.operation(id(node)?)?;
        match &operation.target {
            CommandTarget::Function {} => {
                let (value, kind) = self.function_call(node, args)?;
                self.call_result(node, value, kind, usage)
            }
            CommandTarget::External {} => {
                let words = self.words(args)?;
                self.external(&operation.name, &words, usage)
            }
            CommandTarget::Builtin { builtin } => self.builtin(node, *builtin, args, usage),
            CommandTarget::Intrinsic { .. } => {
                self.unsupported(node, "intrinsic in statement position")
            }
        }
    }

    pub(super) fn function_call(
        &mut self,
        node: &Stmt,
        args: &[Expr],
    ) -> Result<(Option<String>, ResultKind), String> {
        let (invocation, result) = self.prepare_function_call(node, args, false)?;
        Ok(self.invoke_function_call(&invocation, result))
    }

    fn prepare_function_call(
        &mut self,
        node: &Stmt,
        args: &[Expr],
        retain_arguments: bool,
    ) -> Result<(String, ResultKind), String> {
        let call = *self
            .checked
            .calls
            .get(&id(node)?)
            .ok_or("missing checked function call")?;
        let positions: BTreeSet<_> = call.arguments.iter().map(|arg| arg.position).collect();
        ensure(
            positions.len() == call.arguments.len() && positions.iter().all(|i| *i < args.len()),
            "collection argument positions disagree with command",
        )?;
        let scalar_args = || {
            args.iter()
                .enumerate()
                .filter_map(|(index, arg)| (!positions.contains(&index)).then_some(arg))
        };
        let expands = scalar_args().any(collections::expands_word);
        let mut words = self.words(scalar_args())?;
        if retain_arguments {
            self.retain(&mut words, "call_arguments");
        }
        let scalar_count = args.len() - positions.len();
        let function = self.checked.function(&call.callee)?;
        match (expands, &function.scalars.arity) {
            (false, Arity::Fixed { min, max }) => ensure(
                (*min..=*max).contains(&scalar_count),
                "scalar call arity disagrees",
            )?,
            (false, Arity::Variadic { floor }) => {
                ensure(scalar_count >= *floor, "variadic call arity disagrees")?
            }
            (true, _) => {}
        }
        let mut arguments = Vec::new();
        if self.function_needs_arguments(&call.callee)? {
            arguments.push(words.into_code());
        } else if scalar_count != 0 {
            self.line(&format!("(void)({words});"));
        }
        for argument in &call.arguments {
            arguments.push(
                self.reference(
                    argument
                        .source
                        .node
                        .ok_or("collection operand has no source node")?,
                )?
                .0,
            );
        }
        let invocation = format!(
            "::sash_generated::{}({})",
            self.function_name(&call.callee)?,
            arguments.join(", ")
        );
        Ok((invocation, function.result))
    }

    fn invoke_function_call(
        &mut self,
        invocation: &str,
        result: ResultKind,
    ) -> (Option<String>, ResultKind) {
        if result == ResultKind::Void {
            self.line(&format!("{invocation};"));
            (None, result)
        } else {
            let value = self.temp(invocation);
            let status = if result == ResultKind::Status {
                format!("{value}.status")
            } else {
                value.clone()
            };
            self.line(&format!("last_status = {status};"));
            (Some(value), result)
        }
    }

    fn call_result(
        &self,
        node: &Stmt,
        value: Option<String>,
        kind: ResultKind,
        usage: Use,
    ) -> Result<Option<String>, String> {
        match usage {
            Use::Statement => {
                ensure(
                    kind == ResultKind::Void,
                    "unconsumed non-void function call",
                )?;
                Ok(None)
            }
            Use::Discard => {
                ensure(kind != ResultKind::Void, "discard on a void call")?;
                Ok(None)
            }
            Use::Condition => {
                ensure(
                    kind == ResultKind::Status,
                    "condition requires a status function",
                )?;
                Ok(Some(format!(
                    "{}.truth",
                    value.ok_or("status function has no value")?
                )))
            }
            Use::Forward => {
                if self.return_kind()? != kind {
                    return self.unsupported(node, "mismatched return forwarding");
                }
                Ok(value)
            }
        }
    }

    fn external(&mut self, name: &str, words: &str, usage: Use) -> Result<Option<String>, String> {
        let result = self.temp(&format!("sash::try_execute({}, {words})", string(name)));
        self.process_result(&result, usage)
    }

    pub(super) fn process_result(
        &mut self,
        result: &str,
        usage: Use,
    ) -> Result<Option<String>, String> {
        self.checked_result(result, &format!("sash::outcome_status({result})"), usage)
    }

    pub(super) fn checked_result(
        &mut self,
        result: &str,
        status: &str,
        usage: Use,
    ) -> Result<Option<String>, String> {
        self.line(&format!("last_status = {status};"));
        if usage == Use::Statement {
            self.line(&format!("sash::check({result});"));
        }
        Ok(match usage {
            Use::Condition => Some(self.temp("last_status == 0")),
            Use::Forward => Some(self.temp("last_status")),
            Use::Statement | Use::Discard => None,
        })
    }

    fn background(&mut self, statement: &Stmt, usage: Use) -> Result<Option<String>, String> {
        ensure(
            matches!(usage, Use::Statement | Use::Discard),
            "unsupported: consumed background job",
        )?;
        self.line(
            "last_child_pid = sash::spawn({\"background\", [&](\
                   [[maybe_unused]] const sash::StageContext& job) -> std::int64_t {",
        );
        self.indent += 1;
        self.line("SourceTransfer pending;");
        let parent_loops = std::mem::take(&mut self.loops);
        let parent_reader = self.reader.take();
        let parent_depth = std::mem::take(&mut self.reader_depth);
        let parent_job = std::mem::replace(&mut self.job, true);
        let result = self.statement(statement, usage);
        self.loops = parent_loops;
        self.reader = parent_reader;
        self.reader_depth = parent_depth;
        self.job = parent_job;
        result?;
        self.line("return last_status;");
        self.indent -= 1;
        self.line("}});");
        Ok(None)
    }

    pub(super) fn pipeline_stages(&mut self, commands: &[Stmt]) -> Result<String, String> {
        ensure(!commands.is_empty(), "pipeline has no producer")?;
        let stages = self.temp("std::vector<sash::Stage>{}");
        for command in commands {
            let (command, mark) = stage_parts(command);
            let (command, redirects) = match &command.kind {
                StmtKind::Redirected {
                    statement,
                    redirects,
                } => (statement.as_ref(), redirects.as_slice()),
                _ => (command, &[][..]),
            };
            let StmtKind::Command { args, .. } = &command.kind else {
                return self.unsupported(command, "parent-reader pipeline stage");
            };
            let operation = self.checked.operation(id(command)?)?;
            self.line(&format!(
                "{stages}.push_back({{{}, [&](\
                 [[maybe_unused]] const sash::StageContext& stage) -> std::int64_t {{",
                string(&operation.name)
            ));
            self.indent += 1;
            self.pipeline_stage(command, args, redirects)
                .map_err(|error| self.locate(command, error))?;
            self.indent -= 1;
            self.line(&format!("}}, sash::StageMark::{mark}}});"));
        }
        Ok(stages)
    }

    fn apply_stage_redirects(&mut self, redirects: &[Redirect]) -> Result<(), String> {
        for redirect in redirects {
            let value = self.redirect_value(redirect)?;
            self.line(&format!("stage.redirect({value});"));
        }
        Ok(())
    }

    fn pipeline_stage(
        &mut self,
        node: &Stmt,
        args: &[Expr],
        redirects: &[Redirect],
    ) -> Result<(), String> {
        let operation = self.checked.operation(id(node)?)?;
        match operation.target {
            CommandTarget::External {} => {
                let mut words = self.words(args)?;
                if !redirects.is_empty() {
                    self.retain(&mut words, "stage_arguments");
                }
                self.apply_stage_redirects(redirects)?;
                self.line(&format!(
                    "stage.exec({}, {words});",
                    string(&operation.name)
                ));
            }
            CommandTarget::Function {} => {
                let (invocation, kind) =
                    self.prepare_function_call(node, args, !redirects.is_empty())?;
                self.apply_stage_redirects(redirects)?;
                let (value, kind) = self.invoke_function_call(&invocation, kind);
                match kind {
                    ResultKind::Void => self.line("return 0;"),
                    ResultKind::Status => self.line(&format!(
                        "return {}.status;",
                        value.ok_or("stage has no status")?
                    )),
                    ResultKind::Int => {
                        return Err("integer function cannot supply a stage status".into())
                    }
                }
            }
            CommandTarget::Builtin {
                builtin: builtin @ (Builtin::Echo | Builtin::Write | Builtin::Noop),
            } => {
                let mut words = self.words(args)?;
                if !redirects.is_empty() {
                    self.retain(&mut words, "stage_arguments");
                }
                self.apply_stage_redirects(redirects)?;
                self.output_command(builtin, &words, Use::Discard)?;
                self.line("return last_status;");
            }
            CommandTarget::Builtin { .. } | CommandTarget::Intrinsic { .. } => {
                return self.unsupported(node, "builtin or parent-reader pipeline stage")
            }
        }
        Ok(())
    }

    fn builtin(
        &mut self,
        node: &Stmt,
        builtin: Builtin,
        args: &[Expr],
        usage: Use,
    ) -> Result<Option<String>, String> {
        match builtin {
            Builtin::Echo | Builtin::Write | Builtin::Noop => {
                let words = self.words(args)?;
                self.output_command(builtin, &words, usage)
            }
            Builtin::Match | Builtin::MatchAll => self.regex_command(node, builtin, args, usage),
            Builtin::Read => self.reader_command(node, args, usage),
            Builtin::Argv | Builtin::Slice | Builtin::Keys => {
                self.collection_fill(node, builtin, args, usage)
            }
            Builtin::Cd => self.chdir_command(node, args, usage),
            Builtin::Glob | Builtin::Rglob => self.select_command(node, builtin, args, usage),
            Builtin::Wait => {
                let value = self.wait_word(args)?;
                self.call_result(node, Some(value), ResultKind::Int, usage)
            }
            Builtin::Close => {
                let [fd] = args else {
                    return Err("close requires one descriptor".into());
                };
                let fd = literal(fd)?
                    .parse::<i32>()
                    .map_err(|_| "close requires a literal descriptor")?;
                ensure(fd >= 0, "negative close descriptor")?;
                ensure(
                    self.checked.document.facts.source_fds.contains(&fd),
                    "close operand is absent from source descriptor inventory",
                )?;
                let result = self.temp(&format!("sash::try_close({fd})"));
                self.checked_result(&result, &format!("{result}.status"), usage)
            }
            Builtin::Exec if args.is_empty() => self.persistent_redirects(&[], usage),
            Builtin::Exec => self.replacing_exec(node, args, &[], usage),
            Builtin::Exit | Builtin::Fail => {
                ensure(
                    usage == Use::Statement,
                    "unsupported: consumed terminal operation",
                )?;
                let value = match args {
                    [] => Value::retained(number(if builtin == Builtin::Fail { 1 } else { 0 })),
                    [arg] => self.integer_operand(arg)?,
                    _ => return Err("terminal operation has invalid arity".into()),
                };
                self.line(&format!(
                    "sash::{}_program({value});",
                    if builtin == Builtin::Exit {
                        "exit"
                    } else {
                        "fail"
                    }
                ));
                Ok(None)
            }
            Builtin::Return => {
                ensure(
                    !self.job,
                    "unsupported: return across a background boundary",
                )?;
                ensure(usage == Use::Statement, "unsupported: consumed return")?;
                if self.anonymous_body && !args.is_empty() {
                    return self.unsupported(node, "result-bearing anonymous return");
                }
                let result = self.return_kind()?;
                match args {
                    [] => {
                        ensure(
                            result == ResultKind::Void,
                            "bare return in non-void function",
                        )?;
                        self.line("last_status = 0;");
                        self.source_return(None);
                    }
                    [arg] => {
                        ensure(result != ResultKind::Void, "value return in void function")?;
                        let value = self.integer_operand(arg)?;
                        self.line(&format!("last_status = {value};"));
                        self.source_return(Some("last_status"));
                    }
                    _ => return Err("return has invalid arity".into()),
                }
                Ok(None)
            }
            Builtin::Break | Builtin::Continue => {
                ensure(
                    usage == Use::Statement,
                    "unsupported: consumed loop transfer",
                )?;
                self.loop_transfer(node, builtin)?;
                Ok(None)
            }

            Builtin::Test => {
                let [Expr {
                    kind: ExprKind::Test { expression },
                    ..
                }] = args
                else {
                    return Err("test command has invalid arguments".into());
                };
                let result = self.test(expression)?;
                self.line(&format!("last_status = {result} ? 0 : 1;"));
                match usage {
                    Use::Condition => Ok(Some(result)),
                    Use::Discard => Ok(None),
                    Use::Statement | Use::Forward => {
                        self.unsupported(node, "unconsumed or forwarded test")
                    }
                }
            }
            Builtin::Attest => self.attest(node, args, usage),
            Builtin::Unset => {
                ensure(usage == Use::Statement, "unsupported: consumed unset")?;
                for arg in args {
                    let (name, ty) = self.reference(id(arg)?)?;
                    if let ExprKind::Subscript { index, .. } = &arg.kind {
                        let index =
                            self.index(index, ty.collection.ok_or("unset cell in scalar")?)?;
                        self.line(&format!("sash::unset({name}, {index});"));
                    } else {
                        ensure(
                            matches!(arg.kind, ExprKind::Literal { .. }) && ty.collection.is_some(),
                            "unset target is not a collection or cell",
                        )?;
                        self.line(&format!("{name}.clear();"));
                    }
                }
                Ok(None)
            }
            _ => self.unsupported(node, &format!("builtin {builtin:?} in statement position")),
        }
    }

    fn output_command(
        &mut self,
        builtin: Builtin,
        words: &str,
        usage: Use,
    ) -> Result<Option<String>, String> {
        if builtin == Builtin::Noop {
            self.line(&format!("(void)({words});"));
            self.line("last_status = 0;");
        } else {
            self.line(&format!(
                "emit_words({words}, {}, {});",
                builtin == Builtin::Echo,
                usage == Use::Statement
            ));
        }
        Ok(match usage {
            Use::Condition => Some(self.temp("last_status == 0")),
            Use::Forward => Some(self.temp("last_status")),
            Use::Statement | Use::Discard => None,
        })
    }

    fn redirected(
        &mut self,
        node: &Stmt,
        inner: &Stmt,
        redirects: &[Redirect],
        usage: Use,
    ) -> Result<Option<String>, String> {
        if matches!(inner.kind, StmtKind::Command { .. }) {
            self.begin_construction(id(inner)?)?;
        }
        if let StmtKind::Command { args, .. } = &inner.kind {
            match self.checked.operation(id(inner)?)?.target {
                CommandTarget::Builtin {
                    builtin: Builtin::Read,
                } => return self.redirected_reader(inner, redirects, usage),
                CommandTarget::Builtin {
                    builtin: Builtin::Exec,
                } if args.is_empty() => {
                    return self.persistent_redirects(redirects, usage);
                }
                CommandTarget::Builtin {
                    builtin: Builtin::Exec,
                } => return self.replacing_exec(inner, args, redirects, usage),
                _ => {}
            }
        }
        let StmtKind::Command { args, .. } = &inner.kind else {
            return self.unsupported(node, "redirected compound");
        };
        let operation = self.checked.operation(id(inner)?)?;
        if matches!(operation.target, CommandTarget::Function {}) {
            let (invocation, result) = self.prepare_function_call(inner, args, true)?;
            return self.redirected_result(redirects, usage, |this| {
                let (value, kind) = this.invoke_function_call(&invocation, result);
                this.call_result(inner, value, kind, usage)
            });
        }
        let mut words = self.words(args)?;
        self.retain(&mut words, "command_arguments");
        self.redirected_result(redirects, usage, |this| match &operation.target {
            CommandTarget::Builtin {
                builtin: builtin @ (Builtin::Echo | Builtin::Write | Builtin::Noop),
            } => this.output_command(*builtin, &words, usage),
            CommandTarget::External {} => this.external(&operation.name, &words, usage),
            _ => this.unsupported(inner, "redirected builtin"),
        })
    }

    fn redirected_result(
        &mut self,
        redirects: &[Redirect],
        usage: Use,
        emit: impl FnOnce(&mut Self) -> Result<Option<String>, String>,
    ) -> Result<Option<String>, String> {
        let forwarded_kind = (usage == Use::Forward)
            .then(|| self.return_kind())
            .transpose()?;
        let initial = match (usage, forwarded_kind) {
            (Use::Condition, _) => Some("false"),
            (_, Some(ResultKind::Status)) => Some("SourceStatus{1}"),
            (_, Some(ResultKind::Int)) => Some("std::int64_t{0}"),
            _ => None,
        };
        let saved = initial.map(|value| self.temp(value));
        let handled = usage == Use::Condition || forwarded_kind == Some(ResultKind::Status);
        let mut completions = Vec::new();
        for redirect in redirects {
            let value = self.redirect_value(redirect)?;
            let completion = handled.then(|| self.temp_name());
            let prefix = completion
                .as_ref()
                .map(|name| format!("const auto {name} = "))
                .unwrap_or_default();
            self.open(&format!("{prefix}source_redirect({{{value}}}, [&]()"));
            completions.push(completion);
        }
        let result = emit(self)?;
        if let Some(saved) = &saved {
            let result = result.ok_or("redirected command has no required result")?;
            self.line(&format!("{saved} = {result};"));
        }
        for completion in completions.into_iter().rev() {
            self.close(&format!(", {handled});"));
            if let Some(completion) = completion {
                // Restoration can fail after the body has supplied its result.
                let saved = saved.as_ref().expect("handled redirect has a saved result");
                let initial = initial.expect("handled redirect has a failure result");
                self.open(&format!("if (!{completion})"));
                self.line(&format!("{saved} = {initial};"));
                self.close("");
            }
        }
        Ok(saved)
    }

    fn replacing_exec(
        &mut self,
        node: &Stmt,
        args: &[Expr],
        redirects: &[Redirect],
        usage: Use,
    ) -> Result<Option<String>, String> {
        let (_, args) = args
            .split_first()
            .ok_or("replacing exec without a target")?;
        let program = &self
            .checked
            .exec_targets
            .get(&id(node)?)
            .ok_or("missing retained exec target")?
            .path;
        ensure(
            program.starts_with('/') && !program.contains('\0'),
            "unsupported: exec target needs a retained resolved absolute path",
        )?;
        let mut words = self.words(args)?;
        if !redirects.is_empty() {
            self.retain(&mut words, "exec_arguments");
        }
        let result = self.temp_name();
        self.open(&format!(
            "const auto {result} = [&]() -> sash::CommandResult"
        ));
        for redirect in redirects {
            let value = self.redirect_value(redirect)?;
            self.open(&format!(
                "return source_exec_redirect({value}, [&]() -> sash::CommandResult"
            ));
        }
        self.line(&format!(
            "sash::exec_program({}, {words});",
            string(program)
        ));
        for _ in redirects {
            self.close(");");
        }
        self.close("();");
        let setup_use = if usage == Use::Discard {
            Use::Statement
        } else {
            usage
        };
        self.checked_result(&result, &format!("{result}.status"), setup_use)
    }

    fn persistent_redirects(
        &mut self,
        redirects: &[Redirect],
        usage: Use,
    ) -> Result<Option<String>, String> {
        let steps = self.temp("std::vector<sash::RedirectStep>{}");
        for redirect in redirects {
            let fd = redirect_fd(redirect);
            self.open(&format!(
                "{steps}.push_back({{{fd}, [&]() -> sash::Redirect"
            ));
            let value = self.redirect_value(redirect)?;
            self.line(&format!("return {value};"));
            self.close("});");
        }
        let result = self.temp(&format!("source_persistent_redirect({steps})"));
        // Native redirect setup remains checked under source discard.
        let setup_use = if usage == Use::Discard {
            Use::Statement
        } else {
            usage
        };
        self.checked_result(&result, &format!("{result}.status"), setup_use)
    }

    pub(super) fn redirect_value(&mut self, redirect: &Redirect) -> Result<String, String> {
        let fd = redirect_fd(redirect);
        match redirect.op {
            RedirectOp::DupInput | RedirectOp::DupOutput => {
                let source = literal(&redirect.target)?
                    .parse::<i32>()
                    .map_err(|_| "unsupported: nonliteral descriptor duplication")?;
                ensure(source >= 0, "negative descriptor duplication")?;
                Ok(format!("sash::Redirect::duplicate({fd}, {source})"))
            }
            RedirectOp::Read | RedirectOp::Write | RedirectOp::Append | RedirectOp::ReadWrite => {
                let (path, ty) = self.word(&redirect.target)?;
                ensure(ty == Scalar::String, "redirect target is not string typed")?;
                let operation = match redirect.op {
                    RedirectOp::Read => "read",
                    RedirectOp::Write => "write",
                    RedirectOp::Append => "append",
                    RedirectOp::ReadWrite => "read_write",
                    RedirectOp::DupInput | RedirectOp::DupOutput => unreachable!(),
                };
                Ok(format!("sash::Redirect::{operation}({path}, {fd})"))
            }
        }
    }
}
