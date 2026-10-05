# CORR-W25 SYSV-SEM -- corrective leg

Lane `corr-w25-sysv-sem` (corr/w25-sysv-sem off
origin/wave1/integration, fused to the rev-w25-sysv-sem
head `62a270504` -- the review's own merge) closing the
eight findings of the hostile review `rev-w25-sysv-sem`
(`docs/reviews/REVIEW-W25-SYSV-SEM.md`, verdict REVISE --
0c/0M/4m/4n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w25_sysv_sem.rs`) and
zero edits to the review doc's findings (append-only
corrective addendum). The lane delta is record surfaces
plus exactly one code file: the F-2 emit reorder in
`tools/linux-guest/src/w25-sysvsem-init.c`.

No corrective carrier re-run is owed: the F-2 reorder
moves two emit blocks behind their abort branches, so the
happy-path wire bytes are byte-identical -- the counted
marks still land in wire order on a successful run, and
the abort-path change is exactly the defect's fix. The
committed carrier
(`kernel/logs/w25-sysv-sem/carrier-release.host-smp1-m768.log`,
sha256 `6b324d4609276ab3f765dfaf8667cdec13f2371ffbc8db45b461bf937daba74b`)
stays the runtime evidence under the frozen pins, and
each fix's obligation is re-derived host-side by
`r_corr_w25_sysv_sem.rs`.

## Finding -> fix map

**F-W25SE-REV-1 (m) -- the mno batch was misdescribed.**
The lane doc and impl sidecar described the three-op batch
as `{s0 -1, s3 0|NOWAIT, s1 -1}` with the refusal on the
middle op -- a batch that cannot refuse at all (s3==0
makes its zero-wait succeed). The real batch is
`{s0 -1, s1 +2, s2 0|NOWAIT}`: s2==1 makes the trailing
zero-op refuse, so the WHOLE batch fails -EAGAIN and s0/s1
stay untouched. CLOSED in `docs/tracku/W25_SYSV_SEM.md` +
`kernel/logs/solo-integration/w25-sysv-sem.cmd.txt`: both
surfaces name the real batch with the refusal on the last
op. Re-derived in `corr_rev1_mno_batch_recorded` (the ops[]
sites re-anchored, both surfaces re-read, the wrong
literals absent).

**F-W25SE-REV-2 (m) -- get/sal stage marks emitted before
their abort checks.** `w25se get id=` (init.c :250) and
`w25se sal rc=` (:271) each preceded their own `fail`
branches (:253/:274), so an ENOSYS abort still posted
census=1 -- the arm's `!contains("<stage> fail")` excludes
the fail line only. CLOSED by real fix in
`tools/linux-guest/src/w25-sysvsem-init.c`: both counted
emits now sit behind their abort branches -- the frk/fr2
shape (fail mark inside the failure branch, stage mark
after it). The census arms and their four fail-line
exclusions are unchanged. The review's green re-anchor
`stage_emit_ordering_rederived` pins the defect's ordering
itself; it goes honestly red ("get emit ordering
drifted") -- discharged by the real fix, classified here,
never edited. Re-derived in
`corr_rev2_emits_behind_abort_checks` (both corrected
orders + the frk/fr2 reference shape + the arm
exclusions re-derived on the committed tree).

**F-W25SE-REV-3 (m) -- the semid64_ds layout was
misstated.** The doc claimed an 88-byte record (ctime +56,
nsems +64); the real x86_64 layout is 104 bytes (ctime
+64, nsems +80), which the lane's own uart.h mirror and
the doc's own census paragraph already proved, and the
TRACK-U impl row repeated "88-byte-wide". CLOSED in
`docs/tracku/W25_SYSV_SEM.md` +
`TRACK-U-NATIVE-USERLAND.md`: every surface names the
104-byte layout (48-byte ipc64_perm, otime +48, ctime +64,
nsems u64 +80). Re-derived in
`corr_rev3_semid_ds_recorded_104`.

**F-W25SE-REV-4 (m) -- the merge's mechanical stage_span
heal wrote live-literal substitutions onto stale-side
surfaces.** Three sites: `r_w25_eventfd`'s lane-verbatim
needle became the impossible "134 PT_LOAD 109+14+11 demand
153" (134 PT_LOAD is demand 151); `corr_rev2`'s tail
assert was pointed at the live literal
`loader.matches("limit: 4043")`; and the am32 stale-side
`!contains` was re-authored at the live literal (the
F-W25MQ-REV-2 unsatisfiable-pairing class recurring).
CLOSED: the eventfd needle is restored to the verbatim
151 measure (the healed needle stays quoted inside a
`Re-aim (corr-w25-sysv-sem)` label); corr_rev2's tail
names the superseded literal 4039 (the live-literal shape
quoted in the label); the am32 stale-side names 4039 --
the literal the sysv-sem union superseded -- with the
integrator's own later heal at 4042 folded into the
comment chain (healed-by-integrator on that sub-part).
The contradictory `!contains(<live>)` shape is
deliberately NOT re-authored anywhere -- the live-literal
negation is the unsatisfiable-pairing class the sibling
guards (`corr_rev2`'s own stale-vs-live assert) forbid.
Re-derived in `corr_rev4_stale_sides_name_superseded`.

**F-W25SE-REV-5 (n) -- the fail-line exclusion was
misattributed and the fail marks miscounted.** The doc
credited "a trailing space" -- `w25se get fail` contains
`w25se get `, so the space cannot exclude the fail line;
the `!contains("<stage> fail")` guards do the work. And
"four real fail marks" contradicted the doc's own
five-enumeration: five exist (get/sal/pipe/frk/fr2), of
which `w25se pipe fail` rides the uncounted `w25se pipe `
stem. CLOSED in `docs/tracku/W25_SYSV_SEM.md`: the
paragraph attributes the exclusion to the guards (with
the space kept as the shorter-stem guard it actually is)
and reconciles five real fail marks with the four
counted-stage guards. Re-derived in
`corr_rev5_mechanism_attributed` (the leg guard + the
pipe-fail emit + the containment fact re-anchored, the
corrected paragraph re-read).

**F-W25SE-REV-6 (n) -- "printk is muted" was asserted as
fact while the mark never reached the carrier.** The
`w25ez printk-mute` emit sits inside `if (fd >= 0)` on
/proc/sys/kernel/printk; `w25ez mounts=0` and
`w25ez echo-off` both landed but the mute mark is absent
from the carrier -- the open failed or the emit was
dropped; unevidenced either way. CLOSED in
`docs/tracku/W25_SYSV_SEM.md`: the claim is re-scoped to
attempted-but-unevidenced. Re-derived in
`corr_rev6_mute_scoped_unevidenced` (the conditional emit,
the landed marks, and the mark's absence re-verified on
the committed carrier).

**F-W25SE-REV-7 (n) -- the sidecar's gcc warning record
named a helper this persona uses.** The record listed
three -Wunused-function warnings (w25_nanosleep,
w25_execve, w25_dup2); this persona calls w25_nanosleep
twice, so the real -Os -Wall -Wextra compile emits exactly
two (w25_execve + w25_dup2 -- both in the byte-identical
shared w25-proc-uart.h). CLOSED in
`kernel/logs/solo-integration/w25-sysv-sem.cmd.txt`: the
gate record names the two-warning set and binds it to the
pack script's real -Os build, re-verified live.
Re-derived in `corr_rev7_warning_set_recorded`.

**F-W25SE-REV-8 (n) -- the same heal drifted
defect-detection needles and /// comments.** `corr_rev7`'s
guards were pointed at `demand 153` pairings that were
never F-W25MQ-REV-7's (the true literals are 151:
`limit: 4037`, demand 151 and demand 151 = 131 PT_LOAD),
its /// defect quote was re-written 151 -> 153, and the
/// comments in `r_rev_w25_splice` / `r_rev_w25_signalfd`
/ `r_w25_eventfd` paired demand 153 with bands
3888..4039/3888..4040 -- pairings that exist nowhere in
the loader chain. CLOSED: the guards test the 151
pairings again (the drifted literals stay quoted verbatim
in a `Re-aim (corr-w25-sysv-sem)` label -- the review's
re-anchors still name them), and every comment pairs its
own union's honest arithmetic: splice 134 PT_LOAD = 151 @
4039 (with the later sysv-sem union's live pairing
153@4041 named), signalfd 151@4039 HELD, eventfd
135 PT_LOAD = 152 @ 4040. Re-derived in
`corr_rev8_pairings_honest`.

## Defect-pin status (honest account)

Every finding's FIXED condition holds on this branch.
Two defect pins flip green by real fix:
`defect_m_w25se_rev2_get_sal_emit_before_check` (the
`code_fixed` branch -- both emits now sit behind their
abort checks) and `defect_n_w25se_rev5_census_mechanism`
(the re-anchors are phrases the corrected paragraph
keeps; both FIXED negations hold).

The other six pins pair a re-anchor asserting the buggy
literal's PRESENCE with a FIXED assert asserting its
ABSENCE -- unsatisfiable-by-construction, so no honest
edit flips them green. On the repaired surfaces they land
red on the re-anchor ("defect literal drifted" /
"healed before corr"), which is the closure signature the
lane convention already uses for this class; the FIXED
half of each is verified green by the corr pins above.
F-4's am32 sub-part is additionally healed-by-integrator:
the integrator's own post-review heal had re-aimed the
stale-side to 4042 before this lane branched, and the
pin's re-anchor (`!loader.contains("limit: 4043")`
present in audit32) can never be satisfied -- the
corr-mq stale-vs-live guard forbids that literal
tree-wide.

Sibling green pins discharged by the real fix:
`stage_emit_ordering_rederived` (rev pin file) pins the
defect's emit ordering as a re-anchor and goes honestly
red -- the defect's real flip. Classified, never edited.

## Discipline kept

- Zero edits to `kernel/tests/r01a-host/src/
  r_rev_w25_sysv_sem.rs` and zero edits to the review
  doc's findings -- the corrective addendum is
  append-only.
- Zero `kernel/src`/`shared`/`init`/`libveridian`/
  `vmm_smoke` bytes; the `tools` delta is exactly
  `tools/linux-guest/src/w25-sysvsem-init.c` (the F-2
  reorder). Every other touched path is a declared record
  surface: `docs/tracku/W25_SYSV_SEM.md`,
  `kernel/logs/solo-integration/w25-sysv-sem.cmd.txt`,
  `TRACK-U-NATIVE-USERLAND.md`, `lib.rs`, the five
  F-4/F-8 stale-side sibling files
  (`r_w25_eventfd.rs`, `r_corr_w25_posix_mq.rs`,
  `r_audit_merge32.rs`, `r_rev_w25_splice.rs`,
  `r_rev_w25_signalfd.rs`), the review doc's addendum,
  `.gitignore`, and this lane's own files.
- Every healed literal that a review re-anchor still
  names stays quoted verbatim inside a
  `Re-aim (corr-w25-sysv-sem)` label on the touched file
  (eventfd needle, corr_mq tail + corr_rev7 guards) --
  no silent literal drift.
- No corrective carrier re-run owed -- happy-path wire
  bytes are byte-identical under the emit reorder.
- US-ASCII on every authored/corrected file.
- `.gitignore` +2 negations keep this lane's verbatim
  gate logs committable:
  `!kernel/logs/corr-w25-sysv-sem/**/*.{log,txt}`.

## Gates

- Host pin suite: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- own
  pins green; the paired base-vs-head FAILED-name
  comparison is recorded verbatim in the sidecar (the
  defect-pin reds land on re-anchors per the status
  account above; the discharged `stage_emit_ordering`
  re-anchor is the one new honest red this lane adds).
  Verbatim suite logs + sorted FAILED lists in
  `kernel/logs/corr-w25-sysv-sem/`.
- `cargo build -p vmm_smoke --target
  x86_64-unknown-none --release --features
  w22-virtio-console` -- the tree still compiles clean
  (no vmm_smoke edits this lane).
- `bash tools/check-abi-freeze.sh` -- PASS.
- gcc on the edited persona: `-fsyntax-only` clean and
  the pack script's real `-Os -Wall -Wextra` build
  re-verified (exactly the two-warning set F-7 records).
- `rustfmt --edition 2021` on the authored pin file;
  lib.rs is NOT rustfmt-normalized (the crate tree is
  not rustfmt-clean at tip; authored hunks follow file
  house style).
- US-ASCII verified on all authored + corrected files.
