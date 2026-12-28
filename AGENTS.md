# AGENTS.md — SigmaOS-blkpr

## Build & Test

```sh
cargo build
cargo test
cargo clippy -- -D warnings
cargo fmt --check
```

## Rules

- No unsafe code in `src/main.rs` (`#![forbid(unsafe_code)]`); FFI/ioctl
  unsafe is confined to `src/lib.rs`.
- No hardcoded secrets — env vars or secret manager only.
- GPL-3.0-or-later. SigmaOS identity only; no upstream project references.
- Single `main` branch; tests follow AAA pattern.
- Component manifest: `COMPONENT.toml`. Interconnect: `tools-sigmaos.sh`.
- NO DEMO & NO STUB — real working code only.
- Fidelity target: byte-identical observable behaviour vs util-linux
  `blkpr(8)` where applicable.

## Component notes

- Faithful port of util-linux 2.41.3 `sys-utils/blkpr.c`.
- `errno = EINVAL` is preset before the getopt loop: unknown
  command/type/flag diagnostics append `: Invalid argument`.
- getopt-internal diagnostics print argv[0] verbatim; app diagnostics
  use `program_invocation_short_name`.

## Repository Skill

- Read `.agents/skills/sigmaos-blkpr-maintenance/SKILL.md` before changing code, tests, manifests, or documentation.
- Also load `~/.agents/skills/sigmaos-universal-component-maintenance/SKILL.md` (universal rules for all SigmaOS repos).
- Also load `~/.agents/skills/sigmaos-engineering-principles-extended/SKILL.md` (domain-specific rules).
- Also load `.agents/skills/sigmaos-debian-mint-parity/SKILL.md`, `.agents/skills/sigmaos-testing-and-verification/SKILL.md`, and `.agents/skills/sigmaos-docs-wiki-and-security/SKILL.md`.
