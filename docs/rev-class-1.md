# rev-class-1 — adversarial review of the a-class-corr corrective

- **Lane:** `rev-class-1` (`rev/class-1`) — ADVERSARIAL REVIEW, not a corrective.
- **Subject:** the `a-class-corr` corrective (`a68203c5`, ×1) on top of
  `hoplite/parion-f1e092d0` @ `af8f300f` (the audit-class-1 merge).
- **Method:** mechanism-level verification at review HEAD — every claim
  re-derived from source and the kernel's own gates (`git diff
  af8f300f..a68203c5`), never the corrective's own pin text.
- **Verdict:** `findings-filed` — **0c/0M/2m/0n**.

## R-CLASS-REV-1-1 (minor) — same-incarnation CSpace-root swap slips the generation gate

`recompute_ioport_ranges` (kernel/src/syscall/mod.rs:6798) Phase 1 now
captures `(tcb.generation, tcb.cspace_root.clone())` and Phase 3 writes
`allowed_io_ranges` only when `tcb.generation == generation`. The gate
authenticates the *slot incarnation* — it does not authenticate that the
root Phase 2 computed still is the thread's root at Phase 3.

Between Phase 1's capture and Phase 3's stamp, a thread that keeps the
same generation can have its `cspace_root` swapped: `SYS_TCB_CONFIGURE`'s
`frame.r8` arm (`lookup_typed_cptr(frame.r8, CapType::CNode, READ)` →
`cspace_root_override`, syscall/mod.rs:1944) reaches
`configure_user_thread` (sched/scheduler.rs:3623), which — for a
`ThreadState::Inactive` target (`:3648`) — runs `set_cspace`
(sched/tcb.rs:584: `self.cspace_root = Some(cap);`) with NO generation
bump. Phase 3's `tcb.generation == generation` still holds, so the ranges
Phase 2 derived from the *old* root are stamped onto a thread whose live
root is the *new* one.

Direction is caller-controlled both ways: R1→R2 with R1 carrying IoPort
caps mints ranges R2 never granted (the thread starts under R2 and the
switch-time TSS rebuild at sched/scheduler.rs:2132 enables R1's ports —
raw I/O-port access beyond current-root authority); R1→R2 with R2
carrying the caps loses them (denial).

Reach bound: needs the sweep's only trigger — a `SYS_CNODE_REVOKE` that
removed an IoPort cap (syscall/mod.rs:2332, gated on `removed_ioport`) —
racing a `SYS_TCB_CONFIGURE` r8-override on an Inactive thread inside the
Phase-1→Phase-3 window (the whole Phase-2 `CAP_SPACE` sweep of
MAX_THREADS distinct roots). `ensure_tcb_target_isolation` gates the
configure (helpers.rs:252: caller_root == target_root, else REVOKE right)
so this is an authorized-caller race, not an unauthorized mint door. Once
landed the stamp persists indefinitely: nothing re-derives
`allowed_io_ranges` at start/resume (rg over kernel/src: only the
switch-time consumer and the two recompute call sites), so the stale
ranges ride the thread for its whole life until another IoPort revoke
happens to trigger a sweep.

Closure proposal: extend the Phase-3 gate to authenticate the root as
well as the incarnation — capture the root's `object_handle()` in Phase 1
and at Phase 3 write only when `tcb.generation == generation &&
tcb.cspace_root.object_handle() == root` (the same handle-identity check
the sweep already uses as its distinct key, syscall/mod.rs:6864); or bump
the thread's generation on every `set_cspace` (root swap becomes a new
incarnation, closing this and R-CLASS-REV-1-2's cross-root arm together).

## R-CLASS-REV-1-2 (nit) — Phase-2→Phase-3 non-atomicity vs concurrent cap mutation on a captured root

The generation gate also cannot see mutations *inside* a captured root:
Phase 2 computes each distinct root's ranges under one `CAP_SPACE` hold;
Phase 3 stamps the threads under `THREADS` after the hold is dropped
(syscall/mod.rs:6839-6877). A cap mutation on a root captured in Phase 2,
landing between the Phase-2 release and the Phase-3 stamp, produces a
stale write:

- **Mint arm:** recompute_A's Phase 2 computes root R with IoPort cap X
  still present → releases `CAP_SPACE` → a concurrent `SYS_CNODE_REVOKE`
  of X completes and runs recompute_B (B's Phase 2 sees X gone, B's Phase
  3 clears the range) → A's Phase 3 stamps last and re-installs X's range.
  A revoked grant is resurrected; the residue persists until the next
  IoPort revoke happens to trigger a sweep (the only trigger).
- **Loss arm:** a concurrent grant (`SYS_IOPORT_ENABLE` writes
  `allowed_io_ranges` directly at mod.rs:3104 under its own generation
  revalidation) landing between A's Phase-2 snapshot and Phase-3 stamp is
  clobbered by the pre-grant write — the cap exists in the CNode but the
  thread never sees its range until the next sweep.

Reach bound: the mint arm needs two ioport revokes on the *same* root (or
one revoke racing a stale in-flight sweep) with Phase-2/Phase-3 skew —
SMP-only, a genuinely narrow interleaving; the loss arm only forfeits a
self-grant (honest caller's own denial). Both are the same-incarnation
cousin of F-CLASS-1-1 — the gate covers slot identity, not root
mutability.

Closure proposal: fold the Phase-3 stamp into the Phase-2 `CAP_SPACE`
hold so compute+stamp are atomic against cap mutation (THREADS is a leaf
lock — the established order `CAP_SPACE → THREADS` permits it); or take a
per-root cap epoch in Phase 1 and revalidate it at Phase 3.

## Confirmed closures (mechanism-reproduced at review HEAD)

### F-CLASS-1-1 (major) — generation gate holds for slot recycling (VERIFIED, residuals filed)

Every slot free/reuse path re-incarnates: `alloc_slot`
(sched/scheduler.rs:907) installs `reserved_placeholder()` (generation 0,
no `cspace_root` — never captured by Phase 1's `Some(root_cap)` filter);
every real install funnels through `Tcb::new`/`new_internal`
(sched/tcb.rs:462-483), which assigns `NEXT_GENERATION.fetch_add(1,
Relaxed)` — free/delete/respawn/fault-teardown all end in a fresh `Tcb`,
so a recycled slot's new occupant always fails the Phase-3 generation
compare. A skipped mismatched slot is safe by construction: the new
occupant's `allowed_io_ranges` starts `[None; MAX_IO_RANGES]` (tcb.rs:518)
and only its own `SYS_IOPORT_ENABLE` grants populate it — Phase 3 is a
corrector, never the source of grants. The sibling grant path applies
the same incarnation rule: `SYS_IOPORT_ENABLE` revalidates
`tcb.generation != target_gen` inside its own `with_tcb_mut`
(mod.rs:3101) with `bound_tcb_thread_idx` re-checking generation at probe
(helpers.rs:346). The two residuals the gate structurally cannot see are
filed above.

### F-CLASS-1-2 (minor) — record_window Err now unwinds (VERIFIED)

`dma_map_and_record` is `#[cfg(all(feature = "virtio", feature =
"iommu-program"))]` (mod.rs:7080); `cargo check -p veridian-kernel
--features virtio,iommu-program` compiles clean. The `record_window` Err
arm (mod.rs:7125-7138) runs `unmap_domain_iova` + `dma_release_phys_range`
in that order inside the `CAP_SPACE` hold — consistent with the file's
stated order `CAP_SPACE → VIRTIO_DEVICES → SMOKE_MANAGER` (the same hold
`map_domain_iova`'s `SMOKE_MANAGER.lock()` nests in). The unmap is
complete: `unmap_iova` (iommu/mod.rs:539) clears the second-level tables
*and* issues the domain-scoped IOTLB invalidation
(`intel_vtd::flush_domain(domain, Some((iova,len)))` /
`amd_vi::flush_domain`), then retires the `domain.mappings` record.
Retention is released exactly once per failure arm — map-Err unwinds
retention alone, record-Err unwinds map+retention, success holds it for
the window's life. The `let _ =` on `unmap_domain_iova` is a
rollback-class discard conformant with class C12: the door returns
`u64::MAX` either way, never a false success; a refused unmap (a
`Blocked`/`ReadOnlyProbe` flip inside the record-window gap) leaves only
an SLPT record inside a domain that denies DMA at the context entries —
bookkeeping residue, no live DMA path. First-window-wins
(`get_or_insert`, virtio/handoff.rs:362) is consistent with how the
window is used later: the handoff `window` field feeds only the
round-trip verifier (mod.rs:7213); the authoritative map/retention
bookkeeping is the `domain.mappings` SLPT ledger, which a second map
records and `unmap_iova` retires by exact `(iova, len)` match — and
`clear_window_on_unmap`'s exact-match rule (handoff.rs:382) never clears
a live disjoint record. The second-map-no-record shape is the sanctioned
single-window lifecycle pinned by r41_corr/r_virt_corr.

### F-CLASS-1-3 (nit) — dying_mirror paired, ordered, fallback sound (VERIFIED)

Pairing census tree-wide: every `VcpuObject` latch `dying` write carries
an adjacent `dying_mirror.store` in the same `Release` order — cap/space.rs
7/7 (mirror-true at 10320/10359/10404 beside `latch.dying = true`;
mirror-false at 4573/9149/9165/10249 beside `= false` writes), plus
construction init `AtomicBool::new(false)` at cap/space.rs:6112 before
the object is registry-published. `vm.rs:297`'s `dying: false` is the
`VcpuLatch` construction init — no store needed, unreachable before
publish. `entry.tcb.dying` writes (sched/scheduler.rs:4017,4519) are the
TCB field, not the vCPU latch — out of the mirror's scope by design.
Ordering: the mirror store sits *inside* the latch hold after the
`dying` write, so a contended `kick` in the few-instruction gap reads a
stale `false` — but that read linearizes as a pre-dying arrival: an
accepted kick only latches `kick_pending` (no IPI — the teardown
precondition `run_state == Parked` implies `resident_cpu == NONE`), and
either the teardown completes (flag dies with the object) or the
preflight unwind's `release_preflight_latches`/`unlatch_vm_vcpus` clears
the latch and the flag is consumed at the next entry as an honestly
accepted kick. The reset direction (`dying = false` then `mirror =
false`) fails safe — a contended kick sees stale `true` and over-refuses
`VcpuDying` during the abort window. In-flight kick semantics hold: a
contended latch during `Entered` (run holds it across `vmrun`) falls back
to mirror `false` → flag + IPI land — teardown can never set `dying` on a
non-`Parked` vCPU. The host pin (count parity per direction in
cap/space.rs) is not vacuous — it trips on any unpaired write in the
file; it does not pin positional ordering or other-file writes (none
exist today — censused); this review's own pin widens it to a tree-wide
parity.

### F-CLASS-1-4/5/6 (nits) — constants named everywhere; ABI literal justified; citation fixed (VERIFIED)

`MAX_IO_RANGES` (sched/tcb.rs:214, `pub const = 4`) is used at every
site — the field type (tcb.rs:336), init (tcb.rs:518), the grant loop
(mod.rs:3104), `recompute_ioport_ranges` ×4, `ioport_ranges_for_root`
×3 (cap/space.rs:6848-6856). `MAX_MSG_WORDS` (ipc/message.rs:51, `pub
const = 8`) names `words` (message.rs:57), `empty()` (message.rs:68), and
both door bounds `extra_words > MAX_MSG_WORDS - 1` (mod.rs:221, :3379).
Remaining literal siblings: exactly two, both argued — `RecvOutput.words:
[u64; 8]` (syscall/abi.rs:806) is `#[repr(C)]` frozen-ABI surface (the
evid-r1-corr manifest row enumerates `RecvOutput` as frozen layout —
coupling it to the kernel const would let a const change silently rewrite
the wire struct; the literal is the correct pin), and `assert_eq!(ranges,
[None; 4])` inside the `bringup-self-tests` `test_ioport_recompute`
(mod.rs:7071) — a self-test assert that *fails to compile* on width
drift, self-revealing rather than silently drifting (pinned by this
lane's census to stay the sole survivor). The `vm.rs` citation now names
`` `io_is_input` decode in vmx.rs `` (:2300) — the symbol exists
(arch/x86_64/vmx.rs:910 `fn io_is_input`) beside `io_port`/`io_width` —
symbol-accurate, drift-immune.

### Pin re-aims — equal-or-greater (VERIFIED)

Every `Re-aim (a-class-corr)` marker on this diff (102 sites) replaces a
defect-present assertion with a defect-absent-plus-closure-present pair
or re-derives a recount (148,125 → 148,166, +41: syscall/mod +19,
cap/space +11, vm +5, tcb +3, message +3 — recount reproduced: 246 files
/ 148,166 LoC / 571 unsafe / 135 asm!). `[None; 4]` census 6 → 1, with
the sole survivor the self-revealing self-test assert above; literal
`extra_words > 7` ×2 → the constant bound. `DOC_CELL "148,125"` inside
r42_6 pins a *historical* sign-off row inside the inventory docs —
correctly left at the old figure (append-only history, not the live
count). No re-aim weakened an original constraint.

### ABI §13 row — drift matches (VERIFIED)

The `a-class-corr` amendment row names exactly the three dispatch bodies
that drifted in `conformance/abi-freeze-1.0.manifest.txt`: `SYS_SEND`
9abb8b40→08095297, `SYS_CALL` cafb098b→444265f1, `SYS_IOPORT_ENABLE`
dc617889→51beb4a8 — the `MAX_MSG_WORDS`/`MAX_IO_RANGES` substitutions.
`recompute_ioport_ranges` is a free helper (not a hashed arm body) and
its caller `SYS_CNODE_REVOKE`'s arm text is unchanged — no fourth body
drifted. `tools/check-abi-freeze.sh` → PASS at review HEAD.

### New-defects scan (diff reviewed against all 14 classes)

C1/C2/C3/C4/C6/C7/C8/C9/C10/C11/C13/C14 — nothing new beyond the filed
residuals; C5/C12: the one new `let _ =` (the `unmap_domain_iova`
rollback discard) never reports success, matching the class's
rollback-teardown conformant list. The `dying_mirror` stores use
`Release`/`Acquire` pairing per the kick contract. No new literal widths,
no new try_lock drop, no partial install — the two surviving literals
above are argued and pinned.

## Artifacts

- Report: `docs/rev-class-1.md` (this file)
- Host pins: `kernel/tests/r01a-host/src/r_class_rev1.rs` (+ `pub mod
  r_class_rev1;` at lib.rs END)
- Sidecar: `kernel/logs/solo-integration/class_rev1.cmd.txt`
- Ledger row: `| rev-class-1 |` at END of `## U-ledger` in
  `TRACK-U-NATIVE-USERLAND.md`
- Commit: `rev class-1: ×2` on `rev/class-1` (push only — the architect
  merges; no PR)
