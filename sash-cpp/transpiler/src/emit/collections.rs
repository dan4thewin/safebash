use super::*;

fn argv_start(expr: &Expr) -> Result<String, String> {
    literal(expr)?
        .parse::<i64>()
        .map(number)
        .map_err(|_| "invalid literal argv offset".into())
}

pub(super) fn expands_word(expr: &Expr) -> bool {
    matches!(&expr.kind, ExprKind::ParameterExpansion { operator: Some(op), .. }
        if matches!(op.as_str(), "arrvals" | "arrvals_default" | "arrvals_abort" | ":~"))
}

impl Emitter<'_> {
    pub(super) fn map_pairs(&mut self, expr: &Expr, target: ValueType) -> Result<String, String> {
        ensure(
            target.collection == Some(CollectionKind::Map) && target.scalar == Scalar::String,
            "map conversion target is not a string map",
        )?;
        let ExprKind::ParameterExpansion {
            name,
            operator: Some(operator),
            operand,
            index: None,
            ..
        } = &expr.kind
        else {
            return self.unsupported(expr, "map conversion expression");
        };
        let (source, _) = self.reference(id(expr)?)?;
        let call = match (operator.as_str(), operand.as_deref()) {
            ("arrvals_default", None) => format!("sash::map_pairs_elided({source})"),
            ("arrvals_default", Some(key)) => format!(
                "sash::map_pairs_or({source}, [] {{ return {}; }})",
                string(literal(key)?)
            ),
            ("arrvals_abort", operand) => {
                let message = operand.map(literal).transpose()?.unwrap_or("");
                let message = if message.is_empty() {
                    format!("{name}: odd number of elements for map pairs")
                } else {
                    message.to_owned()
                };
                format!(
                    "source_require([&] {{ return sash::map_pairs_required({source}, [] {{ return {}; }}); }})",
                    string(&message)
                )
            }
            _ => return self.unsupported(expr, "map conversion disposition"),
        };
        Ok(self.temp(&call))
    }

    pub(super) fn words<'a>(
        &mut self,
        args: impl IntoIterator<Item = &'a Expr>,
    ) -> Result<Value, String> {
        let args: Vec<_> = args.into_iter().collect();
        if !args.iter().any(|expr| expands_word(expr)) {
            return self.fixed_words(args);
        }
        let words = self.temp("std::vector<std::string>{}");
        for expr in args {
            self.append_word(&words, expr)?;
        }
        Ok(Value::retained(words))
    }

    pub(super) fn fixed_words<'a>(
        &mut self,
        args: impl IntoIterator<Item = &'a Expr>,
    ) -> Result<Value, String> {
        let values = self.word_values(args)?;
        let items = values
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        Ok(Value::composed(
            format!("std::vector<std::string>{{{items}}}"),
            &values,
        ))
    }

    pub(super) fn append_word(&mut self, words: &str, expr: &Expr) -> Result<bool, String> {
        if let ExprKind::ParameterExpansion {
            operator: Some(operator),
            operand,
            index,
            ..
        } = &expr.kind
        {
            match operator.as_str() {
                "arrvals" | "arrvals_default" | "arrvals_abort" => {
                    let (collection, ty) = self.reference(id(expr)?)?;
                    ensure(
                        ty.collection.is_some() && index.is_none(),
                        "splat does not refer to a collection",
                    )?;
                    let call = match (operator.as_str(), operand.as_deref()) {
                        ("arrvals_abort", operand) => {
                            let message = operand.map(literal).transpose()?.unwrap_or("");
                            format!(
                                "source_require([&] {{ sash::append_splat_required({words}, {collection}, [] {{ return {}; }}); }})",
                                string(message)
                            )
                        }
                        ("arrvals_default", Some(operand)) => format!(
                            "sash::append_splat_or({words}, {collection}, [] {{ return {}; }})",
                            string(literal(operand)?)
                        ),
                        _ => format!("sash::append_splat({words}, {collection})"),
                    };
                    self.line(&format!("{call};"));
                    return Ok(true);
                }
                ":~" => {
                    ensure(
                        self.checked.scalar(expr)? == Scalar::String,
                        "elided argument is not string typed",
                    )?;
                    let (value, scalar) = self.reference_value(expr, index.as_deref())?;
                    let value = self.temp(&value);
                    self.line(&format!(
                        "sash::append_elided({words}, {});",
                        text(&value, scalar)
                    ));
                    return Ok(true);
                }
                _ => {}
            }
        }
        let (value, scalar) = self.word(expr)?;
        self.line(&format!("{words}.push_back({});", text(&value, scalar)));
        Ok(false)
    }

    pub(super) fn list_words(&mut self, args: &[Expr]) -> Result<String, String> {
        if !args.iter().any(|expr| {
            expands_word(expr)
                || matches!(&expr.kind, ExprKind::Literal { value } if value.contains('*'))
        }) {
            return Ok(self.fixed_words(args)?.into_code());
        }
        let words = self.temp("std::vector<std::string>{}");
        for expr in args {
            if let Some(batch) = self.glob_word(expr)? {
                self.line(&format!("sash::append_splat({words}, {batch});"));
            } else {
                self.append_word(&words, expr)?;
            }
        }
        Ok(words)
    }

    fn glob_word(&mut self, expr: &Expr) -> Result<Option<String>, String> {
        let ExprKind::Literal { value } = &expr.kind else {
            return Ok(None);
        };
        if !value.contains('*') {
            return Ok(None);
        }
        let result = self.temp(&format!("sash::try_glob({{{}}})", string(value)));
        self.line(&format!("sash::check({result}.result);"));
        Ok(Some(format!("{result}.values")))
    }

    pub(super) fn array_item(
        &mut self,
        batch: &str,
        item: &Expr,
        target: ValueType,
    ) -> Result<(), String> {
        if let Some(selected) = self.glob_word(item)? {
            ensure(
                target.scalar == Scalar::String,
                "glob array is not string typed",
            )?;
            self.line(&format!(
                "sash::append_batch({batch}, std::move({selected}));"
            ));
        } else if matches!(&item.kind,
            ExprKind::ParameterExpansion { operator: Some(op), .. } if op == "arrvals")
        {
            let (source, ty) = self.reference(id(item)?)?;
            ensure(
                ty.collection.is_some()
                    && (ty.scalar == target.scalar || target.scalar == Scalar::String),
                "array splat element type disagrees",
            )?;
            ensure(
                matches!(self.checked.assignments.get(&id(item)?),
                    Some(AssignmentValue::Scalar { target: Some(checked), .. })
                        if *checked == target.scalar),
                "array splat assignment/type disagreement",
            )?;
            let entry = self.names.generated("array_element");
            self.open(&format!("for (const auto& {entry} : {source})"));
            let value = format!("{entry}.second");
            let value = if target.scalar == Scalar::String {
                text(&value, ty.scalar)
            } else {
                value
            };
            self.line(&format!(
                "sash::set_cell({batch}, sash::len({batch}), {value});"
            ));
            self.close("");
        } else {
            let value = self.assignment_value(item, target.scalar)?;
            self.line(&format!(
                "sash::set_cell({batch}, sash::len({batch}), {value});"
            ));
        }
        Ok(())
    }

    pub(super) fn for_values(&mut self, words: &[Expr]) -> Result<(String, Scalar), String> {
        if let [expr] = words {
            if matches!(&expr.kind,
                ExprKind::ParameterExpansion { operator: Some(op), .. } if op == "arrvals")
            {
                let (collection, ty) = self.reference(id(expr)?)?;
                ensure(ty.collection.is_some(), "value loop over a scalar")?;
                return Ok((format!("source_values({collection})"), ty.scalar));
            }
            if let ExprKind::CommandSubstitution { body } = &expr.kind {
                if let [command] = body.statements() {
                    if let StmtKind::Command { args, .. } = &command.kind {
                        if self.checked.operation(id(command)?)?.name == "argv" {
                            let start = match args.as_slice() {
                                [] => number(0),
                                [start] => argv_start(start)?,
                                _ => return self.unsupported(expr, "argv loop argument shape"),
                            };
                            let values = self
                                .temp(&format!("sash::argv(program_argc, program_argv, {start})"));
                            return Ok((format!("sash::values({values})"), Scalar::String));
                        }
                    }
                }
            }
        }
        Ok((self.list_words(words)?, Scalar::String))
    }

    pub(super) fn prepare_argument_collection(&mut self, body: &Body) -> Result<(), String> {
        let owner = self.checked.node_scope(id(body)?)?.inputs;
        let needed = self.checked.references.iter().any(|(node, reference)| {
            matches!(&reference.reference, BindingRef::Arguments { owner: actual }
                if Some(*actual) == owner)
                && !matches!(&self.checked.tree.nodes[node], AnyNode::Expr(expr)
                    if matches!(expr.kind, ExprKind::SimpleExpansion { .. }))
        });
        if needed {
            self.line("auto source_arguments = sash::array_from_values(arguments);");
        }
        Ok(())
    }

    pub(super) fn collection_fill(
        &mut self,
        node: &Stmt,
        builtin: Builtin,
        args: &[Expr],
        usage: Use,
    ) -> Result<Option<String>, String> {
        ensure(usage == Use::Statement, "collection filler is resultless")?;
        let (batch, target) = match (builtin, args) {
            (Builtin::Argv, [target]) => {
                (self.temp("sash::argv(program_argc, program_argv)"), target)
            }
            (Builtin::Argv, [start, target]) => {
                let start = argv_start(start)?;
                (
                    self.temp(&format!("sash::argv(program_argc, program_argv, {start})")),
                    target,
                )
            }
            (Builtin::Keys, [source, target]) => {
                let (source, ty) = self.reference(id(source)?)?;
                ensure(
                    ty.collection == Some(CollectionKind::Map),
                    "keys source is not a map",
                )?;
                (self.temp(&format!("sash::snapshot_keys({source})")), target)
            }
            (Builtin::Slice, [source, start, tail @ ..]) if matches!(tail.len(), 1 | 2) => {
                let (source, source_type) = self.reference(id(source)?)?;
                let target = tail.last().ok_or("slice has no target")?;
                let (_, target_type) = self.reference(id(target)?)?;
                ensure(
                    source_type.collection == Some(CollectionKind::Array)
                        && source_type == target_type,
                    "slice collection types disagree",
                )?;
                let mut start = self.integer_operand(start)?;
                let count = if tail.len() == 2 {
                    self.next_value(std::slice::from_mut(&mut start), |this| {
                        this.integer_operand(&tail[0])
                    })?
                } else {
                    Value::retained("std::nullopt".to_owned())
                };
                let mut operands = [start, count];
                self.sequence_operands(&mut operands);
                (
                    self.temp(&format!(
                        "sash::slice({source}, {}, {})",
                        operands[0], operands[1]
                    )),
                    target,
                )
            }
            _ => return self.unsupported(node, "collection filler argument shape"),
        };
        let (target, ty) = self.reference(id(target)?)?;
        ensure(
            ty.collection == Some(CollectionKind::Array)
                && (builtin == Builtin::Slice || ty.scalar == Scalar::String),
            "collection filler target type disagrees",
        )?;
        self.line(&format!(
            "sash::append_batch({target}, std::move({batch}));"
        ));
        Ok(None)
    }
}
