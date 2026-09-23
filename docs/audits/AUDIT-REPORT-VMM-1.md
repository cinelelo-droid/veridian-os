# AUDIT-REPORT-VMM-1 — the eighteenth external adversarial audit cycle

**Lane:** `audit/vmm-1` (audit-vmm-1). Audited tree `e983f918` on
`hoplite/parion-f1e092d0`. Read-only on `kernel/src`, `user/`, `init/`,
`bootloader/`, `shared/` — this lane adds this report, the host pins
`kernel/tests/r01a-host/src/r_vmm_audit1.rs`, the README tally row, the
`| audit-vmm-1 |` U-ledger row, and the lane sidecar. Conventions
replicated verbatim from the 39.2/ASSIST/INIT/SHELL/VFS/D3/CAP/LLM/
SCHED/MEM/VIRT/ARCH/BOOT/ULIB/COMP/SYSCALL cycles.

**Verdict:** `findings-filed` — **1c/1M/2m/4n** — F-VMM-1-1..8 plus
notes A-VMM-1-1..5. Host suite gate
`cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml`;
`tools/check-abi-freeze.sh`. TCG-only evidence, never hardware.

## A. Surfaces table

| surface | files | verdict |
|---|---|---|
| door census — every `SYS_VM_*`/`SYS_VCPU_*`/`SYS_GMEM_*` number → arm, arg decode, cap gate | `kernel/src/syscall/abi.rs` (`:79-255`), `kernel/src/syscall/mod.rs` arms (`:5972-6364`), `shared/src/syscall_abi.rs` | `conformant` — 14 doors `{50,51,52,53,54,55,56,57,58,59,71,73,74,76}`, kernel/shared twins agree, every scalar crosses via `try_from`/`gmap_perms_from_bits` — the F-SYS-1-3 `as`-narrowing class is clean on this surface |
| VMCS/VMCB lifecycle — create/run/pause/kick/destroy ordering, latch discipline, two-CPU class | `kernel/src/vm.rs` (whole), `kernel/src/cap/space.rs` (`:6396-6509`, `:9885-10264`), `kernel/src/sched/scheduler.rs` (`:1804-1814`, `:3655`, `:3746`) | `findings-filed` — F-VMM-1-2 (inject path is the only door arm that bypasses the vCPU latch), F-VMM-1-4 (cpu-index truncation), F-VMM-1-5 (pause semantics diverge per backend); latch-across-`vmrun`, park gate, `active_vcpu` marker, detach quarantine all verified conformant |
| nested paging / GMEM — gpa→hpa bounds, overlap tracker, retain/release class | `kernel/src/vm.rs` (`:543-1161`), `kernel/src/arch/x86_64/svm.rs` (`:478-839`), `kernel/src/arch/x86_64/vmx.rs` (`:478-824`), `kernel/src/cap/space.rs` (`:5995-6267`, `:9224-9376`) | `findings-filed` — F-VMM-1-1 (no gpa width bound anywhere → aliased walk + walk-into-PS-leaf + unconditional PTE write), F-VMM-1-3 (`unmap_range_reverse` swallows backend errors); interval-compact tracker + preflight ordering verified conformant |
| interrupt injection — vector validation, injection racing exit, NMI/exception classes | `kernel/src/vm.rs` (`:275-281`, `:1173-1337`, `:2403-2467`), `kernel/src/cap/space.rs` (`:6272-6304`) | `findings-filed` — F-VMM-1-2 (race window `:2406-2417` against the unlatched door path); vector bounded `u8`, VINTR-exit field hygiene, kick atomic-by-contract verified |
| exit handling — every exit reason validates before acting | `kernel/src/vm.rs` (`:1899-2330` decode tables + `:2344-2468` run arm), `kernel/src/arch/x86_64/vmx.rs` `handle_vmexit` | `conformant` — both decode tables total, malformed attribute words → `Unknown{raw}`, never a panic, never a silent resume, kick folded before exitcode |
| capability discipline — VM ownership/revocation, vCPU parent-linkage, destroy ordering | `kernel/src/cap/space.rs` (`:3774-4013` create/derive, `:5843-6510` doors, `:8590-8978` reclaim, `:9885-10264` teardown) | `conformant` — CDT liveness revalidated per door, WRITE/GRANT per door correct, ranked teardown Vcpu→Vm→DmaDomain→Gmem→residual, authority one-Vm-per-grant, reclaim pins + quarantine |
| K/HW gate honesty — gated legs refuse cleanly, no pre-gate mutation | `kernel/src/vm.rs` (`:1659-1872` probe/provision, `:2352-2399` run gates), `kernel/src/arch/x86_64/hypervisor/*` | `conformant` — gates fire before any guest-state/VMCB write, typed refusals (`MissingCapability`/`UnsupportedBackendFeature`/`DisabledByFirmware`), probe is read-only CPUID+MSR |
| unsafe/asm — every unsafe/asm carries justification; hypervisor register I/O ordering | `kernel/src/arch/x86_64/svm.rs` (`:1399-1528` vmrun stub), `kernel/src/arch/x86_64/vmx.rs` (`:924-1447` VMXON/stub), `npt_table_mut`/`ept_table_mut` | `findings-filed` — F-VMM-1-8 (unchecked direct-map table alias without SAFETY comments, intercept-word wholesale rewrite); stub save/load symmetry + CLGI-first verified conformant (F-ARCH-1-9 landed) |

## B. Surface dispositions

### Door census — CONFORMANT

The VM-family surface is exactly 14 doors: `SYS_VM_CREATE` 50,
`SYS_VCPU_CREATE` 51, `SYS_VCPU_RUN` 52, `SYS_VCPU_PAUSE` 53,
`SYS_GMEM_MAP` 54, `SYS_GMEM_UNMAP` 55, `SYS_VM_INJECT_INTERRUPT` 56,
`SYS_VM_SET_MSR_INTERCEPT` 57, `SYS_VM_SET_IO_INTERCEPT` 58,
`SYS_VM_DERIVE_GMEM` 59, `SYS_VCPU_REGS` 71, `SYS_GMEM_MAP_RANGE` 73,
`SYS_GMEM_MAP_IOMEM` 74, `SYS_VCPU_KICK` 76 (`abi.rs:79-255`; kernel
and `shared/src/syscall_abi.rs` twin tables agree verbatim). No alias,
no gap, no manifest-only door.

Every bounded argument crosses via a checked decoder — the F-SYS-1-3
`as`-narrowing class does not exist on this surface: `u8::try_from` for
the inject vector (`mod.rs:6141`), `u32::try_from` msr + `u8::try_from`
flags (`:6163/:6167`), `u16::try_from` port + `u8::try_from` flags
(`:6189/:6193`), `usize::try_from` destination slots
(`:5983/:6037/:6058`), `gmap_perms_from_bits` reserved-bit refusal on
every map door (`:6078/:6102/:6315`). Cap gates are uniform: root liveness
→ cap type → WRITE/GRANT right → `require_valid_cdt` on every arm.
`SYS_VM_CREATE` provisions backend objects *before* the CAP_SPACE claim
fail-closed-style (`:5987-6010`); `SYS_VCPU_RUN` publishes the
`active_vcpu` sentinel before CAP_SPACE (`:6224`) and drops the lock
before `run()` (`:6243`). Both intercept doors refuse typed on a
backend that cannot program them — `set_msr_intercept` and
`set_io_intercept` return `UnsupportedBackendFeature` on `Vmx`
(`vm.rs:1238-1241`, `:1296-1299`) rather than recording a silent
no-op.

### VMCS/VMCB lifecycle — findings-filed

The latch protocol is uniform and enforced: `VcpuObject::run` takes the
spin latch across the whole in-flight `vmrun` (`vm.rs:1356-1467`), the
teardown owns the latch via `dying`, `park_preflight` (space.rs:9916-9978)
checks `any_thread_active_vcpu_is` *before* the latch so a live run
refuses teardown; `delete_thread` refuses while `active_vcpu != 0`
(scheduler.rs:3655/:3746); `detach` quarantines rather than panicking on
cross-CPU (`vm.rs:1577-1636`); currency records (`last_cpu`,
`ever_entered`, `record_run_cpu`) are written only on an actually-armed
entry (`:1475-1487`) — a refused or kick-consumed entry never fabricates
currency.

Against that lattice the inject door is the lone non-latch writer —
F-VMM-1-2. The remaining lifecycle findings: the cpu index narrows
into `u8`/`1u64<<cpu` fields with no bound against raw-APIC-ID indices —
F-VMM-1-4; the pause door's semantics diverge per backend — F-VMM-1-5.
The ASID pool is monotone-never-recycled — bounded, typed refusal on
exhaustion — F-VMM-1-6.

### Nested paging / GMEM — findings-filed

The record layer is correct in isolation: `GmemMapping` interval-compact
tracker (`vm.rs:543-604`), overlap refusal before any backend write
(`:784-790`), N6 coalescing (`:791-825`), tracker-capacity preflight
*before* the backend walk (`:827-834`), record mutation only after
backend success (`:843-878`), `unmap_4k` removes the leaf *before*
mutating records (`:1065-1121`), and `unmap_frame_translations` consults
the records generation-exact with unmap-then-free + shootdown re-drive
(space.rs:9224-9376). `map_ps_leaf` refuses every live-slot case
(svm.rs:565/:572/:579).

The layer's bound is wrong in a way the record layer cannot see:
**no gpa width bound exists anywhere in the nested-paging stack** —
doors accept a raw `u64` gpa (`map_range_typed` checks only alignment +
`checked_add`, `vm.rs:763-774`), and every NPT/EPT walk masks the gpa
into 4×9-bit indices (`svm.rs:700-703`, `vmx.rs` twins) — a gpa ≥ 2^48
aliases the low-48-bit space bit-for-bit. That single absent bound arms
three distinct defects (F-VMM-1-1): silent PTE overwrite (`map_4k_inner`
writes unconditionally, svm.rs:709), `ensure_table` descending into a
present PS leaf's *backing frame* as if it were a page table
(svm.rs:775-776), and record↔leaf divergence that wedges mappings and
breaks the frame-death consult. Plus F-VMM-1-3: the mid-map unwind is
explicitly best-effort (`let _ =` on each unmap).

### Interrupt injection — findings-filed

Vector bounds are honest (`u8::try_from` at the door), `Vm::inject`
documents last-wins on the single pending slot, and the VINTR-exit
hygiene clears the armed fields before the fold (`vm.rs:2454-2459`).
The defect is not the vector — it is *where* the door writes land:
`vm_inject_interrupt` (space.rs:6272-6304) mutates
`irq_injection.pending_vector`, `staged_inject`, and the live VMCB
`int_vector`/`int_ctl` fields **without the vCPU latch** every sibling
door takes — racing the run arm's non-atomic read → conditional VMCB
writes → non-atomic clear at `vm.rs:2406-2417` and writing the VMCB
while its `vmrun` is in flight — F-VMM-1-2.

### Exit handling — CONFORMANT

Both decode tables are total and honest: `svm_exitcode_to_vmexit`
(vm.rs:1962-2048) and `vmx_exit_reason_to_vmexit` (:2188-2315) map every
code to exactly one variant; a malformed IOIO size word, an absent
`interruption_info` encoding, an entry-failure reason, and every
unallocated code all land `Unknown{raw}` — never a panic, never a silent
resume, never an invented variant. The IOIO/qualification decodes bound
size before masking `rax` (:1973-1987, :2201-2220); NPF/EPT access
priority is documented (:2009-2022, :2237-2260). The kick flag is
consumed *before* the exitcode fold so a kick IPI never reports as a
host vector (:2460-2466). `handle_vmexit` is an honest always-Stop
skeleton.

### Capability discipline — CONFORMANT

Every arm revalidates root liveness + cap type + right + CDT node at
entry; `Vm` WRITE for inject/intercepts, GRANT for DERIVE_GMEM, Vcpu
WRITE for run/pause/regs/kick, GuestMemory WRITE + Frame/IoMem WRITE +
valid CDT + liveness + cross-root REVOKE share rule on the map doors
(space.rs:6010-6038, :6087-6130, :6177-6227); the P32-R7 IoMem
exclusivity scan refuses a second guest-mapping of any claimed extent
(:6122-6130). `SYS_VM_CREATE`'s authority predicate is the
`VM_HOSTING` Authority cap, generation-exact, one live `Vm` per grant
(`authority_ref`, vm.rs:481-486). Destroy ordering is ranked
Vcpu(1)→Vm(2)→DmaDomain(3)→Gmem(4)→residual(space.rs:8776-8781):
`free_vcpu` latches dying + detaches-or-quarantines keeping the registry
entry on backend failure (:10031-10063); `free_vm` frees every vCPU
before the Vm and folds `run_cpu_mask` into the gmem flush mask
(:10093-10136); reclaim pins (VcpuInFlight / GmemOwnedByLiveVm /
DmaRefCount) hold live objects (:9388-9470).

### K/HW gate honesty — CONFORMANT

The run arm's gates fire before any guest-state or VMCB write
(vm.rs:2363-2399: `np` → `nrips` → `ncr3` → BSP-only →
`ensure_bsp_host_svm` → intercepts); every refusal is a named typed
error (the BSP gate is `UnsupportedBackendFeature("svm run arm is
BSP-only")`, vm.rs:2373-2377). The probe is read-only (CPUID +
`MSR_VM_CR`/`IA32_FEATURE_CONTROL`
reads, `probe_backend` :1659-1758); `provision_*` allocates kernel pages
only; `SvmInterceptBitmaps`/`Npt`/`Ept` Drop-frames clean on any cap
refusal. No gate leg is reachable under TCG that mutates state before
its gate — `set_intercepts_basic`/`set_intr_intercepts`/`set_tlb_control`
writes all postdate the gates. The VMXON/vmlaunch bring-up exists only
as an explicit debug path never reachable via doors (vmx.rs:924-1447;
per-Vcpu VMX arm returns `UnsupportedBackendFeature`, vm.rs:1453-1458).

### unsafe/asm audit — findings-filed

`svm_vmrun_stub` (svm.rs:1399-1452): CLGI first (the F-ARCH-1-9 landing —
interrupts cannot arrive mid-window), 9-push host save, VMSAVE host →
VMLOAD guest → GPR frame load → VMRUN → exit-frame save → VMSAVE guest →
VMLOAD host → STGI — pop symmetry and ordering verified correct; host
interrupts masked across the whole entry via `without_interrupts`
(vm.rs:2427-2430). `vmexit_stub`/`vmlaunch_entry`/`vmxoff_bsp` carry the
same symmetric shape; `vmwrite_checked` readback per field
(vmx.rs:1047/:1112). The one unsafe-surface deficit: `npt_table_mut` /
`ept_table_mut` dereference `phys + DIRECT_MAP_OFFSET` as a page-table
pointer with zero bound and **no SAFETY comment** (svm.rs:839-846,
vmx.rs twin) — the write the F-VMM-1-1 chain drives; and
`set_intercepts_basic`/`set_intr_intercepts` rewrite the intercept words
wholesale each entry — F-VMM-1-8.

## Findings

#### F-VMM-1-1 (c) — the nested-paging stack has no gpa width bound: a `gpa ≥ 2^48` map aliases the low-48-bit space, and `ensure_table` descends into a live PS leaf's backing frame treating guest/IoMem memory as a page table

**surface:** nested paging / GMEM — `kernel/src/arch/x86_64/svm.rs`
Npt (`:529-839`), `kernel/src/arch/x86_64/vmx.rs` Ept (`:478-824` —
compile-verified twin, same three absent checks with `EPT_READ`/
`EPT_ADDR_MASK`), gpa validation at `kernel/src/vm.rs:754-834`, door
arms `kernel/src/cap/space.rs:5995-6267`

**stream:** `SYS_GMEM_MAP` (54), `SYS_GMEM_MAP_RANGE` (73),
`SYS_GMEM_MAP_IOMEM` (74), `SYS_GMEM_UNMAP` (55) — plus the run-time
translation the whole surface exists to produce

**reach:** any domain holding a `GuestMemory` cap with WRITE + a
`Frame`/`IoMem` cap — i.e. every VMM — on a `hypervisor-svm` or
`hypervisor-vmx` build (the TCG evidence features carry
`hypervisor-svm`; the doors and NPT/EPT machinery run there — only the
`vmrun` leg is nrips-gated). No guest execution needed.

**bound analysis:** the gpa bound that must exist exists nowhere:

- Doors pass gpa raw: `gmem_map` → `gmem.map_4k(gpa, …)`
  (space.rs:6044), `gmem_map_iomem` → `gmem.map_iomem(gpa, …)`
  (:6135), `gmem_map_range` → `gmem.map_range(gpa_base, …)` (:6240),
  `gmem_unmap` → `gmem.unmap_4k(gpa)` (:6266).
- `map_range_typed` validates *only* `gpa & 0xfff == 0` and
  `gpa_base.checked_add(len)` (vm.rs:763-774) — an arbitrary u64
  passes.
- Every walk then derives the path from the gpa's low 48 bits:
  `((gpa >> 39|30|21|12) & 0x1ff)` (svm.rs:553-555, :700-703, :726-729;
  vmx.rs twins). Bits ≥ 48 are simply never read — `gpa | (1<<48)`
  walks the identical slots as `gpa`. There is no `< 2^48` check in
  `map_4k_inner`, `map_range_4k`, `map_ps_leaf`, `unmap_4k`,
  `unmap_leaf`, `translate`, or `ensure_table`.
- The record layer stores the full u64 (`GmemMapping::covers_gpa`,
  vm.rs:595-597) — records and leaves diverge the moment a high gpa
  is committed.

Three armed arms fall out of the one absent bound:

1. **Silent PTE overwrite.** `map_4k_inner` writes
   `npt_table_mut(pt)[pt_i] = hpa | bits` unconditionally (svm.rs:709)
   — unlike `map_ps_leaf`, which refuses every live-slot case
   (:565/:572/:579). A `gpa | 1<<48` map over an already-mapped low gpa
   passes the record-layer overlap check (the high interval intersects
   no record) and overwrites the low mapping's leaf with a different
   hpa — silently redirecting that guest-physical page's backing.
   `unmap_4k(gpa|1<<48)` removes the same low leaf while deleting the
   *high* record — the low record permanently wedges (remap refused by
   overlap, unmap returns BadMapping) and a phantom leaf remains
   invisible to the record consult. `translate` reads the same aliased
   slots, so a guest access at the high gpa lands in the low mapping's
   backing — a cross-alias data path the record layer believes
   impossible.

2. **`ensure_table` walks a PS leaf as a page table.** 
   `ensure_table` (svm.rs:766-792; EPT twin) treats *any* present entry
   as a table pointer: `if entry & NPT_PRESENT != 0 { return Ok(
   PhysAddr::new(entry & NPT_ADDR_MASK)) }` — no `NPT_PS` check. A
   `SYS_GMEM_MAP_IOMEM`-installed PS leaf (door 74; 2 MiB PD-PS or
   1 GiB PDPTE-PS, svm.rs:568/:582) IS present. A high-aliased 4 KiB
   map whose low-48 image lands inside that leaf's gpa interval
   descends: `ensure_table` returns the leaf's *backing hpa* as the
   next-level table phys, `npt_table_mut` aliases it via the direct
   map, and the walk reads **the leaf's contents as PTEs**. For the
   2 MiB case the next write `table[pt_i] = hpa | bits` lands inside
   the claimed IoMem chunk — a device-register-space write the kernel
   performs as deputy. For the 1 GiB case the descent continues one
   level deeper: the leaf frame's attacker-writable "entries" select
   the next `PhysAddr` — the VMM owns those frames and writes PTE-shaped
   values through its own vspace mappings — so the final
   `pt[pt_i] = hpa | bits` lands at an **attacker-chosen host-physical
   address**. That is an arbitrary host-physical write primitive, the
   kernel-integrity class.

3. **Record↔leaf divergence defeats the frame-death consult.**
   `unmap_frame_translations` part (b) iterates `gmem.mappings` records
   only (space.rs:9340-9376). Every divergence the alias creates —
   phantom leaf, wedged record, overwritten entry — is invisible to
   that consult, so a `FrameObject` can be freed while an unrecorded
   leaf still translates it (the F-39-2-A retain/release class the
   consult was built to close).

The tree's own comment discloses the missing premise:
`map_range`'s doc (vm.rs:729-735) argues the unconditional PTE write is
safe *because* "the overlap refusal above makes that impossible" — the
refusal it leans on is the record-layer check the alias bypasses.

**severity + trigger sketch:** **critical.** Arm 2 is the chain:
VMM claims an IoMem chunk (its own device-memory claim, minted to its
own CSpace root — the P32-R7 gates all pass for the owner), maps it as
a 1 GiB PS leaf at gpa G; writes PTE-shaped entries into the chunk's
backing frames through its own vspace mapping; then `SYS_GMEM_MAP` a
frame at `G | 1<<48`. The record check passes (no record covers the
high gpa); `ensure_table` descends into the leaf; the planted "PTE"
selects the table phys; the kernel writes `hpa|bits` at the chosen
physical address. Kernel-integrity breach reachable entirely through
typed-`Ok` door returns — and arm 1 alone already buys silent guest-
memory redirection plus a permanent tracker wedge with only Frame caps.

**owner suggestion:** bound gpa at the nested-paging layer — the place
that *knows* the 48-bit architecture — refusing `gpa >= 1<<48` (or the
backend's probed physical-width) typed in `map_4k_inner`/`map_range_4k`/
`map_ps_leaf`/`unmap_*`/`translate`, and mirror it in `map_range_typed`
so doors fail before any walk; add the `NPT_PS`/`EPT_PS` live-leaf check
to `ensure_table` (the `map_ps_leaf`/`unmap_leaf` paths already
implement the shape); add the live-slot refusal to `map_4k_inner` to
match `map_ps_leaf`. Audit lane does not fix.

#### F-VMM-1-2 (M) — the inject door mutates `pending_vector`, `staged_inject`, and the live VMCB int fields without the vCPU latch every sibling takes — racing the run arm's non-atomic consume

**surface:** interrupt injection / VMCS-VMCB lifecycle —
`kernel/src/vm.rs` (`:1173-1337` inject paths, `:2403-2467` run-arm
consume, `:1410-1449` ModelOnly consume), `kernel/src/cap/space.rs`
(`:6272-6304` door body)

**stream:** `SYS_VM_INJECT_INTERRUPT` (56) vs `SYS_VCPU_RUN` (52)

**reach:** any domain holding `Vm`+WRITE calling inject while a runner
thread executes `SYS_VCPU_RUN` on a vCPU of that `Vm`. ModelOnly arm
reproduces the non-atomic-read/clear race host-side; the VMCB-mid-flight
arm needs the SVM hardware leg.

**bound analysis:** the vCPU latch is the surface's single-entry
authority — `run` holds it across the whole `vmrun`, `vcpu_pause`
(:6422-6427) and `vcpu_regs` (:6499-6508) take it explicitly, `kick`
documents why it alone may skip it (atomics-only contract,
vm.rs:1523-1543). `vm_inject_interrupt` does none of that: it writes
`irq_injection.pending_vector = Some(vector)` (:6293 via
`inject_interrupt` at vm.rs:1178-1181) and then, per vCPU,
`inject_interrupt_vcpu` (:1185-1213) — for SVM **writing
`vmcb.set_int_vector(vector)` + `vmcb.set_int_control(1<<8)` directly**
and for VMX/ModelOnly `staged_inject = Some(vector)` — all under
CAP_SPACE, never the latch.

Meanwhile `svm_vcpu_run` consumes the same fields non-atomically
**under** the latch: reads `pending_vector` (:2406), writes the VMCB
int fields (:2409-2415), clears the slot (:2417). The interleavings:

- Door lands between :2406 and :2417 → the door's record is destroyed
  at :2417 while its VMCB arm raced the arm/disarm writes at
  :2409-2415 — the injection is silently lost and the door returned Ok.
- Door lands between the :2409 `set_int_vector` and :2410
  `set_int_control` writes (or straddles the None arm :2413-2414) →
  torn fields: a vector without V_IRQ (silently dropped at entry) or
  V_IRQ armed for a stale vector (wrong interrupt injected).
- Door lands while `vmrun` is in flight → the VMCB is architecturally
  owned by the executing CPU; the writes may be ignored, may race, or
  may corrupt — the SVM arm writes the control fields directly at call
  time by design (`:1196-1200`; "SVM writes `VMCB_CONTROL_INT_CTL`
  and the `int_vector` field directly", :1183-1184).
- `Option<u8>` `pending_vector`/`staged_inject` are plain memory shared
  across two lock domains — a data race under the Rust model too
  (non-atomic `core::ptr::read`/`write` at :1438-1445 makes the
  ModelOnly arm the same shape, host-reproducible).

Every sibling that mutates vCPU state was built to avoid exactly this;
inject is the one door that skipped the pattern.

**severity + trigger sketch:** **major.** Two threads: runner in a
`VCPU_RUN` loop on vCPU0 of a live SVM Vm; VMM issues
`VM_INJECT_INTERRUPT` timed to land inside the :2406-2417 window →
lost injection with an `Ok` return (guest timer/notify starvation —
a correctness-affecting lost wake) or torn int fields; on the K leg
the mid-flight VMCB write is the host-visible arm. Host-side, the
ModelOnly consume shows the non-atomic shape compiles as written.

**owner suggestion:** route the per-vCPU inject through the vCPU latch
like `vcpu_pause` (CAP_SPACE → latch → `inject_interrupt_vcpu`), or —
matching the documented kick contract — make `pending_vector`/
`staged_inject` atomics and serialize the VMCB field arm into the run
entry's own consume (stage only; arm inside the latch at :2406-2417).
Audit lane does not fix.

#### F-VMM-1-3 (m) — `unmap_range_reverse` swallows every backend unmap error: the mid-map unwind is best-effort, and a surviving leaf is invisible to the record consult

**surface:** nested paging — `kernel/src/vm.rs:998-1017` (unwind),
`kernel/src/arch/x86_64/svm.rs:599-639`/`vmx.rs` twin (`unmap_leaf`),
`kernel/src/cap/space.rs:9340-9376` (record consult)

**stream:** `SYS_GMEM_MAP_RANGE` (73) / `SYS_GMEM_MAP_IOMEM` (74)
failure paths

**reach:** any caller whose range commit fails mid-walk (PMM
exhaustion, `TableTrackerFull`, `AddressOverflow`) — the unwind then
runs a per-page `unmap_4k` sweep with every error discarded.

**bound analysis:** on `backend_map_range` `Err`, `map_range_typed`
calls `unmap_range_reverse(gpa_base, pages)` (:836-841) — a
map-reverse per-page sweep that does `let _ = ept/npt.unmap_4k(gpa)`
(:1007/:1011) — **every backend error is silently dropped**. The
doc's own claim is bounded: "unmap_4k on a never-mapped tail page
returns BadMapping and is ignored" (:729-735) — but BadMapping is not
the only Err: an `unmap_4k` that itself fails structurally (the same
walk it just ran) leaves a live leaf whose record was never committed.
The F-VMM-1-1 alias is one such vector — the unwind's aliased indices
remove the *wrong* leaf while reporting success — but the swallowed
error stands alone: a surviving leaf is invisible to the overlap
tracker AND to `unmap_frame_translations` (record consult only,
space.rs:9340-9376), the same phantom-leaf input as F-VMM-1-1 arm 3.
Secondary wart: for `map_iomem` at `size_bits=30`, `pages = 262144` —
the failure-path sweep runs a quarter-million bounded `unmap_4k`
walks under CAP_SPACE.

**severity + trigger sketch:** **minor.** Needs a double failure —
map_range_4k errs mid-range, and one of the unwind's own unmaps errs —
so the reachable window is the alias (F-VMM-1-1) plus pathological
allocator states; the silent drop is the filed defect.

**owner suggestion:** collect unwind failures and surface them (log +
typed `VmmError` naming the stranded span), or have the unwind consult
the planted prefix via a leaf-level walk rather than assuming
per-page granularity. Audit lane does not fix.

#### F-VMM-1-4 (m) — `cpu as u8` + `1u64 << cpu` truncate/mis-shift on raw-APIC-ID indices — the run-CPU/flush masks and `resident_cpu` record wrong CPUs on machines whose cpu index exceeds 63

**surface:** lifecycle — `kernel/src/vm.rs:1878-1881`
(`record_run_cpu`), `:1339-1391` (`Entered{cpu: u8}`,
`resident_cpu.store`), syscall door `mod.rs:6221` (`current_cpu_index()
as u8`), `kernel/src/mm/tlb.rs:194-203` (index = raw APIC ID without
the logical-topology feature)

**stream:** `SYS_VCPU_RUN` (52), `SYS_VCPU_KICK` (76), gmem teardown
flush (`GuestMemoryObject::teardown` vm.rs:1130-1160)

**reach:** any build without `r02b-i1-logical-topology` (or on a host
whose APIC IDs are sparse/high) running a ModelOnly vCPU on a CPU
whose index ≥ 64 — `current_cpu_index()` returns `current_apic_id()`
raw (:202), which on x2APIC tops is an arbitrary value up to the
LAPIC/x2APIC id space.

**bound analysis:** three places assume index < 64 (or < 256): the
door casts `current_cpu_index() as u8` (mod.rs:6221 — truncates ≥256),
`record_run_cpu` ORs `1u64 << cpu` into the run/flush masks
(vm.rs:1879-1880 — `1u64 << 64` is a debug panic, a release masked
shift recording bit `cpu & 63` — the WRONG cpu), and
`resident_cpu`/`Entered{cpu}` are `u8` fields mirroring the same
index. The SVM arm's BSP gate (`cpu != 0` refuse, :2373-2377) keeps
the hardware path honest, but the ModelOnly arm has no cpu check — a
vCPU entered on cpu ≥ 64 corrupts the §9.5 flush set the teardown
broadcast consumes, so the retire-flush misses the CPUs it actually
ran on. `detach`'s `last_cpu == current` comparison (:1593-1603)
compares u8s — the truncation is consistent so it does not break the
quarantine, but it does misname CPUs in the log.

**severity + trigger sketch:** **minor.** TCG is 1-cpu, the K/HW tops
are user-provisioned, and the logical-topology feature normalizes
indices when enabled — the defect is the unchecked bound on a
documented-unbounded input.

**owner suggestion:** bound the index at the door (`cpu > 63 →
UnsupportedBackendFeature` typed refuse) and/or switch the masks to
the canonical logical index unconditionally. Audit lane does not fix.

#### F-VMM-1-5 (n) — `SYS_VCPU_PAUSE` is semantically a no-op on SVM: `set_intercepts_basic` arms HLT interception unconditionally every entry, so a paused and an unpaused guest behave identically, while only `ModelOnly` ever produces `VmExit::Pause`

**surface:** door-contract parity — `kernel/src/vm.rs:1502-1521`
(`pause`), `svm.rs:936-996` (`set_intercepts_basic` arms HLT
unconditionally), `vm.rs:1396-1399` (only ModelOnly produces
`VmExit::Pause`)

**stream:** `SYS_VCPU_PAUSE` (53), `SYS_VCPU_RUN` (52)

**reach:** every backend, every caller — a contract divergence, not a
triggered defect.

**bound analysis:** `pause()` sets `pause_pending` and, for SVM, arms
`set_hlt_intercept(true)` on the VMCB (:1503-1510). But
`svm_vcpu_run` calls `vmcb.set_intercepts_basic()` unconditionally at
*every* entry (:2389 → svm.rs:936 — `INTERCEPT_MISC1` rewritten
wholesale including `INTERCEPT_HLT`), so every guest HLT exits
regardless of pause state: the door's arming is redundant, and an
unpaused guest's HLT still produces a `VmExit::Halt` exit — intercept
coverage strictly broader than the door advertises. Meanwhile
`VmExit::Pause` is produced only by the ModelOnly arm (:1396-1399) —
the hardware backends never report it (the pause flag is consumed
into a no-op field clear at :2420). A VMM reading the door contract
sees `pause`/`VmExit::Pause` as a pair; on hardware the pair never
fires, and `Halt` fires without it.

**severity + trigger sketch:** **note.** No integrity arm — pure
contract asymmetry across backends the VMM cannot detect.

**owner suggestion:** either arm HLT conditionally (only while
`pause_pending`) so `Halt` exits correlate with pause, or report
`Pause` from the SVM fold when a paused HLT exits; document which.
Audit lane does not fix.

#### F-VMM-1-6 (n) — the ASID pool is monotone-never-recycled: a VM churning vCPU create/destroy wedges permanently at `VcpuTableFull`

**surface:** lifecycle — `kernel/src/vm.rs:1830-1862`
(`provision_vcpu_state`: `next_asid` checked `>= caps.asid_count`,
assigned, incremented — never returned), `kernel/src/cap/space.rs`
`free_vcpu` (no ASID handback)

**stream:** `SYS_VCPU_CREATE` (51) churn

**reach:** a long-lived `Vm` whose VMM creates and destroys vCPUs
across its lifetime — `asid_count` is CPUID-probed (≈64 Ki entries on
real hardware), so the wedge is far away but never rolled back.

**bound analysis:** ASIDs are handed out `1..asid_count` once each;
`free_vcpu` tears the vCPU down but the pool slot is gone. Honest in
isolation — the refusal is a typed `VcpuTableFull`, bounded, and a VM
recreate resets the pool — but the pool's size is a hardware quantity
the door never sees, so the wedge arrives as a create refusal with no
indication the pool (not the table) is what is exhausted.

**severity + trigger sketch:** **note.** Bounded typed refusal; the
pool is large enough that honest use never reaches it — the defect is
the never-recycle semantic.

**owner suggestion:** recycle ASIDs on `free_vcpu` (a freed-bitmap or
freelist per `Vm`), or document the pool as create-once-per-VM and
refuse the *churn* pattern explicitly. Audit lane does not fix.

#### F-VMM-1-7 (n) — `lapic_exit_vector` hardcodes `0xFEE0_0000` and reads LAPIC ISR/IRR via the direct map unconditionally — a remapped-APIC or LAPIC-less machine reports a phantom vector

**surface:** exit handling / asm — `kernel/src/arch/x86_64/svm.rs`
`lapic_exit_vector` (:1528+)

**stream:** `SYS_VCPU_RUN` (52) → `VmExit::ExternalInterrupt{vector}`

**reach:** the K leg (a resident INTR exit) on hardware where the
LAPIC is x2APIC-mode (MSR-addressed, no MMIO window) or remapped off
the default base.

**bound analysis:** the helper reads the ISR/IRR vectors from the
direct-map alias of the hardcoded `0xFEE0_0000` base with no LAPIC
presence/mode consult — honest best-effort for the default-base case,
but on an x2APIC machine the MMIO window is architecturally absent:
the read returns `0xFF`-fill or unrelated memory, and the fabricated
vector lands in `SvmExitRecord::vector` →
`VmExit::ExternalInterrupt{vector}` → the VMM injects a bogus
interrupt. Documented best-effort in-line, no probe.

**severity + trigger sketch:** **note.** K-leg only, and the vector is
diagnostic input to a VMM that should be validating anyway; named
because the fabricated value is indistinguishable from a real one.

**owner suggestion:** consult the LAPIC mode/x2APIC bit before the
MMIO read (MSR fallback for x2APIC), or report `0`/unknown when the
base probe fails. Audit lane does not fix.

#### F-VMM-1-8 (n) — `npt_table_mut`/`ept_table_mut` dereference `phys + DIRECT_MAP_OFFSET` with no SAFETY comments, and the per-entry intercept words are rewritten wholesale

**surface:** unsafe/asm — `kernel/src/arch/x86_64/svm.rs:839+`
(`npt_table_mut`), `kernel/src/arch/x86_64/vmx.rs` twin
(`ept_table_mut`), `svm.rs:936-1010` (`set_intercepts_basic`/
`set_intr_intercepts`/`set_hlt_intercept`)

**stream:** the whole nested-paging surface + every `SYS_VCPU_RUN`
entry

**reach:** ambient — no trigger; two defense-in-depth gaps.

**bound analysis:** (a) `npt_table_mut(phys) -> &mut [u64; 512]`
(svm.rs:839-845; EPT twin) is a bare `phys + DIRECT_MAP_OFFSET`
deref — the add is `expect`-checked but there is no direct-map extent
bound and no SAFETY comment naming the invariants the caller must
hold (phys is a page-aligned, PMM-owned table frame); contrast the
host VMM's documented walkers in `mm/vmm.rs`. This is the exact
deref F-VMM-1-1 arm 2 drives at attacker-influenced phys. (b) `set_intercepts_basic` writes
`INTERCEPT_MISC1 = CPUID|HLT|IOIO|MSR|SHUTDOWN|VMRUN` wholesale and
`set_intr_intercepts` rewrites `INTERCEPT_MISC2` wholesale at every
entry (:2389/:2393) — any door-settable intercept bit outside the
canned sets would be silently cleared each run; today no door arms
non-canned VMCB bits (`set_msr_intercept`/`set_io_intercept` program
the IOPM/MSRPM *pages*, not VMCB words; `set_hlt_intercept` is
subsumed), so the trap is latent — an A-series intercept feature that
writes MISC bits lands in a silent-clear.

**severity + trigger sketch:** **note.** No present reach — the
audited gap is the absent justification + the wholesale rewrite
pattern against the file's own audit-annotation standard.

**owner suggestion:** SAFETY comments on both `*_table_mut` fns
naming the direct-map+page-alignment invariants, and read-modify-
write (or compute-and-OR) in the intercept setters. Audit lane does
not fix.

## Notes (A-VMM-1)

- **A-VMM-1-1 (n)** — `kernel/src/mm/vmm.rs` is the HOST VSpace/page-
  table manager (vspaces, direct map, PTE walks, shootdowns), not
  guest machinery — the commissioned "GMEM in mm/vmm.rs" framing maps
  to `vm.rs` `GmemMapping` records + `svm.rs` Npt + `vmx.rs` Ept in
  the tree as it stands. Host-VMM internals were read to the depth the
  guest paths contrast them (the `ensure_table`/`table_at` split);
  their own audit surface is the MEM lane's scope.
- **A-VMM-1-2 (n)** — `vm_inject_interrupt` arms **every** vCPU's
  VMCB/staged slot in one door call (space.rs:6296-6302) but only a
  currently-entered vCPU can deliver; parked vCPUs' armed fields ride
  to their next entry (the disarm arm at :2413-2415 only fires when
  the slot is `None` at read time). Under today's BSP-only run gate
  the multi-vcpu arm is dormant machinery — consistent, but worth
  naming.
- **A-VMM-1-3 (n)** — the run latch is a `spin::Mutex` held across the
  entire in-flight `vmrun` (vm.rs:1356-1467): a second `SYS_VCPU_RUN`
  on the same vCPU spins for the whole guest residency — bounded by
  the next intercept, by design per A-36-1 (the kick door exists
  because the latch cannot serve async ops). No lock-ordering defect:
  CAP_SPACE → latch is the documented order and `kick` is
  atomics-only.
- **A-VMM-1-4 (n)** — the VMXON/vmlaunch bring-up machinery
  (`init_bsp_vmxon`, `configure_vmcs_*`, `vmlaunch_entry`,
  `vmxoff_bsp`, `SAVED_KERNEL_GS_BASE` global) is a BSP-wide explicit
  path never reachable through doors — verified dead-in-door, not a
  door-reachable mutation channel. Its per-Vcpu arm is a typed
  `UnsupportedBackendFeature`.
- **A-VMM-1-5 (n)** — `map_4k_inner`'s missing live-slot check is
  load-bearing *only* under the F-VMM-1-1 alias: with a bounded gpa
  the record-layer overlap refusal makes a live leaf unreachable, and
  the `map_range` doc (:729-735) documents that premise. The check is
  worth adding anyway — it converts a silent overwrite into a typed
  refusal for every future divergence class.

## C. Coverage matrix

| commissioned surface | probed | outcome |
|---|---|---|
| door census — every SYS_VM_*/VCPU_*/GMEM_* number → arm, validation, cap gate | mechanical enumeration (14 doors vs abi.rs/shared tables), every arm's decode + cap chain read end-to-end | `conformant` — tables agree, `try_from`/`gmap_perms_from_bits` total, uniform WRITE/GRANT + CDT gates |
| VMCS/VMCB lifecycle — create/run/pause/kick/destroy ordering, two-core class | `run`/`pause`/`kick`/`detach`/`regs` bodies, `park_preflight`/`reclaim_pins`/`free_vcpu`/`free_vm`, `enter_vcpu_run`/`delete_thread` marker path | F-VMM-1-2, F-VMM-1-4, F-VMM-1-5, F-VMM-1-6; latch-across-vmrun + park gate + quarantine + currency records verified conformant |
| nested paging — gpa→hpa bounds, overlap, retain/release | Npt + Ept map/unmap/translate/ensure_table walk end-to-end, record layer, both door bodies, `unmap_frame_translations` part (b) | F-VMM-1-1, F-VMM-1-3, F-VMM-1-8; tracker preflight/coalesce/unmap-order verified conformant |
| interrupt injection — vector validation, injection-vs-exit race | inject door → `inject_interrupt`/`inject_interrupt_vcpu` → run-arm consume + ModelOnly consume | F-VMM-1-2; vector bound + VINTR hygiene + kick contract verified |
| exit handling — handlers validate guest state | both decode tables read exhaustively, IOIO/qualification/NPF/EPT/exception decodes, kick fold ordering, `handle_vmexit` | `conformant` — total, malformed → `Unknown{raw}`, no silent resume |
| capability discipline — ownership, revocation, parent-linkage, destroy ordering | every arm's cap chain, CDT liveness, `authority_ref` one-Vm, vcpu_table ownership, ranked teardown, reclaim pins | `conformant` |
| K/HW gate honesty | probe read-only-ness, gate ordering vs first mutation, every gated-leg refusal's typed shape, BSP gate | `conformant` — gates before state, typed refusals, no TCG-reachable pre-gate mutation |
| unsafe/asm — justification, register ordering | `svm_vmrun_stub` push/pop + CLGI/STGI ordering, `vmexit_stub`/`vmlaunch_entry` symmetry, `vmwrite_checked` readback, `*_table_mut` | F-VMM-1-8 (missing SAFETY, wholesale rewrite); stub correctness verified |

## E. Findings summary

| id | severity | one-line |
|---|---|---|
| F-VMM-1-1 | c | no gpa `<2^48` bound anywhere (doors→records→NPT/EPT) → aliased walk overwrites live PTEs, `ensure_table` descends into PS-leaf backing frames (attacker-phys kernel write arm), records↔leaves diverge → wedge + free-under-live-leaf |
| F-VMM-1-2 | M | `SYS_VM_INJECT_INTERRUPT` mutates pending/staged/VMCB int fields unlatched vs the run arm's non-atomic consume (:2406-2417) — lost injection + torn fields + live-VMCB write |
| F-VMM-1-3 | m | `unmap_range_reverse` swallows every backend unmap error (`let _ =`) — phantom-leaf input on double-failure; 262144-page sweep wart on the iomem path |
| F-VMM-1-4 | m | `cpu as u8` + `1u64<<cpu` truncate/mis-shift raw-APIC-ID indices ≥64 — wrong flush masks / debug panic on wide tops |
| F-VMM-1-5 | n | pause vacuous on SVM (HLT intercepted unconditionally every entry) and `VmExit::Pause` only ever produced by ModelOnly — backend-divergent door contract |
| F-VMM-1-6 | n | ASID pool monotone-never-recycled → vCPU churn wedges at `VcpuTableFull` |
| F-VMM-1-7 | n | `lapic_exit_vector` hardcodes `0xFEE0_0000` + unconditional direct-map ISR/IRR read — phantom vector on x2APIC/remapped tops |
| F-VMM-1-8 | n | `npt_table_mut`/`ept_table_mut` unchecked direct-map alias, no SAFETY comments; intercept words rewritten wholesale per entry (latent silent-clear trap) |
| A-VMM-1-1 | n | `mm/vmm.rs` is host VMM machinery, not guest — GMEM lives in `vm.rs`/`svm.rs`/`vmx.rs` |
| A-VMM-1-2 | n | `vm_inject_interrupt` arms all 16 vCPUs; only an entered one delivers — dormant under the BSP gate |
| A-VMM-1-3 | n | spin latch held across `vmrun` — second runner spins for guest residency (documented, A-36-1) |
| A-VMM-1-4 | n | VMXON/vmlaunch bring-up path dead-in-door — explicit debug only |
| A-VMM-1-5 | n | `map_4k_inner` live-slot check is load-bearing only under the alias — worth adding anyway |

## F. Context register

- Prior fixes verified in place, not re-reported: F-ARCH-1-9 (CLGI
  before any guest-state access in `svm_vmrun_stub`); F-39-2-A shape
  (retain-before-install + generation-exact consult +
  `unmap_frame_translations` unmap-then-free + shootdown re-drive);
  the §9.4/A3 park gate (`park_preflight` checks
  `any_thread_active_vcpu_is` before the latch); `enter_vcpu_run` +
  `ActiveVcpuGuard` sentinel covering the prepare→run window;
  `delete_thread` refusing `active_vcpu != 0`; the ranked teardown +
  reclaim pins + detach quarantine (bounded visible leak, never unsafe);
  `map_range` tracker-preflight-before-backend + interval coalescing +
  unmap leaf-then-record ordering; `SYS_GMEM_MAP_RANGE` contiguous-
  prefix commit semantics; the A-36-1 kick contract (atomics, fold
  before exitcode); `svm_exitcode_to_vmexit`/`vmx_exit_reason_to_vmexit`
  totality (r29_4/r41_2 pinned).
- Held carries: none — every named finding is actionable inside
  `kernel/src/` (the gpa bound, the latch route, the `let _ =`
  swallow, the cpu cast, the honest refuse, the SAFETY comments).
- Threat posture: the commissioned adversary is any ring-3 domain
  holding the VM-family caps — `GuestMemory`/`Frame`/`IoMem`/`Vm`/
  `Vcpu` with WRITE — every guest and every VMM input treated as
  hostile by definition. F-VMM-1-1 is reachable exactly in that
  posture: cap-mediated door calls with typed-`Ok` returns, no guest
  execution required for arm 2's strongest link (the VMM writes its
  own claim's backing frames). Boundary note (R0_14_BOUNDARY_1.0):
  the K/HW legs are absent-evidence by boundary — every finding above
  names that bound honestly rather than claiming the hardware leg.
- TCG-only evidence; never claim hardware. Findings are source-traced
  chains, not silicon claims; the one guest-run-dependent arm is
  named as such.

## G. Gaps

- **No host-model harness for NPT/EPT walks** — `svm.rs`/`vmx.rs` are
  `hypervisor-*`-gated and never mount under `r01a-host`; the alias
  chain is source-verified but no test drives the leaf walk the way
  `GMEM_MAP_RANGE_FAIL_AFTER` drives `ModelOnly`. A guest-facing
  table model (the r29_4 pattern) would pin the bound.
- **`cap/space.rs` internals audited to door-contract depth** —
  `park_preflight`, `reclaim_pins`, `unmap_frame_translations`,
  `free_vcpu`/`free_vm`/`free_gmem` were read to the depth the VM
  doors reach; their full generality belongs to CAP/SCHED lanes
  (already covered there).
- **`mm/vmm.rs` is host-VMM machinery** — read only for the
  `ensure_table`/`table_at` contrast; the host page-table surface is
  the MEM lane's audited scope.
- **Kick/pause/run ordering under SMP** — the resident-IPI path is
  authored for the BSP-only gate; the multi-CPU consume ordering is
  K-leg territory, absent-evidence by boundary.

## H. Recommendations

1. Bound gpa `< 1<<48` (or the probed physical-width) typed in the
   nested-paging layer AND `map_range_typed`; add the `NPT_PS`/`EPT_PS`
   live-leaf check to `ensure_table`/`ept_ensure_table`; add the
   live-slot refusal to `map_4k_inner`/`ept_map_4k_inner`. (F-VMM-1-1)
2. Route `SYS_VM_INJECT_INTERRUPT` per-vCPU writes through the vCPU
   latch (or atomics + staged-only arm inside the latch), matching
   `vcpu_pause`. (F-VMM-1-2)
3. Surface `unmap_range_reverse` failures — log + typed stranded-span
   verdict; prefer a leaf-level walk over per-page sweep. (F-VMM-1-3)
4. Bound `current_cpu_index() as u8` at the run door and the
   `1u64<<cpu` masks — typed refuse >63 or canonical logical index.
   (F-VMM-1-4)
5. Align `VmExit::Pause` with the hardware contract — conditional HLT
   arm or a paused-exit report — and document the semantics.
   (F-VMM-1-5)
6. Recycle ASIDs on `free_vcpu` (or document the once-per-VM pool).
   (F-VMM-1-6)
7. Consult LAPIC mode before `lapic_exit_vector`'s MMIO read.
   (F-VMM-1-7)
8. SAFETY comments on `npt_table_mut`/`ept_table_mut`; read-modify-
   write the intercept words. (F-VMM-1-8)

## I. Verdict command summary

    cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path ~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml
    tools/check-abi-freeze.sh

Results recorded verbatim in `kernel/logs/solo-integration/audit-vmm-1.cmd.txt`.
TCG-only evidence; never claim hardware.
