# REVIEW: w25-fanotify (hostile independent review)

Lane `rev-w25-fanotify`, branched off
`origin/wave1/integration` at review-cut `d55eb9a6b` --
the impl merge itself (parents `9e1be955a` integration
(the w25-chroot-pivot merge) / `6482d3c9d` lane). No
integrator heal landed between the merge and this
review, so every anchor below is verified against the
merged tree as committed.

Subject surfaces re-derived, never trusted:

- `tools/linux-guest/src/w25-fanotify-init.c` -- the
  thirteen-mark -nostdlib persona (536 lines, three
  `fn_fail` sites, `w25fz` uncounted hush prefix).
- `tools/linux-guest/src/w25-fanotify-uart.h` -- the
  lane-local door (fanotify uapi constants + nr defines +
  the packed 24-byte record struct).
- `tools/linux-guest/pack-w25-fanotify-initramfs.sh` --
  the standalone newc cpio packer (rebuilt by this
  review: init `e4f3db10..4187`, cpio
  `ffb8dbfc..ecae` -- byte-identical to the recorded
  sha256s).
- `tools/linux-guest/linux.fragment` -- the
  `CONFIG_FANOTIFY=y` tail delta.
- `kernel/tests/r01a-host/src/r_w25_fanotify.rs` -- the
  eight impl pins.
- `docs/tracku/W25_FANOTIFY.md`, the TRACK-U
  `| w25-fanotify |` row, the lib.rs admits, the
  `init/src/loader.rs` stage_span mega-line, and the
  census arms in `vmm_smoke/src/linux_leg.rs`.
- The carrier
  `kernel/logs/w25-fanotify/carrier-release.host-smp1-m768.log`
  (sha256 `7281a57c..07f8`, 111,201 lines == its
  `.cmd.txt` iter1_log_sha256, `iter1_terminal_marker=
  observed`, `marker_misses=0`, `exit_status=0`, zero
  `w25fn fail` marks, clean `[vmm_smoke] exiting;
  teardown via SYS_PROCESS_EXIT` tail).

## Verdict: REVISE -- 2 critical / 1 major / 0 minor / 0 note

Every claim the lane authored re-derives TRUE. The first
fanotify e2e in the guest is real: `fanotify_init` nr 300
and `fanotify_mark` nr 301 check verbatim against x86_64
uapi; the packed `fanotify_event_metadata` layout is
field-exact (event_len 24, vers 3, metadata_len 24, mask,
fd, pid); the fsnotify merge claim is real -- the carrier
records `wr n=1 m1=0000000a` (MODIFY|CLOSE_WRITE) and
`rd n=1 m1=00000011` (ACCESS|CLOSE_NOWRITE), one merged
record each; IGNORED_MASK suppresses the ACCESS post
(`ign n=1 m1=00000010`); FAN_MARK_REMOVE leaves the queue
empty (`rmv rc=0 rd=-11`); UNLIMITED_QUEUE mints fd=7;
the bare drain answers -EAGAIN; all thirteen wire marks
sit at the claimed line numbers in causal order; zero
fail marks. Emit-after-check is structural, the
fragment delta is a +6-line tail with
ACCESS_PERMISSIONS unset, the persona repacks
byte-identically, and the impl's own pins and
bookkeeping admits are honest.

But the merge resolution itself destroyed the leg: the
union dropped 26 `}` closers across the two w25fn
counting-arm sites -- `vmm_smoke` does not compile on
the committed tip -- and dropped the census print's
` all=` label + newline. The stage_span band is also
under-provisioned at the true union demand: both prov
entries claim identical 146/163 numbers measured on
single-lane trees; the merged union re-measures 147
PT_LOAD = demand 164 > the 163-slot band.

All three findings are integrator-owned union-loss; the
corr lane that restores the dropped bytes + re-aims the
band flips the three `defect_*` pins green.

## Findings

### F-W25FN-REV-1 (C, integrator-owned) -- merge dropped 26 arm closers; vmm_smoke uncompilable at tip

`vmm_smoke/src/linux_leg.rs` on the merged tip
`d55eb9a6b` carries the thirteen `w25fn` counting arms
at both sites -- the THR-line arm (:17031) and the
tail-flush mirror (:22052) -- as `if` blocks nested
WITHOUT their `}` closers:

    if uart.line(n).contains("w25fn init ") {
        w25fn_ini += 1;
    if uart.line(n).contains("w25fn fni ") {
        w25fn_fni += 1;
    ...                             // 13 nested ifs, zero closers
    if uart.line(n).contains("w25fn all ") {
        w25fn_all += 1;
    print("[guest] ");              // inside the 13th if

`cargo check -p vmm_smoke --target x86_64-unknown-none`
on the committed tree fails:

    error: this file contains an unclosed delimiter
    ... if uart.line(uart.pending()).contains("w25fn all ")
    at :22076 this delimiter might not be properly closed

P2 `6482d3c9d` (the lane tip) carries every arm properly
closed; P1 `9e1be955a` never had the arms -- the merge
resolution produced bytes that exist on NEITHER parent.
Brace census: merged tip +26 open-lines / +0 close-lines
vs P1. As committed, the w25fn census machinery, the
FEATURED union ELF, and any carrier re-run are all dead
on this tree.

FIXED state asserted by
`defect_C_w25fn_rev1_union_arm_closers`: each
`w25fn_<stage> += 1;` statement closed by its own `}` at
both arm sites (26 closers, the P2 shape).

### F-W25FN-REV-2 (C, integrator-owned) -- union stage_span under-provisioned on the merged tip

The committed band `base: 3888, limit: 4051` is 163
slots. This review healed the arm closers on a scratch
copy of `d55eb9a6b` and rebuilt the FEATURED union ELF
with the recorded recipe
(`cargo build -p vmm_smoke --target x86_64-unknown-none
--release --features w22-virtio-console`, the run-w3
agent.ld RUSTFLAGS):

    [w25ch union @ 9e1be955a]  sha 45984de9..af  LOAD 0x78000+0xe2c8+0xa9c8 = 120+15+11 = 146
    [w25fn lane  @ 6482d3c9d]  sha ae859076..76  LOAD 0x78000+0xe2e0+0xa9c8 = 120+15+11 = 146
    [healed union @ d55eb9a6b] sha be418d81..16  LOAD 0x79000+0xe380+0xa9c8 = 121+15+11 = 147

The true merged-tip ELF is 147 PT_LOAD pages + 16 stack
+ DDENV = demand 164 > the band's 163 slots. The
staging belt denies the 164th page: once F-1 heals, the
tip still refuses vmm_smoke staging.

Root cause is verbatim in the prov chain: the
w25-chroot-pivot entry and the w25-fanotify entry both
claim the identical numbers "146 PT_LOAD pages
(120+15+11) = demand 163" -- each honest on its own
single-lane tree (re-measured by this review: both
measure 146; the w25fn and w25ch arm sets are
byte-size-equivalent), and neither could measure the
merge that carries both arm sets because the merged
tree does not compile (F-1). F-W25V6-REV-1 /
F-W25SD-REV-1 class (there: under by 3; here: by 1).

FIXED state asserted by
`defect_C_w25fn_rev2_stage_span_band`: `limit: >= 4052`
(3888..4052 = 164 slots, inside fence headroom ..4096)
and a later prov entry recording the real union numbers
(147 PT_LOAD, demand 164).

### F-W25FN-REV-3 (M, integrator-owned, latent behind F-1) -- census print lost ` all=` label + newline

The merged tip's census block reads
`print_u64(w25fn_ega);` then `print_u64(w25fn_all);` --
P2's `print(" all=");` and `print("\n");` were dropped.
With F-1 healed the `w25fn done` line emits
`... ega=11` (the all=1 count glued into the ega
field), no `all=` field, no newline, and `[vmm_smoke]
w18 done:` glues onto the same line -- the TRACK-U
census-shape claim (`... ega=1 all=1`) is falsified and
the sibling w18 census line corrupts.

FIXED state asserted by
`defect_M_w25fn_rev3_census_all_label`: the P2 emission
sequence restored (` all=` label before the value,
`print("\n")` after).

## Checked and waived

- The `ver1idian-ldd` eaten-byte on `w25fz echo-off`
  (:44382) and the absent `w25fz printk-mute`/`w25fz cnt`
  lines: disclosed early-wire loss + an unexecuted
  fallback path (NOTIF never refused, so the CONTENT
  fallback never ran) -- both uncounted marks by design,
  disclosed on every surface.
- The `.cmd.txt` `features=` line records the KERNEL
  build features (`r02b-i1-logical-topology,pci-program,
  iommu-program-confirm,hypervisor`), not
  `VMM_SMOKE_FEATURES` -- identical on every sibling
  carrier; no discrepancy.
- `unq` exercises the CAP_SYS_ADMIN gate on
  FAN_UNLIMITED_QUEUE (fd=7 honest) -- the 16384-event
  queue bound itself is never filled, but the doc and
  sidecar scope it as a bound-probe; loose gloss, honest
  record.
- The impl pins' machinery asserts are text-needle
  checks: they stay green on the broken merged tree --
  a coverage gap worth noting (the r01a suite cannot see
  unclosed-delimiter defects); not a lane claim defect.
- The `n=2` unmerged-acceptance hedge in the drain gate:
  the merged n=1 shape is what the kernel shipped; the
  tolerance is documented and honest.
- Sidecar says "12-stage wire + all aggregate" while the
  doc says "13-stage" -- the same enumeration (all is
  the aggregate); consistent.
- The gcc persona build carries exactly the 7 recorded
  `-Wunused-function` warnings, all in the byte-identical
  shared `w25-proc-uart.h`; zero lane-local warnings.
- MODS/ROWS/END admits verified sorted/chronological on
  the merged tree (`r_w25_exit_freeze` < `r_w25_fanotify`
  < `r_w25_fcntl_lock`; `| w25-exit-freeze-rev |` <
  `| w25-fanotify |` < `| w25-fcntl-lock |`; END decl
  after `r_w25_chroot_pivot`); the loader arm cell is a
  live 5_260 recount.
- The "identical numbers" prov signature (146/163 on
  both entries) is charged inside F-2, not separately.
