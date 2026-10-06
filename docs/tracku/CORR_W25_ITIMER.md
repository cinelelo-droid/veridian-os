# CORR-W25 ITIMER -- corrective leg

Lane `corr-w25-itimer` (corr/w25-itimer off
origin/wave1/integration tip `e5c6ca834` -- the tip
carrying the rev-w25-itimer merge at `3979ed0d1` plus
the w25-scm-rights union supersession + integrator
loader heal that moved the armed literal to
`limit: 4067`) closing the six findings of the hostile
review `rev-w25-itimer`
(`docs/tracku/reviews/w25-itimer.md`, verdict REVISE
-- 0C/0M/1m/5nn). Every finding is records-domain:
zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w25_itimer.rs`),
zero edits to the review doc, zero edits to the impl
pin, and zero kernel/src/shared/libveridian/vmm_smoke/
init/tools/pm bytes. The lane delta is record
surfaces only: the impl doc
(`docs/tracku/W25_ITIMER.md`), the impl sidecar
(`kernel/logs/solo-integration/w25-itimer.cmd.txt`),
the TRACK-U impl row (plus the rev row's mislabel
quote the F-3 flat check requires clean) and the new
`| w25-itimer-corr |` END row, this doc, the corr
sidecar, the corr pin file + lib.rs x3 admits, the
.gitignore negations, and the gate logs under
`kernel/logs/corr-w25-itimer/`.

No corrective carrier re-run is owed: the committed
carrier
(`kernel/logs/w25-itimer/carrier-release.host-smp1-m768.log`,
sha256
`7566262c2b70aa310885295081e93ae253e3f145bb2ba2cec7b024ab25603ac7`,
108,923 lines) stays the runtime evidence -- every
finding is a record-surface misstatement, not a wire
claim, and the corrected glosses describe the
recorded wire verbatim. The healed states are
re-derived host-side by `r_corr_w25_itimer.rs`
(9 tests).

## Finding -> fix map

**F-W25IT-REV-1 (minor) -- the pre-fuse SECOND PASS
record claimed "39 head-only lines ... [none]
own-module" while the committed
`kernel/logs/w25-itimer/comm-prefuse-head-only.txt`
carries five `r_w25_itimer::tests::*` lines
(:33-37).** CLOSED: the sidecar's pre-fuse gloss now
records the true split verbatim -- 34 foreign
successor-scope / records-domain guards plus 5
own-module `r_w25_itimer::tests::*` reds
(carrier_log_itimer_proof, docs_hold_mechanism,
lane_bookkeeping, sidecar_holds_invocation,
stage_span_reaimed), the sanctioned mid-flight
states the post-fuse pass catches and corrects
(zero healed; all eight own-module tests green at
the lane tip). Byte-exact comm is the truth; the
gloss now matches it. Re-derived in
`corr_rev1_prefuse_comm_split` (comm re-read: 39
non-blank lines, five own-module; pre-POST-FUSE
sidecar slice carries the split).

**F-W25IT-REV-2 (nn) -- the cnt-ledger gloss
fabricated the door maps.** The three SA_SIGINFO
rt_sigaction installs and a passive wait were listed
among the setitimer doors, a getitimer door was
invented on `fro`, the three -EINVAL doors were
omitted, and the dl arithmetic was invented. CLOSED:
the sidecar now records the real 26-mark door map
re-derived from the persona's own counter sites --
st=10 setitimer doors (arm, rm2, dsr, the old leg's
arm+set+disarm trio, vt, prf, ebv, etv; init.c
`n_st++` at :398/:517/:603/:644/:647/:652/:679/:735/
:773/:796), gt=4 getitimer doors (gta, gtz, vgz,
egl; `n_gt++` at :403/:476/:712/:782), dl=259 total
handler deliveries = 1 route-1 one-shot + 256
route-2 periodic hits + 1 virtual + 1 profiling +
0 on the old-leg sink route. Re-derived in
`corr_rev2_cnt_door_map` (site counts re-read
source-side + the wire ledger st=10 gt=4 dl=259 +
the fabricated enumerations gone).

**F-W25IT-REV-3 (nn) -- the read-out mislabeled
wire fields.** `w25it mwt w=` is elapsed guest-ms
of the 100ms masked wait
(`(w25it_mono_ns() - w0) / 1000000`), `w25it rep n=`
is the cumulative route-2 hit count at emit with
a=/b= the persona's first/last-hit CLOCK_MONOTONIC
ms stamps (`w25it_t0 / 1e6`, `w25it_tn / 1e6`), and
`w25it fro n=` is the route-2 hit count frozen at
drain time. CLOSED: the sidecar glosses now label
each field for what the wire carries; the TRACK-U
impl row's masked-window cell records the guest-ms
unit; and the `| w25-itimer-rev |` row's mislabel
quote is minimally rephrased (the wire's elapsed-ms
field, mislabeled as a poll count) so the ledger no
longer re-utters the bad unit. Re-derived in
`corr_rev3_field_labels` (emit sites re-read
source-side + the carrier's w=106/n=128/n=256
premises + the mislabels gone from sidecar +
TRACK-U).

**F-W25IT-REV-4 (nn) -- the stage_span clause
records the lane-frame transition `limit 4063 ->
4066` / "+3 pages (132 -> 134)" where the merged
transition off the healed uf baseline was armed
4064 -> 4066 / +2 pages (159 -> 161).** The defect
pin's FIXED state reads `init/src/loader.rs` --
the clause lives in the forbidden loader mega-line,
so the pin is unsatisfiable-by-construction under
the records-only contract (and the armed literal
has since moved to `limit: 4067` under the
w25-scm-rights union supersession + integrator
heal: 162 PT_LOAD (135+16+11) = demand 179, band
3888..4067, fused-tip sha 4a9e7c6a..). CLOSED via
the sanctioned re-anchor: the loader clause keeps
the lane-frame record verbatim, and the merged-frame
provenance is annotated on the record surfaces --
impl doc + impl sidecar + TRACK-U impl row record
armed `limit: 4064 -> 4066`, +2 PT_LOAD pages (159
-> 161: first LOAD 133 -> 134, second 15 -> 16;
demand 176 -> 178) off the healed baseline (armed
4064, 159 PT_LOAD (133+15+11), sha 57ea3bd0..), with
the lane-frame figures (armed 4063 -> 4066, +3
pages off the lane's pre-heal base 158 PT_LOAD
(132+15+11)) labeled lane-frame. Re-derived in
`corr_rev4_merged_frame_provenance` (heal clause +
itimer clause + scm-rights supersession + `limit:
4067` verbatim in loader.rs; the annotation on all
three record surfaces). The defect pin itself stays
red at both ends by design -- integrator-owned,
classified in the paired comm.

**F-W25IT-REV-5 (nn) -- "the sibling lanes'
censuses [read] all-zero on this run" is falsified
by the committed carrier's nonzero `w25rtc done:`
line (idx=32 drd=30 dwr=2 uip=6 bcd=19 sts=5) and
the `w25mf done:` line's u64::MAX never-ran
sentinels.** CLOSED: the sidecar claim now scopes
to the `w25** done:` stages this persona never
exercised (honest zeros, exactly the counter
convention's meaning) and names both verbatim
exceptions. Re-derived in
`corr_rev5_census_exceptions` (carrier lines
re-read + the unqualified claim gone + both
exceptions named).

**F-W25IT-REV-6 (nn) -- the SI_TIMER gloss
misprinted the uapi literal.** SI_TIMER is -2 =
0xFFFFFFFE (the POSIX-timer delivery code; the
itimer deliveries correctly carry SI_KERNEL 128).
CLOSED: the sidecar records `SI_TIMER -2
(0xFFFFFFFE)` and the misprint is gone. Re-derived
in `corr_rev6_si_timer_literal` (the -2 literal
re-derived in-code + honest literal present +
misprint gone).

## Closure table

| id | severity | status | closure |
|----|----------|--------|---------|
| F-W25IT-REV-1 | minor | CLOSED | sidecar pre-fuse gloss records the 34 + 5 split verbatim |
| F-W25IT-REV-2 | nn | CLOSED | cnt gloss corrected to the real door map (st=10/gt=4/dl=259) |
| F-W25IT-REV-3 | nn | CLOSED | wire-field labels corrected on sidecar + TRACK-U (impl row + rev-row quote) |
| F-W25IT-REV-4 | nn | CLOSED | sanctioned re-anchor: merged-frame provenance annotated on doc/sidecar/impl row; defect pin red by design |
| F-W25IT-REV-5 | nn | CLOSED | census claim scoped; w25rtc + w25mf exceptions named verbatim |
| F-W25IT-REV-6 | nn | CLOSED | SI_TIMER recorded as -2 (0xFFFFFFFE) |

Defect pins: `defect_*_w25it_rev{1,2,3,5,6}` flip to
green via the real record fixes (scoped flip proofs
in `kernel/logs/corr-w25-itimer/`). `defect_n_w25it_rev4`
asserts an `init/src/loader.rs` clause this
records-only lane cannot author -- it stays
expected-red at both ends and is healed by the
sanctioned re-anchor `corr_rev4_merged_frame_provenance`
plus the record-surface annotations; integrator-owned,
classified in the paired comm.

Gates: paired base-vs-head `r01a-host --lib` FAILED
comm diff (own pins green; the five lane-fixed
defect pins flip; head-only = sanctioned
sibling-scope classes + the by-design rev4 residual
counted among shared reds) + `bash
tools/check-abi-freeze.sh` + `rustfmt --edition 2021`
on the pin file + US-ASCII authored surfaces --
verbatim tails in
`kernel/logs/solo-integration/corr-w25-itimer.cmd.txt`
and `kernel/logs/corr-w25-itimer/*`.
