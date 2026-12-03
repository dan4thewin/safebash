mod checked;
mod emit;
mod tree;
mod wire;

pub fn check_ir(bytes: &[u8]) -> Result<(), String> {
    translate(bytes).map(|_| ())
}

pub fn translate(bytes: &[u8]) -> Result<String, String> {
    let document = wire::decode(bytes).map_err(classify)?;
    let checked = checked::Checked::new(&document).map_err(classify)?;
    emit::Emitter::new(checked).render().map_err(classify)
}

fn classify(error: String) -> String {
    if error.starts_with("unsupported:") {
        error
    } else {
        format!("invalid IR: {error}")
    }
}
