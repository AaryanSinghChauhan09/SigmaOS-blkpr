// SPDX-License-Identifier: GPL-3.0-or-later
//! SigmaOS-blkpr engine — a faithful port of util-linux 2.41.3
//! `sys-utils/blkpr.c`.
//!
//! Issues IOC_PR_* persistent-reservation ioctls on a block device.
//!
//! `unsafe` is used for ioctls and libc stdio — no safe-std
//! equivalent exists.

#![warn(missing_docs)]

use std::ffi::{CStr, CString};
use std::sync::OnceLock;

// ------------------------------------------------------------------
// diagnostics
// ------------------------------------------------------------------

static PROG: OnceLock<String> = OnceLock::new();

/// Set the program name used in diagnostics.
pub fn set_prog(name: &str) {
    let _ = PROG.set(name.to_string());
}

fn prog() -> &'static str {
    PROG.get().map(String::as_str).unwrap_or("blkdiscard")
}

/// Write bytes to the real glibc `stdout` FILE.
pub fn stdout_write_bytes(b: &[u8]) {
    if b.is_empty() {
        return;
    }
    // SAFETY: stdout is a valid FILE*; fwrite on a plain buffer.
    unsafe {
        libc::fwrite(b.as_ptr() as *const libc::c_void, 1, b.len(), stdout);
    }
}

/// Write a string to stdout.
pub fn stdout_write(s: &str) {
    stdout_write_bytes(s.as_bytes());
}

extern "C" {
    /// The real glibc `stdout` global.
    static stdout: *mut libc::FILE;
}

/// Write bytes to stderr without panicking.
pub fn stderr_write_bytes(s: &[u8]) {
    use std::io::Write;
    let mut e = std::io::stderr().lock();
    let _ = e.write_all(s);
    let _ = e.flush();
}

/// Write a line to stderr without panicking.
pub fn stderr_write(s: &str) {
    stderr_write_bytes(s.as_bytes());
}

/// `warnx`: `<prog>: <msg>`.
pub fn warnx(msg: &str) {
    stderr_write(&format!("{}: {}\n", prog(), msg));
}

/// `warn`: `<prog>: <msg>: <strerror(errno)>`.
pub fn warn_errno(msg: &str, errno: i32) {
    stderr_write(&format!("{}: {}: {}\n", prog(), msg, errno_str(errno)));
}

/// `err`: `<prog>: <msg>: <strerror(errno)>` then exit `code`.
pub fn err_errno(code: i32, msg: &str, errno: i32) -> ! {
    warn_errno(msg, errno);
    std::process::exit(code);
}

/// `errx`: `<prog>: <msg>` then exit `code`.
pub fn errx(code: i32, msg: &str) -> ! {
    stderr_write(&format!("{}: {}\n", prog(), msg));
    std::process::exit(code);
}

/// `errtryhelp`: diagnostic + Try-line then exit `code`.
pub fn errtryhelp(code: i32, msg: &str) -> ! {
    stderr_write(&format!("{}: {}\n", prog(), msg));
    stderr_write(&format!("Try '{} --help' for more information.\n", prog()));
    std::process::exit(code);
}

/// `strerror(3)` text.
pub fn errno_str(e: i32) -> String {
    // SAFETY: strerror returns a pointer to a static/thread-local
    // buffer; contents are copied out immediately.
    unsafe {
        let p = libc::strerror(e);
        if p.is_null() {
            String::new()
        } else {
            CStr::from_ptr(p).to_string_lossy().into_owned()
        }
    }
}

fn errno_now() -> i32 {
    // SAFETY: thread-local errno.
    unsafe { *libc::__errno_location() }
}

/// Flush stdout; `Err(errno)` on pending write error (`close_stdout`).
pub fn flush_stdout() -> Result<(), i32> {
    // SAFETY: stdout is a valid FILE* for the process lifetime.
    unsafe {
        if libc::ferror(stdout) != 0 {
            return Err(errno_now());
        }
        libc::fflush(stdout);
        if libc::ferror(stdout) != 0 {
            return Err(errno_now());
        }
    }
    Ok(())
}

/// `close_stdout_atexit` behaviour.
pub fn close_stdout_or_exit(code: i32) -> ! {
    if let Err(e) = flush_stdout() {
        if e == 0 {
            errx(1, "write error");
        } else {
            err_errno(1, "write error", e);
        }
    }
    std::process::exit(code);
}

/// Apply the locale from the environment.
pub fn init() {
    // SAFETY: setlocale is a plain libc call.
    unsafe {
        libc::setlocale(libc::LC_ALL, c"".as_ptr());
    }
}
// ------------------------------------------------------------------
// ul_parse_size port (for -l/-o/-p) — errno-reporting variant
// ------------------------------------------------------------------

const EINVAL: i32 = libc::EINVAL;
const ERANGE: i32 = libc::ERANGE;

fn digit_val(c: u8) -> Option<u32> {
    match c {
        b'0'..=b'9' => Some((c - b'0') as u32),
        b'a'..=b'f' => Some((c - b'a' + 10) as u32),
        b'A'..=b'F' => Some((c - b'A' + 10) as u32),
        _ => None,
    }
}

fn strtoumax_base0(s: &[u8], start: usize) -> Result<(u64, usize), i32> {
    let mut i = start;
    while i < s.len() && is_space_c(s[i]) {
        i += 1;
    }
    let mut neg = false;
    if i < s.len() && (s[i] == b'+' || s[i] == b'-') {
        neg = s[i] == b'-';
        i += 1;
    }
    let (base, mut j): (u32, usize) = if i + 1 < s.len() && s[i] == b'0' {
        if matches!(s[i + 1], b'x' | b'X') {
            let mut k = i + 2;
            let mut any = false;
            while k < s.len() && digit_val(s[k]).is_some() {
                any = true;
                k += 1;
            }
            if any {
                (16, i + 2)
            } else {
                (8, i)
            }
        } else {
            (8, i)
        }
    } else {
        (10, i)
    };
    let _ = base;
    let mut val: u64 = 0;
    let mut any = false;
    let mut overflow = false;
    while j < s.len() {
        let d = match digit_val(s[j]) {
            Some(d) if d < base => d,
            _ => break,
        };
        any = true;
        match val
            .checked_mul(base as u64)
            .and_then(|v| v.checked_add(d as u64))
        {
            Some(v) => val = v,
            None => overflow = true,
        }
        j += 1;
    }
    if !any {
        return Ok((0, start));
    }
    if overflow {
        return Err(ERANGE);
    }
    if neg {
        val = val.wrapping_neg();
    }
    Ok((val, j))
}

fn do_scale_by_power(x: &mut u64, base: u64, power: u32) -> Result<(), i32> {
    for _ in 0..power {
        if u64::MAX / base < *x {
            return Err(ERANGE);
        }
        *x *= base;
    }
    Ok(())
}

/// `ul_parse_size` — returns Ok(value) or Err(errno).
pub fn parse_size(s: &str) -> Result<u64, i32> {
    let b = s.as_bytes();
    let mut i = 0usize;
    while i < b.len() && is_space_c(b[i]) {
        i += 1;
    }
    let t = &s[i..];
    if t.starts_with('-') {
        return Err(EINVAL);
    }
    let s_bytes = s.as_bytes();
    let (mut x, mut p) = strtoumax_base0(s_bytes, 0)?;
    if p == 0 {
        return Err(EINVAL);
    }
    if p >= s_bytes.len() {
        return Ok(x);
    }

    let suf = b"KMGTPEZY";
    let suf2 = b"kmgtpezy";
    let mut frac: u64 = 0;
    let mut frac_zeros = 0usize;
    let mut base: u64 = 1024;
    let mut rc: i32 = 0;

    loop {
        let p1 = s_bytes.get(p + 1).copied();
        let p2 = s_bytes.get(p + 2).copied();
        let p3 = s_bytes.get(p + 3).copied();
        if p1 == Some(b'i') && matches!(p2, Some(b'B') | Some(b'b')) && p3.is_none() {
            base = 1024;
        } else if matches!(p1, Some(b'B') | Some(b'b')) && p2.is_none() {
            base = 1000;
        } else if p1.is_some() {
            if frac == 0 && s_bytes[p] == b'.' {
                let mut f = p + 1;
                while f < s_bytes.len() && s_bytes[f] == b'0' {
                    frac_zeros += 1;
                    f += 1;
                }
                if f < s_bytes.len() && s_bytes[f].is_ascii_digit() {
                    let (fv, fe) = strtoumax_base0(s_bytes, f)?;
                    frac = fv;
                    f = fe;
                    p = f;
                } else {
                    p = f;
                }
                if frac != 0 && (p >= s_bytes.len()) {
                    return Err(EINVAL);
                }
                continue;
            }
            return Err(EINVAL);
        }
        let c = s_bytes[p];
        let pwr = suf
            .iter()
            .position(|&k| k == c)
            .or_else(|| suf2.iter().position(|&k| k == c));
        match pwr {
            Some(pos) => {
                let pwr = pos as u32 + 1;
                if let Err(e) = do_scale_by_power(&mut x, base, pwr) {
                    rc = e;
                }
                if frac != 0 && pwr != 0 {
                    let mut frac_base: u64 = 1;
                    let _ = do_scale_by_power(&mut frac_base, base, pwr);
                    let mut frac_div: u64 = 10;
                    let mut frac_poz: u64 = 1;
                    while frac_div < frac {
                        if frac_div <= u64::MAX / 10 {
                            frac_div *= 10;
                        } else {
                            frac /= 10;
                        }
                    }
                    for _ in 0..frac_zeros {
                        if frac_div <= u64::MAX / 10 {
                            frac_div *= 10;
                        } else {
                            frac /= 10;
                        }
                    }
                    loop {
                        let seg = frac % 10;
                        let seg_div = frac_div / frac_poz;
                        frac /= 10;
                        frac_poz = frac_poz.wrapping_mul(10);
                        if seg != 0 && seg_div / seg != 0 {
                            x = x.wrapping_add(frac_base / (seg_div / seg));
                        }
                        if frac == 0 {
                            break;
                        }
                    }
                }
                if rc != 0 {
                    return Err(rc);
                }
                return Ok(x);
            }
            None => return Err(EINVAL),
        }
    }
}

/// `strtosize_or_err(optarg, msg)`.
pub fn strtosize_or_err(s: &str, msg: &str) -> u64 {
    match parse_size(s) {
        Ok(v) => v,
        Err(e) => {
            let m = format!("{}: '{}'", msg, s);
            if e != 0 {
                err_errno(1, &m, e);
            } else {
                errx(1, &m);
            }
        }
    }
}

/// C `isspace` (C locale).
pub fn is_space_c(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

// ------------------------------------------------------------------
// persistent reservations (linux/pr.h)
// ------------------------------------------------------------------

/// `PR_WRITE_EXCLUSIVE` reservation type.
pub const PR_WRITE_EXCLUSIVE: i32 = 1;
/// `PR_EXCLUSIVE_ACCESS` reservation type.
pub const PR_EXCLUSIVE_ACCESS: i32 = 2;
/// `PR_WRITE_EXCLUSIVE_REG_ONLY` reservation type.
pub const PR_WRITE_EXCLUSIVE_REG_ONLY: i32 = 3;
/// `PR_EXCLUSIVE_ACCESS_REG_ONLY` reservation type.
pub const PR_EXCLUSIVE_ACCESS_REG_ONLY: i32 = 4;
/// `PR_WRITE_EXCLUSIVE_ALL_REGS` reservation type.
pub const PR_WRITE_EXCLUSIVE_ALL_REGS: i32 = 5;
/// `PR_EXCLUSIVE_ACCESS_ALL_REGS` reservation type.
pub const PR_EXCLUSIVE_ACCESS_ALL_REGS: i32 = 6;

/// PR_FL_IGNORE_KEY
/// `PR_FL_IGNORE_KEY` command flag.
pub const PR_FL_IGNORE_KEY: i32 = 1;

// IOC_PR_* = _IOW('p', nr, struct) on LP64:
// _IOW dir=1, type='p'(0x70), nr, size -> (1<<30)|(0x70<<8)|nr|(size<<16)
const IOC_PR_REGISTER: libc::c_ulong = _iow(200, 24);
const IOC_PR_RESERVE: libc::c_ulong = _iow(201, 16);
const IOC_PR_RELEASE: libc::c_ulong = _iow(202, 16);
const IOC_PR_PREEMPT: libc::c_ulong = _iow(203, 24);
const IOC_PR_PREEMPT_ABORT: libc::c_ulong = _iow(204, 24);
const IOC_PR_CLEAR: libc::c_ulong = _iow(205, 16);

const fn _iow(nr: u32, size: u32) -> libc::c_ulong {
    (1 << 30) | (0x70 << 8) | nr as libc::c_ulong | ((size as libc::c_ulong) << 16)
}

#[repr(C)]
struct PrRegistration {
    old_key: u64,
    new_key: u64,
    flags: u32,
    pad: u32,
}

#[repr(C)]
struct PrReservation {
    key: u64,
    type_: u32,
    flags: u32,
}

#[repr(C)]
struct PrPreempt {
    old_key: u64,
    new_key: u64,
    type_: u32,
    flags: u32,
}

#[repr(C)]
struct PrClear {
    key: u64,
    flags: u32,
    pad: u32,
}

// ------------------------------------------------------------------
// name tables (order = C array order)
// ------------------------------------------------------------------

/// A named command/type/flag entry with its help text.
pub struct Named {
    /// ioctl command or pr_type/pr_flag value.
    pub type_: i32,
    /// option string (e.g. "register").
    pub name: &'static str,
    /// help text printed by usage().
    pub desc: &'static str,
}

/// Supported reservation types, in help order.
pub const PR_TYPES: &[Named] = &[
    Named { type_: PR_WRITE_EXCLUSIVE, name: "write-exclusive",
        desc: "  * write-exclusive: Only the initiator that owns the reservation can\n    write to the device. Any initiator can read from the device.\n" },
    Named { type_: PR_EXCLUSIVE_ACCESS, name: "exclusive-access",
        desc: "  * exclusive-access: Only the initiator that owns the reservation can\n    access the device.\n" },
    Named { type_: PR_WRITE_EXCLUSIVE_REG_ONLY, name: "write-exclusive-reg-only",
        desc: "  * write-exclusive-reg-only: Only initiators with a registered key can\n    write to the device, any initiator can read from the device.\n" },
    Named { type_: PR_EXCLUSIVE_ACCESS_REG_ONLY, name: "exclusive-access-reg-only",
        desc: "  * exclusive-access-reg-only: Only initiators with a registered key can\n    access the device.\n" },
    Named { type_: PR_WRITE_EXCLUSIVE_ALL_REGS, name: "write-exclusive-all-regs",
        desc: "  * write-exclusive-all-regs: Only initiators with a registered key can\n    write to the device.  Any initiator can read from the device.  All\n    initiators with a registered key are considered reservation holders.\n    Please reference the SPC spec on the meaning of a reservation holder\n    if you want to use this type.\n" },
    Named { type_: PR_EXCLUSIVE_ACCESS_ALL_REGS, name: "exclusive-access-all-regs",
        desc: "  * exclusive-access-all-regs: Only initiators with a registered key can\n    access the device.  All initiators with a registered key are considered\n    reservation holders. Please reference the SPC spec on the meaning of\n    a reservation holder if you want to use this type.\n" },
];

/// Supported commands, in help order.
pub const PR_COMMANDS: &[Named] = &[
    Named { type_: IOC_PR_REGISTER as i32, name: "register",
        desc: "  * register: This command registers a new reservation if the key argument\n    is non-null. If no existing reservation exists oldkey must be zero, if\n    an existing reservation should be replaced oldkey must contain the old\n    reservation key. If the key argument is 0 it unregisters the existing\n    reservation passed in oldkey.\n" },
    Named { type_: IOC_PR_RESERVE as i32, name: "reserve",
        desc: "  * reserve: This command reserves the device and thus restricts access for\n    other devices based on the type argument.  The key argument must be\n    the existing reservation key for the device as acquired by the register,\n    preempt, preempt-abort commands.\n" },
    Named { type_: IOC_PR_RELEASE as i32, name: "release",
        desc: "  * release: This command releases the reservation specified by key and flags\n    and thus removes any access restriction implied by it.\n" },
    Named { type_: IOC_PR_PREEMPT as i32, name: "preempt",
        desc: "  * preempt: This command releases the existing reservation referred to by\n    old_key and replaces it with a new reservation of type for the\n    reservation key key.\n" },
    Named { type_: IOC_PR_PREEMPT_ABORT as i32, name: "preempt-abort",
        desc: "  * preempt-abort: This command works like preempt except that it also aborts\n    any outstanding command sent over a connection identified by oldkey.\n" },
    Named { type_: IOC_PR_CLEAR as i32, name: "clear",
        desc: "  * clear: This command unregisters both key and any other reservation\n    key registered with the device and drops any existing reservation.\n" },
];

/// Supported command flags, in help order.
pub const PR_FLAGS: &[Named] = &[
    Named { type_: PR_FL_IGNORE_KEY, name: "ignore-key",
        desc: "  * ignore-key: Ignore the existing reservation key.  This is commonly\n    supported for register command, and some implementation may support\n    the flag for reserve command.\n" },
];

/// `parse_type_by_str` — exact-name lookup, -1 on miss.
pub fn parse_named(tbl: &[Named], s: &str) -> i32 {
    for n in tbl {
        if n.name == s {
            return n.type_;
        }
    }
    -1
}

/// `print_type` — concatenated help descriptions.
pub fn print_named(tbl: &[Named]) -> String {
    let mut out = String::new();
    for n in tbl {
        out.push_str(n.desc);
        out.push('\n');
    }
    out
}

// ------------------------------------------------------------------
// do_pr
// ------------------------------------------------------------------

/// `do_pr` — open O_RDWR, issue the IOC_PR_* ioctl, map errors.
/// Exits the process on every path (like the C function).
pub fn do_pr(path: &[u8], key: u64, oldkey: u64, op: i32, type_: i32, flag: i32) -> ! {
    let cpath = match CString::new(path) {
        Ok(c) => c,
        Err(_) => {
            let shown = String::from_utf8_lossy(path);
            errx(1, &format!("cannot open {}: Invalid argument", shown));
        }
    };
    // SAFETY: plain open(2).
    let fd = unsafe { libc::open(cpath.as_ptr(), libc::O_RDWR) };
    if fd < 0 {
        let e = errno_now();
        err_errno(
            1,
            &format!("cannot open {}", String::from_utf8_lossy(path)),
            e,
        );
    }

    let ret: libc::c_int = unsafe {
        match op {
            x if x == IOC_PR_REGISTER as i32 => {
                let mut r = PrRegistration {
                    old_key: oldkey,
                    new_key: key,
                    flags: flag as u32,
                    pad: 0,
                };
                libc::ioctl(fd, IOC_PR_REGISTER, &mut r)
            }
            x if x == IOC_PR_RESERVE as i32 || x == IOC_PR_RELEASE as i32 => {
                let mut r = PrReservation {
                    key,
                    type_: type_ as u32,
                    flags: flag as u32,
                };
                libc::ioctl(fd, op as libc::c_ulong, &mut r)
            }
            x if x == IOC_PR_PREEMPT as i32 || x == IOC_PR_PREEMPT_ABORT as i32 => {
                let mut r = PrPreempt {
                    old_key: oldkey,
                    new_key: key,
                    type_: type_ as u32,
                    flags: flag as u32,
                };
                libc::ioctl(fd, op as libc::c_ulong, &mut r)
            }
            x if x == IOC_PR_CLEAR as i32 => {
                let mut r = PrClear {
                    key,
                    flags: flag as u32,
                    pad: 0,
                };
                libc::ioctl(fd, IOC_PR_CLEAR, &mut r)
            }
            _ => {
                libc::close(fd);
                set_errno(libc::EINVAL);
                err_errno(1, "unknown command", libc::EINVAL);
            }
        }
    };

    unsafe { libc::close(fd) };
    if ret < 0 {
        let e = errno_now();
        err_errno(1, "pr ioctl failed", e);
    }
    if ret > 0 {
        errx(
            1,
            &format!(
                "error code 0x{:x}, for more detailed information see specification of device model.",
                ret
            ),
        );
    }
    std::process::exit(0);
}

/// Set the thread-local `errno` (models C assignments).
pub fn set_errno(e: i32) {
    // SAFETY: thread-local errno.
    unsafe { *libc::__errno_location() = e };
}
