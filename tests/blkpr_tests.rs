// SPDX-License-Identifier: GPL-3.0-or-later
//! Integration tests for sigmaos-blkpr.

use std::process::Command;

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_sigmaos-blkpr"))
}

#[test]
fn no_device_fails() {
    let o = bin().output().unwrap();
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("no device specified"));
}

#[test]
fn help_and_version() {
    let o = bin().arg("-h").output().unwrap();
    assert!(o.status.success());
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(out.contains("persistent reservations"));
    assert!(out.contains("write-exclusive"));

    let o = bin().arg("-V").output().unwrap();
    assert!(o.status.success());
    assert!(String::from_utf8_lossy(&o.stdout).contains("util-linux 2.41.3"));
}

#[test]
fn unknown_command_type_flag() {
    for (args, msg) in [
        (vec!["-c", "bogus", "/dev/null"], "unknown command"),
        (
            vec!["-c", "register", "-t", "bogus", "/dev/null"],
            "unknown type",
        ),
        (
            vec!["-c", "register", "-f", "bogus", "/dev/null"],
            "unknown flag",
        ),
    ] {
        let o = bin().args(&args).output().unwrap();
        assert_eq!(o.status.code(), Some(1));
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(err.contains(msg), "{args:?}: {err}");
        // errno is preset to EINVAL for the getopt loop
        assert!(err.contains("Invalid argument"), "{args:?}: {err}");
    }
}

#[test]
fn bad_key_values() {
    for k in ["xyz", "-5", "5x"] {
        let o = bin()
            .args(["-c", "register", "-k", k, "/dev/null"])
            .output()
            .unwrap();
        assert_eq!(o.status.code(), Some(1));
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(err.contains("failed to parse key"), "{k}: {err}");
    }
}

#[test]
fn open_and_ioctl_errors() {
    // nonexistent path
    let o = bin()
        .args(["-c", "register", "/nonexistent-xyz"])
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("cannot open"));

    // /dev/null -> ENOTTY
    let o = bin()
        .args(["-c", "register", "/dev/null"])
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("pr ioctl failed"));

    // directory -> EISDIR on open
    let o = bin().args(["-c", "register", "/tmp"]).output().unwrap();
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("Is a directory"));
}

#[test]
fn missing_command_hits_do_pr_default() {
    // no -c -> command=-1 -> do_pr default -> "unknown command"
    let o = bin().arg("/dev/null").output().unwrap();
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("unknown command"));
}

#[test]
fn extra_operands() {
    let o = bin()
        .args(["-c", "register", "/dev/null", "extra"])
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(1));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("unexpected number of arguments"));
    assert!(err.contains("Try 'sigmaos-blkpr --help'"));
}

#[test]
fn getopt_permutation_and_posix() {
    // options after the device still apply (permute)
    let o = bin()
        .args(["/dev/null", "-c", "register"])
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("pr ioctl failed"));

    // POSIXLY_CORRECT: "/dev/null" is the device; "-c register" are extra
    let mut c = bin();
    c.env("POSIXLY_CORRECT", "1");
    let o = c.args(["/dev/null", "-c", "register"]).output().unwrap();
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("unexpected number"));
}

#[test]
fn longopt_abbreviation() {
    let o = bin()
        .args(["--comm", "register", "/dev/null"])
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("pr ioctl failed"));
}

#[test]
fn requires_argument() {
    let o = bin().arg("-c").output().unwrap();
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("requires an argument"));
}
