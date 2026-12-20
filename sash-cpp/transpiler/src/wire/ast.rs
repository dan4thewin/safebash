use super::{required, Node};
use serde::Deserialize;

tagged!(Origin {
    Exact { start_line: u64, start_column: u64, end_line: u64, end_column: u64 },
    Enclosing { line: u64, column: u64 },
    Generated {},
});
record!(Source { node: Option<u64>, origin: Origin });
record!(Position {
    line: u64,
    column: u64
});
record!(Program { body: Body, exit: Option<Body>, err: Option<Body> });
choices!(Scalar { String, Int });
choices!(CollectionKind { Array, Map });
choices!(Annotation { Int });
choices!(DeclKeyword {
    Declare,
    Export,
    Readonly
});
choices!(AssignOp {
    Set,
    Append,
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Pow,
    Shl,
    Shr,
    BitAnd,
    BitOr,
    BitXor
});
choices!(BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Pow,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
    Shl,
    Shr,
    BitAnd,
    BitOr,
    BitXor
});
choices!(UnaryOp {
    Neg,
    Pos,
    Not,
    BitNot
});
choices!(ListOp {
    And,
    Or,
    Background
});
choices!(RedirectOp {
    Write,
    Append,
    Read,
    DupOutput,
    DupInput,
    ReadWrite
});

pub(crate) type Body = Node<BodyKind>;
pub(crate) type Stmt = Node<StmtKind>;
pub(crate) type Expr = Node<ExprKind>;
pub(crate) type Arith = Node<ArithKind>;
pub(crate) type Test = Node<TestKind>;
pub(crate) type DeclTarget = Node<DeclTargetKind>;
pub(crate) type Param = Node<ParamKind>;

tagged!(BodyKind { Body { statements: Vec<Stmt> } });
impl Body {
    pub fn statements(&self) -> &[Stmt] {
        let BodyKind::Body { statements } = &self.kind;
        statements
    }
}

tagged!(StmtKind {
    Assignment { name: String, op: AssignOp, index: Option<Expr>, value: Expr },
    Declaration { keyword: DeclKeyword, r#type: Scalar, flags: Vec<String>, assignments: Vec<DeclTarget> },
    Command { name: Expr, source_name: Option<String>, args: Vec<Expr>, best_effort: bool },
    Pipeline { negated: bool, commands: Vec<Stmt> },
    If { condition: Body, then: Body, elifs: Vec<Elif>, r#else: Option<Body> },
    While { until: bool, condition: Body, body: Body },
    CFor { init: Body, condition: Body, update: Body, body: Body },
    For { variable: String, words: Vec<Expr>, body: Body },
    Case { op: String, value: Expr, items: Vec<CaseItem> },
    Function { name: String, parameters: Vec<Param>, return_annotation: Option<Annotation>, body: Body },
    Redirected { statement: Box<Stmt>, redirects: Vec<Redirect> },
    List { op: ListOp, left: Box<Stmt>, right: Box<Stmt> },
    Group { body: Body },
    Suppressed { statement: Box<Stmt> },
    Negated { statement: Box<Stmt> },
    ReturnProducer { statement: Box<Stmt> },
    ArithTest { expression: Arith },
});
record!(Elif {
    condition: Body,
    body: Body
});
record!(CaseItem { default: bool, patterns: Vec<Expr>, body: Body });
record!(Redirect { fd: Option<u32>, op: RedirectOp, target: Expr });
tagged!(DeclTargetKind { DeclarationTarget { name: String, value: Option<Expr> } });
tagged!(ParamKind { Parameter { name: String, annotation: Option<Scalar> } });

tagged!(ExprKind {
    Literal { value: String },
    SingleQuoted { value: String },
    SimpleExpansion { name: String },
    DoubleQuoted { parts: Vec<Expr> },
    Concat { parts: Vec<Expr> },
    Array { items: Vec<Expr> },
    AssocArray { items: Vec<MapItem> },
    ParameterExpansion { name: String, operator: Option<String>, taint_off: bool, index: Option<Box<Expr>>, operand: Option<Box<Expr>> },
    Subscript { name: String, index: Box<Expr> },
    CommandSubstitution { producer: Box<Stmt> },
    SlurpFile { path: Box<Expr> },
    Arithmetic { expression: Arith },
    Test { expression: Test },
});
record!(MapItem {
    key: String,
    value: Expr
});

tagged!(TestKind {
    TestUnary { op: String, operand: Box<Expr> },
    TestBinary { op: String, left: Box<Expr>, right: Box<Expr> },
    TestNot { expression: Box<Test> },
    TestAnd { left: Box<Test>, right: Box<Test> },
    TestOr { left: Box<Test>, right: Box<Test> },
});

tagged!(ArithKind {
    ArithLiteral { value: i64 },
    ArithVar { name: String },
    ArithDollarVar { name: String },
    ArithBinary { op: BinaryOp, left: Box<Arith>, right: Box<Arith> },
    ArithUnary { op: UnaryOp, operand: Box<Arith> },
    ArithAssign { name: String, value: Box<Arith> },
    ArithCompoundAssign { name: String, op: BinaryOp, value: Box<Arith> },
    ArithTernary { condition: Box<Arith>, then: Box<Arith>, r#else: Box<Arith> },
    ArithComma { items: Vec<Arith> },
    ArithCall { name: String, args: Vec<Arith> },
    ArithParen { expression: Box<Arith> },
    ArithExpansion { expression: Box<Expr> },
    ArithSubscript { name: String, index: Box<Arith> },
});
