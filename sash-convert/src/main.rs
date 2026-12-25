use std::ffi::{OsStr, OsString};
use std::io::{self, Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::{Command, ExitCode};

mod convert;
mod known_externals;

/// The command line follows `sash`'s rules (journal 738): help wins and goes
/// to standard output, each option may be given once, every argument is
/// accounted for, and a path is whatever bytes the system accepts.
const USAGE: &str = "\
Usage: sash-convert [OPTION]... [input.sh]

  -o <output>   write the converted source to OUTPUT
  --annotate    add '# was:' comments showing the original text of
                mechanical rewrites
  -h, --help    print this help on stdout and exit 0

The script is read from INPUT, or from standard input when INPUT is - or
absent. The source goes to standard output unless -o names a file; -o -
also means standard output. -- ends the options, and each option may be
given once.";

/// The options. `-o` takes the next argument as its operand, verbatim.
const OPTIONS: &[&str] = &["-o", "--annotate", "-h", "--help"];

/// Why the command failed: each line is reported as `sash-convert: LINE`,
/// and the usage follows when the command line is malformed. No line is a
/// closed pipe on standard output, which fails quietly (DD#133).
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
            for line in &failure.lines {
                report(format_args!("sash-convert: {line}"));
            }
            if failure.usage {
                report(USAGE);
            }
            ExitCode::FAILURE
        }
    }
}

fn report(message: impl std::fmt::Display) {
    let _ = writeln!(io::stderr().lock(), "{message}");
}

/// What to convert. `None` is the standard stream.
struct Request {
    input: Option<OsString>,
    output: Option<OsString>,
    annotate: bool,
}

fn run() -> Result<(), Failure> {
    let Some(request) = parse(std::env::args_os().skip(1))? else {
        return write_stdout(&format!("{USAGE}\n"));
    };
    if let Some(output) = &request.output {
        refuse_same_file(Path::new(output), request.input.as_deref())?;
    }

    let (label, source) = match &request.input {
        Some(path) => (path.display().to_string(), std::fs::read(path)),
        None => (
            "standard input".to_string(),
            stream(&io::stdin()).and_then(|mut stdin| {
                let mut bytes = Vec::new();
                stdin.read_to_end(&mut bytes).map(|_| bytes)
            }),
        ),
    };
    let source = source.map_err(|e| format!("{label}: {e}"))?;
    // A file name is bytes, but the script must be UTF-8.
    let source =
        String::from_utf8(source).map_err(|_| format!("{label}: the script is not valid UTF-8"))?;

    // Run shellcheck for analysis
    let sc_findings = run_shellcheck(&source);

    let output = convert::convert(&source, &sc_findings, request.annotate);

    match &request.output {
        Some(path) => Ok(write_output(Path::new(path), output.as_bytes())?),
        None => write_stdout(&output),
    }
}

/// Read the arguments after the program name; `None` asks for help, which
/// wins over any error. `-` is standard input, and `-o -` standard output.
fn parse(mut args: impl Iterator<Item = OsString>) -> Result<Option<Request>, Failure> {
    let mut options: Vec<(&'static str, OsString)> = Vec::new();
    let mut operands = Vec::new();
    let mut unknown = Vec::new();
    let mut missing = None;
    while let Some(arg) = args.next() {
        if arg == "--" {
            operands.extend(args.by_ref());
        } else if arg == "-" || !arg.as_bytes().starts_with(b"-") {
            operands.push(arg);
        } else if let Some(&name) = OPTIONS.iter().find(|&&name| arg == name) {
            let operand = match name {
                "-o" => args.next().unwrap_or_else(|| {
                    missing = Some(name);
                    OsString::new()
                }),
                _ => OsString::new(),
            };
            options.push((name, operand));
        } else {
            unknown.push(arg);
        }
    }
    if options
        .iter()
        .any(|(name, _)| matches!(*name, "-h" | "--help"))
    {
        return Ok(None);
    }
    if let Some(token) = unknown.first() {
        return Err(unrecognized(token));
    }
    if let Some(name) = repeated(&options) {
        return Err(format!("{name} may only be supplied once").into());
    }
    if let Some(name) = missing {
        return Err(grammar(format!("'{name}' needs an operand")));
    }
    let output = options
        .iter()
        .find(|(name, _)| *name == "-o")
        .map(|(_, path)| path.clone());
    if output.as_ref().is_some_and(|path| path.is_empty()) {
        return Err("'-o' needs a nonempty operand".into());
    }
    let input = match &operands[..] {
        [] => None,
        [input] if input.is_empty() => return Err("the input file name is empty".into()),
        [input] => Some(input.clone()),
        [_, extra, ..] => return Err(grammar(format!("unexpected operand '{}'", extra.display()))),
    };
    Ok(Some(Request {
        input: input.filter(|path| path != "-"),
        output: output.filter(|path| path != "-"),
        annotate: options.iter().any(|(name, _)| *name == "--annotate"),
    }))
}

fn unrecognized(token: &OsStr) -> Failure {
    let token = token.to_string_lossy();
    let mut failure = grammar(format!("unrecognized option '{token}'"));
    failure.lines.extend(spelling_hint(&token));
    failure
}

/// A known option given its value the other way: `-ofile`, `--annotate=x`.
fn spelling_hint(token: &str) -> Option<String> {
    if token.starts_with("-o") {
        return Some("-o takes its operand as the next argument".into());
    }
    OPTIONS
        .iter()
        .find(|&&name| {
            token
                .strip_prefix(name)
                .is_some_and(|rest| rest.starts_with('='))
        })
        .map(|name| format!("{name} takes no value"))
}

/// The earliest second occurrence of an option.
fn repeated(options: &[(&'static str, OsString)]) -> Option<&'static str> {
    options.iter().enumerate().find_map(|(i, (name, _))| {
        options[..i]
            .iter()
            .any(|(earlier, _)| earlier == name)
            .then_some(*name)
    })
}

/// Refuse an output naming the file the script is read from, which writing
/// it would replace. Files are compared by identity, as `sash` compares its
/// own (journal 737), so another name for the input is refused too.
fn refuse_same_file(output: &Path, input: Option<&OsStr>) -> Result<(), Failure> {
    let Some(target) = file_id(std::fs::metadata(output)) else {
        return Ok(());
    };
    let (label, source) = match input {
        Some(path) => (
            format!("the source file {}", path.display()),
            file_id(std::fs::metadata(path)),
        ),
        None => (
            "standard input".to_string(),
            file_id(stream(&io::stdin()).and_then(|stdin| stdin.metadata())),
        ),
    };
    if source == Some(target) {
        return Err(format!("output {} is the same file as {label}", output.display()).into());
    }
    Ok(())
}

/// A regular file's identity: its device and inode numbers. Nothing else
/// can be both read and replaced.
fn file_id(metadata: io::Result<std::fs::Metadata>) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    metadata
        .ok()
        .filter(std::fs::Metadata::is_file)
        .map(|m| (m.dev(), m.ino()))
}

/// Write the source to a new file at `path`, replacing a previous file there
/// as `sash` replaces its outputs: only a regular file or a symlink, which is
/// replaced rather than followed. A partial file is removed.
fn write_output(path: &Path, bytes: &[u8]) -> Result<(), String> {
    remove_output(path)
        .map_err(|e| format!("cannot remove previous output {}: {e}", path.display()))?;
    let written = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| format!("cannot create output {}: {e}", path.display()))?
        .write_all(bytes)
        .map_err(|e| format!("cannot write output {}: {e}", path.display()));
    written.map_err(|error| match remove_output(path) {
        Ok(()) => error,
        Err(e) => format!(
            "{error}; cannot remove failed output {}: {e}",
            path.display()
        ),
    })
}

fn remove_output(path: &Path) -> Result<(), String> {
    let metadata = match path.symlink_metadata() {
        Ok(metadata) => metadata,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e.to_string()),
    };
    if !metadata.is_file() && !metadata.is_symlink() {
        return Err("not a regular file or symlink".into());
    }
    std::fs::remove_file(path).map_err(|e| e.to_string())
}

/// A standard stream as a file of its own. `io::stdin()` reports EBADF as
/// end of input, which read a write-only descriptor as an empty script
/// (journal 737).
fn stream(fd: &impl std::os::fd::AsFd) -> io::Result<std::fs::File> {
    fd.as_fd().try_clone_to_owned().map(std::fs::File::from)
}

fn write_stdout(output: &str) -> Result<(), Failure> {
    // Stdout silently accepts EBADF on an open read-only descriptor.
    // Raw, unbuffered writes preserve that error and need no later flush.
    // A closed stdout cannot reach this: Rust startup reopens it on
    // /dev/null, the discard DD#133 accepts (journals 713.08 and 737).
    let stdout = io::stdout();
    let mut remaining = output.as_bytes();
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
fn run_shellcheck(source: &str) -> Vec<ScFinding> {
    let mut cmd = Command::new("shellcheck");
    cmd.args(["-f", "json", "-o", "all", "-s", "bash"]);

    // Always pipe source via stdin to avoid file-path issues
    cmd.arg("-");
    cmd.stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null());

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
