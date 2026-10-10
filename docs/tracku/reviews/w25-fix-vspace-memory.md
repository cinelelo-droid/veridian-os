# rev-w25-fix-vspace-memory -- hostile re-verification of the F-VS fix chain

Lane `rev-w25-fix-vspace-memory`, branch `rev/w25-fix-vspace-memory`,
cut from `wave1/integration` at merged tip `c92e8e23a` (the lane
merge itself). Review is RECORD-ONLY: findings get defect pins,
never production patches.

## Chain under review

- Audit: `w25-audit-vspace-memory`, pinned base `ba94bf018`. Findings
  F-VS-1..10 (0c/1M/4m/5n by the audit's grading), ledger
  `docs/tracku/AUDIT_FINDINGS.md` rows, pin `r_audit_vspace_memory.rs`,
  doc `docs/tracku/AUDIT_VSPACE_MEMORY.md`.
- Fix: `fix-w25-vspace-memory` (branch `fix/w25-vspace-memory`),
  merged PR #782 at `c92e8e23a` -- parents `68ae03710`
  (integration side, already carrying the rev-w25-fix-irq-ipi merge)
  and lane tip `3b47a3caf`; lane head
  `8a0f861205c970e633690fae64ba5d4762f6fafd`, lane base `ecb33d768`.
  Fix doc `docs/tracku/FIX_W25_VSPACE_MEMORY.md`, pin
  `kernel/tests/r01a-host/src/r_fix_w25_vspace_memory.rs`.
- Disclosed integrator-side content inside the merge window: the
  fix-w25-irq-ipi heals on shared surfaces (space.rs BOUND_INTERRUPTS
  `without_interrupts` wraps tagged `F-IRQ-1`, tlb.rs
  `unquarantine_tlb_cpu` tagged `F-IRQ-3`), the fix-w25-fault-entry
  heals on shared surfaces (usercopy.rs arm-epoch machinery tagged
  `F-FE-9` + SMAP bracket tagged `F-FE-3`, syscall/mod.rs fault-forward
  arms tagged `F-FE-1`/`F-FE-8`), the abi-freeze amendment, the
  F-VS OPEN->MERGED flips, and the fix pin's census-literal re-aim
  (untagged, provably census-only -- see Hostile probes).

## VERDICT: REVISE -- 0c / 0M / 2m / 1n

Every claimed heal re-derives CORRECT AS DESIGNED from the merged
tree and the merge itself is byte-honest (every tip->merge kernel/src
delta is integration-side absorbed content; every declared lane
surface is identical or carries finding-tagged sibling attribution;
zero file drops; zero committed conflict markers). Three residuals
queued for a corr lane: F-VSM-REV-1 (m) the F-VS-5 prior_arm covers
three of the four arm cells -- gs:[136] (the F-FE-9 epoch) is left
stamped with the nested copy's own epoch, so that copy's own
`disarm_stale_slots(E_self)` CAS-matches the slot and clears the
just-restored outer arm, deterministically, on every same-CPU nested
copy; F-VSM-REV-2 (n) the F-VS-2 retry/mark contract stops at the
seven named sites -- loader:382, delete_thread,
release_provisioned_user_stack, and the MAP_ANON rollback still
discard the unmap outcome or leak-with-print and never re-prove the
owed invalidation; F-VSM-REV-3 (m) the F-VS-7 upward reclaim frees
emptied table frames inside `unmap_page_no_flush`, before the
wrapper's acknowledged shootdown -- a remote CPU's cached
paging-structure entry can walk a freed/reissued frame, and on
ShootdownFailed the freed table is never re-proven at all.

## Merge identity

Parents verified: `c92e8e23a` = (`68ae03710` integration,
`3b47a3caf` lane tip); merge-base `ecb33d768` = the lane's recorded
BASE. Lane-declared surfaces byte-compared tip-vs-merge: identical
except four -- `cap/space.rs` and `mm/tlb.rs` (fix-w25-irq-ipi heals
absorbed integration-side, `F-IRQ-1`/`F-IRQ-3` comment attribution
in-hunk), `mm/usercopy.rs` and `syscall/mod.rs` (fix-w25-fault-entry
heals, `F-FE-*` comment attribution), plus the fix pin itself
(untagged integrator census re-aim, provably numeric-literal-only).
Every other tip->merge delta is confined to `.gitignore` / TRACK-U /
`docs/` / `kernel/logs/` / `kernel/tests/` records unions or files
present in the merge-base..first-parent integration diff. The four
unioned junction files carry every lane line and every integration
line (0 missing on both sides); zero committed conflict markers in
the merged tree (the markers inside `w25-fchmodat2.md` are
pre-existing quoted evidence, identical at all four SHAs). Evidence:
`kernel/logs/rev-w25-fix-vspace-memory/merge-identity.txt`,
`integrator-production-diffs.txt`, `union-fidelity.txt`.

## Per-finding healed-shape verification (at merged tip)

- **F-VS-1 (M): VERIFIED.** `KERNEL_PML4_ROOT` is stamped once in
  `init_from_current` (vmm.rs:586); `create_new_vspace` copies
  PML4[256..512] from `kernel_root_pml4()` (:1953-1996), never the
  caller's `active_pml4()`; `sync_kernel_half_to` +
  `propagate_kernel_half_locked`/`propagate_kernel_half`
  (:2265-2325) mirror the canonical upper half into every armed
  `CREATED_VSPACES` record. Call sites verified at all named
  surfaces: the kernel-tree `map_page`/`map_page_huge`/
  `map_page_gigantic` gates (`self.pml4_phys == kernel_root_pml4()
  && virt.pml4_index() >= 256` at :1017/:1174/:1243),
  `map_mmio_region` tail (:311), mm/mod.rs helper sites (:187, :360),
  pci/ecam.rs `propagate_kernel_half_locked` under the held EDIT
  lock (:377), both iommu installs (amd_vi.rs:611, intel_vtd.rs:1836),
  and the registration re-sync inside `register_vspace_record`
  (:2566). Lock-graph probe: kernel-half writers hold VMM.lock and
  take EDIT inside `propagate_kernel_half` (VMM->EDIT edge, new but
  acyclic -- no EDIT->VMM edge exists); ecam's `_locked` variant runs
  under a held EDIT; registration's sync holds only CREATED_VSPACES.
  TLB probe: no GLOBAL/PCID; the install paths' own broadcast
  invalidation covers the shared-table edit, and a not-present PML4E
  leaves no negative structure-cache residue, so the propagation
  store needs no per-vspace invalidation. Evidence:
  `f1-kernel-root.txt`.
- **F-VS-2 (m): VERIFIED + REV-2 residual.** `UnmapError::
  ShootdownFailed(PhysAddr, TlbShootdownError)` names the cleared
  frame at all three construction sites (:1425/:1504/:1594); the
  seven named teardown legs re-drive `retry_vspace_shootdown` once
  and mark `shootdown_pending` via `frame_object_mut`
  (space.rs ~:8883/:8986/:9076/:9123/:9219 incl. the add_install
  unwind; syscall/mod.rs :2079/:4607). The pending flag has live
  consumers: `clear_mapping_pending` after the retry-ACK leg
  (:10987) and the sweep at :16533 marks pending on
  ShootdownFailed instead of dropping on `translate->None`. The
  protect path records the committed demotion BEFORE marking pending
  (:11072-11084), so the live-leaf leg survives retry-ACK. Same-class
  discard sites outside the named seven survive -- F-VSM-REV-2.
  Evidence: `f2-shootdown-sites.txt`.
- **F-VS-3 (m): VERIFIED.** `reclaim_unregistered_vspace` (:3065)
  refuses anything `!= VSpaceRegistration::NeverRegistered` before
  walking (:3082-3088). Its only callers are `create_new_vspace`'s
  unwind paths (:2006/:2054) on privately-minted roots, so the
  NeverRegistered-but-live-in-CR3 shape is unreachable today.
  Evidence: `f3-reclaim.txt`.
- **F-VS-4 (m): VERIFIED.** The nibble map stores `order + 1` per
  allocated block frame (`mark_block` :828; `ORDER_UNKNOWN_NIBBLE`
  for pre-finalize blocks); `free` refuses `OrderMismatch` (:1131)
  after the DoubleFree consult (`frames_marked_allocated`) and before
  the coalesce walk. Interior-page frees are geometrically covered:
  an order-aligned interior address cannot exist inside its own
  order-sized block, so the recorded order at a free's base always
  disagrees. Evidence: `f4-nibble-free.txt`.
- **F-VS-5 (m): PARTIAL -> F-VSM-REV-1.** The prior_arm
  save/restore is real: both `copy_from_user` (:113-122 read,
  :197-208 restore) and `copy_to_user` (:262-277 read, :331-342
  restore) snapshot gs:[16]/[96]/[104] before arming and restore on
  both exits. But the fourth arm cell -- gs:[136], the F-FE-9 arm
  epoch introduced in the same merge window by fix-w25-fault-entry --
  is outside the snapshot, and the restore/sweep order makes the
  miss deterministic: see Findings.
- **F-VS-6 (n): VERIFIED.** Every intrusive free-list walk carries
  the `hops > free_frames + 1` bound with a loud bail or honest
  truncate: `remove_free` (:720), `print_stats` (:1228, prints
  "list cycle -- stats truncated"), `free_list_contains` (:664),
  `verify_reservations` (:620), the finalize nibble-clear sweep
  (:973). Evidence: `f6-hop-bounds.txt`.
- **F-VS-7 (n): VERIFIED (mechanism) + REV-3 ordering defect.** The
  upward reclaim exists exactly as claimed: emptied PT/PD/PDPT frames
  are freed via `pmm.lock().free(_, 0)` with `pml4_idx < 256` gating
  every leaf shape (:1300/:1326/:1362; `table_has_present` at :1274).
  But the frees run inside `unmap_page_no_flush` -- ahead of the
  wrapper's acknowledged shootdown -- which is F-VSM-REV-3.
- **F-VS-8 (n): VERIFIED.** `arm_stale_sweep` publishes
  `PENDING_STALE_COUNT.fetch_add` (:481) BEFORE
  `PENDING_STALE_SWEEPS[slot].store` (:486); a wrapped cursor probes
  for a clear slot (`for _ in 0..STALE_SWEEP_SLOTS`, armed-bit check
  `& 1 == 0`); a full ring does `fetch_sub` + loud `serial_println!`
  (:491-496); `stale_sweep_pending_for` consults `armed & 1` (:458-464);
  `drain_stale_sweeps` claims slots by `compare_exchange` (:509-520).
  The arm's check-then-store probe is safe only because every armer
  holds `TLB_COORDINATOR` (:598 serial hold spans :631) -- verified.
  Evidence: `f8-stale-sweep.txt`.
- **F-VS-9 (n): VERIFIED.** `validate_user_window` (:445) captures
  the first failure into `fail` and emits exactly one
  `serial_println!` per call (:496-503) -- the per-page print loop is
  gone (the walk also now breaks on the first bad page, which is
  strictly sounder: the returned Err is unchanged). Evidence:
  `f9-single-diagnostic.txt`.
- **F-VS-10 (n): VERIFIED.** `finalize_detector` (:901) carves one
  nibble map per managed segment sized on populated frames; a segment
  that cannot carve prints and continues; `carved == 0` ->
  `detector_disabled`; `alloc_map` = the first nonzero map preserves
  the DetectorOffline sentinel. `free` consults `cover_index` and
  falls back to the recorded `free_list_contains` walk on an
  uncovered segment (:1120-1140); `mark_block` no-ops on uncovered
  coverage (`cover[ci].2 == 0`). Evidence: `f10-sharded-detector.txt`.

## Hostile probes

- **F-VS-5 epoch channel (REV-1):** `prior_arm` snapshots
  gs:[16]/[96]/[104] only. Nested copy B on the same CPU: `mov
  gs:[136], {epoch}` stamps E_B (first store of B's arm), B's asm
  clears B's triple, the restore writes A's triple back -- and B's
  exit `disarm_stale_slots(E_B)` CAS-matches slot epoch E_B (still
  there; the restore never touched it) and clears 16/96/104, killing
  A's just-restored arm. Not a race: deterministic on every same-CPU
  nested copy (IRQ-context usercopy or a nested usercopy call during
  a preempted outer copy). The outer rep movsb then runs unarmed ->
  a user-page fault escapes the redirect -> ring0 #PF -- the exact
  F-VS-5 mechanism, through the channel the F-FE-9 epoch machinery
  added in the same merge window. FIXED asserted: prior_arm carries
  gs:[136] on both legs. -> **F-VSM-REV-1 (m)**.
- **F-VS-7 free-before-shootdown (REV-3):** `unmap_page_no_flush`
  frees emptied PT/PD/PDPT frames synchronously; `unmap_page` runs
  `flush_vspace_invalidations_batched` only after it returns. A
  remote CPU running this vspace with a cached (non-leaf) structure
  entry for the reclaimed level walks the freed frame -- reissuable
  to any allocator client, user-fillable -- and installs whatever it
  reads there as a PTE. On ShootdownFailed the leaf contract parks
  the leaf frame, but the already-freed table frames are never
  re-proven at all: the window becomes unbounded. Table frees owe
  the acknowledged-shootdown ordering the lane itself established
  for leaf frames. FIXED asserted: no `pmm.lock().free(` inside
  `unmap_page_no_flush` (deferred to a post-ack leg).
  -> **F-VSM-REV-3 (m)**.
- **F-VS-2 residual discards (REV-2):** outside the named seven,
  `kernel/src/loader/mod.rs`:382 rolls the initramfs window back with
  `let _ = vspace.unmap_page(...)` (drops the frame name AND the
  error -- silent on both legs); `sched/scheduler.rs` delete_thread's
  stack unmap `Err` arm (:5396) logs and leaks with no re-drive or
  pending mark; `syscall/helpers.rs` `release_provisioned_user_stack`
  (:309) identical; `syscall/mod.rs` SYS_VSPACE_MAP_ANON rollback
  `Err(_)` arm (:6868) prints and keeps rolling. Leak-not-free keeps
  the catastrophic leg absent, but nothing ever re-proves the owed
  invalidation and the frames are bookkeeping-dead. -> **F-VSM-REV-2 (n)**.
- **Fix-pin re-aim attribution:** the tip->merge drift on
  `r_fix_w25_vspace_memory.rs` is the integrator census re-aim --
  every changed line carries an underscored census literal
  (1,193->1,197 rows, 1,406->1,410 decls, 1,296->1,318 sites,
  170,188->171,493 loc). Untagged (the irq-ipi pin's re-aim carried
  a `Re-aim integrator post-#778` marker; this one does not) but
  provably census-only -- pinned in merge_identity_and_window.
  Honest negative.
- **Scope/bytes audit:** lane production diff confined to the ten
  granted files (cap/space, iommu/{amd_vi,intel_vtd}, mm/{mod,pmm,
  tlb,usercopy,vmm}, pci/ecam, syscall/mod) -- `git diff --name-only
  ecb33d768 3b47a3caf -- kernel/src/` reproduces exactly that set.
- **New panics:** the lane adds `.expect`s only inside self-test code
  (vmm.rs:2210, tlb.rs:971/1147/1220 fixtures); zero new
  user-triggerable panic on syscall paths.
- **F-VS-8 probe-leg race:** the wrapped cursor's check-then-store is
  not atomic, but every armer holds `TLB_COORDINATOR` (:598) through
  the arm (:631) -- serialized; the deferred-consult count can read
  high transiently (count lands before the slot) which is the
  conservative direction. Honest negative.
- **F-VS-3 live-root reachability:** reclaim's only callers mint the
  root privately seconds earlier (create-failure unwinds); a
  NeverRegistered-but-installed root cannot reach the door. Honest
  negative.
- **F-VS-1 propagate non-atomicity:** `propagate_kernel_half_locked`
  writes PML4Es one-by-one under EDIT + CREATED_VSPACES; a concurrent
  registration serializes on the registry lock and re-syncs the half
  itself (:2566), and a tombstoned record is skipped (armed check).
  Remote walkers on a shared-half vspace never see a partial store:
  the entry was not-present before, and not-present entries leave no
  negative cache residue. Honest negative.
- **merge markers:** the only `<<<<<<<`/`>>>>>>>` bytes in the tree
  are inside `docs/tracku/AUDIT_W25_FCHMODAT2.md` -- quoted evidence
  of a prior audit, byte-identical at ecb33d768/68ae03710/3b47a3caf/
  c92e8e23a. Not this merge's.

## Census recounts (live at this tip, recomputed under this pin's own
conventions)

- TRACK-U rows: **1,198** (with this review's row).
- `pub mod ` decls in lib.rs: **1,411** (with this lane's END decl).
- `fn defect_` text sites under kernel/tests/r01a-host/src:
  **1,328** (1,322 + this pin's six literal sites: three defect defs,
  two census needles, one census comment).
- kernel/src loc under the wc metric (unterminated last line counted):
  **171,493** -- unchanged from the fix pin's re-aim; this lane adds
  zero kernel/src bytes.

## Findings

- **F-VSM-REV-1 (m)** -- `prior_arm` in `copy_from_user`/
  `copy_to_user` (kernel/src/mm/usercopy.rs :113-122/:262-277,
  restores :197-208/:331-342) covers gs:[16]/[96]/[104] but not
  gs:[136] (the F-FE-9 `usercopy_arm_epoch` cell, CpuLocal offset
  confirmed at arch/x86_64/syscall.rs:319-368). A nested copy stamps
  its own epoch, restores the outer triple, and its own
  `disarm_stale_slots(E_self)` (:26-41) CAS-matches the still-
  E_self-tagged slot and clears the restored arm -- deterministically,
  no interleaving required. The F-VS-5 mechanism (outer rep movsb
  unarmed -> ring0 #PF on a user fault) survives through the epoch
  channel the same merge window added. FIXED asserted by
  `defect_m_vsm_rev1_prior_arm_misses_epoch`: the snapshot and restore
  both carry `gs:[136]` as a fourth cell.
- **F-VSM-REV-2 (n)** -- F-VS-2's re-drive/mark contract covers only
  the seven named sites: `kernel/src/loader/mod.rs`:382 still does
  `let _ = vspace.unmap_page(VirtAddr(INITRAMFS_USER_VA + i *
  PAGE_SIZE))` in the initramfs rollback (drops the frame name and
  the error); `sched/scheduler.rs` `delete_thread`'s stack-unmap Err
  arm (:5396-5402) prints and leaks with no `retry_vspace_shootdown`
  and no pending record; `syscall/helpers.rs`
  `release_provisioned_user_stack` (:309-314) identical;
  `syscall/mod.rs` MAP_ANON rollback `Err(_)` arm (:6868-6872) prints
  and keeps rolling. All four leak-not-free (correct direction), but
  none ever re-prove the owed invalidation or name the frame into a
  pending record -- the class the heal claims to close. FIXED
  asserted by `defect_n_vsm_rev2_unmap_outcome_discards`: each site
  re-drives once and/or keeps a pending record.
- **F-VSM-REV-3 (m)** -- `unmap_page_no_flush`'s upward reclaim
  (vmm.rs :1300-1390) frees emptied PT/PD/PDPT frames via
  `pmm.lock().free(_, 0)` inside the no-flush leg -- strictly before
  `unmap_page`'s `flush_vspace_invalidations_batched` acknowledged
  shootdown, and stays freed on `ShootdownFailed`. A remote CPU
  running this vspace with a cached non-leaf structure entry walks
  the freed (possibly reissued, possibly user-filled) frame and can
  install translations out of it; the shootdown that was supposed to
  prove the reclaim runs too late or never. Same defect class as
  F-VS-2 (a frame returned to PMM while a remote CPU's consultation
  of it is unproven), introduced by this heal rather than merely
  missed by it. FIXED asserted by
  `defect_m_vsm_rev3_table_free_before_shootdown`: no table-frame
  `pmm.lock().free` inside `unmap_page_no_flush` -- the frees defer
  to a post-acknowledged-shootdown leg (e.g. a deferred-reclaim list
  drained after `flush_vspace_invalidations_batched` returns Ok).

## Residuals (checked-and-waived)

- `propagate_kernel_half` is a fresh VMM->EDIT lock edge; no
  EDIT->VMM edge exists anywhere (process-tree writers hold EDIT,
  kernel-tree writers hold VMM -- disjoint), so no cycle.
- `stale_sweep_pending_for` reads `armed & !0xFFF == root` -- safe
  because roots are page-aligned; the armed bit occupies bit 0.
- `arm_stale_sweep`'s probe is check-then-store, but every caller
  holds TLB_COORDINATOR -- serialized; a full ring is loud and the
  count is balanced by the fetch_sub.
- `reclaim_unregistered_vspace` can only be reached by privately-
  minted roots (create-failure unwinds); a NeverRegistered live root
  is unreachable through it.
- The fix pin's untagged census re-aim is provably numeric-literal
  only (merge_identity_and_window enforces it line-by-line).
- test-only `let _`/`expect` unmap discards (vmm.rs:2165/2210,
  tlb.rs:971/1147/1220, syscall/mod.rs test cleanup) are fixture
  code -- a wedge there panics the self-test loudly; not the
  production discard class.
- No runtime repro for REV-1..3: reachability-by-construction
  (same-CPU nested copy; remote cached structure entry in the
  free->shootdown window; wedged-shootdown leak), consistent with
  record-only grading.

## Pins

`kernel/tests/r01a-host/src/r_rev_w25_fix_vspace_memory.rs` -- green
re-derivation pins (merge identity + window, all ten healed-shape
re-derivations, integrator-heal attribution, abi-freeze PASS shape,
live census cells, own bookkeeping, US-ASCII) + three expected-red
`defect_*` pins asserting the FIXED states (red until a
`corr-w25-fix-vspace-memory-rev` leg heals them). Gates and verbatim
tails live in
`kernel/logs/solo-integration/rev-w25-fix-vspace-memory.cmd.txt`;
evidence under `kernel/logs/rev-w25-fix-vspace-memory/`.

## Own-lane record

TRACK-U +1 END row `| rev-w25-fix-vspace-memory |`; lib.rs sorted
MODS seat `r_rev_w25_fix_untyped_retype` < `r_rev_w25_fix_vspace_memory`
< `r_rev_w25_fix_vspace_ucv`, ROWS pair-adjacent after
`| w25-vspace-memory |`, END decl appended with the successor-admit
hatch; `.gitignore` negations for `kernel/logs/rev-w25-fix-vspace-memory/`
(brace + unbraced twins) plus the sidecar path. Zero kernel/src
production bytes -- review, not patch.

## Corrective addendum (corr-w25-fix-vspace-memory-rev)

Corrective leg `corr-w25-fix-vspace-memory-rev` (branch
`corr/w25-fix-vspace-memory-rev`, PR base `wave1/integration`,
branched off `e048ebb81`) healed all three open findings. The
findings above stay verbatim; this addendum only records the
closures. Corr doc `docs/tracku/CORR_W25_FIX_VSPACE_MEMORY_REV.md`;
pin `kernel/tests/r01a-host/src/r_corr_w25_fix_vspace_memory_rev.rs`;
evidence `kernel/logs/corr-w25-fix-vspace-memory-rev/`.

| Finding | Sev | Disposition | Closure |
| --- | --- | --- | --- |
| F-VSM-REV-1 | CLOSED | prior_arm is a quad carrying gs:[136]; the restore writes the epoch cell right after the recover cell, so a nested copy's own `disarm_stale_slots(E_self)` can never CAS-match the restored outer arm | `defect_m_vsm_rev1_prior_arm_misses_epoch` green at lane head |
| F-VSM-REV-2 | CLOSED | all four uncovered unmap-Err sites (initramfs rollback, delete_thread, release_provisioned_user_stack, MAP_ANON rollback) destructure ShootdownFailed to name frame + error and re-drive `retry_vspace_shootdown` once; persistent wedge retains loudly | `defect_n_vsm_rev2_unmap_outcome_discards` green at lane head |
| F-VSM-REV-3 | CLOSED | the walk `unmap_page_no_flush_deferred` collects emptied PT/PD/PDPT frames into `DeferredTableReclaim`; `unmap_page` frees them only after the acknowledged batched shootdown returns Ok and RETAINS them on ShootdownFailed; map rollback legs retain non-journal-minted candidates; the same-signature `unmap_page_no_flush` wrapper retains unconditionally | `defect_m_vsm_rev3_table_free_before_shootdown` green at lane head |

Ledger rows updated in place (assignee `corr pending` ->
`corr-w25-fix-vspace-memory-rev`, status stays OPEN for the
integrator flip). Zero edits to the review pin, the audit pin, and
the fix pin inside the lane window; the review pin's census cells
drift +1 row / +1 decl / +loc at this lane's head and are re-aimed on
the freeze commit.
