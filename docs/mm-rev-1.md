# mm-rev-1 — adversarial review of the a-mm-corr corrective

- **Lane:** `mm-rev-1` (`rev/mm-1`) — ADVERSARIAL REVIEW, not a corrective.
- **Subject:** the `a-mm-corr` corrective (`49b24994`, `corr mm-1: ×1`)
  merged at `96ce96be` on `hoplite/parion-f1e092d0`, reviewed at merge
  HEAD `ef139f7c`.
- **Claim sources:** `docs/audit-mm-1.md` (32nd cycle, verdict
  findings-filed **0c/2M/3m/5n**) and `docs/a-mm-corr.md`.
- **Method:** mechanism-level re-derivation from source at review HEAD —
  every closure re-proven from the live text (`git diff`, `rg` census,
  lock-order and CR3-write enumeration), never the corrective's own pin
  text. New-defect hunt against the 14 classes of `docs/audit-class-1.md`.
- **Verdict:** `findings-filed` — **0c/0M/1m/1n**. All ten claimed
  closures hold at mechanism level; two residual items are filed.

## Findings

### R-MM-REV-1-1 (minor) — `map_ecam_page` still edits shared direct-map leaves with zero TLB invalidation

`map_ecam_page` (kernel/src/pci/ecam.rs:300-311) runs
`VMM.lock().map_page_no_flush(virt, page_phys, PRESENT|WRITABLE|NO_CACHE|
WRITE_THROUGH|NO_EXECUTE)` on **every** PCI config-space access —
`read_dword_phys` (ecam.rs:238) and `write_dword_phys` (ecam.rs:247)
install the covering page before each volatile access. There is no
`invlpg` and no `flush_kernel_mappings_batched` anywhere in ecam.rs.

This is the F-MM-1-2 mechanism verbatim on a different site:
`map_page_no_flush` unconditionally overwrites the leaf PTE
(vmm.rs:585) and splits a covering 2 MiB leaf (vmm.rs:557-575), so a
WB→NC|WT flag transition lands with zero invalidation, local or
broadcast, while the direct-map upper half is shared by every VSpace.
The corrective's own caller census named `virtio/boot_selftest.rs` ×2
and "the HPET door ... its sole caller (`pre_if_hpet.rs`)" — ecam.rs was
not in the census (`git show 49b24994 -- kernel/src/pci/ecam.rs` is
empty). The same census text also undercounts `map_hpet_mmio_pages`
(two `pre_if_hpet.rs` callers plus `pre_if_pm_timer.rs:432` — all three
do comply with per-page `invlpg`, so the substance holds and only the
"sole caller" wording is wrong).

Reach bound (honest): a stale read requires a WB translation of the VA
already sitting in some CPU's TLB or paging-structure caches before the
edit. The ECAM aperture is a pure MMIO hole — no unrelated direct-map
consumer walks that VA range — so same-CPU staleness is unreachable
(every caller's own map-then-read order installs NC|WT before the first
touch), and the residual reach is the cross-CPU window: two CPUs in
config doors on one page between leaf-split and flag rewrite, or a
cached leaf entry where the ECAM phys shares a 2 MiB leaf with a
previously-accessed range. Narrower than the filed F-MM-1-2 virtio-BAR
case but the same defect class on an un-censused site.

Closure proposal: pin a per-page `invlpg` after the install (the exact
contract `map_hpet_mmio_pages`' callers and `intel_vtd.rs:1688`/
`amd_vi.rs:573` already carry), or route the door through
`map_mmio_region` so the batch/shootdown shape is shared.

### R-MM-REV-1-2 (nit) — `map_mmio_region` shootdown timeout `.expect` diverges from the F-20-9 no-panic contract

`map_mmio_region` (vmm.rs:242-247) runs
`flush_kernel_mappings_batched(...).expect("[VMM] map_mmio_region: TLB
shootdown failed")` — a panic on `TlbShootdownError::TimedOut`. The
sibling contract this mechanism documented is the opposite: `map_page`
(vmm.rs:599-603) states "a timed-out shootdown must not panic" and rolls
the PTE back with a local `invlpg` + `Err`, and `map_huge_page`
(vmm.rs:683-697) mirrors it. The corrective's own comment defends the
posture as "fail-closed ... the same posture as the install's OOM" — but
OOM panics are a different failure class (allocator exhaustion, never
transient) than a remote-ACK timeout (transient by construction; a
wedged AP is exactly what the F-20-9 seam models). On timeout the door
halts the kernel instead of refusing the way its siblings do; chunks
installed by earlier iterations stay mapped (moot under halt, but the
divergence is the point).

Reach bound: `TimedOut` requires an online target CPU not acking inside
`TLB_ACK_SPIN_LIMIT` (or `UnsupportedCpu`, unreachable — registration
panics ≥ 4 first). Rare, but the failure shape is real and the contract
asymmetry is new: the corrective added a panic where the established
sibling shape is refuse-and-roll-back.

Closure proposal: mirror the sibling — on `Err`, `unmap_page_no_flush`
the chunk's installed pages, `invlpg` them locally, and surface the
failure (a `Result` return, or a deliberate documented divergence from
F-20-9 in the comment block — not silence).

## Confirmed closures (mechanism-reproduced at review HEAD)

### F-MM-1-1 (major) — droppable affinity → atomic ACTIVE∪PENDING consult (VERIFIED, residuals carried)

The affinity machinery is gone outright: zero `update_vspace_affinity(`
references under `kernel/src` (the only remaining `*Mask` type is
`smp_bootstrap_model::LogicalCpuMask`, unrelated). `destroy_vspace`'s
live consult is `tlb::vspace_recorded_live(root)` (vmm.rs:1757), which
scans `ACTIVE_VSPACES[cpu] == root || PENDING_VSPACES[cpu] == root` over
`0..MAX_TRACKED_CPUS` (tlb.rs:269-279) — atomics, maintained
unconditionally, nothing droppable under contention.

Every distinct-value CR3 write publishes, verified by a full census of
`mov cr3,` sites at HEAD:

- **Fastpath CALL/REPLY/chained arms** — `try_fastpath_lookup`
  (arch/x86_64/syscall.rs) has exactly three `return 1` sites
  (:652, :919, :1169); each stores `CPU_LOCAL[cpu].target_cr3` then
  `publish_pending_vspace(cpu, root)` (:637→651, :893→918,
  :1152→1168) before the naked-exit `mov cr3, rax` on `gs:[24]`
  (:169-170). Pending precedes install.
- **`execute_switch`** (sched/scheduler.rs:4874-4883): under the
  `cpu < 4` gate (:4837 — unreachable past 4; AP registration's
  `expect` panics first), `publish_pending_vspace(cpu, new_vspace)` at
  :4875 precedes the conditional `mov cr3` at :4881, and
  `publish_active_vspace` at :4883 follows unconditionally. Idle
  threads carry `vspace_root = active_pml4()` (init_ap_idle
  :1689-1714), so switches to idle publish/install the kernel root
  like any other.
- **AP bring-up** — the trampoline `mov cr3, payload.cr3`
  (smp.rs:121/159) installs the BSP-staged kernel root before the CPU
  is online; `register_online_cpu` seeds `ACTIVE = active_pml4()` and
  sets the online bit (tlb.rs:206-212). The install→register gap
  exposes only the kernel root, which the door-side binder scan
  refuses to destroy anyway.
- **VMX/SVM** — `VMCS_HOST_CR3` is captured once at
  `configure_vmcs_host_state` (vmx.rs:1143) but `vmlaunch` returns
  `Err("VMX vmlaunch is host-gated in A3")` (vm.rs:1540-1547) —
  unreachable, latent only. SVM `vmrun` hardware-saves/restores host
  CR3, so the tracker never sees a divergent host CR3.
- **Same-value reloads** (`mov cr3, <current>`): mm/mod.rs:290,
  vmm.rs:490/1922, tlb.rs:557-558 — no liveness change, no publish
  needed.

Ordering details that matter and check out: `publish_active_vspace`
stores ACTIVE *before* clearing PENDING (tlb.rs:242-243) — no
both-zero window where a live CR3 reads inactive. A stale PENDING bit
conservatively answers `true` (fail-closed for destroy) until the next
entry's `synchronize_current_vspace` re-stamps ACTIVE from the real
CR3 (tlb.rs:249-258; invoked at syscall mod.rs:38 and fastpath entry
:389). The consult runs inside `CAP_SPACE` + `PAGE_TABLE_EDIT_LOCK`
before tombstone+walk (vmm.rs:1707-1760).

Residuals (documented, carried — strictly narrowed, not widened):
the bind-scan↔destroy non-atomicity named at mod.rs:1464-1467 (28.8) —
a TCB bound between the door-side binder scan and the destroy consult
can still install a dead root's CR3; the atomic records close every
*missed-update* hole but cannot see a thread that was neither bound at
scan time nor scheduled at consult time. Same posture as the audit's
own documentation. The pre-registration AP window above is likewise
bounded (kernel root only, binder-gated).

### F-MM-1-2 (major) — acknowledged chunked shootdown on `map_mmio_region` (VERIFIED; residual site filed)

vmm.rs:182-249: per-32-page chunks install under `VMM.lock()` via
`map_page_no_flush` with `PRESENT|WRITABLE|NO_CACHE|WRITE_THROUGH|
NO_EXECUTE`, then `flush_kernel_mappings_batched(root, &batch[..n],
ShootdownOperation::Map)` runs after the guard drops — install-then-
acknowledged-flush, the correct order. The flush (tlb.rs:393-430)
takes `TLB_COORDINATOR`, targets `shared_kernel_shootdown_targets(
online_mask & 0xF & 0xFF, initiator) | local_bit`, runs
`local_invalidate` (per-page `invlpg`, tlb.rs:576-582) before
publishing, IPIs every targeted remote CPU, and spins for
`acknowledged == target_mask && ACK_FOR_ID == id` — generation-exact.
The remote handler's full `mov cr3, cr3` (tlb.rs:557-558) covers any
batch size; non-global direct-map entries die on the next CR3 switch,
so omitting `mark_inactive_threads_stale` is correct for the shared
half. Timeout → `Err` → caller `.expect` (filed, R-MM-REV-1-2).

Census of every other `map_page_no_flush` editor at HEAD: LAPIC/IOAPIC
installs (mm/mod.rs:175/180) rewrite NC|WT→NC|WT leaves pre-SMP —
semantically null; framebuffer uses `map_page` (flushing variant,
:195); `map_hpet_mmio_pages` callers (pre_if_hpet ×2, pre_if_pm_timer)
each carry per-page `invlpg`; `intel_vtd.rs:1688`/`amd_vi.rs:573`
flush per page; `map_page`/`map_huge_page` run the F-20-9
rollback-on-timeout shape. The one site the census missed —
`map_ecam_page` — is filed as R-MM-REV-1-1.

A narrow carried residual (not filed): a CPU registering online
between `flush_kernel_mappings_batched`'s mask read and its own first
CR3 switch can hold stale direct-map entries — bounded by the AP's
first `execute_switch` and unreachable for a running workload's map.

### F-MM-1-3 (minor) — PDPT PS-leaf refuse (VERIFIED)

`map_page_no_flush` refuses a present PDPT `PS` leaf verbatim at
vmm.rs:551-553 (`return Err("present 1 GiB PDPT leaf (unsupported)")`),
placed after the alloc-create arm and before `table_at` derefs the
entry — mirrors the PD-level split arm. The carried hole the
corrective names honestly stands verified: `map_huge_page`'s PDPT arm
(vmm.rs:663-670) has the identical shape with no PS check — latent
(nothing in-tree mints PDPT leaves); same classification the audit
gave.

### F-MM-1-4 (minor) — telemetry page NX (VERIFIED)

`create_new_vspace` maps the telemetry page `PRESENT | USER |
NO_EXECUTE` (vmm.rs:1243-1250). Read-only + non-executable, matching
the audit's contract.

### F-MM-1-5 (minor) — every-level U/S on the explicit-vspace copy door (VERIFIED)

`copy_to_user_in_vspace` (usercopy.rs:230-242) requires
`inspection_all_levels_user` (the shared helper, :264-276 — `[pml4e,
pdpte, pde, pte].flatten().all(USER)`) plus leaf `W|U`, all under the
`PAGE_TABLE_EDIT_LOCK` hold (:209) after the registration consult
(:217-222). `validate_user_window` uses the same helper (:324) — parity
with the F-ARCH-1-8 contract, exactly the audit's sanction. Read leg
(`copy_from_user`) already enforces all-levels U/S via
`validate_user_window`; no explicit-vspace `copy_from` exists.

### F-MM-1-6 (nit) — MAP_ANON unknown-bits refusal (VERIFIED — every decoder)

`SYS_VSPACE_MAP_ANON` rejects `(map_flags & !FRAME_MAP_KNOWN_BITS) != 0`
before size/vaddr checks (mod.rs:5291-5294). The tree's flag decoders,
censused: `decode_frame_page_flags` (helpers.rs:99 — serves the
frame-cap map door at :856 and the FRAME_PROTECT door at :1092) and the
inline `SYS_VSPACE_MAP_FRAME` arm (:2886) already carry the same test.
All three decoders reject; `FRAME_MAP_KNOWN_BITS = WRITE|EXEC|WC`
(abi.rs:456) is the single definition every site shares. Residual note
(not filed): ANON accepts-but-ignores `FRAME_MAP_WC` — pre-existing
semantics, the audit asked only for unknown-bit refusal.

### F-MM-1-7 (nit) — `MAX_MAPPINGS` at every site (VERIFIED)

`pub(crate) const MAX_MAPPINGS: usize = 4` (cap/space.rs:170) now backs
the `mappings` array (:267, all five init sites) and both `selected`
arrays (mod.rs:975 FRAME_UNMAP, :1114 FRAME_PROTECT). The bound equals
the literal it replaced — equal-or-greater, no semantic drift; a
`selected[sel_count]` store can never overrun since `mappings().iter()`
yields at most `MAX_MAPPINGS` items.

### F-MM-1-8 (nit) — `reprotect_page_expect` single hold (VERIFIED)

vmm.rs:876-955: W^X panic precedes the lock; ONE `PAGE_TABLE_EDIT_LOCK`
hold (:889) covers the pml4→pdpt→pd→pt walk, the phys-match, the flag
swap (1 GiB/2 MiB leaves re-set `HUGE_PAGE`; the 4K arm replaces leaf
flags), and the acknowledged `ShootdownOperation::Protect` shootdown
(:946-952) — no unmapped instant, no second acquisition. Refusal shapes
mirror `ExpectUnmap` exactly: `Absent`/`PhysMismatch(phys)`/
`Reprotected`, plus `UnmapError::ShootdownFailed`. FRAME_PROTECT
consumes them verbatim (mod.rs:1166-1194): Reprotected→continue,
Absent/PhysMismatch→drop stale record + continue,
ShootdownFailed→`mark_mapping_pending` + typed Err. Note: the
`Err(NotMapped)` arm (mod.rs:1181) is unreachable — reprotect never
returns it — a harmless exhaustive match on the shared `UnmapError`.

### F-MM-1-9 (nit) — gen-0 destroy gate (VERIFIED)

`destroy_vspace` refuses `generation == 0` at the entry gate
(`"vspace incarnation required"`, vmm.rs ~1695) before the CAP_SPACE
hold; under the hold the registry `None` arm's tombstone match is
incarnation-exact (`*r == root && *g == generation`) and an unmatched
request refuses `"vspace incarnation unknown"` unconditionally — the
phys-only destroy arm is deleted, matching the claim.

### F-MM-1-10 (nit) — usercopy check-then-copy contract (VERIFIED)

`copy_to_user` documents the non-atomic validate-then-copy window
(usercopy.rs:121-126: partial prefix can land before the fault-recovery
arm; safety holds, atomicity does not). The same contract note stands on
`copy_from_user`. Documentation fix — contract matches the mechanism.

### ABI §13 row — drift matches (VERIFIED)

`conformance/abi-freeze-1.0.manifest.txt:1408` names exactly the three
dispatch bodies that drifted: `SYS_VSPACE_MAP_ANON` (gained the
`!FRAME_MAP_KNOWN_BITS` refusal), `SYS_FRAME_UNMAP` + `SYS_FRAME_PROTECT`
(`selected` now derives `MAX_MAPPINGS`), `SYS_FRAME_PROTECT` (the
unmap→map pair replaced by `reprotect_page_expect`). The described wire
shape — refuse-now on never-honoured bits, unchanged PROTECT result
encoding, literal-equal UNMAP bound — matches the verified diff. The
reprotect helper lives in vmm.rs, outside the hashed dispatch-body
surface, so no fourth body drifts. `tools/check-abi-freeze.sh` → PASS
at review HEAD.

## New-defects scan (14 classes, on the corrective diff)

C1 fastpath/slowpath parity restored (all switch paths publish
identically). C2 — filed (R-MM-REV-1-1, ecam census miss). C5 — the
`try_lock` machinery is deleted; new code takes plain `lock()`s. C6 —
the chunked loop can leave earlier chunks installed on a panic; the
panic is fail-stop so the residue is moot, folded into R-MM-REV-1-2's
contract asymmetry. C7 — `MMIO_SHOOTDOWN_CHUNK` named; the `0xF`/`0xFF`
masks are named constants already. C8/C9 — `checked_add`/`expect` on
the region and page walk are refusal/panic-shaped, never wrapping. C12 —
`remove_mapping_exact`'s `let _ =` is a rollback-class discard (record
absent is the goal state either way). C13 — tombstone ring bounded
eviction documented unchanged. C14 — the "sole caller" census wording
(3 hpet-door callers exist, all compliant) noted under R-MM-REV-1-1.
C3/C4/C10/C11 — nothing new.

## Pin re-aims

`pub mod r_mm_rev1;` at lib.rs END and the `| mm-rev-1 |` ledger row
trip the standing last-mod/last-row pins; each admits the successor
marked `// Re-aim (mm-rev-1)` — equal-or-greater, nothing weakened
(sites: every `last.trim() == "pub mod …"` disjunction and every
ledger-END admission the suite enumerates).

## Artifacts

- Report: `docs/mm-rev-1.md` (this file)
- Host pins: `kernel/tests/r01a-host/src/r_mm_rev1.rs` (+ `pub mod
  r_mm_rev1;` at lib.rs END)
- Sidecar: `kernel/logs/solo-integration/mm-rev-1.cmd.txt`
- Ledger row: `| mm-rev-1 |` at END of `TRACK-U-NATIVE-USERLAND.md`
- Commit: `rev mm-1: ×2` on `rev/mm-1` (push only — the architect
  merges; no PR)
