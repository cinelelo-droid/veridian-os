# CORR-W25 POSIX-MQ -- corrective leg

Lane `corr-w25-posix-mq` (corr/w25-posix-mq off
origin/wave1/integration @0d37c687a -- the review's own
merge AND the current tip) closing the seven findings of
the hostile review `rev-w25-posix-mq`
(`docs/reviews/REVIEW-W25-POSIX-MQ.md`, verdict REVISE --
0c/0M/2m/5n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w25_posix_mq.rs`) and
zero edits to the review doc's findings (append-only
corrective addendum). Zero `kernel/src`/`shared`/`init`/
`libveridian`/`vmm_smoke` bytes anywhere in the lane
delta; the `tools` delta is exactly the review-named fix
surface `tools/linux-guest/src/w25-mq-init.c` (F-5's
comment scoping and F-6's `nfy rc=` emit -- the review's
fix column names init.c :374-375 for the emit), so this
leg stays record-domain apart from that one persona
record emit.

The emitted-wire consequence is small and disclosed: the
`w25mq nfy rc=` field now prints the mq_notify return `r`
instead of the rt_sigaction return `n0` -- a correction to
the record the NEXT run emits, so the persona's rebuilt
sha diverges from the frozen carrier's recorded
`0b0071cf..`/`d78469df..` pair (the pack script is
unchanged; `persona_reproduces_from_committed_source`
asserts the sidecar text and stays green). No corrective
carrier re-run is owed: the committed carrier
(`kernel/logs/w25-posix-mq/carrier-release.host-smp1-m768.log`,
sha256 `359e9880790b70c0f1144c971e9cfbd3861d125919979c5969f9a6c56e4474d4`,
109,488 lines) is the runtime evidence of the run that
happened -- its `nfy rc=0` line records a true value under
the old binding (sigaction and notify both succeeded), and
each fix's obligation is re-derived host-side by
`r_corr_w25_posix_mq.rs`.

## Finding -> fix map

**F-W25MQ-REV-1 (m) -- the counted `w25mq opn a=` mark
emits unconditionally BEFORE `if (!ok_opn)`; an aborted
open still counts its stage.** The census arm excludes
only the `w25mq opn fail` line, so the doc's "an abort
mark can never count as its stage" was falsified on the
one abort-capable stage. CLOSED in
`docs/tracku/W25_POSIX_MQ.md`: the census paragraph is
re-scoped to the fail-mark level (`opn` carries the
`opn fail` exclusion, so a `w25mq opn fail` line is
excluded from its stage's count) and now discloses the
emit order -- on an aborted open the wire would carry
both the stage mark and the fail line, and the exclusion
binds the fail line itself, not the stage mark. The
persona code is unchanged (the review's alternative --
emitting the mark only on success -- was not taken:
keeping the emit preserves the persona's diagnostic
shape and the re-scoped claim plus the disclosure is the
honest record). Re-derived in
`corr_rev1_claim_scoped_to_fail_marks` (emit order
re-anchored in init.c, fail-exclusion arms re-counted at
both scan sites, corrected claim text re-read).

**F-W25MQ-REV-2 (m) -- `defect_m_am32_1_loader_marker_orphan`'s
stale-side needle was healed to the LIVE literal.**
The splice union re-aim moved the live limit 4038 -> 4039
and the heal had pointed the stale-side assert at the
live literal, making the pin unsatisfiable
(`matches("limit: <live>") == 1` AND
`!contains("limit: <live>")`). CLOSED in
`kernel/tests/r01a-host/src/r_audit_merge32.rs`: the
stale-side needle names the literal the w25-splice union
superseded -- 4038 at this tip -- with the re-aim chain
comment recording the provenance; the pin is satisfiable
again and goes green (the live census on 4039 passes and
no `limit: 4038` row survives). The frozen rev defect
pin's re-anchors are themselves pinned to the 4038-shape
at the review cut -- it rides the superseded-literal
class (stays red on any honest fix), so the semantic
obligation is re-derived live in
`corr_rev2_stale_needle_not_live` (the live limit is
extracted off the `base: 3888` stage_span, the census
still tracks it, the stale-side needle is proven NOT to
name the live literal, and the superseded row is proven
absent).

**F-W25MQ-REV-3 (n) -- the TRACK-U impl row recorded
`mints `/w25mq``; the code opens the bare key `w25mq`.**
'/' names are the -EACCES abort the lane's own first-run
anecdote records (`opn a=-13`). CLOSED in
`TRACK-U-NATIVE-USERLAND.md`: the `| w25-posix-mq |` row
now names `mints `w25mq``. The rev row's quote of the
finding stays verbatim (frozen). Re-derived in
`corr_rev3_tracku_row_names_bare_key` (the bare-key
emitter re-anchored, the corrected row re-read, the
slash claim proven gone from the row).

**F-W25MQ-REV-4 (n) -- the impl sidecar attributed the
hush-mark garble to a pre-mute era.** The mark's own
`rc=1` says the mute write landed, and the same shred
class persists into the :44359 mark -- post-mute
host-side print interleave, not the sibling lanes'
early-wire pre-mute loss. CLOSED in
`kernel/logs/solo-integration/w25-posix-mq.cmd.txt`: the
annotation now names the post-mute class with the rc=1
cite and the :44359 persisting-shred cite. Re-derived in
`corr_rev4_attribution_post_mute` (the carrier's own
garbled mute mark re-read, the mute<loss chronology
re-measured, the corrected attribution re-read).

**F-W25MQ-REV-5 (n) -- init.c comments claimed
mq_getsetattr reports the creation shape on both
descriptions with flags differing by description.** The
code calls it on mqd1 only; mqd2's blocking shape is
never read back. CLOSED in
`tools/linux-guest/src/w25-mq-init.c`: the header comment
scopes the read-back to mqd1 (curmsgs empty, maxmsg/
msgsize verbatim, O_NONBLOCK among the per-description
flags) and discloses that mqd2's blocking shape is never
queried; the `att` stage comment names the mqd1
read-back. Re-derived in `corr_rev5_getattr_scoped_to_mqd1`
(the single call site re-anchored, the mqd2 non-read
proven, the scoped comment text re-read).

**F-W25MQ-REV-6 (n) -- the `w25mq nfy rc=` field printed
`n0`, the rt_sigaction return.** The mq_notify rc lived
in `r` unprinted; a failed mq_notify would have printed
`rc=0`. CLOSED in `tools/linux-guest/src/w25-mq-init.c`:
the emit prints `r` -- the mq_notify return (the emit
follows the second `w25_mq_notify` call, so `r` binds
it). `n0` stays captured for the arm guard
(`if (n0 == 0 && r == 0)`) and `ok_nfy` -- no new
warning class (the gcc gate re-verified: same warning
set as the frozen record). Re-derived in
`corr_rev6_nfy_rc_reports_notify` (the call order
re-anchored, `rc=` proven to print `r`, the sigaction
binding proven gone from the emit window).

**F-W25MQ-REV-7 (n) -- the merge's mechanical demand
bumps paired wrong arithmetic into two heal-site
records.** `r_rev_w25_sysv_shm.rs`'s union record paired
`limit: 4037` with demand 151 (the sysv-shm union was
149) and `r_audit_merge32.rs`'s inotify-union comment
paired 131 PT_LOAD with demand 151 (131 PT_LOAD is 148 =
131 + 16 stack + 1 DDENV). CLOSED at both sites:
`union `limit: 4037`, demand 149` and
`demand 148 = 131 PT_LOAD`. The frozen rev pin greens on
the real pairing (its banned literals were already
absent); the arithmetic is re-derived in
`corr_rev7_heal_comments_pair_honestly` against the
loader's own union provenance (`demand 149, band
3888..4037` on the sysv-shm re-aim comment).

## Discipline kept

- Zero edits to `kernel/tests/r01a-host/src/
  r_rev_w25_posix_mq.rs` and zero edits to the review
  doc's findings -- the corrective addendum is
  append-only.
- The defect pins that CAN flip green flip by real
  fixes, not by re-aiming assertions: F-2's stale-side
  needle names the superseded literal, F-7's pairings
  are honest, F-1/F-3/F-4's claim texts are corrected.
  `defect_m_w25mq_rev2_am32_stale_needle_is_live` rides
  the superseded-literal class -- its re-anchors are
  frozen at the 4038-shape of the review cut (it asserts
  `audit.contains("matches(\"limit: 4038\")")` and a
  loader `limit: 4038` census of 1, both impossible
  after the splice union's 4039 re-aim) -- classified,
  never edited; the semantic obligation re-derives in
  `corr_rev2_*`.
- Zero `kernel/src`/`shared`/`init`/`libveridian`/
  `vmm_smoke` bytes -- the only source byte is the
  review-named persona surface
  `tools/linux-guest/src/w25-mq-init.c` (comment scope
  for F-5 + the `nfy rc=` emit for F-6).
- The committed carrier stays the runtime evidence; the
  rebuilt-persona sha drift (init `0b0071cf..` ->
  re-derived on this tree) is disclosed here and in the
  sidecar.
- US-ASCII on every authored/corrected file.
- `.gitignore` +2 negations keep this lane's gate logs
  committable:
  `!kernel/logs/corr-w25-posix-mq/**/*.{log,txt}`.

## Gates

- Host pin suite: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- own
  10 pins green; `defect_*_w25mq_rev{1,3,4,5,6,7}` flip
  green on the committed tree and
  `defect_m_am32_1_loader_marker_orphan` heals with
  them; `defect_m_w25mq_rev2_*` rides the
  superseded-literal class. Paired base-vs-head
  FAILED-name comm recorded verbatim in the sidecar;
  verbatim suite logs + sorted FAILED lists in
  `kernel/logs/corr-w25-posix-mq/`.
- `cargo build -p vmm_smoke --target
  x86_64-unknown-none --release --features
  w22-virtio-console` -- the tree still compiles clean
  (no vmm_smoke edits this lane).
- Persona gate re-verified live on the edited init.c:
  `gcc -fsyntax-only` + the pack script's real
  `-static -nostdlib -ffreestanding -fno-stack-protector
  -fno-pie -no-pie -Os -Wall -Wextra` build -- no new
  warning class over the recorded six shared-header
  helpers.
- `bash tools/check-abi-freeze.sh` -- PASS.
- `rustfmt +nightly-2026-09-02 --edition 2021` on the
  authored pin file; lib.rs is NOT rustfmt-normalized
  (the crate tree is not rustfmt-clean at tip; authored
  hunks follow file house style).
- US-ASCII verified on all authored + corrected files.
