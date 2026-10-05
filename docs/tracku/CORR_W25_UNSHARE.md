# CORR-W25 UNSHARE -- corrective leg

Lane `corr-w25-unshare` (corr/w25-unshare off
origin/wave1/integration tip `6eaa8cd49` -- the
rev-w25-unshare review's own merge) closing the two
findings of the hostile review `rev-w25-unshare`
(`docs/reviews/REVIEW-W25-UNSHARE.md`, verdict REVISE --
0c/0M/0m/2n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w25_unshare.rs`) and
zero edits to the review doc's findings (append-only
`## Corrective addendum (corr-w25-unshare)`). The lane
delta is record surfaces plus exactly one tools file:
the F-2 pack header fix in
`tools/linux-guest/pack-w25-unshare-initramfs.sh`.

No corrective carrier re-run or re-pack is owed: both
findings are record-class literals (three claims-surface
counts and a shell comment). The packed initramfs bytes
are unchanged -- the header is a comment; the compiled
init (`w25-unshare-init.c`) and the cpio members are
untouched -- so the committed carrier
(`kernel/logs/w25-unshare/carrier-release.host-smp1-m768.log`,
sha256
`eec016101e4518e070bb7a148078a305d02bfa3c9c1a2ee8ade68c00fc48cd2c`,
93,728 lines) stays the runtime evidence under the
frozen pins, and each fix's obligation is re-derived
host-side by `r_corr_w25_unshare.rs`.

## Finding -> fix map

**F-W25UN-REV-1 (n) -- the carrier line count was
falsified by 2.** Three claims surfaces recorded the
carrier as "93,730 lines": the lane doc
(`docs/tracku/W25_UNSHARE.md`), the lane sidecar
(`kernel/logs/solo-integration/w25-unshare.cmd.txt`,
`lines:` field), and the TRACK-U `| w25-unshare |` row.
The committed carrier is 93,728 lines (`wc -l`; the
sidecar's own tail cites :93720 census and :93728
teardown). CLOSED on all three surfaces: each now
records the true 93,728 and none records the falsified
count. The frozen review surfaces (the review doc's
finding text, the rev lane's TRACK-U row and lib.rs
END-decl comment, the rev evidence slices) keep their
own quotes of the wrong number untouched -- they are
the review's record, not the lane's claims. Re-derived
in `corr_rev1_true_line_count_recorded` (the committed
carrier recounted inside the pin; the doc, the sidecar,
and the impl row each hold the true count and none
carries the falsified one).

**F-W25UN-REV-2 (n) -- the pack header named the
rejected flag.** `tools/linux-guest/pack-w25-unshare-initramfs.sh`'s
header described the parent's invalid combo as
`unshare(CLONE_NEWPID|CLONE_THREAD)` while the packed
persona sends CLONE_NEWPID|CLONE_PARENT -- and the
lane's own `w25-unshare-uart.h` explains at length why
THREAD is NOT the version-invariant refusal
(THREAD|NEWPID can answer 0 under caps on 6.x; only
CLONE_PARENT sits outside the unshare flag mask and
trips the ~known-mask gate to -EINVAL on every kernel,
which is what the carrier's `inv rc=-22` records).
CLOSED: the header now names the
`unshare(CLONE_NEWPID|CLONE_PARENT)` combo the code
sends. Re-derived in `corr_rev2_pack_header_names_parent`
(the pack header names PARENT and not THREAD; the named
flag sits inside the comment block ahead of the shell
body; init.c still sends `W25_CLONE_NEWPID |
W25_CLONE_PARENT`; uart.h's THREAD/PARENT documentation
and the carrier's `:46028 inv rc=-22` re-anchor the
semantics).

## Defect-pin status (honest account)

Every finding's FIXED condition holds on this branch.
Both defect pins flip green by real fix:
`defect_n_w25un_rev1_carrier_line_count` (the doc, the
lane sidecar, and the TRACK-U impl row all record the
true 93,728 and none records the falsified count) and
`defect_n_w25un_rev2_pack_names_thread` (the pack
header names the CLONE_PARENT combo the code sends, and
its re-anchor -- init.c still sends
`W25_CLONE_NEWPID | W25_CLONE_PARENT` -- holds). Both
pin assertions are byte-identical to the merged review.

## Discipline kept

- Zero edits to `kernel/tests/r01a-host/src/
  r_rev_w25_unshare.rs` and zero edits to the review
  doc's findings -- the corrective addendum is
  append-only.
- Zero `kernel/src`/`shared`/`init`/`libveridian`/
  `vmm_smoke` bytes; the `tools` delta is exactly
  `tools/linux-guest/pack-w25-unshare-initramfs.sh`
  (the F-2 header site) -- pinned by
  `corr_scope_declared_surfaces`.
- No ELF-input byte moved: the FEATURED union ELF
  re-measure is not owed (live band `3888..4047` /
  demand 159 unchanged -- no `init`, `vmm_smoke`,
  `tools/linux-guest/src`, or payload byte in the
  lane delta).
- The falsified literal is not quoted on the healed
  surfaces themselves -- the doc, the sidecar, and
  the impl row carry only the true count (the quote
  stays on the frozen review surfaces where it is the
  finding's own record).
- US-ASCII on every authored/corrected file.
- `.gitignore` +2 negations keep this lane's verbatim
  gate logs committable:
  `!kernel/logs/corr-w25-unshare/**/*.{log,txt}`.

## Gates

- Host pin suite: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- own
  pins green; the paired base-vs-head FAILED-name
  comparison is recorded verbatim in the sidecar (both
  lane-side defect flips land green; head-only reds are
  sibling self-purity/scope pins tripping on this
  lane's tools byte + record surfaces -- all
  integrator-owned, classified). Verbatim suite logs +
  sorted FAILED lists in
  `kernel/logs/corr-w25-unshare/`.
- `bash tools/check-abi-freeze.sh`.
- rustfmt --edition 2021 on the authored pin file only
  (lib.rs is not rustfmt-normalized at tip; the
  authored hunks follow file house style).
