use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Fixture(PathBuf);

impl Fixture {
    fn new(input: &[u8]) -> Self {
        use std::os::unix::fs::DirBuilderExt;
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let directory = loop {
            let directory = std::env::temp_dir().join(format!(
                "sash-expand-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match std::fs::DirBuilder::new().mode(0o700).create(&directory) {
                Ok(()) => break directory,
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("create fixture: {error}"),
            }
        };
        let fixture = Self(directory);
        std::fs::write(fixture.path(), input).expect("write fixture");
        fixture
    }

    fn path(&self) -> PathBuf {
        self.0.join("input")
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        std::fs::remove_file(self.path()).expect("remove fixture");
        std::fs::remove_dir(&self.0).expect("remove fixture directory");
    }
}

fn command() -> Command {
    let binary = std::env::var_os("SASH_EXPAND_TEST_BINARY")
        .unwrap_or_else(|| env!("CARGO_BIN_EXE_sash-expand").into());
    let mut command = Command::new(binary);
    command.env_clear().env("LC_ALL", "C.UTF-8");
    command
}

fn file_output(input: &str) -> Output {
    let fixture = Fixture::new(input.as_bytes());
    command().arg(fixture.path()).output().expect("run helper")
}

fn stdin_output(input: &[u8], args: &[&str], environment: &[(&str, &str)]) -> Output {
    let mut child = command()
        .args(args)
        .envs(environment.iter().copied())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run helper");
    child.stdin.take().unwrap().write_all(input).expect("stdin");
    child.wait_with_output().expect("wait for helper")
}

fn success(output: Output) -> String {
    assert!(
        output.status.success(),
        "sash-expand failed ({:?}): {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty(), "unexpected stderr");
    String::from_utf8(output.stdout).expect("utf8")
}

fn expand(input: &str) -> String {
    success(file_output(input))
}

fn expand_fails(input: &str) -> String {
    let output = file_output(input);
    assert_eq!(output.status.code(), Some(1), "input: {input:?}");
    assert!(output.stdout.is_empty(), "partial output for {input:?}");
    let error = String::from_utf8(output.stderr).expect("utf8");
    assert!(error.starts_with("sash-expand: "), "{error:?}");
    assert!(!error.contains("panicked"), "{error:?}");
    error
}

// --- Expansion ---

#[test]
fn literal() {
    assert_eq!(expand("X=hello\n"), "X=hello\n");
}

#[test]
fn simple_expansion() {
    assert_eq!(
        expand("A=world\nB=\"hello ${A}\"\n"),
        "A=world\nB=hello world\n"
    );
}

#[test]
fn expansion_braces() {
    assert_eq!(expand("A=test\nB=${A}_value\n"), "A=test\nB=test_value\n");
}

#[test]
fn default_value() {
    assert_eq!(expand("X=${MISSING:-fallback}\n"), "X=fallback\n");
}

#[test]
fn alternate_value() {
    assert_eq!(expand("A=yes\nB=${A:+set}\n"), "A=yes\nB=set\n");
}

#[test]
fn alternate_unset() {
    assert_eq!(expand("B=${MISSING:+set}\n"), "B=\n");
}

#[test]
fn strip_suffix() {
    assert_eq!(expand("A=hello\nB=${A%%lo}\n"), "A=hello\nB=hel\n");
}

#[test]
fn strip_prefix() {
    assert_eq!(expand("A=hello\nB=${A#hel}\n"), "A=hello\nB=lo\n");
}

#[test]
fn chained() {
    assert_eq!(
        expand("A=base\nB=${A}_ext\nC=${B}_final\n"),
        "A=base\nB=base_ext\nC=base_ext_final\n"
    );
}

#[test]
fn blank_lines_and_comments() {
    let out = expand("A=1\n\n# comment\nB=2\n");
    assert!(out.contains("A=1\n"));
    assert!(out.contains("B=2\n"));
    assert!(!out.contains("#"));
}

#[test]
fn strip_suffix_longest() {
    assert_eq!(
        expand("A=foo.tar.gz\nB=${A%%.*}\n"),
        "A=foo.tar.gz\nB=foo\n"
    );
}

#[test]
fn strip_suffix_shortest() {
    assert_eq!(
        expand("A=foo.tar.gz\nB=${A%.*}\n"),
        "A=foo.tar.gz\nB=foo.tar\n"
    );
}

#[test]
fn strip_prefix_longest() {
    assert_eq!(
        expand("A=/home/user/file\nB=${A##*/}\n"),
        "A=/home/user/file\nB=file\n"
    );
}

#[test]
fn strip_prefix_shortest() {
    assert_eq!(
        expand("A=/home/user/file\nB=${A#*/}\n"),
        "A=/home/user/file\nB=home/user/file\n"
    );
}

#[test]
fn default_when_set() {
    // default not used when var is set
    assert_eq!(expand("A=real\nB=${A:-fallback}\n"), "A=real\nB=real\n");
}

#[test]
fn alternate_when_unset() {
    assert_eq!(expand("B=${MISSING:+alt}\n"), "B=\n");
}

// --- Rejections ---

#[test]
fn reject_command_substitution() {
    let err = expand_fails("X=$(cmd)\n");
    assert!(err.contains("command substitution"), "got: {}", err);
}

#[test]
fn reject_backtick() {
    let err = expand_fails("X=`cmd`\n");
    assert!(
        err.contains("backtick") || err.contains("command"),
        "got: {}",
        err
    );
}

#[test]
fn reject_indirect() {
    let err = expand_fails("A=hello\nB=${!A}\n");
    assert!(
        err.contains("indirect") || err.contains("!"),
        "got: {}",
        err
    );
}

#[test]
fn reject_arithmetic() {
    let err = expand_fails("X=$((1+2))\n");
    assert!(
        err.contains("arithmetic") || err.contains("command"),
        "got: {}",
        err
    );
}

#[test]
fn file_stdin_and_dash_agree() {
    let input = "NAME='two words'\nID=example\n";
    let expected = "NAME=two words\nID=example\n";
    assert_eq!(expand(input), expected);
    for args in [vec![], vec!["-"]] {
        assert_eq!(
            success(stdin_output(input.as_bytes(), &args, &[])),
            expected
        );
    }
}

/// Help wins over every other argument and goes to standard output; a
/// malformed command line is reported with the help on standard error, and
/// each option may be given once, by either spelling (journal 738).
#[test]
fn help_and_argument_errors() {
    for args in [
        vec!["--help"],
        vec!["-h"],
        vec!["--unknown", "one", "two", "-h"],
    ] {
        let help = success(command().args(&args).output().unwrap());
        assert!(
            help.starts_with("Usage: sash-expand [OPTION]... [FILE]\n"),
            "{args:?}: {help}"
        );
        assert!(help.contains("replace each value LF with a space"));
    }
    for (args, lines, usage) in [
        (
            vec!["--unknown"],
            vec!["unrecognized option '--unknown'"],
            true,
        ),
        (
            vec!["--null=on"],
            vec!["unrecognized option '--null=on'", "--null takes no value"],
            true,
        ),
        (vec!["one", "two"], vec!["unexpected operand 'two'"], true),
        (
            vec!["-0", "--null"],
            vec!["-0/--null may only be supplied once"],
            false,
        ),
        (vec![""], vec!["the input file name is empty"], false),
    ] {
        let output = command().args(&args).output().unwrap();
        assert_eq!(output.status.code(), Some(1), "{args:?}");
        assert!(output.stdout.is_empty());
        let error = String::from_utf8(output.stderr).unwrap();
        let expected: String = lines
            .iter()
            .map(|line| format!("sash-expand: {line}\n"))
            .collect();
        if usage {
            assert!(
                error.starts_with(&format!("{expected}Usage: sash-expand ")),
                "{args:?}: {error}"
            );
        } else {
            assert_eq!(error, expected, "{args:?}");
        }
    }
    let fixture = Fixture::new(b"A=ok\n");
    std::fs::rename(fixture.path(), fixture.0.join("-input")).unwrap();
    let result = command()
        .current_dir(&fixture.0)
        .args(["--", "-input"])
        .output()
        .unwrap();
    std::fs::rename(fixture.0.join("-input"), fixture.path()).unwrap();
    assert_eq!(success(result), "A=ok\n");
}

#[test]
fn final_bindings_and_inheritance() {
    assert_eq!(
        success(stdin_output(
            b"B=$INHERITED\nA=old\nC=$A\nA=new\nB=${A}_$B\n",
            &[],
            &[
                ("INHERITED", "café"),
                ("UNRELATED", "hidden"),
                ("A", "environment")
            ],
        )),
        "B=new_café\nA=new\nC=old\n"
    );
    assert_eq!(
        success(stdin_output(
            b"A=$INHERITED\n",
            &[],
            &[("INHERITED", "$(not-a-command) `neither` ${NOR_THIS}")],
        )),
        "A=$(not-a-command) `neither` ${NOR_THIS}\n"
    );
}

#[test]
fn bash_compatible_owned_fixtures() {
    // These are inert fixtures we own, never arbitrary configuration.
    let cases = [
        (
            "A='${HOME} $(no) `no`'\" suffix\"; B=abc#def # comment\n",
            &["A", "B"][..],
        ),
        (
            "A=\"a\\q\\$HOME\\`no\\`\\\\\\\"\"; B=one\\ two\n",
            &["A", "B"],
        ),
        ("A=\"hello\\\nworld\"; B=\\\nhello\n", &["A", "B"]),
        ("A='a\nb'; B=\" leading and trailing \"\n", &["A", "B"]),
        (
            "A=; B=${A:-${MISSING:-fallback}}; C=${B:+\"$B ok\"}\n",
            &["A", "B", "C"],
        ),
        (
            "A=yes; B=${A:-unused}; C=${MISSING:+unused}; D=\"${MISSING:-a'b'}\"\n",
            &["A", "B", "C", "D"],
        ),
        (
            "A=foo.tar.gz; B=${A%.*}; C=${A%%.*}; D=${A#*.}; E=${A##*.}\n",
            &["A", "B", "C", "D", "E"],
        ),
        (
            "A='a*b?'; B=${A%\"?\"}; C=${A#'a*'}; D=${A%\\?}; E=${A%%\"*\"}\n",
            &["A", "B", "C", "D", "E"],
        ),
        (
            "A=abc.def; P='.*'; B=${A%$P}; C=${A%\"$P\"}; D=${A%${MISSING:-.*}}\n",
            &["A", "P", "B", "C", "D"],
        ),
        (
            "A=café☕; B=${A%?}; C=${A%%?}; D=${A#?}; E=${A##?}\n",
            &["A", "B", "C", "D", "E"],
        ),
        (
            "A=''; B=\"\"; C=; D=42; E=-12; F=*.txt\n",
            &["A", "B", "C", "D", "E", "F"],
        ),
        ("A=one B=$A; C=${A:-x y}; D='x=y'\n", &["A", "B", "C", "D"]),
    ];
    for (input, names) in cases {
        let fixture = Fixture::new(input.as_bytes());
        let mut script = ". \"$1\";".to_string();
        for name in names {
            script.push_str(&format!(" printf '%s=%s\\0' {name} \"${name}\";"));
        }
        let reference = Command::new("bash")
            .env_clear()
            .env("LC_ALL", "C.UTF-8")
            .args(["--noprofile", "--norc", "-c", &script, "bash"])
            .arg(fixture.path())
            .output()
            .expect("Bash reference");
        assert!(reference.status.success(), "Bash fixture: {input:?}");
        assert!(reference.stderr.is_empty(), "Bash fixture: {input:?}");
        let actual = command()
            .arg("--null")
            .arg(fixture.path())
            .output()
            .unwrap();
        assert!(
            actual.status.success(),
            "fixture: {input:?}, error: {}",
            String::from_utf8_lossy(&actual.stderr)
        );
        assert!(actual.stderr.is_empty(), "fixture: {input:?}");
        assert_eq!(actual.stdout, reference.stdout, "fixture: {input:?}");
    }
}

#[test]
fn default_output_replaces_each_lf_without_trimming_other_whitespace() {
    let input = "S='first\nsecond'\nD=\"first\nsecond\"\n\
                 EDGE=\"\n\n  x \t\n\"\nEQUAL='a=\nb'\nEMPTY=\nCR='a\r\nb'\n";
    let expected = "S=first second\nD=first second\nEDGE=    x \t \nEQUAL=a= b\nEMPTY=\nCR=a\r b\n";
    assert_eq!(expand(input), expected);
    assert_eq!(success(stdin_output(input.as_bytes(), &[], &[])), expected);
}

#[test]
fn null_output_preserves_final_values_across_input_and_option_forms() {
    let input = "A=\"one\ntwo\"\nB=\nA=\"final\nvalue\"\nC='x=y'\n";
    let expected = "A=final\nvalue\0B=\0C=x=y\0";
    let fixture = Fixture::new(input.as_bytes());
    for flag in ["-0", "--null"] {
        assert_eq!(
            success(command().arg(flag).arg(fixture.path()).output().unwrap()),
            expected
        );
        assert_eq!(
            success(command().arg(fixture.path()).arg(flag).output().unwrap()),
            expected
        );
        for args in [vec![flag], vec![flag, "-"], vec![flag, "--", "-"]] {
            assert_eq!(
                success(stdin_output(input.as_bytes(), &args, &[])),
                expected
            );
        }
        assert_eq!(success(stdin_output(b"", &[flag], &[])), "");
        let output = stdin_output(b"A='\n", &[flag], &[]);
        assert_eq!(output.status.code(), Some(1));
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8(output.stderr).unwrap().contains("syntax"));
    }
    std::fs::rename(fixture.path(), fixture.0.join("--null")).unwrap();
    let output = command()
        .current_dir(&fixture.0)
        .args(["--", "--null"])
        .output()
        .unwrap();
    std::fs::rename(fixture.0.join("--null"), fixture.path()).unwrap();
    assert_eq!(success(output), "A=final value\nB=\nC=x=y\n");
}

#[test]
fn framing_does_not_change_intermediate_values_or_parameter_evaluation() {
    let input = b"A=$INHERITED\nB=${A%\"$BREAK\"}\nC=${MISSING:-${A}}\n\
                  D=${A:+${BREAK}}\nS=\"first\n\"\nT=${S%\"$BREAK\"}\n";
    let environment = [("INHERITED", "first\n"), ("BREAK", "\n")];
    assert_eq!(
        success(stdin_output(input, &[], &environment)),
        "A=first \nB=first\nC=first \nD= \nS=first \nT=first\n"
    );
    assert_eq!(
        success(stdin_output(input, &["--null"], &environment)),
        "A=first\n\0B=first\0C=first\n\0D=\n\0S=first\n\0T=first\0"
    );
}

#[test]
fn double_quoted_newline_gaps_and_continuations_remain_distinct() {
    let input = b"A=\"\n$X\n\n${Y:-fallback}\n\"\nB=\"a\\\nb\"\nC='a\\\nb'\n";
    let environment = [("X", "one")];
    assert_eq!(
        success(stdin_output(input, &[], &environment)),
        "A= one  fallback \nB=ab\nC=a\\ b\n"
    );
    assert_eq!(
        success(stdin_output(input, &["-0"], &environment)),
        "A=\none\n\nfallback\n\0B=ab\0C=a\\\nb\0"
    );
}

#[test]
fn unicode_literals_inherited_values_and_all_stripping_directions() {
    assert_eq!(
        expand("LABEL=café\nESC=\\é\nEMOJI='☕🙂'\n"),
        "LABEL=café\nESC=é\nEMOJI=☕🙂\n"
    );
    assert_eq!(
        success(stdin_output(
            b"A=$UNICODE\nB=${UNICODE%z}\nC=${UNICODE%%z}\nD=${UNICODE#z}\nE=${UNICODE##z}\n",
            &[],
            &[("UNICODE", "é")],
        )),
        "A=é\nB=é\nC=é\nD=é\nE=é\n"
    );
    assert_eq!(
        expand("A=é☕é\nB=${A%é*}\nC=${A%%é*}\nD=${A#*é}\nE=${A##*é}\n"),
        "A=é☕é\nB=é☕\nC=\nD=☕é\nE=\n"
    );
}

#[test]
fn malformed_and_unsupported_input_is_never_skipped() {
    for input in [
        "A='",
        "A=\"",
        "A='unterminated\n",
        "A=\"unterminated\n",
        "A=${X",
        "A=${X:-${Y}\n",
        "A=one\\",
        "echo hello\n",
        "A=one echo hello\n",
        "A=one | cat\n",
        "A=one && B=two\n",
        "A=one &\n",
        "A=one > output\n",
        "(A=one)\n",
        "{ A=one; }\n",
        "export A=one\n",
        "if true; then A=one; fi\n",
        "f() { A=one; }\n",
        "A=(one two)\n",
        "A[0]=one\n",
        "A+=one\n",
        "A=$((1+2))\n",
        "A=$[1+2]\n",
        "A=$'abc'\n",
        "A=$\"abc\"\n",
        "A=${X:=set}\n",
        "A=${X:?error}\n",
        "A=${#X}\n",
        "A=${X/foo/bar}\n",
        "A=${X:1}\n",
        "A=${!X}\n",
        "A=$1\n",
        "A=${X%[ab]}\n",
        "A=~\n",
        "A=${X:-~root}\n",
        // Stock grammar does not represent these Bash words faithfully.
        "A=hello\\\nworld\n",
        "A='hello'\\ world\n",
        "A=$\nM=bad\n",
    ] {
        expand_fails(input);
    }
    let output = stdin_output(b"A=${X%$PATTERN}\n", &[], &[("PATTERN", "[ab]")]);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8(output.stderr)
        .unwrap()
        .contains("bracket patterns"));
}

#[test]
fn executable_operands_are_refused_including_unselected_and_opaque_patterns() {
    for input in [
        "A=${X%$(echo no)}\n",
        "A=${X%`echo no`}\n",
        "A=${X%${Y:-$(echo no)}}\n",
        "A=${X:-$(echo no)}\n",
        "A=${X:-`echo no`}\n",
        "X=yes\nA=${X:-$(echo no)}\n",
        "A=${X:+$(echo no)}\n",
    ] {
        expand_fails(input);
    }
}

#[test]
fn input_errors_and_nesting_limit() {
    let fixture = Fixture::new(&[b'A', b'=', 0xff]);
    let output = command().arg(fixture.path()).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8(output.stderr).unwrap().contains("UTF-8"));
    let output = stdin_output(&[b'A', b'=', 0xff], &[], &[]);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8(output.stderr).unwrap().contains("UTF-8"));
    // `io::stdin()` read a write-only descriptor as empty input (journal 737).
    for args in [vec![], vec!["-"]] {
        let stdin = std::fs::OpenOptions::new()
            .write(true)
            .open(fixture.path())
            .unwrap();
        let output = command().args(args).stdin(stdin).output().unwrap();
        assert_eq!(output.status.code(), Some(1));
        assert!(output.stdout.is_empty());
        let error = String::from_utf8(output.stderr).unwrap();
        let expected = "sash-expand: standard input: Bad file descriptor";
        assert!(error.starts_with(expected), "{error}");
    }
    expand_fails("A=a\0b\n");
    let nested = format!("A={}x{}\n", "${X:-".repeat(80), "}".repeat(80));
    assert!(expand_fails(&nested).contains("nesting"));
    let output = command().arg(fixture.0.join("missing")).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8(output.stderr)
        .unwrap()
        .contains("missing"));
}

#[test]
fn stdout_policy_covers_help_delivery_and_reporting_errors() {
    for args in [vec![], vec!["-0"], vec!["--help"], vec!["-0", "--help"]] {
        let fixture = Fixture::new(b"A=ok\n");
        let mut cmd = command();
        cmd.args(&args);
        if !args.contains(&"--help") {
            cmd.arg(fixture.path());
        }
        let (reader, writer) = std::io::pipe().expect("owned pipe");
        drop(reader);
        let output = cmd.stdout(writer).output().unwrap();
        assert_eq!(output.status.code(), Some(1));
        assert!(output.stderr.is_empty(), "{:?}", output.stderr);

        let output = cmd
            .stdout(
                std::fs::OpenOptions::new()
                    .write(true)
                    .open("/dev/full")
                    .unwrap(),
            )
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1));
        let error = String::from_utf8(output.stderr).unwrap();
        assert!(
            error.contains("standard output:") && error.contains("No space left"),
            "{error}"
        );
        assert!(!error.contains("panicked"), "{error}");
        let output = cmd
            .stderr(
                std::fs::OpenOptions::new()
                    .write(true)
                    .open("/dev/full")
                    .unwrap(),
            )
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1));
        let output = cmd
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .output()
            .unwrap();
        assert!(output.status.success());
        assert!(output.stderr.is_empty());

        let output = cmd
            .stdout(std::fs::File::open("/dev/null").unwrap())
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1));
        let error = String::from_utf8(output.stderr).unwrap();
        assert!(error.contains("standard output:") && error.contains("Bad file descriptor"));
    }
}

#[test]
fn closed_stdout_discards_output_without_hiding_input_errors() {
    use std::os::unix::process::CommandExt;
    for (input, expected) in [("A=ok\n", 0), ("A='\n", 1)] {
        let fixture = Fixture::new(input.as_bytes());
        let mut cmd = command();
        cmd.arg(fixture.path());
        unsafe {
            cmd.pre_exec(|| {
                rustix::io::close(1);
                Ok(())
            });
        }
        let output = cmd.output().unwrap();
        assert_eq!(output.status.code(), Some(expected));
        if expected == 0 {
            assert!(output.stderr.is_empty());
        } else {
            assert!(String::from_utf8(output.stderr).unwrap().contains("syntax"));
        }
    }
}

/// A standard input closed at startup reads as `/dev/null` would: empty
/// input, so no assignments (DD133 rule 5, journal 738).
#[test]
fn closed_stdin_reads_as_dev_null() {
    use std::os::unix::process::CommandExt;
    for args in [&[][..], &["-"][..], &["-0"][..]] {
        let mut cmd = command();
        cmd.args(args);
        let empty = cmd.stdin(Stdio::null()).output().unwrap();
        unsafe {
            cmd.pre_exec(|| {
                rustix::io::close(0);
                Ok(())
            });
        }
        let closed = cmd.output().unwrap();
        for output in [empty, closed] {
            assert!(output.status.success(), "{args:?}: {output:?}");
            assert!(output.stdout.is_empty(), "{args:?}: {output:?}");
            assert!(output.stderr.is_empty(), "{args:?}: {output:?}");
        }
    }
}

/// A file name is bytes, but the input must be UTF-8, whether it comes from
/// a file or from standard input (journal 738).
#[test]
fn input_that_is_not_utf8_is_refused() {
    let fixture = Fixture::new(b"A=\xff\n");
    let output = command().arg(fixture.path()).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        format!(
            "sash-expand: {}: the input is not valid UTF-8\n",
            fixture.path().display()
        )
    );
    let output = stdin_output(b"A=\xff\n", &[], &[]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "sash-expand: standard input: the input is not valid UTF-8\n"
    );
}
