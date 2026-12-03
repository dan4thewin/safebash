use std::io::{self, Read, Write};

const USAGE: &str = "usage: sash-to-cpp [--check] FILE\n\
    Reads checked JSON IR version 6 and writes C++17 to stdout.\n\
    Use - for stdin; --check validates the supported slice without output.\n";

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
    let (check, file) = match args.as_slice() {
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
    if check {
        sash_to_cpp::check_ir(&bytes)
    } else {
        output(&sash_to_cpp::translate(&bytes)?)
    }
}

fn output(text: &str) -> Result<(), String> {
    match io::stdout().lock().write_all(text.as_bytes()) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => std::process::exit(1),
        Err(error) => Err(format!("stdout: {error}")),
    }
}
