# REVIEW: w24-boot-gen3 -- hostile independent re-derivation

Lane `rev-w24-boot-gen3` (branch `rev/w24-boot-gen3`). Subject:
`w24-boot-gen3` merged on `wave1/integration` at `f5f18b371`
(impl merge-base `b297aeee9`). Doc `docs/tracku/W24_BOOT_GEN3.md`;
carriers under `kernel/logs/w24-boot-gen3/` -- canonical
`carrier-release.host-smp1-m768.log` (sha256
`52935f8dfff0fe95a3fa98218cf1186236bea1d22126c1d7fba636d4a720dff6`,
1,126,144 lines, `exits=204639`; matches the committed `.cmd.txt`
run header) and three bound logs
(`gen2-write-bound` 855,726 lines sha256 `681c18be...`,
`gen3-blk-read-bound` 1,126,788 lines sha256 `e73b4062...`,
`gen3-rx-bound` 1,128,442 lines sha256 `3e89e2fb...`); impl pin
`kernel/tests/r01a-host/src/r_w24_boot_gen3.rs`; impl delta
`vmm_smoke/src/linux_leg.rs` only (verified: the first-parent
merge diff touches production solely in that file).

Basis: independent re-derivation from the committed carrier
bytes, the merged `vmm_smoke` sources, and the merge's own
tree -- never the lane doc's own narration. Every logged line
quoted here was extracted from the committed log bytes.

## VERDICT: REVISE -- 0 critical / 0 major / 1 minor / 2 notes

Every substantive claim re-derives SOUND end to end, including
all three refutation targets (below). Gen-3 genuinely reaches
userspace on the same evidence class gen-2 earned -- plus a
stronger one gen-2 never got. The re-boot chain carries no
fabrication: three real door requests -> three real
`SYS_VM_RESET gen=N` -> three real `w17r reset commit n=N`, and
gen-3's own `reboot -f` composed a real FOURTH request that the
three-cap bound honestly refused. The per-generation census is
distinct (the latch set re-arms at every commit; the gen-2
devmem marker is present at `rampre g3` and wiped at
`rampost g3`).

The findings are bookkeeping/narration class: one pin bound
under-asserts the claim it names (F-1), one carrier is missing
its committed run header (F-2), and one evidence enumeration
reads as directly-observed when it is transitive (F-3). None of
them touch the FIXED verdict on the claim itself.

## Per-claim re-derivation

### (a) gen-3 reaches userspace -- VERIFIED, same evidence class as gen-2

- Four `Linux version 7.1.13` banners on com1 (lines 15516,
  318448, 591138, 858515) -- one per boot generation.
- Four `w15 userspace: rip=0x40216f` latch prints (@exit=5430,
  60827, 110868, 160011). The latch `w15_first_user_rip` is
  re-armed to `u64::MAX` inside the commit block
  (`linux_leg.rs:10331`), so the fourth print is gen-3's own
  first ring-3 exit -- model-side proof, inside gen-3's window
  (commit 3 = `@exits=154846` < `160011`). Gen-2's userspace
  claim in the predecessor lineage was transitively proven;
  gen-3 additionally carries this direct per-generation ring-3
  latch, so the evidence class is NOT weakened.
- Four `w21 conprobe done` on com1 (310283, 587449, 853163,
  1123157) -- the /init probe pass re-ran on every generation
  including gen-3 (the fourth sits inside gen-3's window).
- The staged gen-3 readback stream fully queued: `w24 m fed
  gen=3 @exits=165930` and `w24 s17 fed gen=3 @exits=168181`
  (the 90-byte `W17_SCRIPT` reboot driver), both after commit 3.
  The stream is FIFO-ahead of the guest's own reboot, so it was
  consumed before `reboot -f` executed.
- `reboot: Restarting system` printk x2 (854221, 1124635) --
  gen-2's and gen-3's own executions of `reboot -f`.

### (b) all three resets composed real door requests with commits -- VERIFIED

- Commit 1: `w21rst door p=0xcf9 rd @exit=55615` -> `wr v=0x2
  @55622` -> `wr v=0xe @55624` -> `w17r reset req cf9 v=14
  @55624` -> `SYS_VM_RESET gen=1` (315588) -> `w17r reset commit
  n=1 @exits=55625 gen=1`.
- Commit 2: `w21rst door p=0x64 rd @exit=105678` -> `wr v=0xfe
  @105680` -> `w17r reset req kbd v=254 @105680` ->
  `SYS_VM_RESET gen=2` (588295) -> `commit n=2 @exits=105681`.
- Commit 3: `w19 dlvry v=0xd -> triple` (855686) -> `w17r reset
  req triple @154846` -> `SYS_VM_RESET gen=3` (855689) ->
  `commit n=3 @exits=154846`.
- The refused fourth: gen-3's `reboot -f` composed `w19 dlvry
  v=0xd -> triple` (1126097) -> `w19 bound: triple past reset
  door` (1126098) -> `w4 run done: exits=204639` -> `w17r done:
  reqs=3 kbd=1 cf9=1 triple=1 commit=3 defer=2 refused=0 gen=3
  pending=0 script=90/90` -> `exiting; teardown via
  SYS_PROCESS_EXIT`. Three different door transports (cf9,
  kbd 0xfe, triple-fault) -- three honest requests, and the
  fourth honestly refused.

### (c) the per-generation census is distinct -- VERIFIED

- The `w24 m fed gen=N` latches print the LIVE `w17r_commit`
  (source: `print_u64(w17r_commit as u64)` at the latch site)
  and each sits after commit N's line: gen=0 @exits=1 (vacuous
  feed, documented), gen=1 @55554, gen=2 @114007, gen=3
  @165930. Latches re-arm `= false` in the commit block
  (linux_leg.rs:10199-10201) -- cannot be stale.
- `w24g3` ledger at commit 3: `rampre g3 gpa=0x0x50000 nz=4
  head=0x4d:0x32:0x47:0x57:...` -- gen-2's devmem marker
  `0x5747324d` verbatim in the ended generation's RAM -- ->
  `rampost g3 gpa=0x0x50000 nz=0` -- wiped. The authored spans
  keep parity (`0x100000 nz=1718`, `0x400000 nz=4084`, initrd
  `nz=997` both sides; initrd head bytes are ASCII `0707010...`
  cpio magic). `disksec s=8 nz=0` at all three commits.
- `vstate` reads: `g1`/`g2` `blk st=0x0xf feat=0x0x130000200`
  etc. (transports still negotiated -- gens 0/1 reset via raw
  door writes with no shutdown path), `g3` `st=0x0 feat=0x0` --
  gen-2's orderly `reboot -f` kernel shutdown cleared the
  virtio transports. Internally consistent and distinct per
  generation.
- The `w24g3` census helpers read real state:
  `w24g3_page_census` reads `W11_GVA_BASE + gpa` byte-for-byte;
  `disksec` reads `W11_DISK_VA + 8 * 512`; `vstate` reads
  `transport().device_status()`/`features_accepted()` -- no
  canned prints.

### (d) bound logs -- VERIFIED honest PARTIALs

- `gen2-write-bound` (855,726 lines): commits n=1/n=2 only,
  `w15 park bound:` terminal, `w14 done: ... rsec=32 wsec=0`
  (4 write chains attempted, zero sector writes serviced), and
  `w24g3 disksec g2 s=8 nz=0` AFTER the gen-2 dd stream fed --
  the write never reached the VMM-private backing. gen-3 never
  committed.
- `gen3-blk-read-bound` (1,126,788 lines): `commit=3 gen=3`,
  gen-3 ring-3 latch `@exit=160087`, `w24 park: ... s17=90`
  (the reboot driver fully fed but never executed) -- bound on
  the guest-side blk read path.
- `gen3-rx-bound` (1,128,442 lines): `commit=3 gen=3`, `w15
  park bound: 2048 polls without a deliverable vector if=1` --
  LAPIC-deadline delivery dead-ended.
- The two committed `.cmd.txt` run headers cross-verify their
  logs' sha256. The write-bound log has none (F-2).

## Refutation pass -- all three targets survive

1. **Could gen-3 markers be stale gen-2 state?** No. Every feed
   latch (`w24_m_fed`, `w24_door_fed`, `w24_s17_fed`) is cleared
   in the commit block; `w15_first_user_rip` re-arms to
   `u64::MAX`; every `gen=` field is the live `w17r_commit`.
   Positionally, all gen-3 evidence sits after commit 3's line
   (855690) -- `w24 m fed gen=3`, `s17 fed gen=3`, the fourth
   banner, the fourth conprobe, `w15 userspace @exit=160011`.
2. **Does the boot counter honestly increment?** Yes --
   `w17r_commit += 1` has exactly one site inside the commit
   branch (`linux_leg.rs:10040`); the commits print n=1/2/3 in
   ascending order each adjacent to `SYS_VM_RESET gen=N`; the
   final census is `commit=3 gen=3`.
3. **Is the gen-3 'userspace' claim the same evidence class as
   gen-2 (not weakened)?** Yes -- every gen-2-class marker
   (banner, init probe pass, consumed staged stream, executed
   reboot driver) is present for gen-3, PLUS the direct
   per-generation ring-3 latch `w15 userspace:` which is
   model-side and cannot be staged.

## Checked and waived (not findings)

- The door-gate clause `&& w24_script_off == w24_script.len()`
  is inert in gens 2/3 (the door script is empty there) -- but
  the doc only claims the term was ADDED and the predecessors
  preserved; the actual ordering is enforced positionally (the
  w24 arm precedes the door arm; every arm gates
  `wire_pending() == 0`, so one byte per service pass), and the
  doc separately names the correct FIFO order. Waived.
- `w24 door fed gen=2`/`gen=3` latch prints are vacuous (empty
  slices) and fire at commit+1 exits; the doc documents the
  vacuous feed. Waived.
- `w24g3` label `gN` is the incoming-generation index
  (`w17r_commit` post-increment), censusing the ENDED
  generation's residue -- consistent with the
  `SYS_VM_RESET gen=N` convention; the doc attributes
  `rampre g3` to gen-2's state correctly. Waived.
- The `SYS_VM_RESET gen=3 total=2` field (vs `total=1` at
  earlier commits) is a kernel-side queue print unrelated to
  the lane's claims. Waived.

## Findings census

**0 critical / 0 major / 1 minor / 2 notes.**

- **F-W24BG3-REV-1 (m)**: `carrier_gen3_completes_init` asserts
  `com1.matches("conprobe done").count() >= 3` while the lane
  doc and the pin's own docstring claim the init probe pass on
  EVERY generation (the carrier carries exactly 4). A carrier
  missing gen-3's own `conprobe done` still passes the pin --
  the bound under-pins the claim it names. FIXED: the pin
  asserts `>= 4` (or per-generation positional windows).
- **F-W24BG3-REV-2 (n)**: `carrier-release.gen2-write-bound.log`
  is the only one of four carriers with no committed `.cmd.txt`
  run header -- its sha256 `681c18be...` cannot be
  cross-verified the way the other three are. FIXED: commit
  `carrier-release.gen2-write-bound.cmd.txt` (or record the sha
  in the lane doc).
- **F-W24BG3-REV-3 (n)**: the lane doc + TRACK-U row enumerate
  `exec /bin/sh` among gen-3's observed userspace evidence, but
  no contiguous `exec`/`/bin/sh` line exists for gen-3 (the
  only literal `/bin/sh` line in the carrier is gen-0's `can't
  access` error). The shell's presence is transitively proven
  by the consumed staged stream + the executed `reboot -f` --
  the enumeration reads as if directly observed. FIXED: doc +
  row name the evidence class.

## Defect pins (expected-red until corr-w24-boot-gen3)

- `defect_m_w24bg3_rev1_conprobe_bound_underpins`
- `defect_n_w24bg3_rev2_write_bound_cmdtxt_missing`
- `defect_n_w24bg3_rev3_exec_sh_evidence_unscoped`

## Corrective addendum (corr-w24-boot-gen3)

All three findings are addressed on `corr/w24-boot-gen3`
(branched off the `wave1/integration` tip carrying this
review's merge, `807f23e23`). Finding text above is
unchanged; the table names where each correction landed.
Every finding is record/pin-strength class, so every closure
is a correction on the impl lane's own surfaces -- the impl
pin's assertion bound, the missing committed run header, and
the lane doc + TRACK-U row's evidence enumeration -- zero
`kernel/src`/`shared`/`init`/`libveridian`/`tools`/
`vmm_smoke` bytes, and the frozen review pin file carries
zero bytes in the lane delta. No corrective carrier re-run is
owed: every byte the findings cite is already on the four
committed carriers (`kernel/logs/w24-boot-gen3/`), which stay
the runtime evidence under the frozen pins, and each
correction's obligation is re-derived host-side by
`r_corr_w24_boot_gen3.rs` (the conprobe census + gen-3
positioning re-parsed off the canonical log, the write-bound
log's sha256 recomputed live against the committed record,
the gen-3 window's exec/sh absence and transitive proof
markers re-read, the corrected surfaces re-read).

| id | status | closure |
| --- | --- | --- |
| F-W24BG3-REV-1 | CLOSED | `kernel/tests/r01a-host/src/r_w24_boot_gen3.rs`'s `carrier_gen3_completes_init` now asserts `com1.matches("conprobe done").count() >= 4` -- the every-generation claim the docstring makes and the carrier carries (a carrier missing gen-3's own pass now fails the pin). Re-derived in `corr_rev1_conprobe_bound_covers_all_generations` (exactly 4 `conprobe done` on the com1 stream, the fourth inside gen-3's own window after `w17r reset commit n=3`; the `>= 3` bound verified gone). |
| F-W24BG3-REV-2 | CLOSED | `kernel/logs/w24-boot-gen3/carrier-release.gen2-write-bound.cmd.txt` is committed beside its log: `iter1_log_sha256=681c18becd234329b0bc837ff5e261a4c81ba75a1d3c0610aaa26a94abfde083` equals the live `sha256sum` of the committed artifact, the terminal-marker/exit fields agree with the log's own last line (`exiting; teardown via SYS_PROCESS_EXIT`), un-derivable fields are marked `unrecorded`, and the header attributes the reconstruction to this lane (the `w24g3-run1` run-root is stated as inferred from the sibling numbering -- attempt 1 of run2/run3/run4 -- not verified off the log bytes). Re-derived in `corr_rev2_write_bound_record_verifies_log`. |
| F-W24BG3-REV-3 | CLOSED | `docs/tracku/W24_BOOT_GEN3.md`'s canonical-run enumeration now reads `exec /bin/sh` "(transitively proven -- the staged readback stream was consumed in full and `reboot -f` executed; no contiguous `exec`/`/bin/sh` line exists in the com1 stream, the typed-echo drop convention)"; the TRACK-U row now reads "exec /bin/sh reached (transitively proven -- ...)". Re-derived in `corr_rev3_exec_sh_evidence_class_named` (zero `exec /bin/sh`/`/bin/sh:` inside gen-3's com1 window; the consumed-stream latches `w24 m fed gen=3`/`w24 s17 fed gen=3` and the second `reboot: Restarting system` printk verified inside the window). |

Defect pins: `defect_m_w24bg3_rev1_conprobe_bound_underpins`,
`defect_n_w24bg3_rev2_write_bound_cmdtxt_missing`, and
`defect_n_w24bg3_rev3_exec_sh_evidence_unscoped` assert the
corrected states and flip green on this branch with zero
edits to this file's findings and zero edits to
`kernel/tests/r01a-host/src/r_rev_w24_boot_gen3.rs`.
