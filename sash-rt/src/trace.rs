//! Trial DD#138: the `--trace` debug runtime's recorder.
//!
//! `sash --trace` links this crate built with the `trace` feature. Records go
//! to fd [`TRACE_FD`]: the caller's descriptor if one is open at launch,
//! otherwise a new private file `/tmp/sash-trace.PROGRAM.PID.XXXXXX` placed
//! there. The descriptor is close-on-exec, so external programs do not
//! inherit it; forked children of the program keep writing to it.
//!
//! Each record is one line, written with a single `write`:
//!
//! ```text
//! SECONDS.MICROSECONDS PID KIND [FIELDS…]
//! ```
//!
//! Field bytes outside printable ASCII, and `\` and space, are escaped as
//! `\\` or `\xNN`, so a record never spans lines and argv boundaries stay
//! exact. An `NB` note keeps its separating spaces. A record longer than the
//! buffer ends in `...`. Every failure is silent: tracing is best effort and
//! never changes the program's status or output.
//!
//! The entry points are defined in both runtime variants. Without the feature
//! they do nothing; the compiler only emits calls under `--trace`.

/// The descriptor that receives trace records.
#[cfg(feature = "trace")]
const TRACE_FD: i32 = 99;

/// Begin an `NB` record. The parts follow, then [`sash_trace_end`].
#[no_mangle]
pub extern "C" fn sash_trace_begin() -> i64 {
    #[cfg(feature = "trace")]
    active::begin_note();
    0
}

/// One piece of an `NB` record, with `write`'s shape; `fd` is ignored.
#[no_mangle]
pub extern "C" fn sash_trace_part(_fd: i64, ptr: *const u8, len: i64) -> i64 {
    #[cfg(feature = "trace")]
    if !ptr.is_null() && len > 0 {
        let bytes = unsafe { core::slice::from_raw_parts(ptr, len as usize) };
        active::note_part(bytes);
    }
    #[cfg(not(feature = "trace"))]
    let _ = (ptr, len);
    0
}

/// Finish and write the current `NB` record.
#[no_mangle]
pub extern "C" fn sash_trace_end() -> i64 {
    #[cfg(feature = "trace")]
    active::end_note();
    0
}

#[cfg(feature = "trace")]
pub(crate) use active::{chdir, exec, exec_failed, exit, fork, fork_failed, reaped, startup};

#[cfg(not(feature = "trace"))]
pub(crate) use inert::{chdir, exec, exec_failed, exit, fork, fork_failed, reaped, startup};

#[cfg(not(feature = "trace"))]
mod inert {
    #[inline(always)]
    pub(crate) fn startup() {}
    #[inline(always)]
    pub(crate) fn fork(_child: i64) {}
    #[inline(always)]
    pub(crate) fn fork_failed(_errno: i32) {}
    #[inline(always)]
    pub(crate) fn exec(_argv: *const *const u8) {}
    #[inline(always)]
    pub(crate) fn exec_failed(_path: &[u8], _errno: i32) {}
    #[inline(always)]
    pub(crate) fn reaped(_pid: i64, _status: rustix::process::WaitStatus) {}
    #[inline(always)]
    pub(crate) fn chdir(_path: &[u8], _errno: Option<i32>) {}
    #[inline(always)]
    pub(crate) fn exit(_status: i64) {}
}

#[cfg(feature = "trace")]
mod active {
    use super::TRACE_FD;
    use crate::linux_syscalls;

    const CAPACITY: usize = 4096;
    const ELLIPSIS: &[u8] = b"...";

    /// One record under construction. A process is single-threaded, and a
    /// forked child receives its own copy, so a static buffer is enough.
    struct Record {
        bytes: [u8; CAPACITY],
        len: usize,
        truncated: bool,
    }

    static mut ACTIVE: bool = false;
    static mut NOTE: Record = Record::new();
    static mut EVENT: Record = Record::new();

    impl Record {
        const fn new() -> Self {
            Record {
                bytes: [0; CAPACITY],
                len: 0,
                truncated: false,
            }
        }

        /// Reset and write the time, pid and kind prefix.
        fn start(&mut self, kind: &[u8]) {
            self.len = 0;
            self.truncated = false;
            let ts = rustix::time::clock_gettime(rustix::time::ClockId::Realtime);
            self.number(ts.tv_sec);
            self.raw(b".");
            let micros = ts.tv_nsec / 1000;
            for scale in [100_000, 10_000, 1_000, 100, 10, 1] {
                self.raw(&[b'0' + ((micros / scale) % 10) as u8]);
            }
            self.raw(b" ");
            self.number(rustix::process::getpid().as_raw_nonzero().get() as i64);
            self.raw(b" ");
            self.raw(kind);
        }

        fn raw(&mut self, bytes: &[u8]) {
            // Leave room for the ellipsis and the newline.
            let limit = CAPACITY - ELLIPSIS.len() - 1;
            for &b in bytes {
                if self.len >= limit {
                    self.truncated = true;
                    return;
                }
                self.bytes[self.len] = b;
                self.len += 1;
            }
        }

        fn number(&mut self, value: i64) {
            let mut digits = [0u8; 20];
            let mut n = value.unsigned_abs();
            let mut i = digits.len();
            loop {
                i -= 1;
                digits[i] = b'0' + (n % 10) as u8;
                n /= 10;
                if n == 0 {
                    break;
                }
            }
            if value < 0 {
                self.raw(b"-");
            }
            self.raw(&digits[i..]);
        }

        /// Escaped field bytes; `keep_spaces` is for free `NB` text.
        fn escaped(&mut self, bytes: &[u8], keep_spaces: bool) {
            const HEX: &[u8; 16] = b"0123456789abcdef";
            for &b in bytes {
                match b {
                    b'\\' => self.raw(b"\\\\"),
                    b' ' if keep_spaces => self.raw(b" "),
                    0x21..=0x7e => self.raw(&[b]),
                    _ => self.raw(&[
                        b'\\',
                        b'x',
                        HEX[usize::from(b >> 4)],
                        HEX[usize::from(b & 15)],
                    ]),
                }
            }
        }

        fn field(&mut self, bytes: &[u8]) {
            self.raw(b" ");
            self.escaped(bytes, false);
        }

        fn number_field(&mut self, label: &[u8], value: i64) {
            self.raw(b" ");
            self.raw(label);
            self.number(value);
        }

        /// Terminate and write the record in one call.
        fn emit(&mut self) {
            if self.truncated {
                let at = self.len;
                self.bytes[at..at + ELLIPSIS.len()].copy_from_slice(ELLIPSIS);
                self.len += ELLIPSIS.len();
            }
            self.bytes[self.len] = b'\n';
            self.len += 1;
            if !unsafe { ACTIVE } {
                return;
            }
            let fd = unsafe { rustix::fd::BorrowedFd::borrow_raw(TRACE_FD) };
            loop {
                match rustix::io::write(fd, &self.bytes[..self.len]) {
                    Err(rustix::io::Errno::INTR) => continue,
                    _ => return,
                }
            }
        }
    }

    fn event(kind: &[u8], fill: impl FnOnce(&mut Record)) {
        if !unsafe { ACTIVE } {
            return;
        }
        let record = unsafe { &mut EVENT };
        record.start(kind);
        fill(record);
        record.emit();
    }

    /// Select the sink before any program code runs.
    pub(crate) fn startup() {
        const CLOEXEC: usize = linux_raw_sys::general::FD_CLOEXEC as usize;
        if let Ok(flags) = linux_syscalls::fcntl_getfd(TRACE_FD) {
            let _ = linux_syscalls::fcntl_setfd(TRACE_FD, flags | CLOEXEC);
            unsafe { ACTIVE = true };
            return;
        }
        if open_private_file() {
            unsafe { ACTIVE = true };
        }
    }

    /// Create `/tmp/sash-trace.PROGRAM.PID.XXXXXX` and place it at the fd.
    fn open_private_file() -> bool {
        use rustix::fs::{Mode, OFlags};
        let mut name = [0u8; 160];
        let mut len = 0;
        let mut push = |bytes: &[u8], len: &mut usize| {
            for &b in bytes {
                if *len < name.len() - 8 {
                    name[*len] = b;
                    *len += 1;
                }
            }
        };
        push(b"/tmp/sash-trace.", &mut len);
        push(program_name(), &mut len);
        push(b".", &mut len);
        let mut pid = [0u8; 20];
        let pid_text = decimal(
            rustix::process::getpid().as_raw_nonzero().get() as u64,
            &mut pid,
        );
        push(pid_text, &mut len);
        push(b".", &mut len);
        const HEX: &[u8; 16] = b"0123456789abcdef";
        for _ in 0..16 {
            let mut random = [0u8; 3];
            if crate::fill_random(&mut random).is_err() {
                return false;
            }
            let mut at = len;
            for byte in random {
                name[at] = HEX[usize::from(byte >> 4)];
                name[at + 1] = HEX[usize::from(byte & 15)];
                at += 2;
            }
            name[at] = 0;
            let Ok(path) = core::ffi::CStr::from_bytes_with_nul(&name[..=at]) else {
                return false;
            };
            let flags =
                OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::APPEND | OFlags::CLOEXEC;
            match rustix::fs::openat(rustix::fs::CWD, path, flags, Mode::RUSR | Mode::WUSR) {
                Ok(file) => {
                    use rustix::fd::AsRawFd;
                    let placed = unsafe { linux_syscalls::dup2(file.as_raw_fd(), TRACE_FD) };
                    const CLOEXEC: usize = linux_raw_sys::general::FD_CLOEXEC as usize;
                    return placed.is_ok()
                        && linux_syscalls::fcntl_setfd(TRACE_FD, CLOEXEC).is_ok();
                }
                Err(rustix::io::Errno::EXIST) => continue,
                Err(_) => return false,
            }
        }
        false
    }

    /// The basename of argv[0], limited to a safe file-name alphabet.
    fn program_name() -> &'static [u8] {
        static mut NAME: [u8; 64] = [0; 64];
        static mut LEN: usize = 0;
        let argv = unsafe { crate::sash_argv };
        let arg0 = if argv.is_null() {
            core::ptr::null()
        } else {
            unsafe { *argv }
        };
        if arg0.is_null() {
            return b"program";
        }
        let bytes = unsafe { crate::cstr_bytes(arg0) };
        let base = match bytes.iter().rposition(|&b| b == b'/') {
            Some(i) => &bytes[i + 1..],
            None => bytes,
        };
        unsafe {
            LEN = 0;
            for &b in base.iter().take(NAME.len()) {
                NAME[LEN] = if b.is_ascii_alphanumeric() || b == b'-' || b == b'_' {
                    b
                } else {
                    b'_'
                };
                LEN += 1;
            }
            if LEN == 0 {
                return b"program";
            }
            &NAME[..LEN]
        }
    }

    fn decimal(mut n: u64, buf: &mut [u8; 20]) -> &[u8] {
        let mut i = buf.len();
        loop {
            i -= 1;
            buf[i] = b'0' + (n % 10) as u8;
            n /= 10;
            if n == 0 {
                break;
            }
        }
        &buf[i..]
    }

    pub(crate) fn begin_note() {
        let note = unsafe { &mut NOTE };
        note.start(b"NB");
        note.raw(b" ");
    }

    pub(crate) fn note_part(bytes: &[u8]) {
        unsafe { NOTE.escaped(bytes, true) };
    }

    pub(crate) fn end_note() {
        unsafe { NOTE.emit() };
    }

    pub(crate) fn fork(child: i64) {
        event(b"fork", |r| r.number_field(b"", child));
    }

    pub(crate) fn fork_failed(errno: i32) {
        event(b"fork-failed", |r| r.number_field(b"errno=", errno as i64));
    }

    /// The argv about to be executed (a NUL-terminated pointer array).
    pub(crate) fn exec(argv: *const *const u8) {
        event(b"exec", |r| {
            let mut i = 0;
            loop {
                let arg = unsafe { *argv.add(i) };
                if arg.is_null() {
                    break;
                }
                r.field(unsafe { crate::cstr_bytes(arg) });
                i += 1;
            }
        });
    }

    pub(crate) fn exec_failed(path: &[u8], errno: i32) {
        event(b"exec-failed", |r| {
            r.field(path);
            r.number_field(b"errno=", errno as i64);
        });
    }

    pub(crate) fn reaped(pid: i64, status: rustix::process::WaitStatus) {
        event(b"reap", |r| {
            r.number_field(b"", pid);
            if let Some(code) = status.exit_status() {
                r.number_field(b"exit=", code as i64);
            } else if let Some(signal) = status.terminating_signal() {
                r.number_field(b"signal=", signal as i64);
            } else {
                r.raw(b" other");
            }
        });
    }

    pub(crate) fn chdir(path: &[u8], errno: Option<i32>) {
        match errno {
            None => event(b"cd", |r| r.field(path)),
            Some(errno) => event(b"cd-failed", |r| {
                r.field(path);
                r.number_field(b"errno=", errno as i64);
            }),
        }
    }

    pub(crate) fn exit(status: i64) {
        event(b"exit", |r| r.number_field(b"", status));
    }
}
