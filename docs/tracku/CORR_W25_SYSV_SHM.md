# CORR-W25 SYSV-SHM -- corrective leg

Lane `corr-w25-sysv-shm` (corr/w25-sysv-shm off
origin/wave1/integration @5f806601d, the tip carrying the
review's own merge) closing the six findings of the
hostile review `rev-w25-sysv-shm`
(`docs/reviews/REVIEW-W25-SYSV-SHM.md`, verdict REVISE --
0c/0M/1m/5n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w25_sysv_shm.rs`) and
zero edits to the review doc's findings (append-only
corrective addendum). Zero `kernel/src`/`shared`/`init`/
`libveridian`/`vmm_smoke`/`tools` bytes anywhere in the
lane delta -- this leg is record-domain only.

No corrective carrier re-run is owed: every fix is
claim-text on the lane doc or the impl sidecar -- no
emitted wire byte changes. The committed carrier
(`kernel/logs/w25-sysv-shm/carrier-release.host-smp1-m768.log`,
sha256 `6db25f7e8e255280a493ee191a340722ec51d7eb478c43636a3ab7b68aef6245`)
stays the runtime evidence under the frozen pins, and each
fix's obligation is re-derived host-side by
`r_corr_w25_sysv_shm.rs`.

## Finding -> fix map

**F-W25SS-REV-1 (m) -- the get/at stage marks emit before
their abort checks; an aborted leg DOES count.** The
persona's `w25ss get id=` emit precedes `if (!get_ok)`
and `w25ss at va=` precedes `if (!at_ok)` -- on the
advertised ENOSYS bound the wire would carry both the
stage mark and the `<stage> fail` line, so the census
still counts the stage and the doc's never-counts claim
was falsified. CLOSED in `docs/tracku/W25_SYSV_SHM.md`:
the census paragraph is re-scoped to the fail-mark level
(the arm excludes a `<stage> fail` line from its stage's
count) and now discloses the get/at emit order -- on an
abort path the wire carries both lines, so the exclusion
binds the fail line itself; the fail-mark-only emits
frk/cat are named as the honest contrast. The persona
code is unchanged (the review's alternative fix -- emit
the stage marks only on success -- was not taken: this
leg is record-domain, and the re-scoped claim plus the
disclosure is the honest record). Re-derived in
`corr_rev1_claim_scoped_to_fail_marks` (the emit order
re-anchored in init.c, the arm exclusions re-counted at
both scan sites, the corrected claim text re-read).

**F-W25SS-REV-2 (n) -- the doc's chain enumeration was
wrong twice.** The doc claimed "the sixteen census-armed
stages plus the uncounted `init`/`all` bookends": ini/all
ARE armed counters (`w25ss_ini`/`w25ss_all`, with `ini=`/
`all=` fields in the done print) and 16+2=18 != the
enumerated seventeen. CLOSED in the same doc: the chain
head now names all seventeen census-armed marks -- the
parent's ini/get/at/frk/nt3/b2a/rp/nt1/dt/nt0/rm/rmv/all
plus the child's cat/chk/wr/cdt. Re-derived in
`corr_rev2_seventeen_armed_marks_named` (all seventeen
counters re-counted at both scan sites, the done print's
field list re-parsed to 17, the corrected head text
re-read).

**F-W25SS-REV-3 (n) -- the sidecar's byte-loss attribution
was chronologically inverted.** The :44351 annotation
blamed interleave before printk-mute landed; the carrier's
own garbled mute mark at :43179 (`w25hcz prhintk-omute
rc=1w` -- rc=1, the mute succeeded) lands ~1172 lines
EARLIER. CLOSED in
`kernel/logs/solo-integration/w25-sysv-shm.cmd.txt`: the
annotation now names the post-mute host-side print
interleave class with the :43179 cite and distinguishes
it from the sibling lanes' early-wire pre-mute loss.
Re-derived in `corr_rev3_attribution_post_mute` (the
mute<loss chronology and the 1172-line gap re-measured on
the carrier, the corrected attribution re-read).

**F-W25SS-REV-4 (n) -- the gcc gate record bound warnings
to the wrong command.** The sidecar attributed "the
pre-existing unused-helper warnings" to a `-fsyntax-only`
invocation that emits zero warnings -- `-fsyntax-only`
runs no codegen, so `-Wunused-function` never fires.
CLOSED in the same sidecar: the record now reads zero
errors AND zero warnings for the syntax check and binds
the three helper warnings (`w25_nanosleep`, `w25_execve`,
`w25_dup2` -- all in the byte-identical shared
`w25-proc-uart.h`) to the pack script's real `-Os` build
(`gcc $CFLAGS -o init`). Re-verified live on this tree:
`-fsyntax-only` emits nothing; the `-Os` build emits
exactly those three warnings. Re-derived in
`corr_rev4_gate_record_binds_warnings` (the pack compile
line re-anchored, the bounded record re-read); verbatim
output in `kernel/logs/corr-w25-sysv-shm/gcc-persona.log`.

**F-W25SS-REV-5 (n) -- the `all` bullet's plural "byte
compares" overstated the aggregate.** Only the parent's
b2a compare feeds a field; the child's `chk` eq mark
rides the wire verbatim but is unaggregated (a failed chk
would still print `all ok=1`). CLOSED in the lane doc:
the bullet now scopes to the parent's b2a byte compare
and names chk's non-aggregation. Re-derived in
`corr_rev5_all_scoped_to_parent_compare` (the aggregate
emit re-confirmed chk-free, the corrected bullet re-read,
the frozen `all` line re-read on the carrier).

**F-W25SS-REV-6 (n) -- the doc's "verbatim" evidence block
repaired a mangled byte.** The block quoted
`veridian-ldd` for the :44351 echo-off line the carrier
carries as `ver1idian-ldd`. CLOSED in the same doc: the
block now quotes the carrier's own bytes. Re-derived in
`corr_rev6_quote_is_carrier_verbatim` (the carrier bytes
re-read, the doc quote re-checked against them).

## Discipline kept

- Zero edits to `kernel/tests/r01a-host/src/
  r_rev_w25_sysv_shm.rs` and zero edits to the review
  doc's findings -- the corrective addendum is
  append-only.
- All six defect pins flip green by real fixes, not by
  re-aiming assertions.
- Zero `kernel/src`/`shared`/`init`/`libveridian`/
  `vmm_smoke`/`tools` bytes -- the lane delta is record
  surfaces only (`docs/tracku/W25_SYSV_SHM.md`,
  `kernel/logs/solo-integration/w25-sysv-shm.cmd.txt`,
  the review doc's addendum, TRACK-U + lib.rs admits,
  and this lane's own files).
- No corrective carrier re-run owed -- the emitted wire
  bytes are byte-identical (no code changed at all).
- US-ASCII on every authored/corrected file.
- `.gitignore` +2 negations keep this lane's verbatim
  gate logs committable:
  `!kernel/logs/corr-w25-sysv-shm/**/*.{log,txt}`.

## Gates

- Host pin suite: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- own
  pins green; `defect_*_w25ss_rev{1..6}` flip green on
  the committed tree; paired base-vs-head FAILED-name
  comm recorded verbatim in the sidecar; verbatim suite
  logs + sorted FAILED lists in
  `kernel/logs/corr-w25-sysv-shm/`.
- `cargo build -p vmm_smoke --target
  x86_64-unknown-none --release --features
  w22-virtio-console` -- the tree still compiles clean
  (no vmm_smoke edits this lane).
- Persona gate re-verified live: `gcc -fsyntax-only` on
  `tools/linux-guest/src/w25-sysvshm-init.c` emits zero
  warnings; the real `-Os` build emits exactly the three
  recorded `-Wunused-function` warnings.
- `bash tools/check-abi-freeze.sh` -- PASS.
- `rustfmt +nightly-2026-09-02 --edition 2021` on the
  authored pin file; lib.rs is NOT rustfmt-normalized
  (the crate tree is not rustfmt-clean at tip; authored
  hunks follow file house style).
- US-ASCII verified on all authored + corrected files.
