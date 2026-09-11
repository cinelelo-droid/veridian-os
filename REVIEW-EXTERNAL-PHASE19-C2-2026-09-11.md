# EXTERNAL RE-REVIEW — PHASE 19 SECOND CORRECTIVE CYCLE (C2)

- Reviewer: external (GLM-5.3), read-only conformance.
- Branch: `hoplite/parion-f1e092d0`
- Required HEAD: `6c34c2e7` — **confirmed** (`git log`: `6c34c2e7` tip;
  `d47e4df6` 19.16b; `8f469e23` 19.16a; base `1ef490cb`). Working tree
  clean at review time.
- Fixes under review: `8f469e23` (19.16a/NEW-1), `d47e4df6` (19.16b/NEW-2),
  `6c34c2e7` (19.16c/NEW-3) — one commit per fix, in order, as required.

## Executive verdict

**CONFORMANT WITH REQUIRED FOLLOW-UPS.**

All three HOLD findings are closed by construction, not just by test
passage: each fix changes the mechanism that produced the defect, and
each new test is mutation-sensitive against the old code. Two new
low-severity items and one hygiene defect were found in this cycle's
diff sweep (below); none reopen NEW-1/2/3 semantics, but the vmm.rs
line-ending flip must be renormalized before the next phase lands.

## Per-finding closure matrix

| Finding | Verdict | Evidence |
|---|---|---|
| NEW-1 — referenced Vcpu/Vm keeps `dying` | **CLOSED** | space.rs generic referenced-skip now unlatches before `continue` (`Vcpu` self-latch; `Vm` → `unlatch_vm_vcpus` over the copied `vcpu_table`). The pin arm carries the same pair, so a pin-retained Vm/vCPU is also unlatched. Both stale arm-level unlatch blocks removed — `dying = false` now exists only in the helper, the two surviving sites, and the legitimate preflight error-path releases. The gate sits inside the single `reclaim_pass` candidate loop → applies to every trigger (revoke, destroy_cspace, drain). Tests are mutation-sensitive: under the old code the latch survives the skip and both `dying == false` and `vcpu_pause` (VcpuDying) assertions fail. Vm twin covers the whole-table case with foreign surviving caps. |
| NEW-2 — cap-owned leaf double-free + stack double-free | **CLOSED** | `cap_owns_phys` (space.rs ~2060) scans live `FrameObject.phys_base` + live untyped ranges — bounded, per spec. `destroy_vspace` consults it before every leaf free; telemetry skip preserved ahead of it. PMM is no longer held across the walk (`pmm.lock().free` per call) — CAP_SPACE→PMM order respected; no caller holds CAP_SPACE into `destroy_vspace` (reaper, component path, self-test all call it lock-free). `delete_thread` skips unmap+free iff the thread's VSpace record is gone (reaper order confirmed at scheduler.rs:3315/3340); live-VSpace lone-kill path unchanged. Tests: cap-owned leaf never reaches the PMM log; stack freed exactly once on both orders; source gate pins production wiring. |
| NEW-3 — orphan-flag clear races a mid-revolution set | **CLOSED** | `ORPHAN_STATE: AtomicU64` — bit0 pending + epoch. `mark_orphan_work` is a single `fetch_update` (`|1` and `+2` in one CAS — genuinely atomic, not fetch_or+fetch_add). Both drain loops snapshot the epoch at revolution start (re-snapshot on retained sweeps and on CAS failure) and clear via `compare_exchange(snap, snap & !1)` — a set landing mid-revolution, behind the cursor included, bumps the epoch and the CAS fails; the bit survives for the next revolution. All 18 former `.store(true)` sites converted. `TEST_ORPHAN_MIDREV` seam fires a set immediately before the clear CAS; the test asserts survival at drain return and clean-clear on the next drain. |

### NEW-2 follow-up analysis (explicitly requested)

- **False-positive direction is safe.** A non-cap leaf inside a live
  untyped range is *skipped*, never double-freed — worst case its free
  is deferred to the untyped's own death (conservative, conservation-
  preserving). More strongly, in production it cannot trigger: every
  owned untyped's range is a PMM buddy block allocated *before* the
  untyped was created (space.rs:1163-1215), so the range is already out
  of the free pool — a PMM-allocated stack leaf can never lie inside a
  live owned-untyped range. Foreign untypeds cover Reserved/MMIO only.
- **`phys_base == phys` equality is complete, not approximate.**
  `SYS_VSPACE_MAP_FRAME` rejects any frame with
  `size_bits != 4K` (syscall/mod.rs:2341) — every cap-mappable object
  produces exactly one leaf at its base. No tail-leaf gap exists.
- **`delete_thread` skip semantics.** The skip fires when the registry
  record is absent — correct for the reaper order (destroy_vspace clears
  the record, then delete_thread runs). For a never-registered but
  still-live VSpace, the stack unmap is skipped and the leaf is deferred
  to vspace death — deferred reclaim, not a leak; low severity (C2-N1).
- **Honest host gap (carried, unchanged):** production `destroy_vspace`
  (raw table derefs) and production `delete_thread` are not
  host-compiled; the model mirrors call the real `cap_owns_phys` and the
  source gate pins ordering. Same disposition as the §3.10 gap.

## New findings this cycle (do not reopen the three fixes)

- **C2-N1 (low):** `delete_thread`'s dead-VSpace test conflates
  "destroyed" with "never registered". A thread on an unregistered but
  live VSpace (the pre-registry component path documented in vmm.rs)
  skips the stack unmap; the leaf is deferred to destroy_vspace —
  deferred reclaim plus a stale PTE occupying the VA until then.
  Recommend distinguishing record-cleared from never-registered, or
  documenting the deferral contract.
- **C2-N2 (low/medium, pre-existing — not introduced by this cycle):**
  `unmap_frame_translations` drops records for *dead* owners, but a
  recycled PML4 phys can make a stale record name a *new* live VSpace.
  `unmap_page` then removes whatever is actually mapped there before the
  phys-mismatch check retains the frame — a collateral unmap of an
  unrelated live translation. Conservation-safe (the frame is retained),
  but the new VSpace silently loses a mapping. Recommend unmapping only
  on phys match (translate-then-unmap) rather than unmap-then-compare.
- **C2-H1 (hygiene, required):** `kernel/src/mm/vmm.rs` was committed
  with a full LF→CRLF conversion — index now `i/crlf`, ~1037 lines of
  line-ending noise in the 19.16b diff. Renormalize to LF in a hygiene
  commit before the next phase; blame and future reviews otherwise carry
  the noise permanently.
- **Nits (non-blocking):** three doc comments still name
  `ORPHAN_WORK_PENDING` (space.rs ~392/399/4280); arm-level
  `object_referenced_valid` checks for non-VM types remain as dead-but-
  harmless fail-closed redundancy after the generic gate; the pin-arm Vm
  unlatch (NEW-1) has no dedicated regression test.

## Gates re-run at 6c34c2e7

| Gate | Result | Ledger claim | Match |
|---|---|---|---|
| `r19_*` | 89/89 pass | 89/89 | yes |
| full `r01a-host` lib | 1147 passed, 0 failed, 19 ignored | 1147/0/19 | yes |
| doctests | 19/19 | 19 | yes |
| `abi_gates` | 4/4 | — | yes |
| `cargo check` ×5 (default, virtio, bringup-self-tests, x86_64-none, component-manifest) | clean | clean | yes |

## Accepted range and closure restoration

- **Accepted range extends to `6c34c2e7`** (the three fix commits are
  part of the verified range; the corrective cycle's findings are
  closed).
- **F-2 / F-3 / A-19-1 closure may be restored.** The second HOLD's
  premises are discharged: no orphaned unlatch path, no cap-blind leaf
  free, no racy orphan clear. The deferred items listed in the previous
  report (cross-CPU shootdown wiring, multi-order frame mapping, real
  VMM consumer, hardware evidence) remain deferred, not reopened.
- Required before the next substantive phase: the vmm.rs LF
  renormalization (C2-H1); C2-N1/N-2 documented as follow-ups.

Evidence class unchanged: host-model + source-gate verification; no
hardware claims were made or required by this cycle.
