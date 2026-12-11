//! Non-executing Bash assignment-file loader (DD54).

mod assignments;

use std::collections::HashMap;
use std::env;
use std::fs;
use std::io::{self, Read, Write};
use std::process::ExitCode;

const HELP: &str = "\
Usage: sash-expand [FILE]

Load a restricted Bash assignment file without executing commands.
Read stdin when FILE is omitted or is -. Use -- before a dash-prefixed path.
Print each assigned name once, in first-assignment order, with its final value.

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
    // Test the inherited descriptor before opening input, which could reuse fd 1.
    let discard = match rustix::io::fcntl_getfd(io::stdout()) {
        Ok(_) => false,
        Err(rustix::io::Errno::BADF) => true,
        Err(error) => return Err(format!("stdout: {error}")),
    };
    let mut args = env::args_os().skip(1);
    let first = args.next();
    if first.as_deref() == Some(std::ffi::OsStr::new("--help")) {
        if args.next().is_some() {
            return Err("usage: sash-expand [FILE]".into());
        }
        return output(HELP, discard);
    }
    let path = if first.as_deref() == Some(std::ffi::OsStr::new("--")) {
        args.next()
    } else {
        if first
            .as_ref()
            .is_some_and(|s| s.as_encoded_bytes().starts_with(b"-") && s != "-")
        {
            return Err("unknown option; usage: sash-expand [FILE]".into());
        }
        first
    };
    if args.next().is_some() {
        return Err("usage: sash-expand [FILE]".into());
    }
    let label = path
        .as_ref()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| "<stdin>".into());
    let source = if path.as_ref().is_none_or(|p| p == "-") {
        let mut source = String::new();
        io::stdin()
            .read_to_string(&mut source)
            .map_err(|error| format!("{label}: {error}"))?;
        source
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
    let rendered = assignments::load(&source, vars).map_err(|error| format!("{label}:{error}"))?;
    output(&rendered, discard)
}

fn output(text: &str, discard: bool) -> Result<(), String> {
    if discard {
        return Ok(());
    }
    // Rust's Stdout ignores EBADF even on an inherited read-only descriptor.
    // Use unbuffered writes so only the initial closed-fd check permits discard.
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
