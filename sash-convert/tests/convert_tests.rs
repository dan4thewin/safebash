use std::process::Command;

/// Run sash-convert on a script, return stdout.
fn convert(name: &str, script: &str) -> String {
    let src = format!("/tmp/sash_convert_test_{}.sh", name);
    std::fs::write(&src, script).expect("write test script");
    let output = Command::new(env!("CARGO_BIN_EXE_sash-convert"))
        .arg(&src)
        .output()
        .expect("run sash-convert");
    let _ = std::fs::remove_file(&src);
    assert!(
        output.status.success(),
        "sash-convert failed for {}: {}",
        name,
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("utf8")
}

/// Run sash-convert --annotate on a script, return stdout.
fn convert_annotated(name: &str, script: &str) -> String {
    let src = format!("/tmp/sash_convert_test_{}.sh", name);
    std::fs::write(&src, script).expect("write test script");
    let output = Command::new(env!("CARGO_BIN_EXE_sash-convert"))
        .args(["--annotate", &src])
        .output()
        .expect("run sash-convert");
    let _ = std::fs::remove_file(&src);
    assert!(
        output.status.success(),
        "sash-convert --annotate failed for {}: {}",
        name,
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("utf8")
}

// ═══════════════════════════════════════════════════════════════
// COERCION TESTS
// ═══════════════════════════════════════════════════════════════

#[test]
fn coerce_declare_i_to_int() {
    let out = convert("coerce_int", "#!/bin/bash\ndeclare -i x=5\necho $x");
    assert!(out.contains("int x=5"), "expected 'int x=5', got:\n{}", out);
    assert!(!out.contains("declare"), "should not contain 'declare'");
}

#[test]
fn coerce_declare_a_to_array() {
    let out = convert("coerce_arr", "#!/bin/bash\ndeclare -a arr=(1 2 3)");
    assert!(
        out.contains("array arr=(1 2 3)"),
        "expected 'array', got:\n{}",
        out
    );
}

#[test]
fn coerce_declare_a_to_map() {
    let out = convert("coerce_map", "#!/bin/bash\ndeclare -A m=([a]=1)");
    assert!(
        out.contains("map m=([a]=1)"),
        "expected 'map', got:\n{}",
        out
    );
}

#[test]
fn coerce_readonly_to_const() {
    let out = convert("coerce_const", "#!/bin/bash\nreadonly msg=hello");
    assert!(
        out.contains("const msg=hello"),
        "expected 'const', got:\n{}",
        out
    );
}

#[test]
fn coerce_declare_ri_to_const_int() {
    let out = convert("coerce_ri", "#!/bin/bash\ndeclare -ri x=5");
    assert!(
        out.contains("const int x=5"),
        "expected 'const int', got:\n{}",
        out
    );
}

#[test]
fn coerce_let_to_arith() {
    let out = convert("coerce_let", "#!/bin/bash\nlet \"x=3+4\"");
    assert!(
        out.contains("(( x=3+4 ))"),
        "expected '(( x=3+4 ))', got:\n{}",
        out
    );
}

#[test]
fn coerce_local_i_to_int() {
    // DD#86: `local` is removed — `local -i x=5` converts to `int x=5`
    // (the keyword is dropped; scope is structural / auto-local).
    let out = convert(
        "coerce_local_int",
        "#!/bin/bash\nf() { local -i x=5; echo $x; }\nf",
    );
    assert!(
        out.contains("int x=5") && !out.contains("local"),
        "expected 'int x=5' without 'local', got:\n{}",
        out
    );
}

#[test]
fn coerce_typeset_stripped() {
    let out = convert("coerce_typeset", "#!/bin/bash\ntypeset x=hello");
    assert!(!out.contains("typeset"), "should not contain 'typeset'");
}

#[test]
fn coerce_native_unchanged() {
    let out = convert(
        "coerce_native",
        "#!/bin/bash\nint x=5\nconst msg=hello\narray arr=(1 2 3)",
    );
    assert!(out.contains("int x=5"), "int should pass through");
    assert!(out.contains("const msg=hello"), "const should pass through");
    assert!(
        out.contains("array arr=(1 2 3)"),
        "array should pass through"
    );
}

// ═══════════════════════════════════════════════════════════════
// ANNOTATION TESTS
// ═══════════════════════════════════════════════════════════════

#[test]
fn annotate_declare_i() {
    let out = convert_annotated("ann_int", "#!/bin/bash\ndeclare -i x=5");
    assert!(
        out.contains("# was: declare -i x=5"),
        "expected annotation, got:\n{}",
        out
    );
}

#[test]
fn annotate_readonly() {
    let out = convert_annotated("ann_const", "#!/bin/bash\nreadonly msg=hello");
    assert!(
        out.contains("# was: readonly msg=hello"),
        "expected annotation, got:\n{}",
        out
    );
}

#[test]
fn annotate_let() {
    let out = convert_annotated("ann_let", "#!/bin/bash\nlet \"x=1\"");
    assert!(
        out.contains("# was: let \"x=1\""),
        "expected annotation, got:\n{}",
        out
    );
}

#[test]
fn annotate_native_no_annotation() {
    let out = convert_annotated("ann_native", "#!/bin/bash\nint x=5\nconst msg=hello");
    assert!(
        !out.contains("# was:"),
        "native syntax should have no annotations, got:\n{}",
        out
    );
}

// ═══════════════════════════════════════════════════════════════
// DD#53 TILDE EXPANSION
// ═══════════════════════════════════════════════════════════════

#[test]
fn tilde_bare_home() {
    // `~` → hoisted $(- getenv HOME) + attest, referenced as $home.
    let out = convert("tilde_bare", "#!/bin/bash\necho ~\n");
    assert!(
        out.contains("home=$(- getenv HOME)")
            && out.contains("attest home")
            && out.contains("echo $home"),
        "expected ~ → $home hoist, got:\n{}",
        out
    );
}

#[test]
fn tilde_home_path() {
    // `~/foo` → `$home/foo` (leading ~ rewritten, tail preserved).
    let out = convert("tilde_path", "#!/bin/bash\necho ~/foo\n");
    assert!(
        out.contains("echo $home/foo") && out.contains("home=$(- getenv HOME)"),
        "expected ~/foo → $home/foo, got:\n{}",
        out
    );
}

#[test]
fn tilde_user_is_manual() {
    // `~user` needs a passwd lookup sash does not do — flag it, leave it.
    let out = convert("tilde_user", "#!/bin/bash\necho ~root\n");
    assert!(
        out.contains("# MANUAL:") && out.contains("tilde") && out.contains("echo ~root"),
        "expected ~root MANUAL annotation, got:\n{}",
        out
    );
}

#[test]
fn tilde_quoted_is_literal() {
    // A quoted tilde is a literal — untouched, no getenv hoist.
    let out = convert("tilde_quoted", "#!/bin/bash\necho '~'\n");
    assert!(
        out.contains("echo '~'") && !out.contains("getenv HOME"),
        "expected quoted '~' untouched, got:\n{}",
        out
    );
}

// ═══════════════════════════════════════════════════════════════
// DD#99 READ FAMILY
// ═══════════════════════════════════════════════════════════════

#[test]
fn read_single_target_becomes_readline() {
    // DD#99 retires every read flag; `read [-r] VAR` is the one spelling
    // with an exact mechanical rewrite.
    let out = convert("read_single", "#!/bin/bash\nread -r line\n");
    assert!(
        out.contains("readline line") && !out.contains("read -r line"),
        "expected readline rewrite, got:\n{}",
        out
    );
}

#[test]
fn read_ifs_prefix_is_exact_and_drops_the_assignment() {
    // `IFS= read -r x` is what `readline` matches byte-for-byte, so no
    // CHECK — and the IFS= prefix goes away with the command it modified.
    let out = convert("read_ifs", "#!/bin/bash\nIFS= read -r line\n");
    assert!(
        out.contains("readline line") && !out.contains("IFS=") && !out.contains("# CHECK:"),
        "expected exact rewrite with no CHECK, got:\n{}",
        out
    );
}

#[test]
fn read_plain_gets_a_trim_check() {
    // Without `IFS=`, bash strips leading/trailing IFS whitespace and
    // `readline` does not. Convert anyway, but say so.
    let out = convert("read_trim", "#!/bin/bash\nread -r line\n");
    assert!(
        out.contains("# CHECK:") && out.contains("IFS whitespace"),
        "expected trim CHECK, got:\n{}",
        out
    );
}

#[test]
fn read_array_flag_is_manual_not_a_guess() {
    // bash `read -a` splits one line on IFS; sash `read` slurps all of
    // stdin on NUL. Converting would be a silent semantic change.
    let out = convert("read_array", "#!/bin/bash\nread -a arr\n");
    assert!(
        out.contains("# MANUAL:") && out.contains("NUL") && out.contains("read -a arr"),
        "expected MANUAL note with the command untouched, got:\n{}",
        out
    );
}

#[test]
fn read_multi_target_is_manual() {
    let out = convert("read_multi", "#!/bin/bash\nread a b c\n");
    assert!(
        out.contains("# MANUAL:") && out.contains("multi-target") && out.contains("read a b c"),
        "expected multi-target MANUAL note, got:\n{}",
        out
    );
}

#[test]
fn mapfile_moves_the_redirect_onto_tr() {
    // `mapfile -t a < f` is a redirected_statement. Replacing only the
    // command would re-bind `< f` to `read`, which would then read the
    // file raw instead of tr's NUL-separated output.
    let out = convert("mapfile_redir", "#!/bin/bash\nmapfile -t names < f\n");
    assert!(
        out.contains(r#"/usr/bin/tr "\n" "\0" < f | read names"#) && !out.contains("mapfile"),
        "expected the redirect to move onto tr, got:\n{}",
        out
    );
}

#[test]
fn mapfile_without_t_is_manual() {
    // Without -t bash keeps each trailing newline; sash `read` splits on
    // NUL and cannot retain the separator.
    let out = convert("mapfile_no_t", "#!/bin/bash\nmapfile lines < f\n");
    assert!(
        out.contains("# MANUAL:") && out.contains("without -t") && out.contains("mapfile lines"),
        "expected MANUAL note, got:\n{}",
        out
    );
}

#[test]
fn attest_hint_names_the_collection_form_for_bulk_targets() {
    // `readline` binds a scalar, `read`/`mapfile` bind a collection —
    // naming the wrong attest form sends the reader at a diagnostic they
    // cannot satisfy.
    let scalar = convert("attest_scalar", "#!/bin/bash\nread -r line\n");
    let bulk = convert("attest_bulk", "#!/bin/bash\nmapfile -t names < f\n");
    assert!(
        scalar.contains("attest line [[") && bulk.contains("attest x in names [["),
        "expected form to follow the target kind, got:\n{}\n{}",
        scalar,
        bulk
    );
}

#[test]
fn after_hints_sort_before_the_next_lines_before_hints() {
    // An ATTEST hint means "after this line" and a MANUAL means "before
    // this line" — the same insertion point. If the MANUAL wins, it reads
    // as belonging to the preceding command.
    let out = convert("hint_order", "#!/bin/bash\nread -r x\nread a b c\n");
    let attest = out.find("# ATTEST: x").expect("attest hint");
    let manual = out.find("# MANUAL:").expect("manual hint");
    assert!(
        attest < manual,
        "expected the ATTEST hint first, got:\n{}",
        out
    );
}

struct OutputFixture(std::path::PathBuf);

impl OutputFixture {
    fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("sash-convert-output-{}-{name}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        std::fs::write(dir.join("input.sh"), "echo ok\n").unwrap();
        Self(dir)
    }

    fn command(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_sash-convert"));
        command.arg(self.0.join("input.sh"));
        command
    }
}

impl Drop for OutputFixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// One grammar for operands and options, `sash`'s (journals 737 and 738):
/// `-` is stdin, and `-o -` stdout; `--` ends options; a second operand, a
/// repeated option, an empty name and an output naming the input are
/// refused, not dropped.
#[test]
fn operands_and_options_are_refused_rather_than_dropped() {
    use std::fs::{File, OpenOptions};
    use std::process::Stdio;
    let fixture = OutputFixture::new("grammar");
    let input = fixture.0.join("input.sh");
    let bare = || {
        let mut command = Command::new(env!("CARGO_BIN_EXE_sash-convert"));
        command.current_dir(&fixture.0);
        command
    };
    let refused = |output: std::process::Output, expected: &str| {
        let error = String::from_utf8(output.stderr).unwrap();
        assert_eq!(output.status.code(), Some(1), "{error}");
        assert!(output.stdout.is_empty());
        assert!(error.contains(expected), "{error}");
    };

    let output = fixture.command().arg(&input).output().unwrap();
    refused(output, "unexpected operand");
    for (args, expected) in [
        (
            &["-o", "converted", "-o", "converted"][..],
            "-o may only be supplied once",
        ),
        (
            &["--annotate", "--annotate"],
            "--annotate may only be supplied once",
        ),
        (&["-o", ""], "'-o' needs a nonempty operand"),
    ] {
        refused(fixture.command().args(args).output().unwrap(), expected);
    }
    assert!(!fixture.0.join("converted").exists());
    refused(
        bare().arg("").output().unwrap(),
        "the input file name is empty",
    );
    let output = bare()
        .args(["input.sh", "-o", "input.sh"])
        .output()
        .unwrap();
    refused(output, "the same file as the source file input.sh");
    let output = bare()
        .args(["-o", "input.sh"])
        .stdin(File::open(&input).unwrap())
        .output()
        .unwrap();
    refused(output, "the same file as standard input");
    assert_eq!(std::fs::read(&input).unwrap(), b"echo ok\n");
    for args in [vec![], vec!["-"]] {
        let stdin = OpenOptions::new().write(true).open(&input).unwrap();
        let output = bare().args(&args).stdin(stdin).output().unwrap();
        refused(output, "standard input: Bad file descriptor");
    }

    std::fs::copy(&input, fixture.0.join("-dash.sh")).unwrap();
    for args in [
        vec!["--", "-dash.sh"],
        vec!["-", "-o", "-"],
        vec!["-o", "-", "--", "-"],
    ] {
        let output = bare()
            .args(&args)
            .stdin(File::open(&input).unwrap())
            .stderr(Stdio::piped())
            .output()
            .unwrap();
        assert!(output.status.success(), "{args:?}: {:?}", output.stderr);
        assert_eq!(output.stdout, b"echo ok\n", "{args:?}");
        assert!(output.stderr.is_empty());
    }
    assert!(!fixture.0.join("-").exists());
}

/// Help wins over every other argument and goes to standard output; a
/// malformed command line is reported with the usage on standard error.
#[test]
fn help_wins_and_grammar_errors_show_the_usage() {
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_sash-convert"))
            .args(args)
            .output()
            .unwrap()
    };
    for args in [&["--help"][..], &["-h"], &["--bogus", "a", "b", "-h", "-o"]] {
        let output = run(args);
        assert!(output.status.success(), "{args:?}");
        let help = String::from_utf8(output.stdout).unwrap();
        assert!(help.starts_with("Usage: sash-convert "), "{args:?}: {help}");
        assert!(output.stderr.is_empty(), "{args:?}");
    }
    for (args, lines) in [
        (&["--bogus"][..], &["unrecognized option '--bogus'"][..]),
        (
            &["-ofile"],
            &[
                "unrecognized option '-ofile'",
                "-o takes its operand as the next argument",
            ],
        ),
        (
            &["--annotate=yes"],
            &[
                "unrecognized option '--annotate=yes'",
                "--annotate takes no value",
            ],
        ),
        (&["-o"], &["'-o' needs an operand"]),
        (&["a.sh", "b.sh"], &["unexpected operand 'b.sh'"]),
    ] {
        let output = run(args);
        assert_eq!(output.status.code(), Some(1), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}");
        let error = String::from_utf8(output.stderr).unwrap();
        let expected: String = lines
            .iter()
            .map(|line| format!("sash-convert: {line}\n"))
            .collect();
        assert!(
            error.starts_with(&format!("{expected}Usage: sash-convert ")),
            "{args:?}: {error}"
        );
    }
}

/// A path is whatever bytes the system accepts (journal 738), and `-o`
/// replaces a previous output as `sash` does: a regular file or a symlink,
/// which is replaced rather than followed. A partial output is removed.
#[test]
fn paths_are_bytes_and_outputs_are_replaced() {
    use std::os::unix::ffi::OsStrExt;
    let fixture = OutputFixture::new("replace");
    let dir = &fixture.0;
    let bare = || {
        let mut command = Command::new(env!("CARGO_BIN_EXE_sash-convert"));
        command.current_dir(dir);
        command
    };
    let (input, converted) = (
        std::ffi::OsStr::from_bytes(b"\xff.sh"),
        std::ffi::OsStr::from_bytes(b"\xfe.sh"),
    );
    std::fs::copy(dir.join("input.sh"), dir.join(input)).unwrap();
    let output = bare().arg(input).arg("-o").arg(converted).output().unwrap();
    assert!(output.status.success(), "{:?}", output.stderr);
    assert_eq!(std::fs::read(dir.join(converted)).unwrap(), b"echo ok\n");

    std::fs::write(dir.join("target"), "kept\n").unwrap();
    std::os::unix::fs::symlink("target", dir.join("link")).unwrap();
    let output = bare().args(["input.sh", "-o", "link"]).output().unwrap();
    assert!(output.status.success(), "{:?}", output.stderr);
    assert!(!dir.join("link").symlink_metadata().unwrap().is_symlink());
    assert_eq!(std::fs::read(dir.join("link")).unwrap(), b"echo ok\n");
    assert_eq!(std::fs::read(dir.join("target")).unwrap(), b"kept\n");

    let output = bare()
        .args(["input.sh", "-o", "/dev/null"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "sash-convert: cannot remove previous output /dev/null: \
         not a regular file or symlink\n"
    );

    let output = Command::new("bash")
        .current_dir(dir)
        .args(["-c", "trap '' XFSZ; ulimit -f 0; exec \"$@\"", "fsize"])
        .arg(env!("CARGO_BIN_EXE_sash-convert"))
        .args(["input.sh", "-o", "partial"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let error = String::from_utf8(output.stderr).unwrap();
    assert!(
        error.contains("cannot write output partial: File too large"),
        "{error}"
    );
    assert!(!dir.join("partial").exists());
}

#[test]
fn stdout_broken_pipe_is_quiet_failure() {
    let fixture = OutputFixture::new("pipe");
    for annotate in [false, true] {
        let mut command = fixture.command();
        if annotate {
            command.arg("--annotate");
        }
        let (reader, writer) = std::io::pipe().unwrap();
        drop(reader);
        let output = command.stdout(writer).output().unwrap();
        assert_eq!(output.status.code(), Some(1));
        assert!(output.stderr.is_empty(), "{:?}", output.stderr);
    }
}

#[test]
fn stdout_delivery_and_reporting_errors_do_not_panic() {
    use std::fs::{File, OpenOptions};
    use std::process::Stdio;
    let fixture = OutputFixture::new("errors");
    for annotate in [false, true] {
        let mut command = fixture.command();
        if annotate {
            command.arg("--annotate");
        }
        for (destination, cause) in [
            (
                OpenOptions::new().write(true).open("/dev/full").unwrap(),
                "No space left",
            ),
            (File::open("/dev/null").unwrap(), "Bad file descriptor"),
        ] {
            let output = command
                .stdout(destination)
                .stderr(Stdio::piped())
                .output()
                .unwrap();
            assert_eq!(output.status.code(), Some(1));
            let error = String::from_utf8(output.stderr).unwrap();
            assert!(
                error.contains("standard output:") && error.contains(cause),
                "{error}"
            );
            assert!(!error.contains("panicked"), "{error}");
        }
        let output = command
            .stdout(OpenOptions::new().write(true).open("/dev/full").unwrap())
            .stderr(OpenOptions::new().write(true).open("/dev/full").unwrap())
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1));
        let (reader, writer) = std::io::pipe().unwrap();
        drop(reader);
        let output = command.stdout(writer).output().unwrap();
        assert_eq!(output.status.code(), Some(1));
        let output = command
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .output()
            .unwrap();
        assert!(output.status.success());
        assert!(output.stderr.is_empty());
    }
}

#[test]
fn stdout_discard_preserves_bytes_files_and_independent_errors() {
    use std::fs::OpenOptions;
    use std::process::Stdio;
    let fixture = OutputFixture::new("discard");
    let output = fixture.command().output().unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout, b"echo ok\n");
    assert!(output.stderr.is_empty());

    let closed = |input: &std::path::Path| {
        let mut command = Command::new("bash");
        command
            .args(["-c", "exec \"$@\" 1>&-", "closed-stdout"])
            .arg(env!("CARGO_BIN_EXE_sash-convert"))
            .arg(input);
        command
    };
    let output = closed(&fixture.0.join("input.sh")).output().unwrap();
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let output = closed(&fixture.0.join("missing")).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8(output.stderr)
        .unwrap()
        .contains("missing"));

    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let output = fixture
        .command()
        .arg("-o")
        .arg(fixture.0.join("converted"))
        .stdout(writer)
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    assert_eq!(
        std::fs::read(fixture.0.join("converted")).unwrap(),
        b"echo ok\n"
    );
    let output = fixture
        .command()
        .args(["-o", "/dev/full"])
        .stderr(OpenOptions::new().write(true).open("/dev/full").unwrap())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));

    let output = fixture
        .command()
        .arg("--help")
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
}

/// A standard input closed at startup reads as `/dev/null` would: empty
/// input, converted to empty output (DD133 rule 5, journal 738).
#[test]
fn closed_stdin_reads_as_dev_null() {
    use std::os::unix::process::CommandExt;
    use std::process::Stdio;
    for args in [&[][..], &["-"][..]] {
        let mut command = Command::new(env!("CARGO_BIN_EXE_sash-convert"));
        command.args(args);
        let empty = command.stdin(Stdio::null()).output().unwrap();
        unsafe {
            command.pre_exec(|| {
                rustix::io::close(0);
                Ok(())
            });
        }
        let closed = command.output().unwrap();
        for output in [empty, closed] {
            assert!(output.status.success(), "{args:?}: {output:?}");
            assert!(output.stdout.is_empty(), "{args:?}: {output:?}");
            assert!(output.stderr.is_empty(), "{args:?}: {output:?}");
        }
    }
}

/// A file name is bytes, but the script must be UTF-8, whether it comes
/// from a file or from standard input (journal 738).
#[test]
fn a_script_that_is_not_utf8_is_refused() {
    use std::io::Write as _;
    use std::process::Stdio;
    let fixture = OutputFixture::new("not-utf8");
    let input = fixture.0.join("bad.sh");
    std::fs::write(&input, b"echo \xff\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_sash-convert"))
        .arg(&input)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        format!(
            "sash-convert: {}: the script is not valid UTF-8\n",
            input.display()
        )
    );
    let mut child = Command::new(env!("CARGO_BIN_EXE_sash-convert"))
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"echo \xff\n")
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "sash-convert: standard input: the script is not valid UTF-8\n"
    );
}
