# Stale ledger rows — F-IRQ-11 and F-GC-2 (local half)

**Purpose:** stop these being re-audited. Both are recorded `OPEN` in
`docs/tracku/AUDIT_FINDINGS.md` but their mechanism is healed in
`3ccab05b9`. This note cites the healing code and the stale lines.

**Do not "fix" this by editing `AUDIT_FINDINGS.md`.** Rows are pinned by
tests that assert row counts and status literals
(`findings_rows_present`, `census_re_derived_at_pin_point`,
`lexical_spine_recount` in `r_audit_shared` / `r_audit_sched`), so a
doc-only status flip turns those pins red — that is exactly the
`F-SSR-REV-1` failure mode already recorded in the ledger. Landing the
status change is a joint edit with a re-aimed pin, not a one-liner.

---

## 1. F-IRQ-11 — HELD AS HEALED

**Stale rows:** `docs/tracku/AUDIT_FINDINGS.md:1065` and `:1310` —
both `m`, both `| fix lane pending | OPEN |`.

**Finding as recorded:** five caller-side `ioapic::mask` legs ran outside
`CAP_SPACE` *and* outside `BOUND_INTERRUPTS` (dead-notif drain leg at
`cap/…` plus four door reap loops), so `evict → rebind → ACK-unmask`
could let a stale mask land on a live re-minted binding.

**What the code does now:**

- All five named sites delegate to `abi::mask_unbound_irq_line`:
  `kernel/src/syscall/mod.rs:4002`, `:5024`, `:8543`, `:8952` and
  `kernel/src/syscall/abi.rs:1413`.
- That helper (`abi.rs:1580-1593`) routes through
  `syscall/irq_mask::mask_if_unbound` (`kernel/src/syscall/irq_mask.rs:3`),
  which takes `BOUND_INTERRUPTS`, re-checks for a surviving binding on
  the line, and issues the MMIO write **under the same hold**, with the
  whole commit wrapped in `without_interrupts` (`abi.rs:1592`).
- Survivor consult for the shared-line harm class:
  `abi::irq_line_still_bound` (`abi.rs:1603`).
- Provenance: `docs/ring0/ABI-FREEZE-1.0.md:638`, row
  `QODER-IRQ11-2026-11-17` ("keep the unbound-line decision and IOAPIC
  mask under one interrupt-excluded registry hold").

**Host pins:** `kernel/tests/irq11-host/` — 8 tests over the production
`irq_mask.rs`, including `surviving_shared_binding_keeps_the_line_armed`,
`rebound_incarnation_prevents_a_stale_mask`,
`effect_runs_with_registry_excluded` and the rebind-waits-for-mask
race tests. This is the one leg that is *behaviourally* pinned on the
host rather than by source text.

**Residual:** the audit's own note that the four door legs are SMP-only;
the drain leg is the only BSP-reachable one and it is covered above. No
action.

---

## 2. F-GC-2 — LOCAL HALF HEALED, REMOTE HALF GENUINELY OPEN

**Stale rows:** `docs/tracku/AUDIT_FINDINGS.md:1070` and `:1315` —
both `m`, both `| fix lane pending | OPEN |`. The row text is stale in a
specific way: it says *"the only `reset_io_ports()` disarm lives in the
context-switch rebuild"*, which is no longer true.

**What the code does now (local/self-revoke):**

- `recompute_ioport_ranges` ends with
  `scheduler::refresh_current_ioport_ranges()`
  (`kernel/src/syscall/mod.rs:9111`).
- The refresh (`kernel/src/sched/scheduler.rs:3894-3910`) rebuilds the
  caller's CPU IOPB from the resident thread's *post-sweep*
  `allowed_io_ranges` via `tss::replace_local_ioport_ranges`
  (`kernel/src/arch/x86_64/tss.rs:134`), IRQ-excluded.
- Introduced by `64d136ef5` ("fix(cap): refresh local I/O authority at
  revocation and handoff"); provenance row
  `docs/ring0/ABI-FREEZE-1.0.md:639`, `QODER-IOPB-LOCAL-2026-11-17`,
  which itself states *"F-GC-2 remote revocation and native Ring 3/SMP
  validation remain open."*

So: **self-revoke is instantaneous**; the ledger's "stays
hardware-enabled until the victim's next switch" is false for the
caller's own thread.

**What is genuinely still open:** the *remote* leg — a victim
mid-timeslice on **another** CPU keeps the withdrawn range until its next
dispatch there. Severity `m`, SMP-only, not reachable on the TCG
`-smp 1` gate (`tools/run-userland-tcg.sh:170`). Decision memo:
`docs/tracku/FGC2-REMOTE-DISARM-DECISION.md` (**no code landed**; the
TSS-remote disarm was reverted unvalidated).

---

## 3. Related items already annotated healed (not stale)

`docs/ring0/THREAT_MODEL.md:257-259` carries the closure evidence for
the three findings this lane was pointed at alongside F-GC-2/F-IRQ-11:

| Row | Finding | Evidence sidecar |
|-----|---------|------------------|
| B1 | AUD-050 zero-permission DMA | `kernel/logs/solo-integration/b1-aud050-zeroperm.cmd.txt` |
| B2 | AUD-047 multi-unit AMD IOTLB flush | `kernel/logs/solo-integration/b2-aud047-amd-multiunit-flush.cmd.txt` |
| A1 | AUD-055 switch-out / delete window | `kernel/logs/solo-integration/a1-aud055-switchout-window.cmd.txt` |

Each names its own residual gate (multi-unit runtime, multi-AP race
exercise). None needs re-derivation; if any is revisited, start from the
`THREAT_MODEL` row rather than the audit prose.

---

## 4. Suggested bookkeeping (owner action, not this lane's)

One joint edit, when the pins are re-aimed:

1. `AUDIT_FINDINGS.md:1065,1310` — F-IRQ-11 → `MERGED`, citing
   `abi.rs:1580` + `irq_mask.rs:3` + `irq11-host`.
2. `AUDIT_FINDINGS.md:1070,1315` — F-GC-2 row text → local half healed
   (`mod.rs:9111`), remote leg `OPEN`, gate named as SMP/KVM, pointing at
   the decision memo.
3. Re-aim the `r_audit_*` pins in the same commit.
