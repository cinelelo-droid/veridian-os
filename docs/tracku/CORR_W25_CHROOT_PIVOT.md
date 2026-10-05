# CORR-W25 CHROOT-PIVOT -- corrective leg

Lane `corr-w25-chroot-pivot` (corr/w25-chroot-pivot off
origin/wave1/integration tip `dc67fda86` -- carries both
merged reviews, `713cfda52` chroot-pivot + `dc67fda86`
fanotify) closing the five findings of the hostile review
`rev-w25-chroot-pivot`
(`docs/reviews/REVIEW-W25-CHROOT-PIVOT.md`, verdict REVISE --
0c/0M/2m/2n + one integrator-window union-loss). Zero edits
to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w25_chroot_pivot.rs`) and
zero edits to the review doc's findings (append-only
`## Corrective addendum (corr-w25-chroot-pivot)`). The lane
delta is narration/record surfaces only: comment text on
three code surfaces (`tools/linux-guest/src/w25-chroot-init.c`,
`tools/linux-guest/src/w25-chroot-uart.h`,
`vmm_smoke/src/linux_leg.rs`), doc-comment text on the impl
pin (`kernel/tests/r01a-host/src/r_w25_chroot_pivot.rs`),
one quote in the TRACK-U impl row, and the lane sidecar's
glossary -- every changed line in the code deltas is a
comment (pinned by `corr_scope_comment_only_surfaces`).

No corrective carrier re-run or persona re-pack is owed:
all five findings are record-class -- the comments and
ledger quotes contradict or falsify literals; the emitted
persona bytes, the census machinery, and the
emit-after-check discipline are untouched -- so the
committed carrier
(`kernel/logs/w25-chroot-pivot/carrier-release.host-smp1-m768.log`,
sha256
`c1126ff47d7eb9c8150889f917e106838e7ae36cb76375b2d164739cba02ecf5`,
89,942 lines) stays the runtime evidence under the frozen
pins, and each fix's obligation is re-derived host-side by
`r_corr_w25_chroot_pivot.rs`.

## Finding -> fix map

**F-W25CP-REV-1 (m) -- pivot-actor misattribution.** Four
surfaces called the still-old-rooted witness's refused
pivot "the legal pivot": the impl pin header, the impl
pin's wire-order test comment, the persona's `'p'`
protocol comment, and the leg census comment. The carrier
records `wit=-22` at :41397 -- the witness's own
`pivot_root("/jail", "/jail/oldroot")` was refused -EINVAL
(the initramfs rootfs has no parent mount -- the
switch_root-on-initramfs bound); the pivot that lands is
the parent's intra-jail
`pivot_root("/newroot", "/newroot/oldroot")` rc=0 (the jail
tmpfs HAS a parent). CLOSED on all four surfaces: each now
records the refusal and names the parent's intra-jail
pivot as the rc=0; none narrates the witness's pivot as
legal. Re-derived in `corr_rev1_pivot_actor_truth` (the
carrier fields parsed inside the pin; per-surface truth +
misnarration needles; the two pivot call sites and the
`wr[0] == -22` requirement re-anchored).

**F-W25CP-REV-2 (m) -- umo verdict misnarration.** Five
surfaces narrated a flag-0 -EBUSY refusal with invented
devtmpfs/proc children and an MNT_DETACH free: the impl
pin header, the init.c header, the init.c stage comment,
the uart.h nr-166 row, and the leg census comment. The
carrier records `umo f0=0 det=-22` at :42631 -- flags-0
freed the peeled jail tmpfs outright (post-pivot
`chroot_fs_refs` moved every ref off it; `/jail/proc` was
a bare mountpoint dir, never mounted) and MNT_DETACH on
the already-unmounted path answered -EINVAL. CLOSED on all
five surfaces: each now records the flag-0 free and the
-EINVAL; none narrates the refusal or the invented
children. Re-derived in `corr_rev2_umo_verdict_truth`
(carrier fields parsed; per-surface truth + misnarration
needles; the carrier :42631 re-anchor).

**F-W25CP-REV-3 (n) -- TRACK-U run-done colon drop.** The
`| w25-chroot-pivot |` row quoted the leg tail as
`w4 run done exits=15764`; the carrier prints
`w4 run done: exits=15764` verbatim at :89857 and every
sibling quote keeps the colon. CLOSED: the impl row quotes
the carrier verbatim. Re-derived in
`corr_rev3_tracku_run_done_colon` (carrier :89857 verbatim;
the impl row's quote; the only colon-less `w4 run done
exits` quote left in the ledger is the frozen rev row's
verbatim quote of this finding).

**F-W25CP-REV-4 (n) -- sidecar copy-destination path.** The
lane sidecar's ini glossary said the persona's bytes were
copied "to /jail/init"; the persona copies to
`/jail/bin/init` (`ch_cp("/init", "/jail/bin/init", 0755)`;
`/jail/bin` is one of the skeleton mkdirs). CLOSED: the
glossary records `/jail/bin/init`. Re-derived in
`corr_rev4_sidecar_jail_bin_init` (the persona's real copy
call + skeleton mkdir re-anchored; the sidecar's glossary
row names the true target and drops the wrong one).

**F-W25CP-REV-5 (m, integrator-window union-loss) --
already healed.** The `d55eb9a6b` merge resolution dropped
26 `}` closers across the two w25fn census scan sites;
`origin/feat/w25-fanotify` HEAD was balanced and the heal
landed integrator-side (the w25-timerfd
chronological-append union) before this lane branched.
CLOSED untouched: verified at tip -- every `w25fn_* += 1;`
arm carries its `}` closer at both indents and the
whole-file raw brace delta reads the healthy 1.
Re-derived in `corr_rev5_w25fn_braces_held` (all thirteen
arms checked at both sites; `w25fn_all += 1` count == 2
re-anchor).

## Defect-pin status (honest account)

Every finding's FIXED condition holds on this branch. Four
defect pins flip green by real fix and one was already
green at the base tip:

- `defect_m_w25cp_rev1_pivot_actor` -- GREEN BY THIS LANE:
  no surface calls the witness's pivot legal; init.c keeps
  both pivot call sites.
- `defect_m_w25cp_rev2_umo_narration` -- GREEN BY THIS
  LANE: no surface narrates the flag-0 -EBUSY refusal, the
  invented children, or the MNT_DETACH free; the carrier
  re-anchor stands.
- `defect_n_w25cp_rev3_tracku_run_done_colon` -- GREEN BY
  THIS LANE: the impl row quotes the carrier's colon
  verbatim.
- `defect_n_w25cp_rev4_sidecar_jail_path` -- GREEN BY THIS
  LANE: the sidecar names `/jail/bin/init`, drops
  `/jail/init`.
- `defect_m_w25cp_rev5_w25fn_arm_braces` -- GREEN AT BASE:
  the integrator's w25-timerfd union heal already satisfies
  the pin (every arm closed at both sites); verified,
  untouched.

All five pin assertions are byte-identical to the merged
review.

## Discipline kept

- Zero edits to `kernel/tests/r01a-host/src/
  r_rev_w25_chroot_pivot.rs` and zero edits to the review
  doc's findings -- the corrective addendum is append-only.
- Zero `kernel/src`/`shared`/`init`/`libveridian` bytes;
  the `tools` delta is exactly the two narration surfaces
  (`w25-chroot-init.c`, `w25-chroot-uart.h`) and the
  `vmm_smoke` delta is exactly the `linux_leg.rs` census
  comment -- every committed +/- line on the four touched
  code surfaces is comment text, so zero production-byte
  changes land and emit-after-check semantics stay
  untouched (pinned by `corr_scope_comment_only_surfaces`).
- No ELF-input byte moved: no `init`, payload, or compiled
  persona byte in the lane delta -- the FEATURED union ELF
  re-measure is not owed (the comments sit outside the
  compiled text).
- The misnarrating literals are not quoted on the healed
  surfaces themselves -- the fixed comments carry only the
  recorded verdicts (the old wording stays on the frozen
  review surfaces where it is the finding's own record).
- US-ASCII on every authored/corrected file.
- `.gitignore` +2 negations keep this lane's verbatim gate
  logs committable:
  `!kernel/logs/corr-w25-chroot-pivot/**/*.{log,txt}`.

## Gates

- Host pin suite: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- own
  pins green; the defect_* pins in
  `r_rev_w25_chroot_pivot` flip green (rev5 already green
  at base via the integrator heal). Verbatim suite logs +
  sorted FAILED lists in `kernel/logs/corr-w25-chroot-pivot/`;
  EXPECTED-RED classification in the sidecar.
- `bash tools/check-abi-freeze.sh`.
- rustfmt --edition 2021 on the authored pin file only
  (lib.rs is not rustfmt-normalized at tip; the authored
  hunks follow file house style).
