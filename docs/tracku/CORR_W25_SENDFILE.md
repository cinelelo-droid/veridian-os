# CORR-W25-SENDFILE -- corrective leg of `review/w25-sendfile`

Branch `corr/w25-sendfile` off `origin/wave1/integration` tip `f424d6b93`
-- the tip carrying this review's own merge (`b15d28746`) plus the
integrator heal (`7fcb5faa6`), so no fuse was needed; the review verdict
is REVISE -- 0C/0M/0m/4nn
(`docs/tracku/reviews/w25-sendfile.md`). All three open findings are
record-surface prose drift; nothing in the measured contract was
falsified. The defect pins (`defect_n_w25snd_rev*` in
`kernel/tests/r01a-host/src/r_rev_w25_sendfile.rs`) stand VERBATIM and
flip green by the real fixes below; the review doc's findings stand
verbatim and close via the append-only
`## Corrective addendum (corr-w25-sendfile)` section.

## Findings closed

### F-W25SND-REV-1 (nn) -- CLOSED: first claim qualified to first-as-measured-object

The lane doc + `| w25-sendfile |` row's FIRST gloss claimed
"sendfile(40) was never called anywhere in the tree". The tree's own
committed carrier logs falsify the flat read: three earlier carriers
record nr=40 hits at runtime -- `w24-hvc0-input` :87838 (`w18 new nr=40
ip=0x483a03` plus a live `hits=4` poll on the same line), `w25-file-mmap`
:655138, `w25-fileio-persist` :616888 -- all `ip=0x483a03`, the busybox
applet's sendfile-to-stdout bulk copy inside the pack-swapped
initramfses. The claim survives on the narrower, defensible axis:
sendfile(2) was this lane's first *measured object* -- zero authored
call sites and zero measured coverage anywhere in the tree before this
lane (the persona's own stub + door header hold the only authored
`w25_sendfile(` sites; the busybox hits are untracked runtime calls,
never a counted mark, never measured).

Fix: `docs/tracku/W25_SENDFILE.md`'s first-claim paragraph and the
`| w25-sendfile |` TRACK-U row prose now qualify the claim and name the
busybox-runtime precedent verbatim (all three carriers, the shared
`ip=0x483a03` signature, the live `hits=4`).

### F-W25SND-REV-2 (nn) -- CLOSED: WIRE DAMAGE names all three marks and both garbles

The lane sidecar's WIRE DAMAGE block recorded "one of the two w25snz
hush marks" garbled and carried only :44495 + :45537 in the VERBATIM
WIRE block. The carrier wire holds three `w25snz` hush marks
(:43301/:44495/:45537) and TWO are garbled; the :43301 printk-mute
garble was omitted from the record entirely.

Fix: `kernel/logs/solo-integration/w25-sendfile.cmd.txt`'s WIRE DAMAGE
block now names all three marks and both garbles verbatim --

- :43301 `[guest] ?veridian-ldd guest:e w25scnz phrintko-mut e rc=w1`
  (the persona's `w25snz printk-mute` mark, heavily shredded;
  `VERIDIAN-W25SN-PRINTKMUTE` counted clean inside the persona),
- :44495 `[guest] ve1ridian-ldd guest: w25snz echo-off rc=0`
  (`w25iz`-class garble; `VERIDIAN-W25SN-ECHOOFF` counted clean),
- :45537 `[guest] veridian-ldd guest: w25snz mounts=0` (clean;
  `VERIDIAN-W25SN-MOUNTS` echoed verbatim).

Both garbles are named rather than normalized -- the w25iz/splice
precedent's disclosure class. The VERBATIM WIRE block carries :43301
in wire order (before :44495), disclosed as garbled.

### F-W25SND-REV-3 (nn) -- CLOSED: foreign-census sweep scopes to mark counters

The sidecar's foreign-census block claimed the "lines zeroed" list --
the eighteen `[vmm_smoke] w25** done:` lines -- and named `w25fs` +
`w25vl` inside it. Both done lines carry a non-zero `img=1` (plus
`gen=0`): their censuses observe THIS lane's own staged `disk.img` (the
`VERIDIAN-W25SN-IMG` member the virtio-blk machinery reports as
image-present). Every counted-mark field on all eighteen lines does read
zero, so the claim survives scoped to the mark counters.

Fix: the sidecar's FOREIGN STAGED FEEDS block now reads "print all-zero
mark counters on this run", lists the eighteen lanes under that scope,
and names the nuance verbatim -- `w25fs done:` and `w25vl done:` carry
`img=1` while every mark counter reads `=0`; the `img` field is a
presence flag, not a counted mark.

### F-W25SND-REV-4 (nn) -- CLOSED integrator-side at base

The union splice at `d051faa9a` cut corr-w25-statfs's `.gitignore`
negations; `7fcb5faa6` restored the block verbatim. At this lane's base
tip both negation sets stand (`!kernel/logs/corr-w25-statfs/**` +
`!kernel/logs/w25-sendfile/**`); `integrator_heal_gitignore_restored`
was green at base. Zero lane edits owed -- verified only. This lane's
own +1 END row re-arms the w10 row census (the same END-row cascade
class the finding recorded); the integrator re-heals at this lane's
merge.

## Scope

Declared fix surfaces only:

- `docs/tracku/W25_SENDFILE.md` -- the first-claim paragraph (single
  hunk).
- `kernel/logs/solo-integration/w25-sendfile.cmd.txt` -- WIRE DAMAGE
  block, FOREIGN STAGED FEEDS block, VERBATIM WIRE block (:43301
  insert).
- `TRACK-U-NATIVE-USERLAND.md` -- the `| w25-sendfile |` row prose
  corrected in place + `| w25-sendfile-corr |` END row appended.
- `docs/tracku/reviews/w25-sendfile.md` -- append-only
  `## Corrective addendum (corr-w25-sendfile)` section (all four
  findings CLOSED + the defect-pins paragraph).
- This doc, the corr sidecar, and `kernel/logs/corr-w25-sendfile/*`
  gate logs (new files).
- `kernel/tests/r01a-host/src/lib.rs` x3 admits -- sorted MODS
  (`r_corr_w25_sendfile` between `r_corr_w25_seccomp` and
  `r_corr_w25_signal_delivery`), pair-adjacent ROWS
  (`| w25-sendfile-corr |` after `| w25-sendfile |`), END decl +
  lane comment.
- `kernel/tests/r01a-host/src/r_corr_w25_sendfile.rs` -- the corr pin
  module (7 tests).
- `.gitignore` +2 negations `!kernel/logs/corr-w25-sendfile/**/*.{log,txt}`.

Zero `kernel/src`, `shared`, `libveridian`, `vmm_smoke`, `pm`, `init`,
`tools` bytes. The frozen review pin, the frozen impl pin, the carrier
pair (`carrier-release.host-smp1-m768.{log,cmd.txt}`), the rev sidecar,
and both `kernel/logs/{w25,rev-w25}-sendfile/` dirs are byte-identical.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  CARGO_TARGET_DIR=<isolated> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- paired base-vs-head
  run; FAILED comm diff shows the three `defect_n_w25snd_rev*` pins
  flipping green and the corr module's seven tests green; the
  pre-existing expected-red classes stand verbatim.
- `cargo +nightly-2026-09-02 check -p vmm_smoke --target
  x86_64-unknown-none --features w22-virtio-console`.
- `bash tools/check-abi-freeze.sh` -- PASS.
- `rustfmt --edition 2021` on the corr pin file only (the workspace
  fmt is never run).
- US-ASCII on every authored/appended surface.

Verbatim tails: `kernel/logs/corr-w25-sendfile/base-suite.log`,
`head-suite.log`, `base-failed.txt`, `head-failed.txt`,
`suite-failed-diff.txt`; this lane's evidence tail
`kernel/logs/solo-integration/corr-w25-sendfile.cmd.txt`.

[Written by Devin](https://app.devin.ai/sessions/39c8228fc1704a95931e579249d30117)
