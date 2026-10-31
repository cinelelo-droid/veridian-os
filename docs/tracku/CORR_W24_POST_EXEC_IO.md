# CORR-W24 POST-EXEC-IO -- corrective leg

Lane `corr-w24-post-exec-io` (corr/w24-post-exec-io off
origin/wave1/integration @46efd095a, the tip carrying the
review's merge `27a5abc7f`) closing all six findings of the
hostile review `rev-w24-post-exec-io`
(`docs/reviews/REVIEW-W24-POST-EXEC-IO.md`, verdict REVISE --
0c/0M/4m/2n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w24_post_exec_io.rs`) and
zero edits to the review doc's findings (append-only
corrective addendum) -- every defect pin flips green via a
real fix, not by re-aiming an assertion.

All six findings are committed-evidence narration class --
wrong counts and one carrier-fact attribution that the frozen
carrier bytes contradict -- so all six close by doc-naming on
`docs/tracku/W24_POST_EXEC_IO.md` + the lane's TRACK-U row
(the declared records domain). The mechanism was never in
doubt: the review re-derived the strand diagnosis, the FIX
evidence, the PARTIAL honesty, and all three refutation
targets verbatim sound. Zero `kernel/src`/`shared`/`init`/
`libveridian`/`tools`/`vmm_smoke` bytes.

No corrective carrier re-run is owed: every byte the findings
cite is already on the two committed carriers
(`kernel/logs/w24-post-exec-io/carrier-probe.host-smp1-m768.log`
sha256 `3d6261f5a0787a9ed9f5ed294ed4c205dadd9616d0a18baa2c6e79c4a4682cc7`,
340,209 lines; `carrier-release.host-smp1-m768.log` sha256
`c3417c59f0d9ab704e4029d83fbeab90d10e38a2690c901271090dec2c77c477`,
607,133 lines), so the committed carriers stay the runtime
evidence under the frozen pins and each correction's
obligation is re-derived host-side by
`kernel/tests/r01a-host/src/r_corr_w24_post_exec_io.rs`.

## Finding -> fix map

**F-W24PEI-REV-1 (m) -- "exactly 41 counted exits ...
advancing userspace rips".** The probe carrier's
commit-to-hlt window (between `w10 inject vec=0x25
exits=60025 ok=1` and the parking hlt at
`rip=0xffffffff822b56ce`) carries **42** `reason=0x0` exits:
41 at advancing userspace rips plus ONE at kernel rip
`0xffffffff822ac270` (a CPL0 #PF, `err=0x2`). The lane doc's
leg-(b) step 2 now reads "42 counted exits" and names the
kernel-rip #PF verbatim; the TRACK-U row now reads "42
`reason=0x0` exception exits followed the `vec=0x25` commit
(41 at advancing userspace rips + one CPL0 #PF at kernel rip
`0xffffffff822ac270`)". "exactly 41" is gone from both
surfaces. Re-derived live in
`corr_rev1_storm_42_and_kernel_rip_named` (the window census
re-parsed off the frozen probe log).

**F-W24PEI-REV-2 (m) -- "32 `w24 reirq` prints inside the
canonical bound's own exit window" + "con `v=0x22` x8".** The
release carrier carries 32 `w24 reirq` prints total -- blk
x8 `v=0x25`, net x8 `v=0x29`, rng x8 `v=0x24`, con x8 =
`v=0x21` x1 + `v=0x22` x7 -- with **29** inside the canonical
bound's own park (after `w21 conprobe done` at :339353) and
**3** in an early pre-conprobe park (:47752-47754 -- blk n=1,
rng n=1, con n=1 `v=0x21`). The lane doc's close paragraph
and verbatim-evidence bullet now name the 29+3 split and the
true con vector mix; the TRACK-U row now reads "32 `w24
reirq` prints fired (29 inside the canonical bound's own
park + 3 in an early pre-conprobe park; con reposted `v=0x21`
x1 + `v=0x22` x7)". Re-derived live in
`corr_rev2_reirq_split_and_con_vectors_named`.

**F-W24PEI-REV-3 (m) -- "the `cf9rst` exec line arrived
byte-garbled" on the BROKEN runs.** The committed probe
carrier carries NO cf9 exec line at all -- zero
`cf9rst`/`w21ctf9`/`can't access`/`w21rst door` hits (the 34
`cf9` hits are hex substrings inside `w8 msr w0x6e0=` TSC
values). The dead-park froze the shell pipeline before the
script's door exec was ever emitted -- dd ran to the bound
because the strand starved it, not because a garbled write
ate the exec. The lane doc's probe note now names the
non-arrival and scopes the byte-garbled remnant
(`/bin/sh: can't access w21ctf9 cft9 prye`) to the release
carrier (:344689, the only log carrying it). Re-derived live
in `corr_rev3_probe_exec_never_arrived_named`.

**F-W24PEI-REV-4 (m) -- TRACK-U "`w21 conprobe done` x2".**
The release carrier prints the marker exactly once
(:339353, gen-1 -- before `SYS_VM_RESET gen=1` at :344734);
gen-2 froze mid-dump and never printed it. The TRACK-U row
now reads "`w21 conprobe done` x1 (gen-1; gen-2 froze
mid-dump)". Re-derived live in
`corr_rev4_conprobe_done_x1_named` (the single print
verified pre-reset).

**F-W24PEI-REV-5 (n) -- "Block i/o kept retiring across the
reset" elided the gen-2 `w11 svc err`.** The errored gen-2
queue submission is now named: `w11 svc err` at :344751 --
the first `w11 svc` line after the gen-1 reset commit, an
errored dispatch exactly of the class the gen-2 residual
bound could ride. The lane doc's regression bullet carries
it verbatim. Re-derived live in
`corr_rev5_gen2_svc_err_named` (the single post-reset err
verified as the first post-reset svc line).

**F-W24PEI-REV-6 (n) -- "Device enumeration intact on both
gens" citing gen-1-only `present:` lines.** All five
`present: pci` lines sit at :12594-12598 -- gen-1 only; zero
present-lines on gen-2. The lane doc's regression legs now
scope the citation ("the `present:` lines are gen-1 only")
and name gen-2's intactness activity-evidenced (`w14 irq
inject` on both gens, per-gen feeds re-armed, `w19 rngprobe
end` re-ran, `w11 svc` traffic). Re-derived live in
`corr_rev6_present_lines_scoped_gen1`.

## Discipline kept

- Zero edits to `kernel/tests/r01a-host/src/
  r_rev_w24_post_exec_io.rs` and zero edits to the review
  doc's findings -- the corrective addendum is append-only.
- Every defect pin asserts the corrected state and flips
  green by a real doc correction, not by re-aiming the
  assertion.
- Zero `kernel/src`/`shared`/`init`/`libveridian`/`tools`/
  `vmm_smoke/src` production bytes -- the only surfaces
  touched outside lane bookkeeping are the lane doc's
  corrected sentences and the lane's TRACK-U row.
- The mechanism was never in doubt -- the review's REVISE
  rests on narration over committed bytes; this lane corrects
  the record, not the machinery.
- US-ASCII on every authored/corrected file.
- `.gitignore` gains only the two `kernel/logs/
  corr-w24-post-exec-io/**` negations for the gate logs.

## Gates

- Host pin suite: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- own pins
  green; all six `defect_*_w24pei_rev*` pins flip green on
  the committed tree; paired base-vs-head FAILED-name diff
  recorded verbatim in the sidecar and stored under
  `kernel/logs/corr-w24-post-exec-io/`.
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

- The six `defect_*_w24pei_rev*` pins were red at base by
  design and flip green on this branch -- the lane's
  purpose.
- Sibling census-literal drift from the +1 TRACK-U END row,
  the +1 lib.rs decl, and the +1 MODS/ROWS admit (TRACK-U
  row counters, decl-count censuses, `successor_admits`-
  class last-row/last-mod pins on other lanes, including
  `r_ext_smp_ipi::lane_admissions_are_at_end_and_evidence_is_ascii`)
  -- integrator-owned, re-aimed at the next fuse.
- Head-relative self-purity pins on prior lanes reading this
  lane's docs/TRACK-U/lib.rs edits as a touch inside their
  frozen scopes (the `zero_unowned_production_bytes` /
  `bookkeeping` class) -- integrator-owned, green again at
  the next fuse.
