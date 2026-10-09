# Contributing

## What this is

VeridianOS is a `no_std` x86_64 capability-based microkernel: the kernel
is a small ring-0 TCB that hands capabilities to ring-3 service domains
(registry, virtio-blk driver, vfs/tmpfs providers, console, shell,
assistant), all spawned through the pm door. Every claim in this
repository is evidence-scoped: the only evidence posture that exists
today is scripted runs under QEMU TCG (`-accel tcg -cpu max -smp 1`,
QEMU 6.2 + OVMF verified on the boxes lanes run on). There are no
hardware claims and no KVM evidence. The kernel/userland ABI is frozen
at 74 rows (`conformance/abi-freeze-1.0.manifest.txt`). What's
supported, gated, or refused is written in the 1.0 boundary contract —
[docs/ring0/R0_14_BOUNDARY_1.0.md](docs/ring0/R0_14_BOUNDARY_1.0.md) —
never here.

## Build

The toolchain is pinned by `rust-toolchain.toml` (`nightly-2026-09-02`
with `rust-src`, `llvm-tools-preview`, `rustfmt`, `clippy`; rustup
resolves it automatically inside the repo). Both gate checks lanes run:

```sh
cargo check -p veridian-kernel --target x86_64-unknown-none

cargo check -p veridian-kernel -p veridian-shared -p init -p libveridian \
    -p vmm_smoke -p vfs_server -p assistant -p userland_rt -p console \
    -p shell -p tmpfs \
    --features r02b-i1-logical-topology,pci-program,iommu-program-confirm,hypervisor-svm,hypervisor-vmx
```

The userland composition (which member ELFs the image stages) is
declared in `manifest/userland.toml` and read by `tools/manifest.py`:

```sh
python3 tools/manifest.py members   # the declared roster, one line per member
python3 tools/manifest.py check     # grammar + roster validation (exit 0 = clean)
```

Both commands accept `--manifest PATH`; it overrides `USERLAND_MANIFEST`.
Without either override, the manifest comes from this repository even
when the command runs from another directory. Relative override paths
use the caller's working directory. `--help` lists the options; exit
status is 0 for success, 1 for a manifest error, and 2 for a usage error.
The CLI regression tests run with `python3 tools/test-manifest.py`.

The schema is declared once. `check` requires non-blank name/kind/elf/package
values and accepts only `optional = "yes"` or `"no"` (omitted means `"no"`).
Both commands reject `|` and NUL in staging fields so each member remains
a seven-column row; descriptive notes are excluded from the staging stream.

The runner evals `members` into its build/stage loop — building an ELF
means building its `package` workspace member for the target it boots
as (init/services: `x86_64-unknown-none` via the runner; `manifest.py`
prints each member's package so `cargo check -p <package>` verifies it).

## Run

Booting the system to a scripted `veridian>` session is documented
verbatim in [docs/QUICKSTART.md](docs/QUICKSTART.md) — read it there,
it is not duplicated here. It needs `qemu-system-x86_64` (6.2 verified),
OVMF, and the host tools the doc lists.

The host suite is the pin library for source and contract truth:

```sh
cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path <repo>/kernel/tests/r01a-host/Cargo.toml --lib
```

Run it from a neutral cwd (`/tmp` — an in-workspace cwd hits an E0152
duplicate-lang-item error); `RUST_MIN_STACK` is required by the deep
recursion tests. `R01A_HOST_REPO_ROOT` points a copied harness back at
the real tree if needed. `--lib` selects the pin-library test binary —
the invocation every lane records; the bare command (no flag) also
compiles and runs the same suite, with any workspace targets Cargo
adds on top.

Evidence runners live in `tools/run-*-tcg.sh`: bash scripts that build
the image, spawn QEMU under TCG with a fixed device topology, drive a
scripted serial session, and assert ordered marker chains. TCG-only —
there is no KVM runner and `-smp 1` is pinned.
`tools/run-userland-tcg.sh`
is the composition runner (its `--help` lists the flags; `--log` +
`--esp` or `--run-root` are required). The milestone `run-rNN-*-tcg.sh`
scripts are the per-phase evidence legs.

The composition runner validates its selected manifest before creating
artifacts or starting a build. Its preflight regression tests run with
`python3 tools/test-userland-runner-manifest.py`; they execute the runner
with a stub that stops at the first Cargo call, without building or booting.
The TCG runners that accept `--manifest` share `tools/manifest-roster.sh`.
Run `python3 tools/test-manifest-runners.py` to apply that preflight contract
to every such runner; the matrix also covers the shared function directly.
The common preflight tests cover invalid staging fields in each runner,
release and smoke gate; release tests also preserve an existing verify rebuild.

`tools/release.sh --manifest PATH` selects a release composition with the
same flag/environment priority and caller-relative paths. It validates
the roster before output creation, freezes composition/model inputs, builds
in a sibling staging directory, and validates the package before replacing
an output. `--verify` first checks the reference's actual files and preserves
the previous completed rebuild on build failure. Unknown nonempty output
directories are refused; use a new output for legacy releases. Run
`python3 tools/test-release-manifest.py` for its preflight and output
preservation tests; Cargo stops at its first call in isolated fixtures.
Run `python3 tools/release_artifacts.py check target/release-1.0 --json`
for an offline package check with Python's standard library alone. It checks
full checksum coverage, the composition snapshot, normalized PE fields,
tar membership/content and D1 extents/model bytes. `compare REFERENCE REBUILT`
checks both trees before comparing artifacts and exact input-pin keys.
`python3 tools/test-release-artifacts.py` covers integrity and publication
rollback; `python3 tools/test-release-pipeline.py` runs complete packaging
with real tar/checksums/disk construction and synthetic compiler/Linux outputs.
These fixture tests do not prove native release reproduction or guest boot.
Builds require GNU tar/sha256sum and `flock`; the repository lock serializes
the shared Linux-guest cache as well as release publication.

The optional smoke gate and echo wrapper also accept `--manifest PATH`.
They validate before output creation and use one roster snapshot for
init features, builds and staging; manifest errors are HARNESS-FAIL (3).
Run `python3 tools/test-smoke-manifest.py` for their isolated preflight,
feature-priority and staging tests with fixture binaries and real tar.

## The honesty doctrine

Five rules, every lane follows them:

- Evidence is a log or a pin, never prose.
- Gated work names its gate — `not run — gated on X`, verbatim.
- Refusals are typed, never silent.
- A bound names its bound.
- `docs/ring0/` normative text comes only from lanes that own it.

A command that fails on the documented path is a finding — report it,
don't document around it. Claims about CI must exist:
`.github/workflows/` currently carries only `abi-freeze.yml` (the
freeze guard + the abi-gates pin job) — CI is minimal-by-design here;
the gates a lane owes are the local checks in this file, re-derived at
HEAD and recorded in the sidecar. Hardware support claims are
owned by the boundary doc — zero invention here.

## Contribution mechanics

Work lands on the integration branch `hoplite/parion-*` via lane
branches the architect merges — push the branch, no PR. `git pull
--rebase` before pushing.

- Branch names carry the lane: `contrib/1`, `ai/g11-tooluse`,
  `track-u12`, `phase-rNN`, `audit-NN`.
- Commit prefixes carry the lane too: `contrib-1:` (this lane),
  `phaseNN NN.X:`, `ai gN:`, `track uN:`, `audit NN:`.
- Every lane leaves a sidecar — a narrative run-record at
  `kernel/logs/solo-integration/<lane>.cmd.txt` (fields: TIMESTAMP,
  RUNNER, BASE, BRANCH, COMMITS, SCOPE, gates re-derived at HEAD,
  deliverables, never_touched). `*.log` is gitignored; lanes force-add
  evidence logs.
- Ledgers append ONE row at END, never a rewrite of earlier rows.
- Never `cargo fmt --all` — format only the files a lane touches.
- Review and corrective lanes report-never-fix: a review lane files
  findings at C/M/m/n severity (critical / major / minor / nit) with
  evidence anchors; the corrective lane dispositions them.

The ABI freeze is guarded: `tools/check-abi-freeze.sh` re-derives the
frozen surface via `tools/freeze_manifest.py` and compares it against
`conformance/abi-freeze-1.0.manifest.txt` — it must PASS before push,
and CI re-runs it (`.github/workflows/abi-freeze.yml`). A wire change
rides the §13 amendment gate of
[docs/ring0/ABI-FREEZE-1.0.md](docs/ring0/ABI-FREEZE-1.0.md): manifest
drift without a §13 record row or a new `docs/ring0/decisions/` file
is rejected.

## Where things live

- `kernel/` — Ring 0; the TCB per `docs/ring0/R0_14_TCB_STATEMENT.md`.
- `shared/` — the frozen wires (ABI row definitions shared with
  userland).
- `init/`, `libveridian/`, `registry/`, `shell/`, `assistant/`,
  `tmpfs/`, `vfs_server/` — the native userland services.
- `user/` — the spawnable programs (`hello`, `bye`, `fetch`, `ask`,
  `filereader`, `bench`, `bulkread`, `fsbind`, `fsprobe`, `pmprobe`).
- `userland_rt/` — the userland runtime (program + service crates).
- `crates/` — driver + engine domains, incl. `crates/virtio-blk-driver`
  (the driver-domain crate; older plans wrote `kernel/virtio-blk-driver`
  — the path is `crates/`).
- `vmm_smoke/` — the test-infra payload domain.
- `tools/` — the `run-*-tcg.sh` evidence runners, `manifest.py`,
  the freeze guard (`check-abi-freeze.sh` + `freeze_manifest.py`),
  `navi33_candidates.py`, log verifiers.
- `conformance/` — the ABI-freeze manifest, the fuzz corpus, the
  assist conformance client + pins.
- `kernel/tests/r01a-host/` — the host pin suite.
- `kernel/logs/solo-integration/` — lane sidecars + evidence logs.
- `docs/` — [QUICKSTART](docs/QUICKSTART.md),
  [USERLAND](docs/USERLAND.md), `audits/`, `ring0/` (normative
  contracts + `decisions/` ADRs). Index: [docs/README.md](docs/README.md).
- `kernel/docs/` — ARCH-DECISION records, VBRIDGE-CONTRACT, phase docs.
- `manifest/` — `userland.toml`, the declared composition.
- `.github/workflows/` — `abi-freeze.yml` (the only CI).
- Root plans — `PLAN-PHASE*.md`, `TRACK-U-NATIVE-USERLAND.md`,
  `AI-PILLAR-ASSESSMENT.md` (track ledgers + phase discipline).

## Contrib ledger

| Lane | Branch | Commits | What landed | Pins | Sidecar |
|------|--------|---------|-------------|------|---------|
| contrib-1 — the contribution experience | `contrib/1` | `contrib-1:` ×2 | `CONTRIBUTING.md` (this file: what/build/run + honesty doctrine + mechanics + repo map + this ledger), `docs/README.md` (two-level doc index: user-facing vs normative/internal, pinned vs living marked), README pointer block (≤15 lines, no rewrite) | `r_contrib` pins — doc presence, every documented command exists verbatim in-repo, doc-map entries resolve, ledger row at END, sidecar fields | `kernel/logs/solo-integration/contrib-1.cmd.txt` |
| contrib-2 — contribution experience wave 2 | `contrib/2` | `contrib-2:` ×2 | `.github/ISSUE_TEMPLATE/` (`bug_report.yml` + `feature_request.yml` form schemas), `.github/PULL_REQUEST_TEMPLATE.md` (summary / evidence / boundary check / carries gate), README Kernel-1.0 status line, `docs/README.md` index entries, this file's minimal-CI clause | `r_contrib2` pins — template name fields + PR section heads verbatim, README status line, ledger row at END, doc-map entries resolve, sidecar fields | `kernel/logs/solo-integration/contrib-2.cmd.txt` |
| contrib-3 — 1.0 release notes + security policy | `contrib/c3` | `contrib-3:` ×1 | `CHANGELOG.md` (the `r0_14-kernel-1.0` release notes — highlights, supported/gated/refused verbatim from the boundary doc, known limitations, the §8 amendment policy), `docs/SECURITY.md` (scope, what counts, out-of-scope, how to report, audit lineage, fixed-in-version honesty), README release-notes link (one-line), `docs/README.md` index entries | `r_contrib3` pins — CHANGELOG sections + tag/doc anchors resolve, SECURITY sections, README link, doc-map entries resolve, ledger row at END, sidecar fields | `kernel/logs/solo-integration/contrib-3.cmd.txt` |
| contrib-4 — governance + audits index + stack-area issue templates | `contrib/stack-4` | `contrib-4:` ×2 | `docs/GOVERNANCE.md` (the audit→corrective→review pipeline for outsiders: lane kinds read-only/report/fix, defect-evidence pin lifecycle, merge convention, §8 amendment-class gate, report-don't-fix contribution rule), `.github/ISSUE_TEMPLATE/` (`finding.yml` audit-style form + `improvement.yml` directions-compliance form; `bug_report.yml`/`feature_request.yml` kept), `.github/PULL_REQUEST_TEMPLATE.md` lane checklist (suite/freeze/sidecar/ledger/discipline), `docs/audits/README.md` (report index + findings-filed/clean tally), `docs/README.md` index entries | `r_contrib4` pins — GOVERNANCE pipeline order + sections, template required fields, PR checklist, audits tally matches reports on disk, doc-map entries resolve, ledger row at END, sidecar fields | `kernel/logs/solo-integration/contrib-4.cmd.txt` |
