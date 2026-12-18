use crate::checked::Checked;
use std::collections::{BTreeMap, BTreeSet};

const GENERATED: &[&str] = &[
    "std",
    "sash",
    "INT64_C",
    "script_main",
    "script_exit_handler",
    "script_error_handler",
    "argc",
    "argv",
    "arguments",
    "source_arguments",
    "slot0",
    "slot1",
    "slot2",
    "slot3",
    "slot4",
    "stage",
    "job",
    "pending",
    "shutdown",
    "last_status",
    "last_child_pid",
    "last_wait_status",
    "program_argc",
    "program_argv",
    "SourceStatus",
    "source_test",
    "SourceTransfer",
    "TransferKind",
    "source_error_handler",
    "source_wait",
    "source_values",
    "source_read",
    "source_require",
    "source_redirect",
    "source_exec_redirect",
    "source_persistent_redirect",
    "source_capture",
    "source_stdout_capture",
    "source_replacement",
    "argument",
    "emit_words",
];

#[derive(Default)]
pub(super) struct Names<'a> {
    pub bindings: BTreeMap<&'a str, String>,
    pub functions: BTreeMap<&'a str, String>,
    generated: BTreeSet<String>,
}

impl<'a> Names<'a> {
    pub fn new(checked: &Checked<'a>) -> Result<Self, String> {
        let mut names = Self::default();
        let mut scopes = BTreeMap::new();
        for &scope in checked.scopes.keys() {
            names.scope(checked, scope, &mut scopes)?;
        }
        names.generated = GENERATED.iter().map(|name| (*name).to_owned()).collect();
        let source_names: Vec<_> = names.source_names().into_iter().cloned().collect();
        names.generated.extend(source_names);
        Ok(names)
    }

    fn scope(
        &mut self,
        checked: &Checked<'a>,
        scope: u64,
        scopes: &mut BTreeMap<u64, BTreeSet<String>>,
    ) -> Result<(), String> {
        if scopes.contains_key(&scope) {
            return Ok(());
        }
        let mut used = if let Some(parent) = checked.scope_parent(scope)? {
            self.scope(checked, parent, scopes)?;
            scopes[&parent].clone()
        } else {
            GENERATED.iter().map(|name| (*name).to_owned()).collect()
        };
        let functions = checked
            .functions
            .keys()
            .filter(|_| scope == checked.global_scope)
            .map(|&name| (true, name, name));
        let bindings = checked
            .bindings
            .values()
            .filter(|binding| binding.owner == scope)
            .map(|binding| (false, binding.id.as_str(), binding.name.as_str()));
        let mut renamed = Vec::new();
        for (function, identity, source) in functions.chain(bindings) {
            let spelling = identifier(source);
            if spelling == source && used.insert(spelling.clone()) {
                self.insert(function, identity, spelling);
            } else {
                renamed.push((function, identity, spelling));
            }
        }
        // Keep authored spellings before assigning escape/collision suffixes.
        for (function, identity, spelling) in renamed {
            self.insert(function, identity, claim(&mut used, &spelling));
        }
        scopes.insert(scope, used);
        Ok(())
    }

    fn insert(&mut self, function: bool, identity: &'a str, spelling: String) {
        if function {
            self.functions.insert(identity, spelling);
        } else {
            self.bindings.insert(identity, spelling);
        }
    }

    pub fn source_names(&self) -> BTreeSet<&String> {
        self.bindings
            .values()
            .chain(self.functions.values())
            .collect()
    }

    pub fn reserve(&mut self, name: &str) -> bool {
        self.generated.insert(name.to_owned())
    }

    pub fn generated(&mut self, base: &str) -> String {
        claim(&mut self.generated, base)
    }
}

fn claim(used: &mut BTreeSet<String>, base: &str) -> String {
    if used.insert(base.to_owned()) {
        return base.to_owned();
    }
    let separator = if base.ends_with('_') { "" } else { "_" };
    for suffix in 2.. {
        let name = format!("{base}{separator}{suffix}");
        if used.insert(name.clone()) {
            return name;
        }
    }
    unreachable!("finite name inventory exhausts collision suffixes")
}

fn identifier(source: &str) -> String {
    let mut name = String::new();
    for byte in source.bytes() {
        if byte.is_ascii_alphanumeric() || (byte == b'_' && !name.ends_with('_')) {
            name.push(char::from(byte));
        } else {
            name.push_str(&format!("x{byte:02x}"));
        }
    }
    if name.is_empty() || name.starts_with(|c: char| c.is_ascii_digit()) {
        name.insert_str(0, "source_");
    } else if name.starts_with('_') && name.as_bytes().get(1).is_some_and(u8::is_ascii_uppercase) {
        name.insert_str(0, "source");
    }
    if keyword(&name) {
        name.push('_');
    }
    name
}

fn keyword(name: &str) -> bool {
    matches!(
        name,
        "alignas"
            | "alignof"
            | "and"
            | "and_eq"
            | "asm"
            | "auto"
            | "bitand"
            | "bitor"
            | "bool"
            | "break"
            | "case"
            | "catch"
            | "char"
            | "char16_t"
            | "char32_t"
            | "class"
            | "compl"
            | "const"
            | "constexpr"
            | "const_cast"
            | "continue"
            | "decltype"
            | "default"
            | "delete"
            | "do"
            | "double"
            | "dynamic_cast"
            | "else"
            | "enum"
            | "explicit"
            | "export"
            | "extern"
            | "false"
            | "float"
            | "for"
            | "friend"
            | "goto"
            | "if"
            | "inline"
            | "int"
            | "long"
            | "mutable"
            | "namespace"
            | "new"
            | "noexcept"
            | "not"
            | "not_eq"
            | "nullptr"
            | "operator"
            | "or"
            | "or_eq"
            | "private"
            | "protected"
            | "public"
            | "register"
            | "reinterpret_cast"
            | "return"
            | "short"
            | "signed"
            | "sizeof"
            | "static"
            | "static_assert"
            | "static_cast"
            | "struct"
            | "switch"
            | "template"
            | "this"
            | "thread_local"
            | "throw"
            | "true"
            | "try"
            | "typedef"
            | "typeid"
            | "typename"
            | "union"
            | "unsigned"
            | "using"
            | "virtual"
            | "void"
            | "volatile"
            | "wchar_t"
            | "while"
            | "xor"
            | "xor_eq"
    )
}
