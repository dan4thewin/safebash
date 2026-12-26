//! The resolution root DD#23 resolves command paths against: a `--sysroot`
//! directory, a `--sysroot` squashfs image, or — with no `--sysroot` — the
//! build host.
//!
//! A sysroot is resolved as the kernel would resolve the same path with the
//! sysroot mounted at `/`: one component at a time, every symlink followed
//! inside the root (an absolute target restarts at the root's top, never the
//! host's), `..` taken from the directory the walk is actually in, and no more
//! than Linux's 40 links. A directory and an image differ only in how one
//! node is read, so they share the walk; the build host is the kernel's own.

use std::collections::hash_map::Entry;
use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::sync::Mutex;

use crate::legible;

/// The `--sysroot` path as given. Like every path, it need not be UTF-8.
static SYSROOT: Mutex<Option<OsString>> = Mutex::new(None);

/// Set the sysroot path for cross-compilation command resolution.
pub(crate) fn set_sysroot(path: OsString) {
    *SYSROOT.lock().unwrap() = Some(path);
}

/// Get the current sysroot path (if set).
pub(crate) fn get_sysroot() -> Option<OsString> {
    SYSROOT.lock().unwrap().clone()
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

/// Why a resolution root has no runnable facts for a path.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum PathMiss {
    /// Nothing is there.
    Absent,
    /// More links than the limit: a loop, or a chain that merely runs long.
    /// Distinct from `Absent` on purpose: the end of a loop is not an empty
    /// directory entry, and reporting it as one is a wrong answer in true
    /// answer's clothing.
    LinkLoop,
}

/// Linux's `MAXSYMLINKS`: the links one path resolution may follow in all.
/// Following the 41st is `ELOOP`.
const MAX_LINKS: u32 = 40;

/// One node of a resolution root, as a lookup reads it without following it:
/// a symlink is its raw target, left for the walk to follow.
#[derive(Clone, Debug)]
enum Node {
    Link(Vec<u8>),
    Entry(PathFacts),
}

/// A squashfs listing: absolute in-image path → node. Names are bytes, as the
/// image records them; one that is not UTF-8 is still a file.
type SquashListing = HashMap<Vec<u8>, Node>;

/// Cache of the squashfs listing, keyed by the image it was read from. The
/// key is what makes the cache safe to hold in a `static`: without it a
/// second compile against a *different* image in the same process would
/// silently be answered from the first image's listing. One compile per
/// process is all the CLI does today, so the key costs nothing and removes
/// the trap rather than documenting it.
static SQUASHFS_CACHE: Mutex<Option<(OsString, SquashListing)>> = Mutex::new(None);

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
pub(crate) fn check_sysroot(path: &OsStr) -> Result<(), String> {
    match sysroot_fault(path) {
        Some(why) => Err(format!("--sysroot={}: {why}", path.display())),
        None => Ok(()),
    }
}

/// A `.squashfs`/`.sqsh` sysroot is an image read with `unsquashfs`; any other
/// is a directory.
pub(crate) fn is_image(path: &OsStr) -> bool {
    let path = path.as_bytes();
    path.ends_with(b".squashfs") || path.ends_with(b".sqsh")
}

/// Why `path` cannot serve as a resolution root, or `None` if it can.
fn sysroot_fault(path: &OsStr) -> Option<String> {
    if is_image(path) {
        return image_sysroot_fault(path);
    }
    dir_sysroot_fault(path)
}

/// A successful read *primes* the cache, so `unsquashfs` runs exactly once
/// even though this happens long before the first path lookup.
fn image_sysroot_fault(path: &OsStr) -> Option<String> {
    match read_squashfs_listing(path) {
        Ok(entries) => {
            *SQUASHFS_CACHE.lock().unwrap() = Some((path.to_owned(), entries));
            None
        }
        Err(why) => Some(why),
    }
}

/// A directory sysroot has the identical failure shape to an unreadable image
/// — every lookup under a root that is not there reports "no such file" — so
/// it earns the same up-front answer.
fn dir_sysroot_fault(path: &OsStr) -> Option<String> {
    match std::fs::metadata(path) {
        Ok(m) if m.is_dir() => None,
        Ok(_) => Some("not a directory".to_string()),
        Err(e) => Some(e.to_string()),
    }
}

/// What the resolution root says about `path`, an absolute path.
pub(crate) fn root_path_facts(
    sysroot: &Option<OsString>,
    path: &OsStr,
) -> Result<PathFacts, PathMiss> {
    let path = path.as_bytes();
    match sysroot {
        Some(sr) if is_image(sr) => with_listing(sr, |listing| {
            resolve_in_root(path, &|key| listing.get(key).cloned())
        }),
        Some(sr) => resolve_in_root(path, &|key| dir_node(sr, key)),
        None => host_path_facts(OsStr::from_bytes(path)),
    }
}

/// Run `f` over the squashfs listing for `sysroot`.
///
/// `check_sysroot` reads the image once, before compilation starts, and
/// primes the cache, so this only ever hands back what is already there. The
/// lazy re-read this used to carry could not run — `configure` primes the
/// cache for the same `--sysroot` string that `root_path_facts` later asks
/// about — and a second, unreachable copy of the read is exactly the shape
/// that has hidden bugs here before: a fix lands on one copy and the other
/// quietly keeps the old behaviour.
///
/// The panic is orthogonal to the gate rather than a restatement of it:
/// `check_sysroot` judges the flag string, this judges the cache. It fires if
/// a second sysroot entry point appears, if the cache key changes, or if
/// priming becomes conditional.
fn with_listing<T>(sysroot: &OsStr, f: impl FnOnce(&SquashListing) -> T) -> T {
    let cache = SQUASHFS_CACHE.lock().unwrap();
    match cache.as_ref() {
        Some((root, listing)) if root == sysroot => f(listing),
        _ => panic!(
            "check_sysroot primes SQUASHFS_CACHE for the --sysroot image before \
             compilation starts, so the listing for '{}' is already here",
            sysroot.display()
        ),
    }
}

/// Resolve `path` inside a root whose nodes `lookup` reads by absolute key
/// (`/`, `/usr`, `/usr/bin`, …), following every symlink — the final one
/// included, as `exec` does.
///
/// Each component is looked up under the directory the walk is in, so a
/// symlink anywhere in the path is followed before the components after it
/// are read: `/bin/sh` finds `/usr/bin/dash` through a merged-usr `/bin ->
/// usr/bin`. Looking the whole path up at once found nothing there, and
/// rewriting `..` against the text to its left reached a different file from
/// the kernel's whenever a symlinked directory preceded it.
fn resolve_in_root(
    path: &[u8],
    lookup: &dyn Fn(&[u8]) -> Option<Node>,
) -> Result<PathFacts, PathMiss> {
    let Some(Node::Entry(root)) = lookup(b"/") else {
        return Err(PathMiss::Absent);
    };
    let mut walk = Walk {
        lookup,
        root,
        trail: Vec::new(),
        pending: Vec::new(),
        links: 0,
    };
    walk.push_components(path);
    walk.run()
}

/// The state of one `resolve_in_root`.
struct Walk<'a> {
    lookup: &'a dyn Fn(&[u8]) -> Option<Node>,
    root: PathFacts,
    /// The directories entered below the root, each with its facts. None is a
    /// symlink: a link is followed, never entered.
    trail: Vec<(Vec<u8>, PathFacts)>,
    /// The components still to resolve, the next one last.
    pending: Vec<Vec<u8>>,
    /// The symlinks followed so far.
    links: u32,
}

impl Walk<'_> {
    fn push_components(&mut self, path: &[u8]) {
        self.pending
            .extend(path.split(|&b| b == b'/').rev().map(<[u8]>::to_vec));
    }

    fn run(mut self) -> Result<PathFacts, PathMiss> {
        while let Some(name) = self.pending.pop() {
            self.step(&name)?;
        }
        Ok(self.current())
    }

    /// The node the walk is at.
    fn current(&self) -> PathFacts {
        self.trail.last().map_or(self.root, |(_, facts)| *facts)
    }

    /// Resolve one component. Only a directory has components, so anything
    /// after a file — even the empty one a trailing slash leaves — finds
    /// nothing, as `ENOTDIR` does. `..` at the top stays at the top.
    fn step(&mut self, name: &[u8]) -> Result<(), PathMiss> {
        if self.current().kind != FileKind::Directory {
            return Err(PathMiss::Absent);
        }
        match name {
            b"" | b"." => Ok(()),
            b".." => {
                self.trail.pop();
                Ok(())
            }
            _ => self.enter(name),
        }
    }

    fn enter(&mut self, name: &[u8]) -> Result<(), PathMiss> {
        match (self.lookup)(&self.key(name)) {
            None => Err(PathMiss::Absent),
            Some(Node::Entry(facts)) => {
                self.trail.push((name.to_vec(), facts));
                Ok(())
            }
            Some(Node::Link(target)) => self.follow(&target),
        }
    }

    /// The absolute key of `name` in the directory the walk is at.
    fn key(&self, name: &[u8]) -> Vec<u8> {
        let mut key = Vec::new();
        for (dir, _) in &self.trail {
            key.push(b'/');
            key.extend_from_slice(dir);
        }
        key.push(b'/');
        key.extend_from_slice(name);
        key
    }

    /// Continue through a symlink: a relative target from the link's own
    /// directory, which is where the walk already is, and an absolute one
    /// from the root's top.
    fn follow(&mut self, target: &[u8]) -> Result<(), PathMiss> {
        self.links += 1;
        if self.links > MAX_LINKS {
            return Err(PathMiss::LinkLoop);
        }
        if target.is_empty() {
            return Err(PathMiss::Absent);
        }
        if target.starts_with(b"/") {
            self.trail.clear();
        }
        self.push_components(target);
        Ok(())
    }
}

/// One node of a directory sysroot, read without following it. A symlink is
/// handed to the walk, so an absolute target is read inside the sysroot: a
/// lookup that let the host follow it answered for the build host's file of
/// that name. Every key's directories are real directories the walk has
/// entered, so only the sysroot's own path is resolved by the host — and the
/// key `/` reads `SYSROOT/`, through a symlinked sysroot.
fn dir_node(sysroot: &OsStr, key: &[u8]) -> Option<Node> {
    let path = OsString::from_vec([sysroot.as_bytes(), key].concat());
    let md = std::fs::symlink_metadata(&path).ok()?;
    if md.file_type().is_symlink() {
        let target = std::fs::read_link(&path).ok()?;
        return Some(Node::Link(target.into_os_string().into_vec()));
    }
    Some(Node::Entry(facts_from_metadata(&md)))
}

/// Build-host facts for `path`. Symlinks are followed (`metadata`, not
/// `symlink_metadata`): `/bin/sh -> dash` is a runnable program and the
/// compiler must say so. A chain that loops surfaces as `ELOOP`, the limit a
/// sysroot's walk keeps by count.
fn host_path_facts(path: &OsStr) -> Result<PathFacts, PathMiss> {
    std::fs::metadata(path)
        .map(|md| facts_from_metadata(&md))
        .map_err(|e| miss_from_io(&e))
}

fn facts_from_metadata(md: &std::fs::Metadata) -> PathFacts {
    use std::os::unix::fs::PermissionsExt;
    PathFacts {
        kind: kind_from_metadata(md),
        mode: md.permissions().mode() & 0o7777,
    }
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

/// Read the squashfs listing for `image`, or say why it cannot be read.
///
/// Separated from the cache so the up-front `--sysroot` check and the
/// resolution path share one reader: a fault must read the same whether it is
/// found before compilation starts or during it. `-lln` prints owners as
/// numbers; `-quiet` and `-no-progress` leave stdout holding the listing and
/// nothing else. All three exist from squashfs-tools 4.4.
fn read_squashfs_listing(image: &OsStr) -> Result<SquashListing, String> {
    let output = std::process::Command::new("unsquashfs")
        .args(["-lln", "-quiet", "-no-progress"])
        .arg(image_operand(image))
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
        return Err(legible::escape(why).into_owned());
    }
    parse_listing(&output.stdout)
}

/// `image` as an operand `unsquashfs` cannot mistake for an option. It reads
/// every argument up to the image as an option, so a relative `-x.squashfs`
/// was refused as one.
fn image_operand(image: &OsStr) -> OsString {
    match image.as_bytes() {
        [b'/', ..] => image.to_owned(),
        relative => OsString::from_vec([b"./", relative].concat()),
    }
}

/// Why a listing line was refused: the line is not one `unsquashfs -lln`
/// prints for an entry.
const NOT_AN_ENTRY: &str = "is not an entry as `unsquashfs -lln` prints one — a name holding \
                            a newline splits its entry across lines";
/// …a symlink's target is not the length its size column gives.
const BAD_TARGET_LENGTH: &str = "is a symlink whose target is not the length the listing gives \
                                 it — a name or target holding a newline or NUL";
/// …a symlink's target holds `->`.
const ARROW_IN_TARGET: &str = "is a symlink whose target holds `->`, which a listing cannot tell \
                               apart from a name holding a newline";
/// …the path is listed twice.
const DUPLICATE: &str = "lists a path already listed";
/// …the first line is not the image's root directory.
const ROOT_FIRST: &str = "is not the image's root directory, which `unsquashfs -lln` lists first";

/// Parse `unsquashfs -lln` output strictly: every line must be an entry
/// exactly as `print_filename` writes it, or the whole image is refused.
///
/// Strictness is what makes the listing trustworthy. A name or symlink target
/// may hold a newline, and the text after it then reads as a line of its
/// own, so a crafted image could list paths it does not contain. These rules
/// close that:
///
/// - From squashfs-tools 4.5.1, `unsquashfs` refuses an image with a name
///   holding `/` or NUL. So the text after a name's last newline holds no
///   `/`, or for a symlink holds `>` (of ` -> `) before its first `/`; and
///   every entry line starts `MODE UID/`, which has neither. Every entry is
///   listed, each directory before its contents, so a name holding a newline
///   is refused on its own line, whatever a descendant's line might spell.
/// - A symlink's target is located by its length, the size column. A newline
///   or NUL in the target leaves the text on its line shorter than that, and
///   the only way to make a shorter text fit places the true ` -> ` inside
///   the target, so a target holding `->` is refused.
///
/// Earlier releases print a name holding `/` or NUL unchecked; DD#23 records
/// that residual.
fn parse_listing(out: &[u8]) -> Result<SquashListing, String> {
    let mut listing = SquashListing::new();
    for (index, line) in out.split_inclusive(|&b| b == b'\n').enumerate() {
        line.strip_suffix(b"\n")
            .ok_or(NOT_AN_ENTRY)
            .and_then(parse_line)
            .and_then(|entry| place(&mut listing, index == 0, entry))
            .map_err(|why| listing_fault(index + 1, line, why))?;
    }
    if listing.is_empty() {
        return Err("unsquashfs listed nothing".to_string());
    }
    Ok(listing)
}

/// A refused listing line, numbered, and written so that what it holds — a
/// newline's tail, a terminal control sequence — shows rather than acts.
fn listing_fault(number: usize, line: &[u8], why: &str) -> String {
    let text = String::from_utf8_lossy(line.strip_suffix(b"\n").unwrap_or(line));
    format!(
        "line {number} of its listing {why}: '{}'",
        legible::escape(&text)
    )
}

/// Add one entry, refusing what `unsquashfs` never prints: a listing that does
/// not open with the root directory, or a path listed twice.
fn place(
    listing: &mut SquashListing,
    first: bool,
    (key, node): (Vec<u8>, Node),
) -> Result<(), &'static str> {
    let root_directory =
        key == b"/" && matches!(&node, Node::Entry(facts) if facts.kind == FileKind::Directory);
    if first && !root_directory {
        return Err(ROOT_FIRST);
    }
    match listing.entry(key) {
        Entry::Vacant(slot) => {
            slot.insert(node);
            Ok(())
        }
        Entry::Occupied(_) => Err(DUPLICATE),
    }
}

/// One listing line: `MODE UID/GID SIZE YEAR-MM-DD HH:MM PATH`, and then
/// ` -> TARGET` for a symlink.
fn parse_line(line: &[u8]) -> Result<(Vec<u8>, Node), &'static str> {
    let mut fields = Fields(line);
    let (shape, mode) = fields.mode().ok_or(NOT_AN_ENTRY)?;
    let size = fields
        .owner_size_and_time(shape == Shape::Device)
        .ok_or(NOT_AN_ENTRY)?;
    let path = fields
        .0
        .strip_prefix(b"squashfs-root")
        .ok_or(NOT_AN_ENTRY)?;
    let (name, node) = match shape.kind() {
        Some(kind) => (path, Node::Entry(PathFacts { kind, mode })),
        None => split_link(path, size)?,
    };
    Ok((key(name).ok_or(NOT_AN_ENTRY)?, node))
}

/// The in-image path a path column names: `squashfs-root` is the root, and
/// `squashfs-root/NAME…` is `/NAME…`.
fn key(name: &[u8]) -> Option<Vec<u8>> {
    match name {
        b"" => Some(b"/".to_vec()),
        [b'/', _, ..] => Some(name.to_vec()),
        _ => None,
    }
}

/// Split a symlink's path column into its name and its target, the last SIZE
/// bytes after ` -> `. Found by length rather than by searching for the arrow,
/// a name may hold ` -> `; see `parse_listing` for why the target may not.
fn split_link<'a>(path: &'a [u8], size: &[u8]) -> Result<(&'a [u8], Node), &'static str> {
    let at = std::str::from_utf8(size)
        .ok()
        .and_then(|size| size.parse::<usize>().ok())
        .and_then(|size| path.len().checked_sub(size))
        .and_then(|end| end.checked_sub(b" -> ".len()))
        .ok_or(BAD_TARGET_LENGTH)?;
    let (name, tail) = path.split_at(at);
    let target = tail.strip_prefix(b" -> ").ok_or(BAD_TARGET_LENGTH)?;
    if target.windows(2).any(|pair| pair == b"->") {
        return Err(ARROW_IN_TARGET);
    }
    Ok((name, Node::Link(target.to_vec())))
}

/// What a mode string's type character names. A device's size column is
/// `MAJOR, MINOR`, so it parses apart from the other nodes that are not
/// programs.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shape {
    Regular,
    Directory,
    Device,
    Special,
    Link,
}

impl Shape {
    fn from_type(c: u8) -> Option<Shape> {
        match c {
            b'-' => Some(Shape::Regular),
            b'd' => Some(Shape::Directory),
            b'c' | b'b' => Some(Shape::Device),
            b'p' | b's' => Some(Shape::Special),
            b'l' => Some(Shape::Link),
            _ => None,
        }
    }

    /// The kind of a node of this shape; `None` for a symlink, whose facts
    /// are its target's.
    fn kind(self) -> Option<FileKind> {
        match self {
            Shape::Regular => Some(FileKind::Regular),
            Shape::Directory => Some(FileKind::Directory),
            Shape::Device | Shape::Special => Some(FileKind::Other),
            Shape::Link => None,
        }
    }
}

/// What each of a mode string's nine permission characters may be, and the
/// bits each sets. `s` and `t` are a special bit with execute, `S` and `T`
/// one without: the case is the execute bit.
const PERMISSIONS: [&[(u8, u32)]; 9] = [
    &[(b'-', 0), (b'r', 0o400)],
    &[(b'-', 0), (b'w', 0o200)],
    &[(b'-', 0), (b'x', 0o100), (b'S', 0o4000), (b's', 0o4100)],
    &[(b'-', 0), (b'r', 0o040)],
    &[(b'-', 0), (b'w', 0o020)],
    &[(b'-', 0), (b'x', 0o010), (b'S', 0o2000), (b's', 0o2010)],
    &[(b'-', 0), (b'r', 0o004)],
    &[(b'-', 0), (b'w', 0o002)],
    &[(b'-', 0), (b'x', 0o001), (b'T', 0o1000), (b't', 0o1001)],
];

/// The mode bits the nine permission characters spell, or `None` if one is
/// not a character its position may hold.
fn permission_bits(chars: &[u8]) -> Option<u32> {
    chars
        .iter()
        .zip(PERMISSIONS)
        .try_fold(0, |mode, (c, allowed)| {
            let &(_, bits) = allowed.iter().find(|(a, _)| a == c)?;
            Some(mode | bits)
        })
}

/// A reader over one listing line, consuming its columns left to right.
struct Fields<'a>(&'a [u8]);

impl<'a> Fields<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(head)
    }

    /// The longest run of bytes `keep` accepts, if it is not empty.
    fn run(&mut self, keep: fn(&u8) -> bool) -> Option<&'a [u8]> {
        let n = self.0.iter().position(|b| !keep(b)).unwrap_or(self.0.len());
        self.take(n).filter(|run| !run.is_empty())
    }

    fn byte(&mut self, want: u8) -> Option<()> {
        self.take(1).filter(|b| b[0] == want).map(drop)
    }

    fn digits(&mut self) -> Option<&'a [u8]> {
        self.run(u8::is_ascii_digit)
    }

    /// `-?DIGITS`.
    fn signed(&mut self) -> Option<()> {
        if let Some(rest) = self.0.strip_prefix(b"-") {
            self.0 = rest;
        }
        self.digits().map(drop)
    }

    /// The type and permission characters, and the space after them.
    fn mode(&mut self) -> Option<(Shape, u32)> {
        let chars = self.take(10)?;
        self.byte(b' ')?;
        Some((Shape::from_type(chars[0])?, permission_bits(&chars[1..])?))
    }

    /// `UID/GID`, the size column, the date and the time. Returns the size
    /// column, which a symlink's line needs.
    fn owner_size_and_time(&mut self, device: bool) -> Option<&'a [u8]> {
        self.signed()?;
        self.byte(b'/')?;
        self.signed()?;
        self.run(|&b| b == b' ')?;
        let size = self.size(device)?;
        self.byte(b' ')?;
        self.timestamp()?;
        Some(size)
    }

    fn size(&mut self, device: bool) -> Option<&'a [u8]> {
        if device {
            self.device_numbers()
        } else {
            self.digits()
        }
    }

    /// `MAJOR, MINOR`, the size column of a device node.
    fn device_numbers(&mut self) -> Option<&'a [u8]> {
        self.signed()?;
        self.byte(b',')?;
        self.0 = self.0.trim_ascii_start();
        self.digits()
    }

    /// `YEAR-MM-DD HH:MM `, the year as wide as it is.
    fn timestamp(&mut self) -> Option<()> {
        const CLOCK: &[u8; 13] = b"-00-00 00:00 ";
        self.digits()?;
        let clock = self.take(CLOCK.len())?;
        clock
            .iter()
            .zip(CLOCK)
            .all(|(&b, &p)| b == p || (p == b'0' && b.is_ascii_digit()))
            .then_some(())
    }
}

/// Listing shapes no spec can produce, because `unsquashfs` never prints
/// them. Everything it does print — names holding spaces, newlines and
/// arrows, every mode character, device and non-UTF-8 lines — is pinned by
/// specs against real images in `spec/cli.sh`.
#[cfg(test)]
mod invariant_tests {
    use super::*;

    const ROOT: &str = "drwxr-xr-x 0/0 48 2026-12-26 03:05 squashfs-root\n";

    fn refusal(listing: &str) -> String {
        parse_listing(listing.as_bytes()).expect_err("the listing must be refused")
    }

    #[test]
    fn the_root_must_come_first() {
        let why = refusal("drwxr-xr-x 0/0 3 2026-12-26 03:05 squashfs-root/bin\n");
        assert!(
            why.starts_with("line 1 of its listing is not the image's root directory"),
            "{why}"
        );
        let why = refusal("-rwxr-xr-x 0/0 3 2026-12-26 03:05 squashfs-root\n");
        assert!(
            why.starts_with("line 1 of its listing is not the image's root"),
            "{why}"
        );
    }

    #[test]
    fn a_path_listed_twice_is_refused() {
        let line = "-rwxr-xr-x 0/0 3 2026-12-26 03:05 squashfs-root/tool\n";
        let why = refusal(&format!("{ROOT}{line}{line}"));
        assert!(
            why.starts_with("line 3 of its listing lists a path already listed"),
            "{why}"
        );
        let why = refusal(&format!("{ROOT}{ROOT}"));
        assert!(
            why.starts_with("line 2 of its listing lists a path"),
            "{why}"
        );
    }

    #[test]
    fn an_unterminated_last_line_is_not_an_entry() {
        let why = refusal(&format!(
            "{ROOT}-rwxr-xr-x 0/0 3 2026-12-26 03:05 squashfs-root/tool"
        ));
        assert!(
            why.starts_with("line 2 of its listing is not an entry"),
            "{why}"
        );
    }

    #[test]
    fn an_empty_listing_is_refused() {
        assert_eq!(refusal(""), "unsquashfs listed nothing");
    }

    /// The parser read a short or unknown mode string as "no permissions"
    /// and kept the line. Any column out of shape now refuses the image: the
    /// listing is either exactly what `unsquashfs` prints or untrusted.
    #[test]
    fn every_column_out_of_shape_is_refused() {
        for line in [
            "x 0/0 1 2026-12-26 03:05 squashfs-root/odd",
            "-rwxr-xr-q 0/0 1 2026-12-26 03:05 squashfs-root/odd",
            "?rwxr-xr-x 0/0 1 2026-12-26 03:05 squashfs-root/odd",
            "-rwxr-xr-x  0/0 1 2026-12-26 03:05 squashfs-root/odd",
            "-rwxr-xr-x 0:0 1 2026-12-26 03:05 squashfs-root/odd",
            "-rwxr-xr-x 0/0 1, 2 2026-12-26 03:05 squashfs-root/odd",
            "crw-rw-rw- 0/0 5 2026-12-26 03:05 squashfs-root/odd",
            "-rwxr-xr-x 0/0 1 2026-12-6 03:05 squashfs-root/odd",
            "-rwxr-xr-x 0/0 1 2026-12-26 03:05  squashfs-root/odd",
            "-rwxr-xr-x 0/0 1 2026-12-26 03:05 squashfs-rootodd",
            "-rwxr-xr-x 0/0 1 2026-12-26 03:05 squashfs-root/",
            "lrwxrwxrwx 0/0 99999999999999999999 2026-12-26 03:05 squashfs-root/l -> x",
        ] {
            let why = refusal(&format!("{ROOT}{line}\n"));
            assert!(why.starts_with("line 2 of its listing is"), "{line}: {why}");
        }
    }

    /// `with_listing` hands back a cache `check_sysroot` has already primed.
    /// It used to re-read the image when the cache missed — code that could
    /// not run, because `configure` primes for the same `--sysroot` string
    /// `root_path_facts` later asks about, and a second unreachable copy of a
    /// read is how a fix lands on one copy and misses the other.
    ///
    /// The spec suite cannot test this: it can only run `sash`, and every way
    /// of reaching the listing goes through the priming. So reach past the
    /// CLI and ask for an image the cache does not hold. The panic IS the
    /// claim that the invariant still holds; if this stops panicking, a path
    /// to the listing has appeared that does not prime, which is the finding.
    #[test]
    fn listing_requires_the_cache_to_be_primed() {
        let caught = std::panic::catch_unwind(|| {
            with_listing(OsStr::new("/no_such_image_for_this_test.squashfs"), |_| ())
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
