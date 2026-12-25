// Modules used by integration tests — must be pub
pub mod emit_c;
pub mod emit_ir;
pub mod ir;
pub mod parse;

// Internal modules — not used outside the crate
pub(crate) mod bindings;
pub(crate) mod capture;
pub(crate) mod capture_purity;
pub mod codegen;
pub(crate) mod diagnostic;
pub(crate) mod function_facts;
#[path = "../../sash-rt/src/glob_pattern.rs"]
pub(crate) mod glob_pattern;
pub(crate) mod native;
pub(crate) mod output_taint;
pub(crate) mod redirect_proof;
pub(crate) mod regex_proof;
pub(crate) mod regex_validate;
pub(crate) mod resolve;
pub(crate) mod scratch;
pub(crate) mod signals;
pub(crate) mod ssa;
pub(crate) mod ssa_taint;
pub(crate) mod terminal;
pub(crate) mod trace_notes;
pub(crate) mod transform;
pub mod type_check;
pub(crate) mod validate;

use std::collections::HashMap;
use std::sync::Mutex;

static SYSROOT: Mutex<Option<String>> = Mutex::new(None);

/// Set the sysroot path for cross-compilation command resolution.
pub(crate) fn set_sysroot(path: String) {
    *SYSROOT.lock().unwrap() = Some(path);
}

/// Get the current sysroot path (if set).
pub(crate) fn get_sysroot() -> Option<String> {
    SYSROOT.lock().unwrap().clone()
}

static HEAP_SIZE: Mutex<Option<usize>> = Mutex::new(None);

/// Record the `--heap-size` operand for the backends to bake in.
pub(crate) fn set_heap_size(bytes: usize) {
    *HEAP_SIZE.lock().unwrap() = Some(bytes);
}

/// The compiled-in heap reservation, or `None` to leave the runtime's weak
/// 256 MB default in place. Deliberately a *compile-time* setting: safebash
/// keeps the environment from steering a running binary, so there is no
/// `$SASH_HEAP` counterpart to this flag.
pub(crate) fn get_heap_size() -> Option<usize> {
    *HEAP_SIZE.lock().unwrap()
}

/// What kind of thing a resolution root has at a path.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum FileKind {
    Regular,
    Directory,
    /// A device node, socket, FIFO — present, but not a program.
    Other,
}

/// What a resolution root reports about one path: its kind and its permission
/// bits. DD#23 resolves command paths at compile time, so "is something there"
/// is not a sufficient question — a directory, a device node and a mode-0444
/// regular file are all present and none of them can be `exec`ed.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PathFacts {
    pub(crate) kind: FileKind,
    pub(crate) mode: u32,
}

impl PathFacts {
    /// Can *some* user run this? The coarse test DD#23 applies at compile
    /// time: a regular file carrying at least one execute bit. *Which* user
    /// is a finer question the compiler cannot answer without being told who
    /// the target runs as — see `notes/tasks/target-user-access-check.md`.
    pub(crate) fn is_executable(&self) -> bool {
        self.kind == FileKind::Regular && self.mode & 0o111 != 0
    }
}

/// One entry of a squashfs listing. `link` is `Some` only for a symlink, and
/// holds the raw target as the image records it.
#[derive(Clone)]
struct SquashEntry {
    facts: PathFacts,
    link: Option<String>,
}

/// Cache of the squashfs listing (absolute in-image path → entry), keyed by
/// the image it was read from. The key is what makes the cache safe to hold
/// in a `static`: without it a second compile against a *different* image in
/// the same process would silently be answered from the first image's
/// listing. One compile per process is all the CLI does today, so the key
/// costs nothing and removes the trap rather than documenting it.
static SQUASHFS_CACHE: Mutex<Option<(String, std::collections::HashMap<String, SquashEntry>)>> =
    Mutex::new(None);

/// The three bits one `rwx` triple of an `ls`-style mode string carries. A
/// lowercase `s`/`t` holds its execute bit and an uppercase `S`/`T` does not,
/// which is the whole reason this reads the character rather than testing it
/// for `'x'`.
fn triple_bits(t: &[u8]) -> u32 {
    (u32::from(t[0] == b'r') << 2)
        | (u32::from(t[1] == b'w') << 1)
        | u32::from(matches!(t[2], b'x' | b's' | b't'))
}

/// Permission bits from an `ls`-style mode string (`-rwxr-sr-t`). Only the
/// nine permission characters are read; the leading type character is
/// `kind_from_listing`'s business.
fn mode_from_listing(modestr: &str) -> u32 {
    let b = modestr.as_bytes();
    if b.len() < 10 {
        return 0;
    }
    (triple_bits(&b[1..4]) << 6) | (triple_bits(&b[4..7]) << 3) | triple_bits(&b[7..10])
}

/// The file type an `ls`-style mode string's leading character names. A
/// symlink's own kind is never the answer — `squashfs_path_facts` follows it
/// and reports the target's — so it lands in `Other` and is overwritten there.
fn kind_from_listing(modestr: &str) -> Option<FileKind> {
    match modestr.as_bytes().first()? {
        b'-' => Some(FileKind::Regular),
        b'd' => Some(FileKind::Directory),
        _ => Some(FileKind::Other),
    }
}

/// The in-image path and symlink target on one listing line. The listing is
/// columnar, but a device node's size column is `major, minor` and a file
/// name may contain spaces, so the path is located by its `squashfs-root`
/// prefix rather than by counting fields. `None` is the image root itself.
fn path_and_link(line: &str, is_link: bool) -> Option<(String, Option<String>)> {
    let rest = line[line.find(" squashfs-root")? + 1..].strip_prefix("squashfs-root")?;
    let (path, link) = match rest.split_once(" -> ") {
        Some((p, target)) if is_link => (p, Some(target.to_string())),
        _ => (rest, None),
    };
    (!path.is_empty()).then(|| (path.to_string(), link))
}

/// Parse one `unsquashfs -ll` line into an in-image absolute path and its
/// entry.
fn parse_squashfs_line(line: &str) -> Option<(String, SquashEntry)> {
    let modestr = line.split_whitespace().next()?;
    let kind = kind_from_listing(modestr)?;
    let (path, link) = path_and_link(line, modestr.starts_with('l'))?;
    let facts = PathFacts {
        kind,
        mode: mode_from_listing(modestr),
    };
    Some((path, SquashEntry { facts, link }))
}

/// Read the squashfs listing for `image`, or say why it cannot be read.
///
/// Separated from the cache so the up-front `--sysroot` check and the
/// resolution path share one reader: a fault must read the same whether it is
/// found before compilation starts or during it.
fn read_squashfs_listing(image: &str) -> Result<HashMap<String, SquashEntry>, String> {
    let output = std::process::Command::new("unsquashfs")
        .args(["-ll", "-no-progress", image])
        .output()
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => "unsquashfs is not installed".to_string(),
            _ => format!("could not run unsquashfs: {e}"),
        })?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let why = stderr
            .lines()
            .map(str::trim)
            .find(|l| !l.is_empty())
            .unwrap_or("unsquashfs could not read it");
        return Err(why.to_string());
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(parse_squashfs_line)
        .collect())
}

/// Reject a `--sysroot` the compiler cannot resolve against, before
/// compilation starts.
///
/// This is a *usage* error, not an SB-coded language error (DG, 2026-10-10 —
/// "I would not expect compilation to even start if the image was
/// unreadable"). The alternative was worse than useless: an unreadable image
/// yielded an empty listing, so every single command head in the program
/// reported SB5095 "no such file" and the one real fault was buried under a
/// diagnostic per line, each of them blaming the user's source for a problem
/// in the compiler's arguments.
///
/// A successful read *primes* the cache, so `unsquashfs` runs exactly once
/// even though the check happens long before the first path lookup.
fn check_sysroot(path: &str) {
    if let Some(why) = sysroot_fault(path) {
        eprintln!("sash: --sysroot={path}: {why}");
        std::process::exit(1);
    }
}

/// Why `path` cannot serve as a resolution root, or `None` if it can.
fn sysroot_fault(path: &str) -> Option<String> {
    if path.ends_with(".squashfs") || path.ends_with(".sqsh") {
        return image_sysroot_fault(path);
    }
    dir_sysroot_fault(path)
}

/// A successful read *primes* the cache, so `unsquashfs` runs exactly once
/// even though this happens long before the first path lookup.
fn image_sysroot_fault(path: &str) -> Option<String> {
    match read_squashfs_listing(path) {
        Ok(entries) => {
            *SQUASHFS_CACHE.lock().unwrap() = Some((path.to_string(), entries));
            None
        }
        Err(why) => Some(why),
    }
}

/// A directory sysroot has the identical failure shape to an unreadable image
/// — every lookup under a root that is not there reports "no such file" — so
/// it earns the same up-front answer.
fn dir_sysroot_fault(path: &str) -> Option<String> {
    match std::fs::metadata(path) {
        Ok(m) if m.is_dir() => None,
        Ok(_) => Some("not a directory".to_string()),
        Err(e) => Some(e.to_string()),
    }
}

/// The squashfs listing for `sysroot`.
///
/// `check_sysroot` reads the image once, before compilation starts, and
/// primes the cache, so this only ever hands back what is already there. The
/// lazy re-read this used to carry could not run — `check_flags` primes the
/// cache for the same `--sysroot` string that `root_path_facts` later asks
/// about — and a second, unreachable copy of the read is exactly the shape
/// that has hidden bugs here before: a fix lands on one copy and the other
/// quietly keeps the old behaviour.
///
/// The assert is orthogonal to the gate rather than a restatement of it:
/// `check_sysroot` judges the flag string, this judges the cache. It fires if
/// a second sysroot entry point appears, if the cache key changes, or if
/// priming becomes conditional.
fn squashfs_listing(
    sysroot: &str,
) -> std::sync::MutexGuard<'static, Option<(String, HashMap<String, SquashEntry>)>> {
    let cache = SQUASHFS_CACHE.lock().unwrap();
    assert!(
        matches!(cache.as_ref(), Some((root, _)) if root == sysroot),
        "check_sysroot primes SQUASHFS_CACHE for the --sysroot image before \
         compilation starts, so the listing for '{sysroot}' is already here"
    );
    cache
}

/// Why a resolution root has no runnable facts for a path.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum PathMiss {
    /// Nothing is there.
    Absent,
    /// A symlink chain that did not terminate within the hop limit. Distinct
    /// from `Absent` on purpose: the end of a loop is not an empty directory
    /// entry, and reporting it as one is a wrong answer in true answer's
    /// clothing.
    LinkLoop,
}

/// Lexically resolve `.` and `..` against the components to their left. A
/// squashfs listing holds literal paths — no entry in it ever contains a `..`
/// — so a symlink target that uses one (`../lib/tool`, which is how real
/// images spell most cross-directory links) can only be found once the join
/// has been normalised. Without this the lookup misses and the path reports
/// `Absent`: a runnable program called a false reject, which is the one
/// failure SB5095 cannot afford.
///
/// `..` at the root stays at the root, as the kernel does.
fn normalize_path(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            p => parts.push(p),
        }
    }
    format!("/{}", parts.join("/"))
}

/// Resolve `path` within a squashfs image, following symlinks. The hop limit
/// is what keeps a cyclic link from hanging the compiler; a target is read
/// relative to the link's own directory unless it is absolute, exactly as the
/// kernel would read it inside that image.
fn squashfs_path_facts(sysroot: &str, path: &str) -> Result<PathFacts, PathMiss> {
    let listing = squashfs_listing(sysroot);
    let entries = &listing.as_ref().ok_or(PathMiss::Absent)?.1;
    let mut current = normalize_path(path);
    for _ in 0..8 {
        let entry = entries.get(&current).ok_or(PathMiss::Absent)?;
        let Some(target) = &entry.link else {
            return Ok(entry.facts);
        };
        current = normalize_path(&if target.starts_with('/') {
            target.clone()
        } else {
            let dir = current.rsplit_once('/').map_or("", |(d, _)| d);
            format!("{}/{}", dir, target)
        });
    }
    Err(PathMiss::LinkLoop)
}

/// What the resolution root says about `path`: a directory sysroot, a
/// `.squashfs`/`.sqsh` image, or — with no `--sysroot` — the build host.
pub(crate) fn root_path_facts(sysroot: &Option<String>, path: &str) -> Result<PathFacts, PathMiss> {
    match sysroot {
        Some(sr) if sr.ends_with(".squashfs") || sr.ends_with(".sqsh") => {
            squashfs_path_facts(sr, path)
        }
        Some(sr) => host_path_facts(&format!("{}{}", sr, path)),
        None => host_path_facts(path),
    }
}

/// Build-host facts for `path`. Symlinks are followed (`metadata`, not
/// `symlink_metadata`): `/bin/sh -> dash` is a runnable program and the
/// compiler must say so. A chain that loops surfaces as `ELOOP`, which the
/// squashfs branch reaches by its own hop limit.
fn host_path_facts(path: &str) -> Result<PathFacts, PathMiss> {
    use std::os::unix::fs::PermissionsExt;
    let md = std::fs::metadata(path).map_err(|e| miss_from_io(&e))?;
    Ok(PathFacts {
        kind: kind_from_metadata(&md),
        mode: md.permissions().mode() & 0o7777,
    })
}

/// Which miss a failed `metadata` call is. Only `ELOOP` is worth separating:
/// every other error — absent, unreadable parent, bad name — leaves the
/// compiler with nothing at that path, which is `Absent`.
fn miss_from_io(e: &std::io::Error) -> PathMiss {
    const ELOOP: i32 = 40;
    if e.raw_os_error() == Some(ELOOP) {
        PathMiss::LinkLoop
    } else {
        PathMiss::Absent
    }
}

fn kind_from_metadata(md: &std::fs::Metadata) -> FileKind {
    if md.is_file() {
        FileKind::Regular
    } else if md.is_dir() {
        FileKind::Directory
    } else {
        FileKind::Other
    }
}

/// The one usage text. Every call site prints this — there used to be three
/// different strings, each advertising a different subset of the real flags.
///
/// `--no-taint-cst` is deliberately absent (DG, 2026-09-12): it is a testing
/// aid, not a general-use flag. It is still accepted; it is just not
/// advertised here. `docs/sash.1` documents it, marked as such.
const USAGE: &str = "\
Usage: sash [OPTION]... <script.sh>
       sash [OPTION]... -c 'script'
       sash --extract <binary> [source|manifest]

  -c 'script'         compile SCRIPT, given inline
  -o <output>         write the binary to OUTPUT
  -h, --help          print this help on stdout and exit 0
  --emit-c            emit C source on stdout instead of a binary
  --emit-ir           emit structured JSON IR and checked facts on stdout (DD#104)
  --skip-regex-validation
                      leave regex syntax validation to the IR consumer (requires --emit-ir)
  --manifest          print the program manifest on stdout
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
  --sysroot=<path>    resolve external commands under PATH";

/// Every `--` flag the driver accepts. An unknown one used to be collected
/// and never looked at, so `sash --emit-C f.sash` silently produced a native
/// ELF and exited 0 — a different artifact than the one asked for.
/// `--sysroot=` is prefix-matched rather than listed, since it carries a
/// value in the same token.
const KNOWN_FLAGS: &[&str] = &[
    "--emit-c",
    "--emit-ir",
    "--skip-regex-validation",
    "--manifest",
    "--no-taint",
    "--no-taint-cst",
    "--trace",
    "--help",
];

/// Converter-only flags (DD#57). Recognised so the diagnostic can point at
/// `sash-convert` rather than reporting a plain unknown flag.
const CONVERTER_FLAGS: &[&str] = &["--emit-source", "--annotate", "--nolint"];

fn is_known_flag(flag: &str) -> bool {
    KNOWN_FLAGS.contains(&flag)
        || flag.starts_with("--sysroot=")
        || flag.starts_with("--heap-size=")
        || native::is_option(flag)
}

pub fn cli_main(args: Vec<String>) {
    if args.len() < 2 {
        eprintln!("{USAGE}");
        std::process::exit(1);
    }

    if args[1] == "--extract" {
        dump_sash_source(&args);
        return;
    }

    let parsed = parse_cli_args(&args);
    let input = parsed.input;
    let source = read_source(input, parsed.inline_source);

    apply_and_check_flags(&parsed.flags);

    let mut prepared = prepare_program(input, &source, &parsed.flags);
    if maybe_emit_alt_output(input, &parsed.flags, &mut prepared) {
        return;
    }

    compile_native(input, &source, &mut prepared, &parsed);
}

struct CheckedSource {
    readable: ir::Program,
    bound: ir::Program,
    names: bindings::SourceNames,
    binding_facts: bindings::BindingFacts,
    globals: std::collections::HashSet<String>,
    source_fds: Vec<i64>,
    commands: std::rc::Rc<resolve::ResolvedCommands>,
    types: type_check::CheckedTypes,
    functions: std::rc::Rc<function_facts::FunctionFacts>,
    semantics: SemanticAnalysis,
}

struct SemanticAnalysis {
    taint: validate::TaintAnalysis,
    loop_controls: validate::LoopControlAnalysis,
}

/// Shared preparation; output-specific SSA taint enforcement may not have run.
struct PreparedProgram {
    source: CheckedSource,
    ssa: ssa::SsaProgram,
    validation: ValidationFacts,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TaintEnforcement {
    Enforced,
    Bypassed,
}

struct ValidationFacts {
    source_taint: TaintEnforcement,
    /// None means not reached, not bypassed or successfully verified.
    ssa_taint: Option<TaintEnforcement>,
}

fn prepare_program(input: &str, text: &str, flags: &[&str]) -> PreparedProgram {
    let regex_syntax = if flags.contains(&"--skip-regex-validation") {
        regex_validate::Syntax::Consumer
    } else {
        regex_validate::Syntax::Plan9
    };
    let validation = ValidationFacts {
        source_taint: if cst_taint_disabled(flags) {
            TaintEnforcement::Bypassed
        } else {
            TaintEnforcement::Enforced
        },
        ssa_taint: None,
    };
    let mut source = prepare_source(
        input,
        text,
        validation.source_taint,
        regex_syntax,
        note_admission(flags),
    );

    // Transform-time compile errors precede the dead-variable gate for every backend.
    let mut ssa = transform_or_exit(input, &source);
    ssa.source_names = source.names.clone();
    // DD#122's pipe faults wait, as SB5050 does, for the more specific
    // type and transform errors: an `-> int` stage (SB4030) or a stage name
    // defined as a function after its use (SB5041) is the cause, and an
    // unread pipe only its consequence. `--no-taint` keeps them: they come
    // from the taint pass's census but are no taint question.
    let pipe_faults = std::mem::take(&mut source.semantics.taint.pipe_faults);
    reject_bound_diagnostics(input, &source.names, pipe_faults);
    reject_bound_diagnostics(
        input,
        &source.names,
        scratch::check_writes(&ssa, &source.binding_facts.scratch),
    );
    signals::prepare(&mut ssa, &source.semantics.taint.signal_pairs);
    reject_bound_diagnostics(
        input,
        &source.names,
        regex_proof::check(&ssa, !ssa_taint_disabled(flags), regex_syntax),
    );
    check_terminal_or_exit(
        input,
        &ssa,
        &source.semantics.taint,
        validation.source_taint,
    );

    // DD#86: more-specific semantic/type/transform errors win over SB5116
    // and SB5050; an unreached function's dead locals wait for it.
    let uncalled = validate::check_uncalled_functions(&source.bound);
    reject_bound_diagnostics(input, &source.names, uncalled);
    let dead = validate::check_dead_variables(&source.bound, &source.names);
    reject_bound_diagnostics(input, &source.names, dead);

    PreparedProgram {
        source,
        ssa,
        validation,
    }
}

/// Retain frontend facts; lower-dependent admission remains in `prepare_program`.
fn prepare_source(
    input: &str,
    text: &str,
    source_taint: TaintEnforcement,
    regex_syntax: regex_validate::Syntax,
    notes: trace_notes::Admission,
) -> CheckedSource {
    let (readable, commands) = parse_and_resolve(input, text, regex_syntax, notes);
    let (bound, names) = bindings::resolve(&readable, text);
    let (types, semantics, mut binding_facts) =
        run_semantic_checks(input, &bound, source_taint, &names);
    binding_facts.err_imports = bound
        .err_block
        .as_ref()
        .map(|_| validate::err_imports(&bound));
    let functions = std::rc::Rc::new(function_facts::FunctionFacts::new(&bound));
    let globals = bindings::global_names(&bound);
    let source_fds = ir::program_referenced_fds(&bound);
    CheckedSource {
        readable,
        bound,
        names,
        binding_facts,
        globals,
        source_fds,
        commands: std::rc::Rc::new(commands),
        types,
        functions,
        semantics,
    }
}

/// Trial DD#138: notes are admitted under native `--trace`, and as `--trace`
/// admits them when the IR or the manifest is the output. The C backend has
/// no trace sink, so it refuses them.
fn note_admission(flags: &[&str]) -> trace_notes::Admission {
    if flags.contains(&"--trace") {
        return trace_notes::Admission::Trace;
    }
    match alt_output(flags) {
        Some(AltOutput::Ir | AltOutput::Manifest) => trace_notes::Admission::Export,
        Some(AltOutput::C) | None => trace_notes::Admission::Refused,
    }
}

fn check_notes(input: &str, readable: &ir::Program, notes: trace_notes::Admission) {
    let diags = trace_notes::check(readable, notes);
    if !diags.is_empty() {
        print_diags(input, &diags);
        std::process::exit(1);
    }
}

fn reject_bound_diagnostics(
    input: &str,
    names: &bindings::SourceNames,
    mut diags: Vec<diagnostic::Diagnostic>,
) {
    if diags.is_empty() {
        return;
    }
    restore_diagnostics(&mut diags, names);
    print_diags(input, &diags);
    std::process::exit(1);
}

fn parse_and_resolve(
    input: &str,
    source: &str,
    regex_syntax: regex_validate::Syntax,
    notes: trace_notes::Admission,
) -> (ir::Program, resolve::ResolvedCommands) {
    let (program, parse_diags) = match parse::parse(source) {
        Ok(result) => result,
        Err(diags) => {
            print_diags(input, &diags);
            std::process::exit(1);
        }
    };
    let mut program = program;
    print_diags(input, &parse_diags);

    // Structural validation (heredoc/export/declare/… rejections) runs
    // FIRST, before resolution: an unsupported construct must surface its
    // own diagnostic, not a spurious SB4032 on the tokens it leaves behind
    // (e.g. a rejected heredoc leaks its body lines as bare commands).
    run_structural_checks(input, &mut program, regex_syntax);
    // Trial DD#138: notes are admitted before resolution, so an inadmissible
    // note is reported ahead of anything its words would resolve.
    check_notes(input, &program, notes);

    // DD#23: resolve external command heads to absolute paths BEFORE the
    // taint/type checks, so they see the real exec form (`/usr/bin/cat`,
    // not bare `cat`). An unresolved external is fatal here, not at runtime.
    let (commands, resolve_diags) = resolve::resolve_commands(&mut program);
    if !resolve_diags.is_empty() {
        print_diags(input, &resolve_diags);
        std::process::exit(1);
    }

    (program, commands)
}

/// Apply `--sysroot=`. Flag *validity* is checked earlier, in
/// `check_flags`, so an unknown or converter-only flag is rejected before
/// the source file is even read.
fn apply_and_check_flags(flags: &[&str]) {
    for flag in flags {
        if let Some(path) = flag.strip_prefix("--sysroot=") {
            set_sysroot(path.to_string());
        }
        if let Some(size) = flag.strip_prefix("--heap-size=") {
            set_heap_size(parse_heap_size(size));
        }
    }
}

/// Split a size operand into its digit run and its multiplier.
fn heap_size_scale(spec: &str) -> (&str, usize) {
    let body = &spec[..spec.len().saturating_sub(1)];
    match spec.as_bytes().last() {
        Some(b'K' | b'k') => (body, 1024),
        Some(b'M' | b'm') => (body, 1024 * 1024),
        Some(b'G' | b'g') => (body, 1024 * 1024 * 1024),
        _ => (spec, 1),
    }
}

/// Parse a `--heap-size=` operand into bytes.
///
/// Rejects junk, zero, and overflow rather than clamping: a heap that
/// silently differs from the one asked for would resurface much later as an
/// unexplained `out of memory`, far from its cause.
fn parse_heap_size(spec: &str) -> usize {
    let (digits, scale) = heap_size_scale(spec);
    let bytes = if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        None
    } else {
        digits
            .parse::<usize>()
            .ok()
            .and_then(|n| n.checked_mul(scale))
    };
    match bytes {
        Some(n) if n > 0 => n,
        _ => {
            eprintln!("sash: --heap-size={spec}: expected a positive size like 512K, 64M, or 2G");
            eprintln!("{USAGE}");
            std::process::exit(1);
        }
    }
}

/// Handle `--help`, then refuse unknown, conflicting or repeated flags.
///
/// `--help` used to be collected as an unknown flag, leave no positional
/// input, and fall into the "no input" branch — usage on *stderr* with exit
/// 1. It now prints on stdout and exits 0.
fn check_flags(flags: &[&str]) {
    print_help_if_asked(flags);
    reject_converter_flags(flags);
    native::check_mode_flags(flags).unwrap_or_else(native_error);
    check_regex_mode_flags(flags);
    reject_unrecognized_flags(flags);
    for prefix in ["--sysroot=", "--heap-size="] {
        require_single_value(flags, prefix);
    }
}

fn print_help_if_asked(flags: &[&str]) {
    if flags.contains(&"--help") {
        println!("{USAGE}");
        std::process::exit(0);
    }
}

fn reject_converter_flags(flags: &[&str]) {
    if let Some(f) = flags.iter().find(|f| CONVERTER_FLAGS.contains(*f)) {
        eprintln!("sash: '{f}' is not a valid flag — use sash-convert for source transformations");
        std::process::exit(1);
    }
}

fn reject_unrecognized_flags(flags: &[&str]) {
    if let Some(f) = flags.iter().find(|f| !is_known_flag(f)) {
        eprintln!("sash: unrecognized option '{f}'");
        eprintln!("{USAGE}");
        std::process::exit(1);
    }
}

/// A repeated value flag used to keep one value silently. `--sysroot=` was
/// validated at its first value and applied at its last, so an invalid root
/// surfaced as a missing command blamed on the source.
fn require_single_value(flags: &[&str], prefix: &str) {
    if flags.iter().filter(|f| f.starts_with(prefix)).count() > 1 {
        eprintln!("sash: {prefix} may only be supplied once");
        std::process::exit(1);
    }
}

fn check_regex_mode_flags(flags: &[&str]) {
    if flags.contains(&"--skip-regex-validation") && !flags.contains(&"--emit-ir") {
        eprintln!("sash: --skip-regex-validation requires --emit-ir");
        std::process::exit(1);
    }
}

/// Structural validation rules (DD-level rejections of unsupported bash
/// constructs: heredocs, export/declare, flat map literals, …), in batches.
/// Exits the process on the first failing batch. Runs before command
/// resolution so a rejected construct surfaces its own diagnostic rather than
/// a spurious SB4032 on the tokens it leaves behind.
///
/// It also gives each capture its one-producer carrier (DD#139), once SB5113
/// has refused every other shape, so the later batch and every later pass see
/// a capture as one producer.
fn run_structural_checks(
    input: &str,
    program: &mut crate::ir::Program,
    regex_syntax: regex_validate::Syntax,
) {
    // Naming guards precede checks that assume each name has one meaning.
    // A naming violation is logically prior to every semantic check: once a
    // program binds `status`, the DD#125 desugar reads a bare `status` in
    // `$(( … ))` as the intrinsic, and the SB5012 availability error that
    // follows is an artifact of the author's own clash, not a second fault.
    // Reporting the cause alone is the same judgement the heredoc batch
    // below makes for a heredoc's cascade.
    //
    // `CommandTargets` deliberately stays in the later batch — see
    // `ReservedScope`.
    let mut reserved = validate::check_reserved_names(
        program,
        validate::ReservedScope::Bindings,
        &bindings::SourceNames::default(),
    );
    reserved.extend(validate::check_duplicate_function_definitions(program));
    // SB5080: a `for` variable or `attest` binder named `A`..`E` or `args`.
    // The resolver localises neither (they are not local names), so a later
    // pass would read such a binder as the slot or argument array it shadows.
    reserved.extend(validate::check_reserved_input_binders(program));
    exit_on_diagnostics(input, &reserved);
    // SB5002 alone: a heredoc's leaked body lines would otherwise be reported
    // as the faults they provoke (see `validate::check_heredocs`).
    exit_on_diagnostics(input, &validate::check_heredocs(program));
    // DD#139: refuse every capture that is not one producer, then narrow.
    exit_on_diagnostics(input, &capture::check(program));
    capture::convert(program);
    let mut vdiags = validate::validate(program, regex_syntax);
    vdiags.extend(validate::check_malformed_sed(program));
    vdiags.extend(validate::check_subscript_index(program));
    // DD#99: a source-level `echo -n` is retired. This is a language-surface
    // rule, so it runs with the structural checks — crucially BEFORE
    // `desugar_write`, which synthesises exactly that form internally.
    vdiags.extend(validate::check_echo_no_flags(program));
    exit_on_diagnostics(input, &vdiags);
    // SB5056 and SB5017/SB5018 judge reads by source name, before bindings.
    // They follow `validate()`'s batch because the read walk relies on its
    // SB4020 and SB5007 to keep a write out of `$(( … ))` and out of a
    // `(( … ))` test's operands.
    let mut reads = validate::check_discard_reads(program);
    reads.extend(validate::check_rejected_reads(program));
    exit_on_diagnostics(input, &reads);
}

/// Report a failing batch and stop.
fn exit_on_diagnostics(input: &str, diags: &[diagnostic::Diagnostic]) {
    if !diags.is_empty() {
        print_diags(input, diags);
        std::process::exit(1);
    }
}

/// DD#82: `--no-taint-cst` (and the stronger `--no-taint`) disable the CST
/// (front-end) taint pass — a supported bypass, and the switch that lets the
/// SSA taint backstop be exercised in isolation.
fn cst_taint_disabled(flags: &[&str]) -> bool {
    flags.contains(&"--no-taint") || flags.contains(&"--no-taint-cst")
}

/// DD#82: run the SSA taint backstop unless `--no-taint` disabled it. Exits
/// the process on a rejection. Kept as its own function so `compile_native`
/// stays flat (complexity gate).
fn run_ssa_taint_gate(input: &str, prepared: &mut PreparedProgram, flags: &[&str]) {
    if ssa_taint_disabled(flags) {
        prepared.validation.ssa_taint = Some(TaintEnforcement::Bypassed);
        return;
    }
    let ssa = &prepared.ssa;
    let taint_ices = ssa_taint::verify_ssa_taint(ssa);
    if !taint_ices.is_empty() {
        for ice in &taint_ices {
            eprintln!("{}: {}", input, ssa.source_names.restore(ice));
        }
        std::process::exit(1);
    }
    prepared.validation.ssa_taint = Some(TaintEnforcement::Enforced);
}

/// DD#82: `--no-taint` disables ALL taint checking (both the CST front-end
/// pass and the SSA backstop) — the full escape hatch.
fn ssa_taint_disabled(flags: &[&str]) -> bool {
    flags.contains(&"--no-taint")
}

/// Check ERR writes and signal-entry taint against prepared native SSA.
fn check_terminal_or_exit(
    input: &str,
    ssa: &ssa::SsaProgram,
    analysis: &validate::TaintAnalysis,
    source_taint: TaintEnforcement,
) {
    let mut errors = terminal::check_err(ssa);
    if source_taint == TaintEnforcement::Enforced {
        errors.extend(analysis.check_signal_entries(&ssa_taint::signal_entries(ssa)));
    }
    if !errors.is_empty() {
        restore_diagnostics(&mut errors, &ssa.source_names);
        print_diags(input, &errors);
        std::process::exit(1);
    }
}

/// Const writes, taint, positional, argv-splat, and type checks. Run after
/// resolution so the taint pass classifies on the resolved exec form, and on
/// the bound program so every local carries its scope.
fn run_semantic_checks(
    input: &str,
    program: &crate::ir::Program,
    source_taint: TaintEnforcement,
    names: &bindings::SourceNames,
) -> (
    type_check::CheckedTypes,
    SemanticAnalysis,
    bindings::BindingFacts,
) {
    // SB4044 sits outside the taint switch: a const write is no taint
    // question, and `--no-taint` must not carry one into lowering, where
    // `VersionState::define` asserts it never arrives.
    let (bindings, mut tdiags) = validate::check_binding_facts(program, names);
    let mut taint_analysis = validate::check_taint(program, &bindings.scratch, &names.discards());
    if source_taint == TaintEnforcement::Enforced {
        tdiags.append(&mut taint_analysis.diagnostics);
    }
    tdiags.extend(validate::check_positionals(program, names));
    tdiags.extend(validate::check_dollar_at(program));
    tdiags.extend(validate::check_argv_splat(program, names));
    tdiags.extend(validate::check_undeclared_reads(program));
    tdiags.extend(validate::check_len_operands(program));
    tdiags.extend(validate::check_join_form(program));
    tdiags.extend(validate::check_operand_spelling(program, names));
    tdiags.extend(validate::check_fill_target(program));
    tdiags.extend(validate::check_collection_scalar_read(program, names));
    tdiags.extend(validate::check_scalar_subscript(program, names));
    tdiags.extend(validate::check_collection_splat_operands(program));
    tdiags.extend(validate::check_scalar_splat(program, names));
    tdiags.extend(validate::check_unbound_inputs(names));
    tdiags.extend(validate::check_collection_slots(program));
    tdiags.extend(validate::check_collection_args(program));
    tdiags.extend(validate::check_arg_calls(program));
    tdiags.extend(validate::check_elide_positions(program));
    tdiags.extend(validate::check_args_immutable(program));
    // SB5092 (DD#125) / SB4019 (DD#58), the *command out-param* half. Sits
    // in this batch, not with the binding half in `run_structural_checks`,
    // because it reads a name out of a shape an earlier check may already
    // have rejected — `read -a arr -d :` is SB5057, and the read-target
    // extractor hands back the `-d` flag's argument `:`. From the earlier
    // batch it masked the arity error entirely and asked the user to rename a
    // delimiter. This program is bound, so `names` restores local spellings.
    tdiags.extend(validate::check_reserved_names(
        program,
        validate::ReservedScope::CommandTargets,
        names,
    ));
    let mut semantics = SemanticAnalysis {
        taint: taint_analysis,
        loop_controls: validate::check_loop_control_context(program),
    };
    tdiags.append(&mut semantics.loop_controls.diagnostics);
    tdiags.extend(validate::check_readline_arity(program));
    tdiags.extend(validate::check_match_arity(program));
    tdiags.extend(validate::check_argv_form(program));
    tdiags.extend(validate::check_declaration_splats(program));
    tdiags.extend(validate::check_assign_value_shape(program));
    tdiags.extend(validate::check_attest_predicate_code(program));
    if !tdiags.is_empty() {
        restore_diagnostics(&mut tdiags, names);
        print_diags(input, &tdiags);
        std::process::exit(1);
    }

    (
        type_check_or_exit(input, program, names),
        semantics,
        bindings,
    )
}

/// Type check, including shape rules that need inferred collection slots.
/// Split out of `run_semantic_checks` so that function stays a flat list of passes.
fn type_check_or_exit(
    input: &str,
    program: &crate::ir::Program,
    names: &bindings::SourceNames,
) -> type_check::CheckedTypes {
    let mut diagnostics = match type_check::type_check(program) {
        Ok(types) => return types,
        Err(errors) => errors,
    };
    restore_diagnostics(&mut diagnostics, names);
    print_diags(input, &diagnostics);
    std::process::exit(1);
}

/// Run the AST→SSA transform **once** for the whole compile, exit on its
/// compile-error diagnostics (SB4016/17/18/…), and hand the SSA back for
/// reuse by the taint gate and codegen.
///
/// There used to be three of these per native compile: this one discarded the
/// SSA and kept the diags, `compile_native` discarded the diags and kept the
/// SSA, and `codegen::compile_to_object` re-parsed the source and built a
/// third. That is ~a quarter of native compile time spent recomputing an
/// identical result, and it meant the taint gate and codegen ran on different
/// SSA objects with nothing forcing them to agree (journal 348).
///
/// Runs before `maybe_emit_alt_output` so the alt-output backends reject
/// exactly the programs native does.
fn transform_or_exit(input: &str, source: &CheckedSource) -> crate::ssa::SsaProgram {
    let (ssa, diags) = transform::ir_to_ssa_typed(
        &source.bound,
        &source.types,
        &source.binding_facts,
        &source.functions,
        &source.globals,
        &source.source_fds,
        &source.commands,
        &source.names,
    );
    if !diags.is_empty() {
        for d in &diags {
            eprintln!("{}:{}", input, source.names.restore(d));
        }
        std::process::exit(1);
    }
    ssa
}

/// A terminal "emit an alternative output and exit" mode.
#[derive(Clone, Copy)]
enum AltOutput {
    Ir,
    C,
    Manifest,
}

/// The terminal mode requested, if any. `native::check_mode_flags` refuses a
/// second one, so note admission and the output cannot disagree.
fn alt_output(flags: &[&str]) -> Option<AltOutput> {
    if flags.contains(&"--emit-ir") {
        Some(AltOutput::Ir)
    } else if flags.contains(&"--emit-c") {
        Some(AltOutput::C)
    } else if flags.contains(&"--manifest") {
        Some(AltOutput::Manifest)
    } else {
        None
    }
}

/// Handle the terminal "emit an alternative output and exit" flags
/// (`--emit-ir`, `--emit-c`, `--manifest`). Returns `true` if one
/// fired (caller should return); `false` if none matched (caller
/// proceeds to native codegen).
fn maybe_emit_alt_output(input: &str, flags: &[&str], prepared: &mut PreparedProgram) -> bool {
    match alt_output(flags) {
        Some(AltOutput::Ir) => emit_ir_to_stdout(input, flags, prepared),
        Some(AltOutput::C) => emit_c_to_stdout(input, flags, prepared),
        Some(AltOutput::Manifest) => print!("{}", manifest_text(&prepared.source.commands)),
        None => return false,
    }
    true
}

/// `--emit-ir`: the inert JSON capture (DD#104), after the SSA taint backstop.
/// Native binaries do not embed it (DD#109).
fn emit_ir_to_stdout(input: &str, flags: &[&str], prepared: &mut PreparedProgram) {
    run_ssa_taint_gate(input, prepared, flags);
    print!("{}", emit_ir::emit_ir(prepared));
}

/// `--emit-c`: lower to SSA, emit C source to stdout. The C oracle
/// (notes/tasks/add-c-oracle.md). gcc-compiled output of this C
/// linked against libsash_rt.a is a differential oracle against
/// Cranelift-compiled output of the same SSA — any disagreement
/// is a bug somewhere in the compiler.
fn emit_c_to_stdout(input: &str, flags: &[&str], prepared: &mut PreparedProgram) {
    // DD#82: the SSA taint backstop runs here too. It is the *second* layer —
    // the CST pass normally rejects first — but `--no-taint-cst` disables that
    // one, and the backstop also covers documented CST gaps (see the note at
    // validate.rs:2569). Omitting it here left `--emit-c` with no taint
    // enforcement whatsoever under `--no-taint-cst`: `x=$(getenv HOME); echo $x`
    // compiled and printed the value, where native exits 1. The c backend is
    // also the differential oracle, so it has to run the same gates or the
    // comparison is between two different compilers.
    run_ssa_taint_gate(input, prepared, flags);
    print!("{}", emit_c::emit_c(&prepared.ssa));
}

/// `--extract <binary> [source|manifest]`: dump one embedded artifact
/// section from a compiled binary. The section defaults to `source`, so the
/// DD#45 spelling `--extract <binary>` keeps its original meaning.
fn dump_sash_source(args: &[String]) {
    if args.len() < 3 {
        eprintln!("{USAGE}");
        std::process::exit(1);
    }
    let binary_path = &args[2];
    let which = extract_section(&collect_cli_args(&args[2..]));
    match which {
        "source" | "manifest" => {}
        "ir" => {
            eprintln!(
                "sash: --extract: binaries do not embed IR (DD#109); \
                 run `sash --emit-ir` on the extracted source"
            );
            std::process::exit(1);
        }
        other => {
            eprintln!("sash: --extract: unknown section `{other}` (expected source or manifest)");
            std::process::exit(1);
        }
    }
    let data = std::fs::read(binary_path).unwrap_or_else(|e| {
        eprintln!("sash: {}: {}", binary_path, e);
        std::process::exit(1);
    });
    match read_artifact_section(&data, which) {
        Ok(source) => print!("{source}"),
        Err(msg) => {
            eprintln!("sash: {binary_path}: {msg}");
            std::process::exit(1);
        }
    }
}

/// The optional section operand after `--extract <binary>`. Anything else
/// there is refused; trailing options and operands used to be ignored.
fn extract_section<'a>(acc: &CliAccum<'a>) -> &'a str {
    print_help_if_asked(&acc.flags);
    let modes: Vec<&str> = std::iter::once("--extract")
        .chain(acc.flags.iter().copied())
        .collect();
    native::check_mode_flags(&modes).unwrap_or_else(native_error);
    reject_converter_flags(&acc.flags);
    reject_unrecognized_flags(&acc.flags);
    let operand_flag = [("-o", &acc.output_paths), ("-c", &acc.inline_sources)]
        .into_iter()
        .find_map(|(flag, values)| (!values.is_empty()).then_some(flag));
    if let Some(flag) = acc.flags.first().copied().or(operand_flag) {
        eprintln!("sash: {flag} cannot be used with --extract");
        std::process::exit(1);
    }
    match acc.positional[..] {
        [] => "source",
        [section] => section,
        [_, extra, ..] => {
            eprintln!("sash: --extract: unexpected operand '{extra}'");
            std::process::exit(1);
        }
    }
}

/// Read one embedded artifact's section body out of an object-file image.
///
/// An unreadable section reports the underlying error rather than claiming
/// the section is absent, which is what the previous loop did.
fn read_artifact_section(image: &[u8], artifact: &str) -> Result<String, String> {
    use object::read::{Object, ObjectSection};
    let section = format!(".sash_{artifact}");
    let obj =
        object::read::File::parse(image).map_err(|e| format!("not a valid object file: {e}"))?;
    let Some(found) = obj.sections().find(|s| s.name() == Ok(section.as_str())) else {
        if empty_artifact(&obj, artifact)? {
            return Ok(String::new());
        }
        return Err(format!("no {section} section found"));
    };
    let body = found
        .data()
        .map_err(|e| format!("{section}: unreadable: {e}"))?;
    std::str::from_utf8(body)
        .map(str::to_owned)
        .map_err(|e| format!("{section}: invalid UTF-8: {e}"))
}

/// The linker drops an empty source or manifest section. The binary's
/// artifact index says which it embeds; an older output without one is
/// identified by its source. A broken index is reported, never read as
/// naming nothing.
fn empty_artifact(obj: &object::read::File<'_>, artifact: &str) -> Result<bool, String> {
    use object::read::{Object, ObjectSection};
    let Some(index) = obj.section_by_name(codegen::ARTIFACT_INDEX) else {
        return Ok(obj.section_by_name(".sash_source").is_some());
    };
    let names = index
        .data()
        .map_err(|e| format!("{}: unreadable: {e}", codegen::ARTIFACT_INDEX))?;
    Ok(names
        .split(|&byte| byte == b'\n')
        .any(|name| name == artifact.as_bytes()))
}

struct ParsedCli<'a> {
    flags: Vec<&'a str>,
    output_path: Option<&'a str>,
    inline_source: Option<&'a str>,
    input: &'a str,
    native: Option<native::Options>,
}

#[derive(Default)]
struct CliAccum<'a> {
    flags: Vec<&'a str>,
    positional: Vec<&'a str>,
    output_paths: Vec<&'a str>,
    inline_sources: Vec<&'a str>,
}

fn parse_cli_args(args: &[String]) -> ParsedCli<'_> {
    let acc = collect_cli_args(args);
    check_flags(&acc.flags);
    refuse_repeated_operands(&acc);
    refuse_extra_inputs(&acc);
    if let Some(path) = acc.flags.iter().find_map(|f| f.strip_prefix("--sysroot=")) {
        check_sysroot(path);
    }
    ParsedCli {
        native: native::Options::parse(&acc.flags).unwrap_or_else(native_error),
        input: resolve_input(&acc.positional, acc.inline_sources.first().copied()),
        flags: acc.flags,
        output_path: acc.output_paths.first().copied(),
        inline_source: acc.inline_sources.first().copied(),
    }
}

/// A second `-o` or `-c` used to replace the first without a word.
fn refuse_repeated_operands(acc: &CliAccum<'_>) {
    for (flag, values) in [("-o", &acc.output_paths), ("-c", &acc.inline_sources)] {
        if values.len() > 1 {
            eprintln!("sash: {flag} may only be supplied once");
            std::process::exit(1);
        }
    }
}

/// One input: a file operand or `-c`. Any other operand used to be ignored,
/// and beside `-c` the inline text compiled while diagnostics named the file.
fn refuse_extra_inputs(acc: &CliAccum<'_>) {
    let files = if acc.inline_sources.is_empty() { 1 } else { 0 };
    if let Some(extra) = acc.positional.get(files) {
        eprintln!("sash: unexpected operand '{extra}'");
        eprintln!("{USAGE}");
        std::process::exit(1);
    }
}

fn collect_cli_args(args: &[String]) -> CliAccum<'_> {
    let mut acc = CliAccum::default();
    let mut i = 1;
    while i < args.len() {
        i += take_cli_arg(args, i, &mut acc);
    }
    acc
}

/// Consume the argument at `i`, returning how many tokens it used — 2 for an
/// option that takes an operand, 1 otherwise.
fn take_cli_arg<'a>(args: &'a [String], i: usize, acc: &mut CliAccum<'a>) -> usize {
    match args[i].as_str() {
        "-o" => {
            acc.output_paths.push(cli_operand(args, i, "-o"));
            2
        }
        "-c" => {
            acc.inline_sources.push(cli_operand(args, i, "-c"));
            2
        }
        "-h" => {
            acc.flags.push("--help");
            1
        }
        s if s.starts_with("--") => {
            acc.flags.push(s);
            1
        }
        s => {
            acc.positional.push(s);
            1
        }
    }
}

/// The operand of `-o` / `-c`. A missing `-o` operand used to be silently
/// ignored, so `sash f.sash -o` compiled to the default path and exited 0.
fn cli_operand<'a>(args: &'a [String], i: usize, flag: &str) -> &'a str {
    match args.get(i + 1) {
        Some(v) => v.as_str(),
        None => {
            eprintln!("sash: '{flag}' needs an operand");
            eprintln!("{USAGE}");
            std::process::exit(1);
        }
    }
}

fn resolve_input<'a>(positional: &[&'a str], inline_source: Option<&str>) -> &'a str {
    match positional.first() {
        Some(f) => f,
        None if inline_source.is_some() => "-c",
        None => {
            eprintln!("{USAGE}");
            std::process::exit(1);
        }
    }
}

fn read_source(input: &str, inline_source: Option<&str>) -> String {
    if let Some(src) = inline_source {
        src.to_string()
    } else {
        std::fs::read_to_string(input).unwrap_or_else(|e| {
            eprintln!("sash: {}: {}", input, e);
            std::process::exit(1);
        })
    }
}

fn print_diags(input: &str, diags: &[diagnostic::Diagnostic]) {
    for d in diags {
        eprintln!(
            "{}:{}:{}: error [{}] {}",
            input, d.line, d.col, d.code, d.message
        );
    }
}

fn restore_diagnostics(diags: &mut [diagnostic::Diagnostic], names: &bindings::SourceNames) {
    for diag in diags {
        diag.message = names.restore(&diag.message);
    }
}

/// `--manifest`: emit one path per line for every external dependency.
///
/// The shared source resolver records command heads and replacing-exec targets,
/// including unused bodies, independently of native visits and reachability.
fn manifest_text(commands: &resolve::ResolvedCommands) -> String {
    let mut text = String::new();
    for dep in &commands.external_deps {
        text.push_str(dep);
        text.push('\n');
    }
    text
}

/// Default path: type-check, taint-verify, codegen, and link a static ELF.
/// Where a native build writes its binary: an explicit `-o`, `a.out` for
/// `-c`, else the source name with its shell suffix dropped.
fn native_output_path(input: &str, output_path: Option<&str>, is_inline: bool) -> String {
    if let Some(p) = output_path {
        return p.to_string();
    }
    if is_inline {
        return "a.out".to_string();
    }
    input
        .strip_suffix(".sh")
        .or_else(|| input.strip_suffix(".bash"))
        .unwrap_or(&format!("{}.out", input))
        .to_string()
}

fn native_error<T>(message: String) -> T {
    eprintln!("sash: {message}");
    std::process::exit(1);
}

fn compile_native(
    input: &str,
    source: &str,
    prepared: &mut PreparedProgram,
    parsed: &ParsedCli<'_>,
) {
    let output = native_output_path(input, parsed.output_path, parsed.inline_source.is_some());
    let options = parsed
        .native
        .as_ref()
        .expect("native mode has target options");
    run_ssa_taint_gate(input, prepared, &parsed.flags);
    let manifest = manifest_text(&prepared.source.commands);
    let runtime = options.runtime_path().unwrap_or_else(native_error);
    let isa = options.target.isa().unwrap_or_else(native_error);

    let ssa = &prepared.ssa;
    let embedded = codegen::Embedded {
        source,
        manifest: &manifest,
    };
    let obj_bytes = match codegen::compile_to_object(ssa, embedded, isa) {
        Ok(bytes) => bytes,
        Err(diags) => {
            for d in &diags {
                eprintln!("{}:{}", input, ssa.source_names.restore(d));
            }
            std::process::exit(1);
        }
    };
    options
        .link(&obj_bytes, &runtime, std::path::Path::new(&output))
        .unwrap_or_else(native_error);

    println!("sash: {} -> {} (static binary)", input, output);
}

/// Facts about `unsquashfs -ll` output format that no spec can reach.
///
/// `spec/cli.sh` `sq.1`-`sq.15` resolve real commands against a real image
/// and cover the rest of this parser. They cannot cover a path containing a
/// space: a command head with a space in it is rejected by SB5011 long before
/// resolution, so the listing line can never be the thing under test. The
/// sample lines below are verbatim `unsquashfs -ll` output.
#[cfg(test)]
mod invariant_tests {
    use super::*;

    fn parse(line: &str) -> (String, SquashEntry) {
        parse_squashfs_line(line).expect("line should parse")
    }

    #[test]
    fn path_may_contain_a_space() {
        let (path, entry) =
            parse("-rwxr-xr-x dg/dg                 39256 2026-10-09 22:21 squashfs-root/my tool");
        assert_eq!(
            path, "/my tool",
            "the name is not the last whitespace field"
        );
        assert_eq!(entry.facts.kind, FileKind::Regular);
        assert!(entry.facts.is_executable());
    }

    #[test]
    fn device_size_column_is_two_fields() {
        // `1,  5` where every other line carries a single size. A parser that
        // counts columns reads the path from the wrong place on this line.
        let (path, entry) =
            parse("crw-rw-rw- root/root             1,  5 2026-10-09 22:16 squashfs-root/dev/zero");
        assert_eq!(path, "/dev/zero");
        assert_eq!(entry.facts.kind, FileKind::Other);
        assert!(!entry.facts.is_executable(), "a device is not a program");
    }

    #[test]
    fn symlink_target_is_split_off() {
        let (path, entry) = parse(
            "lrwxrwxrwx dg/dg                    15 2026-10-09 22:18 squashfs-root/usr/bin/good -> ../lib/realtool",
        );
        assert_eq!(path, "/usr/bin/good");
        assert_eq!(entry.link.as_deref(), Some("../lib/realtool"));
    }

    #[test]
    fn an_arrow_in_a_regular_file_name_is_not_a_target() {
        // Only a mode string starting with `l` makes " -> " a separator; a
        // regular file is free to have one in its name.
        let (path, entry) =
            parse("-rw-r--r-- dg/dg                    7 2026-10-09 22:21 squashfs-root/a -> b");
        assert_eq!(path, "/a -> b");
        assert_eq!(entry.link, None);
    }

    #[test]
    fn the_image_root_itself_is_not_an_entry() {
        assert!(
            parse_squashfs_line(
                "drwxrwxr-x dg/dg                   124 2026-10-09 22:16 squashfs-root"
            )
            .is_none(),
            "the root would key the empty path"
        );
    }

    #[test]
    fn setuid_case_decides_the_execute_bit() {
        let (_, upper) =
            parse("-rwSr--r-- dg/dg                 39256 2026-10-09 22:16 squashfs-root/x");
        let (_, lower) =
            parse("-rwsr-xr-x dg/dg                 39256 2026-10-09 22:21 squashfs-root/y");
        assert_eq!(upper.facts.mode, 0o644, "uppercase S holds no execute bit");
        assert_eq!(lower.facts.mode, 0o755, "lowercase s holds one");
    }

    #[test]
    fn a_malformed_mode_string_does_not_panic() {
        // `triple_bits` indexes bytes 1..10, so a short mode string would be
        // an out-of-bounds panic — the compiler crashing on whatever an
        // `unsquashfs` we do not control decided to print. The guard turns
        // that into "no permissions", which cannot be mistaken for runnable.
        let (path, entry) = parse("x dg/dg 1 2026-10-09 22:21 squashfs-root/odd");
        assert_eq!(path, "/odd");
        assert_eq!(entry.facts.mode, 0, "an unreadable mode grants nothing");
        assert!(!entry.facts.is_executable());
    }

    #[test]
    fn dotdot_cannot_climb_past_the_root() {
        // The kernel clamps here; a `pop` on an empty component list has to
        // do the same, or a target of `../..` would escape the image.
        assert_eq!(normalize_path("/../../etc/passwd"), "/etc/passwd");
        assert_eq!(normalize_path("/usr/bin/../lib/x"), "/usr/lib/x");
        assert_eq!(normalize_path("/./a//b/"), "/a/b");
    }

    /// `squashfs_listing` hands back a cache `check_sysroot` has already
    /// primed. It used to re-read the image when the cache missed — code that
    /// could not run, because `check_flags` primes for the same `--sysroot`
    /// string `root_path_facts` later asks about, and a second unreachable
    /// copy of a read is how a fix lands on one copy and misses the other.
    ///
    /// The spec suite cannot test this: it can only run `sash`, and every way
    /// of reaching the listing goes through the priming. So reach past the
    /// CLI and ask for an image the cache does not hold. The panic IS the
    /// claim that the invariant still holds; if this stops panicking, a path
    /// to the listing has appeared that does not prime, which is the finding.
    #[test]
    fn listing_requires_the_cache_to_be_primed() {
        let caught = std::panic::catch_unwind(|| {
            drop(super::squashfs_listing(
                "/no_such_image_for_this_test.squashfs",
            ));
        });
        let err = caught.expect_err("an unprimed listing must not be answered");
        let msg = err
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| err.downcast_ref::<&str>().map(|s| s.to_string()))
            .unwrap_or_default();
        assert!(
            msg.contains("check_sysroot primes"),
            "the panic must name the invariant that guarantees it, got: {msg}"
        );
    }
}

#[cfg(test)]
mod prepared_program_tests {
    use super::*;

    const LOOP_DESTINATIONS: &str = r#"int index=0
for ((index=0; index<3; index+=1)) {
    for word in a b {
        echo "$index:$word"
        if ((index == 0)) {
            continue 2
        }
        if ((index == 1)) {
            break 2
        }
        continue
    }
}
echo "after=$index"
for ((;;)) {
    break
}
while break; true {
    echo missed
}
for item in one two {
    echo "$item"
    while true {
        continue 999999999999999999999999999999
    }
}
while true {
    break
}
until false {
    break
}
"#;

    const LOOP_BODIES: &str = r#"fn bounded {
    for word in a b {
        echo "$word"
        continue 999999999999999999999999999999
    }
}
for outer in first second {
    bounded
    str captured=$(bounded)
    echo "$outer:$captured"
    break
}
EXIT {
    for final in z {
        echo "$final"
        break
    }
}
fn unused {
    for local in unused {
        echo "$local"
        break
    }
}
unused
"#;

    const INTRINSIC_RESULTS: &str = r#"str missing=$(- getenv SASH_CPP_RESULT_MISSING)
str fallback=$(getenv SASH_CPP_RESULT_MISSING fallback)
str argument=$(- arg 1)
str default_arg=$(arg 1 fallback)
echo "${missing:!}|${fallback:!}|${argument:!}|${default_arg:!}"
if present=$(getenv SASH_CPP_RESULT_PRESENT) { echo "present=${present:!}" }
if supplied=$(arg 1) { echo "supplied=${supplied:!}" } else { echo "missing=${supplied:!}" }
str matched=$(- match alphabet '^alpha')
str replaced=$(- sub alphabet '^alpha' A)
str all=$(- gsub aa a b)
str upper=$(toupper mixed)
int length=$(strlen mixed)
echo "$matched|$replaced|$all|$upper|$length"
if matched_if=$(match alphabet '^alpha') { echo "match=$matched_if" }
if replaced_if=$(sub alphabet '^alpha' A) { echo "sub=$replaced_if" }
if all_if=$(gsub aa a b) { echo "gsub=$all_if" }
str directory=$(mkdtemp)
/bin/rmdir "$directory"
if directory_if=$(mkdtemp) { /bin/rmdir "$directory_if" } else { exit 1 }
"#;

    const RESULT_USES: &str = r#"fn number -> int { return 7 }
fn predicate { return 0 }
fn forwarded { return predicate }
fn ordinary { /bin/true body }
fn cleanup { echo cleanup; /bin/true cleanup }
int n=$(number)
ordinary
ordinary
if predicate { echo predicate }
if forwarded { echo forwarded }
- predicate
/bin/true ordinary
- /bin/true discarded
if /bin/true handled { echo handled }
if ! /bin/false negated { echo negated }
if text=$(/bin/echo captured) { echo "${text:!}" }
str discarded=$(- /bin/echo discarded)
echo "${discarded:!} $n"
const path=/dev/null
if [[ -n $path ]] { /bin/true redirect >$path }
ERR { : cleanup; echo err; exit 9 }
fail 0
"#;

    const RESULT_CONTEXTS: &str = r#"fn forwarded { /bin/true body; return /bin/false returned }
if forwarded { echo wrong } else { echo condition }
/bin/false logical || echo logical
if ! /bin/false negated { echo negation }
if /bin/true prefix; /bin/true condition { echo sequence }
int n=0
while /bin/false loop { n+=1 }
for (( ; n < 1 ; n+=1 )) { echo iteration }
if [[ "$(echo inside)" == inside ]] { echo operand }
- forwarded
echo $n
"#;

    fn source_nodes(
        program: &ir::Program,
    ) -> std::collections::HashMap<ir::NodeId, (ir::SourceNodeKind, ir::NodeSource)> {
        let mut nodes = std::collections::HashMap::new();
        program.clone().walk_source_nodes_mut(&mut |kind, source| {
            assert!(nodes.insert(source.id.unwrap(), (kind, *source)).is_none());
        });
        nodes
    }

    fn source_statements(
        program: &ir::Program,
    ) -> std::collections::HashMap<ir::NodeId, ir::Statement> {
        let mut nodes = std::collections::HashMap::new();
        for body in program.bodies() {
            ir::walk_stmt_tree(body, &mut |stmt| {
                assert!(nodes
                    .insert(stmt.source.id.unwrap(), stmt.clone())
                    .is_none());
            });
        }
        nodes
    }

    fn assert_loop_destinations(
        prepared: &PreparedProgram,
        expected: &[(usize, usize, validate::LoopTransferKind)],
    ) {
        let statements = source_statements(&prepared.source.readable);
        let analysis = &prepared.source.semantics.loop_controls;
        assert!(analysis.diagnostics.is_empty());
        let mut actual: Vec<_> = analysis
            .transfers
            .iter()
            .map(|(id, transfer)| {
                let source = &statements[id];
                let target = &statements[&transfer.target.id.unwrap()];
                assert_eq!(transfer.source, source.source);
                assert_eq!(transfer.target, target.source);
                assert!(matches!(
                    target.kind,
                    ir::StmtKind::For(_) | ir::StmtKind::While(_) | ir::StmtKind::CFor(_)
                ));
                (source.span.line, target.span.line, transfer.kind)
            })
            .collect();
        actual.sort_by_key(|(line, _, _)| *line);
        assert_eq!(actual, expected);
    }

    #[test]
    fn prepared_loop_transfers_keep_nested_destinations() {
        use validate::LoopTransferKind::{Break, Continue};
        let prepared = prepare_program("loop-destinations.sb", LOOP_DESTINATIONS, &[]);
        assert_loop_destinations(
            &prepared,
            &[
                (6, 2, Continue),
                (9, 2, Break),
                (11, 3, Continue),
                (16, 15, Break),
                (18, 18, Break),
                (24, 21, Continue),
                (28, 27, Break),
                (31, 30, Break),
            ],
        );
    }

    #[test]
    fn prepared_loop_transfers_keep_body_boundaries_and_function_definitions() {
        use validate::LoopTransferKind::{Break, Continue};
        for flags in [&[][..], &["--no-taint-cst"][..], &["--no-taint"][..]] {
            let prepared = prepare_program("loop-bodies.sb", LOOP_BODIES, flags);
            assert_loop_destinations(
                &prepared,
                &[
                    (4, 2, Continue),
                    (11, 7, Break),
                    (16, 14, Break),
                    (22, 20, Break),
                ],
            );
        }
    }

    #[test]
    fn prepared_result_verdicts_join_the_checked_operations() {
        use ssa::IntrinsicVerdict::{Creation, Match, Presence};
        let prepared = prepare_program("intrinsic-results.sb", INTRINSIC_RESULTS, &[]);
        let statements = source_statements(&prepared.source.readable);
        let operations = &prepared.source.types.operations;
        for operation in operations {
            let stmt = &statements[&operation.source.id.unwrap()];
            assert_eq!(operation.source, stmt.source);
            let ir::StmtKind::Command(command) = &stmt.kind else {
                panic!("this fixture has command operations");
            };
            assert_eq!(
                command.name.kind,
                ir::ExprKind::Literal(operation.name.clone())
            );
        }
        for (name, expected) in [
            ("getenv", vec![Some(Presence), None, Some(Presence)]),
            ("arg", vec![Some(Presence), None, Some(Presence)]),
            ("match", vec![Some(Match), Some(Match)]),
            ("sub", vec![Some(Match), Some(Match)]),
            ("gsub", vec![Some(Match), Some(Match)]),
            ("mkdtemp", vec![Some(Creation), Some(Creation)]),
            ("toupper", vec![None]),
            ("strlen", vec![None]),
        ] {
            let actual: Vec<_> = operations
                .iter()
                .filter(|operation| operation.name == name)
                .map(|operation| operation.intrinsic_verdict)
                .collect();
            assert_eq!(actual, expected, "{name}");
        }
        assert_eq!(
            operations
                .iter()
                .filter(|operation| operation.intrinsic_verdict.is_some())
                .count(),
            12
        );
    }

    fn block_external_checks(block: &ssa::BasicBlock) -> Vec<(usize, bool)> {
        let mut checks = Vec::new();
        let mut origin = block.origin;
        for inst in &block.insts {
            match inst {
                ssa::SsaInst::SourceOrigin(next, _) => origin = *next,
                ssa::SsaInst::Command {
                    kind: ssa::BuiltinCmd::Other,
                    checked,
                    ..
                } => {
                    checks.push((origin.unwrap(), *checked));
                }
                _ => {}
            }
        }
        checks
    }

    fn external_checks(
        program: &ssa::SsaProgram,
        statements: &std::collections::HashMap<ir::NodeId, ir::Statement>,
    ) -> std::collections::HashMap<String, Vec<(usize, bool)>> {
        let mut checks: std::collections::HashMap<_, Vec<_>> = std::collections::HashMap::new();
        for (at, checked) in program.blocks.values().flat_map(block_external_checks) {
            let node = program.origins[at].node.unwrap();
            let ir::StmtKind::Command(command) = &statements[&node.id.unwrap()].kind else {
                panic!("external command source");
            };
            let ir::ExprKind::Literal(label) = &command.args[0].kind else {
                panic!("fixture command label");
            };
            checks.entry(label.clone()).or_default().push((at, checked));
        }
        checks
    }

    fn assert_origin_sources(prepared: &PreparedProgram) {
        let readable = source_nodes(&prepared.source.readable);
        assert_eq!(readable, source_nodes(&prepared.source.bound));
        for (id, node) in prepared.ssa.origins.iter().filter_map(|origin| {
            let node = origin.node.expect("an actual lowering node");
            node.id.map(|id| (id, node))
        }) {
            assert_eq!(readable[&id].1, node);
        }
        for (origin, body) in prepared
            .ssa
            .origins
            .iter()
            .filter_map(|origin| origin.body.map(|body| (origin, body)))
        {
            assert_eq!(origin.node, Some(body.source));
            assert_eq!(origin.result_context, None);
            assert_eq!(
                readable[&body.source.id.unwrap()].0,
                ir::SourceNodeKind::Body
            );
        }
        assert!(!prepared.ssa.redirect_targets.is_empty());
        for origin in prepared.ssa.redirect_targets.keys() {
            let node = prepared.ssa.origins[*origin].node.unwrap();
            assert_eq!(prepared.ssa.origins[*origin].result_context, None);
            assert_eq!(
                readable[&node.id.unwrap()].0,
                ir::SourceNodeKind::Expression
            );
        }
    }

    #[test]
    fn prepared_result_uses_keep_distinct_source_and_lowering_origins() {
        use ssa::ResultContext::{Condition, Negation, Statement};
        let prepared = prepare_program("result-uses.sb", RESULT_USES, &[]);
        assert_origin_sources(&prepared);
        let statements = source_statements(&prepared.source.bound);
        let checks = external_checks(&prepared.ssa, &statements);
        for (label, context, checked, count) in [
            ("ordinary", Statement, true, 1),
            ("discarded", Statement, false, 1),
            ("handled", Condition, false, 1),
            ("negated", Negation, false, 1),
            ("body", Statement, true, 3),
            ("cleanup", Statement, true, 2),
            ("redirect", Statement, true, 1),
        ] {
            let occurrences = &checks[label];
            assert_eq!(occurrences.len(), count, "{label}");
            assert!(occurrences.iter().all(|(_, actual)| *actual == checked));
            assert!(occurrences
                .iter()
                .all(|(at, _)| prepared.ssa.origins[*at].result_context == Some(context)));
            let distinct: std::collections::HashSet<_> =
                occurrences.iter().map(|(origin, _)| origin).collect();
            assert_eq!(distinct.len(), count);
        }
        let discarded = prepared.ssa.origins[checks["discarded"][0].0];
        let parent = prepared.ssa.origins[discarded.parent.unwrap()]
            .node
            .unwrap();
        assert!(matches!(
            statements[&parent.id.unwrap()].kind,
            ir::StmtKind::Suppressed(_)
        ));
        let handled = prepared.ssa.origins[checks["handled"][0].0];
        let parent = prepared.ssa.origins[handled.parent.unwrap()].node.unwrap();
        assert!(matches!(
            statements[&parent.id.unwrap()].kind,
            ir::StmtKind::If(_)
        ));
        let attempts = checks["cleanup"]
            .iter()
            .map(|(origin, _)| {
                let body = prepared.ssa.source_body(Some(*origin)).unwrap();
                let call = prepared.ssa.origins[body].parent.unwrap();
                let node = prepared.ssa.origins[call].node.unwrap();
                &statements[&node.id.unwrap()]
            })
            .filter(
                |stmt| matches!(&stmt.kind, ir::StmtKind::Command(command) if command.best_effort),
            )
            .count();
        assert_eq!(attempts, 1);
        let body = &prepared
            .source
            .bound
            .function_defs()
            .find(|f| f.name == "ordinary")
            .unwrap()
            .body;
        let mut spans: Vec<_> = prepared
            .ssa
            .origins
            .iter()
            .filter(|origin| origin.body.is_some_and(|entry| entry.source == body.source))
            .map(|origin| (origin.span.line, origin.span.col))
            .collect();
        spans.sort();
        assert_eq!(spans, vec![(4, 1), (7, 1), (8, 1)]);
    }

    fn result_contexts_at(
        program: &ssa::SsaProgram,
        source: ir::NodeSource,
    ) -> Vec<ssa::ResultContext> {
        program
            .origins
            .iter()
            .filter(|origin| origin.node == Some(source))
            .filter_map(|origin| origin.result_context)
            .collect()
    }

    #[test]
    fn prepared_result_contexts_retain_consumers_and_body_barriers() {
        use ssa::ResultContext::{Condition, LogicalGuard, Negation, Return, Statement};
        let prepared = prepare_program("result-contexts.sb", RESULT_CONTEXTS, &[]);
        let statements = source_statements(&prepared.source.bound);
        let checks = external_checks(&prepared.ssa, &statements);
        for (label, context, checked) in [
            ("body", Statement, true),
            ("returned", Return, false),
            ("logical", LogicalGuard, false),
            ("negated", Negation, false),
            ("prefix", Statement, true),
            ("condition", Condition, false),
            ("loop", Condition, false),
        ] {
            let sites = &checks[label];
            assert!(!sites.is_empty(), "{label}");
            assert!(sites.iter().all(|(at, check)| {
                prepared.ssa.origins[*at].result_context == Some(context) && *check == checked
            }));
        }
        let returned = prepared
            .source
            .bound
            .function_defs()
            .find(|f| f.name == "forwarded")
            .unwrap()
            .body
            .last()
            .unwrap();
        assert_eq!(
            result_contexts_at(&prepared.ssa, returned.source),
            vec![Statement; 3]
        );
        // A capture in a condition's operand is not itself the condition: its
        // producer's failure aborts like a statement's.
        let producers: Vec<_> = prepared
            .source
            .bound
            .bodies()
            .flatten()
            .flat_map(capture::capture_sources)
            .map(|(_, producer)| producer)
            .collect();
        assert_eq!(producers.len(), 1);
        assert_eq!(
            result_contexts_at(&prepared.ssa, producers[0]),
            vec![Statement]
        );
        let condition = statements
            .values()
            .find_map(|stmt| match &stmt.kind {
                ir::StmtKind::CFor(f) => Some(f.condition.last().unwrap()),
                _ => None,
            })
            .unwrap();
        assert_eq!(
            result_contexts_at(&prepared.ssa, condition.source),
            vec![Condition]
        );
    }

    const CAPTURE_PATHS: &str = r#"fn named { echo "$1" }
fn kernel { /bin/echo kernel }
fn number -> int { echo integer-output; return 7 }
str assigned=$(named assigned)
echo "$assigned"
echo "$(named argument)"
str direct=$(- /bin/echo direct)
attest direct [[ $direct == direct ]]
echo "$direct"
if handled=$(/bin/echo handled) {
    attest handled [[ $handled == handled ]]
    echo "$handled"
}
fn wrap {
    str inner=$(- /bin/echo nested)
    attest inner [[ $inner == nested ]]
    echo "$inner"
}
str nested=$(wrap)
echo "$nested"
str body=$(echo body | /bin/cat)
attest body [[ $body == body ]]
echo "$body"
str redirected=$(- /bin/echo redirected 17>/dev/null)
attest redirected [[ $redirected == redirected ]]
echo "$redirected"
str named_kernel=$(kernel)
attest named_kernel [[ $named_kernel == kernel ]]
echo "$named_kernel"
str optimized=$(echo optimized)
echo "$optimized"
str upper=$(toupper mixed)
int result=$(number)
echo "$upper $result"
str lookup=$(getenv SASH_CPP_CAPTURE_FALLBACK fallback)
attest lookup [[ $lookup == fallback ]]
echo "$lookup"
"#;

    // `early`'s template is lowered before `later` is defined, so it judges
    // `$(relay)` pure; its live calls see `later`'s external.
    const REPEATED_CAPTURE: &str = r#"fn relay { later }
fn early {
    str captured=$(relay)
    attest captured [[ $captured == late ]]
    echo "$captured"
}
fn later { /bin/echo late }
early
early
"#;

    const OUTPUT_WITNESSES: &str = r#"fn buffered { echo buffer }
fn relay { return buffered }
fn file_source { /bin/echo from-file < /dev/null }
str one=$(buffered)
str two=$(buffered)
str relay_one=$(relay)
str relay_two=$(relay)
str redirected=$(buffered 17>/dev/null)
str rerouted=$(buffered 18>/dev/null)
str opened=$(file_source)
attest opened [[ $opened == from-file ]]
str empty=$(</dev/null)
attest empty [[ $empty == '' ]]
str argument=$(arg 1 fallback)
attest argument [[ $argument == fallback ]]
echo "$one $two $relay_one $relay_two ${redirected:!} ${rerouted:!} $opened"
echo "[$empty] $argument"
"#;

    const INPUT_CONTEXTS: &str = r#"fn shared { /bin/echo owned }
fn pass { /bin/cat }
fn collect {
    /bin/cat | while readline local { echo "${local:!}" }
}
fn hidden_reader { if readline hidden { echo "${hidden:!}" } }
array raw
argv raw
if [[ -n "${raw[0]:!}" ]] { echo args }
str first=$(shared)
echo "${first:!}"
shared | pass | while readline piped {
    str nested=$(hidden_reader)
    echo "${piped:!}[${nested:!}]"
}
if readline opened </dev/null { echo "${opened:!}" }
str last=$(pass </dev/null)
echo "[${last:!}]"
collect </dev/null
"#;

    const SOURCE: &str = r#"
fn count -> int { return 7 }
fn sum -> int { return $(( A[0] + (count) )) }
fn tell { str word=$1; echo "$word" 7>/dev/null }
fn unused_descriptors { echo inert 19>&17; close 37 }
int array numbers=(2)
int total=$(sum =numbers)
tell "$total"
fn nest { str inner=$(- /bin/echo nested 31>/dev/null); attest inner [[ $inner == nested ]]; echo "$inner" }
str captured=$(nest)
const frozen=stable
echo "$captured $frozen"
str value=global
EXIT { echo "$value" >&1 }
ERR { echo "${value:!}" 23>/dev/null }
"#;

    /// `text` plus a call to its one uncalled function. A full preparation
    /// rejects that function (SB5116); `prepare_source` still walks the
    /// uncalled body, which the source-only assertions pin.
    fn calling(text: &str, function: &str) -> String {
        format!("{text}{function}\n")
    }

    struct CaptureSite<'a> {
        block: ssa::BlockId,
        source: &'a ssa::CaptureSource,
        route: &'static str,
    }

    fn capture_sites(program: &ssa::SsaProgram) -> Vec<CaptureSite<'_>> {
        program
            .blocks
            .values()
            .flat_map(|block| {
                block.insts.iter().filter_map(|inst| {
                    let (source, route) = match inst {
                        ssa::SsaInst::CaptureStart {
                            source,
                            buffered: true,
                            ..
                        } => (source, "buffer"),
                        ssa::SsaInst::CaptureStart {
                            source,
                            buffered: false,
                            ..
                        } => (source, "kernel"),
                        ssa::SsaInst::Pipeline {
                            capture: ssa::PipelineCapture::Value { source, .. },
                            ..
                        } => (source, "pipe"),
                        _ => return None,
                    };
                    Some(CaptureSite {
                        block: block.id,
                        source,
                        route,
                    })
                })
            })
            .collect()
    }

    fn capture_nodes(program: &ir::Program) -> Vec<ir::NodeSource> {
        let mut nodes = Vec::new();
        for stmt in program.bodies().flatten() {
            ir::walk_all_exprs(stmt, &mut |expr| {
                if matches!(expr.kind, ir::ExprKind::CommandSubstitution(_)) {
                    nodes.push(expr.source);
                }
            });
        }
        nodes
    }

    fn capture_owner(program: &ssa::SsaProgram, site: &CaptureSite<'_>) -> Option<ir::NodeSource> {
        let origin = site.source.origin.expect("actual lowering origin");
        program
            .source_body(Some(origin))
            .map(|body| program.origins[body].body.unwrap().source)
    }

    fn file_nodes(program: &ir::Program) -> Vec<ir::NodeSource> {
        let mut nodes = Vec::new();
        for stmt in program.bodies().flatten() {
            ir::walk_all_exprs(stmt, &mut |expr| {
                if matches!(expr.kind, ir::ExprKind::SlurpFile(_)) {
                    nodes.push(expr.source);
                }
            });
        }
        nodes
    }

    #[test]
    fn prepared_capture_sites_join_sources_to_actual_transport() {
        let prepared = prepare_program("capture-paths.sb", CAPTURE_PATHS, &[]);
        let nodes = capture_nodes(&prepared.source.readable);
        assert_eq!(nodes, capture_nodes(&prepared.source.bound));
        assert!(nodes.iter().all(|node| node.id.is_some()));
        // `wrap`'s own template lowering never runs; only its inlined call
        // does (journal 047 pins the template's separate site).
        let live = prepared.ssa.reachable_from(&[prepared.ssa.entry]);
        let sites: Vec<_> = capture_sites(&prepared.ssa)
            .into_iter()
            .filter(|site| live.contains(&site.block))
            .collect();
        assert_eq!(sites.len(), 10);
        let wrap = prepared
            .source
            .readable
            .function_defs()
            .find(|f| f.name == "wrap")
            .unwrap();
        let expected = [
            "buffer", "buffer", "pipe", "pipe", "pipe", "buffer", "kernel", "kernel", "kernel",
            "buffer", "", "", "",
        ];
        assert_eq!(nodes.len(), expected.len());
        for (index, (node, route)) in nodes.iter().zip(expected).enumerate() {
            let matched: Vec<_> = sites
                .iter()
                .filter(|site| site.source.node == Some(*node))
                .collect();
            if route.is_empty() {
                assert!(matched.is_empty(), "direct value is not a storage capture");
                continue;
            }
            assert_eq!(matched.len(), 1, "source capture {index}");
            let site = matched[0];
            assert_eq!(site.route, route, "source capture {index}");
            let owner = capture_owner(&prepared.ssa, site);
            assert_eq!(
                owner,
                (index == 4).then_some(wrap.body.source),
                "capture owner"
            );
        }
    }

    #[test]
    fn prepared_stage_redirects_retain_actual_timing_and_parent_spills() {
        use ssa::StageRedirectTiming::{AfterArguments, BeforeArguments};
        let source = r#"str path=""
const stable=global.out
array paths=(late.out)
: | /bin/echo early >literal.out 2>&1
: | /bin/echo scalar >${path:-scalar.out}
: | /bin/echo late >${paths[$((0))]:-late.out}
if [[ -n $stable ]] { : | /bin/echo proof >$stable }
fn repeated { : | /bin/echo repeated >${path:-repeat.out} }
repeated
repeated
echo standalone >standalone.out
"#;
        let prepared = prepare_program("stage-redirects.sb", source, &[]);
        let readable = source_statements(&prepared.source.readable);
        let bound = source_statements(&prepared.source.bound);
        let mut plans: Vec<_> = prepared.ssa.stage_redirects.iter().collect();
        plans.sort_unstable_by_key(|(id, _)| **id);
        let expected = [
            (BeforeArguments, vec![false, false]),
            (BeforeArguments, vec![true]),
            (AfterArguments, vec![false]),
            (BeforeArguments, vec![true]),
            (BeforeArguments, vec![true]),
        ];
        assert_eq!(plans.len(), expected.len());
        for ((id, plan), (timing, targets)) in plans.into_iter().zip(expected) {
            assert_eq!(plan.source, readable[id].source);
            assert_eq!(plan.source, bound[id].source);
            assert!(matches!(readable[id].kind, ir::StmtKind::Redirected(_)));
            assert_eq!(plan.timing, timing);
            assert_eq!(plan.parent_targets, targets);
        }
    }

    const EXEC_TARGETS_SOURCE: &str = r#"fn replace { exec echo named }
fn unused { /bin/ls }
str captured=$(- /bin/pwd)
attest captured p?
echo "$captured"
/bin/true | /bin/cat
if /bin/false { replace }
if /bin/false { replace }
exec /bin/echo direct &
exec >/dev/null
for ((;;)) { break }
EXIT { /bin/date }
"#;

    #[test]
    fn prepared_exec_targets_keep_resolved_operands_and_source_identity() {
        let source = prepare_source(
            "exec-targets.sb",
            EXEC_TARGETS_SOURCE,
            TaintEnforcement::Enforced,
            regex_validate::Syntax::Plan9,
            trace_notes::Admission::Refused,
        );
        let readable = source_statements(&source.readable);
        let bound = source_statements(&source.bound);
        let mut targets: Vec<_> = source.commands.exec_targets.iter().collect();
        targets.sort_unstable_by_key(|(id, _)| **id);
        let external_echo = resolve::resolve_command_path("echo").unwrap();
        assert_eq!(
            source.commands.external_deps,
            [
                "/bin/ls",
                "/bin/pwd",
                "/bin/true",
                "/bin/cat",
                "/bin/false",
                "/bin/echo",
                "/bin/date",
                external_echo.as_str(),
            ]
            .map(str::to_string)
            .into_iter()
            .collect()
        );
        let expected = [("echo", external_echo.as_str()), ("/bin/echo", "/bin/echo")];
        assert_eq!(targets.len(), expected.len());
        for ((id, target), (authored, resolved)) in targets.into_iter().zip(expected) {
            assert_eq!(target.source, readable[id].source);
            assert_eq!(target.source, bound[id].source);
            assert_eq!(target.path, resolved);
            let ir::StmtKind::Command(command) = &readable[id].kind else {
                panic!("replacing exec lost its source command");
            };
            assert_eq!(command.args[0].kind, ir::ExprKind::Literal(authored.into()));
        }
    }

    #[test]
    fn prepared_resolution_export_is_independent_of_native_state() {
        let source = calling(EXEC_TARGETS_SOURCE, "unused");
        let mut prepared = prepare_program("resolution-export.sb", &source, &[]);
        run_ssa_taint_gate("resolution-export.sb", &mut prepared, &[]);
        let before: serde_json::Value = serde_json::from_str(&emit_ir::emit_ir(&prepared)).unwrap();
        let paths = [
            "/facts/external_dependencies",
            "/facts/native_lowering/exec_targets",
        ];
        for path in paths {
            assert!(!before.pointer(path).unwrap().as_array().unwrap().is_empty());
        }
        prepared.ssa = ssa::SsaProgram::new();
        let after: serde_json::Value = serde_json::from_str(&emit_ir::emit_ir(&prepared)).unwrap();
        let changed: Vec<_> = paths
            .into_iter()
            .filter(|path| before.pointer(path) != after.pointer(path))
            .collect();
        assert!(
            changed.is_empty(),
            "source resolution depends on native state: {changed:?}"
        );
    }

    #[test]
    fn prepared_native_resolution_uses_retained_exec_target() {
        let mut source = prepare_source(
            "native-resolution.sb",
            "exec echo original\n",
            TaintEnforcement::Enforced,
            regex_validate::Syntax::Plan9,
            trace_notes::Admission::Refused,
        );
        let id = source.readable.statements[0].source.id.unwrap();
        std::rc::Rc::make_mut(&mut source.commands)
            .exec_targets
            .get_mut(&id)
            .unwrap()
            .path = "/bin/false".into();
        let ssa = transform_or_exit("native-resolution.sb", &source);
        let targets: Vec<_> = ssa
            .blocks
            .values()
            .flat_map(|block| &block.insts)
            .filter_map(|inst| match inst {
                ssa::SsaInst::Command {
                    kind: ssa::BuiltinCmd::Exec,
                    args,
                    ..
                } => Some(args),
                _ => None,
            })
            .collect();
        assert_eq!(
            targets,
            vec![&vec![
                ssa::SsaValue::Literal("/bin/false".into()),
                ssa::SsaValue::Literal("original".into()),
            ]],
            "native lowering re-resolved the authored exec operand"
        );
    }

    #[test]
    fn prepared_capture_results_keep_values_separate_from_stdout() {
        use ir::VarType::{Int, String};
        use ssa::CaptureResultKind::{Stdout, Value};
        for (source, expected) in [
            (
                CAPTURE_PATHS,
                vec![
                    Stdout,
                    Stdout,
                    Stdout,
                    Stdout,
                    Stdout,
                    Stdout,
                    Stdout,
                    Stdout,
                    Stdout,
                    Stdout,
                    Value(String),
                    Value(Int),
                    Value(String),
                ],
            ),
            (
                INTRINSIC_RESULTS,
                vec![
                    Value(String),
                    Value(String),
                    Value(String),
                    Value(String),
                    Value(String),
                    Value(String),
                    Value(String),
                    Value(String),
                    Value(String),
                    Value(String),
                    Value(Int),
                    Value(String),
                    Value(String),
                    Value(String),
                    Value(String),
                    Value(String),
                ],
            ),
            (REPEATED_CAPTURE, vec![Stdout]),
        ] {
            let prepared = prepare_program("capture-results.sb", source, &[]);
            let nodes = capture_nodes(&prepared.source.readable);
            assert_eq!(nodes, capture_nodes(&prepared.source.bound));
            assert_eq!(nodes.len(), expected.len());
            assert_eq!(prepared.ssa.capture_results.len(), expected.len());
            for (node, kind) in nodes.into_iter().zip(expected) {
                let result = prepared.ssa.capture_results[&node.id.unwrap()];
                assert_eq!(result.source, node);
                assert_eq!(result.kind, kind, "{node:?}");
            }
        }
    }

    #[test]
    fn prepared_capture_results_exclude_key_iteration_and_keep_operand_values() {
        use ssa::CaptureResultKind::{Stdout, Value};
        let source = r#"map entries=([b]=two [a]=one)
for key in $(keys entries) { _="$key" }
str text=$(echo $(strlen word))
echo "$text"
"#;
        let prepared = prepare_program("capture-positions.sb", source, &[]);
        let nodes = capture_nodes(&prepared.source.bound);
        assert_eq!(nodes.len(), 3);
        let results = &prepared.ssa.capture_results;
        assert_eq!(results.len(), 2);
        assert!(!results.contains_key(&nodes[0].id.unwrap()));
        assert_eq!(results[&nodes[1].id.unwrap()].kind, Stdout);
        assert_eq!(results[&nodes[2].id.unwrap()].kind, Value(ir::VarType::Int));
    }

    #[test]
    fn prepared_input_classifications_keep_values_and_output_distinct() {
        use output_taint::AcquisitionKind::{Output, Value};
        let prepared = prepare_program("input-paths.sb", CAPTURE_PATHS, &[]);
        let nodes = capture_nodes(&prepared.source.readable);
        assert_eq!(nodes, capture_nodes(&prepared.source.bound));
        let acquisitions = prepared.source.semantics.taint.output.acquisitions.borrow();
        let buffered = Output {
            buffer_eligible: true,
        };
        let kernel = Output {
            buffer_eligible: false,
        };
        let value = Value {
            introduces_taint: false,
        };
        let expected = [
            buffered,
            buffered,
            kernel,
            kernel,
            kernel,
            buffered,
            kernel,
            kernel,
            kernel,
            buffered,
            value,
            value,
            Value {
                introduces_taint: true,
            },
        ];
        assert_eq!(nodes.len(), expected.len());
        assert_eq!(acquisitions.len(), nodes.len());
        for (node, kind) in nodes.into_iter().zip(expected) {
            let actual = acquisitions[&node.id.expect("parsed capture identity")];
            assert_eq!(actual.source, node);
            assert_eq!(actual.kind, kind);
        }
        let stdout = &prepared.source.semantics.taint.function_summaries["kernel"].stdout;
        assert!(stdout.direct);
        assert!(stdout.stdin);
        assert!(stdout.owners.is_empty());
    }

    #[test]
    fn prepared_input_owners_retain_innermost_witnesses_and_file_reads() {
        use output_taint::{AcquisitionKind, OutputPaths};
        for flags in [vec![], vec!["--no-taint-cst"], vec!["--no-taint"]] {
            let prepared = prepare_program("output-witnesses.sb", OUTPUT_WITNESSES, &flags);
            let summaries = &prepared.source.semantics.taint.function_summaries;
            let names: std::collections::BTreeSet<_> =
                summaries.keys().map(String::as_str).collect();
            let definitions = prepared
                .source
                .bound
                .function_defs()
                .map(|f| f.name.as_str())
                .collect();
            assert_eq!(names, definitions);
            let owned = OutputPaths {
                owners: ["buffered".to_string()].into(),
                ..OutputPaths::default()
            };
            assert_eq!(summaries["buffered"].stdout, owned);
            assert_eq!(summaries["relay"].stdout, owned);
            assert_eq!(
                summaries["file_source"].stdout,
                OutputPaths {
                    direct: true,
                    ..OutputPaths::default()
                }
            );
            let acquisitions = prepared.source.semantics.taint.output.acquisitions.borrow();
            let files = file_nodes(&prepared.source.readable);
            assert_eq!(files.len(), 1);
            let file = acquisitions[&files[0].id.expect("parsed file read identity")];
            assert_eq!(file.source, files[0]);
            assert_eq!(file.kind, AcquisitionKind::FileRead);
            let input = capture_nodes(&prepared.source.readable).pop().unwrap();
            assert_eq!(
                acquisitions[&input.id.unwrap()].kind,
                AcquisitionKind::Value {
                    introduces_taint: true,
                }
            );
        }
    }

    fn assert_input_source_links(prepared: &PreparedProgram) {
        use validate::{InputObservationKind, OutputQuerySite};
        let nodes = source_nodes(&prepared.source.readable);
        assert_eq!(nodes, source_nodes(&prepared.source.bound));
        let observations = prepared.source.semantics.taint.input_observations.borrow();
        assert_eq!(observations.len(), 12, "{observations:#?}");
        for (id, observation) in observations
            .iter()
            .flat_map(|(id, contexts)| contexts.iter().map(move |observation| (id, observation)))
        {
            assert_eq!(nodes[id].1, observation.source);
            // A capture has no body of its own (DD#139): its output query
            // is keyed by the capture expression.
            let expected = match observation.kind {
                InputObservationKind::Output {
                    site: OutputQuerySite::Capture,
                    ..
                } => ir::SourceNodeKind::Expression,
                InputObservationKind::Output {
                    site: OutputQuerySite::PipelineStage,
                    ..
                } => ir::SourceNodeKind::Statement,
                InputObservationKind::Reader { .. } => ir::SourceNodeKind::Expression,
            };
            assert_eq!(nodes[id].0, expected);
        }
    }

    fn expected_output_queries() -> Vec<validate::InputObservationKind> {
        use output_taint::OutputPaths;
        use validate::{InputObservationKind::Output, Origins, OutputQuerySite::*, TaintOrigin::*};
        let stdin = Origins::from([Stdin]);
        let shared = Origins::from([Shared("shared".into())]);
        let pass = Origins::from([Shared("pass".into())]);
        let both = Origins::from([Shared("pass".into()), Shared("shared".into())]);
        let external = OutputPaths {
            direct: true,
            stdin: true,
            ..OutputPaths::default()
        };
        let direct = OutputPaths {
            direct: true,
            ..OutputPaths::default()
        };
        let shared_paths = OutputPaths {
            owners: ["shared".into()].into(),
            stdin: true,
            ..OutputPaths::default()
        };
        let pass_paths = OutputPaths {
            owners: ["pass".into()].into(),
            stdin: true,
            ..OutputPaths::default()
        };
        let opened = OutputPaths {
            direct: true,
            owners: ["pass".into()].into(),
            ..OutputPaths::default()
        };
        let query = |site, paths, stdin, origins| Output {
            site,
            paths,
            stdin,
            origins,
        };
        vec![
            query(PipelineStage, external, stdin.clone(), stdin.clone()),
            query(PipelineStage, direct.clone(), stdin, Origins::new()),
            query(
                Capture,
                shared_paths.clone(),
                Origins::new(),
                shared.clone(),
            ),
            query(PipelineStage, shared_paths, Origins::new(), shared.clone()),
            query(PipelineStage, pass_paths, shared, both),
            query(PipelineStage, direct, Origins::new(), Origins::new()),
            query(Capture, opened, Origins::new(), pass),
        ]
    }

    #[test]
    fn prepared_input_contexts_join_output_queries() {
        for flags in [vec![], vec!["--no-taint-cst"], vec!["--no-taint"]] {
            let prepared = prepare_program("input-contexts.sb", INPUT_CONTEXTS, &flags);
            assert_input_source_links(&prepared);
            let observations = prepared.source.semantics.taint.input_observations.borrow();
            let captures = capture_nodes(&prepared.source.readable);
            assert_eq!(captures.len(), 3);
            let buffered = captures[1].id.unwrap();
            assert!(!observations.contains_key(&buffered));
            assert_eq!(
                prepared.source.semantics.taint.output.acquisitions.borrow()[&buffered].kind,
                output_taint::AcquisitionKind::Output {
                    buffer_eligible: true,
                }
            );
            let outputs: Vec<_> = observations
                .values()
                .flatten()
                .filter(|observation| {
                    matches!(
                        observation.kind,
                        validate::InputObservationKind::Output { .. }
                    )
                })
                .map(|observation| observation.kind.clone())
                .collect();
            assert_eq!(outputs, expected_output_queries());
        }
    }

    #[test]
    fn prepared_input_contexts_keep_reader_sources() {
        use validate::{InputObservationKind, Origins, ReaderInput::*, TaintOrigin};
        for flags in [vec![], vec!["--no-taint-cst"], vec!["--no-taint"]] {
            let prepared = prepare_program("input-contexts.sb", INPUT_CONTEXTS, &flags);
            assert_input_source_links(&prepared);
            let observations = prepared.source.semantics.taint.input_observations.borrow();
            let readers: Vec<_> = observations
                .values()
                .flatten()
                .filter_map(|observation| match &observation.kind {
                    InputObservationKind::Reader {
                        input,
                        target,
                        origins,
                    } => Some((
                        prepared.ssa.source_names.original(target).to_string(),
                        *input,
                        origins.clone(),
                    )),
                    InputObservationKind::Output { .. } => None,
                })
                .collect();
            assert_eq!(
                readers,
                vec![
                    (
                        String::from("local"),
                        Pipeline,
                        Origins::from([TaintOrigin::Stdin]),
                    ),
                    (
                        String::from("hidden"),
                        Stdin,
                        Origins::from([TaintOrigin::Stdin]),
                    ),
                    (String::from("raw"), Arguments, Origins::new()),
                    (
                        String::from("piped"),
                        Pipeline,
                        Origins::from([
                            TaintOrigin::Shared("pass".into()),
                            TaintOrigin::Shared("shared".into()),
                        ]),
                    ),
                    (String::from("opened"), Stdin, Origins::new()),
                ]
            );
        }
    }

    #[test]
    fn prepared_input_observations_require_real_source_identity() {
        let prepared = prepare_program("input-contexts.sb", INPUT_CONTEXTS, &[]);
        let mut bound = prepared.source.bound;
        bound.walk_source_nodes_mut(&mut |_, source| source.id = None);
        let analysis = validate::check_taint(
            &bound,
            &scratch::Bindings::default(),
            &prepared.source.names.discards(),
        );
        assert!(analysis.diagnostics.is_empty());
        assert!(analysis.input_observations.borrow().is_empty());
    }

    #[test]
    fn prepared_input_facts_do_not_hide_bypassed_diagnostics() {
        let prepared = prepare_program(
            "bypassed-input.sb",
            "str value=$(/bin/echo external)\necho \"$value\"\n",
            &["--no-taint"],
        );
        assert_eq!(prepared.validation.source_taint, TaintEnforcement::Bypassed);
        assert_eq!(prepared.validation.ssa_taint, None);
        assert!(prepared
            .source
            .semantics
            .taint
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "SB5020"));
        let source = capture_nodes(&prepared.source.readable)[0];
        let acquisitions = prepared.source.semantics.taint.output.acquisitions.borrow();
        assert_eq!(acquisitions[&source.id.unwrap()].source, source);
        assert_eq!(
            acquisitions[&source.id.unwrap()].kind,
            output_taint::AcquisitionKind::Output {
                buffer_eligible: false,
            }
        );
        let observations = prepared.source.semantics.taint.input_observations.borrow();
        assert_eq!(
            observations[&source.id.unwrap()],
            vec![validate::InputObservation {
                source,
                kind: validate::InputObservationKind::Output {
                    site: validate::OutputQuerySite::Capture,
                    paths: output_taint::OutputPaths {
                        direct: true,
                        stdin: true,
                        ..output_taint::OutputPaths::default()
                    },
                    stdin: validate::Origins::new(),
                    origins: validate::Origins::new(),
                },
            }]
        );
    }

    #[test]
    fn prepared_capture_sites_distinguish_repeated_and_template_lowering() {
        let prepared = prepare_program("repeated-capture.sb", REPEATED_CAPTURE, &[]);
        let nodes = capture_nodes(&prepared.source.readable);
        assert_eq!(nodes.len(), 1);
        let sites = capture_sites(&prepared.ssa);
        assert_eq!(sites.len(), 3);
        let early = prepared
            .source
            .readable
            .function_defs()
            .find(|f| f.name == "early")
            .unwrap();
        let live = prepared.ssa.reachable_from(&[prepared.ssa.entry]);
        let templates = prepared
            .ssa
            .reachable_from(&prepared.ssa.function_templates);
        let mut observations = Vec::new();
        let mut origins = std::collections::HashSet::new();
        let mut bodies = std::collections::HashSet::new();
        for site in sites {
            assert_eq!(site.source.node, Some(nodes[0]));
            assert_eq!(capture_owner(&prepared.ssa, &site), Some(early.body.source));
            assert!(
                origins.insert(site.source.origin.unwrap()),
                "distinct lowering origins"
            );
            let body = prepared.ssa.source_body(site.source.origin).unwrap();
            assert!(bodies.insert(body), "distinct enclosing body instances");
            observations.push((
                site.route,
                live.contains(&site.block),
                templates.contains(&site.block),
            ));
        }
        observations.sort_unstable();
        assert_eq!(
            observations,
            [
                ("buffer", false, true),
                ("kernel", true, false),
                ("kernel", true, false)
            ]
        );
    }

    #[test]
    fn prepared_signal_call_sites_keep_invocations_and_body_instances() {
        let prepared = prepare_program(
            "call-sites.sb",
            r#"fn text { echo shared }
fn number -> int { return 7 }
fn repeat {
    text
    int a=$(number) b=$(( (number) + number ))
    echo "$a $b"
}
fn twice { text; echo again }
repeat
repeat
str captured=$(text)
str combined=$(twice)
echo "$captured $combined"
"#,
            &[],
        );
        let nodes = source_nodes(&prepared.source.readable);
        let mut templates = Vec::new();
        let mut calls: std::collections::BTreeMap<_, std::collections::BTreeMap<_, Vec<_>>> =
            std::collections::BTreeMap::new();
        for origin in &prepared.ssa.origins {
            let Some(body) = origin.body else { continue };
            let Some(call) = body.invocation else {
                templates.push(body.source);
                continue;
            };
            let (kind, node) = call_node(call);
            assert_eq!(nodes[&node.id.unwrap()], (call_site_kind(call), node));
            calls
                .entry(kind)
                .or_default()
                .entry(node.id.unwrap())
                .or_default()
                .push(prepared.ssa.source_body(origin.parent));
        }
        assert_eq!(
            templates,
            prepared
                .source
                .readable
                .function_defs()
                .map(|function| function.body.source)
                .collect::<Vec<_>>()
        );
        assert_call_visits(&calls["command"], &[1, 1, 2, 3]);
        assert_call_visits(&calls["capture"], &[1, 1, 3]);
        assert_call_visits(&calls["arithmetic"], &[3, 3]);
    }

    fn call_node(source: ssa::CallSource) -> (&'static str, ir::NodeSource) {
        match source {
            ssa::CallSource::Command(node) => ("command", node),
            ssa::CallSource::Capture(node) => ("capture", node),
            ssa::CallSource::Arithmetic(node) => ("arithmetic", node),
        }
    }

    /// The source node kind a call site's identity names: a capture is its
    /// `CommandSubstitution` expression (DD#139).
    fn call_site_kind(source: ssa::CallSource) -> ir::SourceNodeKind {
        match source {
            ssa::CallSource::Command(_) | ssa::CallSource::Capture(_) => {
                ir::SourceNodeKind::Expression
            }
            ssa::CallSource::Arithmetic(_) => ir::SourceNodeKind::Arithmetic,
        }
    }

    fn assert_call_visits(
        visits: &std::collections::BTreeMap<ir::NodeId, Vec<Option<usize>>>,
        expected: &[usize],
    ) {
        let mut counts: Vec<_> = visits.values().map(Vec::len).collect();
        counts.sort_unstable();
        assert_eq!(counts, expected);
        for contexts in visits.values() {
            let unique: std::collections::HashSet<_> = contexts.iter().collect();
            assert_eq!(
                unique.len(),
                contexts.len(),
                "separate enclosing body visits"
            );
        }
    }

    const CHECKPOINT_ROLES: &str = r#"signal 10 EXIT
fn text { /bin/true; echo shared }
fn number -> int { return 7 }
fn arguments {
    for argument in $(argv 1) { echo "${argument:!}" }
}
int count=0
while (( count < 1 )) { (( count += 1 )) }
for (( count=0; count < 1; count += 1 )) { echo "$count" }
for word in first second { echo "$word" }
array items=(alpha beta)
for element in @items { echo "$element" }
arguments
text >/dev/null
text >/dev/null
str captured=$(text)
echo "${captured:!}"
text | /bin/cat
echo "$(number)" | /bin/cat
echo extra | /usr/bin/head -n "$(number)"
EXIT { echo complete }
"#;

    fn explicit_checkpoint(program: &ssa::SsaProgram, block: ssa::BlockId) -> Option<bool> {
        program.blocks[&block]
            .insts
            .iter()
            .find_map(|inst| match inst {
                ssa::SsaInst::Command {
                    kind: ssa::BuiltinCmd::SignalCheckpoint,
                    args,
                    ..
                } => Some(ssa::BuiltinCmd::signal_deferred(args)),
                _ => None,
            })
    }

    fn checkpoint_role(kind: ssa::CheckpointKind) -> &'static str {
        match kind {
            ssa::CheckpointKind::CallEntry(_) => "call",
            ssa::CheckpointKind::CallReturn(_) => "return",
            ssa::CheckpointKind::FunctionTemplate => "template",
            ssa::CheckpointKind::LoopHeader => "loop",
            ssa::CheckpointKind::ForIteration(_) => "word",
            ssa::CheckpointKind::RedirectBody { .. } => "opened",
            ssa::CheckpointKind::RedirectRestore { .. } => "restore",
            ssa::CheckpointKind::StageEntry { .. } => "stage",
        }
    }

    #[test]
    fn prepared_signal_checkpoint_roles_survive_lowering_and_planning() {
        for registration in ["signal 10 EXIT", "signal 10 FLAG", ":"] {
            assert_checkpoint_roles(registration);
        }
    }

    fn assert_checkpoint_roles(registration: &str) {
        use ssa::CheckpointKind;
        let source = CHECKPOINT_ROLES.replacen("signal 10 EXIT", registration, 1);
        let prepared = prepare_program("checkpoint-roles.sb", &source, &[]);
        assert_eq!(
            prepared.ssa.signal_polls.is_empty(),
            registration != "signal 10 EXIT"
        );
        let mut counts = std::collections::BTreeMap::new();
        for (&block, &kind) in &prepared.ssa.checkpoint_sites {
            assert_eq!(
                explicit_checkpoint(&prepared.ssa, block).is_some(),
                registration == "signal 10 EXIT"
            );
            *counts.entry(checkpoint_role(kind)).or_insert(0) += 1;
        }
        assert_eq!(
            counts,
            std::collections::BTreeMap::from([
                ("call", 7),
                ("return", 7),
                ("template", 3),
                ("loop", 5),
                ("word", 2),
                ("opened", 2),
                ("restore", 2),
                ("stage", 3),
            ])
        );
        let words: Vec<_> = prepared
            .ssa
            .checkpoint_sites
            .values()
            .filter_map(|kind| match kind {
                CheckpointKind::ForIteration(word) => Some(*word),
                _ => None,
            })
            .collect();
        let ir::StmtKind::For(word_loop) = &prepared.source.readable.statements[7].kind else {
            panic!("the fixture's word loop");
        };
        assert_eq!(
            words,
            word_loop
                .words
                .iter()
                .map(|word| word.source)
                .collect::<Vec<_>>()
        );
        assert_checkpoint_site_payloads(&prepared.ssa);
    }

    fn assert_checkpoint_site_payloads(program: &ssa::SsaProgram) {
        use ssa::CheckpointKind;
        let mut entries = Vec::new();
        let mut returns = Vec::new();
        let mut opened = Vec::new();
        let mut restored = Vec::new();
        let mut stages = Vec::new();
        for (&block, &kind) in &program.checkpoint_sites {
            match kind {
                CheckpointKind::CallEntry(call) => entries.push(call.unwrap()),
                CheckpointKind::CallReturn(call) => returns.push(call.unwrap()),
                CheckpointKind::RedirectBody { site } => opened.push(site),
                CheckpointKind::RedirectRestore { site } => {
                    restored.push(site);
                    assert!(program.blocks[&block].insts.iter().any(|inst| {
                        matches!(inst, ssa::SsaInst::RedirectPop { site: actual, .. } if *actual == site)
                    }));
                }
                CheckpointKind::StageEntry { index } => {
                    stages.push(index);
                    assert!(program.child_region().contains(&block));
                }
                CheckpointKind::FunctionTemplate
                | CheckpointKind::LoopHeader
                | CheckpointKind::ForIteration(_) => {}
            }
        }
        entries.sort_by_key(|call| call_node(*call).1.id);
        returns.sort_by_key(|call| call_node(*call).1.id);
        assert_eq!(entries, returns);
        assert_eq!(opened, restored);
        stages.sort_unstable();
        assert_eq!(stages, [0, 0, 1]);
    }

    #[test]
    fn prepared_signal_calls_keep_different_protection_for_the_same_source_site() {
        let prepared = prepare_program(
            "contextual-polls.sb",
            r#"int visits=0
str value
fn pulse { (( visits += 1 )) }
fn bridge { pulse }
fn load { bridge; /bin/echo payload }
signal 10 EXIT
value=$(load)
attest value [[ $value == payload ]]
bridge
EXIT { echo "$visits $value" }
"#,
            &[],
        );
        let bridge = prepared
            .source
            .readable
            .function_defs()
            .find(|function| function.name == "bridge")
            .unwrap();
        let ir::StmtKind::Command(pulse) = &bridge.body[0].kind else {
            panic!("the bridge's pulse invocation");
        };
        let source = Some(ssa::CallSource::Command(pulse.name.source));
        let live = terminal::live_blocks(&prepared.ssa, prepared.ssa.entry);
        let checkpoints = prepared
            .ssa
            .checkpoint_sites
            .iter()
            .filter(|(block, _)| live.contains(*block))
            .map(|(&block, &kind)| (kind, explicit_checkpoint(&prepared.ssa, block).unwrap()));
        let expected = call_protection(checkpoints, source);
        assert_eq!(expected, (vec![false, true], vec![false, true]));
        let polls = prepared
            .ssa
            .signal_polls
            .iter()
            .filter(|poll| live.contains(&poll.block))
            .filter_map(|poll| match poll.kind {
                ssa::SignalPollKind::Boundary(kind) => Some((kind, poll.deferred)),
                _ => None,
            });
        assert_eq!(call_protection(polls, source), expected);
    }

    fn call_protection(
        sites: impl Iterator<Item = (ssa::CheckpointKind, bool)>,
        source: Option<ssa::CallSource>,
    ) -> (Vec<bool>, Vec<bool>) {
        let mut entries = Vec::new();
        let mut returns = Vec::new();
        for (kind, deferred) in sites {
            match kind {
                ssa::CheckpointKind::CallEntry(call) if call == source => entries.push(deferred),
                ssa::CheckpointKind::CallReturn(call) if call == source => returns.push(deferred),
                _ => {}
            }
        }
        entries.sort_unstable();
        returns.sort_unstable();
        (entries, returns)
    }

    const DIRECT_POLLS: &str = r#"fn load { /bin/echo payload }
fn own_input {
    str local_input=$(- getenv INPUT)
    attest local_input [[ $local_input == allowed ]]
    echo "$local_input"
}
fn replace { exec /bin/true }
fn fd_only { exec >/dev/null }
signal 10 EXIT
str value=$(load)
attest value [[ $value == payload ]]
own_input
/bin/true
/bin/echo line | while readline line {
    attest line [[ $line == line ]]
    echo "$line"
    break
}
/bin/echo other | readline other
attest other [[ $other == other ]]
echo "$other"
/bin/true | /bin/true
echo "$value"
fd_only
replace
EXIT { /bin/true; echo "${value:!}" }
"#;

    #[test]
    fn prepared_signal_polls_retain_backend_edges_and_acquisition_boundaries() {
        use ssa::SignalPollKind;
        let prepared = prepare_program("direct-polls.sb", DIRECT_POLLS, &[]);
        let program = &prepared.ssa;
        let mut roles = std::collections::BTreeSet::new();
        let mut sites = std::collections::BTreeSet::new();
        for poll in &program.signal_polls {
            let role = assert_retained_poll(program, poll);
            assert!(sites.insert((poll.block, poll.instruction, role)));
            roles.insert(role);
            assert_poll_origin(program, poll);
        }
        assert_eq!(
            roles,
            std::collections::BTreeSet::from([
                "acquisition",
                "boundary",
                "exec-before",
                "external-after",
                "external-before",
                "pipeline-after",
                "pipeline-before",
                "reader-finish",
            ])
        );
        let count: usize = program
            .blocks
            .values()
            .flat_map(|block| &block.insts)
            .map(expected_poll_count)
            .sum();
        assert_eq!(program.signal_polls.len(), count);
        assert_eq!(
            program
                .signal_polls
                .iter()
                .filter(|poll| matches!(poll.kind, SignalPollKind::Boundary(_)))
                .count(),
            program.checkpoint_sites.len()
        );
        let acquisitions: Vec<_> = program
            .signal_polls
            .iter()
            .filter(|poll| poll.kind == SignalPollKind::Acquisition)
            .collect();
        assert!(acquisitions.iter().any(|poll| {
            program.signal_polls.iter().any(|other| {
                other.block == poll.block
                    && matches!(other.kind, SignalPollKind::Boundary(_))
                    && other.instruction != poll.instruction
            })
        }));
        assert!(program
            .signal_polls
            .iter()
            .any(|poll| poll.kind == SignalPollKind::ExternalBefore && poll.deferred));
        let reader_sites: std::collections::BTreeSet<_> = program
            .signal_polls
            .iter()
            .filter_map(|poll| match poll.kind {
                SignalPollKind::ReaderFinish { site } => Some(site),
                _ => None,
            })
            .collect();
        assert_eq!(reader_sites.len(), 2);
    }

    fn expected_poll_count(inst: &ssa::SsaInst) -> usize {
        use ssa::{BuiltinCmd, SsaInst};
        match inst {
            SsaInst::Command {
                kind: BuiltinCmd::Other,
                ..
            }
            | SsaInst::Pipeline { .. } => 2,
            SsaInst::Command {
                kind: BuiltinCmd::Exec,
                args,
                ..
            } => usize::from(!args.is_empty()),
            SsaInst::Command {
                kind: BuiltinCmd::SignalCheckpoint,
                ..
            }
            | SsaInst::PipelineFinish { .. } => 1,
            _ => 0,
        }
    }

    fn assert_poll_origin(program: &ssa::SsaProgram, poll: &ssa::SignalPoll) {
        let block = program.block(poll.block);
        let origin = block.insts[..=poll.instruction]
            .iter()
            .rev()
            .find_map(|inst| match inst {
                ssa::SsaInst::SourceOrigin(origin, _) => Some(*origin),
                _ => None,
            })
            .unwrap_or(block.origin);
        assert_eq!(poll.origin, origin);
    }

    fn assert_retained_poll(program: &ssa::SsaProgram, poll: &ssa::SignalPoll) -> &'static str {
        use ssa::{BuiltinCmd, SignalPollKind, SsaInst};
        let block = program.block(poll.block);
        let inst = &block.insts[poll.instruction];
        let deferred = match inst {
            SsaInst::Command {
                kind: BuiltinCmd::SignalCheckpoint,
                args,
                ..
            } => BuiltinCmd::signal_deferred(args),
            _ => block.signal_deferred.contains(&poll.instruction),
        };
        assert_eq!(poll.deferred, deferred);
        match (poll.kind, inst) {
            (
                SignalPollKind::Boundary(kind),
                SsaInst::Command {
                    kind: BuiltinCmd::SignalCheckpoint,
                    ..
                },
            ) => {
                assert_eq!(program.checkpoint_sites[&poll.block], kind);
                "boundary"
            }
            (
                SignalPollKind::Acquisition,
                SsaInst::Command {
                    kind: BuiltinCmd::SignalCheckpoint,
                    ..
                },
            ) => "acquisition",
            (
                SignalPollKind::ExternalBefore,
                SsaInst::Command {
                    kind: BuiltinCmd::Other,
                    ..
                },
            ) => "external-before",
            (
                SignalPollKind::ExternalAfter,
                SsaInst::Command {
                    kind: BuiltinCmd::Other,
                    ..
                },
            ) => "external-after",
            (SignalPollKind::PipelineBefore, SsaInst::Pipeline { .. }) => "pipeline-before",
            (SignalPollKind::PipelineAfter, SsaInst::Pipeline { .. }) => "pipeline-after",
            (
                SignalPollKind::ExecBefore,
                SsaInst::Command {
                    kind: BuiltinCmd::Exec,
                    args,
                    ..
                },
            ) => {
                assert!(!args.is_empty());
                "exec-before"
            }
            (
                SignalPollKind::ReaderFinish { site },
                SsaInst::PipelineFinish { site: actual, .. },
            ) => {
                assert_eq!(site, *actual);
                "reader-finish"
            }
            _ => panic!("retained poll {poll:?} does not describe {inst:?}"),
        }
    }

    #[test]
    fn prepared_frontend_bindings_do_not_depend_on_native_copies() {
        let text = r#"
const frozen=stable
fn tell { array _words=($1); echo "$(join _words ,)" }
str captured=$(tell $frozen)
echo "$captured"
ERR { echo "$frozen" }
"#;
        let mut prepared = prepare_program("frontend-bindings.sb", text, &[]);
        run_ssa_taint_gate("frontend-bindings.sb", &mut prepared, &[]);
        let before: serde_json::Value = serde_json::from_str(&emit_ir::emit_ir(&prepared)).unwrap();
        let keys = [
            "scopes",
            "bindings",
            "node_scopes",
            "references",
            "binding_properties",
        ];
        for key in &keys[..4] {
            assert!(!before["facts"][key].as_array().unwrap().is_empty());
        }
        for key in ["consts", "scratch", "err_imports"] {
            assert!(!before["facts"]["binding_properties"][key]
                .as_array()
                .unwrap()
                .is_empty());
        }
        prepared.ssa.source_names = Default::default();
        prepared.ssa.binding_facts.consts.clear();
        prepared.ssa.binding_facts.scratch = Default::default();
        prepared.ssa.binding_facts.err_imports = None;
        let after: serde_json::Value = serde_json::from_str(&emit_ir::emit_ir(&prepared)).unwrap();
        let changed: Vec<_> = keys
            .into_iter()
            .filter(|key| before["facts"][key] != after["facts"][key])
            .collect();
        assert!(
            changed.is_empty(),
            "frontend facts depend on native copies: {changed:?}"
        );
    }

    #[test]
    fn prepared_frontend_program_properties_ignore_native_copies() {
        let source = calling(SOURCE, "unused_descriptors");
        let mut prepared = prepare_program("frontend-properties.sb", &source, &[]);
        run_ssa_taint_gate("frontend-properties.sb", &mut prepared, &[]);
        let before: serde_json::Value = serde_json::from_str(&emit_ir::emit_ir(&prepared)).unwrap();
        assert_eq!(
            before["facts"]["binding_properties"]["global_storage"],
            serde_json::json!([
                {"binding": "captured", "storage": "string"},
                {"binding": "frozen", "storage": "string"},
                {"binding": "numbers", "storage": "table"},
                {"binding": "total", "storage": "int"},
                {"binding": "value", "storage": "string"},
            ])
        );
        assert_eq!(
            before["facts"]["source_fds"],
            serde_json::json!([1, 7, 17, 19, 23, 31, 37])
        );
        prepared.ssa.globals.clear();
        prepared.ssa.user_fds.clear();
        let after: serde_json::Value = serde_json::from_str(&emit_ir::emit_ir(&prepared)).unwrap();
        let changed: Vec<_> = [
            "/facts/binding_properties/global_storage",
            "/facts/source_fds",
        ]
        .into_iter()
        .filter(|path| before.pointer(path) != after.pointer(path))
        .collect();
        assert!(
            changed.is_empty(),
            "frontend program properties depend on native copies: {changed:?}"
        );
    }

    #[test]
    fn prepared_argv_iteration_does_not_declare_its_start() {
        let source = prepare_source(
            "argv-iteration.sb",
            r#"
argv 1 incoming
attest item in incoming p?
for argument in $(argv 1) { attest argument p?; echo "$argument" }
for first in $(argv) { attest first p?; echo "$first" }
echo $(len incoming)
"#,
            TaintEnforcement::Enforced,
            regex_validate::Syntax::Plan9,
            trace_notes::Admission::Refused,
        );
        assert!(
            source
                .types
                .vars
                .keys()
                .all(|name| source.names.bindings.contains_key(name)),
            "argv start offsets are not bindings"
        );
        assert_eq!(source.types.collections.get("incoming"), Some(&false));
        let observations = source.semantics.taint.input_observations.borrow();
        let readers: Vec<_> = observations
            .values()
            .flatten()
            .filter_map(|observation| match &observation.kind {
                validate::InputObservationKind::Reader { target, .. } => Some(target.as_str()),
                validate::InputObservationKind::Output { .. } => None,
            })
            .collect();
        assert_eq!(readers, ["incoming"], "argv slices have no reader target");
    }

    #[test]
    fn prepared_source_retains_checked_joins() {
        let source = prepare_source(
            "prepared-source.sb",
            SOURCE,
            TaintEnforcement::Enforced,
            regex_validate::Syntax::Plan9,
            trace_notes::Admission::Refused,
        );
        assert_eq!(
            source.globals,
            ["numbers", "total", "captured", "frozen", "value"]
                .map(str::to_string)
                .into_iter()
                .collect()
        );
        assert_eq!(
            source.binding_facts.err_imports.as_ref(),
            Some(&source.globals)
        );
        assert_eq!(source.source_fds, vec![1, 7, 17, 19, 23, 31, 37]);
        let original = source
            .readable
            .function_defs()
            .find(|f| f.name == "tell")
            .unwrap();
        let bound = source
            .bound
            .function_defs()
            .find(|f| f.name == "tell")
            .unwrap();
        let ir::StmtKind::Declaration(original_decl) = &original.body[0].kind else {
            panic!("source local declaration");
        };
        let ir::StmtKind::Declaration(bound_decl) = &bound.body[0].kind else {
            panic!("bound local declaration");
        };
        let original_local = &original_decl.assignments[0];
        let bound_local = &bound_decl.assignments[0];
        assert_eq!(original_local.name, "word");
        assert_ne!(bound_local.name, original_local.name);
        assert!(original_local.source.id.is_some());
        assert_eq!(original_local.source, bound_local.source);
        assert_eq!(original.body.source, bound.body.source);
        assert_eq!(
            source.names.original(&bound_local.name),
            original_local.name
        );
        assert_eq!(
            source.types.vars.get(&bound_local.name),
            Some(&ir::VarType::String)
        );
        assert_eq!(
            source.types.slot_signatures["sum"],
            type_check::CollectionSignature {
                arity: 1,
                slots: [
                    Some(type_check::CollectionType {
                        is_map: false,
                        element: ir::VarType::Int,
                    }),
                    None,
                    None,
                    None,
                    None,
                ],
            }
        );
        assert_eq!(
            source.functions.classes["sum"],
            function_facts::FnClass::Int
        );
        assert_eq!(
            source.functions.classes["tell"],
            function_facts::FnClass::Void
        );
        assert_eq!(
            source.functions.scalars["tell"].arity,
            function_facts::Arity::Fixed { min: 1, max: 1 }
        );
        for (text, expected) in [("", None), ("ERR {}", Some(Default::default()))] {
            let source = prepare_source(
                "source-empty.sb",
                text,
                TaintEnforcement::Enforced,
                regex_validate::Syntax::Plan9,
                trace_notes::Admission::Refused,
            );
            assert_eq!(source.binding_facts.err_imports, expected);
        }
    }

    #[test]
    fn prepared_native_properties_use_retained_source_facts() {
        let mut source = prepare_source(
            "native-properties.sb",
            "const answer=ready\necho \"$answer\" 7>/dev/null\nERR {}\n",
            TaintEnforcement::Enforced,
            regex_validate::Syntax::Plan9,
            trace_notes::Admission::Refused,
        );
        assert!(source.globals.remove("answer"));
        assert_eq!(source.source_fds, vec![7]);
        source.source_fds = vec![43];
        assert!(source
            .binding_facts
            .err_imports
            .as_mut()
            .unwrap()
            .remove("answer"));
        let ssa = transform_or_exit("native-properties.sb", &source);
        assert!(ssa.globals.is_empty(), "native lowering re-derived globals");
        assert_eq!(ssa.user_fds, vec![43], "native lowering re-derived FDs");
        assert_eq!(
            ssa.binding_facts.err_imports,
            Some(Default::default()),
            "native lowering re-derived ERR imports"
        );
    }

    #[test]
    fn prepared_program_retains_final_ssa_facts() {
        let source = calling(SOURCE, "unused_descriptors");
        let prepared = prepare_program("prepared-facts.sb", &source, &[]);
        assert_eq!(prepared.ssa.user_fds, vec![1, 7, 17, 19, 23, 31, 37]);
        assert_eq!(
            prepared.ssa.binding_facts.err_imports,
            Some(
                ["numbers", "total", "captured", "frozen", "value"]
                    .map(str::to_string)
                    .into_iter()
                    .collect()
            )
        );
        assert!(prepared.ssa.binding_facts.consts["frozen"].id.is_some());
        for (text, expected) in [("", None), ("ERR {}", Some(Default::default()))] {
            let prepared = prepare_program("prepared-empty.sb", text, &[]);
            assert_eq!(prepared.ssa.binding_facts.err_imports, expected);
        }
    }

    #[test]
    fn prepared_taint_provenance_matches_output_gates() {
        use TaintEnforcement::{Bypassed, Enforced};
        for (flags, source, ssa) in [
            (vec![], Enforced, Enforced),
            (vec!["--no-taint-cst"], Bypassed, Enforced),
            (vec!["--no-taint"], Bypassed, Bypassed),
        ] {
            for mode in ["--emit-ir", "--manifest", "--emit-c"] {
                let mut prepared = prepare_program("prepared-gates.sb", "echo ready", &flags);
                assert_eq!(prepared.validation.source_taint, source);
                assert_eq!(prepared.validation.ssa_taint, None);
                let mut output_flags = flags.clone();
                output_flags.push(mode);
                assert!(maybe_emit_alt_output(
                    "prepared-gates.sb",
                    &output_flags,
                    &mut prepared
                ));
                let expected = (mode != "--manifest").then_some(ssa);
                assert_eq!(prepared.validation.ssa_taint, expected);
            }
        }
    }
}

#[cfg(test)]
mod native_error_tests {
    #[test]
    fn codegen_errors_exit_with_annotated_diagnostics() {
        const CHILD: &str = "SASH_TEST_NATIVE_CODEGEN_ERROR_CHILD";
        if std::env::var_os(CHILD).is_some() {
            let mut prepared = super::prepare_program("native-codegen-fixture.sash", "", &[]);
            let mut ssa = crate::ssa::SsaProgram::new();
            let entry = ssa.new_block("entry");
            ssa.block_mut(entry)
                .insts
                .push(crate::ssa::SsaInst::command("join", vec![], vec![], false));
            prepared.ssa = ssa;
            super::compile_native(
                "native-codegen-fixture.sash",
                "",
                &mut prepared,
                &super::ParsedCli {
                    flags: vec![],
                    output_path: Some("/dev/null/not-created"),
                    inline_source: None,
                    input: "native-codegen-fixture.sash",
                    native: crate::native::Options::parse(&[]).unwrap(),
                },
            );
            unreachable!("the native driver must exit on a codegen error");
        }
        let output = std::process::Command::new(std::env::current_exe().expect("unit test binary"))
            .args([
                "--exact",
                "native_error_tests::codegen_errors_exit_with_annotated_diagnostics",
                "--nocapture",
            ])
            .env(CHILD, "1")
            .output()
            .expect("run isolated native-driver failure");
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        let stderr = String::from_utf8(output.stderr).expect("diagnostic UTF-8");
        assert!(
            stderr.contains(
                "native-codegen-fixture.sash:ICE: Join is an expression intrinsic resolved in transform"
            ),
            "{stderr}"
        );
        let stdout = String::from_utf8(output.stdout).expect("test-runner UTF-8");
        assert!(!stdout.contains("(static binary)"), "{stdout}");
    }
}
