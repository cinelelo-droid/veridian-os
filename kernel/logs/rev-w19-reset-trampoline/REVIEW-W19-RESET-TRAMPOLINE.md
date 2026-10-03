# REVIEW: w19-reset-trampoline (hostile independent review)

Lane: `rev-w19-reset-trampoline` (branch `rev/w19-reset-trampoline`)
Subject: `feat/w19-reset-trampoline`, PR #254, merged at
`6d26ad891d3024897f34b84e08afa9bd8190abcb` (lane commit
`61aa64053692802713aa61eda8c3b5585450acb9` over base
`6298e86480f53d11ac509b3f430039984e17ff8f`)
Doc under review: `docs/tracku/W19_RESET_TRAMPOLINE.md`
Canonical log under review:
`kernel/logs/w19-reset-trampoline/carrier-release.host-smp1-m768.log`
(re-hashed sha256
`4051d3c783e060162eb073b1841b64b43bea43ea08605d5573d2667e36364e25`,
55,549 lines -- matches the sidecar's citation)
Scope: read-only on production files and lane files; every claim
re-derived independently from source, the committed artifacts, the
inject door in `kernel/src/arch/x86_64/vmxrun.rs`, and the Intel
SDM event-delivery/VM-entry rules. Reviewed at merge tip
`6d26ad891`.

Verdict: **REVISE** -- 0 critical / 1 major / 2 minor / 1 note.

The headline claim re-derives SOUND and is now better-supported
than the doc itself states: at the wedge, IDTR.base truncates to
0 under compat mode, so the "IDT" the delivery consults IS the
real-mode IVT -- every gate's synthetic present bit reads clear,
every escalation stage fails, and `w19 dlvry v=0xe -> triple` is
the correct composed verdict. The triple latch rides the w17r
door verbatim (`reqs=2 triple=2 commit=2`) and the
`W17R_MAX_RESETS=2` cap ends the re-bootstorm at the named
`w19 bound: triple past reset door`. Zero `kernel/src`/`shared`
bytes in the lane delta. The findings: the cascade's middle
stage -- the escalated `Inject(11|13|14)` -- is entry-invalid in
the exact mode the lane scopes to (the door cannot pair an error
code for a synthesized vector, SDM 26.2.1.3 requires bit 11 for
code-carrying vectors whenever PE=1, and the committed w16
evidence shows that failure aborts the whole run un-named); the
"#DF cannot be expressed via VM-entry intr-info" justification
is wrong as stated -- the encoding is architecturally prescribed
and the door produces it whenever `reported_exception` pairs
(8, code), which is precisely the reachable `Inject(8)` arm --
and the census's `ok` means only "the gate address translates",
not "the gate is present", while real-mode (PE=0) delivery is
mis-modeled end to end.

## Verified claims (independent re-derivation)

### C-1 The wedge is a delivery-fault loop, not a fetch gap -- SOUND

The committed census is verbatim at
`carrier-release.host-smp1-m768.log:55329-55331`:

    w19 wedge: rip=0x9a03b cr0=0x80050033 cr3=0x9c000
      cr4=0x1126f0 efer=0x0 cs=0x8@0x0+0xffffffff
    w19 wedge: rip-walk=np
    w19 wedge: idt=0xfffffe0000000000+0xfff eff=0x0
      gate8=0x40:ok chain=0x384a067,0x384b067,0x384c067,leaf
      gate14=0x70:ok chain=0x384a067,0x384b067,0x384c067,leaf

Re-derived field by field: `cr0=0x80050033` = PE|PG set with the
trampoline's state; `efer=0x0` = no LMA; `cr4=0x1126f0` bit 5
set = PAE paging; `cs=0x8@0x0+0xffffffff` = a flat 32-bit code
segment. rip-walk `np` is honest: under the guest's own PAE
tables the trampoline RIP does not translate (the fetch #PF that
opens the storm). `eff=0x0` is the decisive datum: IDTR.base
`0xfffffe0000000000` AND 0xFFFF_FFFF truncates to 0 -- the
legacy-mode delivery path forms gate addresses from base[31:0],
so every gate read lands in the real-mode IVT. The census's own
`ok` verdicts are translation verdicts only (see F-4): linear
0x40 and 0x70 translate via the guest's PAE chain
(PDPTE=0x384a067 -> PD=0x384b067 -> PT=0x384c067 -> leaf), but
the IVT bytes those reads return carry no present bits, which is
what `w19_gate_state` then proves. The escalated verdict
`w19 dlvry v=0xe -> triple` at :55332 is exactly the composed
result: gate14 not present -> fault_vec 11 -> gate11 not
present -> gate8 not present -> triple. The model is consistent
end to end.

### C-2 Cascade implementation matches the doc -- SOUND

`w19_walk3` (vmm_smoke/src/linux_leg.rs:1020) covers all four
paging shapes honestly: paging-off passthrough
(`cr0 & 0x8000_0000 == 0` -> `Hit(va & 0xFFFF_FFFF)`), LMA
four-level (`efer & 0x400 != 0`), PAE three-level
(`cr4 & 0x20 != 0` -> PDPT at `(cr3 & !0x1F) + ((va>>30)&3)*8`,
2MB PDEs via `pde & 0x80`), and legacy two-level with PSE
(`0xFFC0_0000` large-page mask). `w19_gate_state` (:1125) names
the delivery verdicts correctly for the modeled modes:
`off + gate_size - 1 > idt_limit` -> BeyondLimit (-> #GP 13),
walk Miss/read failure -> Unmapped (-> #PF 14), present bit
`lo & (1 << 47) == 0` -> NotPresent (-> #NP 11), and
`W19Walk::Hole` -> Ok (an unreadable table page proves nothing;
see F-4 for the residual). `w19_deliver_verdict` (:1193) is the
claimed cascade: sreg-read failure -> plain inject; LMA ->
plain inject (scope gate `efer & 0x400 != 0`, honest: the wedge
class this lane owns runs without LMA); vec's own gate Ok ->
plain inject; else fault_vec escalation; `vec == 8` after the
Ok arm -> Triple (a delivery-faulting #DF IS the hardware triple
fault); fault_vec gate Ok -> `Inject(fault_vec)`; gate8 Ok ->
BoundDf else Triple. The order is architecturally right.

### C-3 Triple latch and reset cap -- SOUND

The Triple arm (:8713-8756) rides the w17r door verbatim:
`w17r_reqs += 1`, `w17r_triple += 1`, `w17r_pending = true`,
`w17r reset req triple @exits=` print, `continue` -- the same
request the SHUTDOWN arm makes, so the door's own commit path
(defer on in-flight inject, then reset) applies unchanged.
`W17R_MAX_RESETS = 2` (:570) caps the loop; the third triple
prints `w19 bound: triple past reset door` and breaks -- the
honest end for a guest whose every delivery triples. The latch
correctly skips pending-inject deferral at request time and
defers at commit time.

### C-4 Carrier evidence verbatim -- SOUND

sha256
`4051d3c783e060162eb073b1841b64b43bea43ea08605d5573d2667e36364e25`,
55,549 lines. The evidence chain is verbatim: census -> `w19
dlvry v=0xe -> triple` -> `w17r reset req triple @exits=8979` ->
`commit n=1` -> `re-authored: flat-32 entry` -> second boot's
`w4 exception vector=0xd rip=0x1000fd` + `w19 dlvry v=0d ->
triple` x2 (the #GPs at startup_32+0xfd -- re-authored flat-32
entry at 0x100000 plus 0xfd) -> `w19 bound: triple past reset
door` -> `w4 run done: exits=8997 guest_bytes=3045` -> tail
`w17r done: reqs=2 kbd=0 cf9=0 triple=2 commit=2 defer=0
pending=0 script=0/90 drain=16`. Zero `w19 dlvry ... -> inj`
lines and zero `vm_instruction_error` lines in this log; the
pre-fix storm class (`reason=0x0 qual=0x70` repeats) is absent
post-fix -- ONE exception exit at rip=0x9a03b precedes the
census and latch. TRACK-U's own goal clause (reqs>=1 on the
triple door) is met.

### C-5 Zero production bytes -- SOUND

`git diff --name-only 6d26ad891^1 6d26ad891` is exactly:
`.gitignore`, `TRACK-U-NATIVE-USERLAND.md`,
`docs/tracku/W19_RESET_TRAMPOLINE.md`,
`kernel/logs/solo-integration/w19-reset-trampoline.cmd.txt`,
`kernel/logs/w19-reset-trampoline/carrier-release.host-smp1-m768.cmd.txt`,
`kernel/logs/w19-reset-trampoline/carrier-release.host-smp1-m768.log`,
`kernel/tests/r01a-host/src/lib.rs`,
`kernel/tests/r01a-host/src/r_w19_reset_trampoline.rs`,
`vmm_smoke/src/linux_leg.rs`. The mechanism tokens
(`w19_deliver_verdict`, `w19_gate_state`, `w19_walk3`,
`W19Dlvry`, `W19Gate`) appear under neither `kernel/src` nor
`shared` -- vmm_smoke scope as claimed. All impl pins green at
tip.

### C-6 Pinned sibling shapes preserved -- SOUND

`vm_inject_interrupt(vm_cptr, vec8)` at :8779 rides the
unescalated arm verbatim; `w16 inj v=0xe` / `w16 ref v=0xe`
prints at :8782/:8787 are on the same door. The door itself
(`kernel/src/arch/x86_64/vmxrun.rs:458-475`) is untouched: ty=3
for vectors < 32, `code` vector-matched via
`reported_exception`, bit 11 riding `code.is_some()`. The
exception bitmap `W9_DEADLY_EXCEPTION_BITMAP`
(`kernel/src/arch/x86_64/vmx.rs:1486-1497`) carries bit 8
(`0x100`) -- vec 8 reaches the arm.

### C-7 Named bounds honest -- SOUND

`w19 bound: triple past reset door` is a real terminal: it ends
the re-bootstorm at `exits=8997`, far under
`MAX_CONSUMER_EXITS = 4_000_000`. `w19 bound: gate8 ok, no DF
door` is a genuine mechanism gap for the vec!=8 cascade it
covers -- see F-2 for why its scope is narrower than the name
suggests but still honest. Parked items (stale-PDPTR kernel/src
question; kbd/cf9 doors latched unreached at `kbd=0 cf9=0`) are
named honestly in doc and tail.

## Findings

### F-W19RT-REV-1 (M) -- the escalated-inject stage is entry-invalid in the lane's own scope mode

`w19_deliver_verdict`'s middle stage returns
`W19Dlvry::Inject(fault_vec)` for fault_vec in {11, 13, 14} when
that vector's gate is deliverable. Every such inject is a
SYNTHESIZED vector: it is not the vector the last exit reported,
so the door cannot pair an error code --
`vmxrun.rs:429-434` consumes `reported_exception` only when its
vector equals the injected vector, and the leg's
`vm_inject_interrupt` API carries no code, so `code = None` and
bit 11 = 0. Per SDM Vol.3C 26.2.1.3, bit 11 must be 1 whenever
the vector is one of {8, 10-14, 17} AND (unrestricted-guest=0 OR
CR0.PE=1). The wedge scope this lane owns is compat/protected
mode -- PE=1 -- so every escalated inject is entry-invalid.

The failure shape is already committed evidence:
`kernel/logs/w16-pf-delivery/carrier-release.host-smp1-m768.pfprobe.log:12899-12906`
shows `w16 del vec=0xe ty=3` -> `vm_instruction_error=0x7` ->
`entry-fail ctl: ii=0x8000030e` (vec 14, type 3, bit 11 = 0) ->
`w4 vcpu_run FAILED rc=0xfffffffffffffffc` -> the run ends at
`exits=123`. The doc quotes `vm_instruction_error=0x7` for its
vec-8 claim but the cited artifact is exactly this defect class:
an unpaired code-carrying vector. The inject's `is_ok()` stays
green -- the door only checks staging occupancy -- so the arm
prints `w19 dlvry ... -> inj v=..`, sets `w15_inj_in_flight`,
and the NEXT `vcpu_run` aborts the entire leg at
`w4 vcpu_run FAILED` with no named bound. A guest that on
silicon merely lands in its #NP/#GP/#PF handler instead loses
the whole run.

The stage is dormant, not proven: the canonical run's three
verdicts are all `-> triple` (every gate dead), and zero `-> inj`
lines exist in the log, so no carrier evidence covers it. The
class is reachable in scope -- a stale kernel IDT whose base
still translates (a partially-mapped IDT: gate14 present, gate8
unmapped) produces exactly `Inject(14)` in protected mode. Only
in real mode (PE=0 under unrestricted guest, where bit 11 must
be 0) is the escalated inject valid -- the mode where F-3 makes
the gate model wrong anyway.

Correct state: pair an architecturally-valid error code for the
escalated vectors (a code-carrying door variant -- #NP and #GP
have deterministic code shapes, and #PF's code is derivable),
or bound the stage: when the cascade wants an escalated inject
under PE=1 and the door cannot pair a code, name the bound and
fall to BoundDf/Triple instead of a doomed inject that aborts
the run at the next entry.

### F-W19RT-REV-2 (m) -- "#DF cannot be expressed via VM-entry intr-info" is wrong as stated; the vec-8 reflect is reachable and expressible

The claim appears in `W19Dlvry::Triple`'s doc comment, the arm
comment at :8718-8720, and the BoundDf bound text
(`w19 bound: gate8 ok, no DF door`). It is wrong on two axes:

- Architecturally: SDM Vol.3C 24.8.3 prescribes the encoding --
  type = hardware exception, vector 8, bit 11 = 1, error code 0.
  For a PENDING #DF the SDM's guidance is exactly this lane's
  fallback: do not inject it via IDT vectoring, deliver the
  triple fault / enter shutdown. The cited
  `vm_instruction_error=0x7` evidence is a bit11=0 vec-14 inject
  (`ii=0x8000030e`), which proves unpaired code vectors are
  invalid -- not that vector 8 is unexpressible.
- Door-locally: `vm_inject_interrupt(vm_cptr, 8)` is entry-valid
  whenever `reported_exception` pairs (8, Some(code)) -- which is
  precisely a reflected #DF: the exit sets
  `reported_exception = Some((8, Some(0)))`
  (`kernel/src/vm.rs:2151`, error code from intr-info bit 11 at
  :2997-3004), the staged vector 8 matches, `code = Some(0)`,
  bit 11 = 1 -- the SDM encoding. `Inject(8)` is reachable
  today: gate_state(8) == Ok with vec == 8 exits the first match
  arm as `Inject(vec)` at :1224 -- before the `vec == 8 ->
  Triple` check that only sees a delivery-faulting #DF.

So the same door both proves the model's terminal state AND can
deliver a real in-guest #DF; which one a vec-8 reflect gets
depends on whether `reported_exception` still pairs (an
interleaved non-Exception exit clears it -- `vm.rs:641`) --
unpaired, the inject goes entry-invalid and aborts the run (the
F-1 failure class), not to a named bound. Meanwhile the impl
pin's `!leg.contains("vm_inject_interrupt(vm_cptr, 8)")`
proven-absent is cosmetic: the `inj_vec == vec8` arm at :8779
calls `vm_inject_interrupt(vm_cptr, vec8)` with vec8 = 8 --
the literal never appears, the #DF inject still happens. And
`w19 bound: gate8 ok, no DF door` can never name the case it
most directly describes -- vec 8 with a deliverable gate8 leaves
the cascade at the first match arm; BoundDf only covers the
vec!=8 double-fault cascade, where an unpaired #DF genuinely is
unsynthesizable through this door (there is no (8, code) report
to pair -- THAT mechanism gap is real).

Correct state: the claim narrows to "the door cannot SYNTHESIZE
a #DF for a vec!=8 cascade" -- pair availability is the real
constraint. Gate the `Inject(8)` arm on the pairing (or on
PE=1, where the paired encoding is valid) and bound the
unpaired case; fix the enum/arm comments and the impl pin's
proven-absent claim to say what is actually absent (a literal
`8` argument), not what is implied (no #DF ever injected).

### F-W19RT-REV-3 (m) -- real-mode (CR0.PE=0) delivery is mis-modeled end to end

`w19_gate_state` uses `gate_size = 8` for every non-LMA mode
(:1135) and tests `lo & (1 << 47)` for present -- the protected
mode descriptor shape. Real-mode event delivery uses 4-byte IVT
far pointers at `vec * 4` with no present bit and a limit in
4-byte units. A trapped real-mode exception (the post-reset boot
runs real mode before protected mode; any PE=0 guest fault
under the armed bitmap -- vector 8 included) therefore gets the
wrong gate address (`vec*8` reads IVT[2v]/[2v+1] as one gate), a
wrong limit comparison, and a meaningless present-bit verdict --
random verdicts in both directions (false escalations to
Triple, or false deliverable injects into garbage gates). The
inject side is inverted too: under unrestricted guest + PE=0 the
SDM requires bit 11 = 0, but a paired report forces it to 1 --
so even a correct verdict's inject can be entry-invalid in real
mode and abort the run (F-1 class again). The census confirms
the confusion is live: at the wedge the model reads IVT bytes
as 8-byte protected-mode gates -- right verdict here only
because every IVT byte pair's synthetic P bit happens to read
clear.

Correct state: `gate_size = 4` (IVT) when `cr0 & 1 == 0`, the
present-bit verdict dropped for real mode (Miss/Unmapped only),
and the inject side PE-aware; or name the PE=0 exclusion as a
bound in doc and code.

### F-W19RT-REV-4 (n) -- residual honesty gaps: census `ok` is not `present`, Hole->Ok can re-wedge, name drift

Three small items, one finding:

- The census's `gate8=0x40:ok` / `gate14=0x70:ok` labels mean
  only `W19Walk::Hit` -- the gate address TRANSLATES. The
  present-bit half of `w19_gate_state` is invisible, so the
  canonical block reads as if two "ok" gates produced `triple`
  (:55331-55332) -- it only reconciles once you know ok !=
  present. Print the gate verdict (`present`/`np`), not just
  the walk verdict.
- `W19Walk::Hole -> Ok` (:1148-1150) re-wedges the original
  storm class when the unreadable table page is real (delivery
  faults again, bitmap bounces, same-RIP re-exits until the
  exit cap -- the 4096 wedge shape, now un-named). The doc
  frames Hole->Ok as conservative without naming that residual.
- `kernel/tests/r01a-host/src/lib.rs:18564` names
  `w19_deliver_vector`; the function is `w19_deliver_verdict`.

## Deliverables

- This doc:
  `kernel/logs/rev-w19-reset-trampoline/REVIEW-W19-RESET-TRAMPOLINE.md`
- Pins:
  `kernel/tests/r01a-host/src/r_rev_w19_reset_trampoline.rs`
  (green re-derivations C-1..C-7 +
  `defect_m_w19rt_rev1`, `defect_m_w19rt_rev2`,
  `defect_m_w19rt_rev3`, `defect_n_w19rt_rev4` asserting the
  corrected states -- expected-red until a corr lane lands +
  `review_bookkeeping`)
- TRACK-U END row `| w19-reset-trampoline-rev |`; lib.rs x3
  admits (sorted MODS/ROWS inserts + END `pub mod` decl);
  `.gitignore` negation
  `!kernel/logs/rev-w19-reset-trampoline/**/*.log`; sidecar
  `kernel/logs/solo-integration/rev-w19-reset-trampoline.cmd.txt`

Expected-red classification: the four `defect_*_w19rt_rev*`
pins assert the corrected state and stay red until the
corrective lane lands -- lane-attributable by name. All other
red in the HEAD suite is sibling census-literal/TRACK-U
row-count drift -- integrator-owned, classified in the sidecar,
not chased. Paired base/HEAD attribution: `diff` of the sorted
FAILED-name lists (clean merge-tip tree vs this lane) is
exactly the four defect pins.

US-ASCII.

## Corrective addendum (corr-w19-reset-trampoline)

All four findings are addressed on `corr/w19-reset-trampoline`
(branched off the wave1/integration tip carrying this review's
merge). Finding text above is unchanged; each row names where
the correction landed.

| id | status | closure |
| --- | --- | --- |
| F-W19RT-REV-1 | CLOSED | `w19_deliver_verdict` takes the reported exception's error code (`err_code`, handed `_err_code` at the arm) and gates every emitted inject on `carry(v)` -- the door pairs a code only vector-matched, so a code-carrying vector is carryable iff `paired(v) == CR0.PE` (SDM 26.2.1.3). The escalated `Inject(fault_vec)` stage fires only under PE=0+UG; under PE=1 it bounds and the cascade falls to the gate-8 stage. The unpaired/forced-code cases now return `W19Dlvry::BoundDoor` -- `w19 bound: inject door cannot pair v=` + `w17r reset req bound @exits=` + `w19 bound: door past reset door` -- the bounded end instead of the doomed inject the w16 pfprobe abort recorded. |
| F-W19RT-REV-2 | CLOSED | the vec==8 arm now reads gate 8 itself ahead of the pinned Ok-early-return: `Ok + carry(8)` -> `Inject(8)` (paired #DF delivers per SDM 24.8.3 through the verbatim `vm_inject_interrupt(vm_cptr, vec8)`), `Ok` uncarryable -> `BoundDoor`, else `Triple`. The claim narrows to the real constraint -- a #DF *synthesized* by the cascade (vec!=8 report) carries no pairable code. Enum + arm comments corrected; the impl pin's proven-absent assert now says the literal arg is absent while the semantic inject is reachable. |
| F-W19RT-REV-3 | CLOSED | `w19_gate_state` models CR0.PE=0 as the IVT it is: `gate_size = 4u64` (4-byte far pointers at `vec * 4`), the limit bounding the 4-byte unit, four readable bytes as the verdict -- no present bit invented; the wedge census reads the same geometry. The inject side is PE-aware via `carry()` -- a paired code under PE=0+UG is entry-invalid and bounds. |
| F-W19RT-REV-4 | CLOSED | the wedge census prints the gate verdict the cascade consumes (`present`/`notpres`/`blim`/`unmap`) beside the translation verdict (`ok`/`np`/`hole`), and a Hole that maps to Ok prints `unproven` -- the re-wedge residual named at the source and in the impl doc. lib.rs's `w19_deliver_vector` drift is corrected to `w19_deliver_verdict`. |

Defect pins: `defect_m_w19rt_rev1_escalated_inject_unpaired_code`,
`defect_m_w19rt_rev2_df_door_claim_overbroad`,
`defect_m_w19rt_rev3_real_mode_ivt_unmodeled`, and
`defect_n_w19rt_rev4` assert the corrected state and flip green
on this branch with zero edits to
`r_rev_w19_reset_trampoline.rs`. The frozen verbatim needles
(the pinned match arms, the bound prints,
`vm_inject_interrupt(vm_cptr, vec8)`, the w16 literals, the
w17r latch lines) stay green. Two needles re-derive red by
honest signature change -- the rev green pin's call-site
literal `w19_deliver_verdict(&gmap, vcpu_cptr, vec8)` (now
carries `_err_code`) and `review_bookkeeping`'s frozen
vmm_smoke-scope predicate -- integrator-owned expected-red,
classified in the corr sidecar. Addendum edits are marked
`corr (w19-reset-trampoline):`.
