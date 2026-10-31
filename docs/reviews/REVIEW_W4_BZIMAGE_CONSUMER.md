# REVIEW-W4-BZIMAGE-CONSUMER — hostile independent review of `w4-bzimage-consumer`

Lane under review: `feat/w4-bzimage-consumer` @ `6c248953` (PR #75),
base `wave1/integration` (`255f702b`-era branch point; integration has
since advanced — re-aim/census drift is integrator-owned, not
findings). Claim: a domain-side Linux bzImage consumer for vmm_smoke —
init stages the tar's `bzImage`/`initramfs.cpio` into a child-held
radix-12 payload window (slot 200) with a `DomainPayloadInfo` page at
`0x6000_0000_0000`, the member-0 file page 0 RO at `0x6000_0000_1000`,
and a 24×4 MiB untyped grant band at 208..232; `linux_leg` parses the
2.15 boot header, plans 52 MiB guest RAM, commits gmem (546×4K +
19×2MiB zero leaves + staged + authored pages), authors flat-32 vcpu
state, and consumes `SYS_VCPU_RUN` exits — on nested KVM the guest runs
10 emulated exits and parks at `rip=0x10020a`. Parked bound: the L0's
VMCS02 doesn't carry IA32e for the L2 (carrier bound). Sized bound:
CDT arena 2048→6144 (+40,960 B static; u16 revoke worklists 24 KiB ≤
¼ of the 128 KiB stack) for ~4.4K live nodes; initrd 2MiB-aligned
(−384 mints).

**Verdict: REVISE — 0c/0M/1m/5n.** Every headline claim independently
re-derived and holds — including the parked bound's mechanism, which
this review *confirms* at instruction level (the serial's faulting
rip decodes to `mov ss, eax` with a null selector — a #GP(0) in any
non-64-bit mode and legal only under IA32e — so the L2 demonstrably
never entered IA32e; see "What the 10 exits actually prove"). One
minor defect (the u16 CDT worklist truncation invariant is
comment-asserted, never enforced) and five nits.

## Method (independent; nothing trusted from the lane's own pins)

All re-verification is against the lane head `6c248953`, read-only on
production files. Pins live in `kernel/tests/r01a-host/src/
r_rev_w4_bzimage_consumer.rs`; this lane writes zero production bytes.

1. **Source audit** — `init/src/loader.rs` (`PayloadSkip`,
   `DomainPayload`, `DomainUntypedGrants`, `stage_domain_payload`,
   `spawn_driver_domain` hookup, `PAYLOAD_WINDOW_PARK` 262..265),
   `vmm_smoke/src/{linux_leg,boot/{consumer,bzimage,zeropage,acpi,
   gdt,serial_out}}`, `libveridian/src/payload.rs`,
   `kernel/src/cap/cdt.rs`, `kernel/src/cap/space.rs` (`SYS_GMEM_MAP`
   2MiB leg), `kernel/src/vm.rs` (`VmxRegsImage`, door arms),
   `kernel/src/arch/x86_64/{vmx,vmxrun}.rs` (VPID, CR0 mask +
   `emulate_cr0_write`, `sync_ia32e_entry_bit`, PDPTR authoring,
   `VmxRegsImage` apply/sync, entry-fail gate).

2. **Re-derivation** — the pinned Alpine pair re-parsed on the host
   (`kernel/payloads/linux/bzImage` = 10,342,208 B, `setup_sects=29`,
   protocol 0x020F): staging skip `(29+1)·512 = 15,360`, staged
   10,326,848 B = 2,522 pages; `pref 0x1000000 + init_size 0x20D1000 =
   0x30D1000` vs `kernel_end = 0xADA000` → `need + initrd 0xC8000`
   → `ram = 0x3400000` (52 MiB); `initrd_gpa = 0x3200000` 2MiB-aligned;
   zero table re-derived = 7+230+15+294 = 546×4K + 19×2MiB leaves =
   10,274 pages in 1 radix-12 window (≤4,096). Every claimed number
   re-produced from source arithmetic, not the doc.

3. **Serial honesty** — each `w4`/`[HYP]` line mapped verbatim to its
   print site; `w4 exit 15 p0=0x1c` decoded: door class 15 =
   `VCPU_RUN_EXIT_UNKNOWN`, p0 = raw VMX reason 0x1c = 28 =
   `CR_ACCESS` — the masked `mov cr0`+PG the arm emulates and still
   surfaces. sha256 `47be0bd0…f2682` recorded in the lane sidecar
   (log is a `target/` artifact, not committed — cannot re-hash it
   here; reproduced independently instead, next).

4. **K-leg independently re-run on this box** — `/dev/kvm` +
   `kvm_intel nested=Y`; the vendored pinned pair
   (`kernel/payloads/linux/{bzImage,initramfs.cpio}`) staged into
   `target/linux-guest/`, then `tools/run-qemu-linux-kvm.sh
   --linux-guest-carrier --vendor intel --release` to the vmm_smoke
   marker. The serial reproduces the lane's claims verbatim —
   `w4 consumer: payload window live, members=2 window@200
   grants=208..232` / `w4 bzImage: protocol=0x20f …` /
   `w4 plan: ram=0x3400000 kernel=[0x100000,0xada000)
   initrd=[0x3200000,0x3400000)` / `w4 guest zeros=546 (+19x2MiB)
   frames in 1 windows` / `[HYP] vmcs guest sregs: 40 door fields
   applied` / `[HYP] VM-exit reason=0x1c qual=0x0 rip=0x10010e ->
   stop` / `w4 exit 15 p0=0x1c` / `[HYP] VM-exit reason=0x2 qual=0x0
   rip=0x100208 -> stop` / `w4 guest shutdown after exits=10
   rip=0x10020a` / `w4 run done: exits=10 guest_bytes=0
   unsupported_msrs=0`. The K-leg's own `[HYP] VM-exit` trace names
   the faulting rip `0x100208` — one instruction inside `startup_64`
   (disassembly below). Verbatim tails + my run's sha256 in the
   sidecar `kernel/logs/solo-integration/
   rev-w4-bzimage-consumer.cmd.txt`.

5. **Census** — TRACK-U `| ` rows re-counted (472 at lane head → 473
   with this row); kernel/src LoC re-derived (`153,582`); init cells
   (`loader.rs` 4,721 / `main.rs` 466 / `pm_delegation.rs` 783)
   re-derived by direct count; `gmem_map_range` maximal-prefix
   contract re-read at `libveridian/src/syscalls.rs`.

## VERIFIED (the attack surface, held)

- **bzImage header parse fails closed — bounds before trust.**
  `BzImage::parse_prefix` requires `len ≥ 0x26C` before ANY field read
  (every accessor offset ≤ `0x26B`), then `boot_flag=0xAA55`,
  `HdrS` magic, `protocol ≥ 0x020F` (the version gate precedes
  trusting the ≥2.15-only fields), `hdr_end ≤ len`,
  `setup_end ≤ file_len`, `protected_kernel()` non-empty. Typed
  `BzError` per gate; a malformed image cannot index OOB. Re-derived
  on the real payload AND on hand-mutated inputs (host pin:
  truncated/bad-flag/bad-version/hdr_end>len all refuse;
  `bzimage_prefix_bounds_hold`).

- **Staging cannot exceed the window or the pools.** Member
  resolution runs before any object exists; per-member
  `skip > data.len → Failed` (`BzSetupSects` reads `data[0x1F1]`
  only after `len ≥ 0x202`); `total_pages > 4096 → Failed` — the
  radix-12 bound the window CNode enforces; every staged frame is a
  fresh `retype_frame_4k_from_into` drawn tail-first through the
  declared pools with `placed == false → Failed` on exhaustion — an
  oversized initrd cannot write past the band, it exhausts it and the
  stage fails. Writes go through the one-page SCRATCH mapping;
  `n = min(4096, data.len() − off)` is bounded since `off <
  data.len()` for every emitted `j`. Parked slots 262..265 — verified
  free (grep: no other user in `loader.rs`).

- **The header-page split is coherent.** `PAYLOAD_HDR_FRAME` maps the
  member's ORIGINAL `data[0..min(len,4096)]` RO at `hdr_vaddr` — so
  `parse_prefix` reads the genuine boot-protocol page even though the
  staged window starts at `skip`; `file_len = byte_len + skip`
  reconstructs the original file length for the `hdr_end ≤ len`
  semantic. Verified against the pinned image.

- **Plan math re-derived.** `plan_layout` (`consumer.rs:167`):
  `need = max(pref+init_size, KERNEL_GPA + kernel_pages·4096) +
  initrd_pages·4096`; `ram_size = ⌈need⌉4MiB`; initrd span
  leaf-aligned DOWN to `0x3200000`, tail pad never committed. The
  budget refuses rather than clamps (over-conservative — F-6).

- **Zero-run coverage is total.** `zero_runs` emits the complement of
  authored {zpage 0x7000, cmdline 0x8000, GDT/TSS page 0x9000, ACPI
  0xF0000, LAPIC stub 0xFEE00000} + kernel + initrd — re-derived
  546×4K + 19×2MiB = 10,274 pages = the serial claim exactly;
  2MiB-interior mints use `CAP_TYPE_FRAME` size_bits 21 → the
  `SYS_GMEM_MAP` 21-bit leg installs one PD-PS leaf per call
  (both-ends 2MiB alignment gate, contiguous-backing requirement,
  `MAX_GMEM_MAPPINGS 64` ≥ the ~30 intervals the consumer needs);
  4K edges batch ≤4096/window across slots 240..244.

- **vcpu authoring matches the 32-bit entry contract.**
  CS 0x10/AR 0xC09B + data 0x18/0xC093 flat-32 (base 0, limit 4GiB),
  LDTR unusable 0x10000, TR = busy 32-bit TSS 0x08@0x9800 lim 0x67
  AR 0x008B, GDTR 0x9000/**0x27** (5-entry GDT — the authored TSS
  desc at 0x20 requires it; the leg even leaves a `tss32` descriptor
  at index 4 for the decompressor's own `ltr`), IDTR 0/0, CR0=PE(1)
  (door clamps add NE), CR3/CR4/EFER=0, RIP=0x100000, RSI=0x7000
  (`boot_params`), RFLAGS=2, RSP=0x8FE0 seeded in the cmdline page
  tail (protocol provides no stack — documented). The zeropage
  enforces `cmdline_size` and `initrd_addr_max` at build
  (`zeropage.rs:116-126`) — those fields ARE bound, at the
  authored-page layer.

- **Nested-KVM machinery is real and entry-safe.** `VmxRegsImage` =
  the 15-GPR `VmExitFrame` + rip/rsp/rflags; entry restores all 15
  GPRs from the image (rdi loaded last — correct); `entry_failed`
  (reason bit 31) skips `advance_guest_rip` + `sync_regs_from_vmcs`
  so a stale instruction length can't corrupt RIP; `CR0_GUEST_HOST_
  MASK = CR0_PG` routes the guest's `mov cr0` to the arm;
  `emulate_cr0_write` writes guest CR0 + read shadow, toggles
  `EFER.LMA`, `sync_ia32e_entry_bit` glues `VM_ENTRY_IA32E_MODE`;
  PDPTR synthesis walks guest PML4→PDPT→PD through EPT
  (`translate_gpa` honors 1G/2M leaves, not-present `&7==0`);
  VPID=1 on secondary controls.

- **The bound claim is confirmed, not merely consistent — decoded to
  the instruction.** My own K-leg run's exit trace records the
  triple fault at `rip=0x100208` (the door's post-exit sync reads
  `0x10020a`). Disassembling the pinned payload at the fault site
  (protected image +0x200 = `startup_64`):
  `cld; cli; xor eax,eax; mov ds,eax; mov es,eax;` **`mov ss,eax`
  (0x100208)** `; mov fs,eax (0x10020a); mov gs,eax; lea rbp,[rip…]`.
  The faulting instruction is a NULL-SELECTOR SS load — legal in
  64-bit mode, `#GP(0)` in any non-64-bit mode. A corrupted-PML4 walk
  (the consumer-side alternative I went hunting for) cannot single
  out 0x100208 — the whole entry page shares one cached translation —
  but a mode gap fault *exactly* at the first mode-sensitive
  instruction. The serial's `rip=0x10020a` therefore is positive
  evidence FOR the claimed mechanism: the guest executed the
  startup_64 prologue as 32-bit code and died at the first
  instruction that distinguishes the modes. The lane's parked bound —
  "the L0's VMCS02 composition does not carry IA32e" — is
  substantiated by the shown evidence at instruction level.

- **The 10 exits are honest.** `exits` counts door-visible exits; the
  lone printed non-shutdown record is the arm-emulated CR_ACCESS
  (`UNKNOWN`=15, p0=0x1c) — the leg surfaces it raw rather than
  hiding it; the other 9 produce no output by design (CPUID/MSR
  table hits, COM1 reads, non-COM1 writes — verified each arm is
  silent); the terminal record is TRIPLE_FAULT → `VmExit::Shutdown`
  with rip synced from `VMCS_GUEST_RIP` — not circular: the arm did
  not author 0x10020a, it read it. `unsupported_msrs=0` because the
  guest's MSR writes go through the door (EFER/FS/GS bound via sreg)
  before a STAR/LSTAR/SFMASK/KGS write is ever attempted — consistent
  with the observed sequence.

- **CDT raise is a real sized bound, not a lifted number.** Doc
  arithmetic re-derived: `CdtEntry` = 20 B → arena `20·6144+16 =
  122,896` (−`81,936` at 4096 = **+40,960 B** static as claimed);
  worklists `2·6144·2 B = 24 KiB ≤ 32 KiB` quarter-stack; demand
  model consistent — 2,723 staged nodes + domain objects + ~600
  zero-leg mints ≈ 4.4K < 6,144 (the `initrd_gpa` leaf-alignment
  removed ~384 mints of it). F-1 is the residual: the bound is
  priced; the *invariant behind the redesign* is not enforced.

- **Census/hygiene verified.** TRACK-U 472 rows at the head (this row
  → 473); kernel/src `153,582` LoC re-derived by my own `wc -l`;
  `loader.rs` 4,721 / `main.rs` 466 / `pm_delegation.rs` 783
  re-counted; R0_14 re-aims consistent (arch 17,618 / cap 14,755 /
  unsafe 610, per-cluster cells updated, G-4/U-6 bound-record rows
  amended in place).

## FINDINGS

### F-W4BZ-REV-1 (m) — the u16 worklist truncation invariant is comment-asserted, never enforced

`kernel/src/cap/cdt.rs:216-252` — the W4 redesign's revoke worklists
are `[u16; MAX_CDT_NODES]` with `node as u16` / `current as u16` /
`child as u16` truncations. Safety rests entirely on
`MAX_CDT_NODES ≤ 65536` (node ids `0..N−1` fit u16) — asserted in the
comment at line 213 and claimed at line 37 for "every N this arena
can express" — but nothing enforces it: no `const _: () = assert!`,
no `compile_error!`, no trait bound. The arena "can express" any N;
a future raise past 65,536 silently aliases node `k → k mod 65536`,
and `revoke()` then frees the *wrong* subtree while the target's
descendants survive — a latent privilege-leak / wrong-object-
destruction hazard introduced by this lane's redesign. The top doc's
own phrase is false as written (the bound it relies on is a property
of `MAX_CDT_NODES`, not of "every N").

**FIX:** `const _: () = assert!(MAX_CDT_NODES <= 65536);` beside the
const (and correct the "every N this arena can express" claim to name
the bound it relies on). Expected-red pin
`defect_m_w4bz_rev1_u16_worklist_bound_unenforced`.

### F-W4BZ-REV-2 (n) — `parse_info_page` validates every member field except `skip`, which its doc claims it checks

`vmm_smoke/src/boot/consumer.rs:72-74` claims "bounds on every member
record (declared slots …, `skip ≤ member's staged range`)" — the code
at :104 reads `skip` and stores it at :117 with no bound at all. A
member record carrying `skip > byte_len` (or any garbage) is
accepted; `file_len = byte_len + skip` at `linux_leg.rs:192` then
overstates the file for the `hdr_end ≤ len` gate — benign today
because init is the author, but the decode is not the checked surface
the doc claims, and the info page is consumed as a contract page.
Also `:86` computes `grant_base + grant_count` as a plain u64 add —
no wraparound check (`u64::MAX + 1` wraps below the bound).

**FIX:** bound `skip ≤ byte_len` inside the member loop, and use
`checked_add` for the grant-band end. Expected-red pin
`defect_n_w4bz_rev2_info_bounds_incomplete`.

### F-W4BZ-REV-3 (n) — lane doc misdescribes the authored vcpu state it claims verbatim

`docs/tracku/W4_BZIMAGE_CONSUMER.md:79-80` claims "GDTR 0x9000/0x1F,
IDTR 0/0xFFFF" — the code authors `GDTR limit = BOOT_GDT_LIMIT =
0x27` (the 5-entry GDT; at the documented 0x1F the TSS descriptor at
0x20 is unreachable) and `IDTR base 0 / limit 0`
(`linux_leg.rs:502-504`). The *authored* state is correct — the
*recorded* state is stale (0x1F was the pre-TSS 4-entry image;
0xFFFF is a real-mode convention that was never written). Evidence-
honesty drift between the doc's verbatim claim and the shipped
bytes.

**FIX:** correct the doc cells to `GDTR 0x9000/0x27, IDTR 0/0`.
Expected-red pin `defect_n_w4bz_rev3_doc_state_drift`.

### F-W4BZ-REV-4 (n) — the exit-emulation arm discards its own errors

`vmxrun.rs:292` `let _ = vmx::emulate_cr0_write(value);`, :301
`vmread_field(VMCS_GUEST_CR3).unwrap_or(0)`, :323-328 `let _ =` on
the PDPTR0..3 `vmwrite_field` chain, and the `read_gq` closure
collapsing translate/`phys_to_virt`/read failures into 0 →
`pdpte = 0` → PDPTR0 = 0. Every failure silently proceeds with
stale or zero guest state — the guest then faults (bounded), but the
arm can never report its own machinery failing — precisely the class
of failure a bound attribution needs to exclude.

**FIX:** propagate or at least `serial_println!` on failure —
consistent with the file's own `vmx_err_to_vmm` discipline
everywhere else. Expected-red pin
`defect_n_w4bz_rev4_emulate_errors_discarded`.

### F-W4BZ-REV-5 (n) — the in-memory PDPT repair assumes the PAE composition unconditionally

`vmxrun.rs:315-321` writes the derived `pdpte` at offset 0 of
`translate_gpa(cr3 & !0x1f)` — correct under the confirmed PAE
composition (that slot IS `PDPT[0]`), but the same write on any
carrier that *does* compose IA32e would clobber `PML4[0]` (the real
4-level entry → forged PDPE→PD; corrupts every walk of the low
512 GiB). Today the instruction-level evidence confirms PAE, so the
write is right — but nothing ties the write to the mode it assumes;
it is a latent coupling, not a documented precondition.

**FIX:** comment the repair's precondition (or elide the write when
the guest's tables are already PDPT-resident — the VMCS PDPTRs alone
suffice for a correct PAE PDPTR0..3) and note the carrier dependence.
Expected-red pin `defect_n_w4bz_rev5_pdpt_repair_unconditional`.

### F-W4BZ-REV-6 (n) — `plan_layout`'s budget check double-counts staged bytes and never binds the parsed load address

`consumer.rs:181` `ram_size + kernel_pages·4096 + initrd_end_len >
free_bytes` — but the kernel and initrd spans are *inside* `ram_size`
already (`kernel_end ≤ ram_size`, `initrd_end_gpa ≤ ram_size`), and
the staged pages are shared into gmem (`gmem_map_range` maps the
window's own frames — no second draw) — the check over-prices the
band by ~11.3 MiB. Fails closed (correct side), still under the
96 MiB band for the pinned pair — but a larger valid pair could
refuse a configuration that actually fits. Separately, `plan_layout`
never binds `bz.code32_start()` to `KERNEL_GPA` nor checks
`xloadflags`'s XLF_KERNEL_64 — a protocol-valid image with a
different load address is committed at the hardcoded `0x100000`
anyway (the pinned pair is correct; the contract silently isn't
general).

**FIX:** count only what the band actually pays (staged frames +
guest-RAM draw — the shared spans once) or document the conservative
pricing; gate the plan on `code32_start == KERNEL_GPA` (or place the
image at the parsed address) and XLF_KERNEL_64. Expected-red pin
`defect_n_w4bz_rev6_plan_over_counts`.

## What the 10 exits actually prove

Decoded first-hand, now with my own re-run's exit trace: 10
door-visible exits; the printed non-shutdown record is the
arm-emulated CR_ACCESS (raw reason 28 → door `UNKNOWN`=15,
`p0=0x1c`) — one masked `mov cr0`+PG write at guest rip `0x10010e`,
exactly the long-mode transition instruction. The other 9 exits are
silent by design (verified: CPUID/MSR/IO-in/non-COM1 arms produce no
output). The terminal record is TRIPLE_FAULT → `VmExit::Shutdown`;
the hypervisor trace records the fault at guest rip `0x100208`, the
door reports `0x10020a` post-exit — the disassembly places `mov ss,
eax` at `0x100208` and `mov fs, eax` at `0x10020a` inside the pinned
image's `startup_64` prologue.

So the evidence proves: the guest launched, ran real flat-32 code to
the long-mode transition, issued the CR0.PG write (emulated), reached
the 64-bit entry region at 0x100200 in a *non*-IA32e mode (the null-
selector `mov ss` is the first instruction that distinguishes the
modes — legal only under IA32e — and it faulted: #GP(0) → no guest
IDT → #DF → #TF), and parked. The claimed bound — the composed L2
does not carry IA32e — is confirmed by the shown evidence at
instruction level, not merely asserted. The parked wording in the
doc/PR is honest about WHERE it stopped; this review additionally
confirms WHY, and finds one latent coupling around it (F-5) and one
attribution-adjacent nit (F-4).

## SOUND summary

The capability-surface claims hold: staging is bounded by
construction (window ≤4096 slots, pool exhaustion → Failed), parse
fails closed, plan/author/teardown are honest, the 2MiB-leaf door is
correctly gated, the CDT raise is priced with real arithmetic, every
serial claim reproduces verbatim, and the parked IA32e bound is
instruction-level confirmed. One minor defect (the unenforced u16
invariant) and five nits stand until a `corr-w4-bzimage-consumer`
lane lands; none block the wave's capability model.

## Corrective lane

`corr-w4-bzimage-consumer` should land: the F-1 `const assert` +
comment correction, the F-2 skip/checked_add bounds, the F-3 doc
cells, the F-4 error consumption, the F-5 precondition record (or
repair elision), the F-6 budget/bindings fix; flip the six
`defect_*` expected-red pins green by fixing the actual defects.

## Corrective addendum — `corr/w4-bzimage-consumer`

Per-finding closure on this corrective head (merged on top of
`wave1/integration`; census figures in the original findings are the
rev head's — the corr re-derives at the merged head):

| Finding | Closure |
|---|---|
| F-W4BZ-REV-1 (m) | **Closed in production.** `cdt.rs` now carries `const _: () = assert!(MAX_CDT_NODES <= 65536);` — the bound the u16 revoke worklists truncate into is compile-time enforced; a raise past 65,536 fails the build instead of silently aliasing node ids into wrong-subtree revokes. Expected-red pin `defect_m_w4bz_rev1_u16_worklist_bound_unenforced` goes green. |
| F-W4BZ-REV-2 (n) | **Closed in production.** `parse_info_page` computes the grant band with `checked_add`, refuses `grant_count == 0` / `grant_end > 4096`, and the member loop refuses `skip > byte_len`; init's `PayloadSkip::BzSetupSects` arm normalizes `setup_sects == 0` to 4 exactly as `BzImage::parse` does (`(if sects == 0 { 4 } else { sects } + 1) * 512`). Expected-red pin `defect_n_w4bz_rev2_info_bounds_incomplete` goes green. |
| F-W4BZ-REV-3 (n) | **Closed in the doc.** `docs/tracku/W4_BZIMAGE_CONSUMER.md` re-derived to code: GDTR `0x9000/0x27` (5-entry GDT — `0x1F` would leave the TSS descriptor unreachable), IDTR `0/0`. Expected-red pin `defect_n_w4bz_rev3_doc_state_drift` goes green. |
| F-W4BZ-REV-4 (n) | **Closed in production.** The vmxrun CR-access arm propagates: `emulate_cr0_write(value).map_err(..)?`, the guest CR3 vmread `?`, `read_gq` is `Result`-typed end to end (translate_gpa/phys_to_virt failures surface as `ProbeFailed`), and the PDPTR vmwrite chain `.map_err(..)?`. Expected-red pin `defect_n_w4bz_rev4_emulate_errors_discarded` goes green. |
| F-W4BZ-REV-5 (n) | **Closed in production** — the gate option, not just the record. `vmx.rs` exports `VMCS_GUEST_EFER`/`EFER_LMA` `pub(crate)`; the in-memory PDPT[0] write runs only while `guest_efer & EFER_LMA == 0` (the composed L2 runs PAE — the L0 does not carry ia32e), and the PAE-only precondition is named at the site. An ia32e-carrying carrier skips the PML4[0] clobber. Expected-red pin `defect_n_w4bz_rev5_pdpt_repair_unconditional` goes green. |
| F-W4BZ-REV-6 (n) | **Closed in production.** `plan_layout` prices only the committed RAM span (`ram_size > free_bytes` refuses; the staged spans already live inside it — no double-count) and binds the header: `bz.code32_start() != KERNEL_GPA || bz.xloadflags() & XLF_KERNEL_64 == 0` refuses before staging. Expected-red pin `defect_n_w4bz_rev6_plan_over_counts` goes green. |

Corr conventions: pins at
`kernel/tests/r01a-host/src/r_corr_w4_bzimage_consumer.rs` (9 tests);
`pub mod r_corr_w4_bzimage_consumer;` at lib.rs END; MODS/ROWS
inserts; TRACK-U END row `| corr-w4-bzimage-consumer |` (census
497→498) + impl/rev Evidence cells amended; sidecar
`kernel/logs/solo-integration/corr-w4-bzimage-consumer.cmd.txt`; lane
doc `docs/tracku/CORR_W4_BZIMAGE_CONSUMER.md`. Production edits are
the cdt const-assert, the consumer bounds + plan fix, the loader
setup_sects normalization, the vmxrun propagation + EFER gate, and
comments — kernel-internal only, no wire drift
(`tools/check-abi-freeze.sh` PASS). The lane's own census cells are
re-aimed in place (`rows, 472/473` → 498, impl pin recount
153_582→154_341 + loader 4_721→4_725, rev pin's stale
emulate/setup_sects needles, R0_14 `cap/` 15,343 / `arch/` 17,633 /
`**total**` 154,341 at merged-head live recount) with
`Re-aim (corr-w4-bzimage-consumer)` markers; other lanes' census
literals stay integrator-owned expected-red.
