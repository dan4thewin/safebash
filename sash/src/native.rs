//! Native target selection and the host-side linker boundary.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use cranelift_codegen::settings::Configurable;
use cranelift_codegen::{isa, settings};
use object::read::archive::{ArchiveFile, ArchiveMember};
use object::read::elf::{ElfFile64, ProgramHeader};
use object::{Architecture, Object, ObjectKind};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Target {
    X86_64,
    Aarch64,
}

impl Target {
    fn parse(name: &str) -> Result<Self, String> {
        match name {
            "x86_64" => Ok(Self::X86_64),
            "aarch64" => Ok(Self::Aarch64),
            _ => Err(format!(
                "--target={name}: unsupported target (expected aarch64 or x86_64)"
            )),
        }
    }

    pub(crate) fn host() -> Result<Self, String> {
        if std::env::consts::OS != "linux" {
            return Err("native compilation requires a Linux compiler host".into());
        }
        Self::parse(std::env::consts::ARCH)
    }

    fn triple(self) -> target_lexicon::Triple {
        match self {
            Self::X86_64 => target_lexicon::triple!("x86_64-unknown-linux-gnu"),
            Self::Aarch64 => target_lexicon::triple!("aarch64-unknown-linux-gnu"),
        }
    }

    pub(crate) fn isa(self) -> Result<isa::OwnedTargetIsa, String> {
        let builder = isa::lookup(self.triple()).map_err(|e| e.to_string())?;
        let mut flags = settings::builder();
        // Cranelift 0.130's ARM object backend supports GOT, not near ADRP/ADD relocations.
        if self == Self::Aarch64 {
            flags.set("is_pic", "true").map_err(|e| e.to_string())?;
        }
        builder
            .finish(settings::Flags::new(flags))
            .map_err(|e| e.to_string())
    }

    fn architecture(self) -> Architecture {
        match self {
            Self::X86_64 => Architecture::X86_64,
            Self::Aarch64 => Architecture::Aarch64,
        }
    }

    fn elf(self, bytes: &[u8], kind: ObjectKind) -> Result<ElfFile64<'_>, String> {
        let elf = ElfFile64::parse(bytes).map_err(|e| format!("invalid ELF: {e}"))?;
        if elf.architecture() != self.architecture()
            || !elf.is_little_endian()
            || elf.kind() != kind
        {
            return Err(format!(
                "expected little-endian 64-bit {} {kind:?} ELF",
                self.triple()
            ));
        }
        Ok(elf)
    }

    fn check_archive(self, bytes: &[u8]) -> Result<(), String> {
        let archive = ArchiveFile::parse(bytes).map_err(|e| format!("invalid archive: {e}"))?;
        if archive.is_thin() {
            return Err("runtime archive must contain its objects, not thin references".into());
        }
        let mut count = 0;
        for member in archive.members() {
            let member = member.map_err(|e| e.to_string())?;
            self.check_member(member, bytes)?;
            count += 1;
        }
        if count == 0 {
            return Err("runtime archive has no objects".into());
        }
        Ok(())
    }

    fn check_member(self, member: ArchiveMember<'_>, bytes: &[u8]) -> Result<(), String> {
        let data = member.data(bytes).map_err(|e| e.to_string())?;
        self.elf(data, ObjectKind::Relocatable)
            .map_err(|e| format!("member {:?}: {e}", String::from_utf8_lossy(member.name())))?;
        Ok(())
    }

    fn check_executable(self, path: &Path) -> Result<(), String> {
        let bytes = read_regular_file(path)?;
        let elf = self
            .elf(&bytes, ObjectKind::Executable)
            .map_err(|e| format!("linker output {}: {e}", path.display()))?;
        if elf.elf_program_headers().iter().any(|header| {
            matches!(
                header.p_type(elf.endian()),
                object::elf::PT_INTERP | object::elf::PT_DYNAMIC
            )
        }) {
            return Err(format!("linker output {} is not static", path.display()));
        }
        if elf.entry() == 0 {
            return Err(format!(
                "linker output {} has no entry point",
                path.display()
            ));
        }
        Ok(())
    }
}

/// The build checkout's runtime archive; trial DD#138's `--trace` links the
/// debug variant.
fn default_runtime(flags: &[&str]) -> &'static str {
    if flags.contains(&"--trace") {
        "../sash-rt/target/trace/release/libsash_rt.a"
    } else {
        "../sash-rt/target/release/libsash_rt.a"
    }
}

fn option_value<'a>(flags: &[&'a str], prefix: &str) -> Option<&'a str> {
    flags.iter().find_map(|flag| flag.strip_prefix(prefix))
}

fn select_path(
    value: Option<&str>,
    default: PathBuf,
    cross: bool,
    option: &str,
) -> Result<PathBuf, String> {
    match value {
        Some(path) => Ok(PathBuf::from(path)),
        None if cross => Err(format!("cross-compilation requires {option}")),
        None => Ok(default),
    }
}

pub(crate) struct Options {
    pub(crate) target: Target,
    runtime_lib: PathBuf,
    linker: PathBuf,
}

impl Options {
    pub(crate) fn parse(flags: &[&str]) -> Result<Self, String> {
        let host = Target::host()?;
        let target = option_value(flags, "--target=")
            .map(Target::parse)
            .transpose()?
            .unwrap_or(host);
        let runtime_lib = select_path(
            option_value(flags, "--runtime-lib="),
            Path::new(env!("CARGO_MANIFEST_DIR")).join(default_runtime(flags)),
            target != host,
            "--runtime-lib=FILE",
        )?;
        let linker = select_path(
            option_value(flags, "--linker="),
            PathBuf::from("ld"),
            target != host,
            "--linker=PROGRAM",
        )?;
        Ok(Self {
            target,
            runtime_lib,
            linker,
        })
    }

    /// The runtime archive, as given or defaulted.
    pub(crate) fn runtime_lib(&self) -> &Path {
        &self.runtime_lib
    }

    /// The linker's file: the path as given, or for a bare name the first
    /// executable in `PATH`, where `Command` finds it.
    pub(crate) fn linker_file(&self) -> Option<PathBuf> {
        use std::os::unix::fs::PermissionsExt;
        if self
            .linker
            .parent()
            .is_some_and(|dir| !dir.as_os_str().is_empty())
        {
            return Some(self.linker.clone());
        }
        std::env::split_paths(&std::env::var_os("PATH")?)
            .map(|dir| dir.join(&self.linker))
            .find(|path| {
                path.metadata()
                    .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
            })
    }

    pub(crate) fn runtime_path(&self) -> Result<PathBuf, String> {
        let path = self
            .runtime_lib
            .canonicalize()
            .map_err(|e| format!("runtime archive {}: {e}", self.runtime_lib.display()))?;
        let bytes = read_regular_file(&path)?;
        self.target
            .check_archive(&bytes)
            .map_err(|e| format!("runtime archive {}: {e}", path.display()))?;
        Ok(path)
    }

    pub(crate) fn link(&self, bytes: &[u8], runtime: &Path, output: &Path) -> Result<(), String> {
        let parent = output
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let mut object = tempfile::Builder::new()
            .prefix(".sash-")
            .suffix(".o")
            .tempfile_in(parent)
            .map_err(|e| {
                format!(
                    "cannot create temporary object in {}: {e}",
                    parent.display()
                )
            })?;
        let path = object.path().to_owned();
        let result = object
            .write_all(bytes)
            .map_err(|e| format!("cannot write temporary object {}: {e}", path.display()))
            .and_then(|()| self.link_output(&path, runtime, output));
        let cleanup = object
            .close()
            .map_err(|e| format!("cannot remove temporary object {}: {e}", path.display()));
        with_cleanup(result, cleanup)
    }

    fn link_output(&self, object: &Path, runtime: &Path, output: &Path) -> Result<(), String> {
        remove_output(output)
            .map_err(|e| format!("cannot remove previous output {}: {e}", output.display()))?;
        match self.run_linker(object, runtime, output) {
            Ok(()) => Ok(()),
            Err(error) => with_cleanup(
                Err(error),
                remove_output(output).map_err(|e| {
                    format!(
                        "cannot remove failed linker output {}: {e}",
                        output.display()
                    )
                }),
            ),
        }
    }

    fn run_linker(&self, object: &Path, runtime: &Path, output: &Path) -> Result<(), String> {
        // Keep -o separate: GNU ld interprets some glued names as long options.
        let status = Command::new(&self.linker)
            .arg("-o")
            .arg(output)
            .arg(object)
            .arg(runtime)
            .args([
                "-static",
                "--gc-sections",
                "-z",
                "noexecstack",
                "--strip-debug",
            ])
            .status()
            .map_err(|e| format!("cannot run linker {}: {e}", self.linker.display()))?;
        if !status.success() {
            return Err(format!(
                "linking failed: {} ({status})",
                self.linker.display()
            ));
        }
        self.target.check_executable(output)
    }
}

fn with_cleanup(result: Result<(), String>, cleanup: Result<(), String>) -> Result<(), String> {
    match (result, cleanup) {
        (Err(first), Err(second)) => Err(format!("{first}; {second}")),
        (Err(e), _) | (_, Err(e)) => Err(e),
        (Ok(()), Ok(())) => Ok(()),
    }
}

/// Write a text mode's output to a new file at `path`, replacing a previous
/// file there as the link replaces a binary. A partial file is removed.
pub(crate) fn write_output(path: &Path, bytes: &[u8]) -> Result<(), String> {
    remove_output(path)
        .map_err(|e| format!("cannot remove previous output {}: {e}", path.display()))?;
    let written = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| format!("cannot create output {}: {e}", path.display()))?
        .write_all(bytes)
        .map_err(|e| format!("cannot write output {}: {e}", path.display()));
    written.or_else(|error| {
        with_cleanup(
            Err(error),
            remove_output(path)
                .map_err(|e| format!("cannot remove failed output {}: {e}", path.display())),
        )
    })
}

fn remove_output(path: &Path) -> Result<(), String> {
    let metadata = match path.symlink_metadata() {
        Ok(metadata) => metadata,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e.to_string()),
    };
    if !metadata.is_file() && !metadata.is_symlink() {
        return Err("not a regular file or symlink".into());
    }
    std::fs::remove_file(path).map_err(|e| e.to_string())
}

fn read_regular_file(path: &Path) -> Result<Vec<u8>, String> {
    let metadata = path
        .symlink_metadata()
        .map_err(|e| format!("{}: {e}", path.display()))?;
    if !metadata.is_file() {
        return Err(format!("{}: not a regular file", path.display()));
    }
    std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))
}
