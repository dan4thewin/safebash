//! Canonical, inert JSON: source structure and links to the facts actually checked.

use serde_json::{json, Map, Value};

use crate::ir::*;
use crate::{PreparedProgram, TaintEnforcement};

mod facts;

pub(crate) const IR_VERSION: u64 = 12;

pub(crate) fn emit_ir(prepared: &PreparedProgram) -> String {
    let ssa_taint = prepared
        .validation
        .ssa_taint
        .expect("IR export requires the SSA taint output gate");
    let document = json!({
        "ir_version": IR_VERSION,
        "producer": {
            "name": "sash",
            "version": env!("CARGO_PKG_VERSION"),
        },
        "validation": {
            "structure": "enforced",
            "binding_resolution": "enforced",
            "types": "enforced",
            "source_taint": enforcement(prepared.validation.source_taint),
            "ssa_taint": enforcement(ssa_taint),
        },
        "qualifications": {
            "command_resolution": "producer_filesystem",
            "lowering_observations": "native_linux",
        },
        "capabilities": {
            "signal_plan": {"status": "unavailable"},
        },
        "program": program(&prepared.source.readable),
        "facts": facts::emit(prepared),
    });
    let mut text = serde_json::to_string_pretty(&document).expect("JSON values are serializable");
    text.push('\n');
    text
}

fn enforcement(value: TaintEnforcement) -> &'static str {
    match value {
        TaintEnforcement::Enforced => "enforced",
        TaintEnforcement::Bypassed => "bypassed",
    }
}

fn program(program: &Program) -> Value {
    json!({
        "body": body(&program.statements),
        "exit": program.exit_block.as_ref().map(body),
        "err": program.err_block.as_ref().map(body),
    })
}

fn source(source: NodeSource) -> Value {
    json!({
        "node": source.id.map(|id| id.0),
        "origin": origin(source.origin),
    })
}

fn origin(origin: SourceOrigin) -> Value {
    match origin {
        SourceOrigin::Exact { start, end } => json!({
            "kind": "exact",
            "start_line": start.line, "start_column": start.col,
            "end_line": end.line, "end_column": end.col,
        }),
        SourceOrigin::Enclosing(at) => json!({
            "kind": "enclosing", "line": at.line, "column": at.col,
        }),
        SourceOrigin::Generated => json!({"kind": "generated"}),
    }
}

fn node(source: NodeSource, fields: Value) -> Value {
    let Value::Object(fields) = fields else {
        unreachable!("IR node fields are constructed as a JSON object")
    };
    let mut object = Map::new();
    object.insert("id".into(), json!(source.id.map(|id| id.0)));
    object.extend(fields);
    object.insert("origin".into(), origin(source.origin));
    Value::Object(object)
}

fn body(value: &Body) -> Value {
    node(
        value.source,
        json!({"kind": "body", "statements": sequence(value, stmt)}),
    )
}

fn sequence<T>(items: &[T], render: impl Fn(&T) -> Value) -> Value {
    Value::Array(items.iter().map(render).collect())
}

fn var_type(value: VarType) -> &'static str {
    match value {
        VarType::String => "string",
        VarType::Int => "int",
    }
}

fn assign_op(value: &AssignOp) -> &'static str {
    match value {
        AssignOp::Set => "set",
        AssignOp::Append => "append",
        AssignOp::Arith(op) => arith_op(*op),
    }
}

fn decl_keyword(value: &DeclKeyword) -> &'static str {
    match value {
        DeclKeyword::Declare => "declare",
        DeclKeyword::Export => "export",
        DeclKeyword::Readonly => "readonly",
    }
}

fn redirect_op(value: RedirectOp) -> &'static str {
    match value {
        RedirectOp::Write => "write",
        RedirectOp::Append => "append",
        RedirectOp::Read => "read",
        RedirectOp::DupOutput => "dup_output",
        RedirectOp::DupInput => "dup_input",
        RedirectOp::ReadWrite => "read_write",
    }
}

fn list_op(value: &ListOp) -> &'static str {
    match value {
        ListOp::And => "and",
        ListOp::Or => "or",
        ListOp::Background => "background",
    }
}

fn arith_op(value: IrArithOp) -> &'static str {
    match value {
        IrArithOp::Add => "add",
        IrArithOp::Sub => "sub",
        IrArithOp::Mul => "mul",
        IrArithOp::Div => "div",
        IrArithOp::Mod => "mod",
        IrArithOp::Pow => "pow",
        IrArithOp::Eq => "eq",
        IrArithOp::Ne => "ne",
        IrArithOp::Lt => "lt",
        IrArithOp::Le => "le",
        IrArithOp::Gt => "gt",
        IrArithOp::Ge => "ge",
        IrArithOp::And => "and",
        IrArithOp::Or => "or",
        IrArithOp::Shl => "shl",
        IrArithOp::Shr => "shr",
        IrArithOp::BitAnd => "bit_and",
        IrArithOp::BitOr => "bit_or",
        IrArithOp::BitXor => "bit_xor",
    }
}

fn unary_arith_op(value: IrUnaryArithOp) -> &'static str {
    match value {
        IrUnaryArithOp::Neg => "neg",
        IrUnaryArithOp::Pos => "pos",
        IrUnaryArithOp::Not => "not",
        IrUnaryArithOp::BitNot => "bit_not",
    }
}

/// Total over StmtKind; do not add a wildcard.
fn stmt(value: &Statement) -> Value {
    let fields = match &value.kind {
        StmtKind::Assignment(a) => json!({
            "kind": "assignment", "name": a.name, "op": assign_op(&a.op),
            "index": a.index.as_ref().map(expr), "value": expr(&a.value),
        }),
        StmtKind::Declaration(d) => json!({
            "kind": "declaration", "keyword": decl_keyword(&d.keyword),
            "type": var_type(d.var_type), "flags": d.flags,
            "assignments": sequence(&d.assignments, decl_assignment),
        }),
        StmtKind::Command(c) => json!({
            "kind": "command", "name": expr(&c.name), "source_name": c.source_name,
            "args": sequence(&c.args, expr), "best_effort": c.best_effort,
        }),
        StmtKind::Pipeline(p) => json!({
            "kind": "pipeline", "negated": p.negated, "commands": sequence(&p.commands, stmt),
        }),
        StmtKind::If(f) => if_stmt(f),
        StmtKind::While(w) => json!({
            "kind": "while", "until": w.until, "condition": body(&w.condition), "body": body(&w.body),
        }),
        StmtKind::CFor(f) => json!({
            "kind": "c_for", "init": body(&f.init), "condition": body(&f.condition),
            "update": body(&f.update), "body": body(&f.body),
        }),
        StmtKind::For(f) => json!({
            "kind": "for", "variable": f.variable, "words": sequence(&f.words, expr),
            "body": body(&f.body),
        }),
        StmtKind::Case(c) => json!({
            "kind": "case", "op": c.op, "value": expr(&c.value), "items": sequence(&c.items, case_item),
        }),
        StmtKind::Function(f) => function(f),
        StmtKind::Redirected(r) => json!({
            "kind": "redirected", "statement": stmt(&r.body), "redirects": sequence(&r.redirects, redirect),
        }),
        StmtKind::List(l) => json!({
            "kind": "list", "op": list_op(&l.op), "left": stmt(&l.left), "right": stmt(&l.right),
        }),
        StmtKind::Group(g) => json!({"kind": "group", "body": body(&g.body)}),
        StmtKind::Suppressed(inner) => json!({"kind": "suppressed", "statement": stmt(inner)}),
        StmtKind::Negated(inner) => json!({"kind": "negated", "statement": stmt(inner)}),
        StmtKind::ReturnProducer(inner) => {
            json!({"kind": "return_producer", "statement": stmt(inner)})
        }
        StmtKind::ArithTest(a) => json!({"kind": "arith_test", "expression": arith(a)}),
    };
    node(value.source, fields)
}

fn if_stmt(value: &If) -> Value {
    json!({
        "kind": "if", "condition": body(&value.condition), "then": body(&value.then_body),
        "elifs": sequence(&value.elif_clauses, |clause| json!({
            "condition": body(&clause.condition), "body": body(&clause.body),
        })),
        "else": value.else_body.as_ref().map(body),
    })
}

fn case_item(value: &CaseItem) -> Value {
    json!({
        "default": value.is_default, "patterns": sequence(&value.patterns, expr),
        "body": body(&value.body),
    })
}

fn function(value: &Function) -> Value {
    let annotation = match value.return_type {
        VarType::Int => Some("int"),
        VarType::String => None,
    };
    json!({
        "kind": "function", "name": value.name,
        "parameters": sequence(&value.params, parameter),
        "return_annotation": annotation, "body": body(&value.body),
    })
}

/// DD#141: a named parameter as written; the calls decide an unannotated
/// one's type, in `facts.types`.
fn parameter(value: &Param) -> Value {
    node(
        value.source,
        json!({
            "kind": "parameter", "name": value.name,
            "annotation": value.annotation.map(var_type),
        }),
    )
}

fn decl_assignment(value: &DeclAssignment) -> Value {
    node(
        value.source,
        json!({
            "kind": "declaration_target", "name": value.name, "value": value.value.as_ref().map(expr),
        }),
    )
}

fn redirect(value: &Redirect) -> Value {
    json!({"fd": value.fd, "op": redirect_op(value.op), "target": expr(&value.target)})
}

/// Total over ExprKind; do not add a wildcard.
fn expr(value: &Expr) -> Value {
    let fields = match &value.kind {
        ExprKind::Literal(s) => json!({"kind": "literal", "value": s}),
        ExprKind::SingleQuoted(s) => json!({"kind": "single_quoted", "value": s}),
        ExprKind::SimpleExpansion(name) => json!({"kind": "simple_expansion", "name": name}),
        ExprKind::DoubleQuoted(parts) => {
            json!({"kind": "double_quoted", "parts": sequence(parts, expr)})
        }
        ExprKind::Concat(parts) => json!({"kind": "concat", "parts": sequence(parts, expr)}),
        ExprKind::Array(items) => json!({"kind": "array", "items": sequence(items, expr)}),
        ExprKind::AssocArray(items) => json!({
            "kind": "assoc_array",
            "items": sequence(items, |(key, value)| json!({"key": key, "value": expr(value)})),
        }),
        ExprKind::ParameterExpansion(p) => json!({
            "kind": "parameter_expansion", "name": p.name, "operator": p.operator,
            "taint_off": p.taint_off, "index": p.index.as_ref().map(|e| expr(e)),
            "operand": p.operand.as_ref().map(|e| expr(e)),
        }),
        ExprKind::Subscript { name, index } => json!({
            "kind": "subscript", "name": name, "index": expr(index),
        }),
        // As written: an isolated call keeps its `exec` word, and
        // `facts.isolated_captures` says what that word means (DD#139 rule 6).
        ExprKind::CommandSubstitution(capture) => json!({
            "kind": "command_substitution", "producer": stmt(&capture.producer().written()),
        }),
        ExprKind::SlurpFile(path) => json!({"kind": "slurp_file", "path": expr(path)}),
        ExprKind::Arithmetic(a) => json!({"kind": "arithmetic", "expression": arith(a)}),
        ExprKind::Test(t) => json!({"kind": "test", "expression": test(t)}),
    };
    node(value.source, fields)
}

/// Total over TestExprKind; do not add a wildcard.
fn test(value: &TestExpr) -> Value {
    let fields = match &value.kind {
        TestExprKind::Unary { op, operand } => json!({
            "kind": "test_unary", "op": op, "operand": expr(operand),
        }),
        TestExprKind::Binary { left, op, right } => json!({
            "kind": "test_binary", "op": op, "left": expr(left), "right": expr(right),
        }),
        TestExprKind::Not(inner) => json!({"kind": "test_not", "expression": test(inner)}),
        TestExprKind::And(left, right) => json!({
            "kind": "test_and", "left": test(left), "right": test(right),
        }),
        TestExprKind::Or(left, right) => json!({
            "kind": "test_or", "left": test(left), "right": test(right),
        }),
    };
    node(value.source, fields)
}

/// Total over ArithExprKind; do not add a wildcard.
fn arith(value: &ArithExpr) -> Value {
    let fields = match &value.kind {
        ArithExprKind::Literal(n) => json!({"kind": "arith_literal", "value": n}),
        ArithExprKind::Var(name) => json!({"kind": "arith_var", "name": name}),
        ArithExprKind::DollarVar(name) => json!({"kind": "arith_dollar_var", "name": name}),
        ArithExprKind::BinOp { left, op, right } => json!({
            "kind": "arith_binary", "op": arith_op(*op), "left": arith(left), "right": arith(right),
        }),
        ArithExprKind::UnaryOp { op, operand } => json!({
            "kind": "arith_unary", "op": unary_arith_op(*op), "operand": arith(operand),
        }),
        ArithExprKind::Assign { var, value } => json!({
            "kind": "arith_assign", "name": var, "value": arith(value),
        }),
        ArithExprKind::Ternary {
            cond,
            true_val,
            false_val,
        } => json!({
            "kind": "arith_ternary", "condition": arith(cond),
            "then": arith(true_val), "else": arith(false_val),
        }),
        ArithExprKind::Comma(items) => {
            json!({"kind": "arith_comma", "items": sequence(items, arith)})
        }
        ArithExprKind::FuncCall { name, args } => json!({
            "kind": "arith_call", "name": name, "args": sequence(args, arith),
        }),
        ArithExprKind::Paren(inner) => json!({"kind": "arith_paren", "expression": arith(inner)}),
        ArithExprKind::Expansion(e) => json!({"kind": "arith_expansion", "expression": expr(e)}),
        ArithExprKind::Subscript { name, index } => json!({
            "kind": "arith_subscript", "name": name, "index": arith(index),
        }),
        ArithExprKind::CompoundAssign { .. }
        | ArithExprKind::PostIncDec { .. }
        | ArithExprKind::SubscriptAssign { .. } => {
            unreachable!("{}", ARITH_IR_MUTATION_INVARIANT)
        }
        ArithExprKind::PreIncDec { .. } => unreachable!("{}", PREFIX_INCDEC_INVARIANT),
    };
    node(value.source, fields)
}

#[cfg(test)]
mod invariant_tests {
    use super::*;

    #[test]
    fn export_and_multiple_flags_survive_whole_program_serialization() {
        let rendered = program(&Program {
            statements: vec![Statement::new(
                StmtKind::Declaration(Declaration {
                    keyword: DeclKeyword::Export,
                    var_type: VarType::String,
                    flags: vec!["-a".into(), "-r".into()],
                    assignments: vec![],
                }),
                Span::new(7, 1),
            )]
            .into(),
            exit_block: None,
            err_block: None,
        });
        let declaration = &rendered["body"]["statements"][0];
        assert_eq!(declaration["keyword"], "export");
        assert_eq!(declaration["flags"], json!(["-a", "-r"]));
        assert_eq!(declaration["id"], Value::Null);
        assert_eq!(
            declaration["origin"],
            json!({"kind": "enclosing", "line": 7, "column": 1})
        );
    }

    #[test]
    #[should_panic(expected = "lowered away at parse time")]
    fn arith_rejects_compound_assign() {
        arith(&ArithExpr::generated(ArithExprKind::CompoundAssign {
            var: "x".into(),
            op: IrArithOp::Add,
            value: Box::new(ArithExpr::generated(ArithExprKind::Literal(1))),
        }));
    }

    #[test]
    #[should_panic(expected = "lowered away at parse time")]
    fn arith_rejects_post_incdec() {
        arith(&ArithExpr::generated(ArithExprKind::PostIncDec {
            var: "x".into(),
            inc: true,
        }));
    }

    #[test]
    #[should_panic(expected = "lowered away at parse time")]
    fn arith_rejects_subscript_assign() {
        arith(&ArithExpr::generated(ArithExprKind::SubscriptAssign {
            name: "a".into(),
            index: Box::new(ArithExpr::generated(ArithExprKind::Literal(0))),
            op: None,
            value: Box::new(ArithExpr::generated(ArithExprKind::Literal(1))),
        }));
    }

    #[test]
    #[should_panic(expected = "prefix ++/-- never survives the parser")]
    fn arith_rejects_prefix_incdec() {
        arith(&ArithExpr::generated(ArithExprKind::PreIncDec {
            var: "x".into(),
            inc: true,
        }));
    }
}
