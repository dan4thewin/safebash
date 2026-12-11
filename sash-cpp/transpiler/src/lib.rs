mod checked;
mod emit;
mod regex;
mod tree;
mod wire;

pub fn check_ir(bytes: &[u8]) -> Result<(), String> {
    translate(bytes).map(|_| ())
}

pub fn translate(bytes: &[u8]) -> Result<String, String> {
    translate_with_validator(bytes, std::ffi::OsStr::new("sash-regex-check"))
}

pub fn translate_with_validator(
    bytes: &[u8],
    validator: &std::ffi::OsStr,
) -> Result<String, String> {
    let document = wire::decode(bytes).map_err(classify)?;
    let checked = checked::Checked::new(&document).map_err(classify)?;
    emit::Emitter::new(checked, validator)
        .and_then(emit::Emitter::render)
        .map_err(classify)
}

fn classify(error: String) -> String {
    if error.starts_with("unsupported:")
        || error.starts_with("invalid target regex")
        || error.starts_with("regex validator")
    {
        error
    } else {
        format!("invalid IR: {error}")
    }
}
