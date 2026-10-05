# REVIEW: w25-sched (hostile independent review)

Lane `rev-w25-sched`, branched off
`origin/wave1/integration` at review-cut `d674daac2` --
the impl merge itself (parents `968072e91` integration
(the w25-ipv6 merge) / `3e867891d` lane). No integrator
heal landed between the merge and this review, so every
anchor below is verified against the merged tree as
committed.

Subject surfaces re-derived, never trusted:

- `tools/linux-guest/src/w25-sched-init.c` -- the
  twenty-mark -nostdlib persona (741 lines).
- `tools/linux-guest/src/w25-sched-uart.h` -- the
  lane-local door (sched uapi layouts + nr defines +
  the disclosure block).
- `tools/linux-guest/pack-w25-sched-initramfs.sh` -- the
  standalone newc cpio packer.
- `kernel/tests/r01a-host/src/r_w25_sched.rs` -- the
  nine impl pins.
- `docs/tracku/W25_SCHED.md`, the TRACK-U
  `| w25-sched |` row, the lib.rs admits, and the census
  arms in `vmm_smoke/src/linux_leg.rs`.
- The carrier
  `kernel/logs/w25-sched/carrier-release.host-smp1-m768.log`
  (sha256
  `d7196b90342e1b408e931ca4d9f8be33a280a665013d4ca584ddee18793685f0`,
  102,313 lines == its `.cmd.txt` iter1_log_sha256,
  `iter1_terminal_marker=observed`, `marker_misses=0`,
  `exit_status=0`, zero `w25sd`/`w25sy`/`w25nz` fail
  marks, clean `[vmm_smoke] exiting; teardown via
  SYS_PROCESS_EXIT` tail).
- The `init/src/loader.rs` stage_span mega-line, the
  preserved pre-aim denial log, and the lib.rs arm rows.

## Verdict: REVISE -- 1 critical / 0 major / 0 minor / 1 note

The substantive claim is TRUE and pinned: the first POSIX
scheduling-syscall e2e in the guest -- twenty stage marks
plus the `w25sd done` census (all fields =1) over a
-nostdlib static /init riding the frozen shared raw-syscall
door. CAP_SYS_NICE is proven three independent ways by
kernel verdicts (FIFO setscheduler rc=0 with the
getscheduler re-read pol=1, the req=7/pri=7 setparam
read-back under the live flip, and the nice -5 setpriority
re-read as raw 25). The affinity legs are real bytes
(32-byte cpumask_size() copies, narrow-then-restore with
getaffinity re-reads), rr_get_interval's `sec=0 nsec=0`
is the kernel's honest answer verified against the 6.6.14
source (sub-jiffy 750 us base slice -> 0 jiffies), and the
-EINVAL bad-policy leg is verbatim. Emit-after-check is
structural (every counted mark inside its `_ok` branch,
19 `w25sd fail` + `w25sy fail yld` paths, the `fail`
token between prefix and stage so needle aliasing is
impossible); `w25sy yld` is causally inside the go/ack
pipe gate. The nr map is uapi-exact and both disclosures
(mark substitution, nr corrections) check out.

One finding is critical and integrator-owned: the merged
tip's stage_span band under-provisions the union ELF by
three slots -- both the ipv6 and sched prov entries claim
the same first-LOAD delta "117 -> 118", each honest on
its own tree, and neither re-measured the merge that
carries BOTH census sets. One finding is a note: the
MODS/ROWS admits sit at admission order while the lane's
own surfaces claim sorted inserts (n-AM35-1 class).

## Findings

### F-W25SD-REV-1 (C, integrator-owned) -- union stage_span under-provisioned on the merged tip

The committed band `base: 3888, limit: 4048` is 160
slots. This review rebuilt the FEATURED union ELF on the
merged tip `d674daac2` (`cargo build -p vmm_smoke
--target x86_64-unknown-none --release --features
w22-virtio-console` with the run-w3 agent.ld RUSTFLAGS,
the recorded carrier invocation):

    sha256 7bfd97320b36a57f7cc25faef96ea704bc1705bf5a2be96100a6e711dad35bb9
    LOAD0 0x400000 + 0x78000 -> 120 pages
    LOAD1 0x478000 + 0xe230  -> 15 pages
    LOAD2 0x487000 + 0xa9c8  -> 11 pages
    PT_LOAD total 146 + 16 stack + 1 DDENV = demand 163

The loader's own `elf_load_pages` arithmetic on the real
merged-tip ELF is 146 pages -- demand 163 > the band's
160 slots. The staging belt (`stage >=
spec.stage_span.limit`) refuses the 161st page: **the
merge tip denies vmm_smoke staging**. Any carrier run
rebuilding the union ELF on this tree hits the lane's own
denial shape verbatim: `staging demand 163 exceeds
declared span 3888..4048; denied`.

Root cause is verbatim in the prov chain: the w25-ipv6
entry claims "grew the union ELF's first PT_LOAD one page
(117 -> 118) ... 143 PT_LOAD pages (118+14+11) = demand
160" and the w25-sched entry claims the SAME delta
"(117 -> 118) ... 143 PT_LOAD pages (118+14+11) = demand
160" with "union supersession re-derived at the merge
onto 6eaa8cd49 -- identical numbers". But `git
merge-base --is-ancestor 9a623adb7 3e867891d` is rc=1:
the sched lane's measured tip never contained the ipv6
census code (the ipv6 merge `968072e91` landed on
integration AFTER the lane's last refresh merge). The
recorded "merged-tip" sha256 6199cf0d is a pre-ipv6
tree's ELF; the true d674daac2 ELF is 7bfd9732 at +3
pages over the claim. Both entries are honest as
lane-relative measures; the union supersession was never
actually re-derived at the real merge tip. This is the
F-W25FP-REV-1 / F-W25RL-REV-1 class verbatim (there:
under-provisioned by 4 / by 1; here: by 3).

FIXED state asserted by `defect_C_w25sd_rev1_stage_span_band`:
`limit: 4051` (3888..4051 = 163 slots, still inside the
fence headroom ..4096) and the sched prov entry records
the real union numbers (146 PT_LOAD, demand 163) with the
supersession caveat.

### F-W25SD-REV-2 (n) -- MODS/ROWS admits at admission order, not sorted position

`kernel/tests/r01a-host/src/lib.rs` MODS carries
`"r_w25_rtc_wallclock"`, `"r_w25_seccomp"`,
`"r_w25_sched"`, `"r_w25_signal_delivery"` -- sched sits
AFTER seccomp while ascii `sched < seccomp`. ROWS
carries the same inversion (`| w25-seccomp |` then
`| w25-sched |`). The TRACK-U row claims "sorted MODS
insert after `r_w25_rtc_wallclock`" and "sorted ROWS
insert after `| w25-rtc-wallclock-rev |`", the arm
comments claim "admitted sorted", and the sidecar's
post-merge refresh claims "MODS/ROWS sorted inserts still
adjacent-correct" -- all falsified by the committed byte
order. Same class as the documented n-AM35-1 inversion
(the merge-audit-tolerated sysv_sem/sysv_msq order);
zero functional impact, a bookkeeping-claim defect.
FIXED state asserted by
`defect_n_w25sd_rev2_mods_rows_sorted_admit`: the seats
re-sorted (`rtc_wallclock < sched < seccomp` in MODS;
`| w25-rtc-wallclock-rev | < | w25-sched | <
| w25-seccomp |` in ROWS).

## Checked and waived

- The `aff`/`anr`/`ars` masks are all cpu0-only: honest
  on a 1-vCPU guest (cpu0-only is the only real
  getaffinity answer); the syscall pairs + read-backs
  are real even though the mask value repeats.
- `rri sec=0 nsec=0` is the kernel's honest answer
  (6.6.14 fair-slice returns 0 jiffies); the mandate's
  "non-zero" expectation is calibrated -- the -9 pre-seed
  overwrite proves the copy-out. The doc's "CFS slice
  zero" gloss is loose but not false.
- `prm rc2=0`: the re-read getparam rc is 0 while pri=7
  is the read-back payload -- the mark encodes both
  honestly.
- `w25nz` uncounted noise-zone prefix (printk-mute /
  echo-off / mounts) is disclosed on every surface.
- Mark substitution w25sd/w25sy/w25nz: the brief's
  w25sc_/w25sx_ genuinely collide with sysv-shm child
  needles (`w25sc cat/chk/wr/cdt`) AND the seccomp lane's
  needles (`w25sc ini/all/bad` etc.) plus sysv-sem
  children (`w25sx zrm/zw0/udo/brm/drm`) -- substitution
  is sound.
- `w25sd kid pid=374` and `n=8` / `xst=7` are this
  carrier's real values; a re-run's pid/count may differ
  -- the pins quote the committed log, not the future.
- The ipv6 prov entry's own "117 -> 118" claim is honest
  on its tree; the under-provision is a union
  supersession miss, not a lane-fabricated number.
- The sched prov entry folded inside the ipv6 `/* */`
  comment block (the chain's END) -- prose-layer
  cosmetic, the bytes are where the contract lives.

## Defect-pin ledger

| Finding | Severity | Pin | Fixed state |
|---------|----------|-----|-------------|
| F-W25SD-REV-1 | C | `defect_C_w25sd_rev1_stage_span_band` | `limit: >= 4051` + prov names the real union demand 163 |
| F-W25SD-REV-2 | n | `defect_n_w25sd_rev2_mods_rows_sorted_admit` | MODS/ROWS admits at sorted seats |

## Evidence

- `kernel/logs/rev-w25-sched/evidence-slices.log` --
  verbatim carrier slices, ELF re-measure, ancestor
  proof, MODS/ROWS positions.
- `kernel/logs/rev-w25-sched/source-audit.log` -- the
  fifteen-point source audit.
- `kernel/logs/rev-w25-sched/suite-failed-diff.txt` --
  the paired-suite FAILED diff (base d674daac2 vs head).
- `kernel/logs/solo-integration/rev-w25-sched.cmd.txt` --
  this lane's sidecar.

## Post-review fusion note (append-only)

The base advanced two merges past the review tip
(d674daac2 -> 42e2c5aad): corr/w25-unshare (2733b891f)
and rev/w25-ipv6 (42e2c5aad). The ipv6 review's
F-W25V6-REV-1 is the identical under-provision finding
(demand 163 > band 160, independently derived), and the
integrator healed it on the base: `limit: 4051` with a
verbatim "146 PT_LOAD pages (120+15+11) = demand 163"
re-aim appended after this lane's stale sched clause
(prov entries are append-only). **F-W25SD-REV-1 is
therefore healed at merge** -- this lane's defect pin
asserts the FIXED state and reads GREEN at merged
truth. **F-W25SD-REV-2 stands unhealed** (MODS/ROWS
still admission order on the fused tip). Fused-tree
module re-check: 16 passed / 1 failed (defect_n red by
design).

## Corrective addendum (corr-w25-sched)

The two findings are addressed on `corr/w25-sched`
(branched off the `wave1/integration` tip carrying this
review's merge and the integrator's follow-on healing,
`e84a710c5`). Finding text above is unchanged; the rows
name where each correction landed.

| id | status | closure |
| --- | --- | --- |
| F-W25SD-REV-1 | CLOSED | Untouched, verified -- the integrator's rev-w25-ipv6 F-1 re-aim already on this lane's base carries `init/src/loader.rs` `limit: 4051` plus the verbatim union prov (`146 PT_LOAD pages (120+15+11) + 16 stack + DDENV = demand 163`), so the band 3888..4051 admits the real merged demand with `3888 + 163 <= 4051`. Re-derived in `corr_rev1_stage_span_band_covers_union_demand` (the live `limit:` literal re-extracted, the union demand recomputed from the prov chain's own numbers, the prov entries re-asserted). |
| F-W25SD-REV-2 | CLOSED | The two admit seats are re-sorted in `kernel/tests/r01a-host/src/lib.rs` -- MODS now `r_w25_rtc_wallclock` < `r_w25_sched` < `r_w25_seccomp` and ROWS now `| w25-rtc-wallclock-rev |` < `| w25-sched |` < `| w25-seccomp |`, each the literal next-entry seat the lane's sorted-insert claims name -- so every pre-existing "sorted" claim is true again instead of editing the claims (the narrowest fix: two seats moved, zero other-lane rows, record-class n-AM35-1 ordering; the bytes sorted `sched < seccomp` where the TRACK-U impl row, the arm comments, and `kernel/logs/solo-integration/w25-sched.cmd.txt` "MODS/ROWS sorted inserts still adjacent-correct" said they sat). Re-derived in `corr_rev2_mods_rows_sorted_admit` (the three-entry windows around the sched seats re-extracted off the committed bytes, all three claim surfaces re-read true). |

Defect pins: `defect_C_w25sd_rev1_stage_span_band` and
`defect_n_w25sd_rev2_mods_rows_sorted_admit` assert the
corrected states and flip green on this branch with zero
edits to this file's findings and zero edits to
`kernel/tests/r01a-host/src/r_rev_w25_sched.rs`.
