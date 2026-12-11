use super::*;

impl Emitter<'_> {
    pub(super) fn comparison(
        &mut self,
        op: &str,
        mut subject: Value,
        pattern: &Expr,
    ) -> Result<String, String> {
        let pattern = self.next_value(std::slice::from_mut(&mut subject), |this| {
            if op == "=~" {
                let pattern = this.regex_pattern(pattern)?;
                Ok(Value::ordered(format!("sash::compile_regex({pattern})")))
            } else {
                let (pattern, ty) = this.word(pattern)?;
                ensure(ty == Scalar::String, "test operand is not string typed")?;
                Ok(pattern)
            }
        })?;
        let mut operands = [subject, pattern];
        self.sequence_operands(&mut operands);
        let [subject, pattern] = &operands;
        if op == "=~" {
            return Ok(self.temp(&format!("sash::match({subject}, {pattern})")));
        }
        let file_test = match op {
            "-nt" => Some(format!("sash::file_newer({subject}, {pattern})")),
            "-ot" => Some(format!("sash::file_newer({pattern}, {subject})")),
            "-ef" => Some(format!("sash::file_same({subject}, {pattern})")),
            _ => None,
        };
        if let Some(expression) = file_test {
            return Ok(self.temp(&expression));
        }
        let operator = match op {
            "==" | "=" => "==",
            "!=" => "!=",
            "<" => "<",
            ">" => ">",
            _ => return Err(format!("unsupported: comparison {op:?}")),
        };
        Ok(self.temp(&format!("{subject} {operator} {pattern}")))
    }

    pub(super) fn dispatch(
        &mut self,
        op: &str,
        value: &Expr,
        items: &[CaseItem],
    ) -> Result<(), String> {
        ensure(matches!(op, "==" | "=~"), "unsupported: dispatch operator")?;
        let (mut subject, ty) = self.word(value)?;
        ensure(ty == Scalar::String, "dispatch subject is not string typed")?;
        self.retain(&mut subject, "dispatch_subject");
        let matched = self.temp("false");
        for item in items {
            self.open(&format!("if (!{matched})"));
            if item.default {
                self.line(&format!("{matched} = true;"));
                ensure(
                    item.patterns.is_empty(),
                    "default dispatch arm has patterns",
                )?;
                self.body(&item.body)?;
            } else {
                ensure(!item.patterns.is_empty(), "dispatch arm has no patterns")?;
                for pattern in &item.patterns {
                    self.open(&format!("if (!{matched})"));
                    let result = self.comparison(op, subject.clone(), pattern)?;
                    self.line(&format!("{matched} = {result};"));
                    self.close("");
                }
                self.open(&format!("if ({matched})"));
                self.body(&item.body)?;
                self.close("");
            }
            self.close("");
        }
        self.line("last_status = 0;");
        Ok(())
    }

    pub(super) fn regex_pattern(&mut self, expr: &Expr) -> Result<Value, String> {
        self.check_regex_word(expr)?;
        let (value, scalar) = self.word(expr)?;
        ensure(
            scalar == Scalar::String,
            "regex pattern is not string typed",
        )?;
        Ok(value)
    }

    pub(super) fn check_regex_word(&mut self, expr: &Expr) -> Result<(), String> {
        let candidate = match &expr.kind {
            ExprKind::ParameterExpansion {
                operator: Some(operator),
                operand,
                ..
            } if matches!(operator.as_str(), ":-" | "arrvals_default") => operand.as_deref(),
            ExprKind::DoubleQuoted { parts } | ExprKind::Concat { parts } if parts.len() == 1 => {
                return self.check_regex_word(&parts[0]);
            }
            _ => Some(expr),
        };
        if let Some(candidate) = candidate {
            if let Some(pattern) = static_text(candidate) {
                self.regex
                    .check(&pattern)
                    .map_err(|error| self.locate(candidate, error))?;
            }
        }
        Ok(())
    }

    pub(super) fn regex_value(
        &mut self,
        node: &Stmt,
        name: &str,
        args: &[Expr],
        usage: Use,
    ) -> Result<(String, Scalar), String> {
        ensure(
            self.checked.operation(id(node)?)?.intrinsic_verdict == Some(IntrinsicVerdict::Match),
            "regex value has no checked match result",
        )?;
        ensure(usage != Use::Statement, "unconsumed regex value verdict")?;
        let (subject, pattern, replacement) = match (name, args) {
            ("match", [subject, pattern]) => (subject, pattern, None),
            ("sub" | "gsub", [subject, pattern, replacement]) => {
                (subject, pattern, Some(replacement))
            }
            _ => return self.unsupported(node, "regex value argument shape"),
        };
        let (mut subject, scalar) = self.word(subject)?;
        ensure(
            scalar == Scalar::String,
            "regex subject is not string typed",
        )?;
        self.retain(&mut subject, "regex_subject");
        let mut pattern = self.regex_pattern(pattern)?;
        self.retain(&mut pattern, "regex_pattern");
        let replacement = if let Some(replacement) = replacement {
            let (mut value, scalar) = self.word(replacement)?;
            ensure(
                scalar == Scalar::String,
                "regex replacement is not string typed",
            )?;
            self.retain(&mut value, "regex_replacement");
            format!(", source_replacement({value})")
        } else {
            String::new()
        };
        let pattern = self.temp(&format!("sash::compile_regex({pattern})"));
        let result = self.temp(&format!(
            "sash::{name}_result({subject}, {pattern}{replacement})"
        ));
        self.line(&format!("last_status = {result}.matched ? 0 : 1;"));
        Ok((
            self.temp(&format!("std::move({result}.text)")),
            Scalar::String,
        ))
    }

    pub(super) fn regex_command(
        &mut self,
        node: &Stmt,
        builtin: Builtin,
        args: &[Expr],
        usage: Use,
    ) -> Result<Option<String>, String> {
        ensure(
            self.checked.operation(id(node)?)?.intrinsic_verdict
                == (builtin == Builtin::Match).then_some(IntrinsicVerdict::Match),
            "regex command has an inconsistent checked result",
        )?;
        ensure(usage != Use::Statement, "unconsumed regex verdict")?;
        let (subject, pattern, target) = match (builtin, args) {
            (Builtin::Match, [subject, pattern]) => (subject, pattern, None),
            (Builtin::Match | Builtin::MatchAll, [subject, pattern, target]) => {
                (subject, pattern, Some(target))
            }
            _ => return self.unsupported(node, "regex command argument shape"),
        };
        let (mut subject, scalar) = self.word(subject)?;
        ensure(
            scalar == Scalar::String,
            "regex subject is not string typed",
        )?;
        self.retain(&mut subject, "regex_subject");
        let pattern = self.regex_pattern(pattern)?;
        let pattern = self.temp(&format!("sash::compile_regex({pattern})"));
        let matched = if let Some(target) = target {
            let (target, ty) = self.reference(id(target)?)?;
            ensure(
                ty.scalar == Scalar::String && ty.collection == Some(CollectionKind::Array),
                "regex target is not a string array",
            )?;
            let batch = self.temp("sash::Array<std::string>{}");
            let name = if builtin == Builtin::Match {
                "match"
            } else {
                "matchall"
            };
            let matched = self.temp(&format!("sash::{name}({subject}, {pattern}, {batch})"));
            self.line(&format!(
                "sash::append_batch({target}, std::move({batch}));"
            ));
            matched
        } else {
            self.temp(&format!("sash::match({subject}, {pattern})"))
        };
        self.line(&format!("last_status = {matched} ? 0 : 1;"));
        Ok(match usage {
            Use::Condition => Some(matched),
            Use::Forward => Some(self.temp("last_status")),
            Use::Discard => None,
            Use::Statement => unreachable!("checked above"),
        })
    }

    pub(super) fn begin_construction(&mut self, node: u64) -> Result<(), String> {
        for binding in self
            .checked
            .document
            .facts
            .binding_properties
            .scratch
            .iter()
            .filter(|binding| binding.node == Some(node))
        {
            let name = &self.names.bindings[binding.binding.as_str()];
            let ty = cpp_type(self.checked.binding_type(&binding.binding)?);
            self.line(&format!("{name} = {ty}{{}};"));
        }
        Ok(())
    }
}

fn static_text(expr: &Expr) -> Option<String> {
    match &expr.kind {
        ExprKind::Literal { value } | ExprKind::SingleQuoted { value } => Some(value.clone()),
        ExprKind::DoubleQuoted { parts } | ExprKind::Concat { parts } => {
            parts.iter().map(static_text).collect()
        }
        _ => None,
    }
}
