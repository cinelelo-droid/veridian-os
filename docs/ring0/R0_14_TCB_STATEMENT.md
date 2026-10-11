# VeridianOS — R0.14 Ring-0 TCB statement (Phase 42.2)

**Status:** PUBLISHED — Phase 42.2 (lane `p42/2-tcb`).

**Authority:** `PLAN-PHASE42.md` row 42.2 verbatim + rulings P42-R1..R8
(binding). Accounting conventions: `docs/ring0/RING0_COMPONENT_INVENTORY.md`
(cluster classes + the 39.4-removal / 41-inv recount tails),
`docs/ring0/UNSAFE_INVENTORY.md` (the declared lexical method + the
honesty sentence), `docs/ring0/THREAT_MODEL.md` (the boundary this TCB
serves). The roadmap row's device whitelist is quoted verbatim in §4.

**Base:** `hoplite/parion-f1e092d0` — this lane's tree is `p42/2-tcb`
rebased onto `b6dfa430` ("merge p39/corr-2: F-39-2-A SLPT retention +
F-39-2-B wrap checked-add"). The branch was cut at `0da5006c` ("merge
p42/1-gate-audit"); the 39.2-corr merge landed mid-lane between the cut
and the push, so every number in §2/§3 was **re-derived again on the
rebased tree** — never carried from the plan's snapshot, and never left
at the cut's. The exact commands live in the sidecar
(`kernel/logs/solo-integration/r42-2-tcb.cmd.txt`); the `r42_2` pins
re-derive them in-suite.

## 1. The counting convention (stated verbatim — the numbers re-derive, never trust)

| measure | command |
| --- | --- |
| `.rs` files | `find kernel/src -name '*.rs' \| wc -l` |
| LoC | `find kernel/src -name '*.rs' -exec cat {} + \| wc -l` (newline count — every `.rs` at HEAD ends with `'\n'`) |
| lexical unsafe | `grep -cE 'unsafe fn\|unsafe \\{\|unsafe impl'` summed over the file set — the inventory's declared lexical class (`unsafe fn` + `unsafe {`, `UNSAFE_INVENTORY` :63) **plus `unsafe impl`** per the plan row's stated convention |
| `asm!` | `grep -c 'asm!'` summed over the file set (count of lines containing `asm!`) |

**The honesty sentence, carried verbatim:**

> "Contagem lexical não equivale a blocos únicos nem a segurança."
> (`UNSAFE_INVENTORY` :10)

A lexical count is neither unique-blocks nor safety. These numbers bound
the audit surface; they assert nothing about the correctness of any
single site. The lone `unsafe impl` site at HEAD is
`kernel/src/framebuffer.rs:110` (`unsafe impl Send for FramebufferConsole`)
— included because the stated convention names `unsafe impl`; under the
bare `unsafe fn`/`unsafe {` class the total reads 555.

## 2. Headline counts — at this lane's HEAD vs the plan's snapshot

| measure | plan snapshot @ `cf70cc10` | this lane's tree (base `b6dfa430`) | drift |
| --- | ---: | ---: | ---: |
| `kernel/src` `.rs` files | 248 | **247** | −1 |
| `kernel/src` LoC | 140,384 | **148,753** | **+8,369** | <!-- Re-aim (merge mm-rrc): cells re-derived at merged tip -->
| lexical unsafe sites | 556 | **574** | +18 |
| `asm!` invocations | 132 | **138** | +6 |

**Drift explained verbatim:** the +3,838 LoC lands in twenty-two
hops, all recorded. (i) +38 — `41-corr` `ee96da7a` ("F-40-1-5 —
**Drift explained verbatim:** the +3,854 LoC lands in twenty-two
hops, all recorded. (i) +38 — `41-corr` `ee96da7a` ("F-40-1-5 —
`SYS_VIRTIO_DMA_UNMAP` success path retires the recorded
`entry.window`"), landed between the plan's base and this lane's cut:
`syscall/mod.rs` +13/−1 (net +12) and `virtio/handoff.rs` +27. (ii) +162
— the 39.2-corr merge `b6dfa430` ("F-39-2-A SLPT retention +
F-39-2-B wrap checked-add") **landed mid-lane** between the cut and the
push: `cap/space.rs` +99, `iommu/mod.rs` +28, `syscall/mod.rs` +35.
(iii) +52 — `a-i1-corr` (the audit-init-1 corrective): `cap/space.rs`
+27, `sched/scheduler.rs` +10, `syscall/mod.rs` +15 (the unbind-all
sweep, the dying-target bind guard, and the plural-capture buffer; the
rest of the lane is init-side) — the 42.2 statement's 140,584 carried
to 140,636. (iv) +43 — `i1-corr2` (the i-rev-1 corrective):
`sched/scheduler.rs` +35, `syscall/mod.rs` +8 (the
`was_dying || pending_exit_recorded` conditional restore, the
pending-exit release on erase, the reader, and the in-hold tid
re-verify) — 140,636 carried to 140,679. (v) +39 — `a-v1-corr`
(the audit-vfs-1 corrective): `syscall/helpers.rs` +34,
`syscall/mod.rs` +5 (the `narrow_reply_caps` SEND-only reply mint
and its SYS_REPLY_RECV call site) — 140,679 carried to 140,718.
(vi) +48 — `i2-corr` (the i-rev-2 corrective): `sched/scheduler.rs`
+41, `syscall/mod.rs` +7 (the committed-flag discipline —
`mark_dying_commit_pending_exit` flips `dying` and the record's
`committed` bit under one THREADS hold, the `pending_exit_committed`
reader, the `(idx, vspace, committed)` triple rows, and the
mark-site comment) — 140,718 carried to 140,766. (vii) +94 —
`a-cap-corr` (the audit-cap-1 corrective): `cap/space.rs` +60,
`syscall/helpers.rs` +31, `cap/untyped.rs` +3 (the owner-or-REVOKE
share gate on both gmem doors, the per-type `narrow_reply_caps` mask
Endpoint|Notification → ∩{WRITE} + drop-on-refusal, and the notes
sweep — dead CDT disjunct, typed stale-gen refusal, free-before-
clear, curated claim masks, funnel-parity comments) — 140,766
carried to 140,860. (viii) +137 —
`cap-r1-corr` (the cap-rev-1 corrective): `cap/space.rs` +186 net,
`syscall/helpers.rs` −55 net, `syscall/mod.rs` +6 net (the reply
narrowing moved into the deposit — `reply_leg_delivered_cap` +
`IpcDepositLeg`/`ipc_reply_deposit_and_commit` with the resident
cap's GRANT gate unchanged; `free_frame_object` mirrored on the
untyped sibling + `frames_pinned`; `narrow_reply_caps` deleted
from helpers) — 140,860 carried to 140,997. (ix) +513 —
`a-sch-corr` (the audit-sched-1 corrective): `ipc/endpoint.rs`
+189, `sched/scheduler.rs` +116, `cap/space.rs` +95,
`ipc/notification.rs` +63, `sched/tcb.rs` +31, `syscall/mod.rs`
+12, `syscall/abi.rs` +7 (the unconditional `ready_pri` record +
`blocked_on: Option<BlockedOn>` identity binding, the
identity-gated purge, foreign-bound refusal, deadline disarm on
commit, delete-before-consume, `SYS_ERR_IPC_CANCELLED`, sentinel
`usize::MAX`) — 140,997 carried to 141,510. (x) +373 — `a-mem-corr` (the audit-mem-1
corrective): `mm/` +231 (`vmm.rs` +158, `usercopy.rs` +38,
`pmm.rs` +19, `mod.rs` +10, `address.rs` +6), `syscall/` +116
(`mod.rs` +108, `helpers.rs` +8), `cap/space.rs` +11,
`component/consumer.rs` +8, `loader/mod.rs` +7 (the stored-root
door gates + `unmap_page_expect`, the leaf-flagged direct-map
copy, `DetectorOffline`, the tombstone-first destroy, the
spawn-time + roottask VSpace registrations, the running-root
exemptions) — 141,510 carried to 141,883. (xi) +296 — `sch-r1-corr`
(the sch-rev-1 corrective): `ipc/` +216 (`endpoint.rs` +147,
`notification.rs` +69), `sched/` +46 (`scheduler.rs` +33, `tcb.rs`
+11, `mod.rs` +2), `arch/x86_64/interrupts.rs` +23, `cap/space.rs`
+11 (the append-side cursor identity gates + refuse-and-scan
anchors, pi-order skip-not-stop, fault-forward commit routing,
committed-state cancel gates, and the wait-instance `ipc_block_seq`
purge tuples) — 141,883 carried to 142,179. (xii) +367 —
`a-virt-corr` (the audit-virt-1 corrective): `syscall/` +124
(`mod.rs` — check→translate→arm SETUP_QUEUE rewrite, SET_STATUS
FEATURES_OK echo leg, latch-after-verdict reorder, per-door
`bar_len` plumbing), `iommu/` +47 (`verify_iova_translation`, the
quad probe tuple), `virtio/` +196 (`transport.rs` +63,
`handoff.rs` +58, `queue/packed/chain.rs` +60, `queue/ring.rs`
+7, `queue/chain.rs` +4, `boot_selftest.rs` +4 — the grant-bound
`checked_mmio_addr`, cap validation, per-position wrap, indirect
`check_metadata`, heapsort sweep, `cap_len` honoring) — 142,179
carried to 142,546. (xiii) +525 — `mem-r1-corr` (the mem-rev-1
corrective): `mm/` +237, `syscall/` +113, `arch/` +90, `sched/`
+45, `cap/space.rs` +20, `component/` +15, `loader/` +3,
`iommu/` +2 (the VSpace incarnation/generation plumbing —
`(root, generation)` records, tombstones, doors, bound-TCB
grants — the CAP_SPACE-held consult+walk on TCB_CONFIGURE /
MAP_FRAME-decoded / release_provisioned_user_stack, the
DetectorOffline parked-free degrade, the honored frees) —
142,546 carried to 143,071. (xiv) +144 —
`a-arch-corr` (the audit-arch-1 corrective): `arch/x86_64/` +74
(`interrupts.rs` +24, `ioapic.rs` +21, `context.rs` +15, `smp.rs` +10,
`svm.rs` +5, `timer.rs` −1 — AP init reordered TSS→GDT→syscall,
`set_ts`, the all-slot usercopy scan, the Faulted park arm, the
`IOAPIC_LOCK` serialization, CLGI, the phantom IRQ1 deleted),
`sched/scheduler.rs` +31 (same-CPU FPU guard + switch-out flush),
`mm/usercopy.rs` +39 (per-level U/S + leaf WRITABLE) — 143,071
carried to 143,215. (xv) +162 — `virt-r1-corr` (the
virt-rev-1 corrective): `syscall/` +132 (`mod.rs` +132),
`iommu/` +27 (`mod.rs` +27), `virtio/` +3 (`boot_selftest.rs` +3)
— the SETUP_QUEUE arm's CAP_SPACE umbrella (F-VIRT-REV-1-1), the
per-IOVA extent probe (F-VIRT-REV-1-2), the armed-record retire on
post-enable failure + the typed refusals (F-VIRT-REV-1-3/-4), the
different-queue arm refusal + the NOTIFY armed-record gate
(F-VIRT-REV-1-5/-6), the claim grant's honest tail
(F-VIRT-REV-1-7), and the F-VIRT-REV-1-8 narrowness note — 143,215
carried to 143,377. (xvi) +139 — `arch-r1-corr` (the arch-rev-1
corrective): `arch/` +120 (`interrupts` +82 — the six newly-wired
ring-3 doors + kernel-only comments; `syscall` +32 — the two fastpath
owner-flush mirrors; `ioapic` +4 — file-private regsel primitives +
doc; `context` +2 — the honest `set_ts` options) and `sched/` +19
(`scheduler` +19 — the delete-time all-queue `fpu_owner` sweep + the
claim-precision comment) — 143,377 carried to 143,516. (xvii) +209 —
`a-boot-corr` (the audit-boot-1 corrective): `mm/` +175
(`mod` +36 — `finalize_identity_teardown` lifted out of `mm::init` +
the >4 GiB two-phase import; `pmm` +114 — the gated identity arm,
the overlap assert + fail-closed verify; `vmm` +19 — the direct-map
extent publication; `address` +6 — `IDENTITY_WINDOW_TOP`),
`framebuffer` +18 (the F-BOOT-1-7 contract assert), `acpi` +10
(the bounded `phys_slice`), `main` +6 (the call-sequence + BOOT_INFO
alias routing), `syscall/` +0 — twelve findings closed incl. the
HANDOFF_STUB switch page and the bounded handoff allocs (the
`paging.rs` bounded-PT-frames half lives bootloader-side, outside
this `kernel/src` tally); −1 unsafe (the two
step-4.5 teardown blocks fold into one) — 143,516 carried to
143,725. (xviii) +245 — `a-ulib-corr` (the audit-ulib-1
corrective): `syscall/` +245 (`mod.rs` +245 — the F-ULIB-1-1
badge-provenance arms: `ipc_badge`-stamped pending installs and
struct writes, the two former rax-only arms grown into full
`write_recv_output` copyouts, the chained-block wake's pending
consume, and the reply leg's deliverable-count narrowing + r14
struct report; +1 unsafe — the reply-leg plan closure's
`unsafe {}` frame read) — 143,725 carried to 143,970 (the lane cut
pre-boot-merge at 143,622 — merge-chronology renumbered). (xix) +126
— `a-comp-corr` (the audit-comp-1 corrective): `component/` +109
(`consumer` +109 — the spawn-internal unwind + the caller-side
generation re-derivation + the F-16 vacuity doc) and `platform/`
+17 (`broker` +11 — the symmetric attachment pair; `ownership` +6
— the named lock edge) — 143,970 carried to 144,096 (the lane cut
pre-ulib-merge at 143,642 — merge-chronology renumbered). (xx) +3 —
`boot-r1-corr` (the boot-rev-1 corrective): `framebuffer` +3 — the
F-BOOT-REV-1-1 checked-mul mirror bound (a u32-space product
reaching ≈2^66 refuses instead of wrapping; the loader-side checked
chain + the u32-geometry gate live in `bootloader/src`, outside this
`kernel/src` tally) — 144,096 carried to 144,099. (xxi) +50 —
`comp-r1-corr` (the comp-rev-1 corrective): `component/consumer` +31
(the shared `teardown_booted_component`/`rollback_spawned`
extraction + the two push-arm routes through it),
`platform/broker` +17 (the `attachment_epoch` retire beside the
provision dissolve + the `previous_epoch` save/restore + the
four-door field docs), `platform/broker/authority` +2 (the
four-door `DeviceAttachmentToken` contract doc) — 144,099 carried
to 144,149. (xxii) +66 −2
`unsafe` — `ulib-r1-corr` (the ulib-rev-1 corrective): `syscall/mod.rs`
+66 net (the six grown `reply_recv` copyout arms now propagate
`SYS_ERR_IPC_COPYOUT` on `write_recv_output` Err — the chained arm's
peer bookkeeping hoists before the copyout per the sibling order;
the provably-dead `tx_migrating` arm and its tuple leg are deleted;
the dead non-CALL reply arm's stale fields align to the CALL twin
and the `deliverable` narrowing collapses to the uniform r14 bound;
Site-A's endpoint-gone leg normalizes to `u64::MAX`) — 144,149
carried to 144,215 (merge-chronology renumbered — the lane cut
pre-comp-r1-merge at 144,099). Hops (i)–(ix)
and (xi)–(xiii) and (xv) carry no `unsafe`/`asm!` delta — the counts
reproduce exactly; hop (x) carries the first unsafe delta (+1 —
`unmap_page_expect`'s `unsafe {}` walk block, mm `vmm` 20→21) and
no asm delta; hop (xiv) carries +1 unsafe +1 `asm!`
(`context::set_ts`); hop (xvi) carries +2 unsafe +0 `asm!` (the two
fastpath `unsafe {}` `fpu_save` blocks, arch `x86_64/syscall`
10→12); hop (xvii) carries −1 unsafe +0 `asm!` (the two-block
teardown fold, mm `mod` 3→2); hop (xviii) carries +1 unsafe +0
`asm!` (the reply-leg plan closure's frame read, syscall `mod`
36→37); hop (xix) carries no `unsafe`/`asm!` delta (the spawn
unwind + the attachment-pair + the doc-only findings are
`forbid(unsafe_code)`-rooted); hop (xx) carries no `unsafe`/`asm!`
delta (the checked-mul mirror adds no `unsafe` site — the assert
keeps its single fail-closed arm); hop (xxi) carries no
`unsafe`/`asm!` delta (the fixes live inside
`forbid(unsafe_code)`-rooted consumer/broker/authority); hop (xxii)
carries −2 unsafe +0 `asm!` (the dead `tx_migrating` arm's raw-rax
resume and Site-A's raw-rax endpoint-gone leg retire, syscall `mod`
37→35); hop (xxiii) carries +0 unsafe +0 `asm!` (the a-sys-corr
fixes — `try_from` door decodes, r14=0 delivery writes, Option
io-range occupancy — are all `forbid(unsafe_code)`-rooted); hop
(xxiv) carries +1 unsafe +0 `asm!` (the F-IPC-1-11 reply-leg door's
`unsafe {}` frame reads inside the gen+state hold, syscall `mod`
35→37). (xxiii) +115 — `a-sys-corr` (the
audit-syscall-1 corrective): `syscall/mod.rs` +108 (the seven-door
`try_from`/`gmap_perms_from_bits` decode sweep + RETYPE's size_bits
join, the three r14=0 delivery writes beside F-22-2's r13=0, the
READ_ISR `isr_cfg=None` typed refusal, the Option occupancy record
loop, and their bound comments), `sched/` +5 (`scheduler.rs` +3 —
the flattened rebuild loop, `tcb.rs` +2 — the Option-typed field),
`cap/space.rs` +2 (the Option return type + doc) — 144,215 carried
to 144,330. (xxiv) +421 +1 `unsafe` — `a-ipc-corr` (the
audit-ipc-1 corrective): `syscall/mod` +180 merged (the F-IPC-1-2
eight-site `pending_send_error` consume on every SYS_CALL resume +
the F-IPC-1-11 non-CALL reply refuse + the F-IPC-1-12
migrating-client restore, net over the a-sys-corr arms it
overlays), `arch/x86_64/syscall` +82 (the F-IPC-1-3/-1-4/-1-6
fastpath chained-arm semantics: sender-badge delivery, is_call
pairing, cap-carrying refuse, `reply_thread` revalidation + the
F-IPC-1-5 delivery clears), `sched/scheduler` +86 (the F-IPC-1-1
suspend-window refusal + post-hold unlink + the F-IPC-1-7
`fault_reply_thread` parity + the F-IPC-1-8/-1-10 cancel-flag
clears), `ipc/endpoint` +45 + `ipc/notification` +16 (the
F-IPC-1-9 gated head advances + the Suspended/cancelled waiter
refusals), `arch/x86_64/interrupts` +12 (the F-IPC-1-7 queued
fault-forward unlink + the F-IPC-1-13 badge provenance doc) —
144,330 carried to 144,751 (merge-chronology renumbered — the
lane cut pre-sys-merge at 144,512/561). (xxv) +12 — `ipc-r1-corr`
(the ipc-rev-1 corrective): `arch/x86_64/syscall` +12 (the
F-IPC-REV-1-1 fastpath chained-pick `gen + state == BlockedOnSend`
revalidation + its bound comment) — 144,751 carried to 144,763.
Hop (xxv) carries +0 unsafe +0 `asm!` (the revalidation is a
safe-code `.filter` arm beside the existing callsite).
lane cut pre-sys-merge at 144,512/561). (xxv) +325 +5 `unsafe`
— `a-vmm-corr` (the audit-vmm-1 corrective): `vm` +105 (the
F-VMM-1-1 `GUEST_PHYS_LIMIT` helpers + record-layer bound, the
F-VMM-1-3 typed unwind residue, the F-VMM-1-4 cpu belt, the
F-VMM-1-5 pause fold — +1 `unsafe` for the `pause_consumed`
snapshot read), `cap/space` +42 (the four door bounds + the
all-latch inject rewrite — +3 `unsafe` for the raw-ptr latch
acquisition + held-guard deref), `syscall/mod` +13 (the
cpu_index >= 64 typed refusal), `arch/x86_64/svm` +102 (the
walker belts + PS-leaf descent refusal + live-slot refusal +
lapic base probe — +1 `unsafe` for `unsafe { read_msr }` — +
SAFETY docs + the owned-bits MISC r-m-w), `arch/x86_64/vmx` +63
(the compile-verified twin) — 144,751 carried to 145,088.
(xxvi) +492 +0 `unsafe` +0 `asm!` — `a-tcb-corr` (the
audit-tcb-1 corrective): `sched/scheduler` +298 (the
F-TCB-1-1 drain tuple's gen + `!dying` + `affinity_mask`
consults + `message.generation` stamp, the F-TCB-1-2
configure state gates, the F-TCB-1-3 `dying` typed
refusals on every re-admission path + `pick_next`'s
`!dying` leg + the twelve `expected_generation` entry
points, the F-TCB-1-5 committed-exit refusal family +
the `delete_thread`/`delete_thread_reaping`/
`delete_thread_impl` signature plumbing,
`sched/placement` +8 — the `MigrationMessage.generation`
field, `sched/mod` +0 — the `delete_thread(.., None)`
callers, `sched/pi_selftest` +0 — same),
`cap/space` +44 (the F-TCB-1-4 `bound_thread` idx+gen
record + projectors + generation-exact unbind +
reclaim's gen-exact Tcb arm), `syscall/mod` +117 (the
door-level gen plumbing — `(target_idx, target_gen)`
destructures on every bound call, `Some(target_gen)` to
every mutator, the BIND arms' `(tid, dying,
generation)` in-hold re-verifies + gen-bound records,
MIGRATE's gen tuple + refuse arms, the rules-engine
priority pair), `syscall/helpers` +25 minus the mirror
(the `bound_tcb_thread_idx` occupancy+gen revalidation
tuple + `thread_cspace_root_handle`'s
`expected_generation` param) — 145,088 carried to
145,580. Hop (xxvi) carries +0 `unsafe` +0 `asm!` (the
gates and gen plumbing are all
`forbid(unsafe_code)`-rooted safe code).
(xxvii) +248 — `a-cnode-corr` (the audit-cnode-1 corrective):
`cap/cdt` +39 (the F-CNODE-1-2 generation-preserving `init` + the
F-CNODE-1-6 truncation serial logs + the F-CNODE-1-11 link clears
+ the INVARIANT/doc arms), `cap/space` +184 (the F-CNODE-1-1
derive-under-untyped `source_edge` plumbing + `retype_alloc`
extraction + the F-CNODE-1-3 `pre_watermark`/`abort_retype`/
`clear_registry_object` unwind + the F-CNODE-1-9 move liveness
gates + the F-CNODE-1-4 fb floor-log2 + the F-CNODE-1-12 terminal
refusal + the F-CNODE-1-13 orphan flags + the `test_untyped_cap_edge`
seam), `cap/cnode` +12 (the F-CNODE-1-10 merge bound + the F-CNODE-1-7
typed `Result` insert), `cap/untyped` +9 (the F-CNODE-1-4 page-floor
`AlignmentError` + doc), `cap/capability` +4 (the F-CNODE-1-8 badge
mask + doc) — 145,088 carried to 145,336. Hop (xxvii) carries +0
unsafe +0 `asm!`.
(xxviii) +19 — `cnode-r1-corr` (the REV-CNODE-1 corrective,
F-CNODE-REV-1-1): `cap/space` +19 — the F-CNODE-1-5 documented-dead
comment landed at the three registry twins (`alloc_object`/
`alloc_dma_domain` ×5-line markers + `test_materialize_object::
place`'s ×9 variant naming its different deadness proof — zero code
delta) — 145,828 carried to 145,847. Hop (xxviii) carries +0
`unsafe` +0 `asm!` (comments only).
(xxix) +86 +0 `unsafe` +0 `asm!` — `tcb-r1-corr` (the
REV-TCB-1 corrective): `sched/scheduler` +86 — the
F-TCB-REV-1-1 demote-arm `dying` consult (a marked current
parks `Inactive` — the reaper's collectable shape — and
never re-enters `Ready`), the F-TCB-REV-1-2
`expected_generation` plumbing hoisted into the mutation
holds (`begin_remote_migration` gains the parameter + the
in-hold re-check; `set_affinity`'s three mutation holds
gain the re-check; the demote-path `Some(incumbent_gen)`
and steal `Some(stolen_gen)` captures), and the SAFETY
comment blocks — 145,847 carried to 145,933. Hop (xxix)
carries +0 `unsafe` +0 `asm!`.
(xxx) +489 +6 `unsafe` +2 `asm!` — `a-iommu-corr` (the
audit-iommu-1 corrective): `iommu/mod` +199 (F-1-4 `AlreadyMapped`
consult + F-1-5 staged all-or-nothing alloc-block + F-1-8
`GateIrteLease`/`unprogram_irte_under_lease`/`unwind_attached_device`
internal IRTE unwind + F-1-13 drain-by-record + F-1-16
`try_lock`-bounded quiesce + F-1-9 single-hold armed +
`hardware_programmed` removal), `iommu/intel_vtd` +97 (F-1-7
`slpt_leaf_existing` + F-1-1 total prefix unwind + F-1-11 typed QI
bound + F-1-14 `is_address_in_usable_ram` gate + F-1-15 `invlpg`),
`iommu/amd_vi` +103 (F-1-7 `page_table_leaf_existing` + F-1-1 twin
unwind + F-1-2 `Option<DmaDomainId>` flush + A-6 device-id bound +
F-1-15 `invlpg`), `iommu/intel_encoding` +12 (F-1-6 u16 `cap_nfr`/
`frcd_reg_offset`/`fault_regs` + A-4 bounded `slpt_index`),
`iommu/fault` +8 (u16 `drain_order`), `iommu/selftest` +10 (A-5
unconditional hpa free), `acpi/ivrs` +33 (F-1-12 variable-stride
`ivhd_entry_len`), `acpi/dmar` +8 (F-1-14 RMRR reserved-u16
refuse), `cap/space` +19 (F-1-3 DID-bound `InvalidState` refusal)
— 145,933 carried to 146,422. Hop (xxx) carries +6 `unsafe`
(the two `*_existing` unsafe fns + their deref blocks + the
`invlpg` `unsafe {}` blocks) and +2 `asm!` (the two `invlpg`
sites).
(xxxi) +66 +0 `unsafe` +0 `asm!` — `iommu-r1-corr` (the
REV-IOMMU-1 corrective): `iommu/mod` +55 (F-IOMMU-REV-1-3 typed
`aw resolve` belt log + `alloc-block` residue logs replacing the
`if let Ok(aw)` skip and the two `let _ =` swallows; the
F-IOMMU-REV-1-1 `preserve_irte` plumbing through
`unwind_attached_device` + doc scope) and `iommu/intel_vtd` +11
(the `preserve_irte` parameter on `unprogram_device_context`, the
`if !preserve_irte` IRTE-leg gate, and the doc note) — 146,422
carried to 146,488. Hop (xxxi) carries +0 `unsafe` +0 `asm!`.
(xxxi) +12 — `a-lo-corr` (the audit-leftover-1 corrective,
F-LO-1-1..10 + 9 notes): `loader/elf` +116 (the
`USER_CANONICAL_TOP`-derived bound + whole-extent checked-arith +
`Option` mint + reserved-window exclusion + span/capacity/class
gates), `loader/mod` +21 (hoisted window consts + `initramfs_size`
threading), `loader/inventory` +6 (checked_add), `mm/vmm` +16
(USER-kernel-half belt ×2 + telemetry const alias),
`syscall/abi` +3 (mechanical alias), `component/consumer` +4
(module-root consts), `main` −1 (`mod object;`), `object/` −153
(the dead module deleted — F-LO-1-9) — 146,488 carried to
146,500. Hop (xxxii) carries +0 `unsafe` +0 `asm!` (the gates are
all `forbid(unsafe_code)`-rooted safe code).
(xxxiii) +73 — `a-pci-corr` (the audit-pci-1 corrective,
F-PCI-1-1..5 + 5 notes): `pci/capchain` +20 (F-PCI-1-1's
`EXT_CAP_VISITED_LEN` 1024-entry bitmap + F-PCI-1-2's shared
`status_declares_cap_list`/`standard_cap_link_valid` helpers),
`pci/ecam` +9 (F-PCI-1-2's door Status read + shared gates),
`acpi/mcfg` +14 (F-PCI-1-3's (segment, bus-range) overlap
`InvalidMcfg` refuse), `acpi/dmar` +16 (F-PCI-1-5's scope-envelope
gates: reserved bytes +2/+3, odd length, dev/fn domain),
`main` +14 (F-PCI-1-4's per-slot `armed[index]`/`rom_armed`
verdicts) — 146,500 carried to 146,573. Hop (xxxiii) carries +0
`unsafe` +0 `asm!` (the fixes are all safe Rust — the bitmap is a
plain `[false; N]` const).
(xxxiv) +74 — `a-plat-corr` (the audit-plat-1 corrective,
F-PLAT-1-1..5 + 5 notes): `platform/device_tree` +34
(F-PLAT-1-2's `interrupt_source_synthetic` field + accessor +
`with_synthetic_interrupt_source` builder — the synthetic-marker
mechanism), `platform/wiring` +17 (F-PLAT-1-4's
`topology.cpus.len() > 64` refuse + `[..cpu_count]` dedup window
×2 cfg twins + A-PLAT-1-2's reset-inside-guard reorder),
`platform/iommu_wiring` +8 (F-PLAT-1-2's join mark +
`isa_line_declared` exclusion + F-PLAT-1-3's `Ok(newly)`/
`usize::from` arm), `platform/adapters/acpi_pci_dma` +5
(F-PLAT-1-1's `u16::try_from` → `InvalidIortPciSegment` port),
`platform/broker` +5 (F-PLAT-1-2's `deliver_irq` synthetic gate +
A-PLAT-1-5's bump-before-clear ordering), `cap/space` +5
(F-PLAT-1-2's `declares_msi` synthetic-primary exclusion) —
146,573 carried to 146,647. Hop (xxxiv) carries +0 `unsafe` +0
`asm!` (the fixes are all safe Rust — platform/ roots are
`#![forbid(unsafe_code)]`).
(xxxiv) +23 — `pci-r1-corr` (the review-pci-1 corrective,
F-PCI-REV-1-1..2): `acpi/dmar` +12 (F-PCI-REV-1-1's scope-type
arm — the dev/fn `PciBdf`-domain hop gate moved INSIDE
`matches!(scope_type, ENDPOINT | BRIDGE)`; unknown/future scope
types keep the record and skip path interpretation, matching the
richer adapters' "do not interpret path"), `platform/iommu_wiring`
+11 (F-PCI-REV-1-2's pair-level refusal — `lo == 0 ||
masks[i + 1] == 0` → `None` → `BarUnsized`, never a fabricated
extent) — 146,573 carried to 146,596. Hop (xxxiv) carries +0
`unsafe` +0 `asm!` (both arms are `forbid(unsafe_code)`-rooted
safe code).
(xxxv) +91 — `plat-wire-r1-corr` (the review-plat-wire-1
corrective, F-PLAT-WIRE-REV-1-1..4): `platform/device_tree`
+67 (F-1's `list_malformed` carrier on `PciMsiCapabilityEvidence`
+ the sticky merge union + the merge-only `author_msi_capability`
stamp door; F-2's merge-before-mutate reorder on both author
arms; F-3's `record.as_pci() != Some(source_bdf)` binding inside
`msi_evidence_covers`), `platform/iommu_wiring` +13 (the malformed
arm stamps its pre-break offsets through `author_msi_capability`
and returns `MalformedList` regardless of what was observed),
`cap/space` +11 (`declares_msi`'s evidence arms refuse
`list_malformed` wholesale + the record-bdf covers binding) —
147,380 carried to 147,471. Hop (xxxv) carries +0 `unsafe` +0
`asm!` (all arms are `forbid(unsafe_code)`-rooted safe code).
(xxxvi) +153 — `plat-wire-2` (the plat-wire-1 boundary's wholesale
MSI-evidence leg): `kernel/src/main` +97 (`collect_endpoint_msi_probes`'
s wholesale tail — every enumerated `PciDevice` contributes an
`EndpointMsiProbe` after the DMAR-scope probes, deduped by BDF,
`PciBdf::new`-gated and `MAX_MSI_PROBES`-bounded — plus the
`probes=N graduated=M degraded=K` journal summary),
`platform/wiring` +41 (the `msi_author_bdfs` union helper — DMAR
scope order first, wholesale-only probes appended — and the
endpoint_msi/journal docs), `platform/iommu_wiring` +14
(`MAX_MSI_VERDICTS` = `MAX_MSI_PROBES + MAX_IRQ_PROBES` union bound
+ probe/author docs) — 147,471 carried to 147,624. Hop (xxxvi)
carries +0 `unsafe` +0 `asm!` (platform/ roots are
`#![forbid(unsafe_code)]`; the main.rs leg is safe iterator code).

(xxxvii) +271 — `a-mm-corr` (the audit-mm-1 corrective): `mm/vmm` +135
(the F-MM-1-1 affinity fold — `update_vspace_affinity` and the
`CREATED_VSPACES` mirror deleted, `destroy_vspace` consults
`tlb::vspace_recorded_live`; F-MM-1-2 chunked mmio install +
broadcast flush; F-MM-1-3 PDPT `pte_huge` refuse; F-MM-1-4 telemetry
`NO_EXECUTE`; F-MM-1-8 `reprotect_page_expect` single-hold;
F-MM-1-9 gen-0 destroy gate), `mm/tlb` +89 + `mm/tlb_targets` +14
(`vspace_recorded_live` + `flush_kernel_mappings_batched` +
`shared_kernel_shootdown_targets`), `mm/usercopy` +29
(`inspection_all_levels_user` every-level parity + the partial-prefix
contract doc), `syscall/mod` +10 (MAP_ANON `!FRAME_MAP_KNOWN_BITS`
refusal + `MAX_MAPPINGS`-derived arrays + single-hold PROTECT),
`cap/space` +2 (`MAX_MAPPINGS` `pub(crate)` + bound doc),
`sched/scheduler` −6 (`old_vspace` field + capture retired),
`arch/x86_64/syscall` −2 (the two fastpath affinity calls retired)
— 147,854 carried to 148,125. Hop (xxxvii) carries +1 `unsafe` +0
`asm!` (`reprotect_page_expect`'s `unsafe {}` walk block, mm `vmm`
21→22).

(xxxviii) +41 — `a-class-corr` (the audit-class-1 corrective):
`syscall/mod` +19 (F-CLASS-1-1 Phase-1 generation capture + the
Phase-3 incarnation gate; F-CLASS-1-2 `record_window` verdict
propagated with map + retention unwind; `MAX_IO_RANGES` /
`MAX_MSG_WORDS` consumers), `cap/space` +11 (`dying_mirror` stores at
every `latch.dying` write + `MAX_IO_RANGES` reader), `vm` +5
(F-CLASS-1-3 `dying_mirror` field + kick fallback; F-CLASS-1-6
symbol citation), `sched/tcb` +3 (`MAX_IO_RANGES`), `ipc/message` +3
(`MAX_MSG_WORDS`) — 148,125 carried to 148,166 (cluster rows:
`syscall/` 9,006→9,025, `cap/` 12,599→12,610, `sched/` 7,368→7,371,
`ipc/` 1,684→1,687, top-level 5,604→5,609). Hop (xxxviii) carries
+0 `unsafe` +0 `asm!`.

(xxxix) +72 — `a-class-rev-corr` (the rev-class-1 corrective):
`syscall/mod` +36 (R-CLASS-REV-1-2's `IOPORT_RECOMPUTE_ATTEMPTS`
restart + Phase-3 live-root + epoch gates; R-CLASS-REV-1-1's
identity comments), `cap/space` +20 (`CAP_MUTATION_EPOCH` static +
accessors), `cap/cnode` +7 (epoch seals inside `insert`/`remove`),
`sched/tcb` +9 (`set_cspace` swap-clear + doc) — 148,166 carried to
148,238 (cluster rows: `syscall/` 9,025→9,061, `sched/` 7,371→7,381,
`cap/` 12,610→12,636). Hop (xxxix) carries +0 `unsafe` +0 `asm!`.

(xl) +114 — `a-mm-rev-corr` (the mm-rev-1 corrective): `mm/vmm` +72
(R-MM-REV-1-2 `map_mmio_region` Result+rollback+refuse arm —
`root_phys`/`leaf_differs` accessors; R-MM-REV-1-1 census basis),
`pci/ecam` +34 (R-MM-REV-1-1 `map_ecam_page` leaf-change gate +
acknowledged `flush_kernel_mappings_batched` shootdown + rollback),
`virtio/boot_selftest` +8 (the two `map_mmio_region` callers now
match on the Result) — 148,238 carried to 148,352 (cluster rows:
`mm/` 5,768→5,840, `pci/` 1,227→1,261, `virtio/` 15,261→15,269).
Hop (xl) carries +3 `unsafe` +3 `asm!` — 571→574 / 135→138
(two `invlpg` rollback blocks in vmm + one in ecam).

+(xli) +78 — `a-mm-rrc-corr` (the mm-rrc-rev-1 corrective):
`mm/vmm` +30 (R-MM-RRC-1-1 ACCESSED/DIRTY-masked
`leaf_differs`; R-MM-RRC-1-4 full-rollback `map_mmio_region` +
the `rollback_mmio_installs` helper — the old inline rollback
legs moved, so `unsafe`/`asm!` nets zero), `pci/ecam` +11
(R-MM-RRC-1-2 edit-lock held end-to-end; R-MM-RRC-1-3
`read_config_dump`/`door_msix_cap_offset` return `Result`),
`pci/mod` +8 (`PciError::EcamTransient`), `pci/capchain` +10
(the `?`-propagated door walks + doc), `cap/space` +6 (the
`msix_cap_offset` arm propagates `ClaimError`),
`virtio/boot_selftest` +10 (callers match the `Result`),
`main` +3 — 148,352 carried to 148,430 (cluster rows: `mm/`
5,840→5,870, `pci/` 1,261→1,290, `cap/` 12,636→12,642,
`virtio/` 15,269→15,279, top-level 5,609→5,612). Hop (xli)
carries +0 `unsafe` +0 `asm!`.

## 3. Per-cluster breakdown (the 39.4-refresh convention)

<!-- Positional-cell contract (corr-w25-lsr-rev1, F-LSR-REV-1): the
     LoC cells of the `loader/`, `component/`, `cap/` and `syscall/`
     rows are parsed positionally by host-side defect pins
     (`row.split('|').nth(3)` -> bare u64). Keep those four cells BARE
     numerics: `N <!-- Re-aim (...) -->` form means the number leads
     its own cell and the provenance comment rides in a LATER cell
     (the composition/provenance cell, newest first) -- never
     `<!-- Re-aim (...) --> N` inside the LoC cell, which panics the
     parsers InvalidDigit. Other cluster rows' cells are free-form. -->

| cluster | files | LoC | unsafe | asm | composition |
| --- | ---: | ---: | ---: | ---: | --- |
| `arch/` (incl. `x86_64/`, `x86_64/hypervisor/`) | 25 | <!-- Re-aim (merge-corr-w25-cur-rev integrator): fused-tip recount -- arch/ 20,185 -> 20,231 (+46 pending unre-aimed legs since last fused cell: fix-tlb/arch legs + corr-cur no-arch delta) --> <!-- Re-aim (merge-fix-irq-ipi integrator): 20,305 -> 20,578 / unsafe 325 -> 329 / asm 94 (F-IRQ-1..10 arch heal legs: smp/idt/interrupts/ioapic/timer fused at merged tip) --> <!-- Re-aim (merge-fix-loader-spawn integrator): 20,578 -> 20,576 (arch heal legs fused at merged tip) --> <!-- Re-aim (merge-fix-fault-entry integrator): 20,576 -> 20,754 (F-FE heal legs fused at merged tip), unsafe 329 -> 327 --> <!-- Re-aim (merge-corr-w25-ipc-pairing): 21,617 -> 21,633 (+16 arch/x86_64/syscall.rs fastpath gate leg) --> <!-- Re-aim (corr-w25-lsr-doccell): 20,754 -> 21,617 live dir_loc recount at corr tip d298fd295 --> <!-- Re-aim (merge-corr-w25-vmx-rip-order): 21,633 -> 21,661 (+28 arch/x86_64 vmx.rs+vmxrun.rs rip-order heals) --> **21,661** | <!-- Re-aim (corr-w25-lsr-doccell): 327 -> 436 --> **436** | <!-- Re-aim (corr-w25-lsr-doccell): 94 -> 112 --> **112** | <!-- Re-aim (merge-w25-fix-ipc-signal-wake integrator): fused-tip recount -- arch/ 20,180 -> 20,185 (+5 interrupts.rs fault-forward gen-carry leg) --> <!-- Re-aim (merge-corr-w25-audit-mega2 integrator): fused-tip recount -- arch/ 20,164 -> 20,180 (+16 corr-corr-vu interrupts.rs heal legs fused at merged tip) --> <!-- Re-aim (corr-w25-audit-mega2): fused-tip recount -- arch/ 18,363 -> 20,164, unsafe{ 336 -> 320, asm 89 -> 91 (mega2 +37 SAFETY-comment/svm-removal legs fused with pending unre-aimed legs since the last fused cell) --> <!-- Re-aim (sweep-w16-census): arch/ 18,198 -> 18,363 (+165), unsafe 332 -> 336 -- fused-tip recount at sweep head --> <!--  <!-- Re-aim (merge-w13-guest-oom union): 18,187 -> 18,198 -- fused-tip recount (ipc-fase4 + w13-self-ipi + w13-guest-oom legs) -->Re-aim (w13-guest-oom): +6 arch/ LoC -- vmx.rs pd-ps leaf-refused print + fmt normalization at lane tip --> splits in §3.1 <!-- Re-aim (sweep-w13-post-merge): arch/ cell re-aimed to verbatim recount 18,181 — w10-guest-tick landed +16 on vmxrun.rs, not the claimed +17/18,182; that chain's note + fase3's moved out of the unsafe cell so the table parses --> <!-- Re-aim (w10-guest-tick): +16 — vmxrun.rs vm_entry_intr_info ty-encoding (NMI/HW-exc/ext-int map) fused at merged tip 18,165 -> 18,181 --> <!-- Re-aim (merge-corr-ipc-fase3): live recount 18,165 --> <!-- Re-aim (merge-corr-w9-native-halt-console): 18,026 -> 18,150 (+124 — exp-irq idt.rs stub/arm legs fused at merged tip) --> <!-- Re-aim (merge-w9-native-halt-console): 17,846 -> 18,026 (+180 — impl vmx 0x4404/0x4406 capture + vmxrun inject/whitelist/timer legs fused at merged tip), unsafe 328 -> 332 (+4) --> <!-- Re-aim (w9-native-halt-console): +180 LoC / +4 unsafe — vmx 0x4404/0x4406 capture + vmxrun inject/whitelist/timer legs --> <!-- Re-aim (merge-corr-w9-iommu-nested-shadow): 17,825 -> 17,846 (+21 — exp-revoke + ipc-fase1 arch legs fused at merged tip) --> <!-- Re-aim (merge-corr-ipc-fase1): cluster/total cells re-derived at merged tip — ipc-fase1 chain fused --> <!-- Re-aim (corr-w8-sparse-init-null): 17,808 -> 17,825 (+17 — unioned EFER arm forward+re-derive in vmx.rs), unsafe 326 -> 328 (+2) --> <!-- Re-aim (w7-linux-guest-init): 17,633 -> 17,791 (+158 — vmx.rs +84 / vmxrun.rs +74 linux-guest-init legs), unsafe 313 -> 325 (+12) --> <!-- Re-aim (w8-sparse-init-null): +172 LoC / +15 unsafe — w7 vmx/vmxrun nested-KVM legs carried (PR #99) + w8 EFER.LMA compose --> <!-- Re-aim (corr-w4-bzimage-consumer): LoC 17,344 -> 17,633 (+289 — w4-bzimage-consumer vmx/vmxrun/vm legs fused at merged tip + corr F-W4BZ-REV-4/5 legs), unsafe 299 -> 313, asm 89 --> <!-- Re-aim (merge-w2-sharedframe-d1+sregs): cells re-derived at merged tip --> <!-- Re-aim (corr-w7-linux-guest-init): 17,791 -> 17,808 (+17 — F-W7LGI-REV-3 EFER LMA-compose arm + both sync callsites in vmx.rs), unsafe 325 -> 326 (+1 — the arm's vmread(CR0) unsafe block) --> <!-- Re-aim (merge-w2-vcpu-sregs-72): LoC 17,156 -> 17,344 (+188 — sregs door + image in vm.rs/vmx.rs) --> <!-- Re-aim (merge-w2-vcpu-sregs-72): unsafe 297 -> 299 (vmx.rs sregs apply/sync) --> <!-- Re-aim (merge-w1-vmx-exec-kvm): 16,620 -> 17,156 (+536 — VMX_RUN_GATE BSP-wide mutex + vmxrun.rs new file + smp.rs deadline fix), unsafe 282 -> 297, asm 88 -> 89 --> <!-- Re-aim (w1-reclaim-thread): 16,621 -> 16,620 (−1 — allow(dead_code) attr lifted for kernel threads) --> <!-- Re-aim (exit-status-1): 16,610 -> 16,621 (+11 — park_faulted FAULTED record) --> |||| <!-- Re-aim (merge-corr-exp-irq): fused-tip recount 17,970 (wave1 cell + exp-irq legs) -->
| `mm/` | 10 | <!-- Re-aim (merge-corr-w25-cur-rev integrator): fused-tip recount -- mm/ 6,804 -> 7,178 (+374 fix-tlb-liveness mm/ legs fused at merged tip) --> <!-- Re-aim (merge-fix-irq-ipi integrator): 7,221 -> 7,274 / unsafe 62 -> 63 (F-IRQ-3 unquarantine_tlb_cpu legs in mm/tlb fused at merged tip) --> <!-- Re-aim (merge-fix-w25-vspace-memory integrator): 7,274 -> 7,781 / unsafe 63 -> 69 (F-VS-1..10 mm/ heal legs: vmm+pmm+usercopy+tlb+mod fused at merged tip) --> <!-- Re-aim (corr-w25-lsr-doccell): 7,781 -> 8,193 --> <!-- Re-aim (merge-corr-w25-pmm-freedoc): 8,193 -> 8,199 (+6 mm/pmm.rs free() doc heal) --> **8,199** | <!-- Re-aim (merge-fix-w25-vspace-memory integrator): 63 -> 69 --> <!-- Re-aim (corr-w25-lsr-doccell): 69 -> 80 --> **80** | <!-- Re-aim (corr-w25-lsr-doccell): 20 -> 26 --> 26 | <!-- Re-aim (corr-w25-lsr-doccell): vmm 28/11 -> 31/11, tlb 15/4 -> 19/6, pmm 13/0 -> 17/0, usercopy 3/2 -> 8/6, mod 2/3 -> 3/3 --> `vmm` 31/11, `tlb` 19/6, `pmm` 17/0, `usercopy` 8/6, `mod` 3/3, `frame` 0/0 <!-- Re-aim (merge-corr-w25-audit-mega2 integrator): fused-tip recount -- mm/ 5,982 -> 6,804 (+822; vspace-lifecycle + ucv-aliasing + corr-corr-vu heal legs fused at merged tip), unsafe{ 66 -> 61 --> <!-- Re-aim (merge-corr-ipc-fase1): cluster/total cells re-derived at merged tip — ipc-fase1 chain fused --> <!-- Re-aim (merge-w5-sharedframe-uc-iomem): 5,977 -> 5,982 (+5 — A-D1-7 PAT_LARGE + doc in vmm.rs at merged tip) --> <!-- Re-aim (w4-sharedframe-1gib): 5,897 -> 5,977 (+80 — map_gigantic_page PDPT-PS leaf mint in vmm.rs), unsafe 64 -> 66, asm 19 -> 20 (invlpg) --> <!-- Re-aim (corr-w3-sharedframe-2mib): 5,886 -> 5,897 (+11 — F-W3SF2M-REV-1 user-half split refusal in vmm.rs) --> <!-- Re-aim (merge mm-rrc): cells re-derived at merged tip --> ||||
| `syscall/` | 5 | 12,400 | 51 | 0 |  <!-- Re-aim (corr-w25-lsr-rev1): positional-cell contract restored (F-LSR-REV-1) -- LoC cell re-bared to 12,400, provenance moved after the number --> <!-- Re-aim (merge-corr-w25-ipc-pairing): 12,343 -> 12,400 (+57 syscall/mod.rs displaced-waiter/gen machinery) --> <!-- Re-aim (merge-fix-irq-ipi integrator): 11,879 -> 11,959 (F-IRQ-1 without_interrupts wraps in abi/mod doors fused at merged tip) --> <!-- Re-aim (merge-fix-loader-spawn integrator): 11,959 -> 11,978 (F-LS heals fused at merged tip) --> <!-- Re-aim (merge-fix-fault-entry integrator): 11,978 -> 12,117 (F-FE-1..10 heal legs fused at merged tip) --> <!-- Re-aim (merge-fix-w25-vspace-memory integrator): 12,117 -> 12,142 (F-VS shootdown-classify door legs fused) --> <!-- Re-aim (corr-w25-lsr-doccell): LoC cell re-derived bare -- 12,142 -> 12,343 (live dir_loc recount at corr tip d298fd295); provenance chain relocated so positional cell parses stay honest --> <!-- Re-aim (corr-w25-audit-mega2): fused-tip recount -- syscall/ 11,556 -> 11,860 (+304; mega2 +12 SAFETY comments in mod.rs fused with pending unre-aimed legs) --> <!-- Re-aim (sweep-w16-census): syscall/ 11,509 -> 11,556 (+47), unsafe 49 -> 51; composition mod 36 -> 37 / telemetry 7 -> 9 / helpers 4 -> 5 -- fused-tip recount at sweep head --> <!-- Re-aim (w13 <!-- Re-aim (merge-w13-guest-oom union): 11,125 -> 11,509 -- fused-tip recount (ipc-fase4 + w13-self-ipi + w13-guest-oom legs) -->-guest-oom): +16 syscall/ LoC -- OOM door payload leg + fmt normalization at lane tip --> <!-- Re-aim (merge-corr-ipc-fase3): ipc-fase3 chain fused — reply arm consolidation net -174 --> `mod` 37, `telemetry` 9, `helpers` 5 <!-- Re-aim (merge-corr-w9-native-halt-console): 10,567 -> 11,317 (+258 — exp-irq chain abi.rs/mod.rs door + delivery legs fused at merged tip) --> <!-- Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip — rev-w9 + exp-revoke chains fused + corr F-W9INS-REV-1/2 legs --> <!-- Re-aim (exp-revoke): 10,011 -> 10,554 (+16 — F-EXP-REV-3 bound-IRQ reap leg in the row-23 arm) --> <!-- Re-aim (ipc-fase1): +473 — SET_IPC_BUFFER arm + window-checked ops + buffered copyout twins in mod.rs/helpers.rs/abi.rs --> <!-- Re-aim (merge-corr-ipc-fase1): cluster/total cells re-derived at merged tip — ipc-fase1 chain fused --> <!-- Re-aim (rev-w9-iommu-nested-shadow): 10,011 -> 10,024 (+13 — w9-iommu-nested-shadow row-84 arm comment + abi.rs doc-row re-aims fused at merged tip) --> <!-- Re-aim (w9-iommu-nested-shadow): 9,946 -> 9,959 (+13 — row-84 arm comment + abi.rs doc-row re-aims) --> <!-- Re-aim (exp-revoke): 10,011 -> 10,027 (+16 — F-EXP-REV-3 bound-IRQ reap leg in the row-23 arm) --> <!-- Re-aim (corr-w8-dma-bind-widen): 9,946 -> 10,011 (+65 — A-D1-12 row-86 dispatch arm + const twin fused at merged tip) --> <!-- Re-aim (merge-w7-sf-dma-unbind): 9,881 -> 9,946 (+65 — A-D1-9 row-85 dispatch arm + const twin + frame.rdx thread fused at merged tip) --> <!-- Re-aim (corr-w7-sf-dma-unbind): 9,874 -> 9,939 (+65 — union's A-D1-9 row-85 dispatch arm + const twin + corr F-W7DU-REV-1 frame.rdx thread in mod.rs) --> <!-- Re-aim (merge-w7-iommu-multi-device): 9,874 -> 9,881 (+7 — row-84 doc re-aims union) --> <!-- Re-aim (corr-w6-gmem-large-map): 9,874 -> 9,874 (+8 — merged union's A-D1-9 row-73 doc re-aims in abi.rs + mod.rs) --> <!-- Re-aim (w6-sf-dma-program): 9,800 -> 9,874 (+59 — A-D1-8 row-84 arm + const/doc in mod.rs + abi.rs) --> <!-- Re-aim (merge-w5-sharedframe-uc-iomem): 9,784 -> 9,800 (+9 — A-D1-7 derive/map doc rows in abi.rs + mod.rs at merged tip) --> <!-- Re-aim (corr-w5-sharedframe-nested): 9,781 -> 9,784 (+3 — mod.rs +1 abi.rs +2 unre-aimed by the w5 lane; F-W5SN-REV-1) --> <!-- Re-aim (w4-sharedframe-1gib): 9,766 -> 9,781 (+15 — SHAREDFRAME_MAP_1G const + row-82 doc in abi.rs) --> <!-- Re-aim (merge-w3-sharedframe-protect): 9,730 -> 9,766 (+36 — row-78 arm + const/doc at merged tip) --> <!-- Re-aim (merge-w3-sharedframe-dma-bind): 9,693 -> 9,730 (+37 — row-79 arm + abi consts/doc at merged tip) --> <!-- Re-aim (w3-sharedframe-2mib): 9,684 -> 9,693 (+9 — SHAREDFRAME_MAP_HUGE const + row-82 doc in abi.rs) --> <!-- Re-aim (merge-w2-i3b-kvm-intel): 9,671 -> 9,684 (+13 — Minimal-profile self-test root + destroy_cspace teardowns) --> <!-- Re-aim (merge-w2-sharedframe-d1+sregs): 9,524 -> 9,671 (+147 — A-D1-1 abi rows 81–83 + mod.rs arms; re-derived) --> <!-- Re-aim (merge-w2-vcpu-sregs-72): 9,424 -> 9,524 (+100 — SYS_VCPU_SREGS arm) --> <!-- Re-aim (w1-reclaim-thread): 9,420 -> 9,424 (+4 — door comments at the two drain call sites) --> <!-- Re-aim (cnode-gates-d1): 9,371 -> 9,420 (+49 — d-CG-1 cap-arg gates + isolation + tid consistency checks in mod.rs) --> <!-- Re-aim (exit-status-r1-corr): 9,264 -> 9,279 (+15 — delete_thread_door arm rewrite + 2 abi KILLED-reason consts) --> <!-- Re-aim (exit-status-1): 9,205 -> 9,264 (+59 — PROCESS_EXIT/TCB_DELETE arm recorders + SYS_TCB_EXIT_STATUS arm + abi consts) --> <!-- Re-aim (merge class-2): cells re-derived at merged tip --> |||| <!-- Re-aim (merge-corr-exp-irq): fused-tip recount 10,658 (wave1 cell + exp-irq legs) --> <!-- Re-aim (merge-corr-ipc-fase2): fused-tip recount 160,265 (ipc-fase2 chain +616 net; unsafe 637 -> 639 union twins) -->
| `iommu/` | 14 | <!-- Re-aim (merge-fix-w25-sched-smp integrator): 9,227 -> 9,320 (F-ACFIX intel_vtd mmio-consult heal leg fused at merged tip) --> <!-- Re-aim (merge-fix-w25-vspace-memory integrator): 9,320 -> 9,326 (F-VS amd_vi/intel_vtd consult legs fused) --> <!-- Re-aim (merge-corr-w25-io-irte): 9,326 -> 9,384 (+58 iommu F-IO-1/2/3 heal legs) --> <!-- Re-aim (merge-corr-w25-io-amd integrator): 9,384 -> 9,454 (+70 amd_vi mint-rewind + revoke legs) --> **9,454** | <!-- Re-aim (merge-fix-w25-sched-smp integrator): 44 -> 48 (+4 unsafe{) --> <!-- Re-aim (corr-w25-lsr-doccell): 48 -> 53 --> **53** | 2 | <!-- Re-aim (corr-w25-lsr-doccell): intel_vtd 23 -> 28, amd_vi 19 -> 23 --> `intel_vtd` 28, `amd_vi` 23, `mod` 2 <!-- Re-aim (corr-w25-audit-mega2): fused-tip recount -- iommu/ 8,979 -> 9,227, unsafe{ 47 -> 44 (mega2 +1 amd_vi SAFETY comment fused with pending legs) --> <!-- Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip — rev-w9 + exp-revoke chains fused + corr F-W9INS-REV-1/2 legs --> <!-- Re-aim (merge-corr-ipc-fase1): cluster/total cells re-derived at merged tip — ipc-fase1 chain fused --> <!-- Re-aim (rev-w9-iommu-nested-shadow): 8,628 -> 8,979 (+351 — w9-iommu-nested-shadow fl_mappings ledger + map_fl/unmap_fl/domain_fl_capable arms + door consults + test seams fused at merged tip) --> <!-- Re-aim (w9-iommu-nested-shadow): 8,628 -> 8,979 (+351 — fl_mappings ledger + map_fl/unmap_fl/domain_fl_capable arms + door consults + test seams) --> <!-- Re-aim (merge-w7-iommu-multi-device): 8,610 -> 8,628 (+18 — assigned_devices enumeration) --> <!-- Re-aim (w6-sf-dma-program): 8,573 -> 8,610 (+37 — authorize_domain_iova_span + import in mod.rs) --> <!-- Re-aim (merge class-2): cells re-derived at merged tip --> <!-- Re-aim (a-class2-corr): 8,443 -> 8,530 — F-CLASS-2-2 owner-tag machinery + fused quiesce gate --> <!-- Re-aim (class2-r2-corr): 8,530 -> 8,546 — in-lock quiesce write (R-1) + refuse-at-MAX (R-4) --> <!-- Re-aim (merge exit-status-1): 8,546 -> 8,573 (+27 — base-side class2-r3 iommu growth landed after branch cut) --> ||||
| `sched/` | 8 | <!-- Re-aim (merge-fix-w25-sched-smp integrator): 8,466 -> 8,846 (F-SCHED-4..9 heal legs fused (scheduler.rs +634 try_lock/without_interrupts/TSC-charge legs + sibling cells fused since last re-aim)) --> <!-- Re-aim (merge-fix-loader-spawn integrator): 8,846 -> 8,859 (scheduler.rs heal legs fused at merged tip) --> <!-- Re-aim (merge-fix-fault-entry integrator): 8,859 -> 8,886 --> <!-- Re-aim (corr-w25-lsr-doccell): 8,886 -> 8,930 --> <!-- Re-aim (merge-corr-w25-ipc-pairing): 9,022 -> 9,042 (+20 sched/mod.rs + tcb.rs heal legs) --> <!-- Re-aim (merge-corr-w25-ipc-doors): 8,930 -> 9,022 (+92 ipc-doors heal legs in scheduler.rs) --> <!-- Re-aim (merge-corr-w25-sched-switch-reap): 9,042 -> 9,136 (+94 F-SCHED-10/11 scheduler.rs heal legs fused at merged tip) --> <!-- Re-aim (merge-corr-w25-sched-affinity-wake): 9,136 -> 9,242 (+106 F-SCHED-12/13/14 scheduler+sc heal legs fused at merged tip) --> <!-- Re-aim (corr-w25-sched-nits): 9,242 -> 9,382 (+140 F-SCHED-15/16/17 scheduler.rs heal legs at lane tip; unsafe carried 25) --> **9,382** | <!-- Re-aim (corr-w25-lsr-doccell): 19 -> 21 --> <!-- Re-aim (merge-rev-corr-sched-switch-reap integrator): F-SSR-REV-2 heal -- 22 -> 25 (+3 affinity-wake legs; live recount) --> <!-- Re-aim (merge-corr-w25-sched-switch-reap): 21 -> 22 (+1 send_preemption_ipi SAFETY leg) --> 25 | 13 | <!-- Re-aim (corr-w25-audit-mega2): fused-tip recount -- sched/ 8,248 -> 8,466, unsafe{ 20 -> 19 (mega2 Option<usize> conversion in scheduler.rs fused with pending legs) --> <!-- Re-aim (sweep-w16-census): sched/ 8,153 -> 8,248 (+95 -- fase5/fase6 reply machinery + w15 legs at fused tip) --> <!-- Re-aim (mer <!-- Re-aim (merge-w13-guest-oom union): 8,080 -> 8,153 -- fused-tip recount (ipc-fase4 + w13-self-ipi + w13-guest-oom legs) -->ge-corr-ipc-fase3): 7,946 -> 8,080 (+134 — ipc-fase3 ipc_reply_lost field + wake_reply_waiters_of/take_ipc_reply_lost + suspend/delete/fault/pending-exit sweep legs fused at merged tip) --> `scheduler` 20/12 <!-- Re-aim (sweep-w16-census): scheduler.rs asm 13 -> 12 -- fused-tip recount at sweep head -->, `mod` 1/1 <!-- Re-aim (sweep-w16-census): sched/mod.rs asm 0 -> 1 -- fused-tip recount at sweep head --> <!-- Re-aim (merge-corr-w9-native-halt-console): 7,941 -> 7,946 (+5 — corr-exp-irq idle drain legs fused at merged tip) --> <!-- Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip — rev-w9 + exp-revoke chains fused + corr F-W9INS-REV-1/2 legs --> <!-- Re-aim (merge-exp-revoke): 7,898 -> 7,941 (+12 — notification+wake/reap scheduler legs) --> <!-- Re-aim (ipc-fase1): +31 — TCB.ipc_buffer field + refused-sender unblocks --> <!-- Re-aim (merge-corr-ipc-fase1): cluster/total cells re-derived at merged tip — ipc-fase1 chain fused --> <!-- Re-aim (merge-exp-revoke): 7,898 -> 7,910 (+12 — notification+wake/reap scheduler legs) --> <!-- Re-aim (w4-scheduler-mutex-leak): 7,861 -> 7,898 (+37 — KV-U-1 IRQ-atomic publish+arm + bounded failed tick) --> <!-- Re-aim (w1-reclaim-thread): 7,768 -> 7,861 (+93 — create_kernel_thread + block_current_unless + BlockedOnReclaim=9) --> ||||

| `loader/` | 4 | 1,300 | 12 | 0 | <!-- Re-aim (corr-w25-ld2-residues): loader/ 1,278 -> 1,300 (+22 elf.rs F-LD2-2 user-VA floor legs) --> <!-- Re-aim (corr-w25-ld2-bootinfo): loader/ 1,190 -> 1,278 / unsafe 10 -> 12 (+88: F-LD2-1 declared_ramdisk_window_base provenance gate + honest_len leg, F-LD2-3 doc-block) --> <!-- Re-aim (merge-rev-w25-fix-loader integrator): F-LDR-1 -- loader/ 931 -> 1,027 (fix-w25-loader heal legs fused at merged tip; sibling cell the total-row +99 never reached) --> <!-- Re-aim (corr-w25-audit-mega2): fused-tip recount -- loader/ 920 -> 931 (+11; mega2 boot-expect reflow fused with pending legs) --> `elf` 5, `mod` 6, `inventory` 1 <!-- Re-aim (merge-corr-ipc-fase1): cluster/total cells re-derived at merged tip -- ipc-fase1 chain fused --> |||| <!-- Re-aim (merge-corr-w10-ddenv-effective-scope): fused-tip recount 920 (wave1 cell + w10-ddenv legs) -->
| `acpi/` | 9 | <!-- Re-aim (merge-fix-w25-sched-smp integrator): 2,962 -> 3,154 (F-ACFIX-REV-1..7 heal legs fused at merged tip (sdt gates + madt reserved sweep + find_table Result)) --> **3,154** | <!-- Re-aim (merge-fix-w25-sched-smp integrator): 10 -> 12 (acfix +2 unsafe{) --> <!-- Re-aim (corr-w25-lsr-doccell): 12 -> 13 --> **13** | 0 | <!-- Re-aim (corr-w25-lsr-doccell): sdt 3 -> 6 --> `rsdp` 4, `sdt` 6, `mod` 2, `madt` 1 <!-- Re-aim (merge-corr-ipc-fase1): cluster/total cells re-derived at merged tip — ipc-fase1 chain fused --> ||||
| `cap/` | 8 | 20,658 | <!-- Re-aim (merge-corr-w25-lsr-rev1): LoC cell 20,639 -> 20,658 (+19 cap/space.rs F-VR-5 lifecycle heal, bare-first form kept) --> <!-- Re-aim (corr-w25-lsr-rev1): positional-cell contract restored (F-LSR-REV-1) -- LoC cell re-bared to 20,639, provenance moved after the number --> <!-- Re-aim (merge-corr-w25-space-doors): 19,920 -> 20,639 (+719 cap/space.rs F-SD door-arm heals) --> <!-- Re-aim (merge-corr-w25-lsr-doccell integrator): cap/ LoC cell 19,854 -> 19,920 (+66 -- F-CLR-REV space.rs heal legs fused at merged tip) --> <!-- Re-aim (merge-fix-w25-sched-smp integrator): 27 -> 28 (+1 unsafe{ fused) --> **28** | 1 |  <!-- Re-aim (merge-fix-irq-ipi integrator): 19,521 -> 19,583 (F-IRQ-1 cap/space irq_control+MSI hold wraps fused at merged tip) --> <!-- Re-aim (merge-fix-loader-spawn integrator): 19,583 -> 19,590 (space.rs heal legs fused at merged tip) --> <!-- Re-aim (merge-fix-fault-entry integrator): 19,590 -> 19,597 --> <!-- Re-aim (merge-fix-w25-vspace-memory integrator): 19,597 -> 19,661 (F-VS space.rs teardown/classify legs fused) --> <!-- Re-aim (corr-w25-lsr-doccell): LoC cell re-derived bare -- 19,661 -> 19,854 (live dir_loc recount at corr tip d298fd295); provenance chain relocated so positional cell parses stay honest --> <!-- Re-aim (corr-w25-audit-mega2): fused-tip recount -- cap/ 18,593 -> 19,119, unsafe{ 16 -> 27 (mega2 +24 SAFETY comments + reclaim expect in space.rs fused with pending legs) --> <!-- Re-aim (w13 <!-- Re-aim (merge-w13-guest-oom union): 18,268 -> 18,593 -- fused-tip recount (ipc-fase4 + w13-self-ipi + w13-guest-oom legs) -->-guest-oom): +37 cap/ LoC -- probe-and-stop carve + fmt normalization at lane tip --> <!-- Re-aim (sweep-w13-post-merge): cap/ recount 18,255 — corr-w10-guest-tick space.rs hunk (+1) fused at merged tip --> <!-- Re-aim (merge-corr-ipc-fase3): ipc-fase3 chain fused at merged tip — rights-narrowing removal + promoted-case elimination net -112 LoC, unsafe 639 -> 638 --> <!-- Re-aim (corr-w25-lsr-doccell): space 16 -> 28 --> `space` 28 <!-- Re-aim (sweep-w16-census): cap/space.rs unsafe 13 -> 16 -- fused-tip recount at sweep head --> <!-- Re-aim (merge-corr-w9-native-halt-console): 17,898 -> 18,273 (+375 — exp-irq chain space.rs door/handler/drain legs fused at merged tip) --> <!-- Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip — rev-w9 + exp-revoke chains fused + corr F-W9INS-REV-1/2 legs --> <!-- Re-aim (exp-revoke): 16,908 -> 17,555 (+241 — F-EXP-REV-1 contents drain + delete-not-revoke mark_deleted/phantom collapse + cascade fixpoint + ReclaimScope field in space.rs, has_live_children/mark_deleted in cdt.rs) --> <!-- Re-aim (ipc-fase1): +343 — window-fit check + deposit plan_leg + binding pin in space.rs --> <!-- Re-aim (merge-corr-ipc-fase1): cluster/total cells re-derived at merged tip — ipc-fase1 chain fused --> <!-- Re-aim (rev-w9-iommu-nested-shadow): 16,908 -> 17,191 (+283 — w9-iommu-nested-shadow FL plant/drain legs in space.rs door family + cfg widenings fused at merged tip) --> <!-- Re-aim (w9-iommu-nested-shadow): 16,660 -> 16,943 (+283 — FL plant/drain legs in space.rs door family + cfg widenings) --> <!-- Re-aim (exp-revoke): 16,908 -> 17,149 (+241 — F-EXP-REV-1 contents drain + delete-not-revoke mark_deleted/phantom collapse + cascade fixpoint + ReclaimScope field in space.rs, has_live_children/mark_deleted in cdt.rs) --> <!-- Re-aim (corr-w8-dma-bind-widen): 16,660 -> 16,908 (+248 — union's A-D1-12 w8 space.rs door legs + corr F-W8DBW-REV-1 row_found gate fused at corr head) --> <!-- Re-aim (merge-corr-w7-iommu-multi-device): 16,632 -> 16,660 (+28 — F-W7IMD-REV-1..4 corrective legs in space.rs fused at merged tip) --> <!-- Re-aim (merge-w7-sf-dma-unbind): 16,352 -> 16,632 (+280 — w7 space.rs door/ledger legs + corr F-W7DU-REV-1/2 legs fused at merged tip) --> <!-- Re-aim (corr-w7-sf-dma-unbind): 16,236 -> 16,516 (+280 — union's w7 space.rs door/ledger legs + corr F-W7DU-REV-1/2 legs) --> <!-- Re-aim (merge-w7-iommu-multi-device): 16,236 -> 16,352 (+116 — A-D1-11 union at merged tip) --> <!-- Re-aim (merge-w6-dma-bind-perms): 16,236 -> 16,236 (+180 — A-D1-10 bind_perms leg + dma-program chain union in cap/space.rs fused at corr union tip) --> <!-- Re-aim (corr-w6-gmem-large-map): 16,236 -> 16,236 (+90 — merged union's A-D1-9 leaf arm in space.rs + the F-W6GLM-REV-2 doc-block re-aim) --> <!-- Re-aim (merge-w6-sf-dma-program): 15,343 -> 16,236 — dma-program chain cap/ legs fused at merged tip --> <!-- Re-aim (corr-w4-bzimage-consumer): 15,280 -> 15,343 (+63 — w4-bzimage-consumer cap/ legs fused at merged tip + corr F-W4BZ-REV-1 bound const-assert) --> <!-- Re-aim (corr-w5-rights-narrowing): 14,956 -> 15,280 (+324 — A-D1-8 narrowing arm + bound ledger (+301) fused with the F-W5RN-REV-1 covering-leaf bound consult at merged head) --> <!-- Re-aim (merge-w5-sharedframe-protect-leaf): 14,929 -> 14,956 (+27 — leaf_pages field + leaf-coverage select at merged tip) --> <!-- Re-aim (merge-w5-sharedframe-uc-iomem): 14,840 -> 14,929 (+89 — A-D1-7 UC install leg + protect per-install leaf flags + corr F-1..4 fixes in space.rs at merged tip) --> <!-- Re-aim (corr-w5-sharedframe-nested): 14,843 -> 14,840 (F-W5SN-REV-1 — the w5 lane applied the whole-lane +57 delta where space.rs was the only touched cap/ file, +54) --> <!-- Re-aim (w5-sharedframe-nested): 14,786 -> 14,843 (+57 — A-D1-6 nested derive leg in space.rs) --> <!-- Re-aim (w4-sharedframe-1gib): 14,698 -> 14,786 (+88 — A-D1-5 gigantic leg + test_create_frame_1g in space.rs) --> <!-- Re-aim (merge-w3-sharedframe-protect): 14,328 -> 14,698 (+370 — protect door + record helpers at merged tip) --> <!-- Re-aim (merge-w3-sharedframe-dma-bind): 14,009 -> 14,328 (+319 — dma_bind door + bound consult/commit legs restored at merged tip) --> <!-- Re-aim (corr-w3-sharedframe-2mib): 14,007 -> 14,009 (+2 — sharedframe_map door doc re-aim) --> <!-- Re-aim (w3-sharedframe-2mib): 13,919 -> 14,007 (+88 — sharedframe_map huge leg + test_create_frame_2m in space.rs) --> <!-- Re-aim (merge-w2-sharedframe-d1+sregs): 13,087 -> 13,919 (+832 — SharedFrame object + doors in space.rs on top of the sregs door; re-derived) --> <!-- Re-aim (merge-w2-vcpu-sregs-72): 13,041 -> 13,087 (+46 — vcpu_sregs door), unsafe 13 -> 16 --> <!-- Re-aim (w1-reclaim-thread): 12,698 -> 13,009 (+311 — RECLAIM_WORK + door/thread split), unsafe 12 -> 13, asm 0 -> 1 (the `sti` block in reclaim_thread_main) --> <!-- Re-aim (w5-sharedframe-protect-leaf): 14,786 -> 14,813 (+27 — SharedInstall.leaf_pages + leaf-coverage selection in space.rs) --> <!-- Re-aim (w4-sharedframe-1gib): 14,698 -> 14,786 (+88 — A-D1-5 gigantic leg + test_create_frame_1g in space.rs) --> <!-- Re-aim (merge-w3-sharedframe-protect): 14,328 -> 14,698 (+370 — protect door + record helpers at merged tip) --> <!-- Re-aim (merge-w3-sharedframe-dma-bind): 14,009 -> 14,328 (+319 — dma_bind door + bound consult/commit legs restored at merged tip) --> <!-- Re-aim (corr-w3-sharedframe-2mib): 14,007 -> 14,009 (+2 — sharedframe_map door doc re-aim) --> <!-- Re-aim (w3-sharedframe-2mib): 13,919 -> 14,007 (+88 — sharedframe_map huge leg + test_create_frame_2m in space.rs) --> <!-- Re-aim (merge-w2-sharedframe-d1+sregs): 13,087 -> 13,919 (+832 — SharedFrame object + doors in space.rs on top of the sregs door; re-derived) --> <!-- Re-aim (merge-w2-vcpu-sregs-72): 13,041 -> 13,087 (+46 — vcpu_sregs door), unsafe 13 -> 16 --> <!-- Re-aim (w1-reclaim-thread): 12,698 -> 13,009 (+311 — RECLAIM_WORK + door/thread split), unsafe 12 -> 13, asm 0 -> 1 (the `sti` block in reclaim_thread_main) --> <!-- Re-aim (corr-w5-sharedframe-protect-leaf): 14,840 -> 14,867 (+27 — SharedInstall.leaf_pages + leaf-coverage selection carried at merged head) --> <!-- Re-aim (w5-sharedframe-protect-leaf): 14,786 -> 14,813 (+27 — SharedInstall.leaf_pages + leaf-coverage selection in space.rs) --> <!-- Re-aim (corr-w5-sharedframe-nested): 14,843 -> 14,840 (F-W5SN-REV-1 — the w5 lane applied the whole-lane +57 delta where space.rs was the only touched cap/ file, +54) --> <!-- Re-aim (w5-sharedframe-nested): 14,786 -> 14,843 (+57 — A-D1-6 nested derive leg in space.rs) --> <!-- Re-aim (w4-sharedframe-1gib): 14,698 -> 14,786 (+88 — A-D1-5 gigantic leg + test_create_frame_1g in space.rs) --> <!-- Re-aim (merge-w3-sharedframe-protect): 14,328 -> 14,698 (+370 — protect door + record helpers at merged tip) --> <!-- Re-aim (merge-w3-sharedframe-dma-bind): 14,009 -> 14,328 (+319 — dma_bind door + bound consult/commit legs restored at merged tip) --> <!-- Re-aim (corr-w3-sharedframe-2mib): 14,007 -> 14,009 (+2 — sharedframe_map door doc re-aim) --> <!-- Re-aim (w3-sharedframe-2mib): 13,919 -> 14,007 (+88 — sharedframe_map huge leg + test_create_frame_2m in space.rs) --> <!-- Re-aim (merge-w2-sharedframe-d1+sregs): 13,087 -> 13,919 (+832 — SharedFrame object + doors in space.rs on top of the sregs door; re-derived) --> <!-- Re-aim (merge-w2-vcpu-sregs-72): 13,041 -> 13,087 (+46 — vcpu_sregs door), unsafe 13 -> 16 --> <!-- Re-aim (w1-reclaim-thread): 12,698 -> 13,009 (+311 — RECLAIM_WORK + door/thread split), unsafe 12 -> 13, asm 0 -> 1 (the `sti` block in reclaim_thread_main) --> <!-- Re-aim (w5-sharedframe-rights-narrowing): 14,929 -> 15,230 (+301 — A-D1-8 parent-scoped narrowing arm + bound ledger + chain-walk consult in space.rs) --> <!-- Re-aim (merge-w5-sharedframe-uc-iomem): 14,840 -> 14,929 (+89 — A-D1-7 UC install leg + protect per-install leaf flags + corr F-1..4 fixes in space.rs at merged tip) --> <!-- Re-aim (corr-w5-sharedframe-nested): 14,843 -> 14,840 (F-W5SN-REV-1 — the w5 lane applied the whole-lane +57 delta where space.rs was the only touched cap/ file, +54) --> <!-- Re-aim (w5-sharedframe-nested): 14,786 -> 14,843 (+57 — A-D1-6 nested derive leg in space.rs) --> <!-- Re-aim (w4-sharedframe-1gib): 14,698 -> 14,786 (+88 — A-D1-5 gigantic leg + test_create_frame_1g in space.rs) --> <!-- Re-aim (merge-w3-sharedframe-protect): 14,328 -> 14,698 (+370 — protect door + record helpers at merged tip) --> <!-- Re-aim (merge-w3-sharedframe-dma-bind): 14,009 -> 14,328 (+319 — dma_bind door + bound consult/commit legs restored at merged tip) --> <!-- Re-aim (corr-w3-sharedframe-2mib): 14,007 -> 14,009 (+2 — sharedframe_map door doc re-aim) --> <!-- Re-aim (w3-sharedframe-2mib): 13,919 -> 14,007 (+88 — sharedframe_map huge leg + test_create_frame_2m in space.rs) --> <!-- Re-aim (merge-w2-sharedframe-d1+sregs): 13,087 -> 13,919 (+832 — SharedFrame object + doors in space.rs on top of the sregs door; re-derived) --> <!-- Re-aim (merge-w2-vcpu-sregs-72): 13,041 -> 13,087 (+46 — vcpu_sregs door), unsafe 13 -> 16 --> <!-- Re-aim (w1-reclaim-thread): 12,698 -> 13,009 (+311 — RECLAIM_WORK + door/thread split), unsafe 12 -> 13, asm 0 -> 1 (the `sti` block in reclaim_thread_main) --> <!-- Re-aim (corr-w5-rights-narrowing): 14,956 -> 15,280 (+324 — merged tip union of the lane's +301 + corr covering-leaf consult legs) at corr head; integrator-owned cells not re-aimed --> <!-- Re-aim (w5-sharedframe-rights-narrowing): 14,929 -> 15,230 (+301 — A-D1-8 parent-scoped narrowing arm + bound ledger + chain-walk consult in space.rs) --> <!-- Re-aim (merge-w5-sharedframe-uc-iomem): 14,840 -> 14,929 (+89 — A-D1-7 UC install leg + protect per-install leaf flags + corr F-1..4 fixes in space.rs at merged tip) --> <!-- Re-aim (corr-w5-sharedframe-nested): 14,843 -> 14,840 (F-W5SN-REV-1 — the w5 lane applied the whole-lane +57 delta where space.rs was the only touched cap/ file, +54) --> <!-- Re-aim (w5-sharedframe-nested): 14,786 -> 14,843 (+57 — A-D1-6 nested derive leg in space.rs) --> <!-- Re-aim (w4-sharedframe-1gib): 14,698 -> 14,786 (+88 — A-D1-5 gigantic leg + test_create_frame_1g in space.rs) --> <!-- Re-aim (merge-w3-sharedframe-protect): 14,328 -> 14,698 (+370 — protect door + record helpers at merged tip) --> <!-- Re-aim (merge-w3-sharedframe-dma-bind): 14,009 -> 14,328 (+319 — dma_bind door + bound consult/commit legs restored at merged tip) --> <!-- Re-aim (corr-w3-sharedframe-2mib): 14,007 -> 14,009 (+2 — sharedframe_map door doc re-aim) --> <!-- Re-aim (w3-sharedframe-2mib): 13,919 -> 14,007 (+88 — sharedframe_map huge leg + test_create_frame_2m in space.rs) --> <!-- Re-aim (merge-w2-sharedframe-d1+sregs): 13,087 -> 13,919 (+832 — SharedFrame object + doors in space.rs on top of the sregs door; re-derived) --> <!-- Re-aim (merge-w2-vcpu-sregs-72): 13,041 -> 13,087 (+46 — vcpu_sregs door), unsafe 13 -> 16 --> <!-- Re-aim (w1-reclaim-thread): 12,698 -> 13,009 (+311 — RECLAIM_WORK + door/thread split), unsafe 12 -> 13, asm 0 -> 1 (the `sti` block in reclaim_thread_main) --> <!-- Re-aim (corr-w6-sf-dma-program): 15,763 -> 15,903 (+140 — F-W6DP-REV-1..4 space.rs corrective legs) --> <!-- Re-aim (merge-w6-sf-dma-program): 15,280 -> 15,763 (+483 — w6 dma-program space.rs union at merged tip) --> <!-- Re-aim (corr-w5-rights-narrowing): 14,956 -> 15,280 (+324 — A-D1-8 narrowing arm + bound ledger (+301) fused with the F-W5RN-REV-1 covering-leaf bound consult at merged head) --> <!-- Re-aim (merge-w5-sharedframe-protect-leaf): 14,929 -> 14,956 (+27 — leaf_pages field + leaf-coverage select at merged tip) --> <!-- Re-aim (merge-w5-sharedframe-uc-iomem): 14,840 -> 14,929 (+89 — A-D1-7 UC install leg + protect per-install leaf flags + corr F-1..4 fixes in space.rs at merged tip) --> <!-- Re-aim (corr-w5-sharedframe-nested): 14,843 -> 14,840 (F-W5SN-REV-1 — the w5 lane applied the whole-lane +57 delta where space.rs was the only touched cap/ file, +54) --> <!-- Re-aim (w5-sharedframe-nested): 14,786 -> 14,843 (+57 — A-D1-6 nested derive leg in space.rs) --> <!-- Re-aim (w4-sharedframe-1gib): 14,698 -> 14,786 (+88 — A-D1-5 gigantic leg + test_create_frame_1g in space.rs) --> <!-- Re-aim (merge-w3-sharedframe-protect): 14,328 -> 14,698 (+370 — protect door + record helpers at merged tip) --> <!-- Re-aim (merge-w3-sharedframe-dma-bind): 14,009 -> 14,328 (+319 — dma_bind door + bound consult/commit legs restored at merged tip) --> <!-- Re-aim (corr-w3-sharedframe-2mib): 14,007 -> 14,009 (+2 — sharedframe_map door doc re-aim) --> <!-- Re-aim (w3-sharedframe-2mib): 13,919 -> 14,007 (+88 — sharedframe_map huge leg + test_create_frame_2m in space.rs) --> <!-- Re-aim (merge-w2-sharedframe-d1+sregs): 13,087 -> 13,919 (+832 — SharedFrame object + doors in space.rs on top of the sregs door; re-derived) --> <!-- Re-aim (merge-w2-vcpu-sregs-72): 13,041 -> 13,087 (+46 — vcpu_sregs door), unsafe 13 -> 16 --> <!-- Re-aim (w1-reclaim-thread): 12,698 -> 13,009 (+311 — RECLAIM_WORK + door/thread split), unsafe 12 -> 13, asm 0 -> 1 (the `sti` block in reclaim_thread_main) --> <!-- Re-aim (w5-sharedframe-protect-leaf): 14,786 -> 14,813 (+27 — SharedInstall.leaf_pages + leaf-coverage selection in space.rs) --> <!-- Re-aim (w4-sharedframe-1gib): 14,698 -> 14,786 (+88 — A-D1-5 gigantic leg + test_create_frame_1g in space.rs) --> <!-- Re-aim (merge-w3-sharedframe-protect): 14,328 -> 14,698 (+370 — protect door + record helpers at merged tip) --> <!-- Re-aim (merge-w3-sharedframe-dma-bind): 14,009 -> 14,328 (+319 — dma_bind door + bound consult/commit legs restored at merged tip) --> <!-- Re-aim (corr-w3-sharedframe-2mib): 14,007 -> 14,009 (+2 — sharedframe_map door doc re-aim) --> <!-- Re-aim (w3-sharedframe-2mib): 13,919 -> 14,007 (+88 — sharedframe_map huge leg + test_create_frame_2m in space.rs) --> <!-- Re-aim (merge-w2-sharedframe-d1+sregs): 13,087 -> 13,919 (+832 — SharedFrame object + doors in space.rs on top of the sregs door; re-derived) --> <!-- Re-aim (merge-w2-vcpu-sregs-72): 13,041 -> 13,087 (+46 — vcpu_sregs door), unsafe 13 -> 16 --> <!-- Re-aim (w1-reclaim-thread): 12,698 -> 13,009 (+311 — RECLAIM_WORK + door/thread split), unsafe 12 -> 13, asm 0 -> 1 (the `sti` block in reclaim_thread_main) --> <!-- Re-aim (corr-w5-sharedframe-protect-leaf): 14,840 -> 14,867 (+27 — SharedInstall.leaf_pages + leaf-coverage selection carried at merged head) --> <!-- Re-aim (w5-sharedframe-protect-leaf): 14,786 -> 14,813 (+27 — SharedInstall.leaf_pages + leaf-coverage selection in space.rs) --> <!-- Re-aim (corr-w5-sharedframe-nested): 14,843 -> 14,840 (F-W5SN-REV-1 — the w5 lane applied the whole-lane +57 delta where space.rs was the only touched cap/ file, +54) --> <!-- Re-aim (w5-sharedframe-nested): 14,786 -> 14,843 (+57 — A-D1-6 nested derive leg in space.rs) --> <!-- Re-aim (w4-sharedframe-1gib): 14,698 -> 14,786 (+88 — A-D1-5 gigantic leg + test_create_frame_1g in space.rs) --> <!-- Re-aim (merge-w3-sharedframe-protect): 14,328 -> 14,698 (+370 — protect door + record helpers at merged tip) --> <!-- Re-aim (merge-w3-sharedframe-dma-bind): 14,009 -> 14,328 (+319 — dma_bind door + bound consult/commit legs restored at merged tip) --> <!-- Re-aim (corr-w3-sharedframe-2mib): 14,007 -> 14,009 (+2 — sharedframe_map door doc re-aim) --> <!-- Re-aim (w3-sharedframe-2mib): 13,919 -> 14,007 (+88 — sharedframe_map huge leg + test_create_frame_2m in space.rs) --> <!-- Re-aim (merge-w2-sharedframe-d1+sregs): 13,087 -> 13,919 (+832 — SharedFrame object + doors in space.rs on top of the sregs door; re-derived) --> <!-- Re-aim (merge-w2-vcpu-sregs-72): 13,041 -> 13,087 (+46 — vcpu_sregs door), unsafe 13 -> 16 --> <!-- Re-aim (w1-reclaim-thread): 12,698 -> 13,009 (+311 — RECLAIM_WORK + door/thread split), unsafe 12 -> 13, asm 0 -> 1 (the `sti` block in reclaim_thread_main) --> <!-- Re-aim (w5-sharedframe-rights-narrowing): 14,929 -> 15,230 (+301 — A-D1-8 parent-scoped narrowing arm + bound ledger + chain-walk consult in space.rs) --> <!-- Re-aim (merge-w5-sharedframe-uc-iomem): 14,840 -> 14,929 (+89 — A-D1-7 UC install leg + protect per-install leaf flags + corr F-1..4 fixes in space.rs at merged tip) --> <!-- Re-aim (corr-w5-sharedframe-nested): 14,843 -> 14,840 (F-W5SN-REV-1 — the w5 lane applied the whole-lane +57 delta where space.rs was the only touched cap/ file, +54) --> <!-- Re-aim (w5-sharedframe-nested): 14,786 -> 14,843 (+57 — A-D1-6 nested derive leg in space.rs) --> <!-- Re-aim (w4-sharedframe-1gib): 14,698 -> 14,786 (+88 — A-D1-5 gigantic leg + test_create_frame_1g in space.rs) --> <!-- Re-aim (merge-w3-sharedframe-protect): 14,328 -> 14,698 (+370 — protect door + record helpers at merged tip) --> <!-- Re-aim (merge-w3-sharedframe-dma-bind): 14,009 -> 14,328 (+319 — dma_bind door + bound consult/commit legs restored at merged tip) --> <!-- Re-aim (corr-w3-sharedframe-2mib): 14,007 -> 14,009 (+2 — sharedframe_map door doc re-aim) --> <!-- Re-aim (w3-sharedframe-2mib): 13,919 -> 14,007 (+88 — sharedframe_map huge leg + test_create_frame_2m in space.rs) --> <!-- Re-aim (merge-w2-sharedframe-d1+sregs): 13,087 -> 13,919 (+832 — SharedFrame object + doors in space.rs on top of the sregs door; re-derived) --> <!-- Re-aim (merge-w2-vcpu-sregs-72): 13,041 -> 13,087 (+46 — vcpu_sregs door), unsafe 13 -> 16 --> <!-- Re-aim (w1-reclaim-thread): 12,698 -> 13,009 (+311 — RECLAIM_WORK + door/thread split), unsafe 12 -> 13, asm 0 -> 1 (the `sti` block in reclaim_thread_main) --> <!-- Re-aim (corr-w5-rights-narrowing): 14,956 -> 15,280 (+324 — merged tip union of the lane's +301 + corr covering-leaf consult legs) at corr head; integrator-owned cells not re-aimed --> <!-- Re-aim (w5-sharedframe-rights-narrowing): 14,929 -> 15,230 (+301 — A-D1-8 parent-scoped narrowing arm + bound ledger + chain-walk consult in space.rs) --> <!-- Re-aim (merge-w5-sharedframe-uc-iomem): 14,840 -> 14,929 (+89 — A-D1-7 UC install leg + protect per-install leaf flags + corr F-1..4 fixes in space.rs at merged tip) --> <!-- Re-aim (corr-w5-sharedframe-nested): 14,843 -> 14,840 (F-W5SN-REV-1 — the w5 lane applied the whole-lane +57 delta where space.rs was the only touched cap/ file, +54) --> <!-- Re-aim (w5-sharedframe-nested): 14,786 -> 14,843 (+57 — A-D1-6 nested derive leg in space.rs) --> <!-- Re-aim (w4-sharedframe-1gib): 14,698 -> 14,786 (+88 — A-D1-5 gigantic leg + test_create_frame_1g in space.rs) --> <!-- Re-aim (merge-w3-sharedframe-protect): 14,328 -> 14,698 (+370 — protect door + record helpers at merged tip) --> <!-- Re-aim (merge-w3-sharedframe-dma-bind): 14,009 -> 14,328 (+319 — dma_bind door + bound consult/commit legs restored at merged tip) --> <!-- Re-aim (corr-w3-sharedframe-2mib): 14,007 -> 14,009 (+2 — sharedframe_map door doc re-aim) --> <!-- Re-aim (w3-sharedframe-2mib): 13,919 -> 14,007 (+88 — sharedframe_map huge leg + test_create_frame_2m in space.rs) --> <!-- Re-aim (merge-w2-sharedframe-d1+sregs): 13,087 -> 13,919 (+832 — SharedFrame object + doors in space.rs on top of the sregs door; re-derived) --> <!-- Re-aim (merge-w2-vcpu-sregs-72): 13,041 -> 13,087 (+46 — vcpu_sregs door), unsafe 13 -> 16 --> <!-- Re-aim (w1-reclaim-thread): 12,698 -> 13,009 (+311 — RECLAIM_WORK + door/thread split), unsafe 12 -> 13, asm 0 -> 1 (the `sti` block in reclaim_thread_main) --> |||| <!-- Re-aim (merge-corr-exp-irq): fused-tip recount 17,846 (wave1 cell + exp-irq legs) --> <!-- Re-aim (merge-corr-w10-ddenv-effective-scope): fused-tip recount 18,336 (wave1 cell + w10-ddenv legs) --> <!-- Re-aim (merge-corr-ipc-fase2): fused-tip recount 160,265 (ipc-fase2 chain +616 net; unsafe 637 -> 639 union twins) -->
| `virtio/` | 35 | <!-- Re-aim (corr-w25-lsr-doccell): 15,299 -> 15,354 --> 15,354 | 7 | 0 | all 7 in `transport.rs` — §4.2(b) <!-- Re-aim (merge-corr-ipc-fase1): cluster/total cells re-derived at merged tip — ipc-fase1 chain fused --> <!-- Re-aim (merge-w7-iommu-multi-device): 15,279 -> 15,299 (+20 — devices_in_iommu_domain model enumeration) --> ||||
| `pci/` | 5 | <!-- Re-aim (corr-w25-lsr-doccell): 1,294 -> 1,342 --> 1,342 | <!-- Re-aim (corr-w25-lsr-doccell): 3 -> 4 --> 4 | 1 | <!-- Re-aim (corr-w25-lsr-doccell): ecam.rs 3/1 -> 4/1 --> `ecam.rs` 4/1 — the §4.1/§4.3 volatile pair <!-- Re-aim (merge-corr-ipc-fase1): cluster/total cells re-derived at merged tip — ipc-fase1 chain fused --> ||||
| `ipc/` | 5 | <!-- Re-aim (merge-fix-w25-sched-smp integrator): 2,146 -> 2,170 (fused-tip recount since last cell) --> <!-- Re-aim (corr-w25-lsr-doccell): 2,170 -> 2,440 --> <!-- Re-aim (merge-corr-w25-ipc-doors): 2,440 -> 2,505 (+65 endpoint.rs/notification.rs heals) --> **2,505** | 5 | 0 | <!-- Re-aim (sweep-w16-census): ipc/ 2,123 -> 2,146 (+23 -- fase5/fase6 endpoint legs at fused tip) --> <!-- Re-aim (merge <!-- Re-aim (merge-w13-guest-oom union): 2,013 -> 2,123 -- fused-tip recount (ipc-fase4 + w13-self-ipi + w13-guest-oom legs) -->-corr-w9-iommu-nested-shadow): 1,693 -> 2,013 (+263; files 4 -> 5, unsafe 0 -> 5 — ipc-fase1 buffer.rs fused at merged tip) --> <!-- Re-aim (merge-exp-revoke): 1,687 -> 2,013 (+6 — IPC revoke-adjacent legs) --> <!-- Re-aim (ipc-fase1): +1 file buffer.rs, +263 LoC, +5 unsafe — IPC-FASE1 buffer/window machinery --> <!-- Re-aim (merge-corr-ipc-fase1): cluster/total cells re-derived at merged tip — ipc-fase1 chain fused --> <!-- Re-aim (merge-exp-revoke): 1,687 -> 1,693 (+6 — IPC revoke-adjacent legs) --> |||| <!-- Re-aim (merge-corr-ipc-fase2): fused-tip recount 160,265 (ipc-fase2 chain +616 net; unsafe 637 -> 639 union twins) -->
| `platform/` | 55 | <!-- Re-aim (corr-w25-lsr-doccell): 42,671 -> 42,794 --> 42,794 | 0 | 0 | ported-model half — `#![forbid(unsafe_code)]` roots <!-- Re-aim (merge-corr-ipc-fase1): cluster/total cells re-derived at merged tip — ipc-fase1 chain fused --> |||| <!-- Re-aim (merge-corr-w10-ddenv-effective-scope): fused-tip recount 42,671 (wave1 cell + w10-ddenv legs) -->
| `component/` | 58 | 18,509 | 0 | 0 | <!-- Re-aim (corr-w25-ld2-residues): component/ 18,495 -> 18,509 (+14: ustar.rs +11 F-LD2-5 prefix gate, consumer.rs +3 F-LD2-4 pub(crate) rollback_spawned) --> <!-- Re-aim (merge-rev-w25-fix-loader integrator): F-LDR-1 -- component/ 18,050 -> 18,053 (same +99 total-row claim; sibling cell healed) --> <!-- Re-aim (corr-w25-audit-mega2): component/ 18,041 -> 18,050 (+9 -- the consumer.rs match arm for the Option<usize> thread-create) --> ported-model half — `#![forbid(unsafe_code)]` roots <!-- Re-aim (merge-corr-ipc-fase1): cluster/total cells re-derived at merged tip — ipc-fase1 chain fused --> ||||
| `vm/` | 1 | 389 | 15 | 0 | `guest_apic_runtime.rs` 15/0 <!-- Re-aim (merge-corr-w25-vcpu-lifecycle-order): 363 -> 389 (+26 vm/guest_apic_runtime.rs F-VR-6 observe reorder) --> <!-- Re-aim (corr-w25-lsr-doccell): cluster row adjoined -- kernel/src/vm/ landed after the table's last census; 1 file, 363 LoC --> |
| top-level (`kernel/src/*.rs`) | 8 | <!-- Re-aim (merge-fix-w25-sched-smp integrator): 7,710 -> 7,962 (top-level heal legs fused since mega2 re-aim: sys2/ucv/atomicity/acfix/sched legs) --> <!-- Re-aim (merge-fix-loader-spawn integrator): 7,962 -> 7,983 (loader/elf top-level heal legs fused at merged tip) --> <!-- Re-aim (merge-fix-fault-entry integrator): 7,983 -> 7,983 --> <!-- Re-aim (merge-fix-w25-vspace-memory integrator): 7,983 -> 7,984 (F-VS ecam/mod consult legs fused) --> <!-- Re-aim (corr-w25-lsr-doccell): 7,984 -> 8,186 --> <!-- Re-aim (merge-corr-w25-vcpu-pending-relatch): 8,186 -> 8,290 (+104 top-level vm.rs pending-relatch heals) --> <!-- Re-aim (corr-w25-ld2-bootinfo): 8,296 -> 8,345 (+49 main.rs F-LD2-3 spawn-boundary provenance legs) --> <!-- Re-aim (merge-corr-w25-vcpu-lifecycle-order): 8,290 -> 8,296 (+6 top-level vm.rs ASID commit-order heal) --> <!-- Re-aim (corr-w25-ld2-residues): 8,345 -> 8,358 (+13 main.rs F-LD2-4 refusal-unwind legs) --> <!-- Re-aim (merge-corr-w25-sched-nits integrator): 8,358 -> 8,358 (sched-nits touched kernel/src/sched/ only -- +0 top-level; live recount) --> **8,358** | <!-- Re-aim (corr-w25-lsr-doccell): 86 -> 107 --> 107 | 16 | <!-- Re-aim (corr-w25-audit-mega2): fused-tip recount -- files 7 -> 8 (+guest_apic.rs), top-level 6,367 -> 7,710, unsafe{ 74 -> 86, asm 15 -> 16 (mega2 +53 SAFETY comments in vm.rs/main.rs/serial.rs fused with pending legs) --> <!-- Re-aim (w13-guest-oom): -9 top-level LoC -- vm.rs MAX_GMEM_MAPPINGS/map_leaf err print + fmt normalization at lane tip --> <!-- Re-aim (corr-w25-lsr-doccell): vm 53/1 -> 70/1 --> `vm` 70/1 <!-- Re-aim (corr-w25-audit-mega2): vm.rs splits re-derived -- unsafe{ 37 -> 53, asm 0 -> 1 --> <!-- Re-aim (sweep-w16-census): vm.rs unsafe 35 -> 37 -- fused-tip recount at sweep head -->, `main` 17/5, `serial` 9/5, `framebuffer` 8/3 (+1 unsafe impl), `panic` 2/2, `dma_domain` 0/0, `guest_apic` 0/0, `test` 0/0 <!-- Re-aim (corr-w25-lsr-doccell): serial 7/5 -> 9/5, framebuffer 7/3 -> 8/3 --> <!-- Re-aim (corr-w25-audit-mega2): serial/framebuffer splits re-derived + guest_apic row added --> <!-- Re-aim (merge-corr-w9-native-halt-console): 6,347 -> 6,352 (+3 -- corr-exp-irq main.rs drain legs fused at merged tip) --> <!-- Re-aim (merge-w9-native-halt-console): 6,341 -> 6,347 (+6 -- impl vm.rs inject-door legs fused at merged tip) --> <!-- Re-aim (w9-native-halt-console): 6,341 -> 6,347 (+6 -- vm.rs inject doors + Option field arms) --> <!-- Re-aim (merge-corr-ipc-fase1): cluster/total cells re-derived at merged tip -- ipc-fase1 chain fused --> <!-- Re-aim (corr-w6-gmem-large-map): 6,341 -> 6,341 (+56 -- merged union's A-D1-9 map_leaf + leaf-unit unwind sweep in vm.rs) --> <!-- Re-aim (merge-w4-bzimage-consumer): 6,169 -> 6,341 (+116 -- w4-bzimage-consumer vm.rs/vmx.rs sregs+vmxrun legs fused at merged tip + corr legs; re-derived in-pin) --> <!-- Re-aim (merge-w2-i3b-kvm-intel): 6,168 -> 6,169 (+1) --> <!-- Re-aim (merge-w2-vcpu-sregs-72): 5,850 -> 6,168 (+318 -- VcpuSregImage + door), unsafe 72 -> 74 --> |||| <!-- Re-aim (merge-corr-ipc-fase2): fused-tip recount 160,265 (ipc-fase2 chain +616 net; unsafe 637 -> 639 union twins) -->
| **total** | **250** | <!-- Re-aim (merge-corr-w25-cur-rev integrator): fused-tip recount -- kernel/src 167,893 -> 169,128 (+1,235: fix-acpi + fix-tlb + corr-cur IVRS legs fused since last cell) --> <!-- Re-aim (merge-fix-irq-ipi integrator): 169,664 -> 170,132 (F-IRQ-1..10 heal legs fused at merged tip) --> <!-- Re-aim (merge-fix-loader-spawn integrator): 170,132 -> 170,409 (F-LS-1..7 heal legs fused at merged tip) --> <!-- Re-aim (merge-fix-fault-entry integrator): 170,409 -> 170,969 --> <!-- Re-aim (merge-fix-w25-vspace-memory integrator): 170,969 -> 171,493 (+524: F-VS-1..10 mm/cap/syscall/iommu/pci/top heal legs fused at merged tip) --> <!-- Re-aim (corr-w25-lsr-doccell): 171,493 -> 173,581 -- F-LSR-1 heal: doc cell catches the pin-asserted live dir_loc recount (wc -l +1 per unterminated file; test.rs edge) at corr tip d298fd295 --> <!-- Re-aim (merge-corr-w25-lsr-doccell integrator): 173,581 -> 173,647 (+66 F-CLR-REV space.rs legs) --> <!-- Re-aim (merge-corr-w25-ipc-pairing): 173,804 -> 173,897 (+93 ipc-pairing heals: syscall +57, sched +20, arch +16) --> <!-- Re-aim (merge-corr-w25-ipc-doors): 173,647 -> 173,804 (+157 ipc-doors heals: sched +92, ipc +65) --> <!-- Re-aim (merge-corr-w25-pmm-freedoc): 173,897 -> 173,903 (+6 mm/pmm.rs free() doc heal) --> <!-- Re-aim (merge-corr-w25-vcpu-pending-relatch): 173,903 -> 174,007 (+104 top-level vm.rs pending-relatch heals) --> <!-- Re-aim (merge-corr-w25-space-doors): 174,035 -> 174,754 (+719 cap/space.rs F-SD door-arm heals) --> <!-- Re-aim (merge-corr-w25-vmx-rip-order): 174,007 -> 174,035 (+28 arch/x86_64 vmx.rs+vmxrun.rs rip-order heals) --> <!-- Re-aim (corr-w25-ld2-bootinfo): 174,805 -> 174,942 (+137: loader/ +88 F-LD2-1 provenance gate + top-level +49 F-LD2-3 spawn-boundary legs, fused at corr tip) --> <!-- Re-aim (merge-corr-w25-vcpu-lifecycle-order): 174,754 -> 174,805 (+51 lifecycle heals: cap +19, vm +26, top-level +6) --> <!-- Re-aim (merge-corr-w25-io-irte): 174,942 -> 175,000 (+58 iommu F-IO-1/2/3 heal legs) --> <!-- Re-aim (merge-corr-w25-io-amd): 175,000 -> 175,070 (+70 iommu/ F-IO-4+F-IO-5 heal legs fused at merged tip) --> <!-- Re-aim (merge-corr-w25-sched-switch-reap): 175,070 -> 175,164 (+94 sched heal legs fused at merged tip) --> <!-- Re-aim (merge-corr-w25-sched-affinity-wake): 175,164 -> 175,270 (+106 sched heal legs fused at merged tip) --> <!-- Re-aim (corr-w25-ld2-residues): 175,270 -> 175,319 (+49 heal legs: elf +22 / ustar +11 / consumer +3 / main +13) --> <!-- Re-aim (corr-w25-sched-nits): 175,270 -> 175,410 (+140 sched heal legs at lane tip; unsafe carried 842) --> <!-- Re-aim (merge-corr-w25-sched-nits integrator): 175,319 -> 175,459 (+140 sched-nits legs fused on the ld2-residues tip; live recount) --> **175,459** | <!-- Re-aim (merge-w25-fix-untyped-retype integrator): fused-tip recount -- kernel/src 167,391 -> 167,501 (+110 cap/space+untyped heal legs: scrub-at-carve + registry quota + overlap guards; unsafe 657 -> 658 / .expect 209 -> 210 / asm 144 / files 250 carried) --> <!-- Re-aim (merge-w25-fix-ipc-signal-wake integrator): fused-tip recount -- kernel/src 167,338 -> 167,391 (+53 ipc-signal-wake heal legs: abi.rs IRQ-drain gen-carry + space.rs owner-signal + interrupts.rs fault-forward; unsafe 657 / .expect 209 / asm 144 / files 250 carried) --> <!-- Re-aim (merge-corr-w25-fix-capspace-rev integrator): fused-tip recount -- kernel/src 167,319 -> 167,338 (+19 space.rs/cdt.rs F-CFX-REV heal legs: honest comments + RETIRED-arm keep-counted; unsafe 657 / .expect 209 / files 250 carried) --> <!-- Re-aim (merge-fix-w25-loader integrator): fused-tip recount -- kernel/src 167,220 -> 167,319 (+99 loader/elf/component F-LD heal legs; unsafe 657 / asm 144 / files 250 carried) --> <!-- Re-aim (merge-fix-w25-capspace integrator): fused-tip recount -- kernel/src 167,177 -> 167,220 (+43 cdt/space F-CS heal legs; unsafe 657 / asm 144 / files 250 carried) --> <!-- Re-aim (merge-fix-irq-ipi integrator): 672 -> 677 (unsafe{ total across without_interrupts/send_icr_atomic/unquarantine legs) --> <!-- Re-aim (merge-fix-w25-vspace-memory integrator): 677 -> 682 --> <!-- Re-aim (corr-w25-ld2-bootinfo): 830 -> 832 (+2 BOOT_INFO provenance reads in loader/mod.rs) --> <!-- Re-aim (corr-w25-lsr-doccell): 682 -> 830 --> <!-- Re-aim (corr-w25-io-amd): 832 -> 834 (+2 amd_vi unsafe{ legs) --> <!-- Re-aim (merge-corr-w25-sched-switch-reap): 834 -> 835 (+1 IPI SAFETY leg) --> <!-- Re-aim (merge-rev-corr-sched-switch-reap integrator): F-SSR-REV-2 heal -- 838 -> 842 (live recount; -4 carried-in drift since io-amd) --> <!-- Re-aim (merge-corr-w25-sched-affinity-wake): 835 -> 838 (+3 unsafe{ legs in wake/affinity arms) --> **842** | <!-- Re-aim (merge-fix-irq-ipi integrator): 147 -> 149 (asm-touching legs fused) --> <!-- Re-aim (merge-fix-w25-vspace-memory integrator): 149 -> 153 --> <!-- Re-aim (corr-w25-lsr-doccell): 153 -> 171 --> **171** <!-- Re-aim (merge-corr-w25-audit-mega2 integrator): fused-tip recount -- kernel/src 167,131 -> 167,177 (+46 corr-corr-vu heal legs + merged unions at merged tip; unsafe 657 / asm 144 / files 250 carried) --> <!-- Re-aim (corr-w25-audit-mega2): fused-tip recount at corr head -- kernel/src 166,862 -> 167,131 (+269: mega2 +143 SAFETY-comment/Option legs fused with pending unre-aimed legs), unsafe{ 658 -> 657 (svm.rs dead wrapper), asm 144 / files 250 carried --> <!-- Re-aim (merge-w25-sys2-atomicity integrator): fused-tip recount -- kernel/src 166,717 -> 166,862 (+145 atomicity legs: syscall dispatch + scheduler gen-wake machinery), unsafe 658 / asm 144 / files 250 carried --> <!-- Re-aim (merge-w25-ucv-aliasing integrator): fused-tip recount -- kernel/src 166,560 -> 166,717 (+157 ucv-aliasing kernel legs: interrupts/usercopy/syscall/vmm/idt), unsafe{ 659 -> 658 (-1 cast-site cleanup), asm 144 / files 250 carried --> <!-- Re-aim (merge-w25-sys2-vspace integrator): fused-tip recount -- files 248 -> 250 (+guest_apic.rs +guest_apic_runtime.rs), kernel/src 161,421 -> 166,560 (+5,139 -- vspace-lifecycle + guest-apic + earlier fix-lane legs fused since sweep-w16), unsafe{ 645 -> 659, asm 141 -> 144 --> <!-- Re-aim (sweep-w16-census): kernel/src 161,091 -> 161,421 (+330), unsafe 639 -> 645 -- fused-tip recount at sweep head --> <!-- Re-aim (merge-w13-guest-oom union): 160,188 -> 161,091 -- fused-tip recount (ipc-fase4 + w13-self-ipi + w-guest-oom legs) --> | <!-- Re-aim (w13-guest-oom): live recount at lane tip -- lane legs +37 + fmt normalization net -24 --> <!-- Re-aim (w10-guest-tick): +17 kernel/src LoC -- vmxrun.rs inject ty-encoding fused at merged tip 160,153 -> 160,170; unsafe/asm unchanged --> <!-- Re-aim (merge-corr-ipc-fase3): ipc-fase3 chain fused at merged tip -- rights-narrowing removal + promoted-case elimination net -112 LoC, unsafe 639 -> 638 --> sums re-derived in-pin <!-- Re-aim (merge-corr-w9-native-halt-console): 158,856 -> 159,621 (+765 -- exp-irq chain kernel legs fused at merged tip; unsafe 637 / asm 141 / files 248 carried) --> <!-- Re-aim (merge-w9-native-halt-console): 158,670 -> 158,856 (+186 -- impl vm.rs/vmx.rs/vmxrun.rs legs fused at merged tip), unsafe 633 -> 637 (+4) --> <!-- Re-aim (w9-native-halt-console): 156,107 -> 156,293 (+186 -- inject doors + 0x4016 consume + census arms) --> <!-- Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip -- rev-w9 + exp-revoke chains fused + corr F-W9INS-REV-1/2 legs --> <!-- Re-aim (merge-exp-revoke): 156,440 -> 158,670 (+275 -- F-EXP-REV-1..3 kernel legs fused at merged tip: space.rs drain+cascade+scope, cdt.rs has_live_children/mark_deleted+phantom collapse, scheduler notification+wake/reap; unsafe 628 / asm 141 unchanged) --> <!-- Re-aim (merge-corr-ipc-fase1): union marker chain carried -- Re-aim (corr-w5-sharedframe-protect-leaf), Re-aim (corr-w5-rights-narrowing), Re-aim (corr-w6-gmem-large-map), Re-aim (corr-w6-sf-dma-program), Re-aim (w6-dma-bind-perms), Re-aim (corr-w6-dma-bind-perms), Re-aim (merge-w7-dma-bind-perms) --> <!-- Re-aim (merge-corr-ipc-fase1): cluster/total cells re-derived at merged tip -- ipc-fase1 chain fused --> <!-- Re-aim (rev-w9-iommu-nested-shadow): 156,440 -> 157,087 (+647 -- w9-iommu-nested-shadow kernel/src legs fused at merged tip; live recount) --> <!-- Re-aim (w9-iommu-nested-shadow): 155,935 -> 156,582 (+647 -- fl_mappings record + door legs; unsafe/asm unmoved) --> <!-- Re-aim (corr-w8-sparse-init-null): 156,423 -> 156,440 (+17 -- the unioned EFER arm in vmx.rs); unsafe 626 -> 628 (+2) --> <!-- Re-aim (merge-corr-w8-dma-bind-widen): 156,248 -> 156,423 (+175 -- linux-init chain legs fused at merged tip; unsafe 613 -> 626) --> <!-- Re-aim (w8-sparse-init-null): 155,935 -> 156,107 (+172 -- w7 vmx/vmxrun legs carried + w8 EFER.LMA compose) --> <!-- Re-aim (corr-w8-dma-bind-widen): 155,935 -> 156,248 (+313 -- w8 impl/rev kernel legs (A-D1-12 door/arm ~311) fused at merged tip + corr F-W8DBW-REV-1 row_found gate legs; live recount at corr head) --> <!-- Re-aim (merge-corr-w7-iommu-multi-device): 155,907 -> 155,935 (+28 -- corr-iommu kernel legs fused at merged tip; defect pins flip green) --> <!-- Re-aim (merge-w7-sf-dma-unbind): 155,562 -> 155,907 (+345 -- dma-unbind chain kernel legs fused at merged tip) --> <!-- Re-aim (corr-w7-sf-dma-unbind): 155,401 -> 155,746 (+345 -- union's w7 impl/rev kernel legs + corr F-W7DU-REV-1/2 legs; live recount at corr head) --> <!-- Re-aim (merge-w7-iommu-multi-device): 155,401 -> 155,562 (+161 -- A-D1-11 legs fused at merged tip) --> <!-- Re-aim (merge-w6-dma-bind-perms): 155,401 -> 155,401 (+187 -- A-D1-10 bind_perms leg + dma-program chain union fused at corr union tip) --> <!-- Re-aim (w6-dma-bind-perms): +147 kernel/src LoC -- A-D1-10 bind_perms arg + protect lockstep --> <!-- Re-aim (corr-w6-gmem-large-map): 155,401 -> 155,401 (+154 -- merged union's A-D1-9 leaf arm (+149) + F-W6GLM-REV-2 doc-block re-aim (+5); live recount at corr head) --> <!-- Re-aim (corr-w6-sf-dma-program): +140 space.rs corrective legs carried at merged tip --> <!-- Re-aim (merge-w6-sf-dma-program): 154,341 -> 155,401 (+719 -- dma-program chain fused at merged tip; unsafe 613 -> 765, asm 141) --> <!-- Re-aim (corr-w4-bzimage-consumer): 153,873 -> 154,341 (+468 -- w4-bzimage-consumer kernel/src legs fused at merged tip + corr F-W4BZ-REV-1/4/5 legs) --> <!-- Re-aim (corr-w5-rights-narrowing): 153,549 -> 153,873 (+324 -- A-D1-8 narrowing arm + bound ledger (+301) fused with the F-W5RN-REV-1 covering-leaf bound consult at merged head) --> <!-- Re-aim (merge-w5-sharedframe-protect-leaf): 153,522 -> 153,549 (+27 -- SharedInstall.leaf_pages + leaf-coverage select at merged tip) --> <!-- Re-aim (corr-w5-sharedframe-protect-leaf): 153,412 -> 153,439 (+27 -- leaf-coverage selection carried at merged head) --> <!-- Re-aim (merge-w5-sharedframe-uc-iomem): 153,412 -> 153,522 (+103 -- A-D1-7 UC/IoMem legs + PAT_LARGE at merged tip) --> <!-- Re-aim (merge-w5-sharedframe-nested): 153,355 -> 153,412 (+57 -- A-D1-6 nested derive leg at merged tip) --> <!-- Re-aim (w4-sharedframe-1gib): 153,135 -> 153,318 (+183 -- A-D1-5 gigantic leg + map_gigantic_page + test_create_frame_1g) --> <!-- Re-aim (merge-w3-sharedframe-protect): 152,729 -> 153,135 (+406 -- A-D1-4 at merged tip) --> <!-- Re-aim (merge-w3-sharedframe-2mib+dma-bind): 152,373 -> 152,729 (+356 -- both chains' door code at merged tip) --> <!-- Re-aim (corr-w3-sharedframe-2mib): 152,360 -> 152,373 (+13) --> <!-- Re-aim (w8-sparse-init-null): unsafe 613 -> 628 (+15 -- w7 legs +12, w8 compose +3) --> <!-- Re-aim (corr-w4-bzimage-consumer): unsafe 599 -> 613 (+14 -- merged union + corr vmxrun EFER/PDPTE gate legs); asm unchanged --> <!-- Re-aim (w4-sharedframe-1gib): unsafe 597 -> 599 + asm 140 -> 141 (map_gigantic_page invlpg) --> <!-- Re-aim (w3-sharedframe-2mib): 152,263 -> 152,360 (+97 -- A-D1-2 sharedframe huge leg) --> <!-- Re-aim (merge-w2-i3b-kvm-intel): 152,249 -> 152,263 (+14 -- selftest Minimal-profile + teardowns) --> <!-- Re-aim (merge-w2-sharedframe-d1+sregs): **151,585** (the sharedframe-side tip, **150,618** -> **151,585** +967) merged with the sregs tip **151,270** -> **152,249** (+979 combined; re-derived at merged tip) --> <!-- Re-aim (merge-w2-vcpu-sregs-72): 150,618 -> 151,270 (+652 -- SYS_VCPU_SREGS door + VcpuSreg backends + sregs VMCS map), unsafe 590 -> 597 --> <!-- Re-aim (merge-w1-vmx-exec-kvm): 150,082 -> 150,618 (+536), files 246 -> 247 --> <!-- Re-aim (w1-reclaim-thread): 149,637 -> 150,050 (+413) --> <!-- Re-aim (merge-w1-reclaim-thread): 150,050 -> 150,082 (+32) --> <!-- Re-aim (corr-registry-2-r1): 149,631 -> 149,637 (+6) --> <!-- Re-aim (cnode-gates-d1): 149,582 -> 149,631 (+49) --> <!-- Re-aim (exit-status-r1-corr): 149,205 -> 149,294 (+89) --> <!-- Re-aim (exit-status-1): 149,011 -> 149,205 (+194) --> <!-- Re-aim (merge class-2): cells re-derived at merged tip --> <!-- Re-aim (class2-r2-corr): 148,868 -> 148,960 --> <!-- Re-aim (a-class2-corr): 148,753 -> 148,868 --> <!-- Re-aim (a-class-rrc-corr): cells re-derived --> <!-- Re-aim (a-class-rrc-rev-corr): cells re-derived -- epoch machinery + probe deletion net -100 --> <!-- Re-aim (a-class-rrc-rev-c-corr): cells re-derived -- fused single-path enable + cap-epoch removal net -3 --> <!-- Re-aim (merge exit-status-1): 149,294 -> 149,448 (+154 merged-tip re-derivation) --> <!-- Re-aim (merge class3-r2): 149,448 -> 149,520 (+72) --> <!-- Re-aim (class3-r3-corr): 149,520 -> 149,582 (+62) -->  | <!-- Re-aim (merge-corr-exp-irq): fused-tip recount 158,476 (wave1 cell + exp-irq legs) --> <!-- Re-aim (merge-corr-w10-ddenv-effective-scope): fused-tip recount 159,463 (wave1 cell + w10-ddenv legs) --> <!-- Re-aim (merge-corr-w10-ddenv-effective-scope): fused-tip recount 160,267 (wave1 159,621 + w10-ddenv legs +28) --> <!-- Re-aim (merge-corr-ipc-fase2): fused-tip recount 160,265 (ipc-fase2 chain +616 net; unsafe 637 -> 639 union twins) -->




### 3.1 `arch/` splits (per the 39.4-refresh convention)

| sub-cluster | file set | unsafe | asm |
| --- | --- | ---: | ---: |
| VMX (kept mechanism) | `x86_64/vmx.rs` (3,234 lines); `x86_64/vmxrun.rs` (1,627 lines) | <!-- Re-aim (corr-w25-lsr-doccell): 150 -> 193 --> **193** <!-- Re-aim (corr-w25-audit-mega2): fused-tip recount -- vmx 2,599 -> 2,996 / vmxrun 587 -> 1,562, unsafe{ 136 -> 150 --> <!-- Re-aim (sweep-w16-census): VMX unsafe 108 -> 136 (vmx 112 + vmxrun 24), vmx.rs 2,442 -> 2,599 / vmxrun.rs 562 -> 587 -- fused-tip recount at sweep head --> <!-- Re-aim (merge-w9-native-halt-console): vmx 2,373 -> 2,442 / vmxrun 451 -> 562, unsafe 106 -> 108 — impl interruption-info capture + inject consume + timer arm fused at merged tip --> <!-- Re-aim (w9-native-halt-console): vmx 2,353 -> 2,422 / vmxrun 451 -> 562, unsafe 106 -> 108 — interruption-info capture + inject consume + timer arm --> <!-- Re-aim (merge-corr-w8-sparse-init-null): vmx 2,356 -> 2,373 / unsafe 104 -> 106 — unioned EFER arm forward+re-derive --> <!-- Re-aim (corr-w7-linux-guest-init): vmx 2,339 -> 2,356 / unsafe 103 -> 104 — F-W7LGI-REV-3 EFER LMA-compose arm in sreg_effective + sync callsites in both apply paths --> <!-- Re-aim (w8-sparse-init-null): vmx 2,255 -> 2,353 / vmxrun 362 -> 451, unsafe 97 -> 106 — w7 nested-KVM legs carried (PR #99) + w8 EFER.LMA compose --> <!-- Re-aim (w4-bzimage-consumer): vmx 2,139 -> 2,255 / vmxrun 284 -> 362, unsafe 92 -> 97 — guest-PDPTR authoring + CR0.PG-write emulation + EPT translate_gpa --> | <!-- Re-aim (corr-w25-lsr-doccell): 20 -> 27 --> **27** | <!-- Re-aim (corr-w25-audit-mega2): VMX asm re-derived -- 18 -> 20 --> <!-- Re-aim (w7-linux-guest-init): vmx 2,255 -> 2,339 / vmxrun 362 -> 451, unsafe 97 -> 103 — entry-ctl bit9 re-glue + CR4 shadow/emulate + entry-fail image + CR-access arms --> <!-- Re-aim (w4-bzimage-consumer): vmx 2,139 -> 2,255 / vmxrun 284 -> 362, unsafe 92 -> 97 — guest-PDPTR authoring + CR0.PG-write emulation + EPT translate_gpa -->
| SVM (kept mechanism) | `x86_64/svm.rs` (2,349 lines) | <!-- Re-aim (corr-w25-lsr-doccell): 35 -> 71 --> **71** | <!-- Re-aim (corr-w25-lsr-doccell): 6 -> 14 --> **14** | <!-- Re-aim (corr-w25-audit-mega2): fused-tip recount -- svm.rs 1,837 -> 1,932, unsafe{ 41 -> 35 (-1 dead wrapper + pending drift) --> <!-- Re-aim (sweep-w16-census): svm.rs 1,751 -> 1,837 -- fused-tip recount at sweep head --> |
| SMP / AP bootstrap | `smp.rs` (2,633) 61/10; `bootstrap_slot.rs` 4/0; `bootstrap_deadline.rs` 3/1; `smp_bootstrap_model.rs` 0/0 | <!-- Re-aim (corr-w25-lsr-doccell): 55 -> 68 --> 68 | 11 | <!-- Re-aim (corr-w25-audit-mega2): fused-tip recount -- smp 2,502 -> 2,559 (mega2 SAFETY hoists fused with pending legs), cluster unsafe{ 65 -> 55 -->
| IDT / interrupts / PIC / GDT / TSS | `idt.rs` 10/5; `interrupts.rs` 20/13; `pic.rs` 3/1; `gdt.rs` 1/4; `tss.rs` 5/0 | 39 | <!-- Re-aim (corr-w25-lsr-doccell): 20 -> 23 --> 23 |
| context switch / FPU | `context.rs` | <!-- Re-aim (corr-w25-lsr-doccell): 12 -> 20 --> 20 | <!-- Re-aim (corr-w25-lsr-doccell): 16 -> 19 --> 19 |
| timers | `pre_if_hpet.rs` 6/2; `pre_if_pm_timer.rs` 3/2; `timer.rs` 4/1; `hpet_temp_enable.rs` 0/0; `tsc_hpet_calibration.rs` 0/0 | 13 | 5 |
| IOAPIC | `ioapic.rs` | 5 | 0 |
| syscall entry (arch side) | `x86_64/syscall.rs` | 12 | 8 |
| module roots + hypervisor façade | `arch/mod.rs` 1/0; `x86_64/mod.rs` 14/5; `hypervisor/{mod,backend,cpu}.rs` 0/0 | <!-- Re-aim (corr-w25-lsr-doccell): 13 -> 15 --> 15 | 5 |
| **arch total** | 25 files, <!-- Re-aim (merge-corr-w25-ipc-pairing): 21,617 -> 21,633 (+16 arch/x86_64/syscall.rs gate leg) --> <!-- Re-aim (merge-corr-w25-vmx-rip-order): 21,633 -> 21,661 (+28 arch/x86_64 vmx.rs+vmxrun.rs rip-order heals) --> 21,661 LoC | <!-- Re-aim (corr-w25-lsr-doccell): 320 -> 436 --> **436** <!-- Re-aim (corr-w25-audit-mega2): fused-tip recount -- arch/ 18,363 -> 20,164, unsafe{ 336 -> 320 --> <!-- Re-aim (sweep-w16-census): arch/ 18,182 -> 18,363, unsafe 332 -> 336 -- fused-tip recount at sweep head --> <!-- Re-aim (merge-w10-guest-tick): 18,165 -> 18,182 (+17 — vmxrun.rs inject ty-encoding fused at merged tip) --> <!-- Re-aim (merge-corr-ipc-fase3): live recount 18,150 -> 18,165 (+15 — ipc-fase3 arch legs fused at merged tip) --> <!-- Re-aim (merge-corr-w9-native-halt-console): 18,026 -> 18,150 (+124 — exp-irq idt.rs legs fused at merged tip) --> <!-- Re-aim (merge-w9-native-halt-console): 17,846 -> 18,026 (+180) / unsafe 328 -> 332 (+4) — impl vmx/vmxrun legs fused at merged tip --> <!-- Re-aim (w9-native-halt-console): 17,805 -> 17,985 (+180) / unsafe 328 -> 332 (+4) --> <!-- Re-aim (corr-w8-sparse-init-null): 17,808 -> 17,825 / unsafe 326 -> 328 — the unioned EFER arm in vmx.rs --> <!-- Re-aim (corr-w7-linux-guest-init): 17,791 -> 17,808 (+17 — F-W7LGI-REV-3 vmx.rs EFER arm), unsafe 325 -> 326 --> <!-- Re-aim (w8-sparse-init-null): 17,633 -> 17,805 (+172) / unsafe 313 -> 328 (+15) — w7 legs carried + w8 compose --> <!-- Re-aim (corr-w4-bzimage-consumer): 17,618 -> 17,633 (+15 — F-W4BZ-REV-4/5 vmxrun CR-access propagation + EFER.LMA-gated PDPT repair), unsafe 312 -> 313 --> | <!-- Re-aim (corr-w25-lsr-doccell): 91 -> 112 --> **112** | <!-- Re-aim (corr-w25-audit-mega2): arch asm re-derived -- 89 -> 91 --> <!-- Re-aim (w7-linux-guest-init): 17,633 -> 17,791 (+158 — vmx/vmxrun linux-guest-init legs), unsafe 313 -> 325 --> <!-- Re-aim (corr-w4-bzimage-consumer): 17,618 -> 17,633 (+15 — F-W4BZ-REV-4/5 vmxrun CR-access propagation + EFER.LMA-gated PDPT repair), unsafe 312 -> 313 -->

## 4. Ring-0 device knowledge vs the roadmap's whitelist

The roadmap's row verbatim (Phase 42, 42.2):

> "TCB statement: Ring-0 LoC/unsafe count, list of Ring-0 device knowledge
> (should be: PCI ECAM read, IOMMU, APIC/IOAPIC, timers, serial debug —
> nothing else)"

**Honesty convention (verbatim, carried):** a device-knowledge row is
"code that knows the device" — probe/write/config/MMIO/port I/O — never
"code that merely parses a table". Table parsing is named only where it
feeds a member or a delta; a parse-only file set is never counted as
device knowledge.

### 4.1 Conformance cells — the whitelist members

| member | file set | LoC | what the code actually does |
| --- | --- | ---: | --- |
| **PCI ECAM** | `pci/{mod,topology,device,capchain,ecam}.rs` | <!-- Re-aim (corr-w25-lsr-doccell): 1,261 -> 1,342 --> 1,342 | Enumerates BDF through the MCFG ECAM window (`topology`/`device`), walks capability chains (`capchain`, the §6.5 unsafe-capability analysis, the MSI-X cap walk), maps ECAM pages into the physmap and reads dwords (`ecam::read_dword_phys` → `read_config_u32`/`read_config_dword`/`read_config_dump`). **Plus a bounded config-write leg — the member's bound amended in place at 42.6 to "PCI ECAM read + bounded-config-write leg (BDF-scoped, 4B, gate-checked)"; the flag's mechanics stay verbatim at §4.3.** The Navi33 policy lives outside Ring 0 (`tools/navi33_candidates.py` since 39.7). |
| **IOMMU** | `iommu/` (14 files: `mod`, `intel_vtd`, `amd_vi`, `intel_ir`, `intel_encoding`, `amd_encoding`, `intel_caps`, `intel_invscope`, `fault`, `domain`, `scope`, `bounds`, `tables`, `selftest`) | <!-- Re-aim (corr-w25-lsr-doccell): 7,872 -> 9,326 --> <!-- Re-aim (merge-corr-w25-io-irte): 9,326 -> 9,384 --> <!-- Re-aim (merge-corr-w25-io-amd): 9,384 -> 9,454 (+70 amd_vi F-IO-4 mint journal + mod.rs F-IO-5 legs fused at merged tip) --> 9,454 | Programs the translation machinery: DMAR root/context-table entries (`intel_vtd`, <!-- Re-aim (corr-w25-lsr-doccell): 36 -> 39 --> 39 volatile sites), GCMD.TE translation enable behind `iommu-program-confirm`, IOTLB invalidation drains, IVHD/DTE side (`amd_vi`, <!-- Re-aim (corr-w25-lsr-doccell): 15 -> 16 --> <!-- Re-aim (corr-w25-io-amd): 16 -> 18 (+2 mint-rewind volatile legs) --> 18), FRCD fault drain → `Quarantined` (`fault.rs`), IRTE/IR surface (`intel_ir`). |
| **APIC/IOAPIC** | `x86_64/ioapic.rs` (<!-- Re-aim (corr-w25-lsr-doccell): 201 -> 243 --> 243), `idt.rs`, `smp.rs` (<!-- Re-aim (corr-w25-lsr-doccell): 2,493 -> 2,633 --> 2,633), `bootstrap_slot.rs`, `timer.rs`, `mm/{mod,vmm,tlb}.rs`, `acpi/madt.rs` | — | IOAPIC IOREGSEL/IOWIN window at `0xFEC0_0000` + `mask()` (`ioapic.rs`); LAPIC EOI writes at `0xFEE0_0000+0xB0` (`idt.rs`, `x86_64/mod.rs` `lapic_write`, `timer.rs`); `smp.rs` ICR writes + the INIT/SIPI sequence + the `0x8000` trampoline payload stores (`bootstrap_slot.rs`); `madt.rs` is the APIC-ID/IOAPIC *table parse* — the knowledge source, never a device write; `mm/{mod,vmm}` map the LAPIC/IOAPIC physmap pages with UC hygiene, `tlb.rs` carries `LAPIC_BASE` for shootdown vectors. |
| **timers** | `x86_64/timer.rs` (<!-- Re-aim (corr-w25-lsr-doccell): 109 -> 114 --> 114), `smp.rs` (the PIT delay), `pre_if_hpet.rs` (<!-- Re-aim (corr-w25-lsr-doccell): 1,565 -> 1,568 --> 1,568), `pre_if_pm_timer.rs` (<!-- Re-aim (corr-w25-lsr-doccell): 678 -> 679 --> 679), `hpet_temp_enable.rs` + `tsc_hpet_calibration.rs` (pure models), `acpi/{hpet,fadt}.rs` (parse side) | — | PIT channel-0 programming `0x40`/`0x43` (`timer.rs`); the PIT channel-2/`0x61` micro-delay the INIT-SIPI wait uses (`smp.rs`); HPET MMIO volatile reads + the F.0E-only General-Configuration `0x10` store + `invlpg` (`pre_if_hpet.rs`); PM-timer `inl`/MMIO reads (`pre_if_pm_timer.rs`). `hpet_temp_enable.rs`/`tsc_hpet_calibration.rs` carry zero MMIO — pure models driving the access; `acpi/{hpet,fadt}.rs` are table parse only. |
| **serial debug** | `serial.rs` | <!-- Re-aim (corr-w25-lsr-doccell): 204 -> 435 --> 435 | 16550-compatible UART at COM1 `0x3F8` — `outb`/`inb` port I/O + self-test, the debug-output device. |

### 4.2 Named deltas — the honest "something else" (each with class + file set)

| # | delta | class | file set | substance |
| --- | --- | --- | --- | --- |
| (a) | `framebuffer.rs` (<!-- Re-aim (corr-w25-lsr-doccell): 359 -> 366 --> 366 lines) | display writer | `kernel/src/framebuffer.rs` | UEFI-GOP-sourced pixel writes through the physmap (5 volatile sites + the tree's single `unsafe impl` at :110). Headless evidence never uses it — the fb+PS/2 profile is the QEMU-side display fixture; no PS/2 driver exists in Ring 0. |
| (b) | `virtio/transport.rs` (<!-- Re-aim (corr-w25-lsr-doccell): 396 -> 481 --> 481 lines) | boot transport | `kernel/src/virtio/transport.rs` (+ `boot_selftest.rs`) | The `pci-program`-gated virtio-blk boot transport's MMIO surface — `read_volatile`/`write_volatile` on the physmap'd BAR window (all 7 virtio-cluster unsafe); the surviving in-kernel device consumer — the `[PHASE4]` boot binding's carrier. |
| (c) | `pic.rs` (<!-- Re-aim (corr-w25-lsr-doccell): 27 -> 30 --> 30 lines) | boot hygiene | `kernel/src/arch/x86_64/pic.rs` | Legacy-8259 masking — `PIC1_DATA` `0x21` / `PIC2_DATA` `0xA1` ← `0xFF` on the APIC switch-over. |
| (d) | `svm.rs` / `vmx.rs` | privileged CPU-extension mechanism — TCB-relevant, not a "device" in the whitelist's sense (named so the statement is exact) | `x86_64/svm.rs` (<!-- Re-aim (corr-w25-lsr-doccell): 1,649 -> 2,349 --> 2,349), `x86_64/vmx.rs` (<!-- Re-aim (corr-w25-lsr-doccell): 1,656 -> 3,234 --> 3,234) | The kept R0.5 hypervisor mechanism: VMXON lifecycle, VMCB/VMCS setup, EPT/NPT machinery, MSR bitmaps, exit dispatch — <!-- Re-aim (corr-w25-lsr-doccell): 40+82 -> 71+139, 6+17 -> 14+27, 21/61 -> 26/42 --> 71+139 unsafe, 14+27 `asm!`, the 26/42 MSR sites. |

| (e) | `acpi/` (9 files, <!-- Re-aim (corr-w25-lsr-doccell): 2,879 -> 3,154 --> 3,154 lines) | firmware-table parsing | `acpi/{rsdp,sdt,mcfg,madt,fadt,hpet,dmar,ivrs,mod}.rs` | Parses firmware tables (RSDP/XSDT, MCFG, MADT, FADT, HPET, DMAR, IVRS) — reads firmware tables, not devices; zero MMIO sites in the set. |

### 4.3 Flagged — exceeds a member's literal bound (finding for the architect)

**F-42-2-1 — the PCI cluster carries a bounded *write* leg beyond the
whitelist's literal "PCI ECAM read":** `SYS_DEVICE_CFG` (row 75, A-32-4;
door at `cap/space.rs:3087–3223`) reaches `ecam.rs`:
`door_cfg_write_command` (`ecam.rs:376` — read-modify-write of the claimed
function's `PCI_COMMAND` under `PCI_COMMAND_DOOR_MASK`; the Memory +
Bus-Master enable the virtio-blk DMA path needs) and
`door_cfg_write_msix_mc` (`ecam.rs:421` — the MSI-X message-control
Enable/Function-Mask dword, the 36.4 leg), both through
`write_config_u32` (`ecam.rs:318`) → `write_dword_phys` MMIO store
(`ecam.rs:190`). The leg is bounded — two door-masked targets, claimed
functions only — but "read" it is not. Recorded for the architect's
disposition at 42.6, never smoothed into the member's "read-side" claim.

**Disposition landed at 42.6 (the architect's call, recorded in the
lane's input set): the member's bound is amended in place** — the
PCI ECAM whitelist entry now reads "read + bounded-config-write leg
(BDF-scoped, 4B, gate-checked)". The leg was always inside
device-mediation scope (`SYS_DEVICE_CFG` is the device-doors row the
boundary's supported claim rides); this doc's own delta-table
convention covers the honest posture — the member's cell carries the
amended bound, this flag's mechanics stay verbatim, and nothing about
the write leg's shape changed (two door-masked targets, claimed
functions only). Amended, never silently widened: the whitelist quote
above remains the roadmap's verbatim; the member's recorded bound is
what changed.

### 4.4 The coverage sweep (the sixth-delta check)

Method — every MMIO/port-access form in `kernel/src` was swept:
`inb|outb|inw|outw|inl|outl`/`Port::`/`x86_64::instructions::port`,
`read_volatile`/`write_volatile`, `core::ptr::write`, `asm!`-embedded
`in`/`out` insns, `wrmsr`/`rdmsr`/MSR sites, the known MMIO addresses
(`0xFEE0_0000`/`0xFEC0_0000`), and a foreign-driver signature set
(`nvme|ahci|xhci|usb|e1000|rtl|amdgpu|navi|edid|vesa|ide|ata`).

Result — every hit classifies inside a whitelist member or a named delta:

- **Port I/O** — `serial.rs` (17 sites, whitelist serial), `timer.rs` (4,
  timers), `smp.rs` (8 — the PIT ch-2/`0x61` INIT-SIPI delay, timers),
  `pre_if_pm_timer.rs` (2, timers), `pic.rs` (3, delta c). None elsewhere.
- **MMIO volatile** — `iommu/*` (52 sites, whitelist), `pci/ecam.rs` (2 —
  whitelist read + the §4.3 write leg), `ioapic.rs`/`idt.rs`/`smp.rs`/
  `bootstrap_slot.rs`/`mm/*` (APIC/IOAPIC member), `pre_if_hpet.rs`/
  `pre_if_pm_timer.rs`/`timer.rs` (timers), `framebuffer.rs` (5, delta a),
  `virtio/transport.rs` (7, delta b). None elsewhere.
- **MSR / CPU-feature access** — `svm.rs`/`vmx.rs` (delta d, the kept
  hypervisor mechanism), `x86_64/syscall.rs` (SYSCALL/SYSRET MSRs),
  `sched/scheduler.rs` (`IA32_GS_BASE`/`IA32_KERNEL_GS_BASE` context
  switch), `context.rs` (FPU) — CPU mechanism, not device knowledge.
- **Everything else** — `mm` page-table writes, `idt` entries, `vm.rs`
  vCPU field accesses, `loader`, `cap`, `ipc`, `sched`, `platform`,
  `component`, `object`, `dma_domain.rs`, `main.rs` boot path
  (`BOOT_INFO`/initrd/`hlt`) — kernel-internal memory only.
- **Foreign-driver signatures** — zero hits.

**No sixth device class found.** The single site exceeding a member's
literal bound is §4.3's flagged write leg — a direction extension on a
whitelisted member, not a new device.

## 5. The removal's before/after — recorded verbatim

The 39.4 removal (`b0379add`, "THE REMOVAL") per
`kernel/logs/solo-integration/r39-4-removal.cmd.txt` + the 41-inv recount
tail (`RING0_COMPONENT_INVENTORY` :149–178):

- `kernel/src/guest_control/` — REMOVED WHOLE: 5 files (`mod.rs`,
  `state.rs`, `wire.rs`, `fuzz_harness.rs`, **`wire-registry.toml`**);
  **16,823 lines** measured at the removal checkout (the plan's 16,576 was
  the earlier inventory snapshot); **84 `#[cfg(test)]` unit tests
  retired-named** (wire.rs 20, state.rs 63, fuzz_harness.rs 1). Absent at
  HEAD — verified.
- `kernel/build.rs` — REMOVED (159 lines, the embedded-payload generator).
- `kernel/src/main.rs` — 1773→1716.
- `kernel/src/arch/x86_64/hypervisor/mod.rs` — 152→97.
- **`svm.rs` 4160→1602** pre-mem-r1-corr, **1644** at this HEAD (1604 at
  the removal commit; the −2 is `be0b2ed4` 39-rev-corr's dead-MTRR-const
  removal per backend; +42 the mem-r1-corr generation/bound-grant
  plumbing).
- **`vmx.rs` 4096→1608** pre-mem-r1-corr, **1656** at this HEAD (1610 at
  removal; −2 same cause; +48 same plumbing).
- Removed features: `guest-control`, `linux-guest-debug`,
  `linux-guest-embedded-payload`, `hypervisor-linux-smoke`,
  `hypervisor-smoke`. Kept: `hypervisor{,-common,-svm,-vmx}`.
- Host suite floor **re-baselined 2536→2530** at 39.4 (−6 =
  `r05_vmexit_decode` retired-named); the floor at this lane's HEAD is
  §6's gate record.
- Unsafe/asm refresh verbatim: VMX **108→82 / asm 19→17**; SVM
  **53→40 / asm 7→6** (the 47 baseline was stale — the checkout measured
  53 pre-removal).

## 6. Gates re-derived at this lane's HEAD

| gate | command | result on this lane's tree |
| --- | --- | --- |
| ABI freeze | `tools/check-abi-freeze.sh` | `PASS: frozen surface identical to committed manifest` (exit 0) |
| host suite | `RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml` (neutral cwd `/tmp`) | **3348 passed / 0 failed / 19 ignored + 19 doctests** — re-derived post-a-mem-corr |
| kernel check | `cargo check -p veridian-kernel --target x86_64-unknown-none` | clean (exit 0) |
| kernel check, iommu-program | `cargo check -p veridian-kernel --target x86_64-unknown-none --features iommu-program` | clean (exit 0) |
| Ring-3 crates | `cargo check -p veridian-shared -p init -p libveridian -p vmm_smoke --target x86_64-unknown-none` | clean (exit 0) |

## 7. Findings for the architect

| finding | class | substance | owner |
| --- | --- | --- | --- |
| **F-42-2-1** | minor — member-bound exceeded | The PCI ECAM member carries a bounded **write** leg beyond the whitelist's literal "read" bound: `SYS_DEVICE_CFG` → `write_config_u32` → `door_cfg_write_command` (PCI_COMMAND RMW) + `door_cfg_write_msix_mc` (MSI-X MC) — §4.3. A direction extension on a whitelisted member, not a new device class; the sweep found no sixth. | the architect — **dispositioned at 42.6**: the whitelist entry amended in place ("read + bounded-config-write leg (BDF-scoped, 4B, gate-checked)") — §4.3's landed record |

## 8. The lane's own pins

`kernel/tests/r01a-host/src/r42_2.rs` — structural pins over this document:
the published counts **re-derived in-pin** from the stated convention
(the pin IS the re-derivation — the test walks `kernel/src`, applies the
lexical class, and compares to the published figures), the per-cluster
table sums to the totals, the arch sub-splits verbatim (VMX 82/17, SVM
40/6), the whitelist+deltas coverage (every named file set exists; the
sweep produced no unnamed MMIO sites — the single bound-exceeding leg is
named as F-42-2-1), the removal's before/after numbers verbatim, the
honesty sentences carried, the sidecar fields, the ledger row at END.

---

## 42.6 disposition tail (2026-09-23, PLAN-PHASE42 42.6 — status text only)

**F-42-2-1 dispositioned at 42.6 — the PCI ECAM whitelist entry
amended in place** (the architect's call, carried in the 42.6 lane's
input set verbatim): the member's recorded bound now reads "PCI ECAM
read + bounded-config-write leg (BDF-scoped, 4B, gate-checked)". The
leg was always inside device-mediation scope — `SYS_DEVICE_CFG` is
the device-doors wire the 1.0 boundary's claims ride — so the doc's
own delta-table convention covers it rather than a named 1.x carry.
The 42.6 amendment itself touched no counts — bound-record, never code.
The figures since carry the post-merge count: 248 files / **143,970 LoC** / 560 unsafe / 133 `asm!` re-derived post-a-ulib-corr-merge (+2,087 over the a-mem-corr-merge 141,883 — sch-r1-corr +296, a-virt-corr +367, mem-r1-corr +525, a-arch-corr +144, virt-r1-corr +162, arch-r1-corr +139, a-boot-corr +209, a-ulib-corr +245 — lane cuts pre-merge recomputed mechanically; +1 unsafe +1 `asm!` from `context::set_ts`, +2 unsafe from the fastpath `fpu_save` mirrors, −1 unsafe from the two step-4.5 teardown blocks folding into one in `mm::finalize_identity_teardown`, +1 unsafe from the reply-leg plan closure's `unsafe {}` frame read).

a-mem-corr `mm/` +231, `syscall/` +116, `cap/space.rs` +11,
`component/consumer.rs` +8, `loader/mod.rs` +7 with +1 unsafe —
the audit-mem-1 corrective's door-gate + unmap_page_expect walk
block; asm unchanged);
the amendment was amended openly, never silently widened.

---

*Sidecar: `kernel/logs/solo-integration/r42-2-tcb.cmd.txt`. Suite at lane
HEAD: **3348/0/19 + 19 doctests**; `tools/check-abi-freeze.sh` exit 0;
both cargo checks clean.*
