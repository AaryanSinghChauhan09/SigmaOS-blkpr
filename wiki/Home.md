# SigmaOS-blkpr

blkpr(8)-compatible persistent-reservation ioctl tool

**Status:** stable · GPL-3.0-or-later

## Component Contract

- **Provides:** `sigmaos-blkpr`, `blkpr`, `scsi-persistent-reservations`
- **Depends on:** none declared

## Overview

Category: system
Kind: library
Language: Rust

`blkpr(8)`-compatible persistent-reservation tool for SCSI/block
devices, ported from util-linux 2.41.3 `sys-utils/blkpr.c`.

- Issues `IOC_PR_REGISTER` / `IOC_PR_RESERVE` / `IOC_PR_RELEASE` /
  `IOC_PR_PREEMPT` / `IOC_PR_PREEMPT_ABORT` / `IOC_PR_CLEAR` ioctls
  with the same `struct pr_*` layouts as `linux/pr.h`
- Commands: `register`, `reserve`, `release`, `preempt`,
  `preempt-abort`, `clear`; types `write-exclusive` …
  `exclusive-access-all-regs`; flag `ignore-key`
- `-k`/`-K` keys parsed with util-linux `strtosize` semantics
  (suffixes KiB…YiB)
- Permuting `getopt_long` replica with unique-prefix abbreviation,
  `POSIXLY_CORRECT` non-permuting mode
- Diagnostics byte-identical: `errno = EINVAL` preset makes
  `unknown command/type/flag` append `: Invalid argument`; getopt
  errors print argv[0] verbatim while app errors use the short name

## Usage

```sh
blkpr [options] <device>
blkpr -c register -k <key> [-K <oldkey>] [-f ignore-key] /dev/sdX
```

## Verification

175 differential invocations byte-identical vs the system oracle
(stdout+stderr+rc, matched argv[0], `POSIXLY_CORRECT`, `/dev/full`).

## See Also

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-blkpr)
- [README](../README.md) · [AGENTS](../AGENTS.md) · [COMPONENT.toml](../COMPONENT.toml)
- [SigmaOS Fleet Registry](https://github.com/AaryanSinghChauhan09/SigmaOS)
- [SigmaOS Documentation](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki)
