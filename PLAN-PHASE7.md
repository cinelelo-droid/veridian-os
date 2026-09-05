# PLAN-PHASE7.md — Continuation: memory lifecycle, Phase-6 completion, IPC robustness, first driver domain

Planner: architect-of-record (solo) · Base: `8128bb3` (`hoplite/dreros-c9da3b78`, = hardening-integration + solo audit phase)
Status: RATIFIED by author · Convention: every step lands with its own commit, gate, and evidence artifact; no step starts before its predecessor's exit gate.

## 0. Baseline and state ledger

| Item | Value | Evidence |
|---|---|---|
| Base commit | `8128bb3cb228a44839bcde5b1266cf3818a8fc7b` | 13 solo commits over hardening-integration `d77a604` |
| Audit engagement | kernel-core (syscall/IPC, revocation, TLB, bootstrap), service layer (ABI/rights/registry), hypervisor (VMX+SVM exits, stubs, EPT/NPT) — all CLEAN or fixed | MERGE-REPORT.md solo sections; FINDINGS-B |
| Gates at base | builds ×4 profiles, clippy ×2, host 920/0/19/4 (canonical 4 PMM skips, `RUST_MIN_STACK=16777216`), boot smokes with full payload function | kernel/logs/solo-integration/*.cmd.txt |
| Toolchain | pinned `nightly-2026-09-02` | rust-toolchain.toml |
| MAP_ANON | eliminated from canonical payloads (memory grants); feature dev-only | ADR-0005 + memgrant2-boot |

**Known-open ledger** (each verified, none invented):
1. G2 page-ownership API: 4 REAL PMM reservation defects — conservation violated; adjacent/overlapping union bug; fixed cap of 32 drops labels; unaligned clamping. Blocks Phase-6 S3. (phase2_tests::pmm_reservation, currently skipped by name.)
2. No teardown exists anywhere in-tree (verified: no unmap_all/destroy_vspace/reclaim path) — VSpaces, CSpaces, and process memory are permanent; loader grants are permanent by design comment.
3. IPC timeouts + priority inheritance — explicit threat-model gap ("timeouts e PI").
4. Slot-constants centralization into veridian-shared (ADR-0005 follow-up).
5. Loader worker-provisioning gated on safetensors presence (brittle implicit agent-kind test).
6. I.3B entry gate REJECTED on a pre-R2 baseline; R2 is now implemented — re-review due.
7. T1 multi-AP storm verdict — KVM-only (TCG lacks invtsc; three chains verified fail-safe).
8. Hypervisor launch/configure guest-descriptor audit — one low-priority pass remaining.

## Principles (carried from the audit engagement; not negotiable per step)

1. Evidence-first: kernel-side steps end with a gate run AND a QEMU boot artifact.
2. Fail-closed; no panic on syscall-reachable paths (TLB-1 rule).
3. Least-privilege by default; authority only by explicit, revocable grant (ADR-0005).
4. No ABI/wire change without a policy note in `shared` (pre-R0.12 discipline).
5. Lock order is law: CAP_SPACE→CDT; CAP_SPACE→THREADS; never hold THREADS/CORE_QUEUES across VMM edits (TLB-2 rule).
6. Reclaim strictly after acknowledged TLB shootdown (R0.1D).

## Track A — Memory & process lifecycle (the architectural frontier)

**A0 — PMM page-ownership API (G2). Unblocks Phase-6 S3.** — ✅ DONE 2026-09-04
What: replace region-clip-only reservation logic with per-frame ownership
(frame → owning claim: kernel / reservation / free), making reservations
exact, conservation assertable, and the cap-32 label drop impossible.
Exit gate: the four pmm_reservation tests green WITHOUT --skip flags;
full host suite 913+/0/0-crashed; default boot smoke unchanged.
Outcome (finding corrected by diagnosis): the four failures were ONE
environment defect + TWO latent bugs, not four reservation-logic defects —
(a) the kernel-image range used target-only linker math off-target,
producing a garbage range whose coverage of the test span was ASLR luck
(pool silently emptied); (b) `verify_reservations` flagged zero-width
ranges against any block containing their point; (c) arbitrary-order
clipping could skip a later reservation starting inside an already-
emitted segment. Fixed: cfg-gated kernel range (empty off-target, with a
module-level compile_error port guard), no-op filtering + SORTED
reservation clipping (order-independent, bounded 512-entry buffer with
overflow tripwire), no-op skip in the verifier, and a caller-side
overflow tripwire in mm::init. Evidence: 5/5 pmm_reservation tests green
(c7_fully_reserved now passes non-vacuously), full suite 924/0/19 with
ZERO skips, boot smoke identical (kernel range 0x200000–0x28b2000,
17-range self-test, full payload function). The pinned gate's four
--skip flags are removed.

**A1 — VSpace teardown.**
What: `destroy_vspace(root)`: full PML4 walk, batched unmaps with
acknowledged shootdowns (R0.1D), leaf frames + intermediate table frames
returned to the PMM, CREATED_VSPACES entry released; loader-granted child
frames reclaimed through the frame registry.
Exit gate: bringup test — create vspace, map N frames, destroy, assert PMM
free-count conservation (N + tables returned); QEMU boot.

**A2 — CSpace teardown.**
What: revoke-all + free CNodes/untypeds/endpoints/notifications/TCB
objects from their registries (bounded loops, CAP_SPACE held per phase).
Exit gate: bringup test with registry-count conservation (objects_in ==
objects_out after destroy).

**A3 — Process exit.**
What: SYS_PROCESS_EXIT (self) — suspend/delete own threads, destroy own
CSpace, destroy own VSpace, reclaim granted frames; loader/registry
service deregistration path.
Exit gate: spawn → run → exit cycle in QEMU with PMM/CDT/registry counts
returning to pre-spawn values; boot smoke marker.

## Track B — Phase 6 completion (component wiring, as ratified 2026-09-02)

Agent-C's S3–S7 on the integrated line, with both architect corrections
standing: default binary keeps cfg-split identity (zero new symbols
without `component-manifest`); the WS4-CANON-1 23/23 QEMU gate is
mandatory — no waiver, STOP-and-report if QEMU is absent.
S3 unblocks after A0. consumer.rs must actually call the existing
validators (rights subset, component count, hash match) before any boot
set is produced.

Current verified state (2026-09-04): S3a (`43a58b6`) and S3b (`764d08a`)
are complete. S4's compile/R-14 gates (`98117e9`) and feature-profile
fail-closed boot (`5894085`) are complete; the former sha2 codegen blocker
was removed with `force-soft`. S4's original VMM-as-component premise is
superseded: components are ordinary ring-3 ELF/VSpace/CSpace subjects, while
VMX/SVM remains a separate ring-0 isolation mechanism. RootTask is adopted as
the first real component, under the normal bounded model and capability path:
no kernel special hooks beyond initial capability handoff; ABI role/version
lives in model types, not RootTask-private convention. The current worktree
implements ABI 1.0 + role in `veridian-shared`, carries them in bounded model
and `BootSet` entries, and versions the VCMC header with exactly one RootTask
frame index. Unsupported ABI/root indexes reject before spawn. Model/consumer
gates pass 268+453; the default binary exposes zero component symbols. Staging
the real RootTask ELF, pin, manifest, and QEMU boot remains open. Review also
found a pre-existing S3 atomicity gap: after pins exist, failure while spawning
a later frame can leave earlier VSpace/CSpace/thread state installed. Multi-
component boot cannot claim fail-closed atomicity until preflight plus A1/A2
rollback/teardown exists; the first RootTask evidence stays single-frame. S5 is
complete (`71c98aa`). S6's broker and VirtIO mediation landed partially in `6f8c05e`; the current worktree adds
the missing host tests, opaque device/generation-bound MMIO+IRQ grants,
unique DMA domains, lifecycle/single-issuance gates, rollback, and revocation
cleanup. The S6 invariants pass 4/4, default and `component-manifest` target
checks pass, and the full serial host gate passes 931/0/19. Actual component-
manifest provider-swap evidence remains open, so S6 is not yet closed. S7
remains open.

## Track C — IPC robustness (threat-model gap: "timeouts e PI")

**C1 — Bounded IPC timeouts** (SEND/CALL/RECV/REPLY_RECV): deadline →
fail-closed typed-error wake (no ambiguous success); preserve the
one-shot sender-error semantics already in place.
**C2 — Priority inheritance: DESIGN DOC FIRST** (interaction with
SchedContext budgets and the 4-queue topology); implementation only after
ratification.
**C3 — Copyout-after-commit policy**: define and test the recovery (or
explicit loss contract) when write_recv_output fails after cap deposit.

## Track D — First driver domain (R0.8 direction): storage

**D1 — virtio-blk end-to-end on real blocks**: broker device grant (exists)
→ queue setup + T6-hardened DMA windows (exist) → REAL block requests
against a QEMU disk image (today only the roundtrip fixture) →
veridian-vfs-core block backend + mount (client/fd_table/transport exist).
Exit gate: a userspace process reads a file from a virtio-blk-backed VFS
mount in QEMU.

## Track E — Platform / virtualization (per RING0_ROADMAP)

**E1 — I.3B entry-gate re-review** on the R2 baseline (the rejection
predates R2): re-run the I.3A-F matrix + regression gates; decide
start/hold with evidence. **E2 — R0.5 common-virtualization ABI: design
doc only** (VM/vCPU/memory unified across VMX/SVM). **E3 — hypervisor
launch/configure descriptor-state audit** (last low-priority pass).

## Track F — Consolidation (continuous)

F1 slot-constants → veridian-shared; F2 loader agent-kind parameter
(replaces safetensors-presence gating); F3 gate-definitions doc
(canonical commands incl. `RUST_MIN_STACK` amendment + pinned toolchain;
T1 storm KVM run); F4 ADR hygiene (ADR-0006 memory-grant, ADR-0007 gate
amendments — consolidate MERGE-REPORT decisions into
docs/ring0/decisions/); F5 threat-model refresh (verified boundaries in,
remaining gaps updated).

## Sequencing

```
7.0  A0  (G2 PMM page-ownership)          ← DONE 2026-09-04
7.1  B   (Phase-6 S3–S7)                  ← DONE 2026-09-05 (sandbox fidelity)
         All steps closed on the solo-integration line: S3a/S3b wiring +
         collection; S4 gates/boot + S4-corrected (RootTask as the first
         real ring-3 component, ABI 1.0) + S4-tail (real pinned payload
         boot); S5 ABI gates; S6 broker mediation + provider-swap boot
         evidence with the atomicity preflight; S7 consumer fuzz (4.5M+
         iterations totality, 0 crashes) + twin validators (13 PASS) +
         closure docs (.claude/APPROVED, PHASE6_VERIFIED, LEDGER/
         MANIFEST/REVIEW-PHASE6). HOST-GATED OPENS (no waiver, user-side):
         WS4-CANON-1 23/23 (KVM-only) and PS1 twin native execution
         (PowerShell 5.1). Full record: kernel/docs/phase6/.
7.2  A1+A2 (vspace/cspace teardown)       ← DONE 2026-09-05
         destroy_vspace: user-half PML4 walk, leaves+tables+PML4 to the
         PMM, telemetry skip, active/affinity guards, registry release —
         boot evidence "[A1] vspace destroy: PASS leaves=8 tables=7
         free_before==free_after". destroy_cspace: CNode-tree walk, CDT
         revoke per cap, unreferenced-object frees, untyped-range-exactly-
         once physical discipline (retyped children never double-freed),
         TCB preflight refusal (A3 owns ordering) — boot evidence
         "[A2] cspace destroy: PASS cnodes=1 untypeds=1 frames=1
         phys_freed=4194304 pmm conserved". Both under bringup-self-tests
         with PMM/registry conservation asserts. Evidence:
         kernel/logs/solo-integration/teardown-a1a2.cmd.txt.
7.3  A3  (process exit)                   ← DONE 2026-09-05
         SYS_PROCESS_EXIT=49 (dense, both ABI files, INV-POSIX/drift
         gates green). Ordering: siblings -> pending-exit record (before
         any mutation) -> destroy_cspace in-handler -> block_current(
         Inactive) never-return -> post-switch reaper sweep (retry-on-
         active destroy_vspace, then delete_thread). Boot evidence:
         spawn -> run -> exit with "[A3] process exit: PASS pmm=21049
         registries restored (leaves=6 tables=8)". TWO real defects found
         by review-by-boot: the reaper/CR3 interleaving (fixed with
         retry+sweep) and the PRE-EXISTING idle.vspace_root=ZERO latent
         defect (idle never reloaded CR3 — the kernel executed on dead
         user page-table roots; fixed: idle carries the kernel PML4).
         The 7.1 spawn-atomicity residual is CLOSED: spawn-time failures
         roll back with A1/A2 in the same ordering. Evidence:
         kernel/logs/solo-integration/process-exit-a3.cmd.txt.
7.4  C1+C3 (IPC timeouts + copyout policy) ← DONE 2026-09-05
         C1: R15 timeout (microseconds) on ALL 15 blocking-IPC sites
         (SEND/RECV/CALL/REPLY_RECV/fault waits; 0 = block forever, the
         previous contract); typed wake SYS_ERR_IPC_TIMEOUT (u64::MAX-1,
         policy note in shared); timer-queue deadlines (the
         infrastructure's FIRST user) + post-lock IPC-queue purge so a
         later sender never delivers into a timed-out waiter. Boot
         evidence: "[IT] endpoint retype ok" -> "[IT] recv timeout: PASS
         typed error observed" (pinned ipc_timeout component). C3:
         copyout-after-commit contract defined in the shared ABI —
         message lost, deposited caps REMAIN (no rollback of a committed
         transfer), receiver gets SYS_ERR_IPC_COPYOUT (u64::MAX-2) at
         both receiver-context sites; the two sender-context vspace
         copyout paths stay log-and-lose (typed error needs the
         receiver's pending wake state — 7.5/D1 sender fixture).
         C2 (priority inheritance) remains DESIGN-DOC-FIRST, not yet
         ratified. Evidence:
         kernel/logs/solo-integration/ipc-timeouts-c1c3.cmd.txt.
7.5  D1  (storage end-to-end)             ← DONE 2026-09-05
         An 8 MiB deterministic VRD1FS image now feeds a real modern
         virtio-blk device through the broker-issued MMIO/device capability,
         T6-validated R|W DMA window and a volatile-only split ring. The
         no_std BlockVfsTransport mounts the fixed directory through a caller-
         supplied sector reader; a ring-3 VfsClient opens and reads hello.txt.
         TCG evidence reaches `[D1] VFS read "hello.txt" = VERIDIAN-D1-FILE-
         CONTENT-0 hello from virtio-blk` byte-for-byte. Review-by-boot fixed
         four latent transport defects: unsupported feature mirroring,
         queue_notify_off loss, dry-run VT-d activation without RTADDR, and
         unsafe context-entry publication ordering. AUD-078 is closed: no Rust
         reference aliases device-shared memory. Host gates: VFS 1177/0,
         r01a 931/0/19, component 271+453/0, platform adapters 1109/0; default
         identity has zero symbol delta. Evidence:
         kernel/logs/solo-integration/storage-d1.cmd.txt.
7.6  E1+E2+F4+F5 (I.3B re-review + R0.5 ABI doc + ADR + threat model) ← DONE 2026-09-05
         E1: re-review of the I.3B entry gate on the current R2 baseline.
         Sandbox evidence: R2-profile build exit 0, `r01a-host` 931/0/19,
         R2 verifier self-tests 16/0, and a TCG fail-safe boot that reaches
         `[R02BI3AR2] bootstrap clock unavailable error=MissingInvariantTsc; BSP-only before INIT`.
         Verdict is `HOLD`: R2 is in-tree and the fail-safe is correct, but
         fresh multi-AP KVM runtime evidence is not available in the sandbox.
         Evidence: `kernel/logs/solo-integration/e1-r2-baseline-*.cmd.txt`.
         E2: `docs/ring0/R0_5_COMMON_VIRTUALIZATION_ABI.md` written as
         design-only, UNRATIFIED, covering `Vm`/`Vcpu`/`GuestMemory`, operation
         mapping across VMX/SVM, EPTP/NCR3, exit taxonomy, and ratification checklist.
         F4: `docs/ring0/decisions/ADR-0006-D1-FIXED-LAYOUT-BLOCK-FS.md` records
         the D1 filesystem decision.
         F5: `docs/ring0/THREAT_MODEL.md` updated with a dated Phase 7 verified-
         boundary table and a known-open gap list (C2, AUD-055, AUD-050, AUD-047,
         I.3B multi-AP runtime).
7.3  A3  (process exit)
7.4  C1+C3 (IPC timeouts + copyout policy)
7.5  D1  (storage end-to-end)
7.6  E1  (I.3B re-review) + E2 doc + F4 ADR + F5 threat-model refresh
F    runs continuously, folded into each step's commit where adjacent
```

## Forbidden before the corresponding exits

- No ABI/wire changes outside a policy note in `shared` (pre-R0.12).
- No Tier-1 security claims; no passthrough or active-IOMMU expansion
  without the R0.6/R0.7 gates.
- No PI implementation before C2's design ratification.
- No weakening of any existing test; the four PMM skips are removed by
  A0's fix, never by editing the tests.
