use std::io::{self, Write};
use std::process::{Command, ExitCode};

mod convert;
mod known_externals;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            if !error.is_empty() {
                report(format_args!("sash-convert: {error}"));
            }
            ExitCode::FAILURE
        }
    }
}

fn report(message: impl std::fmt::Display) {
    let _ = writeln!(io::stderr().lock(), "{message}");
}

fn run() -> Result<(), String> {
    let mut input_file: Option<String> = None;
    let mut output_file: Option<String> = None;
    let mut annotate = false;
    let mut options = true;

    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        let arg = utf8(arg)?;
        match arg.as_str() {
            "--" if options => options = false,
            "--annotate" if options => annotate = true,
            "-o" if options => {
                let path = utf8(args.next().ok_or("-o requires an argument")?)?;
                if output_file.replace(path).is_some() {
                    return Err("-o may only be supplied once".into());
                }
            }
            "-h" | "--help" if options => {
                report("Usage: sash-convert [--annotate] [-o output] [input.sh]");
                report("  Converts bash scripts to sash-native source.");
                report("  Reads stdin if no input file given, or for -.");
                report("  Writes stdout if no -o given, or for -o -.");
                return Ok(());
            }
            flag if options && flag.starts_with('-') && flag != "-" => {
                return Err(format!("unknown flag: {flag}"));
            }
            _ if input_file.is_some() => return Err(format!("unexpected operand '{arg}'")),
            _ => input_file = Some(arg),
        }
    }

    let output_file = output_file.filter(|path| path != "-");
    if let Some(path) = output_file.as_deref() {
        refuse_same_file(path, input_file.as_deref())?;
    }

    // Read input
    let source = match input_file.as_deref() {
        Some(path) if path != "-" => {
            std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?
        }
        _ => stream(&io::stdin())
            .and_then(io::read_to_string)
            .map_err(|e| format!("stdin: {e}"))?,
    };

    // Run shellcheck for analysis
    let sc_findings = run_shellcheck(input_file.as_deref(), &source);

    // Convert
    let output = convert::convert(&source, &sc_findings, annotate);

    // Write output
    if let Some(path) = output_file {
        std::fs::write(&path, &output).map_err(|e| format!("{path}: {e}"))?;
    } else {
        write_stdout(&output)?;
    }
    Ok(())
}

/// An argument as a string. `std::env::args` panicked on one that is not
/// UTF-8, exiting 101 (journal 737).
fn utf8(arg: std::ffi::OsString) -> Result<String, String> {
    arg.into_string()
        .map_err(|arg| format!("argument {arg:?} is not valid UTF-8"))
}

/// Refuse an output naming the file the script is read from, which writing
/// it would replace. sash refuses the same for its source (journal 737).
fn refuse_same_file(output: &str, input: Option<&str>) -> Result<(), String> {
    use std::os::unix::fs::MetadataExt;
    let Ok(target) = std::fs::metadata(output) else {
        return Ok(());
    };
    let (label, source) = match input {
        Some(path) if path != "-" => (format!("the source file {path}"), std::fs::metadata(path)),
        _ => (
            "standard input".to_string(),
            stream(&io::stdin()).and_then(|stdin| stdin.metadata()),
        ),
    };
    match source {
        Ok(source) if (source.dev(), source.ino()) == (target.dev(), target.ino()) => {
            Err(format!("output {output} is the same file as {label}"))
        }
        _ => Ok(()),
    }
}

/// A standard stream as a file of its own. `io::stdin()` reports EBADF as
/// end of input, which read a write-only descriptor as an empty script
/// (journal 737).
fn stream(fd: &impl std::os::fd::AsFd) -> io::Result<std::fs::File> {
    fd.as_fd().try_clone_to_owned().map(std::fs::File::from)
}

fn write_stdout(output: &str) -> Result<(), String> {
    // Stdout silently accepts EBADF on an open read-only descriptor.
    // Raw, unbuffered writes preserve that error and need no later flush.
    // A closed stdout cannot reach this: Rust startup reopens it on
    // /dev/null, the discard DD#133 accepts (journals 713.08 and 737).
    let stdout = io::stdout();
    let mut remaining = output.as_bytes();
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

/// A single shellcheck finding.
#[derive(Debug)]
pub struct ScFinding {
    pub line: usize,
    pub column: usize,
    pub end_line: usize,
    pub end_column: usize,
    pub code: u32,
    pub message: String,
}

/// Run shellcheck on the source and parse JSON output.
fn run_shellcheck(path: Option<&str>, source: &str) -> Vec<ScFinding> {
    let mut cmd = Command::new("shellcheck");
    cmd.args(["-f", "json", "-o", "all", "-s", "bash"]);

    // Always pipe source via stdin to avoid file-path issues
    cmd.arg("-");
    cmd.stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null());

    let _ = path; // not used — we always pipe

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            report(format_args!(
                "sash-convert: warning: shellcheck not available: {e}"
            ));
            return Vec::new();
        }
    };

    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(source.as_bytes()).ok();
    }

    let output = match child.wait_with_output() {
        Ok(o) => o,
        Err(_) => return Vec::new(),
    };

    parse_shellcheck_json(&output.stdout)
}

fn parse_shellcheck_json(data: &[u8]) -> Vec<ScFinding> {
    // Minimal JSON parsing — shellcheck outputs an array of objects
    // Each has: line, column, endLine, endColumn, code, message
    let text = std::str::from_utf8(data).unwrap_or("[]");
    let mut findings = Vec::new();

    // Simple state-machine parser for shellcheck JSON
    // Format: [{"file":"...","line":N,"endLine":N,"column":N,"endColumn":N,"level":"...","code":N,"message":"..."},...]
    if text.trim() == "[]" || text.trim().is_empty() {
        return findings;
    }

    // Split by },{ to get individual objects
    let trimmed = text.trim().trim_start_matches('[').trim_end_matches(']');
    for obj in split_json_objects(trimmed) {
        let line = extract_json_uint(&obj, "\"line\":");
        let column = extract_json_uint(&obj, "\"column\":");
        let end_line = extract_json_uint(&obj, "\"endLine\":");
        let end_column = extract_json_uint(&obj, "\"endColumn\":");
        let code = extract_json_uint(&obj, "\"code\":");
        let message = extract_json_string(&obj, "\"message\":");

        if code > 0 {
            findings.push(ScFinding {
                line: line as usize,
                column: column as usize,
                end_line: end_line as usize,
                end_column: end_column as usize,
                code: code as u32,
                message,
            });
        }
    }

    findings
}

fn split_json_objects(s: &str) -> Vec<String> {
    let mut objects = Vec::new();
    let mut depth = 0;
    let mut start = 0;
    let mut in_string = false;
    let mut escape = false;

    for (i, c) in s.char_indices() {
        if escape {
            escape = false;
            continue;
        }
        match c {
            '\\' if in_string => escape = true,
            '"' => in_string = !in_string,
            '{' if !in_string => {
                if depth == 0 {
                    start = i;
                }
                depth += 1;
            }
            '}' if !in_string => {
                depth -= 1;
                if depth == 0 {
                    objects.push(s[start..=i].to_string());
                }
            }
            _ => {}
        }
    }
    objects
}

fn extract_json_uint(obj: &str, key: &str) -> u64 {
    if let Some(pos) = obj.find(key) {
        let rest = &obj[pos + key.len()..];
        let num: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        num.parse().unwrap_or(0)
    } else {
        0
    }
}

fn extract_json_string(obj: &str, key: &str) -> String {
    if let Some(pos) = obj.find(key) {
        let rest = &obj[pos + key.len()..];
        if let Some(start) = rest.find('"') {
            let inner = &rest[start + 1..];
            let mut result = String::new();
            let mut escape = false;
            for c in inner.chars() {
                if escape {
                    result.push(c);
                    escape = false;
                } else if c == '\\' {
                    escape = true;
                } else if c == '"' {
                    break;
                } else {
                    result.push(c);
                }
            }
            return result;
        }
    }
    String::new()
}
