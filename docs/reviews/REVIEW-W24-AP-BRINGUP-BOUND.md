# REVIEW: w24-ap-bringup-bound -- hostile independent re-derivation

Lane `rev-w24-ap-bringup-bound` (branch `rev/w24-ap-bringup-bound`).
Subject: `w24-ap-bringup-bound` merged on `wave1/integration` at
`855ecb1b0` (impl tip `12c7b92af`, merge parents `6e2183013` +
feature tip; merge base `b738f8dc5`). Doc
`docs/tracku/W24_AP_BRINGUP_BOUND.md`; canonical carrier
`kernel/logs/w24-ap-bringup-bound/carrier-release.host-smp1-m768.log`;
companion `kernel/logs/w24-ap-bringup-bound/carrier-base-diag.log`;
sidecar `kernel/logs/solo-integration/w24-ap-bringup-bound.cmd.txt`;
impl pin `kernel/tests/r01a-host/src/r_w24_ap_bringup_bound.rs`.

Basis: independent re-derivation from the committed carrier bytes,
the merged `vmm_smoke` sources, the kernel exit encoders/decoders,
the merge's first-parent tree, the prior-bound carrier
`kernel/logs/ext-smp-ipi/carrier.log`, and the upstream-fix carrier
`kernel/logs/ext-vmcs-state/carrier.log` -- never the lane doc's own
narration. Both new logs' identities match the committed records:
canonical sha256
`a8e113c2ed8c5b199dce1af62f3c824d33b51c721d1b82565ced888ce74a451e`
at 30,535 lines; companion sha256
`6f3a49b819b8f9ab69f85eb5a5c19107b63fe7d38cd6933ff4eaf99b15609815`
at 30,534 lines -- both values byte-exact against
`iter1_log_sha256` / the sidecar records, and the carriers differ
in 6,481 lines of physical addresses, frame counts and timer
calibration: two genuinely distinct executions, not a doctored copy.

## VERDICT: REVISE -- 0 critical / 0 major / 2 minor / 2 notes

Every load-bearing claim re-derives SOUND from committed bytes and
merged sources: the three authored sub-1MiB pages (ZPAGE 0x7000,
GDT 0x9000, ACPI 0xF0000) are mapped `perms_rwx` at the exact sites
named, matching what silicon serves at conventional RAM, with the
initrd/LAPIC-stub residuals honestly scoped; the AP exit ledger is
byte-exact through all 32 printed exits; the two-layer attribution
(upstream `ext-vmcs-state` db1292091 + this lane's model-layer fix)
is confirmed independently by ext-vmcs-state's own committed
carrier, which already shows the identical 36-exit kernel-VA
frontier under the OLD `perms_rw`; the named next bound (cpuhp
online handshake, `bound=entry-budget` placeholder for a
never-stopped AP) is mechanism-correct. The defects live in the
lane's own new diagnostic machinery and its bookkeeping record:
(F-1) `w24_ept_diag`'s access-class decode mislabels two of the
three live classes -- Write prints `read`, Read prints `?`, and an
invented `cond` stands in for the never-emitted ReadWrite; (F-2)
the kptr scan's VA band `[0xffffff8000000000, 0xffffffff00000000)`
is a hole -- it excludes the kernel-text pointer (`tr_start` ~
0xffffffff81xxxxxx) the scan exists to find and the physmap class
below it, so the scan is dead by construction; (F-3) the TRACK-U
row records "5 tests" against a 6-test pin file; (F-4) the
companion-run recipe records "Same command" but omits that the
`perms_rw` shape required an uncommitted three-site source toggle
-- the recorded commands cannot reproduce run 2.

## Per-claim re-derivation

### (1) THE FIX -- authored sub-1MiB pages execute like silicon RAM -- VERIFIED

The merge's production diff (`6e2183013..855ecb1b0`, 15 files,
+61792/-3) touches exactly `vmm_smoke/src/linux_leg.rs` (+14/-3)
and `vmm_smoke/src/linux_leg/smp_entry.rs` (+61). The map sites at
HEAD:

```
7940:  gmem_map(gmem_cptr, slot, ZPAGE_GPA as u64, perms_rwx)
7954:  gmem_map(gmem_cptr, slot, CMDLINE_GPA as u64, perms_rwx)
7981:  gmem_map(gmem_cptr, slot, GDT_GPA as u64, perms_rwx)
8005:  gmem_map(gmem_cptr, slot, ACPI_GPA as u64, perms_rwx)
8019:  LAPIC_STUB_GPA ... perms_rw  (cfg-gated: unmapped under ext-smp-ipi)
7878:  initrd window ... perms_rw  (unchanged)
```

with `perms_rw = GMAP_PERM_READ | GMAP_PERM_WRITE` and
`perms_rwx = perms_rw | GMAP_PERM_EXEC` (:7673-7674). Faithfulness
re-derived: VMX EPT permissions are host-side and independent of
the guest's own PTE perms -- a nested/hypervisor model that marks
guest DRAM execute-denied invents a bit hardware does not have.
Silicon (and stock KVM) backs guest RAM RWX at the EPT level; the
narrow grant to the authored pages only is conservative-minimal,
not over-permissive -- the initrd data payload stays `perms_rw`
(:7878) and the LAPIC stub is not gmem-mapped at all under
`ext-smp-ipi` (:8018-8019), so 0xfee00000 accesses exit as
EPT-not-present and are served by the MMIO arm (verified live at
exit 20). The zero runs and the kernel payload window were already
`perms_rwx` (:7748/:7827/:7856) -- the claim "the way the zero runs
and the cmdline page around them are already committed" is
verbatim-true. No authored page retains `perms_rw`; the fix
removes the whole invented-NX class, not just the 0x7000 fault.

### (2) THE TWO-LAYER ATTRIBUTION -- VERIFIED, and independently corroborated

Upstream layer: `db1292091` ("ext-vmcs-state: restore evolved VMCS
state after emulation") is an ancestor of the merge tip. Its diff
moves `sync_sregs_from_vmcs` to AFTER the CR-emulation folds in
`vcpu_run` (vmxrun.rs:1233; pre-fix it ran at old :1036, before the
emulation mutated the VMCS) and adds the nine-field `VmxGuestState`
`evolved` capture (vm.rs:3450-3466) restored by
`configure_vmcs_guest_state`. Re-derived mechanism: on every
BSP<->AP vCPU switch `ensure_current_vmcs` vmclear+vmptrlds the
incoming VMCS, so `vmcs_clear` is true and the
`first_entry` arm (vmxrun.rs:231-263) re-authors ALL 40 sreg
fields from the door image -- pre-fix, a stale pre-emulation image
(cr0=0x50033, efer=0x901 -- the values the old carrier's exit-10
print shows) would re-land in place of the evolved state. The
doc's further step -- that the stale image's rip=0 could resume
the AP in long mode and march zero RAM to 0x6fff -- is asserted as
theory ("could replace", "the consistent story") and is consistent
with both carriers; the precise rip path is theory-grade, which the
doc marks honestly.

The independent corroboration is strong:
`kernel/logs/ext-vmcs-state/carrier.log` -- the upstream lane's
own committed carrier, run at --smp 1 --memory 768 with the SAME
leg and the OLD `perms_rw` still on the authored pages -- already
carries the identical frontier:

```
[vmm_smoke] ext-smp AP exit: n=11 kind=0x5
  p0=0xc000008000000000 rip=0xffffffff812a058b ... cs=0x10
[vmm_smoke] ext-smp done: ... ap-attempts=36 ap-exits=36
  ap-failures=0 rip-changes=30 protected=1 long=1 cpl3=0
  bound=entry-budget
```

So the frontier move (0x6fff exec fault -> cpuhp park) belongs to
the upstream layer; this lane's perms change removes the fault's
model surface for any future march. The doc says exactly this
("the old bound's upstream trigger is gone with ext-vmcs-state,
and this lane's perms change removes the fault's model-layer
surface for good") and the companion run (perms_rw restored)
reproducing the identical frontier is the same experiment re-run.
No overclaim of causality. The verdict name "PASS-bound-moved"
skates close to claiming the move -- but the body credits
ext-vmcs-state explicitly both in the verdict text and the
two-layer section, so the record stays honest. Waived.

### (3) AP PROGRESS -- exit ledger verbatim -- VERIFIED byte-exact

All 32 printed AP exits re-derived from the committed canonical
log (grep -c "ext-smp AP exit:" = 32; exits 33-36 exist only in
the census counters, which the print gate `entries <= 32 ||
entries % 128 == 0` explains -- the doc's "36-exit run" is the
census figure, honestly sourced):

- AP entry `cs-base=0x99000 rip=0` (:27123) -- SIPI vector 0x99.
- Exits 1-6: CPUID at real-mode rips 0x1078-0x1144, cs=0x9800 --
  inside the trampoline blob (base 0x98000; rips = cs-relative).
  The p0 decodes as `(subleaf<<32)|leaf` (vm.rs:534): n=1 leaf=0
  (vendor), n=2/3/4 the signature/feature triple, n=5
  leaf=0x80000001, n=6 leaf=1 -- the standard real-mode verify_cpu
  sequence.
- Exit 7 `kind=0xf p0=0x1c` rip=0x99fa1 cr0=0x50033 -- CR access
  (unknown-kind wrap of reason 28), consistent with the prior
  lane's encoding.
- Exits 8-9: MSR rdmsr/wrmsr EFER (`p0=0xc0000080` /
  `0x1c0000080` = index | write<<32 per vm.rs:530), p1=0x901 --
  SCE|LME|NXE, matching the documented trampoline sequence.
- Exit 10 (:27324): `kind=0xf p0=0x1c rip=0x99fd5
  cr0=0x80050033 efer=0xd01 cs=0x8` -- the EVOLVED door image;
  the stale `cr0=0x50033 efer=0x901` print of the old carrier is
  gone, exactly as claimed (F-SMP-3 closed upstream).
- Exit 11 (:27345): `kind=0x5 p0=0xc000008000000000
  rip=0xffffffff812a058b ... cs=0x10` -- kernel VA, 64-bit code
  segment. The p0 decodes leaf=0, subleaf=0xc0000080 -- ecx still
  carrying IA32_EFER's index from the exit-9 wrmsr, precisely what
  silicon leaves in the register file. Self-consistent.
- Exits 12-16: the same CPUID leaf sequence as exits 1-6 re-run at
  kernel VAs (verify_cpu's second pass in the long-mode path);
  exits 17-18 CR accesses; exit 19 APIC_BASE rdmsr (0x1b); exit 20
  EPT violation at p0=0xfee00020 served by the w11 MMIO arm --
  `mmio` predicate hit at smp_entry.rs:231-235, `w11_mmio_service`
  returned true, no stop; exit 21 wrmsr GS_BASE
  (`p0=0x1c0000101`) = 0xffff88808bc8c000 (physmap-range percpu
  base); exits 22-25 CPUID/EFER/CPUID at 0xffffffff812a05xx ->
  0xffffffff812caf2x (progressing startup path).
- Exits 26-32: `kind=0xc` TIMER at rip alternating
  0xffffffff812ffbab/0xffffffff812ffbad -- the pause/mov spin-loop
  signature; census shows the AP parked there.
- Final census (:30498): `icr=4 init=1 deassert=1 sipi=2 drop=1
  vector=0x99 bsp-attempts=2916 bsp-exits=2916 ap-attempts=36
  ap-exits=36 ap-failures=0 rip-changes=31 protected=1 long=1
  cpl3=0 bound=entry-budget` -- every field verbatim-matches the
  doc's quote and the `long=0` -> `long=1` flip vs the prior
  lane's committed census (ext-smp-ipi's `ap-exits=11 long=0
  bound=unhandled-AP-EPT` at its :30277) is real.
- cpu1 threads verified: w17 task dump carries `comm=cpuhp/1`
  (pid 21), `migration/1` (22), `ksoftirqd/1` (23), `kworker/1:0`
  (24), and the w16 hex dump carries `comm=0x312f7068757063` =
  LE "cpuhp/1" (pid 21) at :30493 -- the pin's needle is real.
- `user_exits=0` on both runs (:30516 / base-diag :30515) -- the
  doc's "no userspace claim" caveat is honored.

The companion base-diag log carries the identical ledger shape
(exit 11 at the same kernel VA, exits 26-32 at the same park rip,
census `bsp-attempts=2915 ap-attempts=36 ap-exits=36 long=1
bound=entry-budget`, zero `w24 diag` bytes) -- the old bound did
not recur under the restored `perms_rw`, which is exactly what the
upstream-closure story predicts.

### (4) BOUND HONESTY -- VERIFIED

- The AP never stopped: neither new log contains `ext-smp AP
  bound:` -- the `stop("unhandled-AP-EPT")` and every other
  `self.stop` path in `step()` went unexercised.
- `bound=entry-budget` is honestly a placeholder: the `bound`
  field defaults "no-SIPI" -> "wait-SIPI" -> "entry-budget" at
  Action::Start (smp_entry.rs:94) and is only replaced by a real
  stop name on failure. The doc names it a placeholder ("the
  leg's placeholder for an AP that never stopped").
- The named next bound is mechanism-correct: the AP sits in a
  TIMER-poll spin at a fixed kernel-VA pair -- the shape of
  Linux's `cpuhp_ap_sync_alive` wait (publish SYNC_STATE_ALIVE,
  spin on `ap_sync_state` for the control CPU's
  SYNC_STATE_SHOULD_ONLINE write, which is a BSP-side
  `cpuhp_kick_ap`/`cpuhp_bp_sync_alive` scheduling product). The
  doc scopes it correctly: a BSP-side progress question, not an
  AP-side defect this run observed. Symbol-level attribution
  VERIFIED on this box's own build of the documented payload
  (buildroot 2026.08 + Linux 7.1.13,
  `target/linux-guest/buildroot-2026.08/output/build/linux-7.1.13/vmlinux`):
  `verify_cpu` = 0xffffffff812a0580, so exit 11's rip
  0xffffffff812a058b is `verify_cpu+0xb` -- the `cmp $0x1,%eax`
  directly after `cpuid`, consistent with a CPUID-exit rip;
  exit 32's 0xffffffff812ffbab is `cpuhp_ap_sync_alive+0x2b`,
  `mov (%rdx),%eax` -- the `atomic_read(st)` poll inside the
  `pause`/`cmp $0x4` spin, and kernel/cpu.c:287,398 name the
  waited-for value SYNC_STATE_SHOULD_ONLINE (enum value 4:
  DEAD/KICKED/SHOULD_DIE/ALIVE/SHOULD_ONLINE/ONLINE =
  0/1/2/3/4/5); exit 20's 0xffffffff812a0484 is
  `common_startup_64+0x5c`, `mov (%rcx),%eax` -- the LAPIC MMIO
  read. The doc's per-rip function attribution is byte-exact.

### (5) THE DIAGNOSTIC ARM -- two machinery defects (F-1, F-2)

`w24_ept_diag` (smp_entry.rs:383-433) is invoked before every
`stop("unhandled-AP-EPT")` (:249-250) -- the "armed" claim and the
six 64-byte window dumps (fault page, rip page, .text32 0x99f00,
.text64 0x9a000, pgd 0x9c000, header 0x9d000) are all real. It
fired zero times on both runs, so nothing mislabeled shipped in
evidence. But the arm is NOT honest machinery:

F-1: the access-class decode is

```rust
let acc = match p1 >> 60 {
    1 => "read",
    2 => "exec",
    3 => "cond",
    _ => "?",
};
```

while the door encodes `p1 = gva.unwrap_or(0) | ((access as u64)
<< 60)` over `MemAccess { Read=0, Write=1, Exec=2, ReadWrite=3 }`
(vm.rs:509-513, :540-542); both backend decoders (VMX qual bits
2/1 at vm.rs:2978-2984; SVM exitinfo1 bits 4/1 at vm.rs:2742-2748)
only ever emit 0/1/2. So a Read fault -- the most common class --
prints `acc=?`, a Write fault prints `acc=read` (a wrong label,
not merely absent), `cond` names a class nothing emits and fails
to name ReadWrite, and whenever `gva` is a kernel VA its own bits
60-63 corrupt the field anyway. The single class the bound was
built around (Exec) is the only one that prints correctly. The
first line of a future bound's evidence can actively lie.

F-2: the kptr scan's VA predicate is

```rust
(0xffff_ff80_0000_0000..0xffff_ffff_0000_0000).contains(&v)
```

over u64s read from GPA 0x98000..0xa0000 -- the window that
contains `trampoline_header` (0x9d000) and its `tr_start` field,
which the fn's own comment says the scan exists to find ("the
`trampoline_header->start` kernel pointer the AP was meant to
jump to"; the doc repeats it at :124-126). The accepted band
ends EXCLUSIVE at 0xffffffff00000000 and every Linux kernel-text
VA -- including the observed tr_start landing near
0xffffffff81xxxxxx -- is ABOVE it; the physmap class
(0xffff8880.., e.g. the GS_BASE value 0xffff88808bc8c000 written
at exit 21) is BELOW the lower bound. The band covers a VA hole
Linux maps nothing into. The scan can never print a kptr line:
dead by construction for its stated purpose -- a future lane
reading "no kptr found" would draw an absence conclusion the
machinery cannot support.

### (6) BOOKKEEPING -- mostly verified; two record slips (F-3, F-4)

- Carrier identity: both sha256 + line counts byte-exact vs the
  committed `.cmd.txt` and the sidecar (verified live).
- Merge scope: `6e2183013..855ecb1b0` touches 15 files; zero
  kernel/src + shared + init + tools + libveridian bytes -- the
  `[DECISAO]` boundary is clean.
- US-ASCII: zero non-ASCII bytes in every authored added line
  (doc, sidecar, pin file, lib.rs admits, TRACK-U row, gate
  logs); the carrier .log streams carry their own bytes per the
  standing evidence exemption.
- lib.rs admits: `"r_w24_ap_bringup_bound"` sorted in MODS
  (:12278, between `r_w23_tcp_handshake` and `r_w24_http_fetch`),
  `"| w24-ap-bringup-bound |"` sorted in ROWS (:13148, before
  `| w24-http-fetch |`), `pub mod r_w24_ap_bringup_bound;` at END
  (:20466) with the lane comment block -- all correct.
- TRACK-U row at :1140, `.gitignore` :568 carries
  `!kernel/logs/w24-ap-bringup-bound/**/*.log` -- present.
- Per-vCPU census honesty: `bsp-attempts`/`bsp-exits` and
  `ap-attempts`/`ap-exits`/`ap-failures` are separate counters
  (finish() at smp_entry.rs:265+ prints each); `rip-changes`,
  `protected`, `long`, `cpl3` are AP-side observations. No BSP
  counter masks the AP.
- Gate evidence committed: `vmm-check.log`, `feature-check.log`,
  `abi-freeze.log` (PASS, regen provenance verified, 73
  transitions amendment-covered), `rustfmt-own.log` (the
  linux_leg.rs let-chain decline is a real formatter refusal on a
  pre-existing edition-2024 construct, honestly recorded).
- Sidecar BASE `b738f8dc5` = the merge's true merge base;
  COMMITS line honest.

F-3 (n): the TRACK-U row's pin cell reads "docs + bookkeeping;
5 tests" -- the committed pin file carries six `#[test]`
functions and the sidecar correctly says 6/6. Stale literal.

F-4 (n): the companion run's recipe is not reconstructible as
recorded: "Same command, run-root /tmp/w24-run2" on the committed
tree produces `perms_rwx`, not the "perms_rw restored" shape the
run claims -- the toggle was an uncommitted source edit the
record never names ("a same-tree A/B" hides the one difference
that IS the A/B). The run itself is real (6,481-line divergence,
distinct counters, distinct sha) and the WHAT is named; the HOW
is missing from the reproduction record.

## Findings

### F-W24AP-REV-1 (m) -- `w24_ept_diag` access-class decode mislabels the live classes

`match p1 >> 60 { 1 => "read", 2 => "exec", 3 => "cond", _ => "?" }`
vs the door's `MemAccess { Read=0, Write=1, Exec=2, ReadWrite=3 }` in
`p1 = gva | access<<60`. On committed evidence only Exec prints
correctly: Write -> "read" (wrong label on a load-bearing line),
Read -> "?" (the common class unnamed), `cond` invented for a value
neither backend emits; a nonzero kernel-VA `gva` additionally
corrupts the top nibble. The doc claims the arm "names the access
class" for any future bound; on two of three live classes it does
not. FIXED: decode 0/1/2/3 against the real enum (Read/Write/Exec/
ReadWrite) and mask the field before interpreting (`(p1 >> 60)` is
already the field -- the label table is what's wrong).

### F-W24AP-REV-2 (m) -- kptr scan band is a VA hole; dead by construction

`(0xffff_ff80_0000_0000..0xffff_ffff_0000_0000).contains(&v)` cannot
match the pointer it exists to find: `trampoline_header->start`
observed landing near 0xffffffff81xxxxxx is above the exclusive
upper bound, and physmap pointers (0xffff8880..) are below the lower
bound. Nothing Linux stores in the blob window can print. FIXED:
the predicate must cover the kernel-text/physmap VA classes the
comment names (e.g. accept the observed `0xffff_88..`/`0xffff_ff..`
kernel-VA classes, or the whole high half).

### F-W24AP-REV-3 (n) -- TRACK-U row records "5 tests"; the pin file carries six

The row's pin cell ends "docs + bookkeeping; 5 tests." The committed
`r_w24_ap_bringup_bound.rs` holds six `#[test]` fns and the sidecar
says 6/6 green. FIXED: "6 tests".

### F-W24AP-REV-4 (n) -- companion-run recipe omits the source toggle

"Same command, run-root /tmp/w24-run2 ... a same-tree A/B against
the old permission shape" -- but no runtime knob exists: restoring
`perms_rw` on the authored pages required an uncommitted source
edit (the three `perms_rwx` map sites) that the record does not
name. A reader running the recorded commands gets `perms_rwx`
twice. FIXED: name the toggle (e.g. "with the three authored-page
map sites reverted to perms_rw, uncommitted").

## Checked and waived

- "PASS-bound-moved" naming vs the frontier having moved under
  ext-vmcs-state's carrier already: the verdict text and the
  two-layer section both credit the upstream layer explicitly;
  the companion run documents the attribution experimentally.
  Waived.
- The upstream sub-mechanism (how the stale sreg image produces
  the rip=0 march) is theory-grade -- the doc hedges it ("could
  replace", "the consistent story", "Whatever upstream trigger").
  The observable ground (stale door print gone, kernel-VA resume,
  ext-vmcs-state's committed carrier identical under perms_rw) all
  holds. Waived.
- Exits 33-36 have no printed lines (the `entries <= 32 ||
  entries % 128 == 0` gate) -- the census counts them and the doc
  cites the census. Waived.
- `w7 entry image` line at exit 10 is emitted on the BSP leg's
  next entry, as the doc's "next BSP entry" phrasing says --
  verified adjacent in log order. Waived.
- `cpuhp_ap_sync_alive` / `secondary_startup_64` symbol-level
  attribution was upgraded mid-review from consistent-but-waived
  to VERIFIED: the payload's own vmlinux (built on this box from
  the committed buildroot config) places exit 11 at
  `verify_cpu+0xb` (post-`cpuid` cmp), exit 32 at
  `cpuhp_ap_sync_alive+0x2b` (`mov (%rdx),%eax` = the
  SYNC_STATE_SHOULD_ONLINE poll, enum value 4 matching the
  `cmp $0x4` spin), exit 20 at `common_startup_64+0x5c`
  (`mov (%rcx),%eax` = the LAPIC read). Verified, not waived.
- `rip-changes=31` counts per-entry rip deltas (smp_entry.rs:149);
  the print gate means the ledger shows only 32 of 36 exits --
  both consistent. Waived.
- The rustfmt `let chain` decline on linux_leg.rs:5050 is a real
  formatter refusal on a pre-existing edition-2024 construct --
  honestly recorded in rustfmt-own.log, correctly not chased.
  Waived.

## Defect pins (expected-red until a corr lane heals)

- `defect_m_w24ap_rev1_diag_acc_mislabels` (F-1)
- `defect_m_w24ap_rev2_kptr_scan_dead_band` (F-2)
- `defect_n_w24ap_rev3_tracku_test_count` (F-3)
- `defect_n_w24ap_rev4_companion_recipe_omitted` (F-4)

## This lane's pins

`kernel/tests/r01a-host/src/r_rev_w24_ap_bringup_bound.rs` -- 14
tests: 9 green re-derivation pins (carrier + companion identity,
the perms fix at source with initrd/LAPIC residuals and regression
absences, the full exit ledger verbatim + census fields, the
upstream layer verified against ext-vmcs-state's own committed
carrier, bound honesty -- no AP stop lines + entry-budget
placeholder + per-vCPU counters, impl production scope zero
kernel/src/shared/init/tools, US-ASCII authored surfaces) + the
four defect_* pins above + `rev_lane_bookkeeping` (CLASS B: red
pre-commit, green once this commit lands).

## Corrective addendum (corr-w24-ap-bringup-bound)

All four findings are addressed on `corr/w24-ap-bringup-bound`
(branched off the `wave1/integration` tip carrying this review's
merge, `50bc5a094`). Finding text above is unchanged; each row
names where the correction landed. Two closures are real
machinery fixes in the lane's declared test domain
(`vmm_smoke/src/linux_leg/smp_entry.rs`, the `w24_ept_diag`
arm the findings name); two are record corrections (the impl
TRACK-U row's pin cell and the impl sidecar's companion-run
recipe). Zero `kernel/src`/`shared`/`init`/`tools` bytes; the
frozen review pin file carries zero bytes in the lane delta. No
corrective carrier re-run is owed: the diag arm is bound-side
machinery that fired zero times on both committed carriers, so
the committed carrier stays the runtime evidence under the
frozen pins, and each fix's obligation is re-derived host-side
by `r_corr_w24_ap_bringup_bound.rs` (the corrected match is
re-read against the door's real `MemAccess` enum, the widened
band is re-parsed and probed with the kernel-VA classes the
committed carrier itself records, the impl pin's test count is
re-counted live, and the sidecar's companion window is re-read
for the named toggle).

| id | status | closure |
| --- | --- | --- |
| F-W24AP-REV-1 | CLOSED | The `match p1 >> 60` decode in `w24_ept_diag` now names the door's real `MemAccess` encoding (`p1 = gva | access<<60`; `Read=0, Write=1, Exec=2, ReadWrite=3`): `0 => "read"`, `1 => "write"`, `2 => "exec"`, `3 => "read-write"`, with `_ => "?"` reserved for a nibble a kernel-VA gva corrupts by ORing its own bits 60-63 into the field. `1 => "read"` and the invented `3 => "cond"` are gone. Re-derived in `corr_rev1_acc_decodes_real_classes` (the door enum re-read off `kernel/src/vm.rs`, each arm's label asserted against the class it names, both wrong arms asserted absent). |
| F-W24AP-REV-2 | CLOSED | The kptr scan's band is `0xffff_8800_0000_0000..=0xffff_ffff_ffff_ffff` -- the whole kernel-VA top half from the physmap base. It covers the kernel-text class `trampoline_header->start` lands in (~0xffffffff81xxxxxx, the pointer the scan exists to find) and the physmap class (the committed exit-21 GS_BASE value 0xffff88808bc8c000). Re-derived in `corr_rev2_kptr_band_covers_kernel_vas` (the band's bounds re-parsed off the source line and probed against the committed carrier's own kernel-text rip and physmap values; the dead band asserted absent verbatim). |
| F-W24AP-REV-3 | CLOSED | The TRACK-U `| w24-ap-bringup-bound |` row's pin cell now records "6 tests" -- the committed pin file's real count. Re-derived in `corr_rev3_tracku_row_recounted` (the impl pin's `#[test]` count re-counted live at 6, the corrected row asserted to carry it and drop the stale 5). |
| F-W24AP-REV-4 | CLOSED | The impl sidecar's COMPANION RUN section now names the toggle: run 2 ran with the three authored-page map sites (ZPAGE, GDT, ACPI in `linux_leg.rs`) reverted from `perms_rwx` back to `perms_rw` as an uncommitted source toggle, restored after the run -- the "Same command" recipe is now reconstructible. Re-derived in `corr_rev4_companion_recipe_names_toggle` (the section window re-read for the named mechanism, and the toggle's object re-derived off `linux_leg.rs` -- the three sites carry `perms_rwx` at HEAD). |

Defect pins:
`defect_m_w24ap_rev1_diag_acc_mislabels`,
`defect_m_w24ap_rev2_kptr_scan_dead_band`,
`defect_n_w24ap_rev3_tracku_test_count`, and
`defect_n_w24ap_rev4_companion_recipe_omitted` assert the
corrected states and flip green on this branch with zero edits
to this file's findings and zero edits to
`kernel/tests/r01a-host/src/r_rev_w24_ap_bringup_bound.rs`.
