//! The command line: one table of options, and the rules every mode applies
//! to it (journal 737).
//!
//! Every argument is accounted for (DG, 2026-12-25: "use least surprise for
//! args; needs consistency/coherency, no silent ignoring"). An option is
//! accepted only in the modes where it has an effect, at most once, and in one
//! spelling; anything else is refused before any file is read.

use std::borrow::Cow;
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt;

use crate::native;
use crate::AltOutput;

/// The one usage text. Every call site prints this — there used to be three
/// different strings, each advertising a different subset of the real flags.
///
/// `--no-taint-cst` is deliberately absent (DG, 2026-09-12): it is a testing
/// aid, not a general-use flag. It is still accepted; it is just not
/// advertised here. `docs/sash.1` documents it, marked as such.
pub(crate) const USAGE: &str = "\
Usage: sash [OPTION]... <script.sh>
       sash [OPTION]... -c 'script'
       sash --extract <binary> [source|manifest] [-o <output>]

  -c 'script'         compile SCRIPT, given inline
  -o <output>         write the binary, or a text mode's output, to OUTPUT
  -h, --help          print this help on stdout and exit 0
  --emit-c            emit C source instead of a binary
  --emit-ir           emit structured JSON IR and checked facts (DD#104)
  --skip-regex-validation
                      leave regex syntax validation to the IR consumer (requires --emit-ir)
  --manifest          print the program manifest
  --extract <binary> [section]
                      print an embedded section of BINARY: source
                      (default) or manifest (DD#45, DD#109)
  --no-taint          disable all taint checking (DD#82 escape hatch)
  --trace             link the debug runtime: fork, exec, reap, cd, exit and
                      NB notes are recorded to fd 99 (trial DD#138)
  --heap-size=<size>  heap reservation, e.g. 512K, 64M, 2G (default 256M)
  --target=<arch>     native Linux target: aarch64 or x86_64 (default host)
  --runtime-lib=FILE  target runtime archive (required for cross-compilation)
  --linker=PROGRAM    GNU-ld-compatible linker (required for cross-compilation)
  --sysroot=<path>    resolve external commands under PATH

The text modes (--emit-c, --emit-ir, --manifest, --extract) write to standard
output unless -o names a file; -o - also means standard output. A script or
binary named - is read from standard input, and -- ends the options. Each
option may be given once, and one that does not apply to the selected mode
is refused.";

/// Converter-only flags (DD#57). Recognised so the diagnostic can point at
/// `sash-convert` rather than reporting a plain unknown flag.
const CONVERTER_FLAGS: &[&str] = &["--emit-source", "--annotate", "--nolint"];

/// How an option takes its value.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Takes {
    /// A switch.
    Nothing,
    /// A value in the same argument, after the name's `=`.
    Attached,
    /// A file named by the next argument; never empty.
    File,
    /// A script given by the next argument; may be empty.
    Script,
}

/// The output an option selects; no selection is a native build.
#[derive(Clone, Copy)]
enum Mode {
    Text(AltOutput),
    Extract,
}

/// The name a native build has in [`OptionSpec::modes`].
const NATIVE: &str = "native";
const COMPILE: &[&str] = &[NATIVE, "--emit-c", "--emit-ir", "--manifest"];
const EVERY: &[&str] = &[NATIVE, "--emit-c", "--emit-ir", "--manifest", "--extract"];

struct OptionSpec {
    /// The spelling; an attached-value option's ends with `=`.
    name: &'static str,
    takes: Takes,
    /// The modes the option has an effect in: [`NATIVE`] or a mode's name.
    modes: &'static [&'static str],
    selects: Option<Mode>,
}

const fn option(name: &'static str, takes: Takes, modes: &'static [&'static str]) -> OptionSpec {
    OptionSpec {
        name,
        takes,
        modes,
        selects: None,
    }
}

const fn mode(
    name: &'static str,
    takes: Takes,
    modes: &'static [&'static str],
    selects: Mode,
) -> OptionSpec {
    OptionSpec {
        name,
        takes,
        modes,
        selects: Some(selects),
    }
}

/// `--heap-size=` is baked in by the native and C backends only; the IR and
/// the manifest do not carry it.
const OPTIONS: &[OptionSpec] = &[
    option("-c", Takes::Script, COMPILE),
    option("-o", Takes::File, EVERY),
    option("-h", Takes::Nothing, EVERY),
    option("--help", Takes::Nothing, EVERY),
    mode(
        "--emit-c",
        Takes::Nothing,
        &["--emit-c"],
        Mode::Text(AltOutput::C),
    ),
    mode(
        "--emit-ir",
        Takes::Nothing,
        &["--emit-ir"],
        Mode::Text(AltOutput::Ir),
    ),
    mode(
        "--manifest",
        Takes::Nothing,
        &["--manifest"],
        Mode::Text(AltOutput::Manifest),
    ),
    mode("--extract", Takes::File, &["--extract"], Mode::Extract),
    option("--skip-regex-validation", Takes::Nothing, &["--emit-ir"]),
    option("--no-taint", Takes::Nothing, COMPILE),
    option("--no-taint-cst", Takes::Nothing, COMPILE),
    option("--sysroot=", Takes::Attached, COMPILE),
    option("--heap-size=", Takes::Attached, &[NATIVE, "--emit-c"]),
    option("--trace", Takes::Nothing, &[NATIVE]),
    option("--target=", Takes::Attached, &[NATIVE]),
    option("--runtime-lib=", Takes::Attached, &[NATIVE]),
    option("--linker=", Takes::Attached, &[NATIVE]),
];

/// Options of which one invocation takes at most one. `--no-taint-cst` keeps
/// the SSA backstop that `--no-taint` disables (DD#82).
const EXCLUSIVE: &[&[&str]] = &[
    &["--emit-c", "--emit-ir", "--manifest", "--extract"],
    &["--no-taint", "--no-taint-cst"],
];

/// What the command line asks for.
pub(crate) enum Cli<'a> {
    Help,
    Extract(ExtractRequest<'a>),
    Compile(ParsedCli<'a>),
}

/// Paths are the arguments as given, so a name that is not UTF-8 opens the
/// file it names (DG, 2026-12-25: "if the OS treats a path as legal, I see no
/// reason to demure").
pub(crate) struct ExtractRequest<'a> {
    /// A file name, or `-` for standard input.
    pub(crate) binary: &'a OsStr,
    pub(crate) section: &'static str,
    /// `None` is standard output.
    pub(crate) output: Option<&'a OsStr>,
}

pub(crate) struct ParsedCli<'a> {
    /// The switches, as the passes test for them.
    pub(crate) flags: Vec<&'static str>,
    /// `None` is the default: native's derived name, or standard output.
    pub(crate) output_path: Option<&'a OsStr>,
    pub(crate) inline_source: Option<&'a str>,
    /// The file name, `-` for standard input, or `-c`.
    pub(crate) input: &'a OsStr,
    /// `input` as messages name it: a name that is not UTF-8 is shown with
    /// U+FFFD in place of each invalid sequence.
    pub(crate) label: Cow<'a, str>,
    pub(crate) heap_size: Option<usize>,
    pub(crate) sysroot: Option<&'a OsStr>,
    pub(crate) backend: Backend,
}

pub(crate) enum Backend {
    Native(native::Options),
    Text(AltOutput),
}

/// A refused command line: each line is reported as `sash: LINE`, and the
/// usage text follows only when the command line is malformed.
pub(crate) struct CliError {
    pub(crate) lines: Vec<String>,
    pub(crate) usage: bool,
}

impl CliError {
    fn grammar(line: String) -> Self {
        Self {
            lines: vec![line],
            usage: true,
        }
    }

    fn usage() -> Self {
        Self {
            lines: Vec::new(),
            usage: true,
        }
    }
}

impl From<String> for CliError {
    fn from(line: String) -> Self {
        Self {
            lines: vec![line],
            usage: false,
        }
    }
}

/// Messages show an argument with U+FFFD in place of each sequence that is
/// not UTF-8. Every option name is ASCII, so matching reads the bytes.
struct CliOption<'a> {
    spec: &'static OptionSpec,
    token: &'a OsStr,
    /// The attached value or the operand; empty for a switch.
    value: &'a OsStr,
}

#[derive(Default)]
struct CliAccum<'a> {
    options: Vec<CliOption<'a>>,
    operands: Vec<&'a OsStr>,
    unknown: Vec<&'a OsStr>,
    /// An option that ended the command line without its operand.
    missing: Option<&'static str>,
}

impl<'a> CliAccum<'a> {
    fn take(&mut self, token: &'a OsStr, rest: &mut impl Iterator<Item = &'a OsStr>) {
        if token == "--" {
            self.operands.extend(rest);
        } else if is_operand(token) {
            self.operands.push(token);
        } else if let Some(spec) = find_spec(token) {
            let value = self.take_value(spec, token, rest);
            self.options.push(CliOption { spec, token, value });
        } else {
            self.unknown.push(token);
        }
    }

    /// An operand is the next argument verbatim, even `--` or `--help`.
    fn take_value(
        &mut self,
        spec: &'static OptionSpec,
        token: &'a OsStr,
        rest: &mut impl Iterator<Item = &'a OsStr>,
    ) -> &'a OsStr {
        match spec.takes {
            Takes::Nothing => OsStr::new(""),
            Takes::Attached => OsStr::from_bytes(&token.as_bytes()[spec.name.len()..]),
            Takes::File | Takes::Script => rest.next().unwrap_or_else(|| {
                self.missing = Some(spec.name);
                OsStr::new("")
            }),
        }
    }
}

/// `-` names standard input; any other argument not starting with `-` is an
/// operand, the empty one included.
fn is_operand(token: &OsStr) -> bool {
    token == "-" || !token.as_bytes().starts_with(b"-")
}

fn find_spec(token: &OsStr) -> Option<&'static OptionSpec> {
    OPTIONS.iter().find(|spec| match spec.takes {
        Takes::Attached => token.as_bytes().starts_with(spec.name.as_bytes()),
        Takes::Nothing | Takes::File | Takes::Script => token == spec.name,
    })
}

/// Read the arguments after the program name.
pub(crate) fn parse(args: &[OsString]) -> Result<Cli<'_>, CliError> {
    if args.is_empty() {
        return Err(CliError::usage());
    }
    let mut acc = CliAccum::default();
    let mut rest = args.iter().map(OsString::as_os_str);
    while let Some(token) = rest.next() {
        acc.take(token, &mut rest);
    }
    if acc
        .options
        .iter()
        .any(|option| matches!(option.spec.name, "-h" | "--help"))
    {
        return Ok(Cli::Help);
    }
    check_tokens(&acc)?;
    let selected = check_modes(&acc.options)?;
    check_values(&acc.options)?;
    request(&acc, selected)
}

/// Every argument must be an option, its value or an operand, and each option
/// may appear once.
fn check_tokens(acc: &CliAccum<'_>) -> Result<(), CliError> {
    if let Some(flag) = acc
        .unknown
        .iter()
        .find(|token| CONVERTER_FLAGS.iter().any(|flag| **token == *flag))
    {
        return Err(format!(
            "'{}' is not a valid flag — use sash-convert for source transformations",
            flag.display()
        )
        .into());
    }
    if let Some(token) = acc.unknown.first() {
        return Err(unrecognized(token));
    }
    if let Some(name) = repeated(&acc.options) {
        return Err(format!("{name} may only be supplied once").into());
    }
    match acc.missing {
        Some(name) => Err(CliError::grammar(format!("'{name}' needs an operand"))),
        None => Ok(()),
    }
}

fn unrecognized(token: &OsStr) -> CliError {
    let token = token.to_string_lossy();
    let mut error = CliError::grammar(format!("unrecognized option '{token}'"));
    error
        .lines
        .extend(OPTIONS.iter().find_map(|spec| spelling_hint(spec, &token)));
    error
}

/// A known option given its value the other way: `--sysroot /r`, `-ofile`,
/// `--extract=bin`, `--emit-c=x`. Each option has one spelling.
fn spelling_hint(spec: &OptionSpec, token: &str) -> Option<String> {
    let bare = spec.name.trim_end_matches('=');
    let rest = token.strip_prefix(bare)?;
    match spec.takes {
        Takes::Attached if rest.is_empty() => Some(format!(
            "{bare} takes its value in the same argument, as {}VALUE",
            spec.name
        )),
        Takes::File | Takes::Script if !bare.starts_with("--") || rest.starts_with('=') => {
            Some(format!("{bare} takes its operand as the next argument"))
        }
        Takes::Nothing if rest.starts_with('=') => Some(format!("{bare} takes no value")),
        Takes::Attached | Takes::File | Takes::Script | Takes::Nothing => None,
    }
}

/// The earliest second occurrence of an option.
fn repeated(options: &[CliOption<'_>]) -> Option<&'static str> {
    options.iter().enumerate().find_map(|(i, option)| {
        options[..i]
            .iter()
            .any(|earlier| earlier.spec.name == option.spec.name)
            .then_some(option.spec.name)
    })
}

/// One mode at most, and every option one that applies to it.
fn check_modes<'s, 'a>(
    options: &'s [CliOption<'a>],
) -> Result<Option<(&'s CliOption<'a>, Mode)>, CliError> {
    for group in EXCLUSIVE {
        let mut members = options
            .iter()
            .filter(|option| group.contains(&option.spec.name));
        if let (Some(first), Some(second)) = (members.next(), members.next()) {
            return Err(format!(
                "{} cannot be used with {}",
                second.token.display(),
                first.token.display()
            )
            .into());
        }
    }
    let selected = options
        .iter()
        .find_map(|option| option.spec.selects.map(|mode| (option, mode)));
    let mode = selected.map_or(NATIVE, |(option, _)| option.spec.name);
    match options
        .iter()
        .find(|option| !option.spec.modes.contains(&mode))
    {
        Some(option) => Err(inapplicable(option, mode).into()),
        None => Ok(selected),
    }
}

fn inapplicable(option: &CliOption<'_>, mode: &str) -> String {
    let token = option.token.display();
    match option.spec.modes {
        [NATIVE] => format!("{token} is native-only and cannot be used with {mode}"),
        modes if !modes.contains(&NATIVE) => format!("{token} requires {}", modes.join(" or ")),
        _ => format!("{token} cannot be used with {mode}"),
    }
}

/// A file operand and an attached value may not be empty.
fn check_values(options: &[CliOption<'_>]) -> Result<(), CliError> {
    let empty = options
        .iter()
        .filter(|option| option.value.is_empty())
        .find_map(|option| empty_value(option.spec));
    match empty {
        Some(message) => Err(message.into()),
        None => Ok(()),
    }
}

fn empty_value(spec: &OptionSpec) -> Option<String> {
    match spec.takes {
        Takes::Attached => Some(format!("{} needs a nonempty value", spec.name)),
        Takes::File => Some(format!("'{}' needs a nonempty operand", spec.name)),
        Takes::Nothing | Takes::Script => None,
    }
}

fn value_of<'a>(acc: &CliAccum<'a>, name: &str) -> Option<&'a OsStr> {
    acc.options
        .iter()
        .find(|option| option.spec.name == name)
        .map(|option| option.value)
}

fn request<'a>(
    acc: &CliAccum<'a>,
    selected: Option<(&CliOption<'a>, Mode)>,
) -> Result<Cli<'a>, CliError> {
    match selected {
        Some((option, Mode::Extract)) => extract_request(acc, option.value).map(Cli::Extract),
        Some((_, Mode::Text(output))) => compile_request(acc, Some(output)).map(Cli::Compile),
        None => compile_request(acc, None).map(Cli::Compile),
    }
}

fn extract_request<'a>(
    acc: &CliAccum<'a>,
    binary: &'a OsStr,
) -> Result<ExtractRequest<'a>, CliError> {
    let section = match acc.operands[..] {
        [] => "source",
        [section] => check_section(section)?,
        [_, extra, ..] => {
            return Err(CliError::grammar(format!(
                "--extract: unexpected operand '{}'",
                extra.display()
            )))
        }
    };
    Ok(ExtractRequest {
        binary,
        section,
        output: value_of(acc, "-o").filter(|path| *path != "-"),
    })
}

fn check_section(section: &OsStr) -> Result<&'static str, String> {
    match section.to_string_lossy().as_ref() {
        "source" => Ok("source"),
        "manifest" => Ok("manifest"),
        "ir" => Err("--extract: binaries do not embed IR (DD#109); \
                     run `sash --emit-ir` on the extracted source"
            .into()),
        other => Err(format!(
            "--extract: unknown section `{other}` (expected source or manifest)"
        )),
    }
}

fn compile_request<'a>(
    acc: &CliAccum<'a>,
    mode: Option<AltOutput>,
) -> Result<ParsedCli<'a>, CliError> {
    let inline_source = value_of(acc, "-c").map(inline_script).transpose()?;
    let input = compile_input(&acc.operands, inline_source.is_some())?;
    let heap_size = value_of(acc, "--heap-size=")
        .map(|size| parse_heap_size(&size.to_string_lossy()))
        .transpose()?;
    let flags = switches(acc);
    let target = value_of(acc, "--target=").map(OsStr::to_string_lossy);
    let backend = match mode {
        Some(output) => Backend::Text(output),
        None => Backend::Native(native::Options::parse(
            target.as_deref(),
            value_of(acc, "--runtime-lib="),
            value_of(acc, "--linker="),
            flags.contains(&"--trace"),
        )?),
    };
    Ok(ParsedCli {
        output_path: output_path(value_of(acc, "-o"), &backend)?,
        inline_source,
        input,
        label: input.to_string_lossy(),
        heap_size,
        sysroot: value_of(acc, "--sysroot="),
        flags,
        backend,
    })
}

/// A program given inline is source text, which must be UTF-8 like a
/// script file's.
fn inline_script(script: &OsStr) -> Result<&str, String> {
    script
        .to_str()
        .ok_or_else(|| "-c: the script is not valid UTF-8".to_string())
}

/// One input: a file operand, `-` for standard input, or `-c`.
fn compile_input<'a>(operands: &[&'a OsStr], inline: bool) -> Result<&'a OsStr, CliError> {
    match (operands, inline) {
        ([], true) => Ok(OsStr::new("-c")),
        ([], false) => Err(CliError::grammar("no input script".into())),
        ([input], false) if input.is_empty() => {
            Err(String::from("the input file name is empty").into())
        }
        ([input], false) => Ok(*input),
        ([extra, ..], true) | ([_, extra, ..], false) => Err(CliError::grammar(format!(
            "unexpected operand '{}'",
            extra.display()
        ))),
    }
}

/// The switches given. An option with a value is read by name instead.
fn switches(acc: &CliAccum<'_>) -> Vec<&'static str> {
    acc.options
        .iter()
        .filter(|option| option.spec.takes == Takes::Nothing)
        .map(|option| option.spec.name)
        .collect()
}

/// `-o -` is standard output, which only a text mode can write.
fn output_path<'a>(
    path: Option<&'a OsStr>,
    backend: &Backend,
) -> Result<Option<&'a OsStr>, CliError> {
    match (path, backend) {
        (Some(path), Backend::Native(_)) if path == "-" => {
            Err(String::from("-o -: a native binary cannot be written to standard output").into())
        }
        (Some(path), Backend::Text(_)) if path == "-" => Ok(None),
        (None, _) => Ok(None),
        (Some(path), _) => Ok(Some(path)),
    }
}

/// Split a size operand into its digit run and its multiplier.
fn heap_size_scale(spec: &str) -> (&str, usize) {
    for (suffix, scale) in [
        (['K', 'k'], 1 << 10),
        (['M', 'm'], 1 << 20),
        (['G', 'g'], 1 << 30),
    ] {
        if let Some(digits) = spec.strip_suffix(suffix) {
            return (digits, scale);
        }
    }
    (spec, 1)
}

/// Parse a `--heap-size=` operand into bytes.
///
/// Rejects junk, zero, and overflow rather than clamping: a heap that
/// silently differs from the one asked for would resurface much later as an
/// unexplained `out of memory`, far from its cause.
fn parse_heap_size(spec: &str) -> Result<usize, String> {
    let (digits, scale) = heap_size_scale(spec);
    Some(digits)
        .filter(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|digits| digits.parse::<usize>().ok())
        .and_then(|n| n.checked_mul(scale))
        .filter(|&bytes| bytes > 0)
        .ok_or_else(|| {
            format!("--heap-size={spec}: expected a positive size like 512K, 64M, or 2G")
        })
}
