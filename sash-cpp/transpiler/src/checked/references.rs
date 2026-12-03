use super::*;

impl Checked<'_> {
    pub(super) fn reference_name(&self, reference: &BindingRef) -> Result<&str, String> {
        match reference {
            BindingRef::Ordinary { binding } => Ok(&self.binding(binding)?.name),
            BindingRef::Arguments { .. } => Ok("args"),
            BindingRef::Slot { index, .. } => ["A", "B", "C", "D", "E"]
                .get(*index)
                .copied()
                .ok_or_else(|| "invalid collection slot".into()),
        }
    }

    pub(super) fn validate_reference_node(
        &self,
        node: u64,
        value: &BindingUse,
    ) -> Result<(), String> {
        let carrier = self.tree.get(node)?;
        let expected = self.reference_name(&value.reference)?;
        let (name, role) = match carrier {
            AnyNode::Stmt(stmt) => match &stmt.kind {
                StmtKind::Assignment { name, .. } => (name.as_str(), BindingRole::Target {}),
                StmtKind::For { variable, .. } => (variable.as_str(), BindingRole::Target {}),
                _ => return Err(format!("invalid reference statement at node {node}")),
            },
            AnyNode::Target(target) => {
                let DeclTargetKind::DeclarationTarget { name, .. } = &target.kind;
                (name.as_str(), BindingRole::Target {})
            }
            AnyNode::Expr(expr) => return self.validate_word_reference(expr, value, expected),
            AnyNode::Arith(arith) => match &arith.kind {
                ArithKind::ArithVar { name } | ArithKind::ArithDollarVar { name } => {
                    ensure(
                        matches!(
                            value.role,
                            BindingRole::Value {} | BindingRole::Container {}
                        ),
                        "arithmetic reference role disagreement",
                    )?;
                    (name.as_str(), value.role.clone())
                }
                ArithKind::ArithSubscript { name, .. } => (name.as_str(), BindingRole::Value {}),
                ArithKind::ArithAssign { name, .. }
                | ArithKind::ArithCompoundAssign { name, .. } => {
                    (name.as_str(), BindingRole::Target {})
                }
                _ => return Err(format!("invalid arithmetic reference at node {node}")),
            },
            AnyNode::Body(_) | AnyNode::Test(_) => {
                return Err(format!("invalid reference carrier at node {node}"))
            }
        };
        ensure(name == expected, "source name/reference disagreement")?;
        ensure(value.role == role, "source reference role disagreement")
    }

    fn validate_word_reference(
        &self,
        expr: &Expr,
        value: &BindingUse,
        expected: &str,
    ) -> Result<(), String> {
        match &expr.kind {
            ExprKind::SimpleExpansion { name } | ExprKind::ParameterExpansion { name, .. } => {
                ensure(
                    value.role == BindingRole::Value {},
                    "expansion reference is not a value",
                )?;
                if matches!(value.reference, BindingRef::Arguments { .. }) {
                    ensure(
                        name == "args"
                            || name == "#"
                            || name.parse::<u64>().is_ok_and(|index| index > 0),
                        "argument reference/source disagreement",
                    )
                } else {
                    ensure(name == expected, "source name/reference disagreement")
                }
            }
            ExprKind::Subscript { name, .. } => {
                ensure(
                    matches!(value.role, BindingRole::Value {} | BindingRole::Target {}),
                    "subscript reference role disagreement",
                )?;
                ensure(name == expected, "source name/reference disagreement")
            }
            ExprKind::Literal { value: name } | ExprKind::SingleQuoted { value: name } => {
                ensure(
                    !matches!(value.role, BindingRole::Value {}),
                    "literal binding operand has a value role",
                )?;
                ensure(name == expected, "source name/reference disagreement")
            }
            ExprKind::Concat { parts } => {
                ensure(
                    matches!(value.role, BindingRole::CollectionArgument { .. }),
                    "concatenation reference is not a collection argument",
                )?;
                let [prefix, name] = parts.as_slice() else {
                    return Err("collection argument has invalid source shape".into());
                };
                ensure(
                    literal(prefix)? == "=" && literal(name)? == expected,
                    "collection argument source/reference disagreement",
                )
            }
            _ => Err(format!(
                "invalid reference expression at node {:?}",
                expr.id
            )),
        }
    }
}
