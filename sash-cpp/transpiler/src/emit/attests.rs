use super::*;

impl Emitter<'_> {
    pub(super) fn attest(
        &mut self,
        node: &Stmt,
        args: &[Expr],
        usage: Use,
    ) -> Result<Option<String>, String> {
        ensure(
            matches!(usage, Use::Statement | Use::Condition),
            "unsupported: discarded or forwarded attest",
        )?;
        let passed = match args {
            [subject, Expr {
                kind: ExprKind::Arithmetic { expression },
                ..
            }] => self.attest_convert(subject, expression, usage)?,
            [lead @ .., Expr {
                kind: ExprKind::Test { expression },
                ..
            }] => match lead {
                [_] => self.test(expression)?,
                [binder, subject] => {
                    self.attest_collection(node, &[binder], subject, expression)?
                }
                [key, value, subject] => {
                    self.attest_collection(node, &[key, value], subject, expression)?
                }
                _ => return self.unsupported(node, "attest form"),
            },
            _ => return self.unsupported(node, "attest form"),
        };
        if usage == Use::Condition {
            self.line(&format!("last_status = {passed} ? 0 : 1;"));
            Ok(Some(passed))
        } else {
            self.open(&format!("if (!{passed})"));
            self.line("throw sash::CommandError(1, \"attest failed the gate\");");
            self.close("");
            Ok(None)
        }
    }

    fn attest_convert(
        &mut self,
        subject: &Expr,
        predicate: &Arith,
        usage: Use,
    ) -> Result<String, String> {
        let ArithKind::ArithAssign { value, .. } = &predicate.kind else {
            return Err("converting attest has no assignment".into());
        };
        let source_reference = self.checked.reference(id(subject)?)?;
        let BindingRef::Ordinary { binding } = &source_reference.reference else {
            return Err("converting attest source is not an ordinary binding".into());
        };
        let (source, source_type) = self.reference(id(subject)?)?;
        let (target, target_type) = self.reference(id(predicate)?)?;
        ensure(
            source_type.collection.is_none()
                && target_type == ValueType::INT
                && source_reference.role == BindingRole::AttestSubject {},
            "converting attest subject/target type disagreement",
        )?;
        if usage == Use::Condition {
            self.line(&format!("{target} = 0;"));
        }
        let parsed = self.temp(&match source_type.scalar {
            Scalar::String => format!("sash::parse_int({source})"),
            Scalar::Int => format!("std::optional<std::int64_t>{{{source}}}"),
        });
        let passed = self.temp(&format!("{parsed}.has_value()"));
        self.open(&format!("if ({passed})"));
        let previous = self
            .converted_integer
            .replace((binding.clone(), format!("*{parsed}")));
        let emitted = self.arithmetic(value);
        self.converted_integer = previous;
        let value = emitted?;
        self.line(&format!("{target} = {value};"));
        self.close("");
        Ok(passed)
    }

    fn attest_collection(
        &mut self,
        node: &Stmt,
        binders: &[&Expr],
        subject: &Expr,
        predicate: &Test,
    ) -> Result<String, String> {
        let (collection, ty) = self.reference(id(subject)?)?;
        let kind = if binders.len() == 1 {
            CollectionKind::Array
        } else {
            CollectionKind::Map
        };
        ensure(
            ty.collection == Some(kind)
                && self.checked.reference(id(subject)?)?.role == BindingRole::AttestSubject {},
            "attest subject/type disagreement",
        )?;
        let result = self.temp("true");
        let entry = self.names.generated("attest_element");
        self.open(&format!("for (const auto& {entry} : {collection})"));
        let previous = std::mem::take(&mut self.predicate_types);
        let emitted: Result<(), String> = (|| {
            if binders.len() == 2 {
                self.predicate_binding(
                    node,
                    binders[0],
                    Scalar::String,
                    &format!("{entry}.first"),
                )?;
            }
            self.predicate_binding(
                node,
                binders[binders.len() - 1],
                ty.scalar,
                &format!("{entry}.second"),
            )?;
            let passed = self.test(predicate)?;
            self.line(&format!("if (!{passed}) {{ {result} = false; break; }}"));
            Ok(())
        })();
        self.predicate_types = previous;
        emitted?;
        self.close("");
        Ok(result)
    }

    fn predicate_binding(
        &mut self,
        site: &Stmt,
        operand: &Expr,
        element: Scalar,
        value: &str,
    ) -> Result<(), String> {
        let reference = self.checked.reference(id(operand)?)?;
        let BindingRef::Ordinary { binding } = &reference.reference else {
            return Err("attest binder is not an ordinary binding".into());
        };
        let owner = self.checked.scope(self.checked.binding(binding)?.owner)?;
        ensure(
            reference.role == BindingRole::PredicateBinder {}
                && matches!(owner.owner, ScopeKind::Predicate { .. })
                && owner.node == site.id,
            "attest binder has wrong predicate owner or role",
        )?;
        let mut scalar = None;
        for (node, usage) in &self.checked.references {
            if usage.reference != reference.reference || usage.role != (BindingRole::Value {}) {
                continue;
            }
            let checked = self
                .checked
                .scalar_words
                .get(node)
                .and_then(|value| **value)
                .ok_or("missing predicate read scalar type")?;
            ensure(
                scalar.is_none_or(|previous| previous == checked),
                "predicate read scalar types disagree",
            )?;
            scalar = Some(checked);
        }
        let ty = ValueType {
            scalar: scalar.ok_or("predicate binder has no checked reads")?,
            collection: None,
        };
        ensure(
            ty.scalar == element || ty.scalar == Scalar::String,
            "predicate binder/collection element disagreement",
        )?;
        if self.checked.types.contains_key(binding.as_str()) {
            ensure(
                self.checked.binding_type(binding)? == ty,
                "attest binder/checked type disagreement",
            )?;
        }
        self.predicate_types.insert(binding.clone(), ty);
        let value = if ty.scalar == Scalar::String {
            text(value, element)
        } else {
            value.to_owned()
        };
        self.line(&format!(
            "[[maybe_unused]] const {}& {} = {value};",
            cpp_type(ty),
            self.names.bindings[binding.as_str()]
        ));
        Ok(())
    }
}
