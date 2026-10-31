# C3-LEDGER — VeridianOS Phase 5 Campaign C3: guest-control

**Campaign:** `guest-control` (C3)
**Worktree:** `/mnt/c/Users/leo1l/veridian-c3-guestctl-wt`
**Branch:** `phase5-guest-control` (from `phase5-reconciled` @ `bfe2b2fdf6348e8d8e1b21070d2c550bedf4182d`)
**Sealed source:** `veridian-guest-control-proto-sandbox` `main` @ `b82993ae1cfe40094560bcd687a556adb64920cd`
**Scope:** Port the no_std subset (wire + core) into `kernel/src/guest_control/` behind a `guest-control` Cargo feature gate. transport + inprocess + test-support remain USERLAND.

---

## Provenance

| Item | Value |
|---|---|
| Sealed sandbox HEAD | `b82993ae1cfe40094560bcd687a556adb64920cd` |
| Sandbox drift | EVIDENCE-ONLY (56 uncommitted mods under `evidence/`, zero `.rs`); NOT adopted (R4) |
| WAIT-rule | No newer sealed state found in `gcp9-clean-clone-*`; no WAIT required |
| Base branch | `phase5-reconciled` @ `bfe2b2fdf6348e8d8e1b21070d2c550bedf4182d` |
| Ported crates | `guest-control-wire` (4325 LOC) → `wire.rs`; `guest-control-core` (12126 LOC) → `state.rs` |
| Excluded crates | transport, inprocess, test-support (USERLAND) |
| New dependencies | ZERO (C-6 satisfied — in-tree port, dep-free crates) |
| Fuzz harnesses | 9 libfuzzer `[[bin]]` + 1 proptest crate = 10 (architect Q1=A, 2026-08-29) |

---

## C-6 Baseline (Cargo.lock unchanged)

| Checkpoint | SHA-256 | Commit | Date |
|---|---|---|---|
| Baseline (S1) | `e7d0116162460d97e0943e3f30e567c2053d4685a8d3dbac61ec80349b99a5af` | (this step) | 2026-08-29 |
| Final (S11) | `e7d0116162460d97e0943e3f30e567c2053d4685a8d3dbac61ec80349b99a5af` | `9a19a66` | 2026-08-29 |

`git diff --exit-code Cargo.lock` must pass at every step.

---

## Step ledger

| Step | Commit | Gates | Status |
|---|---|---|---|
| S0 | `dc375b9` | none (planning) | DONE |
| S1 | `d38527e` | C-6 baseline | DONE |
| S2 | `503390a` | no_std wire | DONE |
| S3 | `5dc6a92` | no_std core | DONE |
| S4 | `aff5795` | build default + guest-control | DONE |
| S5 | `abeb678` | fuzz REPLAY 10 harnesses | DONE |
| S6 | `4aeaa88` | negative fail-closed | DONE |
| S7 | `e6afdd3` | kernel harness >=1M/300s | DONE |
| S8 | `f07859d` | WS4-CANON-1 23/23 | DONE |
| S9 | `2db1219` | host suite accounting | DONE |
| S10 | `d0116f9` | twin validators | DONE |
| S11 | `9a19a66` | C-6 final proof | DONE |
| S12 | `a5cc158` | final report (lead) | DONE |

---

## Architect decisions (2026-08-29)

- **Q1=A:** proptest `fuzz/` crate is the 10th fuzz harness. S5 replays 9 libfuzzer + 1 proptest = 10.
- **Q2=A:** PLAN.md §9 rule labels corrected to match binding VERIDIANOS rules.
- **Q3=A:** authorized to commit S0 and execute S1–S12 step-by-step.

---

## Rule compliance (binding VERIDIANOS rules)

- R1: only `veridian-c3-guestctl-wt` / `phase5-guest-control` touched.
- R2: no `refs/seals/*`, `frozen/phase4-inflight`, `master`, `phase4-user-space-sandboxing`, or other campaigns touched.
- R3: no merge performed or scheduled.
- R4: porting from sealed `b82993ae`; drift classified evidence-only and reported, NOT adopted.
- R5: stop-on-red enforced at every step.
- R6: no self-close; no `*_VERIFIED` issued.
- R7: one commit per step.
- R8: raw logs committed; SHA-256 full-length; `sha256sum -c` 100% OK.
- R9: artifacts under `kernel/logs/phase5/guest-control/` and `kernel/docs/phase5/guest-control/` only.
- R10: own validators planned (S10).
- R11/C-6: Cargo.lock unchanged; baseline captured this step.
- R12: all git/build/QEMU/fuzz from WSL; durable run-root on Windows fs.
- R13: markers data-verified; no unconditional PASS.
