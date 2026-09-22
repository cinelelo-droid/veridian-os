# REVIEW-INTERNAL-PHASE41 — the Phase 41 exit-gate review (41-rev)

**Verdict: SOUND** — 0 critical / 0 major / 1 minor / 3 notes (0c/0M/1m/3n)

Lane: `p41/rev` · base `hoplite/parion-f1e092d0 @ 1b71a17d` (all 41.x content rows + 41-inv + 41-corr merged) · date 2026-09-22 · sidecar `kernel/logs/solo-integration/r41-rev.cmd.txt`.

Scope per P41-R8: re-derivation and reproduction only — the review never fixes; its own `r41_rev` structural pins are the sole authored surface.

## Per-axis verdicts

| # | Axis | Verdict | Reproduction headline |
| --- | --- | --- | --- |
| 1 | Census completeness | **sound** | 61 = 55 vm.rs + 3 arch/mod.rs + 1 main.rs + 2 smp.rs dead_code — every component reruns verbatim; every cfg decision point sits inside a cited verdict row; ≥10 row cites resolve (see n-41rev-1). |
| 2 | Verifier's honesty | **sound** | `vmx_exit_reason_to_vmexit` total: all 14 expressible reasons mapped, reason-0 split on interruption-info itype, unmapped/malformed → `Unknown{raw}`; P41-R4 bound verbatim at `vm.rs:2060–2062`; the three `Option<u64>` absence fields (0x4404/0x4406/0x640a) verified `None`-never-fabricated (r41_2 negative-grep source anchors + construction pins). |
| 3 | Live column honesty | **sound** | ptvblk-ir0 vs r39-6-corr reproduced byte-identical today: 223 marker lines × 3 iters, 0 diff lines under the declared normalization. ir0/ir1 commands verified (`-accel tcg -cpu qemu64,+svm,+npt`, `intel-iommu,intremap=on|off`, `--init-features` correct per cell). Every sampled drift line sits in a named class. Every TCG cell is refusal/mechanism evidence — no guest claim found. |
| 4 | Silicon record honesty | **sound** | ≥25 AMD legs diff-verified byte-identical vs `kernel/logs/r39-k/NOTES.md` (K-1..5, 31-K1..6, 32-K1..5, 33-K1..3, 34-K1, 35-K1, 36-K1/2/4, K-36-1/2, 37-K1/2, 38-K-1..4, 39-K-1..5); the DQ-39-9(a) moot table + DQ-29-1 bound byte-identical; all 7 KI + 2 HWI legs carry `Not run — gated on Intel silicon` verbatim; I.3B-AMD carries its own gate; 31-K* stays closed-as-moot; roster name-diff vs r39-k = empty (zero silent drops); no-vendor-twin records K-3→PG-41-1-10, K-36-1/2→PG-41-1-15 correct. |
| 5 | Matrix honesty | **sound** | §7 counts machine-recomputed exactly: 79 rows × 5 = 395 cells; T38/H10 (all TCG-SVM), HV15 (all KVM-Intel, each `not run — gated on Intel silicon`), gated 267 (+HV = 282), named 63, nvt 2, evidenced 63; per-column split verbatim; §6 grid 25 cells (2 T / 23 gated). ≥30 sampled cites resolve (Cargo.toml:96–99, cpu.rs, main.rs:1369, hypervisor/{mod,backend}.rs, vm.rs ×9, vmx.rs ×8, svm.rs ×7). Census rows = matrix rows per section, exactly (no flattening). Tier rows never stronger than the matrix — zero Tier 1, every silicon cell gated. |
| 6 | 41-corr fix fidelity | **sound** | `clear_window_on_unmap` exact-match verified (`w.iova == iova && w.len == len` — disjoint/partial records survive); invoked inside the same `VIRTIO_DEVICES` hold after `unmap_domain_iova` + `flush_iotlb_domain` succeed; 5 in-hold failure returns precede the clear; `None`-domain fail-closed; manifest md5 identical to HEAD (`bbaaf94d…`); zero in-tree `virtio_dma_unmap` consumers (libveridian wrapper only — the TCG bound machine-checked by r41_corr). |
| 7 | Carries honesty | **sound** | All 21 carries re-dispositioned at 41.6 — nothing laundered ("closed" claims resolve to commits). F-40-1-5 chain verified: `0131c321` (P42 ratified, F-40-1-5→41.6) → 41.6 row names `41-corr` → merged `1b71a17d`. m-38-2 stays honestly open (re-offer recorded verbatim in the 41-corr sidecar — see n-41rev-3). r41-inv derivations rerun ×10 — svm 1602, vmx 1608, unsafe 82/40, asm! 17/6, main 17, context 11, CORE_QUEUE_COUNT=4, feature gates :17/:44 — all identical. |
| 8 | Ledger/sidecar/suite fidelity | **sound (one minor)** | Every `| 41.` row `done` + commit resolves (d50067a3→1b71a17d, all merges present); all 8 sidecars exist; suite arithmetic consistent 2636→2831 (+r41_rev pins); doc tails' needle tokens present (HYPERVISOR_STATE, IOMMU_STATE, HARDWARE_SUPPORT_POLICY — status tails per convention); no `cargo fmt --all` damage (commit stats targeted); zero `docs/ring0/` normative text from non-owning lanes (41.5 matrix/policy/state = its own deliverables; inv-sweep its own file; 41.6's ABI-FREEZE touch is a verbatim re-disposition parenthetical). Two ledger prose counts drift from the code — see m-41rev-1. |
| 9 | Evasion hunt | **sound** | No flattening (79 = 79 section-exact); TCG commands match claims; pins assert evidence not prose (`handle_vmexit_stays_unwired_skeleton` greps shape AND zero-callers; totality executes the real decode over 0..=0xffff + flagged words); SVM decode complete over the 12-twin alphabet + exception range + total `other` arm; `handle_vmexit` unwired verified (print+Stop skeleton, `vmx_exit_reason_to_vmexit` definition-only — zero callers); `vm.rs:1751` not-common gate is the census's +1. |

## Findings

| id | sev | file:line | finding | reproduction |
| --- | --- | --- | --- | --- |
| m-41rev-1 | minor | `PLAN-PHASE41.md` 41.1 row (`r41_1` 16 structural pins) + 41.5 row (`r41_5` **20 structural pins**) | Two ledger pin-count claims are stale vs the code: `r41_1.rs` carries **18** `#[test]`s (the same row's own "+18 r41_1 pins" suite annotation and the `135c4544` commit message agree); `r41_5.rs` carries **18** `#[test]`s (its `291c80ad` commit message agrees) — the "16" and "20" figures in row prose are wrong. Behavior unaffected; both corrected numbers are already recorded elsewhere in the same ledger — a stale-prose drift the review exists to catch. | `grep -c '#\[test\]' kernel/tests/r01a-host/src/r41_1.rs` → 18; `grep -c '#\[test\]' kernel/tests/r01a-host/src/r41_5.rs` → 18. |
| n-41rev-1 | note | `docs/audits/AUDIT-BRIEF-PHASE41-41.1.md:304–305`; `kernel/src/arch/x86_64/hypervisor/mod.rs:34,63,72,89`; `kernel/src/arch/x86_64/hypervisor/backend.rs:86,89,103,106,127,129,133,140`; `kernel/src/arch/x86_64/smp.rs:2355–2360` | The "61 cfg decision points" is a declared composite (55 vm.rs + 3 arch/mod.rs + 1 main.rs + 2 smp.rs `#[allow(dead_code)]` items), not a cfg-attr total: `hypervisor/mod.rs` carries 4 and `hypervisor/backend.rs` carries 8 real `#[cfg]` vendor-split sites outside the count, while 2 counted items aren't cfg attrs. Row coverage is unaffected — both files are cited verdict rows (boot dispatch `mod.rs:12–96`, legacy trait surface `backend.rs:79–156`); the subtree's internal splits ride the `arch/mod.rs` module gates the census counts. Precision nit only. | `grep -nE '#\[cfg' kernel/src/arch/x86_64/hypervisor/{mod,backend}.rs` → 12 hits; `grep -n 'allow(dead_code)' kernel/src/arch/x86_64/smp.rs` → :2355/:2359. |
| n-41rev-2 | note | `PLAN-PHASE41.md` 41-corr row (`return u64::MAX ×5 incl. None =>`); `kernel/src/syscall/mod.rs:4799–4848` | The arm carries 7 `return u64::MAX` sites: cap-lookup :4801 (pre-lock), idx :4806, entry-missing/inactive :4810, redundant `!entry.active` :4813 (unreachable after the :4809 `Some(e) if e.active` pattern — pre-existing dead check, not 41-corr's edit), unmap-err :4824, flush-err :4831 precede the clear; the `None`-domain arm :4845 is the fail-closed sibling, not a sixth "before" arm. The defensible reading — 5 in-hold failure returns precede the clear + `None` fail-closed — matches the plan's own wording; the ledger's "×5 incl. None" phrasing conflates. Behavior verified correct; wording nit only. | `sed -n '4798,4848p' kernel/src/syscall/mod.rs` → the return sites and the clear at :4841. |
| n-41rev-3 | note | `PLAN-PHASE41.md` carries table (m-38-2 row); `kernel/logs/solo-integration/r41-corr.cmd.txt:174–175` | m-38-2's 41.6 re-disposition reads "re-offer resolved to the named row: `41-corr`" — 41-corr landed scoped to F-40-1-5 (`virtio/handoff.rs` + `syscall/mod.rs`) and never touched m-38-2's mint side (`cap/space.rs:2909`) or corroborate side (`ddenv.rs:351–355`, `inventory.rs:267–271`). The carry stays honestly open — the 41-corr sidecar records it verbatim re-offered and the "or a 42.x row" arm stands; nothing laundered. "Resolved" resolved the lane name, not the disposition; wording nit only. | `grep -n 'm-38-2' kernel/logs/solo-integration/r41-corr.cmd.txt` → still re-offered; `git show 1b71a17d --stat` → no cap/space.rs or ddenv.rs touch. |

## Evidence reproduction

- **ptvblk-ir0 byte-equivalence (reproduced today):** `kernel/logs/r41-3/ptvblk-ir0/r38-2-pttcg.r{1,2,3}.log` vs `kernel/logs/r39-6-corr/ptvblk-ir0/r39-6-pttcg.r{1,2,3}.log` — 223 marker lines per iter, 0 normalized diffs, all three iterations, sorted-set and sequence.
- **AMD verbatim promotion:** 25+ leg sections extracted by `### <leg>` boundaries and diffed r39-k vs r41-k — identical incl. the 6 closed-moot legs, the DQ-39-9(a) disposition table, and the DQ-29-1 bound.
- **§7 recompute:** parser over the matrix's own tables reproduces every published count exactly (79/395/T38/H10/HV15/267/63/2 + per-column split + §6's 25).
- **Cite sampling:** 30+ file:line cites across all five columns resolved (feature lattice, dispatch, probes, enables, state objects, entry contracts, tables, intercepts, alphabets, gates, teardown) — modulo the recorded −2 svm/vmx drift (39-rev-corr `be0b2ed4`).
- **Suite gate:** this lane's `r41_rev` pins + the full suite — see §Gates.
- **Sidecar:** every verification command + observed value in `kernel/logs/solo-integration/r41-rev.cmd.txt`.

## Pins

`r41_rev` (5 structural pins): report presence + verdict + finding ids, the `41-rev` row's END position, the row's completeness (verdict/tally/status/commit/sidecar/report needles), the sidecar's convention fields, and report↔ledger tally consistency.

## Gates

| gate | result |
| --- | --- |
| Host suite (`RUST_MIN_STACK=16777216`, neutral cwd) | **2853/0/19 + 19 doctests** — ≥2848 gate met (2848 base incl. `r_g_rev3` ×17 via `0e171df2` + 5 `r41_rev` pins) |
| `tools/check-abi-freeze.sh` | exit 0 |
| `cargo check -p veridian-kernel --target x86_64-unknown-none` | clean |
| workspace feature check | clean |

## Corrective-row recommendations

None required — verdict SOUND with one minor and three notes. If the architect wants them discharged, a single prose-precision hygiene row covers all four (the two stale pin-counts in 41.1/41.5 row prose — m-41rev-1; census-count composite declaration — n-41rev-1; the 41-corr arm-count phrasing + dead recheck — n-41rev-2; the m-38-2 "resolved"-to-name phrasing — n-41rev-3); no corrective row is warranted for wording-level drift under the phase's own convention.
