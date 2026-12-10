mod print;
mod wire;

pub use print::Options;

/// Decode checked JSON IR and render equivalent sash source.
pub fn render(bytes: &[u8], options: &Options) -> Result<String, String> {
    let document = wire::decode(bytes)?;
    print::render(&document, options)
}
