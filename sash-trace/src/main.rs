use std::ffi::{OsStr, OsString};
use std::io::{Read, Write};
use std::os::fd::AsFd;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::ExitCode;

/// The command line follows `sash`'s rules (journal 738): help wins and goes
/// to standard output, each option may be given once, every argument is
/// accounted for, and a path is whatever bytes the system accepts.
const USAGE: &str = "\
Usage: sash-trace-augment [OPTION]... FILE

  --print       omit the NB notes it would add; notes already in the
                source are kept
  -h, --help    print this help on stdout and exit 0

Read checked sash JSON IR from FILE, or from standard input when FILE is -,
and write equivalent sash source with NB trace notes, for `sash --trace`.
-- ends the options, and each option may be given once.
";

/// The options. None takes a value.
const OPTIONS: &[&str] = &["--print", "-h", "--help"];

/// Why the command failed: each line is reported as
/// `sash-trace-augment: LINE`, and the usage follows when the command line
/// is malformed. No line is a closed pipe on standard output, which fails
/// quietly (DD#133).
struct Failure {
    lines: Vec<String>,
    usage: bool,
}

impl From<String> for Failure {
    fn from(line: String) -> Self {
        Self {
            lines: vec![line],
            usage: false,
        }
    }
}

fn grammar(line: String) -> Failure {
    Failure {
        lines: vec![line],
        usage: true,
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => {
            for line in &failure.lines {
                report(&format!("sash-trace-augment: {line}\n"));
            }
            if failure.usage {
                report(USAGE);
            }
            ExitCode::FAILURE
        }
    }
}

/// What to augment: FILE, and whether to add notes.
struct Request {
    file: OsString,
    trace: bool,
}

fn run() -> Result<(), Failure> {
    let Some(request) = parse(std::env::args_os().skip(1))? else {
        return write_stdout(USAGE);
    };
    let bytes =
        read_input(&request.file).map_err(|e| format!("{}: {e}", input_label(&request.file)))?;
    let options = sash_trace_augment::Options {
        trace: request.trace,
    };
    let text = sash_trace_augment::render(&bytes, &options).map_err(|e| e.to_string())?;
    write_stdout(&text)
}

/// Read the arguments after the program name; `None` asks for help, which
/// wins over any error.
fn parse(mut args: impl Iterator<Item = OsString>) -> Result<Option<Request>, Failure> {
    let mut options = Vec::new();
    let mut operands = Vec::new();
    let mut unknown = Vec::new();
    while let Some(arg) = args.next() {
        if arg == "--" {
            operands.extend(args.by_ref());
        } else if arg == "-" || !arg.as_bytes().starts_with(b"-") {
            operands.push(arg);
        } else if let Some(&name) = OPTIONS.iter().find(|&&name| arg == name) {
            options.push(name);
        } else {
            unknown.push(arg);
        }
    }
    if options.iter().any(|name| matches!(*name, "-h" | "--help")) {
        return Ok(None);
    }
    if let Some(token) = unknown.first() {
        return Err(unrecognized(token));
    }
    if let Some(name) = repeated(&options) {
        return Err(format!("{name} may only be supplied once").into());
    }
    let file = match &operands[..] {
        [] => return Err(grammar("no input file".into())),
        [file] if file.is_empty() => return Err("the input file name is empty".to_string().into()),
        [file] => file.clone(),
        [_, extra, ..] => return Err(grammar(format!("unexpected operand '{}'", extra.display()))),
    };
    Ok(Some(Request {
        file,
        trace: !options.contains(&"--print"),
    }))
}

fn unrecognized(token: &OsStr) -> Failure {
    let token = token.to_string_lossy();
    let mut failure = grammar(format!("unrecognized option '{token}'"));
    // A value given to a switch: `--print=yes`.
    failure.lines.extend(
        OPTIONS
            .iter()
            .find(|name| {
                token
                    .strip_prefix(**name)
                    .is_some_and(|rest| rest.starts_with('='))
            })
            .map(|name| format!("{name} takes no value")),
    );
    failure
}

/// The earliest second occurrence of an option.
fn repeated(options: &[&'static str]) -> Option<&'static str> {
    options
        .iter()
        .enumerate()
        .find_map(|(i, name)| options[..i].contains(name).then_some(*name))
}

/// FILE as an I/O error names it.
fn input_label(file: &OsStr) -> String {
    if file == "-" {
        "standard input".into()
    } else {
        Path::new(file).display().to_string()
    }
}

/// FILE's bytes; `-` is standard input.
fn read_input(file: &OsStr) -> std::io::Result<Vec<u8>> {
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
fn write_stdout(text: &str) -> Result<(), Failure> {
    match stream(&std::io::stdout()).and_then(|mut out| out.write_all(text.as_bytes())) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => Err(Failure {
            lines: Vec::new(),
            usage: false,
        }),
        Err(e) => Err(format!("standard output: {e}").into()),
    }
}

/// Write to standard error. A failed write goes unreported: there is nowhere
/// left to report it, and the caller exits nonzero. `eprint!` panicked.
fn report(text: &str) {
    let _ = std::io::stderr().write_all(text.as_bytes());
}
