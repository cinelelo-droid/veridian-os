# VeridianOS

> **Alpha / research artifact — private publication.** VeridianOS is under active
> development and is not production-ready.
>
> **Kernel 1.0** — tag `r0_14-kernel-1.0`; host pin suite 3050+ green / 0
> failed. Supported = under-emulation (TCG) only; hardware legs gated —
> the contract verbatim: [docs/ring0/R0_14_BOUNDARY_1.0.md](docs/ring0/R0_14_BOUNDARY_1.0.md).
> Release notes: [CHANGELOG.md](CHANGELOG.md).

VeridianOS is an x86_64 capability-based microkernel (`no_std` Rust) with a
native service-domain userland — registry, virtio-blk driver, vfs/tmpfs
providers, serial console, shell, and assistant run as separate ring-3
domains spawned through the pm door.

## Contributing

Build, run, the honesty doctrine, and lane mechanics:
[CONTRIBUTING.md](CONTRIBUTING.md). What's supported, gated, or refused
lives in the 1.0 boundary contract —
[docs/ring0/R0_14_BOUNDARY_1.0.md](docs/ring0/R0_14_BOUNDARY_1.0.md) —
not here.

## Docs map

[docs/README.md](docs/README.md) — the two-level index: user-facing
docs vs normative/internal corpus, pinned surfaces vs living state docs.

## Boot it

One command builds the image and boots it under QEMU TCG to a scripted
`veridian>` session:

```sh
tools/run-userland-tcg.sh --log kernel/logs/track-u10-boot.log --esp /tmp/veridian-esp
```

Prerequisites, expected output, and the honesty boundary (scripted TCG
evidence — no KVM, no hardware claims) are in
[docs/QUICKSTART.md](docs/QUICKSTART.md).

## Boot gate (PASS/FAIL in one exit code)

`tools/ci-boot-smoke.ps1` is the single reproducible entry point that turns
"did the native end-to-end workflow actually work?" into an exit code on a
**Windows** host: `0` PASS, `2` BOOT-FAIL, `3` HARNESS-FAIL — the same three
codes as `tools/check-boot-smoke.sh`. It asserts one ordered chain:
boot → service domains alive → shell prompt → one command executed.

```powershell
# Does this host's boot transport work? (no build, ~15 s)
powershell -ExecutionPolicy Bypass -File tools\ci-boot-transport-probe.ps1

# The gate is trustworthy first (offline, no build, no QEMU, no network):
powershell -ExecutionPolicy Bypass -File tools\test-ci-boot-smoke.ps1

# Then the real verdict: build -> image -> headless QEMU -> chain assert.
powershell -ExecutionPolicy Bypass -File tools\ci-boot-smoke.ps1 -Mode Boot -TimeoutSec 1500

# What CI runs: self-test, then boot, then publish the sidecar + serial log.
powershell -ExecutionPolicy Bypass -File tools\ci-run-boot-gate.ps1
```

It needs no network: QEMU is resolved from `C:\Program Files\qemu`, OVMF from
that binary's `share\`, `llvm-objcopy` from the pinned rustup toolchain. It
reads its marker list out of `tools/check-boot-smoke.sh` at runtime, so the two
gates cannot drift. `-Mode Assert -Log <file>` re-judges any captured serial log
without a boot; `-Mode Reproducibility` assembles the image twice and reports
which artifacts, if any, differ.

Gating **another** worktree needs nothing merged into it:

```powershell
powershell -ExecutionPolicy Bypass -File <this-worktree>\tools\ci-boot-smoke.ps1 `
  -RepoRoot <that-worktree> -Mode Boot
```

Defects the gate already knows about are reported as `KNOWN-RED` -- classified
with their exact marker lines, but still failing the run (exit `2`). They are
never added to the tolerated set.

Every run also reports an artifact freshness class: `FRESH`, `STALE` or
`UNKNOWN`. `-SkipBuild` against a stale `target/` now fails the run (exit `3`)
instead of silently describing binaries that no longer match the sources, and
the published `summary.txt` always carries the class. `-RequireSec02Signature`
is the opt-in check for Lane 8's `refusal-gate F-L7-SEC02-1` classifying-boot
signature; its state is reported even when it is off, so an artifact never
implies a check that did not run.

Full detail — host gaps closed, marker table, validated cases, determinism
sources and honest limits — in [docs/CI-BOOT-GATE.md](docs/CI-BOOT-GATE.md).

## Phase status

R-2 remains in progress. This repository publishes the complete local branch and
tag topology, including sealed checkpoints; a published ref is not a claim of
production readiness or hardware validation.

## Publication seals

- `refs/seals/r02b-i3b-head` → `4d69764b517be78eac1305c93c4fa8737abf8f5a`
- `refs/seals/r02b-i3ar2-evidence` → `552c5e7dcd6f4e88de99d3313360ad5a4e56df1f`

## How to verify

The repository is private. With GitHub access, clone a mirror and resolve the
sealed refs:

```bash
git clone --mirror git@github.com:leo7martins/veridian-os.git /tmp/v-veridian-os.git
git --git-dir=/tmp/v-veridian-os.git rev-parse refs/seals/r02b-i3b-head
git --git-dir=/tmp/v-veridian-os.git rev-parse refs/seals/r02b-i3ar2-evidence
```

All branch and tag refs are retained; verification must not require a force-push
or history rewrite.

## License

MIT OR Apache-2.0; see [LICENSE](LICENSE).
