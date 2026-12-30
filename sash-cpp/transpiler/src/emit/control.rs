use super::*;

pub(super) struct LoopFrame {
    node: u64,
    reader_depth: usize,
    header_update: bool,
}

#[derive(Default)]
pub(super) struct PendingTransfers {
    returned: bool,
    loops: Vec<(u64, TransferKind)>,
}

impl PendingTransfers {
    pub(super) fn is_empty(&self) -> bool {
        !self.returned && self.loops.is_empty()
    }

    fn loop_target(&mut self, node: u64, kind: TransferKind) {
        if !self.loops.contains(&(node, kind)) {
            self.loops.push((node, kind));
        }
    }
}

impl Emitter<'_> {
    pub(super) fn transfer_scope<T>(
        &mut self,
        body: impl FnOnce(&mut Self) -> Result<T, String>,
    ) -> Result<T, String> {
        let parent_pending = std::mem::take(&mut self.pending);
        let parent_needs = std::mem::replace(&mut self.needs_pending, false);
        let start = self.output.len();
        let indent = self.indent;
        let result = body(self);
        if self.needs_pending {
            self.output.insert_str(
                start,
                &format!("{}SourceTransfer pending;\n", "    ".repeat(indent)),
            );
        }
        self.pending = parent_pending;
        self.needs_pending = parent_needs;
        result
    }

    pub(super) fn condition(&mut self, body: &Body) -> Result<String, String> {
        let (last, prefix) = body
            .statements()
            .split_last()
            .ok_or("empty condition body")?;
        for stmt in prefix {
            self.statement(stmt, Use::Statement)?;
        }
        self.statement(last, Use::Condition)?
            .ok_or_else(|| "condition has no result".into())
    }

    fn can_wrap_body(&self, body: &Body) -> Result<bool, String> {
        let root = id(body)?;
        let owner = self.checked.node_scope(root)?.id;
        let inside = |node| {
            self.checked
                .tree
                .ancestors(node)
                .any(|parent| parent == root)
        };
        for transfer in self.checked.transfers.values() {
            if transfer.source.node.is_some_and(inside) && !transfer.target.node.is_some_and(inside)
            {
                return Ok(false);
            }
        }
        for (node, value) in &self.checked.tree.nodes {
            if !inside(*node) || self.checked.node_scope(*node)?.id != owner {
                continue;
            }
            let returns = match value {
                AnyNode::Stmt(Stmt {
                    kind: StmtKind::ReturnProducer { .. },
                    ..
                }) => true,
                AnyNode::Stmt(Stmt {
                    kind: StmtKind::Command { .. },
                    ..
                }) => matches!(
                    self.checked.operation(*node)?.target,
                    CommandTarget::Builtin {
                        builtin: Builtin::Return
                    }
                ),
                _ => false,
            };
            if returns {
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub(super) fn header_condition(&mut self, body: &Body) -> Result<String, String> {
        self.expression_block("bool", |this| {
            let (last, prefix) = body
                .statements()
                .split_last()
                .ok_or("empty condition body")?;
            for stmt in prefix {
                this.statement(stmt, Use::Statement)?;
            }
            let expression = match &last.kind {
                StmtKind::Command { args, .. }
                    if matches!(
                        this.checked.operation(id(last)?)?.target,
                        CommandTarget::Builtin {
                            builtin: Builtin::Read
                        }
                    ) =>
                {
                    this.begin_construction(id(last)?)?;
                    return Ok(this.reader_value(last, args, None)?.into_code());
                }
                StmtKind::ArithTest { expression } => {
                    format!("({}) != 0", this.arithmetic(expression)?)
                }
                StmtKind::Command { args, .. }
                    if matches!(
                        this.checked.operation(id(last)?)?.target,
                        CommandTarget::Builtin {
                            builtin: Builtin::Test
                        }
                    ) =>
                {
                    let [Expr {
                        kind: ExprKind::Test { expression },
                        ..
                    }] = args.as_slice()
                    else {
                        return Err("test command has invalid arguments".into());
                    };
                    this.test_expression(expression)?
                }
                _ => {
                    return this
                        .statement(last, Use::Condition)?
                        .ok_or_else(|| "condition has no result".into());
                }
            };
            Ok(format!("source_test({expression})"))
        })
    }

    pub(super) fn if_condition(&mut self, body: &Body) -> Result<String, String> {
        if self.can_wrap_body(body)? {
            self.header_condition(body)
        } else {
            self.condition(body)
        }
    }

    pub(super) fn admit_header_group(&self, stmt: &Stmt) -> Result<(), String> {
        let mut child = id(stmt)?;
        for parent in self.checked.tree.ancestors(child) {
            match self.checked.tree.get(parent)? {
                AnyNode::Body(_)
                | AnyNode::Stmt(Stmt {
                    kind: StmtKind::Group { .. },
                    ..
                }) => child = parent,
                AnyNode::Stmt(Stmt {
                    kind: StmtKind::CFor { init, update, .. },
                    ..
                }) if init.id == Some(child) || update.id == Some(child) => return Ok(()),
                _ => break,
            }
        }
        self.unsupported(stmt, "command groups")
    }

    fn header_body(&mut self, body: &Body) -> Result<String, String> {
        let mut expressions = Vec::new();
        for stmt in body.statements() {
            let expression = match &stmt.kind {
                StmtKind::Group { body } => self.header_body(body)?,
                StmtKind::ArithTest { expression } => self.arithmetic_header(expression)?,
                StmtKind::Assignment {
                    op,
                    index: None,
                    value,
                    ..
                } if self.reference(id(stmt)?)?.1.collection.is_none() => {
                    let (target, ty) = self.reference(id(stmt)?)?;
                    self.expression_block(&cpp_type(ty), |this| {
                        this.begin_construction(id(stmt)?)?;
                        this.scalar_assignment(&target, *op, value, ty.scalar)
                    })?
                }
                _ => self.expression_block("void", |this| {
                    this.statement(stmt, Use::Statement)?;
                    Ok("void()".to_owned())
                })?,
            };
            expressions.push(expression);
        }
        Ok(expressions.join(", "))
    }

    pub(super) fn while_loop(
        &mut self,
        node: u64,
        until: bool,
        condition: &Body,
        body: &Body,
    ) -> Result<(), String> {
        self.loops.push(LoopFrame {
            node,
            reader_depth: self.reader_depth,
            header_update: true,
        });
        // An until loop only inverts the branch: its body reads the failed
        // condition's own status (DD#55), so no status is projected here.
        if self.can_wrap_body(condition)? {
            let condition = self.header_condition(condition)?;
            let condition = if until {
                format!("!({condition})")
            } else {
                condition
            };
            self.open(&format!("while ({condition})"));
            self.loop_contents(node, |this| this.body(body))?;
        } else {
            self.open("while (true)");
            self.loop_contents(node, |this| {
                let condition = this.condition(condition)?;
                let leave = if until {
                    condition
                } else {
                    format!("!({condition})")
                };
                this.line(&format!("if ({leave}) break;"));
                this.body(body)
            })?;
        }
        self.close("");
        self.loops.pop();
        self.finish_loop(node);
        Ok(())
    }

    pub(super) fn c_for_loop(
        &mut self,
        node: u64,
        init: &Body,
        condition: &Body,
        update: &Body,
        body: &Body,
    ) -> Result<(), String> {
        let header = self.can_wrap_body(init)?
            && self.can_wrap_body(condition)?
            && self.can_wrap_body(update)?;
        let init = if header {
            self.header_body(init)?
        } else {
            self.body(init)?;
            String::new()
        };
        self.loops.push(LoopFrame {
            node,
            reader_depth: self.reader_depth,
            header_update: header,
        });
        if header {
            let condition = if condition.statements().is_empty() {
                String::new()
            } else {
                self.header_condition(condition)?
            };
            let update = self.header_body(update)?;
            self.open(&format!("for ({init}; {condition}; {update})"));
            self.loop_contents(node, |this| this.body(body))?;
        } else {
            self.open("for (;;)");
            self.loop_contents(node, |this| {
                if !condition.statements().is_empty() {
                    let condition = this.condition(condition)?;
                    this.line(&format!("if (!({condition})) break;"));
                }
                this.body(body)
            })?;
            self.body(update)?;
        }
        self.close("");
        self.loops.pop();
        self.finish_loop(node);
        Ok(())
    }

    pub(super) fn loop_body(&mut self, node: u64, body: &Body) -> Result<(), String> {
        self.loops.push(LoopFrame {
            node,
            reader_depth: self.reader_depth,
            header_update: true,
        });
        self.loop_contents(node, |this| this.body(body))?;
        self.loops.pop();
        Ok(())
    }

    fn loop_contents(
        &mut self,
        node: u64,
        body: impl FnOnce(&mut Self) -> Result<(), String>,
    ) -> Result<(), String> {
        let parent = std::mem::take(&mut self.output);
        let indent = std::mem::replace(&mut self.indent, 0);
        let result = body(self);
        let contents = std::mem::replace(&mut self.output, parent);
        self.indent = indent;
        result?;
        let label = self.loop_labels.contains(&(node, TransferKind::Continue));
        if label {
            self.open("");
        }
        if !contents.is_empty() {
            self.line(&contents);
        }
        if label {
            self.close("");
            self.loop_label(node, TransferKind::Continue);
        }
        Ok(())
    }

    pub(super) fn finish_loop(&mut self, node: u64) {
        self.loop_label(node, TransferKind::Break);
        self.line("last_status = 0;");
    }

    fn loop_label(&mut self, node: u64, kind: TransferKind) {
        if self.loop_labels.contains(&(node, kind)) {
            self.line(&format!("loop_{kind:?}_{node}:;"));
        }
    }

    pub(super) fn source_return(&mut self, value: Option<&str>) {
        if self.reader_depth == 0 {
            self.line(&match value {
                Some(value) => format!("return {value};"),
                None => "return;".to_owned(),
            });
        } else {
            self.needs_pending = true;
            self.pending.returned = true;
            self.line(&format!(
                "pending = {{TransferKind::Return, 0, {}}};",
                value.unwrap_or("last_status")
            ));
            self.line("return;");
        }
    }

    pub(super) fn loop_transfer(&mut self, node: &Stmt, builtin: Builtin) -> Result<(), String> {
        let transfer = self
            .checked
            .transfers
            .get(&id(node)?)
            .ok_or("missing checked loop destination")?;
        let kind = if builtin == Builtin::Break {
            TransferKind::Break
        } else {
            TransferKind::Continue
        };
        ensure(transfer.kind == kind, "loop transfer kind disagrees")?;
        let target = transfer
            .target
            .node
            .ok_or("loop destination has no identity")?;
        self.transfer_to_loop(target, kind)
    }

    fn transfer_to_loop(&mut self, target: u64, kind: TransferKind) -> Result<(), String> {
        let position = self
            .loops
            .iter()
            .position(|frame| frame.node == target)
            .ok_or("loop destination is outside the emitted body")?;
        let frame = &self.loops[position];
        if frame.reader_depth != self.reader_depth {
            self.needs_pending = true;
            self.pending.loop_target(target, kind);
            self.line(&format!(
                "pending = {{TransferKind::{kind:?}, {target}, last_status}};"
            ));
            self.line("return;");
        } else if position + 1 == self.loops.len()
            && (kind == TransferKind::Break || frame.header_update)
        {
            self.line(match kind {
                TransferKind::Break => "break;",
                TransferKind::Continue => "continue;",
            });
        } else {
            if !self.loop_labels.contains(&(target, kind)) {
                self.loop_labels.push((target, kind));
            }
            self.line(&format!("goto loop_{kind:?}_{target};"));
        }
        Ok(())
    }

    pub(super) fn resume_transfer(&mut self, transfers: PendingTransfers) -> Result<(), String> {
        let mut outward = transfers.returned;
        for (node, kind) in transfers.loops {
            let frame = self
                .loops
                .iter()
                .find(|frame| frame.node == node)
                .ok_or("pending loop destination is outside the emitted body")?;
            if frame.reader_depth == self.reader_depth {
                self.open(&format!(
                    "if (pending.kind == TransferKind::{kind:?} && pending.target == {node})"
                ));
                self.line("pending.kind = TransferKind::None;");
                self.transfer_to_loop(node, kind)?;
                self.close("");
            } else {
                self.pending.loop_target(node, kind);
                outward = true;
            }
        }
        if !outward {
            return Ok(());
        }
        self.open("if (pending.kind != TransferKind::None)");
        if self.reader_depth > 0 {
            self.pending.returned |= transfers.returned;
            self.line("return;");
        } else if self.function.is_some() {
            self.open("if (pending.kind != TransferKind::Return)");
            self.line("throw std::logic_error(\"unresolved source loop transfer\");");
            self.close("");
            let result = self.return_kind()?;
            self.line(match result {
                ResultKind::Void => "return;",
                ResultKind::Status => "return pending.value;",
                ResultKind::Int => "return pending.value.status;",
            });
        } else {
            self.line("throw std::logic_error(\"unresolved source transfer\");");
        }
        self.close("");
        Ok(())
    }
}
