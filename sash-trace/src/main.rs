use std::io::{Read, Write};
use std::process::ExitCode;

const USAGE: &str = "usage: sash-trace-augment [--print] FILE\n\
\n\
Read checked sash JSON IR (FILE, or - for stdin) and write equivalent sash\n\
source with NB trace notes, for `sash --trace`. --print omits the notes it\n\
would add; notes already in the source are kept.\n";

fn main() -> ExitCode {
    let mut trace = true;
    let mut file = None;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--print" => trace = false,
            "--help" | "-h" => {
                print!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            _ if file.is_none() => file = Some(arg),
            _ => {
                eprint!("{USAGE}");
                return ExitCode::from(2);
            }
        }
    }
    let Some(file) = file else {
        eprint!("{USAGE}");
        return ExitCode::from(2);
    };
    let mut bytes = Vec::new();
    let read = if file == "-" {
        std::io::stdin().read_to_end(&mut bytes).map(drop)
    } else {
        std::fs::read(&file).map(|b| bytes = b)
    };
    if let Err(e) = read {
        eprintln!("sash-trace-augment: {file}: {e}");
        return ExitCode::FAILURE;
    }
    match sash_trace_augment::render(&bytes, &sash_trace_augment::Options { trace }) {
        Ok(text) => match std::io::stdout().write_all(text.as_bytes()) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("sash-trace-augment: write: {e}");
                ExitCode::FAILURE
            }
        },
        Err(e) => {
            eprintln!("sash-trace-augment: {e}");
            ExitCode::FAILURE
        }
    }
}
