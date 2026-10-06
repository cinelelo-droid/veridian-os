# CORR-W25 PPOLL -- the corrective lane closing the three findings of rev-w25-ppoll

`corr/w25-ppoll` closes the three findings of the hostile
review `rev-w25-ppoll` (`docs/tracku/reviews/w25-ppoll.md`,
verdict REVISE -- 1C/0M/0m/2nn; the review merged at
`5ce472e30` on `wave1/integration`, and this lane branched
off that tip -- the review merge was already in, so no fuse
was needed). One finding is the stage_span provenance
clause's falsified "merged-tip" ELF measure on
`init/src/loader.rs` (F-W25PP-REV-1, C), and two are persona
verdict-coverage nits on the declared fix sites in
`tools/linux-guest/src/w25-ppoll-init.c`: the slp/pst
elapsed-floor binds (F-W25PP-REV-2, nn) and the masked-leg
si_code latch binds (F-W25PP-REV-3, nn). The frozen
`defect_*_w25pp_rev*` pins in
`kernel/tests/r01a-host/src/r_rev_w25_ppoll.rs` assert the
corrected states; this lane's fixes flip all three green,
and the lane's own pins re-derive each healed state
independently (clause literals + the live armed literal
extraction, persona source binds, and a live host strace
re-run of the rebuilt persona -- the review's own verdict
surface).

Scope: the three declared fix sites plus record surfaces.
Zero kernel/src, shared, libveridian, vmm_smoke, or pm
bytes; the `init` delta is exactly the stage_span mega-line
at init/src/loader.rs:2804 (the falsified clause's record
plus the armed literal re-aim, +0 lines so the census cell
`init/src/loader.rs => 5_260` holds); the `tools` delta is
exactly `w25-ppoll-init.c` and is confined to the
slp/pst/msk/psm verdict+emit sites and the `elus` decl; the
rev pin, impl pin, impl doc, carrier pair, and both
`kernel/logs/{w25,rev-w25}-ppoll/` evidence dirs are
byte-identical; the review doc delta is an append-only
`## Corrective addendum (corr-w25-ppoll)`; the TRACK-U delta
is exactly the `| corr-w25-ppoll |` END row; the lib.rs
delta is add-only admits plus the arm-cell re-aim note; the
.gitignore delta is add-only.

## Finding -> fix map

- **F-W25PP-REV-1 (C)** -- the ppoll union clause recorded
  the LANE-HEAD build (`0cc0094f..9cd1`, 164 PT_LOAD pages
  = demand 181 at `0440c6373`) under the "merged-tip"
  label; the review re-measured the true `bc69d2079`
  merged-tip build as `a99584b3..f82b4` (166 PT_LOAD pages
  (139+16+11) = demand 183) and proved armed 4069 vs
  demand 183 fails `claim_span::stage_demand_fits`. CLOSED:
  the falsified contiguous `merged-tip ELF sha256
  0cc0094f..` literal is broken -- the sha stays verbatim,
  relabeled LANE-HEAD -- and a `Re-aim (corr-w25-ppoll,
  F-W25PP-REV-1 heal)` clause records the review's true
  measure verbatim. The armed literal then re-aims
  `limit: 4071` -> 4072 on this lane: re-measuring the
  union ELF at `5ce472e30` on this box (agent.ld-linked,
  fresh-target-dir, bit-deterministic twice; `bc69d2079`
  rebuilds bit-identical to the review's `a99584b3`, so
  toolchain/env is not the variable) yields 167 PT_LOAD
  pages (140+16+11) = demand 184, sha
  `fa505229b1cf3f584087d6eaadaa12464b12245f8b4e2626f81b7658be3aaab1`
  -- the w25-fadvise union clause ahead of this heal had
  carried the SAME falsity class one wave later (it
  recorded the pre-ppoll-union 139/183 while the fadvise
  merge's own +237 linux_leg.rs census lines grew merged
  LOAD1 filesz 0x8b000 -> 0x8c000). `3888 + 184 = 4072 <=
  4072` now holds exactly and the carrier gate passes on
  the real tip.
- **F-W25PP-REV-2 (nn)** -- `v_slp = (r == 0 && el >= 60)`
  and `v_pst = (r == 0 && el >= 65)` bound floor-ms
  elapsed while the comment claimed the ns-precision field
  was proved honored; a ms-floor-truncating door (60.0/
  65.0 ms) still satisfies those bounds. CLOSED: both legs
  compute `elus = (t1 - t0) / 1000` (the us-resolution
  elapsed), emit ` elus=` on the wire after ` el=`, and
  bind it to the asked value's us form (`elus >= 60500` /
  `elus >= 65250`) -- a door answering at exactly
  60.0/65.0 ms now fails the verdict. The over-claiming
  "would answer early" gloss is withdrawn for the honest
  discriminating-bound description.
- **F-W25PP-REV-3 (nn)** -- `v_msk` bound h0/h1/sig/sno/el
  but never the si_code latch it emitted (`code=128`), and
  the psm masked leg emitted no `code=` field at all; a
  wrong-si_code kernel passed both latched verdicts.
  CLOSED: `v_msk` binds `w25pp_f_code == W25PP_SI_KERNEL`
  and `v_psm` binds the same latch on its own emitted
  ` code=` field -- the source now carries two ` code=`
  emit sites and the psm wire shows ` code=` between
  ` hit=` and ` el=`.

## Closure table

| id | severity | status | healed surface |
|----|----------|--------|----------------|
| F-W25PP-REV-1 | C | CLOSED | loader stage_span clause records the true merged-tip measure verbatim + lane-head relabel + armed literal 4071 -> 4072 for the true tip demand 184 |
| F-W25PP-REV-2 | nn | CLOSED | slp/pst emit ` elus=` and bind `elus >= 60500`/`elus >= 65250`; over-claim withdrawn |
| F-W25PP-REV-3 | nn | CLOSED | `v_msk` binds `w25pp_f_code == W25PP_SI_KERNEL`; psm emits ` code=` and `v_psm` binds it |

Defect pins flipped green:
`defect_C_w25pp_rev1_stage_span_under_armed`,
`defect_n_w25pp_rev2_ns_precision_bound`,
`defect_n_w25pp_rev3_sicode_latch_unbound`
(`kernel/tests/r01a-host/src/r_rev_w25_ppoll.rs` -- frozen,
untouched).

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> CARGO_TARGET_DIR=/tmp/<leg>-target
  cargo test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib`
  -- paired base-vs-head run (base detached at `5ce472e30`,
  head this branch); sorted FAILED-name comm = base-only
  the three `defect_*_w25pp_rev*` pins flipping green
  lane-side; head-only = sanctioned sibling-scope classes
  only. Verbatim logs + sorted lists under
  `kernel/logs/corr-w25-ppoll/`.
- `bash tools/check-abi-freeze.sh` -- PASS (record surfaces
  plus two persona verdict binds; zero ABI surface drift).
- Persona repack -- `tools/linux-guest/
  pack-w25-ppoll-initramfs.sh` on the healed source:
  init sha256 `5b59f26ec0a86caac2b0ccc32ba7cde1b9ac42405845
  f57af08269e40a97371e`, cpio sha256
  `3c1527d166b15f9baf316ba949c37eab5685c264b14a8d98539a69bdc
  37baa0f` (16,896 bytes).
- Host strace re-verification -- the rebuilt persona under
  `strace -f unshare -Umpf --mount-proc` on this box
  (6.8.0-1061-aws) decodes every door: ppoll=8, pselect6=5,
  setitimer=3, both pure-sleep Timeout asks verbatim
  (60.5ms/65.25ms), three SIGALRM deliveries all
  si_code=SI_KERNEL (the literal the new binds assert),
  ERESTARTNOHAND -> -1 EINTR on the unmasked leg, -EINVAL
  x2 + -EFAULT x2 refusal pairs, five teardown closes,
  then the terminal park in pause() -- reached only with
  every verdict green, so the new elus/f_code binds hold
  on a real kernel. Trace + census in
  `kernel/logs/corr-w25-ppoll/host-verify.txt`.
- Union ELF re-measure at this lane's tip -- sha256
  `fa505229b1cf3f584087d6eaadaa12464b12245f8b4e2626f81b7658be3aaab1`,
  LOAD spans 140+16+11 = 167 PT_LOAD pages, demand
  184; bit-deterministic across two fresh-target-dir
  builds and `bc69d2079` rebuilds bit-identical to the
  review's recorded `a99584b3` (cross-box determinism
  confirmed).
- `rustfmt --edition 2021` on `r_corr_w25_ppoll.rs`;
  US-ASCII on every authored surface.

See the sidecar
`kernel/logs/solo-integration/corr-w25-ppoll.cmd.txt`
for the verbatim gate tails, the paired attribution, the
EXPECTED-RED classification, and the base-carried drift
note on `stage_span_reaimed`.
