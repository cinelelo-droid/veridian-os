# REVIEW: W17-CLEAN-REBOOT -- hostile independent review

Lane reviewed: `feat/w17-clean-reboot` (PR #237) -- the guest
reset path mapped and armed end-to-end on the linux-carrier leg:
the 8042 pulse write at port 0x64 (`v >= 0xF0 && v & 1 == 0`,
`reboot -f` writes 0xFE there before falling to CF9), the PCI
reset-control write at 0xCF9 (an LPC port, NOT a CF8 byte lane,
with a shadowed read-back), and the triple-fault SHUTDOWN exit.
Each latches `w17r_pending`; a top-of-loop commit defers while
`w15_inj_in_flight`, drops the latch at
`w17r_commit >= W17R_MAX_RESETS(2)`, else restages the five
authored guest-phys slots (bzImage/initrd spans ride e820
RESERVED entries at indices 2,3), reconstructs the legacy models
(uart/pit/pic/hpet/ioapic/lapic/cf8/host), clears the segment
shadows + BAR3/notify trackers + bound-detector streaks, resets
`w17r_script_off`, and re-authors the flat-32 entry via
`author_vcpu_entry`. In-leg fix: the contract probe's
`vm_inject_interrupt(vm_cptr, 0x40)` commits an ext-int that
parks `staged_inject` across the whole IF=0 early boot; with the
w16-pf-delivery bitmap the universal copy_bootdata #PF needs a
reflect every boot and starves on the occupied slot (a
guaranteed livelock at ~exit 21) -- the accepted arm is skipped
when the payload info page parses with `member_count >= 2`.
Honest bound: `W17R_STARVE_BOUND=512` refused reflects at one
unchanged rip closes the run with census; the tail reads
`w17r done: reqs=0` -- no reset request ever reached a door.
Reviewed at the merge commit `5087c9bb0` (lane commit
`e23461e68` over lane base `32c9bcca8`; the merge window also
carries `w17-inject-starvation` `794f28019` via `712de5d9f`,
whose demote-admission lands *between* the lane base and the
merge tip). Read-only on production + lane files; this lane adds
review files only.

## Verdict: REVISE -- 0c / 0M / 2m / 1n

The headline claims re-derive SOUND: the canonical carrier log
`kernel/logs/w17-clean-reboot/carrier-release.host-smp1-m768.log`
verifies sha256
`df5d6becf414c2b4fabda2b69f7955d213972225b22bc93fb2dc2b3757afa8cd`
(39,719 lines), the wedge mechanism is proven by the lane's own
bisect log (reserve disabled -> the accepted probe still wedges
identically), the doors/commit/restage machinery is verbatim in
merged `linux_leg.rs`, the payload gate confines the skip to
exactly the leg's own run condition, the scope diff is clean
(zero `kernel/src` + `shared` bytes), and every armed bound is
named honestly. Three findings stand: two (m) -- the defer gate
is a one-entry delay dressed as a drain, and the TRACK-U row's
verbatim citations were authored against a stale log -- and one
(n) -- the probe gate is dead protection at merged truth.

## Verified claims (independent re-derivation)

### C-1 reset doors + pending latch + top-of-loop commit -- SOUND (mechanism verbatim; see F-1 for the defer's real bound)

`vmm_smoke/src/linux_leg.rs` carries every claimed arm:

- Port consts `W17R_KBD_PORT: u16 = 0x64` (:576),
  `W17R_CF9_PORT: u16 = 0xCF9` (:577). Write arms: port 0x64
  latches on `v >= 0xF0 && v & 1 == 0` (:5929-5943), port 0xCF9
  latches on nonzero and shadows the byte (:5953-5966). Both sit
  AHEAD of the `(PCI_CONFIG_ADDR_PORT..PCI_CONFIG_DATA_PORT + 4)`
  config-window arm (:5977) -- materially required, since
  0xCF9 is inside 0xCF8..0xD00 and would otherwise be eaten by
  the CF8 lane decomposition. Read arms: 0xCF9 returns the
  shadow (:6256-6261), 0x64 returns 0x04 (system flag set, IBF
  clear -- `kb_wait`'s poll exits on the first read, :6262-6275),
  again ahead of the window arm (:6276).
- `VCPU_RUN_EXIT_SHUTDOWN` arms the same latch under
  `w17r_commit < W17R_MAX_RESETS` (:7338-7357). SHUTDOWN is
  emitted ONLY from `VM_VMX_EXIT_REASON_TRIPLE_FAULT`
  (kernel/src/vm.rs:2858) and `VM_SVM_EXIT_SHUTDOWN` (:2571) --
  the "triple-fault door" claim is exact, not approximate.
- The commit block (:4715-4875): `w17r_pending` -> defer on
  `w15_inj_in_flight` -> drop past the cap -> else commit:
  prints `w17r reset commit n=`, restages the five authored
  slots (zpage/cmdline/gdt/acpi/lapic-stub) through the
  `W11_GVA_BASE` window when live else `w17_restage_frame`'s
  STAGE_VADDR remap (:4780-4797), reconstructs the legacy
  models (:4806-4820), clears `w17r_cf9_shadow`, efer,
  fs/gs bases, segment shadows, BAR3/notify trackers, the
  starve state, `w17r_script_off = 0`, then
  `author_vcpu_entry(vcpu_cptr)` (:4869) rewrites the flat-32
  entry -- RIP=KERNEL_GPA, RSI=ZPAGE_GPA, RFLAGS=2, RSP=0x8FE0,
  CR0=1, IDTR limit=0 (:2095-2169).
- `w17r_reserve_payload` (:2055) writes e820 RESERVED entries
  at indices 2,3 over the bzImage/initrd spans; it runs inside
  BOTH zpage builds -- the boot-1 authored fill (:3929) and the
  commit-time rebuild (:4745) -- so the first boot's own
  allocator cannot recycle the initrd/bzImage pages a second
  boot must re-read. `zeropage::build` emits exactly 2 entries;
  the reserve appends 2 and rewrites the count to 4 -- shape
  verified against `zeropage.rs`.
- `W17_SCRIPT` (90 bytes: `echo w17-reboot` / `reboot -f` /
  `echo w17-rb-miss` / `echo b > /proc/sysrq-trigger` /
  `echo w17-srq-miss`) feeds through `uart_rx.queue_staged`
  (:5298) gated behind `w15_script_off == W15_SCRIPT.len()` +
  `rdai_armed` + ioapic pin2 unmasked (:5289-5297) -- the "behind
  the w15 drain" claim is verbatim.

### C-2 the probe wedge -- mechanism proven, gate precisely confined -- SOUND at lane base (see F-3 for merged truth)

- The wedge chain is real: `bisect-noreserve.log` carries
  `[vmm_smoke] vm_inject_interrupt accepted vector=0x40` :12147
  (the accepted contract-probe arm -- with the e820 reserve
  DISABLED, so the reserve is not the wedge) followed by the
  `interrupt inject slot occupied` refusal storm starting
  :12495 against `w4 exception vector=0xe
  rip=0xffffffff834e374f` with `qual=0xffff888000007000`
  (physmap+0x7000 -- the copy_bootdata universal fault) and
  `w16 ref v=0xe` on every reflect. `w15 efer sce armed
  exits=22` :12468 pins the wedge window to ~exit 21-22 -- the
  doc's "~exit 21" claim re-derives.
- The gate is exactly scoped: `w17r_payload_armed()`
  (:8179-8184) parses `con::PAYLOAD_INFO_VADDR` and returns
  `member_count >= 2` -- the IDENTICAL condition the leg's own
  `run()` requires before it will execute (:3629). The skip
  therefore fires iff the linux leg would run; every other
  payload profile keeps the arm.
- The refused arm runs unconditionally after the gate:
  `vm_inject_interrupt(vcpu_cptr, 0x40)` (wrong-typed cptr --
  the F-22-9 refused-lifecycle coverage) follows the skip
  branch verbatim at main.rs :836-843, and the pin's
  skip<refused ordering assert holds on merged code.
- Honesty check: the gate does not hide a regression. The
  bisect isolates the probe (reserve-off still wedges), the
  skip is named in the lane doc + merge message + census, and
  the real queue-side defect was fixed where it lives -- in
  `kernel/src` by `w17-inject-starvation` (demote-admission),
  not papered in the leg.

### C-3 canonical log -- sha256, boot depth, starve class, bound close -- SOUND

- sha256 `df5d6becf414c2b4fabda2b69f7955d213972225b22bc93fb2dc2b3757afa8cd`,
  39,719 lines -- both re-derived.
- `probe skipped (w4 payload armed)` :12147; five accepted
  `w16 inj v=0xe` reflects :12487/:12978/:12987/:22551/:22559;
  earlycon live :21904, bootconsole :22497, `[guest]` kernel
  timestamps run to `[    8.070727]` -- real init (~8s claim
  re-derives; the `No irq handler for 0.48` tick lines end
  :28854).
- The starve storm is verbatim the claimed class: `w16 del
  vec=0xec` deliveries stop at :30714 (rip
  0xffffffff822b56cf, the hlt region); the `w10 inject` ledger
  is bounded at 16 prints (last :30339), so later 0xec commits
  are silent; the occupant parked while IF=0 (MSR 0x6e0
  TSC-deadline rearms at rip 0xffffffff813d17a0 interleave the
  fault loop). From :33477 every write-#PF reflect at
  rip=0xffffffff822ac270 (qual=0x4dc45d, err=0x2 -- write to a
  not-present page) is refused `interrupt inject slot
  occupied` -> `w16 ref v=0xe`; `w17r starve bound: 512 refused
  injects rip=0xffffffff822ac270 vec=14` :39694; `w4 run done:
  exits=5090 guest_bytes=1338 unsupported_msrs=0` :39696;
  `w17r done: reqs=0 kbd=0 cf9=0 triple=0 commit=0 defer=0
  pending=0 script=0/90` :39717; teardown :39719. Zero `w17r
  reset req` lines -- the doors never fired.
- `Vm::inject_pending_demotable` / `inject_demotable`
  (kernel/src/vm.rs :1440-1496, door pre-pass
  cap/space.rs :11382-11416) are ancestors of the merge tip
  `5087c9bb0` but NOT of the lane base `32c9bcca8` -- the lane
  branched ~15:04Z before the starvation fix merged ~16:01Z,
  so the 512-refusal starve is honest evidence for its own
  (unfixed) base, while the queue fix is live at merged truth.

### C-4 scope honesty -- SOUND

`git diff --name-only 58183d6ad..5087c9bb0` (merge window minus
lane): the lane diff `58183d6ad..e23461e68` touches only
`vmm_smoke/src/linux_leg.rs` (+662/-~90), `vmm_smoke/src/
main.rs`, `vmm_smoke/src/boot/pcihost.rs` (`PciCf8::reset`
zeroes the raw latch -- a reset-path helper), the new pin file,
lib.rs admits, TRACK-U row, lane doc, sidecar, logs, and a
`.gitignore` negation. Zero `kernel/src` and zero `shared/`
bytes. The `queue_staged(` re-aim in `r_rev_w14_console_echo.rs`
(<=5 -> <=7, tagged `Re-aim (merge w17-clean-reboot)`) is
honest: merged `linux_leg.rs` carries exactly 7
`queue_staged(` sites -- 5 pre-existing (:699, :718, :732,
:5266, :5281) plus the lane's 2 new W17_SCRIPT feed arms (the
parked-leg feed :748 and the serviced-exit feed :5298).

### C-5 pin hygiene -- SOUND

7 pins in `r_w17_clean_reboot.rs` assert what they claim at
merge tip (verified against the merged file, not the lane
head): door arms + consts + status-read 0x04 + ahead-of-CF8
ordering, commit machinery + defer-before-commit ordering,
probe-skip gate + skip<refused ordering, starve bound consts,
canonical-log needles incl. ordering + reqs=0 honesty +
first-PF-not-refused, docs anchors, bookkeeping.

## Findings

### F-W17CR-REV-1 (m): the defer is a one-entry gate, not the claimed drain -- a kernel-side parked vector survives the commit into the re-authored boot

The commit block's contract comment (:4706-4714) reads: "commit
a latched reset request once the inject door is free -- a
committed-but-undelivered vector belongs to the vCPU state the
commit replaces, so the door drains on a counted exit first."
The lane pin file's own comment repeats it (:118-120: "the
armed vector belongs to the vCPU state the commit replaces").
Both clauses are wrong on the merged mechanism:

- `w15_inj_in_flight` is a LEG-LOCAL flag. It sets behind each
  committed `vm_inject_interrupt` (six sites) and clears at
  :4995 unconditionally on EVERY counted exit whose RIP read
  succeeds -- it is not, and cannot be, a read of kernel-side
  inject-slot occupancy. The kernel state that matters --
  `vcpu.staged_inject`, `staged_inject_tail`,
  `irq_injection.pending_vector` -- lives in the door's side of
  `kernel/src/vm.rs`; the leg has no accessor for it (the
  door's own `InjectOccupied` refusal is the only occupancy
  read the leg can observe).
- Therefore the defer arm's real semantics are "wait one
  counted exit after a same-pass commit", not "drain the door".
  A committed vector PARKED kernel-side (an ext-int committed
  under an `sti` shadow -- the w16-nohz-broadcast
  interrupt-window arm exists precisely because such commits
  park -- or a tail element re-filling the head under the
  merged demote machinery) is still parked after one counted
  exit whenever deliverability failed at that entry (IF=0 --
  exactly the reboot path's state, where Linux runs the reset
  chain with interrupts disabled).
- Nothing in the commit path clears the parked state:
  `author_vcpu_entry` writes regs/sregs only (:2095-2169); the
  commit's model reconstruction touches leg-side models, not
  door latches; no `staged_inject`/`pending_vector` write
  exists in the block. The "belongs to the vCPU state the
  commit replaces" clause is false -- the parked vector is DOOR
  state, and it survives the re-author into the fresh boot:
  it re-parks across the decompressor's IF=0 stretch, then
  delivers into the new boot's early-IDT window (or forces a
  triple-fault that burns the commit budget) -- stale door
  state crossing the reset boundary the lane defines.
- The defer also cannot see a multi-entry park: a vector that
  parked exits ago is invisible at every top-of-loop, since the
  flag cleared on the first counted exit after its commit.

Latent on this base (`reqs=0` -- no door ever fired, so the
commit never ran); bounded by `W17R_MAX_RESETS` + the past-cap
SHUTDOWN close. Charged (m): the stated invariant is the
mechanism's only safety claim and it does not hold as written;
the corr path is real mechanism work (a door-occupancy probe
commit, or a door-exposed occupancy flag) or an honest
rescope of the claim. Correct state: the commit runs only
behind a real occupancy confirmation -- e.g. a probe
`vm_inject_interrupt` whose refusal proves the slot busy -- or
the block comment/pin text names that a kernel-side parked
vector survives the commit.

### F-W17CR-REV-2 (m): the TRACK-U row's verbatim citations were authored against a stale log

The `| w17-clean-reboot |` row (TRACK-U :1037) quotes four
canonical-log figures that do not re-derive against the
committed artifact:

- "`probe skipped (w4 payload armed)` :12146" -- the print
  sits at :12147 in the committed log.
- "four accepted `w16 inj v=0xe` reflects" -- the log carries
  exactly FIVE (:12487, :12978, :12987, :22551, :22559); the
  lane's own sidecar lists all five.
- "`w17r starve bound: 512 refused injects` :39722" -- the
  bound prints at :39694; :39722 is past the 39,719-line EOF.
- "`w4 run done: exits=5095`" -- the committed line reads
  `exits=5090`.

The lane's sidecar carries every correct value (:12147, five
offsets, :39694, exits=5090) -- the row was authored against a
pre-final run and never re-derived at merge. Same class as the
miscount the w16 review charged (m). Correct state: the row's
figures read the committed log's values.

### F-W17CR-REV-3 (n): the probe-skip gate is dead protection at merged truth

The wedge the gate routes around no longer exists on the merged
tree: `w17-inject-starvation`'s demote-admission (`794f28019`,
merged via `712de5d9f` -- an ancestor of `5087c9bb0`, NOT of
lane base `32c9bcca8`) admits an exception-class commit past a
parked ext-int: `inject_pending_demotable` (vm.rs :1440) and
`inject_demotable` (vm.rs :1479) pass `vector < 32` against a
`>= 32` staged head/pending latch, demoting the ext-int to the
tail and never dropping it (pending-preserve verified by that
lane's SOUND review). A committed 0x40 probe therefore no
longer starves the copy_bootdata #PF reflect -- the wedge's
precondition is closed kernel-side. The gate now permanently
drops the contract-probe's ACCEPTED-arm coverage on precisely
the profile whose inject traffic is densest, and its comment
still claims "a guaranteed livelock at ~exit 21 on every run"
-- stale under merged truth. Honest for the lane's build base
(the fix had not merged when the lane branched); redundant
insurance now. Correct state: restore the accepted arm on
linux-carrier, or re-scope the gate's comment to name the
demote machinery that makes it defensive rather than
load-bearing. Integrator's call -- cheap to keep, cheap to
revert.

## Bounds named (recorded, not charged)

- The reset path is armed but unexercised: `reqs=0` means the
  662 diff-lines of door/commit/restage machinery carry zero
  behavioral evidence on this base -- every claim rests on
  source needles + model semantics. The lane doc names this
  honestly ("documented, not faked"; "the doors sit armed
  behind a bound the guest cannot pass on this base"), so per
  the named-bound rule this is recorded, not a finding -- but
  the integrator should price it: the first exercised run may
  still surface defects the static evidence cannot.
- `defer=0` in the census is consistent: the defer arm only
  fires when a same-service-pass commit precedes a door latch
  -- on the IF=0 reset path no such commit can run, so the
  defer would count zero even had the doors fired.
- The starve bound's rip-tracker resets on any changed rip --
  a multi-rip refusal storm would evade the bound; on this log
  the storm is single-rip so the bound is honest for the class
  it names.

## Verbatim evidence

`kernel/logs/rev-w17-clean-reboot/` carries verbatim slices:
`evidence-wedge-bisect.log` (the accepted 0x40 probe -> the
occupied-refusal storm onset in `bisect-noreserve.log`),
`evidence-starve-bound.log` (the canonical log's first refused
reflect through the bound close + census tails), and
`evidence-defer-vs-drain.log` (the defer block + the flag's
unconditional clear site + `author_vcpu_entry`'s reg/sreg-only
write set, all verbatim from merged `linux_leg.rs`).

## Lanes' rules observed

Review files only: this doc + the evidence slices above +
`kernel/tests/r01a-host/src/r_rev_w17_clean_reboot.rs`
(expected-red `defect_*` pins asserting the corrected state for
REV-1/REV-2/REV-3, plus green re-derivation pins for the claims
that held) + `pub mod` admit at lib.rs END + sorted MODS/ROWS
inserts + TRACK-U `| w17-clean-reboot-rev |` END row + sidecar
`kernel/logs/solo-integration/rev-w17-clean-reboot.cmd.txt` +
`.gitignore` negation for this directory's `*.log`. Zero
production/lane bytes.

## Corrective addendum (corr-w17-clean-reboot)

All three findings are addressed on `corr/w17-clean-reboot`
(branched off this review's merge). Finding text above is
unchanged; each row names where the correction landed.

| id | status | closure |
| --- | --- | --- |
| F-W17CR-REV-1 | CLOSED | the commit arm now runs a bounded drain before the restage: `author_vcpu_entry` writes regs/sregs only, so kernel-side inject parks (`staged_inject` / `staged_inject_tail` / `pending_vector`) are drained into the pre-reset boot they belong to -- IF=1 is seeded in the about-to-be-discarded image and at most `W17R_DRAIN_EXITS` (8) `vcpu_run` entries each consume one head slot. Best-effort by construction: the ABI exposes no inject clear and no occupancy read whose probe is not itself a destructive commit, so a park that outlives the bound crosses the re-author, and `w17r_drain` counts drive entries rather than claiming occupancy gone. The defer arm is rescoped to what it is -- a leg-local ordering gate on `w15_inj_in_flight` -- and the block comment says so. |
| F-W17CR-REV-2 | CLOSED | the `| w17-clean-reboot |` TRACK-U row now reads the committed log's figures: probe skip :12147, five accepted `w16 inj v=0xe` reflects, starve bound :39694, `exits=5090`. |
| F-W17CR-REV-3 | CLOSED | the gate was pure loss: `inject_demotable` / `inject_pending_demotable` (merged, pinned green by `demote_fix_live_at_merge_tip`) admit the #PF reflect over a parked 0x40, so the wedge's precondition is dead while the gate permanently dropped the probe's accepted-arm coverage on the densest inject profile. The gate and the `w17r_payload_armed` helper are removed; `vm_inject_interrupt(vm_cptr, 0x40)` runs unconditionally on every profile, verified wedge-free on the carrier re-run (the corr sidecar records it). |

Defect pins: `defect_m_w17cr_rev1_defer_is_one_exit_not_drain`,
`defect_m_w17cr_rev2_tracker_row_stale_figures`, and
`defect_n_w17cr_rev3_probe_gate_dead_protection` assert the
corrected state and flip green on this branch with zero edits
to `r_rev_w17_clean_reboot.rs`. The green
`mechanism_verbatim_at_merge_tip` pin goes expected-red by
design -- it asserts the dropped gate's tokens verbatim in
`main.rs`; that drift is integrator-owned and classified in
the corr sidecar.
