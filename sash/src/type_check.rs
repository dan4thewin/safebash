/// safebash type checker (DD#16).
///
/// Operates on the IR after lowering. Reports type errors for:
/// - Cross-type assignment without explicit conversion
/// - An int operand in a `[[ ]]` test, dispatch or `attest` predicate
/// - `exit` with unbounded int variable
/// - `if func` where func is `-> int`
use crate::diagnostic::Diagnostic;
use crate::ir::*;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, PartialEq)]
pub struct TypeError {
    pub message: String,
    pub span: Span,
}

/// Checked binding types and collection signatures, including body locals.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct CheckedTypes {
    pub(crate) vars: HashMap<String, VarType>,
    /// Collection identity -> whether it is a map.
    pub(crate) collections: HashMap<String, bool>,
    /// Missing entries are uncalled functions; missing slot types are unknown.
    pub(crate) slot_signatures: HashMap<String, CollectionSignature>,
    /// Actual user-function occurrences used to infer and check those signatures.
    pub(crate) collection_calls: Vec<CollectionCall>,
    /// Scalar word classifications by source node; None preserves an unknown slot.
    /// Structural literals/tests are absent. Operand roles remain independent.
    pub(crate) scalar_types: HashMap<NodeId, Option<VarType>>,
    /// Types read by arithmetic before conversion; word operands are excluded.
    /// None preserves an unconstrained collection slot.
    pub(crate) arithmetic_inputs: HashMap<NodeId, Option<VarType>>,
    /// Assignment destinations and conversions, separate from the word's own type.
    pub(crate) assignment_values: HashMap<NodeId, AssignmentValue>,
    pub(crate) integer_operands: HashMap<NodeId, IntegerOperand>,
    /// Literal admissions, not a conversion of every enclosing word to an integer.
    pub(crate) checked_defaults: HashMap<NodeId, i64>,
    pub(crate) for_bindings: HashMap<NodeId, VarType>,
    pub(crate) operations: Vec<ResolvedOperation>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum IntegerOperand {
    Literal(i64),
    TypedValue,
}

#[derive(Default)]
struct DefaultChecks {
    errors: Vec<TypeError>,
    literals: HashMap<NodeId, i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum AssignmentValue {
    Scalar {
        target: Option<VarType>,
        integer_literal: Option<i64>,
    },
    Collection {
        target: Option<CollectionType>,
        from_array: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ResolvedOperation {
    pub(crate) source: NodeSource,
    pub(crate) name: String,
    pub(crate) target: crate::resolve::CommandTarget,
    /// Known additional intrinsic verdict, not a classification of every result channel.
    pub(crate) intrinsic_verdict: Option<crate::ssa::IntrinsicVerdict>,
}

/// Environment tracking variable and function types.
#[derive(Clone, PartialEq, Eq)]
struct TypeEnv {
    types: CheckedTypes,
    /// Actual bindings in this pass, distinct from the previous pass's seeds.
    bound: HashSet<String>,
    funcs: HashMap<String, VarType>,
    /// Variables that are intrinsically int ($#, $?)
    intrinsic_int: HashSet<String>,
    /// Variables declared as array or map (collections)
    collections: HashSet<String>,
    /// The slots whose kind is known while checking the current body. A slot
    /// outside this set is genuinely unknown (the function is never called
    /// with one, or the argument was undeclared), so kind checks skip it.
    known_slots: HashSet<String>,
    /// Variables declared as map (associative array) — string keys
    assoc_arrays: HashSet<String>,
    /// Scalars the author explicitly declared `str`. Distinct from
    /// `vars[name] == String`, which is also what an unrecorded name returns.
    declared_str: HashSet<String>,
    /// Names a bulk fill (`read`, `keys`, `argv` …) made collections. Never
    /// cleared: a fill fixes the name's kind for the whole program (DD#86),
    /// and `check_assignment_shape` judges whole assignments to it.
    filled: HashSet<String>,
    /// DD#141: each named function's parameters, by bound name, in order.
    named: HashMap<String, Vec<String>>,
    /// DD#141: every named parameter's decided type, by bound name.
    params: HashMap<String, ParamInfo>,
}

/// DD#141 rule 5: how the calls typed one named parameter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ParamDecision {
    /// Rule 2: the definition wrote `int`/`str`, so the calls are checked.
    Annotated(VarType),
    /// The calls agree; `by` is the first one that decided it.
    Called { ty: VarType, by: Span },
    /// The calls disagree, which is their error. Int keeps a forwarding
    /// cycle's types rising, so the inference still converges.
    Conflict,
    /// Only bare numeric literals reach it, and they decide nothing.
    LiteralOnly,
    /// No call reaches it with a value of known type.
    Unconstrained,
}

impl ParamDecision {
    fn declared(self) -> Option<VarType> {
        match self {
            Self::Annotated(ty) | Self::Called { ty, .. } => Some(ty),
            Self::Conflict => Some(VarType::Int),
            Self::LiteralOnly => Some(VarType::String),
            Self::Unconstrained => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ParamInfo {
    function: String,
    decision: ParamDecision,
}

impl TypeEnv {
    fn new() -> Self {
        // Neither `$!` nor `$?` is seeded here any more. Both were, because the
        // punctuation forms were String `SimpleExpansion`s while the intrinsics
        // they are sugar for — `$(getcpid)`, `$(status)` — were already
        // int-returning, so `wait $!` failed a rule `wait $(getcpid)` passed.
        // DD#111 made the punctuation *be* the intrinsic by the time this pass
        // runs, typed by `is_int_returning_intrinsic`, and
        // `assert_no_magic_sugar` guarantees no `SimpleExpansion("!"|"?")`
        // survives parse — so the seeds could never be consulted again. (The
        // only other way to name them is `${!}` / `${?}`, rejected by SB4003 as
        // an indirect expansion and SB4034 as an unsupported parameter operator
        // respectively.)
        //
        // `#` stays: `$#` is still a genuine `SimpleExpansion` with no
        // intrinsic spelling.
        let mut intrinsic_int = HashSet::new();
        intrinsic_int.insert("#".to_string()); // $#
                                               // DD#100: slots are always collections. Their full type is installed
                                               // per function from its one inferred signature before checking its body.
        let collections = (0..crate::ir::MAX_COLLECTION_SLOTS)
            .map(crate::ir::collection_slot_name)
            .collect();
        Self {
            types: CheckedTypes::default(),
            bound: HashSet::new(),
            funcs: HashMap::new(),
            intrinsic_int,
            collections,
            known_slots: HashSet::new(),
            assoc_arrays: HashSet::new(),
            declared_str: HashSet::new(),
            filled: HashSet::new(),
            named: HashMap::new(),
            params: HashMap::new(),
        }
    }

    fn var_type(&self, name: &str) -> VarType {
        if self.intrinsic_int.contains(name) {
            VarType::Int
        } else {
            self.types
                .vars
                .get(name)
                .copied()
                .unwrap_or(VarType::String)
        }
    }

    /// Is `name` a scalar the author *declared* `str`?
    ///
    /// `var_type` cannot answer this: it ends in `unwrap_or(VarType::String)`,
    /// so "declared a string" and "never recorded" are the same answer. That
    /// conflation is why the subscript check below can only trust a positive
    /// declaration — a bare `i=1` records `String` exactly like `str s=abc`,
    /// because sash follows bash in typing a bare numeric literal as a string
    /// (only `int` or `$(( ))` makes a value int).
    fn is_declared_str(&self, name: &str) -> bool {
        self.declared_str.contains(name)
    }

    /// Record a `str` scalar declaration, not just an inferred string type.
    fn note_declared_str(&mut self, d: &Declaration) {
        if d.var_type == VarType::Int || is_collection_decl(d) {
            return;
        }
        for a in &d.assignments {
            self.declared_str.insert(a.name.clone());
        }
    }

    fn func_type(&self, name: &str) -> VarType {
        self.funcs.get(name).copied().unwrap_or(VarType::String)
    }

    fn is_collection(&self, name: &str) -> bool {
        self.collections.contains(name)
    }

    /// An uncalled function has no call-site type for its slots.
    fn is_slot(&self, name: &str) -> bool {
        crate::ir::is_collection_slot(name) && !self.known_slots.contains(name)
    }

    /// DD#141: a parameter no call has typed yet, like an uncalled slot.
    fn is_unconstrained_param(&self, name: &str) -> bool {
        self.params
            .get(name)
            .is_some_and(|p| p.decision.declared().is_none())
    }

    fn declare(&mut self, name: &str, vtype: VarType) {
        if self.bound.contains(name) {
            assert_eq!(
                self.types.vars.get(name),
                Some(&vtype),
                "checked binding cannot change type"
            );
        }
        self.bound.insert(name.to_string());
        self.types.vars.insert(name.to_string(), vtype);
    }
}

enum ExpressionType {
    Known(VarType),
    Unconstrained(VarType),
    Structural,
}

fn binding_expression_type(name: &str, env: &TypeEnv) -> ExpressionType {
    let ty = env.var_type(name);
    if env.is_slot(name) || env.is_unconstrained_param(name) {
        ExpressionType::Unconstrained(ty)
    } else {
        ExpressionType::Known(ty)
    }
}

/// The existing checker's provisional answer is not an inferred slot signature.
fn expr_type(expr: &Expr, env: &TypeEnv) -> VarType {
    match expression_type(expr, env) {
        ExpressionType::Known(ty) | ExpressionType::Unconstrained(ty) => ty,
        ExpressionType::Structural => VarType::String,
    }
}

/// Total over ExprKind: retain scalar knowledge without typing structural carriers.
fn expression_type(expr: &Expr, env: &TypeEnv) -> ExpressionType {
    match &expr.kind {
        ExprKind::Arithmetic(_) => ExpressionType::Known(VarType::Int),
        ExprKind::SimpleExpansion(var) => binding_expression_type(var, env),
        ExprKind::CommandSubstitution(capture) => {
            ExpressionType::Known(command_substitution_type(capture.producer(), env))
        }
        ExprKind::ParameterExpansion(pe) => parameter_expansion_type(pe, env),
        // DD#76: a subscript of an int-valued collection is an Int element
        // (`${a[i]}` / `${m[k]}` on an `int array`/`int map`). The collection
        // name carries the element type (int arrays declare name→Int); a
        // string collection's element stays String.
        ExprKind::Subscript { name, .. } => binding_expression_type(name, env),
        ExprKind::Literal(_)
        | ExprKind::DoubleQuoted(_)
        | ExprKind::SingleQuoted(_)
        | ExprKind::SlurpFile(_)
        | ExprKind::Concat(_) => ExpressionType::Known(VarType::String),
        ExprKind::Array(_) | ExprKind::AssocArray(_) | ExprKind::Test(_) => {
            ExpressionType::Structural
        }
    }
}

/// `$(cmd)`: int when `cmd` is one of the compiler intrinsics that
/// returns an int, otherwise the recorded function type (defaults to
/// String for unknown commands).
///
/// A *statement* builtin — `$(echo …)`, `$(unset x)` — keeps the default
/// String: it is a capture of the command's stdout, not an intrinsic call,
/// which is why `resolve::ArithDenotation::Statement` is about arithmetic
/// only and says nothing about `$( )`.
fn command_substitution_type(producer: &Producer, env: &TypeEnv) -> VarType {
    let Some(c) = producer.value_command() else {
        return VarType::String;
    };
    let name = expr_to_name(&c.name);
    if crate::resolve::is_int_valued_intrinsic(&name) {
        return VarType::Int;
    }
    env.func_type(&name)
}

/// DD#58/Option C: reject a string producer used in an arithmetic sexpr. The
/// sexpr `(f …)` position expects an INT producer (an int intrinsic or a user
/// `-> int` function); a string producer there is a type error — it belongs in
/// a `$()` capture. Walks every `$(( ))` expr and bare `(( ))` test in the
/// statement (and its nested bodies).
/// Every `$(( … ))` expression in `stmt`, checked with the DD#93 Part D
/// attest sources exempted from the disposition rule.
fn check_stmt_arith_exprs(stmt: &Statement, env: &TypeEnv, checks: &mut DefaultChecks) {
    let attest_preds = crate::validate::attest_arith_predicates(stmt);
    walk_own_exprs(stmt, &mut |e| {
        if let ExprKind::Arithmetic(a) = &e.kind {
            let exempt_source = attest_preds
                .get(&(e as *const Expr))
                .and_then(|c| crate::validate::attest_subject(c));
            check_arith_expr_rules(a, e.span, exempt_source, env, checks);
        }
    });
}

/// The arithmetic rules that apply to one `$(( … ))` / `(( … ))` tree.
///
/// DD#93 Part D exempts only the attested source from DD#77 D1: its conversion
/// is gated on `i?`. Other string operands still need their own dispositions.
fn check_arith_expr_rules(
    a: &ArithExpr,
    span: Span,
    exempt_source: Option<&str>,
    env: &TypeEnv,
    checks: &mut DefaultChecks,
) {
    check_arith_sexpr(a, span, env, &mut checks.errors);
    check_arith_scalar_operands(a, span, exempt_source, env, &mut checks.errors);
    check_arith_default_literals(a, checks);
    check_arith_bare_map_subscript(a, span, env, &mut checks.errors);
    check_arith_expansion_string_cell(a, span, env, &mut checks.errors);
    walk_arith_value_defaults(a, env, checks);
}

fn check_sexpr_string_producers(stmt: &Statement, env: &TypeEnv, checks: &mut DefaultChecks) {
    check_stmt_arith_exprs(stmt, env, checks);
    if let StmtKind::ArithTest(a) = &stmt.kind {
        check_arith_expr_rules(a, stmt.span, None, env, checks);
    }
    // arith-subscript model B: `(( m[k] = … ))` lowers to an assignment with an
    // *arithmetic* index; a map target there is the bare-`m[k]` write form.
    if let StmtKind::Assignment(a) = &stmt.kind {
        check_arith_indexed_map_assign(a, stmt.span, env, &mut checks.errors);
    }
}

/// Reject `(( m[k] = … ))` on a map: its lowered assignment carries an
/// `Arithmetic` index (vs the statement `m[k]=…`, whose index is a normal
/// word) — the bare-subscript write form, invalid for a string-keyed map.
fn check_arith_indexed_map_assign(
    a: &Assignment,
    span: Span,
    env: &TypeEnv,
    errors: &mut Vec<TypeError>,
) {
    let Some(idx) = &a.index else { return };
    if env.is_slot(&a.name) {
        return;
    }
    if matches!(idx.kind, ExprKind::Arithmetic(_)) && env.assoc_arrays.contains(&a.name) {
        errors.push(bare_map_subscript_error(
            &a.name,
            span,
            env.var_type(&a.name) == VarType::String,
        ));
    }
}

/// arith-subscript model B / DD#77: a **bare** subscript cell in arithmetic.
/// A map cell (`m[k]`) is rejected — a string key isn't expressible under arith
/// rules. A **string-array** cell (`a[i]` where `a`'s elements are strings) is
/// rejected like a bare string scalar (DD#77 D1): the string→int crossing must
/// carry a disposition. An **int-array** cell reads its raw i64 and is fine.
fn check_arith_bare_map_subscript(
    a: &ArithExpr,
    span: Span,
    env: &TypeEnv,
    errors: &mut Vec<TypeError>,
) {
    crate::ir::walk_arith_subscripts(a, &mut |name, index| {
        check_bare_cell(name, index, span, env, errors);
    });
}

fn check_bare_cell(
    name: &str,
    index: &ArithExpr,
    span: Span,
    env: &TypeEnv,
    errors: &mut Vec<TypeError>,
) {
    if env.is_slot(name) {
        return;
    }
    match index.quoted_subscript_key() {
        Some(key) => check_subscript_key_kind(name, key, span, env, errors),
        None if env.assoc_arrays.contains(name) => {
            errors.push(bare_map_subscript_error(
                name,
                span,
                env.var_type(name) == VarType::String,
            ));
            return;
        }
        None => {}
    }
    if env.is_collection(name) && env.var_type(name) == VarType::String {
        errors.push(string_cell_error(name, span));
    }
}

/// DD#77 D1 for a cell read through the `${…}` **value-import** — the other
/// half of [`check_arith_bare_map_subscript`], and the reason that one is not
/// enough on its own.
///
/// "A string cell behaves like a string variable" (DG), so a cell whose
/// elements are strings owes the same disposition a bare string scalar does.
/// The *bare* form `a[i]` has been checked since 2026-08-19; the braced form
/// never was, because it arrives as an [`ArithExpr::Expansion`] and
/// `walk_arith_subscripts` only yields bare cells. So `$(( ${s[0]} ))` on
/// `array s=( hi )` silently evaluated to **0** — precisely the string→int
/// crossing DD#77 exists to stop, reached through the one spelling that
/// skipped the check, while `s[0]` and `$s` both rejected.
///
/// This is also the only place a string **map** cell can be caught at all: a
/// bare `m[k]` is inexpressible under arith rules (model B), so `${m[k]}` is
/// the sole spelling, and before this it was unchecked.
///
/// A disposition-carrying cell (`${s[0]:-7}`, `${s[0]:?msg}`) is exempt, but
/// `${s[0]:!}` only overrides taint and still owes the conversion. A cell passed
/// to `len`/`strlen` (`(strlen ${a[1]})`) is not an int operand and is not
/// visited; one passed to `wait` or a user function (`(g ${s[0]})`) is one,
/// because lowering converts each such argument as it would `${s[0]} + 0`.
fn check_arith_expansion_string_cell(
    a: &ArithExpr,
    span: Span,
    env: &TypeEnv,
    errors: &mut Vec<TypeError>,
) {
    crate::ir::walk_arith_imported_operands(a, &mut |e| {
        check_imported_cell(e, span, env, errors);
    });
}

fn check_imported_cell(e: &Expr, span: Span, env: &TypeEnv, errors: &mut Vec<TypeError>) {
    let Some(name) = undisposed_cell_name(e) else {
        return;
    };
    // Only an uncalled function lacks a call-site signature.
    if env.is_slot(name) {
        return;
    }
    if env.is_collection(name) && env.var_type(name) == VarType::String {
        errors.push(string_cell_error(name, span));
    }
}

fn undisposed_cell_name(e: &Expr) -> Option<&str> {
    match &e.kind {
        ExprKind::Subscript { name, .. } => Some(name),
        ExprKind::ParameterExpansion(pe) if pe.index.is_some() && pe.operator.is_none() => {
            Some(&pe.name)
        }
        _ => None,
    }
}

/// DD#77 D1 for a string-valued cell: the same discipline as a string scalar —
/// the cell value is a string, so its use as an arithmetic operand must carry a
/// disposition. Raised for both spellings (`a[i]` bare and `${a[i]}` imported),
/// which is why the text names neither.
fn string_cell_error(name: &str, span: Span) -> TypeError {
    TypeError {
        message: format!(
            "string cell `{name}[…]` in arithmetic — `{name}` holds strings, so \
             (like a string variable, DD#77) the string→int conversion must carry \
             a disposition: `${{{name}[i]:-N}}` (default N if not an integer) or \
             `${{{name}[i]:?msg}}` (abort if not an integer)."
        ),
        span,
    }
}

/// `string_valued` picks the read hint. A map's cells are strings unless it was
/// declared `int map`, and for a string map `${m[k]}` alone is *not* a legal
/// read — it owes a disposition like any other string cell. Sending the author
/// there would just cost them a second compile.
fn bare_map_subscript_error(name: &str, span: Span, string_valued: bool) -> TypeError {
    let read = if string_valued {
        format!("`${{{name}[k]:-N}}` (a string cell owes a disposition, DD#77)")
    } else {
        format!("`${{{name}[k]}}` (imports the value)")
    };
    TypeError {
        message: format!(
            "bare `{name}[…]` in arithmetic — `{name}` is a map, and a string key \
             requires a wholly quoted key such as `{name}[\"key\"]`. \
             Alternatively read with {read} and write with `{name}[k]=…`."
        ),
        span,
    }
}

/// Walk an `ArithExpr` tree; for every sexpr `FuncCall` whose callee produces a
/// string, emit a type error.
fn check_arith_sexpr(a: &ArithExpr, span: Span, env: &TypeEnv, errors: &mut Vec<TypeError>) {
    walk_arith_funccalls(a, &mut |name, args| {
        if let Some(e) = sexpr_callee_error(name, span, env) {
            errors.push(e);
        }
        check_sexpr_intrinsic_operands(name, args, span, env, errors);
    });
    check_bare_string_calls(a, span, env, errors);
}

/// DD#58: a bare word naming a user function is the same nullary call as
/// `(f)`, so a string function there gets the same SB4030. It used to read a
/// variable that does not exist, and `$(( f ))` was a silent 0. The value
/// walk skips `len`'s name operand, which is validate's SB4019.
fn check_bare_string_calls(a: &ArithExpr, span: Span, env: &TypeEnv, errors: &mut Vec<TypeError>) {
    crate::ir::walk_arith_value_nodes(a, &mut |n| {
        let ArithExprKind::Var(name) = &n.kind else {
            return;
        };
        if env.funcs.get(name) == Some(&VarType::String) {
            errors.push(string_callee_error(name, span));
        }
    });
}

/// DD#75 §2 / DD#102: the `len` / `strlen` operand rules apply to the DD#58
/// sexpr spelling too.
///
/// `check_len_operand` and `check_string_intrinsic_operands` both take a
/// `Command`, so they only ever saw the `$(len …)` form. The transform
/// reconstructs the very same `Command` for `(len …)` — but that runs *after*
/// type check, which left the sexpr operand slot as the one place in the
/// language where these rules did not apply: `(len s)` on a scalar returned
/// the byte length `$(len s)` rejects, `(strlen $n)` measured an int's decimal
/// rendering, and `(len n)` on an int reached codegen and ICEd
/// ("expected string var, got int").
///
/// Reusing the transform's own `reconstruct_intrinsic_command` — rather than
/// re-deriving the operand shapes here — is what makes the two spellings
/// answer to one rule by construction instead of by review. Same reason
/// `validate::const_eval_arith` shares `fold_arith_op`.
fn check_sexpr_intrinsic_operands(
    name: &str,
    args: &[ArithExpr],
    span: Span,
    env: &TypeEnv,
    errors: &mut Vec<TypeError>,
) {
    if !crate::transform::expr_handlers::is_arith_int_intrinsic(name) {
        return;
    }
    let Some(cmd) = crate::transform::expr_handlers::reconstruct_intrinsic_command(name, args)
    else {
        return;
    };
    check_len_operand(&cmd, span, env, errors);
    check_string_intrinsic_operands(&cmd, Spelling::Sexpr, span, env, errors);
}

/// The variables an arithmetic tree reads as integer operands (`x`, `$x`,
/// `${x}`) must each have one integer value.
///
/// - A **collection** has none. `$(( q + 1 ))` on `int array q=(5)` silently
///   answered 1, reading the collection as 0, and so did a slot or `args` in a
///   function. A string collection drew the DD#77 D1 advice below, whose
///   `${q:-N}` is itself rejected (SB5064).
/// - DD#77 D1: a bare string-typed variable is a compile error — the
///   string→int crossing must carry a disposition (`${s:-N}` default /
///   `${s:?msg}` abort). Only KNOWN-string vars are flagged; arith-native
///   counters (`for (( i=0; … ))`, `(( x = 5 ))`) and undeclared names are
///   untyped and pass. `exempt_source` waives only this rule for that source.
fn check_arith_scalar_operands(
    a: &ArithExpr,
    span: Span,
    exempt_source: Option<&str>,
    env: &TypeEnv,
    errors: &mut Vec<TypeError>,
) {
    let mut check = |name: &str| check_arith_operand(name, span, exempt_source, env, errors);
    crate::ir::walk_arith_var_reads(a, &mut |name| check(name));
    crate::ir::walk_arith_imported_operands(a, &mut |e| {
        scalar_import_name(e).into_iter().for_each(&mut check)
    });
}

fn check_arith_operand(
    name: &str,
    span: Span,
    exempt_source: Option<&str>,
    env: &TypeEnv,
    errors: &mut Vec<TypeError>,
) {
    if env.is_collection(name) {
        errors.push(collection_operand_error(name, span, env));
    } else {
        check_string_scalar_operand(name, span, exempt_source, env, errors);
    }
}

/// The variable a `${name}` value-import reads whole; `None` for a cell or a
/// disposition, which have their own rules.
fn scalar_import_name(e: &Expr) -> Option<&str> {
    let ExprKind::ParameterExpansion(pe) = &e.kind else {
        return None;
    };
    (pe.operator.is_none() && pe.index.is_none()).then_some(pe.name.as_str())
}

/// Advice in the collection's own terms: a string element needs the DD#77 D1
/// disposition, and an uncalled function's slot has no known kind.
fn collection_operand_error(name: &str, span: Span, env: &TypeEnv) -> TypeError {
    let (kind, item, key, measure) = collection_terms(name, env);
    let disposition = element_disposition(name, env);
    TypeError {
        message: format!(
            "`{name}` is {kind}, not a number — use one {item} \
             (`${{{name}[{key}]{disposition}}}`) or its {measure} (`(len {name})`)"
        ),
        span,
    }
}

/// How the advice names the collection, one member, its key and its count.
fn collection_terms(
    name: &str,
    env: &TypeEnv,
) -> (&'static str, &'static str, &'static str, &'static str) {
    if env.is_slot(name) {
        ("a collection", "element", "i", "length")
    } else if env.assoc_arrays.contains(name) {
        ("a map", "value", "KEY", "size")
    } else {
        ("an array", "element", "i", "length")
    }
}

/// A string member needs DD#77 D1's disposition to become a number; an int
/// one, or a slot's member of unknown kind, is shown bare.
fn element_disposition(name: &str, env: &TypeEnv) -> &'static str {
    if env.is_slot(name) || env.var_type(name) == VarType::Int {
        ""
    } else {
        ":-N"
    }
}

fn check_string_scalar_operand(
    name: &str,
    span: Span,
    exempt_source: Option<&str>,
    env: &TypeEnv,
    errors: &mut Vec<TypeError>,
) {
    if Some(name) == exempt_source {
        return;
    }
    if crate::ir::positional_arg_index(name).is_some() {
        errors.push(positional_operand_error(name, span));
    } else if env.types.vars.contains_key(name) && env.var_type(name) == VarType::String {
        let mut message = format!(
            "bare string `{name}` in arithmetic — a string→int conversion must \
             carry a disposition: `${{{name}:-N}}` (default N if not an integer) \
             or `${{{name}:?msg}}` (abort if not an integer)."
        );
        append_param_note(&mut message, name, env);
        errors.push(TypeError { message, span });
    }
}

/// DD#77 D1 for a positional. `$1` reads `${args[0]}` (DD#75 §5), and an
/// argument is a string whatever the caller passed, so the bare form owes the
/// same disposition as the cell. Without this, `$1` converted silently: `f abc`
/// made `$(( $1 + 0 ))` 0, while `${args[0]}` was rejected.
fn positional_operand_error(name: &str, span: Span) -> TypeError {
    TypeError {
        message: format!(
            "positional `${name}` in arithmetic — an argument is a string, so (like \
             a string variable, DD#77) the string→int conversion must carry a \
             disposition: `${{{name}:-N}}` (default N if not an integer) or \
             `${{{name}:?msg}}` (abort if not an integer)."
        ),
        span,
    }
}

/// DD#77 D4: in arithmetic, a `${s:-DEFAULT}` disposition's DEFAULT must be a
/// decimal integer literal. The default is lowered by a plain decimal atoi, so
/// a non-decimal default (`hello`, `0xff`, `5+3`, an interpolation, or empty)
/// silently became `0` — reject it instead (SB4030). `:?` carries a message,
/// not a numeric default, so it is never checked here.
fn check_arith_default_literals(a: &ArithExpr, checks: &mut DefaultChecks) {
    // The canonical walker, not a local copy. This pass had its own, and that
    // copy's `_ => {}` dropped `Subscript`/`SubscriptAssign` — so a `:-`
    // default inside a subscript index (`$(( a[${n:-abc}] ))`) was never
    // checked, and `abc` reached int lowering: an ICE natively, and
    // `sash_atoi("abc")` in the C backend. `walk_arith_expansion_roots` is
    // total and already carries the fix; `_roots` (not `walk_arith_expansions`)
    // because this callback does not recurse, which is the semantics the local
    // copy had.
    crate::ir::walk_arith_expansion_roots(a, &mut |inner| {
        let ExprKind::ParameterExpansion(pe) = &inner.kind else {
            return;
        };
        if pe.operator.as_deref() != Some(":-") {
            return;
        }
        if !check_default_literal(pe.operand.as_deref(), checks) {
            let name = &pe.name;
            checks.errors.push(TypeError {
                message: format!(
                    "arithmetic default for `{name}` must be an integer literal \
                     (decimal or `0x`/`0o`/`0b`, e.g. `${{{name}:-0}}` / `${{{name}:-0xff}}`) — \
                     it is lowered as an arithmetic constant, so a non-literal default \
                     (an interpolation, `base#digits`, or leading-zero octal) is not allowed."
                ),
                span: inner.span,
            });
        }
    });
}

/// The value context inside an arithmetic tree. A root `${…}`'s own `:-`
/// default is arithmetic, `check_arith_default_literals`' rule, but its cell
/// index (an array index, a quoted map key) holds ordinary words again, and an
/// int subject's default there follows `check_int_value_defaults`' rule. That
/// walk stops at `$(( … ))` and the arithmetic one checks only roots, so a
/// nested `${n:-hello}` was checked by neither and reached int lowering, an
/// ICE, in both spellings (journal 726). Driven from `check_arith_expr_rules`,
/// which already sees `(( … ))` as well as `$(( … ))`.
fn walk_arith_value_defaults(a: &ArithExpr, env: &TypeEnv, checks: &mut DefaultChecks) {
    crate::ir::walk_arith_expansion_roots(a, &mut |root| {
        if let ExprKind::ParameterExpansion(pe) = &root.kind {
            walk_pe_children(pe, env, checks);
        } else {
            walk_value_default(root, env, checks);
        }
    });
}

/// Is a `${var:-DEFAULT}` default a DD#72 integer literal (decimal, or an
/// `0x`/`0o`/`0b` radix prefix)? Rejects leading-zero octal, `base#digits`,
/// interpolations and empty.
///
/// A present operand is an `ExprKind::Literal`. DD#65's original 2026-07-04
/// model made it an interpolating `DoubleQuoted`, and this function still
/// carried an arm for that shape — dead since the **2026-09-30 follow-on**
/// ("all three disposition defaults take a literal operand"), which routed
/// `:-`/`:?` through `parse_disposition_literal`. That function returns
/// `ExprKind::Literal` unconditionally, and every other branch of
/// `parse_disposition_operator` builds one directly, so no other kind can
/// reach here. Confirmed cold by the coverage sweep before removal.
fn check_default_literal(operand: Option<&Expr>, checks: &mut DefaultChecks) -> bool {
    let Some(op) = operand else {
        return false;
    };
    let ExprKind::Literal(s) = &op.kind else {
        return false;
    };
    let Some(value) = crate::parse::parse_dd72_literal(s) else {
        return false;
    };
    if let Some(id) = op.source.id {
        checks.literals.insert(id, value);
    }
    true
}

/// DG (2026-08-29): a `${x:-D}` default in *value* context, where the subject
/// `x` is int-typed (an `int` scalar or an int-array cell), must be an int
/// literal — the same discipline as an arithmetic default
/// (`check_arith_default_literals`). An int `:-` triggers on the additive
/// identity `0` (the int analogue of `""`), lowering to `x == 0 ? D : x`; a
/// non-literal `D` (a string `hello`, an interpolation `$y`, `0xZZ`, or an
/// empty default) would make the disposition mixed-type, so reject it (SB4030).
/// Arithmetic-context PEs are owned by `check_arith_default_literals`, so this
/// walk treats `$(( … ))` as opaque (no duplicate diagnostic). The value
/// context nested inside one is walked by `walk_arith_value_defaults`.
fn check_int_value_defaults(stmt: &Statement, env: &TypeEnv, checks: &mut DefaultChecks) {
    stmt.direct_exprs(&mut |e| walk_value_default(e, env, checks));
}

/// Walk a value-context expression tree, flagging each int-subject `${x:-D}`
/// with a non-literal default. Mirrors `walk_expr_tree` but stops at
/// `ExprKind::Arithmetic` (owned by `check_arith_default_literals`). A thin
/// dispatcher — each arm delegates so the traversal stays flat.
///
/// **Total over `ExprKind` on purpose — do not add a wildcard.** The `_` this
/// replaced skipped a `$(<…)` path, so `$(<${n:-hello})` on an `int n`
/// reached lowering with a mixed-type disposition and panicked there.
fn walk_value_default(expr: &Expr, env: &TypeEnv, checks: &mut DefaultChecks) {
    match &expr.kind {
        ExprKind::ParameterExpansion(pe) => walk_pe_default(pe, expr.span, env, checks),
        ExprKind::DoubleQuoted(parts) | ExprKind::Concat(parts) | ExprKind::Array(parts) => {
            walk_value_slice(parts, env, checks)
        }
        ExprKind::AssocArray(pairs) => walk_value_pairs(pairs, env, checks),
        // Statement recursion owns command substitutions and their slot scope.
        ExprKind::CommandSubstitution(_) => {}
        ExprKind::Subscript { index, .. } => walk_value_default(index, env, checks),
        ExprKind::SlurpFile(path) => walk_value_default(path, env, checks),
        ExprKind::Test(t) => walk_value_test(t, env, checks),
        // `$(( … ))` belongs to the arithmetic pass: its roots' defaults are
        // check_arith_default_literals', and what they contain comes back here
        // through walk_arith_value_defaults.
        ExprKind::Arithmetic(_) => {}
        ExprKind::Literal(_) | ExprKind::SingleQuoted(_) | ExprKind::SimpleExpansion(_) => {}
    }
}

/// Check a `${…}` node, then descend into its cell index and default operand.
fn walk_pe_default(pe: &ParameterExpansion, span: Span, env: &TypeEnv, checks: &mut DefaultChecks) {
    check_int_pe_default(pe, span, env, checks);
    walk_pe_children(pe, env, checks);
}

/// A `${…}` node's cell index and default operand, without the node itself.
fn walk_pe_children(pe: &ParameterExpansion, env: &TypeEnv, checks: &mut DefaultChecks) {
    if let Some(index) = pe.index.as_deref() {
        walk_value_default(index, env, checks);
    }
    if let Some(op) = pe.operand.as_deref() {
        walk_value_default(op, env, checks);
    }
}

/// Recurse into each expr of a slice (`DoubleQuoted` / `Concat` / `Array`).
fn walk_value_slice(parts: &[Expr], env: &TypeEnv, checks: &mut DefaultChecks) {
    for p in parts {
        walk_value_default(p, env, checks);
    }
}

/// Recurse into each value of an assoc-array literal.
fn walk_value_pairs(pairs: &[(String, Expr)], env: &TypeEnv, checks: &mut DefaultChecks) {
    for (_, v) in pairs {
        walk_value_default(v, env, checks);
    }
}

/// Descend a `[[ … ]]` test tree into its operand expressions.
fn walk_value_test(t: &TestExpr, env: &TypeEnv, checks: &mut DefaultChecks) {
    match t {
        TestExpr {
            kind: TestExprKind::Unary { operand, .. },
            ..
        } => walk_value_default(operand, env, checks),
        TestExpr {
            kind: TestExprKind::Binary { left, right, .. },
            ..
        } => {
            walk_value_default(left, env, checks);
            walk_value_default(right, env, checks);
        }
        TestExpr {
            kind: TestExprKind::Not(inner),
            ..
        } => walk_value_test(inner, env, checks),
        TestExpr {
            kind: TestExprKind::And(l, r),
            ..
        }
        | TestExpr {
            kind: TestExprKind::Or(l, r),
            ..
        } => {
            walk_value_test(l, env, checks);
            walk_value_test(r, env, checks);
        }
    }
}

/// Flag a single `${x:-D}` whose int subject carries a non-literal default.
fn check_int_pe_default(
    pe: &ParameterExpansion,
    span: Span,
    env: &TypeEnv,
    checks: &mut DefaultChecks,
) {
    if pe.operator.as_deref() != Some(":-") {
        return;
    }
    if env.var_type(&pe.name) != VarType::Int {
        return;
    }
    if check_default_literal(pe.operand.as_deref(), checks) {
        return;
    }
    let name = &pe.name;
    let mut message = format!(
        "default for int `{name}` must be an integer literal (decimal or \
         `0x`/`0o`/`0b`, e.g. `${{{name}:-0}}`) — an int `:-` default triggers on \
         the identity element `0`, so the fallback must itself be an int, not a \
         string, interpolation, or empty default."
    );
    append_param_note(&mut message, name, env);
    checks.errors.push(TypeError { message, span });
}

/// A sexpr callee that is not a valid int producer, as a type error — or
/// `None` when the callee is legal.
///
/// The three answers are the three ways a `(name …)` can be wrong, and the
/// message has to differ because the advice does: a string intrinsic should
/// be captured with `$( )`, while a command (`echo`, `cd`, `break`) has no
/// value to capture in arithmetic at all. Both used to be the same silent
/// `0` — `is_sexpr_string_producer` carried its own list of twelve string
/// intrinsics and let every other compiler name through as an int producer.
///
/// Int intrinsics, user `-> int` functions, and a bare variable `(x)`
/// (arithmetic grouping, not a call) are all legal and return `None`.
fn sexpr_callee_error(name: &str, span: Span, env: &TypeEnv) -> Option<TypeError> {
    use crate::resolve::ArithDenotation as D;
    match crate::resolve::arith_denotation(name) {
        Some(D::Int) => None,
        Some(D::Str) => Some(string_callee_error(name, span)),
        Some(D::Statement) => Some(statement_callee_error(name, span)),
        // Not a name the compiler owns: a variable or a user function. Only a
        // user *string* function is wrong here.
        None if matches!(env.funcs.get(name), Some(VarType::String)) => {
            Some(string_callee_error(name, span))
        }
        None => None,
    }
}

/// The SB4030 text for a sexpr callee that yields a string.
fn string_callee_error(name: &str, span: Span) -> TypeError {
    TypeError {
        message: format!(
            "`{name}` can't be called in an arithmetic sexpr — it yields a \
             string, not an int. Capture it first with `$()`: `s=$({name} …)`, \
             then use `s` (or an `int` of it) in `$(( … ))`."
        ),
        span,
    }
}

/// The SB4030 text for a sexpr callee that is a statement — it denotes no
/// value at all, so there is nothing to capture and no conversion to offer.
fn statement_callee_error(name: &str, span: Span) -> TypeError {
    TypeError {
        message: format!(
            "`{name}` is a command, not a value — it denotes nothing in \
             arithmetic. Only an int intrinsic (`len`, `argc`, `getpid`, …) \
             or a `-> int` function can be called in `$(( … ))`."
        ),
        span,
    }
}

/// `${var:-default}` / `${var-default}` preserve the variable's type;
/// all other strip ops (`#`, `%`, `/`, etc.) produce strings.
///
/// DD#116: a `"strlen" | "arrlen" => VarType::Int` arm was deleted here
/// (2026-10-04) as a *rival*. It answered "a length is an int" a second time,
/// keyed on the `${#x}` sugar that DD#75 §4 retired; the live spellings
/// `$(len x)` / `$(strlen s)` are intrinsics, and `is_int_returning_intrinsic`
/// is where that rule lives. No *parsed* program can carry either operator —
/// `try_strlen_or_arrlen` emits `len_retired`, and the only AST producer of
/// `arrlen` is `transform/pipelines.rs`, downstream of this pass.
fn parameter_expansion_type(pe: &ParameterExpansion, env: &TypeEnv) -> ExpressionType {
    if preserves_subject_type(pe) {
        binding_expression_type(&pe.name, env)
    } else {
        ExpressionType::Known(VarType::String)
    }
}

/// A literal name or `$name`, not a display renderer or a splat decoder.
/// DD#100 Part D rejects `@name` in name operands before type checking.
pub(crate) fn expr_to_name(expr: &Expr) -> String {
    match &expr.kind {
        ExprKind::Literal(s) => s.clone(),
        ExprKind::SimpleExpansion(v) => v.clone(),
        _ => String::new(),
    }
}

/// DD#100: structure and element type are both part of the signature.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CollectionType {
    pub(crate) is_map: bool,
    pub(crate) element: VarType,
}

impl CollectionType {
    fn description(self) -> &'static str {
        match (self.is_map, self.element) {
            (false, VarType::String) => "string array",
            (false, VarType::Int) => "int array",
            (true, VarType::String) => "string map",
            (true, VarType::Int) => "int map",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CollectionSignature {
    pub(crate) arity: usize,
    pub(crate) slots: [Option<CollectionType>; MAX_COLLECTION_SLOTS],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SlotBinding {
    Collection(CollectionType),
    Forwarded(usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CollectionArgument {
    pub(crate) name: String,
    pub(crate) source: NodeSource,
    pub(crate) position: usize,
    pub(crate) binding: Option<SlotBinding>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CollectionCall {
    /// Named input owner; source-node ownership distinguishes nested captures.
    pub(crate) caller: String,
    pub(crate) callee: String,
    pub(crate) source: NodeSource,
    pub(crate) definition: NodeSource,
    /// In callee-slot order, retaining the original scalar/collection position.
    pub(crate) args: Vec<CollectionArgument>,
    span: Span,
    /// Preserve one collection-type diagnostic per arithmetic callee/statement.
    report: bool,
}

fn infer_collection_signatures(
    program: &Program,
    errors: &mut Vec<TypeError>,
) -> (HashMap<String, CollectionSignature>, Vec<CollectionCall>) {
    let functions: HashMap<_, _> = program
        .function_def_sites()
        .map(|(f, _, source)| (f.name.clone(), (f.return_type, source)))
        .collect();
    let mut globals = HashMap::new();
    for body in program.bodies() {
        globals = scope_collections(body, "", &globals);
    }
    let mut calls = Vec::new();
    for stmts in program.bodies() {
        collect_collection_calls(stmts, "", &globals, &functions, &mut calls);
    }
    let signatures = propagate_collection_signatures(&calls);
    for call in calls.iter().filter(|call| call.report) {
        check_collection_call(call, &signatures, errors);
    }
    (signatures, calls)
}

fn propagate_collection_signatures(
    calls: &[CollectionCall],
) -> HashMap<String, CollectionSignature> {
    let mut signatures = HashMap::new();
    let mut changed = true;
    while changed {
        let previous = signatures.clone();
        for call in calls {
            propagate_collection_call(call, &previous, &mut signatures);
        }
        changed = signatures != previous;
    }
    signatures
}

fn scope_collections(
    stmts: &[Statement],
    owner: &str,
    inherited: &HashMap<String, SlotBinding>,
) -> HashMap<String, SlotBinding> {
    let mut visible = inherited.clone();
    if !owner.is_empty() {
        visible.insert(
            "args".to_string(),
            SlotBinding::Collection(CollectionType {
                is_map: false,
                element: VarType::String,
            }),
        );
    }
    loop {
        let previous = visible.clone();
        record_scope_collection_types(stmts, owner, &mut visible);
        if visible == previous {
            break;
        }
    }
    visible
}

fn record_scope_collection_types(
    stmts: &[Statement],
    owner: &str,
    visible: &mut HashMap<String, SlotBinding>,
) {
    walk_scoped_structural_stmts(stmts, owner, &mut |stmt, in_fn| {
        if in_fn == owner {
            record_collection_types(stmt, visible);
        }
    });
}

fn record_collection_types(stmt: &Statement, out: &mut HashMap<String, SlotBinding>) {
    if let StmtKind::Declaration(d) = &stmt.kind {
        record_declared_collection_types(d, out);
    }
    let StmtKind::Command(c) = &stmt.kind else {
        return;
    };
    let Some(target) = collection_fill_target(c) else {
        return;
    };
    let name = expr_to_name(target);
    let Some(kind) = collection_fill_binding(c, out) else {
        return;
    };
    if !name.is_empty() && !is_collection_slot(&name) {
        out.entry(name).or_insert(kind);
    }
}

fn collection_fill_binding(
    c: &Command,
    visible: &HashMap<String, SlotBinding>,
) -> Option<SlotBinding> {
    match c.slice_operands() {
        Some((source, _, _)) => collection_binding(&expr_to_name(source), visible),
        None => Some(SlotBinding::Collection(CollectionType {
            is_map: false,
            element: VarType::String,
        })),
    }
}

fn record_declared_collection_types(d: &Declaration, out: &mut HashMap<String, SlotBinding>) {
    let Some(is_map) = declared_collection_kind(d) else {
        return;
    };
    for a in &d.assignments {
        out.insert(
            a.name.clone(),
            SlotBinding::Collection(CollectionType {
                is_map,
                element: d.var_type,
            }),
        );
    }
}

fn collect_collection_calls(
    stmts: &[Statement],
    owner: &str,
    inherited: &HashMap<String, SlotBinding>,
    functions: &HashMap<String, (VarType, NodeSource)>,
    out: &mut Vec<CollectionCall>,
) {
    let visible = scope_collections(stmts, owner, inherited);
    walk_scoped_structural_stmts(stmts, owner, &mut |stmt, in_fn| {
        if in_fn != owner {
            return;
        }
        collect_nested_collection_calls(stmt, owner, &visible, functions, out);
        record_collection_call(stmt, owner, &visible, functions, out);
        record_arith_collection_calls(stmt, owner, functions, out);
    });
}

fn collect_nested_collection_calls(
    stmt: &Statement,
    owner: &str,
    visible: &HashMap<String, SlotBinding>,
    functions: &HashMap<String, (VarType, NodeSource)>,
    out: &mut Vec<CollectionCall>,
) {
    if let StmtKind::Function(f) = &stmt.kind {
        collect_collection_calls(&f.body, &f.name, visible, functions, out);
    }
    for body in stmt.cmdsub_bodies() {
        collect_collection_calls(body, owner, visible, functions, out);
    }
}

fn record_collection_call(
    stmt: &Statement,
    owner: &str,
    visible: &HashMap<String, SlotBinding>,
    functions: &HashMap<String, (VarType, NodeSource)>,
    out: &mut Vec<CollectionCall>,
) {
    let StmtKind::Command(c) = &stmt.kind else {
        return;
    };
    let callee = expr_to_name(&c.name);
    let Some((_, definition)) = functions.get(&callee) else {
        return;
    };
    let args = c
        .args
        .iter()
        .enumerate()
        .filter_map(|(position, arg)| {
            let name = collection_arg_name(arg)?;
            Some(CollectionArgument {
                binding: collection_binding(&name, visible),
                name,
                source: arg.source,
                position,
            })
        })
        .collect();
    out.push(CollectionCall {
        caller: owner.to_string(),
        callee,
        source: stmt.source,
        definition: *definition,
        args,
        span: stmt.span,
        report: true,
    });
}

fn collection_binding(name: &str, visible: &HashMap<String, SlotBinding>) -> Option<SlotBinding> {
    visible.get(name).copied().or_else(|| {
        (0..MAX_COLLECTION_SLOTS)
            .position(|j| collection_slot_name(j) == name)
            .map(SlotBinding::Forwarded)
    })
}

fn record_arith_collection_calls(
    stmt: &Statement,
    owner: &str,
    functions: &HashMap<String, (VarType, NodeSource)>,
    out: &mut Vec<CollectionCall>,
) {
    let mut seen = HashSet::new();
    crate::resolve::walk_arith_call_sites(
        stmt,
        &|name| {
            functions
                .get(name)
                .is_some_and(|(ty, _)| *ty == VarType::Int)
        },
        &mut |node, name| {
            out.push(CollectionCall {
                caller: owner.to_string(),
                callee: name.to_string(),
                source: node.source,
                definition: functions[name].1,
                args: vec![],
                span: stmt.span,
                report: seen.insert(name.to_string()),
            });
        },
    );
}

fn walk_stmt_arith_calls(stmt: &Statement, record: &mut impl FnMut(&str, &[ArithExpr])) {
    walk_own_exprs(stmt, &mut |e| {
        if let ExprKind::Arithmetic(a) = &e.kind {
            walk_arith_funccalls(a, record);
        }
    });
    if let StmtKind::ArithTest(a) = &stmt.kind {
        walk_arith_funccalls(a, record);
    }
}

pub(crate) fn collection_call_types(
    call: &CollectionCall,
    signatures: &HashMap<String, CollectionSignature>,
) -> Vec<Option<CollectionType>> {
    call.args
        .iter()
        .map(|arg| match &arg.binding {
            Some(SlotBinding::Collection(kind)) => Some(*kind),
            Some(SlotBinding::Forwarded(j)) => {
                signatures.get(&call.caller).and_then(|s| s.slots[*j])
            }
            None => None,
        })
        .collect()
}

fn propagate_collection_call(
    call: &CollectionCall,
    previous: &HashMap<String, CollectionSignature>,
    out: &mut HashMap<String, CollectionSignature>,
) {
    let signature = out
        .entry(call.callee.clone())
        .or_insert(CollectionSignature {
            arity: call.args.len(),
            slots: [None; MAX_COLLECTION_SLOTS],
        });
    for (slot, kind) in signature
        .slots
        .iter_mut()
        .zip(collection_call_types(call, previous))
    {
        if slot.is_none() {
            *slot = kind;
        }
    }
}

fn check_collection_call(
    call: &CollectionCall,
    signatures: &HashMap<String, CollectionSignature>,
    errors: &mut Vec<TypeError>,
) {
    let signature = &signatures[&call.callee];
    if signature.arity != call.args.len() {
        errors.push(TypeError {
            message: format!(
                "function `{}` is called with both {} and {} collection arguments — \
                 a function has one inferred signature",
                call.callee,
                signature.arity,
                call.args.len()
            ),
            span: call.span,
        });
    }
    for (j, (expected, actual)) in signature
        .slots
        .iter()
        .zip(collection_call_types(call, signatures))
        .enumerate()
    {
        if let (Some(expected), Some(actual)) = (expected, actual) {
            check_collection_slot(*expected, actual, &call.callee, j, call.span, errors);
        }
    }
}

fn check_collection_slot(
    expected: CollectionType,
    actual: CollectionType,
    callee: &str,
    j: usize,
    span: Span,
    errors: &mut Vec<TypeError>,
) {
    if expected != actual {
        errors.push(TypeError {
            message: format!(
                "function `{callee}` collection slot `{}` has conflicting types: {} \
                 and {} — a function has one inferred signature; every call must agree",
                collection_slot_name(j),
                expected.description(),
                actual.description()
            ),
            span,
        });
    }
}

/// Every collection declaration in the program → whether it is a map.
pub(crate) fn collect_collection_kinds(stmts: &[Statement], out: &mut HashMap<String, bool>) {
    crate::ir::walk_stmt_tree(stmts, &mut |stmt| {
        let StmtKind::Declaration(d) = &stmt.kind else {
            return;
        };
        let Some(is_assoc) = declared_collection_kind(d) else {
            return;
        };
        for a in &d.assignments {
            out.insert(a.name.clone(), is_assoc);
        }
    });
}

/// `Some(is_map)` if this declaration introduces a collection.
fn declared_collection_kind(d: &Declaration) -> Option<bool> {
    let is_assoc = d.flags.iter().any(|f| f == "-A");
    if is_assoc || d.flags.iter().any(|f| f == "-a") {
        Some(is_assoc)
    } else {
        None
    }
}

/// Type-check every body and return the checked types used by lowering.
pub fn type_check(program: &Program) -> Result<CheckedTypes, Vec<Diagnostic>> {
    let mut errors = Vec::new();
    let mut env = TypeEnv::new();

    for f in program.function_defs() {
        env.funcs.insert(f.name.clone(), f.return_type);
        register_params(f, &mut env);
    }

    // DD#100: the full signature comes from the call sites, so infer it
    // before checking any body (a call may appear after the definition).
    (env.types.slot_signatures, env.types.collection_calls) =
        infer_collection_signatures(program, &mut errors);

    let actuals = check_body_types(program, &mut env, &mut errors);
    check_param_calls(&actuals, &env, &mut errors);
    run_stmt_pass(program, &env, &mut errors, check_subscript_keys);

    // DD#58/Option C: a string producer used in an arithmetic
    // sexpr `(f …)` is a type error — it belongs in a `$()` capture, not
    // `$(( ))`. Covers the string intrinsics + user string
    // functions; closes the getenv/arg validator-bypass (they silently compiled
    // to 0 in a sexpr, sidestepping SB5020). bug-arith-sexpr-intrinsics-zero.
    let mut defaults = DefaultChecks::default();
    run_stmt_pass(program, &env, &mut defaults, check_sexpr_string_producers);

    // DG 2026-08-29: a value-context `${int_x:-D}` default must be
    // an int literal (SB4030) — see check_int_value_defaults. Separate from the
    // arith pass, which owns `$(( … ))` defaults.
    run_stmt_pass(program, &env, &mut defaults, check_int_value_defaults);
    errors.extend(defaults.errors);

    // A string operation on an int variable. Codegen asks the slot
    // for a string pointer and panics on the Int arm (`codegen/types.rs:29`),
    // whose comment asserts that arm is "not user-reachable input" — it was.
    run_stmt_pass(program, &env, &mut errors, check_int_string_ops);

    // DD#30: `[[ ]]` compares strings, so an int operand is an
    // implicit conversion — see check_test_operand_types.
    run_stmt_pass(program, &env, &mut errors, check_test_operand_types);

    // DD#74: an `-> int` function used as a predicate. Its own
    // pass rather than a hook in `check_if`, because the six boolean contexts
    // are spread across If/While/List/Pipeline and a single traversal is the
    // only way to apply the tail rule consistently.
    check_int_fn_predicates(program, &env, &mut errors);

    // DD#139 F3: `$(exec f)` returns `f`'s status from a child, and an
    // `-> int` function has a value instead.
    run_stmt_pass(program, &env, &mut errors, check_isolated_int_captures);

    let mut diagnostics = errors
        .into_iter()
        .map(|error| Diagnostic::error_span(error.span, "SB4030", error.message))
        .collect();
    run_stmt_pass(program, &env, &mut diagnostics, check_assignment_shape);

    if diagnostics.is_empty() {
        env.types.checked_defaults.extend(defaults.literals);
        env.types.scalar_types = checked_scalar_types(program, &env);
        let mut arithmetic_inputs = Vec::new();
        run_stmt_pass(
            program,
            &env,
            &mut arithmetic_inputs,
            record_statement_arithmetic_inputs,
        );
        env.types.arithmetic_inputs = checked_node_types(arithmetic_inputs);
        let mut operations = Vec::new();
        run_stmt_pass(program, &env, &mut operations, record_statement_operations);
        env.types.operations = operations;
        env.types.collections = env
            .collections
            .into_iter()
            .filter(|name| env.types.vars.contains_key(name))
            .map(|name| {
                let is_map = env.assoc_arrays.contains(&name);
                (name, is_map)
            })
            .collect();
        Ok(env.types)
    } else {
        Err(diagnostics)
    }
}

/// Forward references and loop-carried copies may refine a first binding's
/// default String to Int. Keep the prior facts, but not its binding order;
/// only the stable pass's diagnostics describe the completed type map.
///
/// DD#141 rule 5: the calls decide each named parameter's type, and a call
/// may forward a parameter or a variable this pass only now typed, so the
/// decisions join the same fixpoint. A class only rises (unknown → string →
/// int), so the decisions converge; the stable pass's actuals are returned.
fn check_body_types(
    program: &Program,
    env: &mut TypeEnv,
    errors: &mut Vec<TypeError>,
) -> Vec<ParamActual> {
    loop {
        let previous = env.clone();
        env.bound.clear();
        env.types.assignment_values.clear();
        env.types.integer_operands.clear();
        env.types.for_bindings.clear();
        declare_params(env);
        let mut pending = Vec::new();
        check_program_bodies(program, env, &mut pending);
        let mut actuals = Vec::new();
        run_stmt_pass(program, env, &mut actuals, observe_param_actuals);
        decide_params(&actuals, env);
        if *env == previous {
            errors.extend(pending);
            return actuals;
        }
    }
}

/// DD#141: seed each parameter with its annotation, or with no type until
/// the calls decide one.
fn register_params(f: &Function, env: &mut TypeEnv) {
    if !f.is_named() {
        return;
    }
    let names = f.params.iter().map(|p| p.name.clone()).collect();
    env.named.insert(f.name.clone(), names);
    for p in &f.params {
        let decision = p
            .annotation
            .map_or(ParamDecision::Unconstrained, ParamDecision::Annotated);
        let function = f.name.clone();
        env.params
            .insert(p.name.clone(), ParamInfo { function, decision });
    }
}

/// A decided parameter is bound to its type for the whole pass.
fn declare_params(env: &mut TypeEnv) {
    let decided: Vec<(String, VarType)> = env
        .params
        .iter()
        .filter_map(|(name, p)| Some((name.clone(), p.decision.declared()?)))
        .collect();
    for (name, ty) in decided {
        env.declare(&name, ty);
    }
}

/// DD#141 rule 5: one actual a call passes a named parameter.
#[derive(Debug, Clone)]
struct ParamActual {
    param: String,
    class: ActualClass,
    /// The actual itself, where a disagreeing call is reported.
    span: Span,
    /// The call, which a later message names as the deciding one.
    call: Span,
    /// Rule 7: an arithmetic call `(f …)`, which binds ints.
    sexpr: bool,
    /// The parameter this actual forwards, whose own decision explains it.
    forwards: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActualClass {
    /// A bare numeric literal, which decides nothing and fits either type.
    Literal,
    Int,
    Str,
    /// A value no call has typed yet: an unconstrained parameter or slot.
    Unknown,
}

impl ActualClass {
    fn decided(self) -> Option<VarType> {
        match self {
            Self::Int => Some(VarType::Int),
            Self::Str => Some(VarType::String),
            Self::Literal | Self::Unknown => None,
        }
    }
}

fn observe_param_actuals(stmt: &Statement, env: &TypeEnv, out: &mut Vec<ParamActual>) {
    if let StmtKind::Command(c) = &stmt.kind {
        observe_command_actuals(c, env, out);
    }
    let is_int_fn = |name: &str| env.funcs.get(name) == Some(&VarType::Int);
    crate::resolve::walk_arith_call_sites(stmt, &is_int_fn, &mut |node, name| {
        observe_sexpr_actuals(node, name, env, out);
    });
}

/// Rule 3: a command call's leading scalar actuals bind the parameters.
fn observe_command_actuals(c: &Command, env: &TypeEnv, out: &mut Vec<ParamActual>) {
    let Some(params) = env.named.get(&expr_to_name(&c.name)) else {
        return;
    };
    for (param, arg) in params.iter().zip(split_call_args(&c.args).0) {
        // SB5087, at lowering, refuses a parameter this actual cannot fix.
        if is_runtime_sized(arg) {
            return;
        }
        out.push(ParamActual {
            param: param.clone(),
            class: actual_class(arg, env),
            span: arg.span,
            call: c.name.span,
            sexpr: false,
            forwards: typing_binding(arg)
                .filter(|name| env.params.contains_key(*name))
                .map(str::to_string),
        });
    }
}

/// Rule 7: an arithmetic call binds every parameter an int.
fn observe_sexpr_actuals(node: &ArithExpr, name: &str, env: &TypeEnv, out: &mut Vec<ParamActual>) {
    let (Some(params), ArithExprKind::FuncCall { args, .. }) = (env.named.get(name), &node.kind)
    else {
        return;
    };
    for (param, _) in params.iter().zip(args) {
        out.push(ParamActual {
            param: param.clone(),
            class: ActualClass::Int,
            span: node.span,
            call: node.span,
            sexpr: true,
            forwards: None,
        });
    }
}

/// A splat or an elide, whose number of words is decided at run time — the
/// AST shapes of `arg_min_tokens`' run-time arms.
fn is_runtime_sized(arg: &Expr) -> bool {
    match &arg.kind {
        ExprKind::ParameterExpansion(pe) => {
            splat_collection_name(&arg.kind).is_some() || pe.operator.as_deref() == Some(":~")
        }
        _ => false,
    }
}

/// Rule 5: a bare numeric literal decides nothing; any other actual decides
/// by its own checked type.
fn actual_class(arg: &Expr, env: &TypeEnv) -> ActualClass {
    if is_numeric_literal(arg) {
        return ActualClass::Literal;
    }
    match expression_type(arg, env) {
        ExpressionType::Known(VarType::Int) => ActualClass::Int,
        ExpressionType::Known(VarType::String) | ExpressionType::Structural => ActualClass::Str,
        ExpressionType::Unconstrained(_) => ActualClass::Unknown,
    }
}

/// Rule 5: join each unannotated parameter's actuals, in source order.
fn decide_params(actuals: &[ParamActual], env: &mut TypeEnv) {
    let mut by_param: HashMap<&str, Vec<&ParamActual>> = HashMap::new();
    for actual in actuals {
        by_param.entry(&actual.param).or_default().push(actual);
    }
    for (name, info) in &mut env.params {
        if matches!(info.decision, ParamDecision::Annotated(_)) {
            continue;
        }
        let mut seen = by_param.remove(name.as_str()).unwrap_or_default();
        seen.sort_by_key(|a| (a.span.line, a.span.col));
        info.decision = decide_param(&seen);
    }
}

fn decide_param(seen: &[&ParamActual]) -> ParamDecision {
    let first = |class| seen.iter().find(|a| a.class == class).map(|a| a.call);
    match (first(ActualClass::Int), first(ActualClass::Str)) {
        (Some(_), Some(_)) => ParamDecision::Conflict,
        (Some(by), None) => ParamDecision::Called {
            ty: VarType::Int,
            by,
        },
        (None, Some(by)) => ParamDecision::Called {
            ty: VarType::String,
            by,
        },
        (None, None) if seen.iter().any(|a| a.class == ActualClass::Literal) => {
            ParamDecision::LiteralOnly
        }
        (None, None) => ParamDecision::Unconstrained,
    }
}

/// What a disagreeing call is measured against.
enum ParamExpectation<'a> {
    /// Rule 6: the definition's annotation.
    Annotated(VarType),
    /// Rule 5: the first call that decided the parameter.
    Call(&'a ParamActual),
}

impl ParamExpectation<'_> {
    /// The type a call must pass, and the clause saying why.
    fn want(&self) -> Option<(VarType, String)> {
        match self {
            ParamExpectation::Annotated(want) => Some((
                *want,
                format!("which is declared `{}`", annotation_keyword(*want)),
            )),
            ParamExpectation::Call(first) => {
                let want = first.class.decided()?;
                let why = format!(
                    "which the call at {}:{} made {}",
                    first.call.line,
                    first.call.col,
                    type_article(want)
                );
                Some((want, why))
            }
        }
    }

    fn first(&self) -> Option<&ParamActual> {
        match self {
            ParamExpectation::Annotated(_) => None,
            ParamExpectation::Call(first) => Some(first),
        }
    }
}

/// Rules 5-7: report each call that disagrees with its parameter's type.
fn check_param_calls(actuals: &[ParamActual], env: &TypeEnv, errors: &mut Vec<TypeError>) {
    let mut sorted: Vec<&ParamActual> = actuals.iter().collect();
    sorted.sort_by_key(|a| (a.span.line, a.span.col));
    let mut deciding: HashMap<&str, &ParamActual> = HashMap::new();
    for actual in sorted {
        let Some(ty) = actual.class.decided() else {
            continue;
        };
        let Some(expectation) = param_expectation(actual, env, &mut deciding) else {
            continue;
        };
        if let Some(message) = param_call_error(actual, ty, &expectation, env) {
            errors.push(TypeError {
                message,
                span: actual.span,
            });
        }
    }
}

/// An annotated parameter is measured against its annotation. Under a
/// conflict the first decided call in source order is the reference, so it is
/// not itself reported. A parameter the calls agree on has nothing to check.
fn param_expectation<'a>(
    actual: &'a ParamActual,
    env: &TypeEnv,
    deciding: &mut HashMap<&'a str, &'a ParamActual>,
) -> Option<ParamExpectation<'a>> {
    match env.params[&actual.param].decision {
        ParamDecision::Annotated(want) => Some(ParamExpectation::Annotated(want)),
        ParamDecision::Conflict => {
            let first = *deciding.entry(&actual.param).or_insert(actual);
            (!std::ptr::eq(first, actual)).then_some(ParamExpectation::Call(first))
        }
        ParamDecision::Called { .. }
        | ParamDecision::LiteralOnly
        | ParamDecision::Unconstrained => None,
    }
}

fn param_call_error(
    actual: &ParamActual,
    ty: VarType,
    expectation: &ParamExpectation,
    env: &TypeEnv,
) -> Option<String> {
    let (want, why) = expectation.want()?;
    if ty == want {
        return None;
    }
    let first = expectation.first();
    let mut message = if actual.sexpr {
        sexpr_param_message(actual, &why, env)
    } else {
        call_param_message(actual, ty, want, &why, first.is_some(), env)
    };
    let forwards = [
        first.and_then(|f| f.forwards.as_deref()),
        actual.forwards.as_deref(),
    ];
    for forwarded in forwards.into_iter().flatten() {
        append_param_note(&mut message, forwarded, env);
    }
    Some(message)
}

/// Rule 7: an arithmetic call binds ints.
fn sexpr_param_message(actual: &ParamActual, why: &str, env: &TypeEnv) -> String {
    let param = &actual.param;
    let function = &env.params[param].function;
    format!(
        "the arithmetic call `({function} …)` passes an int to parameter `{param}`, \
         {why} — an arithmetic call binds ints, so it cannot feed a string \
         parameter (DD#141 rule 7); capture `$({function} …)` instead"
    )
}

fn call_param_message(
    actual: &ParamActual,
    ty: VarType,
    want: VarType,
    why: &str,
    by_call: bool,
    env: &TypeEnv,
) -> String {
    let param = &actual.param;
    let function = &env.params[param].function;
    let rule = if by_call {
        " — every call must pass a parameter the same type (DD#141 rule 5)"
    } else {
        ""
    };
    format!(
        "this call passes {} to parameter `{param}` of `{function}`, {why}{rule}{}",
        type_article(ty),
        conversion_hint(ty, want)
    )
}

fn type_article(t: VarType) -> &'static str {
    match t {
        VarType::Int => "an int",
        VarType::String => "a string",
    }
}

fn annotation_keyword(t: VarType) -> &'static str {
    match t {
        VarType::Int => "int",
        VarType::String => "str",
    }
}

/// DD#141 rule 6: a body use that disagrees with a parameter's type says how
/// the calls decided it, as a sentence of its own. An annotated parameter
/// needs no explanation.
fn append_param_note(message: &mut String, name: &str, env: &TypeEnv) {
    let Some(note) = param_note(name, env) else {
        return;
    };
    if !message.ends_with('.') {
        message.push('.');
    }
    message.push(' ');
    message.push_str(&note);
}

/// The note for the parameter an operand reads, if it reads one.
fn note_expr_param(message: &mut String, expr: &Expr, env: &TypeEnv) {
    if let Some(name) = typing_binding(expr) {
        append_param_note(message, name, env);
    }
}

fn param_note(name: &str, env: &TypeEnv) -> Option<String> {
    let info = env.params.get(name)?;
    let function = &info.function;
    Some(match info.decision {
        ParamDecision::Annotated(_) => return None,
        ParamDecision::Called { ty, by } => format!(
            "`{name}` is {} because the call at {}:{} passes one (DD#141 rule 5).",
            type_article(ty),
            by.line,
            by.col
        ),
        ParamDecision::LiteralOnly => format!(
            "`{name}` is a string: its calls pass only bare literals, which decide \
             nothing (DD#141 rule 5). {}.",
            annotate_advice(name, function, env)
        ),
        ParamDecision::Unconstrained => format!(
            "No call passes `{name}` a typed value yet (DD#141 rule 5), so it is \
             checked as a string. {}, or pass it an int.",
            annotate_advice(name, function, env)
        ),
        ParamDecision::Conflict => format!(
            "The calls to `{function}` disagree about `{name}`'s type (DD#141 \
             rule 5); fix them first."
        ),
    })
}

/// Rule 2: an annotation is all or none.
fn annotate_advice(name: &str, function: &str, env: &TypeEnv) -> String {
    if env.named[function].len() == 1 {
        format!("Declare it `int {name}`")
    } else {
        format!(
            "Declare it `int {name}` and annotate `{function}`'s other parameters \
             too (DD#141 rule 2)"
        )
    }
}

/// The binding whose type an expression carries unchanged, if any.
fn typing_binding(expr: &Expr) -> Option<&str> {
    match &expr.kind {
        ExprKind::SimpleExpansion(name) | ExprKind::Subscript { name, .. } => Some(name),
        ExprKind::ParameterExpansion(pe) => preserves_subject_type(pe).then_some(pe.name.as_str()),
        ExprKind::Arithmetic(_)
        | ExprKind::CommandSubstitution(_)
        | ExprKind::Literal(_)
        | ExprKind::DoubleQuoted(_)
        | ExprKind::SingleQuoted(_)
        | ExprKind::SlurpFile(_)
        | ExprKind::Concat(_)
        | ExprKind::Array(_)
        | ExprKind::AssocArray(_)
        | ExprKind::Test(_) => None,
    }
}

/// Default and require dispositions preserve the subject's type; every other
/// operator (`%`, `#`, `/`, …) produces a string.
fn preserves_subject_type(pe: &ParameterExpansion) -> bool {
    matches!(pe.operator.as_deref(), None | Some(":-" | "-" | ":?"))
}

fn check_program_bodies(program: &Program, env: &mut TypeEnv, errors: &mut Vec<TypeError>) {
    for stmt in program.bodies().flatten() {
        if !matches!(stmt.kind, StmtKind::Function(_)) {
            check_stmt(stmt, env, errors);
        }
    }
    for f in program.function_defs() {
        check_function(f, env, errors);
    }
}

/// Every pass uses the same function binding and visits each statement once.
fn run_stmt_pass<T>(
    program: &Program,
    env: &TypeEnv,
    output: &mut T,
    pass: fn(&Statement, &TypeEnv, &mut T),
) {
    let mut scopes = HashMap::new();
    let mut visit = |stmt: &Statement, owner: &str| {
        let scope = scopes.entry(owner.to_string()).or_insert_with(|| {
            let mut scope = env.clone();
            if !owner.is_empty() {
                enter_function_slots(owner, &mut scope);
            }
            scope
        });
        pass(stmt, scope, output);
    };
    for body in program.bodies() {
        walk_scoped_stmts(body, "", &mut visit);
    }
}

fn checked_scalar_types(program: &Program, env: &TypeEnv) -> HashMap<NodeId, Option<VarType>> {
    let mut entries = Vec::new();
    run_stmt_pass(program, env, &mut entries, record_statement_scalar_types);
    checked_node_types(entries)
}

fn checked_node_types(entries: Vec<(NodeId, Option<VarType>)>) -> HashMap<NodeId, Option<VarType>> {
    let mut types = HashMap::new();
    for (node, ty) in entries {
        if let Some(previous) = types.insert(node, ty) {
            assert_eq!(previous, ty, "source scalar type changed between visits");
        }
    }
    types
}

fn record_statement_arithmetic_inputs(
    stmt: &Statement,
    env: &TypeEnv,
    types: &mut Vec<(NodeId, Option<VarType>)>,
) {
    walk_own_arith_values(stmt, &mut |node| {
        if crate::resolve::arith_operation_target(node, &|name| {
            env.funcs.get(name) == Some(&VarType::Int)
        })
        .is_some()
        {
            return;
        }
        record_arithmetic_input(node, env, types);
    });
}

/// Total over `ArithExprKind`; do not add a wildcard.
fn record_arithmetic_input(
    node: &ArithExpr,
    env: &TypeEnv,
    types: &mut Vec<(NodeId, Option<VarType>)>,
) {
    let ty = match &node.kind {
        ArithExprKind::Var(name)
        | ArithExprKind::DollarVar(name)
        | ArithExprKind::Subscript { name, .. } => binding_expression_type(name, env),
        ArithExprKind::FuncCall { name, args } if args.is_empty() => {
            binding_expression_type(name, env)
        }
        ArithExprKind::Expansion(expr) => expression_type(expr, env),
        ArithExprKind::Literal(_)
        | ArithExprKind::BinOp { .. }
        | ArithExprKind::UnaryOp { .. }
        | ArithExprKind::PostIncDec { .. }
        | ArithExprKind::PreIncDec { .. }
        | ArithExprKind::Assign { .. }
        | ArithExprKind::CompoundAssign { .. }
        | ArithExprKind::Ternary { .. }
        | ArithExprKind::Comma(_)
        | ArithExprKind::FuncCall { .. }
        | ArithExprKind::Paren(_)
        | ArithExprKind::SubscriptAssign { .. } => return,
    };
    record_scalar_type_at(node.source, ty, types);
}

fn record_statement_operations(
    stmt: &Statement,
    env: &TypeEnv,
    operations: &mut Vec<ResolvedOperation>,
) {
    if let StmtKind::Command(command) = &stmt.kind {
        if let ExprKind::Literal(name) = &command.name.kind {
            operations.push(ResolvedOperation {
                source: stmt.source,
                name: name.clone(),
                target: crate::resolve::command_target(name, &|name| env.funcs.contains_key(name)),
                intrinsic_verdict: crate::ssa::intrinsic_verdict(name, command.args.len()),
            });
        }
    }
    crate::resolve::walk_arith_operation_sites(
        stmt,
        &|name| env.funcs.get(name) == Some(&VarType::Int),
        &mut |node, name, target| {
            operations.push(ResolvedOperation {
                source: node.source,
                name: name.to_string(),
                target,
                intrinsic_verdict: None,
            });
        },
    );
}

fn record_statement_scalar_types(
    stmt: &Statement,
    env: &TypeEnv,
    types: &mut Vec<(NodeId, Option<VarType>)>,
) {
    walk_own_exprs(stmt, &mut |expr| record_scalar_type(expr, env, types));
    walk_stmt_arith_calls(stmt, &mut |name, args| {
        record_intrinsic_operand_types(name, args, env, types);
    });
}

fn record_intrinsic_operand_types(
    name: &str,
    args: &[ArithExpr],
    env: &TypeEnv,
    types: &mut Vec<(NodeId, Option<VarType>)>,
) {
    if !crate::transform::expr_handlers::is_arith_int_intrinsic(name) {
        return;
    }
    let Some(command) = crate::transform::expr_handlers::reconstruct_intrinsic_command(name, args)
    else {
        return;
    };
    for arg in &command.args {
        record_scalar_type(arg, env, types);
    }
}

fn record_scalar_type(expr: &Expr, env: &TypeEnv, types: &mut Vec<(NodeId, Option<VarType>)>) {
    record_scalar_type_at(expr.source, expression_type(expr, env), types);
}

fn record_scalar_type_at(
    source: NodeSource,
    ty: ExpressionType,
    types: &mut Vec<(NodeId, Option<VarType>)>,
) {
    let Some(node) = source.id else {
        return;
    };
    let ty = match ty {
        ExpressionType::Known(ty) => Some(ty),
        ExpressionType::Unconstrained(_) => None,
        ExpressionType::Structural => return,
    };
    types.push((node, ty));
}

/// Judges the whole assignments validation leaves to type checking: a slot,
/// whose kind is the function's inferred signature, and a fill target, whose
/// kind depends on whether the fill bound it first (DD#86). Until journal 702
/// a fill target was judged by neither, so `keys m b; b=x` compiled and
/// `len b` read garbage.
fn check_assignment_shape(stmt: &Statement, env: &TypeEnv, errors: &mut Vec<Diagnostic>) {
    let StmtKind::Assignment(a) = &stmt.kind else {
        return;
    };
    if !is_collection_slot(&a.name) && !env.filled.contains(&a.name) {
        return;
    }
    let collection = (env.is_collection(&a.name) && !env.is_slot(&a.name))
        .then(|| env.assoc_arrays.contains(&a.name));
    let is_map = |name: &str| env.assoc_arrays.contains(name);
    if let Some(error) = crate::validate::assign_shape_diag(a, collection, is_map) {
        errors.push(error);
    }
}

/// Substring (`${n:1:2}`) is a string operation, so an int-typed subject is a
/// type error. The other string ops (`${n#…}`, `${n^^}`) are already rejected
/// at parse (SB4034, DD#65 pruned operators), which is why substring was the
/// one that reached codegen and panicked.
fn check_int_string_ops(stmt: &Statement, env: &TypeEnv, errors: &mut Vec<TypeError>) {
    crate::ir::walk_own_exprs(stmt, &mut |e| {
        let ExprKind::ParameterExpansion(pe) = &e.kind else {
            return;
        };
        if pe.operator.as_deref() == Some("substring") && env.var_type(&pe.name) == VarType::Int {
            let mut message = format!(
                "substring of int variable `{0}` — a substring is a string \
                 operation. Convert first: `s=\"${{{0}}}\"` then `${{s:1:2}}`",
                pe.name
            );
            append_param_note(&mut message, &pe.name, env);
            errors.push(TypeError {
                message,
                span: e.span,
            });
        }
    });
    check_int_redirect_target(stmt, env, errors);
    check_substring_operand(stmt, errors);
}

/// A substring's offset and length are lowered as integer constants, so a part
/// that is not a decimal integer silently became **0**: `${s:1 2}`, `${s:1x}`
/// and `${s:1+1}` all yielded the whole string, and `${s:0:3x}` the empty one,
/// where bash reports a syntax error. Reject them instead (SB4030).
///
/// Two spellings are legitimate and must keep working: the parenthesised form
/// carries a negative offset (`${s:(-2)}` — the bare `${s:-2}` is the `:-`
/// disposition, so parens are the only way to write it), and an empty length
/// (`${s:1:}`) is 0 in bash too. `try_substring_op` normalizes valid constants,
/// so that offset is already `-2`; invalid operands retain their source text.
fn check_substring_operand(stmt: &Statement, errors: &mut Vec<TypeError>) {
    crate::ir::walk_own_exprs(stmt, &mut |e| {
        let ExprKind::ParameterExpansion(pe) = &e.kind else {
            return;
        };
        if pe.operator.as_deref() != Some("substring") {
            return;
        }
        let Some(operand) = pe.operand.as_deref() else {
            return;
        };
        let ExprKind::Literal(text) = &operand.kind else {
            return;
        };
        if let Some(bad) = crate::ir::bad_substring_part(text) {
            errors.push(TypeError {
                message: format!(
                    "substring offset/length must be a decimal integer — `{bad}` is not. \
                     A substring is lowered as an integer constant, so it evaluates no \
                     arithmetic: write `${{{0}:2}}`, not `${{{0}:1+1}}`. Use `${{{0}:(-2)}}` \
                     for an offset from the end.",
                    pe.name
                ),
                span: e.span,
            });
        }
    });
}

/// String-operand slots; exclude `arg`'s index, directory selectors' target
/// and `join`'s collection, which `check_join_operand` types instead. `join`'s
/// separator is an ordinary string value (DD#106).
fn string_operand_slots(name: &str) -> Option<std::ops::Range<usize>> {
    match name {
        "toupper" | "tolower" | "strlen" | "basename" | "dirname" | "mkdtemp" => Some(0..1),
        "getenv" | "match" | "matchall" => Some(0..2),
        "arg" | "join" => Some(1..2),
        "sub" | "gsub" => Some(0..3),
        "glob" | "rglob" => Some(1..usize::MAX),
        _ => None,
    }
}

/// A string intrinsic applied to an int-typed operand is a type error.
///
/// `$(toupper $n)` on an `int n=42` used to yield `"42"` — the int was
/// silently rendered as text, exactly the implicit coercion the type system
/// exists to prevent, and `$(strlen $n)` answered a question about a decimal
/// rendering the source never asked for. `join`/`len` already rejected a
/// mistyped operand (SB4030); these did not.
///
/// The test is the operand's *type*, not its spelling, so it also catches
/// `$(( … ))`, an int-returning intrinsic like `$(getpid)`, and an element of
/// an `int array`. A double-quoted operand is String by construction, which
/// keeps `"$n"` available as the explicit conversion — the same escape the
/// substring diagnostic above recommends.
fn check_string_intrinsic_operands(
    c: &Command,
    spelling: Spelling,
    span: Span,
    env: &TypeEnv,
    errors: &mut Vec<TypeError>,
) {
    let name = expr_to_name(&c.name);
    let Some(slots) = string_operand_slots(&name) else {
        return;
    };
    for arg in c.args.iter().take(slots.end).skip(slots.start) {
        let ty = splat_collection_name(&arg.kind)
            .map(|name| env.var_type(name))
            .unwrap_or_else(|| expr_type(arg, env));
        if ty != VarType::Int {
            continue;
        }
        let mut message = int_operand_message(&name, arg, spelling);
        note_expr_param(&mut message, arg, env);
        errors.push(TypeError { message, span });
    }
}

/// Which spelling of an intrinsic call a diagnostic advises about.
#[derive(Clone, Copy)]
enum Spelling {
    /// `$(strlen $t)`: the operand can be quoted in place.
    Command,
    /// `(strlen $t)` inside arithmetic: it cannot — a quoted operand there is
    /// a parse error (SB4020), and a nested `$( … )` is SB4035.
    Sexpr,
}

/// The SB4030 message for an int operand of a string intrinsic, naming the
/// variable when the operand is a plain expansion.
fn int_operand_message(name: &str, arg: &Expr, spelling: Spelling) -> String {
    if let Some(array) = splat_collection_name(&arg.kind) {
        return format!(
            "`{name}` expects string operands but `@{array}` expands integer elements; \
             construct a string array with explicit element conversions"
        );
    }
    let operand = int_operand_phrase(&arg.kind);
    match spelling {
        Spelling::Sexpr => format!(
            "`{name}` is a string operation but {operand} — an int is not \
             implicitly text, and an arithmetic call cannot quote its operand. \
             Convert explicitly by storing the double-quoted operand first, \
             e.g. `text=\"${{…}}\"` then `({name} $text)`"
        ),
        Spelling::Command => format!(
            "`{name}` is a string operation but {operand} — an int is not \
             implicitly text. Convert explicitly by double-quoting the operand, \
             e.g. `$({name} {})`",
            command_example_args(name)
        ),
    }
}

/// Why an intrinsic's operand is int-typed, as SB4030 words it.
fn int_operand_phrase(kind: &ExprKind) -> String {
    match kind {
        ExprKind::SimpleExpansion(v) => format!("`{v}` is an int variable"),
        ExprKind::Subscript { .. } => "that element is int-typed".to_string(),
        ExprKind::Arithmetic(_) => "an arithmetic expansion is int-typed".to_string(),
        _ => "that operand is int-typed".to_string(),
    }
}

/// The operands a `$( … )` example shows: `arg` takes an index before its
/// text, and `join` a collection before its separator.
fn command_example_args(name: &str) -> &'static str {
    match name {
        "arg" => "N \"${…}\"",
        "join" => "a \"${…}\"",
        _ => "\"${…}\" …",
    }
}

/// `[[ ]]` compares strings, so a whole-int operand there is an implicit
/// int→string conversion, which DD#30 rules out: the same SB4030 that
/// `str s=$n` gets. This covers every test operator, the DD#66 dispatch
/// subject and patterns, and `attest` predicates (the DD#93 Part B shorthand
/// `attest n -n` builds the same test). `expr_type` decides, so this agrees
/// with `check_type_match`: `"$n"` and `x$n` are strings and stay legal.
///
/// Only each operand's own type is checked, not its subtree: a capture inside
/// an operand is a body `run_stmt_pass` visits as a statement of its own.
fn check_test_operand_types(stmt: &Statement, env: &TypeEnv, errors: &mut Vec<TypeError>) {
    match &stmt.kind {
        StmtKind::Command(c) => check_command_test_operands(c, env, errors),
        StmtKind::Case(c) => check_dispatch_operands(c, env, errors),
        _ => {}
    }
}

/// The `[[ ]]` arguments of a command: a test, or an `attest` predicate.
fn check_command_test_operands(c: &Command, env: &TypeEnv, errors: &mut Vec<TypeError>) {
    let context = TestContext::of_command(c);
    for arg in &c.args {
        if let ExprKind::Test(t) = &arg.kind {
            crate::ir::walk_test_operands(t, &mut |e| check_test_operand(e, context, env, errors));
        }
    }
}

/// A DD#66 dispatch: its subject and every pattern.
fn check_dispatch_operands(c: &Case, env: &TypeEnv, errors: &mut Vec<TypeError>) {
    check_test_operand(&c.value, TestContext::Dispatch, env, errors);
    for pattern in c.items.iter().flat_map(|item| &item.patterns) {
        check_test_operand(pattern, TestContext::Dispatch, env, errors);
    }
}

/// Where a `[[ ]]` operand sits, for the wording of its SB4030.
#[derive(Clone, Copy)]
enum TestContext {
    Test,
    Dispatch,
    Attest,
}

impl TestContext {
    fn of_command(c: &Command) -> Self {
        if expr_to_name(&c.name) == "attest" {
            TestContext::Attest
        } else {
            TestContext::Test
        }
    }
}

fn check_test_operand(
    operand: &Expr,
    context: TestContext,
    env: &TypeEnv,
    errors: &mut Vec<TypeError>,
) {
    if expr_type(operand, env) != VarType::Int {
        return;
    }
    let hint = conversion_hint(VarType::Int, VarType::String);
    let mut message = match context {
        TestContext::Test => format!(
            "int value in a `[[ ]]` test, which compares strings{hint}, \
             or compare numbers with `(( … ))`"
        ),
        TestContext::Dispatch => {
            format!("int value in a `[[ ]]` dispatch, which matches strings{hint}")
        }
        TestContext::Attest => format!(
            "int value in an `attest` predicate, which tests strings{hint} \
             (a shorthand such as `attest n -n` is written out in full: \
             `attest n [[ -n \"$n\" ]]`)"
        ),
    };
    note_expr_param(&mut message, operand, env);
    errors.push(TypeError {
        message,
        span: operand.span,
    });
}

/// Only the first operand is numeric. `arg N default` takes a string default
/// in slot 1, checked by `check_string_intrinsic_operands`.
fn int_sink_slots(name: &str) -> Option<usize> {
    match name {
        "exit" | "fail" | "return" | "wait" | "arg" => Some(1),
        _ => None,
    }
}

/// Does this operand satisfy an int sink? An unquoted decimal literal does
/// (`exit 1`, `arg 2`, and signed forms like `exit -1`), as does anything the
/// type system already calls Int. A quoted number does **not**: quoting is the
/// int→string conversion everywhere else in sash, so `"1"` is a string here
/// for the same reason it is a string in a map key.
fn integer_operand(arg: &Expr, env: &TypeEnv) -> Option<IntegerOperand> {
    if let ExprKind::Literal(text) = &arg.kind {
        return int_sink_literal_value(text).map(IntegerOperand::Literal);
    }
    (expr_type(arg, env) == VarType::Int).then_some(IntegerOperand::TypedValue)
}

/// Reject non-int sink operands (SB4030).
fn check_int_sink_operands(
    c: &Command,
    span: Span,
    env: &mut TypeEnv,
    errors: &mut Vec<TypeError>,
) {
    let name = expr_to_name(&c.name);
    let Some(slots) = int_sink_slots(&name) else {
        return;
    };
    for arg in c.args.iter().take(slots) {
        if let Some(value) = integer_operand(arg, env) {
            record_integer_operand(arg, value, env);
            continue;
        }
        let mut message = int_sink_message(&name, arg);
        note_expr_param(&mut message, arg, env);
        errors.push(TypeError { message, span });
    }
}

fn record_integer_operand(arg: &Expr, value: IntegerOperand, env: &mut TypeEnv) {
    if let Some(id) = arg.source.id {
        env.types.integer_operands.insert(id, value);
    }
}

/// The SB4030 message for a non-int operand of an int sink, naming what the
/// operand actually is and the conversion that makes it accountable.
fn int_sink_message(name: &str, arg: &Expr) -> String {
    let (what, role) = (int_sink_operand_desc(arg), int_sink_role(name));
    format!(
        "`{name}` takes {role}, but {what} — a string is not implicitly a \
         number, and coercing one silently would answer a question the source \
         never asked. Convert explicitly with `$(( … ))`, which makes a \
         non-numeric value abort rather than read as 0."
    )
}

fn int_sink_role(name: &str) -> &'static str {
    match name {
        "exit" | "fail" => "an exit status",
        "return" => "an integer result",
        "wait" => "a process id",
        _ => "a positional index",
    }
}

fn int_sink_operand_desc(arg: &Expr) -> String {
    match &arg.kind {
        ExprKind::Literal(text) if text.is_empty() => "the operand is empty".to_string(),
        ExprKind::Literal(text) => format!("`{text}` is not a decimal integer"),
        ExprKind::SimpleExpansion(v) => format!("`{v}` is a string variable"),
        ExprKind::SingleQuoted(_) | ExprKind::DoubleQuoted(_) => {
            "a quoted operand is string-typed".to_string()
        }
        ExprKind::CommandSubstitution(_) => "a command substitution is string-typed".to_string(),
        _ => "that operand is string-typed".to_string(),
    }
}

/// A redirect target is a filesystem path, so an int variable there is a type
/// error rather than a codegen panic.
fn check_int_redirect_target(stmt: &Statement, env: &TypeEnv, errors: &mut Vec<TypeError>) {
    if let StmtKind::Redirected(r) = &stmt.kind {
        for redir in &r.redirects {
            check_one_redirect_target(&redir.target, env, errors);
        }
    }
}

/// DD#119: a redirect target must be **provably non-empty** and string-typed.
///
/// The old rule asked "is this a scalar?", which is a syntactic proxy for the
/// property actually wanted and leaks both ways — it admitted an empty `$p`
/// (which reached runtime as `: No such file or directory`) and excluded a
/// `$(getpid)` that cannot possibly be empty. A disposition makes emptiness
/// accountable at the point of use. `:?` proves non-empty by aborting otherwise;
/// `:-X` proves it when `X` is a non-empty constant. `${p:-}` and `${p:~}` are
/// dispositions that prove *nothing*, so the test is "does the result prove
/// non-empty", not "did you write a disposition".
///
/// A single string binding with optional literal neighbors is deferred to the
/// source-local immutable proof check; no other target shape gains that exemption.
///
/// An int needs no disposition — it is non-empty by type, always at least one
/// digit — but still needs double quotes, because that is how an int becomes a
/// string everywhere else in sash (DD#80 map keys, string-intrinsic operands).
fn check_one_redirect_target(target: &Expr, env: &TypeEnv, errors: &mut Vec<TypeError>) {
    if crate::redirect_proof::target_binding(target)
        .is_some_and(|name| env.var_type(name) == VarType::String)
    {
        return;
    }
    match redirect_target_proof(target, env, false) {
        Ok(true) => {}
        Ok(false) => errors.push(TypeError {
            message: "redirect target is empty — a redirect needs a filename \
                      (DD#119: a target must be provably non-empty)"
                .to_string(),
            span: target.span,
        }),
        Err(message) => errors.push(TypeError {
            message,
            span: target.span,
        }),
    }
}

/// One part of a redirect target. `Ok(true)` means this part proves the target
/// non-empty, `Ok(false)` means it is well-formed but proves nothing (an empty
/// literal), and `Err` means the part is not admissible at all.
///
/// `quoted` tracks whether we are inside a `"…"`, which is what licenses an int
/// read. A `Concat` does not set it; a `DoubleQuoted` does, and nesting keeps
/// it, so `"$p".log` has its `$p` quoted while `$p.log` does not.
fn redirect_target_proof(e: &Expr, env: &TypeEnv, quoted: bool) -> Result<bool, String> {
    match &e.kind {
        ExprKind::Literal(s) | ExprKind::SingleQuoted(s) => Ok(!s.is_empty()),
        ExprKind::DoubleQuoted(parts) | ExprKind::Concat(parts) => {
            let inner = quoted || matches!(e.kind, ExprKind::DoubleQuoted(_));
            let mut proven = false;
            for p in parts {
                // Strict (DG, 2026-09-26): every variable part carries its own
                // obligation regardless of its literal neighbours. Under the
                // lenient reading `> $p.log` with an empty `p` writes to `.log`
                // — not the empty-filename bug, but a silent hidden file.
                proven |= redirect_target_proof(p, env, inner)?;
            }
            Ok(proven)
        }
        ExprKind::SimpleExpansion(name) => plain_read_proof(name, None, env, quoted),
        ExprKind::ParameterExpansion(pe) => disposition_proof(pe, env, quoted),
        ExprKind::Subscript { name, .. } => Err(cell_read_message(name)),
        // A command substitution, arithmetic or array literal never reaches
        // here: SB4049 rejects it at parse, and DD#119 does not weaken that.
        _ => Ok(false),
    }
}

/// `${name:OP…}` as a redirect target. Only a disposition that *guarantees* a
/// non-empty result discharges the obligation, which is why `:-` with an empty
/// default and `:~` are rejected despite being dispositions: the test is
/// "does the result prove non-empty", not "did you write a disposition".
fn disposition_proof(pe: &ParameterExpansion, env: &TypeEnv, quoted: bool) -> Result<bool, String> {
    match pe.operator.as_deref() {
        None => plain_read_proof(&pe.name, pe.index.as_deref(), env, quoted),
        Some(":?") => Ok(true),
        Some(":-") => match pe.operand.as_deref() {
            Some(d) if operand_is_nonempty_const(d) => Ok(true),
            _ => Err(format!(
                "redirect target `${{{0}:-…}}` has an empty default, so it \
                 proves nothing — a target must be provably non-empty. Use \
                 `${{{0}:?message}}` to abort when it is unset, or give the \
                 default a filename",
                pe.name
            )),
        },
        // `:~` cannot arrive here. An elide is legal only where a token may
        // disappear (DD#91), and a redirect target is never a variadic list
        // position, so SB5046 in `validate` rejects every spelling of it —
        // braced, brace-less, quoted, cell-subject, `>`/`>>`/`<`/`2>`/`exec`
        // — one pass earlier. Reaching this arm would mean that rule silently
        // stopped applying, which is a compiler bug and not a user error, so
        // it halts rather than explaining itself politely.
        Some(":~") => panic!(
            "ICE: `${{{}:~}}` reached DD#119's redirect-target proof; SB5046 \
             should have rejected the elide in validate",
            pe.name
        ),
        // `op` may be an INTERNAL name (`substring`, `glob_replace`, …) rather
        // than anything the author typed, so it must never be pasted into
        // `${…}` as though it were syntax.
        Some(op) => Err(format!(
            "redirect target `${{{0}…}}` may be empty — {1} does not prove a \
             filename. Use `${{{0}:?message}}` or `${{{0}:-default}}`",
            pe.name,
            operator_noun(op)
        )),
    }
}

/// How to name a parameter operator to a user. The parser stores some
/// operators under an internal name (`${s:0:2}` is `"substring"`), so echoing
/// `pe.operator` into a diagnostic invents a spelling nobody wrote. Anything
/// unmapped is quoted rather than inlined, which keeps the worst case a
/// puzzling noun instead of fabricated syntax.
fn operator_noun(op: &str) -> String {
    match op {
        "substring" => "a substring `:off:len`".to_string(),
        _ => format!("`{op}`"),
    }
}

/// The one message for an undispositioned cell read, shared by the bare
/// `$a[i]` and braced `${a[i]}` spellings so they cannot drift apart.
fn cell_read_message(name: &str) -> String {
    format!(
        "redirect target `${0}[…]` is an undispositioned cell read — a cell \
         behaves like a string variable and may be empty. Use \
         `${{{0}[…]:?message}}`",
        name
    )
}

/// A brace-less `$x` or an operator-less `${x}` / `${a[i]}` — a plain read with
/// no disposition. Admissible only for an int, and only double-quoted.
fn plain_read_proof(
    name: &str,
    index: Option<&Expr>,
    env: &TypeEnv,
    quoted: bool,
) -> Result<bool, String> {
    if index.is_some() {
        return Err(cell_read_message(name));
    }
    if env.var_type(name) != VarType::Int {
        return Err(crate::redirect_proof::missing_proof(name));
    }
    if !quoted {
        let mut message = format!(
            "redirect target `${0}` is an int — it is non-empty by type but \
             is not text. Double-quote it to convert: `\"${{{0}}}\"`",
            name
        );
        append_param_note(&mut message, name, env);
        return Err(message);
    }
    Ok(true)
}

/// Is this `:-` default itself a non-empty constant? A default that is another
/// variable read only moves the obligation, so it does not discharge it.
fn operand_is_nonempty_const(d: &Expr) -> bool {
    match &d.kind {
        ExprKind::Literal(s) | ExprKind::SingleQuoted(s) => !s.is_empty(),
        ExprKind::DoubleQuoted(parts) | ExprKind::Concat(parts) => {
            parts.iter().any(operand_is_nonempty_const)
        }
        _ => false,
    }
}

/// Expression positions share one walk; target keys are checked with their writes.
fn check_subscript_keys(stmt: &Statement, env: &TypeEnv, errors: &mut Vec<TypeError>) {
    crate::ir::walk_own_exprs(stmt, &mut |expr| match &expr.kind {
        ExprKind::Subscript { name, index }
        | ExprKind::ParameterExpansion(ParameterExpansion {
            name,
            index: Some(index),
            ..
        }) => {
            check_subscript_key_kind(name, index, expr.span, env, errors);
        }
        _ => {}
    });
}

/// A subscript index must already carry the collection's key type, on the read
/// path and on an assignment LHS alike — the two surfaces now parse the same
/// index grammar (`parse_split_subscript_index`), so a rule enforced on one is
/// enforceable on the other and the advice can be the same sentence. It could
/// not be before: the LHS took only a bare `$var`, so the read path's "convert
/// it with `$(( … ))`" was a recommendation that did not compile there.
///
/// An indexed array is indexed by *number* (DD#80), so the index must be
/// int-typed: an integer literal, an `int`-declared variable, or `$(( … ))`.
/// A map is keyed by *string* (DD#80: "any string is a valid key"), so an
/// int-typed variable must be rendered with quotes — DD#105 requires the
/// crossing to be written, not inferred.
fn check_subscript_key_kind(
    name: &str,
    index: &Expr,
    span: Span,
    env: &TypeEnv,
    errors: &mut Vec<TypeError>,
) {
    // Subscripting a non-collection is SB5068 (read and write paths alike), so
    // `name` is always a collection by the time this runs.
    if env.is_slot(name) {
        return;
    }
    let message = if env.assoc_arrays.contains(name) {
        map_key_error(name, index, env)
    } else {
        (!is_int_index(index, env)).then(|| array_index_error(name, index, env))
    };
    if let Some(mut message) = message {
        note_expr_param(&mut message, index, env);
        errors.push(TypeError { message, span });
    }
}

/// Is this index already a number? DD#80's type-aware clause says an indexed
/// array's index "must yield a number", and this is the positive form of that
/// test.
///
/// It asks a *positive* question. The predicate it replaced asked the opposite
/// one — "is this a *string* key" — which could only name the forms it happened
/// to know were strings and defaulted the rest to accepted. That let a bare
/// `i=1` index an array while `str s=abc` did not, though neither is int-typed:
/// `var_type` ends in `unwrap_or(String)`, so "declared a string" and "never
/// recorded" are the same answer and no negative test can tell them apart.
/// Asking for Int is a fact rather than an absence, so the ambiguity stops
/// mattering.
///
/// The typing itself is `expr_type`'s job, not this function's. Delegating
/// picks up every rule already written there — `$(( … ))` is Int (the
/// conversion DD#80 names), a cell of an `int array` is Int (DD#76, so the
/// nested `${a[${a[0]}]}` still indexes), a `:-`/`:?` disposition keeps its
/// *subject's* type (so a bare disposition on a string does not quietly become
/// a number, which is the whole point of requiring `$(( … ))`). Only the bare
/// integer literal needs saying here, because `expr_type` types it String —
/// bash does, and nothing else in the language wants `2` to be an int by
/// itself.
fn is_int_index(expr: &Expr, env: &TypeEnv) -> bool {
    (is_integer_literal(expr) && is_numeric_literal(expr)) || expr_type(expr, env) == VarType::Int
}

/// The SB4030 text for an index that is not int-typed on an indexed array.
///
/// A *variable* index gets different advice from a literal one. `conversion_hint`
/// learned this lesson already: recommending `${a[$i]}` to someone who wrote
/// `${a[$s]}` sends them from one SB4030 to the same SB4030, because the
/// spelling was never the problem — the operand's type was.
fn array_index_error(name: &str, index: &Expr, env: &TypeEnv) -> String {
    if crate::validate::is_negative_int_literal(index) {
        return format!(
            "negative literal index on indexed array '{name}' — indices do not \
             count from the end; use a nonnegative decimal index"
        );
    }
    // A capture needs its own advice. The generic text below offers
    // `$(( … ))`, and `${a[$(( $(f) ))]}` is SB4035 — a capture is not an
    // arithmetic operand either. Name a route that works, an int-returning
    // function (DD#74), rather than send the author to a second error.
    if matches!(index.kind, ExprKind::CommandSubstitution(_)) {
        return format!(
            "capture as an index on indexed array '{name}' — `$( … )` yields a \
             string, and an int-indexed array is indexed by number (DD#80). \
             Declare the command as an int-returning function and call it in \
             arithmetic: `fn f -> int {{ … }}` then `${{{name}[$(( (f) ))]}}`; \
             declare `map {name}` for string keys"
        );
    }
    match index_var_name(index) {
        Some(v) => var_index_error(name, v, env),
        None => format!(
            "non-integer index on indexed array '{name}' — an int-indexed array is \
             indexed by number (DD#80). Use an integer literal, an `int` variable \
             (`${{{name}[$i]}}`), or `$(( … ))`; declare `map {name}` for string keys"
        ),
    }
}

/// `array_index_error` for a variable index, `${a[$v]}`.
///
/// A variable with no recorded type is not a mistake the author can see by
/// reading the subscript, so say which fact is missing rather than only which
/// spelling is wrong. A positional cannot be declared `int`.
fn var_index_error(name: &str, v: &str, env: &TypeEnv) -> String {
    let positional = crate::ir::positional_arg_index(v).is_some();
    let why = match (positional, env.is_declared_str(v)) {
        (true, _) => format!("`${v}` is an argument (always a string)"),
        (false, true) => format!("`${v}` is string-typed"),
        (false, false) => format!("`${v}` is not int-typed"),
    };
    // Neither a positional nor a DD#141 parameter has a declaration to add.
    let declare = if positional || env.params.contains_key(v) {
        format!("Declare `map {name}` for string keys")
    } else {
        format!(
            "Declaring `int {v}=…` also works when the value is an integer by \
             construction; declare `map {name}` for string keys"
        )
    };
    format!(
        "non-integer index on indexed array '{name}' — {why}, and an int-indexed \
         array is indexed by number (DD#80). Convert it: \
         `${{{name}[$(( ${{{v}:?not a number}} ))]}}` (abort if it isn't an integer) \
         or `${{{name}[$(( ${{{v}:-0}} ))]}}` (0 if it isn't). {declare}"
    )
}

/// The SB4030 text for a key that is not string-typed on a map, or `None` when
/// the key is acceptable.
fn map_key_error(name: &str, index: &Expr, env: &TypeEnv) -> Option<String> {
    // DD#33: a bare integer *literal* is rejected because it reads like an
    // array index, not because a map cannot hold "5" as a key.
    if is_integer_literal(index) {
        return Some(format!(
            "integer key on map '{name}' — maps use string keys. Use ${{{name}[\"key\"]}}"
        ));
    }
    if expr_type(index, env) != VarType::Int {
        return None;
    }
    // This rejects every int-typed key, not only a bare `$i`. The rule is about
    // the key's *type*, so narrowing it to variables would leave
    // `${m[$(( 1+1 ))]}` and a cell of an `int array` (DD#76) crossing in
    // silence while `${m[$i]}` was told to quote. Quoting compiles for all of
    // them, so the rule leaves no form without a remedy.
    let Some(v) = index_var_name(index) else {
        return Some(format!(
            "int-typed key on map '{name}' \u{2014} a map is keyed by string, and \
             int\u{2192}string does not happen silently (DD#105). Quote the expansion \
             to convert it: `${{{name}[\"\u{2026}\"]}}`"
        ));
    };
    // DD#105: a string context applied to an int-typed operand is a type error,
    // not a silent render. The quotes are the conversion, as they are for a
    // redirect target and for `$(strlen "$n")`.
    Some(format!(
        "int variable `${v}` as a key on map '{name}' — a map is keyed by string, and \
         int→string does not happen silently (DD#105). Write the conversion: \
         `${{{name}[\"${v}\"]}}`"
    ))
}

/// The variable a bare `$v` / `${v}` index names, if the index is one.
fn index_var_name(index: &Expr) -> Option<&str> {
    match &index.kind {
        ExprKind::SimpleExpansion(v) => Some(v.as_str()),
        ExprKind::ParameterExpansion(pe) if pe.operator.is_none() => Some(pe.name.as_str()),
        _ => None,
    }
}

/// DD#75 §3: `keys` is map-only. An indexed array's keys are trivially
/// `0..len-1` and a scalar has none, so `keys <non-map>` is a compile error
/// (was blank/null output for an indexed array). Only maps carry string keys.
fn check_keys_operand(c: &Command, span: Span, env: &TypeEnv, errors: &mut Vec<TypeError>) {
    if expr_to_name(&c.name) != "keys" {
        return;
    }
    let Some(arg) = c.args.first() else {
        return;
    };
    let name = expr_to_name(arg);
    // validate's SB5062 rejects every operand spelling but a bare name, so
    // `name` is a real name here. A slot of an uncalled function has no kind
    // to judge, as at every other slot check in this pass.
    if env.assoc_arrays.contains(&name) || env.is_slot(&name) {
        return;
    }
    let reason = keys_non_map_reason(&name, env.collections.contains(&name));
    errors.push(TypeError {
        message: format!("`keys` needs a map — {reason}"),
        span,
    });
}

/// Why `keys NAME` has no keys to give, for a `NAME` that is not a map.
/// Shared with validate's `keys` advice so the two cannot drift.
pub(crate) fn keys_non_map_reason(name: &str, indexed: bool) -> String {
    if indexed {
        format!(
            "`{name}` is an indexed array — its keys are 0..len-1; iterate positions \
             with `for (( i=0; i < (len {name}); i++ ))` and read `${{{name}[$i]}}`, \
             or its values with `for x in @{name}`"
        )
    } else {
        format!("`{name}` is not a map — only maps have keys")
    }
}

/// DD#75: `join`'s array operand (the first argument — `join arr [sep]`)
/// must be a declared array/map. A scalar / undefined / literal operand
/// would segfault in codegen (a table join on a non-table), so reject it here.
fn check_join_operand(c: &Command, span: Span, env: &TypeEnv, errors: &mut Vec<TypeError>) {
    if expr_to_name(&c.name) != "join" {
        return;
    }
    let Some(arr) = c.args.first() else {
        return;
    };
    let name = expr_to_name(arr);
    if name.is_empty() || env.collections.contains(&name) {
        return;
    }
    errors.push(TypeError {
        message: format!(
            "`join` needs an array or map as its first operand — `{name}` is not a \
             collection; declare it with `array`/`map` (or splat a collection with `@{name}`)"
        ),
        span,
    });
}

/// DD#75 §2 amendment: `len` is collection-only. It used to dispatch on the
/// operand's type — *bytes* for a string, *elements* for a collection — so two
/// different questions shared one spelling with nothing at the call site to
/// say which was being asked. The compiler could tell them apart; a reader
/// looking at `$(len x)`, with `x` declared far away, could not. `strlen`
/// names the byte-length question, and `len` now answers only the count one.
fn check_len_operand(c: &Command, span: Span, env: &TypeEnv, errors: &mut Vec<TypeError>) {
    if expr_to_name(&c.name) != "len" {
        return;
    }
    let Some(arg) = c.args.first() else {
        return;
    };
    let name = expr_to_name(arg);
    // Fire only on a name known to be a scalar. "Absent from `collections`"
    // is not the same question: an undeclared name is SB5039's or SB5055's to
    // report, and answering it here masked the real diagnostic with a
    // misleading one ("`f` is a scalar" when `f` was never declared at all).
    //
    // An `|| env.is_slot(&name)` clause here was unreachable: a DD#100 slot
    // letter can be neither a declared variable (SB5065) nor a loop variable
    // (SB5080), and an unpassed slot is SB5066 — validate rejects every route
    // before type check runs. An `|| env.loop_vars.contains(&name)` clause
    // went with it: `check_for` types every loop variable into `vars`, so the
    // first disjunct already answers for them.
    if !env.types.vars.contains_key(&name) || env.collections.contains(&name) || name == "args" {
        return;
    }
    errors.push(TypeError {
        message: format!(
            "`len` needs an array or map — `{name}` is a scalar; use `$(strlen ${name})` \
             for its byte length"
        ),
        span,
    });
}

/// An unsigned decimal spelling, even outside the runtime integer range.
/// Map-key disambiguation is about spelling, not whether the number fits.
fn is_integer_literal(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Literal(s) => !s.is_empty() && s.chars().all(|c| c.is_ascii_digit()),
        _ => false,
    }
}

fn check_stmt(stmt: &Statement, env: &mut TypeEnv, errors: &mut Vec<TypeError>) {
    match &stmt.kind {
        StmtKind::Assignment(a) => check_assignment(a, stmt.span, env, errors),
        StmtKind::Declaration(d) => check_declaration(d, stmt.span, env, errors),
        StmtKind::Command(c) => check_command(c, stmt.span, env, errors),
        StmtKind::If(if_stmt) => check_if(if_stmt, env, errors),
        StmtKind::For(f) => check_for(f, stmt.source, env, errors),
        StmtKind::Function(f) => check_function(f, env, errors),
        // Default: descend into every nested statement body via
        // structural_bodies(). Covers For, While, Function, Case (no
        // per-arm pre-work) and the wrapping StmtKinds Pipeline,
        // Group, List, Subshell, Redirected, Suppressed — so
        // wrapping a statement in grouping syntax doesn't silently
        // bypass type checking (journal 056). structural_bodies()
        // returns empty for leaf StmtKinds (Assignment,
        // Declaration, Command, Comment, ArithTest), which all
        // have their own arm above.
        _ => check_stmt_bodies(stmt, env, errors),
    }
    // A capture's producer is a statement (DD#139), type-checked like one
    // written outside. This is unconditional rather than part of the `_` arm
    // because the arms that do NOT reach `check_stmt_bodies` — `Command`,
    // `Declaration`, `Assignment` — are exactly the ones that carry a
    // capture. `str s=$(unset zz)` is a Declaration, and `unset` on a scalar
    // once went unchecked because of it (SB5113 now refuses that capture).
    //
    // `env` is shared with the producer: a capture is no scope (DD#139).
    for body in stmt.cmdsub_bodies() {
        for s in body {
            check_stmt(s, env, errors);
        }
    }
}

/// The nested-body half of [`check_stmt`]. Deliberately `structural_bodies`:
/// [`check_stmt`] checks every capture's producer itself, so taking them here
/// as well would check each twice.
fn check_stmt_bodies(stmt: &Statement, env: &mut TypeEnv, errors: &mut Vec<TypeError>) {
    for s in stmt.structural_bodies().into_iter().flatten() {
        check_stmt(s, env, errors);
    }
}

fn check_assignment(a: &Assignment, span: Span, env: &mut TypeEnv, errors: &mut Vec<TypeError>) {
    record_bare_collection_value(a, env);
    // DD#75 §4: a subscript index is a numeric literal or a `$`-sigilled
    // value; a bare word is a string key (map-only). Enforce on the write
    // path as on the read path (check_subscript_key_kind), so `a[i]=…` on an
    // indexed array is SB4030 just like the read `${a[i]}`.
    if let Some(idx) = &a.index {
        check_subscript_key_kind(&a.name, idx, span, env, errors);
    }
    check_assign_type_match(a, span, env, errors);
}

/// A bare `f=(…)` is a collection VALUE on an undeclared name. The keyword is
/// what makes a collection, so the transform rejects it (SB5055) — but the env
/// must still record what it is, or a later collection check reads `f` as a
/// scalar and reports something untrue ("`len` needs an array — `f` is a
/// scalar") ahead of the diagnostic that names the real problem.
fn record_bare_collection_value(a: &Assignment, env: &mut TypeEnv) {
    if a.index.is_none() && matches!(a.value.kind, ExprKind::Array(_)) {
        env.collections.insert(a.name.clone());
    }
}

/// DD#86: a `for` header BINDS its variable, exactly as an assignment does,
/// so it is type-checked exactly as an assignment is. Without this, a loop
/// over string words into an `int` variable was accepted and every iteration
/// silently bound **0** — while the equivalent bare assignment was SB4030.
///
/// An *undeclared* loop variable over a word list is introduced by the header
/// as a **string**, because a word list binds words. That is the same
/// instantiation a bare assignment performs (`x=5` holds `"5"`, not 5), so it
/// earns the same treatment in arithmetic: `(( sum += x ))` is SB4030 and must
/// carry a disposition, `(( sum += ${x:-0} ))`.
///
/// This is not a restriction on counting loops — it is a redirection to the
/// form that means one. `for (( i = 10; i < 40; i += 10 ))` binds a genuine
/// int and needs no disposition (DG, 2026-09-17). The word-list header is for
/// words; the arithmetic header is for numbers.
///
/// DD#134: a collection header binds each element as `v=${a[K]}` would, so
/// an undeclared binder takes the element type. Iterating an `int array` or
/// `int map` binds ints and `(( sum += v ))` needs no disposition. Inside a
/// function a slot's element type is its one inferred signature's (DD#100).
fn check_for_binding_type(f: &For, env: &mut TypeEnv, errors: &mut Vec<TypeError>) {
    let collection = iterated_collection(f);
    if !env.bound.contains(&f.variable) {
        let binds = collection.map_or(VarType::String, |(_, name)| env.var_type(name));
        env.declare(&f.variable, binds);
        return;
    }
    let ltype = env.var_type(&f.variable);
    let error = match collection {
        Some((word, name)) => element_binding_error(f, word, name, ltype, env),
        None => word_binding_error(f, ltype, env),
    };
    errors.extend(error);
}

/// The header word and collection name of `for v in @a` / `for v in @{a:!}`.
/// Every other header binds strings: a word list, `$(keys …)` and `argv` bind
/// words, and the implicit `args` array holds strings, so `@args` does too.
/// SB5034, SB5026 and SB5027 have already refused a dispositioned, quoted or
/// mixed splat, so a collection header is always this one word.
fn iterated_collection(f: &For) -> Option<(&Expr, &str)> {
    let [word] = f.words.as_slice() else {
        return None;
    };
    let ExprKind::ParameterExpansion(pe) = &word.kind else {
        return None;
    };
    (pe.operator.as_deref() == Some("arrvals")).then_some((word, pe.name.as_str()))
}

/// DD#134: an existing binder must already have the element type, as
/// `v=${a[K]}` requires. A header has no spelling for a conversion, so the
/// repair is a fresh binder converted in the body.
fn element_binding_error(
    f: &For,
    word: &Expr,
    name: &str,
    ltype: VarType,
    env: &TypeEnv,
) -> Option<TypeError> {
    let rtype = env.var_type(name);
    (rtype != ltype).then(|| TypeError {
        message: format!(
            "cannot bind {} elements of `{name}` to {} loop variable `{var}` — \
             a collection loop binds each element as `{var}=${{{name}[K]}}` \
             does, and a variable does not change type (DD#134); a loop header \
             cannot convert, so iterate with a fresh variable `VAR` and convert \
             it in the body: {}",
            type_name(rtype),
            type_name(ltype),
            element_conversion(ltype, &f.variable),
            var = f.variable,
        ),
        span: word.span,
    })
}

/// The in-body conversion into the existing binder `var`; `VAR` stands for the
/// fresh binder, which the author names.
fn element_conversion(to: VarType, var: &str) -> String {
    match to {
        VarType::String => format!("`{var}=\"$VAR\"`"),
        VarType::Int => format!("`{var}=$(( ${{VAR:-0}} ))` or `{var}=$(( ${{VAR:?msg}} ))`"),
    }
}

fn word_binding_error(f: &For, ltype: VarType, env: &TypeEnv) -> Option<TypeError> {
    let (word, rtype) = first_binding_mismatch(&f.words, ltype, env)?;
    let mut message = format!(
        "cannot bind {} value to {} loop variable `{}` — a `for` header \
         binds its variable like an assignment, and a variable does not \
         change type (DD#86){}",
        type_name(rtype),
        type_name(ltype),
        f.variable,
        conversion_hint(rtype, ltype),
    );
    note_expr_param(&mut message, word, env);
    Some(TypeError {
        message,
        // The offending word, not the whole header: with several words only
        // one may be wrong.
        span: word.span,
    })
}

/// The first header word whose type the loop variable cannot take, with that
/// type. An `int` variable accepts a numeric literal, exactly as an
/// assignment does.
fn first_binding_mismatch<'a>(
    words: &'a [Expr],
    ltype: VarType,
    env: &TypeEnv,
) -> Option<(&'a Expr, VarType)> {
    words.iter().find_map(|w| {
        let rtype = expr_type(w, env);
        let takes = ltype == rtype || (ltype == VarType::Int && is_numeric_literal(w));
        (!takes).then_some((w, rtype))
    })
}

/// Bare assignment: a new variable gets the RHS type on first use. An
/// already-typed variable must match — except (DD#30 refinement) an already-int
/// LHS accepts a bare numeric literal (`int x=0; x=5` aligns with `int x=5`;
/// `int array a=(…); a[i]=99` matches int-init), mirroring the
/// declaration-init `is_numeric_literal` exception. The variable keeps its
/// declared int type (no re-declare).
fn check_assign_type_match(
    a: &Assignment,
    span: Span,
    env: &mut TypeEnv,
    errors: &mut Vec<TypeError>,
) {
    if a.index.is_none() && env.is_collection(&a.name) {
        let var_type = env.var_type(&a.name);
        let collection_type = CollectionType {
            is_map: env.assoc_arrays.contains(&a.name),
            element: var_type,
        };
        check_collection_value(&a.value, &a.name, collection_type, span, env, errors);
        env.declare(&a.name, var_type);
        return;
    }
    let var_type = if !env.bound.contains(&a.name) {
        let rtype = expr_type(&a.value, env);
        env.declare(&a.name, rtype);
        rtype
    } else {
        let ltype = env.var_type(&a.name);
        check_type_match(ltype, &a.value, &a.name, span, env, errors);
        ltype
    };
    record_scalar_assignment(&a.value, &a.name, var_type, env);
}

fn record_scalar_assignment(value: &Expr, name: &str, var_type: VarType, env: &mut TypeEnv) {
    let Some(node) = value.source.id else {
        return;
    };
    let target = (!env.is_slot(name)).then_some(var_type);
    let integer_literal = if target == Some(VarType::Int) {
        numeric_literal_value(value)
    } else {
        None
    };
    env.types.assignment_values.insert(
        node,
        AssignmentValue::Scalar {
            target,
            integer_literal,
        },
    );
}

/// The single place a scalar string↔int mismatch is diagnosed.
///
/// Declarations (`str s = $n`) and assignments (`s=$v`) both land here. They
/// used to reach the same sentence through two independent `format!`s — one
/// parameterised over `type_name()`, one spelling each direction out in full —
/// so grepping the finished message found only one copy, and the declaration
/// side was reached by no spec at all. `VarType` has two variants, so the
/// specialised pair was never more than this. See journal 397.
fn check_type_match(
    ltype: VarType,
    value: &Expr,
    name: &str,
    span: Span,
    env: &TypeEnv,
    errors: &mut Vec<TypeError>,
) {
    let rtype = expr_type(value, env);
    // A bare numeral is not an int *value*: `str s = 5` declares a string.
    if ltype == rtype || (ltype == VarType::Int && is_numeric_literal(value)) {
        return;
    }
    let mut message = type_mismatch(ltype, rtype, name);
    note_expr_param(&mut message, value, env);
    errors.push(TypeError { message, span });
}

fn type_mismatch(ltype: VarType, rtype: VarType, name: &str) -> String {
    format!(
        "cannot assign {} value to {} variable `{}`{}",
        type_name(rtype),
        type_name(ltype),
        name,
        conversion_hint(rtype, ltype),
    )
}

fn check_declaration(d: &Declaration, span: Span, env: &mut TypeEnv, errors: &mut Vec<TypeError>) {
    let collection_type = declared_collection_kind(d).map(|is_map| CollectionType {
        is_map,
        element: d.var_type,
    });
    env.note_declared_str(d);
    for a in &d.assignments {
        check_one_decl_assignment(d, a, collection_type, span, env, errors);
        env.declare(&a.name, d.var_type);
    }
    if collection_type.is_some() {
        track_collection_names(d, env);
    }
}

fn is_collection_decl(d: &Declaration) -> bool {
    d.flags.iter().any(|f| f == "-a" || f == "-A")
}

/// Declarations and reassignments share collection and scalar value checks.
fn check_one_decl_assignment(
    d: &Declaration,
    a: &crate::ir::DeclAssignment,
    collection_type: Option<CollectionType>,
    span: Span,
    env: &mut TypeEnv,
    errors: &mut Vec<TypeError>,
) {
    // A bare declaration has no initializer, so there is nothing to type.
    let Some(value) = &a.value else {
        return;
    };
    if let Some(collection_type) = collection_type {
        check_collection_value(value, &a.name, collection_type, span, env, errors);
    } else {
        check_type_match(d.var_type, value, &a.name, span, env, errors);
        record_scalar_assignment(value, &a.name, d.var_type, env);
    }
}

/// Register a collection declaration's names (and their assoc-ness) in the env.
fn track_collection_names(d: &Declaration, env: &mut TypeEnv) {
    let is_assoc = d.flags.iter().any(|f| f == "-A");
    for a in &d.assignments {
        env.collections.insert(a.name.clone());
        if is_assoc {
            env.assoc_arrays.insert(a.name.clone());
        }
    }
}

fn check_collection_value(
    value: &Expr,
    name: &str,
    collection_type: CollectionType,
    span: Span,
    env: &mut TypeEnv,
    errors: &mut Vec<TypeError>,
) {
    let from_array = crate::validate::any_splat_source(value);
    if let Some(node) = value.source.id {
        env.types.assignment_values.insert(
            node,
            AssignmentValue::Collection {
                target: (!env.is_slot(name)).then_some(collection_type),
                from_array: from_array.map(str::to_string),
            },
        );
    }
    let Some(source) = from_array else {
        check_collection_elements(value, name, collection_type.element, span, env, errors);
        return;
    };
    // An array never takes a bare splat: `check_assignment_shape` reports it
    // as SB5061, which this conversion's own wording would only obscure.
    if collection_type.is_map || env.is_slot(name) {
        check_map_conversion_types(source, name, collection_type.element, span, env, errors);
    }
}

/// Check each element of a `( … )` or `([k]=v …)` literal against the
/// collection's element type. Any other value has no elements to check.
fn check_collection_elements(
    value: &Expr,
    name: &str,
    element: VarType,
    span: Span,
    env: &mut TypeEnv,
    errors: &mut Vec<TypeError>,
) {
    let elems: Vec<&Expr> = match &value.kind {
        ExprKind::Array(es) if element == VarType::Int => {
            return check_int_list_elements(es, name, span, env, errors);
        }
        ExprKind::Array(es) => es.iter().collect(),
        ExprKind::AssocArray(pairs) => pairs.iter().map(|(_, v)| v).collect(),
        _ => return,
    };
    for e in elems {
        check_collection_element(e, name, element, span, env, errors);
    }
}

/// An int list literal (DD#76): an int collection's splat contributes its
/// cells, which are already ints; every other element is one int value.
fn check_int_list_elements(
    elems: &[Expr],
    name: &str,
    span: Span,
    env: &mut TypeEnv,
    errors: &mut Vec<TypeError>,
) {
    for e in elems {
        match int_collection_splat(e, env) {
            Some(pe) => check_int_splat_element(e, pe, name, env, errors),
            None => check_collection_element(e, name, VarType::Int, span, env, errors),
        }
    }
}

/// `@s`, `@{s:-D}`, `@{s:?M}`, `@{s:~}` or `@{s:!…}` over an int array or
/// map: a splat that copies the cells as they are. A per-element operator
/// (`@{s^^}`) yields text, so it is not one.
fn int_collection_splat<'a>(value: &'a Expr, env: &TypeEnv) -> Option<&'a ParameterExpansion> {
    let ExprKind::ParameterExpansion(pe) = &value.kind else {
        return None;
    };
    let copies = matches!(
        pe.operator.as_deref(),
        Some("arrvals" | "arrvals_default" | "arrvals_abort")
    );
    let int_source = env.is_collection(&pe.name) && env.var_type(&pe.name) == VarType::Int;
    (copies && int_source).then_some(pe)
}

/// An int splat's `:-` default is the one element it contributes when its
/// source is empty, so in an int collection it must be an integer literal,
/// as an int scalar's default must be. Its checked value is retained.
fn check_int_splat_element(
    value: &Expr,
    pe: &ParameterExpansion,
    name: &str,
    env: &mut TypeEnv,
    errors: &mut Vec<TypeError>,
) {
    record_scalar_assignment(value, name, VarType::Int, env);
    if pe.operator.as_deref() != Some("arrvals_default") || pe.operand.is_none() {
        return;
    }
    let mut checks = DefaultChecks::default();
    if check_default_literal(pe.operand.as_deref(), &mut checks) {
        env.types.checked_defaults.extend(checks.literals);
        return;
    }
    errors.push(int_splat_default_error(pe, name, value.span));
}

/// SB4030 for a non-integer int-splat default, spelled as written (`:-` or
/// `:!-`).
fn int_splat_default_error(pe: &ParameterExpansion, name: &str, span: Span) -> TypeError {
    let src = &pe.name;
    let bang = if pe.taint_off { "!" } else { "" };
    TypeError {
        message: format!(
            "default for `@{{{src}:{bang}-…}}` in int collection `{name}` must be an \
             integer literal (decimal or `0x`/`0o`/`0b`, e.g. `@{{{src}:{bang}-0}}`) — \
             when `{src}` is empty the default is the one element the splat \
             contributes, so it must itself be an int, not a string or empty default."
        ),
        span,
    }
}

fn check_collection_element(
    value: &Expr,
    name: &str,
    var_type: VarType,
    span: Span,
    env: &mut TypeEnv,
    errors: &mut Vec<TypeError>,
) {
    record_scalar_assignment(value, name, var_type, env);
    if env.is_slot(name) {
        return;
    }
    if var_type == VarType::String {
        check_type_match(var_type, value, name, value.span, env, errors);
    } else if !is_numeric_literal(value) && expr_type(value, env) != VarType::Int {
        let mut message = format!(
            "non-numeric element in int collection `{name}` — an int array/map holds integers"
        );
        note_expr_param(&mut message, value, env);
        errors.push(TypeError { message, span });
    }
}

fn check_map_conversion_types(
    source: &str,
    target: &str,
    var_type: VarType,
    span: Span,
    env: &TypeEnv,
    errors: &mut Vec<TypeError>,
) {
    if var_type != VarType::String {
        errors.push(TypeError {
            message: format!(
                "array-to-map conversion produces strings, not the integers required by `{target}`"
            ),
            span,
        });
    }
    if env.is_slot(source) {
        return;
    }
    if !env.is_collection(source)
        || env.assoc_arrays.contains(source)
        || env.var_type(source) != VarType::String
    {
        errors.push(TypeError {
            message: format!(
                "array-to-map conversion requires a string array source, not `{source}`"
            ),
            span,
        });
    }
}

fn check_command(c: &Command, span: Span, env: &mut TypeEnv, errors: &mut Vec<TypeError>) {
    // DD#60/DD#61: argv/read auto-declare their target collection —
    // register it so a later attest-all / len / element read sees a collection,
    // not a scalar (the front-end analogue of the transform's auto-declare).
    match expr_to_name(&c.name).as_str() {
        "unset" => check_unset_args(c, span, env, errors),
        "attest" => check_attest_form(c, span, env, errors),
        // DD#99: `readline` is the scalar half of the family (SB5057 pins it to
        // exactly one bare target), so its target type wants the opposite check.
        "readline" => check_scalar_fill_target(c, span, env, errors),
        _ => {}
    }
    if collection_fill_target(c).is_some() {
        register_collection_target(c, span, env, errors);
    }

    check_join_operand(c, span, env, errors);
    check_keys_operand(c, span, env, errors);
    check_slice_bounds(c, env, errors);
    check_len_operand(c, span, env, errors);
    check_string_intrinsic_operands(c, Spelling::Command, span, env, errors);
    check_int_sink_operands(c, span, env, errors);
}

/// The same out-array role drives checking and signature inference.
fn collection_fill_target(c: &Command) -> Option<&Expr> {
    match expr_to_name(&c.name).as_str() {
        "argv" if crate::validate::argv_command_is_splat(c) => None,
        "argv" | "read" => c.args.last(),
        "match" | "matchall" if c.args.len() == 3 => c.args.last(),
        "keys" if c.args.len() == 2 => c.args.last(),
        "slice" => c.slice_operands().map(|(_, _, destination)| destination),
        "glob" | "rglob" => c.args.first(),
        _ => None,
    }
}

/// DD#99 `readline NAME` — the mirror of `register_collection_target`.
/// `readline` reads one line into a **scalar**; given a collection it used to
/// compile and silently do nothing, leaving the target at `len=0` and
/// discarding the line. Silent data loss, so it is rejected here.
///
/// An undeclared target stays legal — it becomes a scalar, which is the point.
fn check_scalar_fill_target(
    c: &Command,
    span: Span,
    env: &mut TypeEnv,
    errors: &mut Vec<TypeError>,
) {
    let Some(first) = c.args.first() else {
        return;
    };
    let name = expr_to_name(first);
    if name.is_empty() {
        return;
    }
    if !env.collections.contains(&name) {
        register_readline_target(&name, span, env, errors);
        return;
    }
    let (what, fix) = if env.assoc_arrays.contains(&name) {
        (
            "a map",
            "read an array and convert it: `read a` then `map m = @{a:-EXTRA}`",
        )
    } else {
        (
            "an indexed array",
            "use `read` to split NUL-separated fields into it",
        )
    };
    errors.push(TypeError {
        message: format!(
            "cannot fill the collection `{name}` with `readline` — `readline` \
             reads one line into a scalar and `{name}` is {what}; {fix}"
        ),
        span,
    });
}

fn register_readline_target(
    name: &str,
    span: Span,
    env: &mut TypeEnv,
    errors: &mut Vec<TypeError>,
) {
    if env.var_type(name) == VarType::Int {
        errors.push(TypeError {
            message: format!(
                "cannot fill int variable `{name}` with `readline` — this builtin \
                 produces a string; read a string and convert explicitly"
            ),
            span,
        });
    } else {
        env.declare(name, VarType::String);
    }
}

/// DD#60 `argv [N] ARR`, DD#99 `read [SRC] ARR`, DD#63 `match`/`matchall
/// S P ARR` — each fills, and auto-declares, the array named by its LAST
/// argument.
///
/// DD#86 governs the auto-declare: *"a variable should never change type"*.
/// Binding a collection onto a name already introduced as a scalar is
/// therefore an error, exactly as `int x=5; for x in a b` is. It used to be
/// silent, and the consequences were severe — the transform put a `SashTable*`
/// into the scalar's slot while the type environment still said `str`, so
/// `/bin/echo $x` handed `execve` a pointer to the table and printed a live
/// heap address; the `int` spelling reached codegen and panicked with
/// `expected string var, got int`.
fn register_collection_target(
    c: &Command,
    span: Span,
    env: &mut TypeEnv,
    errors: &mut Vec<TypeError>,
) {
    let Some(last) = collection_fill_target(c) else {
        return;
    };
    let name = expr_to_name(last);
    let Some(element) = collection_fill_element(c, span, env, errors) else {
        return;
    };
    if name.is_empty() || env.is_slot(&name) {
        return;
    }
    if let Some(message) = collection_fill_error(c, &name, element, env) {
        errors.push(TypeError { message, span });
        return;
    }
    env.declare(&name, element);
    env.filled.insert(name.clone());
    env.collections.insert(name);
}

fn collection_fill_element(
    c: &Command,
    span: Span,
    env: &TypeEnv,
    errors: &mut Vec<TypeError>,
) -> Option<VarType> {
    let Some((source, _, _)) = c.slice_operands() else {
        return Some(VarType::String);
    };
    let name = expr_to_name(source);
    if !env.is_collection(&name) || env.assoc_arrays.contains(&name) {
        errors.push(TypeError {
            message: format!("`slice` needs an indexed array source, not `{name}`"),
            span,
        });
        return None;
    }
    Some(env.var_type(&name))
}

fn check_slice_bounds(c: &Command, env: &mut TypeEnv, errors: &mut Vec<TypeError>) {
    let Some((_, bounds, _)) = c.slice_operands() else {
        return;
    };
    for arg in bounds {
        check_slice_bound(arg, env, errors);
    }
}

fn check_slice_bound(arg: &Expr, env: &mut TypeEnv, errors: &mut Vec<TypeError>) {
    match integer_operand(arg, env) {
        Some(IntegerOperand::Literal(n)) if n < 0 => {}
        Some(value) => return record_integer_operand(arg, value, env),
        None => {}
    }
    let mut message = "`slice` start and count must be nonnegative integers; \
                       convert strings explicitly with `$(( ... ))`"
        .to_string();
    note_expr_param(&mut message, arg, env);
    errors.push(TypeError {
        message,
        span: arg.span,
    });
}

fn collection_fill_error(
    c: &Command,
    name: &str,
    element: VarType,
    env: &TypeEnv,
) -> Option<String> {
    if env.types.vars.contains_key(name) && !env.collections.contains(name) {
        return Some(format!(
            "cannot fill the collection `{}` with `{}` — `{}` is already a \
                 {} variable, and a variable does not change type (DD#86); \
                 fill a new name, or declare `array {}` instead",
            name,
            expr_to_name(&c.name),
            name,
            type_name(env.var_type(name)),
            name
        ));
    }
    // A map is in `collections` too, so the guard above waves it through. DD#99
    // settles that it must not be: a bulk fill writes the DD#33 raw-8-byte-i64
    // keys 0, 1, 2 …, and writing those into a string-keyed table yields a key
    // of eight NUL bytes — a DD#87 breach reachable from ordinary safe code.
    if env.assoc_arrays.contains(name) {
        return Some(map_fill_error(c, name, env.var_type(name)));
    }
    match env.types.vars.get(name) {
        Some(&actual) if actual != element => {
            Some(collection_element_error(c, name, actual, element))
        }
        _ => None,
    }
}

/// The repair depends on the map's element type: DD#99's pairwise conversion
/// yields strings, so it cannot build an int map.
fn map_fill_error(c: &Command, name: &str, element: VarType) -> String {
    let command = expr_to_name(&c.name);
    let repair = match element {
        VarType::String => {
            format!("Fill an indexed array and convert it pairwise: `map {name} = @{{a:-EXTRA}}`")
        }
        VarType::Int => format!(
            "An int map is built from `([key]=value)` pairs, or by assigning its \
             cells: `{name}[key]=value`"
        ),
    };
    format!(
        "cannot fill the map `{name}` with `{command}` — a bulk fill writes the \
         indexed keys 0, 1, 2 …, not the string keys a map holds; DD#99: maps \
         are built by assignment, not by `{command}`. {repair}"
    )
}

fn collection_element_error(c: &Command, name: &str, actual: VarType, element: VarType) -> String {
    if element == VarType::String {
        format!(
            "cannot fill int collection `{name}` with `{}` — this builtin \
             produces string elements; fill a string array and convert explicitly",
            expr_to_name(&c.name)
        )
    } else {
        format!(
            "cannot fill {} collection `{name}` with `{}` — this builtin \
             produces {} elements; use a matching array or convert explicitly",
            type_name(actual),
            expr_to_name(&c.name),
            type_name(element),
        )
    }
}

/// DD#61: the attest form must match the attested entity's kind.
/// - scalar `attest v [[…]]` requires a scalar (arrays/maps need attest-all);
/// - one-binder `attest x in a [[…]]` requires an indexed array;
/// - two-binder `attest k v in m [[…]]` requires a map.
fn check_attest_form(c: &Command, span: Span, env: &mut TypeEnv, errors: &mut Vec<TypeError>) {
    let Some((form, pred)) = classify_attest(&c.args) else {
        return;
    };
    if let Some(message) = attest_form_error(&form, env) {
        errors.push(TypeError { message, span });
    }
    if let AttestPredicate::ArithConvert { target, .. } = pred {
        check_attest_convert_target(target, span, env, errors);
    }
}

fn check_attest_convert_target(
    target: &str,
    span: Span,
    env: &mut TypeEnv,
    errors: &mut Vec<TypeError>,
) {
    if env.is_collection(target) {
        errors.push(TypeError {
            message: format!(
                "attest conversion target `{target}` must be an int scalar, not a collection"
            ),
            span,
        });
        return;
    }
    if !env.bound.contains(target) {
        env.declare(target, VarType::Int);
        return;
    }
    let ltype = env.var_type(target);
    if ltype != VarType::Int {
        let message = type_mismatch(ltype, VarType::Int, target);
        errors.push(TypeError { message, span });
    }
}

/// Returns the form/kind-mismatch error message for a attest, or `None`
/// when the form matches the entity's declared kind.
fn attest_form_error(form: &AttestForm, env: &TypeEnv) -> Option<String> {
    match form {
        AttestForm::Scalar { var } => attest_scalar_form_error(var, env),
        AttestForm::Indexed { binder, array } => attest_indexed_form_error(binder, array, env),
        AttestForm::Map { key, val, map } => attest_map_form_error(key, val, map, env),
    }
}

/// DD#61: a scalar `attest NAME` whose NAME is a collection.
///
/// DD#116: the map/array split is a *loud-vs-silent* backstop. Without it a
/// scalar attest on a map would advise `attest x in m`, the array binder form,
/// which is itself an error — so the user follows the advice and gets a second
/// diagnostic. The arm is cold because `type_check` sees few map attests, not
/// because it cannot run.
fn attest_scalar_form_error(var: &str, env: &TypeEnv) -> Option<String> {
    if !env.collections.contains(var) {
        return None;
    }
    let (kind, binders) = if env.assoc_arrays.contains(var) {
        ("map", "k v")
    } else {
        ("array", "x")
    };
    Some(format!(
        "scalar attest on {kind} '{var}' — use attest-all: `attest {binders} in {var} [[ … ]]`"
    ))
}

/// DD#61: the attested name is introduced nowhere at all.
///
/// "Absent from `collections`" and "is a scalar" are not the same question.
/// Answering the first with the second told the user `'zz' is a scalar`
/// about a name that was never declared, and then advised the scalar form —
/// which fails too. `check_len_operand` draws the same distinction for the
/// same reason; the wording matches SB5039's.
///
/// Unlike `len`, this cannot simply stay silent and defer: nothing else
/// rejects an attest-all over an undeclared name, so the program would
/// compile and iterate a collection that does not exist.
fn attest_unknown_name_error(name: &str, env: &TypeEnv) -> Option<String> {
    if env.types.vars.contains_key(name) || env.collections.contains(name) {
        return None;
    }
    Some(format!(
        "`attest … in {name}` — `{name}` is introduced nowhere (not a variable, \
         array, or map); declare it, or fix the typo"
    ))
}

fn attest_indexed_form_error(binder: &str, array: &str, env: &TypeEnv) -> Option<String> {
    if let Some(unknown) = attest_unknown_name_error(array, env) {
        Some(unknown)
    } else if !env.collections.contains(array) {
        Some(format!(
            "`attest {binder} in {array}` requires an array or map — '{array}' is a scalar; \
             use scalar attest `attest {array} [[ … ]]`"
        ))
    } else if env.assoc_arrays.contains(array) {
        Some(format!(
            "'{array}' is a map — attest-all needs two binders: `attest {binder} v in {array} [[ … ]]`"
        ))
    } else {
        None
    }
}

fn attest_map_form_error(key: &str, val: &str, map: &str, env: &TypeEnv) -> Option<String> {
    if env.assoc_arrays.contains(map) {
        return None;
    }
    if let Some(unknown) = attest_unknown_name_error(map, env) {
        return Some(unknown);
    }
    let what = if env.collections.contains(map) {
        "an indexed array — use one binder"
    } else {
        "a scalar — use scalar attest"
    };
    Some(format!(
        "`attest {key} {val} in {map}` requires a map — '{map}' is {what}: \
         `attest {key} in {map} [[ … ]]`"
    ))
}

/// DD#30: both whole and subscripted targets must name collections.
fn check_unset_args(c: &Command, span: Span, env: &TypeEnv, errors: &mut Vec<TypeError>) {
    for target in crate::ir::unset_targets(c).expect("SB5063 requires static unset targets") {
        check_unset_target(target.name, span, env, errors);
        if let Some(index) = target.index {
            check_subscript_key_kind(target.name, index, index.span, env, errors);
        }
    }
}

fn check_unset_target(name: &str, span: Span, env: &TypeEnv, errors: &mut Vec<TypeError>) {
    if env.is_collection(name) || env.is_slot(name) {
        return;
    }
    let message = match unset_owner(name, env) {
        Some(owner) => format!(
            "`unset {name}` — `{name}` is {owner}, not a variable; `unset` removes \
             an array or map, or one of its elements (DD#30)"
        ),
        None => format!("unset on scalar '{name}' is not allowed — use {name}=\"\" to clear"),
    };
    errors.push(TypeError { message, span });
}

/// DD#58 / DD#125: a function's name, or the compiler's, has no variable to
/// clear — and the scalar advice would send the author to a binding the
/// naming guard rejects (SB4019 / SB5092).
fn unset_owner(name: &str, env: &TypeEnv) -> Option<&'static str> {
    if env.funcs.contains_key(name) {
        Some("a function")
    } else if crate::resolve::is_reserved_name(name) {
        Some("the compiler's name (DD#125)")
    } else {
        None
    }
}

fn check_for(f: &For, source: NodeSource, env: &mut TypeEnv, errors: &mut Vec<TypeError>) {
    check_for_binding_type(f, env, errors);
    record_for_binding(f, source, env);
    for s in &f.body {
        check_stmt(s, env, errors);
    }
}

fn record_for_binding(f: &For, source: NodeSource, env: &mut TypeEnv) {
    let binding_type = env.var_type(&f.variable);
    if let Some(id) = source.id {
        env.types.for_bindings.insert(id, binding_type);
    }
    if binding_type != VarType::Int {
        return;
    }
    for word in &f.words {
        let Some(value) = integer_operand(word, env) else {
            continue;
        };
        record_integer_operand(word, value, env);
    }
}

/// DD#75 §5: inside a function body the implicit `args` array is a live
/// collection (so `len`/`join args`, `@args`, `${args[i]}` type-check as an
/// indexed array). Register it for the body, then restore — a nested/sibling
/// scope or top level must not see it (top-level `args` is a separate reject).
fn check_function(f: &Function, env: &mut TypeEnv, errors: &mut Vec<TypeError>) {
    enter_function_slots(&f.name, env);
    for s in &f.body {
        check_stmt(s, env, errors);
    }
    for j in 0..MAX_COLLECTION_SLOTS {
        let name = collection_slot_name(j);
        env.types.vars.remove(&name);
        env.bound.remove(&name);
        env.assoc_arrays.remove(&name);
        env.known_slots.remove(&name);
    }
    // SB5071 permits definitions only at top level: no enclosing slot scope.
    env.collections.remove("args");
}

/// Every checker binds the same full signature, including the element types.
fn enter_function_slots(fname: &str, env: &mut TypeEnv) {
    env.collections.insert("args".to_string());
    let slots = env
        .types
        .slot_signatures
        .get(fname)
        .map_or([None; MAX_COLLECTION_SLOTS], |s| s.slots);
    for (j, kind) in slots.into_iter().enumerate() {
        let name = collection_slot_name(j);
        env.types.vars.remove(&name);
        env.bound.remove(&name);
        env.assoc_arrays.remove(&name);
        env.known_slots.remove(&name);
        if let Some(kind) = kind {
            bind_function_slot(name, kind, env);
        }
    }
}

fn bind_function_slot(name: String, kind: CollectionType, env: &mut TypeEnv) {
    env.declare(&name, kind.element);
    if kind.is_map {
        env.assoc_arrays.insert(name.clone());
    }
    env.known_slots.insert(name);
}

fn check_if(if_stmt: &If, env: &mut TypeEnv, errors: &mut Vec<TypeError>) {
    for s in &if_stmt.condition {
        check_stmt(s, env, errors);
    }
    for s in &if_stmt.then_body {
        check_stmt(s, env, errors);
    }
    for elif in &if_stmt.elif_clauses {
        for s in &elif.condition {
            check_stmt(s, env, errors);
        }
        for s in &elif.body {
            check_stmt(s, env, errors);
        }
    }
    if let Some(else_body) = &if_stmt.else_body {
        for s in else_body {
            check_stmt(s, env, errors);
        }
    }
}

/// DD#74 enumerates the boolean contexts: `if f`, `elif`, `while f`,
/// `until f`, `! f`, and `f` as an operand of `&&`/`||`, each beneath its
/// redirect (`Statement::for_each_introduced_predicate_call`, which SB4037
/// shares). A predicate is a function whose *status* something branches on;
/// an `-> int` function's `return N` is a **value**, and a nonzero value is a
/// **false** status — so `while f` never loops and `if ! f` takes the true
/// branch, the opposite of what the integer suggests.
///
/// This used to run from a single caller (`check_if`, direct condition only),
/// so five of the six contexts accepted an int function silently.
///
/// Collect-then-emit, because a statement inside a condition is reached both
/// as a condition operand and again by the descent, and both visits are
/// correct — they would simply report it twice.
fn check_int_fn_predicates(program: &Program, env: &TypeEnv, errors: &mut Vec<TypeError>) {
    let mut found: Vec<(Span, String)> = Vec::new();
    for body in program.bodies() {
        walk_stmt_tree(body, &mut |stmt| {
            stmt.for_each_introduced_predicate_call(&mut |call, c| {
                record_int_fn_predicate(c, call.span, env, &mut found)
            })
        });
    }
    for (span, name) in found {
        errors.push(TypeError {
            message: format!(
                "int function `{}` used in boolean context — \
                 int functions return values, not success/failure",
                name,
            ),
            span,
        });
    }
}

fn record_int_fn_predicate(
    c: &Command,
    span: Span,
    env: &TypeEnv,
    found: &mut Vec<(Span, String)>,
) {
    let name = expr_to_name(&c.name);
    if env.func_type(&name) != VarType::Int {
        return;
    }
    if already_recorded(found, span, &name) {
        return;
    }
    found.push((span, name));
}

fn already_recorded(found: &[(Span, String)], span: Span, name: &str) -> bool {
    found
        .iter()
        .any(|(s, n)| s.line == span.line && s.col == span.col && n == name)
}

/// DD#139 F3: an `-> int` function cannot run as `$(exec f)`. The isolated
/// child exits with its function's status, which the parent checks like an
/// external's, and an integer function's `return N` is a value, not a status
/// (the reason SB4030 refuses one as a pipeline stage). Its stdout is still
/// reachable through a void wrapper that discards the value.
///
/// A capture belongs to the own expressions of exactly one statement
/// ([`walk_expr_tree`] does not enter a producer), so each site is reported
/// once.
fn check_isolated_int_captures(stmt: &Statement, env: &TypeEnv, errors: &mut Vec<TypeError>) {
    walk_own_exprs(stmt, &mut |e| {
        let ExprKind::CommandSubstitution(capture) = &e.kind else {
            return;
        };
        let Some(call) = capture.producer().isolated_call() else {
            return;
        };
        let name = expr_to_name(&call.name);
        if env.func_type(&name) == VarType::Int {
            errors.push(TypeError {
                message: format!(
                    "int function `{name}` cannot run isolated in `$(exec {name})` — \
                     integer values are not process statuses; capture its output \
                     through a void wrapper, `fn out {{ - {name} }}`, then `$(exec out)`"
                ),
                span: e.span,
            });
        }
    });
}

fn is_numeric_literal(expr: &Expr) -> bool {
    numeric_literal_value(expr).is_some()
}

fn numeric_literal_value(expr: &Expr) -> Option<i64> {
    let ExprKind::Literal(s) = &expr.kind else {
        return None;
    };
    if s.starts_with('+') {
        None
    } else {
        s.parse().ok()
    }
}

fn type_name(t: VarType) -> &'static str {
    match t {
        VarType::Int => "int",
        VarType::String => "string",
    }
}

/// The hint appended to a type-mismatch error.
///
/// `VAR` is a placeholder, not a variable name: the right-hand side here is an
/// arbitrary expression, and this function is not given its spelling.
///
/// The string→int direction must name a **disposition**. Plain `$(($x))` is
/// not a conversion — it is SB4030 in its own right ("a string→int conversion
/// must carry a disposition"), so recommending it sent the user from one
/// SB4030 to another.
fn conversion_hint(from: VarType, to: VarType) -> String {
    match (from, to) {
        (VarType::Int, VarType::String) => {
            " — quote it to convert int to string: `\"$VAR\"`".to_string()
        }
        (VarType::String, VarType::Int) => " — a string→int conversion goes through \
             arithmetic and must carry a disposition: `$(( ${VAR:-0} ))` (0 if it \
             isn't an integer) or `$(( ${VAR:?msg} ))` (abort if it isn't)"
            .to_string(),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::ParameterExpansion;

    #[test]
    #[should_panic(expected = "checked binding cannot change type")]
    fn bound_type_cannot_change() {
        let mut env = TypeEnv::new();
        env.declare("n", VarType::Int);
        env.declare("n", VarType::String);
    }

    #[test]
    fn unknown_collection_bindings_do_not_invent_a_slot_type() {
        let source = NodeSource {
            id: None,
            origin: SourceOrigin::Generated,
        };
        let call = CollectionCall {
            caller: "uncalled".to_string(),
            callee: "forwarded".to_string(),
            source,
            definition: source,
            args: [("unknown", None), ("A", Some(SlotBinding::Forwarded(0)))]
                .into_iter()
                .enumerate()
                .map(|(position, (name, binding))| CollectionArgument {
                    name: name.to_string(),
                    source,
                    position,
                    binding,
                })
                .collect(),
            span: Span::new(1, 1),
            report: true,
        };
        let signatures = propagate_collection_signatures(std::slice::from_ref(&call));
        let signature = &signatures["forwarded"];
        assert_eq!(signature.arity, 2);
        assert!(signature.slots.iter().all(Option::is_none));
        let mut errors = Vec::new();
        check_collection_call(&call, &signatures, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
    }

    #[test]
    fn call_occurrences_preserve_signature_diagnostic_deduplication() {
        let (program, diagnostics) = crate::capture::parse_converted(
            "fn size -> int { return $(len A) }\n\
             array items=(one)\n\
             int count=$(size =items)\n\
             echo $count $(( (size) + (size) ))",
        )
        .unwrap();
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let mut errors = Vec::new();
        let (_, calls) = infer_collection_signatures(&program, &mut errors);
        assert_eq!(calls.len(), 3);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0]
            .message
            .contains("both 1 and 0 collection arguments"));
        let sites: HashSet<_> = calls.iter().map(|call| call.source.id.unwrap()).collect();
        assert_eq!(sites.len(), 3);
    }

    #[test]
    fn compound_values_are_not_simple_names() {
        let value = Expr::new(
            ExprKind::Arithmetic(Box::new(ArithExpr::generated(ArithExprKind::Literal(1)))),
            Span::new(1, 1),
        );
        assert_eq!(expr_to_name(&value), "");
    }

    #[test]
    fn only_literal_nodes_are_arithmetic_defaults() {
        let quoted = Expr::new(ExprKind::SingleQuoted("7".to_string()), Span::new(1, 1));
        assert!(!check_default_literal(
            Some(&quoted),
            &mut DefaultChecks::default()
        ));
    }

    #[test]
    fn parser_shadowed_substring_operands_are_left_to_the_parser() {
        for operand in [
            None,
            Some(Box::new(Expr::new(
                ExprKind::SimpleExpansion("offset".to_string()),
                Span::new(1, 1),
            ))),
        ] {
            let stmt = Statement::new(
                StmtKind::Command(Command {
                    source_name: None,
                    best_effort: false,
                    name: Expr::literal("echo", Span::new(1, 1)),
                    args: vec![Expr::param(
                        "s",
                        Some("substring"),
                        operand,
                        Span::new(1, 1),
                    )],
                }),
                Span::new(1, 1),
            );
            let mut errors = Vec::new();
            check_substring_operand(&stmt, &mut errors);
            assert!(errors.is_empty(), "{errors:?}");
        }
    }

    #[test]
    fn redirect_constant_proof_requires_a_nonempty_constant_part() {
        let span = Span::new(1, 1);
        let variable = Expr::new(ExprKind::SimpleExpansion("fallback".to_string()), span);
        let quoted = Expr::new(
            ExprKind::DoubleQuoted(vec![variable.clone(), Expr::literal("file", span)]),
            span,
        );
        let concatenation = Expr::new(ExprKind::Concat(vec![quoted]), span);
        assert!(operand_is_nonempty_const(&concatenation));
        assert!(!operand_is_nonempty_const(&variable));
    }

    #[test]
    fn internal_operator_names_are_quoted_not_invented_as_source() {
        assert_eq!(operator_noun("internal_operator"), "`internal_operator`");
    }

    #[test]
    fn equal_types_need_no_conversion_hint() {
        for ty in [VarType::String, VarType::Int] {
            assert_eq!(conversion_hint(ty, ty), "");
        }
    }

    #[test]
    fn unreconstructible_sexpr_operands_do_not_invent_a_command() {
        let mut errors = Vec::new();
        let operand = ArithExpr::generated(ArithExprKind::BinOp {
            left: Box::new(ArithExpr::generated(ArithExprKind::Literal(1))),
            op: IrArithOp::Add,
            right: Box::new(ArithExpr::generated(ArithExprKind::Literal(2))),
        });
        check_sexpr_intrinsic_operands(
            "len",
            &[operand],
            Span::new(1, 1),
            &TypeEnv::new(),
            &mut errors,
        );
        assert!(errors.is_empty(), "{errors:?}");
    }

    /// DD#119's redirect-target proof has no `:~` case to explain, because an
    /// elide in a non-variadic position never survives `validate` (SB5046).
    /// Eight spellings were probed — braced, brace-less, quoted, cell-subject,
    /// `>`, `>>`, `<`, `2>`, `exec >` — and every one is rejected a pass
    /// earlier. The arm is therefore a should-never-run ICE, and only a direct
    /// call can reach it. Confirms it halts instead of returning a message a
    /// user would have to be given a way to see.
    #[test]
    fn elide_redirect_target_is_loud_ice() {
        let pe = ParameterExpansion {
            name: "p".to_string(),
            operator: Some(":~".to_string()),
            operand: None,
            index: None,
            taint_off: false,
        };
        let env = TypeEnv::new();
        let caught = std::panic::catch_unwind(|| disposition_proof(&pe, &env, false));
        assert!(
            caught.is_err(),
            "`:~` reaching DD#119's proof means SB5046 stopped rejecting the \
             elide — a compiler bug, which must be loud"
        );
    }
}
