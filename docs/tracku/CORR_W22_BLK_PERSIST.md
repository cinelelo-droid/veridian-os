# CORR-W22 Blk Persist -- corrective leg

Lane `corr-w22-blk-persist` (corr/w22-blk-persist off
origin/wave1/integration tip `85793c662`, carrying the
review's merge) closing all six findings of the hostile
review `rev-w22-blk-persist`
(`kernel/logs/rev-w22-blk-persist/REVIEW-W22-BLK-PERSIST.md`,
verdict REVISE -- 0c/0M/2m/4n). Zero edits to the review
pin file
(`kernel/tests/r01a-host/src/r_rev_w22_blk_persist.rs`) and
zero edits to the review doc's findings (append-only
corrective addendum) -- the six `defect_*_w22bp_rev*` pins
flip green via real corrections on the committed surfaces.

No corrective carrier re-run is owed: every finding is a
narration/ledger defect on the committed canonical log at
`kernel/logs/w22-blk-persist/carrier-release.host-smp1-m768.log`
(132,046 lines, sha256 `21bae954e3a2...` -- byte-identical
under the frozen `carrier_log_signature_verbatim` pin).

## Finding -> fix map

**F-W22BP-REV-1 (m) -- fabricated would-be census and verbs
presented as achieved.** The committed log's boot-2 truth is
exactly one `w22 b2` line -- `in=0 rsec=0 dsc=0 chains=0`
at :132013 -- with zero `blkinit boot=2`/`persist=`/
`imgdelta`/`boot=2 persist=1` markers anywhere in the log.
The `| w22-blk-persist |` TRACK-U row, the lib.rs
`r_w22_blk_persist` END decl, and the guest-init header in
`tools/linux-guest/src/w22-blk-init.c` now name the bound:
the second boot died at `stage=console` before any of its
REQ_INs; `persist=1` is proven host-side through the
wb-dump write-back channel; and the reset door is the
guest's own `ioperm` + `outb(0x06, 0xCF9)` write -- the
orderly `reboot(RB_AUTOBOOT)` path is commented out (it
parks in machine_shutdown before any door write lands).
Re-derived live in `corr_rev1_census_verbs_named_as_bound`.

**F-W22BP-REV-2 (m) -- the irq-storm premise was falsified
by the lane's own log.** Re-parsed around the
`w17r reset commit n=1` line (:91495): `No irq handler for
0.48` fired 8 times in boot 1 (:26294..29304) plus `0.64`
:24428 and `0.32` :24829 singles, then 10 times
post-commit. The doc's storm bullet, the impl pin's header
and in-test comments, and the sidecar's VERDICT/CENSUS
records now carry the boot-generic framing; the
persisted-transports re-raise attribution stays plausible
but loses its discriminating evidence, and says so.
Re-derived in `corr_rev2_noirq_boot1_counts`.

**F-W22BP-REV-3 (n) -- undocumented authored diffs.** The
`reboot=t` CMDLINE append (pins the guest reboot type to
BOOT_TRIPLE; both committed `Command line:` lines carry
it -- :17057 boot-1, :95937 boot-2) and the
`DOMAIN_STACK_BUDGET 8*4096 -> 16*4096` literal fix (the
w9_halt_census depth assert tracked the stale 8-page
provision) are now named in the sidecar SCOPE block. The
diffs themselves were always authored in
`vmm_smoke/src/linux_leg.rs`; only their documentation was
missing. Re-derived in `corr_rev3_scope_diffs_documented`.

**F-W22BP-REV-4 (n) -- unmarked sibling re-aims.** The
`W19SB_SNAP_FRAMES` needle in `r_w19_second_boot.rs` and
`r_audit_merge21.rs` was re-aimed 5 -> 8 for this lane's
3540-page member (the constant's value legitimately
moved); both needle sites now carry
`Re-aim (w22-blk-persist)` markers. Re-derived in
`corr_rev4_sibling_reams_marked`.

**F-W22BP-REV-5 (n) -- the errored submission was elided.**
The log carries exactly one `w11 svc err` (:91509, after
the :91495 commit) and `serr=1` in the teardown census -- a
boot-2 blk queue submission reached dispatch and errored
before any chain completed. The doc's census bullet now
says "zero COMPLETED boot-2 blk chains" and names the
errored submission and its plausible mechanism (persisted-
transport notify into an unarmed queue). Re-derived in
`corr_rev5_b2_svcerr_named`.

**F-W22BP-REV-6 (n) -- wrong run-root on the record.** The
committed carrier `.cmd.txt`'s `command=` line names
`--run-root /tmp/w22r10`; the sidecar's CARRIER record
previously misstated `/tmp/w22-run` and now names the
recorded invocation. Re-derived in
`corr_rev6_runroot_record_corrected`.

## Discipline kept

- Zero edits to `r_rev_w22_blk_persist.rs` -- the six
  `defect_*` pins assert the corrected states and flip
  green on this branch (all 14 rev pins pass);
  `corr_defect_pins_verbatim` re-checks the six pin names
  verbatim plus the review doc's six finding ids and the
  addendum CLOSED count (exactly 6).
- Zero edits to the review doc's findings -- the closure
  is an append-only `## Corrective addendum
  (corr-w22-blk-persist)` with `| id | status | closure |`
  rows and a Defect pins paragraph.
- Zero `kernel/src`/`shared`/`vmm_smoke`/`init` bytes. One
  production-surface touch exists -- the guest-init C
  header comment in `tools/linux-guest/src/w22-blk-init.c`
  (the F-1 companion misattribution; comment text only,
  zero functional change). It pushes the rev file's
  `zero_unowned_production_bytes` into its documented
  integrator-owned expected-red class -- named in the
  sidecar's EXPECTED-RED, classified not chased.
- Every corrected literal was re-derived from the
  committed log or the merged source, not from the
  review's paraphrase: the b2 census uniqueness, the storm
  pre/post counts and window, the reboot=t cmdline
  carriers, the SNAP_FRAMES leg truth, the svc-err
  position, and the carrier `command=` run-root are all
  asserted off committed bytes in this lane's pins.
- No `.gitignore` negation is added -- the closures are
  narration-only against the already-committed canonical
  log; no new log evidence lands.

## Gates

- serial r01a-host suite (paired clean trees, run from
  /tmp): this lane's 8 pins green; all six
  `defect_*_w22bp_rev*` pins flipped green; paired
  FAILED-name comm attribution recorded in the sidecar
  `kernel/logs/solo-integration/corr-w22-blk-persist.cmd.txt`.
- `bash tools/check-abi-freeze.sh`: PASS (doc-side lane,
  zero kernel bytes; verbatim tail in the sidecar).
- `cargo check -p vmm_smoke --target x86_64-unknown-none`:
  PASS on the corr tip (the lane touches zero vmm_smoke
  bytes; run for completeness).
- rustfmt on this lane's own pin file only (`--check`
  clean); lib.rs never formatted (mod-declaring file;
  own lines match sibling style).
- US-ASCII on all authored/edited surfaces (pin file,
  corr doc, impl doc hunks, TRACK-U row, addendum,
  sidecars).
