# REVIEW: w23-second-pass (hostile independent review)

Lane: `rev-w23-second-pass` (branch `rev/w23-second-pass`).
Subject: `feat/w23-second-pass`, merged onto `wave1/integration`
at `c4f32a103` (impl head `aab19be86`, lane base `305b65309`;
reviewed on `rev/w23-second-pass` at merge `c4f32a103` -- the impl
IS merged, so the reviewed tree carries the impl bytes verbatim).
Docs under review: `docs/tracku/W23_SECOND_PASS.md`, the
`| w23-second-pass |` TRACK-U row (END row :1114), sidecar
`kernel/logs/solo-integration/w23-second-pass.cmd.txt`, pin file
`kernel/tests/r01a-host/src/r_w23_second_pass.rs` (5 tests), the
`vmm_smoke/src/linux_leg.rs` fix hunk (+50/-16 vs `305b65309`,
the only production-surface byte change), and both committed
carrier logs.
Canonical artifacts under review (re-derived verbatim):
`kernel/logs/w23-second-pass/carrier-release.host-smp1-m768.log`
-- 163,433 lines, sha256
`c28b17456ba25291dc6d241c4e7273f71e3356370433a48c96ee13636e2d911b`
(matches the committed `.cmd.txt`'s `iter1_log_sha256` exactly) and
`carrier-release.host-smp1-m768.before.log` -- 142,994 lines,
sha256 `7f091dd41139c801247f88276ed4534dd9ef3703b0412dc404ec874a5fadd3e2`
(matches the sidecar's pinned digest).
Scope: read-only on production and lane files; every claim
re-derived independently from source and committed artifacts.
Upstream kernel sources re-read from the in-flight rebuild tree
(`arch/x86/boot/compressed/head_64.S`, `vmlinux.lds.S`,
`arch/x86/kernel/reboot.c`, `include/linux/reboot.h` of
linux-7.1.13).

## Verdict: REVISE -- 0 critical / 0 major / 1 minor / 3 notes

Every load-bearing mechanism claim re-derives. (1) The w22-named
bound (retfq #GP at member+0x264 under gdtr=0x1da6010) is exactly
the gdt64 pseudo-descriptor double-apply: the observed gdtr forces
rva(gdt64)=0xdd3000 uniquely (0x1da6010 = 0x10 + 2*0xed3000), page
3539 sat past the old 2560-page snap cover, and the post-fix log
carries the pristine single-apply `gdtr=0xed3010/0x2f` in boot-2's
`w7 state` census byte-identical to boot-1's. (2) The new bound
(`reboot=t` -> BOOT_TRIPLE -> idt_invalidate + int3 at
0xffffffff812d0590) is real: the before log shows the 4,096-exit
same-rip bound under `idt=0x0+0x0` and ZERO `w17r` lines; the fix's
`w19_gate_state(vec)==Ok` gate on the LMA fast reflect is verbatim
in source; the after log carries the whole chain `dlvry v=0xd ->
triple -> reset req triple @exits=20611 -> commit n=1 -> ram
wiped=61488p -> member restored=3540p`. (3) Boot-2 reaches real
userspace: a second `Linux version 7.1.13` banner at :125376, live
w18 syscall frames incl. a parked `nr=169` sys_reboot with the
`fee1dead`/`28121969` magics (384 hits, never completed), and the
honestly-named `w15 post-userspace bound: 8192 kernel exits, last
user rip=0x49d890` with the `No irq handler for 0.48` storm
re-raising in boot-2. (4) `w19_gate_state` classifies limit +
reachability + present correctly for all vectors and modes (16B
LMA / 8B PE / 4B IVT); gate TYPE and DPL are deliberately
unconstrained -- harmless under the armed exception bitmap (a
wrongly-Ok'd gate re-faults in-guest and the cascade re-runs).

The one charged defect is m: the lane's own "residual anomaly"
(pushed-rip cell 0x102066 vs lea 0x100266) is a byte-decode
phantom. The committed census bytes decode to 0x100266 -- the
lea's own result verbatim -- and the pushed frame is exactly
correct. There is no stale qword; the honest anomaly (and its
"the model did not write" provenance) is fabricated by misreading
the `print_hex` `%x` encoding as `%02x`-padded. Three n-class
notes cover narration precision and census hygiene; none touches
a mechanism claim.

## Claim-by-claim re-derivation

### C-1 The gdt64 double-apply is arithmetic-forced -- SOUND

The mechanism, independently re-derived from
`arch/x86/boot/compressed/head_64.S` (linux-7.1.13, in-flight
buildroot tree at `output/build/linux-7.1.13/` +
`linux-headers-7.1.13/`):

- startup_32's own lgdt (head_64.S:106-108): `leal
  rva(gdt)(%ebp),%eax; movl %eax,2(%eax); lgdt (%eax)` -- writes
  `0xed3010` ABSOLUTE into gdt's own bytes at member rva
  0xdd3012. Idempotent under replay (movl, not addq) -- not the
  bound.
- startup_64's gdt64 reload (head_64.S:358-360): `leaq
  gdt64(%rip),%rax; addq %rax,2(%rax); lgdt (%rax)` -- the
  ADDQ ACCUMULATES into the pseudo-descriptor's stored base field
  at member rva 0xdd3002. The authored value is `.quad gdt -
  gdt64` = 0x10 (gdt lands 0x10 after gdt64: 2B limit + 8B qword
  + .balign 8 padding, head_64.S:490-505; limit `gdt_end-gdt-1`
  = 0x2f = 5 descriptor quads + the 8B head, matches the observed
  `/0x2f` verbatim).
- The relocated-copy lgdt (head_64.S:432-435) uses `rva(...)(%rbx)`
  + a plain `movq` -- writes the decompressed image's own copy,
  absolute, idempotent -- not the bound.
- `lretq` at member+0x264 with `.Lon_kernel_cs` at +0x266:
  `pushq $__KERNEL_CS; leaq .Lon_kernel_cs(%rip),%rax; pushq %rax;
  lretq` (head_64.S:363-366). The w22-bound census bytes
  `ripb@0x100264=0x48 0xcb 0x49 0x89 f7 0xe8 ...` decode verbatim
  as REX.W lretq + `mov r15,rsi` + `call rel32` -- the exact
  post-lretq prologue.

The arithmetic FORCES the rva: with stored_base = 0x10 + rax each
pass (leaq is %rip-relative to the member-resident image at
KERNEL_GPA 0x100000), observed gdtr 0x1da6010 = 0x10 + rax1 + rax2.
Same code, same member, no KASLR on the decompressor image ->
rax1 = rax2 = rax, giving rax = (0x1da6010 - 0x10)/2 = 0xed3000,
so rva(gdt64) = 0xed3000 - 0x100000 = 0xdd3000 EXACTLY as the doc
claims -- the claim is not merely plausible, it is the unique
solution consistent with the observed gdtr. (Any single-apply
explanation would need rax = 0x1da6000, outside the member's
[0x100000,0xed4000) GPA span -- impossible; gdt64 is a member
byte.)

Cover arithmetic: member = 3540 pages ending at rva 0xdd4000;
gdt64's rva 0xdd3000 lands in member page floor(0xdd3000/4096)
= page 3539. The old cover was W19SB_SNAP_FRAMES=5 -> 5*512
= 2560 pages -> the gdt64 page sat past the cover and boot-1's
addq mutation survived the restore. `W19SB_SNAP_FRAMES: u64 = 8`
is at linux_leg.rs:144 with the honest comment naming exactly
this; the parse refuses `page_count > 4096 - first_slot`
(consumer.rs:115-117) so 8 frames = 4096 pages always covers.
Post-fix evidence: `w19sb member snap=3540p` (no TRUNC marker)
and `w19sb member restored=3540p` (:12488/:122538) ->
boot-2 `gdtr=0xed3010/0x2f` (:122592) byte-identical to boot-1's
(:12566). VERIFIED, verbatim.

### C-2 The BOOT_TRIPLE door and the Inject loop -- SOUND

Upstream code verified: `native_machine_emergency_restart`'s
`for(;;)` switch -- `case BOOT_TRIPLE: idt_invalidate();
__asm__ __volatile__("int3"); reboot_type = BOOT_KBD;`
(reboot.c:659-664; `BOOT_TRIPLE='t'`, `BOOT_KBD='k'`,
include/linux/reboot.h:28-36). The wedge census's own instruction
dump decodes to exactly this arm: `insn=0xcc 0xb8 0x6b 0x00 0x00
0x00 0xe9 0x71 0xff 0xff 0xff ...` = `int3; mov eax, 0x6b('k');
jmp -0x8f` = the int3, then `reboot_type = BOOT_KBD`, then the
loop-back jmp of the `for(;;)` switch -- byte-level confirmation
that rip=0xffffffff812d0590 is the int3 immediately following the
`call idt_invalidate`, as the doc claims. (`print_hex` emits `0x%x`
unpadded per byte -- `main.rs:186`; the decode above tokenizes the
literal `0xcc0xb80x6b0x00x00x0...` accordingly.)

Before-log verbatim: `reboot: Restarting system` (:121022), then
same-rip `reason=0x0 qual=0x0` exits at rip=0xffffffff812d0590
(4,097 exit lines; the bound machinery's own census is `4096
exits` -- fired on crossing), bound `w9 tight-loop bound: 4096
exits ... class=6` (:142965), halt census `idt=0x0+0x0`,
`rflags=0x10046 if=0`, `efer=0xd01`, `cs_ar=0xa09b` (LMA + 64-bit
CS), kernel-stack `stk+0x210=0xfffffffffee1dead` (the reboot
syscall's magic still live), `w9 idt vectors_present=0`, and ZERO
`w17r` lines in the whole 142,994-line log (grep -c = 0). The door
provably never fired pre-fix.

The fix (linux_leg.rs:1567-1603 vs `305b65309`): inside
`w19_deliver_verdict`'s `if efer & 0x400 != 0` arm, the push-probe
+ `Inject(vec)` tail is wrapped in `if w19_gate_state(gmap, cr0,
cr3, cr4, efer, idt_base, idt_limit, u64::from(vec)) ==
W19Gate::Ok`; a dead gate falls through to the shared cascade.
The w22 push-probe block (w22_push_rsp -> w22_push_dead ->
w22_push_dead_code -> Triple) is preserved verbatim inside the
gate. Diff verified: +50/-16, linux_leg.rs only -- zero
kernel/src/shared/init/tools bytes (the merge's diffstat is
`.gitignore +5, TRACK-U +1, doc +121, sidecar +127, logs x3,
lib.rs +21, pin +232, linux_leg.rs +50/-16` -- no unstated
scope).

Cascade vs silicon (linux_leg.rs:1604-1678), traced for the int3
site under `idt=0x0+0x0`: reported vec reaches the arm already
escalated (census `dlvry v=0xd` = #GP, see F-2); vec!=8 ->
vec_gate(13)=BeyondLimit (off=0xd0 > limit 0) -> fault_vec=13 ->
gate13=BeyondLimit -> gate8=BeyondLimit -> `W19Dlvry::Triple` ->
`w17r reset req triple` -> SYS_VM_RESET -> commit. That is the
silicon chain (delivery faults -> generated fault's delivery
faults -> #DF's delivery faults -> triple), and the bitmap arm
correctly bounds what VM-entry cannot express. For vec=3 the same
chain yields Triple; for vec=8 the `vec==8` arm yields Triple.
VERIFIED.

`w19_gate_state` (linux_leg.rs:1411-1466) classifies: gate_size
16B under LMA, 4B IVT under PE=0, 8B otherwise; `off + gate_size -
1 > idt_limit` -> BeyondLimit; `eff` = full idt_base under LMA
else base&0xFFFFFFFF (correct: in legacy mode only IDTR.base[31:0]
applies); `w19_walk3` (4-level LMA with 2MiB/1GiB leaves, PAE with
2MiB leaves, legacy 4MiB -- leaf masks and level>1 PS check all
correct); walk Miss -> Unmapped, Hole -> Ok (inconclusive
deliberately kept deliverable), IVT 4-byte read; lo bit47 absent
-> NotPresent; else Ok. Gate TYPE and DPL are NOT checked -- see
F-4 for why that is a note, not a defect.

### C-3 Post-fix boot-2 reaches real userspace -- SOUND

Verbatim post-commit chain (after log): `w19 dlvry v=0xd ->
triple` :122528 -> `w17r reset req triple @exits=20611` :122529
-> `[VM] SYS_VM_RESET gen=1 total=2` -> `w17r reset commit n=1
@exits=20611 gen=1` :122532 -> `re-authored: flat-32 entry`
:122534 -> `w19sb ram wiped=61488p` :122536 -> `w22 page0
dirty=0b` :122537 (page0 already pristine) -> `w19sb member
restored=3540p` :122538 -> boot-2 flat-32 entry and `w7 state
cr0-pg` census at :122592 carrying `gdtr=0xed3010/0x2f` --
byte-identical to boot-1's :12566 -> second `Linux version
7.1.13` kernel banner :125376 -> decompressor/earlycon/boot
progression -> real userspace: `w18 new nr=169 ip=0x4837a0
di=0xfffffffffee1dead si=0x28121969 dx=0x1234567` :120567 --
sys_reboot(169) called with LINUX_REBOOT_MAGIC1/MAGIC2 verbatim --
plus live frames nr=16/44/56/59/61/217 and `w18 live nr=169
... hits=384` :163384 (parked, never retired: `nr=169 seen=1
done=0`) -> `w15 post-userspace bound: 8192 kernel exits, last
user rip=0x49d890` :163253 -> `No irq handler for 0.48` storm
:135315+ (24 total; also present pre-commit at :26251 in
boot-1 -- honestly named as boot-generic) -> teardown `w19sb
done: resets=1 stage=console exits=28431` :163412, `w17r done:
reqs=1 kbd=0 cf9=0 triple=1 commit=1` :163411. VERIFIED.

### C-4 The "residual anomaly" is a byte-decode phantom -- CHARGED

The lane names a residual anomaly: "the pushed-rip cell reads
0x102066 while the push site's lea yields 0x100266 -- a stale
stack qword the model did not write." The committed census
disagrees with the claimed value. `w19sb_probe` dumps the pushed
frame as one `print_hex` per byte, and `print_hex` (main.rs:186)
emits `0x%x` -- `0x` + UNPADDED hex (`0x0` for zero). The
committed line (attempt5 log :66489, identical in all 14
emissions) reads:

    w19sb stk@0x3a0eff0>0x3a0eff0=0x660x20x100x00x00x00x00x00x100x00...

Per-byte tokenization of `0x660x20x100x0...` is UNIQUE:
`0x66`, `0x2`, `0x10`, `0x0`, `0x0`, `0x0`, `0x0`, `0x0`, `0x10`,
`0x0`, ... -- the `0x2`/`0x10` boundary is forced (an `0x20` token
would read `0x200x10`, not `0x20x10`). The pushed qwords are
therefore:

    [rsp+0] = 66 02 10 00 00 00 00 00 LE = 0x100266
    [rsp+8] = 10 00 00 00 00 00 00 00 LE = 0x10

The pushed rip is 0x100266 -- the lea result VERBATIM (rax is
censused `rax=0x100266` and frozen lea->lretq), and the pushed cs
is 0x10 = __KERNEL_CS. The frame the guest pushed is EXACTLY
correct: retfq was about to transfer to `.Lon_kernel_cs` at
0x100266 under cs 0x10 when the cs-descriptor fetch hit the
double-applied GDT's all-zero slot at 0x1da6020 (`retcs@0x1da6020=
0x00x00...` -> #GP). No stale qword exists. The figure 0x102066
appears nowhere in any committed log -- it is a misdecode of
`0x2`+`0x10` as bytes `0x20`+`0x10`, propagated from the w22 doc's
`[0x102066, cs=0x1]` (which misread BOTH cells). The w23 doc
corrected the cs cell but kept the phantom rip value and then
built a provenance story ("stale stack qword the model did not
write") on top of it -- committed in the lane doc (:44), the
TRACK-U row, the sidecar, and the impl pin comment. Charged
F-W23SP-REV-1 (m). (This also means the w22 era's "divergent
pass" evidence is even cleaner than either doc says: the guest
pushed exactly the right frame.)

## Findings

### F-W23SP-REV-1 (m) -- the "residual anomaly" is a fabricated byte value

The doc asserts the pushed-rip cell reads 0x102066 and names it
"a stale stack qword the model did not write". The committed
census bytes decode uniquely to 0x100266 -- the lea result
verbatim; the pushed frame is exactly correct and no anomaly
exists. The phantom figure is committed in the lane doc (:8,
:44), the TRACK-U row, the sidecar, and the impl pin comments
-- an observation the artifact never recorded, with a provenance
claim ("the model did not write") on top. Evidence-fabrication
class; same charge class as F-W22SBB-REV-1/F-W22BP-REV-2. FIXED
state: the `0x102066` figure is gone from the impl surfaces and
the residual is either removed or renamed to what the bytes
actually carry (pushed rip = 0x100266 = the lea result; the frame
was correct).

### F-W23SP-REV-2 (n) -- "Inject(3) forever" mislabels the reflected vector

The doc/sidecar/row narration says the LMA arm "returned
Inject(3) forever". The vector the arm reflects is the REPORTED
vector, and the lane's own census prints `w19 dlvry v=0xd ->
triple`: the bitmap-caught event reaching the arm is the
escalated #GP (0xd), not the literal int3 vec 3 (the armed
exception bitmap bounces each generated delivery-fault back as
its own exit, so the steady-state reported vec is the faulting
stage's, here 0xd). The mechanism claim (dead IDT -> undeliverable
-> same-rip loop) is verbatim-true; the vector label contradicts
the lane's own needle. FIXED state: the narration names
Inject(vec)/the reported stage vec (0xd), not "Inject(3)".

### F-W23SP-REV-3 (n) -- `w19sb staged head= ltrsite=` can never carry bytes

`w19sb_probe(at_commit)` (linux_leg.rs:12199-12211) reads
KERNEL_GPA and KERNEL_GPA+0xf0 through `w19sb_gread`, which
refuses member page 0 by design (:12151-12158) -- under this
member layout both reads always return 0 bytes, so the line
prints two empty fields verbatim (`w19sb staged head= ltrsite=`
at :122535). A reader cannot distinguish "probe refused" from
"probe returned nothing". FIXED state: the line emits a refusal
marker or is skipped when the reads return 0.

### F-W23SP-REV-4 (n) -- W19Gate::Ok certifies reachability, not deliverability

`w19_gate_state` checks limit bound, page-table reachability, and
the present bit; it does NOT check gate TYPE validity or DPL --
a present type-invalid gate classifies Ok, gets Injected, and
re-faults inside the guest, converging through the armed bitmap
on the next exit. Harmless for this fix (the bitmap re-arms the
cascade either way) but `Ok` now reads as "deliverable" at two
callsites including the new LMA gate; the type/DPL deferral to
silicon should be documented at the callsite. FIXED state: the
deferral is named in the `w19_gate_state` comment block.

## Fabrication hunt -- clean, apart from F-1

- Both committed logs sha256-match their recorded digests
  (c28b1745... / 7f091dd4...); line counts 163,433 / 142,994
  re-derived with `wc -l`.
- Census arithmetic re-derived: member 3540p vs 8*512=4096 cover;
  gdtr identity 0x1da6010 = 0x10 + 2*0xed3000; rsp 0x3a0eff0 =
  rbx 0x2c37000 + 0xdd8000 - 16 (boot_stack_end rva consistent
  with .data<.bss layout); ripb bytes `48 cb 49 89 f7 e8`
  decode to the verbatim post-lretq prologue; `insn=0xcc 0xb8
  0x6b ...` decodes to `int3; mov eax,'k'` = the BOOT_TRIPLE arm.
- The 0x102066 "residual" is the lone fabrication (charged).
  Every other figure traces to committed bytes.
- No unstated scope: merge diffstat is exactly linux_leg.rs plus
  lane files.
- Feature-off equivalence: the fix is unconditional code; no
  feature-gated twin.
- Dup decls/rows: exactly one `pub mod r_w23_second_pass;`, one
  `| w23-second-pass |` TRACK-U row (at file END :1114), MODS/
  ROWS admits sorted (`r_rev_w22_*` < `r_rev_w23_second_pass` <
  `r_rev_w9_*`; `| w22-*` < `| w23-second-pass |` < `| w3-*`).
- No marker leaks; impl authored surfaces are US-ASCII clean.
- Impl pins 5/5 consistent with committed evidence.
- **Residual-failure classification**: paired `--lib` run --
  base `c4f32a103` 9061p/543f/19i vs this tip 9068p/547f/19i.
  Head-only reds are exactly this lane's four
  `defect_{m_w23sp_rev1,n_w23sp_rev2,n_w23sp_rev3,
  n_w23sp_rev4}` expected-red pins; comm -23 empty (zero base
  reds healed, zero sibling churn). Diff in
  `kernel/logs/rev-w23-second-pass/suite-failed-diff.txt`.

## Evidence

- `kernel/logs/rev-w23-second-pass/evidence-slices.log` --
  verbatim needle slices with line numbers + log sha256s.
- `kernel/logs/rev-w23-second-pass/suite-failed-diff.txt` --
  the paired FAILED-name diff.
- Review pin file:
  `kernel/tests/r01a-host/src/r_rev_w23_second_pass.rs`.
- Review sidecar:
  `kernel/logs/solo-integration/rev-w23-second-pass.cmd.txt`.

## Succession

Successor bound named honestly by the lane and verified here:
`w15 post-userspace bound: 8192 kernel exits, last user
rip=0x49d890` -- the virtio irq-0.48 re-raise storm parks the
guest's own `reboot -f` mid-syscall (nr=169 frame live 384
samplings, done=0). That is the next lane's bound, not this
lane's defect.

Deliverables of this review: this doc, `evidence-slices.log` in
`kernel/logs/rev-w23-second-pass/`, pin file
`kernel/tests/r01a-host/src/r_rev_w23_second_pass.rs`, the
`| w23-second-pass-rev |` TRACK-U END row, the sorted
`"r_rev_w23_second_pass"` MODS / `"| w23-second-pass-rev |"` ROWS
admits + END decl in `kernel/tests/r01a-host/src/lib.rs`, the
`.gitignore` negation `!kernel/logs/rev-w23-second-pass/**/*.log`,
and sidecar
`kernel/logs/solo-integration/rev-w23-second-pass.cmd.txt`.
ZERO production bytes, ZERO edits to impl pins -- read-only on
`vmm_smoke/`, `kernel/src`, `shared/`, `init/`, `tools/`.

## Corrective addendum (corr-w23-second-pass)

All four findings are addressed on `corr/w23-second-pass`
(branched off the `wave1/integration` tip carrying this
review's merge, `3e5e01b2b`). Finding text above is
unchanged; each row names where the correction landed.
Two corrections touch `vmm_smoke/src/linux_leg.rs` (REV-3's
print-marker fix and REV-4's documentation) -- zero
`kernel/src`/`shared`/`init`/`tools` production bytes; the
rest are doc/record-side on the impl lane's own surfaces
(impl doc, impl pin comments, impl sidecar, impl TRACK-U
row). No corrective carrier re-run is owed: every fix is
narration/record or census-print hygiene, and the committed
canonical logs stay the runtime evidence under the frozen
pins.

| id | status | closure |
| --- | --- | --- |
| F-W23SP-REV-1 | CLOSED | `0x102066` is gone from every impl surface: `docs/tracku/W23_SECOND_PASS.md` (the intro frame now reads `[0x100266, cs=0x10]` -> sel=0x10 -> GDT[2] at 0x1da6020), the impl TRACK-U row, `kernel/logs/solo-integration/w23-second-pass.cmd.txt`, and `kernel/tests/r01a-host/src/r_w23_second_pass.rs` comments. The residual is renamed to what the bytes carry: `print_hex`'s `0x%x` unpadded tokens `0x660x20x10...` decode uniquely to bytes `0x66 0x02 0x10`, so the pushed-rip cell IS the lea result 0x100266 and the pushed cs 0x10 is __KERNEL_CS -- the frame is exactly correct, no stale qword, and the "the model did not write" provenance is withdrawn. Re-derived live (the census dump is re-tokenized into bytes and the qword decode recomputed) in `corr_rev1_rip_cell_redecodes_to_lea_result`. |
| F-W23SP-REV-2 | CLOSED | `Inject(3)` is gone from the same four surfaces; the narration now names `Inject(vec)` on the REPORTED stage vec -- the armed exception bitmap bounces each generated delivery fault back as its own exit, so the vec reaching the arm is the escalated #GP 0xd, the lane's own `w19 dlvry v=0xd -> triple` needle. Re-derived in `corr_rev2_reflected_vec_is_reported`. |
| F-W23SP-REV-3 | CLOSED | `w19sb_probe`'s at_commit arm emits a refusal marker per field: a refused read prints `w19sb staged head=refused` / ` ltrsite=refused` instead of an empty field, so "probe refused" is distinguishable from "returned nothing" (`w19sb_gread` still refuses member page 0 by design -- under this member layout both GPAs always land in it). Re-derived in `corr_rev3_commit_probe_emits_marker`. |
| F-W23SP-REV-4 | CLOSED | the `w19_gate_state` comment block now names the deferral verbatim: `Ok` certifies reachability, not deliverability -- gate TYPE and DPL stay unchecked and defer to silicon (a present but type-invalid gate re-faults in-guest and converges through the armed bitmap on the next exit). The same deferral is documented at the callsites: the `// Scope:` block above the LMA gate consult and the comment above the `vec_gate` arm. Re-derived in `corr_rev4_gate_ok_defers_type`. |

Defect pins: `defect_m_w23sp_rev1_rip_cell_is_lea_result`,
`defect_n_w23sp_rev2_reflected_vec_is_reported`,
`defect_n_w23sp_rev3_commit_probe_emits_marker`, and
`defect_n_w23sp_rev4_gate_ok_defers_type` assert the
corrected states and flip green on this branch with zero
edits to this file's findings and zero edits to
`kernel/tests/r01a-host/src/r_rev_w23_second_pass.rs`.
