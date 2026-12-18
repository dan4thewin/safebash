use super::*;

impl Emitter<'_> {
    pub(super) fn reader_command(
        &mut self,
        node: &Stmt,
        args: &[Expr],
        usage: Use,
    ) -> Result<Option<String>, String> {
        let mut verdict = self.reader_value(node, args, None)?;
        if matches!(usage, Use::Condition | Use::Forward) {
            self.retain(&mut verdict, "read_result");
        }
        Ok(match usage {
            Use::Condition => Some(verdict.into_code()),
            Use::Statement | Use::Discard => {
                self.discard_value(verdict);
                None
            }
            Use::Forward => Some(self.temp(&format!("SourceStatus{{last_status, {verdict}}}"))),
        })
    }

    pub(super) fn reader_value(
        &mut self,
        node: &Stmt,
        args: &[Expr],
        prepared: Option<&str>,
    ) -> Result<Value, String> {
        let name = self.checked.operation(id(node)?)?.name.as_str();
        let bulk = name == "read";
        ensure(
            bulk || name == "readline",
            "reader identity/spelling disagreement",
        )?;
        let (source, target) = match args {
            [target] => (None, target),
            [source, target] if bulk => (Some(source), target),
            _ => return self.unsupported(node, "reader argument shape"),
        };
        let (target_name, ty) = self.reference(id(target)?)?;
        ensure(
            ty.scalar == Scalar::String && ty.collection == bulk.then_some(CollectionKind::Array),
            "reader target/type disagreement",
        )?;
        let operation = if let Some(source) = source {
            let source = if let Some(prepared) = prepared {
                prepared.to_owned()
            } else {
                let (value, ty) = self.word(source)?;
                ensure(ty == Scalar::String, "read source is not string typed")?;
                value.into_code()
            };
            format!("sash::read({source})")
        } else {
            let StmtKind::Command { name: head, .. } = &node.kind else {
                return Err("reader is not a command".into());
            };
            let (input, binding) = self
                .checked
                .reader_inputs
                .get(&id(head)?)
                .ok_or("missing reader input observation")?;
            ensure(
                self.checked.reference(id(target)?)?.reference == **binding,
                "reader input target disagrees",
            )?;
            let argument = if bulk { "" } else { target_name.as_str() };
            match input {
                ReaderInput::Pipeline => {
                    let reader = self
                        .reader
                        .as_ref()
                        .ok_or("reader has no lexical pipeline")?;
                    format!("{reader}.{name}({argument})")
                }
                ReaderInput::Stdin => format!("sash::{name}({argument})"),
                ReaderInput::Arguments => return Err("fd reader selected argument input".into()),
            }
        };
        let operation = if bulk && source.is_none() {
            format!("source_read([&]() {{ return {operation}; }})")
        } else {
            operation
        };
        Ok(if bulk {
            let result = self.temp(&operation);
            let nonempty = self.temp(&format!("!{result}.empty()"));
            self.line(&format!(
                "sash::append_batch({target_name}, std::move({result}));"
            ));
            Value::retained(nonempty)
        } else {
            Value::ordered(operation)
        })
    }

    pub(super) fn redirected_reader(
        &mut self,
        node: &Stmt,
        redirects: &[Redirect],
        usage: Use,
    ) -> Result<Option<String>, String> {
        let StmtKind::Command { args, .. } = &node.kind else {
            return Err("redirected reader is not a command".into());
        };
        let source = if let [source, _] = args.as_slice() {
            let (mut value, ty) = self.word(source)?;
            ensure(ty == Scalar::String, "read source is not string typed")?;
            self.retain(&mut value, "read_source");
            Some(value.into_code())
        } else {
            None
        };
        let verdict = self.temp("false");
        let error = self.temp("std::optional<sash::SetupError>{}");
        let mut attempts = Vec::new();
        for redirect in redirects {
            let value = self.redirect_value(redirect)?;
            let attempt = self.temp("std::optional<sash::SetupError>{}");
            self.open(&format!(
                "{attempt} = sash::try_redirected({{{value}}}, [&]()"
            ));
            attempts.push(attempt);
        }
        let enclosing = self.reader.take();
        let value = self.reader_value(node, args, source.as_deref())?;
        self.reader = enclosing;
        self.line(&format!("{verdict} = {value};"));
        for attempt in attempts.into_iter().rev() {
            self.close(");");
            self.line(&format!(
                "if ({attempt} && !{error}) {error} = std::move({attempt});"
            ));
        }
        self.open(&format!("if ({error})"));
        self.line("last_status = 1;");
        self.line(&format!("{verdict} = false;"));
        if matches!(usage, Use::Statement | Use::Discard) {
            self.line(&format!("throw sash::SetupError(*{error}, 1);"));
        }
        self.close("");
        Ok(match usage {
            Use::Condition => Some(verdict),
            Use::Forward => Some(self.temp(&format!("SourceStatus{{last_status, {verdict}}}"))),
            Use::Statement | Use::Discard => None,
        })
    }

    pub(super) fn reader_pipeline(
        &mut self,
        commands: &[Stmt],
        verdict_joins: bool,
        usage: Use,
    ) -> Result<Option<String>, String> {
        let (last, producers) = commands.split_last().ok_or("empty reader pipeline")?;
        let (consumer, mark) = stage_parts(last);
        self.begin_construction(id(consumer)?)?;
        let stages = self.pipeline_stages(producers)?;
        let verdict = self.temp("false");
        let result = self.names.generated("reader_result");
        let reader = self.names.generated("reader");
        self.line(&format!(
            "auto {result} = sash::try_read_stages({stages}, [&](\
             [[maybe_unused]] sash::LineReader& {reader}) {{"
        ));
        self.indent += 1;
        let enclosing = self.reader.replace(reader);
        let enclosing_pending = std::mem::take(&mut self.pending);
        self.reader_depth += 1;
        match &consumer.kind {
            StmtKind::While { .. } => {
                ensure(
                    mark == "None" && !verdict_joins,
                    "invalid reader loop verdict",
                )?;
                self.statement(consumer, Use::Statement)?;
            }
            StmtKind::Command { args, .. } => {
                let CommandTarget::Builtin {
                    builtin: Builtin::Read,
                } = self.checked.operation(id(consumer)?)?.target
                else {
                    return self.unsupported(consumer, "pipeline reader kind");
                };
                ensure(
                    verdict_joins == (mark != "Discard"),
                    "reader mark/verdict disagreement",
                )?;
                let value = self
                    .reader_command(consumer, args, Use::Condition)?
                    .ok_or("reader has no verdict")?;
                let not = if mark == "Negate" { "!" } else { "" };
                self.line(&format!("{verdict} = {not}({value});"));
            }
            _ => return self.unsupported(consumer, "pipeline reader form"),
        }
        self.reader_depth -= 1;
        self.reader = enclosing;
        let transfers = std::mem::replace(&mut self.pending, enclosing_pending);
        self.indent -= 1;
        self.line("});");
        let result_use = if usage == Use::Forward && verdict_joins {
            Use::Condition
        } else {
            usage
        };
        let outcome = self.process_result(&result, result_use)?;
        if !transfers.is_empty() {
            self.open("if (pending.kind != TransferKind::None)");
            self.line("last_status = pending.value.status;");
            self.close("");
            self.resume_transfer(transfers)?;
        }
        Ok(match (usage, verdict_joins) {
            (Use::Condition, true) => Some(self.temp(&format!(
                "{} && {verdict}",
                outcome.ok_or("reader pipeline has no result")?
            ))),
            (Use::Forward, true) => Some(self.temp(&format!(
                "SourceStatus{{last_status, {} && {verdict}}}",
                outcome.ok_or("reader pipeline has no result")?
            ))),
            _ => outcome,
        })
    }
}
