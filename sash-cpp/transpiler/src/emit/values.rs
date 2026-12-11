use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Evaluation {
    // Already evaluated and independent of later source writes.
    Retained,
    // May read mutable storage, but has no source-observable effect of its own.
    Read,
    // Evaluation order matters for effects or checked failures.
    Ordered,
}

#[derive(Clone)]
pub(super) struct Value {
    code: String,
    evaluation: Evaluation,
}

impl Value {
    pub(super) fn retained(code: String) -> Self {
        Self {
            code,
            evaluation: Evaluation::Retained,
        }
    }

    pub(super) fn read(code: String) -> Self {
        Self {
            code,
            evaluation: Evaluation::Read,
        }
    }

    pub(super) fn ordered(code: String) -> Self {
        Self {
            code,
            evaluation: Evaluation::Ordered,
        }
    }

    pub(super) fn into_code(self) -> String {
        self.code
    }

    pub(super) fn into_text(mut self, scalar: Scalar) -> Self {
        self.code = text(&self.code, scalar);
        if scalar == Scalar::Int && self.evaluation == Evaluation::Retained {
            self.evaluation = Evaluation::Read;
        }
        self
    }

    pub(super) fn composed(code: String, operands: &[Self]) -> Self {
        if operands
            .iter()
            .any(|value| value.evaluation == Evaluation::Ordered)
        {
            Self::ordered(code)
        } else {
            Self::read(code)
        }
    }
}

impl std::fmt::Display for Value {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.code.fmt(formatter)
    }
}

impl std::ops::Deref for Value {
    type Target = str;

    fn deref(&self) -> &Self::Target {
        &self.code
    }
}

impl Emitter<'_> {
    pub(super) fn discard_arithmetic(&mut self, value: Value) {
        if value.evaluation == Evaluation::Ordered {
            self.line(&format!("(void)({value});"));
        }
    }

    pub(super) fn retain(&mut self, value: &mut Value, purpose: &str) {
        if value.evaluation != Evaluation::Retained {
            let name = self.names.generated(purpose);
            self.line(&format!("const auto {name} = {value};"));
            *value = Value::retained(name);
        }
    }

    pub(super) fn next_value<T>(
        &mut self,
        earlier: &mut [Value],
        render: impl FnOnce(&mut Self) -> Result<T, String>,
    ) -> Result<T, String> {
        let start = self.output.len();
        let value = render(self)?;
        if self.output.len() != start {
            let later = self.output.split_off(start);
            for value in earlier {
                self.retain(value, "saved_value");
            }
            self.output.push_str(&later);
        }
        Ok(value)
    }

    pub(super) fn word_values<'a>(
        &mut self,
        words: impl IntoIterator<Item = &'a Expr>,
    ) -> Result<Vec<Value>, String> {
        let mut values = Vec::new();
        for word in words {
            let (value, scalar) = self.next_value(&mut values, |this| this.word(word))?;
            values.push(value.into_text(scalar));
        }
        Ok(values)
    }

    pub(super) fn sequence_operands(&mut self, values: &mut [Value]) {
        // Unlike brace initialization, C++17 calls and + do not order operands.
        if values
            .iter()
            .any(|value| value.evaluation == Evaluation::Ordered)
        {
            if let Some(last) = values
                .iter()
                .rposition(|value| value.evaluation != Evaluation::Retained)
            {
                for value in &mut values[..last] {
                    self.retain(value, "saved_operand");
                }
            }
        }
    }
}
