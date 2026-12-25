//! Non-executing Bash assignment-file loader (DD54).

mod assignments;

use std::collections::HashMap;
use std::env;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::{self, Read, Write};
use std::os::fd::AsFd;
use std::os::unix::ffi::OsStrExt;
use std::process::ExitCode;

/// The command line follows `sash`'s rules (journal 738): help wins and goes
/// to standard output, each option may be given once, every argument is
/// accounted for, and a path is whatever bytes the system accepts.
const HELP: &str = "\
Usage: sash-expand [OPTION]... [FILE]

  -0, --null    preserve values exactly and end each record with NUL
  -h, --help    print this help on stdout and exit 0

Load a restricted Bash assignment file without executing commands.
Read standard input when FILE is omitted or is -. -- ends the options, and
each option may be given once.
Print each assigned name once, in first-assignment order, with its final value.
By default, replace each value LF with a space and end each record with LF.

Supports shell quoting, simple variables, ${VAR:-WORD}, ${VAR:+WORD},
and prefix/suffix stripping (#, ##, %, %%) with * and ? patterns.
Only the subset parsed cleanly by stock tree-sitter-bash is accepted.
Commands, arrays, arithmetic, indirect expansion, tilde expansion and
bracket patterns are not supported. Output is raw KEY=value text, not shell code.
";

/// Each option's two spellings. Neither takes a value.
const OPTIONS: &[(&str, &str)] = &[("-0", "--null"), ("-h", "--help")];

/// Why the command failed: each line is reported as `sash-expand: LINE`, and
/// the help follows when the command line is malformed. No line is a closed
/// pipe on standard output, which fails quietly (DD#133).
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

impl From<&str> for Failure {
    fn from(line: &str) -> Self {
        line.to_string().into()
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
            let mut stderr = io::stderr().lock();
            for line in &failure.lines {
                let _ = writeln!(stderr, "sash-expand: {line}");
            }
            if failure.usage {
                let _ = write!(stderr, "{HELP}");
            }
            ExitCode::FAILURE
        }
    }
}

/// What to load. `None` is standard input.
struct Request {
    path: Option<OsString>,
    null_terminated: bool,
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
        } else if let Some(&option) = OPTIONS
            .iter()
            .find(|(short, long)| arg == *short || arg == *long)
        {
            options.push(option);
        } else {
            unknown.push(arg);
        }
    }
    if options.contains(&("-h", "--help")) {
        return Ok(None);
    }
    if let Some(token) = unknown.first() {
        return Err(unrecognized(token));
    }
    if let Some((short, long)) = repeated(&options) {
        return Err(format!("{short}/{long} may only be supplied once").into());
    }
    let path = match &operands[..] {
        [] => None,
        [path] if path.is_empty() => return Err("the input file name is empty".into()),
        [path] => Some(path.clone()),
        [_, extra, ..] => return Err(grammar(format!("unexpected operand '{}'", extra.display()))),
    };
    Ok(Some(Request {
        path: path.filter(|path| path != "-"),
        null_terminated: options.contains(&("-0", "--null")),
    }))
}

fn unrecognized(token: &OsStr) -> Failure {
    let token = token.to_string_lossy();
    let mut failure = grammar(format!("unrecognized option '{token}'"));
    // A value given to a switch: `--null=on`.
    failure.lines.extend(
        OPTIONS
            .iter()
            .flat_map(|(short, long)| [short, long])
            .find(|name| {
                token
                    .strip_prefix(**name)
                    .is_some_and(|rest| rest.starts_with('='))
            })
            .map(|name| format!("{name} takes no value")),
    );
    failure
}

/// The earliest second occurrence of an option, by either spelling.
fn repeated(options: &[(&'static str, &'static str)]) -> Option<(&'static str, &'static str)> {
    options
        .iter()
        .enumerate()
        .find_map(|(i, option)| options[..i].contains(option).then_some(*option))
}

fn run() -> Result<(), Failure> {
    let Some(request) = parse(env::args_os().skip(1))? else {
        return output(HELP);
    };
    let (label, source) = match &request.path {
        // `io::stdin()` reports EBADF as end of input, which read a
        // write-only descriptor as an empty file (journal 737).
        None => (
            "standard input".to_string(),
            io::stdin()
                .as_fd()
                .try_clone_to_owned()
                .map(fs::File::from)
                .and_then(|mut stdin| {
                    let mut bytes = Vec::new();
                    stdin.read_to_end(&mut bytes).map(|_| bytes)
                }),
        ),
        Some(path) => (path.to_string_lossy().into_owned(), fs::read(path)),
    };
    let source = source.map_err(|error| format!("{label}: {error}"))?;
    // A file name is bytes, but the input must be UTF-8.
    let source =
        String::from_utf8(source).map_err(|_| format!("{label}: the input is not valid UTF-8"))?;
    let mut vars = HashMap::new();
    for (name, value) in env::vars_os() {
        let name = name
            .into_string()
            .map_err(|_| "inherited variable name is not UTF-8")?;
        let value = value
            .into_string()
            .map_err(|_| format!("inherited variable {name} is not UTF-8"))?;
        vars.insert(name, value);
    }
    let rendered = assignments::load(&source, vars, request.null_terminated)
        .map_err(|error| format!("{label}:{error}"))?;
    output(&rendered)
}

fn output(text: &str) -> Result<(), Failure> {
    // Rust's Stdout ignores EBADF even on an inherited read-only descriptor;
    // unbuffered writes report it. A closed stdout cannot reach this: Rust
    // startup reopens it on /dev/null, the discard DD#133 accepts (journals
    // 713.08 and 737).
    let stdout = io::stdout();
    let mut remaining = text.as_bytes();
    while !remaining.is_empty() {
        match rustix::io::write(&stdout, remaining) {
            Ok(0) => return Err("standard output: write returned zero bytes".into()),
            Ok(written) => remaining = &remaining[written..],
            Err(rustix::io::Errno::INTR) => continue,
            Err(rustix::io::Errno::PIPE) => {
                return Err(Failure {
                    lines: Vec::new(),
                    usage: false,
                })
            }
            Err(error) => return Err(format!("standard output: {error}").into()),
        }
    }
    Ok(())
}
