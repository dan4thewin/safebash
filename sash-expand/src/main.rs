//! Non-executing Bash assignment-file loader (DD54).

mod assignments;

use std::collections::HashMap;
use std::env;
use std::fs;
use std::io::{self, Write};
use std::os::fd::AsFd;
use std::process::ExitCode;

const HELP: &str = "\
Usage: sash-expand [-0|--null] [FILE]

Load a restricted Bash assignment file without executing commands.
Read stdin when FILE is omitted or is -. Use -- before a dash-prefixed path.
Print each assigned name once, in first-assignment order, with its final value.
Default: replace each value LF with a space and end each record with LF.
-0, --null: preserve values exactly and end each record with NUL.

Supports shell quoting, simple variables, ${VAR:-WORD}, ${VAR:+WORD},
and prefix/suffix stripping (#, ##, %, %%) with * and ? patterns.
Only the subset parsed cleanly by stock tree-sitter-bash is accepted.
Commands, arrays, arithmetic, indirect expansion, tilde expansion and
bracket patterns are not supported. Output is raw KEY=value text, not shell code.
";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            if !error.is_empty() {
                let _ = writeln!(io::stderr().lock(), "sash-expand: {error}");
            }
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let usage = "usage: sash-expand [-0|--null] [FILE]";
    let mut path = None;
    let mut null_terminated = false;
    let mut help = false;
    let mut options = true;
    for arg in env::args_os().skip(1) {
        match arg.to_str() {
            Some("--") if options => options = false,
            Some("-0" | "--null") if options => null_terminated = true,
            Some("--help") if options => help = true,
            _ => {
                if options && arg.as_encoded_bytes().starts_with(b"-") && arg != "-" {
                    return Err(format!("unknown option; {usage}"));
                }
                if path.replace(arg).is_some() {
                    return Err(usage.into());
                }
            }
        }
    }
    if help {
        if path.is_some() {
            return Err(usage.into());
        }
        return output(HELP);
    }
    let label = path
        .as_ref()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| "<stdin>".into());
    let source = if path.as_ref().is_none_or(|p| p == "-") {
        // `io::stdin()` reports EBADF as end of input, which read a
        // write-only descriptor as an empty file (journal 737).
        io::stdin()
            .as_fd()
            .try_clone_to_owned()
            .map(fs::File::from)
            .and_then(io::read_to_string)
            .map_err(|error| format!("{label}: {error}"))?
    } else {
        fs::read_to_string(path.as_ref().expect("file path"))
            .map_err(|error| format!("{label}: {error}"))?
    };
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
    let rendered = assignments::load(&source, vars, null_terminated)
        .map_err(|error| format!("{label}:{error}"))?;
    output(&rendered)
}

fn output(text: &str) -> Result<(), String> {
    // Rust's Stdout ignores EBADF even on an inherited read-only descriptor;
    // unbuffered writes report it. A closed stdout cannot reach this: Rust
    // startup reopens it on /dev/null, the discard DD#133 accepts (journals
    // 713.08 and 737).
    let stdout = io::stdout();
    let mut remaining = text.as_bytes();
    while !remaining.is_empty() {
        match rustix::io::write(&stdout, remaining) {
            Ok(0) => return Err("stdout: write returned zero bytes".into()),
            Ok(written) => remaining = &remaining[written..],
            Err(rustix::io::Errno::INTR) => continue,
            Err(rustix::io::Errno::PIPE) => return Err(String::new()),
            Err(error) => return Err(format!("stdout: {error}")),
        }
    }
    Ok(())
}
