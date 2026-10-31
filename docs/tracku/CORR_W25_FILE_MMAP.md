# CORR-W25 FILE-MMAP -- corrective leg

Lane `corr-w25-file-mmap` (corr/w25-file-mmap off
origin/wave1/integration @6eaf389cf -- the tip IS the
review's merge) closing the eight record/pin-strength
findings of the hostile review `rev-w25-file-mmap`
(`docs/reviews/REVIEW-W25-FILE-MMAP.md`, verdict REVISE --
0c/0M/2m/6n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w25_file_mmap.rs`) and
zero edits to the review doc's findings (append-only
corrective addendum). Zero `kernel/src`/`shared`/`init`/
`libveridian` bytes; the `vmm_smoke` delta is exactly the
fm block comment and the `tools` delta is exactly the
w25-fmmap.c tag comment -- both comment text only,
verified off the real `-U0` diffs.

No corrective carrier re-run is owed: every fix is a
record-text correction (impl sidecar + TRACK-U impl row +
lane doc + comments) or a sanctioned impl-pin check
strengthening (ordering chain extension; per-line mount
verdict check), so the emitted wire bytes on every
exercised path are unchanged and the committed carrier
(`kernel/logs/w25-file-mmap/carrier-release.host-smp1-m768.log`,
sha256 `a13f9250b7608e72aca9b6d8f83f0922aa79eedc6e9d825f09ad10e95e688880`,
1,193,842 lines) stays the runtime evidence under the
frozen pins. Each fix's obligation is re-derived host-side
by `r_corr_w25_file_mmap.rs`.

## Finding -> fix map

**F-W25FM-REV-1 (m) -- the MAP_PRIVATE leg's file was
misattributed on two record surfaces.** The impl sidecar
(:53-55) and the TRACK-U `| w25-file-mmap |` row narrated
the MAP_PRIVATE leg riding `fbus.bin`; the helper maps
MAP_PRIVATE on the SAME fd (`fmap.bin`) -- `W25_MAP_PRIVATE,
(int)fd` at w25-fmmap.c :318. Under the misattribution the
private leg could never persist into `fmap.bin` and the
`bkp=0` non-persistence proof was vacuous. CLOSED: both
surfaces now read "MAP_PRIVATE leg on `fmap.bin` (the same
fd)". Re-derived in `corr_rev1_private_leg_on_fmap` (the
fd/bfd bind order re-read off the helper, both surfaces
asserted to name fmap.bin/the same fd and to drop the
fbus.bin attribution, and the carrier re-read: the private
tag's hex nowhere on the write-back stream + `bkp=0` +
`pchk=1` verbatim).

**F-W25FM-REV-2 (n) -- the row glossed `pchk` backwards.**
The impl row glossed `pchk=1` as "the private view holds
it"; pchk re-reads the SHARED mapping (`p[0..16]` vs
`FM_TAG`, w25-fmmap.c :329-339) and proves the shared view
still reads the shared tag. CLOSED: the gloss now names
the shared view. Re-derived in
`corr_rev2_pchk_gloss_names_shared_view` (the helper's
"shared mapping must still read the shared tag" comment
re-read, the row's corrected gloss asserted, the carrier
`w prv wr=1 syn=0 unm=0 pchk=1` mark recounted once).

**F-W25FM-REV-3 (n) -- "the 8 KiB file" misstated the
probed file's size.** Sidecar :89 + the impl row called
`adlo` "the first byte past the 8 KiB file"; `fbus.bin` is
`FM_BUSSZ 4096` truncated to 4 KiB (:361) and mapped for
`FM_LEN` 8192 (:364-366) -- `adlo` is the first byte past
the 4 KiB file's EOF. CLOSED: both surfaces name the 4 KiB
EOF and keep the `adlo=00007f89b405e000` landmark.
Re-derived in `corr_rev3_bus_probe_names_4kib_eof` (the
truncate + map anchors re-read off the helper, both
surfaces asserted, the carrier `w bus sig=7 sno=7 code=2
adlo=00007f89b405e000` mark recounted once).

**F-W25FM-REV-4 (n) -- the tag-byte arithmetic claim was
false.** The helper comment (:71) + doc (:66) claimed
"every tag byte sits below 0x40"; 10 of the 16
`W25FM-SHARED-a51` bytes sit inside the 0x40..0x7f fill
alphabet (6 sit below: `2`=0x32, `5`=0x35, `-`=0x2d,
`-`=0x2d, `5`=0x35, `1`=0x31). The conclusion holds via
the <0x40 bytes; the stated reason was arithmetically
false. CLOSED: both surfaces now name the real reason --
the tag carries bytes below 0x40 that the fill alphabet
cannot produce at their positions -- and keep the "never
appear" conclusion. Re-derived in
`corr_rev4_tag_byte_reason_corrected` (the arithmetic
independently recomputed off the committed tag literal:
6 below 0x40, 10 inside the fill; the fill expression
`0x40 + (i & 0x3f)` re-anchored; the false claim asserted
absent and the conclusion present on both surfaces).

**F-W25FM-REV-5 (n) -- "twelve" tallies vs thirteen.** The
doc said "Twelve wire tallies" (:101) and "twelve tally
arms" (:141) vs the declared 13 counters -- its own list
enumerates 13 (mnt, map, wrt, syn, fsy, dsy, prv, bus,
vrd, ok, mk, wf, vf), and the impl pin + commit message
agree. CLOSED: the doc now says thirteen in both places.
Re-derived in `corr_rev5_thirteen_wire_tallies` (all 13
`let mut w25fm_* = 0u64;` decls re-anchored off leg.rs,
the doc asserted, the carrier census
`w25fm done: img=1 ... bkref=0 bkp=0` re-read verbatim).

**F-W25FM-REV-6 (m) -- the gen-0 wire shape was narrated
stale on two surfaces.** Doc :99-100 + the fm leg comment
in `vmm_smoke/src/linux_leg.rs` narrated "eight commands"
incl. `sync` and "`sync` is the durability point"; the
committed gen-0 script carries seven commands and no
`sync` (the applet wedged attempt-1 -- sync pid=82 D-state
on the stranded blk flush -- and durability moved inside
the helper: file fsync + directory fsync emitting `w dsy
rc=`; the stale sentence was inherited from the w25fp
block where it is true). CLOSED: the doc names the seven
commands (echo-start, mkdir, mount-chain, rc capture,
helper exec, brc capture, hvc0 verdict) and the fm comment
names the helper-internal sync point; the w25fp block's
identical sentence stays (its script does run `sync`).
Re-derived in `corr_rev6_seven_commands_helper_sync` (the
gen-0 script re-anchored verbatim off leg.rs with no
`\nsync\n` line; "eight commands" asserted absent from the
doc; the `sync`-is-the-durability-point claim asserted at
<=1 occurrence -- the honest w25fp twin; the helper's
`W25_O_DIRECTORY` + `fm_fsync((int)dfd)` + `w25fm w dsy
rc=` anchors re-read; the carrier `w dsy rc=0` mark
recounted once).

**F-W25FM-REV-7 (n) -- the sidecar overclaimed the pinned
ordering.** Sidecar :107-108 claims "ordering wr < dsy <
bus < reset < match < census asserted in the pin suite";
the impl pin asserted only wr<reset, reset<match,
match<census. CLOSED by the stronger of the two sanctioned
options -- extend the pin: `log_records_persistence` now
anchors `w25fm w dsy rc=` and `w25fm w bus sig=` and
asserts `wr < dsy`, `dsy < bus`, `bus < reset` alongside
the original `wr < reset`, `reset < ok`, `ok < done`, so
the sidecar's claim stands verbatim. Re-derived in
`corr_rev7_ordering_full_chain_pinned` (the pin's anchors
+ links asserted and the full chain re-derived on the
committed carrier: wr < dsy < bus < reset < match <
census).

**F-W25FM-REV-8 (n) -- the impl pin's mount-verdict check
was unsound.** `!contains("mnt-rc=") || contains("mnt-rc=0")`
passed whenever ANY `=0` verdict existed -- a carrier
carrying a failed `mnt-rc=1` beside a successful one still
satisfied it. CLOSED: `log_records_persistence` now
collects every `[VMM][hvc0] w25fm-mnt-rc=` line and asserts
each carries `=0` -- a mixed carrier fails it. Re-derived
in `corr_rev8_mnt_verdicts_checked_per_line` (the escape
asserted gone, the per-line shape asserted, and the same
check re-run on the committed carrier: exactly two verdict
lines, both rc=0).

## Discipline kept

- Zero edits to
  `kernel/tests/r01a-host/src/r_rev_w25_file_mmap.rs` and
  zero edits to the review doc's findings -- the
  corrective addendum is append-only at file END.
- All eight defect pins flip green by real fixes on the
  declared surfaces, not by re-aiming assertions.
- Zero `kernel/src`/`shared`/`init`/`libveridian`
  production bytes. The `vmm_smoke` delta is exactly
  `vmm_smoke/src/linux_leg.rs` (fm block comment text
  only) and the `tools` delta is exactly
  `tools/linux-guest/src/w25-fmmap.c` (tag comment text
  only) -- both proven comment-only off the real `-U0`
  diffs in `corr_scope_records_and_test_domain`. These
  comment surfaces are the charged surfaces of F-REV-6
  and F-REV-4; the findings are record class.
- The impl-pin edits are exactly the sanctioned ones:
  the F-REV-7 ordering-chain extension (the sidecar's
  claim now stands verbatim) and the F-REV-8 per-line
  mount-verdict check.
- No corrective carrier re-run owed -- the fixes are
  record-text + comment text + pin-check strengthening,
  so the exercised wire bytes are byte-identical.
- US-ASCII on every authored/corrected file.
- `.gitignore` +2 negations keep this lane's verbatim
  gate logs committable:
  `!kernel/logs/corr-w25-file-mmap/**/*.{log,txt}`.

## Gates

- Host pin suite: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- own
  pins green; `defect_*_w25fm_rev{1..8}` flip green on the
  committed tree; paired base-vs-head FAILED-name comm
  recorded verbatim in the sidecar; verbatim suite logs +
  sorted FAILED lists in `kernel/logs/corr-w25-file-mmap/`.
- Persona compile gate: `gcc -fsyntax-only -static
  -nostdlib -ffreestanding -fno-stack-protector -fno-pie
  -no-pie -Os -Wall -Wextra` on
  `tools/linux-guest/src/w25-fmmap.c` (comment-edited only;
  gate run for parity).
- `cargo build -p vmm_smoke --target x86_64-unknown-none
  --release --features w22-virtio-console` -- the tree
  compiles clean (the leg delta is comment text only; gate
  run for parity).
- `bash tools/check-abi-freeze.sh` -- run fresh at head;
  result recorded in the sidecar.
- `rustfmt --edition 2021` on the authored pin file;
  lib.rs is NOT rustfmt-normalized (the crate tree is not
  rustfmt-clean at tip; authored hunks follow file house
  style).
- US-ASCII verified on all authored + corrected files.
