# AUDIT-MERGE-12 (wave1 line) -- first-parent merge-fidelity audit of `f643e7bab..1f2194da0`

Status: **COMPLETE** on `audit/merge-12` (base `origin/wave1/integration`
@`1f2194da0`). Wave1-line artifacts carry the `-w1` suffix
(`docs/audits/AUDIT-MERGE-12-W1.md`, `r_audit_merge12_w1.rs`,
`audit-merge-12-w1.cmd.txt`, TRACK-U `audit-merge-12-w1` row) because the
parion-line audit-merge-12 doc/pin/sidecar/ledger row already exist and
sibling pins bind the `Re-aim (audit-merge-12)` marker count. This lane
doc keeps the work-order's literal `docs/tracku/AUDIT_MERGE_12.md` name
(no earlier file existed). The full report is
`docs/audits/AUDIT-MERGE-12-W1.md`; this doc is the lane summary.

## Window

First-parent merges of `wave1/integration` from the audit-merge-11-w1
endpoint `f643e7bab` up to `1f2194da0` -- 4 merges + 1 janitorial commit:

- `9e67f5425` janitorial heal (F-AM11-1 marker deletion, -2/+0)
- `eca571290` merge `audit/merge-11` (audit-merge-11-w1 lane)
- `02672b72b` merge `corr/w13-uart16550-rx` (trivial, B==P1)
- `e169cca0f` merge `corr/w13-guest-oom` (trivial, B==P1)
- `1f2194da0` merge `corr/w13-virtio-rng` (13 contested files)

The work order's carry list (self-ipi, ipc-fase4, ipc-fase5 impl,
sweep-w13) is partly aspirational: self-ipi/ipc-fase4 landed pre-window
and ipc-fase5 was unmerged at `1f2194da0`; the audited contents are the
five entries above.

## Result -- verdict 0c/0M/2m/1n

Every merge is union-faithful: zero file drops, zero resolve-to-one-side
contests, one uncontested divergence (the sanctioned in-merge loader
recount 4_865 -> 4_874 in `r_corr_w13_virtio_rng.rs`). All 13 contested
files at `1f2194da0` re-derived via `git merge-file`: TRACK-U 6 END rows
and lib.rs 6 decls each land once, stage_span base 3888 + demand 83 =
limit 3971 self-consistent, `.gitignore`/`linux_leg` auto-merge
identical, 9 pin census cells re-derived at fused truth. TRACK-U `| `-row
walk 571 -> 581 across the window (+1 this lane = 582).

## Findings

- **F-AM12-1 (m)** -- `1f2194da0` committed a duplicate
  `"init/src/loader.rs" =>` arm in `expected_count` (lib.rs:13005
  `4_874` wins correct, :13006 `4_865` dead). Warn-level only; UNHEALED
  (tip merge). Corr-class owns the one-line deletion heal. Pinned
  expected-red by `defect_am12_1_dup_loader_arm`.
- **F-AM12-2 (m)** -- the inherited F-AM11-1 committed-marker leak healed
  in-window by janitorial `9e67f5425` (heal-id recorded; -2/+0, union
  content retained). Listed clean-pair per protocol.
- **n-AM12-1 (n)** -- screened false-positive classes (carrier-log
  memblock `|||||||` lines including the new w13-virtio-rng log, fuzz
  corpus blobs, ABI-FREEZE pinned `ee1cbf3a` marker), inherited
  duplicate keys (recount:kernel_loc arms + TRACK-U row duplicates --
  all present at `f643e7bab`), and post-fuse census-literal drift
  (r26_2/r29_5 stage_span 3970 vs string 3971; users pin 108 vs live 110;
  r_audit_merge11_w1 rows 576 vs live 581) -- all integrator-owned
  expected-red, classified in the sidecar, never fixed here.

## Deliverables

- `docs/audits/AUDIT-MERGE-12-W1.md` -- the audit report (per-merge
  verdicts, contested-file verifications, findings, census walk).
- `kernel/tests/r01a-host/src/r_audit_merge12_w1.rs` -- 5 tests:
  merge_survival_table, window_lanes_admitted, merge_unions_verified,
  defect_am12_1_dup_loader_arm (expected-red), lane_bookkeeping.
- lib.rs: `pub mod r_audit_merge12_w1;` at END + sorted MODS/ROWS
  admits, each tagged `Re-aim (audit-merge-12-w1)` (x3).
- TRACK-U +1 END row (`audit-merge-12-w1`).
- `kernel/logs/solo-integration/audit-merge-12-w1.cmd.txt` -- verbatim
  gate tails.

Files outside audit scope: zero bytes (`kernel/src`, `shared/`,
`vmm_smoke`, `init` untouched). Pre-existing drift classified, never
fixed.
