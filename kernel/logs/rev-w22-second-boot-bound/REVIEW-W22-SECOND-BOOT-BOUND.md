# REVIEW: w22-second-boot-bound (hostile independent verification)

Lane `rev-w22-second-boot-bound`. Subject: `feat/w22-second-boot-bound`
(impl tip `b36072ba1`, landed on `wave1/integration` first-parent before
`5a0f1f77f`; reviewed at `origin/wave1/integration` `5a0f1f77f`).
Every load-bearing claim was re-derived from the committed carrier log
(143,082 lines, sha256
`86019bb1b228c882271d4a712fad67d2dd7a5aef4bce943ded2eddc8caff465f`) and
the source diff -- never from the impl lane's narration.

## Verdict

**REVISE -- 0c / 0M / 2m / 2n.**

The mechanism re-derives in full. All three claims are verbatim-true
against the committed artifacts: (1) the upstream bound is closed
model-side -- the pre-fix logs show the 4,096-exit same-rip bounce at
rip=0x9a039 with `w17r done: reqs=0 ... commit=0` (no door), and the
clean log shows the fix's escalation chain `wrmsr #GP -> dlvry v=0xd ->
triple -> reset req -> commit n=1` exactly as claimed; (2) the member
page-0 cptr hole is real code-side and its staged fix
(`DOMAIN_PAYLOAD_WINDOW_BASE=1`, carve-out removed, page-0 census) is
committed, verified by `ripb@0x100264=0x480xcb`, and honestly falsified
as the bound's cause by `w22 page0 dirty=0b` at the commit; (3) the
residual bound is genuinely guest-side second-pass divergence -- the
census freezes a mid-instruction `retfq` #GP on a guest-authored
`[0x102066, cs=0x1]` frame inside the rambo-wiped span, under a
guest-built all-zero runtime GDT and an empty IDT, and the register
arithmetic (rax=0x100266 but rbx=0x2c37000 -> lea rsp=0x36c4340 !=
observed rsp=0x3a0eff0) proves control flow itself diverged on the
second pass. Silicon-faithful: every reason-0 exit is a genuine
architectural fault at the faulting rip.

Charges are two minors on the lane's own fix/record surfaces and two
notes of evidence precision -- none falsifies a claim.

## Claim-by-claim re-derivation

### 1. UPSTREAM bound closed (VERIFIED, verbatim)

Pre-fix bounce (attempt1 log :122298+, attempt2 identical shape):
`w21 efer wrmsr #GP val=0x0 rip=0x9a039` then 4,097
`VM-exit reason=0x0 qual=0x1b7d98 rip=0x9a039 -> stop` exits, bound
census `w9 tight-loop bound: 4096 exits at rip=0x9a039 class=6` at
attempt1 :142779 / attempt2 :142823, halt census
`rip=0x9a039 rsp=0x1b7da8 rflags=0x10046`,
`cr0=0x80050033 cr3=0x9c000 cr4=0x1126f0 efer=0xd01 cs_ar=0xc09b`,
and `w17r done: reqs=0 kbd=0 cf9=0 triple=0 commit=0` -- no door, the
claimed bounce verbatim. qual=0x1b7d98 (the delivery's push fault
address, 16 B below rsp=0x1b7da8) is consistent with a dead exception
frame under the trampoline pgd cr3=0x9c000.

Post-fix chain (clean log :122374-122387):
`w21 efer wrmsr #GP val=0x0 rip=0x9a039` ->
`w19 dlvry v=0xd -> triple` ->
`w17r reset req triple @exits=20581` ->
`w17r reset commit n=1 @exits=20581 gen=1` ->
`w19sb staged` / `ram wiped=61488p` / `w22 page0 dirty=0b` /
`member restored=2560p`. The fix converts the bounce into the door.

Code (linux_leg.rs): `w22_push_dead` probes `rsp - i*8` for
`i in 1..=5` (rsp-0x28..rsp-8) through the guest's own translation via
`w19_walk3(gmap, cr0, cr3, cr4, efer, va, 1)`; `W19Walk::Miss` -> true.
Inside `w19_deliver_verdict`'s LMA branch (`efer & 0x400 != 0`), the
probe binds CPL0 via `VCPU_SREG_CS_AR` (`(ar >> 5) & 3 == 0`) --
ring-3 deliveries skip the probe and keep `W19Dlvry::Inject(vec)`,
so the gate DOES refuse ring-3 as claimed (ring-3 exceptions switch
to TSS.rsp0, the current rsp is not the push site). Pre-change, the
LMA branch injected unconditionally (diff shows the probe arm is new).
`Miss -> W19Dlvry::Triple` -> `w17r reset req triple` -> door ->
commit, as claimed.

### 2. Member page-0 cptr hole closed + falsified (VERIFIED)

The index-0 mechanism is documented in-tree (linux_leg.rs :5709-5714,
:5817-5818): a cap at index 0 of a radix-12 window cnode shares the
containing CNode's cptr (`cptr_has_remaining_bits` stops the walk at
level 1) and can never be re-resolved for `SYS_VSPACE_MAP_FRAME` --
the mint-time map is mandatory, which is exactly why the loader's
index-0 staging left member page 0 unprobable/unrestorable/unwritable.

Fix committed (b36072ba1):
- `libveridian/src/payload.rs`: `pub const DOMAIN_PAYLOAD_WINDOW_BASE: u64 = 1;`
- `init/src/loader.rs`: member staging starts `slot`/`first` at
  `DOMAIN_PAYLOAD_WINDOW_BASE`; bound `total_pages > 4096 - BASE`
  refuses the overflow.
- `vmm_smoke/src/boot/consumer.rs`: `PAYLOAD_WINDOW_DATA_BASE = 1`
  mirror; contiguity asserted `first_slot != end_slot`; initrd at
  `kernel_pages + PAYLOAD_WINDOW_DATA_BASE`; base-0 member parse refuses.
- `linux_leg.rs` :5866-5887: payload-window commit passes
  `kernel_member.first_slot` (1) as the window offset; `gmap.mem_base`
  preserves the member span so page-0 traffic routes to the parked
  hdr map.
- `w19sb_snap_restore` (:11674): copies `snap_pages * 4096` from
  KERNEL_GPA -- the `pages-1..` carve-out is really gone; page 0 IS in
  the snapshot span (snap_store copies from `W11_GVA_BASE + KERNEL_GPA`,
  which with base-1 staging is the real frame). `restored=2560p` in the
  log matches snap=2560p.
- `w22_page0_dirty` census prints at every commit (:11690); log
  :122386 `w22 page0 dirty=0b head=0xfc:0xfa:0x8d:...` -- page 0
  pristine at commit, verbatim.
- Probe now reads real bytes: :122476 `ripb@0x100264=0x480xcb...` --
  0x48 0xcb is the authored `retfq` (vs w21's empty print).

Falsification honest: `dirty=0b` at the single clean commit (:122386);
attempt5-polluted carries two concatenated boots and two `dirty=0b`
prints -- "both cycles" loosely sourced but the substance holds: every
observed commit shows page 0 pristine.

Sibling re-aims carry `Re-aim (w22-second-boot-bound)` markers:
r_w4_bzimage_consumer (TRACK-U rows literal 714, bound needle
`4096-libveridian::payload::DOMAIN_PAYLOAD_WINDOW_BASE`, first_slot
pins), r_rev_w4_bzimage_consumer (re-aim marker + base-1 assert),
r_w13_guest_oom (member `first_slot` PAYLOAD_WINDOW_DATA_BASE, staging
put(...), bound DOMAIN_PAYLOAD_WINDOW_BASE needle).

### 3. Residual bound honestly named guest-side (VERIFIED)

Post-commit census (clean log):
- First bound exit :122474 `VM-exit reason=0x0 qual=0x0 rip=0x100264`.
- Probe :122476 `ripb@0x100264=0x480xcb` (real retfq, verified);
  :122486 `gdt@0x1da6010=0x00x0...` all-zero 48-byte GDT;
  :122487 `stk@0x3a0eff0=0x660x20x100x0...` -> guest frame
  [rip=0x102066, cs=0x1];
  :122488 `regs rax=0x100266 rbx=0x2c37000 rcx=0xc0000080 rdx=0x0
  rfl=0x10002`;
  `seg cr0=0x80050033 cr3=0x3a2a000 cr4=0x2020 efer=0x500
  gdtr=0x1da6010/0x2f idtr=0x0/0x0 cs=0x10 ar=0xa09b`.
- Loop: 4,097 same-rip `reason=0x0 qual=0x0` exits to :143059, zero
  `door fields applied` inside the region; bound
  `w9 tight-loop bound: 4096 exits at rip=0x100264 class=6` :143061;
  halt `rip=0x100264 rsp=0x3a0eff0 rflags=0x10002 if=0`,
  `cr0=0x80050033 cr3=0x3a2a000 cr4=0x2020 efer=0x500 idt=0x0+0x0
  cs_ar=0xa09b ss_ar=0x1c000`. Log ends mid `w9 g[7]` dump.

Mechanism, independently: sel=0x1 -> GDT[0] = null descriptor ->
#GP mid-instruction at the faulting retfq; empty guest IDT
(idtr=0x0/0x0) means delivery reflects right back into the loop --
rip never advances, every exit is a genuine architectural fault.
Silicon-faithful: a real CPU resuming this vcpu sees the identical
exits whether or not the model reflects.

Guest-authored frame provenance: `zero_runs` covers
(kernel_end=0xed4000, initrd_gpa=0xfe00000) -- rsp=0x3a0eff0 (~58 MiB)
sits inside the rambo-wiped span (`ram wiped=61488p`); the frame bytes
were written by boot-2's own execution, not residue. gdtr=0x1da6010 is
neither the authored-pd single-apply 0xadd070 nor double-apply
0x15b20d0 -- a later guest lgdt built the all-zero runtime GDT.

Divergence arithmetic verified: rax=0x100266 says the +0x25c lea ran;
rbx=0x2c37000 -> `lea rsp` = 0x36c4340 != observed rsp=0x3a0eff0; the
disassembled range +0x245..+0x264 writes neither rbx nor rsp. Control
flow diverged on pass two -- honest guest-side naming.

TRUNC residue honestly named: `w19sb member snap=2560p TRUNC` :12484
(member's 15,510p span > 2,560p budget); the snapshot covers
0x100000..0xb00000 and the bound's frame lives above it -- the w23
hook the row names (rsi/rbp + zero-page-field probe + full-member
cover) is a sane scope.

### 4. Housekeeping + merge hygiene (VERIFIED)

- lib.rs: MODS `"r_w22_second_boot_bound"` sorted (:12246), ROWS
  `"| w22-second-boot-bound |"` sorted (:13083), END decl with lane
  comment block after `r_ext_vmcs_state`.
- .gitignore `!kernel/logs/w22-second-boot-bound/**/*.log` x1.
- TRACK-U `| w22-second-boot-bound |` row x1, END-appended; rows
  713->714 at lane tip (re-aim text matches).
- Zero leaked conflict markers, zero dup decls/rows/negations at tip
  (the `>>>>>>>`-class hits in TRACK-U are audit rows quoting marker
  class names in prose, backtick-quoted).
- Suite: 7/7 `r_w22_second_boot_bound` pins green at tip;
  abi-freeze PASS (frozen surface identical to committed manifest).
- Authored surfaces US-ASCII (the em-dash chars in the impl's
  TRACK-U row sit inside a copied provenance cell -- inherited
  verbatim, not authored this lane; authored narrative is ASCII).

## Findings (charged)

- **F-W22SBB-REV-1 (m)** -- committed carrier `.cmd.txt` does not
  describe the committed log (same defect class as F-W21AR-REV-1):
  `iter1_log_sha256=63cd77ab261b...` but the committed `.log` sha256s
  `86019bb1b228...` live; `timestamp_start == timestamp_end ==
  2026-10-03T12:37:43` (zero-duration record for a 143k-line run);
  `command=` names `--run-root /tmp/w22-run2` while the impl sidecar
  names `/tmp/w22-run`; `iter1_terminal_marker=observed` +
  `exit_status=0` though the log ends mid `w9 g[7]` with no
  `w17r done` line. The invocation record does not verify the
  artifact it sits beside.
- **F-W22SBB-REV-2 (m)** -- `w22_push_dead` binds the push site to
  the current rsp only; the gate is incomplete on three co-points:
  (a) IST'd gates: the LMA branch runs before the vec==8 stage, so a
  reflected #DF takes the probe -- Linux gates double-fault on IST,
  pushing on the TSS's IST stack, not the current rsp; dead current
  rsp + live IST stack -> wrongly `Triple` (previously `Inject`, the
  correct action). The gate's IST field is never decoded. (b)
  `.unwrap_or(true)` on the CS_AR read arms the probe on a failed
  state read -- fail-open toward escalation; status-quo-safe polarity
  is skip-the-probe (`Inject`, pre-fix behavior). (c) the 5-qword
  window (rsp-0x28..rsp-8) covers a non-code vector's frame exactly
  but misses the error-code slot at rsp-0x30 for code-carrying
  vectors -- including the #GP class it was built for (unexercised:
  the dead page covered the probed span).
- **F-W22SBB-REV-3 (n)** -- "4,106 same-rip exits" is a string-count,
  not an exit-count: `grep -c 'rip=0x100264 -> stop'` = 4,097 real
  exits; the bound machinery itself censused `4096 exits`. The 4,106
  figure counts every line naming the rip (4,097 exits + probes +
  bound + halt lines). Committed in the impl doc, the TRACK-U row,
  and the commit message.
- **F-W22SBB-REV-4 (n)** -- TRACK-U row self-contradiction: title
  cell `w22-second-boot-bound: x7` vs tail "doc + bookkeeping; 6
  tests"; `r_w22_second_boot_bound.rs` carries 7 `#[test]` fns, all
  green -- the row's own census disagrees with itself.

## What re-derives SOUND (not charged)

- CPL0-only gate: `(ar >> 5) & 3 == 0` really does refuse ring-3 --
  dpl=3 -> cpl0=false -> skip probe -> Inject. Claim verbatim-true.
- `pages-1..` carve-out: really removed; `snap_pages * 4096` copy from
  KERNEL_GPA covers page 0 via the real flat alias.
- DOMAIN_PAYLOAD_WINDOW_BASE=1 and every mirror site verified above.
- ripb reads real guest bytes (0x480xcb) -- the hole is closed, the
  probe works, the falsification is honest.
- Merge: zero marker leaks, zero dup decls, singleton
  rows/negations; re-aim markers present on all three sibling pin
  files.

## defect_* pins (expected-red until corr)

`r_rev_w22_second_boot_bound.rs`:
- `defect_m_w22sbb_rev1_carrier_record_pairs_log` -- asserts
  `iter1_log_sha256=` records the committed log's live sha256.
- `defect_m_w22sbb_rev2_push_dead_binds_push_site` -- asserts the LMA
  branch discriminates the delivery's push site (vec-8 excluded or
  IST decoded), the window covers the code frame (6 qwords / 0x30),
  and a failed CS_AR read does not arm the probe.
- `defect_n_w22sbb_rev3_exit_census_is_exits` -- asserts the "4,106"
  figure is gone from the impl doc and the lane's TRACK-U row.
- `defect_n_w22sbb_rev4_row_census_matches_pins` -- asserts the row
  stops asserting "6 tests" while 7 exist.

## Verdict basis

Mechanism: SOUND in all three claims. Ledger: two charged minors
(provenance record; probe scope) + two notes (evidence precision) --
corrections owed, hence REVISE.

## Corrective addendum (corr-w22-second-boot-bound)

All four findings are addressed on `corr/w22-second-boot-bound`
(branched off the wave1/integration tip carrying this
review's merge, 9de1617fd). Finding text above is
unchanged; each row names where the correction landed.
corr (w22-second-boot-bound): one mechanism fix bounded to
`vmm_smoke/src/linux_leg.rs` (REV-2) -- zero
`kernel/src`/`shared`/`init`/`tools` production bytes --
plus record/narration corrections on the carrier
`.cmd.txt`, the impl doc, and the impl TRACK-U row. No
corrective carrier re-run is owed: REV-1/3/4 are
record/narration defects and REV-2's fix is bounded to the
carrier-side probe; the committed canonical log
(`kernel/logs/w22-second-boot-bound/carrier-release.host-smp1-m768.log`,
sha256 `86019bb1...`) stays byte-identical.

| id | status | closure |
| --- | --- | --- |
| F-W22SBB-REV-1 | CLOSED | the committed `.cmd.txt` now verifies the committed artifact: `iter1_log_sha256` re-derived live off the committed `.log` equals it (`86019bb1b228c882271d4a712fad67d2dd7a5aef4bce943ded2eddc8caff465f`); `command=` names `/tmp/w22-run` (the run-root the sidecar's CARRIER stanza records); `iter1_terminal_marker=absent` (the log ends mid `w9 g[7]` -- no `w17r done`, no teardown marker); un-derivable fields (timestamps, load_avg, OVMF VARS suffix, marker_misses, exit_status) are marked `unrecorded` and the record is attributed `CORRECTED by corr-w22-second-boot-bound`. Re-derived in `corr_rev1`. |
| F-W22SBB-REV-2 | CLOSED | `w22_push_dead` binds the resolved push site: new `w22_push_rsp` decodes the gate's IST field (`(lo >> 32) & 0x7`), returns the current rsp for `ist == 0`, and otherwise walks `VCPU_SREG_TR_BASE + 0x24 + (ist-1)*8` through the in-tree sreg+walk machinery (present-check `lo & (1<<47)`, idt_limit/TR_LIMIT bounds; `None` keeps the reflect). The CS_AR read is fail-closed (`unwrap_or(false)` -- `unwrap_or(true)` is gone). The code_carry frame's sixth slot at `rsp-0x30` is probed by `w22_push_dead_code`, gated by `w19_code_carrying(vec)` -- non-code vectors keep exactly 5-qword coverage. Frozen call-site text and the `1..=5` loop preserved verbatim. Re-derived in `corr_rev2`. |
| F-W22SBB-REV-3 | CLOSED | the string-count figure is gone from the impl doc and the impl TRACK-U row; both carry the real 4,097 exits (`rip=0x100264 -> stop` recounted on the committed log; 4,106 was every line naming the rip; the bound machinery censused 4096). The rev row's `4,106` defect quote and attempt logs' `(x4096)` figure stay (frozen/uncharged text); the old commit message is immutable ledger. Re-derived in `corr_rev3`. |
| F-W22SBB-REV-4 | CLOSED | the impl row's tail reads `7 tests`, matching the 7 `#[test]` fns the impl pin file carries -- recomputed, not quoted. Re-derived in `corr_rev4`. |

Defect pins: `defect_m_w22sbb_rev1_carrier_record_pairs_log`,
`defect_m_w22sbb_rev2_push_dead_binds_push_site`,
`defect_n_w22sbb_rev3_exit_census_is_exits`, and
`defect_n_w22sbb_rev4_row_census_matches_pins` assert the
corrected states and flip green on this branch with zero
edits to this file's findings and zero edits to
`kernel/tests/r01a-host/src/r_rev_w22_second_boot_bound.rs`.
