// SPDX-License-Identifier: GPL-3.0-or-later
//! `blkpr` — manage persistent reservations on a device.
//!
//! Faithful port of util-linux 2.41.3 `sys-utils/blkpr.c`.

#![forbid(unsafe_code)]

use sigmaos_blkpr as bp;
use std::env;
use std::os::unix::ffi::OsStrExt;
use std::process::exit;
use std::sync::OnceLock;

static ARGV0: OnceLock<String> = OnceLock::new();
static PROG: OnceLock<String> = OnceLock::new();

fn argv0_raw() -> &'static str {
    ARGV0.get().map(String::as_str).unwrap_or("blkpr")
}
fn prog() -> &'static str {
    PROG.get().map(String::as_str).unwrap_or("blkpr")
}

fn usage() -> ! {
    let mut out = String::new();
    out.push('\n');
    out.push_str("Usage:\n");
    out.push_str(&format!(" {} [options] <device>\n", prog()));
    out.push_str("\nManage persistent reservations on a device.\n\n");
    out.push_str("Options:\n");
    out.push_str(" -c, --command <cmd>      command for persistent reservations\n");
    out.push_str(" -k, --key <num>          key to operate on\n");
    out.push_str(" -K, --oldkey <num>       old key to operate on\n");
    out.push_str(" -f, --flag <flag>        command flag\n");
    out.push_str(" -t, --type <type>        command type\n\n");
    out.push_str(" -h, --help               display this help\n");
    out.push_str(" -V, --version            display version\n\n");
    out.push_str("Arguments:\n");
    out.push_str(" <cmd> is a command; available commands are:\n");
    out.push_str(&bp::print_named(bp::PR_COMMANDS));
    out.push_str(" <flag> is a command flag; available flags are:\n");
    out.push_str(&bp::print_named(bp::PR_FLAGS));
    out.push_str(" <type> is a command type; available types are:\n");
    out.push_str(&bp::print_named(bp::PR_TYPES));
    out.push_str("\nFor more details see blkpr(8).\n");
    bp::stdout_write(&out);
    bp::close_stdout_or_exit(0);
}

fn version() -> ! {
    bp::stdout_write("blkpr from util-linux 2.41.3\n");
    bp::close_stdout_or_exit(0);
}

/// getopt diagnostic + Try-line, exit 1 (`errtryhelp`).
fn gopt_err(msg: &str) -> ! {
    bp::stderr_write(&format!("{}: {}\n", argv0_raw(), msg));
    bp::stderr_write(&format!("Try '{} --help' for more information.\n", prog()));
    exit(1);
}

/// Long option table in declaration order: (name, char, has_arg).
const LONGOPTS: &[(&str, u8, bool)] = &[
    ("help", b'h', false),
    ("version", b'V', false),
    ("command", b'c', true),
    ("key", b'k', true),
    ("oldkey", b'K', true),
    ("flag", b'f', true),
    ("type", b't', true),
];

struct Opts {
    key: u64,
    oldkey: u64,
    command: i32,
    type_: i32,
    flag: i32,
    path: Option<Vec<u8>>,
    extra: bool,
}

/// Apply one resolved option, like the C switch. `errno` is EINVAL
/// for the whole getopt loop (set before it in C), so `err` on
/// unknown command/type/flag appends ": Invalid argument".
fn apply(o: &mut Opts, c: u8, arg: Option<&[u8]>) {
    let s = || String::from_utf8_lossy(arg.unwrap_or(b"")).into_owned();
    match c {
        b'k' => o.key = bp::strtosize_or_err(&s(), "failed to parse key"),
        b'K' => o.oldkey = bp::strtosize_or_err(&s(), "failed to parse old key"),
        b'c' => {
            o.command = bp::parse_named(bp::PR_COMMANDS, &s());
            if o.command < 0 {
                bp::err_errno(1, "unknown command", libc::EINVAL);
            }
        }
        b't' => {
            o.type_ = bp::parse_named(bp::PR_TYPES, &s());
            if o.type_ < 0 {
                bp::err_errno(1, "unknown type", libc::EINVAL);
            }
        }
        b'f' => {
            o.flag = bp::parse_named(bp::PR_FLAGS, &s());
            if o.flag < 0 {
                bp::err_errno(1, "unknown flag", libc::EINVAL);
            }
        }
        b'h' => usage(),
        b'V' => version(),
        _ => unreachable!(),
    }
}

/// getopt_long("hVc:k:K:f:t:") emulation — permuting; operands keep
/// relative order; `--` ends options; `POSIXLY_CORRECT` stops at the
/// first non-option.
fn getopt(args: &[Vec<u8>]) -> Opts {
    let mut o = Opts {
        key: 0,
        oldkey: 0,
        command: -1,
        type_: -1,
        flag: 0,
        path: None,
        extra: false,
    };
    let posix = env::var_os("POSIXLY_CORRECT").is_some();
    let mut i = 0usize;
    let mut boundary = false;
    let mut operands: Vec<&[u8]> = Vec::new();
    while i < args.len() {
        let a = &args[i];
        if boundary {
            operands.push(a);
            i += 1;
            continue;
        }
        let b = a.as_slice();
        if b == b"--" {
            boundary = true;
            i += 1;
            continue;
        }
        if b.len() <= 1 || b[0] != b'-' {
            if posix {
                operands.extend(args[i..].iter().map(Vec::as_slice));
                break;
            }
            operands.push(a);
            i += 1;
            continue;
        }
        if b[1] == b'-' {
            // long option
            let body = &b[2..];
            let eq = body.iter().position(|&c| c == b'=');
            let (name, attached) = match eq {
                Some(p) => (&body[..p], Some(&body[p + 1..])),
                None => (body, None),
            };
            let mut cands: Vec<&'static str> = Vec::new();
            for (lname, _, _) in LONGOPTS {
                if lname.as_bytes().starts_with(name) {
                    cands.push(*lname);
                }
            }
            let elem_str = String::from_utf8_lossy(b);
            let chosen = if cands.len() == 1 {
                cands[0]
            } else if cands.iter().any(|l| l.as_bytes() == name) {
                *cands.iter().find(|l| l.as_bytes() == name).unwrap()
            } else if cands.is_empty() {
                gopt_err(&format!("unrecognized option '{elem_str}'"));
            } else {
                let list: String = cands.iter().map(|c| format!(" '--{c}'")).collect();
                gopt_err(&format!(
                    "option '{elem_str}' is ambiguous; possibilities:{list}"
                ));
            };
            let (_, ch, req) = *LONGOPTS.iter().find(|(l, _, _)| *l == chosen).unwrap();
            let arg: Option<Vec<u8>> = if let Some(v) = attached {
                Some(v.to_vec())
            } else if req {
                i += 1;
                if i >= args.len() {
                    gopt_err(&format!("option '--{chosen}' requires an argument"));
                }
                Some(args[i].clone())
            } else {
                None
            };
            if !req && attached.is_some() {
                gopt_err(&format!("option '--{chosen}' doesn't allow an argument"));
            }
            apply(&mut o, ch, arg.as_deref());
            i += 1;
            continue;
        }
        // short cluster
        let mut j = 1usize;
        while j < b.len() {
            let c = b[j];
            match c {
                b'h' | b'V' => {
                    apply(&mut o, c, None);
                }
                b'c' | b'k' | b'K' | b'f' | b't' => {
                    let argb: Vec<u8> = if j + 1 < b.len() {
                        b[j + 1..].to_vec()
                    } else {
                        i += 1;
                        if i >= args.len() {
                            gopt_err(&format!("option requires an argument -- '{}'", c as char));
                        }
                        args[i].clone()
                    };
                    apply(&mut o, c, Some(&argb));
                    j = b.len();
                }
                _ => {
                    let mut bytes = format!("{}: invalid option -- '", argv0_raw()).into_bytes();
                    bytes.push(c);
                    bytes.extend_from_slice(b"'\n");
                    use std::io::Write;
                    let _ = std::io::stderr().write_all(&bytes);
                    eprintln!("Try '{} --help' for more information.", prog());
                    exit(1);
                }
            }
            j += 1;
        }
        i += 1;
    }
    // C: optind/argv — operands in order; argv[optind] is the device.
    if operands.is_empty() {
        bp::errx(1, "no device specified");
    }
    o.path = Some(operands[0].to_vec());
    o.extra = operands.len() > 1;
    o
}

fn main() {
    let raw0 = env::args_os()
        .next()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "blkpr".to_string());
    let _ = ARGV0.set(raw0);
    let base = std::path::Path::new(argv0_raw())
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "blkpr".to_string());
    let _ = PROG.set(base);
    bp::set_prog(prog());
    bp::init();

    // C presets errno = EINVAL before the getopt loop; unknown
    // command/type/flag err() calls therefore append
    // ": Invalid argument".
    bp::set_errno(libc::EINVAL);

    let args: Vec<Vec<u8>> = env::args_os()
        .skip(1)
        .map(|a| a.as_bytes().to_vec())
        .collect();
    let o = getopt(&args);

    if o.extra {
        bp::warnx("unexpected number of arguments");
        bp::stderr_write(&format!("Try '{} --help' for more information.\n", prog()));
        exit(1);
    }

    bp::do_pr(
        o.path.as_deref().unwrap_or(b""),
        o.key,
        o.oldkey,
        o.command,
        o.type_,
        o.flag,
    );
}
