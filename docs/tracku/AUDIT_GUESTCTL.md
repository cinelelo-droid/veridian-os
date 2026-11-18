# AUDIT_GUESTCTL -- w25-audit-guestctl

- Lane: `w25-audit-guestctl` (records-only hostile deep static audit)
- Base: `4c6f8e7aa` (`4c6f8e7aa931e42e1930660b004598ced5d7b112`,
  wave1-integration tip at clone)
- **Retarget disclosure (verbatim):** the dispatched scope
  `kernel/src/guest_control/` (~16_576 loc) is ABSENT at this base --
  removed wholesale by `b0379adda` ("phase39 39.4: THE REMOVAL (H) --
  the Phase-7-era in-kernel device-model set removed from Ring 0"),
  5 files / 16,576 lines including wire-registry.toml (the dispatch's
  own loc figure matches exactly). It survives only on solo-integration
  (`e34950b1f`). Records-only pins cannot name absent files and
  findings on removed code can never be healed, so the lane retargeted
  to **`kernel/src/syscall/`** -- verified the ONLY kernel/src directory
  with no dedicated hostile-audit section in AUDIT_FINDINGS.md (every
  other dir has one; syscall had only scattered door/feature lanes:
  W15 delivery, W18 census, W21 efer-door, space-doors, ipc-doors,
  per-syscall w25 lanes). Door/authority/generation scope intent
  preserved; lane name and F-GC- prefix kept for tracking.
- Scope: `kernel/src/syscall/` -- 5 files / 12_400 loc (mod.rs 9_872 +
  abi.rs 1_660 + helpers.rs 683 + telemetry.rs 149 + r01b3_trace.rs 36);
  57 door arms in mod.rs plus the IRQ-binding registry, deferred
  delivery queue, orphaned-MSI-route park, and policy-inject path.
- Contract: records-only; zero production edits; US-ASCII own files;
  pins assert CURRENT truth (armed expected-red on healed literals).
- Prior coverage honored (verified live in code, NOT re-minted):
  F-IT-2 / F-IT-REV-1/4 reply-debt machinery (gate_reply_owed +
  resolve_displaced_reply_debt gen-stamped), F-IT-3 notified-before-
  pending consult order, F-FE-1 fault-notification consume, F-IPC-1
  gen-exact wakes (with_tcb_mut_if_generation / unblock_*_generation),
  F-IPC-1-13 SYS_WAIT r15 refusal, F-IPC4-REV-4 suspended-bind refusal,
  F-LS-1 / F-LS-6 caller-root resolution + GRANT gates, F-20-4/5/6/7
  (pending-shootdown records, mapping-capacity pre-check, destroyed-
  wake flag, fused CAP_SPACE signal legs), F-22-13 checked end bound,
  F-MEM-1-1 expect-unmap phys-match, F-MEM-REV-1-1/2 incarnation-keyed
  lifecycle consults, F-MM-1-8 single-edit reprotect hold,
  F-SYS-1-3 try_from decodes, F-SYS-1-5 (0,0) IoPort grant as value,
  F-SYS2-1 suspend-then-unlink atomicity, F-SYS2-2 + F-VU-REV-1
  bind-pending/destroy rescan, F-SYS2-6 unproven-shootdown classifier,
  F-SYS-POLICY-02 priority-before-budget commit order, F-TCB-1-4
  (idx,generation)-exact bindings everywhere, F-CNODE-1-8 inverted
  IoPort mint refusal, F-IRQ-1 IRQ-atomic registry consults, F-EXPIRQ-
  REV-2/3 handler-dead reap + drain-first order, F-VIRT-1-1/1-2,
  F-VIRT-REV-1-2/3 (per-queue extent proofs, record-dies-with-enable),
  F-39-2-A fused DMA_UNMAP hold, F-DMA-3 un-wedge, F-VMM-1-4 cpu>=64
  refusal, A-36-2 MSI route lifecycle, R-CLASS-* ioport grant
  convergence, W4CR-1 UART repoll, R-19-3/class3-r3-corr pending-exit
  release keyed on (idx,vspace,gen), i2-corr committed-bit commit.
- Hostility bar: every function/branch arm audited for authority +
  rights + generation on every door, deposit/commit ordering,
  quarantine/history, error-path bookkeeping, lock-order edges
  (CAP_SPACE -> THREADS / VIRTIO_DEVICES / SMOKE_MANAGER), `let _ =`
  discards, unwrap/expect, integer wrap, stale-generation/ABA windows.
- Verdict: **0c / 0M / 1m / 1n** -- two findings minted; the module is
  the most-corrected surface in the tree (80+ prior heal tags counted
  in-line); residual defects are narrow.

| id | sev | site | defect-class |
| -- | --- | ---- | ------------ |
| F-GC-1 | n | kernel/src/syscall/mod.rs:1030-1040 | duplicate telemetry emission |
| F-GC-2 | m | kernel/src/syscall/mod.rs:9087-9108 + kernel/src/sched/scheduler.rs:2461-2467 + kernel/src/arch/x86_64/tss.rs:122-138 | revocation never reaches a live IOPB |

### F-GC-1 (n): `PENDING_AFTER_SET` emitted twice per delivered send

**Site.**

```
    kernel/src/syscall/mod.rs:1029-1040 (SYS_SEND Delivered arm):
        r01b3_trace::event(
            "PENDING_AFTER_SET",
            endpoint_cap,
            Some(sender_idx),
            Some(receiver.idx),
        );
        #[cfg(feature = "r01b-runtime-ipc")]
        r01b3_trace::event(
            "PENDING_AFTER_SET",
            endpoint_cap,
            Some(sender_idx),
            Some(receiver.idx),
        );
```

**Defect class.** Telemetry duplication (compile-visible records defect;
feature-gated on `r01b-runtime-ipc`).

**Mechanism.** Two adjacent `r01b3_trace::event` calls with identical
label and identical arguments fire on every delivered SYS_SEND -- one
was evidently left behind when the instrumentation site was moved.
Any consumer replaying the trace sees a phantom second pending-set
per send.

**Reachability.** Every `feature = "r01b-runtime-ipc"` build, every
successful delivered-path send. Proven verbatim at the pin: the
literal `PENDING_AFTER_SET` occurs exactly twice in mod.rs, both at
this site.

**Heal sketch.** Delete the duplicate call -- one emit per delivered
send. The armed pin asserts the file-wide literal count == 1.

**Confidence.** High (verbatim duplicate, feature-gated only).

### F-GC-2 (m): IoPort revocation never disarms a live IOPB

**Site.**

```
    kernel/src/syscall/mod.rs:9087-9108 (recompute_ioport_ranges):
        rewrite of tcb.allowed_io_ranges under CAP_SPACE; ends with
        uart_claim_poll() -- never touches the TSS IOPB.
    kernel/src/sched/scheduler.rs:2457-2467 (context-switch rebuild):
        crate::arch::x86_64::tss::reset_io_ports();  // block-all
        for &(start, end) in entry.tcb.allowed_io_ranges.iter().flatten() {
            if start <= end { for port in start..=end { enable_io_port(port); } }
        }
    kernel/src/arch/x86_64/tss.rs:122-138: enable_io_port / reset_io_ports
        edit CORE_TSS[cpu].iopb on the CALLING cpu only.
```

**Defect class.** Revocation-latency hole -- a withdrawn hardware grant
stays live until the victim's next context switch.

**Mechanism.** The IOPB is per-cpu TSS state armed by the switch-time
rebuild (reset-all + re-enable from `allowed_io_ranges`). The revoke
path recomputes the ranges correctly (R-CLASS-RRC-REV-C convergence
verified), but no caller of `recompute_ioport_ranges` -- nor the sweep
itself -- disarms a RUNNING victim's IOPB: `reset_io_ports()` exists
only inside the dispatch path, and `enable_io_port` runs on the
caller's own cpu. A revoked (start,end) therefore keeps passing
hardware IN/OUT until the victim next switches. For the caller's own
thread (self-revoke) the stale grant survives until it yields; on SMP
a victim running on another cpu keeps the range for the whole
inter-switch window (bounded by preemption where the tick runs).

**Reachability.** Any IoPort cap revoke/move/destroy while a thread
carrying that range is mid-timeslice on any cpu; the door's own
`uart_claim_poll` corroborates the grant is considered dead from the
bookkeeping side while the hardware bitmap is still armed.

**Heal sketch.** After recompute, disarm the live IOPB on the cpu(s)
whose resident threads' ranges changed -- e.g. `reset_io_ports()` +
re-enable-from-recomputed-ranges when the target is `current` (cheap),
or the IPI path for remote cpus (ModelOnly on host; the bookkeeping
half is provable now).

**Confidence.** High on mechanism (verified the only disarm site);
bounded effect -- self-corrects at the next switch under preemption.
SMP/hw claims deliberately out of scope: host passes != SMP proof.

## Honest negatives (probed, found already-healed or by-design)

1. Reply-debt machinery (`gate_reply_owed`,
   `resolve_displaced_reply_debt`, reply_leg T4c.3 revalidation,
   discard-arm teardown on stale gen) -- F-IT-2/F-IT-REV-1/4 heals
   stand; gen-stamped debt, collect-in-hold, unblock-post-hold.
2. `SYS_SEND`/`NBSEND`/`SYS_CALL`/`REPLY_RECV` envelope bounds
   (MAX_MSG_WORDS-1 / extra_caps gates), buffered vs copy_from_user
   arms, WindowRefused -> push_recv_front restore (waiter covered by
   F-20-6 destroyed-wake), Blocked arm pre-written rax=0 + armed
   timeout + post-wake typed chain (ipc_timed_out /
   ipc_object_destroyed / ipc_wait_cancelled / ipc_reply_lost /
   pending_send_error).
3. `SYS_RECV` bound-notification consult-before-pending (F-IT-3),
   sender revalidation, reply pairing (`is_syscall` via live frame.rax
   == SYS_CALL -> reply_thread + BlockedOnReceive), copyout-after-
   commit mitigate -> SYS_ERR_IPC_COPYOUT.
4. `SYS_FRAME_MAP/UNMAP/PROTECT` -- rights (READ map / WRITE unmap /
   REVOKE-share cross-root), size gates, F-20-5 capacity pre-check
   BEFORE PTE commit, defensive unmap + retry_vspace_shootdown +
   mark_mapping_pending (F-VS-2 / F-20-4), registration tri-state
   consults (Destroyed/NeverRegistered vs active_pml4 carve-out),
   expect-unmap phys-match (F-MEM-1-1), F-MM-1-8 one-edit reprotect.
5. `SYS_TCB_*` doors -- WRITE right + bound_tcb_thread_idx (idx,gen)
   + ensure_tcb_target_isolation on every cross-thread door;
   TCB_CREATE bind-failure deletes the spawn; TCB_DELETE exit-status
   KILLED stamp + last-binder VSpace reclaim with registration consult
   + bind-pending rescan (F-SYS2-2/F-VU-REV-1); SUSPEND commit-before-
   unlink (F-SYS2-1); SET_IPC_BUFFER refused while IPC-blocked +
   zero_buffer under bind hold (F-IPC1-REV-4); BIND_NOTIFICATION
   1:1-both-ways + suspended/dying/IPC-blocked refusals +
   generation-exact unbind.
6. `SYS_PROCESS_EXIT` -- shared-sibling gate, pending-exit record
   BEFORE destroy (release keyed on (idx,vspace,gen) on failure),
   mark_dying_commit indivisible (i2-corr), exit status recorded
   post-commit, Inactive-block.
7. `SYS_IOPORT_ENABLE` -- caller-root isolation, in-hold gen+root
   revalidation, coverage against the TARGET's root grants (R-CLASS-
   REV-CORR-1-3 fused path), explicit-capacity refusal, COM1 repoll
   post-hold pre-TSS-arm (W4CR-1); mint-side inversion refusal
   (F-CNODE-1-8) makes the door's (start,end) always well-ordered.
8. `SYS_INTERRUPT_BIND`/`SYS_IRQ_ACK`/`SYS_IRQ_CONTROL`/`MSI_BIND` --
   singleton-line rule, irq 0/MAX bounds, badge-0 refusals, dead-edge
   fail-closed, dead-binding reap before CAP_SPACE, claim-scoped
   ownership, live-authority ack gates, MSI-band vector arm, masked-
   install; abi.rs: ORPHANED_MSI_ROUTES + PENDING_IRQ_DELIVERIES
   bounded pushes counted+reported (never silently dropped); cap-16
   vecs vs BOUND_INTERRUPTS_MAX=16 cannot overflow.
9. `SYS_VIRTIO_*` + DMA doors -- translate-before-arm (F-VIRT-1-1),
   per-queue extent proofs (16q / 6+2q / 6+8q saturating-bounded),
   record-dies-with-enable unwinds (F-VIRT-REV-1-3), fused
   CAP_SPACE -> VIRTIO_DEVICES DMA_UNMAP hold (F-39-2-A) + redundant
   invalidate kept non-gating (F-DMA-3), write_bar16 discards are
   documented best-effort unwinds only.
10. `sys_policy_inject` -- Policy WRITE authority + Tcb-WRITE target +
    isolation + wire-tid consistency + priority-before-budget order
    (F-SYS-POLICY-02) + incarnation rechecks across lock drops.
11. `SYS_TCB_MIGRATE` target_cpu valid+online gates; SYS_PRINT len<=4096
    chunked copy_from_user; SYS_RETYPE count bound via
    validate_retype_request + checked_mul total_size; SYS_WAIT r15!=0
    loud refusal (F-IPC-1-13); dispatch `syscall_frame` clear `let _ =`
    dies with the TCB.
12. `SYS_VSPACE_MAP_ANON` -- `expect("phys + direct-map offset
    overflows")` (:7134) is PMM-bounded unreachable (phys comes from
    PMM alloc); classified LATENT/HARDENING (defensive-refusal
    candidate), NOT minted.

## Latent / hardening candidates (documented, NOT minted)

- C1: the :7134 expect above -- replace with a graceful refusal if a
  future PMM ever yields phys near the direct-map ceiling.
- C2: `SYS_FRAME_UNMAP/PROTECT` early-return on ShootdownFailed leaves
  earlier mappings already unmapped/re-protected (partial-commit
  semantics on a full-frame request) -- caller-visible only as a bare
  u64::MAX error; a per-mapping result vector would be tighter.
- C3: `SYS_TCB_SET_IPC_BUFFER` `let _ = mem::replace` drops the old
  binding silently -- correct under the blocked-gate, but an unbind
  trace on a busy buffer would aid postmortems.

## Record surfaces

- This doc: `docs/tracku/AUDIT_GUESTCTL.md`
- Ledger: `docs/tracku/AUDIT_FINDINGS.md` `### w25-audit-guestctl
  findings` (F-GC-1, F-GC-2 rows, `| fix lane pending | OPEN |`)
- Pin: `kernel/tests/r01a-host/src/r_w25_audit_guestctl.rs` +
  `pub mod r_w25_audit_guestctl;` (lib.rs END decl, MODS seat
  `r_w25_aio` < it < `r_w25_blk_write_path`, ROWS seat
  `| w25-audit-capspace |` < it < `| w25-audit-iommu2 |`)
- TRACK-U: +1 END row `| w25-audit-guestctl |`
- `.gitignore`: `!kernel/logs/w25-audit-guestctl/**/*.{log,txt}` +
  unbraced twins + sidecar negation
- Evidence: `kernel/logs/w25-audit-guestctl/` ; sidecar
  `kernel/logs/solo-integration/w25-audit-guestctl.cmd.txt`

## Gates

`cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=/tmp/w25-audit-guestctl CARGO_TARGET_DIR=/tmp/cargo-target-w25-audit-guestctl cargo test --manifest-path /tmp/w25-audit-guestctl/kernel/tests/r01a-host/Cargo.toml --lib r_w25_audit_guestctl -- --test-threads=4`

(bookkeeping green, 2 defect pins red-by-design) + `rustfmt --edition
2021` own pin only + marker scan + US-ASCII -- verbatim tails in the
sidecar. Remote CI ambient-red -- classified vs siblings.

## Disposition addendum (gc1-trace-heal, 18/11/2026)

F-GC-1 closed by the heal lane `fix/w1-gc1-trace-duplicate`: the
duplicate PENDING_AFTER_SET emission is removed (exactly one event per
delivered send). Records re-aims and gates: `docs/tracku/FIX_W25_GC1_TRACE.md`.
F-GC-2 remains OPEN (live-IOPB disarm on revoke).
