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
7.1  B   (Phase-6 S3–S7)                  ← IN PROGRESS 2026-09-04
         S3a+S3b complete; S4 compile/R-14 gates and feature boot complete,
         with the sha2 codegen blocker resolved by force-soft. S4 corrected:
         RootTask is the first normal ring-3 component; VMX/SVM stays a
         separate ring-0 mechanism. ABI 1.0/role + VCMC RootTask designation
         complete locally; real RootTask ELF/pin/manifest/QEMU boot pending.
         S5 complete. S6 mediation landed partially at 6f8c05e; security repair and 4/4 host
         invariants are complete locally, but real manifest provider-swap
         evidence remains open. S7 pending.
         UPDATE 2026-09-05 (S4-tail): the real RootTask component boot is
         DONE — roottask/ crate (freestanding payload, _start @ 0x400000),
         pinned by SHA-256 in PINNED_COMPONENT_HASHES, manifest.vcmf (VCMC
         ABI 1.0, root index 0), staged in the ustar initramfs; QEMU boot
         shows "[CM] booted 1 component(s)", "[RT] alive tid=0x3", and
         "[RT] retype ok: granted untyped authority live" (SYS_RETYPE from
         the ADR-0005 minimal-root bootstrap untyped). Review-by-boot found
         and fixed a REAL latent deadlock: spawn_component held PMM.lock()
         across map_page (which locks PMM internally for intermediate
         tables) — self-deadlock, unobservable until pins existed because
         every manifest boot rejected before spawn. Evidence:
         kernel/logs/solo-integration/roottask-boot.cmd.txt. NOTE: pin keys
         and initramfs member names must satisfy the NativeSymbol charset
         (no dots). Remaining for 7.1: S6 provider-swap evidence and S7.
         UPDATE 2026-09-05 (S6-close): provider-swap evidence DONE — a
         second pinned component (provider_svc/, markers [PS]) boots from
         a two-frame collection: "[CM] booted 2 component(s)" with distinct
         tids and independent granted-untyped authority. Against the
         single-component boot (same kernel lineage, only manifest bytes
         differ), the provider set is a pure function of the manifest
         (INV-SYM at in-tree fidelity; the Linux driver-domain side is
         D1). The boot ALSO demonstrated the S3 atomicity gap live
         (reject-after-spawn leaves frame-0 running) — closed by a new
         PREFLIGHT phase in consume_collection_and_spawn (validate +
         pin-verify + resolve every frame BEFORE any spawn; negative boot
         now rejects with ZERO components). Residual until A1/A2:
         spawn-time failures mid-loop. Evidence:
         kernel/logs/solo-integration/provider-swap-boot.cmd.txt.
         Remaining for 7.1: S7 only.
7.2  A1+A2 (vspace/cspace teardown)
7.3  A3  (process exit)
7.4  C1+C3 (IPC timeouts + copyout policy)
7.5  D1  (storage end-to-end)
7.6  E1  (I.3B re-review) + E2 doc
F    runs continuously, folded into each step's commit where adjacent
```

## Forbidden before the corresponding exits

- No ABI/wire changes outside a policy note in `shared` (pre-R0.12).
- No Tier-1 security claims; no passthrough or active-IOMMU expansion
  without the R0.6/R0.7 gates.
- No PI implementation before C2's design ratification.
- No weakening of any existing test; the four PMM skips are removed by
  A0's fix, never by editing the tests.
