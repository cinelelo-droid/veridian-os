# CORR-W25 POSIX-TIMER -- corrective leg

Lane `corr-w25-posix-timer` (corr/w25-posix-timer off
origin/wave1/integration tip `abdd9f93c` -- the review's
own merge `a64f08bb9` plus the integrator heal `c48301e43`
are ancestors) closing the six findings of the hostile
review `rev-w25-posix-timer`
(`docs/reviews/REVIEW-W25-POSIX-TIMER.md`, verdict REVISE --
0c/0M/1m/5n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w25_posix_timer.rs`) and
zero edits to the review doc's findings (append-only
corrective addendum). The lane delta is record surfaces
plus three code-adjacent files: the F-1/F-2/F-3 sites in
`tools/linux-guest/src/w25-posix-timer-init.c`, the F-4
comment sites in `vmm_smoke/src/linux_leg.rs`, and the
loader.rs re-aim provenance append (comment-only).

No corrective carrier re-run is owed: the F-1 reorder moves
the seventeen checked emits behind their checks, so the
happy-path wire bytes are byte-identical -- every recorded
rc=0 is still true at the new emission point, the counted
marks still land in wire order on a successful run, and the
abort-path change is exactly the defect's fix. F-3's
`w25tm_ok_rep` fold feeds `rep`'s ok= whose recorded value
(1) is unchanged. The committed carrier
(`kernel/logs/w25-posix-timer/carrier-release.host-smp1-m768.log`,
sha256 `2197739c07e368a4fbc317aa4b5e511c7389cbbd0e4fc517d951b4530acee124`)
stays the runtime evidence under the frozen pins, and each
fix's obligation is re-derived host-side by
`r_corr_w25_posix_timer.rs`.

## Finding -> fix map

**F-W25TM-REV-1 (m) -- seventeen checked marks emitted
before their own checks, on five falsely-claiming
surfaces.** The review prescribed the real reorder: emit
each checked mark only after the syscall rc / verdict it
records is known (the dlv/odv shape everywhere), keeping
the recorded carrier honest verbatim. CLOSED in
`tools/linux-guest/src/w25-posix-timer-init.c`: all
thirteen rc marks (`ins`/`cre`/`arm`/`gta`/`gtz`/`blk`/
`rm2`/`unb`/`gto`/`del`/`cr2`/`rp2`/`dl2`) now emit after
their `fail(&ln, "<s>")` abort branches, and the four
verdict marks (`dng`/`rep`/`neg`/`nvr`) emit after their
verdict checks. The arm/gta pair keeps its adjacent-
syscall design: the arm check lands right after
`rc_arm = rc`, the arm emit follows `gettime`, then the gta
check and the gta emit. The five emit-after-check claim
surfaces (init.c header, lane doc, lane sidecar, impl pin,
TRACK-U row) are TRUE again and kept verbatim; the ENOSYS
"zero armed stages" bound is now honest (a `-ENOSYS cre`
posts only `w25tm fail cre`, no counted `w25tm cre ` mark).
Re-derived in `corr_rev1_emit_after_check_everywhere` (all
seventeen check<emit orders + the claim needles + the
frozen carrier's zero-fail census re-anchored).

**F-W25TM-REV-2 (n) -- window phrasing quoted wait budgets
as spans; getoverrun misdescribed.** The real masked span
is flush-dominated (~3,640 guest-ms on the raced clock,
364 expirations at the 10ms interval) and the rep span
measured ~3,603 guest-ms a<b; the 85ms/95ms figures are
the wait budgets. `timer_getoverrun` reads the LATEST
delivery's overrun residue (3 on the recorded run), not
`odv`'s latched 364. CLOSED on all five cited surfaces:
init.c's header + masked/rep/gto comments, the lane
sidecar's window line, the lane doc's `gto`/`rep` bullets,
the impl pin header, and the `| w25-posix-timer |`
TRACK-U row. The defect pin's doc-side re-anchor asserts
the buggy literal's PRESENCE where its FIXED clause
asserts the same literal's ABSENCE -- unsatisfiable-by-
construction (the F-W25MQ-REV-2 pairing / m-AM34-1
self-contradiction class), so the pin stays red on that
re-anchor by construction; the c/sc-side re-anchors were
kept satisfiable by retaining the honest short forms
("hold ~85ms", "85ms masked window") while dropping the
banned long phrases. Integrator-owned, classified in-pin +
here + in the corr sidecar's EXPECTED-RED, never edited.
Re-derived in `corr_rev2_windows_named_flush_dominated`
(all five surfaces re-read, the carrier's `ovr=364` /
`gto=3` re-anchored as the ground truth).

**F-W25TM-REV-3 (n) -- route-2's computed delivery verdict
was discarded; the si_code claim was over-broad.** The
handler computed `ok` for every route-2 hit
(COOKIE_B si_value + sno/code) and threw it away on all
71 repeating hits. CLOSED by real fix in
`tools/linux-guest/src/w25-posix-timer-init.c`:
`w25tm_ok_rep` is declared beside `w25tm_ok_dlv`/
`w25tm_ok_odv`, AND-folds each route-2 hit's verdict inside
the handler, is primed before the route-2 arm, and feeds
`rep`'s ok= -- a wrong COOKIE_B on any of the 71 hits now
fails the leg. Emitted bytes unchanged (every recorded
verdict was ok, so ok= stays 1 on the honest carrier).
The lane doc's delivery claim is re-scoped to "each
siginfo-reported delivery" (the two route-1 snapshots the
`dlv`/`odv` marks print verbatim). Re-derived in
`corr_rev3_route2_verdict_latched` (the fold site, the
prime site, the ok= fold, and the re-scoped claim).

**F-W25TM-REV-4 (n) -- stale comments on three
surfaces.** init.c's header said "one-shot 60ms" while the
real nvr arm is `it_value.tv_sec = 60` SECONDS; the impl
pin header repeated "60ms out" and said the handler's
dlv/hdl "land on the wire from inside the delivery"; and
two linux_leg.rs sites claimed dlv/hdl/odv "emit from
inside the guest's signal handler" (the handler is
memory-only -- guest main prints the latched snapshots).
CLOSED on all three files: init.c reads "one-shot 60
SECONDS", the impl pin reads "60 SECONDS out" and names
the snapshot shape, and both linux_leg.rs sites credit
guest main. Re-derived in `corr_rev4_comments_match_code`
(the `tv_sec = 60` arm re-anchored, every stale literal
verified absent, the corrected phrasings present).

**F-W25TM-REV-5 (n) -- the unexercised posix-timer surface
was named nowhere.** CLOSED in
`docs/tracku/W25_POSIX_TIMER.md`: an "Unexercised surface
(negative space, named not claimed)" section enumerates
SIGEV_THREAD_ID, CLOCK_REALTIME, TIMER_ABSTIME,
disarm-by-zero `it_value`, timer_getoverrun's 0 path,
SIGEV_NONE, NULL sigevent (the SIGALRM default), and the
one-shot re-arm variants -- named, not claimed. Re-derived
in `corr_rev5_unexercised_surface_named` (the section and
every named op present verbatim).

**F-W25TM-REV-6 (n) -- merge `a64f08bb9` shipped a
build-broken linux_leg.rs, healed at `c48301e43`.** The
review recorded the heal as already landed; this lane
closes it by verification on this tree: the heal subject
is in history, the union carries every w25tm + w25ac +
w25ax arm at both scan sites, both done prints exist, and
the naive brace delta is inside the guard. Re-derived in
`corr_rev6_merge_heal_integrity_verified`.

## Defect-pin status (honest account)

Every finding's FIXED condition holds on this branch.
Five defect pins flip green by real fix:
`defect_m_w25tm_rev1_emit_before_check_everywhere` (the
emit-before-check census is now zero and all five claim
surfaces hold), `defect_n_w25tm_rev3_route2_siginfo_unverified`
(the region latch `w25tm_ok_rep &= ok` satisfies the
code half AND the doc's "every delivery" is gone),
`defect_n_w25tm_rev4_stale_comments` (all three stale
sites healed, `tv_sec = 60` re-anchor present),
`defect_n_w25tm_rev5_unexercised_surface_unnamed` (the
section names every listed op), and
`defect_n_w25tm_rev6_merge_heal_integrity` (the heal
guard; already green at tip, re-verified).

`defect_n_w25tm_rev2_window_phrasing_underestimates`
pairs a re-anchor asserting the buggy literal's PRESENCE
with a FIXED assert asserting the same literal's ABSENCE
-- unsatisfiable-by-construction, so no honest edit flips
it green. On the repaired surfaces it lands red on the
re-anchor ("defect literal drifted"), which is the
closure signature the lane convention already uses for
this class; the FIXED halves are verified green by the
corr pin above (each corrected surface re-read). The
review file was never touched.

## Discipline kept

- Zero edits to `kernel/tests/r01a-host/src/
  r_rev_w25_posix_timer.rs` and zero edits to the review
  doc's findings -- the corrective addendum is
  append-only (the pre-addendum text is byte-identical to
  the merge-base's, pinned in `corr_defect_pins_verbatim`).
- Zero `kernel/src`/`shared`/`libveridian` bytes; `init`
  is exactly the loader.rs re-aim provenance append
  (comment-only); `vmm_smoke` is exactly
  `vmm_smoke/src/linux_leg.rs` (the two F-4 comment
  sites); `tools` is exactly
  `tools/linux-guest/src/w25-posix-timer-init.c` (the
  F-1/F-2/F-3 fixes). Every other touched path is a
  declared record surface: `docs/tracku/
  W25_POSIX_TIMER.md`, `kernel/logs/solo-integration/
  w25-posix-timer.cmd.txt`, `TRACK-U-NATIVE-USERLAND.md`,
  `kernel/tests/r01a-host/src/r_w25_posix_timer.rs` (the
  impl pin header literals the review documented as
  wrong), `lib.rs`, the review doc's addendum,
  `.gitignore`, and this lane's own files.
- The linux-guest persona source changed, so the persona
  sha recorded in the lane sidecar
  (`69d70af4cab5250ebb61f85f2576f1022aafd2ec7c1fb70ef3a4761bab46c360`)
  now describes the PRE-corr source -- a disclosed
  divergence class: the recorded sha + cpio sha
  (`2649ea9769a19ab99a935c9868cf9ad6eb20be8947b072b2b670c1e73b1ace0a`)
  stay verbatim as the frozen carrier's own provenance,
  and this paragraph + the sidecar disclose the
  divergence. `persona_reproduces_from_committed_source`
  asserts sidecar text only, so it stays green.
- No corrective carrier re-run owed -- happy-path wire
  bytes are byte-identical under the emit reorder and the
  `rep` ok= fold (every recorded rc=0 / verdict-ok stays
  true). The frozen carrier
  `2197739c07e368a4fbc317aa4b5e511c7389cbbd0e4fc517d951b4530acee124`
  remains the evidence; all 23 carrier line cites in the
  lane sidecar are kept verbatim.
- Production-byte class disclosed: the tools delta carries
  real production bytes (the emit reorder), so the
  sibling expected-red scope pins that needle exact tool
  deltas land red on their OWN stale scopes -- the
  integrator-owned class, enumerated in the sidecar's
  EXPECTED-RED, not chased.
- US-ASCII on every authored/corrected file.
- `.gitignore` +2 negations keep this lane's verbatim
  gate logs committable:
  `!kernel/logs/corr-w25-posix-timer/**/*.{log,txt}`.

## Gates

- Host pin suite: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- own
  pins green; the paired base-vs-head FAILED-name
  comparison is recorded verbatim in the sidecar (the
  defect-pin flips minus rev2's classified re-anchor red).
  Verbatim suite logs + sorted FAILED lists in
  `kernel/logs/corr-w25-posix-timer/`.
- FEATURED union ELF re-measure (mandatory): the verbatim
  `RUSTFLAGS`-prefixed `cargo build -p vmm_smoke --target
  x86_64-unknown-none --release --features
  w22-virtio-console` invocation + the readelf per-segment
  page-span measure are recorded in the corr sidecar; the
  loader.rs re-aim provenance carries the outcome.
- `bash tools/check-abi-freeze.sh` -- PASS.
- gcc on the edited persona: `-fsyntax-only` clean and
  the pack script's real `-Os -Wall -Wextra` build
  re-verified.
- `rustfmt --edition 2021` on the authored pin file;
  lib.rs is NOT rustfmt-normalized (the crate tree is
  not rustfmt-clean at tip; authored hunks follow file
  house style).
- US-ASCII verified on all authored + corrected files.
- Post-merge rebase onto `d6297e9ad`: paired suite re-run
  (base 10659p/785f vs head 10641p/812f -- same four
  satisfiable flips healed, rev2 red at both ends, 31
  classified head-only reds) and the FEATURED union ELF
  re-measured on the merged tree (142 PT_LOAD =
  117+14+11, demand 159; upstream's recorded 158/4046
  was one page stale, band re-aimed 3888..4047 in the
  loader.rs conflict resolution). Sidecar + evidence
  dir carry the rebased pair.
