# REVIEW: W15-SYSCALL-DELIVERY -- hostile independent review

Lane reviewed: `feat/w15-syscall-delivery` (PR #200 ->
`wave1/integration`), impl head `80ec08cb8` merged with
`origin/wave1/integration` tip `892c9e006` -- reviewed at the fused
head `5980b2600` (union-merge: TRACK-U rows + lib.rs END decls +
leg census blocks unioned, both sides kept; the diff3 nesting in
`linux_leg.rs` resolved halt-wake + init-runs + syscall prints in
order). This lane is read-only on production + lane files: it
writes only this review, the pin file, the TRACK-U END row, the
lib.rs admits, and the sidecar.

## Verdict: REVISE -- 0c / 0M / 1m / 4n

The mechanism core re-derives SOUND on every axis the brief named,
and two of the hunted defect classes come back clean: the swap
pages are `VmxRegion`s owned by `Vmcs` (Drop parity with `region` -
no new leak class, nothing to unmap by hand), the index fields are
authored kernel-side only (the leg and consumer carry zero
references to `msr_area`/`msr_bitmap`/`W15_SWAP_MSRS` - the guest
cannot reach the swap state), the bitmap is armed inside
`VMX_RUN_GATE` after the controls block re-zeroes the counts and
before `first_entry` (armed before the first entry, not lazily),
and `CSTAR` sits in the swap set so the compat-mode SYSCALL target
is covered by the same mechanism - no 64-bit-only elision. The
`entries=1/returns=0` asymmetry is honest: the lone landing is the
exit-19 long-mode kernel-text transition and userspace never ran.
The carrier log re-counts to exactly 182,445 lines and its sha256
pairs the committed run record. Five findings below: one real
regression (the lane's own new census read reintroduces the banned
`unwrap_or(0)` literal its sibling corr lane eliminated file-wide,
flipping a frozen whole-file pin at fusion) and four notes.

## Re-derivations (zero trust, against committed artifacts)

### Claim: MSR bitmap wiring (vmx.rs + vmxrun.rs `VMX_RUN_GATE` placement) -- SOUND

`W15_SWAP_MSRS: [u32; 8]` = SYSENTER_CS/ESP/EIP, STAR, LSTAR,
CSTAR, SFMASK, KERNEL_GS_BASE, verified against the source array
(not the doc list). The bitmap is created all-ones
(`write_bytes(0xff)` over the PMM page) and `w15_msr_bitmap_pass`
clears the read bit at `band + (lo >> 3)` and the write bit at
`read_off + 0x800`, with `band = 0x400` for `index >= 0xc000_0000`
-- the SDM two-band layout, re-checked per index. The VMCS field
encodings are the architected values (0x2004 bitmap, 0x2006/0x2008/
0x200a the three area fields, 0x400e/0x4010/0x4014 the counts) and
`CPU_BASED_MSR_BITMAP_CTL` (`1 << 28`) is set in the controls
block. The guest image at `+0` is shared between exit-store and
entry-load, the host image at `+0x800` serves exit-load, and the
host qword is re-read via `read_msr(index)` at every arm - the
restored values track the core's own `syscall::init_core`
programming. The arm call sits inside `VMX_RUN_GATE` (184) after
`configure_vmcs_execution_controls` (192 - which writes all three
counts to 0, so the arm's `count=8` survives) and before
`first_entry` (200) + the `n=8 armed` marker (205): armed before
the first entry.

### Claim: in-guest pass-through of the 8 swap indexes, no exits -- SOUND

Across all 182,445 lines (re-counted) of the committed carrier log:
zero `w8 msr w<idx>` writes and zero `w8 msr r<idx>` reads for any
of the eight indexes. The full read census was enumerated - 29
reads at 0x140, 0x179, 0x17a, 0x1b, 0x201e, 0x277, 0x2ff, 0x34,
0x3a, 0x4e, 0x64e, 0xce, 0xfe, EFER, FS_BASE, GS_BASE - none in
the swap set; writes hit only EFER/GS/FS + door-managed indexes.
`unsupported_msrs=0` vs the w15-init-runs frontier's 3 (the three
swallowed swap-index writes, gone by mechanism). Corroborating in
the entry-fail image: the guest's SYSENTER_EIP carries a
guest-authored kernel text value (`0xffffffff81001db0`) -
programmed in-guest without an exit.

### Claim: `0x80000022 qual=0x1` nested-KVM fix honesty -- SOUND

The ADR records the failure shape exactly (vmlaunch refused on
VM-entry MSR-load index 0; KVM `nested_vmx_load_msr` returns i+1)
and the fix is in the code, not just the doc: `*guest_entry =
index as u64` authors the index in the guest image (whose data
qword is deliberately left alone - zeros pre-entry, the prior
exit-store afterwards) while `*host_entry` gets index + live value.
Both-image authoring is what nested KVM's msr-list check requires.

### Claim: park narrative (2048 polls IF=1, ch0_armed=0 lvtt=0, blocked-by-STI bounce) -- SOUND

Verbatim in the log: boot reaches the Serial-8250 region; the halt
arm shows `rflags=0x206` (IF=1), `lvtt=0x0`, `pit2 ch0_armed=0`;
one wake `vec=0x20 src=4 entry=1 polls=1` committed, whose injected
entry bounced `reason=0x80000021 intst=0x1` (invalid guest state,
blocked-by-STI), retried, and re-halted at `reason=0xc`; the bound
printed `2048 polls without a deliverable vector if=1`; the close
reads `halt_entries=2 wake_deliveries=1 resumed_exits=1
park_polls=2049` (2049 > 2048 is the off-by-one print convention,
consistent with the sibling lanes' bound accounting). The census's
`injected=0` is consistent: the committed inject's landing region
never produced a counted crossing (the flap `continue` skips the
census; the flag clears at the next counted exit, which landed at
kernel rip - no crossing).

### Claim: owner-ruling compliance (zero new VCPU_SREG_* rows, ABI unmoved) -- SOUND

`git diff <merge-base>..<impl-head> --name-only` over `shared/` is
empty and over `kernel/src` touches only `vmx.rs` + `vmxrun.rs`;
`-S VCPU_SREG_` over `shared/` is empty; EFER stays door-managed
(`w8 msr w0xc0000080=0x100` then `=0x901` exits at 15/22; the
`w15 efer sce armed exits=22` flag fires on the SCE bit). The
consumer's `MsrWrite::Unsupported` arm change is comment-only -
the arm is now a fallback disposition for a platform whose
capability fold drops bit 28.

### Claim: ring census arithmetic -- SOUND (with F-1, F-3, F-4 named)

One `VCPU_REG_RIP` read per counted exit; the `w15_kernel_seen`
latch suppresses pre-long-mode low-half churn; transitions score
`w15_sys_entries`/`w15_sys_returns`; committed injects debit the
next kernel landing via `w15_inj_in_flight` (six commit sites each
set it - five gated on `is_ok()`, the reflect site is F-4). The
close line `entries=1 returns=0 injected=0 efer_sce=1 esites=1
rsites=0` closes arithmetically against the site prints (one entry
print, zero return prints, one wake). The census's own RIP read
site is F-1.

## Findings

### F-W15SD-REV-1 (m): the lane's new census read reintroduces the banned `unwrap_or(0)` RIP read

linux_leg.rs:3398 reads `let w15_rip = vcpu_reg_read(vcpu_cptr,
VCPU_REG_RIP).unwrap_or(0);` - the exact literal
`corr-w15-init-runs` eliminated file-wide closing F-W15IR-REV-4
(the corr moved every such read to `if let Ok(rip15)`). The impl
branched pre-corr (its merge-base carried 9 inherited hits); the
union merge preserved all nine corr rewrites, so at the fused tip
this one new site is the file's only hit - one line that flips the
frozen whole-file pin
`r_rev_w15_init_runs::defect_n_w15ir_rev4_rip_read_error_skips_census`
red. The semantic channel is identical to the closed finding: a
failed read synthesizes rip=0, lands in the low arm, and post-latch
increments `w15_sys_returns` while recording site 0 - a silent
misclassification in a census whose job is honest attribution.
Correct state: the read error skips the census arms (the file's
other nine sites show the shape). Defect pin:
`defect_m_w15sd_rev1_rip_read_error_skips_census`.

### F-W15SD-REV-2 (n): "RIP after sysret" overcommits the instruction class

The lane doc (`= "RIP after sysret"`), the ADR (`the "RIP after
sysret" evidence`), and the close-block comment (`the sysret-landing
evidence`) name the high->low record after one specific return
instruction. The census observes ANY kernel->user landing -
sysret, iret, whatever the guest uses; no SYSRET emulation exists
in the leg and `returns=0` means nothing was actually labeled this
run. The leg comment's own hedge (`sysret/iret returns`) shows the
correct framing exists; the docs and the close comment should say
the kernel->user landing they record. Defect pin:
`defect_n_w15sd_rev2_landing_not_sysret_evidence`.

### F-W15SD-REV-3 (n): the site tables cap at 8 with silent overflow

`w15_entry_sites`/`w15_return_sites` are `[u64; 8]`; the record arm
checks `site_n < sites.len()` and drops the ninth+ distinct site
uncounted - `esites`/`rsites` under-report with no signal on the
close line. A hostile reader cannot distinguish "8 distinct sites"
from ">=8". Correct state: an overflow counter surfaced on the
`w15 sys done:` line (or the cap named in the docs). Defect pin:
`defect_n_w15sd_rev3_site_overflow_counted`.

### F-W15SD-REV-4 (n): the fault-reflect site debits unconditionally

`let _ = vm_inject_interrupt(vm_cptr, vec8); w15_inj_in_flight =
true;` - the W10 trapped-fault reflect ignores the inject result
but sets the debit flag anyway, while the five other commit sites
set it inside `is_ok()` arms. A rejected reflect still debits the
next kernel landing as injected - a real guest-initiated entry
misattributed, the opposite-direction sibling of the channel F-1
opens. Correct state: the flag sets only behind a committed
inject, like its siblings. Defect pin:
`defect_n_w15sd_rev4_reflect_debit_gated_on_commit`.

### F-W15SD-REV-5 (n): the `LSTAR=0` counterfactual is physically wrong

The ADR's motivation paragraph claims that pre-lane, "any userspace
`syscall` would have vectored to `LSTAR=0`". Swallowed wrmsr writes
never touched the PHYSICAL LSTAR, which `syscall::init_core`
programs per-core to the host's own `syscall_entry` - a guest
`syscall` would have vectored to the HOST's LSTAR and run the
host's syscall handler in guest context (confused host entry), not
dispatched to 0. The swap's real value - isolation between two
LSTAR programs - is stronger than the stated one; say what the
hazard actually was. Defect pin:
`defect_n_w15sd_rev5_lstar_counterfactual_scoped`.

## Deliverables

Review doc (this file); expected-red pins
`kernel/tests/r01a-host/src/r_rev_w15_syscall_delivery.rs` (12
green re-derivation + 5 `defect_*` pins asserting the correct
state - green only when the fixes land; a corr lane edits neither
this file nor these findings); TRACK-U END row
`w15-syscall-delivery-rev`; lib.rs sorted MODS/ROWS admits + END
decl; sidecar
`kernel/logs/solo-integration/rev-w15-syscall-delivery.cmd.txt`
with verbatim gate tails + the EXPECTED-RED classification
(including the F-1 frozen-pin regression).

## Corrective addendum (corr-w15-syscall-delivery)

The corrective lane `corr/w15-syscall-delivery` (branched off this
review's head `ed7e19dbf`; fused with the `wave1/integration` tip
`52d048e41` carrying the exception-delivery merge, union-merge --
the w15 census tails unioned with zero marker residue) lands the
fix each defect pin names -- all five `defect_*_w15sd_rev*` pins
assert the correct state and flip green with zero edits to this
file's findings or the review pin file.

| id | status | closure |
| --- | --- | --- |
| F-W15SD-REV-1 | CLOSED | the census read binds `let w15_rip = vcpu_reg_read(vcpu_cptr, VCPU_REG_RIP)` and every census arm (kernel-hi latch, entry/return/inj classification, site stores, `w15_prev_kernel`, the debit-flag clear) runs only under `if let Ok(w15_rip) = w15_rip` -- a failed read classifies nothing, synthesizes no rip=0, and leaves the inject debit armed for the next countable exit; the same skip landed on the three sibling sites the exception-delivery fuse carried in (`w15_exc_forensics`, the 64K beat, the `w15 excd` delivery line), so the frozen whole-file pin `r_rev_w15_init_runs::defect_n_w15ir_rev4` un-redds too -- zero `unwrap_or(0)` RIP reads file-wide |
| F-W15SD-REV-2 | CLOSED | the ADR, the lane doc, and both leg comments now name the record the kernel->user landing it is (any return instruction class, not a SYSRET-specific claim); the leg's `sysret/iret` hedge survives as the hedged list it always was |
| F-W15SD-REV-3 | CLOSED | `w15_site_ovf` counts every distinct site dropped past the 8-slot caps (both tables) and prints `site_ovf=` on the `w15 sys done:` close line; `esites`/`rsites` stay honest caps and the tail is no longer silent |
| F-W15SD-REV-4 | CLOSED | the fault-reflect site gates the debit on commit: `if vm_inject_interrupt(vm_cptr, vec8).is_ok() { w15_inj_in_flight = true; }` -- the `let _ =` ignore is gone and a rejected reflect cannot mark the next kernel landing injected |
| F-W15SD-REV-5 | CLOSED | the ADR's motivation now names the real pre-lane hazard: swallowed wrmsr left the PHYSICAL LSTAR at the host's own `syscall_entry` (programmed per-core in `syscall::init_core`), so a guest `syscall` would have dispatched the host's handler in guest context (confused host entry); the `LSTAR=0` counterfactual is gone |

Defect pins: `defect_m_w15sd_rev1_rip_read_error_skips_census`,
`defect_n_w15sd_rev2_landing_not_sysret_evidence`,
`defect_n_w15sd_rev3_site_overflow_counted`,
`defect_n_w15sd_rev4_reflect_debit_gated_on_commit`,
`defect_n_w15sd_rev5_lstar_counterfactual_scoped` -- green on
the corr tree via the artifact fixes above.
