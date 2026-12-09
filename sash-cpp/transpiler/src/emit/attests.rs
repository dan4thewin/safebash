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
        let [lead @ .., Expr {
            kind: ExprKind::Test { expression },
            ..
        }] = args
        else {
            return self.unsupported(node, "converting attest");
        };
        let passed = match lead {
            [_] => self.test(expression)?,
            [binder, subject] => self.attest_collection(node, &[binder], subject, expression)?,
            [key, value, subject] => {
                self.attest_collection(node, &[key, value], subject, expression)?
            }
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
        let entry = format!("attest_element{}", id(node)?);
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
            self.names[binding.as_str()]
        ));
        Ok(())
    }
}
