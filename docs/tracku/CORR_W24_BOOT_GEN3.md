# CORR-W24 BOOT-GEN3 -- corrective leg

Lane `corr-w24-boot-gen3` (corr/w24-boot-gen3 off
origin/wave1/integration @807f23e23, the tip carrying the
review's merge) closing all three findings of the hostile
review `rev-w24-boot-gen3`
(`docs/reviews/REVIEW-W24-BOOT-GEN3.md`, verdict REVISE --
0c/0M/1m/2n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w24_boot_gen3.rs`) and
zero edits to the review doc's findings (append-only
corrective addendum) -- every defect pin flips green via a
real fix, not by re-aiming an assertion.

All three findings are record/pin-strength class -- a bound
that under-asserts the claim it names, a carrier missing its
committed run header, and an evidence enumeration that read
as directly-observed -- so all three close on the impl lane's
own surfaces (the impl pin's assertion bound, the newly
committed `.cmd.txt`, the lane doc, and the lane's TRACK-U
row). The mechanism was never in doubt: the review
re-derived every substantive claim verbatim sound and all
three refutation targets survive. Zero
`kernel/src`/`shared`/`init`/`libveridian`/`tools`/
`vmm_smoke` bytes.

No corrective carrier re-run is owed: every byte the
findings cite is already on the four committed carriers
(`kernel/logs/w24-boot-gen3/carrier-release.host-smp1-m768.log`
sha256 `52935f8dfff0fe95a3fa98218cf1186236bea1d22126c1d7fba636d4a720dff6`,
1,126,144 lines; `carrier-release.gen2-write-bound.log`
sha256 `681c18becd234329b0bc837ff5e261a4c81ba75a1d3c0610aaa26a94abfde083`,
855,726 lines; `carrier-release.gen3-blk-read-bound.log`
sha256 `e73b4062...`; `carrier-release.gen3-rx-bound.log`
sha256 `3e89e2fb...`), so those carriers stay the runtime
evidence under the frozen pins and each correction's
obligation is re-derived host-side by
`kernel/tests/r01a-host/src/r_corr_w24_boot_gen3.rs`.

## Finding -> fix map

**F-W24BG3-REV-1 (m) -- the impl pin's `conprobe done`
bound under-asserts.** `carrier_gen3_completes_init` in
`kernel/tests/r01a-host/src/r_w24_boot_gen3.rs` asserted
`com1.matches("conprobe done").count() >= 3` while the lane
doc and the pin's own docstring claim the init probe pass on
EVERY generation -- the canonical carrier carries exactly 4
(gen-0..3), so a carrier missing gen-3's own pass stayed
green. The bound now reads `>= 4`. Re-derived live in
`corr_rev1_conprobe_bound_covers_all_generations` (the com1
census re-parsed at 4, the fourth print verified inside
gen-3's own window after `w17r reset commit n=3`, and the
`>= 3` bound verified absent from the pin).

**F-W24BG3-REV-2 (n) -- the write-bound carrier had no
committed `.cmd.txt` run header.**
`kernel/logs/w24-boot-gen3/carrier-release.gen2-write-bound.cmd.txt`
is now committed beside its log: `iter1_log_sha256`
recomputed live equals the artifact's sha256
(`681c18becd234329b0bc837ff5e261a4c81ba75a1d3c0610aaa26a94abfde083`),
the terminal-marker/exit fields agree with the log's own
last line (`exiting; teardown via SYS_PROCESS_EXIT` => rc=0,
marker observed), un-derivable fields (wall-clock
timestamps, load average, the per-run OVMF VARS suffix) are
marked `unrecorded`, and the `w24g3-run1` run-root is stated
as inferred from the sibling numbering (the doc calls this
log attempt 1; the siblings record run2/run3/run4 for
attempts 2/3 and the canonical run) -- not verified off the
log bytes. Re-derived live in
`corr_rev2_write_bound_record_verifies_log`.

**F-W24BG3-REV-3 (n) -- `exec /bin/sh` enumerated as
observed when it is transitively proven.** No contiguous
`exec /bin/sh`/`/bin/sh:` line exists in the carrier for any
generation (the only literal `/bin/sh` line is gen-0's
`can't access` error); the shell's presence is proven by the
consumed staged stream (`w24 m fed gen=3`, `w24 s17 fed
gen=3`) and the executed `reboot -f` (the second `reboot:
Restarting system` printk inside gen-3's window). The lane
doc's canonical-run enumeration now reads `exec /bin/sh`
"(transitively proven -- ...)" and the TRACK-U impl row now
reads "exec /bin/sh reached (transitively proven -- ...)".
Re-derived live in `corr_rev3_exec_sh_evidence_class_named`
(the gen-3 com1 window re-parsed for exec/sh absence, the
transitive markers verified inside the window, both
corrected surfaces re-read).

## Discipline kept

- Zero edits to `kernel/tests/r01a-host/src/
  r_rev_w24_boot_gen3.rs` and zero edits to the review doc's
  findings -- the corrective addendum is append-only.
- Every defect pin asserts the corrected state and flips
  green by a real fix, not by re-aiming the assertion.
- Zero `kernel/src`/`shared`/`init`/`libveridian`/`tools`/
  `vmm_smoke/src` production bytes -- the only surfaces
  touched outside lane bookkeeping are the impl pin's
  bound, the write-bound `.cmd.txt`, the lane doc's
  corrected sentence, and the lane's TRACK-U row.
- The mechanism was never in doubt -- the review's REVISE
  rests on narration/pin-strength over committed bytes;
  this lane corrects the record, not the machinery.
- US-ASCII on every authored/corrected file.
- `.gitignore` gains only the two `kernel/logs/
  corr-w24-boot-gen3/**` negations for the gate logs.

## Gates

- Host pin suite: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- own pins
  green; all three `defect_*_w24bg3_rev*` pins flip green on
  the committed tree; paired base-vs-head FAILED-name diff
  recorded verbatim in the sidecar and stored under
  `kernel/logs/corr-w24-boot-gen3/`.
- Pin-crate compile: `cargo test --lib --no-run` on the
  committed tree.
- `bash tools/check-abi-freeze.sh` -- PASS (zero kernel/src,
  zero shared/ touch).
- `rustfmt +nightly-2026-09-02 --edition 2021` on the
  authored pin file; lib.rs is NOT rustfmt-normalized (the
  crate tree is not rustfmt-clean at tip; authored hunks
  follow file house style).
- `cargo check -p vmm_smoke --target x86_64-unknown-none`
  not owed -- `vmm_smoke/src/linux_leg.rs` is untouched by
  this lane.
- US-ASCII verified on all authored + corrected files.

## Expected-red (classified, not chased)

- The three `defect_*_w24bg3_rev*` pins were red at base by
  design and flip green on this branch -- the lane's
  purpose.
- Sibling census-literal drift from the +1 TRACK-U END row,
  the +1 lib.rs decl, and the +1 MODS/ROWS admit (TRACK-U
  row counters, decl-count censuses, `successor_admits`-
  class last-row/last-mod pins on other lanes, including
  `r_ext_smp_ipi::lane_admissions_are_at_end_and_evidence_is_ascii`)
  -- integrator-owned, re-aimed at the next fuse.
- Head-relative self-purity pins on prior lanes reading this
  lane's docs/tracku/TRACK-U/lib.rs/kernel-tests edits as a
  touch inside their frozen scopes (the
  `zero_unowned_production_bytes`/`bookkeeping` class) --
  integrator-owned, green again at the next fuse.
