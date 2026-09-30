# W8-SPARSE-INIT-NULL — KI-2 follow-up: root-caused + fixed the VeridianOS-side defects behind w7's `sparse_init` panic and the entry-fail storm

Status: **BOUNDED-ADVANCED** on `impl/w8-sparse-init-null` (base
`origin/wave1/integration` @ `96a39d3e5` — the merge carrying the
w7-iommu-multi-device corrective chain). The two VeridianOS-side
defects that produced w7's guest-visible crash and its recurring
entry-fail storms are root-caused with evidence and fixed; the KI-2
leg now boots the Alpine vmlinuz-virt 6.6.14 L2 guest through
`verify_cpu`, CPU identification, `secondary_startup_64` (the former
storm site — entered clean at `efer=0xd01`, `entry=0x13fb`), PCI
config probing, `pat_init`, MTRR setup, `APIC_BASE`/`KERNEL_GS_BASE`
reads, and parks at `native_halt` (rip `0xffffffff8107d59d`) after
**exits=349, guest_bytes=0** — a silent pre-console park, the named
bound. `/init` is not reached — the phase-11.5 marker
`VeridianOS Linux guest init reached` stays absent (pinned negative).

## 1. The named defect — `sparse_init+0xa28` NULL read

w7's leg died at `sparse_init+0xa28` after exits=13958 /
guest_bytes=5255, twice reproducible. This lane's root-cause
evidence, recovered from the vmlinux/System.map disassembly and the
w7 serial/Oops dump:

- The faulting instruction at guest RIP `0xffffffff829d5768`
  (vmlinuz `sparse_init+0xa28`) is `4c 8b 34 25 00 00 00 00` —
  `mov 0x0,%r14`, an absolute-NULL load. It is
  `sparse_early_nid(__nr_to_section(pnum_begin))` with
  `pnum_begin == -1`: `first_present_section_nr` found **no**
  marked-present sections, `__nr_to_section(-1)` resolves to NULL,
  and `sparse_early_nid` reads `->node` off it. The Oops registers
  confirm: `RDX=0` (`__highest_present_section_nr`),
  `RDI=1` (the section scan counter), `CR2=0`, `R15=0x3400`.
- Empty present-sections happens when `memory_present` marks
  nothing — i.e. memblock iterated zero usable ranges. On this
  guest shape (`CONFIG_SPARSEMEM_VMEMMAP`, no NUMA), the only way
  `e820__memblock_setup` leaves no usable range is that every
  candidate page faulted during the walk: **the e820 map advertised
  `[0x100000, 0x3400000)` usable, but the top ~1.3 MiB was not
  EPT-backed**.

### The VeridianOS-side defect

`vmm_smoke/src/boot/consumer.rs::plan_layout` leaf-aligns the
initrd span: `initrd_end_gpa = (initrd_gpa + initrd_len + 0x1FFFFF)
& !0x1FFFFF` — but `commit_window` mapped only
`initrd_member.page_count` pages. The tail pad
`[staged_end, initrd_end_gpa)` stayed **unmapped** while the
zeropage's e820 entry advertises all of `[0x100000, ram_size)` as
usable — the pad sits at the TOP of guest RAM, and memblock
allocates top-down, so the guest's earliest allocations (its first
page tables and the `mem_section` arrays, observed faulting at
`0x33fcXXX`) landed squarely in the black hole: 3,083 EPT
violations with quals 0x181/0x182/0x183 (read/write-during-walk
denied). With its own metadata unreadable, `memory_present` marked
nothing and `sparse_init` dereferenced NULL.

Fix (consumer.rs `zero_runs`): zeros now resume at the STAGED
initrd end — `initrd_gpa + initrd_pages * 4096` — so every
e820-usable GPA is EPT-backed. In this lane's run the coverage is
visible directly: `map_range gpa=0x3309000 pages=247` (the pad
between the staged cpio end and `ram_size=0x3400000`) plus the
authored member `gpa=0x3200000 pages=265` — contiguous backing to
the top of RAM, and **zero** EPT violations in guest execution.

## 2. The entry-fail storm — `0x80000021` at `0xffffffff8100023b`

w7's log showed `reason=0x80000021` (VM-entry failure, guest-state
check) storms at `secondary_startup_64`'s `wrmsr` site. This lane's
run reproduced the storm ~230K lines deep, stuck — vs. w7's
interleaved flap — and the instrumentation root-cause is verbatim:

```
[vmm_smoke] w8 msr w0xc0000080=0x901        # guest wrmsr EFER
[HYP] w8 efer apply: stash=0x901
[HYP] w8 ia32e sync: efer=0x901 ctls_in=0x13fb ctls_out=0x11fb
[HYP] VM-exit reason=0x80000021 rip=0xffffffff8100023b
[HYP] entry-fail image: efer=0x901 entry=0x11fb ...
```

`0x901 = SCE|LME|NXE` — **EFER.LMA (bit10) is NOT set**: a guest
`wrmsr EFER` carries the software-visible EFER; `LMA` is
hardware-derived (it tracks `LME & CR0.PG`) and reads back but is
not door-writable. `sreg_effective` applied the door's raw value
verbatim into `VMCS_GUEST_EFER`, clobbering `LMA` (`0x500 → 0x901`)
on an already-ia32e guest (`cs.ar=0xa09b`, 64-bit CS). The ia32e
entry bit then re-baselined clear (`0x13fb → 0x11fb`), and L0's
nested guest-state check rejected a 64-bit-CS guest without LMA —
every resume failed at entry, forever.

Fix (`kernel/src/arch/x86_64/vmx.rs`):

- `sreg_effective` EFER arm composes LMA from the live field:
  `(value & !EFER_LMA) | (vmread(VMCS_GUEST_EFER) & EFER_LMA)` —
  `emulate_cr0_write` owns the LMA lifecycle.
- `apply_sregs_to_vmcs` re-syncs the entry bit from the **landed**
  field (`vmread(VMCS_GUEST_EFER)` post-write), not the stash.
- `configure_vmcs_guest_state`'s tail sync likewise reads the field.

Post-fix evidence: the same `wrmsr EFER=0x901` sequence now lands
`w7 entry image: efer=0xd01 entry_ctls=0x13fb cr0=0x80050033
cr4=0x20a0 cs.ar=0xa09b` — `0xd01 = 0x901 | LMA`, bit9 set — and
the guest enters and runs. **Zero** `0x80000021` exits in the
pinned leg.

## 3. Carrier accommodation — the `Pit2` counter

The next wall was service latency, not correctness: the guest's
`pit_calibrate_tsc` polls `in $0x42` waiting for PIT ch2's counter
to move; a dead-bus `0xFF` reply never moved, so the poll burned
its 50,000-iteration bound at ~10 ms per VM-exit service —
>300 s wall, never converging inside the leg window.

`consumer.rs` now carries a minimal `Pit2` (gate via port 0x61
bit0, mode/reload latch via 0x43/0x42, lobyte-hibyte read-back
flip-flop) and `linux_leg` ticks it once per serviced exit by
`PIT2_TICKS_PER_EXIT = 11_932` — the ~10 ms exit round-trip at the
8254's 1.19318 MHz. The verify phase exits in 4 reads; the
calibration loop ends on its first iteration with a real counter
delta.

## 4. The named bound

```
[vmm_smoke] w8 msr w0x277=0x407050600070106   # pat_init's canonical table
[vmm_smoke] w8 msr w0x2ff=0x0                 # MTRR_DEF_TYPE off, twice
[vmm_smoke] w8 msr r0x1b                      # IA32_APIC_BASE
[vmm_smoke] w8 msr r0xc0000100                # FS_BASE
[vmm_smoke] w8 msr r0xc0000101                # GS_BASE
[vmm_smoke] w8 msr r0xc0000102                # KERNEL_GS_BASE
[HYP] VM-exit reason=0xc qual=0x0 rip=0xffffffff8107d59d   # native_halt
[vmm_smoke] w4 guest halt after exits=349
[vmm_smoke] w4 run done: exits=349 guest_bytes=0 unsupported_msrs=0
```

The guest parks in `native_halt` (pvops thunk — the caller is
indirect) after the APIC/GS/FS state reads, with the console never
emitting a byte. `pit_calibrate_tsc` runs inside `tsc_early_init`,
which postdates `paging_init` — so the park is **past**
`sparse_init`, and the w7 panic path (`BUG`/`Oops`/`Kernel panic`)
is absent from the log (pinned negative). The park site is a
silent pre-console halt — the strongest candidates are
`stop_this_cpu` after an unprinted early fault, or the idle path;
naming it is the next lane's first evidence hook (the `[vmm_smoke]
w8 msr` census line is left in for that).

## 5. Fixes summary (production + carrier)

- `kernel/src/arch/x86_64/vmx.rs` — `sreg_effective` EFER arm
  composes LMA from the live `VMCS_GUEST_EFER`; both
  `apply_sregs_to_vmcs` and `configure_vmcs_guest_state` re-sync the
  ia32e entry bit off the landed field value.
- `vmm_smoke/src/boot/consumer.rs` — `zero_runs` resumes zeros at
  the staged initrd end (`initrd_gpa + initrd_pages * 4096`), so the
  pad inside the e820-usable span is backed; `Pit2` counter model.
- `vmm_smoke/src/linux_leg.rs` — binds the PIT writes/reads to
  `Pit2`, ticks it per exit; `[vmm_smoke] w8 msr` census line left
  in for the next lane.

Wire surface unchanged — no ABI amendment, no rebake.

## 6. Evidence

- `kernel/logs/w8-sparse-init-null/carrier-release.host-smp1-m512.log`
  — the release carrier leg (`-cpu host`, smp 1, mem 512M).
- `kernel/logs/w8-sparse-init-null/carrier-release.host-smp1-m512.cmd.txt`
  — the runner's per-rep sidecar.
- Sidecar: `kernel/logs/solo-integration/w8-sparse-init-null.cmd.txt`.
