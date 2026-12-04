use std::collections::BTreeSet;
use std::ffi::{OsStr, OsString};
use std::io::Write;
use std::process::{Command, Stdio};

pub(crate) struct Validator {
    executable: OsString,
    checked: BTreeSet<String>,
}

impl Validator {
    pub fn new(executable: &OsStr) -> Self {
        Self {
            executable: executable.to_owned(),
            checked: BTreeSet::new(),
        }
    }

    pub fn check(&mut self, pattern: &str) -> Result<(), String> {
        if self.checked.contains(pattern) {
            return Ok(());
        }
        let mut child = Command::new(&self.executable)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| format!("regex validator {:?}: {error}", self.executable))?;
        let written = child
            .stdin
            .take()
            .expect("piped validator stdin")
            .write_all(pattern.as_bytes());
        let output = child
            .wait_with_output()
            .map_err(|error| format!("regex validator wait: {error}"))?;
        let diagnostic = String::from_utf8_lossy(&output.stderr);
        written.map_err(|error| format!("regex validator input: {error}"))?;
        match output.status.code() {
            Some(0) if output.stderr.is_empty() => {
                self.checked.insert(pattern.to_owned());
                Ok(())
            }
            Some(1) if !diagnostic.trim().is_empty() => Err(format!(
                "invalid target regex {pattern:?}: {}",
                diagnostic.trim()
            )),
            _ => Err(format!(
                "regex validator failed ({}): {}",
                output.status,
                diagnostic.trim()
            )),
        }
    }
}
