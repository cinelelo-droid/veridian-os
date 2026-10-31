# Security policy

VeridianOS is a security-research x86_64 capability-based microkernel,
alpha and under active development (see `README.md`). The threat model
is capability isolation between ring-3 domains plus the audited
surfaces: the syscall ABI, the capability/object system (CSpace/CDT),
IPC endpoints, the DMA-domain/IOMMU mediation path, and the pm spawn
door. The standing model is `docs/ring0/THREAT_MODEL.md`; the 1.0
contract — what is supported, gated, or refused — is
`docs/ring0/R0_14_BOUNDARY_1.0.md`.

All live evidence is QEMU-TCG plus host pins; "supported" means
supported-under-emulation only (boundary §1, P42-R6). Keep that class
honest in a report — a TCG-emulation gap versus silicon is a
correctness finding, not a vulnerability.

## What counts as a security issue

- A **boundary violation** — a ring-3 domain doing what its
  capabilities should forbid (isolation break across the pm door, the
  vfs/tmpfs/blk providers, or a spawned program).
- A **capability-authority escape** — rights gained beyond a mint's
  mask, a revoke/CDT-subtree bypass, or stale-cap reuse across
  generations.
- A **wire totality break** — a consumer or producer of a frozen wire
  accepting or emitting shapes outside its contract (the frozen wires
  are enumerated in `docs/ring0/ABI-FREEZE-1.0.md` §7).
- A **mediation failure** — a device reaching memory its DMA domain did
  not authorize, or a break in the fault→quarantine→containment chain.
- A **malformed-input crash** reachable from the surfaces the threat
  model lists (syscall args, IPC payloads, ACPI tables, PCI config).

## Out of scope

- **The refused classes themselves** (`R0_14_BOUNDARY_1.0.md` §5) — no
  native net/USB/GPU datapath, no Linux-kernel-side code, no
  virtio-console, read-only VRD1FS-on-blk: documented non-goals, not
  vulnerabilities.
- **The gated K/HW legs** (boundary §4) — run-ready but never executed;
  a flaw in an unrun leg is a report, not a shipped exposure.
- **TCG-emulation gaps vs silicon** — report them, but they are
  tracked as correctness items, not security issues.
- **Documented TCG timing bounds** — e.g. the ~110-minute model-staging
  leg (boundary G-8): a named bound, not a DoS finding.

## How to report

- **While the repository is private** (pre-release per
  `docs/PUBLICATION-1.md`): open a GitHub issue titled
  `[security] <summary>` — the bug-report form
  (`.github/ISSUE_TEMPLATE/bug_report.yml`) captures environment plus
  the TCG leg verbatim. For sensitive reports, contact the repository
  owner directly instead of filing. Do not post details publicly.
- **After public publication**: the standard flow — a
  `[security]`-tagged issue for non-sensitive reports, coordinated
  disclosure for exploitable ones (a maintainer contact will be named
  here when the repo goes public).

## Audit lineage and fixes

The audit record lives in `docs/audits/` — five external-cycle
`AUDIT-REPORT-*` reports (Phase-39.2, ASSIST/INIT/SHELL/VFS track
audits) plus the `AUDIT-BRIEF-*` briefs and the `REVIEW-INTERNAL-*`
internal review series — and the Phase-42.1 gate audit at
`docs/ring0/R0_14_GATE_AUDIT.md`. Findings are dispositioned on named
corrective lanes and recorded in the plan ledgers.

Post-1.0 correctives land on the integration branch
`hoplite/parion-f1e092d0` first; a fix is "in a version" only once it
is merged there and carried by a release tag. A merged corrective is
honest; a tag is the version claim.
