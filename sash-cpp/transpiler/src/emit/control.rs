use super::*;

impl Emitter<'_> {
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

    pub(super) fn while_loop(
        &mut self,
        node: u64,
        until: bool,
        condition: &Body,
        body: &Body,
    ) -> Result<(), String> {
        self.loops.push((node, self.reader_depth));
        self.open("while (true)");
        self.open("");
        let condition = self.condition(condition)?;
        let condition = if until {
            self.negate_condition(&condition)
        } else {
            condition
        };
        self.line(&format!("if (!({condition})) break;"));
        self.body(body)?;
        self.close("");
        self.loop_label(node, TransferKind::Continue);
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
        self.body(init)?;
        self.loops.push((node, self.reader_depth));
        self.open("for (;;)");
        self.open("");
        if !condition.statements().is_empty() {
            let condition = self.condition(condition)?;
            self.line(&format!("if (!({condition})) break;"));
        }
        self.body(body)?;
        self.close("");
        self.loop_label(node, TransferKind::Continue);
        self.body(update)?;
        self.close("");
        self.loops.pop();
        self.finish_loop(node);
        Ok(())
    }

    pub(super) fn loop_body(&mut self, node: u64, body: &Body) -> Result<(), String> {
        self.loops.push((node, self.reader_depth));
        self.open("");
        self.body(body)?;
        self.close("");
        self.loop_label(node, TransferKind::Continue);
        self.loops.pop();
        Ok(())
    }

    pub(super) fn finish_loop(&mut self, node: u64) {
        self.loop_label(node, TransferKind::Break);
        self.line("last_status = 0;");
    }

    fn has_loop_target(&self, node: u64, kind: TransferKind) -> bool {
        self.checked
            .transfers
            .values()
            .any(|transfer| transfer.target.node == Some(node) && transfer.kind == kind)
    }

    fn loop_label(&mut self, node: u64, kind: TransferKind) {
        if self.has_loop_target(node, kind) {
            self.line(&format!("loop_{kind:?}_{node}:;"));
        }
    }

    pub(super) fn source_return(&mut self, value: Option<&str>) {
        if self.reader_depth == 0 {
            self.line(&format!("return {};", value.unwrap_or("")));
        } else {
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
        let (_, depth) = self
            .loops
            .iter()
            .find(|(node, _)| *node == target)
            .ok_or("loop destination is outside the emitted body")?;
        if *depth == self.reader_depth {
            self.line(&format!("goto loop_{kind:?}_{target};"));
        } else {
            self.line(&format!(
                "pending = {{TransferKind::{kind:?}, {target}, last_status}};"
            ));
            self.line("return;");
        }
        Ok(())
    }

    pub(super) fn resume_transfer(&mut self) -> Result<(), String> {
        for (node, depth) in self.loops.clone() {
            if depth != self.reader_depth {
                continue;
            }
            for kind in [TransferKind::Break, TransferKind::Continue] {
                if self.has_loop_target(node, kind) {
                    self.open(&format!(
                        "if (pending.kind == TransferKind::{kind:?} && pending.target == {node})"
                    ));
                    self.line("pending.kind = TransferKind::None;");
                    self.line(&format!("goto loop_{kind:?}_{node};"));
                    self.close("");
                }
            }
        }
        self.open("if (pending.kind != TransferKind::None)");
        if self.reader_depth > 0 {
            self.line("return;");
        } else if self.anonymous_body || self.function.is_some() {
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
