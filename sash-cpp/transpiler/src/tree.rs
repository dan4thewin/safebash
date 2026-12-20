use crate::wire::ast::*;
use crate::wire::Node;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug)]
pub(crate) enum AnyNode<'a> {
    Body(&'a Body),
    Stmt(&'a Stmt),
    Expr(&'a Expr),
    Arith(&'a Arith),
    Test(&'a Test),
    Target(&'a DeclTarget),
    Param(&'a Param),
}

pub(crate) fn id<K>(node: &Node<K>) -> Result<u64, String> {
    node.id
        .ok_or_else(|| format!("unidentified source node at {:?}", node.origin))
}

pub(crate) fn locate<K>(node: &Node<K>, error: String) -> String {
    if error.contains(", node ") {
        return error;
    }
    let location = match &node.origin {
        Origin::Exact {
            start_line,
            start_column,
            ..
        } => format!("{start_line}:{start_column}"),
        Origin::Enclosing { line, column } => format!("{line}:{column} (enclosing)"),
        Origin::Generated {} => "generated".to_owned(),
    };
    format!("{error} at {location}, node {:?}", node.id)
}

impl<'a> AnyNode<'a> {
    pub fn id(self) -> Result<u64, String> {
        match self {
            Self::Body(n) => id(n),
            Self::Stmt(n) => id(n),
            Self::Expr(n) => id(n),
            Self::Arith(n) => id(n),
            Self::Test(n) => id(n),
            Self::Target(n) => id(n),
            Self::Param(n) => id(n),
        }
    }

    pub fn origin(self) -> &'a Origin {
        match self {
            Self::Body(n) => &n.origin,
            Self::Stmt(n) => &n.origin,
            Self::Expr(n) => &n.origin,
            Self::Arith(n) => &n.origin,
            Self::Test(n) => &n.origin,
            Self::Target(n) => &n.origin,
            Self::Param(n) => &n.origin,
        }
    }

    pub fn children(self) -> Vec<Self> {
        match self {
            Self::Body(n) => n.statements().iter().map(Self::Stmt).collect(),
            Self::Stmt(n) => statement_children(&n.kind),
            Self::Expr(n) => expression_children(&n.kind),
            Self::Arith(n) => arithmetic_children(&n.kind),
            Self::Test(n) => test_children(&n.kind),
            Self::Target(n) => {
                let DeclTargetKind::DeclarationTarget { value, .. } = &n.kind;
                value.iter().map(Self::Expr).collect()
            }
            Self::Param(_) => Vec::new(),
        }
    }
}

fn statement_children(kind: &StmtKind) -> Vec<AnyNode<'_>> {
    use AnyNode::*;
    match kind {
        StmtKind::Assignment { index, value, .. } => index
            .iter()
            .chain(std::iter::once(value))
            .map(Expr)
            .collect(),
        StmtKind::Declaration { assignments, .. } => assignments.iter().map(Target).collect(),
        StmtKind::Command { name, args, .. } => {
            std::iter::once(name).chain(args).map(Expr).collect()
        }
        StmtKind::Pipeline { commands, .. } => commands.iter().map(Stmt).collect(),
        StmtKind::If {
            condition,
            then,
            elifs,
            r#else,
        } => {
            let mut children = vec![Body(condition), Body(then)];
            for arm in elifs {
                children.extend([Body(&arm.condition), Body(&arm.body)]);
            }
            children.extend(r#else.iter().map(Body));
            children
        }
        StmtKind::While {
            condition, body, ..
        } => vec![Body(condition), Body(body)],
        StmtKind::CFor {
            init,
            condition,
            update,
            body,
        } => {
            vec![Body(init), Body(condition), Body(update), Body(body)]
        }
        StmtKind::For { words, body, .. } => words
            .iter()
            .map(Expr)
            .chain(std::iter::once(Body(body)))
            .collect(),
        StmtKind::Case { value, items, .. } => {
            let mut children = vec![Expr(value)];
            for item in items {
                children.extend(item.patterns.iter().map(Expr));
                children.push(Body(&item.body));
            }
            children
        }
        StmtKind::Function {
            parameters, body, ..
        } => parameters
            .iter()
            .map(Param)
            .chain(std::iter::once(Body(body)))
            .collect(),
        StmtKind::Group { body } => vec![Body(body)],
        StmtKind::Redirected {
            statement,
            redirects,
        } => std::iter::once(Stmt(statement))
            .chain(redirects.iter().map(|redirect| Expr(&redirect.target)))
            .collect(),
        StmtKind::List { left, right, .. } => vec![Stmt(left), Stmt(right)],
        StmtKind::Suppressed { statement }
        | StmtKind::Negated { statement }
        | StmtKind::ReturnProducer { statement } => vec![Stmt(statement)],
        StmtKind::ArithTest { expression } => vec![Arith(expression)],
    }
}

fn expression_children(kind: &ExprKind) -> Vec<AnyNode<'_>> {
    use AnyNode::*;
    match kind {
        ExprKind::Literal { .. }
        | ExprKind::SingleQuoted { .. }
        | ExprKind::SimpleExpansion { .. } => Vec::new(),
        ExprKind::DoubleQuoted { parts } | ExprKind::Concat { parts } => {
            parts.iter().map(Expr).collect()
        }
        ExprKind::Array { items } => items.iter().map(Expr).collect(),
        ExprKind::AssocArray { items } => items.iter().map(|item| Expr(&item.value)).collect(),
        ExprKind::ParameterExpansion { index, operand, .. } => index
            .iter()
            .chain(operand)
            .map(|child| Expr(child))
            .collect(),
        ExprKind::Subscript { index, .. } => vec![Expr(index)],
        ExprKind::CommandSubstitution { producer } => vec![Stmt(producer)],
        ExprKind::SlurpFile { path } => vec![Expr(path)],
        ExprKind::Arithmetic { expression } => vec![Arith(expression)],
        ExprKind::Test { expression } => vec![Test(expression)],
    }
}

fn arithmetic_children(kind: &ArithKind) -> Vec<AnyNode<'_>> {
    use AnyNode::*;
    match kind {
        ArithKind::ArithLiteral { .. }
        | ArithKind::ArithVar { .. }
        | ArithKind::ArithDollarVar { .. } => Vec::new(),
        ArithKind::ArithBinary { left, right, .. } => vec![Arith(left), Arith(right)],
        ArithKind::ArithUnary { operand, .. } => vec![Arith(operand)],
        ArithKind::ArithAssign { value, .. } | ArithKind::ArithCompoundAssign { value, .. } => {
            vec![Arith(value)]
        }
        ArithKind::ArithTernary {
            condition,
            then,
            r#else,
        } => {
            vec![Arith(condition), Arith(then), Arith(r#else)]
        }
        ArithKind::ArithComma { items } => items.iter().map(Arith).collect(),
        ArithKind::ArithCall { args, .. } => args.iter().map(Arith).collect(),
        ArithKind::ArithParen { expression } => vec![Arith(expression)],
        ArithKind::ArithExpansion { expression } => vec![Expr(expression)],
        ArithKind::ArithSubscript { index, .. } => vec![Arith(index)],
    }
}

fn test_children(kind: &TestKind) -> Vec<AnyNode<'_>> {
    use AnyNode::*;
    match kind {
        TestKind::TestUnary { operand, .. } => vec![Expr(operand)],
        TestKind::TestBinary { left, right, .. } => vec![Expr(left), Expr(right)],
        TestKind::TestNot { expression } => vec![Test(expression)],
        TestKind::TestAnd { left, right } | TestKind::TestOr { left, right } => {
            vec![Test(left), Test(right)]
        }
    }
}

#[derive(Default)]
pub(crate) struct Tree<'a> {
    pub nodes: BTreeMap<u64, AnyNode<'a>>,
    pub parents: BTreeMap<u64, Option<u64>>,
}

impl<'a> Tree<'a> {
    pub fn new(program: &'a Program) -> Result<Self, String> {
        let mut tree = Self::default();
        for body in std::iter::once(&program.body)
            .chain(&program.exit)
            .chain(&program.err)
        {
            tree.insert(AnyNode::Body(body), None)?;
        }
        Ok(tree)
    }

    fn insert(&mut self, node: AnyNode<'a>, parent: Option<u64>) -> Result<(), String> {
        let id = node.id()?;
        if self.nodes.insert(id, node).is_some() {
            return Err(format!("duplicate source node {id}"));
        }
        check_origin(node.origin())?;
        self.parents.insert(id, parent);
        for child in node.children() {
            self.insert(child, Some(id))?;
        }
        Ok(())
    }

    pub fn get(&self, id: u64) -> Result<AnyNode<'a>, String> {
        self.nodes
            .get(&id)
            .copied()
            .ok_or_else(|| format!("dangling source node {id}"))
    }

    pub fn source(&self, source: &Source) -> Result<(), String> {
        check_origin(&source.origin)?;
        if let Some(id) = source.node {
            if self.get(id)?.origin() != &source.origin {
                return Err(format!("source origin disagrees at node {id}"));
            }
        }
        Ok(())
    }

    pub fn ancestors(&self, mut id: u64) -> impl Iterator<Item = u64> + '_ {
        std::iter::from_fn(move || {
            let parent = self.parents.get(&id).copied().flatten()?;
            id = parent;
            Some(parent)
        })
    }
}

fn check_origin(origin: &Origin) -> Result<(), String> {
    let valid = match origin {
        Origin::Generated {} => true,
        Origin::Enclosing { line, column } => *line > 0 && *column > 0,
        Origin::Exact {
            start_line,
            start_column,
            end_line,
            end_column,
        } => {
            *start_line > 0
                && *start_column > 0
                && *end_column > 0
                && (end_line, end_column) >= (start_line, start_column)
        }
    };
    if valid {
        Ok(())
    } else {
        Err(format!("invalid source origin {origin:?}"))
    }
}
