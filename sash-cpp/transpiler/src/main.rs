use std::io::{self, Read, Write};

const USAGE: &str = "usage: sash-to-cpp [--regex-validator PROGRAM] [--check] FILE\n\
    Reads checked JSON IR version 10 and writes C++17 to stdout.\n\
    Use - for stdin; --check validates the supported slice without output.\n\
    Literal patterns require sash-regex-check on PATH, or PROGRAM built for the target library.\n";

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(message) => {
            let _ = writeln!(io::stderr().lock(), "sash-to-cpp: {message}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() == 1 && args[0] == "--help" {
        return output(USAGE);
    }
    let (validator, args) = match args.as_slice() {
        [flag, validator, rest @ ..] if flag == "--regex-validator" => {
            (validator.as_os_str(), rest)
        }
        args => (std::ffi::OsStr::new("sash-regex-check"), args),
    };
    let (check, file) = match args {
        [file] if file == "-" || !file.to_string_lossy().starts_with('-') => (false, file),
        [flag, file] if flag == "--check" => (true, file),
        _ => return Err(USAGE.trim_end().into()),
    };
    let bytes = if file == "-" {
        let mut bytes = Vec::new();
        io::stdin()
            .read_to_end(&mut bytes)
            .map_err(|error| error.to_string())?;
        bytes
    } else {
        std::fs::read(file).map_err(|error| format!("{file:?}: {error}"))?
    };
    let translated = sash_to_cpp::translate_with_validator(&bytes, validator)?;
    if check {
        Ok(())
    } else {
        output(&translated)
    }
}

fn output(text: &str) -> Result<(), String> {
    match io::stdout().lock().write_all(text.as_bytes()) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => std::process::exit(1),
        Err(error) => Err(format!("stdout: {error}")),
    }
}
