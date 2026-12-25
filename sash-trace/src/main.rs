use std::ffi::OsString;
use std::io::{Read, Write};
use std::os::fd::AsFd;
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "usage: sash-trace-augment [--print] [--] FILE\n\
\n\
Read checked sash JSON IR (FILE, or - for stdin) and write equivalent sash\n\
source with NB trace notes, for `sash --trace`. --print omits the notes it\n\
would add; notes already in the source are kept.\n";

fn main() -> ExitCode {
    let mut trace = true;
    let mut file = None;
    let mut options = true;
    for arg in std::env::args_os().skip(1) {
        match arg.to_str() {
            Some("--") if options => options = false,
            Some("--print") if options => trace = false,
            Some("--help" | "-h") if options => return write_stdout(USAGE),
            _ if options && arg.as_encoded_bytes().starts_with(b"-") && arg != "-" => {
                let arg = arg.to_string_lossy();
                return usage_error(&format!(
                    "sash-trace-augment: unrecognized option '{arg}'\n"
                ));
            }
            _ if file.is_none() => file = Some(arg),
            _ => return usage_error(""),
        }
    }
    let Some(file) = file else {
        return usage_error("");
    };
    let bytes = match read_input(&file) {
        Ok(bytes) => bytes,
        Err(e) => {
            let file = Path::new(&file).display();
            report(&format!("sash-trace-augment: {file}: {e}\n"));
            return ExitCode::FAILURE;
        }
    };
    match sash_trace_augment::render(&bytes, &sash_trace_augment::Options { trace }) {
        Ok(text) => write_stdout(&text),
        Err(e) => {
            report(&format!("sash-trace-augment: {e}\n"));
            ExitCode::FAILURE
        }
    }
}

/// FILE's bytes; `-` is standard input.
fn read_input(file: &OsString) -> std::io::Result<Vec<u8>> {
    if file != "-" {
        return std::fs::read(file);
    }
    let mut bytes = Vec::new();
    stream(&std::io::stdin())?.read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// A standard stream as a file of its own. `std::io::stdout()` and `stdin()`
/// report EBADF as success, which lost output sent to a read-only descriptor
/// and read a write-only one as empty (journal 737).
fn stream(fd: &impl AsFd) -> std::io::Result<std::fs::File> {
    fd.as_fd().try_clone_to_owned().map(std::fs::File::from)
}

/// Write to standard output as DD#133 has the compiler tools do: a closed
/// pipe exits 1 without a diagnostic, and any other failure is reported and
/// exits 1. `print!` panicked on both.
fn write_stdout(text: &str) -> ExitCode {
    match stream(&std::io::stdout()).and_then(|mut out| out.write_all(text.as_bytes())) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => ExitCode::FAILURE,
        Err(e) => {
            report(&format!("sash-trace-augment: standard output: {e}\n"));
            ExitCode::FAILURE
        }
    }
}

/// A refused command line: MESSAGE, then the usage text, and exit 2.
fn usage_error(message: &str) -> ExitCode {
    report(&format!("{message}{USAGE}"));
    ExitCode::from(2)
}

/// Write to standard error. A failed write goes unreported: there is nowhere
/// left to report it, and the caller exits nonzero. `eprint!` panicked.
fn report(text: &str) {
    let _ = std::io::stderr().write_all(text.as_bytes());
}
