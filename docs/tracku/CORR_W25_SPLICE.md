# CORR-W25 SPLICE -- corrective leg

Lane `corr-w25-splice` (corr/w25-splice off
origin/wave1/integration @4ce57e000, the tip carrying the
review's own merge) closing the six findings of the
hostile review `rev-w25-splice`
(`docs/reviews/REVIEW-W25-SPLICE.md`, verdict REVISE --
0c/0M/1m/5n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w25_splice.rs`) and
zero edits to the review doc's findings (append-only
corrective addendum). Zero `kernel/src`/`shared`/`init`/
`libveridian`/`vmm_smoke`/`tools` bytes anywhere in the
lane delta -- this leg is record-domain only.

No corrective carrier re-run is owed: every fix is
claim-text on the lane doc or the impl sidecar -- no
emitted wire byte changes. The committed carrier
(`kernel/logs/w25-splice/carrier-release.host-smp1-m768.log`,
sha256 `8ee20fa0e181eb73fb57e56917f9f5682ef19384fb3ec4ac0fa86242b0069ce2`)
stays the runtime evidence under the frozen pins, and each
fix's obligation is re-derived host-side by
`r_corr_w25_splice.rs`.

## Finding -> fix map

**F-W25SP-REV-1 (m) -- the ein/eou -EAGAIN probes could not
attribute their answer to SPLICE_F_NONBLOCK.** `pfd` is
minted `w25_pipe2(pfd, O_NONBLOCK | W25_O_CLOEXEC)` (:241),
so both pipe ends are already nonblocking file descriptions
and `flags=0` would answer `-EAGAIN` identically; the
`fl=00000002` field records the flag word passed, not its
effect. CLOSED on both records the review charged: the lane
doc `docs/tracku/W25_SPLICE.md` now reads that the ein/eou
probes answer `-EAGAIN` in both directions on the
`O_NONBLOCK` descriptor pair -- the mechanism-unisolated
headline is re-scoped to the nonblocking-descriptor level,
with `fl=` named as the passed word (the flag is honestly
redundant on these descriptors) -- and the impl sidecar's
VERDICT says the same. The persona code is unchanged (the
review's alternative fix -- a fourth, blocking pipe2 feeding
the probes -- was not taken: this leg is record-domain, and
the re-scoped claim is the honest record of what the wire
proves). Re-derived in `corr_rev1_eagain_scoped_to_
nonblocking_pair` (the confounded shape re-anchored in
init.c, the corrected claim re-read on both surfaces).

**F-W25SP-REV-2 (n) -- the four guarded stages emit the
counted mark before the fail check.** `w25sp pw tries=`
(:180), `mnt rc=` (:194), `mkf sfd=` (:225), `pip rc=`
(:243) each precede their own `fail` branches (:184/:199/
:235/:251), so an aborted stage still posts census=1 -- the
arm's `!contains("<stage> fail")` excludes the fail line
only. CLOSED in `docs/tracku/W25_SPLICE.md`: the census
paragraph is re-scoped to the fail-mark level -- a
`<stage> fail` line is excluded from its stage's count --
and discloses the emit-before-check order (on an abort path
the wire carries BOTH the stage mark and the fail line; the
exclusion dedups the fail line, not the stage mark). The
persona code is unchanged. Re-derived in
`corr_rev2_fail_line_scope_disclosed` (all four emit<check
orders re-anchored in init.c, the arm exclusions re-counted
at both scan sites, the corrected claim re-read).

**F-W25SP-REV-3 (n) -- the sidecar's persona line counts
drifted.** The recorded `init.c (470 lines)` / `uart.h (102
lines)` did not match the committed files. CLOSED in
`kernel/logs/solo-integration/w25-splice.cmd.txt`: the
PERSONA block records the real counts -- `w25-splice-init.c
(499 lines)`, `w25-splice-uart.h (114 lines)` --
re-measured by `wc -l` on this tree. Re-derived in
`corr_rev3_sidecar_counts_real` (the recorded counts
compared against a live count of the committed files).

**F-W25SP-REV-4 (n) -- the `w25iz` prefix is NOT
lane-unique.** The sidecar claimed the `w25sp`/`w25iz`
prefixes are unused elsewhere; `w25iz` is the w25-inotify
persona's own hush prefix (six emit sites in
`w25-inotify-init.c`: :27/:51/:65/:78/:82/:87). CLOSED in
the same sidecar: the claim now scopes lane-uniqueness to
`w25sp` and names `w25iz` as shared with the w25-inotify
persona's own hush marks. Re-derived in
`corr_rev4_w25sp_unique_w25iz_shared` (the inotify emit
sites re-anchored, the scoped claim re-read).

**F-W25SP-REV-5 (n) -- w25fp is not an "all-zero fields"
census under the fileio reading.** Two distinct `w25fp
done:` censuses ride the carrier: :111381 (fileio shape,
`img=1 gen=0 stq=250` -- nonzero, and the census the cited
:107731 `gen=0` feed pairs with) and :111388 (fifo shape,
all fields 0). CLOSED in the same sidecar: the all-zero
enumeration is now the fifo-shape w25fp census plus
w25in/w25ss, and the feed is named as pairing with the
nonzero fileio-shape census -- the shape ambiguity is
resolved by name. Re-derived in
`corr_rev5_w25fp_census_shapes_named` (both census lines +
the feed re-read verbatim on the carrier, the corrected
enumeration re-read).

**F-W25SP-REV-6 (n) -- two of the three hush marks are
byte-mangled, undisclosed.** The carrier carries the `w25iz`
hush marks with wire damage: :43457 `[guest] ?veridian-ldd
guest:e w25icz prhintk-omute  rc=1w` (leading `?`, `e
w25icz` mangled, trailing `w` on the rc -- rc=1, the mute
succeeded) and :44629 `[guest] ver1idian-ldd guest: w25iz
echo-off rc=0` (leading byte shredded); only :45618 `w25iz
mounts=0` is clean. CLOSED in `kernel/logs/solo-integration/
w25-splice.cmd.txt`: a WIRE DAMAGE disclosure quotes the
carrier's real bytes for both garbled marks and names the
clean one -- the mute's success proof is read from the
garbled line as-emitted; the lane doc's persona paragraph
also names the garble. Re-derived in
`corr_rev6_hush_garble_disclosed` (the three wire lines
re-read on the carrier, the disclosure re-read on both
record surfaces).

## Discipline kept

- Zero edits to `kernel/tests/r01a-host/src/
  r_rev_w25_splice.rs` and zero edits to the review
  doc's findings -- the corrective addendum is
  append-only.
- All six defect pins flip green by real fixes, not by
  re-aiming assertions.
- Zero `kernel/src`/`shared`/`init`/`libveridian`/
  `vmm_smoke`/`tools` bytes -- the lane delta is record
  surfaces only (`docs/tracku/W25_SPLICE.md`,
  `kernel/logs/solo-integration/w25-splice.cmd.txt`,
  the review doc's addendum, TRACK-U + lib.rs admits,
  and this lane's own files).
- No corrective carrier re-run owed -- the emitted wire
  bytes are byte-identical (no code changed at all).
- US-ASCII on every authored/corrected file.
- `.gitignore` +2 negations keep this lane's verbatim
  gate logs committable:
  `!kernel/logs/corr-w25-splice/**/*.{log,txt}`.

## Gates

- Host pin suite: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- own
  pins green; `defect_*_w25sp_rev{1..6}` flip green on
  the committed tree; paired base-vs-head FAILED-name
  comm recorded verbatim in the sidecar; verbatim suite
  logs + sorted FAILED lists in
  `kernel/logs/corr-w25-splice/`.
- `cargo build -p vmm_smoke --target
  x86_64-unknown-none --release --features
  w22-virtio-console` -- the tree still compiles clean
  (no vmm_smoke edits this lane).
- `bash tools/check-abi-freeze.sh` -- PASS.
- `rustfmt --edition 2021` on the authored pin file;
  lib.rs is NOT rustfmt-normalized (the crate tree is
  not rustfmt-clean at tip; authored hunks follow file
  house style).
- US-ASCII verified on all authored + corrected files.
