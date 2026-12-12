use super::*;

pub(super) struct CapturedValue {
    pub(super) value: Value,
    pub(super) scalar: Scalar,
    pub(super) condition: Option<String>,
}

impl Emitter<'_> {
    pub(super) fn word(&mut self, expr: &Expr) -> Result<(Value, Scalar), String> {
        let scalar = self.checked.scalar(expr)?;
        let value = match &expr.kind {
            ExprKind::Literal { value } | ExprKind::SingleQuoted { value } => {
                ensure(
                    scalar == Scalar::String,
                    "literal word has contradictory scalar type",
                )?;
                Value::read(string(value))
            }
            ExprKind::SimpleExpansion { name } => self.expansion(expr, name)?,
            ExprKind::DoubleQuoted { parts } | ExprKind::Concat { parts } => {
                ensure(scalar == Scalar::String, "constructed word is not a string")?;
                let mut values = self.word_values(parts)?;
                self.sequence_operands(&mut values);
                let parts: Vec<_> = values.iter().map(ToString::to_string).collect();
                let value = match parts.as_slice() {
                    [] => "std::string{}".to_owned(),
                    [part] => part.clone(),
                    _ => format!("({})", parts.join(" + ")),
                };
                Value::composed(value, &values)
            }
            ExprKind::Subscript { index, .. } => self.cell_read(expr, index)?,
            ExprKind::ParameterExpansion {
                operator,
                index,
                operand,
                ..
            } => self.parameter(
                expr,
                index.as_deref(),
                operator.as_deref(),
                operand.as_deref(),
            )?,
            ExprKind::CommandSubstitution { body } => {
                let captured = self.capture(expr, body, Use::Statement)?;
                return Ok((captured.value, captured.scalar));
            }
            ExprKind::SlurpFile { path } => {
                ensure(
                    scalar == Scalar::String,
                    "file-read capture is not a string",
                )?;
                let (path, ty) = self.word(path)?;
                Value::ordered(format!(
                    "source_capture(source_read([&] {{ return sash::read_file({}); }}))",
                    text(&path, ty)
                ))
            }
            ExprKind::Arithmetic { expression } => {
                ensure(
                    scalar == Scalar::Int,
                    "arithmetic word is not integer typed",
                )?;
                return Ok((self.arithmetic(expression)?, scalar));
            }
            ExprKind::Array { .. } | ExprKind::AssocArray { .. } | ExprKind::Test { .. } => {
                return self.unsupported(expr, "scalar expression")
            }
        };
        Ok((value, scalar))
    }

    pub(super) fn parameter(
        &mut self,
        expr: &Expr,
        index: Option<&Expr>,
        operator: Option<&str>,
        operand: Option<&Expr>,
    ) -> Result<Value, String> {
        let (value, scalar) = self.reference_value(expr, index)?;
        if operator.is_some() && scalar != Scalar::String {
            return self.unsupported(expr, "integer parameter operator");
        }
        ensure(
            scalar == self.checked.scalar(expr)?,
            "parameter binding/type disagreement",
        )?;
        match operator {
            None => Ok(value),
            Some(":-") => {
                let fallback = match operand {
                    Some(operand) => literal(operand)?,
                    None => "",
                };
                let value = self.temp(&value);
                Ok(Value::read(format!(
                    "({value}.empty() ? {} : {value})",
                    string(fallback)
                )))
            }
            Some(":?") => {
                let message = operand.map(literal).transpose()?.unwrap_or("");
                Ok(Value::ordered(format!(
                    "source_require([&] {{ return sash::required_value({value}, [] {{ return {}; }}); }})",
                    string(message)
                )))
            }
            Some("substring") => {
                let operand = literal(operand.ok_or("missing substring operand")?)?;
                let (offset, length) = operand
                    .split_once(':')
                    .map_or((operand, None), |(offset, length)| (offset, Some(length)));
                let offset = substring_part(offset)?;
                let length = length
                    .map(substring_part)
                    .transpose()?
                    .map(|length| format!(", {length}"))
                    .unwrap_or_default();
                Ok(Value::ordered(format!(
                    "sash::substring({value}, {offset}{length})"
                )))
            }
            Some(_) => self.unsupported(expr, "parameter operator"),
        }
    }

    fn expansion(&self, expr: &Expr, name: &str) -> Result<Value, String> {
        let reference = &self.checked.reference(id(expr)?)?.reference;
        if let BindingRef::Arguments { owner } = reference {
            let current = self
                .function
                .ok_or("positional read outside a named function")?;
            ensure(
                matches!(&self.checked.scope(*owner)?.owner,
                ScopeKind::Function { name } if name == current),
                "positional input owner disagreement",
            )?;
            let index = name
                .parse::<i64>()
                .map_err(|_| "unsupported: nonnumeric positional expansion")?;
            ensure(index > 0, "invalid function positional index")?;
            return Ok(Value::ordered(format!(
                "argument(arguments, {})",
                number(index)
            )));
        }
        let (value, ty) = self.reference(id(expr)?)?;
        ensure(
            ty.collection.is_none() && ty.scalar == self.checked.scalar(expr)?,
            "scalar read disagrees with checked binding",
        )?;
        Ok(Value::read(value))
    }

    fn cell_read(&mut self, expr: &Expr, index: &Expr) -> Result<Value, String> {
        let (value, scalar) = self.reference_value(expr, Some(index))?;
        ensure(
            scalar == self.checked.scalar(expr)?,
            "cell element/type disagreement",
        )?;
        Ok(value)
    }

    pub(super) fn reference_value(
        &mut self,
        expr: &Expr,
        index: Option<&Expr>,
    ) -> Result<(Value, Scalar), String> {
        let (binding, ty) = self.reference(id(expr)?)?;
        let value = if let Some(index) = index {
            let index = self.index(index, ty.collection.ok_or("cell read from scalar binding")?)?;
            Value::ordered(format!("sash::cell({binding}, {index})"))
        } else {
            ensure(
                ty.collection.is_none(),
                "scalar read from collection binding",
            )?;
            Value::read(binding)
        };
        Ok((value, ty.scalar))
    }

    pub(super) fn index(&mut self, expr: &Expr, kind: CollectionKind) -> Result<Value, String> {
        match kind {
            CollectionKind::Map => {
                let (value, scalar) = self.word(expr)?;
                ensure(scalar == Scalar::String, "map index is not string typed")?;
                Ok(value)
            }
            CollectionKind::Array => {
                if let ExprKind::Literal { value } = &expr.kind {
                    let integer = value
                        .parse::<i64>()
                        .map_err(|_| "unsupported: compound textual array index")?;
                    return Ok(Value::retained(number(integer)));
                }
                let (value, scalar) = self.word(expr)?;
                ensure(scalar == Scalar::Int, "array index is not integer typed")?;
                Ok(value)
            }
        }
    }

    pub(super) fn assignment_value(
        &mut self,
        expr: &Expr,
        target: Scalar,
    ) -> Result<Value, String> {
        let fact =
            self.checked.assignments.get(&id(expr)?).ok_or_else(|| {
                format!("missing assignment interpretation at node {:?}", expr.id)
            })?;
        let AssignmentValue::Scalar {
            target: checked,
            integer_literal,
        } = fact
        else {
            return Err("scalar assignment has a collection interpretation".into());
        };
        ensure(
            *checked == Some(target),
            "assignment target/interpretation disagreement",
        )?;
        if let Some(value) = integer_literal {
            ensure(
                target == Scalar::Int,
                "integer literal assigned to a string",
            )?;
            return Ok(Value::retained(number(*value)));
        }
        let (value, actual) = self.word(expr)?;
        ensure(actual == target, "assignment expression/type disagreement")?;
        Ok(value)
    }

    pub(super) fn integer_operand(&mut self, expr: &Expr) -> Result<Value, String> {
        match self.checked.integers.get(&id(expr)?) {
            Some(IntegerOperand::Literal { value }) => Ok(Value::retained(number(*value))),
            Some(IntegerOperand::TypedValue {}) => {
                let (value, scalar) = self.word(expr)?;
                ensure(
                    scalar == Scalar::Int,
                    "integer operand is not integer typed",
                )?;
                Ok(value)
            }
            Some(IntegerOperand::LegacyReturnDisposition {}) => {
                self.unsupported(expr, "legacy implicit return conversion")
            }
            None => Err(format!(
                "missing checked integer operand at node {:?}",
                expr.id
            )),
        }
    }

    pub(super) fn collection_value(
        &mut self,
        expr: &Expr,
        target: ValueType,
    ) -> Result<String, String> {
        let Some(AssignmentValue::Collection {
            target: Some(checked),
            from_array,
        }) = self.checked.assignments.get(&id(expr)?)
        else {
            return self.unsupported(expr, "collection assignment interpretation");
        };
        ensure(
            ValueType::from_collection(checked) == target,
            "collection assignment/type disagreement",
        )?;
        if from_array.is_some() {
            return self.map_pairs(expr, target);
        }
        let batch = self.temp(&format!("{}{{}}", cpp_type(target)));
        match (&expr.kind, target.collection) {
            (ExprKind::Array { items }, Some(CollectionKind::Map)) if items.is_empty() => {}
            (ExprKind::Array { items }, Some(CollectionKind::Array)) => {
                for item in items {
                    self.array_item(&batch, item, target)?;
                }
            }
            (ExprKind::AssocArray { items }, Some(CollectionKind::Map)) => {
                for item in items {
                    let value = self.assignment_value(&item.value, target.scalar)?;
                    self.line(&format!(
                        "sash::set_cell({batch}, {}, {value});",
                        string(&item.key)
                    ));
                }
            }
            _ => return self.unsupported(expr, "collection constructor"),
        }
        Ok(batch)
    }

    pub(super) fn capture(
        &mut self,
        expr: &Expr,
        body: &Body,
        usage: Use,
    ) -> Result<CapturedValue, String> {
        let kind = self.checked.capture_kind(expr, body)?;
        let [statement] = body.statements() else {
            if matches!(kind, CaptureKind::Stdout {}) {
                return self.stdout_body(expr, body, usage);
            }
            return self.unsupported(expr, "general capture body");
        };
        let outer_usage = usage;
        let (statement, usage) = match &statement.kind {
            StmtKind::Suppressed { statement } => (statement.as_ref(), Use::Discard),
            _ => (statement, usage),
        };
        if let StmtKind::Pipeline { negated, commands } = &statement.kind {
            ensure(
                !negated && matches!(kind, CaptureKind::Stdout {}),
                "unsupported: negated or direct-value pipeline capture",
            )?;
            if self.checked.reader_pipeline(commands)?.is_some() {
                return self.stdout_body(expr, body, outer_usage);
            }
            let stages = self.pipeline_stages(commands)?;
            return self.kernel_capture(
                expr,
                body,
                usage,
                &format!("sash::try_capture_stages({stages})"),
            );
        }
        let StmtKind::Command { args, .. } = &statement.kind else {
            if matches!(kind, CaptureKind::Stdout {}) {
                return self.stdout_body(expr, body, outer_usage);
            }
            return self.unsupported(expr, "capture producer");
        };
        let operation = self.checked.operation(id(statement)?)?;
        match &kind {
            CaptureKind::Value { r#type } => {
                if operation.name == "mkdtemp"
                    && matches!(operation.target, CommandTarget::Intrinsic { .. })
                {
                    ensure(
                        *r#type == Scalar::String,
                        "mkdtemp capture is not string typed",
                    )?;
                    let value = self.mkdtemp_value(statement, args, usage)?;
                    return Ok(self.capture_result((Value::retained(value), Scalar::String), usage));
                }
                if matches!(operation.name.as_str(), "arg" | "getenv")
                    && matches!(operation.target, CommandTarget::Intrinsic { .. })
                {
                    ensure(
                        *r#type == Scalar::String,
                        "lookup capture is not string typed",
                    )?;
                    return self.lookup_value(statement, &operation.name, args, usage);
                }
                if matches!(operation.name.as_str(), "match" | "sub" | "gsub")
                    && matches!(operation.target, CommandTarget::Builtin { .. })
                {
                    ensure(
                        *r#type == Scalar::String,
                        "regex capture value/type disagreement",
                    )?;
                    let value = self.regex_value(statement, &operation.name, args, usage)?;
                    return Ok(self.capture_result((Value::retained(value.0), value.1), usage));
                }
                ensure(
                    usage != Use::Discard,
                    "unsupported: discarded direct-value capture",
                )?;
                let (value, scalar) = match &operation.target {
                    CommandTarget::Function {} => {
                        ensure(
                            self.checked.function(&operation.name)?.result == ResultKind::Int,
                            "direct function capture has no integer result",
                        )?;
                        let (value, result) = self.function_call(statement, args)?;
                        ensure(
                            result == ResultKind::Int,
                            "captured function result disagrees",
                        )?;
                        (
                            Value::retained(value.ok_or("integer call has no value")?),
                            Scalar::Int,
                        )
                    }
                    CommandTarget::Builtin { .. } | CommandTarget::Intrinsic { .. } => {
                        self.intrinsic(statement, &operation.name, args)?
                    }
                    CommandTarget::External {} => {
                        return Err("external command classified as a direct value".into())
                    }
                };
                ensure(scalar == *r#type, "capture value/type disagreement")?;
                Ok(self.capture_result((value, scalar), usage))
            }
            CaptureKind::Stdout {} => {
                if !matches!(operation.target, CommandTarget::External {}) {
                    return self.stdout_body(expr, body, outer_usage);
                }
                let words = self.words(args)?;
                self.kernel_capture(
                    expr,
                    body,
                    usage,
                    &format!(
                        "sash::try_capture_pipeline({{{{{}, {words}}}}})",
                        string(&operation.name)
                    ),
                )
            }
        }
    }

    fn capture_result(
        &mut self,
        (mut value, scalar): (Value, Scalar),
        usage: Use,
    ) -> CapturedValue {
        if usage == Use::Condition {
            self.retain(&mut value, "captured_value");
        }
        CapturedValue {
            value,
            scalar,
            condition: (usage == Use::Condition).then(|| self.temp("last_status == 0")),
        }
    }

    fn stdout_body(
        &mut self,
        expr: &Expr,
        body: &Body,
        usage: Use,
    ) -> Result<CapturedValue, String> {
        let Some(AcquisitionKind::Output { buffer_eligible }) = self
            .checked
            .acquisitions
            .get(&id(body)?)
            .map(|a| &a.classification)
        else {
            return Err("stdout capture acquisition disagrees".into());
        };
        let capture = if *buffer_eligible {
            "sash::capture_buffer"
        } else {
            "source_stdout_capture"
        };
        ensure(
            usage == Use::Statement || (usage == Use::Condition && body.statements().len() == 1),
            "unsupported: general capture condition",
        )?;
        ensure(
            self.checked.scalar(expr)? == Scalar::String,
            "stdout capture is not string typed",
        )?;
        let outcome = (usage == Use::Condition).then(|| self.temp("SourceStatus{}"));
        let captured = self.temp_name();
        self.open(&format!("auto {captured} = {capture}([&]()"));
        let parent_loops = std::mem::take(&mut self.loops);
        let parent_reader = self.reader.take();
        let parent_depth = std::mem::take(&mut self.reader_depth);
        let parent_job = std::mem::replace(&mut self.job, false);
        let parent_body = std::mem::replace(&mut self.anonymous_body, true);
        let result = self.transfer_scope(|this| {
            this.private_entry(body)?;
            if let Some(outcome) = &outcome {
                let condition = this.condition(body)?;
                this.line(&format!(
                    "{outcome} = SourceStatus{{last_status, {condition}}};"
                ));
                Ok(())
            } else {
                this.body(body)
            }
        });
        self.loops = parent_loops;
        self.reader = parent_reader;
        self.reader_depth = parent_depth;
        self.job = parent_job;
        self.anonymous_body = parent_body;
        result?;
        self.close(");");
        let condition = outcome.map(|outcome| {
            self.line(&format!("last_status = {outcome}.status;"));
            format!("{outcome}.truth")
        });
        Ok(CapturedValue {
            value: Value::retained(self.temp(&format!("source_capture(std::move({captured}))"))),
            scalar: Scalar::String,
            condition,
        })
    }

    fn kernel_acquisition(&self, body: &Body) -> Result<(), String> {
        ensure(
            matches!(
                self.checked
                    .acquisitions
                    .get(&id(body)?)
                    .map(|a| &a.classification),
                Some(AcquisitionKind::Output {
                    buffer_eligible: false
                })
            ),
            "kernel capture acquisition disagrees",
        )
    }

    fn kernel_capture(
        &mut self,
        expr: &Expr,
        body: &Body,
        usage: Use,
        invocation: &str,
    ) -> Result<CapturedValue, String> {
        self.kernel_acquisition(body)?;
        let captured = self.temp(invocation);
        self.line(&format!(
            "last_status = sash::outcome_status({captured}.pipeline);"
        ));
        if usage == Use::Statement {
            self.line(&format!("sash::check({captured}.pipeline);"));
        }
        ensure(
            self.checked.scalar(expr)? == Scalar::String,
            "stdout capture is not string typed",
        )?;
        let value = self.temp(&format!("source_capture(std::move({captured}.output))"));
        Ok(self.capture_result((Value::retained(value), Scalar::String), usage))
    }

    fn intrinsic(
        &mut self,
        node: &Stmt,
        name: &str,
        args: &[Expr],
    ) -> Result<(Value, Scalar), String> {
        if args.is_empty() {
            if let Some(slot) = Self::state_slot(name) {
                return Ok((Value::read(slot.to_owned()), Scalar::Int));
            }
        }
        let (expression, scalar) = match (name, args) {
            ("wait", args) => return Ok((Value::retained(self.wait_word(args)?), Scalar::Int)),
            ("argc", []) => (
                "static_cast<std::int64_t>(program_argc)".into(),
                Scalar::Int,
            ),
            ("len", [collection]) => {
                let (name, ty) = self.reference(id(collection)?)?;
                ensure(ty.collection.is_some(), "len operand is not a collection")?;
                (format!("sash::len({name})"), Scalar::Int)
            }
            ("strlen", [arg]) => {
                let (value, ty) = self.word(arg)?;
                ensure(ty == Scalar::String, "strlen operand is not string typed")?;
                (format!("sash::strlen({value})"), Scalar::Int)
            }
            ("toupper" | "tolower" | "basename" | "dirname", [arg]) => {
                let (value, ty) = self.word(arg)?;
                ensure(
                    ty == Scalar::String,
                    "string transform operand is not string typed",
                )?;
                (format!("sash::{name}({value})"), Scalar::String)
            }
            ("getcwd", []) => ("sash::getcwd()".into(), Scalar::String),
            ("join", [collection, separator @ ..]) if separator.len() <= 1 => {
                let (collection, ty) = self.reference(id(collection)?)?;
                ensure(ty.collection.is_some(), "join operand is not a collection")?;
                let separator = if let Some(separator) = separator.first() {
                    let (value, ty) = self.word(separator)?;
                    ensure(ty == Scalar::String, "join separator is not string typed")?;
                    value
                } else {
                    Value::read(string(" "))
                };
                (
                    format!("sash::join({collection}, {separator})"),
                    Scalar::String,
                )
            }
            _ => {
                return self.unsupported(
                    node,
                    &format!("intrinsic {name:?} with this argument shape"),
                )
            }
        };
        Ok((Value::ordered(expression), scalar))
    }

    fn lookup_value(
        &mut self,
        node: &Stmt,
        name: &str,
        args: &[Expr],
        usage: Use,
    ) -> Result<CapturedValue, String> {
        let [key, rest @ ..] = args else {
            return self.unsupported(node, "lookup argument shape");
        };
        ensure(rest.len() <= 1, "lookup has invalid arity")?;
        let mut key = if name == "arg" {
            self.integer_operand(key)?
        } else {
            let (key, ty) = self.word(key)?;
            ensure(ty == Scalar::String, "environment name is not string typed")?;
            key
        };
        let fallback = if let Some(fallback) = rest.first() {
            ensure(
                usage == Use::Statement,
                "defaulted lookup has no status result",
            )?;
            let (mut fallback, ty) =
                self.next_value(std::slice::from_mut(&mut key), |this| this.word(fallback))?;
            ensure(ty == Scalar::String, "lookup default is not string typed")?;
            self.retain(&mut key, "lookup_key");
            self.retain(&mut fallback, "lookup_default");
            Some(fallback)
        } else {
            ensure(
                matches!(usage, Use::Condition | Use::Discard),
                "bare lookup presence is not consumed",
            )?;
            None
        };
        let call = if name == "arg" {
            format!("sash::lookup_arg(program_argc, program_argv, {key})")
        } else {
            format!("sash::lookup_env({key})")
        };
        let lookup = self.temp(&call);
        let value = if let Some(fallback) = fallback {
            self.temp(&format!("{lookup}.value_or({fallback})"))
        } else {
            self.line(&format!("last_status = {lookup}.has_value() ? 0 : 1;"));
            self.temp(&format!("{lookup}.value_or(std::string{{}})"))
        };
        Ok(self.capture_result((Value::retained(value), Scalar::String), usage))
    }

    pub(super) fn state_slot(name: &str) -> Option<&'static str> {
        match name {
            "status" => Some("last_status"),
            "getcpid" => Some("last_child_pid"),
            "waitstatus" => Some("last_wait_status"),
            _ => None,
        }
    }

    pub(super) fn wait_word(&mut self, args: &[Expr]) -> Result<String, String> {
        let selector = match args {
            [] => Value::retained(number(0)),
            [arg] => self.integer_operand(arg)?,
            _ => return Err("wait has invalid arity".into()),
        };
        Ok(self.temp(&format!("source_wait({selector})")))
    }

    pub(super) fn admit_state_operation(
        &self,
        arith: &Arith,
        operation: &Operation,
    ) -> Result<(), String> {
        let count = match &arith.kind {
            ArithKind::ArithCall { args, .. } => args.len(),
            ArithKind::ArithVar { .. } => 0,
            _ => return Err("state operation has an invalid arithmetic carrier".into()),
        };
        match &operation.target {
            CommandTarget::Builtin {
                builtin: Builtin::Wait,
            } if operation.name == "wait" => {
                ensure(count <= 1, "wait has invalid arithmetic arity")
            }
            CommandTarget::Intrinsic {
                denotation: Denotation::Int,
            } if Self::state_slot(&operation.name).is_some() => {
                ensure(count == 0, "state getter has invalid arithmetic arity")
            }
            _ => self.unsupported(arith, "arithmetic function/intrinsic call"),
        }
    }

    fn state_operation(&mut self, arith: &Arith, operation: &Operation) -> Result<Value, String> {
        self.admit_state_operation(arith, operation)?;
        if operation.name == "wait" {
            let selector = match &arith.kind {
                ArithKind::ArithCall { args, .. } if args.len() == 1 => {
                    self.arithmetic(&args[0])?
                }
                _ => Value::retained(number(0)),
            };
            Ok(Value::retained(
                self.temp(&format!("source_wait({selector})")),
            ))
        } else {
            let slot = Self::state_slot(&operation.name).ok_or("missing state getter")?;
            Ok(Value::read(slot.to_owned()))
        }
    }

    pub(super) fn test(&mut self, test: &Test) -> Result<String, String> {
        let expression = self.test_expression(test)?;
        Ok(self.temp(&expression))
    }

    pub(super) fn test_expression(&mut self, test: &Test) -> Result<String, String> {
        match &test.kind {
            TestKind::TestUnary { op, operand } => {
                let (value, ty) = self.word(operand)?;
                ensure(ty == Scalar::String, "test operand is not string typed")?;
                let expression = match op.as_str() {
                    "-n" => format!("!{value}.empty()"),
                    "-z" => format!("{value}.empty()"),
                    "r?" => format!("sash::is_regex({value})"),
                    "i?" => format!("sash::is_int({value})"),
                    "p?" => format!("sash::is_print({value})"),
                    "g?" => format!("sash::is_graph({value})"),
                    "0?" => format!("{value}.find('\\0') != std::string::npos"),
                    "cpath?" => format!("sash::is_cpath({value})"),
                    other => match filesystem::file_test(other) {
                        Some(test) => format!("sash::file_test(sash::FileTest::{test}, {value})"),
                        None => return self.unsupported(test, "unary test"),
                    },
                };
                Ok(expression)
            }
            TestKind::TestBinary { op, left, right } => {
                let (left, left_type) = self.word(left)?;
                ensure(
                    left_type == Scalar::String,
                    "test subject is not string typed",
                )?;
                self.comparison(op, left, right)
            }
            TestKind::TestNot { expression } => {
                let value = self.test_expression(expression)?;
                Ok(format!("!({value})"))
            }
            TestKind::TestAnd { left, right } | TestKind::TestOr { left, right } => {
                let left = self.expression_block("bool", |this| this.test_expression(left))?;
                let right = self.expression_block("bool", |this| this.test_expression(right))?;
                let op = if matches!(test.kind, TestKind::TestAnd { .. }) {
                    "&&"
                } else {
                    "||"
                };
                Ok(format!("({left}) {op} ({right})"))
            }
        }
    }

    pub(super) fn arithmetic(&mut self, arith: &Arith) -> Result<Value, String> {
        if let Some(operation) = self.checked.operations.get(&id(arith)?) {
            return self.state_operation(arith, operation);
        }
        let expression = match &arith.kind {
            ArithKind::ArithLiteral { value } => return Ok(Value::retained(number(*value))),
            ArithKind::ArithVar { .. } | ArithKind::ArithDollarVar { .. } => {
                let node = id(arith)?;
                let scalar = self
                    .checked
                    .arithmetic_inputs
                    .get(&node)
                    .and_then(|scalar| **scalar);
                return Ok(Value::read(self.arithmetic_reference(node, scalar)?));
            }
            ArithKind::ArithBinary { op, left, right } => {
                let mut left = self.arithmetic(left)?;
                if matches!(op, BinaryOp::And | BinaryOp::Or) {
                    let right = self.expression_block("std::int64_t", |this| {
                        Ok(this.arithmetic(right)?.into_code())
                    })?;
                    let op = if *op == BinaryOp::And { "&&" } else { "||" };
                    format!("std::int64_t(({left} != 0) {op} (({right}) != 0))")
                } else {
                    let right = self.next_value(std::slice::from_mut(&mut left), |this| {
                        this.arithmetic(right)
                    })?;
                    let mut operands = [left, right];
                    self.sequence_operands(&mut operands);
                    binary(*op, &operands[0], &operands[1])
                }
            }
            ArithKind::ArithUnary { op, operand } => {
                let value = self.arithmetic(operand)?;
                match op {
                    UnaryOp::Neg => format!("sash::neg({value})"),
                    UnaryOp::Pos => return Ok(value),
                    UnaryOp::Not => format!("std::int64_t({value} == 0)"),
                    UnaryOp::BitNot => format!("~{value}"),
                }
            }
            ArithKind::ArithTernary {
                condition,
                then,
                r#else,
            } => {
                let condition = self.arithmetic(condition)?;
                let then = self.expression_block("std::int64_t", |this| {
                    Ok(this.arithmetic(then)?.into_code())
                })?;
                let other = self.expression_block("std::int64_t", |this| {
                    Ok(this.arithmetic(r#else)?.into_code())
                })?;
                format!("(({condition} != 0) ? ({then}) : ({other}))")
            }
            ArithKind::ArithParen { expression } => return self.arithmetic(expression),
            ArithKind::ArithExpansion { expression } => {
                let (value, ty) = self.word(expression)?;
                ensure(
                    ty == Scalar::Int,
                    "unsupported: arithmetic string conversion",
                )?;
                return Ok(value);
            }
            ArithKind::ArithSubscript { index, .. } => {
                let (name, ty) = self.reference(id(arith)?)?;
                ensure(
                    ty.scalar == Scalar::Int && ty.collection == Some(CollectionKind::Array),
                    "unsupported: arithmetic collection kind",
                )?;
                let index = self.arithmetic(index)?;
                format!("sash::cell({name}, {index})")
            }
            ArithKind::ArithAssign { .. } | ArithKind::ArithCompoundAssign { .. } => {
                let (name, expression) = self.arithmetic_write(arith)?;
                self.line(&format!("{expression};"));
                return Ok(Value::read(name));
            }
            ArithKind::ArithComma { items } => {
                let (last, earlier) = items.split_last().ok_or("empty arithmetic comma")?;
                for item in earlier {
                    let value = self.arithmetic(item)?;
                    self.discard_arithmetic(value);
                }
                return self.arithmetic(last);
            }
            ArithKind::ArithCall { .. } => return self.unsupported(arith, "arithmetic call"),
        };
        Ok(Value::ordered(expression))
    }

    fn arithmetic_write(&mut self, arith: &Arith) -> Result<(String, String), String> {
        let (name, ty) = self.reference(id(arith)?)?;
        ensure(
            ty == ValueType::INT,
            "integer write has a non-integer binding",
        )?;
        let value = match &arith.kind {
            ArithKind::ArithAssign { value, .. } => self.arithmetic(value)?.into_code(),
            ArithKind::ArithCompoundAssign { op, value, .. } => {
                let mut left = Value::read(name.clone());
                let value = self.next_value(std::slice::from_mut(&mut left), |this| {
                    this.arithmetic(value)
                })?;
                let mut operands = [left, value];
                self.sequence_operands(&mut operands);
                binary(*op, &operands[0], &operands[1])
            }
            _ => return Err("arithmetic write has no assignment".into()),
        };
        Ok((name.clone(), format!("{name} = {value}")))
    }

    pub(super) fn arithmetic_header(&mut self, arith: &Arith) -> Result<String, String> {
        match &arith.kind {
            ArithKind::ArithParen { expression } => self.arithmetic_header(expression),
            ArithKind::ArithComma { items } => {
                ensure(!items.is_empty(), "empty arithmetic comma")?;
                items
                    .iter()
                    .map(|item| self.arithmetic_header(item))
                    .collect::<Result<Vec<_>, _>>()
                    .map(|items| items.join(", "))
            }
            _ => self.expression_block("std::int64_t", |this| {
                if matches!(
                    arith.kind,
                    ArithKind::ArithAssign { .. } | ArithKind::ArithCompoundAssign { .. }
                ) {
                    Ok(this.arithmetic_write(arith)?.1)
                } else {
                    Ok(this.arithmetic(arith)?.into_code())
                }
            }),
        }
    }

    fn arithmetic_reference(&self, node: u64, scalar: Option<Scalar>) -> Result<String, String> {
        let (name, ty) = self.reference(node)?;
        ensure(
            ty.collection.is_none() && scalar == Some(ty.scalar),
            "missing or contradictory arithmetic input type",
        )?;
        if let Some((converted_binding, value)) = &self.converted_integer {
            if matches!(
                &self.checked.reference(node)?.reference,
                BindingRef::Ordinary { binding } if binding == converted_binding
            ) {
                return Ok(value.clone());
            }
        }
        ensure(
            ty == ValueType::INT,
            "unsupported: arithmetic string conversion",
        )?;
        Ok(name)
    }
}

fn substring_part(part: &str) -> Result<String, String> {
    if part.is_empty() {
        return Ok(number(0));
    }
    part.parse::<i64>()
        .map(number)
        .map_err(|_| "invalid normalized substring bound".into())
}

pub(super) fn binary(op: BinaryOp, left: &str, right: &str) -> String {
    let runtime = match op {
        BinaryOp::Add => Some("add"),
        BinaryOp::Sub => Some("sub"),
        BinaryOp::Mul => Some("mul"),
        BinaryOp::Div => Some("div"),
        BinaryOp::Mod => Some("mod"),
        BinaryOp::Pow => Some("pow"),
        BinaryOp::Shl => Some("shl"),
        BinaryOp::Shr => Some("shr"),
        BinaryOp::Eq
        | BinaryOp::Ne
        | BinaryOp::Lt
        | BinaryOp::Le
        | BinaryOp::Gt
        | BinaryOp::Ge
        | BinaryOp::And
        | BinaryOp::Or
        | BinaryOp::BitAnd
        | BinaryOp::BitOr
        | BinaryOp::BitXor => None,
    };
    if let Some(name) = runtime {
        return format!("sash::{name}({left}, {right})");
    }
    let operator = match op {
        BinaryOp::Eq => "==",
        BinaryOp::Ne => "!=",
        BinaryOp::Lt => "<",
        BinaryOp::Le => "<=",
        BinaryOp::Gt => ">",
        BinaryOp::Ge => ">=",
        BinaryOp::And => "&&",
        BinaryOp::Or => "||",
        BinaryOp::BitAnd => "&",
        BinaryOp::BitOr => "|",
        BinaryOp::BitXor => "^",
        BinaryOp::Add
        | BinaryOp::Sub
        | BinaryOp::Mul
        | BinaryOp::Div
        | BinaryOp::Mod
        | BinaryOp::Pow
        | BinaryOp::Shl
        | BinaryOp::Shr => unreachable!(),
    };
    format!("std::int64_t({left} {operator} {right})")
}
