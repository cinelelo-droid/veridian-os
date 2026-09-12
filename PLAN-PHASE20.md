# PLAN-PHASE20 — R0.9 Convergence: Carry-over Burn-down + Invariant Audit

**Base:** `hoplite/parion-f1e092d0` @ `c9f3283` (Phase 19 closed —
final external verdict CONFORMANT `a7351c6`, accepted range
`8713271d..427c7405`, closure commit `c9f3283`).
**Gate:** R0.9 — Caps/IPC/MM audit (roadmap row: blocker =
invariantes/testes; prohibited = ABI freeze). Track C convergence gate
on the Kernel 1.0 critical path: R0.12 (ABI freeze) requires C+E.
**Trigger:** Phase 19 discharged the capability-space/DMA-domain half of
this audit surface under three external reviews. The remaining R0.9
surface — IPC paths under the generation-exact identity model,
scheduler placement invariants, and the non-DMA MM surface — has never
had an adversarial pass. The invariant ledger (`KERNEL_INVARIANTS.md`)
predates Phase 19 and no longer reflects the code.
**Carry-over absorption:** this phase owns the host-actionable Phase-19
carry-overs (G-19-2 evidence/doc disposition, C2-N1). The
hardware-gated items (A-18-a/c post-IR attach writer, F-8 fault-chain
caller, **G-19-2b** — the GuestMemory half of frame-unmap shootdown:
EPT/NPT guest-translation invalidation needs INVEPT/ASID machinery that
does not exist in software; disposed as hardware-gated by 20.2(c))
remain recorded constraints on future `iommu-program`/virtualization
work — no production stub may be created to fake them. G-19-1 receives
an architect ruling (20.4); its implementation is bound to the phase
that enables `iommu-program`.

## 20.0 Architect rulings (this plan)

### Ruling R-20-1 — reclaim execution context model (G-19-1 adjudication)

The Phase-19 drain shape (claim under `CAP_SPACE` → release → unlocked
software quiesce → reacquire → revalidate → free) is correct for the
non-blocking software body. When the body grows hardware work (DTE
re-point, domain-scoped IOTLB flush, bounded completion poll) it needs
IF=1 in a non-IRQ context where a bounded poll is legal.

**Ruled:** the target model is a **dedicated kernel reclaim thread** —
a kernel-owned execution context, scheduled like any TCB, that owns the
unlocked quiesce body. Drain points in caller context keep claim +
enqueue only; the reclaim thread performs the unlocked body and the
later revalidation pass re-observes completion generation-exactly.
Rejected alternatives: (a) blocking bounded poll inside the caller's
syscall context — syscall entry runs IF=0 on x86 (`SF_MASK`), and
enabling IF mid-syscall invades a context that was not designed for
interrupt re-entry; (b) softirq-style deferred work — this kernel has
no softirq layer and inventing one for a single consumer is unjustified;
(c) doing nothing and polling under `CAP_SPACE` — forbidden verbatim by
R0.6 §3.2.

**Status:** design ratified, implementation DEFERRED to the phase that
enables `iommu-program`. Building the thread today is speculative —
the software body is already legal in the opportunistic drain context.
This ruling is recorded in `R0_6_IOMMU_DESIGN.md` §3.2.1 addendum by
20.4.

### Ruling R-20-2 — audit scope boundary

The 20.5 external audit covers the R0.9 surface NOT covered by the
Phase-19 reviews: IPC data paths (send/recv/call/reply cap resolution,
cap deposit, endpoint/notification lifecycle) under the
generation-exact model; scheduler placement invariants (SCHED-001/002);
the non-DMA MM surface (vmm/pmm/loader outside the `destroy_vspace`
path); plus a cheap completeness sweep for use-side resolvers that may
have missed the `cap_usable` migration. The Phase-19-covered surface
(cap lifecycle, reclaim, DMA domain, broker) is out of scope except as
interacting context. Findings become a corrective cycle (20.6+) exactly
as in Phase 19.

### Standing constraints (unchanged)

- No hardware, VMX/SVM/IOMMU/passthrough/multi-AP claims from host or
  TCG evidence. TCG `-smp` fixtures may produce runtime markers only.
- No `cargo fmt --all`.
- Generation-exact identity everywhere; no bare-ID use-side resolvers.
- Fail-closed: no silent omission, silent reclaim failure, silent
  authority loss.
- One sidecar per step under `kernel/logs/solo-integration/`.
- Ledger rows in this file per commit; one commit per step unless a
  step is trivially doc-only.

## Step table

| Step | Task | Depends |
|---|---|---|
| 20.0 | Architect: this plan + `RING0_ROADMAP.md` sync (Phase-19 row, next-phase pointer) | — |
| 20.1 | `KERNEL_INVARIANTS.md` refresh: re-evaluate every table row against post-Phase-19 source; mark CAP-001/002/003 discharged-with-evidence; annotate IPC-001..003 / SCHED-001/002 / MM-001/002 / VIRT-001/002 / DMA-001/002 with the real remaining gap. Output = the precise audit-scope list for 20.5 | 20.0 |
| 20.2 | G-19-2 disposition: (a) verify in source that `unmap_frame_translations`→`unmap_page`→`flush_vspace_invalidations_batched` already provides acknowledged cross-CPU invalidation for the VSpace half — correct the stale "local invlpg only" comments in `space.rs` and record the correction in the ledger; (b) produce TCG `-smp 4` runtime evidence for the frame-unmap shootdown path if the existing r01d fixture harness can drive it, else classify VALIDATION-ENVIRONMENT-LIMITATION with the exact reason; (c) document the GuestMemory (EPT/NPT) half as hardware-gated sub-item G-19-2b — guest-translation shootdown needs INVEPT/ASID machinery that does not exist in software | 20.1 |
| 20.3 | C2-N1: distinguish never-registered from destroyed VSpace in the registration record (tri-state or equivalent), so `delete_thread`'s stack-skip and `unmap_frame_translations`' dead-owner record-drop are precise. If the never-registered-live case still defers correctly, implement the distinction anyway and document the deferral contract; it must not silently conflate | 20.1 |
| 20.4 | Ruling R-20-1 write-out: `R0_6_IOMMU_DESIGN.md` §3.2.1 addendum + `DESIGN-PROPOSAL-FOUNDATION-REPAIR.md` §7 row update (G-19-1 = ratified context model, implementation deferred to iommu-program phase) | 20.0 |
| 20.5 | GLM-5.3 external adversarial audit of the R0.9 surface per R-20-2 scope; report file `AUDIT-EXTERNAL-PHASE20-*.md` | 20.2 + 20.3 |
| 20.6+ | Corrective cycle(s) per audit findings — one commit per finding group, mutation-sensitive tests, re-review until CONFORMANT | 20.5 |
| 20.x | Closure: verdict hand-off, docs sync, full verification matrix, ledger close | all |

## Evidence discipline

Same as Phase 19: host software-model evidence, source gates where the
production body is not host-compilable, mutation-sensitive tests,
explicit honest-gap statements in every sidecar and ledger row.

## Ledger

| Step | State | Summary | Sidecar | Verification |
|---|---|---|---|---|
| 20.0 | done | this plan + roadmap sync | — | architect |
| 20.1 | done | `KERNEL_INVARIANTS.md` re-evaluated row-by-row vs post-19 source: CAP-001/002/003 discharged-with-evidence (A-19-4 rights masking, generation-exact revoke + CDT edge, `cap_usable` resolvers — commits/tests cited); IPC/SCHED/MM/VIRT/DMA real remaining gaps annotated; terminal "R0.9 audit scope" list emitted for 20.5 (incl. the MM-002 re-drive edge found during the re-read) | `kernel/logs/solo-integration/r20-1-invariants-refresh.cmd.txt` | doc review only; anchors verified in source at `707ba97` |
| 20.2 | done | G-19-2 disposed: (a) source verification CONFIRMED `unmap_frame_translations`→`unmap_page`→`flush_vspace_invalidations_batched` delivers acknowledged cross-CPU invalidation — stale "local invlpg only" comment in `space.rs` corrected; (b) TCG `-smp 4` runtime PASS for the `unmap_page`→shootdown leg (7/7 normal markers + terminal timeout markers; `verify-r01d-log.ps1` PASS; logs+ESP under `kernel/logs/r20-2/`), caller leg (`unmap_frame_translations` on a foreign VSpace) classified VALIDATION-ENVIRONMENT-LIMITATION — no runtime fixture can construct the FrameObject/mappings topology; (c) guest EPT/NPT half recorded as hardware-gated sub-item **G-19-2b** (no INVEPT/ASID machinery exists) | `kernel/logs/solo-integration/r20-2-g19-2-disposition.cmd.txt` | kernel build ×2 clean; QEMU-TCG `-smp 4` ×2 + `verify-r01d-log.ps1` PASS |
| 20.3 | done | C2-N1 resolved: `VSpaceRegistration` tri-state (`Registered`/`Destroyed`/`NeverRegistered`) in `mm/vmm.rs` + bounded 64-slot destruction-tombstone ring (eviction degrades to NeverRegistered — conservative); `destroy_vspace` tombstones every destroyed root; `register_created_vspace` clears recycled tombstones; `unmap_frame_translations` RETAINS on NeverRegistered (was: silently dropped record → frame freeable under an unproven live translation); `delete_thread` skips with distinct log per class; deferral contract documented (resolves via `destroy_vspace` tombstone; permanent non-resolution = bounded leak, fail-closed). Host mirror + `r20_c2n1` (7 tests); `r19_vspace_b2` source pin updated to the new check | `kernel/logs/solo-integration/r20-3-c2n1.cmd.txt` | `cargo check` clean ×4 profiles; host suite 1166/0/19 (+7 new), 19 doctests |
| 20.4 | done | R-20-1 written out: `R0_6_IOMMU_DESIGN.md` §3.2.1 addendum (dedicated kernel reclaim thread — IF=1 non-IRQ, owns the unlocked quiesce body; caller drain = claim+enqueue; generation-exact revalidation; rejected alternatives recorded; implementation DEFERRED to `iommu-program`); `DESIGN-PROPOSAL-FOUNDATION-REPAIR.md` §7.2 A-19-1 + §7.3 G-19-1 rows updated; §7.3 G-19-2/C2-N1 rows annotated with their 20.2/20.3 dispositions | `kernel/logs/solo-integration/r20-4-r20-1-writeout.cmd.txt` | doc-only; ruling text mirrors the R-20-1 plan verbatim |
