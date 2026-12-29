# SigmaOS-blkpr

blkpr(8)-compatible persistent-reservation ioctl tool: IOC_PR_* commands on block devices, command/type/flag tables, strtosize key parsing, permuting getopt_long replica with errno=EINVAL preset semantics (util-linux blkpr port)

## Overview

`SigmaOS-blkpr` — blkpr(8)-compatible persistent-reservation ioctl tool: IOC_PR_* commands on block devices, command/type/flag tables, strtosize key parsing, permuting getopt_long replica with errno=EINVAL preset semantics (util-linux blkpr port). It follows the fleet-wide
engineering principles: single responsibility, fail-fast errors, secure
defaults, AAA-tested code, and SigmaOS identity only.

## Component Contract

See `COMPONENT.toml` for the machine-readable contract (`provides`,
`depends_on`, maturity). See `AGENTS.md` for agent/contributor rules.

## See Also

- [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS) — fleet connector and registry
